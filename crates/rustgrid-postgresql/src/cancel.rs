//! Stopping a script session's statement with `pg_cancel_backend`.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use rustgrid_core::{CancelOutcome, CancelState, Error, QueryCancel, Result};
use sqlx::postgres::PgConnectOptions;
use sqlx::{Connection as _, PgConnection, PgPool};

use crate::connection::map_query_error;

/// Signals the session only while it runs exactly this statement: a process id can be reused, and
/// a pooler such as PgBouncer may lend the same server process to someone else's query.
/// `pg_stat_activity` cuts long statements off, so its text is compared as a prefix.
const CANCEL: &str = "SELECT pg_cancel_backend(pid) FROM pg_stat_activity \
     WHERE pid = $1 AND backend_start::text = $2 AND state = 'active' \
     AND query <> '' AND left($3, length(query)) = query";

/// [`CANCEL`], unless the statement runs inside the user's transaction, which a cancel would abort.
const CANCEL_OUTSIDE_TRANSACTION: &str = "SELECT pg_cancel_backend(pid) FROM pg_stat_activity \
     WHERE pid = $1 AND backend_start::text = $2 AND state = 'active' \
     AND query <> '' AND left($3, length(query)) = query AND xact_start = query_start";

pub(crate) struct PostgresCancel {
    state: CancelState,
    options: Arc<PgConnectOptions>,
    pid: i32,
    started: String,
    statement: Mutex<String>,
}

impl PostgresCancel {
    /// `None` when the server does not tell the session's process (before 9.2, or a proxy).
    pub(crate) async fn for_session(
        pool: &PgPool,
        session: &mut PgConnection,
    ) -> Option<Arc<Self>> {
        let (pid, started) = sqlx::query_as::<_, (i32, String)>(
            "SELECT pid, backend_start::text FROM pg_stat_activity WHERE pid = pg_backend_pid()",
        )
        .persistent(false)
        .fetch_one(session)
        .await
        .ok()?;
        Some(Arc::new(Self {
            state: CancelState::default(),
            options: pool.connect_options(),
            pid,
            started,
            statement: Mutex::default(),
        }))
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        self.state.is_cancelled()
    }

    fn statement(&self) -> std::sync::MutexGuard<'_, String> {
        self.statement
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Run `sql`, one of the session's statements, so that [`QueryCancel::cancel`] can stop it.
    pub(crate) async fn watch<T>(
        &self,
        sql: &str,
        statement: impl Future<Output = Result<T>>,
    ) -> Result<T> {
        *self.statement() = sql.to_string();
        if !self.state.begin() {
            return Err(Error::Query("cancelled".into()));
        }
        let result = statement.await;
        self.state.end(result.is_ok());
        result
    }

    /// A connection to signal from. It is not a pooled one: the pool may have none left while
    /// queries run.
    async fn control(&self) -> Result<PgConnection> {
        PgConnection::connect_with(&self.options)
            .await
            .map_err(map_query_error)
    }

    /// Whether the session was signalled.
    async fn send(&self, control: &mut PgConnection, sql: &'static str) -> Result<bool> {
        let statement = self.statement().clone();
        let signalled = sqlx::query(sql)
            .bind(self.pid)
            .bind(&self.started)
            .bind(statement)
            .fetch_optional(control)
            .await
            .map_err(map_query_error)?;
        Ok(signalled.is_some())
    }

    /// End the statement whose remaining rows the session itself no longer wants. `true` when it
    /// was signalled: the caller must then absorb a signal that came too late, before the session
    /// runs anything else.
    pub(crate) async fn end_own_statement(&self) -> Result<bool> {
        let mut control = self.control().await?;
        let signalled = self.send(&mut control, CANCEL_OUTSIDE_TRANSACTION).await?;
        let _ = control.close().await;
        Ok(signalled)
    }

    async fn signal(&self) -> Result<CancelOutcome> {
        let mut control = self.control().await?;
        loop {
            // The statement may have ended while connecting. A signal that comes just too late can
            // only reach this session, which is closed after a cancel.
            if let Some(outcome) = self.state.outcome() {
                let _ = control.close().await;
                return Ok(outcome);
            }
            self.send(&mut control, CANCEL).await?;
            // Repeated because the statement may not have arrived at the server yet.
            for _ in 0..10 {
                if self.state.outcome().is_some() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
    }
}

#[async_trait]
impl QueryCancel for PostgresCancel {
    async fn cancel(&self) -> Result<CancelOutcome> {
        if let Some(outcome) = self.state.request() {
            return Ok(outcome);
        }
        let signalled = tokio::time::timeout(Duration::from_secs(10), self.signal()).await;
        // The statement can end by itself while the signal fails or times out.
        match (self.state.outcome(), signalled) {
            (Some(outcome), _) => Ok(outcome),
            (None, Ok(result)) => result,
            (None, Err(_)) => Ok(CancelOutcome::Unconfirmed),
        }
    }
}
