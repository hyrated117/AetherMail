// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Application startup for AetherMail AI.
//!
//! This crate composes the foundation boundaries: startup configuration
//! validation, runtime mode, built-in policy, the local audit log and guarded
//! encrypted local storage. Mail and AI services are not part of this slice.

#![forbid(unsafe_code)]

use std::error::Error;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use aethermail_security::{
    AuditAction, AuditError, AuditLog, Capability, DatabaseKey, Decision, KeyError, PolicyEngine,
    RuntimeMode, STORAGE_KEY_ID_FILE_NAME, SecretStore, SecretStoreError, StorageKeyId,
    create_storage_key_id, open_default_secret_store, read_storage_key_id,
};
use aethermail_storage::{Database, SqliteStore, inspect_migration_state};

use crate::storage::DATABASE_FILE_NAME;

mod migration;
mod rotation;
mod storage;

pub mod config;
pub mod domain;
pub mod palette;
pub mod preferences;
pub mod state;

pub use aethermail_storage::{
    DEFAULT_FOLDERS, DEMO_ACCOUNT_ID, DraftRecord, FolderSummary, MailboxCursor, MailboxPage,
    MessageDetail, MessageSummary, MigrationCounts, MigrationFolderCount, MigrationOutcome,
    MigrationPreview, MigrationState, NewMessage, SearchHit, SearchPage, StorageError,
    StoredAttachment, StoredMessage,
};
pub use config::{ApplicationConfig, ConfigError, LocalizationSettings, UiSettings};
pub use domain::{
    Account, AccountId, AttachmentMetadata, DomainError, Draft, DraftId, EmailAddress, Folder,
    FolderId, Message, MessageId, ThreadId,
};
pub use migration::{
    MigrationError, authorize_storage_key_backup, authorize_storage_key_rotation,
    backup_storage_key_file, backup_storage_key_file_with_secret_store, check_storage_key_file,
    check_storage_key_file_with_secret_store, check_storage_key_phrase,
    check_storage_key_phrase_with_secret_store, migrate_plaintext_storage,
    migrate_plaintext_storage_with_secret_store, preview_plaintext_migration,
    read_storage_recovery_phrase, read_storage_recovery_phrase_with_secret_store,
    recover_storage_key_from_file, recover_storage_key_from_file_with_secret_store,
    recover_storage_key_from_phrase, recover_storage_key_from_phrase_with_secret_store,
    rotate_storage_key, rotate_storage_key_with_secret_store,
};
pub use palette::{PaletteCommand, filtered_commands};
pub use preferences::{
    KEY_LAST_VIEW, KEY_LOCALE, KEY_SELECTED_ACCOUNT, KEY_SELECTED_FOLDER, KEY_THEME,
    UserPreferences,
};
pub use state::{
    Action, AppError, AppMode, AppState, ComposeField, FOLDERS, FocusedPane,
    MAX_COMPOSE_BODY_BYTES, MAX_COMPOSE_SUBJECT_BYTES, MAX_COMPOSE_TO_BYTES,
    MAX_PALETTE_FILTER_BYTES, MAX_SEARCH_QUERY_BYTES, MAX_SEARCH_RESULTS, Notification,
    NotificationKind, PALETTE_COMMAND_COUNT, ScrollPositions, SearchResultItem, StorageStatus,
    reduce,
};
pub use storage::StorageAccessError;

/// Product name used in output.
pub const APP_NAME: &str = "AetherMail AI";

/// Version of the core crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Environment variable that overrides the application data directory.
pub const DATA_DIR_ENV: &str = "AETHERMAIL_DATA_DIR";

/// Startup options for the application core.
#[derive(Debug, Clone, Default)]
pub struct AppConfig {
    /// When true, safe mode denies every capability.
    pub safe_mode: bool,
    /// Override the application data directory. Used by tests and development.
    pub data_dir: Option<PathBuf>,
}

/// A started application core with its effective policy, audit log and optional
/// local storage.
#[derive(Debug)]
pub struct App {
    mode: RuntimeMode,
    policy: PolicyEngine,
    audit: AuditLog,
    storage: Option<Database>,
    phase2: Option<SqliteStore>,
}

/// Errors that stop the application from starting.
#[derive(Debug)]
pub enum StartupError {
    /// No data directory could be found. Set `AETHERMAIL_DATA_DIR`.
    DataDirUnavailable,
    /// The startup configuration is invalid.
    Config(&'static str),
    /// The local audit log could not be opened or written.
    Audit(AuditError),
    /// The local storage database could not be opened.
    Storage(StorageError),
    /// A plaintext database exists. Encrypted storage is required and there is
    /// no automatic migration.
    PlaintextStore,
    /// A migration artifact or unexpected sidecar exists in the data directory.
    MigrationIncomplete,
    /// The storage key identifier is missing for an existing database.
    KeyIdentifierMissing,
    /// The storage key identifier or key has an invalid format.
    KeyIdentifierInvalid,
    /// The database key is missing from the credential store.
    KeyMissing,
    /// The database key format is invalid.
    KeyInvalid,
    /// The database key could not be generated.
    KeyGeneration,
    /// The operating-system credential store is unavailable.
    KeyStoreUnavailable,
    /// The operating system denied access to the credential store.
    KeyStoreDenied,
    /// The operating-system credential store failed.
    KeyStoreFailed,
}

impl fmt::Display for StartupError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DataDirUnavailable => formatter.write_str(
                "no data directory is available; set AETHERMAIL_DATA_DIR or a home directory",
            ),
            Self::Config(message) => write!(formatter, "invalid configuration: {message}"),
            Self::Audit(error) => write!(formatter, "{error}"),
            Self::Storage(error) => write!(formatter, "{error}"),
            Self::PlaintextStore => formatter.write_str(
                "local storage is plaintext; run 'aethermail storage migrate --confirm' to encrypt it",
            ),
            Self::MigrationIncomplete => {
                formatter.write_str("local storage has an incomplete migration or extra database file")
            }
            Self::KeyIdentifierMissing => {
                formatter.write_str("storage key identifier is missing for the encrypted database")
            }
            Self::KeyIdentifierInvalid => {
                formatter.write_str("storage key identifier is invalid")
            }
            Self::KeyMissing => {
                formatter.write_str("database key is missing; restore the key or a backup")
            }
            Self::KeyInvalid => formatter.write_str("database key format is invalid"),
            Self::KeyGeneration => formatter.write_str("database key generation failed"),
            Self::KeyStoreUnavailable => {
                formatter.write_str("operating system credential store is unavailable")
            }
            Self::KeyStoreDenied => {
                formatter.write_str("operating system denied access to the credential store")
            }
            Self::KeyStoreFailed => {
                formatter.write_str("operating system credential store failed")
            }
        }
    }
}

impl Error for StartupError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Audit(error) => Some(error),
            Self::Storage(error) => Some(error),
            _ => None,
        }
    }
}

impl From<AuditError> for StartupError {
    fn from(error: AuditError) -> Self {
        Self::Audit(error)
    }
}

impl From<StorageError> for StartupError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl App {
    /// Start the application core with the operating-system credential store.
    ///
    /// Startup validates the configuration, resolves the data directory,
    /// prepares the runtime mode and policy, opens the local audit log and
    /// records an `app_started` event. If the policy allows `mail.sync`, startup
    /// opens the encrypted local SQLite store with the key from the credential
    /// store and records a `storage_opened` event. Safe mode stops before key
    /// or storage access.
    pub fn start(config: AppConfig) -> Result<Self, StartupError> {
        let mode = if config.safe_mode {
            RuntimeMode::Safe
        } else {
            RuntimeMode::Standard
        };
        let policy = PolicyEngine::builtin(mode);
        Self::start_inner(config, policy, None)
    }

    /// Start the application core with an explicit policy and the
    /// operating-system credential store.
    pub fn start_with_policy(
        config: AppConfig,
        policy: PolicyEngine,
    ) -> Result<Self, StartupError> {
        Self::start_inner(config, policy, None)
    }

    /// Start the application core with an injected secret store.
    ///
    /// Production callers use [`App::start`] or [`App::start_with_policy`],
    /// which use the operating-system credential store. Tests inject an
    /// in-memory store and never touch the real OS credential store.
    pub fn start_with_secret_store(
        config: AppConfig,
        secret_store: &dyn SecretStore,
    ) -> Result<Self, StartupError> {
        let mode = if config.safe_mode {
            RuntimeMode::Safe
        } else {
            RuntimeMode::Standard
        };
        let policy = PolicyEngine::builtin(mode);
        Self::start_inner(config, policy, Some(secret_store))
    }

    /// Start the application core with an explicit policy and an injected
    /// secret store.
    pub fn start_with_policy_and_secret_store(
        config: AppConfig,
        policy: PolicyEngine,
        secret_store: &dyn SecretStore,
    ) -> Result<Self, StartupError> {
        Self::start_inner(config, policy, Some(secret_store))
    }

    fn start_inner(
        config: AppConfig,
        policy: PolicyEngine,
        provided_store: Option<&dyn SecretStore>,
    ) -> Result<Self, StartupError> {
        validate_config(&config)?;
        let mode = if config.safe_mode {
            RuntimeMode::Safe
        } else {
            RuntimeMode::Standard
        };
        if policy.mode() != mode {
            return Err(StartupError::Config(
                "policy mode does not match startup mode",
            ));
        }
        let data_dir = match config.data_dir {
            Some(directory) => directory,
            None => default_data_dir()?,
        };
        let audit = AuditLog::open(&data_dir)?;

        audit.append(
            AuditAction::AppStarted,
            &format!("version={VERSION}; mode={}", mode.as_str()),
        )?;

        let (storage, phase2) = if policy.check(Capability::MailSync) == Decision::Allow {
            let (database, store) = open_encrypted_storage(&data_dir, &audit, provided_store)?;
            (Some(database), Some(store))
        } else {
            (None, None)
        };

        Ok(Self {
            mode,
            policy,
            audit,
            storage,
            phase2,
        })
    }

    /// The mode the application started in.
    pub fn mode(&self) -> RuntimeMode {
        self.mode
    }

    /// The effective built-in policy.
    pub fn policy(&self) -> &PolicyEngine {
        &self.policy
    }

    /// The local audit log.
    pub fn audit(&self) -> &AuditLog {
        &self.audit
    }
}

fn open_encrypted_storage(
    data_dir: &Path,
    audit: &AuditLog,
    provided_store: Option<&dyn SecretStore>,
) -> Result<(Database, SqliteStore), StartupError> {
    let database_path = data_dir.join(DATABASE_FILE_NAME);
    let mut slot: Option<SecretStoreSlot<'_>> = None;
    let state = match inspect_migration_state(&database_path) {
        Ok(state) => state,
        Err(StorageError::RotationRecoveryRequired) => {
            let opened = open_store_slot_or_failure(provided_store, audit, "startup")?;
            rotation::recover_interrupted_rotation_with_store(data_dir, opened.store(), audit)?;
            slot = Some(opened);
            inspect_migration_state(&database_path).map_err(startup_state_error)?
        }
        Err(error) => return Err(startup_state_error(error)),
    };
    match state {
        MigrationState::Plaintext => {
            audit.append(
                AuditAction::MigrationBlocked,
                "stage=startup; reason=plaintext_store",
            )?;
            return Err(StartupError::PlaintextStore);
        }
        MigrationState::Missing => reject_sidecars_for_new_store(&database_path)?,
        MigrationState::Encrypted => {}
        MigrationState::PlaintextWithTemp
        | MigrationState::EncryptedWithOld
        | MigrationState::InterruptedSwap
        | MigrationState::OldWithoutActive
        | MigrationState::RecoveryRequired => return Err(StartupError::MigrationIncomplete),
    }
    let opened = match slot {
        Some(opened) => opened,
        None => {
            let opened = open_store_slot_or_failure(provided_store, audit, "startup")?;
            rotation::recover_interrupted_rotation_with_store(data_dir, opened.store(), audit)?;
            opened
        }
    };

    let key = resolve_database_key(
        data_dir,
        state == MigrationState::Encrypted,
        audit,
        Some(opened.store()),
        "startup",
    )?;
    let database = match Database::open_encrypted(&database_path, &key) {
        Ok(database) => database,
        Err(StorageError::Unreadable) => {
            return key_failure_at(
                audit,
                "startup",
                "storage_unreadable",
                StartupError::Storage(StorageError::Unreadable),
            );
        }
        Err(error) => return Err(StartupError::Storage(error)),
    };
    let schema = database.schema_version()?;
    audit.append(AuditAction::StorageOpened, &format!("schema={schema}"))?;
    let store = SqliteStore::new_encrypted(&database_path, &key);
    Ok((database, store))
}

fn startup_state_error(error: StorageError) -> StartupError {
    match error {
        StorageError::MigrationRecoveryRequired => StartupError::MigrationIncomplete,
        error => StartupError::Storage(error),
    }
}

pub(crate) enum SecretStoreSlot<'a> {
    Provided(&'a dyn SecretStore),
    Owned(Box<dyn SecretStore>),
}

impl SecretStoreSlot<'_> {
    pub(crate) fn store(&self) -> &dyn SecretStore {
        match self {
            Self::Provided(store) => *store,
            Self::Owned(store) => store.as_ref(),
        }
    }
}

pub(crate) fn open_secret_store_slot<'a>(
    provided_store: Option<&'a dyn SecretStore>,
) -> Result<SecretStoreSlot<'a>, SecretStoreError> {
    match provided_store {
        Some(store) => Ok(SecretStoreSlot::Provided(store)),
        None => Ok(SecretStoreSlot::Owned(open_default_secret_store()?)),
    }
}

fn open_store_slot_or_failure<'a>(
    provided_store: Option<&'a dyn SecretStore>,
    audit: &AuditLog,
    stage: &str,
) -> Result<SecretStoreSlot<'a>, StartupError> {
    match open_secret_store_slot(provided_store) {
        Ok(slot) => Ok(slot),
        Err(error) => secret_store_failure_at(audit, stage, &error),
    }
}

pub(crate) fn secret_store_startup_error(error: &SecretStoreError) -> StartupError {
    match error {
        SecretStoreError::Unavailable(_) => StartupError::KeyStoreUnavailable,
        SecretStoreError::Denied(_) => StartupError::KeyStoreDenied,
        _ => StartupError::KeyStoreFailed,
    }
}

fn resolve_database_key(
    data_dir: &Path,
    encrypted: bool,
    audit: &AuditLog,
    provided_store: Option<&dyn SecretStore>,
    stage: &str,
) -> Result<DatabaseKey, StartupError> {
    // Key identifier and credential-store key creation must be serialized
    // across processes. An existing encrypted store only reads its key here,
    // so it does not take the exclusive creation lock.
    let _creation_lock = if encrypted {
        None
    } else {
        Some(aethermail_storage::acquire_exclusive(data_dir).map_err(StartupError::Storage)?)
    };
    let key_id_path = data_dir.join(STORAGE_KEY_ID_FILE_NAME);
    let key_id = resolve_key_identifier(&key_id_path, encrypted, audit, stage)?;
    let secret_id = key_id.secret_id();

    let slot = match open_secret_store_slot(provided_store) {
        Ok(slot) => slot,
        Err(error) => return secret_store_failure_at(audit, stage, &error),
    };
    let secret_store = slot.store();

    match secret_store.get(&secret_id) {
        Ok(Some(value)) => match DatabaseKey::decode(&value) {
            Ok(key) => Ok(key),
            Err(_) => key_failure_at(audit, stage, "key_invalid", StartupError::KeyInvalid),
        },
        Ok(None) if encrypted => {
            key_failure_at(audit, stage, "key_missing", StartupError::KeyMissing)
        }
        Ok(None) => {
            let key = match DatabaseKey::generate() {
                Ok(key) => key,
                Err(_) => {
                    return key_failure_at(
                        audit,
                        stage,
                        "key_generation_failed",
                        StartupError::KeyGeneration,
                    );
                }
            };
            if let Err(error) = secret_store.set(&secret_id, &key.encode()) {
                return secret_store_failure_at(audit, stage, &error);
            }
            Ok(key)
        }
        Err(error) => secret_store_failure_at(audit, stage, &error),
    }
}

fn reject_sidecars_for_new_store(path: &Path) -> Result<(), StartupError> {
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut name = path.as_os_str().to_os_string();
        name.push(suffix);
        match fs::symlink_metadata(PathBuf::from(name)) {
            Ok(_) => return Err(StartupError::Storage(StorageError::Unreadable)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(StartupError::Storage(StorageError::IoFailed)),
        }
    }
    Ok(())
}

fn resolve_key_identifier(
    key_id_path: &Path,
    encrypted: bool,
    audit: &AuditLog,
    stage: &str,
) -> Result<StorageKeyId, StartupError> {
    match read_storage_key_id(key_id_path) {
        Ok(Some(key_id)) => Ok(key_id),
        Ok(None) if encrypted => key_failure_at(
            audit,
            stage,
            "key_identifier_missing",
            StartupError::KeyIdentifierMissing,
        ),
        Ok(None) => match StorageKeyId::generate() {
            Ok(key_id) => match create_storage_key_id(key_id_path, &key_id) {
                Ok(()) => Ok(key_id),
                Err(_) => match read_storage_key_id(key_id_path) {
                    Ok(Some(key_id)) => Ok(key_id),
                    _ => key_failure_at(
                        audit,
                        stage,
                        "key_identifier_invalid",
                        StartupError::KeyIdentifierInvalid,
                    ),
                },
            },
            Err(KeyError::GenerationFailed) => key_failure_at(
                audit,
                stage,
                "key_generation_failed",
                StartupError::KeyGeneration,
            ),
            Err(_) => key_failure_at(
                audit,
                stage,
                "key_identifier_invalid",
                StartupError::KeyIdentifierInvalid,
            ),
        },
        Err(_) => key_failure_at(
            audit,
            stage,
            "key_identifier_invalid",
            StartupError::KeyIdentifierInvalid,
        ),
    }
}

fn key_failure_at<T>(
    audit: &AuditLog,
    stage: &str,
    reason: &str,
    error: StartupError,
) -> Result<T, StartupError> {
    audit.append(
        AuditAction::KeyFailure,
        &format!("stage={stage}; reason={reason}"),
    )?;
    Err(error)
}

fn secret_store_failure_at<T>(
    audit: &AuditLog,
    stage: &str,
    error: &SecretStoreError,
) -> Result<T, StartupError> {
    let (reason, startup_error) = match error {
        SecretStoreError::Unavailable(_) => (
            "credential_store_unavailable",
            StartupError::KeyStoreUnavailable,
        ),
        SecretStoreError::Denied(_) => ("credential_store_denied", StartupError::KeyStoreDenied),
        SecretStoreError::InvalidId => ("credential_id_invalid", StartupError::KeyStoreFailed),
        SecretStoreError::Backend(_) => ("credential_store_failed", StartupError::KeyStoreFailed),
    };
    key_failure_at(audit, stage, reason, startup_error)
}

fn validate_config(config: &AppConfig) -> Result<(), StartupError> {
    if config
        .data_dir
        .as_ref()
        .is_some_and(|directory| directory.as_os_str().is_empty())
    {
        return Err(StartupError::Config("data directory must not be empty"));
    }
    Ok(())
}

/// Resolve the application data directory.
///
/// `AETHERMAIL_DATA_DIR` takes priority when it is set and not empty. Otherwise
/// the platform data directory is used, with `aethermail` appended.
pub fn default_data_dir() -> Result<PathBuf, StartupError> {
    if let Some(directory) = std::env::var_os(DATA_DIR_ENV).filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(directory));
    }

    let base = platform_data_dir().ok_or(StartupError::DataDirUnavailable)?;
    Ok(base.join("aethermail"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Platform {
    Windows,
    MacOs,
    Linux,
    Other,
}

impl Platform {
    fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(unix) {
            Self::Linux
        } else {
            Self::Other
        }
    }
}

fn platform_data_dir() -> Option<PathBuf> {
    platform_data_dir_for(Platform::current(), |key| std::env::var_os(key))
}

/// Resolve the base data directory for a platform using the given environment lookup.
fn platform_data_dir_for(
    platform: Platform,
    env: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    let non_empty = |key: &str| {
        env(key)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    match platform {
        Platform::Windows => non_empty("LOCALAPPDATA").or_else(|| non_empty("APPDATA")),
        Platform::MacOs => {
            non_empty("HOME").map(|home| home.join("Library").join("Application Support"))
        }
        Platform::Linux => non_empty("XDG_DATA_HOME")
            .or_else(|| non_empty("HOME").map(|home| home.join(".local").join("share"))),
        Platform::Other => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{App, AppConfig, NewMessage, StartupError, StorageAccessError};
    use aethermail_security::{
        AuditAction, Capability, DatabaseKey, Decision, MemorySecretStore, PolicyEngine,
        RuntimeMode, STORAGE_KEY_ID_FILE_NAME, SecretStore, SecretStoreError, SecretValue,
        read_storage_key_id,
    };
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;
    use std::time::{SystemTime, UNIX_EPOCH};

    use aethermail_security::KeyError;
    use aethermail_storage::StorageError;

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(label: &str) -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock is before the Unix epoch")
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "aethermail-core-{label}-{}-{unique}",
                std::process::id()
            ));
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn platform_data_dirs_follow_each_platform_rule() {
        use super::{Platform, platform_data_dir_for};
        use std::collections::BTreeMap;
        use std::ffi::OsString;

        let lookup = |entries: &BTreeMap<&str, &str>| {
            let map: BTreeMap<String, String> = entries
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect();
            move |key: &str| map.get(key).map(OsString::from)
        };

        let windows = BTreeMap::from([
            ("LOCALAPPDATA", "local-app-data"),
            ("APPDATA", "roaming-app-data"),
        ]);
        assert_eq!(
            platform_data_dir_for(Platform::Windows, lookup(&windows)),
            Some(PathBuf::from("local-app-data"))
        );
        let roaming = BTreeMap::from([("LOCALAPPDATA", ""), ("APPDATA", "roaming-app-data")]);
        assert_eq!(
            platform_data_dir_for(Platform::Windows, lookup(&roaming)),
            Some(PathBuf::from("roaming-app-data"))
        );
        assert_eq!(
            platform_data_dir_for(Platform::Windows, lookup(&BTreeMap::new())),
            None
        );

        let macos = BTreeMap::from([("HOME", "home-dir")]);
        assert_eq!(
            platform_data_dir_for(Platform::MacOs, lookup(&macos)),
            Some(
                PathBuf::from("home-dir")
                    .join("Library")
                    .join("Application Support")
            )
        );
        assert_eq!(
            platform_data_dir_for(Platform::MacOs, lookup(&BTreeMap::new())),
            None
        );

        let linux_xdg = BTreeMap::from([("XDG_DATA_HOME", "xdg-dir"), ("HOME", "home-dir")]);
        assert_eq!(
            platform_data_dir_for(Platform::Linux, lookup(&linux_xdg)),
            Some(PathBuf::from("xdg-dir"))
        );
        assert_eq!(
            platform_data_dir_for(Platform::Linux, lookup(&macos)),
            Some(PathBuf::from("home-dir").join(".local").join("share"))
        );
        assert_eq!(
            platform_data_dir_for(Platform::Linux, lookup(&BTreeMap::new())),
            None
        );
        assert_eq!(
            platform_data_dir_for(Platform::Other, lookup(&linux_xdg)),
            None
        );
    }

    fn test_store() -> &'static MemorySecretStore {
        static STORE: OnceLock<MemorySecretStore> = OnceLock::new();
        STORE.get_or_init(MemorySecretStore::new)
    }

    fn start_app(dir: &TestDir, safe_mode: bool) -> App {
        App::start_with_secret_store(
            AppConfig {
                safe_mode,
                data_dir: Some(dir.path().to_path_buf()),
            },
            test_store(),
        )
        .expect("start app")
    }

    fn message(id: &str, account_id: &str) -> NewMessage {
        NewMessage {
            id: id.to_owned(),
            account_id: account_id.to_owned(),
            folder: "INBOX".to_owned(),
            remote_uid: None,
            subject: "Subject".to_owned(),
            sender: "sender@example.com".to_owned(),
            recipients: "recipient@example.com".to_owned(),
            body: "Body".to_owned(),
            received_at: "2026-12-01T10:00:00Z".to_owned(),
            is_read: false,
        }
    }

    #[test]
    fn empty_config_data_dir_is_rejected() {
        let error = App::start(AppConfig {
            safe_mode: false,
            data_dir: Some(PathBuf::new()),
        })
        .expect_err("empty data directory should fail");

        assert_eq!(
            error.to_string(),
            "invalid configuration: data directory must not be empty"
        );
        match error {
            StartupError::Config(message) => {
                assert_eq!(message, "data directory must not be empty");
            }
            other => panic!("expected a config error, got {other:?}"),
        }
    }

    #[test]
    fn start_with_policy_rejects_mismatched_mode() {
        let dir = TestDir::new("mode-mismatch");
        let result = App::start_with_policy(
            AppConfig {
                safe_mode: true,
                data_dir: Some(dir.path().to_path_buf()),
            },
            PolicyEngine::builtin(RuntimeMode::Standard),
        );

        assert!(matches!(
            result,
            Err(StartupError::Config(
                "policy mode does not match startup mode"
            ))
        ));
        assert!(!dir.path().join("audit.jsonl").exists());
    }

    #[test]
    fn storage_open_failure_stops_startup() {
        let dir = TestDir::new("storage-failure");
        fs::create_dir_all(dir.path()).expect("create data directory");
        fs::create_dir(dir.path().join("aethermail.sqlite")).expect("create invalid database path");

        let result = App::start_with_secret_store(
            AppConfig {
                safe_mode: false,
                data_dir: Some(dir.path().to_path_buf()),
            },
            test_store(),
        );
        assert!(matches!(result, Err(StartupError::Storage(_))));

        let raw = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit log");
        assert!(raw.contains("app_started"));
    }

    #[test]
    fn standard_start_opens_storage_and_writes_audit_event() {
        let dir = TestDir::new("standard-start");
        let app = start_app(&dir, false);

        assert_eq!(app.mode(), RuntimeMode::Standard);
        assert!(dir.path().join("aethermail.sqlite").is_file());

        let events = app.audit().tail(10).expect("read audit log");
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].action, AuditAction::AppStarted);
        assert_eq!(events[1].action, AuditAction::StorageOpened);
        assert_eq!(events[1].detail, "schema=2");
    }

    #[test]
    fn safe_mode_start_denies_all_capabilities_and_writes_audit_event() {
        let dir = TestDir::new("safe-mode");
        let app = start_app(&dir, true);

        assert_eq!(app.mode(), RuntimeMode::Safe);
        for capability in Capability::ALL {
            assert_eq!(
                app.policy().check(capability),
                Decision::Deny,
                "{capability}"
            );
        }

        assert!(!dir.path().join("aethermail.sqlite").exists());
        let events = app.audit().tail(10).expect("read audit log");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].action, AuditAction::AppStarted);
        assert!(events[0].detail.contains("mode=safe_mode"));
    }

    #[test]
    fn safe_mode_storage_access_is_denied_and_audited() {
        let dir = TestDir::new("safe-denied");
        let app = start_app(&dir, true);

        let error = app
            .list_messages("account-1", "INBOX", 10, None)
            .expect_err("storage access should be denied");
        match error {
            StorageAccessError::Denied {
                operation,
                capability,
            } => {
                assert_eq!(operation, "list");
                assert_eq!(capability, Capability::MailSync);
            }
            other => panic!("expected a policy denial, got {other:?}"),
        }

        assert!(!dir.path().join("aethermail.sqlite").exists());
        let events = app.audit().tail(10).expect("read audit log");
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].action, AuditAction::AppStarted);
        assert_eq!(events[1].action, AuditAction::StorageDenied);
        assert_eq!(
            events[1].detail,
            "operation=list; account=redacted; folder=INBOX; limit=10; capability=mail.sync; mode=safe_mode"
        );
    }

    #[test]
    fn guard_audits_reads_and_writes_without_query_text() {
        let dir = TestDir::new("guard");
        let app = start_app(&dir, false);

        app.insert_message(&message("m1", "account-1"))
            .expect("insert message");
        assert!(
            app.search_messages("account-1", "secretquery", 10)
                .expect("search messages")
                .is_empty()
        );
        let page = app
            .list_messages("account-1", "INBOX", 10, None)
            .expect("list messages");
        assert_eq!(page.messages.len(), 1);
        let stored = app
            .get_message("account-1", "m1")
            .expect("get message")
            .expect("message");
        assert_eq!(stored.subject, "Subject");
        assert!(
            app.delete_message("account-1", "m1")
                .expect("delete message")
        );

        let events = app.audit().tail(20).expect("read audit log");
        let actions: Vec<AuditAction> = events.iter().map(|event| event.action).collect();
        assert_eq!(
            actions,
            vec![
                AuditAction::AppStarted,
                AuditAction::StorageOpened,
                AuditAction::StorageWrite,
                AuditAction::StorageRead,
                AuditAction::StorageRead,
                AuditAction::StorageRead,
                AuditAction::StorageWrite,
            ]
        );
        assert_eq!(
            events[2].detail,
            "operation=insert; account=redacted; message=m1"
        );
        assert_eq!(
            events[3].detail,
            "operation=search; account=redacted; limit=10"
        );
        assert_eq!(
            events[4].detail,
            "operation=list; account=redacted; folder=INBOX; limit=10"
        );
        assert_eq!(
            events[5].detail,
            "operation=get; account=redacted; message=m1"
        );
        assert_eq!(
            events[6].detail,
            "operation=delete; account=redacted; message=m1"
        );
        assert!(
            !events
                .iter()
                .any(|event| event.detail.contains("secretquery"))
        );
    }

    #[test]
    fn audit_failure_prevents_storage_access() {
        let dir = TestDir::new("audit-failure");
        let app = start_app(&dir, false);
        let audit_path = app.audit().path().to_path_buf();
        fs::remove_file(&audit_path).expect("remove audit log");
        fs::create_dir(&audit_path).expect("replace audit log with a directory");

        let result = app.insert_message(&message("m1", "account-1"));
        assert!(matches!(result, Err(StorageAccessError::Audit(_))));

        fs::remove_dir(&audit_path).expect("remove audit directory");
        assert!(
            app.get_message("account-1", "m1")
                .expect("get message")
                .is_none()
        );
    }

    #[test]
    fn get_and_delete_are_scoped_to_account() {
        let dir = TestDir::new("account-scope");
        let app = start_app(&dir, false);
        app.insert_message(&message("b1", "account-2"))
            .expect("insert message");

        assert!(
            app.get_message("account-1", "b1")
                .expect("get other account")
                .is_none()
        );
        assert!(
            !app.delete_message("account-1", "b1")
                .expect("delete other account")
        );
        assert!(
            app.get_message("account-2", "b1")
                .expect("get own account")
                .is_some()
        );
        assert!(
            app.delete_message("account-2", "b1")
                .expect("delete own account")
        );

        let events = app.audit().tail(20).expect("read audit log");
        assert!(
            events
                .iter()
                .any(|event| event.detail == "operation=get; account=redacted; message=b1")
        );
        assert!(
            events
                .iter()
                .any(|event| event.detail == "operation=delete; account=redacted; message=b1")
        );
    }
    fn storage_files(dir: &TestDir) -> Vec<(String, Vec<u8>)> {
        let mut files: Vec<(String, Vec<u8>)> = fs::read_dir(dir.path())
            .expect("list data directory")
            .filter_map(|entry| {
                let entry = entry.expect("entry");
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with("aethermail.sqlite") || name == STORAGE_KEY_ID_FILE_NAME {
                    Some((name, fs::read(entry.path()).expect("read data file")))
                } else {
                    None
                }
            })
            .collect();
        files.sort_by(|left, right| left.0.cmp(&right.0));
        files
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack
            .windows(needle.len())
            .any(|window| window == needle)
    }

    fn start_with_store(dir: &TestDir, store: &MemorySecretStore) -> Result<App, StartupError> {
        App::start_with_secret_store(
            AppConfig {
                safe_mode: false,
                data_dir: Some(dir.path().to_path_buf()),
            },
            store,
        )
    }

    #[test]
    fn first_start_creates_encrypted_database_key_and_identifier() {
        let dir = TestDir::new("encrypted-first");
        let store = MemorySecretStore::new();
        let app = start_with_store(&dir, &store).expect("start app");
        assert_eq!(app.mode(), RuntimeMode::Standard);

        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id exists");
        assert!(key_id.encode().starts_with("v1:"));
        let secret = store
            .get(&key_id.secret_id())
            .expect("read key")
            .expect("key exists");
        let key = DatabaseKey::decode(&secret).expect("valid key format");
        assert_eq!(key.expose_for_storage().len(), 32);

        let database_bytes = fs::read(dir.path().join("aethermail.sqlite")).expect("read db");
        assert!(database_bytes.len() > 4096);
        assert!(!contains(&database_bytes, b"SQLite format 3\0"));
        for file in storage_files(&dir) {
            assert!(!contains(&file.1, b"SQLite format 3\0"));
            assert!(!contains(&file.1, secret.expose().as_bytes()));
        }
        let events = app.audit().tail(10).expect("read audit");
        assert_eq!(events.len(), 2);
        assert_eq!(events[1].action, AuditAction::StorageOpened);
        assert_eq!(events[1].detail, "schema=2");
    }

    #[test]
    fn first_start_requires_exclusive_lock_before_key_creation() {
        let dir = TestDir::new("encrypted-first-lock");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let store = MemorySecretStore::new();
        let lock = aethermail_storage::acquire_exclusive(dir.path()).expect("exclusive lock");

        let error = start_with_store(&dir, &store)
            .expect_err("first start must fail while the lock is held");
        assert!(matches!(error, StartupError::Storage(StorageError::InUse)));
        assert!(!dir.path().join(STORAGE_KEY_ID_FILE_NAME).exists());
        assert!(!dir.path().join("aethermail.sqlite").exists());
        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("app_started"));

        drop(lock);
        let app = start_with_store(&dir, &store).expect("start after lock release");
        assert_eq!(app.mode(), RuntimeMode::Standard);
        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id exists");
        assert!(store.get(&key_id.secret_id()).expect("read key").is_some());
    }

    #[test]
    fn audit_redacts_email_style_account_identifiers() {
        let dir = TestDir::new("audit-account-redaction");
        let app = start_app(&dir, false);
        let account = "alice@example.com";

        app.insert_message(&message("m1", account))
            .expect("insert message");
        let page = app
            .list_messages(account, "INBOX", 10, None)
            .expect("list messages");
        assert_eq!(page.messages.len(), 1);
        assert!(
            app.get_message(account, "m1")
                .expect("get message")
                .is_some()
        );
        assert_eq!(
            app.search_messages(account, "Body", 10)
                .expect("search messages")
                .len(),
            1
        );
        assert!(app.delete_message(account, "m1").expect("delete message"));

        let raw = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(!raw.contains(account));
        assert!(!raw.contains("alice"));
        assert!(raw.contains("account=redacted"));
    }

    #[test]
    fn restart_reuses_key_and_keeps_encrypted_message_content() {
        let dir = TestDir::new("encrypted-restart");
        let store = MemorySecretStore::new();
        let mut new_message = message("m1", "account-1");
        new_message.subject = "persisted secret subject".to_owned();
        new_message.body = "persisted secret body".to_owned();
        {
            let app = start_with_store(&dir, &store).expect("start app");
            app.insert_message(&new_message).expect("insert message");
        }
        let bytes = fs::read(dir.path().join("aethermail.sqlite")).expect("read db");
        assert!(!contains(&bytes, b"persisted secret subject"));
        assert!(!contains(&bytes, b"persisted secret body"));
        assert!(!contains(&bytes, b"SQLite format 3\0"));

        let reopened = start_with_store(&dir, &store).expect("reopen app");
        let stored = reopened
            .get_message("account-1", "m1")
            .expect("get message")
            .expect("message");
        assert_eq!(stored.subject, "persisted secret subject");
        assert_eq!(stored.body, "persisted secret body");
    }

    #[test]
    fn missing_key_fails_closed_and_does_not_replace_the_key() {
        let dir = TestDir::new("missing-key");
        let store = MemorySecretStore::new();
        start_with_store(&dir, &store).expect("start app");
        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id exists");
        store.delete(&key_id.secret_id()).expect("delete key");
        let before = storage_files(&dir);

        let error = start_with_store(&dir, &store).expect_err("missing key must fail");
        assert!(matches!(error, StartupError::KeyMissing));
        assert_eq!(
            error.to_string(),
            "database key is missing; restore the key or a backup"
        );
        assert!(store.get(&key_id.secret_id()).expect("read key").is_none());
        assert_eq!(storage_files(&dir), before);

        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("key_failure"));
        assert!(audit.contains("reason=key_missing"));
        assert!(!audit.contains(key_id.encode().as_str()));
        assert!(!audit.contains(&key_id.encode()));
    }

    #[test]
    fn missing_key_identifier_fails_closed_and_is_not_recreated() {
        let dir = TestDir::new("missing-key-id");
        let store = MemorySecretStore::new();
        start_with_store(&dir, &store).expect("start app");
        let key_id_path = dir.path().join(STORAGE_KEY_ID_FILE_NAME);
        fs::remove_file(&key_id_path).expect("remove key id");
        let before = storage_files(&dir);

        let error = start_with_store(&dir, &store).expect_err("missing key id must fail");
        assert!(matches!(error, StartupError::KeyIdentifierMissing));
        assert!(!key_id_path.exists());
        assert_eq!(storage_files(&dir), before);
        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("reason=key_identifier_missing"));
    }

    #[test]
    fn plaintext_database_is_rejected_without_changes() {
        let dir = TestDir::new("plaintext-reject");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        let mut plaintext = b"SQLite format 3\0".to_vec();
        plaintext.extend_from_slice(b"plaintext marker content");
        fs::write(&path, &plaintext).expect("write plaintext db");
        let store = MemorySecretStore::new();
        let before = fs::read(&path).expect("read db");

        let error = start_with_store(&dir, &store).expect_err("plaintext must fail");
        assert!(matches!(error, StartupError::PlaintextStore));
        assert!(error.to_string().contains("plaintext"));
        assert_eq!(fs::read(&path).expect("read db"), before);
        assert!(!dir.path().join(STORAGE_KEY_ID_FILE_NAME).exists());
        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("migration_blocked"));
        assert!(audit.contains("reason=plaintext_store"));
    }

    #[test]
    fn wrong_key_fails_as_unreadable_without_changing_files() {
        let dir = TestDir::new("wrong-core-key");
        let store = MemorySecretStore::new();
        start_with_store(&dir, &store).expect("start app");
        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id exists");
        let other = DatabaseKey::from_fixed_bytes_for_tests([0x3c; 32]);
        store
            .set(&key_id.secret_id(), &other.encode())
            .expect("replace with wrong key");
        let before = storage_files(&dir);

        let error = start_with_store(&dir, &store).expect_err("wrong key must fail");
        assert!(matches!(
            error,
            StartupError::Storage(StorageError::Unreadable)
        ));
        assert_eq!(error.to_string(), "storage is unreadable");
        assert_eq!(storage_files(&dir), before);
        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("reason=storage_unreadable"));
        assert!(!audit.contains(other.encode().expose()));
    }

    struct FailingStore(SecretStoreError);

    impl SecretStore for FailingStore {
        fn set(
            &self,
            _id: &aethermail_security::SecretId,
            _value: &SecretValue,
        ) -> Result<(), SecretStoreError> {
            Err(self.0.clone())
        }

        fn get(
            &self,
            _id: &aethermail_security::SecretId,
        ) -> Result<Option<SecretValue>, SecretStoreError> {
            Err(self.0.clone())
        }

        fn delete(&self, _id: &aethermail_security::SecretId) -> Result<(), SecretStoreError> {
            Err(self.0.clone())
        }
    }

    #[test]
    fn unavailable_and_denied_credential_stores_fail_closed() {
        for (error, expected, text) in [
            (
                SecretStoreError::Unavailable("no session bus".to_owned()),
                StartupError::KeyStoreUnavailable,
                "operating system credential store is unavailable",
            ),
            (
                SecretStoreError::Denied("locked".to_owned()),
                StartupError::KeyStoreDenied,
                "operating system denied access to the credential store",
            ),
            (
                SecretStoreError::Backend("internal detail".to_owned()),
                StartupError::KeyStoreFailed,
                "operating system credential store failed",
            ),
        ] {
            let dir = TestDir::new("store-error");
            let store = FailingStore(error);
            let result = App::start_with_secret_store(
                AppConfig {
                    safe_mode: false,
                    data_dir: Some(dir.path().to_path_buf()),
                },
                &store,
            );
            let error = result.expect_err("credential store failure must stop startup");
            assert_eq!(error.to_string(), text);
            assert!(std::error::Error::source(&error).is_none());
            match expected {
                StartupError::KeyStoreUnavailable => {
                    assert!(matches!(error, StartupError::KeyStoreUnavailable));
                }
                StartupError::KeyStoreDenied => {
                    assert!(matches!(error, StartupError::KeyStoreDenied));
                }
                _ => assert!(matches!(error, StartupError::KeyStoreFailed)),
            }
            assert!(!dir.path().join("aethermail.sqlite").exists());
            let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
            assert!(audit.contains("key_failure"));
            assert!(!audit.contains("no session bus"));
            assert!(!audit.contains("internal detail"));
        }
    }

    #[test]
    fn safe_mode_does_not_create_key_metadata_or_call_the_store() {
        let dir = TestDir::new("safe-no-key");
        let store = FailingStore(SecretStoreError::Unavailable(
            "must not be called".to_owned(),
        ));
        let app = App::start_with_secret_store(
            AppConfig {
                safe_mode: true,
                data_dir: Some(dir.path().to_path_buf()),
            },
            &store,
        )
        .expect("safe mode start");
        assert_eq!(app.mode(), RuntimeMode::Safe);
        assert!(!dir.path().join(STORAGE_KEY_ID_FILE_NAME).exists());
        assert!(!dir.path().join("aethermail.sqlite").exists());
        assert!(!dir.path().join("storage.key-id").exists());
    }

    #[test]
    fn key_errors_do_not_expose_key_material() {
        let value = SecretValue::new(format!(
            "v1:{}",
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        ));
        let key = DatabaseKey::decode(&value).expect("decode");
        assert_eq!(format!("{value:?}"), "SecretValue([REDACTED])");
        assert!(!format!("{value:?}").contains("0123456789"));
        assert!(!format!("{:?}", key.encode()).contains("0123456789"));
        assert_eq!(key.expose_for_storage().len(), 32);
        assert_eq!(
            KeyError::InvalidFormat.to_string(),
            "database key storage format is invalid"
        );
    }
}
