// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aethermail_security::DatabaseKey;
use aethermail_storage::{
    Database, KeyRotationState, MigrationState, StorageError, acquire_exclusive,
    begin_key_rotation, finish_key_rotation, inspect_key_rotation, inspect_migration_state,
    migrate_plaintext_database, preview_plaintext_migration, rollback_key_rotation,
    rotate_encrypted_database, verify_encrypted_database, verify_rotated_old_database,
};

const SCHEMA_V1: &str = include_str!("../migrations/0001_create_messages.sql");
const SCHEMA_V2: &str = include_str!("../migrations/0002_phase2_terminal.sql");

struct TestDir(PathBuf);

impl TestDir {
    fn new(label: &str) -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "aethermail-migration-{label}-{}-{unique}",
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

fn create_plaintext(path: &Path, version: i64) {
    let connection = rusqlite::Connection::open(path).expect("open plaintext");
    connection
        .pragma_update(None, "journal_mode", "WAL")
        .expect("set WAL");
    connection
        .execute_batch(SCHEMA_V1)
        .expect("apply schema v1");
    if version >= 2 {
        connection
            .execute_batch(SCHEMA_V2)
            .expect("apply schema v2");
    }
    connection
        .pragma_update(None, "user_version", version)
        .expect("set schema version");
}

fn seed_v1(connection: &rusqlite::Connection) {
    connection
        .execute_batch(
            "INSERT INTO messages
             (id, account_id, folder, remote_uid, subject, sender, recipients, body, received_at, is_read, created_at)
             VALUES
             ('m1', 'account-1', 'INBOX', 'uid-1', 'Invoice for December', 'sender@example.com', 'to@example.com', 'Please pay the invoice.', '2026-12-01T10:00:00Z', 0, '2026-12-01T10:00:01.000Z'),
             ('m2', 'account-1', 'Sent', 'uid-2', 'Release checklist', 'me@example.com', 'team@example.com', 'Ship the release.', '2026-12-02T10:00:00Z', 1, '2026-12-02T10:00:01.000Z'),
             ('m3', 'account-2', 'INBOX', NULL, 'Second account', 'other@example.com', 'to@example.com', 'Private marker body.', '2026-12-03T10:00:00Z', 0, '2026-12-03T10:00:01.000Z');",
        )
        .expect("seed messages");
}

fn seed_v2(connection: &rusqlite::Connection) {
    connection
        .execute_batch(
            "INSERT INTO accounts (id, display_name, address, created_at)
             VALUES ('account-1', 'Primary', 'primary@example.com', '2026-12-01T09:00:00.000Z'),
                    ('account-2', 'Other', 'other@example.com', '2026-12-01T09:01:00.000Z');
             INSERT INTO folders (account_id, name, sort_order)
             VALUES ('account-1', 'INBOX', 0), ('account-1', 'Sent', 1), ('account-2', 'INBOX', 0);
             INSERT INTO drafts (id, account_id, recipient, subject, body, created_at, updated_at)
             VALUES ('d1', 'account-1', 'to@example.com', 'Draft subject', 'Draft marker body', '2026-12-01T11:00:00.000Z', '2026-12-01T11:30:00.000Z');
             INSERT INTO preferences (key, value, updated_at)
             VALUES ('theme', 'dark', '2026-12-01T12:00:00.000Z');
             INSERT INTO attachments_metadata (id, message_id, filename, media_type, size_bytes)
             VALUES (7, 'm1', 'invoice.pdf', 'application/pdf', 1234);
             UPDATE messages SET is_starred = 1 WHERE id = 'm1';",
        )
        .expect("seed phase2 data");
}

fn raw_encrypted_connection(path: &Path) -> rusqlite::Connection {
    let connection = rusqlite::Connection::open(path).expect("open raw database");
    connection
        .pragma_update(None, "cipher_log_level", "NONE")
        .expect("disable cipher logs");
    let literal = format!("x'{}'", "6b".repeat(32));
    connection
        .key(Some("main"), literal.as_bytes(), false)
        .expect("set raw key");
    connection
}

fn directory_names(path: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(path)
        .expect("list directory")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name != "storage.lock")
        .collect();
    names.sort();
    names
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[test]
fn preview_and_migration_preserve_v1_messages_created_at_and_search() {
    let dir = TestDir::new("v1");
    let path = dir.path().join("aethermail.sqlite");
    {
        create_plaintext(&path, 1);
        let connection = rusqlite::Connection::open(&path).expect("open plaintext");
        seed_v1(&connection);
    }
    let before = fs::read(&path).expect("read plaintext");

    let preview = preview_plaintext_migration(&path).expect("preview");
    assert_eq!(preview.schema_version, 1);
    assert_eq!(preview.counts.messages, 3);
    assert_eq!(preview.counts.accounts, 0);
    assert_eq!(preview.folders.len(), 3);
    assert!(!preview.pending_cleanup);
    assert!(!preview.restore_plaintext);
    assert_eq!(fs::read(&path).expect("read plaintext"), before);
    assert!(!dir.path().join("storage.lock").exists());
    assert!(!dir.path().join("storage.key-id").exists());

    let outcome = migrate_plaintext_database(&path, &test_key()).expect("migrate");
    assert_eq!(outcome.schema_version, 2);
    assert_eq!(outcome.counts.messages, 3);
    assert_eq!(outcome.counts.accounts, 0);
    assert!(!outcome.recovered);

    let names = directory_names(dir.path());
    assert!(!names.iter().any(|name| name.contains("plaintext-old")));
    assert!(!names.iter().any(|name| name.contains("encrypt-tmp")));
    let encrypted = fs::read(&path).expect("read encrypted");
    assert!(!contains(&encrypted, b"SQLite format 3\0"));
    assert!(!contains(&encrypted, b"Private marker body."));
    assert!(!contains(&encrypted, b"Invoice for December"));
    assert!(!contains(&encrypted, b"Release checklist"));

    let database = Database::open_encrypted(&path, &test_key()).expect("open encrypted");
    assert_eq!(database.schema_version().expect("schema"), 2);
    let stored = database
        .messages()
        .get("account-1", "m1")
        .expect("get message")
        .expect("message exists");
    assert_eq!(stored.subject, "Invoice for December");
    assert_eq!(stored.body, "Please pay the invoice.");
    assert_eq!(stored.created_at, "2026-12-01T10:00:01.000Z");
    assert!(!stored.is_starred);
    let hits = database
        .messages()
        .search("account-1", "invoice", 10)
        .expect("search");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "m1");
    let other = database
        .messages()
        .search("account-2", "marker", 10)
        .expect("search other account");
    assert_eq!(other.len(), 1);

    assert_eq!(
        preview_plaintext_migration(&path).expect_err("already migrated"),
        StorageError::MigrationNotNeeded
    );
    assert_eq!(
        inspect_migration_state(&path).expect("state"),
        MigrationState::Encrypted
    );
}

#[test]
fn migration_preserves_v2_tables_and_row_values() {
    let dir = TestDir::new("v2");
    let path = dir.path().join("aethermail.sqlite");
    {
        create_plaintext(&path, 2);
        let connection = rusqlite::Connection::open(&path).expect("open plaintext");
        seed_v1(&connection);
        seed_v2(&connection);
    }

    let preview = preview_plaintext_migration(&path).expect("preview");
    assert_eq!(preview.schema_version, 2);
    assert_eq!(
        (
            preview.counts.messages,
            preview.counts.accounts,
            preview.counts.folders,
            preview.counts.drafts,
            preview.counts.preferences,
            preview.counts.attachments
        ),
        (3, 2, 3, 1, 1, 1)
    );

    let outcome = migrate_plaintext_database(&path, &test_key()).expect("migrate");
    assert_eq!(
        (
            outcome.counts.messages,
            outcome.counts.accounts,
            outcome.counts.folders,
            outcome.counts.drafts,
            outcome.counts.preferences,
            outcome.counts.attachments
        ),
        (3, 2, 3, 1, 1, 1)
    );

    let connection = raw_encrypted_connection(&path);
    let draft: (String, String, String) = connection
        .query_row(
            "SELECT recipient, subject, body FROM drafts WHERE id = 'd1'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("draft row");
    assert_eq!(draft.0, "to@example.com");
    assert_eq!(draft.1, "Draft subject");
    assert_eq!(draft.2, "Draft marker body");
    let starred: i64 = connection
        .query_row(
            "SELECT is_starred FROM messages WHERE id = 'm1'",
            [],
            |row| row.get(0),
        )
        .expect("starred value");
    assert_eq!(starred, 1);
    let attachment: (String, i64) = connection
        .query_row(
            "SELECT filename, size_bytes FROM attachments_metadata WHERE id = 7",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("attachment row");
    assert_eq!(attachment, ("invoice.pdf".to_owned(), 1234));
    let updated: String = connection
        .query_row(
            "SELECT updated_at FROM preferences WHERE key = 'theme'",
            [],
            |row| row.get(0),
        )
        .expect("preference updated_at");
    assert_eq!(updated, "2026-12-01T12:00:00.000Z");
}

#[test]
fn unknown_table_in_plaintext_source_fails_closed_without_changes() {
    let dir = TestDir::new("unknown-table");
    let path = dir.path().join("aethermail.sqlite");
    {
        create_plaintext(&path, 1);
        let connection = rusqlite::Connection::open(&path).expect("open plaintext");
        seed_v1(&connection);
        connection
            .execute_batch("CREATE TABLE unexpected (id TEXT PRIMARY KEY);")
            .expect("add unknown table");
    }
    let before = fs::read(&path).expect("read plaintext");
    let before_names = directory_names(dir.path());

    assert_eq!(
        preview_plaintext_migration(&path).expect_err("preview rejects unknown table"),
        StorageError::MigrationSourceInvalid
    );
    assert_eq!(
        migrate_plaintext_database(&path, &test_key())
            .expect_err("migration rejects unknown table"),
        StorageError::MigrationSourceInvalid
    );
    assert_eq!(fs::read(&path).expect("read plaintext"), before);
    assert_eq!(directory_names(dir.path()), before_names);
    assert_eq!(
        inspect_migration_state(&path).expect("state"),
        MigrationState::Plaintext
    );
}

#[test]
fn corrupt_plaintext_fails_closed_without_changes() {
    let dir = TestDir::new("corrupt");
    let path = dir.path().join("aethermail.sqlite");
    create_plaintext(&path, 1);
    let mut bytes = fs::read(&path).expect("read plaintext");
    let length = bytes.len();
    bytes[length - 1] ^= 0xff;
    bytes[length - 2] ^= 0xff;
    fs::write(&path, &bytes).expect("write corrupt file");
    let before = fs::read(&path).expect("read corrupt");

    assert!(preview_plaintext_migration(&path).is_err());
    assert!(migrate_plaintext_database(&path, &test_key()).is_err());
    assert_eq!(fs::read(&path).expect("read corrupt"), before);
    assert_eq!(directory_names(dir.path()), vec!["aethermail.sqlite"]);
}

#[test]
fn open_shared_session_blocks_exclusive_migration() {
    let dir = TestDir::new("busy");
    let path = dir.path().join("aethermail.sqlite");
    let _database = Database::open_encrypted(&path, &test_key()).expect("open encrypted");

    assert_eq!(
        migrate_plaintext_database(&path, &test_key()).expect_err("shared lock blocks migration"),
        StorageError::InUse
    );
}

#[test]
fn temporary_copy_is_removed_before_retry() {
    let dir = TestDir::new("temp-retry");
    let path = dir.path().join("aethermail.sqlite");
    {
        create_plaintext(&path, 1);
        let connection = rusqlite::Connection::open(&path).expect("open plaintext");
        seed_v1(&connection);
    }
    let temp = dir.path().join("aethermail.sqlite.encrypt-tmp");
    fs::write(&temp, b"unfinished temporary copy").expect("write fake temp");
    assert_eq!(
        inspect_migration_state(&path).expect("state"),
        MigrationState::PlaintextWithTemp
    );
    let preview = preview_plaintext_migration(&path).expect("preview");
    assert_eq!(preview.counts.messages, 3);

    let outcome = migrate_plaintext_database(&path, &test_key()).expect("migrate");
    assert_eq!(outcome.counts.messages, 3);
    assert!(!temp.exists());
    assert!(Database::open_encrypted(&path, &test_key()).is_ok());
}

#[test]
fn interrupted_swap_restores_plaintext_and_reports_incomplete() {
    let dir = TestDir::new("interrupted");
    let path = dir.path().join("aethermail.sqlite");
    let old = dir.path().join("aethermail.sqlite.plaintext-old");
    let temp = dir.path().join("aethermail.sqlite.encrypt-tmp");
    {
        create_plaintext(&old, 1);
        let connection = rusqlite::Connection::open(&old).expect("open plaintext");
        seed_v1(&connection);
    }
    fs::write(&temp, b"unfinished encrypted copy").expect("write fake temp");
    assert_eq!(
        inspect_migration_state(&path).expect("state"),
        MigrationState::InterruptedSwap
    );
    let preview = preview_plaintext_migration(&path).expect("preview");
    assert!(preview.restore_plaintext);
    assert_eq!(preview.counts.messages, 3);
    assert!(!path.exists());

    assert_eq!(
        migrate_plaintext_database(&path, &test_key()).expect_err("must report incomplete"),
        StorageError::MigrationNotCompleted
    );
    assert!(path.is_file());
    assert!(!old.exists());
    assert!(!temp.exists());
    assert_eq!(
        inspect_migration_state(&path).expect("state after restore"),
        MigrationState::Plaintext
    );
    let outcome = migrate_plaintext_database(&path, &test_key()).expect("retry migration");
    assert_eq!(outcome.counts.messages, 3);
}

#[test]
fn old_plaintext_without_active_is_restored_and_previewed() {
    let dir = TestDir::new("old-only");
    let path = dir.path().join("aethermail.sqlite");
    let old = dir.path().join("aethermail.sqlite.plaintext-old");
    {
        create_plaintext(&old, 1);
        let connection = rusqlite::Connection::open(&old).expect("open plaintext");
        seed_v1(&connection);
    }
    let stale_sidecar = dir.path().join("aethermail.sqlite-wal");
    fs::write(&stale_sidecar, b"stale sidecar").expect("write stale sidecar");
    assert_eq!(
        inspect_migration_state(&path).expect("state"),
        MigrationState::OldWithoutActive
    );
    let preview = preview_plaintext_migration(&path).expect("preview");
    assert!(preview.restore_plaintext);
    assert!(!preview.pending_cleanup);
    assert_eq!(preview.counts.messages, 3);

    assert_eq!(
        migrate_plaintext_database(&path, &test_key()).expect_err("restore first"),
        StorageError::MigrationNotCompleted
    );
    assert!(path.is_file());
    assert!(!old.exists());
    assert!(!stale_sidecar.exists());
    assert_eq!(
        inspect_migration_state(&path).expect("state after restore"),
        MigrationState::Plaintext
    );
    let outcome = migrate_plaintext_database(&path, &test_key()).expect("retry migration");
    assert_eq!(outcome.counts.messages, 3);
    assert!(Database::open_encrypted(&path, &test_key()).is_ok());
}

#[test]
fn encrypted_active_with_old_plaintext_is_verified_and_cleaned_up() {
    let dir = TestDir::new("finish-cleanup");
    let path = dir.path().join("aethermail.sqlite");
    {
        let database = Database::open_encrypted(&path, &test_key()).expect("create encrypted");
        let message = aethermail_storage::NewMessage {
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
        };
        database
            .messages()
            .insert(&message)
            .expect("insert message");
    }
    let old = dir.path().join("aethermail.sqlite.plaintext-old");
    {
        create_plaintext(&old, 1);
        let connection = rusqlite::Connection::open(&old).expect("open old plaintext");
        seed_v1(&connection);
    }
    assert_eq!(
        inspect_migration_state(&path).expect("state"),
        MigrationState::EncryptedWithOld
    );
    let preview = preview_plaintext_migration(&path).expect("preview");
    assert!(preview.pending_cleanup);

    let outcome = migrate_plaintext_database(&path, &test_key()).expect("cleanup recovery");
    assert!(outcome.recovered);
    assert_eq!(outcome.schema_version, 2);
    assert_eq!(outcome.counts.messages, 1);
    assert!(!old.exists());
    assert_eq!(
        inspect_migration_state(&path).expect("state after cleanup"),
        MigrationState::Encrypted
    );
    let database = Database::open_encrypted(&path, &test_key()).expect("open active");
    let stored = database
        .messages()
        .get("account-1", "m1")
        .expect("get message")
        .expect("message");
    assert_eq!(stored.subject, "Encrypted subject");
}

#[test]
fn rotates_encrypted_database_key() {
    let dir = TestDir::new("rotate");
    let path = dir.path().join("mail.db");
    let old_key = test_key();
    let database = Database::open_encrypted(&path, &old_key).expect("create encrypted db");
    drop(database);

    let new_key = DatabaseKey::from_fixed_bytes_for_tests([0x9c; 32]);
    let outcome = rotate_encrypted_database(&path, &old_key, &new_key).expect("rotate");
    assert!(outcome.schema_version >= 1);

    assert!(Database::open_encrypted(&path, &old_key).is_err());
    let database = Database::open_encrypted(&path, &new_key).expect("open with new key");
    drop(database);
}

#[test]
fn rotation_keeps_old_database_until_finish_and_can_roll_back() {
    let dir = TestDir::new("rotate-split");
    let path = dir.path().join("mail.db");
    let old_key = test_key();
    let database = Database::open_encrypted(&path, &old_key).expect("create encrypted db");
    drop(database);
    let new_key = DatabaseKey::from_fixed_bytes_for_tests([0x9d; 32]);

    let lock = acquire_exclusive(dir.path()).expect("exclusive lock");
    begin_key_rotation(&path, &old_key, &new_key).expect("begin rotation");
    assert_eq!(
        inspect_key_rotation(&path).expect("rotation state"),
        KeyRotationState::ActiveWithOld
    );
    verify_encrypted_database(&path, &new_key).expect("active uses new key");
    verify_rotated_old_database(&path, &old_key).expect("old copy uses old key");

    rollback_key_rotation(&path).expect("rollback");
    assert_eq!(
        inspect_key_rotation(&path).expect("rotation state"),
        KeyRotationState::None
    );
    verify_encrypted_database(&path, &old_key).expect("rollback restores old key");
    assert!(verify_encrypted_database(&path, &new_key).is_err());

    begin_key_rotation(&path, &old_key, &new_key).expect("begin rotation again");
    finish_key_rotation(&path).expect("finish rotation");
    assert_eq!(
        inspect_key_rotation(&path).expect("rotation state"),
        KeyRotationState::None
    );
    verify_encrypted_database(&path, &new_key).expect("finished rotation keeps new key");
    assert!(verify_rotated_old_database(&path, &old_key).is_err());
    drop(lock);
}
