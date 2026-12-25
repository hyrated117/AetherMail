// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Fixed errors from the local storage layer.
//!
//! Errors contain no key material, ciphertext, message content, search terms,
//! file paths, raw SQLite text or raw OS text.

use std::fmt;

/// Errors from the local storage layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageError {
    /// The database is unreadable: wrong key, tampered file, plaintext file
    /// opened with a key, failed cipher setting or failed key check.
    Unreadable,
    /// The storage lock or a SQLite operation is busy.
    InUse,
    /// A path is a symbolic link, a non-regular file or otherwise invalid.
    InvalidPath,
    /// The in-memory temporary store could not be configured or allocated.
    TempStoreFailed,
    /// A file, permission, rename or cleanup operation failed.
    IoFailed,
    /// A SQLite statement, query or schema read failed.
    OperationFailed,
    /// A schema migration failed. The migration transaction was rolled back.
    MigrationFailed {
        /// Migration version that failed.
        version: i64,
    },
    /// The database schema version does not match this build.
    SchemaMismatch {
        /// Schema version found in the database.
        found: i64,
        /// Schema version required by this build.
        supported: i64,
    },
    /// The database schema is newer than this build supports.
    SchemaTooNew {
        /// Schema version found in the database.
        found: i64,
        /// Highest schema version supported by this build.
        supported: i64,
    },
    /// No plaintext database needs migration.
    MigrationNotNeeded,
    /// The plaintext database is invalid or has an unsupported layout.
    MigrationSourceInvalid,
    /// Migration found an unknown file state or a symlinked artifact.
    MigrationRecoveryRequired,
    /// Migration did not complete and the plaintext database is still active.
    MigrationNotCompleted,
    /// Encrypted storage is active, but old plaintext cleanup failed.
    MigrationCleanupFailed,
    /// Key rotation artifacts exist and rotation recovery is required.
    RotationRecoveryRequired,
    /// The new key is active, but old rotation file cleanup failed.
    RotationCleanupFailed,
}

impl fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable => formatter.write_str("storage is unreadable"),
            Self::InUse => formatter.write_str("storage is in use"),
            Self::InvalidPath => formatter.write_str("storage path is invalid"),
            Self::TempStoreFailed => formatter.write_str("storage temporary store failed"),
            Self::IoFailed => formatter.write_str("storage file operation failed"),
            Self::OperationFailed => formatter.write_str("storage operation failed"),
            Self::MigrationFailed { version } => {
                write!(formatter, "migration {version} failed")
            }
            Self::SchemaMismatch { found, supported } => write!(
                formatter,
                "database schema version {found} does not match required version {supported}"
            ),
            Self::SchemaTooNew { found, supported } => write!(
                formatter,
                "database schema version {found} is newer than supported version {supported}"
            ),
            Self::MigrationNotNeeded => {
                formatter.write_str("no plaintext database needs migration")
            }
            Self::MigrationSourceInvalid => {
                formatter.write_str("plaintext storage is not valid for migration")
            }
            Self::MigrationRecoveryRequired => {
                formatter.write_str("storage migration needs recovery or has an unknown file state")
            }
            Self::MigrationNotCompleted => formatter
                .write_str("storage migration did not complete; plaintext storage is still active"),
            Self::MigrationCleanupFailed => formatter.write_str(
                "encrypted storage is active, but plaintext cleanup failed; run migration again",
            ),
            Self::RotationRecoveryRequired => formatter.write_str("key rotation needs recovery"),
            Self::RotationCleanupFailed => {
                formatter.write_str("key rotation is complete, but old database cleanup failed")
            }
        }
    }
}

impl std::error::Error for StorageError {}

pub(crate) fn from_sqlite(error: rusqlite::Error) -> StorageError {
    if let rusqlite::Error::SqliteFailure(code, _) = error {
        return match code.code {
            rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked => {
                StorageError::InUse
            }
            rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt => {
                StorageError::Unreadable
            }
            rusqlite::ErrorCode::OutOfMemory => StorageError::TempStoreFailed,
            _ => StorageError::OperationFailed,
        };
    }
    StorageError::OperationFailed
}

pub(crate) fn from_sqlx(error: sqlx::Error) -> StorageError {
    match error {
        sqlx::Error::PoolTimedOut | sqlx::Error::PoolClosed => StorageError::InUse,
        _ => StorageError::OperationFailed,
    }
}

pub(crate) fn from_io(error: std::io::Error) -> StorageError {
    if error.kind() == std::io::ErrorKind::InvalidInput {
        StorageError::InvalidPath
    } else {
        StorageError::IoFailed
    }
}

impl From<std::io::Error> for StorageError {
    fn from(error: std::io::Error) -> Self {
        from_io(error)
    }
}

impl From<rusqlite::Error> for StorageError {
    fn from(error: rusqlite::Error) -> Self {
        from_sqlite(error)
    }
}

impl From<sqlx::Error> for StorageError {
    fn from(error: sqlx::Error) -> Self {
        from_sqlx(error)
    }
}
