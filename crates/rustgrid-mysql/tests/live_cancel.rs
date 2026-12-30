//! Stopping a running statement on a live server. Set `RUSTGRID_MYSQL_PASSWORD` (and optionally
//! `_HOST` / `_PORT` / `_USER` / `_DATABASE` / `_TLS`) and run with `--ignored`.

use std::time::Duration;

use rustgrid_core::{CancelOutcome, Connection, ConnectionConfig, Driver, DriverId};

fn env(name: &str, fallback: &str) -> String {
    std::env::var(format!("RUSTGRID_MYSQL_{name}")).unwrap_or_else(|_| fallback.to_string())
}

fn database() -> String {
    env("DATABASE", "app")
}

async fn connect() -> Box<dyn Connection> {
    let mut settings = rustgrid_core::ConnectionOptions::default();
    if std::env::var("RUSTGRID_MYSQL_TLS").is_ok() {
        settings.tls.mode = rustgrid_core::TlsMode::Required;
    }
    rustgrid_mysql::MysqlDriver::new()
        .connect(&ConnectionConfig {
            driver: DriverId::new("mysql"),
            host: env("HOST", "127.0.0.1"),
            port: env("PORT", "3306").parse().expect("a port number"),
            username: env("USER", "root"),
            password: Some(env("PASSWORD", "")),
            database: Some(database()),
            options: Default::default(),
            settings,
        })
        .await
        .expect("connect")
}

/// A query that would run for minutes, tagged so the server's process list can be searched.
fn slow_query(tag: &str) -> String {
    format!(
        "SELECT /* {tag} */ SUM(a.ID * b.ID * c.ID * d.ID) FROM information_schema.COLLATIONS a \
         JOIN information_schema.COLLATIONS b JOIN information_schema.COLLATIONS c \
         JOIN information_schema.COLLATIONS d"
    )
}

/// How many sessions run a statement carrying `tag`.
async fn running(connection: &dyn Connection, tag: &str) -> i64 {
    let sql = format!(
        "SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE ID <> CONNECTION_ID() AND INFO LIKE '%{tag}%'"
    );
    let result = connection
        .execute_query(Some(&database()), &sql)
        .await
        .expect("read the process list");
    result.rows[0][0]
        .as_edit_value()
        .and_then(|count| count.parse().ok())
        .expect("a count")
}

async fn wait_until_running(connection: &dyn Connection, tag: &str) {
    for _ in 0..100 {
        if running(connection, tag).await == 1 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the slow query never started");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "requires a live server"]
async fn cancel_ends_the_statement_on_the_server() {
    let connection = connect().await;
    let observer = connect().await;
    let mut session = connection
        .script_session(Some(&database()))
        .await
        .expect("open a session")
        .expect("a pinned session");
    let handle = session.cancel_handle().expect("a cancel handle");
    let task = tokio::spawn(async move {
        let result = session.execute_many(&slow_query("cancel_me")).await;
        (result, session)
    });
    wait_until_running(observer.as_ref(), "cancel_me").await;

    assert_eq!(
        handle.cancel().await.expect("cancel"),
        CancelOutcome::Stopped
    );
    assert_eq!(running(observer.as_ref(), "cancel_me").await, 0);
    let (result, mut session) = task.await.expect("join");
    let error = result.expect_err("the statement was stopped").to_string();
    assert!(error.contains("1317"), "{error}");

    // The session takes no further statement and is not handed to a later query.
    assert!(session.execute("SELECT 1").await.is_err());
    drop(session);
    for _ in 0..20 {
        connection
            .execute_query(Some(&database()), "SELECT 1")
            .await
            .expect("later queries are untouched");
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "requires a live server"]
async fn a_stale_handle_never_stops_a_later_query() {
    let connection = connect().await;
    let mut first = connection
        .script_session(Some(&database()))
        .await
        .expect("open a session")
        .expect("a pinned session");
    let stale = first.cancel_handle().expect("a cancel handle");
    first.execute_many("SELECT 1").await.expect("run");
    drop(first);
    tokio::time::sleep(Duration::from_millis(200)).await;

    // The pool hands the same server session to the next run.
    let mut second = connection
        .script_session(Some(&database()))
        .await
        .expect("open a session")
        .expect("a pinned session");
    let task = tokio::spawn(async move { second.execute_many("SELECT SLEEP(2)").await });
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        stale.cancel().await.expect("cancel"),
        CancelOutcome::Stopped
    );
    let results = task.await.expect("join").expect("the later query finishes");
    assert_eq!(results[0].rows.len(), 1);
}

/// More rows than the server can send while the driver still reads on past the limit.
const HUGE: &str = "SELECT /* huge_read */ a.*, REPEAT('x', 500) FROM information_schema.COLLATIONS a \
     JOIN information_schema.COLLATIONS b JOIN information_schema.COLLATIONS c \
     JOIN information_schema.COLLATIONS d";

#[tokio::test(flavor = "multi_thread")]
#[ignore = "requires a live server"]
async fn a_row_limit_ends_the_statement_and_keeps_the_session() {
    let connection = connect().await;
    let observer = connect().await;
    let mut session = connection
        .script_session(Some(&database()))
        .await
        .expect("open a session")
        .expect("a pinned session");
    session
        .execute_many("SET @kept = 42")
        .await
        .expect("session state");
    for _ in 0..3 {
        let begun = std::time::Instant::now();
        let results = session.execute_limited(HUGE, 1000).await.expect("read");
        assert!(begun.elapsed() < Duration::from_secs(10));
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].rows.len(), 1000);
        assert!(results[0].truncated);
        assert_eq!(running(observer.as_ref(), "huge_read").await, 0);
    }
    let kept = session
        .execute_many("SELECT @kept")
        .await
        .expect("same session");
    assert_eq!(kept[0].rows[0][0].as_edit_value().as_deref(), Some("42"));

    // Exactly at the limit, and below it, nothing was left out.
    for (limit, rows) in [(3, 3), (10, 3), (2, 2)] {
        let results = session
            .execute_limited("SELECT 1 UNION ALL SELECT 2 UNION ALL SELECT 3", limit)
            .await
            .expect("read");
        assert_eq!(results[0].rows.len(), rows);
        assert_eq!(results[0].truncated, limit < 3);
    }
}
