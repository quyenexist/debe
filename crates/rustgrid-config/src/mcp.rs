//! Local policy shared by the desktop app and the stdio server. Never exported with a profile.
use crate::{ConfigResult, ConfigStore};
use rustgrid_core::ConnectionProfile;
use std::{collections::BTreeSet, fs, io::ErrorKind};

const POLICY: &str = "mcp-allowed.json";

pub fn supported(p: &ConnectionProfile) -> bool {
    matches!(p.driver.as_str(), "postgresql" | "redis")
        || p.driver.as_str() == "mysql"
            && p.options
                .get("mysql.compatibility")
                .is_none_or(|v| v != "starrocks")
}

impl ConfigStore {
    pub fn mcp_allowed(&self) -> ConfigResult<BTreeSet<String>> {
        match fs::read(self.root().join(POLICY)) {
            Ok(data) => Ok(serde_json::from_slice(&data)?),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(BTreeSet::new()),
            Err(e) => Err(e.into()),
        }
    }

    /// Serialize writers across GUI and CLI. Atomic replacement keeps concurrent readers
    /// on a complete snapshot, including when a write fails.
    pub fn set_mcp_access(&self, id: &str, enable: bool) -> ConfigResult<()> {
        let lock = fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.root().join("mcp-allowed.lock"))?;
        lock.lock()?;
        let mut ids = self.mcp_allowed()?;
        if enable {
            if !self
                .load_profiles()?
                .iter()
                .any(|p| p.id == id && supported(p))
            {
                return Err(
                    std::io::Error::new(ErrorKind::InvalidInput, "Unsupported profile").into(),
                );
            }
            ids.insert(id.to_owned());
        } else if !ids.remove(id) {
            return Ok(());
        }
        let mut file = tempfile::NamedTempFile::new_in(self.root())?;
        serde_json::to_writer(&mut file, &ids)?;
        file.as_file().sync_all()?;
        file.persist(self.root().join(POLICY))
            .map_err(|e| e.error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_writers_preserve_other_grants() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::with_root(dir.path());
        let profiles:Vec<ConnectionProfile>=(0..8).map(|n|serde_json::from_value(serde_json::json!({
            "name":"fixture","id":n.to_string(),"driver":"mysql","username":"user","port":3306,"host":"localhost"
        })).unwrap()).collect();
        store.save_profiles(&profiles).unwrap();
        assert!(store.mcp_allowed().unwrap().is_empty());
        std::thread::scope(|s| {
            for p in &profiles {
                s.spawn(|| store.set_mcp_access(&p.id, true).unwrap());
            }
        });
        assert_eq!(store.mcp_allowed().unwrap().len(), 8);
        store.set_mcp_access("1", false).unwrap();
        assert_eq!(store.mcp_allowed().unwrap().len(), 7);
        assert!(store.set_mcp_access("unknown", true).is_err());
    }

    #[test]
    fn corrupt_policy_is_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::with_root(dir.path());
        let path = dir.path().join(POLICY);
        fs::write(&path, b"{").unwrap();
        assert!(store.mcp_allowed().is_err());
        assert!(store.set_mcp_access("id", false).is_err());
        assert_eq!(fs::read(path).unwrap(), b"{");
    }
}
