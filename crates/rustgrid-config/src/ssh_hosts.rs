//! The SSH host keys the user trusts: `ssh-hosts.json`. Fingerprints are public, so nothing here
//! is encrypted.
//!
//! The file is read again for every SSH handshake, so a key trusted in the app applies to a running
//! MCP server at once. A damaged file is an error rather than an empty list: treating it as empty
//! would present a changed key as a new server.

use std::collections::BTreeMap;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;

use rustgrid_core::{SshHostKey, set_ssh_host_key_lookup};
use serde::{Deserialize, Serialize};

use crate::{ConfigResult, ConfigStore};

const HOSTS_FILE: &str = "ssh-hosts.json";
const HOSTS_LOCK: &str = "ssh-hosts.lock";
const HOSTS_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct HostsFile {
    version: u32,
    hosts: BTreeMap<String, SshHostKey>,
}

impl ConfigStore {
    pub fn ssh_hosts_path(&self) -> PathBuf {
        self.root().join(HOSTS_FILE)
    }

    fn ssh_hosts(&self) -> ConfigResult<BTreeMap<String, SshHostKey>> {
        match fs::read(self.ssh_hosts_path()) {
            Ok(data) => Ok(serde_json::from_slice::<HostsFile>(&data)?.hosts),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(error) => Err(error.into()),
        }
    }

    /// The key trusted for `host` (see `SshHostKeyIssue::host`).
    pub fn ssh_host_key(&self, host: &str) -> ConfigResult<Option<SshHostKey>> {
        Ok(self.ssh_hosts()?.remove(host))
    }

    /// Trust `key` for `host`, replacing any earlier one. The lock and the atomic replacement keep
    /// readers and writers in other processes on a complete file.
    pub fn trust_ssh_host_key(&self, host: &str, key: &SshHostKey) -> ConfigResult<()> {
        fs::create_dir_all(self.root())?;
        let lock = fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.root().join(HOSTS_LOCK))?;
        lock.lock()?;
        let mut hosts = self.ssh_hosts()?;
        hosts.insert(host.to_string(), key.clone());
        let mut file = tempfile::NamedTempFile::new_in(self.root())?;
        file.write_all(&serde_json::to_vec_pretty(&HostsFile {
            version: HOSTS_VERSION,
            hosts,
        })?)?;
        file.persist(self.ssh_hosts_path())
            .map_err(|error| error.error)?;
        Ok(())
    }
}

/// Let SSH tunnels opened by this process use the user's trusted host keys. Until it is called
/// every SSH server is unknown and refused. The store is resolved per lookup, so it follows a moved
/// data directory.
pub fn install_ssh_host_key_lookup() {
    set_ssh_host_key_lookup(|host| {
        let store = ConfigStore::new().map_err(|error| error.to_string())?;
        store
            .ssh_host_key(host)
            .map_err(|error| format!("{}: {error}", store.ssh_hosts_path().display()))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(fingerprint: &str) -> SshHostKey {
        SshHostKey {
            algorithm: "ssh-ed25519".into(),
            fingerprint: fingerprint.into(),
        }
    }

    #[test]
    fn trusted_keys_round_trip_and_are_replaced_per_host() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::with_root(dir.path().join("new"));
        assert_eq!(store.ssh_host_key("a:22").unwrap(), None);
        store.trust_ssh_host_key("a:22", &key("SHA256:1")).unwrap();
        store.trust_ssh_host_key("b:22", &key("SHA256:2")).unwrap();
        store.trust_ssh_host_key("a:22", &key("SHA256:3")).unwrap();
        assert_eq!(store.ssh_host_key("a:22").unwrap(), Some(key("SHA256:3")));
        assert_eq!(store.ssh_host_key("b:22").unwrap(), Some(key("SHA256:2")));
        assert_eq!(store.ssh_host_key("a:2222").unwrap(), None);
    }

    #[test]
    fn a_damaged_file_is_an_error_and_is_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::with_root(dir.path());
        fs::write(store.ssh_hosts_path(), "{").unwrap();
        assert!(store.ssh_host_key("a:22").is_err());
        assert!(store.trust_ssh_host_key("a:22", &key("SHA256:1")).is_err());
        assert_eq!(fs::read_to_string(store.ssh_hosts_path()).unwrap(), "{");
    }
}
