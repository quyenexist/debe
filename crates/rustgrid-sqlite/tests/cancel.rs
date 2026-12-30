//! Stopping a running statement. SQLite needs no server, so these run as normal tests.

use std::time::{Duration, Instant};

use rustgrid_core::{CancelOutcome, Connection, ConnectionConfig, Driver, DriverId};

const SLOW: &str = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) \
     SELECT count(*) FROM n";

async fn connect(name: &str) -> (Box<dyn Connection>, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!(
        "rustgrid-sqlite-cancel-{name}-{}.db",
        std::process::id()
    ));
    std::fs::File::create(&path).expect("create the test database file");
    let connection = rustgrid_sqlite::SqliteDriver::new()
        .connect(&ConnectionConfig {
            driver: DriverId::new("sqlite"),
            host: String::new(),
            port: 0,
            username: String::new(),
            password: None,
            database: Some(path.to_string_lossy().into_owned()),
            options: Default::default(),
            settings: Default::default(),
        })
        .await
        .expect("connect");
    (connection, path)
}

#[tokio::test(flavor = "multi_thread")]
async fn cancel_interrupts_the_statement_and_leaves_the_connection_usable() {
    let (connection, path) = connect("running").await;
    let mut session = connection
        .script_session(None)
        .await
        .expect("open a session")
        .expect("a pinned session");
    let handle = session.cancel_handle().expect("a cancel handle");
    let task = tokio::spawn(async move { session.execute_many(SLOW).await });
    tokio::time::sleep(Duration::from_millis(200)).await;

    let begun = Instant::now();
    assert_eq!(
        handle.cancel().await.expect("cancel"),
        CancelOutcome::Stopped
    );
    assert!(begun.elapsed() < Duration::from_secs(2));
    let error = task.await.expect("join").expect_err("interrupted");
    assert!(error.to_string().contains("interrupt"), "{error}");

    // The same pooled connection keeps working, whatever a stale handle does. The recursive
    // query is long enough for the progress handler to run.
    let mut later = connection
        .script_session(None)
        .await
        .expect("open a session")
        .expect("a pinned session");
    let task = tokio::spawn(async move {
        later
            .execute_many(
                "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000000) \
                 SELECT count(*) FROM n",
            )
            .await
    });
    handle.cancel().await.expect("cancel again");
    let results = task.await.expect("join").expect("the later query finishes");
    assert_eq!(results[0].rows.len(), 1);
    let _ = std::fs::remove_file(path);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_row_limit_stops_reading_and_leaves_the_connection_usable() {
    let (connection, path) = connect("limit").await;
    let mut session = connection
        .script_session(None)
        .await
        .expect("open a session")
        .expect("a pinned session");
    // Never ends by itself, so returning at all proves that reading stopped.
    let endless = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT i FROM n";
    for _ in 0..3 {
        let results = session.execute_limited(endless, 1000).await.expect("read");
        assert_eq!(results[0].rows.len(), 1000);
        assert!(results[0].truncated);
    }
    for (limit, rows) in [(3, 3), (10, 3), (2, 2)] {
        let results = session
            .execute_limited("SELECT 1 UNION ALL SELECT 2 UNION ALL SELECT 3", limit)
            .await
            .expect("read");
        assert_eq!(results[0].rows.len(), rows);
        assert_eq!(results[0].truncated, limit < 3);
    }
    let _ = std::fs::remove_file(path);
}
