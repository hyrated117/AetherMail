// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Explicit migration from a plaintext SQLite database to an encrypted
//! database.
//!
//! Only this module opens a plaintext database, and only for inspection,
//! verification or migration. Normal storage paths always require a key.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use aethermail_security::DatabaseKey;
use rusqlite::types::Value;
use rusqlite::{Connection, OpenFlags};

use crate::database::{
    OPEN_TMP_SUFFIX, SIDECAR_SUFFIXES, cleanup_path, create_private_new_file, migrate_connection,
    restrict_sidecar_permissions, schema_version, setup_keyed_connection, sidecar_path,
};
use crate::error::{StorageError, from_sqlite};
use crate::lock::acquire_exclusive;
use crate::migrations::latest_version;

const SQLITE_MAGIC: &[u8; 16] = b"SQLite format 3\0";
type SourceTable = (&'static str, Vec<String>, &'static str);
const ENCRYPT_TMP_SUFFIX: &str = ".encrypt-tmp";
const PLAINTEXT_OLD_SUFFIX: &str = ".plaintext-old";
const FTS_TABLES: [&str; 5] = [
    "messages_fts",
    "messages_fts_data",
    "messages_fts_idx",
    "messages_fts_docsize",
    "messages_fts_config",
];
const V2_TABLES: [&str; 5] = [
    "accounts",
    "folders",
    "drafts",
    "preferences",
    "attachments_metadata",
];
const V1_COUNT_TABLES: [&str; 1] = ["messages"];
const V2_COUNT_TABLES: [&str; 6] = [
    "messages",
    "accounts",
    "folders",
    "drafts",
    "preferences",
    "attachments_metadata",
];
const MESSAGE_COLUMNS_V1: [&str; 11] = [
    "id",
    "account_id",
    "folder",
    "remote_uid",
    "subject",
    "sender",
    "recipients",
    "body",
    "received_at",
    "is_read",
    "created_at",
];
const MESSAGE_COLUMNS_V2: [&str; 12] = [
    "id",
    "account_id",
    "folder",
    "remote_uid",
    "subject",
    "sender",
    "recipients",
    "body",
    "received_at",
    "is_read",
    "created_at",
    "is_starred",
];
const ACCOUNT_COLUMNS: [&str; 4] = ["id", "display_name", "address", "created_at"];
const FOLDER_COLUMNS: [&str; 3] = ["account_id", "name", "sort_order"];
const DRAFT_COLUMNS: [&str; 7] = [
    "id",
    "account_id",
    "recipient",
    "subject",
    "body",
    "created_at",
    "updated_at",
];
const PREFERENCE_COLUMNS: [&str; 3] = ["key", "value", "updated_at"];
const ATTACHMENT_COLUMNS: [&str; 5] = ["id", "message_id", "filename", "media_type", "size_bytes"];

/// File state found before a migration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationState {
    /// No active database exists.
    Missing,
    /// A normal plaintext database is active.
    Plaintext,
    /// A plaintext database and a temporary encrypted copy exist.
    PlaintextWithTemp,
    /// An encrypted database is active with no pending artifacts.
    Encrypted,
    /// An encrypted database and the old plaintext database exist.
    EncryptedWithOld,
    /// The old plaintext database and temporary encrypted copy exist without
    /// an active database.
    InterruptedSwap,
    /// An unknown file mix or a symlinked artifact exists.
    RecoveryRequired,
}

/// Counts of copied rows, used in previews, outcomes and audit details.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MigrationCounts {
    /// Message count.
    pub messages: u64,
    /// Account count.
    pub accounts: u64,
    /// Folder count.
    pub folders: u64,
    /// Draft count.
    pub drafts: u64,
    /// Preference count.
    pub preferences: u64,
    /// Attachment metadata count.
    pub attachments: u64,
}

/// Message count for one account and folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationFolderCount {
    /// Local account identifier.
    pub account_id: String,
    /// Mailbox folder name.
    pub folder: String,
    /// Number of messages in this account and folder.
    pub message_count: u64,
}

/// Read-only migration preview. Creating a preview does not read the key or
/// change any data file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationPreview {
    /// Schema version found in the plaintext source.
    pub schema_version: i64,
    /// Row counts in the plaintext source.
    pub counts: MigrationCounts,
    /// Message counts by account and folder.
    pub folders: Vec<MigrationFolderCount>,
    /// True when an earlier migration left an old plaintext copy to clean up.
    pub pending_cleanup: bool,
    /// True when an earlier swap left a plaintext copy to restore first.
    pub restore_plaintext: bool,
}

/// Result of a completed migration or recovery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MigrationOutcome {
    /// Schema version of the active encrypted database.
    pub schema_version: i64,
    /// Counts of copied rows.
    pub counts: MigrationCounts,
    /// True when the run recovered an interrupted migration.
    pub recovered: bool,
}

fn parent_dir(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

fn temp_artifact(path: &Path) -> PathBuf {
    append_suffix(path, ENCRYPT_TMP_SUFFIX)
}

fn old_artifact(path: &Path) -> PathBuf {
    append_suffix(path, PLAINTEXT_OLD_SUFFIX)
}

fn append_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(suffix);
    PathBuf::from(value)
}

enum ActiveKind {
    Missing,
    Empty,
    Plaintext,
    Encrypted,
}

fn inspect_active(path: &Path) -> Result<ActiveKind, StorageError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(ActiveKind::Missing);
        }
        Err(_) => return Err(StorageError::IoFailed),
    };
    if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
        return Err(StorageError::InvalidPath);
    }
    if metadata.len() == 0 {
        return Ok(ActiveKind::Empty);
    }
    let mut file = File::open(path).map_err(|_| StorageError::IoFailed)?;
    let mut header = [0u8; 16];
    let mut read = 0;
    while read < header.len() {
        match file.read(&mut header[read..]) {
            Ok(0) => break,
            Ok(count) => read += count,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(StorageError::IoFailed),
        }
    }
    if read == header.len() && &header == SQLITE_MAGIC {
        Ok(ActiveKind::Plaintext)
    } else {
        Ok(ActiveKind::Encrypted)
    }
}

fn inspect_artifact(path: &Path) -> Result<bool, StorageError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
                Err(StorageError::MigrationRecoveryRequired)
            } else {
                Ok(true)
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(StorageError::IoFailed),
    }
}

/// Inspect the active database and migration artifacts without changing them.
pub fn inspect_migration_state(path: &Path) -> Result<MigrationState, StorageError> {
    let active = inspect_active(path)?;
    if inspect_artifact(&append_suffix(path, OPEN_TMP_SUFFIX))? {
        return Ok(MigrationState::RecoveryRequired);
    }
    let old = inspect_artifact(&old_artifact(path))?;
    let temp = inspect_artifact(&temp_artifact(path))?;
    Ok(match (active, old, temp) {
        (ActiveKind::Missing, false, false) => MigrationState::Missing,
        (ActiveKind::Empty, false, false) => MigrationState::Missing,
        (ActiveKind::Plaintext, false, false) => MigrationState::Plaintext,
        (ActiveKind::Plaintext, false, true) => MigrationState::PlaintextWithTemp,
        (ActiveKind::Encrypted, false, false) => MigrationState::Encrypted,
        (ActiveKind::Encrypted, true, false) => MigrationState::EncryptedWithOld,
        (ActiveKind::Missing, true, true) => MigrationState::InterruptedSwap,
        _ => MigrationState::RecoveryRequired,
    })
}

fn open_plaintext(path: &Path, read_only: bool) -> Result<Connection, StorageError> {
    let flags = if read_only {
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX
    } else {
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX
    };
    let connection = Connection::open_with_flags(path, flags).map_err(from_sqlite)?;
    connection
        .busy_timeout(Duration::from_secs(5))
        .map_err(from_sqlite)?;
    connection
        .execute_batch("PRAGMA cipher_log_level = NONE; PRAGMA temp_store = MEMORY;")
        .map_err(|_| StorageError::Unreadable)?;
    let temp_store: i64 = connection
        .pragma_query_value(None, "temp_store", |row| row.get(0))
        .map_err(|_| StorageError::TempStoreFailed)?;
    if temp_store != 2 {
        return Err(StorageError::TempStoreFailed);
    }
    Ok(connection)
}

fn source_columns(connection: &Connection, table: &str) -> Result<Vec<String>, StorageError> {
    let mut statement = connection
        .prepare(&format!("PRAGMA table_info(\"{table}\")"))
        .map_err(from_sqlite)?;
    let rows = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(from_sqlite)?;
    let mut columns = Vec::new();
    for row in rows {
        columns.push(row.map_err(from_sqlite)?);
    }
    Ok(columns)
}

fn validate_source_inventory(
    connection: &Connection,
    schema: i64,
) -> Result<Vec<SourceTable>, StorageError> {
    let supported = latest_version();
    if schema > supported {
        return Err(StorageError::SchemaTooNew {
            found: schema,
            supported,
        });
    }
    if schema < 1 {
        return Err(StorageError::MigrationSourceInvalid);
    }

    let mut statement = connection
        .prepare(
            "SELECT name FROM sqlite_master
             WHERE type = 'table' AND name NOT LIKE 'sqlite_%'
             ORDER BY name",
        )
        .map_err(from_sqlite)?;
    let rows = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(from_sqlite)?;
    let mut found = BTreeSet::new();
    for row in rows {
        found.insert(row.map_err(from_sqlite)?);
    }

    let mut expected = BTreeSet::new();
    expected.insert("messages".to_owned());
    for table in FTS_TABLES {
        expected.insert(table.to_owned());
    }
    if schema >= 2 {
        for table in V2_TABLES {
            expected.insert(table.to_owned());
        }
    }
    if found != expected {
        return Err(StorageError::MigrationSourceInvalid);
    }

    let mut views = connection
        .prepare("SELECT count(*) FROM sqlite_master WHERE type IN ('view', 'trigger') AND name NOT IN ('messages_ai', 'messages_ad', 'messages_au')")
        .map_err(from_sqlite)?;
    let unexpected: i64 = views.query_row([], |row| row.get(0)).map_err(from_sqlite)?;
    if unexpected != 0 {
        return Err(StorageError::MigrationSourceInvalid);
    }

    let mut tables: Vec<SourceTable> = Vec::new();
    let message_expected: &[&str] = if schema >= 2 {
        &MESSAGE_COLUMNS_V2
    } else {
        &MESSAGE_COLUMNS_V1
    };
    let message_columns = source_columns(connection, "messages")?;
    if message_columns != message_expected {
        return Err(StorageError::MigrationSourceInvalid);
    }
    tables.push(("messages", message_columns, "id"));
    if schema >= 2 {
        for (table, columns, key) in [
            ("accounts", &ACCOUNT_COLUMNS[..], "id"),
            ("folders", &FOLDER_COLUMNS[..], "account_id, name"),
            ("drafts", &DRAFT_COLUMNS[..], "id"),
            ("preferences", &PREFERENCE_COLUMNS[..], "key"),
            ("attachments_metadata", &ATTACHMENT_COLUMNS[..], "id"),
        ] {
            let found_columns = source_columns(connection, table)?;
            if found_columns != columns {
                return Err(StorageError::MigrationSourceInvalid);
            }
            tables.push((table, found_columns, key));
        }
    }
    Ok(tables)
}

fn counts_from_connection(
    connection: &Connection,
    schema: i64,
) -> Result<MigrationCounts, StorageError> {
    let tables: &[&str] = if schema >= 2 {
        &V2_COUNT_TABLES
    } else {
        &V1_COUNT_TABLES
    };
    let mut counts = MigrationCounts::default();
    for table in tables {
        let count: i64 = connection
            .query_row(&format!("SELECT count(*) FROM \"{table}\""), [], |row| {
                row.get(0)
            })
            .map_err(from_sqlite)?;
        let count = u64::try_from(count.max(0)).unwrap_or(0);
        match *table {
            "messages" => counts.messages = count,
            "accounts" => counts.accounts = count,
            "folders" => counts.folders = count,
            "drafts" => counts.drafts = count,
            "preferences" => counts.preferences = count,
            "attachments_metadata" => counts.attachments = count,
            _ => {}
        }
    }
    Ok(counts)
}

fn folder_counts(connection: &Connection) -> Result<Vec<MigrationFolderCount>, StorageError> {
    let mut statement = connection
        .prepare(
            "SELECT account_id, folder, count(*)
             FROM messages
             GROUP BY account_id, folder
             ORDER BY account_id, folder",
        )
        .map_err(from_sqlite)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })
        .map_err(from_sqlite)?;
    let mut folders = Vec::new();
    for row in rows {
        let (account_id, folder, message_count) = row.map_err(from_sqlite)?;
        folders.push(MigrationFolderCount {
            account_id,
            folder,
            message_count: u64::try_from(message_count.max(0)).unwrap_or(0),
        });
    }
    Ok(folders)
}

fn check_integrity(connection: &Connection, check_fts: bool) -> Result<(), StorageError> {
    let result: String = connection
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(|_| StorageError::Unreadable)?;
    if !result.eq_ignore_ascii_case("ok") {
        return Err(StorageError::Unreadable);
    }
    let mut foreign_keys = connection
        .prepare("PRAGMA foreign_key_check")
        .map_err(from_sqlite)?;
    let mut rows = foreign_keys.query([]).map_err(from_sqlite)?;
    if rows.next().map_err(from_sqlite)?.is_some() {
        return Err(StorageError::Unreadable);
    }
    if check_fts {
        connection
            .execute(
                "INSERT INTO messages_fts(messages_fts) VALUES('integrity-check')",
                [],
            )
            .map_err(|_| StorageError::Unreadable)?;
    }
    Ok(())
}

fn preview_plaintext(path: &Path) -> Result<MigrationPreview, StorageError> {
    let connection = open_plaintext(path, true)?;
    let schema = schema_version(&connection)?;
    validate_source_inventory(&connection, schema)?;
    check_integrity(&connection, false)?;
    let counts = counts_from_connection(&connection, schema)?;
    let folders = folder_counts(&connection)?;
    Ok(MigrationPreview {
        schema_version: schema,
        counts,
        folders,
        pending_cleanup: false,
        restore_plaintext: false,
    })
}

/// Create a read-only preview of a pending plaintext migration.
///
/// This function does not read the key, create a lock file or change the
/// database.
pub fn preview_plaintext_migration(path: &Path) -> Result<MigrationPreview, StorageError> {
    match inspect_migration_state(path)? {
        MigrationState::Plaintext | MigrationState::PlaintextWithTemp => preview_plaintext(path),
        MigrationState::EncryptedWithOld => {
            let mut preview = preview_plaintext(&old_artifact(path))?;
            preview.pending_cleanup = true;
            Ok(preview)
        }
        MigrationState::InterruptedSwap => {
            let mut preview = preview_plaintext(&old_artifact(path))?;
            preview.restore_plaintext = true;
            Ok(preview)
        }
        MigrationState::Encrypted | MigrationState::Missing => {
            Err(StorageError::MigrationNotNeeded)
        }
        MigrationState::RecoveryRequired => Err(StorageError::MigrationRecoveryRequired),
    }
}

fn remove_regular_file(path: &Path) -> Result<(), StorageError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
                return Err(StorageError::MigrationRecoveryRequired);
            }
            fs::remove_file(path).map_err(|_| StorageError::IoFailed)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(StorageError::IoFailed),
    }
}

fn remove_artifact(path: &Path, error: StorageError) -> Result<(), StorageError> {
    let paths = artifact_paths(path);
    for path in paths {
        remove_regular_file(&path).map_err(|_| error)?;
    }
    Ok(())
}

fn artifact_paths(path: &Path) -> Vec<PathBuf> {
    let mut paths = vec![path.to_path_buf()];
    for suffix in SIDECAR_SUFFIXES {
        paths.push(sidecar_path(path, suffix));
    }
    paths
}

fn cleanup_old_files(path: &Path) -> Result<(), StorageError> {
    let old = old_artifact(path);
    for target in artifact_paths(&old) {
        remove_regular_file(&target).map_err(|_| StorageError::MigrationCleanupFailed)?;
    }
    for suffix in SIDECAR_SUFFIXES {
        let target = sidecar_path(path, suffix);
        remove_regular_file(&target).map_err(|_| StorageError::MigrationCleanupFailed)?;
    }
    Ok(())
}

fn sync_dir(path: &Path) {
    #[cfg(unix)]
    {
        if let Ok(directory) = File::open(path) {
            let _ = directory.sync_all();
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

fn verify_encrypted_file(path: &Path, key: &DatabaseKey) -> Result<(), StorageError> {
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(from_sqlite)?;
    setup_keyed_connection(&connection, key)?;
    check_integrity(&connection, false)?;
    let schema = schema_version(&connection)?;
    if schema != latest_version() {
        return Err(StorageError::Unreadable);
    }
    Ok(())
}

fn copy_table(
    source: &Connection,
    target: &Connection,
    table: &str,
    columns: &[String],
    key: &str,
) -> Result<(), StorageError> {
    let column_list = columns
        .iter()
        .map(|column| format!("\"{column}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let placeholders = (1..=columns.len())
        .map(|index| format!("?{index}"))
        .collect::<Vec<_>>()
        .join(", ");
    let select_sql = format!("SELECT {column_list} FROM \"{table}\" ORDER BY {key}");
    let insert_sql = format!("INSERT INTO \"{table}\" ({column_list}) VALUES ({placeholders})");
    let mut select = source.prepare(&select_sql).map_err(from_sqlite)?;
    let mut rows = select.query([]).map_err(from_sqlite)?;
    let mut insert = target.prepare(&insert_sql).map_err(from_sqlite)?;
    while let Some(row) = rows.next().map_err(from_sqlite)? {
        let mut values = Vec::with_capacity(columns.len());
        for index in 0..columns.len() {
            values.push(row.get::<_, Value>(index).map_err(from_sqlite)?);
        }
        insert
            .execute(rusqlite::params_from_iter(values.iter()))
            .map_err(from_sqlite)?;
    }
    Ok(())
}

fn read_ordered_rows(
    connection: &Connection,
    table: &str,
    columns: &[String],
    key: &str,
) -> Result<Vec<Vec<Value>>, StorageError> {
    let column_list = columns
        .iter()
        .map(|column| format!("\"{column}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!("SELECT {column_list} FROM \"{table}\" ORDER BY {key}");
    let mut statement = connection.prepare(&sql).map_err(from_sqlite)?;
    let mut rows = statement.query([]).map_err(from_sqlite)?;
    let mut values = Vec::new();
    while let Some(row) = rows.next().map_err(from_sqlite)? {
        let mut item = Vec::with_capacity(columns.len());
        for index in 0..columns.len() {
            item.push(row.get::<_, Value>(index).map_err(from_sqlite)?);
        }
        values.push(item);
    }
    Ok(values)
}

fn run_plaintext_migration(
    path: &Path,
    key: &DatabaseKey,
) -> Result<MigrationOutcome, StorageError> {
    restrict_sidecar_permissions(path)?;
    let temp = temp_artifact(path);
    let old = old_artifact(path);

    let tables;
    let counts;
    {
        let connection = open_plaintext(path, false)?;
        let schema = schema_version(&connection)?;
        tables = validate_source_inventory(&connection, schema)?;
        check_integrity(&connection, true)?;
        let (busy, _, _): (i64, i64, i64) = connection
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .map_err(|_| StorageError::InUse)?;
        if busy != 0 {
            return Err(StorageError::InUse);
        }
        counts = counts_from_connection(&connection, schema)?;
    }

    if fs::symlink_metadata(&temp).is_ok() {
        return Err(StorageError::MigrationRecoveryRequired);
    }
    create_private_new_file(&temp)?;
    let build_result = (|| -> Result<(), StorageError> {
        let source = open_plaintext(path, true)?;
        let mut target = Connection::open_with_flags(
            &temp,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(from_sqlite)?;
        setup_keyed_connection(&target, key)?;
        migrate_connection(&mut target)?;
        {
            let transaction = target.transaction().map_err(from_sqlite)?;
            for (table, columns, key_order) in &tables {
                copy_table(&source, &transaction, table, columns, key_order)?;
            }
            transaction.commit().map_err(from_sqlite)?;
        }
        check_integrity(&target, true)?;
        let found = schema_version(&target)?;
        if found != latest_version() {
            return Err(StorageError::Unreadable);
        }
        target.close().map_err(|(_, error)| from_sqlite(error))?;
        Ok(())
    })();
    if let Err(error) = build_result {
        cleanup_path(&temp);
        return Err(error);
    }

    let verify_result = (|| -> Result<(), StorageError> {
        let source = open_plaintext(path, true)?;
        let target = Connection::open_with_flags(
            &temp,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(from_sqlite)?;
        setup_keyed_connection(&target, key)?;
        check_integrity(&target, false)?;
        let found = schema_version(&target)?;
        if found != latest_version() {
            return Err(StorageError::Unreadable);
        }
        for (table, columns, key_order) in &tables {
            let source_rows = read_ordered_rows(&source, table, columns, key_order)?;
            let target_rows = read_ordered_rows(&target, table, columns, key_order)?;
            if source_rows != target_rows {
                return Err(StorageError::MigrationSourceInvalid);
            }
        }
        Ok(())
    })();
    if let Err(error) = verify_result {
        cleanup_path(&temp);
        return Err(error);
    }

    if flush_file(&temp).is_err() {
        cleanup_path(&temp);
        return Err(StorageError::IoFailed);
    }
    sync_dir(parent_dir(path));

    if fs::symlink_metadata(&old).is_ok() {
        cleanup_path(&temp);
        return Err(StorageError::MigrationRecoveryRequired);
    }
    for suffix in SIDECAR_SUFFIXES {
        if remove_regular_file(&sidecar_path(path, suffix)).is_err() {
            cleanup_path(&temp);
            return Err(StorageError::MigrationRecoveryRequired);
        }
    }

    if fs::rename(path, &old).is_err() {
        cleanup_path(&temp);
        return Err(StorageError::IoFailed);
    }
    if fs::rename(&temp, path).is_err() {
        let _ = fs::rename(&old, path);
        cleanup_path(&temp);
        return Err(StorageError::MigrationNotCompleted);
    }

    if verify_encrypted_file(path, key).is_err() {
        let _ = remove_regular_file(path);
        for suffix in SIDECAR_SUFFIXES {
            let _ = remove_regular_file(&sidecar_path(path, suffix));
        }
        let _ = fs::rename(&old, path);
        return Err(StorageError::MigrationNotCompleted);
    }
    cleanup_old_files(path)?;
    sync_dir(parent_dir(path));
    Ok(MigrationOutcome {
        schema_version: latest_version(),
        counts,
        recovered: false,
    })
}

/// Migrate a plaintext database to an encrypted database.
///
/// The caller must supply the key and key identifier policy. This function
/// takes the exclusive storage lock, checkpoints and verifies the plaintext
/// source, copies rows in one transaction, verifies the encrypted copy and
/// swaps it into place. The old plaintext file is deleted only after the new
/// encrypted file is verified. Deleting a file does not guarantee physical
/// erasure.
pub fn migrate_plaintext_database(
    path: &Path,
    key: &DatabaseKey,
) -> Result<MigrationOutcome, StorageError> {
    let _lock = acquire_exclusive(parent_dir(path))?;
    match inspect_migration_state(path)? {
        MigrationState::Missing | MigrationState::Encrypted => {
            Err(StorageError::MigrationNotNeeded)
        }
        MigrationState::RecoveryRequired => Err(StorageError::MigrationRecoveryRequired),
        MigrationState::PlaintextWithTemp => {
            remove_artifact(
                &temp_artifact(path),
                StorageError::MigrationRecoveryRequired,
            )?;
            run_plaintext_migration(path, key)
        }
        MigrationState::Plaintext => run_plaintext_migration(path, key),
        MigrationState::InterruptedSwap => recover_interrupted_swap(path),
        MigrationState::EncryptedWithOld => recover_cleanup(path, key),
    }
}

fn recover_interrupted_swap(path: &Path) -> Result<MigrationOutcome, StorageError> {
    let temp = temp_artifact(path);
    let old = old_artifact(path);
    remove_artifact(&temp, StorageError::MigrationRecoveryRequired)?;
    for suffix in SIDECAR_SUFFIXES {
        remove_regular_file(&sidecar_path(&old, suffix))
            .map_err(|_| StorageError::MigrationRecoveryRequired)?;
    }
    if fs::rename(&old, path).is_err() {
        return Err(StorageError::MigrationRecoveryRequired);
    }
    Err(StorageError::MigrationNotCompleted)
}

fn recover_cleanup(path: &Path, key: &DatabaseKey) -> Result<MigrationOutcome, StorageError> {
    let old = old_artifact(path);
    if verify_encrypted_file(path, key).is_err() {
        remove_artifact(path, StorageError::MigrationNotCompleted)?;
        if fs::rename(&old, path).is_err() {
            return Err(StorageError::MigrationRecoveryRequired);
        }
        return Err(StorageError::MigrationNotCompleted);
    }
    cleanup_old_files(path)?;
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(from_sqlite)?;
    setup_keyed_connection(&connection, key)?;
    let schema = schema_version(&connection)?;
    let counts = counts_from_connection(&connection, schema)?;
    Ok(MigrationOutcome {
        schema_version: schema,
        counts,
        recovered: true,
    })
}

fn flush_file(path: &Path) -> Result<(), StorageError> {
    let file = File::open(path).map_err(|_| StorageError::IoFailed)?;
    file.sync_all().map_err(|_| StorageError::IoFailed)
}
