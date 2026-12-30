//! Shared read-only request path for standalone stdio and desktop-hosted sessions.
#[cfg(unix)]
pub mod bridge;
mod policy;
pub mod profiles;
use profiles::Reply;
use rustgrid_config::ConfigStore;
use rustgrid_core::{CellValue, Connection, ConnectionConfig};
use rustgrid_mysql::MysqlConnection;
use rustgrid_postgresql::{PostgresConnection, PostgresDriver};
use rustgrid_redis::RedisConnection;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::OpenOptions,
    io::Write,
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};
use tokio::sync::{Mutex, Semaphore};

#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    ListConnections,
    ListDatabases,
    ListTables,
    DescribeTable,
    GetDdl,
    PreviewTable,
    Query,
    ExplainQuery,
    RedisGet,
    RedisScan,
    OpenInEditor,
    GetContext,
}
#[derive(Serialize, Deserialize)]
pub struct Request {
    pub tool: Tool,
    pub id: String,
    pub database: Option<String>,
    pub input: String,
}

impl Request {
    fn is_gui(&self) -> bool {
        matches!(self.tool, Tool::OpenInEditor | Tool::GetContext)
    }
}
#[cfg(not(unix))]
impl Backend {
    pub async fn dispatch(self: &Arc<Self>, req: Request) -> Reply<String> {
        self.handle(req).await
    }
}
const FAIL: &str = "Database read failed. Check credentials, permissions, database and input.";
const MAX_BYTES: usize = 1_000_000;
fn cell(c: CellValue) -> Value {
    match c {
        CellValue::Null => Value::Null,
        CellValue::Bool(v) => json!(v),
        CellValue::Int(v) => json!(v),
        CellValue::Uint(v) => json!(v),
        CellValue::Float(v) => json!(v),
        CellValue::Text(v) => Value::String(v),
        CellValue::Bytes(b) => json!({"binary_bytes":b.len()}),
        CellValue::Geometry { wkt, srid } => json!({"wkt":wkt,"srid":srid}),
    }
}

enum Reader {
    My(MysqlConnection),
    Pg(PostgresConnection),
    Redis(RedisConnection),
}
struct Entry {
    id: String,
    config: ConnectionConfig,
    last: Instant,
    reader: Arc<tokio::sync::OnceCell<Reader>>,
}
pub struct Backend {
    cache: Mutex<Vec<Entry>>,
    slots: Semaphore,
}
impl Default for Backend {
    fn default() -> Self {
        Self {
            cache: Mutex::new(Vec::new()),
            slots: Semaphore::new(4),
        }
    }
}

fn audit(req: &Request, ok: bool, elapsed: Duration) -> Reply<()> {
    let store = ConfigStore::new().map_err(|_| "No config")?;
    std::fs::create_dir_all(store.root()).map_err(|_| "No config directory")?;
    let mut opts = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    // Only log a known ID. Never persist SQL, keys, results or arbitrary caller input.
    let known = store
        .load_profiles()
        .unwrap_or_default()
        .into_iter()
        .any(|p| p.id == req.id);
    let record = json!({"unix_ms":SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_millis(),
        "tool":req.tool,"profile_id":known.then_some(&req.id),"ok":ok,"elapsed_ms":elapsed.as_millis()});
    let mut file = opts
        .create(true)
        .append(true)
        .open(store.root().join("mcp-audit.jsonl"))
        .map_err(|_| "Cannot open audit log")?;
    file.write_all(format!("{record}\n").as_bytes())
        .map_err(|_| "Cannot write audit log".into())
}

impl Backend {
    pub async fn handle(&self, req: Request) -> Reply<String> {
        let start = Instant::now();
        let result = match self.slots.try_acquire() {
            Ok(_slot) => tokio::time::timeout(Duration::from_secs(20), self.execute(&req))
                .await
                .unwrap_or_else(|_| Err("Database request timed out".into())),
            Err(_) => Err("Busy, retry later".into()),
        };
        audit(&req, result.is_ok(), start.elapsed())?;
        result
    }

    async fn reader(
        &self,
        id: &str,
        cfg: &ConnectionConfig,
    ) -> Reply<Arc<tokio::sync::OnceCell<Reader>>> {
        let mut cache = self.cache.lock().await;
        cache.retain(|e| e.last.elapsed() < Duration::from_secs(60));
        let slot = if let Some(entry) = cache.iter_mut().find(|e| e.id == id && &e.config == cfg) {
            entry.last = Instant::now();
            entry.reader.clone()
        } else {
            if cache.len() >= 8 {
                cache.sort_by_key(|e| e.last);
                cache.remove(0);
            }
            let reader = Arc::new(tokio::sync::OnceCell::new());
            cache.push(Entry {
                id: id.into(),
                config: cfg.clone(),
                last: Instant::now(),
                reader: reader.clone(),
            });
            reader
        };
        drop(cache);
        slot.get_or_try_init(|| async {
            match cfg.driver.as_str() {
                "mysql" => MysqlConnection::open_reader(&mut cfg.clone())
                    .await
                    .map(Reader::My),
                "postgresql" => PostgresDriver::open(cfg).await.map(Reader::Pg),
                "redis" => RedisConnection::open(cfg).await.map(Reader::Redis),
                _ => unreachable!(),
            }
        })
        .await
        .map_err(|error| match error {
            // Nobody can answer a trust question here, and a bare failure would hide the cause.
            rustgrid_core::Error::SshHostKey(issue) => {
                format!("{issue}. Open this connection in the desktop app to review the key")
            }
            _ => FAIL.to_string(),
        })?;
        Ok(slot)
    }

    async fn execute(&self, r: &Request) -> Reply<String> {
        use Tool::*;
        if r.is_gui() {
            return Err("Open the RustGrid desktop build with local IPC support".into());
        }
        if matches!(r.tool, ListConnections) {
            return profiles::list();
        }
        if let Some(name) = &r.database {
            policy::ident(name)?;
        }
        let cfg = profiles::resolve(&r.id, r.database.clone())?;
        let pg = cfg.driver.as_str() == "postgresql";
        let redis = cfg.driver.as_str() == "redis";
        if matches!(r.tool, RedisGet | RedisScan) != redis && !matches!(r.tool, ListDatabases) {
            return Err("Tool not available for this database engine".into());
        }
        let arg = &r.input;
        if arg.len() > 16384 {
            return Err("Input too large".into());
        }
        if matches!(r.tool, Query | ExplainQuery) {
            policy::check(arg, pg)?;
        }
        let slot = self.reader(&r.id, &cfg).await?;
        let reader = slot.get().expect("initialized reader");
        let db = cfg.database.as_deref();
        if let Reader::Redis(conn) = reader {
            return match r.tool {
                RedisGet => {
                    let mut value = conn.read_string(db, arg).await.map_err(|_| FAIL)?;
                    let truncated = value.as_ref().is_some_and(|s| s.len() > 131072);
                    if let Some(v) = &mut value {
                        v.truncate(v.floor_char_boundary(131072.min(v.len())));
                    }
                    limited(json!({"value":value,"truncated":truncated}))
                }
                RedisScan => {
                    let mut keys = conn.matching_keys(db, arg, 201).await.map_err(|_| FAIL)?;
                    let truncated = keys.len() > 200;
                    keys.truncate(200);
                    limited(json!({"keys":keys,"truncated":truncated}))
                }
                ListDatabases => {
                    limited(json!({"databases":conn.list_databases().await.map_err(|_|FAIL)?}))
                }
                _ => unreachable!(),
            };
        }
        let sql=match r.tool{
            Query=>arg.clone(),
            ExplainQuery=>format!("EXPLAIN {arg}"),
            ListDatabases if pg=>"SELECT datname FROM pg_catalog.pg_database WHERE datallowconn ORDER BY datname".into(),
            ListDatabases=>"SHOW DATABASES".into(),
            ListTables if pg=>"SELECT table_schema, table_name, table_type FROM information_schema.tables WHERE table_schema NOT IN ('pg_catalog','information_schema') ORDER BY 1,2".into(),
            ListTables=>"SHOW FULL TABLES".into(),
            DescribeTable|GetDdl|PreviewTable=>{
                policy::ident(arg)?;
                if let Reader::Pg(conn)=reader {
                    let db=db.unwrap_or("postgres");
                    match r.tool{
                        DescribeTable=>return limited(json!({"columns":conn.columns(db,arg).await.map_err(|_|FAIL)?})),
                        GetDdl=>return limited(json!({"ddl":conn.object_ddl(db,arg,false).await.map_err(|_|FAIL)?.ok_or("DDL unavailable")?})),
                        _=>{
                            let parts=arg.splitn(2,'.').map(|p|format!("\"{}\"",p.replace('"',"\"\""))).collect::<Vec<_>>();
                            format!("SELECT * FROM {} LIMIT 10",parts.join("."))
                        }
                    }
                }else{
                    let name=policy::ident(arg)?;
                    match r.tool{
                        DescribeTable=>format!("SHOW FULL COLUMNS FROM {name}"),
                        GetDdl=>format!("SHOW CREATE TABLE {name}"),
                        _=>format!("SELECT * FROM {name} LIMIT 10"),
                    }
                }
            }
            _=>unreachable!(),
        };
        let mut columns = vec![];
        let mut rows = vec![];
        let mut left = MAX_BYTES - 128;
        let mut truncated = false;
        let consume = |cols: &[rustgrid_core::ColumnInfo], values: Vec<CellValue>| {
            if rows.is_empty() {
                columns = cols.iter().map(|c| c.name.clone()).collect();
                left = left.saturating_sub(json!(columns).to_string().len());
            }
            if rows.len() == 200 {
                truncated = true;
                return false;
            }
            let row = Value::Array(values.into_iter().map(cell).collect());
            let size = row.to_string().len() + 1;
            if size > left {
                truncated = true;
                return false;
            }
            left -= size;
            rows.push(row);
            true
        };
        match reader {
            Reader::My(conn) => conn.stream_prepared(sql, consume).await,
            Reader::Pg(conn) => conn.stream_read(sql, consume).await,
            _ => unreachable!(),
        }
        .map_err(|_| FAIL)?;
        limited(json!({"columns":columns,"rows":rows,"truncated":truncated}))
    }
}
fn limited(v: Value) -> Reply<String> {
    let s = v.to_string();
    if s.len() > MAX_BYTES {
        return Err("Result exceeds 1 MB".into());
    }
    Ok(s)
}
