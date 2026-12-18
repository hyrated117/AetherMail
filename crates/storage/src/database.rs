// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! SQLite connection setup and migration application.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::Connection;

use crate::error::StorageError;
use crate::message::MessageRepository;
use crate::migrations::{MIGRATIONS, Migration, latest_version};

/// Local SQLite database.
///
/// The database is not encrypted. On Unix, the database file is created with
/// mode 0600 or set to mode 0600 before SQLite opens it. Sidecar files (WAL,
/// shared-memory and journal) are set to mode 0600 before open, before each
/// storage operation and after each storage operation. A symlinked or
/// non-regular database or sidecar path is rejected.
#[derive(Debug)]
pub struct Database {
    connection: Connection,
    path: Option<PathBuf>,
}

impl Database {
    /// Open a database file and apply pending migrations.
    ///
    /// The parent directory must already exist. The caller should use the
    /// application data directory, which the audit layer creates with private
    /// permissions.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let path = path.as_ref();
        prepare_database_file(path)?;
        let connection = Connection::open(path)?;
        Self::from_connection(connection, Some(path))
    }

    /// Open an in-memory database and apply migrations. Used by tests.
    pub fn open_in_memory() -> Result<Self, StorageError> {
        Self::from_connection(Connection::open_in_memory()?, None)
    }

    fn from_connection(connection: Connection, path: Option<&Path>) -> Result<Self, StorageError> {
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "foreign_keys", "ON")?;

        let mut database = Self {
            connection,
            path: path.map(Path::to_path_buf),
        };
        database.migrate()?;

        // Set the journal mode after migration so a rejected schema is not
        // modified.
        database
            .connection
            .pragma_update(None, "journal_mode", "WAL")?;
        database
            .connection
            .pragma_update(None, "synchronous", "NORMAL")?;
        database.restrict_sidecars()?;
        Ok(database)
    }

    /// Apply all migrations that are newer than the database schema.
    ///
    /// A database with a newer schema is rejected instead of being modified.
    pub fn migrate(&mut self) -> Result<(), StorageError> {
        let found = self.schema_version()?;
        let supported = latest_version();

        if found > supported {
            return Err(StorageError::SchemaTooNew { found, supported });
        }

        for migration in MIGRATIONS
            .iter()
            .filter(|migration| migration.version > found)
        {
            let transaction = self.connection.transaction()?;
            transaction
                .execute_batch(migration.sql)
                .map_err(|source| migration_error(migration, source))?;
            transaction
                .pragma_update(None, "user_version", migration.version)
                .map_err(|source| migration_error(migration, source))?;
            transaction
                .commit()
                .map_err(|source| migration_error(migration, source))?;
        }

        self.restrict_sidecars()?;
        Ok(())
    }

    /// Current schema version stored in `PRAGMA user_version`.
    pub fn schema_version(&self) -> Result<i64, StorageError> {
        self.restrict_sidecars()?;
        let result = self
            .connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(StorageError::from);
        self.restrict_sidecars()?;
        result
    }

    pub(crate) fn connection(&self) -> &Connection {
        &self.connection
    }

    pub(crate) fn restrict_sidecars(&self) -> Result<(), StorageError> {
        if let Some(path) = &self.path {
            restrict_sidecar_permissions(path)?;
        }
        Ok(())
    }

    /// Access the message repository.
    pub fn messages(&self) -> MessageRepository<'_> {
        MessageRepository::new(self)
    }
}

fn migration_error(migration: &Migration, source: rusqlite::Error) -> StorageError {
    StorageError::Migration {
        version: migration.version,
        source,
    }
}

const SIDECAR_SUFFIXES: [&str; 3] = ["-wal", "-shm", "-journal"];

/// Prepare the database file and any existing sidecar files.
fn prepare_database_file(path: &Path) -> Result<(), std::io::Error> {
    prepare_file(path, true)?;
    restrict_sidecar_permissions(path)
}

/// Check sidecar files and restrict their permissions.
pub(crate) fn restrict_sidecar_permissions(path: &Path) -> Result<(), std::io::Error> {
    for suffix in SIDECAR_SUFFIXES {
        prepare_file(&sidecar_path(path, suffix), false)?;
    }
    Ok(())
}

fn sidecar_path(path: &Path, suffix: &str) -> PathBuf {
    let mut sidecar = path.as_os_str().to_os_string();
    sidecar.push(suffix);
    PathBuf::from(sidecar)
}

/// Check one path and restrict its permissions.
///
/// A missing path is allowed when `create` is false. When `create` is true, a
/// missing file is created with private permissions on Unix. A symbolic link
/// or a non-regular file is rejected.
fn prepare_file(path: &Path, create: bool) -> Result<(), std::io::Error> {
    loop {
        let metadata = match std::fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && create => {
                match create_private_file(path) {
                    Ok(()) => return Ok(()),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(error) => return Err(error),
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };

        if !metadata.file_type().is_file() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!(
                    "database path must be a regular file, not a symbolic link or special file: {}",
                    path.display()
                ),
            ));
        }

        return restrict_permissions(path);
    }
}

#[cfg(unix)]
fn create_private_file(path: &Path) -> Result<(), std::io::Error> {
    use std::os::unix::fs::OpenOptionsExt;

    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map(|_| ())
}

#[cfg(not(unix))]
fn create_private_file(_path: &Path) -> Result<(), std::io::Error> {
    Ok(())
}

#[cfg(unix)]
fn restrict_permissions(path: &Path) -> Result<(), std::io::Error> {
    use std::os::unix::fs::PermissionsExt;

    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &Path) -> Result<(), std::io::Error> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Database;
    use crate::error::StorageError;
    use crate::message::NewMessage;

    fn message(body: &str) -> NewMessage {
        NewMessage {
            id: "m1".to_owned(),
            account_id: "account-1".to_owned(),
            folder: "INBOX".to_owned(),
            remote_uid: None,
            subject: "Subject".to_owned(),
            sender: "sender@example.com".to_owned(),
            recipients: "recipient@example.com".to_owned(),
            body: body.to_owned(),
            received_at: "2026-12-01T10:00:00Z".to_owned(),
            is_read: false,
        }
    }

    #[test]
    fn migrations_are_idempotent() {
        let mut database = Database::open_in_memory().expect("open database");
        assert_eq!(database.schema_version().expect("schema version"), 2);

        database.migrate().expect("migrate again");
        assert_eq!(database.schema_version().expect("schema version"), 2);
    }

    #[test]
    fn updating_a_message_updates_the_fts_index() {
        let database = Database::open_in_memory().expect("open database");
        database
            .messages()
            .insert(&message("old body"))
            .expect("insert message");

        database
            .connection
            .execute("UPDATE messages SET body = 'new body' WHERE id = 'm1'", [])
            .expect("update message");

        assert!(
            database
                .messages()
                .search("account-1", "old", 10)
                .expect("search old body")
                .is_empty()
        );
        assert_eq!(
            database
                .messages()
                .search("account-1", "new", 10)
                .expect("search new body")
                .len(),
            1
        );
    }

    #[test]
    fn newer_schema_is_rejected() {
        let mut database = Database::open_in_memory().expect("open database");
        database
            .connection
            .pragma_update(None, "user_version", 999)
            .expect("set schema version");

        match database.migrate() {
            Err(StorageError::SchemaTooNew {
                found: 999,
                supported: 2,
            }) => {}
            other => panic!("expected schema too new, got {other:?}"),
        }
    }
}
