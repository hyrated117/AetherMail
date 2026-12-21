// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Encrypted SQLCipher storage checks: key format, at-rest content, plaintext
//! rejection and fixed errors.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aethermail_security::DatabaseKey;
use aethermail_storage::{Database, NewMessage, StorageError};

const KEY_BYTES: [u8; 32] = [0x5a; 32];
const KEY_HEX: &str = "5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a";

struct TestDir(PathBuf);

impl TestDir {
    fn new(label: &str) -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "aethermail-encryption-{label}-{}-{unique}",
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
    DatabaseKey::from_fixed_bytes_for_tests(KEY_BYTES)
}

fn raw_connection(path: &Path, key_literal: &str) -> rusqlite::Connection {
    let connection = rusqlite::Connection::open(path).expect("open raw connection");
    connection
        .execute_batch("PRAGMA cipher_log_level = NONE;")
        .expect("disable cipher logs");
    connection
        .key(Some("main"), key_literal.as_bytes(), false)
        .expect("set raw key");
    connection
}

fn raw_test_connection(path: &Path) -> rusqlite::Connection {
    raw_connection(path, &format!("x'{KEY_HEX}'"))
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn marker() -> NewMessage {
    NewMessage {
        id: "marker-message-id".to_owned(),
        account_id: "marker-account-id".to_owned(),
        folder: "MarkerFolder".to_owned(),
        remote_uid: Some("marker-remote-uid".to_owned()),
        subject: "marker-subject-secret".to_owned(),
        sender: "marker-sender@example.invalid".to_owned(),
        recipients: "marker-recipient@example.invalid".to_owned(),
        body: "marker-body-secret-answer".to_owned(),
        received_at: "2026-12-18T10:00:00Z".to_owned(),
        is_read: false,
    }
}

fn markers() -> [&'static str; 8] {
    [
        "marker-message-id",
        "marker-account-id",
        "MarkerFolder",
        "marker-remote-uid",
        "marker-subject-secret",
        "marker-sender@example.invalid",
        "marker-recipient@example.invalid",
        "marker-body-secret-answer",
    ]
}

#[test]
fn raw_blob_key_opens_and_passphrase_key_does_not() {
    let dir = TestDir::new("raw-key");
    let path = dir.path().join("aethermail.sqlite");
    {
        let database = Database::open_encrypted(&path, &test_key()).expect("open database");
        database
            .messages()
            .insert(&marker())
            .expect("insert message");
    }

    let blob = raw_test_connection(&path);
    let count: i64 = blob
        .query_row("SELECT count(*) FROM messages", [], |row| row.get(0))
        .expect("read with blob literal");
    assert_eq!(count, 1);

    let pragma_literal = format!("PRAGMA key = \"x'{KEY_HEX}'\";");
    let pragma = rusqlite::Connection::open(&path).expect("open raw connection");
    pragma
        .execute_batch("PRAGMA cipher_log_level = NONE;")
        .expect("disable logs");
    pragma
        .execute_batch(&pragma_literal)
        .expect("set raw key with pragma");
    let count: i64 = pragma
        .query_row("SELECT count(*) FROM messages", [], |row| row.get(0))
        .expect("read with pragma key");
    assert_eq!(count, 1);

    let passphrase = rusqlite::Connection::open(&path).expect("open raw connection");
    passphrase
        .execute_batch("PRAGMA cipher_log_level = NONE;")
        .expect("disable logs");
    passphrase
        .key(Some("main"), KEY_BYTES.as_slice(), false)
        .expect("set key as passphrase");
    assert!(
        passphrase
            .query_row("SELECT count(*) FROM sqlite_schema", [], |row| row
                .get::<_, i64>(0))
            .is_err()
    );
}

#[test]
fn cipher_settings_and_version_are_pinned() {
    let dir = TestDir::new("cipher");
    let path = dir.path().join("aethermail.sqlite");
    let _database = Database::open_encrypted(&path, &test_key()).expect("open database");
    let connection = raw_test_connection(&path);

    let settings = |pragma: &str| -> String {
        connection
            .query_row(&format!("PRAGMA {pragma}"), [], |row| row.get(0))
            .expect("read pragma")
    };
    assert_eq!(settings("cipher_page_size"), "4096");
    assert_eq!(settings("cipher_use_hmac"), "1");
    assert_eq!(settings("cipher_plaintext_header_size"), "0");
    assert_eq!(settings("kdf_iter"), "256000");
    assert_eq!(settings("cipher_hmac_algorithm"), "HMAC_SHA512");
    assert_eq!(settings("cipher_kdf_algorithm"), "PBKDF2_HMAC_SHA512");

    let version = settings("cipher_version");
    assert!(version.contains("community"), "cipher version: {version}");
    let provider = settings("cipher_provider");
    assert_eq!(provider, "openssl");
}

#[test]
fn markers_and_sqlite_magic_are_absent_at_rest() {
    let dir = TestDir::new("at-rest");
    let path = dir.path().join("aethermail.sqlite");
    let initial_header;
    {
        let database = Database::open_encrypted(&path, &test_key()).expect("open database");
        database
            .messages()
            .insert(&marker())
            .expect("insert message");
        assert_eq!(
            database
                .messages()
                .search("marker-account-id", "marker-body-secret-answer", 10)
                .expect("search")
                .len(),
            1
        );
        let mut updated = marker();
        updated.subject = "updated-marker-subject".to_owned();
        updated.body = "updated-marker-body".to_owned();
        assert!(
            database
                .messages()
                .delete("marker-account-id", "marker-message-id")
                .expect("delete old message")
        );
        database
            .messages()
            .insert(&updated)
            .expect("insert updated message");
        assert!(
            database
                .messages()
                .search("marker-account-id", "marker-body-secret-answer", 10)
                .expect("old search")
                .is_empty()
        );

        let bytes = fs::read(&path).expect("read database");
        initial_header = bytes[..16].to_vec();
        assert_ne!(&bytes[..16], b"SQLite format 3\0");
        for name in fs::read_dir(dir.path()).expect("list dir") {
            let entry = name.expect("entry");
            if entry.path().is_file() {
                let data = fs::read(entry.path()).expect("read file");
                assert!(
                    !contains(&data, b"SQLite format 3\0"),
                    "SQLite magic in {}",
                    entry.path().display()
                );
                for value in markers() {
                    assert!(
                        !contains(&data, value.as_bytes()),
                        "{value} leaked in {}",
                        entry.path().display()
                    );
                }
            }
        }
    }

    assert_eq!(
        &fs::read(&path).expect("read database")[..16],
        initial_header.as_slice()
    );
    let reopened = Database::open_encrypted(&path, &test_key()).expect("reopen");
    let stored = reopened
        .messages()
        .get("marker-account-id", "marker-message-id")
        .expect("get")
        .expect("message");
    assert_eq!(stored.subject, "updated-marker-subject");
    assert!(
        reopened
            .messages()
            .search("marker-account-id", "updated-marker-body", 10)
            .expect("search updated")
            .len()
            == 1
    );
    for name in fs::read_dir(dir.path()).expect("list dir") {
        let entry = name.expect("entry");
        let data = fs::read(entry.path()).expect("read file");
        assert!(!contains(&data, b"marker-body-secret-answer"));
        assert!(!contains(&data, b"SQLite format 3\0"));
    }
}

#[test]
fn wrong_key_and_corrupt_files_are_unreadable_without_writing() {
    let dir = TestDir::new("wrong-key");
    let path = dir.path().join("aethermail.sqlite");
    {
        let database = Database::open_encrypted(&path, &test_key()).expect("open database");
        database
            .messages()
            .insert(&marker())
            .expect("insert message");
    }
    let before = fs::read(&path).expect("read database");
    let wrong = DatabaseKey::from_fixed_bytes_for_tests([0x3c; 32]);
    assert_eq!(
        Database::open_encrypted(&path, &wrong).expect_err("wrong key"),
        StorageError::Unreadable
    );
    assert_eq!(fs::read(&path).expect("read database"), before);

    let corrupt_path = dir.path().join("corrupt.sqlite");
    fs::write(&corrupt_path, b"not an encrypted database").expect("write corrupt file");
    let before = fs::read(&corrupt_path).expect("read corrupt file");
    assert_eq!(
        Database::open_encrypted(&corrupt_path, &test_key()).expect_err("corrupt"),
        StorageError::Unreadable
    );
    assert_eq!(fs::read(&corrupt_path).expect("read corrupt file"), before);
}

#[test]
fn plaintext_sqlite_files_are_rejected_unchanged() {
    for label in ["rollback", "wal"] {
        let dir = TestDir::new(&format!("plaintext-{label}"));
        let path = dir.path().join("aethermail.sqlite");
        {
            let connection = rusqlite::Connection::open(&path).expect("open plaintext");
            connection
                .execute_batch(
                    "CREATE TABLE messages (id TEXT PRIMARY KEY, body TEXT);
                     INSERT INTO messages VALUES ('m1', 'plaintext marker');",
                )
                .expect("create plaintext data");
            if label == "wal" {
                connection
                    .pragma_update(None, "journal_mode", "WAL")
                    .expect("set WAL");
                connection
                    .execute("INSERT INTO messages VALUES ('m2', 'wal marker')", [])
                    .expect("insert wal row");
                connection
                    .pragma_query_value(None, "wal_checkpoint", |row| row.get::<_, i64>(0))
                    .expect("checkpoint");
            }
        }
        let snapshot = || -> Vec<(String, Vec<u8>)> {
            fs::read_dir(dir.path())
                .expect("list dir")
                .filter_map(|entry| {
                    let entry = entry.expect("entry");
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name == "storage.lock" {
                        None
                    } else {
                        Some((name, fs::read(entry.path()).expect("read file")))
                    }
                })
                .collect()
        };
        let before = snapshot();
        assert!(
            Database::open_encrypted(&path, &test_key()).is_err(),
            "plaintext {label} must fail"
        );
        let after = snapshot();
        assert_eq!(before, after);
    }
}

#[test]
fn new_file_creation_leaves_no_temporary_file_and_zero_byte_rules_hold() {
    let dir = TestDir::new("create");
    let path = dir.path().join("aethermail.sqlite");
    {
        let _database = Database::open_encrypted(&path, &test_key()).expect("create");
        assert!(path.is_file());
        assert!(!dir.path().join("aethermail.sqlite.open-tmp").exists());
    }

    let zero = dir.path().join("zero.sqlite");
    fs::write(&zero, b"").expect("write zero file");
    fs::write(dir.path().join("zero.sqlite-wal"), b"stale").expect("write stale sidecar");
    assert_eq!(
        Database::open_encrypted(&zero, &test_key()).expect_err("zero with sidecar"),
        StorageError::Unreadable
    );
    assert_eq!(fs::read(&zero).expect("read zero"), b"");
    assert_eq!(
        fs::read(dir.path().join("zero.sqlite-wal")).expect("read sidecar"),
        b"stale"
    );

    let blocked = dir.path().join("blocked.sqlite");
    fs::write(dir.path().join("blocked.sqlite.open-tmp"), b"other").expect("write temp path");
    assert_eq!(
        Database::open_encrypted(&blocked, &test_key()).expect_err("temp exists"),
        StorageError::Unreadable
    );
    assert!(!blocked.exists());
    assert_eq!(
        fs::read(dir.path().join("blocked.sqlite.open-tmp")).expect("read temp"),
        b"other"
    );
}

#[test]
fn fixed_errors_hide_raw_details() {
    for error in [
        StorageError::Unreadable,
        StorageError::InUse,
        StorageError::InvalidPath,
        StorageError::TempStoreFailed,
        StorageError::IoFailed,
        StorageError::OperationFailed,
        StorageError::MigrationFailed { version: 2 },
        StorageError::SchemaMismatch {
            found: 1,
            supported: 2,
        },
        StorageError::SchemaTooNew {
            found: 3,
            supported: 2,
        },
    ] {
        let display = error.to_string();
        let debug = format!("{error:?}");
        for text in [display, debug] {
            assert!(!text.contains(KEY_HEX));
            assert!(!text.contains("SQLite failed"));
            assert!(!text.contains("No such file"));
            assert!(!text.contains('/'));
        }
        assert!(std::error::Error::source(&error).is_none());
    }
}
