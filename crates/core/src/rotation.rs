// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Crash-safe recovery for interrupted database key rotation.

use std::path::Path;

use aethermail_security::{
    AuditAction, AuditEntry, AuditLog, AuditReason, DatabaseKey, STORAGE_KEY_ID_FILE_NAME,
    SecretId, SecretStore, SecretValue, StorageKeyId, read_storage_key_id,
};
use aethermail_storage::{
    KeyRotationState, StorageError, finish_key_rotation, inspect_key_rotation,
    rollback_key_rotation, verify_encrypted_database, verify_rotated_old_database,
};

use crate::migration::{ClearBackupStatus, clear_key_backup_status};
use crate::storage::DATABASE_FILE_NAME;
use crate::{StartupError, secret_store_failure_at, secret_store_startup_error};

/// Repair or roll back an interrupted rotation before normal key use.
///
/// The pending key in the credential store is the durable record of the new
/// key until the active credential entry is updated.
pub(crate) fn recover_interrupted_rotation_with_store(
    data_dir: &Path,
    secret_store: &dyn SecretStore,
    audit: &AuditLog,
) -> Result<(), StartupError> {
    let database_path = data_dir.join(DATABASE_FILE_NAME);
    let key_id_path = data_dir.join(STORAGE_KEY_ID_FILE_NAME);
    let key_id = match read_storage_key_id(&key_id_path) {
        Ok(Some(key_id)) => key_id,
        Ok(None) => {
            if inspect_key_rotation(&database_path).map_err(StartupError::Storage)?
                != KeyRotationState::None
            {
                return Err(recovery_required(audit));
            }
            return Ok(());
        }
        Err(_) => return Err(StartupError::KeyIdentifierInvalid),
    };
    let active_id = key_id.secret_id();
    let pending_id = key_id.rotation_pending_secret_id();
    let state = inspect_key_rotation(&database_path).map_err(StartupError::Storage)?;
    let pending = get_secret(secret_store, &pending_id, audit)?;
    if state == KeyRotationState::None && pending.is_none() {
        return Ok(());
    }

    let _lock = aethermail_storage::acquire_exclusive(data_dir).map_err(StartupError::Storage)?;
    let state = inspect_key_rotation(&database_path).map_err(StartupError::Storage)?;
    let pending = get_secret(secret_store, &pending_id, audit)?;
    let active = get_secret(secret_store, &active_id, audit)?;
    if state == KeyRotationState::None && pending.is_none() {
        return Ok(());
    }
    let pending_key = decode_optional_key(pending.as_ref(), audit)?;
    let active_key = decode_optional_key(active.as_ref(), audit)?;

    match state {
        KeyRotationState::RecoveryRequired => Err(recovery_required(audit)),
        KeyRotationState::None => {
            if let Some(key) = active_key.as_ref()
                && verify_encrypted_database(&database_path, key).is_ok()
            {
                let applied = pending_key
                    .as_ref()
                    .is_some_and(|pending| pending.encode() == key.encode());
                if applied {
                    clear_backup_status(data_dir, key, audit)?;
                }
                delete_pending(secret_store, &pending_id, audit)?;
                record_recovery(audit, if applied { "completed" } else { "rolled_back" })?;
                return Ok(());
            }
            if let Some(key) = pending_key.as_ref()
                && verify_encrypted_database(&database_path, key).is_ok()
            {
                store_active(secret_store, &active_id, key, audit)?;
                clear_backup_status(data_dir, key, audit)?;
                delete_pending(secret_store, &pending_id, audit)?;
                record_recovery(audit, "completed")?;
                return Ok(());
            }
            Err(recovery_required(audit))
        }
        KeyRotationState::ActiveWithTemp | KeyRotationState::OldWithoutActive => {
            let Some(key) = active_key.as_ref() else {
                return Err(key_missing(audit));
            };
            let verified = match state {
                KeyRotationState::ActiveWithTemp => {
                    verify_encrypted_database(&database_path, key).is_ok()
                }
                _ => verify_rotated_old_database(&database_path, key).is_ok(),
            };
            if !verified {
                return Err(recovery_required(audit));
            }
            rollback_recovery(&database_path, secret_store, &pending_id, audit)
        }
        KeyRotationState::ActiveWithOld => {
            if let Some(key) = active_key.as_ref()
                && verify_encrypted_database(&database_path, key).is_ok()
            {
                clear_backup_status(data_dir, key, audit)?;
                return finish_recovery(&database_path, secret_store, &pending_id, audit);
            }
            if let Some(key) = pending_key.as_ref()
                && verify_encrypted_database(&database_path, key).is_ok()
            {
                store_active(secret_store, &active_id, key, audit)?;
                clear_backup_status(data_dir, key, audit)?;
                return finish_recovery(&database_path, secret_store, &pending_id, audit);
            }
            if let Some(key) = active_key.as_ref()
                && verify_rotated_old_database(&database_path, key).is_ok()
            {
                return rollback_recovery(&database_path, secret_store, &pending_id, audit);
            }
            Err(recovery_required(audit))
        }
    }
}

/// Report whether an interrupted rotation needs recovery without changing state.
pub(crate) fn rotation_recovery_pending(
    data_dir: &Path,
    key_id: &StorageKeyId,
    secret_store: &dyn SecretStore,
) -> Result<bool, StartupError> {
    let database_path = data_dir.join(DATABASE_FILE_NAME);
    if inspect_key_rotation(&database_path).map_err(StartupError::Storage)?
        != KeyRotationState::None
    {
        return Ok(true);
    }
    let pending = secret_store
        .get(&key_id.rotation_pending_secret_id())
        .map_err(|error| secret_store_startup_error(&error))?;
    Ok(pending.is_some())
}

/// Clear the old backup timestamp. If an existing timestamp cannot be cleared,
/// keep rotation recovery pending so the next startup retries instead of
/// opening with a stale backup status.
fn clear_backup_status(
    data_dir: &Path,
    key: &DatabaseKey,
    audit: &AuditLog,
) -> Result<(), StartupError> {
    match clear_key_backup_status(data_dir, key, audit) {
        ClearBackupStatus::Cleared | ClearBackupStatus::FailedWithoutTimestamp => Ok(()),
        ClearBackupStatus::FailedTimestampRemains => Err(recovery_required(audit)),
    }
}

fn finish_recovery(
    database_path: &Path,
    secret_store: &dyn SecretStore,
    pending_id: &SecretId,
    audit: &AuditLog,
) -> Result<(), StartupError> {
    finish_key_rotation(database_path).map_err(|error| {
        recovery_error(
            audit,
            AuditReason::RotationCleanupFailed,
            StartupError::Storage(error),
        )
    })?;
    delete_pending(secret_store, pending_id, audit)?;
    record_recovery(audit, "completed")
}

fn rollback_recovery(
    database_path: &Path,
    secret_store: &dyn SecretStore,
    pending_id: &SecretId,
    audit: &AuditLog,
) -> Result<(), StartupError> {
    rollback_key_rotation(database_path).map_err(|error| {
        recovery_error(
            audit,
            AuditReason::RollbackFailed,
            StartupError::Storage(error),
        )
    })?;
    delete_pending(secret_store, pending_id, audit)?;
    record_recovery(audit, "rolled_back")
}

fn decode_optional_key(
    value: Option<&SecretValue>,
    audit: &AuditLog,
) -> Result<Option<DatabaseKey>, StartupError> {
    match value {
        Some(value) => DatabaseKey::decode(value)
            .map(Some)
            .map_err(|_| recovery_error(audit, AuditReason::KeyInvalid, StartupError::KeyInvalid)),
        None => Ok(None),
    }
}

fn get_secret(
    secret_store: &dyn SecretStore,
    id: &SecretId,
    audit: &AuditLog,
) -> Result<Option<SecretValue>, StartupError> {
    match secret_store.get(id) {
        Ok(value) => Ok(value),
        Err(error) => secret_store_failure_at(audit, "rotation-recovery", &error),
    }
}

fn store_active(
    secret_store: &dyn SecretStore,
    id: &SecretId,
    key: &DatabaseKey,
    audit: &AuditLog,
) -> Result<(), StartupError> {
    match secret_store.set(id, &key.encode()) {
        Ok(()) => Ok(()),
        Err(error) => secret_store_failure_at(audit, "rotation-recovery", &error),
    }
}

fn delete_pending(
    secret_store: &dyn SecretStore,
    id: &SecretId,
    audit: &AuditLog,
) -> Result<(), StartupError> {
    match secret_store.delete(id) {
        Ok(()) => Ok(()),
        Err(error) => secret_store_failure_at(audit, "rotation-recovery", &error),
    }
}

fn record_recovery(audit: &AuditLog, result: &str) -> Result<(), StartupError> {
    let reason = if result == "rolled_back" {
        AuditReason::RolledBack
    } else {
        AuditReason::Completed
    };
    audit
        .append(AuditEntry::ok(AuditAction::MigrationCompleted).with_reason(reason))
        .map_err(StartupError::Audit)?;
    Ok(())
}

fn recovery_required(audit: &AuditLog) -> StartupError {
    recovery_error(
        audit,
        AuditReason::RotationRecoveryRequired,
        StartupError::Storage(StorageError::RotationRecoveryRequired),
    )
}

fn key_missing(audit: &AuditLog) -> StartupError {
    recovery_error(audit, AuditReason::KeyMissing, StartupError::KeyMissing)
}

fn recovery_error(audit: &AuditLog, reason: AuditReason, error: StartupError) -> StartupError {
    let _ = audit.append(AuditEntry::failed(AuditAction::MigrationFailed, reason));
    error
}
