// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Errors from the local storage layer.

use std::fmt;

/// Errors from the local storage layer.
#[derive(Debug)]
pub enum StorageError {
    /// A file-system operation failed.
    Io(std::io::Error),
    /// SQLite returned an error.
    Sqlite(rusqlite::Error),
    /// SQLx returned an error.
    Sqlx(sqlx::Error),
    /// A schema migration failed. The migration transaction was rolled back.
    Migration {
        /// Migration version that failed.
        version: i64,
        /// SQLite error.
        source: rusqlite::Error,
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
}

impl fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "storage I/O failed: {error}"),
            Self::Sqlite(error) => write!(formatter, "SQLite failed: {error}"),
            Self::Sqlx(error) => write!(formatter, "SQLite operation failed: {error}"),
            Self::Migration { version, source } => {
                write!(formatter, "migration {version} failed: {source}")
            }
            Self::SchemaMismatch { found, supported } => write!(
                formatter,
                "database schema version {found} does not match required version {supported}"
            ),
            Self::SchemaTooNew { found, supported } => write!(
                formatter,
                "database schema version {found} is newer than supported version {supported}"
            ),
        }
    }
}

impl std::error::Error for StorageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Sqlite(error) => Some(error),
            Self::Sqlx(error) => Some(error),
            Self::Migration { source, .. } => Some(source),
            Self::SchemaMismatch { .. } | Self::SchemaTooNew { .. } => None,
        }
    }
}

impl From<std::io::Error> for StorageError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<rusqlite::Error> for StorageError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl From<sqlx::Error> for StorageError {
    fn from(error: sqlx::Error) -> Self {
        Self::Sqlx(error)
    }
}
