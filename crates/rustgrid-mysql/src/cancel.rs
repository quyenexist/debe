//! Stopping a script session's statement with `KILL QUERY`.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use rustgrid_core::{CancelOutcome, CancelState, Error, QueryCancel, Result};
use sqlx::mysql::MySqlConnectOptions;
use sqlx::{Connection as _, MySqlConnection, MySqlPool, Row as _};

use crate::connection::map_query_error;

/// Names one server, so a kill sent through a load balancer never reaches the same thread id on
/// another one.
const SERVER: &str = "CONCAT(@@hostname, ':', @@port, ':', @@datadir)";

pub(crate) struct MySqlCancel {
    state: CancelState,
    options: Arc<MySqlConnectOptions>,
    thread: u64,
    server: String,
}

impl MySqlCancel {
    /// `None` when the server does not tell its thread id and identity.
    pub(crate) async fn for_session(
        pool: &MySqlPool,
        session: &mut MySqlConnection,
    ) -> Option<Arc<Self>> {
        // The text protocol: some middlewares misbehave after a session's first prepare.
        let sql = format!("SELECT CAST(CONNECTION_ID() AS UNSIGNED), {SERVER}");
        let row = sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
            .fetch_one(session)
            .await
            .ok()?;
        let thread = row.try_get(0).ok()?;
        let server = row.try_get(1).ok()?;
        Some(Arc::new(Self {
            state: CancelState::default(),
            options: pool.connect_options(),
            thread,
            server,
        }))
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        self.state.is_cancelled()
    }

    /// Run one of the session's statements so that [`QueryCancel::cancel`] can stop it.
    pub(crate) async fn watch<T>(&self, statement: impl Future<Output = Result<T>>) -> Result<T> {
        if !self.state.begin() {
            return Err(Error::Query("cancelled".into()));
        }
        let result = statement.await;
        self.state.end(result.is_ok());
        result
    }

    /// A connection to the session's server to kill from, or `None` when another server answers.
    /// It is not a pooled one: the pool may have none left while queries run.
    async fn control(&self) -> Result<Option<MySqlConnection>> {
        let mut control = MySqlConnection::connect_with(&self.options)
            .await
            .map_err(map_query_error)?;
        let server: String = sqlx::raw_sql(sqlx::AssertSqlSafe(format!("SELECT {SERVER}")))
            .fetch_one(&mut control)
            .await
            .and_then(|row| row.try_get(0))
            .map_err(map_query_error)?;
        if server != self.server {
            let _ = control.close().await;
            return Ok(None);
        }
        Ok(Some(control))
    }

    async fn send_kill(&self, control: &mut MySqlConnection) -> Result<()> {
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("KILL QUERY {}", self.thread)))
            .execute(control)
            .await
            .map_err(map_query_error)?;
        Ok(())
    }

    /// End the statement whose remaining rows the session itself no longer wants. The caller must
    /// then absorb a kill that came too late, before the session runs anything else.
    pub(crate) async fn kill_own_statement(&self) -> Result<()> {
        if let Some(mut control) = self.control().await? {
            self.send_kill(&mut control).await?;
            let _ = control.close().await;
        }
        Ok(())
    }

    async fn kill(&self) -> Result<CancelOutcome> {
        let Some(mut control) = self.control().await? else {
            return Ok(CancelOutcome::Unconfirmed);
        };
        loop {
            // The statement may have ended while connecting. A kill that comes just too late can
            // only reach this session, which is closed after a cancel.
            if let Some(outcome) = self.state.outcome() {
                let _ = control.close().await;
                return Ok(outcome);
            }
            self.send_kill(&mut control).await?;
            // Repeated because a kill sent before the statement arrived does nothing.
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
impl QueryCancel for MySqlCancel {
    async fn cancel(&self) -> Result<CancelOutcome> {
        if let Some(outcome) = self.state.request() {
            return Ok(outcome);
        }
        let killed = tokio::time::timeout(Duration::from_secs(10), self.kill()).await;
        // The statement can end by itself while the kill fails or times out.
        match (self.state.outcome(), killed) {
            (Some(outcome), _) => Ok(outcome),
            (None, Ok(result)) => result,
            (None, Err(_)) => Ok(CancelOutcome::Unconfirmed),
        }
    }
}
