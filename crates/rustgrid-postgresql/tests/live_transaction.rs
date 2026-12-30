//! Grid transactions on a live server. Set `RUSTGRID_PG_PASSWORD` (and optionally
//! `_HOST` / `_PORT` / `_USER` / `_DATABASE`) and run with `--ignored`.

use rustgrid_core::{
    Connection, ConnectionConfig, Driver, DriverId, FilterCondition, FilterNode, PageRequest,
    RowInsert, RowUpdate,
};

fn env(name: &str, fallback: &str) -> String {
    std::env::var(format!("RUSTGRID_PG_{name}")).unwrap_or_else(|_| fallback.to_string())
}

fn database() -> String {
    env("DATABASE", "postgres")
}

fn config() -> ConnectionConfig {
    ConnectionConfig {
        driver: DriverId::new("postgresql"),
        host: env("HOST", "127.0.0.1"),
        port: env("PORT", "5432").parse().expect("a port number"),
        username: env("USER", "postgres"),
        password: Some(env("PASSWORD", "")),
        database: Some(database()),
        options: Default::default(),
        settings: Default::default(),
    }
}

/// A fresh table holding `(1, 'ann')` and `(2, 'bob')`.
async fn setup(name: &str) -> (Box<dyn Connection>, String) {
    let connection = rustgrid_postgresql::PostgresDriver::new()
        .connect(&config())
        .await
        .expect("connect");
    let table = format!("public.rustgrid_tx_{name}");
    for sql in [
        format!("DROP TABLE IF EXISTS {table}"),
        format!("CREATE TABLE {table} (id INTEGER PRIMARY KEY, name VARCHAR(20) NOT NULL)"),
        format!("INSERT INTO {table} VALUES (1, 'ann'), (2, 'bob')"),
    ] {
        connection
            .execute_query(Some(&database()), &sql)
            .await
            .expect("prepare the table");
    }
    (connection, table)
}

async fn rows(connection: &dyn Connection, table: &str) -> Vec<String> {
    connection
        .fetch_page(&database(), table, PageRequest::new(0, 100))
        .await
        .expect("read the table")
        .rows
        .iter()
        .map(|row| {
            let cell = |index: usize| row[index].as_edit_value().unwrap_or_default();
            format!("{}:{}", cell(0), cell(1))
        })
        .collect()
}

fn rename(id: &str, name: &str) -> RowUpdate {
    RowUpdate {
        set: vec![("name".into(), Some(name.into()))],
        keys: vec![("id".into(), Some(id.into()))],
    }
}

fn insert(id: &str, name: &str) -> RowInsert {
    RowInsert {
        values: vec![
            ("id".into(), Some(id.into())),
            ("name".into(), Some(name.into())),
        ],
    }
}

#[tokio::test]
#[ignore = "requires a live server (RUSTGRID_PG_*)"]
async fn rollback_undoes_every_save_and_commit_keeps_them() {
    let (connection, table) = setup("basic").await;
    let database = &database();
    for commit in [false, true] {
        let transaction = connection
            .begin_transaction(database)
            .await
            .expect("begin")
            .expect("this engine holds transactions");
        let inside = transaction.connection();
        inside
            .update_rows(database, &table, &[rename("1", "amy")])
            .await
            .expect("update");
        inside
            .insert_rows(database, &table, &[insert("3", "cat")])
            .await
            .expect("insert");
        inside
            .delete_rows(database, &table, &[vec![("id".into(), Some("2".into()))]])
            .await
            .expect("delete");
        assert_eq!(rows(&*inside, &table).await, ["1:amy", "3:cat"]);
        assert_eq!(rows(&*connection, &table).await, ["1:ann", "2:bob"]);
        assert!(transaction.is_open());
        if commit {
            transaction.commit().await.expect("commit");
            assert_eq!(rows(&*connection, &table).await, ["1:amy", "3:cat"]);
        } else {
            transaction.rollback().await.expect("rollback");
            assert_eq!(rows(&*connection, &table).await, ["1:ann", "2:bob"]);
        }
        assert!(!transaction.is_open());
    }
}

#[tokio::test]
#[ignore = "requires a live server (RUSTGRID_PG_*)"]
async fn a_failed_save_undoes_only_itself() {
    let (connection, table) = setup("failed").await;
    let database = &database();
    let transaction = connection
        .begin_transaction(database)
        .await
        .unwrap()
        .unwrap();
    let inside = transaction.connection();
    inside
        .update_rows(database, &table, &[rename("1", "amy")])
        .await
        .unwrap();
    inside
        .insert_rows(
            database,
            &table,
            &[insert("9", "new"), insert("2", "duplicate key")],
        )
        .await
        .expect_err("a duplicate key");
    // A read the server rejects must not cost the user their writes either.
    let filter = FilterNode::Condition(FilterCondition {
        value: "x".into(),
        ..FilterCondition::new("no_such_column")
    });
    inside
        .fetch_page(
            database,
            &table,
            PageRequest::new(0, 10).with_filter(vec![filter]),
        )
        .await
        .expect_err("an unknown column");
    assert_eq!(rows(&*inside, &table).await, ["1:amy", "2:bob"]);
    transaction.commit().await.expect("commit");
    assert_eq!(rows(&*connection, &table).await, ["1:amy", "2:bob"]);
}

/// The transaction's session must never be replaced by a fresh one: writes there would commit on
/// their own.
#[tokio::test]
#[ignore = "requires a live server (RUSTGRID_PG_*)"]
async fn a_lost_session_writes_nothing() {
    let (connection, table) = setup("lost").await;
    let database = &database();
    let transaction = connection
        .begin_transaction(database)
        .await
        .unwrap()
        .unwrap();
    let inside = transaction.connection();
    inside
        .update_rows(database, &table, &[rename("1", "amy")])
        .await
        .unwrap();
    let id = inside
        .execute_query(Some(database), "SELECT pg_backend_pid()")
        .await
        .unwrap()
        .rows[0][0]
        .as_edit_value()
        .unwrap();
    connection
        .execute_query(
            Some(database),
            &format!("SELECT pg_terminate_backend({id})"),
        )
        .await
        .expect("end the session");
    for _ in 0..3 {
        inside
            .update_rows(database, &table, &[rename("2", "ben")])
            .await
            .expect_err("the session is gone");
    }
    assert!(!transaction.is_open());
    transaction.commit().await.expect_err("nothing to commit");
    let _ = transaction.rollback().await;
    assert_eq!(rows(&*connection, &table).await, ["1:ann", "2:bob"]);
}

/// A server can end the transaction and keep the session (a MySQL deadlock does).
#[tokio::test]
#[ignore = "requires a live server (RUSTGRID_PG_*)"]
async fn a_transaction_the_server_ended_neither_writes_nor_commits() {
    let (connection, table) = setup("ended").await;
    let database = &database();
    let transaction = connection
        .begin_transaction(database)
        .await
        .unwrap()
        .unwrap();
    let inside = transaction.connection();
    inside
        .update_rows(database, &table, &[rename("1", "amy")])
        .await
        .unwrap();
    inside
        .execute_query(Some(database), "ROLLBACK")
        .await
        .expect("end the transaction behind the driver's back");
    for _ in 0..3 {
        inside
            .update_rows(database, &table, &[rename("2", "ben")])
            .await
            .expect_err("no transaction to write in");
    }
    transaction.commit().await.expect_err("nothing to commit");
    let _ = transaction.rollback().await;
    assert_eq!(rows(&*connection, &table).await, ["1:ann", "2:bob"]);
}
