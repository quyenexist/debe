use rustgrid_config::ConfigStore;
use rustgrid_core::{ConnectionConfig, ConnectionProfile};
use std::collections::BTreeSet;

pub type Reply<T> = Result<T, String>;

fn store() -> Reply<ConfigStore> {
    ConfigStore::new().map_err(|_| "RustGrid directory unavailable".into())
}

fn allowed(store: &ConfigStore) -> Reply<BTreeSet<String>> {
    store
        .mcp_allowed()
        .map_err(|_| "Cannot read MCP policy".into())
}

fn supported(store: &ConfigStore) -> Reply<Vec<ConnectionProfile>> {
    let mut profiles = store
        .load_profiles()
        .map_err(|_| "Cannot read RustGrid profiles")?;
    profiles.retain(rustgrid_config::mcp::supported);
    Ok(profiles)
}

pub fn list() -> Reply<String> {
    let store = store()?;
    let ids = allowed(&store)?;
    let profiles: Vec<_> = supported(&store)?
        .into_iter()
        .filter(|p| ids.contains(&p.id))
        .map(|p| serde_json::json!({"id":p.id,"name":p.name,"driver":p.driver.as_str()}))
        .collect();
    Ok(serde_json::json!({"connections":profiles}).to_string())
}

pub fn resolve(id: &str, database: Option<String>) -> Reply<ConnectionConfig> {
    let store = store()?;
    let denied = "Database profile unavailable or not enabled";
    if !allowed(&store)?.contains(id) {
        return Err(denied.into());
    }
    let p = supported(&store)?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or(denied)?;
    let password = store
        .load_secrets()
        .map_err(|_| "Cannot load saved credentials")?
        .remove(id)
        .ok_or("Save the password in RustGrid first")?;
    let mut settings = p.settings;
    settings.init_sql.clear();
    settings.read_only = true;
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

    match args {
        [cmd] if cmd == "--profiles" => {
            let ids = allowed(&store)?;
            println!("RustGrid directory: {}", store.root().display());
            for p in supported(&store)? {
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
            Ok(())
        }
        [cmd, id] if cmd == "--allow" || cmd == "--revoke" => store
            .set_mcp_access(id, cmd == "--allow")
            .map_err(|e| e.to_string()),
        _ => Err("Usage: rustgrid-mcp [--profiles | --allow ID | --revoke ID]".into()),
    }
}
