use rustgrid_config::ConfigStore;
use rustgrid_core::{ConnectionConfig, ConnectionProfile};
use std::{collections::BTreeSet, fs, io::ErrorKind};

pub type Reply<T> = Result<T, String>;
const POLICY: &str = "mcp-allowed.json";

fn store() -> Reply<ConfigStore> {
    ConfigStore::new().map_err(|_| "RustGrid directory unavailable".into())
}

fn allowed(store: &ConfigStore) -> Reply<BTreeSet<String>> {
    match fs::read(store.root().join(POLICY)) {
        Ok(data) => serde_json::from_slice(&data).map_err(|_| "Invalid mcp-allowed.json".into()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(_) => Err("Cannot read MCP policy".into()),
    }
}

fn mysql(store: &ConfigStore) -> Reply<Vec<ConnectionProfile>> {
    let mut profiles = store
        .load_profiles()
        .map_err(|_| "Cannot read RustGrid profiles")?;
    profiles.retain(|p| {
        p.driver.as_str() == "mysql"
            && p.options
                .get("mysql.compatibility")
                .is_none_or(|v| v != "starrocks")
    });
    Ok(profiles)
}

pub fn list() -> Reply<String> {
    let store = store()?;
    let ids = allowed(&store)?;
    let profiles: Vec<_> = mysql(&store)?
        .into_iter()
        .filter(|p| ids.contains(&p.id))
        .map(|p| serde_json::json!({"id":p.id,"name":p.name}))
        .collect();
    Ok(serde_json::json!({"connections":profiles}).to_string())
}

pub fn resolve(id: &str, database: Option<String>) -> Reply<ConnectionConfig> {
    let store = store()?;
    let denied = "MySQL profile unavailable or not enabled";
    if !allowed(&store)?.contains(id) {
        return Err(denied.into());
    }
    let p = mysql(&store)?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or(denied)?;
    let password = store
        .load_secrets()
        .map_err(|_| "Cannot load saved credentials")?
        .remove(id)
        .ok_or("Save the MySQL password in RustGrid first")?;
    let mut settings = p.settings;
    settings.query_timeout = Some(
        settings
            .query_timeout
            .filter(|v| *v > 0)
            .unwrap_or(15)
            .min(15),
    );
    Ok(ConnectionConfig {
        driver: p.driver,
        host: p.host,
        port: p.port,
        username: p.username,
        database: database.or(p.database),
        password: Some(password),
        options: p.options,
        settings,
    })
}

// Local administration only. These actions are never exposed as MCP tools.
pub fn admin(args: &[String]) -> Reply<()> {
    let store = store()?;
    let mut ids = allowed(&store)?;
    match args {
        [cmd] if cmd == "--profiles" => {
            println!("RustGrid directory: {}", store.root().display());
            for p in mysql(&store)? {
                println!(
                    "{}\t{}\t{:?}",
                    if ids.contains(&p.id) {
                        "enabled"
                    } else {
                        "disabled"
                    },
                    p.id,
                    p.name
                );
            }
            return Ok(());
        }
        [cmd, id] if cmd == "--allow" => {
            if !mysql(&store)?.iter().any(|p| p.id == *id) {
                return Err("Unknown MySQL profile ID".into());
            }
            ids.insert(id.clone());
        }
        [cmd, id] if cmd == "--revoke" => {
            ids.remove(id);
        }
        _ => return Err("Usage: rustgrid-mcp [--profiles | --allow ID | --revoke ID]".into()),
    }
    fs::write(
        store.root().join(POLICY),
        serde_json::json!(ids).to_string(),
    )
    .map_err(|_| "Cannot save MCP policy".into())
}
