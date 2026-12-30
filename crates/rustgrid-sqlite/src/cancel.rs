//! Stopping a script session's statement, with the same `SQLITE_INTERRUPT` result as
//! `sqlite3_interrupt`. A progress handler does it instead of that call because it belongs to one
//! session: once the session's statement is over, the handler lets every later query run.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use rustgrid_core::{CancelOutcome, CancelState, Error, QueryCancel, Result};
use sqlx::SqliteConnection;

use crate::connection::map_query_error;

/// SQLite virtual-machine instructions between two checks.
const CHECK_EVERY: i32 = 1000;

pub(crate) struct SqliteCancel {
    state: CancelState,
}

impl SqliteCancel {
    pub(crate) async fn for_session(session: &mut SqliteConnection) -> Result<Arc<Self>> {
        let cancel = Arc::new(Self {
            state: CancelState::default(),
        });
        let watched = cancel.clone();
        session
            .lock_handle()
            .await
            .map_err(map_query_error)?
            .set_progress_handler(CHECK_EVERY, move || {
                !watched.state.is_cancelled() || watched.state.outcome().is_some()
            });
        Ok(cancel)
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
}

#[async_trait]
impl QueryCancel for SqliteCancel {
    async fn cancel(&self) -> Result<CancelOutcome> {
        if let Some(outcome) = self.state.request() {
            return Ok(outcome);
        }
        for _ in 0..100 {
            tokio::time::sleep(Duration::from_millis(50)).await;
            if let Some(outcome) = self.state.outcome() {
                return Ok(outcome);
            }
        }
        Ok(CancelOutcome::Unconfirmed)
    }
}
