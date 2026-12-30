use rustgrid_config::ConfigStore;
use rustgrid_core::ConnectionProfile;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdout, Command, Stdio},
};

const BIN: &str = env!("CARGO_BIN_EXE_rustgrid-mcp");

struct Client {
    child: Child,
    reader: BufReader<ChildStdout>,
    root: std::sync::Arc<tempfile::TempDir>,
    id: u32,
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Client {
    fn new(port: u16, password: &str) -> Self {
        let root = tempfile::tempdir().unwrap();
        let store = ConfigStore::with_root(root.path());
        let mut p = ConnectionProfile {
            id: "demo".into(),
            name: "Fixture".into(),
            driver: "mysql".into(),
            host: "127.0.0.1".into(),
            port,
            username: "reader".into(),
            database: Some("fixture".into()),
            options: Default::default(),
            settings: Default::default(),
        };
        p.settings.tls.mode = rustgrid_core::TlsMode::Required;
        p.settings.init_sql = "INTENTIONALLY INVALID".into();
        let mut other = p.clone();
        other.id = "other".into();
        other.driver = "sqlite".into();
        store.save_profiles(&[p, other]).unwrap();
        store
            .save_secrets(&[("demo".into(), password.into())].into())
            .unwrap();
        Self::start(std::sync::Arc::new(root))
    }
    fn start(root: std::sync::Arc<tempfile::TempDir>) -> Self {
        let mut child = Command::new(BIN)
            .env("RUSTGRID_CONFIG_DIR", root.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let reader = BufReader::new(child.stdout.take().unwrap());
        let mut c = Self {
            child,
            reader,
            root,
            id: 0,
        };
        c.rpc("initialize",json!({"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}));
        writeln!(
            c.child.stdin.as_mut().unwrap(),
            "{}",
            json!({"jsonrpc":"2.0","method":"notifications/initialized"})
        )
        .unwrap();
        c
    }

    fn assert_yaml(&self, script: &str, input: &str) {
        if std::env::var_os("RG_TEST_ASSERTIONS").is_none() {
            return;
        }
        let result = Command::new("uv")
            .args(["run", "--script", script, input])
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .env("RUSTGRID_CONFIG_DIR", self.root.path())
            .env("RUSTGRID_MCP_BIN", BIN)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        print!("{}", String::from_utf8_lossy(&result.stdout));
    }

    fn admin(&self, cmd: &str, id: &str) -> bool {
        Command::new(BIN)
            .env("RUSTGRID_CONFIG_DIR", self.root.path())
            .args([cmd, id])
            .output()
            .unwrap()
            .status
            .success()
    }

    fn rpc(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        writeln!(
            self.child.stdin.as_mut().unwrap(),
            "{}",
            json!({"jsonrpc":"2.0","id":self.id,"method":method,"params":params})
        )
        .unwrap();
        let mut line = String::new();
        self.reader.read_line(&mut line).unwrap();
        let v: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v["id"], self.id);
        assert!(v.get("error").is_none(), "{v}");
        v["result"].clone()
    }

    fn call(&mut self, name: &str, args: Value) -> Value {
        self.rpc("tools/call", json!({"name":name,"arguments":args}))
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let v = self.call(name, args);
        assert_ne!(v["isError"], true, "{name}: {v}");
        serde_json::from_str(v["content"][0]["text"].as_str().unwrap()).unwrap()
    }
}

#[test]
fn discovery_and_revocation() {
    let mut c = Client::new(1, "fixture-only");
    assert_eq!(
        c.rpc("tools/list", json!({}))["tools"]
            .as_array()
            .unwrap()
            .len(),
        12
    );
    assert_eq!(
        c.ok("list_connections", json!({})),
        json!({"connections":[]})
    );
    assert!(!c.admin("--allow", "other"));
    assert!(c.admin("--allow", "demo"));
    assert_eq!(
        c.ok("list_connections", json!({})),
        json!({"connections":[{"id":"demo","name":"Fixture","driver":"mysql"}]})
    );
    for tool in ["open_in_editor", "get_context"] {
        let args = if tool == "open_in_editor" {
            json!({"connection_id":"demo","sql":"SELECT 1"})
        } else {
            json!({"connection_id":"demo","kind":"selected_rows"})
        };
        assert_eq!(c.call(tool, args)["isError"], true);
    }
    assert!(c.admin("--revoke", "demo"));
    assert_eq!(
        c.ok("list_connections", json!({})),
        json!({"connections":[]})
    );
    assert_eq!(
        c.call("list_databases", json!({"connection_id":"demo"}))["isError"],
        true
    );
}

#[test]
#[ignore = "Requires disposable MySQL fixture documented in docs/MCP-V1.md"]
fn mysql_stdio() {
    let port = std::env::var("RG_TEST_PORT").unwrap().parse().unwrap();
    let mut c = Client::new(port, &std::env::var("RG_TEST_PASSWORD").unwrap());
    assert!(c.admin("--allow", "demo"));
    c.assert_yaml("tools/db-assert/run.py", "tools/db-assert/mysql.yaml");
    c.ok("list_databases", json!({"connection_id":"demo"}));
    c.ok(
        "list_tables",
        json!({"connection_id":"demo","database":"fixture"}),
    );
    for name in ["describe_table", "get_ddl", "preview_table"] {
        let result = c.ok(
            name,
            json!({"connection_id":"demo","database":"fixture","table":"sample"}),
        );
        assert!(!result["rows"].as_array().unwrap().is_empty());
    }
    let q = json!({"connection_id":"demo","sql":"SELECT id, label, JSON_UNQUOTE(JSON_EXTRACT(doc, '$.ok')) FROM sample"});
    c.ok("explain_query", q.clone());
    assert_eq!(c.ok("query", q)["rows"], json!([[1, "hello", "true"]]));
    let result=c.ok("query",json!({"connection_id":"demo","sql":"WITH RECURSIVE x AS (SELECT 1 AS n UNION ALL SELECT n+1 FROM x WHERE n<250) SELECT n FROM x"}));
    assert_eq!(result["rows"].as_array().unwrap().len(), 200);
    assert_eq!(result["truncated"], true);
    for sql in [
        "UPDATE sample SET label='changed'",
        "DELETE FROM sample",
        "SELECT 1; SELECT 2",
        "SET SESSION TRANSACTION READ WRITE",
    ] {
        assert_eq!(
            c.call("query", json!({"connection_id":"demo","sql":sql}))["isError"],
            true
        );
    }
}

#[tokio::test]
#[ignore = "Requires disposable MySQL fixture documented in docs/MCP-V1.md"]
async fn server_session_is_read_only() {
    use rustgrid_core::{CellValue, ConnectionConfig};
    use rustgrid_mysql::MysqlConnection;
    let mut config = ConnectionConfig {
        driver: "mysql".into(),
        host: "127.0.0.1".into(),
        port: std::env::var("RG_TEST_PORT").unwrap().parse().unwrap(),
        username: "reader".into(),
        password: Some(std::env::var("RG_TEST_PASSWORD").unwrap()),
        database: Some("fixture".into()),
        options: Default::default(),
        settings: Default::default(),
    };
    config.settings.tls.mode = rustgrid_core::TlsMode::Required;
    let mut observed = false;
    MysqlConnection::read_stream(
        config,
        "SELECT @@session.transaction_read_only".into(),
        |_, row| {
            observed = matches!(
                row.first(),
                Some(CellValue::Int(1) | CellValue::Uint(1) | CellValue::Bool(true))
            );
            false
        },
    )
    .await
    .unwrap();
    assert!(observed);
}

#[test]
#[ignore = "Requires local Redis and PostgreSQL fixtures"]
fn postgres_and_redis_stdio() {
    let password = std::env::var("RG_TEST_PASSWORD").unwrap();
    let mut c = Client::new(1, &password);
    let store = ConfigStore::with_root(c.root.path());
    let mut p = store.load_profiles().unwrap().remove(0);
    p.settings.tls.mode = rustgrid_core::TlsMode::Disabled;
    p.driver = "postgresql".into();
    p.port = std::env::var("RG_PG_PORT").unwrap().parse().unwrap();
    let mut redis = p.clone();
    redis.id = "cache".into();
    redis.driver = "redis".into();
    redis.username.clear();
    redis.port = std::env::var("RG_REDIS_PORT").unwrap().parse().unwrap();
    redis.database = Some("db0".into());
    store.save_profiles(&[p, redis]).unwrap();
    store
        .save_secrets(
            &["demo", "cache"]
                .into_iter()
                .map(|id| (id.into(), password.clone()))
                .collect(),
        )
        .unwrap();
    assert!(c.admin("--allow", "demo") && c.admin("--allow", "cache"));
    c.assert_yaml("tools/db-assert/run.py", "tools/db-assert/example.yaml");
    c.assert_yaml("tools/db-assert/flow.py", "checkout");
    c.ok("list_databases", json!({"connection_id":"demo"}));
    c.ok(
        "list_tables",
        json!({"connection_id":"demo","database":"fixture"}),
    );
    let table = json!({"connection_id":"demo","database":"fixture","table":"public.sample"});
    for name in ["describe_table", "preview_table", "get_ddl"] {
        c.ok(name, table.clone());
    }
    let q = json!({"connection_id":"demo","sql":"SELECT label FROM sample"});
    c.ok("explain_query", q.clone());
    assert_eq!(c.ok("query", q)["rows"][0][0], "hello");
    let pid = json!({"connection_id":"demo","sql":"SELECT pg_backend_pid()"});
    // A pool can alternate backends. Six sequential reads must reuse one of its five sessions.
    let ids: std::collections::BTreeSet<_> = (0..6)
        .map(|_| c.ok("query", pid.clone())["rows"][0][0].as_i64().unwrap())
        .collect();
    assert!(ids.len() <= 5);
    #[cfg(unix)]
    {
        let mut second = Client::start(c.root.clone());
        let second_ids: std::collections::BTreeSet<_> = (0..6)
            .map(|_| {
                second.ok("query", pid.clone())["rows"][0][0]
                    .as_i64()
                    .unwrap()
            })
            .collect();
        assert!(
            !second_ids.is_disjoint(&ids),
            "MCP clients did not reuse the same PostgreSQL backend"
        );
        assert!(c.admin("--revoke", "demo"));
        assert_eq!(second.call("query", pid.clone())["isError"], true);
        assert!(c.admin("--allow", "demo"));
    }
    for sql in [
        "UPDATE sample SET label='changed'",
        "SELECT pg_sleep(1)",
        "SELECT 1; DROP TABLE sample",
    ] {
        assert_eq!(
            c.call("query", json!({"connection_id":"demo","sql":sql}))["isError"],
            true
        );
    }
    assert_eq!(
        c.ok(
            "redis_get",
            json!({"connection_id":"cache","key":"test:one"})
        )["value"],
        "test-value"
    );
    assert_eq!(
        c.ok(
            "redis_scan",
            json!({"connection_id":"cache","pattern":"test:*"})
        )["keys"],
        json!(["test:one"])
    );
    assert_eq!(
        c.call("query", json!({"connection_id":"cache","sql":"SELECT 1"}))["isError"],
        true
    );
    let log = std::fs::read_to_string(store.root().join("mcp-audit.jsonl")).unwrap();
    assert!(log.contains("redis_get") && log.contains("\"ok\":false"));
    for secret in [
        password.as_str(),
        "test:one",
        "test-value",
        "SELECT",
        "hello",
    ] {
        assert!(!log.contains(secret));
    }
}

#[test]
#[ignore = "needs an SSH server; see rustgrid-tunnel/tests/live_ssh_host_key.rs"]
fn an_untrusted_ssh_server_is_refused_with_its_key() {
    let port: u16 = std::env::var("RUSTGRID_SSH_PORT")
        .unwrap_or_else(|_| "2222".into())
        .parse()
        .unwrap();
    let mut client = Client::new(1, "unused");
    let store = ConfigStore::with_root(client.root.path());
    let mut profiles = store.load_profiles().unwrap();
    profiles[0].settings.tunnel = vec![rustgrid_core::TunnelLayer {
        host: "127.0.0.1".into(),
        port,
        username: "tester".into(),
        password: std::env::var("RUSTGRID_SSH_PASSWORD").expect("RUSTGRID_SSH_PASSWORD"),
        ..rustgrid_core::TunnelLayer::new(rustgrid_core::TunnelKind::Ssh)
    }];
    store.save_profiles(&profiles).unwrap();
    assert!(client.admin("--allow", "demo"));

    let host = format!("127.0.0.1:{port}");
    let arguments = json!({"connection_id":"demo"});
    let refused = client.call("list_databases", arguments.clone()).to_string();
    assert!(
        refused.contains(&format!("SSH host key of {host} is not trusted: ssh-")),
        "{refused}"
    );

    // Trusting it in the app reaches this running server: now only the database is missing.
    let words: Vec<_> = refused.split_whitespace().collect();
    let at = words.iter().position(|word| *word == "trusted:").unwrap();
    let key = rustgrid_core::SshHostKey {
        algorithm: words[at + 1].to_string(),
        fingerprint: words[at + 2].trim_end_matches('.').to_string(),
    };
    store.trust_ssh_host_key(&host, &key).unwrap();
    let trusted = client.call("list_databases", arguments).to_string();
    assert!(!trusted.contains("SSH host key"), "{trusted}");
    assert!(trusted.contains("Database read failed"), "{trusted}");
}
