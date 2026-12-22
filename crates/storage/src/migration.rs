// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Explicit migration from a plaintext SQLite database to an encrypted
//! database.
//!
//! Only this module opens a plaintext database, and only for inspection,
//! verification or migration. Normal storage paths always require a key.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use aethermail_security::DatabaseKey;
use rusqlite::types::Value;
use rusqlite::{Connection, OpenFlags};

use crate::database::{
    OPEN_TMP_SUFFIX, SIDECAR_SUFFIXES, cleanup_path, create_private_new_file, has_sqlite_header,
    migrate_connection, restrict_sidecar_permissions, schema_version, setup_keyed_connection,
    sidecar_path,
};
use crate::error::{StorageError, from_sqlite};
use crate::lock::acquire_exclusive;
use crate::migrations::latest_version;

type SourceTable = (&'static str, Vec<String>, &'static str);
const ENCRYPT_TMP_SUFFIX: &str = ".encrypt-tmp";
const PLAINTEXT_OLD_SUFFIX: &str = ".plaintext-old";
const ROTATION_TMP_SUFFIX: &str = ".rotation-tmp";
const ROTATION_OLD_SUFFIX: &str = ".rotation-old";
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

// Test-only stop points bypass cleanup to model an abrupt process stop.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InterruptPoint {
    BeforeTempCreate,
    AfterTempCreate,
    AfterBuild,
    AfterTempFlush,
    AfterRenameToOld,
    AfterRenameTempToActive,
    DuringOldCleanup,
    AfterOldCleanup,
    RecoveryBeforeRestore,
}

#[cfg(test)]
thread_local! {
    static INTERRUPT_POINT: std::cell::Cell<Option<InterruptPoint>> =
        const { std::cell::Cell::new(None) };
}

#[cfg(test)]
fn set_interrupt_point(point: Option<InterruptPoint>) {
    INTERRUPT_POINT.with(|slot| slot.set(point));
}

#[cfg(test)]
fn interrupt_at(point: InterruptPoint) {
    INTERRUPT_POINT.with(|slot| {
        if slot.get() == Some(point) {
            slot.set(None);
            panic!("migration interrupted at {point:?}");
        }
    });
}

macro_rules! interrupt_point {
    ($point:ident) => {{
        #[cfg(test)]
        interrupt_at(InterruptPoint::$point);
    }};
}

// Test-only blocking hook for real process-crash tests. It is active only in
// debug builds and only when AETHERMAIL_CRASH_POINT names this point. In
// release builds it is a no-op so call sites stay unconditional.
#[cfg(debug_assertions)]
fn crash_test_block(path: &Path, point: &str) {
    if std::env::var("AETHERMAIL_CRASH_POINT").as_deref() != Ok(point) {
        return;
    }
    let _ = std::fs::write(parent_dir(path).join(".crash-marker"), b"ready");
    // Block until the test process kills us. A fixed sleep risks either
    // finishing the migration before the kill or hanging the suite.
    loop {
        std::thread::park();
    }
}

#[cfg(not(debug_assertions))]
fn crash_test_block(_path: &Path, _point: &str) {}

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
    /// The old plaintext database exists without an active database or a
    /// temporary encrypted copy.
    OldWithoutActive,
    /// An unknown file mix or a symlinked artifact exists.
    RecoveryRequired,
}

/// File state for a database key rotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyRotationState {
    /// No rotation artifacts exist.
    None,
    /// The active database exists with a temporary copy beside it.
    ActiveWithTemp,
    /// The active database exists with the old database kept beside it.
    ActiveWithOld,
    /// The old database exists without an active database.
    OldWithoutActive,
    /// Rotation artifacts are unexpected, linked or not regular files.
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

fn rotation_temp_artifact(path: &Path) -> PathBuf {
    append_suffix(path, ROTATION_TMP_SUFFIX)
}

fn rotation_old_artifact(path: &Path) -> PathBuf {
    append_suffix(path, ROTATION_OLD_SUFFIX)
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
    if has_sqlite_header(path).map_err(|_| StorageError::IoFailed)? {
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

fn inspect_rotation_artifact(path: &Path) -> Result<bool, StorageError> {
    inspect_artifact(path).map_err(|error| match error {
        StorageError::MigrationRecoveryRequired => StorageError::RotationRecoveryRequired,
        error => error,
    })
}

/// Inspect rotation artifacts without changing any file.
pub fn inspect_key_rotation(path: &Path) -> Result<KeyRotationState, StorageError> {
    let active = !matches!(inspect_active(path)?, ActiveKind::Missing);
    let old = inspect_rotation_artifact(&rotation_old_artifact(path))?;
    let temp = inspect_rotation_artifact(&rotation_temp_artifact(path))?;
    Ok(match (active, old, temp) {
        (_, false, false) => KeyRotationState::None,
        (true, false, true) => KeyRotationState::ActiveWithTemp,
        (true, true, false) => KeyRotationState::ActiveWithOld,
        (false, true, _) => KeyRotationState::OldWithoutActive,
        _ => KeyRotationState::RecoveryRequired,
    })
}

/// Inspect the active database and migration artifacts without changing them.
pub fn inspect_migration_state(path: &Path) -> Result<MigrationState, StorageError> {
    if inspect_rotation_artifact(&rotation_old_artifact(path))?
        || inspect_rotation_artifact(&rotation_temp_artifact(path))?
    {
        return Err(StorageError::RotationRecoveryRequired);
    }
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
        (ActiveKind::Missing, true, false) => MigrationState::OldWithoutActive,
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
    rows.collect::<Result<Vec<_>, _>>().map_err(from_sqlite)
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
    rows.map(|row| {
        let (account_id, folder, message_count) = row.map_err(from_sqlite)?;
        Ok(MigrationFolderCount {
            account_id,
            folder,
            message_count: u64::try_from(message_count.max(0)).unwrap_or(0),
        })
    })
    .collect()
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
        MigrationState::InterruptedSwap | MigrationState::OldWithoutActive => {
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
    remove_sidecars(path, error)?;
    remove_regular_file(path).map_err(|_| error)?;
    Ok(())
}

fn artifact_paths(path: &Path) -> Vec<PathBuf> {
    let mut paths = vec![path.to_path_buf()];
    for suffix in SIDECAR_SUFFIXES {
        paths.push(sidecar_path(path, suffix));
    }
    paths
}

fn remove_sidecars(path: &Path, error: StorageError) -> Result<(), StorageError> {
    for suffix in SIDECAR_SUFFIXES {
        remove_regular_file(&sidecar_path(path, suffix)).map_err(|_| error)?;
    }
    Ok(())
}

fn cleanup_old_files(path: &Path) -> Result<(), StorageError> {
    let old = old_artifact(path);
    let temp = temp_artifact(path);
    remove_sidecars(&old, StorageError::MigrationCleanupFailed)?;
    remove_sidecars(&temp, StorageError::MigrationCleanupFailed)?;
    remove_sidecars(path, StorageError::MigrationCleanupFailed)?;
    interrupt_point!(DuringOldCleanup);
    remove_regular_file(&old).map_err(|_| StorageError::MigrationCleanupFailed)?;
    interrupt_point!(AfterOldCleanup);
    Ok(())
}

fn sync_dir(path: &Path) {
    #[cfg(unix)]
    {
        if let Ok(directory) = fs::File::open(path) {
            let _ = directory.sync_all();
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

/// Check that a key opens an existing encrypted database without changing it.
pub fn verify_encrypted_database(path: &Path, key: &DatabaseKey) -> Result<(), StorageError> {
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

/// Check that a key opens the old database kept during a rotation.
pub fn verify_rotated_old_database(path: &Path, key: &DatabaseKey) -> Result<(), StorageError> {
    verify_encrypted_database(&rotation_old_artifact(path), key)
}

fn quoted_column_list(columns: &[String]) -> String {
    columns
        .iter()
        .map(|column| format!("\"{column}\""))
        .collect::<Vec<_>>()
        .join(", ")
}

fn row_values(row: &rusqlite::Row<'_>, count: usize) -> Result<Vec<Value>, StorageError> {
    let mut values = Vec::with_capacity(count);
    for index in 0..count {
        values.push(row.get::<_, Value>(index).map_err(from_sqlite)?);
    }
    Ok(values)
}

fn copy_table(
    source: &Connection,
    target: &Connection,
    table: &str,
    columns: &[String],
    key: &str,
) -> Result<(), StorageError> {
    let column_list = quoted_column_list(columns);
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
        let values = row_values(row, columns.len())?;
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
    let column_list = quoted_column_list(columns);
    let sql = format!("SELECT {column_list} FROM \"{table}\" ORDER BY {key}");
    let mut statement = connection.prepare(&sql).map_err(from_sqlite)?;
    let mut rows = statement.query([]).map_err(from_sqlite)?;
    let mut values = Vec::new();
    while let Some(row) = rows.next().map_err(from_sqlite)? {
        values.push(row_values(row, columns.len())?);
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
    interrupt_point!(BeforeTempCreate);

    if fs::symlink_metadata(&temp).is_ok() {
        return Err(StorageError::MigrationRecoveryRequired);
    }
    create_private_new_file(&temp)?;
    interrupt_point!(AfterTempCreate);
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
    interrupt_point!(AfterBuild);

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
    interrupt_point!(AfterTempFlush);

    if fs::symlink_metadata(&old).is_ok() {
        cleanup_path(&temp);
        return Err(StorageError::MigrationRecoveryRequired);
    }
    if remove_sidecars(path, StorageError::MigrationRecoveryRequired).is_err() {
        cleanup_path(&temp);
        return Err(StorageError::MigrationRecoveryRequired);
    }

    if fs::rename(path, &old).is_err() {
        cleanup_path(&temp);
        return Err(StorageError::IoFailed);
    }
    sync_dir(parent_dir(path));
    interrupt_point!(AfterRenameToOld);
    crash_test_block(path, "AfterRenameToOld");

    if fs::rename(&temp, path).is_err() {
        if fs::rename(&old, path).is_ok() {
            cleanup_path(&temp);
            sync_dir(parent_dir(path));
            return Err(StorageError::MigrationNotCompleted);
        }
        return Err(StorageError::MigrationRecoveryRequired);
    }
    sync_dir(parent_dir(path));
    interrupt_point!(AfterRenameTempToActive);

    if verify_encrypted_database(path, key).is_err() {
        remove_artifact(path, StorageError::MigrationRecoveryRequired)?;
        return restore_interrupted_plaintext(path);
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
        MigrationState::InterruptedSwap | MigrationState::OldWithoutActive => {
            restore_interrupted_plaintext(path)
        }
        MigrationState::EncryptedWithOld => recover_cleanup(path, key),
    }
}

fn restore_interrupted_plaintext(path: &Path) -> Result<MigrationOutcome, StorageError> {
    let temp = temp_artifact(path);
    let old = old_artifact(path);
    remove_artifact(&temp, StorageError::MigrationRecoveryRequired)?;
    remove_sidecars(path, StorageError::MigrationRecoveryRequired)?;
    remove_sidecars(&old, StorageError::MigrationRecoveryRequired)?;
    interrupt_point!(RecoveryBeforeRestore);
    if fs::rename(&old, path).is_err() {
        return Err(StorageError::MigrationRecoveryRequired);
    }
    sync_dir(parent_dir(path));
    Err(StorageError::MigrationNotCompleted)
}

fn recover_cleanup(path: &Path, key: &DatabaseKey) -> Result<MigrationOutcome, StorageError> {
    if verify_encrypted_database(path, key).is_err() {
        remove_artifact(path, StorageError::MigrationRecoveryRequired)?;
        return restore_interrupted_plaintext(path);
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
    let file = fs::OpenOptions::new()
        .write(true)
        .open(path)
        .map_err(|_| StorageError::IoFailed)?;
    file.sync_all().map_err(|_| StorageError::IoFailed)
}

/// Rotate an encrypted database and keep the old file until cleanup.
///
/// The caller must hold the exclusive storage lock. The active database is
/// copied to a temporary file with the new key, verified and swapped into
/// place. The old database stays at the rotation-old path for recovery until
/// [`finish_key_rotation`] removes it.
pub fn begin_key_rotation(
    path: &Path,
    old_key: &DatabaseKey,
    new_key: &DatabaseKey,
) -> Result<MigrationOutcome, StorageError> {
    if inspect_migration_state(path)? != MigrationState::Encrypted {
        return Err(StorageError::MigrationNotNeeded);
    }
    let temp = rotation_temp_artifact(path);
    create_private_new_file(&temp)?;

    let export_result = (|| -> Result<(), StorageError> {
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(from_sqlite)?;
        setup_keyed_connection(&connection, old_key)?;
        let new_literal = crate::database::key_literal(new_key);
        let new_literal_str =
            std::str::from_utf8(new_literal.as_slice()).map_err(|_| StorageError::Unreadable)?;
        let temp_text = temp.to_string_lossy().replace('\'', "''");
        connection
            .execute_batch(&format!(
                "ATTACH DATABASE '{temp_text}' AS rotated KEY \"{new_literal_str}\";"
            ))
            .map_err(from_sqlite)?;
        connection
            .query_row("SELECT sqlcipher_export('rotated');", [], |_| Ok(()))
            .map_err(from_sqlite)?;
        let source_schema = schema_version(&connection)?;
        connection
            .execute_batch(&format!("PRAGMA rotated.user_version = {source_schema};"))
            .map_err(from_sqlite)?;
        connection
            .execute_batch("DETACH DATABASE rotated;")
            .map_err(from_sqlite)?;
        connection
            .close()
            .map_err(|(_, error)| from_sqlite(error))?;
        Ok(())
    })();

    if let Err(error) = export_result {
        cleanup_path(&temp);
        return Err(error);
    }

    if verify_encrypted_database(&temp, new_key).is_err() {
        cleanup_path(&temp);
        return Err(StorageError::Unreadable);
    }
    if flush_file(&temp).is_err() {
        cleanup_path(&temp);
        return Err(StorageError::IoFailed);
    }
    sync_dir(parent_dir(path));

    let old = rotation_old_artifact(path);
    for suffix in SIDECAR_SUFFIXES {
        if remove_regular_file(&sidecar_path(path, suffix)).is_err() {
            cleanup_path(&temp);
            return Err(StorageError::RotationRecoveryRequired);
        }
    }
    if inspect_rotation_artifact(&old)? {
        cleanup_path(&temp);
        return Err(StorageError::RotationRecoveryRequired);
    }
    if fs::rename(path, &old).is_err() {
        cleanup_path(&temp);
        return Err(StorageError::IoFailed);
    }
    if fs::rename(&temp, path).is_err() {
        let _ = fs::rename(&old, path);
        cleanup_path(&temp);
        sync_dir(parent_dir(path));
        return Err(StorageError::MigrationNotCompleted);
    }
    crash_test_block(path, "AfterRenameTempToActive");
    if verify_encrypted_database(path, new_key).is_err() {
        let _ = remove_regular_file(path);
        for suffix in SIDECAR_SUFFIXES {
            let _ = remove_regular_file(&sidecar_path(path, suffix));
        }
        let _ = fs::rename(&old, path);
        sync_dir(parent_dir(path));
        return Err(StorageError::MigrationNotCompleted);
    }
    sync_dir(parent_dir(path));

    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(from_sqlite)?;
    setup_keyed_connection(&connection, new_key)?;
    let schema = schema_version(&connection)?;
    let counts = counts_from_connection(&connection, schema)?;
    Ok(MigrationOutcome {
        schema_version: schema,
        counts,
        recovered: false,
    })
}

/// Remove rotation artifacts after the new key is stored.
///
/// The caller must hold the exclusive storage lock.
pub fn finish_key_rotation(path: &Path) -> Result<(), StorageError> {
    let old = rotation_old_artifact(path);
    let temp = rotation_temp_artifact(path);
    for suffix in SIDECAR_SUFFIXES {
        remove_regular_file(&sidecar_path(path, suffix))
            .map_err(|_| StorageError::RotationCleanupFailed)?;
        remove_regular_file(&sidecar_path(&old, suffix))
            .map_err(|_| StorageError::RotationCleanupFailed)?;
        remove_regular_file(&sidecar_path(&temp, suffix))
            .map_err(|_| StorageError::RotationCleanupFailed)?;
    }
    remove_regular_file(&old).map_err(|_| StorageError::RotationCleanupFailed)?;
    remove_regular_file(&temp).map_err(|_| StorageError::RotationCleanupFailed)?;
    sync_dir(parent_dir(path));
    Ok(())
}

/// Roll back a rotation by restoring the old database or removing its temp file.
///
/// The caller must hold the exclusive storage lock.
pub fn rollback_key_rotation(path: &Path) -> Result<(), StorageError> {
    let old = rotation_old_artifact(path);
    let temp = rotation_temp_artifact(path);
    if inspect_rotation_artifact(&old)? {
        remove_artifact(path, StorageError::RotationRecoveryRequired)?;
        for suffix in SIDECAR_SUFFIXES {
            remove_regular_file(&sidecar_path(&old, suffix))
                .map_err(|_| StorageError::RotationRecoveryRequired)?;
        }
        for target in artifact_paths(&temp) {
            remove_regular_file(&target).map_err(|_| StorageError::RotationRecoveryRequired)?;
        }
        if fs::rename(&old, path).is_err() {
            return Err(StorageError::RotationRecoveryRequired);
        }
    } else {
        for target in artifact_paths(&temp) {
            remove_regular_file(&target).map_err(|_| StorageError::RotationRecoveryRequired)?;
        }
    }
    sync_dir(parent_dir(path));
    Ok(())
}

/// Rotate an encrypted database and finish cleanup in one call.
///
/// The active database must be encrypted. A temporary copy is built with the
/// new key, verified, and swapped into place. The old file is removed only
/// after the new file is verified.
pub fn rotate_encrypted_database(
    path: &Path,
    old_key: &DatabaseKey,
    new_key: &DatabaseKey,
) -> Result<MigrationOutcome, StorageError> {
    let _lock = acquire_exclusive(parent_dir(path))?;
    let outcome = begin_key_rotation(path, old_key, new_key)?;
    finish_key_rotation(path)?;
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Database;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::time::{SystemTime, UNIX_EPOCH};

    const SCHEMA_V1: &str = include_str!("../migrations/0001_create_messages.sql");

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(label: &str) -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock")
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "aethermail-migration-unit-{label}-{}-{unique}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create test directory");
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

    fn test_key() -> DatabaseKey {
        DatabaseKey::from_fixed_bytes_for_tests([0x6b; 32])
    }

    fn create_plaintext(path: &Path) {
        let connection = Connection::open(path).expect("open plaintext");
        connection
            .pragma_update(None, "journal_mode", "WAL")
            .expect("set WAL");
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
                 ('m1', 'account-1', 'INBOX', 'uid-1', 'Migration subject', 'sender@example.com', 'to@example.com', 'Migration body.', '2026-12-01T10:00:00Z', 0, '2026-12-01T10:00:01.000Z');",
            )
            .expect("seed message");
    }

    struct Fixture {
        _dir: TestDir,
        path: PathBuf,
        key: DatabaseKey,
    }

    impl Fixture {
        fn new(label: &str) -> Self {
            let dir = TestDir::new(label);
            let path = dir.path().join("aethermail.sqlite");
            create_plaintext(&path);
            Self {
                _dir: dir,
                path,
                key: test_key(),
            }
        }

        fn temp(&self) -> PathBuf {
            temp_artifact(&self.path)
        }

        fn old(&self) -> PathBuf {
            old_artifact(&self.path)
        }

        fn state(&self) -> MigrationState {
            inspect_migration_state(&self.path).expect("inspect state")
        }

        fn migrate(&self) -> Result<MigrationOutcome, StorageError> {
            migrate_plaintext_database(&self.path, &self.key)
        }

        fn interrupt_at(&self, point: InterruptPoint) {
            set_interrupt_point(Some(point));
            let result = catch_unwind(AssertUnwindSafe(|| self.migrate()));
            set_interrupt_point(None);
            assert!(result.is_err(), "migration must stop at {point:?}");
        }

        fn assert_plaintext_data(&self) {
            assert_eq!(self.state(), MigrationState::Plaintext);
            let connection = open_plaintext(&self.path, true).expect("open plaintext");
            let subject: String = connection
                .query_row("SELECT subject FROM messages WHERE id = 'm1'", [], |row| {
                    row.get(0)
                })
                .expect("read restored message");
            assert_eq!(subject, "Migration subject");
        }

        fn assert_encrypted_data(&self) {
            assert_eq!(self.state(), MigrationState::Encrypted);
            assert!(!self.old().exists());
            assert!(!self.temp().exists());
            {
                let database =
                    Database::open_encrypted(&self.path, &self.key).expect("open encrypted");
                assert_eq!(database.schema_version().expect("schema"), latest_version());
                let stored = database
                    .messages()
                    .get("account-1", "m1")
                    .expect("get message")
                    .expect("message");
                assert_eq!(stored.subject, "Migration subject");
                assert_eq!(stored.body, "Migration body.");
            }
        }
    }

    #[test]
    fn interruptions_at_every_migration_step_recover_or_complete_on_next_run() {
        let cases = [
            (InterruptPoint::BeforeTempCreate, MigrationState::Plaintext),
            (
                InterruptPoint::AfterTempCreate,
                MigrationState::PlaintextWithTemp,
            ),
            (
                InterruptPoint::AfterBuild,
                MigrationState::PlaintextWithTemp,
            ),
            (
                InterruptPoint::AfterTempFlush,
                MigrationState::PlaintextWithTemp,
            ),
            (
                InterruptPoint::AfterRenameToOld,
                MigrationState::InterruptedSwap,
            ),
            (
                InterruptPoint::AfterRenameTempToActive,
                MigrationState::EncryptedWithOld,
            ),
            (
                InterruptPoint::DuringOldCleanup,
                MigrationState::EncryptedWithOld,
            ),
            (InterruptPoint::AfterOldCleanup, MigrationState::Encrypted),
        ];
        for (point, expected_state) in cases {
            let fixture = Fixture::new(&format!("step-{point:?}"));
            fixture.interrupt_at(point);
            assert_eq!(
                fixture.state(),
                expected_state,
                "state after interruption at {point:?}"
            );
            match expected_state {
                MigrationState::Plaintext | MigrationState::PlaintextWithTemp => {
                    let outcome = fixture.migrate().expect("next run migrates");
                    assert!(!outcome.recovered, "fresh migration after {point:?}");
                    assert_eq!(outcome.counts.messages, 1);
                }
                MigrationState::InterruptedSwap => {
                    assert_eq!(
                        fixture.migrate().expect_err("next run restores plaintext"),
                        StorageError::MigrationNotCompleted
                    );
                    fixture.assert_plaintext_data();
                    let outcome = fixture.migrate().expect("retry after restore");
                    assert!(!outcome.recovered);
                    assert_eq!(outcome.counts.messages, 1);
                }
                MigrationState::EncryptedWithOld => {
                    let outcome = fixture.migrate().expect("next run finishes cleanup");
                    assert!(outcome.recovered);
                    assert_eq!(outcome.counts.messages, 1);
                }
                MigrationState::Encrypted => {
                    assert_eq!(
                        fixture.migrate().expect_err("already encrypted"),
                        StorageError::MigrationNotNeeded
                    );
                }
                _ => panic!("unexpected expected state for {point:?}"),
            }
            fixture.assert_encrypted_data();
        }
    }

    #[test]
    fn interrupted_swap_recovery_resumes_after_old_plaintext_only_interruption() {
        let fixture = Fixture::new("swap-recovery");
        fixture.interrupt_at(InterruptPoint::AfterRenameToOld);
        assert_eq!(fixture.state(), MigrationState::InterruptedSwap);

        fixture.interrupt_at(InterruptPoint::RecoveryBeforeRestore);
        assert_eq!(fixture.state(), MigrationState::OldWithoutActive);
        let preview = preview_plaintext_migration(&fixture.path).expect("preview old plaintext");
        assert!(preview.restore_plaintext);
        assert!(!preview.pending_cleanup);
        assert_eq!(preview.counts.messages, 1);

        assert_eq!(
            fixture.migrate().expect_err("restore old plaintext"),
            StorageError::MigrationNotCompleted
        );
        fixture.assert_plaintext_data();
        fixture.migrate().expect("retry migration");
        fixture.assert_encrypted_data();
    }

    #[test]
    fn failed_old_cleanup_keeps_old_database_and_retries_on_next_run() {
        let fixture = Fixture::new("cleanup-retry");
        fixture.migrate().expect("initial migration");
        let old = fixture.old();
        create_plaintext(&old);
        let blocker = sidecar_path(&old, "-wal");
        fs::create_dir(&blocker).expect("create blocking directory");
        assert_eq!(fixture.state(), MigrationState::EncryptedWithOld);

        assert_eq!(
            fixture.migrate().expect_err("cleanup fails"),
            StorageError::MigrationCleanupFailed
        );
        assert_eq!(fixture.state(), MigrationState::EncryptedWithOld);
        assert!(old.is_file());

        fs::remove_dir(&blocker).expect("remove blocking directory");
        let outcome = fixture.migrate().expect("cleanup retries");
        assert!(outcome.recovered);
        assert_eq!(outcome.counts.messages, 1);
        fixture.assert_encrypted_data();
    }

    #[test]
    fn failed_active_verification_restores_plaintext_before_retry() {
        let fixture = Fixture::new("verify-fail");
        let old = fixture.old();
        fs::rename(&fixture.path, &old).expect("keep old plaintext");
        let wrong_key = DatabaseKey::from_fixed_bytes_for_tests([0x77; 32]);
        {
            let database = Database::open_encrypted(&fixture.path, &wrong_key)
                .expect("create wrong-key active database");
            assert_eq!(database.schema_version().expect("schema"), latest_version());
        }
        assert_eq!(fixture.state(), MigrationState::EncryptedWithOld);

        assert_eq!(
            fixture.migrate().expect_err("active does not verify"),
            StorageError::MigrationNotCompleted
        );
        fixture.assert_plaintext_data();
        fixture.migrate().expect("retry migration");
        fixture.assert_encrypted_data();
    }
}
