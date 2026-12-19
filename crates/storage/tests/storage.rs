// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aethermail_security::DatabaseKey;
use aethermail_storage::{Database, MailboxPage, NewMessage, StorageError};
use std::ops::Deref;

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

fn message_at(id: &str, subject: &str, received_at: &str) -> NewMessage {
    let mut item = message(id, subject, "Body");
    item.received_at = received_at.to_owned();
    item
}

fn page_ids(page: &MailboxPage) -> Vec<&str> {
    page.messages
        .iter()
        .map(|message| message.id.as_str())
        .collect()
}

fn test_key() -> DatabaseKey {
    DatabaseKey::from_fixed_bytes_for_tests([0x5a; 32])
}

fn raw_test_connection(path: &Path) -> rusqlite::Connection {
    let connection = rusqlite::Connection::open(path).expect("open raw database");
    connection
        .pragma_update(None, "cipher_log_level", "NONE")
        .expect("disable cipher logs");
    let literal = format!("x'{}'", "5a".repeat(32));
    connection
        .key(Some("main"), literal.as_bytes(), false)
        .expect("set raw key");
    connection
}

struct TestDatabase {
    _dir: TestDir,
    database: Database,
}

impl TestDatabase {
    fn new(label: &str) -> Self {
        let dir = TestDir::new(label);
        fs::create_dir_all(dir.path()).expect("create test directory");
        let path = dir.path().join("aethermail.sqlite");
        let database =
            Database::open_encrypted(&path, &test_key()).expect("open encrypted database");
        Self {
            _dir: dir,
            database,
        }
    }
}

impl Deref for TestDatabase {
    type Target = Database;

    fn deref(&self) -> &Self::Target {
        &self.database
    }
}

#[cfg(unix)]
fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut sidecar = path.as_os_str().to_os_string();
    sidecar.push(suffix);
    PathBuf::from(sidecar)
}

#[cfg(unix)]
fn file_mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;

    fs::metadata(path)
        .expect("read metadata")
        .permissions()
        .mode()
        & 0o777
}

#[cfg(unix)]
fn set_file_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("set file permissions");
}

#[test]
fn insert_get_and_delete_round_trip() {
    let database = TestDatabase::new("memory");
    let messages = database.messages();
    let mut new_message = message("m1", "Invoice", "Please pay the invoice.");
    new_message.is_read = true;

    messages.insert(&new_message).expect("insert message");
    let stored = messages
        .get("account-1", "m1")
        .expect("get message")
        .expect("message");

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

    assert!(
        messages
            .get("account-1", "missing")
            .expect("get missing")
            .is_none()
    );
    assert!(messages.delete("account-1", "m1").expect("delete message"));
    assert!(
        !messages
            .delete("account-1", "m1")
            .expect("delete missing message")
    );
}

#[test]
fn get_and_delete_are_scoped_to_account() {
    let database = TestDatabase::new("memory");
    let messages = database.messages();
    let mut other = message("b1", "Other account", "Body");
    other.account_id = "account-2".to_owned();
    messages
        .insert(&other)
        .expect("insert other account message");

    assert!(
        messages
            .get("account-1", "b1")
            .expect("get other account message")
            .is_none()
    );
    assert!(
        !messages
            .delete("account-1", "b1")
            .expect("delete other account message")
    );
    assert!(
        messages
            .get("account-2", "b1")
            .expect("get own account message")
            .is_some()
    );
    assert!(
        messages
            .delete("account-2", "b1")
            .expect("delete own account message")
    );
}

#[test]
fn search_finds_subject_and_body_matches() {
    let database = TestDatabase::new("memory");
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

    let hits = messages
        .search("account-1", "invoice", 10)
        .expect("search invoice");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "m1");
    assert_eq!(hits[0].folder, "INBOX");
    assert!(hits[0].snippet.to_lowercase().contains("invoice"));
    assert!(hits[0].score.is_finite());

    let hits = messages
        .search("account-1", "CONTRACT", 10)
        .expect("search contract");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "m2");

    let hits = messages
        .search("account-1", "newsletter", 10)
        .expect("search newsletter");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "m3");
}

#[test]
fn search_respects_limit_and_blank_queries() {
    let database = TestDatabase::new("memory");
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

    assert_eq!(
        messages
            .search("account-1", "example", 2)
            .expect("search")
            .len(),
        2
    );
    assert!(
        messages
            .search("account-1", "   ", 10)
            .expect("blank search")
            .is_empty()
    );
    assert!(
        messages
            .search("account-1", "example", 0)
            .expect("zero limit")
            .is_empty()
    );
}

#[test]
fn search_handles_quotes_and_operator_words() {
    let database = TestDatabase::new("memory");
    let messages = database.messages();
    messages
        .insert(&message("m1", "Invoice", "Please pay the invoice."))
        .expect("insert message");

    assert_eq!(
        messages
            .search("account-1", "\"invoice\"", 10)
            .expect("quoted search")
            .len(),
        1
    );
    assert!(messages.search("account-1", "invoice AND", 10).is_ok());
    assert!(messages.search("account-1", "\"", 10).is_ok());
}

#[test]
fn delete_removes_message_from_search() {
    let database = TestDatabase::new("memory");
    let messages = database.messages();
    messages
        .insert(&message("m1", "Invoice", "Please pay the invoice."))
        .expect("insert message");

    assert_eq!(
        messages
            .search("account-1", "invoice", 10)
            .expect("search")
            .len(),
        1
    );
    assert!(messages.delete("account-1", "m1").expect("delete message"));
    assert!(
        messages
            .search("account-1", "invoice", 10)
            .expect("search")
            .is_empty()
    );
}

#[test]
fn search_is_scoped_to_account() {
    let database = TestDatabase::new("memory");
    let messages = database.messages();
    messages
        .insert(&message("a1", "Invoice A", "Body A"))
        .expect("insert a1");
    let mut other = message("b1", "Invoice B", "Body B");
    other.account_id = "account-2".to_owned();
    messages.insert(&other).expect("insert b1");

    let hits = messages
        .search("account-1", "invoice", 10)
        .expect("search account-1");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "a1");
    assert_eq!(hits[0].folder, "INBOX");

    let hits = messages
        .search("account-2", "invoice", 10)
        .expect("search account-2");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "b1");

    assert!(
        messages
            .search("account-3", "invoice", 10)
            .expect("search account-3")
            .is_empty()
    );
}

#[test]
fn list_returns_folder_messages_newest_first() {
    let database = TestDatabase::new("memory");
    let messages = database.messages();

    let oldest = message_at("m1", "Oldest", "2026-12-01T10:00:00Z");
    let middle = message_at("m2", "Middle", "2026-12-02T10:00:00Z");
    let mut newest = message_at("m3", "Newest", "2026-12-03T10:00:00Z");
    newest.is_read = true;
    let mut other_folder = message("m4", "Other folder", "Body");
    other_folder.folder = "Archive".to_owned();
    let mut other_account = message("m5", "Other account", "Body");
    other_account.account_id = "account-2".to_owned();

    for item in [&oldest, &middle, &newest, &other_folder, &other_account] {
        messages.insert(item).expect("insert message");
    }

    let page = messages
        .list("account-1", "INBOX", 10, None)
        .expect("list INBOX");
    assert_eq!(page_ids(&page), vec!["m3", "m2", "m1"]);
    assert!(page.next_cursor.is_none());

    let first = &page.messages[0];
    assert_eq!(first.subject, "Newest");
    assert_eq!(first.sender, "sender@example.com");
    assert_eq!(first.recipients, "recipient@example.com");
    assert_eq!(first.received_at, "2026-12-03T10:00:00Z");
    assert!(first.is_read);
}

#[test]
fn list_paginates_with_cursor() {
    let database = TestDatabase::new("memory");
    let messages = database.messages();

    for index in 0..5 {
        let item = message_at(
            &format!("m{index}"),
            &format!("Message {index}"),
            &format!("2026-12-0{}T10:00:00Z", index + 1),
        );
        messages.insert(&item).expect("insert message");
    }

    let first = messages
        .list("account-1", "INBOX", 2, None)
        .expect("first page");
    assert_eq!(page_ids(&first), vec!["m4", "m3"]);
    let cursor = first.next_cursor.expect("first cursor");

    let second = messages
        .list("account-1", "INBOX", 2, Some(&cursor))
        .expect("second page");
    assert_eq!(page_ids(&second), vec!["m2", "m1"]);
    let cursor = second.next_cursor.expect("second cursor");

    let third = messages
        .list("account-1", "INBOX", 2, Some(&cursor))
        .expect("third page");
    assert_eq!(page_ids(&third), vec!["m0"]);
    assert!(third.next_cursor.is_none());
}

#[test]
fn list_breaks_ties_by_id() {
    let database = TestDatabase::new("memory");
    let messages = database.messages();

    for id in ["a", "b", "c"] {
        messages
            .insert(&message_at(id, id, "2026-12-01T10:00:00Z"))
            .expect("insert message");
    }

    let first = messages
        .list("account-1", "INBOX", 2, None)
        .expect("first page");
    assert_eq!(page_ids(&first), vec!["c", "b"]);
    let cursor = first.next_cursor.expect("cursor");

    let second = messages
        .list("account-1", "INBOX", 2, Some(&cursor))
        .expect("second page");
    assert_eq!(page_ids(&second), vec!["a"]);
    assert!(second.next_cursor.is_none());
}

#[test]
fn list_handles_empty_folder_and_zero_limit() {
    let database = TestDatabase::new("memory");
    let messages = database.messages();

    let empty = messages
        .list("account-1", "INBOX", 10, None)
        .expect("empty list");
    assert!(empty.messages.is_empty());
    assert!(empty.next_cursor.is_none());

    messages
        .insert(&message("m1", "Subject", "Body"))
        .expect("insert message");
    let zero = messages
        .list("account-1", "INBOX", 0, None)
        .expect("zero limit");
    assert!(zero.messages.is_empty());
    assert!(zero.next_cursor.is_none());
}

#[test]
fn list_stops_at_exact_page_boundary() {
    let database = TestDatabase::new("memory");
    let messages = database.messages();

    for index in 0..4 {
        let item = message_at(
            &format!("m{index}"),
            &format!("Message {index}"),
            &format!("2026-12-0{}T10:00:00Z", index + 1),
        );
        messages.insert(&item).expect("insert message");
    }

    let first = messages
        .list("account-1", "INBOX", 2, None)
        .expect("first page");
    assert_eq!(page_ids(&first), vec!["m3", "m2"]);
    let cursor = first.next_cursor.expect("cursor");

    let second = messages
        .list("account-1", "INBOX", 2, Some(&cursor))
        .expect("second page");
    assert_eq!(page_ids(&second), vec!["m1", "m0"]);
    assert!(second.next_cursor.is_none());
}

#[test]
fn list_cursor_ignores_newer_messages() {
    let database = TestDatabase::new("memory");
    let messages = database.messages();

    for index in 0..3 {
        let item = message_at(
            &format!("m{index}"),
            &format!("Message {index}"),
            &format!("2026-12-0{}T10:00:00Z", index + 1),
        );
        messages.insert(&item).expect("insert message");
    }

    let first = messages
        .list("account-1", "INBOX", 2, None)
        .expect("first page");
    assert_eq!(page_ids(&first), vec!["m2", "m1"]);
    let cursor = first.next_cursor.expect("cursor");

    messages
        .insert(&message_at("m3", "Newer", "2026-12-04T10:00:00Z"))
        .expect("insert newer message");

    let second = messages
        .list("account-1", "INBOX", 10, Some(&cursor))
        .expect("second page");
    assert_eq!(page_ids(&second), vec!["m0"]);
    assert!(second.next_cursor.is_none());
}

#[test]
fn limits_are_capped_at_100() {
    let database = TestDatabase::new("memory");
    let messages = database.messages();

    for index in 0..105 {
        let item = message(&format!("m{index}"), &format!("Message {index}"), "example");
        messages.insert(&item).expect("insert message");
    }

    let page = messages
        .list("account-1", "INBOX", 500, None)
        .expect("list page");
    assert_eq!(page.messages.len(), 100);
    let cursor = page.next_cursor.expect("cursor");

    let rest = messages
        .list("account-1", "INBOX", 500, Some(&cursor))
        .expect("next page");
    assert_eq!(rest.messages.len(), 5);
    assert!(rest.next_cursor.is_none());

    let hits = messages
        .search("account-1", "example", 500)
        .expect("search");
    assert_eq!(hits.len(), 100);
}

#[test]
fn database_file_persists_across_reopen() {
    let dir = TestDir::new("file");
    fs::create_dir_all(dir.path()).expect("create test directory");
    let path = dir.path().join("aethermail.sqlite");

    {
        let database = Database::open_encrypted(&path, &test_key()).expect("open database");
        database
            .messages()
            .insert(&message("m1", "Persisted", "Body"))
            .expect("insert message");
    }

    {
        let database = Database::open_encrypted(&path, &test_key()).expect("reopen database");
        let stored = database
            .messages()
            .get("account-1", "m1")
            .expect("get message")
            .expect("message");
        assert_eq!(stored.subject, "Persisted");
    }
}

#[cfg(unix)]
#[test]
fn database_file_uses_private_permissions() {
    let dir = TestDir::new("permissions");
    fs::create_dir_all(dir.path()).expect("create test directory");
    let path = dir.path().join("aethermail.sqlite");

    let database = Database::open_encrypted(&path, &test_key()).expect("open database");
    database
        .messages()
        .insert(&message("m1", "Subject", "Body"))
        .expect("insert message");

    assert_eq!(file_mode(&path), 0o600);

    for suffix in ["-wal", "-shm"] {
        let sidecar = sidecar(&path, suffix);
        assert!(sidecar.is_file(), "{}", sidecar.display());
        assert_eq!(file_mode(&sidecar), 0o600, "{}", sidecar.display());
    }
}

#[cfg(unix)]
#[test]
fn symlinked_database_is_rejected() {
    use std::os::unix::fs::symlink;

    let dir = TestDir::new("symlink");
    fs::create_dir_all(dir.path()).expect("create test directory");
    let target = dir.path().join("target.sqlite");
    fs::write(&target, "").expect("write target");
    let link = dir.path().join("link.sqlite");
    symlink(&target, &link).expect("create symlink");

    match Database::open_encrypted(&link, &test_key()) {
        Err(StorageError::InvalidPath) => {}
        other => panic!("expected an invalid path error, got {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn existing_sidecar_files_use_private_permissions() {
    let dir = TestDir::new("sidecar");
    fs::create_dir_all(dir.path()).expect("create test directory");
    let path = dir.path().join("aethermail.sqlite");
    let database = Database::open_encrypted(&path, &test_key()).expect("open database");
    database
        .messages()
        .insert(&message("m1", "Subject", "Body"))
        .expect("insert message");

    let wal = sidecar(&path, "-wal");
    let shm = sidecar(&path, "-shm");
    assert!(wal.is_file());
    for file in [&path, &wal, &shm] {
        if file.is_file() {
            set_file_mode(file, 0o644);
        }
    }

    let page = database
        .messages()
        .list("account-1", "INBOX", 10, None)
        .expect("list messages");
    assert_eq!(page.messages.len(), 1);

    for file in [&path, &wal, &shm] {
        if file.is_file() {
            assert_eq!(file_mode(file), 0o600, "{}", file.display());
        }
    }
}

#[cfg(unix)]
#[test]
fn sidecar_files_created_after_open_are_restricted() {
    let dir = TestDir::new("new-sidecars");
    fs::create_dir_all(dir.path()).expect("create test directory");
    let path = dir.path().join("aethermail.sqlite");

    let database = Database::open_encrypted(&path, &test_key()).expect("open database");
    database
        .messages()
        .insert(&message("m1", "Subject", "Body"))
        .expect("insert message");

    let wal = sidecar(&path, "-wal");
    let shm = sidecar(&path, "-shm");
    let journal = sidecar(&path, "-journal");
    fs::write(&journal, "").expect("create journal sidecar");
    for file in [&wal, &shm, &journal] {
        set_file_mode(file, 0o644);
    }

    let page = database
        .messages()
        .list("account-1", "INBOX", 10, None)
        .expect("list messages");
    assert_eq!(page.messages.len(), 1);

    for file in [&wal, &shm, &journal] {
        assert_eq!(file_mode(file), 0o600, "{}", file.display());
    }
}

#[cfg(unix)]
fn assert_invalid_input<T: std::fmt::Debug>(result: Result<T, StorageError>, label: &str) {
    match result {
        Err(StorageError::InvalidPath) => {}
        other => panic!("expected an invalid path error for {label}, got {other:?}"),
    }
}

#[cfg(unix)]
fn assert_sidecar_rejected(suffix: &str, replace: impl FnOnce(&Path)) {
    let dir = TestDir::new(&format!("sidecar{}", suffix.trim_start_matches('-')));
    fs::create_dir_all(dir.path()).expect("create test directory");
    let path = dir.path().join("aethermail.sqlite");
    let database = Database::open_encrypted(&path, &test_key()).expect("open database");
    database
        .messages()
        .insert(&message("m1", "Subject", "Body"))
        .expect("insert message");

    let sidecar_path = sidecar(&path, suffix);
    if sidecar_path.exists() {
        fs::remove_file(&sidecar_path).expect("remove existing sidecar");
    }
    replace(&sidecar_path);

    assert_invalid_input(
        database.messages().list("account-1", "INBOX", 10, None),
        suffix,
    );
    assert_invalid_input(
        database
            .messages()
            .insert(&message("m2", "Subject", "Body")),
        suffix,
    );
}

#[cfg(unix)]
#[test]
fn symlinked_sidecars_created_after_open_are_rejected() {
    use std::os::unix::fs::symlink;

    for suffix in ["-wal", "-shm", "-journal"] {
        assert_sidecar_rejected(suffix, |sidecar_path| {
            let target = sidecar_path.with_file_name("target");
            fs::write(&target, "").expect("write target");
            symlink(&target, sidecar_path).expect("create sidecar symlink");
        });
    }
}

#[cfg(unix)]
#[test]
fn non_regular_sidecars_created_after_open_are_rejected() {
    for suffix in ["-wal", "-shm", "-journal"] {
        assert_sidecar_rejected(suffix, |sidecar_path| {
            fs::create_dir(sidecar_path).expect("create sidecar directory");
        });
    }
}

#[cfg(unix)]
#[test]
fn rejected_insert_does_not_persist() {
    let dir = TestDir::new("rejected-insert");
    fs::create_dir_all(dir.path()).expect("create test directory");
    let path = dir.path().join("aethermail.sqlite");

    {
        let database = Database::open_encrypted(&path, &test_key()).expect("open database");
        let journal = sidecar(&path, "-journal");
        fs::create_dir(&journal).expect("create journal sidecar directory");

        assert_invalid_input(
            database
                .messages()
                .insert(&message("m1", "Subject", "Body")),
            "-journal",
        );
        fs::remove_dir(&journal).expect("remove journal sidecar directory");
    }

    let database = Database::open_encrypted(&path, &test_key()).expect("reopen database");
    assert!(
        database
            .messages()
            .get("account-1", "m1")
            .expect("get rejected message")
            .is_none()
    );
}

#[test]
fn newer_schema_file_is_not_modified() {
    let dir = TestDir::new("schema");
    fs::create_dir_all(dir.path()).expect("create test directory");
    let path = dir.path().join("aethermail.sqlite");
    {
        let database =
            Database::open_encrypted(&path, &test_key()).expect("open encrypted database");
        database
            .messages()
            .insert(&message("m1", "Subject", "Body"))
            .expect("insert");
    }
    {
        let connection = raw_test_connection(&path);
        connection
            .pragma_update(None, "journal_mode", "DELETE")
            .expect("set rollback journal");
        connection
            .pragma_update(None, "user_version", 999)
            .expect("set schema version");
        let mode: String = connection
            .pragma_query_value(None, "journal_mode", |row| row.get(0))
            .expect("read journal mode");
        assert_eq!(mode, "delete");
    }

    match Database::open_encrypted(&path, &test_key()) {
        Err(StorageError::SchemaTooNew {
            found: 999,
            supported: 2,
        }) => {}
        other => panic!("expected schema too new, got {other:?}"),
    }

    let connection = raw_test_connection(&path);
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
        let database =
            Database::open_encrypted(&path, &test_key()).expect("open encrypted database");
        let connection = raw_test_connection(&path);
        connection
            .pragma_update(None, "user_version", 999)
            .expect("set schema version");
        drop(database);
    }
    fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).expect("make read-only");

    match Database::open_encrypted(&path, &test_key()) {
        Err(StorageError::SchemaTooNew {
            found: 999,
            supported: 2,
        }) => {}
        other => panic!("expected schema too new, got {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn directory_database_path_is_rejected() {
    let dir = TestDir::new("directory");
    fs::create_dir_all(dir.path()).expect("create test directory");
    let path = dir.path().join("database-dir");
    fs::create_dir(&path).expect("create database directory");

    match Database::open_encrypted(&path, &test_key()) {
        Err(StorageError::InvalidPath) => {}
        other => panic!("expected an invalid path error, got {other:?}"),
    }
}
