// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Contract and operating-system backend for local secret storage.
//!
//! [`OsSecretStore`] uses macOS Keychain, Windows Credential Manager or Linux
//! Secret Service. Production startup uses it through
//! [`open_default_secret_store`]. Tests use an in-memory mock store or, with
//! the `test-keys` feature, a test-only file store and never touch the real OS
//! credential store.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};

use keyring_core::{CredentialStore, Entry as KeyringEntry, Error as KeyringError};
use zeroize::Zeroizing;

const SERVICE_NAME: &str = "AetherMail AI";
const DENIED_DETAIL: &str = "operating system denied access to the credential store";
const UNAVAILABLE_DETAIL: &str = "operating system credential store is unavailable";
const BACKEND_DETAIL: &str = "operating system credential store failed";

/// A validated identifier for a stored secret, such as `oauth.gmail.refresh`.
///
/// Identifiers are ASCII names, not secret values. They may contain lowercase
/// and uppercase letters, digits, `.`, `_`, `-` and `/`, with a maximum length
/// of 128 bytes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SecretId(String);

impl SecretId {
    /// Create a validated secret identifier.
    ///
    /// Returns [`SecretStoreError::InvalidId`] when the value is empty, longer
    /// than 128 bytes, or contains a character outside the allowed set.
    pub fn new(value: impl Into<String>) -> Result<Self, SecretStoreError> {
        let value = value.into();
        let valid = !value.is_empty()
            && value.len() <= 128
            && value.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'/')
            });

        if valid {
            Ok(Self(value))
        } else {
            Err(SecretStoreError::InvalidId)
        }
    }

    /// View the identifier.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SecretId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A secret value that is redacted from debug output.
///
/// The value is not serializable. Backends must not write it to logs, audit
/// events or error messages. The owned Rust string buffer clears on drop.
/// Copies made by an OS backend, platform library, allocator, swap,
/// hibernation, core dump or crash dump are not covered. This type does not
/// guarantee full memory protection.
pub struct SecretValue(Zeroizing<String>);

impl SecretValue {
    /// Wrap a secret value.
    pub fn new(value: impl Into<String>) -> Self {
        Self(Zeroizing::new(value.into()))
    }

    pub(crate) fn from_zeroizing(value: Zeroizing<String>) -> Self {
        Self(value)
    }

    /// Expose the secret to a backend or protocol implementation.
    ///
    /// Call this only at the point where the value is needed.
    pub fn expose(&self) -> &str {
        self.0.as_str()
    }
}

impl Clone for SecretValue {
    fn clone(&self) -> Self {
        Self::new(self.expose().to_owned())
    }
}

impl PartialEq for SecretValue {
    fn eq(&self, other: &Self) -> bool {
        self.expose() == other.expose()
    }
}

impl Eq for SecretValue {}

impl fmt::Debug for SecretValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretValue([REDACTED])")
    }
}

/// Errors returned by a secret-store backend.
///
/// Error messages must not contain secret values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretStoreError {
    /// The identifier is empty, too long, or contains invalid characters.
    InvalidId,
    /// No usable native secret storage is available on this system.
    Unavailable(String),
    /// The backend refused the operation.
    Denied(String),
    /// The backend failed for another reason.
    Backend(String),
}

impl fmt::Display for SecretStoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId => formatter.write_str("secret identifier is invalid"),
            Self::Unavailable(detail) => {
                write!(formatter, "secret storage is unavailable: {detail}")
            }
            Self::Denied(detail) => {
                write!(formatter, "secret storage denied the request: {detail}")
            }
            Self::Backend(detail) => write!(formatter, "secret storage failed: {detail}"),
        }
    }
}

impl std::error::Error for SecretStoreError {}

/// Native secret storage used by authentication and encryption code.
///
/// Implementations must store values in an operating-system-protected store
/// and must never log secret material.
pub trait SecretStore: Send + Sync {
    /// Store or replace a secret.
    fn set(&self, id: &SecretId, value: &SecretValue) -> Result<(), SecretStoreError>;

    /// Read a secret. Returns `Ok(None)` when the identifier is not present.
    fn get(&self, id: &SecretId) -> Result<Option<SecretValue>, SecretStoreError>;

    /// Delete a secret. Deleting a missing identifier is not an error.
    fn delete(&self, id: &SecretId) -> Result<(), SecretStoreError>;
}

/// Operating-system credential store backend for [`SecretStore`].
///
/// Each secret is stored as one credential entry under the `AetherMail AI`
/// service name. macOS uses Keychain, Windows uses Credential Manager and Linux
/// uses Secret Service. Operations are serialized because some OS stores do not
/// handle concurrent access to one entry reliably. Production startup and
/// confirmed migration use this backend through [`open_default_secret_store`].
pub struct OsSecretStore {
    store: Arc<CredentialStore>,
    lock: Mutex<()>,
}

impl OsSecretStore {
    /// Open the operating-system credential store for this platform.
    ///
    /// Unsupported platforms return [`SecretStoreError::Unavailable`]. Other
    /// platform errors use the same mapped error type as store operations.
    pub fn new() -> Result<Self, SecretStoreError> {
        Ok(Self {
            store: platform_store()?,
            lock: Mutex::new(()),
        })
    }

    #[cfg(test)]
    pub(crate) fn with_store(store: Arc<CredentialStore>) -> Self {
        Self {
            store,
            lock: Mutex::new(()),
        }
    }

    fn acquire_lock(&self) -> Result<MutexGuard<'_, ()>, SecretStoreError> {
        self.lock
            .lock()
            .map_err(|_| SecretStoreError::Backend(BACKEND_DETAIL.to_owned()))
    }

    fn entry(&self, id: &SecretId) -> Result<KeyringEntry, SecretStoreError> {
        KeyringEntry::new_in_store(&self.store, SERVICE_NAME, id.as_str())
            .map_err(map_keyring_error)
    }
}

impl SecretStore for OsSecretStore {
    fn set(&self, id: &SecretId, value: &SecretValue) -> Result<(), SecretStoreError> {
        let _guard = self.acquire_lock()?;
        self.entry(id)?
            .set_password(value.expose())
            .map_err(map_keyring_error)
    }

    fn get(&self, id: &SecretId) -> Result<Option<SecretValue>, SecretStoreError> {
        let _guard = self.acquire_lock()?;
        let entry = self.entry(id)?;
        match entry.get_password() {
            Ok(value) => Ok(Some(SecretValue::new(value))),
            Err(KeyringError::NoEntry) => Ok(None),
            Err(error) => Err(map_keyring_error(error)),
        }
    }

    fn delete(&self, id: &SecretId) -> Result<(), SecretStoreError> {
        let _guard = self.acquire_lock()?;
        let entry = self.entry(id)?;
        match entry.delete_credential() {
            Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
            Err(error) => Err(map_keyring_error(error)),
        }
    }
}

fn map_keyring_error(error: KeyringError) -> SecretStoreError {
    match error {
        KeyringError::NoStorageAccess(_) => SecretStoreError::Denied(DENIED_DETAIL.to_owned()),
        KeyringError::NoDefaultStore | KeyringError::NotSupportedByStore(_) => {
            SecretStoreError::Unavailable(UNAVAILABLE_DETAIL.to_owned())
        }
        _ => SecretStoreError::Backend(BACKEND_DETAIL.to_owned()),
    }
}

#[cfg(target_os = "macos")]
fn platform_store() -> Result<Arc<CredentialStore>, SecretStoreError> {
    let store: Arc<CredentialStore> =
        apple_native_keyring_store::keychain::Store::new().map_err(map_keyring_error)?;
    Ok(store)
}

#[cfg(target_os = "windows")]
fn platform_store() -> Result<Arc<CredentialStore>, SecretStoreError> {
    let store: Arc<CredentialStore> =
        windows_native_keyring_store::Store::new().map_err(map_keyring_error)?;
    Ok(store)
}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
fn platform_store() -> Result<Arc<CredentialStore>, SecretStoreError> {
    let store: Arc<CredentialStore> =
        zbus_secret_service_keyring_store::Store::new().map_err(map_keyring_error)?;
    Ok(store)
}

#[cfg(not(any(
    target_os = "macos",
    target_os = "windows",
    all(
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    )
)))]
fn platform_store() -> Result<Arc<CredentialStore>, SecretStoreError> {
    Err(SecretStoreError::Unavailable(UNAVAILABLE_DETAIL.to_owned()))
}

/// In-memory secret store for tests.
///
/// This store is available only in tests and with the `test-keys` feature.
/// It never touches the operating-system credential store.
#[cfg(any(test, feature = "test-keys"))]
#[derive(Default)]
pub struct MemorySecretStore {
    values: Mutex<std::collections::BTreeMap<String, SecretValue>>,
}

#[cfg(any(test, feature = "test-keys"))]
impl MemorySecretStore {
    /// Create an empty in-memory store.
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg(any(test, feature = "test-keys"))]
impl SecretStore for MemorySecretStore {
    fn set(&self, id: &SecretId, value: &SecretValue) -> Result<(), SecretStoreError> {
        let mut values = self
            .values
            .lock()
            .map_err(|_| SecretStoreError::Backend(BACKEND_DETAIL.to_owned()))?;
        values.insert(id.as_str().to_owned(), value.clone());
        Ok(())
    }

    fn get(&self, id: &SecretId) -> Result<Option<SecretValue>, SecretStoreError> {
        let values = self
            .values
            .lock()
            .map_err(|_| SecretStoreError::Backend(BACKEND_DETAIL.to_owned()))?;
        Ok(values.get(id.as_str()).cloned())
    }

    fn delete(&self, id: &SecretId) -> Result<(), SecretStoreError> {
        let mut values = self
            .values
            .lock()
            .map_err(|_| SecretStoreError::Backend(BACKEND_DETAIL.to_owned()))?;
        values.remove(id.as_str());
        Ok(())
    }
}

/// Test-only environment variable that selects the file-backed test secret
/// store when the `test-keys` feature is enabled.
#[cfg(feature = "test-keys")]
pub const TEST_SECRET_STORE_ENV: &str = "AETHERMAIL_TEST_KEY_FILE";

/// Test-only file-backed secret store for subprocess tests.
///
/// This store exists only with the `test-keys` feature. It writes test keys
/// to a plain file selected by [`TEST_SECRET_STORE_ENV`]. Production builds do
/// not contain this type or the environment switch.
#[cfg(feature = "test-keys")]
pub struct FileSecretStore {
    path: std::path::PathBuf,
    lock: Mutex<()>,
}

#[cfg(feature = "test-keys")]
impl FileSecretStore {
    /// Create a test store backed by one file. The parent directory must exist.
    pub fn new(path: impl Into<std::path::PathBuf>) -> Self {
        Self {
            path: path.into(),
            lock: Mutex::new(()),
        }
    }

    fn read_values(&self) -> Result<std::collections::BTreeMap<String, String>, SecretStoreError> {
        use std::io::ErrorKind;
        let bytes = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Ok(std::collections::BTreeMap::new());
            }
            Err(_) => return Err(SecretStoreError::Backend(BACKEND_DETAIL.to_owned())),
        };
        serde_json::from_slice(&bytes)
            .map_err(|_| SecretStoreError::Backend(BACKEND_DETAIL.to_owned()))
    }

    fn write_values(
        &self,
        values: &std::collections::BTreeMap<String, String>,
    ) -> Result<(), SecretStoreError> {
        use std::io::Write;
        let text = serde_json::to_vec(values)
            .map_err(|_| SecretStoreError::Backend(BACKEND_DETAIL.to_owned()))?;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&self.path)
            .map_err(|_| SecretStoreError::Backend(BACKEND_DETAIL.to_owned()))?;
        file.write_all(&text)
            .map_err(|_| SecretStoreError::Backend(BACKEND_DETAIL.to_owned()))?;
        file.sync_all()
            .map_err(|_| SecretStoreError::Backend(BACKEND_DETAIL.to_owned()))?;
        Ok(())
    }
}

#[cfg(feature = "test-keys")]
impl SecretStore for FileSecretStore {
    fn set(&self, id: &SecretId, value: &SecretValue) -> Result<(), SecretStoreError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| SecretStoreError::Backend(BACKEND_DETAIL.to_owned()))?;
        let mut values = self.read_values()?;
        values.insert(id.as_str().to_owned(), value.expose().to_owned());
        self.write_values(&values)
    }

    fn get(&self, id: &SecretId) -> Result<Option<SecretValue>, SecretStoreError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| SecretStoreError::Backend(BACKEND_DETAIL.to_owned()))?;
        let values = self.read_values()?;
        Ok(values
            .get(id.as_str())
            .map(|value| SecretValue::new(value.clone())))
    }

    fn delete(&self, id: &SecretId) -> Result<(), SecretStoreError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| SecretStoreError::Backend(BACKEND_DETAIL.to_owned()))?;
        let mut values = self.read_values()?;
        values.remove(id.as_str());
        self.write_values(&values)
    }
}

/// Open the default secret store for production.
///
/// Without the `test-keys` feature this is always [`OsSecretStore`]. Test
/// builds compiled with `test-keys` can select [`FileSecretStore`] with
/// [`TEST_SECRET_STORE_ENV`]. If the variable is absent, the OS store is used.
pub fn open_default_secret_store() -> Result<Box<dyn SecretStore>, SecretStoreError> {
    #[cfg(feature = "test-keys")]
    {
        if let Some(path) =
            std::env::var_os(TEST_SECRET_STORE_ENV).filter(|value| !value.is_empty())
        {
            let store = FileSecretStore::new(std::path::PathBuf::from(path));
            return Ok(Box::new(store));
        }
    }
    let store = OsSecretStore::new()?;
    Ok(Box::new(store))
}

#[cfg(test)]
mod tests {
    use super::{
        OsSecretStore, SecretId, SecretStore, SecretStoreError, SecretValue, map_keyring_error,
    };
    use keyring_core::{CredentialStore, Error as KeyringError};
    use std::io;
    use std::sync::Arc;

    fn assert_send_sync<T: Send + Sync>() {}

    fn mock_store() -> OsSecretStore {
        let store: Arc<CredentialStore> =
            keyring_core::mock::Store::new().expect("create mock store");
        OsSecretStore::with_store(store)
    }

    fn assert_safe_error(
        error: SecretStoreError,
        matches_kind: impl FnOnce(&SecretStoreError) -> bool,
        marker: &str,
    ) {
        assert!(matches_kind(&error), "unexpected error: {error:?}");
        assert!(!error.to_string().contains(marker));
        assert!(!format!("{error:?}").contains(marker));
    }

    #[test]
    fn secret_store_trait_is_object_safe_and_thread_safe() {
        assert_send_sync::<Box<dyn SecretStore>>();
        assert_send_sync::<OsSecretStore>();
    }

    #[test]
    fn secret_ids_are_validated() {
        assert!(SecretId::new("oauth/gmail/refresh-token").is_ok());
        assert!(SecretId::new("").is_err());
        assert!(SecretId::new("contains space").is_err());
        assert!(SecretId::new("x".repeat(129)).is_err());
        assert_eq!(SecretId::new("bad id"), Err(SecretStoreError::InvalidId));
    }

    #[test]
    fn secret_values_are_redacted_from_debug_output() {
        let value = SecretValue::new("do-not-print-this-token");

        assert_eq!(format!("{value:?}"), "SecretValue([REDACTED])");
        assert!(!format!("{value:?}").contains("do-not-print-this-token"));
        assert_eq!(value.expose(), "do-not-print-this-token");
    }

    #[test]
    fn os_secret_store_round_trip_with_mock_store() {
        let store = mock_store();
        let id = SecretId::new("oauth.gmail.refresh-token").expect("secret id");
        let missing = SecretId::new("oauth.gmail.missing").expect("secret id");

        assert!(store.get(&id).expect("get missing").is_none());
        store.delete(&missing).expect("delete missing");

        store
            .set(&id, &SecretValue::new("first-value"))
            .expect("set secret");
        assert_eq!(
            store
                .get(&id)
                .expect("get secret")
                .expect("secret")
                .expose(),
            "first-value"
        );

        store
            .set(&id, &SecretValue::new("second-value"))
            .expect("overwrite secret");
        assert_eq!(
            store
                .get(&id)
                .expect("get secret")
                .expect("secret")
                .expose(),
            "second-value"
        );

        store.delete(&id).expect("delete secret");
        assert!(store.get(&id).expect("get deleted").is_none());
    }

    #[test]
    fn os_secret_store_keeps_ids_separate_in_mock_store() {
        let store = mock_store();
        let refresh = SecretId::new("oauth.gmail.refresh").expect("secret id");
        let access = SecretId::new("oauth.gmail.access").expect("secret id");

        store
            .set(&refresh, &SecretValue::new("refresh-value"))
            .expect("set refresh");
        store
            .set(&access, &SecretValue::new("access-value"))
            .expect("set access");

        assert_eq!(
            store
                .get(&refresh)
                .expect("get refresh")
                .expect("refresh")
                .expose(),
            "refresh-value"
        );
        assert_eq!(
            store
                .get(&access)
                .expect("get access")
                .expect("access")
                .expose(),
            "access-value"
        );
    }

    #[test]
    fn keyring_errors_map_to_safe_messages() {
        let marker = "marker-secret-value";

        let platform_failure = KeyringError::PlatformFailure(Box::new(io::Error::other(marker)));
        assert_safe_error(
            map_keyring_error(platform_failure),
            |error| matches!(error, SecretStoreError::Backend(_)),
            marker,
        );

        let access_denied = KeyringError::NoStorageAccess(Box::new(io::Error::other(marker)));
        assert_safe_error(
            map_keyring_error(access_denied),
            |error| matches!(error, SecretStoreError::Denied(_)),
            marker,
        );

        let unsupported = KeyringError::NotSupportedByStore(marker.to_owned());
        assert_safe_error(
            map_keyring_error(unsupported),
            |error| matches!(error, SecretStoreError::Unavailable(_)),
            marker,
        );

        assert_safe_error(
            map_keyring_error(KeyringError::NoEntry),
            |error| matches!(error, SecretStoreError::Backend(_)),
            marker,
        );

        assert_safe_error(
            map_keyring_error(KeyringError::NoDefaultStore),
            |error| matches!(error, SecretStoreError::Unavailable(_)),
            marker,
        );

        assert_safe_error(
            map_keyring_error(KeyringError::BadEncoding(marker.as_bytes().to_vec())),
            |error| matches!(error, SecretStoreError::Backend(_)),
            marker,
        );

        assert_safe_error(
            map_keyring_error(KeyringError::Invalid(marker.to_owned(), marker.to_owned())),
            |error| matches!(error, SecretStoreError::Backend(_)),
            marker,
        );
    }
}
