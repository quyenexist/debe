//! Grid transactions on a temporary SQLite file.

use rustgrid_core::{
    Connection, ConnectionConfig, Driver, DriverId, FilterCondition, FilterNode, PageRequest,
    RowInsert, RowUpdate,
};

fn config(path: &str) -> ConnectionConfig {
    ConnectionConfig {
        driver: DriverId::new("sqlite"),
        host: String::new(),
        port: 0,
        username: String::new(),
        password: None,
        database: Some(path.to_string()),
        options: Default::default(),
        settings: Default::default(),
    }
}

fn database_path(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("rustgrid-tx-{}-{name}.db", std::process::id()))
}

/// A fresh table holding `(1, 'ann')` and `(2, 'bob')`.
async fn setup(name: &str) -> (Box<dyn Connection>, String) {
    let path = database_path(name);
    std::fs::File::create(&path).expect("create the test database file");
    let connection = rustgrid_sqlite::SqliteDriver::new()
        .connect(&config(&path.to_string_lossy()))
        .await
        .expect("connect");
    let table = format!("tx_{name}");
    for sql in [
        format!("DROP TABLE IF EXISTS {table}"),
        format!("CREATE TABLE {table} (id INTEGER PRIMARY KEY, name VARCHAR(20) NOT NULL)"),
        format!("INSERT INTO {table} VALUES (1, 'ann'), (2, 'bob')"),
    ] {
        connection
            .execute_query(Some("main"), &sql)
            .await
            .expect("prepare the table");
    }
    (connection, table)
}

async fn rows(connection: &dyn Connection, table: &str) -> Vec<String> {
    connection
        .fetch_page("main", table, PageRequest::new(0, 100))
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
async fn rollback_undoes_every_save_and_commit_keeps_them() {
    let (connection, table) = setup("basic").await;
    let database = "main";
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
    let _ = std::fs::remove_file(database_path("basic"));
}

#[tokio::test]
async fn a_failed_save_undoes_only_itself() {
    let (connection, table) = setup("failed").await;
    let database = "main";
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
    let _ = inside
        .fetch_page(
            database,
            &table,
            PageRequest::new(0, 10).with_filter(vec![FilterNode::Condition(FilterCondition {
                value: "x".into(),
                ..FilterCondition::new("no_such_column")
            })]),
        )
        .await;
    assert_eq!(rows(&*inside, &table).await, ["1:amy", "2:bob"]);
    transaction.commit().await.expect("commit");
    assert_eq!(rows(&*connection, &table).await, ["1:amy", "2:bob"]);
    let _ = std::fs::remove_file(database_path("failed"));
}
