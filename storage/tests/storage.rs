// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aethermail_storage::{Database, NewMessage, StorageError};

struct TestDir(PathBuf);

impl TestDir {
    fn new(label: &str) -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock is before the Unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "aethermail-storage-{label}-{}-{unique}",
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

fn message(id: &str, subject: &str, body: &str) -> NewMessage {
    NewMessage {
        id: id.to_owned(),
        account_id: "account-1".to_owned(),
        folder: "INBOX".to_owned(),
        remote_uid: Some(format!("uid-{id}")),
        subject: subject.to_owned(),
        sender: "sender@example.com".to_owned(),
        recipients: "recipient@example.com".to_owned(),
        body: body.to_owned(),
        received_at: "2026-12-01T10:00:00Z".to_owned(),
        is_read: false,
    }
}

#[test]
fn insert_get_and_delete_round_trip() {
    let database = Database::open_in_memory().expect("open database");
    let messages = database.messages();
    let mut new_message = message("m1", "Invoice", "Please pay the invoice.");
    new_message.is_read = true;

    messages.insert(&new_message).expect("insert message");
    let stored = messages.get("m1").expect("get message").expect("message");

    assert_eq!(stored.id, "m1");
    assert_eq!(stored.account_id, "account-1");
    assert_eq!(stored.folder, "INBOX");
    assert_eq!(stored.remote_uid.as_deref(), Some("uid-m1"));
    assert_eq!(stored.subject, "Invoice");
    assert_eq!(stored.sender, "sender@example.com");
    assert_eq!(stored.recipients, "recipient@example.com");
    assert_eq!(stored.body, "Please pay the invoice.");
    assert_eq!(stored.received_at, "2026-12-01T10:00:00Z");
    assert!(stored.is_read);
    assert!(!stored.created_at.is_empty());

    assert!(messages.get("missing").expect("get missing").is_none());
    assert!(messages.delete("m1").expect("delete message"));
    assert!(!messages.delete("m1").expect("delete missing message"));
}

#[test]
fn search_finds_subject_and_body_matches() {
    let database = Database::open_in_memory().expect("open database");
    let messages = database.messages();

    messages
        .insert(&message(
            "m1",
            "Invoice for December",
            "Please pay the invoice by Friday.",
        ))
        .expect("insert m1");
    messages
        .insert(&message(
            "m2",
            "Team meeting",
            "The contract is ready for review.",
        ))
        .expect("insert m2");
    messages
        .insert(&message("m3", "Newsletter", "Weekly product news."))
        .expect("insert m3");

    let hits = messages.search("invoice", 10).expect("search invoice");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "m1");
    assert!(hits[0].snippet.to_lowercase().contains("invoice"));
    assert!(hits[0].score.is_finite());

    let hits = messages.search("CONTRACT", 10).expect("search contract");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "m2");

    let hits = messages
        .search("newsletter", 10)
        .expect("search newsletter");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "m3");
}

#[test]
fn search_respects_limit_and_blank_queries() {
    let database = Database::open_in_memory().expect("open database");
    let messages = database.messages();

    for index in 0..3 {
        messages
            .insert(&message(
                &format!("m{index}"),
                &format!("Message {index}"),
                "A message from example.com.",
            ))
            .expect("insert message");
    }

    assert_eq!(messages.search("example", 2).expect("search").len(), 2);
    assert!(messages.search("   ", 10).expect("blank search").is_empty());
    assert!(
        messages
            .search("example", 0)
            .expect("zero limit")
            .is_empty()
    );
}

#[test]
fn search_handles_quotes_and_operator_words() {
    let database = Database::open_in_memory().expect("open database");
    let messages = database.messages();
    messages
        .insert(&message("m1", "Invoice", "Please pay the invoice."))
        .expect("insert message");

    assert_eq!(
        messages
            .search("\"invoice\"", 10)
            .expect("quoted search")
            .len(),
        1
    );
    assert!(messages.search("invoice AND", 10).is_ok());
    assert!(messages.search("\"", 10).is_ok());
}

#[test]
fn delete_removes_message_from_search() {
    let database = Database::open_in_memory().expect("open database");
    let messages = database.messages();
    messages
        .insert(&message("m1", "Invoice", "Please pay the invoice."))
        .expect("insert message");

    assert_eq!(messages.search("invoice", 10).expect("search").len(), 1);
    assert!(messages.delete("m1").expect("delete message"));
    assert!(messages.search("invoice", 10).expect("search").is_empty());
}

#[test]
fn database_file_persists_across_reopen() {
    let dir = TestDir::new("file");
    fs::create_dir_all(dir.path()).expect("create test directory");
    let path = dir.path().join("aethermail.sqlite");

    {
        let database = Database::open(&path).expect("open database");
        database
            .messages()
            .insert(&message("m1", "Persisted", "Body"))
            .expect("insert message");
    }

    {
        let database = Database::open(&path).expect("reopen database");
        let stored = database
            .messages()
            .get("m1")
            .expect("get message")
            .expect("message");
        assert_eq!(stored.subject, "Persisted");
    }
}

#[cfg(unix)]
#[test]
fn database_file_uses_private_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TestDir::new("permissions");
    fs::create_dir_all(dir.path()).expect("create test directory");
    let path = dir.path().join("aethermail.sqlite");

    let database = Database::open(&path).expect("open database");
    database
        .messages()
        .insert(&message("m1", "Subject", "Body"))
        .expect("insert message");

    let mode = fs::metadata(&path)
        .expect("read database metadata")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600);

    for suffix in ["-wal", "-shm"] {
        let mut sidecar = path.as_os_str().to_os_string();
        sidecar.push(suffix);
        let sidecar = PathBuf::from(sidecar);
        if sidecar.exists() {
            let mode = fs::metadata(&sidecar)
                .expect("read sidecar metadata")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600, "{}", sidecar.display());
        }
    }
}

#[cfg(unix)]
#[test]
fn symlinked_database_is_rejected() {
    use std::io::ErrorKind;
    use std::os::unix::fs::symlink;

    let dir = TestDir::new("symlink");
    fs::create_dir_all(dir.path()).expect("create test directory");
    let target = dir.path().join("target.sqlite");
    fs::write(&target, "").expect("write target");
    let link = dir.path().join("link.sqlite");
    symlink(&target, &link).expect("create symlink");

    match Database::open(&link) {
        Err(StorageError::Io(error)) => assert_eq!(error.kind(), ErrorKind::InvalidInput),
        other => panic!("expected an invalid input error, got {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn existing_sidecar_files_use_private_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TestDir::new("sidecar");
    fs::create_dir_all(dir.path()).expect("create test directory");
    let path = dir.path().join("aethermail.sqlite");
    let wal = dir.path().join("aethermail.sqlite-wal");
    fs::write(&path, "").expect("write database file");
    fs::write(&wal, "").expect("write wal file");
    for file in [&path, &wal] {
        fs::set_permissions(file, fs::Permissions::from_mode(0o644)).expect("set permissions");
    }

    let database = Database::open(&path).expect("open database");
    database
        .messages()
        .insert(&message("m1", "Subject", "Body"))
        .expect("insert message");

    for file in [&path, &wal] {
        let mode = fs::metadata(file)
            .expect("read metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600, "{}", file.display());
    }
}

#[test]
fn newer_schema_file_is_not_modified() {
    let dir = TestDir::new("schema");
    fs::create_dir_all(dir.path()).expect("create test directory");
    let path = dir.path().join("aethermail.sqlite");

    {
        let connection = rusqlite::Connection::open(&path).expect("open raw database");
        connection
            .pragma_update(None, "user_version", 999)
            .expect("set schema version");
        let mode: String = connection
            .pragma_query_value(None, "journal_mode", |row| row.get(0))
            .expect("read journal mode");
        assert_eq!(mode, "delete");
    }

    match Database::open(&path) {
        Err(StorageError::SchemaTooNew {
            found: 999,
            supported: 1,
        }) => {}
        other => panic!("expected schema too new, got {other:?}"),
    }

    let connection = rusqlite::Connection::open(&path).expect("reopen raw database");
    let mode: String = connection
        .pragma_query_value(None, "journal_mode", |row| row.get(0))
        .expect("read journal mode");
    assert_eq!(mode, "delete");
    let version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("read schema version");
    assert_eq!(version, 999);
}

#[cfg(unix)]
#[test]
fn read_only_newer_schema_returns_schema_too_new() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TestDir::new("read-only-schema");
    fs::create_dir_all(dir.path()).expect("create test directory");
    let path = dir.path().join("aethermail.sqlite");

    {
        let connection = rusqlite::Connection::open(&path).expect("open raw database");
        connection
            .pragma_update(None, "user_version", 999)
            .expect("set schema version");
    }
    fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).expect("make read-only");

    match Database::open(&path) {
        Err(StorageError::SchemaTooNew {
            found: 999,
            supported: 1,
        }) => {}
        other => panic!("expected schema too new, got {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn directory_database_path_is_rejected() {
    use std::io::ErrorKind;

    let dir = TestDir::new("directory");
    fs::create_dir_all(dir.path()).expect("create test directory");
    let path = dir.path().join("database-dir");
    fs::create_dir(&path).expect("create database directory");

    match Database::open(&path) {
        Err(StorageError::Io(error)) => assert_eq!(error.kind(), ErrorKind::InvalidInput),
        other => panic!("expected an invalid input error, got {other:?}"),
    }
}
