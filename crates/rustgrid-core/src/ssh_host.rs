//! SSH host key trust: the model shared by the tunnel (which checks), the configuration store
//! (which remembers) and the app (which asks).
//!
//! The tunnel runs inside a driver, far from any user interface, so it only looks keys up here and
//! fails with [`Error::SshHostKey`](crate::Error::SshHostKey). Without an installed lookup every
//! host is unknown: a process that never set one up cannot connect through SSH by accident.

use std::fmt;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// A server's public host key, identified the way OpenSSH prints it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SshHostKey {
    /// The key type, for example `ssh-ed25519`.
    pub algorithm: String,
    /// `SHA256:<base64>`, as `ssh-keygen -l` shows it.
    pub fingerprint: String,
}

impl fmt::Display for SshHostKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.algorithm, self.fingerprint)
    }
}

/// Why an SSH server was refused before any credential was sent to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshHostKeyIssue {
    /// `host:port`. A server reached through other tunnel layers is prefixed with their addresses
    /// (`bastion:22 > 10.0.0.5:22`): the same private address behind two bastions is two servers.
    pub host: String,
    /// The key the server presented.
    pub offered: SshHostKey,
    /// The key trusted earlier; `None` when this server was never seen.
    pub trusted: Option<SshHostKey>,
}

impl fmt::Display for SshHostKeyIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.trusted {
            None => write!(
                f,
                "SSH host key of {} is not trusted: {}",
                self.host, self.offered
            ),
            Some(trusted) => write!(
                f,
                "SSH host key of {} has changed: trusted {trusted}, offered {}",
                self.host, self.offered
            ),
        }
    }
}

/// Finds the trusted key of a host. An error means the trust store could not be read.
pub type SshHostKeyLookup = fn(&str) -> Result<Option<SshHostKey>, String>;

static LOOKUP: OnceLock<SshHostKeyLookup> = OnceLock::new();

/// Install the process-wide lookup. Only the first call takes effect.
pub fn set_ssh_host_key_lookup(lookup: SshHostKeyLookup) {
    let _ = LOOKUP.set(lookup);
}

/// The trusted key of `host`, or `None` when it is unknown or no lookup is installed.
pub fn trusted_ssh_host_key(host: &str) -> Result<Option<SshHostKey>, String> {
    LOOKUP.get().map_or(Ok(None), |lookup| lookup(host))
}
