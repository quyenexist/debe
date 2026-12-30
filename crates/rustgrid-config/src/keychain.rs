//! The OS keychain: macOS Keychain, Windows Credential Manager, or a Secret Service on Linux.

/// The service name the entries are filed under. Renaming it orphans every stored key.
const SERVICE: &str = "DeBe encryption key";

/// Why the keychain could not be used. A missing entry is not an error: [`Keychain::get`] returns
/// `None` for it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KeychainError {
    /// The keychain is locked, or access was refused or dismissed.
    #[error("the system keychain denied access: {0}")]
    Denied(String),
    /// There is no usable keychain, or it failed.
    #[error("the system keychain is not available: {0}")]
    Unavailable(String),
}

/// A store of small text secrets, by entry name.
pub(crate) trait Keychain: Send + Sync {
    fn get(&self, entry: &str) -> Result<Option<String>, KeychainError>;
    /// Create or replace an entry.
    fn set(&self, entry: &str, value: &str) -> Result<(), KeychainError>;
}

/// The keychain of the OS user running the app. Calls can block on a system prompt.
pub(crate) struct OsKeychain;

impl Keychain for OsKeychain {
    fn get(&self, entry: &str) -> Result<Option<String>, KeychainError> {
        os::get(SERVICE, entry)
    }

    fn set(&self, entry: &str, value: &str) -> Result<(), KeychainError> {
        os::set(SERVICE, entry, value)
    }
}

#[cfg(target_os = "macos")]
mod os {
    use super::KeychainError;
    use security_framework::base::Error;
    use security_framework::passwords::{get_generic_password, set_generic_password};

    const ERR_USER_CANCELED: i32 = -128;
    const ERR_AUTH_FAILED: i32 = -25293;
    const ERR_ITEM_NOT_FOUND: i32 = -25300;
    const ERR_INTERACTION_NOT_ALLOWED: i32 = -25308;

    fn error(error: Error) -> KeychainError {
        match error.code() {
            ERR_USER_CANCELED | ERR_AUTH_FAILED | ERR_INTERACTION_NOT_ALLOWED => {
                KeychainError::Denied(error.to_string())
            }
            _ => KeychainError::Unavailable(error.to_string()),
        }
    }

    pub(super) fn get(service: &str, entry: &str) -> Result<Option<String>, KeychainError> {
        match get_generic_password(service, entry) {
            Ok(value) => Ok(Some(String::from_utf8_lossy(&value).into_owned())),
            Err(e) if e.code() == ERR_ITEM_NOT_FOUND => Ok(None),
            Err(e) => Err(error(e)),
        }
    }

    pub(super) fn set(service: &str, entry: &str, value: &str) -> Result<(), KeychainError> {
        set_generic_password(service, entry, value.as_bytes()).map_err(error)
    }

    #[cfg(test)]
    pub(super) fn delete(service: &str, entry: &str) -> Result<(), KeychainError> {
        security_framework::passwords::delete_generic_password(service, entry).map_err(error)
    }
}

#[cfg(windows)]
mod os {
    use super::KeychainError;
    use std::io::Error;
    use windows_sys::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_NO_SUCH_LOGON_SESSION, ERROR_NOT_FOUND,
    };
    use windows_sys::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredFree, CredReadW, CredWriteW,
    };

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    fn target(service: &str, entry: &str) -> Vec<u16> {
        wide(&format!("{service}/{entry}"))
    }

    fn is(error: &Error, code: u32) -> bool {
        error.raw_os_error() == Some(code as i32)
    }

    fn convert(error: Error) -> KeychainError {
        if is(&error, ERROR_ACCESS_DENIED) || is(&error, ERROR_NO_SUCH_LOGON_SESSION) {
            KeychainError::Denied(error.to_string())
        } else {
            KeychainError::Unavailable(error.to_string())
        }
    }

    pub(super) fn get(service: &str, entry: &str) -> Result<Option<String>, KeychainError> {
        let target = target(service, entry);
        let mut credential: *mut CREDENTIALW = std::ptr::null_mut();
        // SAFETY: `target` is NUL-terminated and `credential` is a valid out pointer.
        if unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut credential) } == 0 {
            let error = Error::last_os_error();
            return if is(&error, ERROR_NOT_FOUND) {
                Ok(None)
            } else {
                Err(convert(error))
            };
        }
        // SAFETY: on success `credential` points to a credential owned by us until `CredFree`,
        // whose blob is valid for `CredentialBlobSize` bytes (null only when the size is zero).
        let value = unsafe {
            let blob = (*credential).CredentialBlob;
            let value = if blob.is_null() {
                String::new()
            } else {
                let bytes =
                    std::slice::from_raw_parts(blob, (*credential).CredentialBlobSize as usize);
                String::from_utf8_lossy(bytes).into_owned()
            };
            CredFree(credential.cast());
            value
        };
        Ok(Some(value))
    }

    pub(super) fn set(service: &str, entry: &str, value: &str) -> Result<(), KeychainError> {
        let mut target = target(service, entry);
        let mut user = wide(entry);
        let mut blob = value.as_bytes().to_vec();
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: target.as_mut_ptr(),
            UserName: user.as_mut_ptr(),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        // SAFETY: every pointer in `credential` refers to a buffer that outlives the call.
        if unsafe { CredWriteW(&credential, 0) } == 0 {
            return Err(convert(Error::last_os_error()));
        }
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn delete(service: &str, entry: &str) -> Result<(), KeychainError> {
        use windows_sys::Win32::Security::Credentials::CredDeleteW;
        let target = target(service, entry);
        // SAFETY: `target` is NUL-terminated.
        if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
            return Err(convert(Error::last_os_error()));
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod os {
    use super::KeychainError;
    use futures_lite::future::block_on;
    use oo7::dbus::{Collection, Error, Service, ServiceError};

    fn error(error: Error) -> KeychainError {
        match error {
            Error::Dismissed | Error::Service(ServiceError::IsLocked(_)) => {
                KeychainError::Denied(error.to_string())
            }
            _ => KeychainError::Unavailable(error.to_string()),
        }
    }

    /// The user's default collection, unlocked (the desktop may ask for its password).
    async fn collection() -> Result<Collection, Error> {
        let collection = Service::new().await?.default_collection().await?;
        if collection.is_locked().await? {
            collection.unlock(None).await?;
        }
        Ok(collection)
    }

    fn attributes<'a>(service: &'a str, entry: &'a str) -> [(&'static str, &'a str); 2] {
        [("service", service), ("entry", entry)]
    }

    pub(super) fn get(service: &str, entry: &str) -> Result<Option<String>, KeychainError> {
        block_on(async {
            let items = collection()
                .await?
                .search_items(&attributes(service, entry))
                .await?;
            let Some(item) = items.first() else {
                return Ok(None);
            };
            let secret = item.secret().await?;
            Ok(Some(
                String::from_utf8_lossy(secret.as_bytes()).into_owned(),
            ))
        })
        .map_err(error)
    }

    pub(super) fn set(service: &str, entry: &str, value: &str) -> Result<(), KeychainError> {
        block_on(async {
            collection()
                .await?
                .create_item(service, &attributes(service, entry), value, true, None)
                .await?;
            Ok(())
        })
        .map_err(error)
    }

    #[cfg(test)]
    pub(super) fn delete(service: &str, entry: &str) -> Result<(), KeychainError> {
        block_on(async {
            for item in collection()
                .await?
                .search_items(&attributes(service, entry))
                .await?
            {
                item.delete(None).await?;
            }
            Ok(())
        })
        .map_err(error)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
mod os {
    use super::KeychainError;

    fn unsupported() -> KeychainError {
        KeychainError::Unavailable("unsupported platform".into())
    }

    pub(super) fn get(_service: &str, _entry: &str) -> Result<Option<String>, KeychainError> {
        Err(unsupported())
    }

    pub(super) fn set(_service: &str, _entry: &str, _value: &str) -> Result<(), KeychainError> {
        Err(unsupported())
    }

    #[cfg(test)]
    pub(super) fn delete(_service: &str, _entry: &str) -> Result<(), KeychainError> {
        Err(unsupported())
    }
}

#[cfg(test)]
pub(crate) mod fake {
    use super::{Keychain, KeychainError};
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    /// An in-memory keychain that can refuse access or lose writes.
    #[derive(Default)]
    pub(crate) struct FakeKeychain {
        entries: Mutex<BTreeMap<String, String>>,
        failure: Mutex<Option<KeychainError>>,
        drop_writes: Mutex<bool>,
    }

    impl FakeKeychain {
        pub(crate) fn entries(&self) -> BTreeMap<String, String> {
            self.entries.lock().unwrap().clone()
        }

        pub(crate) fn clear(&self) {
            self.entries.lock().unwrap().clear();
        }

        pub(crate) fn fail(&self, failure: Option<KeychainError>) {
            *self.failure.lock().unwrap() = failure;
        }

        pub(crate) fn drop_writes(&self, drop: bool) {
            *self.drop_writes.lock().unwrap() = drop;
        }

        fn check(&self) -> Result<(), KeychainError> {
            self.failure.lock().unwrap().clone().map_or(Ok(()), Err)
        }
    }

    impl Keychain for FakeKeychain {
        fn get(&self, entry: &str) -> Result<Option<String>, KeychainError> {
            self.check()?;
            Ok(self.entries.lock().unwrap().get(entry).cloned())
        }

        fn set(&self, entry: &str, value: &str) -> Result<(), KeychainError> {
            self.check()?;
            if !*self.drop_writes.lock().unwrap() {
                self.entries
                    .lock()
                    .unwrap()
                    .insert(entry.into(), value.into());
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Talks to the real OS keychain under a throwaway service name:
    /// `cargo test -p rustgrid-config live_keychain -- --ignored`.
    #[test]
    #[ignore = "uses the real OS keychain"]
    fn live_keychain_round_trip() {
        let service = format!("debe-throwaway-test-{}", std::process::id());
        assert_eq!(os::get(&service, "entry"), Ok(None));
        let written = os::set(&service, "entry", "first");
        let replaced = os::set(&service, "entry", "second");
        let read = os::get(&service, "entry");
        let deleted = os::delete(&service, "entry");
        assert_eq!(written, Ok(()));
        assert_eq!(replaced, Ok(()));
        assert_eq!(read, Ok(Some("second".into())));
        assert_eq!(deleted, Ok(()));
        assert_eq!(os::get(&service, "entry"), Ok(None));
    }
}
