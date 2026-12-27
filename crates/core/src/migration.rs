// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Core-owned policy, audit and key flow for plaintext migration.

use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aethermail_security::{
    AuditAction, AuditCount, AuditEntry, AuditError, AuditLog, AuditReason, AuditResult,
    BackupError, Capability, DatabaseKey, Decision, PolicyEngine, RuntimeMode,
    STORAGE_KEY_ID_FILE_NAME, SecretStore, SecretStoreError, export_backup_file,
    import_backup_file, read_storage_key_id, recover_from_phrase, recovery_phrase,
};
use aethermail_storage::{
    KeyRotationState, MigrationOutcome, MigrationPreview, MigrationState, StorageError,
    begin_key_rotation, finish_key_rotation, inspect_key_rotation, inspect_migration_state,
    migrate_plaintext_database, preview_plaintext_migration as preview_storage_migration,
    rollback_key_rotation, verify_encrypted_database,
};

use crate::rotation::{recover_interrupted_rotation_with_store, rotation_recovery_pending};
use crate::storage::DATABASE_FILE_NAME;
use crate::{
    AppConfig, StartupError, default_data_dir, open_secret_store_slot, resolve_database_key,
    validate_config,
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
    /// A checked recovery phrase or backup file holds a different key.
    KeyMismatch,
    /// A recovered key does not open the active database.
    RecoveryMismatch,
    /// A checked recovery phrase or backup file input is invalid.
    Backup(BackupError),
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
            Self::KeyMismatch => {
                formatter.write_str("backup key does not match the active database key")
            }
            Self::RecoveryMismatch => {
                formatter.write_str("recovered key does not match the active database")
            }
            Self::Backup(error) => write!(formatter, "{error}"),
            Self::Storage(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for MigrationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Startup(error) => Some(error),
            Self::Denied { .. } => None,
            Self::KeyMismatch => None,
            Self::RecoveryMismatch => None,
            Self::Backup(error) => Some(error),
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

fn store_error(error: SecretStoreError) -> StartupError {
    match error {
        SecretStoreError::Unavailable(_) => StartupError::KeyStoreUnavailable,
        SecretStoreError::Denied(_) => StartupError::KeyStoreDenied,
        _ => StartupError::KeyStoreFailed,
    }
}

fn store_audit_reason(error: &SecretStoreError) -> AuditReason {
    match error {
        SecretStoreError::Unavailable(_) => AuditReason::CredentialStoreUnavailable,
        SecretStoreError::Denied(_) => AuditReason::CredentialStoreDenied,
        SecretStoreError::InvalidId => AuditReason::CredentialIdInvalid,
        SecretStoreError::Backend(_) => AuditReason::CredentialStoreFailed,
    }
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
    let safe_mode = mode == RuntimeMode::Safe;
    let audit = AuditLog::open_for_mode(data_dir, safe_mode).map_err(audit_error)?;
    let mut entry = AuditEntry::ok(AuditAction::AppStarted);
    if safe_mode {
        entry = entry.with_reason(AuditReason::SafeMode);
    }
    audit.append(entry).map_err(audit_error)?;
    Ok(audit)
}

fn authorize_migration(
    audit: &AuditLog,
    policy: &PolicyEngine,
    mode: RuntimeMode,
) -> Result<(), MigrationError> {
    if policy.check(Capability::MailSync) == Decision::Deny {
        let reason = if mode == RuntimeMode::Safe {
            AuditReason::SafeMode
        } else {
            AuditReason::PolicyDenied
        };
        audit
            .append(AuditEntry::denied(AuditAction::StorageDenied, reason))
            .map_err(audit_error)?;
        return Err(MigrationError::Denied {
            operation: "migrate",
            capability: Capability::MailSync,
        });
    }
    Ok(())
}

fn open_authorized(
    config: &AppConfig,
    policy: &PolicyEngine,
) -> Result<(PathBuf, RuntimeMode, AuditLog), MigrationError> {
    let (data_dir, mode) = prepare_context(config, policy)?;
    let audit = open_audit(&data_dir, mode)?;
    authorize_migration(&audit, policy, mode)?;
    Ok((data_dir, mode, audit))
}

/// Preview a pending plaintext migration without reading the key or changing
/// any data file. Safe mode denies this before file inspection.
pub fn preview_plaintext_migration(
    config: AppConfig,
    policy: PolicyEngine,
) -> Result<MigrationPreview, MigrationError> {
    let (data_dir, _, _) = open_authorized(&config, &policy)?;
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
    let (data_dir, _mode, audit) = open_authorized(&config, &policy)?;
    let database_path = data_dir.join(DATABASE_FILE_NAME);
    let state = match inspect_migration_state(&database_path) {
        Ok(state) => state,
        Err(StorageError::RotationRecoveryRequired) => {
            let slot = open_secret_store_slot(provided_store).map_err(|error| {
                let _ = audit.append(AuditEntry::failed(
                    AuditAction::MigrationFailed,
                    store_audit_reason(&error),
                ));
                MigrationError::Startup(store_error(error))
            })?;
            recover_interrupted_rotation_with_store(&data_dir, slot.store(), &audit)?;
            inspect_migration_state(&database_path).map_err(MigrationError::Storage)?
        }
        Err(error) => return Err(MigrationError::Storage(error)),
    };
    let (encrypted, stage) = match state {
        MigrationState::Plaintext => (false, "migrate"),
        MigrationState::PlaintextWithTemp
        | MigrationState::InterruptedSwap
        | MigrationState::OldWithoutActive => (false, "recovery"),
        MigrationState::EncryptedWithOld => (true, "recovery"),
        MigrationState::RecoveryRequired => {
            audit
                .append(AuditEntry::denied(
                    AuditAction::MigrationBlocked,
                    AuditReason::RecoveryRequired,
                ))
                .map_err(audit_error)?;
            return Err(MigrationError::Storage(
                StorageError::MigrationRecoveryRequired,
            ));
        }
        MigrationState::Missing | MigrationState::Encrypted => {
            return Err(MigrationError::Storage(StorageError::MigrationNotNeeded));
        }
    };
    let slot = open_secret_store_slot(provided_store)
        .map_err(|error| MigrationError::Startup(store_error(error)))?;
    recover_interrupted_rotation_with_store(&data_dir, slot.store(), &audit)?;
    let key = resolve_database_key(
        &data_dir,
        encrypted,
        &audit,
        Some(slot.store()),
        "migration",
    )?;
    let mut started = AuditEntry::new(AuditAction::MigrationStarted, AuditResult::Started);
    if stage == "recovery" {
        started = started.with_reason(AuditReason::Recovery);
    }
    audit.append(started).map_err(audit_error)?;

    match migrate_plaintext_database(&database_path, &key) {
        Ok(outcome) => {
            let counts = outcome.counts;
            let mut completed = AuditEntry::ok(AuditAction::MigrationCompleted)
                .with_count(AuditCount::from_count(counts.messages));
            completed = match outcome.schema_version {
                1 => completed.with_reason(AuditReason::SchemaV1),
                2 => completed.with_reason(AuditReason::SchemaV2),
                _ => completed,
            };
            audit.append(completed).map_err(audit_error)?;
            Ok(outcome)
        }
        Err(error) => {
            audit
                .append(AuditEntry::failed(
                    AuditAction::MigrationFailed,
                    migration_audit_reason(error),
                ))
                .map_err(audit_error)?;
            Err(MigrationError::Storage(error))
        }
    }
}

fn record_rotation_failure(audit: &AuditLog, reason: AuditReason) {
    let _ = audit.append(AuditEntry::failed(AuditAction::MigrationFailed, reason));
}

fn record_rotation_store_failure(audit: &AuditLog, error: &SecretStoreError) {
    record_rotation_failure(audit, store_audit_reason(error));
}

fn migration_audit_reason(error: StorageError) -> AuditReason {
    match error {
        StorageError::Unreadable => AuditReason::StorageUnreadable,
        StorageError::InUse => AuditReason::StorageInUse,
        StorageError::InvalidPath => AuditReason::InvalidPath,
        StorageError::TempStoreFailed => AuditReason::TempStoreFailed,
        StorageError::IoFailed => AuditReason::IoFailed,
        StorageError::OperationFailed => AuditReason::OperationFailed,
        StorageError::MigrationFailed { .. } => AuditReason::SchemaMigrationFailed,
        StorageError::SchemaMismatch { .. } => AuditReason::SchemaMismatch,
        StorageError::SchemaTooNew { .. } => AuditReason::SchemaTooNew,
        StorageError::MigrationNotNeeded => AuditReason::MigrationNotNeeded,
        StorageError::MigrationSourceInvalid => AuditReason::MigrationSourceInvalid,
        StorageError::MigrationRecoveryRequired => AuditReason::MigrationRecoveryRequired,
        StorageError::MigrationNotCompleted => AuditReason::MigrationNotCompleted,
        StorageError::MigrationCleanupFailed => AuditReason::MigrationCleanupFailed,
        StorageError::RotationRecoveryRequired => AuditReason::RotationRecoveryRequired,
        StorageError::RotationCleanupFailed => AuditReason::RotationCleanupFailed,
    }
}

/// Read the current database key as a recovery phrase.
pub fn read_storage_recovery_phrase(
    config: AppConfig,
    policy: PolicyEngine,
) -> Result<String, MigrationError> {
    read_storage_recovery_phrase_with_secret_store(config, policy, None)
}

/// Read the current database key as a recovery phrase with an injected store.
pub fn read_storage_recovery_phrase_with_secret_store(
    config: AppConfig,
    policy: PolicyEngine,
    provided_store: Option<&dyn SecretStore>,
) -> Result<String, MigrationError> {
    let (data_dir, _, audit) = open_authorized(&config, &policy)?;
    let slot = open_secret_store_slot(provided_store)
        .map_err(|error| MigrationError::Startup(store_error(error)))?;
    recover_interrupted_rotation_with_store(&data_dir, slot.store(), &audit)?;
    let storage_lock =
        aethermail_storage::acquire_shared(&data_dir).map_err(MigrationError::Storage)?;
    let key = resolve_database_key(&data_dir, true, &audit, Some(slot.store()), "backup")?;
    let phrase = recovery_phrase(&key);
    record_key_backup_status(&data_dir, &key, &audit, now_unix_seconds());
    drop(storage_lock);
    Ok(phrase)
}

/// Restore a database key from a recovery phrase.
pub fn recover_storage_key_from_phrase(
    config: AppConfig,
    policy: PolicyEngine,
    phrase: &str,
) -> Result<(), MigrationError> {
    recover_storage_key_from_phrase_with_secret_store(config, policy, phrase, None)
}

/// Restore a database key from a recovery phrase with an injected store.
pub fn recover_storage_key_from_phrase_with_secret_store(
    config: AppConfig,
    policy: PolicyEngine,
    phrase: &str,
    provided_store: Option<&dyn SecretStore>,
) -> Result<(), MigrationError> {
    let key = recover_from_phrase(phrase)
        .map_err(|_| MigrationError::Storage(StorageError::Unreadable))?;
    store_recovered_key(config, policy, key, provided_store)
}

/// Write a passphrase-encrypted backup file for the current database key.
pub fn backup_storage_key_file(
    config: AppConfig,
    policy: PolicyEngine,
    passphrase: &str,
    path: &std::path::Path,
) -> Result<(), MigrationError> {
    backup_storage_key_file_with_secret_store(config, policy, passphrase, path, None)
}

/// Write a passphrase-encrypted backup file with an injected store.
pub fn backup_storage_key_file_with_secret_store(
    config: AppConfig,
    policy: PolicyEngine,
    passphrase: &str,
    path: &std::path::Path,
    provided_store: Option<&dyn SecretStore>,
) -> Result<(), MigrationError> {
    let (data_dir, _, audit) = open_authorized(&config, &policy)?;
    let slot = open_secret_store_slot(provided_store)
        .map_err(|error| MigrationError::Startup(store_error(error)))?;
    recover_interrupted_rotation_with_store(&data_dir, slot.store(), &audit)?;
    let storage_lock =
        aethermail_storage::acquire_shared(&data_dir).map_err(MigrationError::Storage)?;
    let key = resolve_database_key(&data_dir, true, &audit, Some(slot.store()), "backup")?;
    export_backup_file(&key, passphrase, path)
        .map_err(|_| MigrationError::Storage(StorageError::IoFailed))?;
    record_key_backup_status(&data_dir, &key, &audit, now_unix_seconds());
    drop(storage_lock);
    Ok(())
}

/// Update only the encrypted backup timestamp preference.
///
/// This narrow helper does not start [`crate::App`], open message tables, run
/// migrations or write `app_started` and `storage_opened` events. It holds the
/// shared storage lock while it checks the database and updates the
/// preference, so it cannot race a migration or key rotation. It checks the
/// policy, writes a storage write audit event, and uses the active database
/// key. Passing `None` clears the timestamp after key rotation.
pub fn update_key_backup_time(
    config: AppConfig,
    policy: PolicyEngine,
    backup_at: Option<u64>,
) -> Result<(), MigrationError> {
    run_update_key_backup_time(config, policy, backup_at, None)
}

/// Update only the encrypted backup timestamp preference with an injected
/// secret store. Tests use an in-memory store.
pub fn update_key_backup_time_with_secret_store(
    config: AppConfig,
    policy: PolicyEngine,
    backup_at: Option<u64>,
    secret_store: &dyn SecretStore,
) -> Result<(), MigrationError> {
    run_update_key_backup_time(config, policy, backup_at, Some(secret_store))
}

fn run_update_key_backup_time(
    config: AppConfig,
    policy: PolicyEngine,
    backup_at: Option<u64>,
    provided_store: Option<&dyn SecretStore>,
) -> Result<(), MigrationError> {
    let (data_dir, mode) = prepare_context(&config, &policy)?;
    let audit =
        AuditLog::open_for_mode(&data_dir, mode == RuntimeMode::Safe).map_err(audit_error)?;
    if policy.check(Capability::MailSync) == Decision::Deny {
        let reason = if mode == RuntimeMode::Safe {
            AuditReason::SafeMode
        } else {
            AuditReason::PolicyDenied
        };
        audit
            .append(AuditEntry::denied(AuditAction::StorageDenied, reason))
            .map_err(audit_error)?;
        return Err(MigrationError::Denied {
            operation: "backup_status",
            capability: Capability::MailSync,
        });
    }

    let database_path = data_dir.join(DATABASE_FILE_NAME);
    let slot = open_secret_store_slot(provided_store)
        .map_err(|error| MigrationError::Startup(store_error(error)))?;
    recover_interrupted_rotation_with_store(&data_dir, slot.store(), &audit)?;

    let storage_lock =
        aethermail_storage::acquire_shared(&data_dir).map_err(MigrationError::Storage)?;
    let state = inspect_migration_state(&database_path).map_err(MigrationError::Storage)?;
    match state {
        MigrationState::Encrypted => {}
        MigrationState::Plaintext => {
            return Err(MigrationError::Startup(StartupError::PlaintextStore));
        }
        MigrationState::Missing => {
            return Err(MigrationError::Storage(StorageError::Unreadable));
        }
        _ => return Err(MigrationError::Startup(StartupError::MigrationIncomplete)),
    }
    let key = resolve_database_key(&data_dir, true, &audit, Some(slot.store()), "preferences")?;
    let update = write_key_backup_time(&database_path, &key, &audit, backup_at);
    let _ = audit.checkpoint();
    drop(storage_lock);
    update
}

/// Write or clear the backup timestamp in encrypted preferences.
///
/// The caller must hold the storage lock. This narrow helper only updates one
/// preference row with the active database key. It does not start
/// [`crate::App`], open message tables or run migrations.
fn write_key_backup_time(
    database_path: &Path,
    key: &DatabaseKey,
    audit: &AuditLog,
    backup_at: Option<u64>,
) -> Result<(), MigrationError> {
    let value = backup_at
        .map(|timestamp| timestamp.to_string())
        .unwrap_or_default();
    match aethermail_storage::set_encrypted_preference_unlocked(
        database_path,
        key,
        crate::preferences::KEY_KEY_BACKUP_AT,
        &value,
    ) {
        Ok(()) => {
            audit
                .append(AuditEntry::ok(AuditAction::StorageWrite))
                .map_err(audit_error)?;
            Ok(())
        }
        Err(error) => {
            let _ = audit.append(AuditEntry::failed(
                AuditAction::StorageWrite,
                migration_audit_reason(error),
            ));
            Err(MigrationError::Storage(error))
        }
    }
}

/// Record the backup timestamp after a key backup. A metadata failure must not
/// hide a completed backup. The failure does not stop the command, and it
/// records a failed audit event when the database write fails.
pub(crate) fn record_key_backup_status(
    data_dir: &Path,
    key: &DatabaseKey,
    audit: &AuditLog,
    backup_at: u64,
) {
    let database_path = data_dir.join(DATABASE_FILE_NAME);
    let _ = write_key_backup_time(&database_path, key, audit, Some(backup_at));
    let _ = audit.checkpoint();
}

/// Result of clearing the backup timestamp after a key rotation or recovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClearBackupStatus {
    /// The timestamp is now empty.
    Cleared,
    /// The write failed, but no backup timestamp was stored.
    FailedWithoutTimestamp,
    /// The write failed and an old backup timestamp still exists.
    FailedTimestampRemains,
}

/// Clear the backup timestamp after a key rotation or rotation recovery.
///
/// A failed clear with no stored timestamp is a harmless metadata failure. If
/// an old timestamp remains or its state cannot be read, the caller must keep
/// recovery pending so the app does not open with a stale backup status.
pub(crate) fn clear_key_backup_status(
    data_dir: &Path,
    key: &DatabaseKey,
    audit: &AuditLog,
) -> ClearBackupStatus {
    let database_path = data_dir.join(DATABASE_FILE_NAME);
    let existing = aethermail_storage::get_encrypted_preference_unlocked(
        &database_path,
        key,
        crate::preferences::KEY_KEY_BACKUP_AT,
    );
    let write_result = write_key_backup_time(&database_path, key, audit, None);
    let _ = audit.checkpoint();
    match write_result {
        Ok(()) => ClearBackupStatus::Cleared,
        Err(_) => match existing {
            Ok(Some(value)) if !value.is_empty() => ClearBackupStatus::FailedTimestampRemains,
            Ok(_) => ClearBackupStatus::FailedWithoutTimestamp,
            Err(_) => ClearBackupStatus::FailedTimestampRemains,
        },
    }
}

fn now_unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// Restore a database key from a passphrase-encrypted backup file.
pub fn recover_storage_key_from_file(
    config: AppConfig,
    policy: PolicyEngine,
    path: &std::path::Path,
    passphrase: &str,
) -> Result<(), MigrationError> {
    recover_storage_key_from_file_with_secret_store(config, policy, path, passphrase, None)
}

/// Restore a database key from a backup file with an injected store.
pub fn recover_storage_key_from_file_with_secret_store(
    config: AppConfig,
    policy: PolicyEngine,
    path: &std::path::Path,
    passphrase: &str,
    provided_store: Option<&dyn SecretStore>,
) -> Result<(), MigrationError> {
    let key = import_backup_file(path, passphrase)
        .map_err(|_| MigrationError::Storage(StorageError::Unreadable))?;
    store_recovered_key(config, policy, key, provided_store)
}

fn store_recovered_key(
    config: AppConfig,
    policy: PolicyEngine,
    key: DatabaseKey,
    provided_store: Option<&dyn SecretStore>,
) -> Result<(), MigrationError> {
    let (data_dir, mode) = prepare_context(&config, &policy)?;
    let audit = open_audit(&data_dir, mode)?;
    let key_id_path = data_dir.join(STORAGE_KEY_ID_FILE_NAME);
    let key_id = read_storage_key_id(&key_id_path)
        .map_err(|_| MigrationError::Startup(StartupError::KeyIdentifierInvalid))?
        .ok_or(MigrationError::Startup(StartupError::KeyIdentifierMissing))?;
    let slot = open_secret_store_slot(provided_store)
        .map_err(|error| MigrationError::Startup(store_error(error)))?;
    recover_interrupted_rotation_with_store(&data_dir, slot.store(), &audit)?;
    let mut started = AuditEntry::new(AuditAction::MigrationStarted, AuditResult::Started)
        .with_reason(AuditReason::Recovery);
    if mode == RuntimeMode::Safe {
        started = started.with_reason(AuditReason::SafeMode);
    }
    audit.append(started).map_err(audit_error)?;

    let database_path = data_dir.join(DATABASE_FILE_NAME);
    if verify_encrypted_database(&database_path, &key).is_err() {
        audit
            .append(AuditEntry::failed(
                AuditAction::MigrationFailed,
                AuditReason::KeyMismatch,
            ))
            .map_err(audit_error)?;
        return Err(MigrationError::RecoveryMismatch);
    }

    slot.store()
        .set(&key_id.secret_id(), &key.encode())
        .map_err(|error| MigrationError::Startup(store_error(error)))?;
    audit
        .append(AuditEntry::ok(AuditAction::MigrationCompleted).with_reason(AuditReason::Recovery))
        .map_err(audit_error)?;
    Ok(())
}

/// Check that key rotation is allowed in this mode without touching the
/// database or credential store.
pub fn authorize_storage_key_rotation(
    config: AppConfig,
    policy: PolicyEngine,
) -> Result<(), MigrationError> {
    open_authorized(&config, &policy).map(|_| ())
}

/// Check a recovery phrase against the active database key without changing
/// the database, key identifier or credential store.
pub fn check_storage_key_phrase(
    config: AppConfig,
    policy: PolicyEngine,
    phrase: &str,
) -> Result<(), MigrationError> {
    check_storage_key_phrase_with_secret_store(config, policy, phrase, None)
}

/// Check a recovery phrase against the active database key with an injected store.
pub fn check_storage_key_phrase_with_secret_store(
    config: AppConfig,
    policy: PolicyEngine,
    phrase: &str,
    provided_store: Option<&dyn SecretStore>,
) -> Result<(), MigrationError> {
    let (data_dir, mode, audit) = open_authorized(&config, &policy)?;
    let key = recover_from_phrase(phrase).map_err(MigrationError::Backup)?;
    verify_key_against_active(&data_dir, mode, &audit, key, provided_store)
}

/// Check a passphrase-encrypted backup file against the active database key
/// without changing the database, key identifier or credential store.
pub fn check_storage_key_file(
    config: AppConfig,
    policy: PolicyEngine,
    path: &std::path::Path,
    passphrase: &str,
) -> Result<(), MigrationError> {
    check_storage_key_file_with_secret_store(config, policy, path, passphrase, None)
}

/// Check a backup file against the active database key with an injected store.
pub fn check_storage_key_file_with_secret_store(
    config: AppConfig,
    policy: PolicyEngine,
    path: &std::path::Path,
    passphrase: &str,
    provided_store: Option<&dyn SecretStore>,
) -> Result<(), MigrationError> {
    let (data_dir, mode, audit) = open_authorized(&config, &policy)?;
    let key = import_backup_file(path, passphrase).map_err(MigrationError::Backup)?;
    verify_key_against_active(&data_dir, mode, &audit, key, provided_store)
}

fn verify_key_against_active(
    data_dir: &Path,
    _mode: RuntimeMode,
    audit: &AuditLog,
    key: DatabaseKey,
    provided_store: Option<&dyn SecretStore>,
) -> Result<(), MigrationError> {
    let key_id_path = data_dir.join(STORAGE_KEY_ID_FILE_NAME);
    let key_id = read_storage_key_id(&key_id_path)
        .map_err(|_| MigrationError::Startup(StartupError::KeyIdentifierInvalid))?
        .ok_or(MigrationError::Startup(StartupError::KeyIdentifierMissing))?;
    let slot = open_secret_store_slot(provided_store)
        .map_err(|error| MigrationError::Startup(store_error(error)))?;
    if rotation_recovery_pending(data_dir, &key_id, slot.store())? {
        return Err(MigrationError::Storage(
            StorageError::RotationRecoveryRequired,
        ));
    }
    let active = resolve_database_key(data_dir, true, audit, Some(slot.store()), "verify")?;
    if active.encode() == key.encode() {
        audit
            .append(AuditEntry::ok(AuditAction::MigrationCompleted).with_reason(AuditReason::Match))
            .map_err(audit_error)?;
        Ok(())
    } else {
        audit
            .append(AuditEntry::failed(
                AuditAction::MigrationFailed,
                AuditReason::KeyMismatch,
            ))
            .map_err(audit_error)?;
        Err(MigrationError::KeyMismatch)
    }
}

/// Rotate the database key with a verified temp-file swap.
pub fn rotate_storage_key(
    config: AppConfig,
    policy: PolicyEngine,
) -> Result<MigrationOutcome, MigrationError> {
    rotate_storage_key_with_secret_store(config, policy, None)
}

/// Rotate the database key with an injected secret store.
pub fn rotate_storage_key_with_secret_store(
    config: AppConfig,
    policy: PolicyEngine,
    provided_store: Option<&dyn SecretStore>,
) -> Result<MigrationOutcome, MigrationError> {
    let (data_dir, _, audit) = open_authorized(&config, &policy)?;
    let database_path = data_dir.join(DATABASE_FILE_NAME);
    let key_id_path = data_dir.join(STORAGE_KEY_ID_FILE_NAME);
    let key_id = read_storage_key_id(&key_id_path)
        .map_err(|_| MigrationError::Startup(StartupError::KeyIdentifierInvalid))?
        .ok_or(MigrationError::Startup(StartupError::KeyIdentifierMissing))?;
    let slot = match open_secret_store_slot(provided_store) {
        Ok(slot) => slot,
        Err(error) => {
            record_rotation_store_failure(&audit, &error);
            return Err(MigrationError::Startup(store_error(error)));
        }
    };
    let secret_store = slot.store();
    recover_interrupted_rotation_with_store(&data_dir, secret_store, &audit)?;
    let _lock = match aethermail_storage::acquire_exclusive(&data_dir) {
        Ok(lock) => lock,
        Err(error) => {
            record_rotation_failure(&audit, migration_audit_reason(error));
            return Err(MigrationError::Storage(error));
        }
    };

    let key = resolve_database_key(&data_dir, true, &audit, Some(secret_store), "rotation")?;
    let new_key = DatabaseKey::generate()
        .map_err(|_| MigrationError::Startup(StartupError::KeyGeneration))?;

    audit
        .append(
            AuditEntry::new(AuditAction::MigrationStarted, AuditResult::Started)
                .with_reason(AuditReason::Rotation),
        )
        .map_err(audit_error)?;
    let pending_id = key_id.rotation_pending_secret_id();
    if let Err(error) = secret_store.set(&pending_id, &new_key.encode()) {
        record_rotation_store_failure(&audit, &error);
        return Err(MigrationError::Startup(store_error(error)));
    }

    let outcome = match begin_key_rotation(&database_path, &key, &new_key) {
        Ok(outcome) => outcome,
        Err(error) => {
            if inspect_key_rotation(&database_path).ok() == Some(KeyRotationState::None) {
                let _ = secret_store.delete(&pending_id);
            }
            record_rotation_failure(&audit, migration_audit_reason(error));
            return Err(MigrationError::Storage(error));
        }
    };

    if let Err(error) = secret_store.set(&key_id.secret_id(), &new_key.encode()) {
        let reverted = rollback_key_rotation(&database_path).is_ok();
        if reverted {
            let _ = secret_store.delete(&pending_id);
        }
        record_rotation_store_failure(&audit, &error);
        if !reverted {
            return Err(MigrationError::Storage(
                StorageError::RotationRecoveryRequired,
            ));
        }
        return Err(MigrationError::Startup(store_error(error)));
    }

    // The active key is saved, so old backups no longer match. Clear the
    // timestamp before cleanup. If an existing timestamp cannot be cleared,
    // keep rotation recovery pending so the next run retries before the app
    // can open with a stale backup status.
    if clear_key_backup_status(&data_dir, &new_key, &audit)
        == ClearBackupStatus::FailedTimestampRemains
    {
        record_rotation_failure(&audit, AuditReason::RotationRecoveryRequired);
        return Err(MigrationError::Storage(
            StorageError::RotationRecoveryRequired,
        ));
    }
    if let Err(error) = finish_key_rotation(&database_path) {
        record_rotation_failure(&audit, migration_audit_reason(error));
        return Err(MigrationError::Storage(error));
    }
    if let Err(error) = secret_store.delete(&pending_id) {
        record_rotation_store_failure(&audit, &error);
        return Err(MigrationError::Startup(store_error(error)));
    }

    audit
        .append(
            AuditEntry::ok(AuditAction::MigrationCompleted)
                .with_reason(AuditReason::Rotation)
                .with_count(AuditCount::from_count(outcome.counts.messages)),
        )
        .map_err(audit_error)?;
    Ok(outcome)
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
        assert!(audit.contains("\"reason\":\"safe_mode\""));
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

    fn block_preference_writes(path: &Path, key: &DatabaseKey) {
        // Block row changes only. Rotation still needs to count preferences.
        let encoded = key.encode();
        let literal = format!("x'{}'", encoded.expose().trim_start_matches("v1:"));
        let connection = rusqlite::Connection::open(path).expect("open raw encrypted database");
        connection
            .pragma_update(None, "cipher_log_level", "NONE")
            .expect("disable cipher logs");
        connection
            .key(Some("main"), literal.as_bytes(), false)
            .expect("set raw key");
        connection
            .execute_batch(
                "CREATE TRIGGER block_preferences_insert BEFORE INSERT ON preferences
                 BEGIN SELECT RAISE(FAIL, 'blocked'); END;
                 CREATE TRIGGER block_preferences_update BEFORE UPDATE ON preferences
                 BEGIN SELECT RAISE(FAIL, 'blocked'); END;",
            )
            .expect("block preference writes");
    }

    fn unblock_preference_writes(path: &Path, key: &DatabaseKey) {
        let encoded = key.encode();
        let literal = format!("x'{}'", encoded.expose().trim_start_matches("v1:"));
        let connection = rusqlite::Connection::open(path).expect("open raw encrypted database");
        connection
            .pragma_update(None, "cipher_log_level", "NONE")
            .expect("disable cipher logs");
        connection
            .key(Some("main"), literal.as_bytes(), false)
            .expect("set raw key");
        connection
            .execute_batch(
                "DROP TRIGGER block_preferences_insert;
                 DROP TRIGGER block_preferences_update;",
            )
            .expect("unblock preference writes");
        connection.close().expect("close raw encrypted database");
    }

    fn audit_events(path: &Path) -> Vec<serde_json::Value> {
        fs::read_to_string(path)
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("audit JSON"))
            .collect()
    }

    fn assert_one_storage_write(audit_path: &Path, before: usize, result: &str) {
        let events = audit_events(audit_path);
        let new_events = &events[before..];
        let writes: Vec<_> = new_events
            .iter()
            .filter(|event| event["event"] == "storage_write")
            .collect();
        assert_eq!(writes.len(), 1, "expected one storage_write event");
        assert_eq!(writes[0]["result"], result);
    }

    fn assert_one_ok_storage_write(audit_path: &Path, before: usize) {
        assert_one_storage_write(audit_path, before, "ok");
    }

    fn assert_one_failed_storage_write(audit_path: &Path, before: usize) {
        assert_one_storage_write(audit_path, before, "failed");
    }

    fn assert_only_storage_write(audit_path: &Path, before: usize, result: &str) {
        let events = audit_events(audit_path);
        assert_eq!(events.len(), before + 1, "expected one new audit event");
        assert_eq!(events[before]["event"], "storage_write");
        assert_eq!(events[before]["result"], result);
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
        assert!(audit.contains("\"reason\":\"schema_v2\""));
        assert!(audit.contains("\"count\":\"1\""));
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
        assert!(audit.contains("\"reason\":\"safe_mode\""));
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
        assert!(audit.contains("\"reason\":\"migration_source_invalid\""));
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
        assert!(audit.contains("\"reason\":\"key_missing\""));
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

    #[test]
    fn old_plaintext_without_active_is_restored_before_retry() {
        use super::migrate_plaintext_storage_with_secret_store;
        use crate::App;
        use aethermail_security::MemorySecretStore;
        use aethermail_storage::StorageError;

        let dir = TestDir::new("old-only");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let old = dir.path().join("aethermail.sqlite.plaintext-old");
        create_plaintext_fixture(&old);
        let store = MemorySecretStore::new();

        let error = migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect_err("old plaintext must be restored first");
        assert!(matches!(
            error,
            MigrationError::Storage(StorageError::MigrationNotCompleted)
        ));
        let path = dir.path().join("aethermail.sqlite");
        assert!(path.is_file());
        assert!(!old.exists());
        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("\"reason\":\"migration_not_completed\""));

        let outcome = migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("retry migration");
        assert_eq!(outcome.counts.messages, 1);
        let app = App::start_with_secret_store(standard_config(&dir), &store).expect("start app");
        assert_eq!(
            app.get_message("account-1", "m1")
                .expect("get")
                .expect("message")
                .subject,
            "Migration marker subject"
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
        assert!(audit.contains("\"reason\":\"credential_store_unavailable\""));
        assert!(!audit.contains("test detail"));
    }

    #[test]
    fn recovery_phrase_round_trips_key() {
        use super::migrate_plaintext_storage_with_secret_store;
        use super::read_storage_recovery_phrase_with_secret_store;
        use super::recover_storage_key_from_phrase_with_secret_store;
        use aethermail_security::MemorySecretStore;

        let dir = TestDir::new("phrase");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");

        let phrase = read_storage_recovery_phrase_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(&store),
        )
        .expect("read phrase");
        assert_eq!(phrase.split_whitespace().count(), 24);

        let second_store = MemorySecretStore::new();
        recover_storage_key_from_phrase_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &phrase,
            Some(&second_store),
        )
        .expect("recover");

        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let original = store.get(&key_id.secret_id()).expect("get").expect("key");
        let restored = second_store
            .get(&key_id.secret_id())
            .expect("get")
            .expect("key");
        assert_eq!(original, restored);
    }

    #[tokio::test]
    async fn backup_time_update_uses_only_preferences() {
        use super::{
            migrate_plaintext_storage_with_secret_store, update_key_backup_time_with_secret_store,
        };
        use crate::{App, KEY_KEY_BACKUP_AT, UserPreferences};
        use aethermail_security::MemorySecretStore;

        let dir = TestDir::new("backup-time");
        fs::create_dir_all(dir.path()).expect("create data dir");
        create_plaintext_fixture(&dir.path().join("aethermail.sqlite"));
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");

        let audit_path = dir.path().join("audit.jsonl");
        let before = audit_events(&audit_path).len();
        update_key_backup_time_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(1_700_000_000),
            &store,
        )
        .expect("record backup time");
        assert_only_storage_write(&audit_path, before, "ok");

        let exclusive = aethermail_storage::acquire_exclusive(dir.path()).expect("exclusive lock");
        let refused = update_key_backup_time_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(1_700_000_001),
            &store,
        )
        .expect_err("exclusive lock blocks backup status update");
        assert!(matches!(
            refused,
            MigrationError::Storage(aethermail_storage::StorageError::InUse)
        ));
        drop(exclusive);

        let app = App::start_with_secret_store(standard_config(&dir), &store).expect("open app");
        let preferences = app
            .load_preferences_async()
            .await
            .expect("load preferences");
        assert_eq!(
            preferences.get(KEY_KEY_BACKUP_AT).map(String::as_str),
            Some("1700000000")
        );
        app.close_async().await;

        let before = audit_events(&audit_path).len();
        update_key_backup_time_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            None,
            &store,
        )
        .expect("clear backup time");
        assert_only_storage_write(&audit_path, before, "ok");
        let app = App::start_with_secret_store(standard_config(&dir), &store).expect("open app");
        let preferences = app
            .load_preferences_async()
            .await
            .expect("load preferences");
        let parsed = UserPreferences::from_stored(&preferences, false, "en", "default");
        assert_eq!(parsed.last_key_backup_at, None);
        app.close_async().await;
    }

    #[test]
    fn backup_time_update_recovers_pending_rotation_secret() {
        use super::{
            migrate_plaintext_storage_with_secret_store, update_key_backup_time_with_secret_store,
        };
        use aethermail_security::MemorySecretStore;

        let dir = TestDir::new("backup-time-pending-rotation");
        fs::create_dir_all(dir.path()).expect("create data dir");
        create_plaintext_fixture(&dir.path().join("aethermail.sqlite"));
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");

        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let pending_id = key_id.rotation_pending_secret_id();
        let active = store
            .get(&key_id.secret_id())
            .expect("read active key")
            .expect("active key");
        store
            .set(&pending_id, &active)
            .expect("write pending rotation key");

        update_key_backup_time_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(1_700_000_002),
            &store,
        )
        .expect("update backup time");

        assert!(
            store
                .get(&pending_id)
                .expect("read pending rotation key")
                .is_none()
        );
        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("\"reason\":\"completed\""));
    }

    #[tokio::test]
    async fn backup_commands_record_timestamp_and_rotation_clears_it() {
        use super::{
            backup_storage_key_file_with_secret_store, migrate_plaintext_storage_with_secret_store,
            now_unix_seconds, read_storage_recovery_phrase_with_secret_store,
            rotate_storage_key_with_secret_store,
        };
        use aethermail_security::MemorySecretStore;
        use aethermail_storage::{StorageError, acquire_exclusive, acquire_shared};

        let dir = TestDir::new("command-backup-time");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");
        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let old_key =
            DatabaseKey::decode(&store.get(&key_id.secret_id()).expect("get").expect("key"))
                .expect("decode key");
        let audit_path = dir.path().join("audit.jsonl");

        let exclusive = acquire_exclusive(dir.path()).expect("exclusive lock");
        let refused = read_storage_recovery_phrase_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(&store),
        )
        .expect_err("exclusive lock blocks phrase backup");
        assert!(matches!(
            refused,
            MigrationError::Storage(StorageError::InUse)
        ));
        let refused = backup_storage_key_file_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            "passphrase",
            &dir.path().join("blocked-backup.bin"),
            Some(&store),
        )
        .expect_err("exclusive lock blocks file backup");
        assert!(matches!(
            refused,
            MigrationError::Storage(StorageError::InUse)
        ));
        drop(exclusive);

        let before = audit_events(&audit_path).len();
        let earliest = now_unix_seconds();
        let phrase = read_storage_recovery_phrase_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(&store),
        )
        .expect("read phrase");
        let latest = now_unix_seconds();
        assert_eq!(phrase.split_whitespace().count(), 24);
        let timestamp: u64 = stored_backup_time_with_key(&path, &old_key)
            .await
            .expect("phrase backup records a timestamp")
            .parse()
            .expect("backup timestamp is numeric");
        assert!(
            (earliest..=latest).contains(&timestamp),
            "phrase backup stores the current timestamp"
        );
        assert_one_ok_storage_write(&audit_path, before);

        let backup_path = dir.path().join("backup.bin");
        let before = audit_events(&audit_path).len();
        let earliest = now_unix_seconds();
        backup_storage_key_file_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            "passphrase",
            &backup_path,
            Some(&store),
        )
        .expect("backup file");
        let latest = now_unix_seconds();
        let timestamp: u64 = stored_backup_time_with_key(&path, &old_key)
            .await
            .expect("file backup records a timestamp")
            .parse()
            .expect("backup timestamp is numeric");
        assert!(
            (earliest..=latest).contains(&timestamp),
            "file backup stores the current timestamp"
        );
        assert_one_ok_storage_write(&audit_path, before);

        let shared = acquire_shared(dir.path()).expect("shared lock");
        let refused = rotate_storage_key_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(&store),
        )
        .expect_err("shared lock blocks rotation");
        assert!(matches!(
            refused,
            MigrationError::Storage(StorageError::InUse)
        ));
        drop(shared);

        let before = audit_events(&audit_path).len();
        rotate_storage_key_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(&store),
        )
        .expect("rotate");
        let new_key =
            DatabaseKey::decode(&store.get(&key_id.secret_id()).expect("get").expect("key"))
                .expect("decode new key");
        assert_eq!(
            stored_backup_time_with_key(&path, &new_key).await,
            None,
            "rotation clears the timestamp"
        );
        assert_one_ok_storage_write(&audit_path, before);
    }

    #[tokio::test]
    async fn backup_status_write_failure_logs_only_failed_event() {
        use super::{
            backup_storage_key_file_with_secret_store, migrate_plaintext_storage_with_secret_store,
            read_storage_recovery_phrase_with_secret_store,
            update_key_backup_time_with_secret_store,
        };
        use aethermail_security::MemorySecretStore;

        let dir = TestDir::new("backup-status-failure");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");
        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let key = DatabaseKey::decode(&store.get(&key_id.secret_id()).expect("get").expect("key"))
            .expect("decode key");
        block_preference_writes(&path, &key);
        let audit_path = dir.path().join("audit.jsonl");

        let before = audit_events(&audit_path).len();
        let phrase = read_storage_recovery_phrase_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(&store),
        )
        .expect("phrase backup still succeeds");
        assert_eq!(phrase.split_whitespace().count(), 24);
        assert_eq!(
            stored_backup_time_with_key(&path, &key).await,
            None,
            "failed status write stores no backup timestamp"
        );
        assert_one_failed_storage_write(&audit_path, before);

        let before = audit_events(&audit_path).len();
        let backup_path = dir.path().join("backup.bin");
        backup_storage_key_file_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            "passphrase",
            &backup_path,
            Some(&store),
        )
        .expect("file backup still succeeds");
        assert!(backup_path.exists());
        assert_eq!(
            stored_backup_time_with_key(&path, &key).await,
            None,
            "failed status write stores no backup timestamp"
        );
        assert_one_failed_storage_write(&audit_path, before);

        let before = audit_events(&audit_path).len();
        let error = update_key_backup_time_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(1_700_000_000),
            &store,
        )
        .expect_err("helper reports the status write failure");
        assert!(matches!(error, MigrationError::Storage(_)));
        assert_eq!(
            stored_backup_time_with_key(&path, &key).await,
            None,
            "failed status write stores no backup timestamp"
        );
        assert_only_storage_write(&audit_path, before, "failed");
    }

    #[tokio::test]
    async fn rotation_status_write_failure_logs_only_failed_event() {
        use super::{
            migrate_plaintext_storage_with_secret_store, rotate_storage_key_with_secret_store,
        };
        use aethermail_security::MemorySecretStore;
        use aethermail_storage::{KeyRotationState, inspect_key_rotation};

        let dir = TestDir::new("rotation-status-failure");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");
        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let old_secret = store.get(&key_id.secret_id()).expect("get").expect("key");
        let old_key = DatabaseKey::decode(&old_secret).expect("decode key");
        block_preference_writes(&path, &old_key);
        let audit_path = dir.path().join("audit.jsonl");
        let before = audit_events(&audit_path).len();

        let outcome = rotate_storage_key_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(&store),
        )
        .expect("rotation still succeeds");
        assert_eq!(outcome.schema_version, 2);
        let new_secret = store.get(&key_id.secret_id()).expect("get").expect("key");
        assert_ne!(new_secret, old_secret);
        let new_key = DatabaseKey::decode(&new_secret).expect("decode new key");
        assert_eq!(
            inspect_key_rotation(&path).expect("rotation state"),
            KeyRotationState::None
        );
        assert!(
            store
                .get(&key_id.rotation_pending_secret_id())
                .expect("get pending")
                .is_none()
        );
        assert_eq!(
            stored_backup_time_with_key(&path, &new_key).await,
            None,
            "failed status write stores no backup timestamp"
        );

        assert_one_failed_storage_write(&audit_path, before);
        let events = audit_events(&audit_path);
        assert_eq!(
            events[before..]
                .iter()
                .filter(|event| event["result"] == "failed")
                .count(),
            1,
            "rotation logs one failed audit event"
        );
        assert!(events[before..].iter().any(|event| {
            event["event"] == "migration_completed" && event["reason"] == "rotation"
        }));
    }

    #[tokio::test]
    async fn rotation_existing_timestamp_clear_failure_keeps_recovery_pending() {
        use super::rotate_storage_key_with_secret_store;
        use crate::App;
        use aethermail_storage::StorageError;

        let (dir, path, store, old_key, _) =
            create_backed_up_key("rotation-existing-status-failure");
        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let old_secret = store.get(&key_id.secret_id()).expect("get").expect("key");
        let old_timestamp = stored_backup_time_with_key(&path, &old_key)
            .await
            .expect("fixture has a backup timestamp");
        block_preference_writes(&path, &old_key);
        let audit_path = dir.path().join("audit.jsonl");
        let before = audit_events(&audit_path).len();

        let error = rotate_storage_key_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(&store),
        )
        .expect_err("rotation waits until the stale timestamp is cleared");
        assert!(matches!(
            error,
            MigrationError::Storage(StorageError::RotationRecoveryRequired)
        ));
        assert_eq!(error.to_string(), "key rotation needs recovery");

        let new_secret = store.get(&key_id.secret_id()).expect("get").expect("key");
        assert_ne!(new_secret, old_secret);
        let new_key = DatabaseKey::decode(&new_secret).expect("decode new key");
        assert_stale_timestamp_keeps_rotation_pending(
            &dir,
            &path,
            &store,
            &key_id,
            &new_key,
            &old_timestamp,
        )
        .await;
        assert_failed_clear_audit(&audit_path, before);

        unblock_preference_writes(&path, &new_key);
        let before_retry = audit_events(&audit_path).len();
        let app = App::start_with_secret_store(standard_config(&dir), &store)
            .expect("startup completes recovery after write unblock");
        assert_eq!(
            app.get_message("account-1", "m1")
                .expect("get")
                .expect("message")
                .subject,
            "Migration marker subject"
        );
        app.close_async().await;
        drop(app);

        assert_clear_retry_completed(
            &dir,
            &path,
            &store,
            &key_id,
            &new_key,
            &audit_path,
            before_retry,
        )
        .await;
    }

    async fn stored_backup_time_with_key(path: &Path, key: &DatabaseKey) -> Option<String> {
        use crate::KEY_KEY_BACKUP_AT;
        let store = aethermail_storage::SqliteStore::new_encrypted(path, key);
        let preferences = store.get_preferences().await.expect("load preferences");
        store.close().await;
        preferences
            .get(KEY_KEY_BACKUP_AT)
            .filter(|value| !value.is_empty())
            .cloned()
    }

    fn create_key_fixture(
        label: &str,
    ) -> (
        TestDir,
        PathBuf,
        aethermail_security::MemorySecretStore,
        DatabaseKey,
        DatabaseKey,
    ) {
        use super::migrate_plaintext_storage_with_secret_store;
        use aethermail_security::MemorySecretStore;

        let dir = TestDir::new(label);
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");
        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let old_key =
            DatabaseKey::decode(&store.get(&key_id.secret_id()).expect("get").expect("key"))
                .expect("decode old key");
        (
            dir,
            path,
            store,
            old_key,
            DatabaseKey::from_fixed_bytes_for_tests([0x7c; 32]),
        )
    }

    fn create_backed_up_key(
        label: &str,
    ) -> (
        TestDir,
        PathBuf,
        aethermail_security::MemorySecretStore,
        DatabaseKey,
        DatabaseKey,
    ) {
        use super::backup_storage_key_file_with_secret_store;

        let (dir, path, store, old_key, new_key) = create_key_fixture(label);
        let backup_path = dir.path().join("backup.bin");
        backup_storage_key_file_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            "passphrase",
            &backup_path,
            Some(&store),
        )
        .expect("backup file");
        (dir, path, store, old_key, new_key)
    }

    fn prepare_rotation_recovery(
        dir: &TestDir,
        path: &Path,
        store: &aethermail_security::MemorySecretStore,
        old_key: &DatabaseKey,
        new_key: &DatabaseKey,
    ) -> aethermail_security::StorageKeyId {
        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let lock = aethermail_storage::acquire_exclusive(dir.path()).expect("exclusive lock");
        store
            .set(&key_id.rotation_pending_secret_id(), &new_key.encode())
            .expect("store pending key");
        aethermail_storage::begin_key_rotation(path, old_key, new_key).expect("begin rotation");
        store
            .set(&key_id.secret_id(), &new_key.encode())
            .expect("save new active key");
        drop(lock);
        key_id
    }

    async fn assert_stale_timestamp_keeps_rotation_pending(
        dir: &TestDir,
        path: &Path,
        store: &aethermail_security::MemorySecretStore,
        key_id: &aethermail_security::StorageKeyId,
        new_key: &DatabaseKey,
        old_timestamp: &str,
    ) {
        assert_eq!(
            stored_backup_time_with_key(path, new_key).await.as_deref(),
            Some(old_timestamp),
            "failed clear keeps the old timestamp until the retry succeeds"
        );
        assert_eq!(
            store.get(&key_id.secret_id()).expect("get active key"),
            Some(new_key.encode())
        );
        assert!(
            store
                .get(&key_id.rotation_pending_secret_id())
                .expect("get pending")
                .is_some()
        );
        assert_eq!(
            aethermail_storage::inspect_key_rotation(path).expect("rotation state"),
            aethermail_storage::KeyRotationState::ActiveWithOld
        );
        assert!(dir.path().join("aethermail.sqlite.rotation-old").exists());
    }

    fn assert_failed_clear_audit(audit_path: &Path, before: usize) {
        let events = audit_events(audit_path);
        let failed: Vec<_> = events[before..]
            .iter()
            .filter(|event| event["event"] == "migration_failed" && event["result"] == "failed")
            .collect();
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0]["reason"], "rotation_recovery_required");
        assert_one_failed_storage_write(audit_path, before);
        assert!(
            !events[before..]
                .iter()
                .any(|event| event["event"] == "migration_completed"),
            "failed clear must not record completion"
        );
    }

    async fn assert_clear_retry_completed(
        dir: &TestDir,
        path: &Path,
        store: &aethermail_security::MemorySecretStore,
        key_id: &aethermail_security::StorageKeyId,
        new_key: &DatabaseKey,
        audit_path: &Path,
        before_retry: usize,
    ) {
        assert_eq!(
            stored_backup_time_with_key(path, new_key).await,
            None,
            "successful retry clears the stale timestamp"
        );
        assert!(
            store
                .get(&key_id.rotation_pending_secret_id())
                .expect("get pending")
                .is_none()
        );
        assert_eq!(
            aethermail_storage::inspect_key_rotation(path).expect("rotation state"),
            aethermail_storage::KeyRotationState::None
        );
        assert!(!dir.path().join("aethermail.sqlite.rotation-old").exists());
        assert_one_ok_storage_write(audit_path, before_retry);
        let events = audit_events(audit_path);
        assert!(events[before_retry..].iter().any(|event| {
            event["event"] == "migration_completed" && event["reason"] == "completed"
        }));
    }

    #[tokio::test]
    async fn rotation_recovery_completion_clears_backup_timestamp() {
        use crate::App;
        use aethermail_storage::{KeyRotationState, inspect_key_rotation};

        let (dir, path, store, old_key, new_key) = create_backed_up_key("recovery-clear");
        let key_id = prepare_rotation_recovery(&dir, &path, &store, &old_key, &new_key);
        assert_eq!(
            inspect_key_rotation(&path).expect("rotation state"),
            KeyRotationState::ActiveWithOld
        );
        assert!(stored_backup_time_with_key(&path, &new_key).await.is_some());
        let audit_path = dir.path().join("audit.jsonl");
        let before = audit_events(&audit_path).len();

        let app = App::start_with_secret_store(standard_config(&dir), &store)
            .expect("startup completes rotation");
        assert_eq!(
            app.get_message("account-1", "m1")
                .expect("get")
                .expect("message")
                .subject,
            "Migration marker subject"
        );
        app.close_async().await;
        drop(app);

        assert_clear_retry_completed(&dir, &path, &store, &key_id, &new_key, &audit_path, before)
            .await;
    }

    #[tokio::test]
    async fn rotation_recovery_status_write_failure_logs_only_failed_event() {
        use crate::App;
        use aethermail_storage::{KeyRotationState, inspect_key_rotation};

        let (dir, path, store, old_key, new_key) = create_key_fixture("recovery-status-failure");
        let key_id = prepare_rotation_recovery(&dir, &path, &store, &old_key, &new_key);
        assert_eq!(
            inspect_key_rotation(&path).expect("rotation state"),
            KeyRotationState::ActiveWithOld
        );
        assert_eq!(
            stored_backup_time_with_key(&path, &new_key).await,
            None,
            "fixture starts with no backup timestamp"
        );
        block_preference_writes(&path, &new_key);
        let audit_path = dir.path().join("audit.jsonl");
        let before = audit_events(&audit_path).len();

        let app = App::start_with_secret_store(standard_config(&dir), &store)
            .expect("startup completes rotation");
        assert_eq!(
            app.get_message("account-1", "m1")
                .expect("get")
                .expect("message")
                .subject,
            "Migration marker subject"
        );
        app.close_async().await;
        drop(app);

        assert_eq!(
            stored_backup_time_with_key(&path, &new_key).await,
            None,
            "failed clear stores no false backup timestamp"
        );
        assert!(
            store
                .get(&key_id.rotation_pending_secret_id())
                .expect("get pending")
                .is_none()
        );
        assert_eq!(
            inspect_key_rotation(&path).expect("rotation state"),
            KeyRotationState::None
        );
        assert!(!dir.path().join("aethermail.sqlite.rotation-old").exists());
        let events = audit_events(&audit_path);
        assert_eq!(
            events[before..]
                .iter()
                .filter(|event| event["result"] == "failed")
                .count(),
            1,
            "recovery logs one failed audit event"
        );
        assert_one_failed_storage_write(&audit_path, before);
        assert!(events[before..].iter().any(|event| {
            event["event"] == "migration_completed" && event["reason"] == "completed"
        }));
    }

    #[tokio::test]
    async fn rotation_recovery_existing_timestamp_clear_failure_keeps_recovery_pending() {
        use crate::{App, StartupError};
        use aethermail_storage::StorageError;

        let (dir, path, store, old_key, new_key) =
            create_backed_up_key("recovery-existing-status-failure");
        let key_id = prepare_rotation_recovery(&dir, &path, &store, &old_key, &new_key);
        let old_timestamp = stored_backup_time_with_key(&path, &new_key)
            .await
            .expect("fixture has a backup timestamp");
        block_preference_writes(&path, &new_key);
        let audit_path = dir.path().join("audit.jsonl");
        let before = audit_events(&audit_path).len();

        let error = App::start_with_secret_store(standard_config(&dir), &store)
            .expect_err("startup waits until the stale timestamp is cleared");
        assert!(matches!(
            error,
            StartupError::Storage(StorageError::RotationRecoveryRequired)
        ));
        assert_eq!(error.to_string(), "key rotation needs recovery");

        assert_stale_timestamp_keeps_rotation_pending(
            &dir,
            &path,
            &store,
            &key_id,
            &new_key,
            &old_timestamp,
        )
        .await;
        assert_failed_clear_audit(&audit_path, before);

        unblock_preference_writes(&path, &new_key);
        let before_retry = audit_events(&audit_path).len();
        let app = App::start_with_secret_store(standard_config(&dir), &store)
            .expect("startup completes recovery after write unblock");
        assert_eq!(
            app.get_message("account-1", "m1")
                .expect("get")
                .expect("message")
                .subject,
            "Migration marker subject"
        );
        app.close_async().await;
        drop(app);

        assert_clear_retry_completed(
            &dir,
            &path,
            &store,
            &key_id,
            &new_key,
            &audit_path,
            before_retry,
        )
        .await;
    }

    #[tokio::test]
    async fn rotation_recovery_pending_cleanup_clears_backup_timestamp() {
        use crate::App;
        use aethermail_storage::{KeyRotationState, finish_key_rotation, inspect_key_rotation};

        let (dir, path, store, old_key, new_key) = create_backed_up_key("recovery-pending");
        let key_id = prepare_rotation_recovery(&dir, &path, &store, &old_key, &new_key);
        finish_key_rotation(&path).expect("finish rotation");
        assert_eq!(
            inspect_key_rotation(&path).expect("rotation state"),
            KeyRotationState::None
        );
        assert!(
            store
                .get(&key_id.rotation_pending_secret_id())
                .expect("get pending")
                .is_some()
        );
        assert!(stored_backup_time_with_key(&path, &new_key).await.is_some());
        let audit_path = dir.path().join("audit.jsonl");
        let before = audit_events(&audit_path).len();

        let app = App::start_with_secret_store(standard_config(&dir), &store)
            .expect("startup completes pending cleanup");
        app.close_async().await;
        drop(app);

        assert_clear_retry_completed(&dir, &path, &store, &key_id, &new_key, &audit_path, before)
            .await;
    }

    #[tokio::test]
    async fn rotation_recovery_pending_cleanup_existing_timestamp_failure_keeps_recovery_pending() {
        use crate::{App, StartupError};
        use aethermail_storage::{
            KeyRotationState, StorageError, finish_key_rotation, inspect_key_rotation,
        };

        let (dir, path, store, old_key, new_key) =
            create_backed_up_key("recovery-pending-status-failure");
        let key_id = prepare_rotation_recovery(&dir, &path, &store, &old_key, &new_key);
        finish_key_rotation(&path).expect("finish rotation");
        let old_timestamp = stored_backup_time_with_key(&path, &new_key)
            .await
            .expect("fixture has a backup timestamp");
        block_preference_writes(&path, &new_key);
        let audit_path = dir.path().join("audit.jsonl");
        let before = audit_events(&audit_path).len();

        let error = App::start_with_secret_store(standard_config(&dir), &store)
            .expect_err("startup waits until the stale timestamp is cleared");
        assert!(matches!(
            error,
            StartupError::Storage(StorageError::RotationRecoveryRequired)
        ));
        assert_eq!(error.to_string(), "key rotation needs recovery");

        assert_eq!(
            inspect_key_rotation(&path).expect("rotation state"),
            KeyRotationState::None
        );
        assert_eq!(
            stored_backup_time_with_key(&path, &new_key)
                .await
                .as_deref(),
            Some(old_timestamp.as_str()),
            "failed clear keeps the old timestamp until the retry succeeds"
        );
        assert_eq!(
            store.get(&key_id.secret_id()).expect("get active key"),
            Some(new_key.encode())
        );
        assert!(
            store
                .get(&key_id.rotation_pending_secret_id())
                .expect("get pending")
                .is_some()
        );
        assert_failed_clear_audit(&audit_path, before);

        unblock_preference_writes(&path, &new_key);
        let before_retry = audit_events(&audit_path).len();
        let app = App::start_with_secret_store(standard_config(&dir), &store)
            .expect("startup completes recovery after write unblock");
        app.close_async().await;
        drop(app);

        assert_clear_retry_completed(
            &dir,
            &path,
            &store,
            &key_id,
            &new_key,
            &audit_path,
            before_retry,
        )
        .await;
    }

    #[tokio::test]
    async fn rotation_recovery_rollback_keeps_backup_timestamp() {
        use crate::App;
        use aethermail_storage::{
            KeyRotationState, acquire_exclusive, begin_key_rotation, inspect_key_rotation,
        };

        let (dir, path, store, old_key, new_key) = create_backed_up_key("recovery-keep");
        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let lock = acquire_exclusive(dir.path()).expect("exclusive lock");
        store
            .set(&key_id.rotation_pending_secret_id(), &new_key.encode())
            .expect("store pending key");
        begin_key_rotation(&path, &old_key, &new_key).expect("begin rotation");
        drop(lock);
        fs::remove_file(&path).expect("simulate crash between renames");
        assert_eq!(
            inspect_key_rotation(&path).expect("rotation state"),
            KeyRotationState::OldWithoutActive
        );

        let app = App::start_with_secret_store(standard_config(&dir), &store)
            .expect("startup rolls back rotation");
        app.close_async().await;
        drop(app);

        assert!(
            stored_backup_time_with_key(&path, &old_key).await.is_some(),
            "rollback keeps the timestamp for the active old key"
        );
        assert_eq!(
            inspect_key_rotation(&path).expect("rotation state"),
            KeyRotationState::None
        );
        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("\"reason\":\"rolled_back\""));
    }

    #[test]
    fn backup_file_round_trips_key() {
        use super::backup_storage_key_file_with_secret_store;
        use super::migrate_plaintext_storage_with_secret_store;
        use super::recover_storage_key_from_file_with_secret_store;
        use aethermail_security::MemorySecretStore;

        let dir = TestDir::new("backup-file");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");

        let backup_path = dir.path().join("backup.bin");
        backup_storage_key_file_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            "passphrase",
            &backup_path,
            Some(&store),
        )
        .expect("backup");
        assert!(backup_path.exists());

        let second_store = MemorySecretStore::new();
        recover_storage_key_from_file_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &backup_path,
            "passphrase",
            Some(&second_store),
        )
        .expect("recover");

        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let original = store.get(&key_id.secret_id()).expect("get").expect("key");
        let restored = second_store
            .get(&key_id.secret_id())
            .expect("get")
            .expect("key");
        assert_eq!(original, restored);
    }

    #[test]
    fn safe_mode_recovery_phrase_restores_key() {
        use super::migrate_plaintext_storage_with_secret_store;
        use super::read_storage_recovery_phrase_with_secret_store;
        use super::recover_storage_key_from_phrase_with_secret_store;
        use aethermail_security::MemorySecretStore;

        let dir = TestDir::new("safe-phrase");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");

        let phrase = read_storage_recovery_phrase_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(&store),
        )
        .expect("read phrase");

        let second_store = MemorySecretStore::new();
        recover_storage_key_from_phrase_with_secret_store(
            AppConfig {
                safe_mode: true,
                data_dir: Some(dir.path().to_path_buf()),
            },
            PolicyEngine::builtin(RuntimeMode::Safe),
            &phrase,
            Some(&second_store),
        )
        .expect("recover in safe mode");

        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let original = store.get(&key_id.secret_id()).expect("get").expect("key");
        let restored = second_store
            .get(&key_id.secret_id())
            .expect("get")
            .expect("key");
        assert_eq!(original, restored);
    }

    #[test]
    fn safe_mode_recovery_file_restores_key() {
        use super::backup_storage_key_file_with_secret_store;
        use super::migrate_plaintext_storage_with_secret_store;
        use super::recover_storage_key_from_file_with_secret_store;
        use aethermail_security::MemorySecretStore;

        let dir = TestDir::new("safe-file");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");

        let backup_path = dir.path().join("backup.bin");
        backup_storage_key_file_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            "passphrase",
            &backup_path,
            Some(&store),
        )
        .expect("backup");

        let second_store = MemorySecretStore::new();
        recover_storage_key_from_file_with_secret_store(
            AppConfig {
                safe_mode: true,
                data_dir: Some(dir.path().to_path_buf()),
            },
            PolicyEngine::builtin(RuntimeMode::Safe),
            &backup_path,
            "passphrase",
            Some(&second_store),
        )
        .expect("recover in safe mode");

        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let original = store.get(&key_id.secret_id()).expect("get").expect("key");
        let restored = second_store
            .get(&key_id.secret_id())
            .expect("get")
            .expect("key");
        assert_eq!(original, restored);
    }

    #[test]
    fn rotation_updates_key_and_database() {
        use super::migrate_plaintext_storage_with_secret_store;
        use super::rotate_storage_key_with_secret_store;
        use aethermail_security::MemorySecretStore;
        use aethermail_storage::Database;

        let dir = TestDir::new("rotation");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");

        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let old_secret = store.get(&key_id.secret_id()).expect("get").expect("key");
        let old_key = aethermail_security::DatabaseKey::decode(&old_secret).expect("key");

        rotate_storage_key_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(&store),
        )
        .expect("rotate");

        let new_secret = store.get(&key_id.secret_id()).expect("get").expect("key");
        let new_key = aethermail_security::DatabaseKey::decode(&new_secret).expect("key");
        assert_ne!(old_secret, new_secret);

        assert!(Database::open_encrypted(&path, &old_key).is_err());
        let db = Database::open_encrypted(&path, &new_key).expect("open rotated");
        drop(db);
    }

    #[cfg(unix)]
    #[test]
    fn startup_completes_rotation_when_active_key_save_and_rollback_are_blocked() {
        use super::migrate_plaintext_storage_with_secret_store;
        use super::rotate_storage_key_with_secret_store;
        use crate::App;
        use aethermail_security::{MemorySecretStore, SecretStore, SecretStoreError};
        use aethermail_storage::Database;
        use std::os::unix::fs::PermissionsExt;

        struct FailingActiveSetStore<'a> {
            inner: &'a MemorySecretStore,
            path: std::path::PathBuf,
        }
        impl SecretStore for FailingActiveSetStore<'_> {
            fn get(
                &self,
                id: &aethermail_security::SecretId,
            ) -> Result<Option<aethermail_security::SecretValue>, SecretStoreError> {
                self.inner.get(id)
            }
            fn set(
                &self,
                id: &aethermail_security::SecretId,
                value: &aethermail_security::SecretValue,
            ) -> Result<(), SecretStoreError> {
                if id.as_str().ends_with(".pending-key") {
                    return self.inner.set(id, value);
                }
                let _ = std::fs::set_permissions(
                    self.path.parent().unwrap(),
                    std::fs::Permissions::from_mode(0o555),
                );
                Err(SecretStoreError::Denied("denied".to_string()))
            }
            fn delete(&self, id: &aethermail_security::SecretId) -> Result<(), SecretStoreError> {
                self.inner.delete(id)
            }
        }

        let dir = TestDir::new("rotation-revert-fail");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");

        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let secret = store.get(&key_id.secret_id()).expect("get").expect("key");
        let key = aethermail_security::DatabaseKey::decode(&secret).expect("key");

        let failing = FailingActiveSetStore {
            inner: &store,
            path: path.clone(),
        };
        let error = rotate_storage_key_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(&failing),
        )
        .expect_err("rollback failure");
        assert!(matches!(
            error,
            MigrationError::Storage(aethermail_storage::StorageError::RotationRecoveryRequired)
        ));
        let _ = std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755));
        assert!(
            store
                .get(&key_id.rotation_pending_secret_id())
                .expect("get pending")
                .is_some()
        );

        let app = App::start_with_secret_store(standard_config(&dir), &store)
            .expect("startup completes interrupted rotation");
        assert_eq!(
            app.get_message("account-1", "m1")
                .expect("get")
                .expect("message")
                .subject,
            "Migration marker subject"
        );
        assert!(
            store
                .get(&key_id.rotation_pending_secret_id())
                .expect("get pending")
                .is_none()
        );
        let new_secret = store.get(&key_id.secret_id()).expect("get").expect("key");
        let new_key = aethermail_security::DatabaseKey::decode(&new_secret).expect("key");
        assert_ne!(new_secret, secret);
        assert!(Database::open_encrypted(&path, &key).is_err());
        let db = Database::open_encrypted(&path, &new_key).expect("new key works after recovery");
        drop(db);
        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("\"reason\":\"completed\""));
    }

    #[test]
    fn startup_rolls_back_rotation_when_active_database_is_missing() {
        use super::migrate_plaintext_storage_with_secret_store;
        use crate::App;
        use aethermail_security::MemorySecretStore;
        use aethermail_storage::{
            KeyRotationState, acquire_exclusive, begin_key_rotation, inspect_key_rotation,
        };

        let dir = TestDir::new("rotation-crash-rollback");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");
        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let secret = store.get(&key_id.secret_id()).expect("get").expect("key");
        let old_key = aethermail_security::DatabaseKey::decode(&secret).expect("key");
        let new_key = aethermail_security::DatabaseKey::from_fixed_bytes_for_tests([0x4d; 32]);

        let lock = acquire_exclusive(dir.path()).expect("exclusive lock");
        store
            .set(&key_id.rotation_pending_secret_id(), &new_key.encode())
            .expect("store pending key");
        begin_key_rotation(&path, &old_key, &new_key).expect("begin rotation");
        drop(lock);
        fs::remove_file(&path).expect("simulate crash between renames");
        assert_eq!(
            inspect_key_rotation(&path).expect("rotation state"),
            KeyRotationState::OldWithoutActive
        );

        let app = App::start_with_secret_store(standard_config(&dir), &store)
            .expect("startup rolls back rotation");
        assert_eq!(
            app.get_message("account-1", "m1")
                .expect("get")
                .expect("message")
                .subject,
            "Migration marker subject"
        );
        assert_eq!(
            store.get(&key_id.secret_id()).expect("get").expect("key"),
            secret
        );
        assert!(
            store
                .get(&key_id.rotation_pending_secret_id())
                .expect("get pending")
                .is_none()
        );
        assert_eq!(
            inspect_key_rotation(&path).expect("rotation state"),
            KeyRotationState::None
        );
        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("\"reason\":\"rolled_back\""));
    }

    #[test]
    fn startup_completes_rotation_from_pending_key_after_crash() {
        use super::migrate_plaintext_storage_with_secret_store;
        use crate::App;
        use aethermail_security::MemorySecretStore;
        use aethermail_storage::{
            Database, KeyRotationState, acquire_exclusive, begin_key_rotation, inspect_key_rotation,
        };

        let dir = TestDir::new("rotation-crash-complete");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");
        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let old_secret = store.get(&key_id.secret_id()).expect("get").expect("key");
        let old_key = aethermail_security::DatabaseKey::decode(&old_secret).expect("key");
        let new_key = aethermail_security::DatabaseKey::from_fixed_bytes_for_tests([0x4c; 32]);

        let lock = acquire_exclusive(dir.path()).expect("exclusive lock");
        store
            .set(&key_id.rotation_pending_secret_id(), &new_key.encode())
            .expect("store pending key");
        begin_key_rotation(&path, &old_key, &new_key).expect("begin rotation");
        drop(lock);
        assert_eq!(
            inspect_key_rotation(&path).expect("rotation state"),
            KeyRotationState::ActiveWithOld
        );

        let app = App::start_with_secret_store(standard_config(&dir), &store)
            .expect("startup completes rotation");
        assert_eq!(
            app.get_message("account-1", "m1")
                .expect("get")
                .expect("message")
                .subject,
            "Migration marker subject"
        );
        assert_eq!(
            store.get(&key_id.secret_id()).expect("get").expect("key"),
            new_key.encode()
        );
        assert!(
            store
                .get(&key_id.rotation_pending_secret_id())
                .expect("get pending")
                .is_none()
        );
        assert_eq!(
            inspect_key_rotation(&path).expect("rotation state"),
            KeyRotationState::None
        );
        assert!(Database::open_encrypted(&path, &old_key).is_err());
        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("\"reason\":\"completed\""));
    }

    #[test]
    fn recovery_rejects_key_that_does_not_open_active_database() {
        use super::backup_storage_key_file_with_secret_store;
        use super::migrate_plaintext_storage_with_secret_store;
        use super::recover_storage_key_from_file_with_secret_store;
        use super::recover_storage_key_from_phrase_with_secret_store;
        use aethermail_security::{DatabaseKey, MemorySecretStore, recovery_phrase};

        let dir = TestDir::new("recovery-mismatch");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");
        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let secret_before = store.get(&key_id.secret_id()).expect("get").expect("key");
        let wrong_key = DatabaseKey::from_fixed_bytes_for_tests([0x5a; 32]);
        let wrong_phrase = recovery_phrase(&wrong_key);

        let error = recover_storage_key_from_phrase_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &wrong_phrase,
            Some(&store),
        )
        .expect_err("wrong phrase must not replace active key");
        assert!(matches!(error, MigrationError::RecoveryMismatch));
        assert_eq!(
            error.to_string(),
            "recovered key does not match the active database"
        );
        assert_eq!(
            store.get(&key_id.secret_id()).expect("get").expect("key"),
            secret_before
        );

        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("\"reason\":\"key_mismatch\""));
        assert!(!audit.contains(&wrong_phrase));

        let other = TestDir::new("recovery-backup-source");
        fs::create_dir_all(other.path()).expect("create other dir");
        let other_db = other.path().join("aethermail.sqlite");
        create_plaintext_fixture(&other_db);
        let other_store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&other),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &other_store,
        )
        .expect("migrate other");
        let other_path = other.path().join("other.bin");
        backup_storage_key_file_with_secret_store(
            standard_config(&other),
            PolicyEngine::builtin(RuntimeMode::Standard),
            "passphrase",
            &other_path,
            Some(&other_store),
        )
        .expect("backup other key");
        let error = recover_storage_key_from_file_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &other_path,
            "passphrase",
            Some(&store),
        )
        .expect_err("other database backup must not replace key");
        assert!(matches!(error, MigrationError::RecoveryMismatch));
        assert_eq!(
            store.get(&key_id.secret_id()).expect("get").expect("key"),
            secret_before
        );
    }

    #[test]
    fn check_phrase_and_file_match_active_key_without_changes() {
        use super::backup_storage_key_file_with_secret_store;
        use super::check_storage_key_file_with_secret_store;
        use super::check_storage_key_phrase_with_secret_store;
        use super::migrate_plaintext_storage_with_secret_store;
        use super::read_storage_recovery_phrase_with_secret_store;
        use aethermail_security::MemorySecretStore;

        let dir = TestDir::new("check");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");

        let phrase = read_storage_recovery_phrase_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(&store),
        )
        .expect("read phrase");
        let backup_path = dir.path().join("backup.bin");
        backup_storage_key_file_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            "passphrase",
            &backup_path,
            Some(&store),
        )
        .expect("backup");

        let key_id_path = dir.path().join(STORAGE_KEY_ID_FILE_NAME);
        let key_id_before = fs::read(&key_id_path).expect("read key id");
        let database_before = fs::read(&path).expect("read database");
        let key_id = read_storage_key_id(&key_id_path)
            .expect("read key id")
            .expect("key id");
        let secret_before = store.get(&key_id.secret_id()).expect("get").expect("key");

        check_storage_key_phrase_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &phrase,
            Some(&store),
        )
        .expect("phrase matches");
        check_storage_key_file_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &backup_path,
            "passphrase",
            Some(&store),
        )
        .expect("file matches");

        assert_eq!(fs::read(&key_id_path).expect("read key id"), key_id_before);
        assert_eq!(fs::read(&path).expect("read database"), database_before);
        assert_eq!(
            store.get(&key_id.secret_id()).expect("get").expect("key"),
            secret_before
        );
        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("\"reason\":\"match\""));
        assert!(!audit.contains(&phrase));
    }

    #[test]
    fn check_rejects_stale_backup_after_rotation() {
        use super::backup_storage_key_file_with_secret_store;
        use super::check_storage_key_file_with_secret_store;
        use super::check_storage_key_phrase_with_secret_store;
        use super::migrate_plaintext_storage_with_secret_store;
        use super::read_storage_recovery_phrase_with_secret_store;
        use super::rotate_storage_key_with_secret_store;
        use aethermail_security::MemorySecretStore;

        let dir = TestDir::new("check-stale");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");

        let phrase = read_storage_recovery_phrase_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(&store),
        )
        .expect("read phrase");
        let backup_path = dir.path().join("backup.bin");
        backup_storage_key_file_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            "passphrase",
            &backup_path,
            Some(&store),
        )
        .expect("backup");
        rotate_storage_key_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(&store),
        )
        .expect("rotate");

        let phrase_error = check_storage_key_phrase_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &phrase,
            Some(&store),
        )
        .expect_err("old phrase must not match");
        assert!(matches!(phrase_error, MigrationError::KeyMismatch));
        assert_eq!(
            phrase_error.to_string(),
            "backup key does not match the active database key"
        );
        let file_error = check_storage_key_file_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &backup_path,
            "passphrase",
            Some(&store),
        )
        .expect_err("old file must not match");
        assert!(matches!(file_error, MigrationError::KeyMismatch));
        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("\"reason\":\"key_mismatch\""));
        assert!(!audit.contains(&phrase));
    }

    #[test]
    fn safe_mode_denies_key_check_without_key_or_file_access() {
        use super::check_storage_key_file_with_secret_store;
        use super::check_storage_key_phrase_with_secret_store;
        use aethermail_security::MemorySecretStore;

        let dir = TestDir::new("safe-check");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let store = MemorySecretStore::new();
        let config = AppConfig {
            safe_mode: true,
            data_dir: Some(dir.path().to_path_buf()),
        };
        let error = check_storage_key_phrase_with_secret_store(
            config,
            PolicyEngine::builtin(RuntimeMode::Safe),
            "not a valid phrase",
            Some(&store),
        )
        .expect_err("safe mode denies phrase check");
        assert!(matches!(error, MigrationError::Denied { .. }));

        let error = check_storage_key_file_with_secret_store(
            AppConfig {
                safe_mode: true,
                data_dir: Some(dir.path().to_path_buf()),
            },
            PolicyEngine::builtin(RuntimeMode::Safe),
            &dir.path().join("missing.bin"),
            "passphrase",
            Some(&store),
        )
        .expect_err("safe mode denies file check");
        assert!(matches!(error, MigrationError::Denied { .. }));
        assert!(!dir.path().join(STORAGE_KEY_ID_FILE_NAME).exists());
        assert!(!dir.path().join("aethermail.sqlite").exists());
        let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
        assert!(audit.contains("storage_denied"));
        assert!(audit.contains("\"reason\":\"safe_mode\""));
    }

    #[test]
    fn check_rejects_pending_rotation_without_changes() {
        use super::check_storage_key_phrase_with_secret_store;
        use super::migrate_plaintext_storage_with_secret_store;
        use super::read_storage_recovery_phrase_with_secret_store;
        use aethermail_security::MemorySecretStore;

        let dir = TestDir::new("check-pending-rotation");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");
        let phrase = read_storage_recovery_phrase_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            Some(&store),
        )
        .expect("read phrase");
        let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
            .expect("read key id")
            .expect("key id");
        let pending_key = aethermail_security::DatabaseKey::from_fixed_bytes_for_tests([0x6b; 32]);
        store
            .set(&key_id.rotation_pending_secret_id(), &pending_key.encode())
            .expect("store pending key");
        let database_before = fs::read(&path).expect("read database");
        let secret_before = store.get(&key_id.secret_id()).expect("get").expect("key");

        let error = check_storage_key_phrase_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &phrase,
            Some(&store),
        )
        .expect_err("pending rotation blocks check");
        assert!(matches!(
            error,
            MigrationError::Storage(aethermail_storage::StorageError::RotationRecoveryRequired)
        ));
        assert_eq!(error.to_string(), "key rotation needs recovery");
        assert_eq!(fs::read(&path).expect("read database"), database_before);
        assert_eq!(
            store.get(&key_id.secret_id()).expect("get").expect("key"),
            secret_before
        );
        assert!(
            store
                .get(&key_id.rotation_pending_secret_id())
                .expect("get pending")
                .is_some()
        );
    }

    #[test]
    fn check_rejects_invalid_inputs_with_fixed_errors() {
        use super::backup_storage_key_file_with_secret_store;
        use super::check_storage_key_file_with_secret_store;
        use super::check_storage_key_phrase_with_secret_store;
        use super::migrate_plaintext_storage_with_secret_store;
        use aethermail_security::MemorySecretStore;

        let dir = TestDir::new("check-invalid");
        fs::create_dir_all(dir.path()).expect("create data dir");
        let path = dir.path().join("aethermail.sqlite");
        create_plaintext_fixture(&path);
        let store = MemorySecretStore::new();
        migrate_plaintext_storage_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &store,
        )
        .expect("migrate");
        let backup_path = dir.path().join("backup.bin");
        backup_storage_key_file_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            "passphrase",
            &backup_path,
            Some(&store),
        )
        .expect("backup");

        let phrase_error = check_storage_key_phrase_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            "not a valid phrase",
            Some(&store),
        )
        .expect_err("invalid phrase must fail");
        assert_eq!(phrase_error.to_string(), "recovery phrase is invalid");
        assert!(matches!(phrase_error, MigrationError::Backup(_)));

        let passphrase_error = check_storage_key_file_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &backup_path,
            "wrong-passphrase",
            Some(&store),
        )
        .expect_err("wrong passphrase must fail");
        assert_eq!(passphrase_error.to_string(), "backup passphrase is invalid");
        assert!(matches!(passphrase_error, MigrationError::Backup(_)));

        let invalid_path = dir.path().join("invalid.bin");
        fs::write(&invalid_path, b"not a backup file").expect("write invalid backup");
        let file_error = check_storage_key_file_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &invalid_path,
            "passphrase",
            Some(&store),
        )
        .expect_err("invalid file must fail");
        assert_eq!(file_error.to_string(), "backup file is invalid");
        assert!(matches!(file_error, MigrationError::Backup(_)));

        let missing_error = check_storage_key_file_with_secret_store(
            standard_config(&dir),
            PolicyEngine::builtin(RuntimeMode::Standard),
            &dir.path().join("missing.bin"),
            "passphrase",
            Some(&store),
        )
        .expect_err("missing file must fail");
        assert_eq!(missing_error.to_string(), "backup file operation failed");
        assert!(matches!(missing_error, MigrationError::Backup(_)));
    }

    mod rotation_interruption {
        use super::super::{
            MigrationError, migrate_plaintext_storage_with_secret_store,
            rotate_storage_key_with_secret_store,
        };
        use super::{TestDir, create_plaintext_fixture, standard_config};
        use crate::{App, PolicyEngine, RuntimeMode, StartupError};
        use aethermail_security::{
            DatabaseKey, MemorySecretStore, STORAGE_KEY_ID_FILE_NAME, SecretId, SecretStore,
            SecretStoreError, SecretValue, StorageKeyId, read_storage_key_id,
        };
        use aethermail_storage::{
            KeyRotationState, StorageError, inspect_key_rotation, verify_encrypted_database,
        };
        use std::fs;
        use std::path::{Path, PathBuf};

        #[derive(Clone, Copy)]
        enum Fault {
            PendingSet,
            Begin,
            ActiveSet,
            FinishCleanup,
            PendingDelete,
        }

        struct FaultStore<'a> {
            inner: &'a MemorySecretStore,
            fault: Fault,
            data_dir: &'a Path,
        }

        fn is_pending(id: &SecretId) -> bool {
            id.as_str().ends_with(".pending-key")
        }

        impl SecretStore for FaultStore<'_> {
            fn get(&self, id: &SecretId) -> Result<Option<SecretValue>, SecretStoreError> {
                self.inner.get(id)
            }

            fn set(&self, id: &SecretId, value: &SecretValue) -> Result<(), SecretStoreError> {
                let pending = is_pending(id);
                if matches!(
                    (self.fault, pending),
                    (Fault::PendingSet, true) | (Fault::ActiveSet, false)
                ) {
                    return Err(SecretStoreError::Denied("denied".to_string()));
                }
                self.inner.set(id, value)?;
                let injected = match (self.fault, pending) {
                    (Fault::Begin, true) => fs::write(
                        self.data_dir.join("aethermail.sqlite.rotation-tmp"),
                        b"stale rotation temp",
                    ),
                    (Fault::FinishCleanup, false) => {
                        fs::create_dir(self.data_dir.join("aethermail.sqlite.rotation-old-wal"))
                    }
                    _ => return Ok(()),
                };
                injected.map_err(|_| SecretStoreError::Backend("fault setup".to_string()))
            }

            fn delete(&self, id: &SecretId) -> Result<(), SecretStoreError> {
                if matches!(self.fault, Fault::PendingDelete) && is_pending(id) {
                    return Err(SecretStoreError::Denied("denied".to_string()));
                }
                self.inner.delete(id)
            }
        }

        struct Fixture {
            dir: TestDir,
            path: PathBuf,
            store: MemorySecretStore,
            key_id: StorageKeyId,
            old_secret: SecretValue,
            old_key: DatabaseKey,
        }

        fn fixture(label: &str) -> Fixture {
            let dir = TestDir::new(label);
            fs::create_dir_all(dir.path()).expect("create data dir");
            let path = dir.path().join("aethermail.sqlite");
            create_plaintext_fixture(&path);
            let store = MemorySecretStore::new();
            migrate_plaintext_storage_with_secret_store(
                standard_config(&dir),
                PolicyEngine::builtin(RuntimeMode::Standard),
                &store,
            )
            .expect("migrate");
            let key_id = read_storage_key_id(&dir.path().join(STORAGE_KEY_ID_FILE_NAME))
                .expect("read key id")
                .expect("key id");
            let old_secret = store.get(&key_id.secret_id()).expect("get").expect("key");
            let old_key = DatabaseKey::decode(&old_secret).expect("decode key");
            Fixture {
                dir,
                path,
                store,
                key_id,
                old_secret,
                old_key,
            }
        }

        impl Fixture {
            fn rotate_with_fault(&self, fault: Fault) -> MigrationError {
                let failing = FaultStore {
                    inner: &self.store,
                    fault,
                    data_dir: self.dir.path(),
                };
                rotate_storage_key_with_secret_store(
                    standard_config(&self.dir),
                    PolicyEngine::builtin(RuntimeMode::Standard),
                    Some(&failing),
                )
                .expect_err("rotation must stop at injected fault")
            }

            fn active_secret(&self) -> SecretValue {
                self.store
                    .get(&self.key_id.secret_id())
                    .expect("get active key")
                    .expect("active key")
            }

            fn pending_secret(&self) -> Option<SecretValue> {
                self.store
                    .get(&self.key_id.rotation_pending_secret_id())
                    .expect("get pending key")
            }

            fn rotation_state(&self) -> KeyRotationState {
                inspect_key_rotation(&self.path).expect("rotation state")
            }

            fn audit(&self) -> String {
                fs::read_to_string(self.dir.path().join("audit.jsonl")).expect("read audit")
            }

            fn start_next_run(&self) {
                let app = App::start_with_secret_store(standard_config(&self.dir), &self.store)
                    .expect("next run starts");
                assert_eq!(
                    app.get_message("account-1", "m1")
                        .expect("get")
                        .expect("message")
                        .subject,
                    "Migration marker subject"
                );
            }

            fn assert_old_key_active(&self) {
                assert_eq!(self.active_secret(), self.old_secret);
                assert!(self.pending_secret().is_none());
                assert_eq!(self.rotation_state(), KeyRotationState::None);
                verify_encrypted_database(&self.path, &self.old_key)
                    .expect("old key opens active database");
            }

            fn assert_new_key_active(&self) {
                let active = self.active_secret();
                assert_ne!(active, self.old_secret);
                assert_eq!(self.pending_secret().expect("pending key"), active);
                let key = DatabaseKey::decode(&active).expect("decode active key");
                verify_encrypted_database(&self.path, &key).expect("new key opens active database");
            }

            fn assert_completed(&self) {
                assert_eq!(self.rotation_state(), KeyRotationState::None);
                assert!(self.pending_secret().is_none());
                let active = self.active_secret();
                assert_ne!(active, self.old_secret);
                assert!(verify_encrypted_database(&self.path, &self.old_key).is_err());
                let key = DatabaseKey::decode(&active).expect("decode active key");
                verify_encrypted_database(&self.path, &key).expect("new key opens active database");
            }

            fn assert_recovery(&self, result: &str) {
                assert!(self.audit().contains(&format!("\"reason\":\"{result}\"")));
            }

            fn assert_no_recovery(&self) {
                let audit = self.audit();
                assert!(!audit.contains("\"reason\":\"completed\""));
                assert!(!audit.contains("\"reason\":\"rolled_back\""));
            }
        }

        #[test]
        fn pending_key_save_failure_leaves_no_rotation_state() {
            let fx = fixture("interrupt-pending-set");

            let error = fx.rotate_with_fault(Fault::PendingSet);
            assert!(matches!(
                error,
                MigrationError::Startup(StartupError::KeyStoreDenied)
            ));
            fx.assert_old_key_active();

            fx.start_next_run();
            fx.assert_no_recovery();
        }

        #[test]
        fn begin_failure_rolls_back_on_next_run() {
            let fx = fixture("interrupt-begin");

            let error = fx.rotate_with_fault(Fault::Begin);
            assert!(matches!(
                error,
                MigrationError::Storage(StorageError::RotationRecoveryRequired)
            ));
            assert_eq!(error.to_string(), "key rotation needs recovery");
            assert!(fx.pending_secret().is_some());
            assert_eq!(fx.rotation_state(), KeyRotationState::ActiveWithTemp);

            fx.start_next_run();
            fx.assert_old_key_active();
            fx.assert_recovery("rolled_back");
        }

        #[test]
        fn active_key_save_failure_rolls_back_before_next_run() {
            let fx = fixture("interrupt-active-set");

            let error = fx.rotate_with_fault(Fault::ActiveSet);
            assert!(matches!(
                error,
                MigrationError::Startup(StartupError::KeyStoreDenied)
            ));
            fx.assert_old_key_active();

            fx.start_next_run();
            fx.assert_no_recovery();
        }

        #[test]
        fn finish_cleanup_failure_completes_on_next_run() {
            let fx = fixture("interrupt-finish");

            let error = fx.rotate_with_fault(Fault::FinishCleanup);
            assert!(matches!(
                error,
                MigrationError::Storage(StorageError::RotationCleanupFailed)
            ));
            assert_eq!(
                error.to_string(),
                "key rotation is complete, but old database cleanup failed"
            );
            assert_eq!(fx.rotation_state(), KeyRotationState::ActiveWithOld);
            fx.assert_new_key_active();
            let blocker = fx.dir.path().join("aethermail.sqlite.rotation-old-wal");
            assert!(blocker.is_dir());
            fs::remove_dir(&blocker).expect("remove cleanup blocker");

            fx.start_next_run();
            fx.assert_completed();
            fx.assert_recovery("completed");
        }

        #[test]
        fn pending_delete_failure_completes_on_next_run() {
            let fx = fixture("interrupt-pending-delete");

            let error = fx.rotate_with_fault(Fault::PendingDelete);
            assert!(matches!(
                error,
                MigrationError::Startup(StartupError::KeyStoreDenied)
            ));
            assert_eq!(fx.rotation_state(), KeyRotationState::None);
            fx.assert_new_key_active();

            fx.start_next_run();
            fx.assert_completed();
            fx.assert_recovery("completed");
        }

        #[tokio::test]
        async fn committed_rotation_clears_backup_time_before_cleanup() {
            use super::super::backup_storage_key_file_with_secret_store;
            use crate::KEY_KEY_BACKUP_AT;
            use aethermail_storage::SqliteStore;

            let fx = fixture("interrupt-clear-backup-time");
            let backup_path = fx.dir.path().join("backup.bin");
            backup_storage_key_file_with_secret_store(
                standard_config(&fx.dir),
                PolicyEngine::builtin(RuntimeMode::Standard),
                "passphrase",
                &backup_path,
                Some(&fx.store),
            )
            .expect("backup records timestamp");
            let old_key = DatabaseKey::decode(&fx.active_secret()).expect("decode old key");
            let store = SqliteStore::new_encrypted(&fx.path, &old_key);
            let preferences = store.get_preferences().await.expect("read preferences");
            store.close().await;
            assert!(
                preferences
                    .get(KEY_KEY_BACKUP_AT)
                    .is_some_and(|value| !value.is_empty()),
                "backup timestamp is set before rotation"
            );

            let error = fx.rotate_with_fault(Fault::FinishCleanup);
            assert!(matches!(
                error,
                MigrationError::Storage(StorageError::RotationCleanupFailed)
            ));
            let new_key = DatabaseKey::decode(&fx.active_secret()).expect("decode new key");
            let store = SqliteStore::new_encrypted(&fx.path, &new_key);
            let preferences = store.get_preferences().await.expect("read preferences");
            store.close().await;
            assert_eq!(
                preferences.get(KEY_KEY_BACKUP_AT).map(String::as_str),
                Some("")
            );
        }
    }
}
