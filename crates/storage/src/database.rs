// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Encrypted SQLite connection setup, migrations and keyed open rules.
//!
//! Every file database is opened with SQLCipher and a 256-bit key. The raw key
//! is passed to SQLCipher as the documented BLOB literal `x'<64 hex>'` through
//! `rusqlite::Connection::key`. It never goes into a SQL string, error, log or
//! debug output.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use aethermail_security::DatabaseKey;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use zeroize::Zeroizing;

use crate::error::{StorageError, from_io, from_sqlite};
use crate::lock::{StorageLock, acquire_shared};
use crate::message::MessageRepository;
use crate::migrations::{MIGRATIONS, latest_version};

/// SQLite file header magic text.
const SQLITE_MAGIC: &[u8; 16] = b"SQLite format 3\0";

/// Local encrypted SQLite database.
///
/// On Unix, the database file and sidecar files use mode 0600. A symbolic link
/// or non-regular database, sidecar or temporary path is rejected. SQLCipher
/// encrypts database pages, WAL frames and rollback journal pages. Temporary
/// storage uses memory only (`temp_store = MEMORY`).
pub struct Database {
    connection: Connection,
    path: Option<PathBuf>,
    _lock: Option<StorageLock>,
}

impl std::fmt::Debug for Database {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Database")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl Database {
    /// Open or create an encrypted database file with a key and apply pending
    /// migrations.
    ///
    /// A missing file is created through the sibling temporary file
    /// `<path>.open-tmp` and renamed after verification. An existing zero-byte
    /// file is initialized in place. An existing non-empty file must be an
    /// encrypted SQLCipher database opened with the right key. A plaintext
    /// SQLite file is rejected without changes.
    pub fn open_encrypted(path: impl AsRef<Path>, key: &DatabaseKey) -> Result<Self, StorageError> {
        let path = path.as_ref();
        validate_parent(path)?;
        let lock = acquire_shared(parent_dir(path))?;
        if crate::migration::inspect_key_rotation(path)? != crate::migration::KeyRotationState::None
        {
            return Err(StorageError::RotationRecoveryRequired);
        }
        let mut database = open_encrypted_unlocked(path, key)?;
        database._lock = Some(lock);
        Ok(database)
    }

    /// Open a keyed in-memory database for storage unit tests only.
    #[cfg(test)]
    pub(crate) fn open_in_memory_with_key(key: &DatabaseKey) -> Result<Self, StorageError> {
        let mut connection = Connection::open_in_memory().map_err(from_sqlite)?;
        setup_keyed_connection(&connection, key)?;
        migrate_connection(&mut connection)?;
        configure_wal_and_sync(&connection)?;
        Ok(Self {
            connection,
            path: None,
            _lock: None,
        })
    }

    /// Apply all migrations that are newer than the database schema.
    ///
    /// A database with a newer schema is rejected instead of being modified.
    pub fn migrate(&mut self) -> Result<(), StorageError> {
        migrate_connection(&mut self.connection)?;
        self.restrict_sidecars()?;
        Ok(())
    }

    /// Current schema version stored in `PRAGMA user_version`.
    pub fn schema_version(&self) -> Result<i64, StorageError> {
        self.restrict_sidecars()?;
        let result = schema_version(&self.connection);
        self.restrict_sidecars()?;
        result
    }

    pub(crate) fn connection(&self) -> &Connection {
        &self.connection
    }

    pub(crate) fn restrict_sidecars(&self) -> Result<(), StorageError> {
        if let Some(path) = &self.path {
            reject_or_restrict(path)?;
            restrict_sidecar_permissions(path)?;
        }
        Ok(())
    }

    /// Access the message repository.
    pub fn messages(&self) -> MessageRepository<'_> {
        MessageRepository::new(self)
    }
}

fn parent_dir(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

fn open_encrypted_unlocked(path: &Path, key: &DatabaseKey) -> Result<Database, StorageError> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            create_new_encrypted(path, key)
        }
        Err(_) => Err(StorageError::IoFailed),
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
                return Err(StorageError::InvalidPath);
            }
            restrict_permissions(path)?;
            restrict_sidecar_permissions(path)?;
            if metadata.len() == 0 {
                ensure_no_sidecars_or_temp(path)?;
                open_zero_byte_file(path, key)
            } else {
                reject_plaintext_file(path)?;
                open_existing_encrypted(path, key)
            }
        }
    }
}

/// Set one preference row on an existing encrypted database without taking
/// the storage lock.
///
/// The caller must hold the shared or exclusive storage lock. This narrow
/// helper does not create or migrate a database.
pub fn set_encrypted_preference_unlocked(
    path: &Path,
    key: &DatabaseKey,
    name: &str,
    value: &str,
) -> Result<(), StorageError> {
    let connection = open_preference_connection_unlocked(path, key)?;
    connection
        .execute(
            "INSERT INTO preferences (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET
                value = excluded.value,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
            [name, value],
        )
        .map_err(from_sqlite)?;
    connection
        .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
        .map_err(from_sqlite)?;
    close_preference_connection_unlocked(path, connection)
}

/// Read one preference row on an existing encrypted database without taking
/// the storage lock.
///
/// The caller must hold the shared or exclusive storage lock. This narrow
/// helper does not create or migrate a database.
pub fn get_encrypted_preference_unlocked(
    path: &Path,
    key: &DatabaseKey,
    name: &str,
) -> Result<Option<String>, StorageError> {
    let connection = open_preference_connection_unlocked(path, key)?;
    let value = connection
        .query_row(
            "SELECT value FROM preferences WHERE key = ?1",
            [name],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(from_sqlite)?;
    close_preference_connection_unlocked(path, connection)?;
    Ok(value)
}

fn open_preference_connection_unlocked(
    path: &Path,
    key: &DatabaseKey,
) -> Result<Connection, StorageError> {
    validate_parent(path)?;
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.file_type().is_file() => {
            return Err(StorageError::InvalidPath);
        }
        Ok(_) => {}
        Err(_) => return Err(StorageError::Unreadable),
    }
    restrict_sidecar_permissions(path)?;
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(from_sqlite)?;
    setup_keyed_connection(&connection, key)?;
    configure_wal_and_sync(&connection)?;
    Ok(connection)
}

fn close_preference_connection_unlocked(
    path: &Path,
    connection: Connection,
) -> Result<(), StorageError> {
    connection
        .close()
        .map_err(|(_, error)| from_sqlite(error))?;
    restrict_sidecar_permissions(path)?;
    Ok(())
}

fn create_new_encrypted(path: &Path, key: &DatabaseKey) -> Result<Database, StorageError> {
    ensure_no_sidecars_or_temp(path)?;
    let temp_path = temp_path(path);
    create_private_new_file(&temp_path)?;
    let build_result = (|| -> Result<(), StorageError> {
        let mut connection =
            Connection::open_with_flags(&temp_path, OpenFlags::SQLITE_OPEN_READ_WRITE)
                .map_err(from_sqlite)?;
        setup_keyed_connection(&connection, key)?;
        migrate_connection(&mut connection)?;
        connection
            .close()
            .map_err(|(_, error)| from_sqlite(error))?;
        restrict_sidecar_permissions(&temp_path)?;
        ensure_no_sidecars_with_suffixes(&temp_path)?;
        Ok(())
    })();
    if let Err(error) = build_result {
        cleanup_path(&temp_path);
        return Err(error);
    }

    if fs::symlink_metadata(path).is_ok() || ensure_no_sidecars_with_suffixes(path).is_err() {
        cleanup_path(&temp_path);
        return Err(StorageError::Unreadable);
    }
    if fs::rename(&temp_path, path).is_err() {
        cleanup_path(&temp_path);
        return Err(StorageError::IoFailed);
    }

    match open_existing_encrypted(path, key) {
        Ok(database) => Ok(database),
        Err(error) => {
            cleanup_path(path);
            Err(error)
        }
    }
}

pub(crate) const OPEN_TMP_SUFFIX: &str = ".open-tmp";

fn temp_path(path: &Path) -> PathBuf {
    let mut temp = path.as_os_str().to_os_string();
    temp.push(OPEN_TMP_SUFFIX);
    PathBuf::from(temp)
}

fn open_zero_byte_file(path: &Path, key: &DatabaseKey) -> Result<Database, StorageError> {
    open_keyed_file(path, key, OpenFlags::SQLITE_OPEN_READ_WRITE)
}

fn open_existing_encrypted(path: &Path, key: &DatabaseKey) -> Result<Database, StorageError> {
    open_keyed_file(
        path,
        key,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
}

fn open_keyed_file(
    path: &Path,
    key: &DatabaseKey,
    flags: OpenFlags,
) -> Result<Database, StorageError> {
    let mut connection = Connection::open_with_flags(path, flags).map_err(from_sqlite)?;
    setup_keyed_connection(&connection, key)?;
    migrate_connection(&mut connection)?;
    configure_wal_and_sync(&connection)?;
    restrict_sidecar_permissions(path)?;
    Ok(Database {
        connection,
        path: Some(path.to_path_buf()),
        _lock: None,
    })
}

fn validate_parent(path: &Path) -> Result<(), StorageError> {
    match fs::metadata(parent_dir(path)) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        _ => Err(StorageError::IoFailed),
    }
}

pub(crate) fn setup_keyed_connection(
    connection: &Connection,
    key: &DatabaseKey,
) -> Result<(), StorageError> {
    connection
        .busy_timeout(Duration::from_secs(5))
        .map_err(from_sqlite)?;

    // SQLCipher logging must be off before the key is set or a page is read.
    connection
        .execute_batch("PRAGMA cipher_log_level = NONE;")
        .map_err(|_| StorageError::Unreadable)?;
    let log_level = pragma_text(connection, "cipher_log_level")?;
    if !log_level.eq_ignore_ascii_case("none") && log_level != "0" {
        return Err(StorageError::Unreadable);
    }

    connection
        .execute_batch("PRAGMA temp_store = MEMORY;")
        .map_err(|_| StorageError::TempStoreFailed)?;
    let temp_store: i64 = connection
        .pragma_query_value(None, "temp_store", |row| row.get(0))
        .map_err(|_| StorageError::TempStoreFailed)?;
    if temp_store != 2 {
        return Err(StorageError::TempStoreFailed);
    }

    // Pass the 67-byte BLOB literal x'<hex>' to the safe key API.
    let literal = key_literal(key);
    connection
        .key(Some("main"), literal.as_slice(), false)
        .map_err(|_| StorageError::Unreadable)?;

    // Pin the SQLCipher 4 format settings with fixed SQL (no key in SQL).
    connection
        .execute_batch(
            "PRAGMA cipher_page_size = 4096;\
             PRAGMA cipher_use_hmac = ON;\
             PRAGMA cipher_plaintext_header_size = 0;\
             PRAGMA cipher_hmac_algorithm = HMAC_SHA512;\
             PRAGMA cipher_kdf_algorithm = PBKDF2_HMAC_SHA512;\
             PRAGMA kdf_iter = 256000;",
        )
        .map_err(|_| StorageError::Unreadable)?;

    verify_cipher_settings(connection)?;

    // The key check reads the encrypted schema page for an existing database.
    // A new empty file returns 0 here; the first write installs page 1.
    connection
        .query_row("SELECT count(*) FROM sqlite_schema", [], |row| {
            row.get::<_, i64>(0)
        })
        .map_err(|_| StorageError::Unreadable)?;
    Ok(())
}

pub(crate) fn key_literal(key: &DatabaseKey) -> Zeroizing<[u8; 67]> {
    let mut literal = Zeroizing::new([0u8; 67]);
    literal[..2].copy_from_slice(b"x'");
    let bytes = key.expose_for_storage();
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for (index, byte) in bytes.iter().enumerate() {
        literal[2 + index * 2] = HEX[(byte >> 4) as usize];
        literal[3 + index * 2] = HEX[(byte & 0x0f) as usize];
    }
    literal[66] = b'\'';
    literal
}

fn verify_cipher_settings(connection: &Connection) -> Result<(), StorageError> {
    let page_size = pragma_text(connection, "cipher_page_size")?;
    let use_hmac = pragma_text(connection, "cipher_use_hmac")?;
    let header_size = pragma_text(connection, "cipher_plaintext_header_size")?;
    let kdf_iter = pragma_text(connection, "kdf_iter")?;
    let hmac = pragma_text(connection, "cipher_hmac_algorithm")?;
    let kdf = pragma_text(connection, "cipher_kdf_algorithm")?;
    if page_size.trim() != "4096"
        || !(use_hmac.trim() == "1" || use_hmac.trim().eq_ignore_ascii_case("on"))
        || header_size.trim() != "0"
        || kdf_iter.trim() != "256000"
        || !hmac.trim().eq_ignore_ascii_case("HMAC_SHA512")
        || !kdf.trim().eq_ignore_ascii_case("PBKDF2_HMAC_SHA512")
    {
        return Err(StorageError::Unreadable);
    }
    Ok(())
}

fn pragma_text(connection: &Connection, pragma: &str) -> Result<String, StorageError> {
    connection
        .query_row(&format!("PRAGMA {pragma}"), [], |row| {
            Ok(match row.get_ref(0)? {
                ValueRef::Text(text) => String::from_utf8_lossy(text).into_owned(),
                ValueRef::Integer(value) => value.to_string(),
                _ => String::new(),
            })
        })
        .map_err(|_| StorageError::Unreadable)
}

fn configure_wal_and_sync(connection: &Connection) -> Result<(), StorageError> {
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .map_err(from_sqlite)?;
    connection
        .pragma_update(None, "journal_mode", "WAL")
        .map_err(from_sqlite)?;
    connection
        .pragma_update(None, "synchronous", "NORMAL")
        .map_err(from_sqlite)?;
    Ok(())
}

pub(crate) fn migrate_connection(connection: &mut Connection) -> Result<(), StorageError> {
    let found = schema_version(connection)?;
    let supported = latest_version();
    if found > supported {
        return Err(StorageError::SchemaTooNew { found, supported });
    }
    for migration in MIGRATIONS
        .iter()
        .filter(|migration| migration.version > found)
    {
        let transaction = connection.transaction().map_err(from_sqlite)?;
        transaction
            .execute_batch(migration.sql)
            .map_err(|_| StorageError::MigrationFailed {
                version: migration.version,
            })?;
        transaction
            .pragma_update(None, "user_version", migration.version)
            .map_err(|_| StorageError::MigrationFailed {
                version: migration.version,
            })?;
        transaction
            .commit()
            .map_err(|_| StorageError::MigrationFailed {
                version: migration.version,
            })?;
    }
    Ok(())
}

pub(crate) fn schema_version(connection: &Connection) -> Result<i64, StorageError> {
    connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(from_sqlite)
}

pub(crate) fn has_sqlite_header(path: &Path) -> std::io::Result<bool> {
    let mut file = File::open(path)?;
    let mut header = [0u8; 16];
    match file.read_exact(&mut header) {
        Ok(()) => Ok(&header == SQLITE_MAGIC),
        Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => Ok(false),
        Err(error) => Err(error),
    }
}

fn reject_plaintext_file(path: &Path) -> Result<(), StorageError> {
    if has_sqlite_header(path).map_err(from_io)? {
        Err(StorageError::Unreadable)
    } else {
        Ok(())
    }
}

pub(crate) fn cleanup_path(path: &Path) {
    let _ = fs::remove_file(path);
    for suffix in SIDECAR_SUFFIXES {
        let _ = fs::remove_file(sidecar_path(path, suffix));
    }
}

pub(crate) fn ensure_no_sidecars_with_suffixes(path: &Path) -> Result<(), StorageError> {
    for suffix in SIDECAR_SUFFIXES {
        let sidecar = sidecar_path(path, suffix);
        match fs::symlink_metadata(&sidecar) {
            Ok(_) => return Err(StorageError::Unreadable),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(StorageError::IoFailed),
        }
    }
    Ok(())
}

fn ensure_no_sidecars_or_temp(path: &Path) -> Result<(), StorageError> {
    ensure_no_sidecars_with_suffixes(path)?;
    let temp = temp_path(path);
    match fs::symlink_metadata(&temp) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
                return Err(StorageError::InvalidPath);
            }
            return Err(StorageError::Unreadable);
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(StorageError::IoFailed),
    }
    ensure_no_sidecars_with_suffixes(&temp)
}

pub(crate) const SIDECAR_SUFFIXES: [&str; 3] = ["-wal", "-shm", "-journal"];

/// Restrict permissions on existing sidecar files and reject non-regular ones.
pub(crate) fn restrict_sidecar_permissions(path: &Path) -> Result<(), StorageError> {
    for suffix in SIDECAR_SUFFIXES {
        reject_or_restrict(&sidecar_path(path, suffix))?;
    }
    Ok(())
}

pub(crate) fn sidecar_path(path: &Path, suffix: &str) -> PathBuf {
    let mut sidecar = path.as_os_str().to_os_string();
    sidecar.push(suffix);
    PathBuf::from(sidecar)
}

/// Reject a symbolic link or non-regular file and restrict a regular file to
/// mode 0600 on Unix. A missing path is allowed here.
pub(crate) fn reject_or_restrict(path: &Path) -> Result<(), StorageError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err(StorageError::IoFailed),
    };
    if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
        return Err(StorageError::InvalidPath);
    }
    restrict_permissions(path)
}

pub(crate) fn create_private_new_file(path: &Path) -> Result<(), StorageError> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            StorageError::Unreadable
        } else {
            StorageError::IoFailed
        }
    })?;
    file.flush().map_err(|_| StorageError::IoFailed)?;
    Ok(())
}

#[cfg(unix)]
pub(crate) fn restrict_permissions(path: &Path) -> Result<(), StorageError> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(|_| StorageError::IoFailed)
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &Path) -> Result<(), StorageError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Database, key_literal};
    use crate::error::StorageError;
    use crate::message::NewMessage;
    use aethermail_security::DatabaseKey;

    fn test_key() -> DatabaseKey {
        DatabaseKey::from_fixed_bytes_for_tests([7u8; 32])
    }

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
    fn key_literal_is_lowercase_blob() {
        let literal = key_literal(&test_key());
        assert_eq!(literal.len(), 67);
        assert_eq!(&literal[..2], b"x'");
        assert_eq!(literal[66], b'\'');
        assert!(
            literal[2..66]
                .iter()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
        );
    }

    #[test]
    fn keyed_connection_pins_cipher_format_and_memory_temp_store() {
        let database = Database::open_in_memory_with_key(&test_key()).expect("open database");
        let connection = database.connection();
        let log_level: String = connection
            .query_row("PRAGMA cipher_log_level", [], |row| row.get(0))
            .expect("log level");
        assert_eq!(log_level, "NONE");
        let temp_store: i64 = connection
            .pragma_query_value(None, "temp_store", |row| row.get(0))
            .expect("temp store");
        assert_eq!(temp_store, 2);
        let page_size: String = connection
            .query_row("PRAGMA cipher_page_size", [], |row| row.get(0))
            .expect("page size");
        assert_eq!(page_size, "4096");
        let kdf_iter: String = connection
            .query_row("PRAGMA kdf_iter", [], |row| row.get(0))
            .expect("kdf iter");
        assert_eq!(kdf_iter, "256000");
    }

    #[test]
    fn migrations_are_idempotent() {
        let mut database = Database::open_in_memory_with_key(&test_key()).expect("open database");
        assert_eq!(database.schema_version().expect("schema version"), 2);

        database.migrate().expect("migrate again");
        assert_eq!(database.schema_version().expect("schema version"), 2);
    }

    #[test]
    fn updating_a_message_updates_the_fts_index() {
        let database = Database::open_in_memory_with_key(&test_key()).expect("open database");
        database
            .messages()
            .insert(&message("old body"))
            .expect("insert message");

        database
            .connection()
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
        let mut database = Database::open_in_memory_with_key(&test_key()).expect("open database");
        database
            .connection()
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
