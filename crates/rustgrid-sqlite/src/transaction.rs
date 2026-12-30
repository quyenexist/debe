//! The grid's manual transactions (see [`rustgrid_core::Transaction`]).
//!
//! A transaction is an ordinary [`SqliteConnection`] over a pool of exactly one session with `BEGIN`
//! already sent through sqlx. Every write path keeps its own `begin()`, which sqlx then turns into a
//! `SAVEPOINT`, so a failed save undoes only itself.

use std::sync::Arc;

use async_trait::async_trait;
use rustgrid_core::{Connection, Result, Transaction};
use sqlx::pool::PoolOptions;
use sqlx::{Connection as _, Sqlite, SqlitePool};

use crate::connection::{SqliteConnection, map_query_error};

/// Open the single-session pool and start the transaction on it.
///
/// The pool must never hand out a session outside the transaction, because the write paths would
/// then commit by themselves. So nothing ages the session out, the options for any later connect
/// lead nowhere, and a session whose transaction ended is refused.
pub(crate) async fn begin(
    options: PoolOptions<Sqlite>,
    connect: sqlx::sqlite::SqliteConnectOptions,
) -> Result<SqlitePool> {
    let pool = options
        .min_connections(0)
        .max_connections(1)
        .idle_timeout(None)
        .max_lifetime(None)
        .before_acquire(|session, _| {
            let open = session.is_in_transaction();
            Box::pin(async move { Ok(open) })
        })
        .connect_with(connect.clone())
        .await
        .map_err(map_query_error)?;
    let mut session = pool.acquire().await.map_err(map_query_error)?;
    pool.set_connect_options(
        connect
            .filename("/nonexistent/transaction-closed")
            .create_if_missing(false),
    );
    // Forgetting the guard keeps the transaction open, and sqlx still knows its depth.
    std::mem::forget(session.begin().await.map_err(map_query_error)?);
    drop(session);
    Ok(pool)
}

pub(crate) struct SqliteGridTransaction {
    pub(crate) connection: Arc<SqliteConnection>,
    pub(crate) pool: SqlitePool,
}

#[async_trait]
impl Transaction for SqliteGridTransaction {
    fn connection(&self) -> Arc<dyn Connection> {
        self.connection.clone()
    }

    fn is_open(&self) -> bool {
        self.pool.size() > 0 && !self.pool.is_closed()
    }

    async fn commit(&self) -> Result<()> {
        let mut session = self.pool.acquire().await.map_err(map_query_error)?;
        // A server that already rolled back (a deadlock, a failed statement) accepts COMMIT and
        // reports success. Setting a savepoint fails then, so the loss is reported.
        let probe = session.begin().await.map_err(map_query_error)?;
        probe.commit().await.map_err(map_query_error)?;
        sqlx::raw_sql("COMMIT")
            .execute(&mut *session)
            .await
            .map_err(map_query_error)?;
        drop(session);
        self.pool.close().await;
        Ok(())
    }

    async fn rollback(&self) -> Result<()> {
        let result = match self.pool.acquire().await {
            Ok(mut session) => sqlx::raw_sql("ROLLBACK")
                .execute(&mut *session)
                .await
                .map(drop),
            Err(error) => Err(error),
        };
        self.pool.close().await;
        result.map_err(map_query_error)
    }
}
