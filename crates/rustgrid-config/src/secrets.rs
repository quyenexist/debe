use std::collections::BTreeMap;
use std::fs;
use std::io::{ErrorKind, Write as _};
use std::path::Path;
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use chacha20poly1305::aead::{Aead, Generate, KeyInit};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use sha1::{Digest as _, Sha1};

use crate::keychain::{Keychain, OsKeychain};
use crate::{ConfigError, ConfigResult};

const SECRETS_FILE: &str = "secrets.json";
const KEY_FILE: &str = "secret.key";
const KEY_TEMP_FILE: &str = "secret.key.tmp";
const KEY_REFERENCE_PREFIX: &str = "keychain:v1:";
const SECRETS_VERSION: u32 = 1;
const KEY_LEN: usize = 32;
const NONCE_LEN: usize = 24;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SecretsFile {
    version: u32,
    #[serde(default)]
    secrets: BTreeMap<String, String>,
}

pub(crate) fn load(root: &Path, keys: &KeySource) -> ConfigResult<BTreeMap<String, String>> {
    let file = read_file(root)?;
    // Nothing to decrypt: do not create a key, or make the keychain ask, for an empty store.
    if file.secrets.is_empty() {
        return Ok(BTreeMap::new());
    }
    let cipher = cipher_for(root, keys)?;

    let mut secrets = BTreeMap::new();
    for (id, encoded) in file.secrets {
        if let Some(password) = decrypt(&cipher, &encoded) {
            secrets.insert(id, password);
        }
    }

    Ok(secrets)
}

pub(crate) fn save(
    root: &Path,
    keys: &KeySource,
    secrets: &BTreeMap<String, String>,
) -> ConfigResult<()> {
    fs::create_dir_all(root)?;
    let cipher = cipher_for(root, keys)?;

    let mut encoded = BTreeMap::new();
    for (id, password) in secrets {
        encoded.insert(id.clone(), encrypt(&cipher, password)?);
    }

    let file = SecretsFile {
        version: SECRETS_VERSION,
        secrets: encoded,
    };
    let contents = serde_json::to_string_pretty(&file)?;
    fs::write(root.join(SECRETS_FILE), contents)?;
    Ok(())
}

fn read_file(root: &Path) -> ConfigResult<SecretsFile> {
    match fs::read_to_string(root.join(SECRETS_FILE)) {
        Ok(contents) => Ok(serde_json::from_str(&contents)?),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(SecretsFile {
            version: SECRETS_VERSION,
            secrets: BTreeMap::new(),
        }),
        Err(error) => Err(error.into()),
    }
}

fn cipher_for(root: &Path, keys: &KeySource) -> ConfigResult<XChaCha20Poly1305> {
    let key = keys.key(root)?;
    XChaCha20Poly1305::new_from_slice(&key).map_err(|_| ConfigError::Crypto)
}

/// Where the key that encrypts the saved passwords is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyStorage {
    /// The key itself is in `secret.key`.
    File,
    /// The key is in the OS keychain and `secret.key` only names the entry.
    Keychain,
}

/// A keychain entry name and the key it holds.
type CachedKey = Option<(String, Vec<u8>)>;

/// Reads, creates and moves the encryption key of one store.
///
/// `secret.key` holds either the raw 32-byte key or a one-line reference to a keychain entry.
/// Switching between the two is a single atomic rename, so an interrupted switch leaves one
/// complete state or the other. Builds without keychain support reject the reference by its
/// length and fail, instead of creating a new key and overwriting the saved passwords.
#[derive(Clone)]
pub(crate) struct KeySource {
    keychain: Arc<dyn Keychain>,
    /// A portable directory has to work on another computer, so its key stays in the file.
    portable: bool,
    /// The last key read from the keychain and its entry name. macOS can ask on every read, so a
    /// running app reads the entry once. The lock also serializes key creation and switches.
    cache: Arc<Mutex<CachedKey>>,
}

impl std::fmt::Debug for KeySource {
    // Never print the cached key.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeySource")
            .field("portable", &self.portable)
            .finish_non_exhaustive()
    }
}

/// The parsed contents of `secret.key`.
enum KeyFile {
    Missing,
    Raw(Vec<u8>),
    Reference(String),
}

impl KeySource {
    pub(crate) fn new(portable: bool) -> Self {
        Self::with_keychain(portable, Arc::new(OsKeychain))
    }

    pub(crate) fn with_keychain(portable: bool, keychain: Arc<dyn Keychain>) -> Self {
        Self {
            keychain,
            portable,
            cache: Arc::default(),
        }
    }

    pub(crate) fn can_use_keychain(&self) -> bool {
        !self.portable
    }

    pub(crate) fn storage(&self, root: &Path) -> ConfigResult<KeyStorage> {
        Ok(match read_key_file(root)? {
            KeyFile::Reference(_) => KeyStorage::Keychain,
            KeyFile::Raw(_) | KeyFile::Missing => KeyStorage::File,
        })
    }

    pub(crate) fn set_storage(&self, root: &Path, storage: KeyStorage) -> ConfigResult<()> {
        let mut cache = self.lock();
        match storage {
            KeyStorage::Keychain => self.move_to_keychain(root, &mut cache),
            KeyStorage::File => self.move_to_file(root, &mut cache),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, CachedKey> {
        self.cache.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn key(&self, root: &Path) -> ConfigResult<Vec<u8>> {
        self.key_locked(root, &mut self.lock())
    }

    fn key_locked(&self, root: &Path, cache: &mut CachedKey) -> ConfigResult<Vec<u8>> {
        match read_key_file(root)? {
            KeyFile::Raw(key) => Ok(key),
            KeyFile::Reference(entry) => {
                // An interrupted move back to the file can leave the raw key in the temporary.
                let _ = fs::remove_file(root.join(KEY_TEMP_FILE));
                if let Some((cached, key)) = cache.as_ref()
                    && *cached == entry
                {
                    return Ok(key.clone());
                }
                let key = self.read_entry(&entry)?;
                *cache = Some((entry, key.clone()));
                Ok(key)
            }
            // A new key cannot open passwords encrypted with the lost one, and the next save
            // would overwrite them for good.
            KeyFile::Missing if !read_file(root)?.secrets.is_empty() => {
                Err(ConfigError::KeyMissing)
            }
            KeyFile::Missing => {
                fs::create_dir_all(root)?;
                let key = Key::generate().as_slice().to_vec();
                write_key_file(root, &key)?;
                Ok(key)
            }
        }
    }

    /// Read a keychain entry, checking that it is the key the reference was written for.
    fn read_entry(&self, entry: &str) -> ConfigResult<Vec<u8>> {
        let stored = self.keychain.get(entry)?.ok_or(ConfigError::KeyMissing)?;
        STANDARD
            .decode(stored)
            .ok()
            .filter(|key| key.len() == KEY_LEN && entry_name(key) == entry)
            .ok_or(ConfigError::KeyMissing)
    }

    fn move_to_keychain(&self, root: &Path, cache: &mut CachedKey) -> ConfigResult<()> {
        if self.portable {
            return Err(ConfigError::KeychainPortable);
        }
        if let KeyFile::Reference(_) = read_key_file(root)? {
            return Ok(());
        }
        let key = self.key_locked(root, cache)?;
        let entry = entry_name(&key);
        self.keychain.set(&entry, &STANDARD.encode(&key))?;
        if self.read_entry(&entry)? != key {
            return Err(ConfigError::KeyMissing);
        }
        write_key_file(root, format!("{KEY_REFERENCE_PREFIX}{entry}\n").as_bytes())?;
        *cache = Some((entry, key));
        Ok(())
    }

    /// The keychain entry is kept: a copy of this data directory can still refer to it.
    fn move_to_file(&self, root: &Path, cache: &mut CachedKey) -> ConfigResult<()> {
        if let KeyFile::Reference(_) = read_key_file(root)? {
            let key = self.key_locked(root, cache)?;
            write_key_file(root, &key)?;
            *cache = None;
        }
        Ok(())
    }
}

/// The keychain entry of `key`: a fingerprint, so repeating an interrupted switch reuses the same
/// entry, several data directories never overwrite each other's key, and a wrong entry is noticed.
fn entry_name(key: &[u8]) -> String {
    hex::encode(Sha1::digest(key))
}

fn read_key_file(root: &Path) -> ConfigResult<KeyFile> {
    let bytes = match fs::read(root.join(KEY_FILE)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(KeyFile::Missing),
        Err(error) => return Err(error.into()),
    };
    if bytes.len() == KEY_LEN {
        return Ok(KeyFile::Raw(bytes));
    }
    std::str::from_utf8(&bytes)
        .ok()
        .and_then(|text| text.trim_end().strip_prefix(KEY_REFERENCE_PREFIX))
        .map(|entry| KeyFile::Reference(entry.to_string()))
        .ok_or(ConfigError::Crypto)
}

/// Replace `secret.key` atomically. The new contents are synced and read back before the rename.
fn write_key_file(root: &Path, contents: &[u8]) -> ConfigResult<()> {
    let temporary = root.join(KEY_TEMP_FILE);
    let _ = fs::remove_file(&temporary);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut file = options.open(&temporary)?;
    file.write_all(contents)?;
    file.sync_all()?;
    drop(file);
    if fs::read(&temporary)? != contents {
        let _ = fs::remove_file(&temporary);
        return Err(ConfigError::Crypto);
    }
    fs::rename(&temporary, root.join(KEY_FILE))?;
    Ok(())
}

fn encrypt(cipher: &XChaCha20Poly1305, plaintext: &str) -> ConfigResult<String> {
    let nonce = XNonce::generate();
    let mut blob = nonce.as_slice().to_vec();
    let ciphertext = cipher
        .encrypt(&nonce, plaintext.as_bytes())
        .map_err(|_| ConfigError::Crypto)?;
    blob.extend_from_slice(&ciphertext);
    Ok(STANDARD.encode(blob))
}

fn decrypt(cipher: &XChaCha20Poly1305, encoded: &str) -> Option<String> {
    let blob = STANDARD.decode(encoded).ok()?;
    if blob.len() <= NONCE_LEN {
        return None;
    }

    let nonce = XNonce::try_from(&blob[..NONCE_LEN]).ok()?;
    let plaintext = cipher.decrypt(&nonce, &blob[NONCE_LEN..]).ok()?;
    String::from_utf8(plaintext).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keychain::KeychainError;
    use crate::keychain::fake::FakeKeychain;

    fn store() -> (tempfile::TempDir, Arc<FakeKeychain>, KeySource) {
        let keychain = Arc::new(FakeKeychain::default());
        let keys = KeySource::with_keychain(false, keychain.clone());
        (tempfile::tempdir().expect("temp dir"), keychain, keys)
    }

    /// A second process: same keychain and directory, nothing cached.
    fn reopened(keychain: &Arc<FakeKeychain>) -> KeySource {
        KeySource::with_keychain(false, keychain.clone())
    }

    fn secrets() -> BTreeMap<String, String> {
        [("conn-1".to_string(), "s3cr3t".to_string())].into()
    }

    #[test]
    fn round_trips_secrets_and_encrypts_plaintext() {
        let (dir, keychain, keys) = store();
        let root = dir.path();
        save(root, &keys, &secrets()).expect("save");
        let raw = fs::read_to_string(root.join(SECRETS_FILE)).expect("read");
        assert!(!raw.contains("s3cr3t"));
        assert_eq!(load(root, &keys).expect("load"), secrets());
        assert_eq!(keys.storage(root).expect("storage"), KeyStorage::File);
        assert!(keychain.entries().is_empty(), "the keychain is opt-in");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = fs::metadata(root.join(KEY_FILE))
                .expect("key")
                .permissions();
            assert_eq!(mode.mode() & 0o777, 0o600);
        }
    }

    #[test]
    fn moves_the_key_to_the_keychain_and_back() {
        let (dir, keychain, keys) = store();
        let root = dir.path();
        save(root, &keys, &secrets()).expect("save");
        let key = fs::read(root.join(KEY_FILE)).expect("key");

        keys.set_storage(root, KeyStorage::Keychain).expect("move");
        let reference = fs::read(root.join(KEY_FILE)).expect("reference");
        assert!(!reference.windows(KEY_LEN).any(|part| part == key));
        // Builds without keychain support must reject the file rather than use it as a key.
        assert_ne!(reference.len(), KEY_LEN);
        let other = reopened(&keychain);
        assert_eq!(other.storage(root).expect("storage"), KeyStorage::Keychain);
        assert_eq!(load(root, &other).expect("load"), secrets());

        other
            .set_storage(root, KeyStorage::File)
            .expect("move back");
        assert_eq!(fs::read(root.join(KEY_FILE)).expect("key"), key);
        assert!(!root.join(KEY_TEMP_FILE).exists());
        keychain.fail(Some(KeychainError::Denied("locked".into())));
        assert_eq!(load(root, &reopened(&keychain)).expect("load"), secrets());
    }

    #[test]
    fn a_failed_move_leaves_the_key_file_untouched() {
        let (dir, keychain, keys) = store();
        let root = dir.path();
        save(root, &keys, &secrets()).expect("save");
        let key = fs::read(root.join(KEY_FILE)).expect("key");

        keychain.fail(Some(KeychainError::Unavailable("no service".into())));
        assert!(matches!(
            keys.set_storage(root, KeyStorage::Keychain),
            Err(ConfigError::Keychain(KeychainError::Unavailable(_)))
        ));
        assert_eq!(fs::read(root.join(KEY_FILE)).expect("key"), key);

        // The write is accepted but the entry does not read back.
        keychain.fail(None);
        keychain.drop_writes(true);
        assert!(keys.set_storage(root, KeyStorage::Keychain).is_err());
        assert_eq!(fs::read(root.join(KEY_FILE)).expect("key"), key);

        // Interrupted after the keychain write: the file still wins, and a retry reuses the entry.
        keychain.drop_writes(false);
        keychain
            .set(&entry_name(&key), &STANDARD.encode(&key))
            .expect("set");
        assert_eq!(load(root, &keys).expect("load"), secrets());
        keys.set_storage(root, KeyStorage::Keychain).expect("retry");
        assert_eq!(keychain.entries().len(), 1);
    }

    #[test]
    fn a_refused_or_lost_key_never_replaces_the_saved_passwords() {
        let (dir, keychain, keys) = store();
        let root = dir.path();
        save(root, &keys, &secrets()).expect("save");
        keys.set_storage(root, KeyStorage::Keychain).expect("move");
        let before = fs::read(root.join(SECRETS_FILE)).expect("secrets");

        keychain.fail(Some(KeychainError::Denied("locked".into())));
        let other = reopened(&keychain);
        assert!(matches!(
            load(root, &other),
            Err(ConfigError::Keychain(KeychainError::Denied(_)))
        ));
        assert!(save(root, &other, &BTreeMap::new()).is_err());
        assert!(other.set_storage(root, KeyStorage::File).is_err());
        // The store that already read the key keeps working without asking again.
        assert_eq!(load(root, &keys).expect("cached"), secrets());

        keychain.fail(None);
        keychain.clear();
        assert!(matches!(load(root, &other), Err(ConfigError::KeyMissing)));
        assert!(save(root, &other, &BTreeMap::new()).is_err());
        fs::remove_file(root.join(KEY_FILE)).expect("remove");
        assert!(matches!(load(root, &other), Err(ConfigError::KeyMissing)));
        assert!(save(root, &other, &BTreeMap::new()).is_err());
        assert!(!root.join(KEY_FILE).exists());

        assert_eq!(fs::read(root.join(SECRETS_FILE)).expect("secrets"), before);
    }

    #[test]
    fn each_directory_keeps_its_own_entry() {
        let (first, keychain, keys) = store();
        let second = tempfile::tempdir().expect("temp dir");
        for root in [first.path(), second.path()] {
            save(root, &keys, &secrets()).expect("save");
            keys.set_storage(root, KeyStorage::Keychain).expect("move");
        }
        assert_eq!(keychain.entries().len(), 2);
        assert_eq!(load(first.path(), &keys).expect("load"), secrets());

        // A copied directory shares the entry, so moving one back must not lock the other.
        let copy = tempfile::tempdir().expect("temp dir");
        for name in [SECRETS_FILE, KEY_FILE] {
            fs::copy(first.path().join(name), copy.path().join(name)).expect("copy");
        }
        keys.set_storage(copy.path(), KeyStorage::File)
            .expect("move back");
        let other = reopened(&keychain);
        assert_eq!(load(first.path(), &other).expect("load"), secrets());
    }

    #[test]
    fn a_portable_directory_keeps_the_file_but_reads_a_reference() {
        let (dir, keychain, keys) = store();
        let root = dir.path();
        save(root, &keys, &secrets()).expect("save");
        let portable = KeySource::with_keychain(true, keychain.clone());
        assert!(matches!(
            portable.set_storage(root, KeyStorage::Keychain),
            Err(ConfigError::KeychainPortable)
        ));
        assert_eq!(portable.storage(root).expect("storage"), KeyStorage::File);
        // RUSTGRID_CONFIG_DIR may name the normal directory, for example for the MCP server.
        keys.set_storage(root, KeyStorage::Keychain).expect("move");
        assert_eq!(load(root, &portable).expect("load"), secrets());
    }

    #[test]
    fn an_empty_store_never_asks_the_keychain() {
        let (dir, keychain, keys) = store();
        keychain.fail(Some(KeychainError::Denied("locked".into())));
        assert!(load(dir.path(), &keys).expect("load").is_empty());
        assert!(!dir.path().join(KEY_FILE).exists());
    }
}
