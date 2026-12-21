// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Core-owned policy, audit and key flow for plaintext migration.

use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};

use aethermail_security::{
    AuditAction, AuditError, AuditLog, Capability, Decision, PolicyEngine, RuntimeMode, SecretStore,
};
use aethermail_storage::{
    MigrationOutcome, MigrationPreview, MigrationState, StorageError, inspect_migration_state,
    migrate_plaintext_database, preview_plaintext_migration as preview_storage_migration,
};

use crate::storage::DATABASE_FILE_NAME;
use crate::{
    AppConfig, StartupError, VERSION, default_data_dir, resolve_database_key, validate_config,
};

/// Errors from previewing or running plaintext migration.
#[derive(Debug)]
pub enum MigrationError {
    /// Startup configuration, audit or key handling failed.
    Startup(StartupError),
    /// Policy denied migration before any file or key access.
    Denied {
        /// Operation name used in audit output.
        operation: &'static str,
        /// Capability that was denied.
        capability: Capability,
    },
    /// The storage layer could not preview or migrate the database.
    Storage(StorageError),
}

impl fmt::Display for MigrationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Startup(error) => write!(formatter, "{error}"),
            Self::Denied {
                operation,
                capability,
            } => write!(
                formatter,
                "storage access denied by policy: operation={operation}; capability={capability}"
            ),
            Self::Storage(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for MigrationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Startup(error) => Some(error),
            Self::Denied { .. } => None,
            Self::Storage(error) => Some(error),
        }
    }
}

impl From<StartupError> for MigrationError {
    fn from(error: StartupError) -> Self {
        Self::Startup(error)
    }
}

fn audit_error(error: AuditError) -> MigrationError {
    MigrationError::Startup(StartupError::Audit(error))
}

fn prepare_context(
    config: &AppConfig,
    policy: &PolicyEngine,
) -> Result<(PathBuf, RuntimeMode), MigrationError> {
    validate_config(config)?;
    let mode = if config.safe_mode {
        RuntimeMode::Safe
    } else {
        RuntimeMode::Standard
    };
    if policy.mode() != mode {
        return Err(MigrationError::Startup(StartupError::Config(
            "policy mode does not match startup mode",
        )));
    }
    let data_dir = match &config.data_dir {
        Some(directory) => directory.clone(),
        None => default_data_dir()?,
    };
    Ok((data_dir, mode))
}

fn open_audit(data_dir: &Path, mode: RuntimeMode) -> Result<AuditLog, MigrationError> {
    let audit = AuditLog::open(data_dir).map_err(audit_error)?;
    audit
        .append(
            AuditAction::AppStarted,
            &format!("version={VERSION}; mode={}", mode.as_str()),
        )
        .map_err(audit_error)?;
    Ok(audit)
}

fn authorize_migration(
    audit: &AuditLog,
    policy: &PolicyEngine,
    mode: RuntimeMode,
) -> Result<(), MigrationError> {
    if policy.check(Capability::MailSync) == Decision::Deny {
        audit
            .append(
                AuditAction::StorageDenied,
                &format!(
                    "operation=migrate; capability={}; mode={}",
                    Capability::MailSync,
                    mode.as_str()
                ),
            )
            .map_err(audit_error)?;
        return Err(MigrationError::Denied {
            operation: "migrate",
            capability: Capability::MailSync,
        });
    }
    Ok(())
}

/// Preview a pending plaintext migration without reading the key or changing
/// any data file. Safe mode denies this before file inspection.
pub fn preview_plaintext_migration(
    config: AppConfig,
    policy: PolicyEngine,
) -> Result<MigrationPreview, MigrationError> {
    let (data_dir, mode) = prepare_context(&config, &policy)?;
    let audit = open_audit(&data_dir, mode)?;
    authorize_migration(&audit, &policy, mode)?;
    let database_path = data_dir.join(DATABASE_FILE_NAME);
    preview_storage_migration(&database_path).map_err(MigrationError::Storage)
}

/// Run an explicit plaintext migration with the operating-system credential
/// store. The caller must have already obtained explicit confirmation.
pub fn migrate_plaintext_storage(
    config: AppConfig,
    policy: PolicyEngine,
) -> Result<MigrationOutcome, MigrationError> {
    run_migration(config, policy, None)
}

/// Run an explicit plaintext migration with an injected secret store.
///
/// Tests use an in-memory store and never touch the real OS credential store.
pub fn migrate_plaintext_storage_with_secret_store(
    config: AppConfig,
    policy: PolicyEngine,
    secret_store: &dyn SecretStore,
) -> Result<MigrationOutcome, MigrationError> {
    run_migration(config, policy, Some(secret_store))
}

fn run_migration(
    config: AppConfig,
    policy: PolicyEngine,
    provided_store: Option<&dyn SecretStore>,
) -> Result<MigrationOutcome, MigrationError> {
    let (data_dir, mode) = prepare_context(&config, &policy)?;
    let audit = open_audit(&data_dir, mode)?;
    authorize_migration(&audit, &policy, mode)?;
    let database_path = data_dir.join(DATABASE_FILE_NAME);
    let state = inspect_migration_state(&database_path).map_err(MigrationError::Storage)?;
    let (encrypted, stage) = match state {
        MigrationState::Plaintext => (false, "migrate"),
        MigrationState::PlaintextWithTemp | MigrationState::InterruptedSwap => (false, "recovery"),
        MigrationState::EncryptedWithOld => (true, "recovery"),
        MigrationState::RecoveryRequired => {
            audit
                .append(
                    AuditAction::MigrationBlocked,
                    "stage=migration; reason=recovery_required",
                )
                .map_err(audit_error)?;
            return Err(MigrationError::Storage(
                StorageError::MigrationRecoveryRequired,
            ));
        }
        MigrationState::Missing | MigrationState::Encrypted => {
            return Err(MigrationError::Storage(StorageError::MigrationNotNeeded));
        }
    };
    let key = resolve_database_key(&data_dir, encrypted, &audit, provided_store, "migration")?;
    audit
        .append(
            AuditAction::MigrationStarted,
            &format!("stage={stage}; format_version=1"),
        )
        .map_err(audit_error)?;

    match migrate_plaintext_database(&database_path, &key) {
        Ok(outcome) => {
            let counts = outcome.counts;
            audit
                .append(
                    AuditAction::MigrationCompleted,
                    &format!(
                        "format_version=1; schema={}; messages={}; accounts={}; folders={}; drafts={}; preferences={}; attachments={}",
                        outcome.schema_version,
                        counts.messages,
                        counts.accounts,
                        counts.folders,
                        counts.drafts,
                        counts.preferences,
                        counts.attachments
                    ),
                )
                .map_err(audit_error)?;
            Ok(outcome)
        }
        Err(error) => {
            audit
                .append(
                    AuditAction::MigrationFailed,
                    &format!("stage=migrate; reason={}", migration_reason(error)),
                )
                .map_err(audit_error)?;
            Err(MigrationError::Storage(error))
        }
    }
}

fn migration_reason(error: StorageError) -> &'static str {
    match error {
        StorageError::Unreadable => "storage_unreadable",
        StorageError::InUse => "storage_in_use",
        StorageError::InvalidPath => "invalid_path",
        StorageError::TempStoreFailed => "temp_store_failed",
        StorageError::IoFailed => "io_failed",
        StorageError::OperationFailed => "operation_failed",
        StorageError::MigrationFailed { .. } => "schema_migration_failed",
        StorageError::SchemaMismatch { .. } => "schema_mismatch",
        StorageError::SchemaTooNew { .. } => "schema_too_new",
        StorageError::MigrationNotNeeded => "migration_not_needed",
        StorageError::MigrationSourceInvalid => "migration_source_invalid",
        StorageError::MigrationRecoveryRequired => "migration_recovery_required",
        StorageError::MigrationNotCompleted => "migration_not_completed",
        StorageError::MigrationCleanupFailed => "migration_cleanup_failed",
    }
}

#[cfg(test)]
mod tests {
    use super::{MigrationError, preview_plaintext_migration};
    use crate::{AppConfig, Capability, PolicyEngine, RuntimeMode, StartupError};
    use aethermail_security::{
        DatabaseKey, STORAGE_KEY_ID_FILE_NAME, SecretStore, read_storage_key_id,
    };
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(label: &str) -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock")
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "aethermail-core-migration-{label}-{}-{unique}",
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
    fn safe_mode_denies_preview_without_touching_plaintext_or_key_files() {
        let dir = TestDir::new("safe-preview");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let database = dir.path().join("aethermail.sqlite");
        fs::write(&database, b"SQLite format 3\0 marker").expect("write plaintext placeholder");
        let before = fs::read(&database).expect("read database");

        let config = AppConfig {
            safe_mode: true,
            data_dir: Some(dir.path().to_path_buf()),
        };
        let policy = PolicyEngine::builtin(RuntimeMode::Safe);
        let error = preview_plaintext_migration(config, policy).expect_err("safe mode denies");
        assert!(matches!(
            error,
            MigrationError::Denied {
                operation: "migrate",
                capability: Capability::MailSync
            }
        ));
        assert_eq!(fs::read(&database).expect("read database"), before);
        assert!(!dir.path().join("aethermail.sqlite.lock").exists());
        assert!(!dir.path().join("storage.key-id").exists());
        assert!(!dir.path().join("storage.lock").exists());
        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("storage_denied"));
        assert!(audit.contains("operation=migrate"));
    }

    #[test]
    fn empty_data_directory_reports_no_plaintext_migration() {
        let dir = TestDir::new("empty");
        let config = AppConfig {
            safe_mode: false,
            data_dir: Some(dir.path().to_path_buf()),
        };
        let policy = PolicyEngine::builtin(RuntimeMode::Standard);
        let error = preview_plaintext_migration(config, policy).expect_err("nothing to migrate");
        assert!(matches!(
            error,
            MigrationError::Storage(aethermail_storage::StorageError::MigrationNotNeeded)
        ));
        assert!(!dir.path().join("storage.key-id").exists());
    }

    #[test]
    fn mismatched_policy_mode_is_rejected_before_audit_or_files() {
        let dir = TestDir::new("mismatch");
        let config = AppConfig {
            safe_mode: false,
            data_dir: Some(dir.path().to_path_buf()),
        };
        let policy = PolicyEngine::builtin(RuntimeMode::Safe);
        let error = preview_plaintext_migration(config, policy).expect_err("mode mismatch");
        assert!(matches!(
            error,
            MigrationError::Startup(StartupError::Config(_))
        ));
        assert!(!dir.path().exists());
    }
    const SCHEMA_V1: &str = include_str!("../../storage/migrations/0001_create_messages.sql");

    fn create_plaintext_fixture(path: &Path) {
        let connection = rusqlite::Connection::open(path).expect("open plaintext");
        connection
            .execute_batch(SCHEMA_V1)
            .expect("apply schema v1");
        connection
            .pragma_update(None, "user_version", 1)
            .expect("set schema version");
        connection
            .execute_batch(
                "INSERT INTO messages
                 (id, account_id, folder, remote_uid, subject, sender, recipients, body, received_at, is_read, created_at)
                 VALUES
                 ('m1', 'account-1', 'INBOX', 'uid-1', 'Migration marker subject', 'sender@example.com', 'to@example.com', 'Migration marker body.', '2026-12-01T10:00:00Z', 0, '2026-12-01T10:00:01.000Z');",
            )
            .expect("seed message");
    }

    fn standard_config(dir: &TestDir) -> AppConfig {
        AppConfig {
            safe_mode: false,
            data_dir: Some(dir.path().to_path_buf()),
        }
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack
            .windows(needle.len())
            .any(|window| window == needle)
    }

    #[test]
    fn preview_then_confirmed_migration_preserves_data_key_and_audit() {
        use super::migrate_plaintext_storage_with_secret_store;
        use crate::App;
        use aethermail_security::MemorySecretStore;

        let dir = TestDir::new("flow");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let before = fs::read(&path).expect("read plaintext");
        let store = MemorySecretStore::new();

        let preview = preview_plaintext_migration(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
        )
        .expect("preview");
        assert_eq!(preview.schema_version, 1);
        assert_eq!(preview.counts.messages, 1);
        assert_eq!(preview.folders.len(), 1);
        assert_eq!(preview.folders[0].account_id, "account-1");
        assert_eq!(fs::read(&path).expect("read plaintext"), before);
        assert!(!dir.path().join(STORAGE_KEY_ID_FILE_NAME).exists());
        assert!(!dir.path().join("storage.lock").exists());
        assert!(
            store
                .get(&aethermail_security::SecretId::new("storage.sqlite.test.key").expect("id"))
                .expect("get")
                .is_none()
        );

        let outcome = migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");
        assert_eq!(outcome.schema_version, 2);
        assert_eq!(outcome.counts.messages, 1);
        assert!(!outcome.recovered);
        assert!(!dir.path().join("aethermail.sqlite.plaintext-old").exists());
        assert!(!dir.path().join("aethermail.sqlite.encrypt-tmp").exists());

        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id exists");
        let secret = store
            .get(&key_id.secret_id())
            .expect("read key")
            .expect("key exists");
        let key = DatabaseKey::decode(&secret).expect("valid key");
        assert_eq!(key.expose_for_storage().len(), 32);

        let encrypted = fs::read(&path).expect("read encrypted");
        assert!(!contains(&encrypted, b"SQLite format 3\0"));
        assert!(!contains(&encrypted, b"Migration marker body."));
        assert!(!contains(&encrypted, b"Migration marker subject"));

        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("migration_started"));
        assert!(audit.contains("migration_completed"));
        assert!(audit.contains("format_version=1; schema=2; messages=1"));
        assert!(!audit.contains("Migration marker"));
        assert!(!audit.contains(secret.expose()));
        assert!(!audit.contains(&key_id.encode()));

        let app = App::start_with_secret_store(standard_config(&dir), &store).expect("start");
        let stored = app
            .get_message("account-1", "m1")
            .expect("get message")
            .expect("message");
        assert_eq!(stored.subject, "Migration marker subject");
        assert_eq!(stored.body, "Migration marker body.");
        assert_eq!(stored.created_at, "2026-12-01T10:00:01.000Z");
        let hits = app
            .search_messages("account-1", "marker", 10)
            .expect("search");
        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn confirmed_migration_in_safe_mode_denies_before_key_or_file_access() {
        use super::migrate_plaintext_storage_with_secret_store;
        use aethermail_security::MemorySecretStore;

        let dir = TestDir::new("safe-confirm");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        fs::write(&path, b"SQLite format 3\0 marker").expect("write placeholder");
        let before = fs::read(&path).expect("read placeholder");
        let store = MemorySecretStore::new();
        let error = migrate_plaintext_storage_with_secret_store(
            AppConfig {
                safe_mode: true,
                data_dir: Some(dir.path().to_path_buf()),
            },
            PolicyEngine::builtin(RuntimeMode::Safe),
            &store,
        )
        .expect_err("safe mode denies migration");
        assert!(matches!(error, MigrationError::Denied { .. }));
        assert_eq!(fs::read(&path).expect("read placeholder"), before);
        assert!(!dir.path().join("storage.key-id").exists());
        assert!(!dir.path().join("storage.lock").exists());
        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("storage_denied"));
        assert!(audit.contains("operation=migrate"));
        assert!(!audit.contains("migration_started"));
    }

    #[test]
    fn failed_migration_is_fixed_in_audit_and_leaves_plaintext_active() {
        use super::migrate_plaintext_storage_with_secret_store;
        use aethermail_security::MemorySecretStore;

        let dir = TestDir::new("failed");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        {
            let connection = rusqlite::Connection::open(&path).expect("open plaintext");
            connection
                .execute_batch("CREATE TABLE extra_table (id TEXT PRIMARY KEY);")
                .expect("add unknown table");
        }
        let before = fs::read(&path).expect("read plaintext");
        let store = MemorySecretStore::new();
        let error = migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect_err("unknown table fails");
        assert!(matches!(
            error,
            MigrationError::Storage(aethermail_storage::StorageError::MigrationSourceInvalid)
        ));
        assert_eq!(fs::read(&path).expect("read plaintext"), before);
        assert!(!dir.path().join("aethermail.sqlite.encrypt-tmp").exists());
        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("migration_started"));
        assert!(audit.contains("migration_failed"));
        assert!(audit.contains("reason=migration_source_invalid"));
        assert!(!audit.contains("Migration marker"));
    }

    #[test]
    fn cleanup_recovery_requires_the_existing_key_and_finishes_after_restore() {
        use super::migrate_plaintext_storage_with_secret_store;
        use crate::{App, NewMessage};
        use aethermail_security::MemorySecretStore;

        let dir = TestDir::new("recover");
        let store = MemorySecretStore::new();
        {
            let app =
                App::start_with_secret_store(standard_config(&dir), &store).expect("start app");
            app.insert_message(&NewMessage {
                id: "m1".to_owned(),
                account_id: "account-1".to_owned(),
                folder: "INBOX".to_owned(),
                remote_uid: None,
                subject: "Encrypted subject".to_owned(),
                sender: "sender@example.com".to_owned(),
                recipients: "to@example.com".to_owned(),
                body: "Encrypted body".to_owned(),
                received_at: "2026-12-01T10:00:00Z".to_owned(),
                is_read: false,
            })
            .expect("insert message");
        }
        let old = dir.path().join("aethermail.sqlite.plaintext-old");
        create_plaintext_fixture(&old);
        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let secret = store
            .get(&key_id.secret_id())
            .expect("get key")
            .expect("key");
        store.delete(&key_id.secret_id()).expect("delete key");

        let error = migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect_err("missing key must fail");
        assert!(matches!(
            error,
            MigrationError::Startup(StartupError::KeyMissing)
        ));
        assert!(old.exists());
        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("key_failure"));
        assert!(audit.contains("stage=migration"));
        assert!(audit.contains("reason=key_missing"));
        assert!(!audit.contains(secret.expose()));

        store
            .set(&key_id.secret_id(), &secret)
            .expect("restore key");
        let outcome = migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("finish cleanup");
        assert!(outcome.recovered);
        assert!(!old.exists());
        let app = App::start_with_secret_store(standard_config(&dir), &store).expect("start");
        assert_eq!(
            app.get_message("account-1", "m1")
                .expect("get")
                .expect("message")
                .subject,
            "Encrypted subject"
        );
    }

    struct UnavailableStore;

    impl aethermail_security::SecretStore for UnavailableStore {
        fn set(
            &self,
            _id: &aethermail_security::SecretId,
            _value: &aethermail_security::SecretValue,
        ) -> Result<(), aethermail_security::SecretStoreError> {
            Err(aethermail_security::SecretStoreError::Unavailable(
                "test detail".to_owned(),
            ))
        }

        fn get(
            &self,
            _id: &aethermail_security::SecretId,
        ) -> Result<Option<aethermail_security::SecretValue>, aethermail_security::SecretStoreError>
        {
            Err(aethermail_security::SecretStoreError::Unavailable(
                "test detail".to_owned(),
            ))
        }

        fn delete(
            &self,
            _id: &aethermail_security::SecretId,
        ) -> Result<(), aethermail_security::SecretStoreError> {
            Err(aethermail_security::SecretStoreError::Unavailable(
                "test detail".to_owned(),
            ))
        }
    }

    #[test]
    fn unavailable_key_store_leaves_plaintext_active_and_does_not_log_raw_text() {
        use super::migrate_plaintext_storage_with_secret_store;

        let dir = TestDir::new("unavailable");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let before = fs::read(&path).expect("read plaintext");
        let error = migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &UnavailableStore,
        )
        .expect_err("store unavailable");
        assert!(matches!(
            error,
            MigrationError::Startup(StartupError::KeyStoreUnavailable)
        ));
        assert!(!error.to_string().contains("test detail"));
        assert_eq!(fs::read(&path).expect("read plaintext"), before);
        assert!(!dir.path().join("aethermail.sqlite.encrypt-tmp").exists());
        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("reason=credential_store_unavailable"));
        assert!(!audit.contains("test detail"));
    }
}
