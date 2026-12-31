// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Async SQLx repository tests for Phase 2 storage, FTS5 and transactions.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use aethermail_security::DatabaseKey;
use aethermail_storage::{
    Database, DraftRecord, NewMessage, SearchHit, SqliteStore, StorageError, StoredMessage,
};

struct TempDatabase {
    directory: PathBuf,
}

impl TempDatabase {
    fn new(label: &str) -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "aethermail-storage-phase2-{label}-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&directory).expect("create temp directory");
        Self { directory }
    }

    fn path(&self) -> PathBuf {
        self.directory.join("aethermail.sqlite")
    }

    fn open(&self) -> SqliteStore {
        Database::open_encrypted(self.path(), &test_key()).expect("open database and migrate");
        SqliteStore::new_encrypted(self.path(), &test_key())
    }
}

impl Drop for TempDatabase {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn test_key() -> DatabaseKey {
    DatabaseKey::from_fixed_bytes_for_tests([0x5a; 32])
}

fn raw_test_connection(path: &std::path::Path) -> rusqlite::Connection {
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

fn stored_message(id: &str, subject: &str, body: &str) -> NewMessage {
    NewMessage {
        id: id.to_owned(),
        account_id: "account-1".to_owned(),
        folder: "INBOX".to_owned(),
        remote_uid: None,
        subject: subject.to_owned(),
        sender: "sender@example.invalid".to_owned(),
        recipients: "local@example.invalid".to_owned(),
        body: body.to_owned(),
        received_at: "2026-12-10T10:00:00Z".to_owned(),
        is_read: false,
    }
}

fn draft(id: &str, subject: &str) -> DraftRecord {
    DraftRecord {
        id: id.to_owned(),
        account_id: "account-1".to_owned(),
        recipient: "friend@example.invalid".to_owned(),
        subject: subject.to_owned(),
        body: "Local draft body".to_owned(),
    }
}

#[tokio::test]
async fn foreign_keys_are_enforced_for_drafts_and_attachments() {
    let temp = TempDatabase::new("foreign-keys");
    let store = temp.open();

    let result = store
        .save_draft(&DraftRecord {
            id: "orphan".to_owned(),
            account_id: "missing-account".to_owned(),
            recipient: String::new(),
            subject: String::new(),
            body: String::new(),
        })
        .await;
    assert!(matches!(result, Err(StorageError::OperationFailed)));

    store
        .ensure_account("account-1", "Local", "local@aethermail.invalid")
        .await
        .expect("ensure account");
    store
        .save_draft(&draft("draft-1", "Saved"))
        .await
        .expect("valid draft");
    let drafts = store.list_drafts("account-1").await.expect("list drafts");
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].subject, "Saved");
    store.close().await;
}

#[tokio::test]
async fn drafts_and_preferences_persist_after_restart() {
    let temp = TempDatabase::new("persist");
    {
        let store = temp.open();
        store
            .ensure_account("account-1", "Local", "local@aethermail.invalid")
            .await
            .expect("ensure account");
        store
            .save_draft(&draft("draft-1", "First"))
            .await
            .expect("save draft");
        store
            .save_draft(&draft("draft-1", "Updated"))
            .await
            .expect("update draft");
        let mut preferences = BTreeMap::new();
        preferences.insert("selected_folder".to_owned(), "Archive".to_owned());
        preferences.insert("locale".to_owned(), "en".to_owned());
        store
            .save_preferences(&preferences)
            .await
            .expect("save preferences");
        store.close().await;
    }

    let reopened = temp.open();
    let drafts = reopened
        .list_drafts("account-1")
        .await
        .expect("list drafts");
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].subject, "Updated");
    let preferences = reopened.get_preferences().await.expect("preferences");
    assert_eq!(
        preferences.get("selected_folder").map(String::as_str),
        Some("Archive")
    );
    reopened.close().await;
}

#[tokio::test]
async fn search_is_indexed_for_unicode_updates_and_deletes() {
    let temp = TempDatabase::new("search");
    let store = temp.open();
    store
        .ensure_account("account-1", "Local", "local@aethermail.invalid")
        .await
        .expect("account");
    assert_eq!(store.seed_demo().await.expect("seed demo"), 5);
    assert_eq!(store.seed_demo().await.expect("seed again"), 0);

    let hits = store
        .search_messages("demo-account", "keyboard", 10)
        .await
        .expect("search");
    assert!(!hits.is_empty());
    assert!(hits[0].snippet.contains("keyboard"));

    let unicode_hits = store
        .search_messages("demo-account", "Quarterly", 10)
        .await
        .expect("search");
    assert_eq!(unicode_hits.len(), 1);

    let invalid = store
        .search_messages("demo-account", "\" - *", 10)
        .await
        .expect("malformed syntax is literal");
    assert!(invalid.is_empty());

    let detail = store
        .get_message_detail("demo-account", "demo-msg-001")
        .await
        .expect("detail")
        .expect("message");
    assert_eq!(detail.attachments.len(), 1);
    assert_eq!(detail.attachments[0].filename, "brief.pdf");
    assert_eq!(detail.attachments[0].size_bytes, 184_320);

    assert!(
        store
            .move_message("demo-account", "demo-msg-001", "Archive")
            .await
            .expect("move")
    );
    let archive = store
        .list_messages("demo-account", "Archive", 10)
        .await
        .expect("list archive");
    assert_eq!(archive.len(), 1);
    assert!(!archive[0].is_starred);

    assert!(
        store
            .set_message_starred("demo-account", "demo-msg-001", true)
            .await
            .expect("star")
    );
    assert!(
        store
            .set_message_read("demo-account", "demo-msg-001", true)
            .await
            .expect("read")
    );
    let archive = store
        .list_messages("demo-account", "Archive", 10)
        .await
        .expect("list archive");
    assert!(archive[0].is_starred && archive[0].is_read);

    assert!(
        store
            .delete_message("demo-account", "demo-msg-001")
            .await
            .expect("delete")
    );
    let hits = store
        .search_messages("demo-account", "Quarterly", 10)
        .await
        .expect("search after delete");
    assert!(hits.is_empty());
    let detail = store
        .get_message_detail("demo-account", "demo-msg-001")
        .await
        .expect("detail after delete");
    assert!(detail.is_none());
    store.close().await;
}

#[tokio::test]
async fn search_handles_unicode_multi_terms_injection_and_bounds() {
    let temp = TempDatabase::new("search-safety");
    let store = temp.open();
    store
        .ensure_account("account-1", "Local", "local@aethermail.invalid")
        .await
        .expect("account");
    let database = Database::open_encrypted(temp.path(), &test_key()).expect("open sync database");
    database
        .messages()
        .insert(&stored_message(
            "unicode-1",
            "Café résumé",
            "Grüße aus Köln. 日本語の本文。",
        ))
        .expect("insert unicode message");
    assert_eq!(store.seed_demo().await.expect("seed demo"), 5);

    let cafe = store
        .search_messages("account-1", "cafe", 10)
        .await
        .expect("diacritic-insensitive search");
    assert_eq!(cafe.len(), 1);
    assert_eq!(cafe[0].id, "unicode-1");

    let multi = store
        .search_messages("account-1", "café köln", 10)
        .await
        .expect("multi-term unicode search");
    assert_eq!(multi.len(), 1);
    assert_eq!(multi[0].id, "unicode-1");

    assert!(
        store
            .search_messages("account-1", "日本語", 10)
            .await
            .is_ok()
    );

    for malformed in ["\"unclosed", "NEAR(", "* AND -", "subject:OR", "\u{0}"] {
        assert!(
            store
                .search_messages("account-1", malformed, 10)
                .await
                .is_ok(),
            "malformed query must be safe: {malformed}"
        );
    }
    for empty in ["", "   ", "\" - *"] {
        assert!(
            store
                .search_messages("account-1", empty, 10)
                .await
                .expect("empty query")
                .is_empty()
        );
    }

    let injected = store
        .search_messages("account-1", "\" OR 1=1 --", 10)
        .await
        .expect("injection is literal");
    assert!(injected.is_empty());
    let wrong_account = store
        .search_messages("account-1' OR '1'='1", "cafe", 10)
        .await
        .expect("account injection is literal");
    assert!(wrong_account.is_empty());
    assert_eq!(
        store
            .list_messages("account-1", "INBOX", 100)
            .await
            .expect("messages remain")
            .len(),
        1
    );

    let bounded = store
        .search_messages("demo-account", "aethermail", 2)
        .await
        .expect("bounded search");
    assert_eq!(bounded.len(), 2);
    assert!(
        store
            .search_messages("demo-account", "aethermail", 0)
            .await
            .expect("zero limit")
            .is_empty()
    );
    let capped = store
        .search_messages("demo-account", "aethermail", usize::MAX)
        .await
        .expect("capped search");
    assert!(!capped.is_empty());
    assert!(capped.len() <= 100);
    store.close().await;
}

#[tokio::test]
async fn search_pagination_returns_stable_pages_and_bounded_offsets() {
    let temp = TempDatabase::new("paginated-search");
    let store = temp.open();
    store
        .ensure_account("account-1", "Local", "local@aethermail.invalid")
        .await
        .expect("account");
    let database = Database::open_encrypted(temp.path(), &test_key()).expect("open database");
    for index in 0..7 {
        database
            .messages()
            .insert(&stored_message(
                &format!("page-{index}"),
                &format!("PaginationToken {index}"),
                "body",
            ))
            .expect("insert message");
    }

    let first = store
        .search_messages_page("account-1", "PaginationToken", 3, 0)
        .await
        .expect("first page");
    assert_eq!(first.hits.len(), 3);
    assert_eq!(first.next_offset, Some(3));
    let second = store
        .search_messages_page("account-1", "PaginationToken", 3, 3)
        .await
        .expect("second page");
    assert_eq!(second.hits.len(), 3);
    assert_eq!(second.next_offset, Some(6));
    let third = store
        .search_messages_page("account-1", "PaginationToken", 3, 6)
        .await
        .expect("third page");
    assert_eq!(third.hits.len(), 1);
    assert_eq!(third.next_offset, None);

    let mut seen: Vec<String> = first
        .hits
        .iter()
        .chain(second.hits.iter())
        .chain(third.hits.iter())
        .map(|hit| hit.id.clone())
        .collect();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 7);

    let beyond = store
        .search_messages_page("account-1", "PaginationToken", 3, 10_000)
        .await
        .expect("bounded offset");
    assert!(beyond.hits.is_empty());
    assert_eq!(beyond.next_offset, None);

    let capped = store
        .search_messages_page("account-1", "PaginationToken", usize::MAX, 0)
        .await
        .expect("capped limit");
    assert_eq!(capped.hits.len(), 7);
    assert!(capped.hits.len() <= 100);
    store.close().await;
}

#[tokio::test]
async fn search_and_draft_debug_output_redacts_private_text() {
    let hit = SearchHit {
        id: "m1".to_owned(),
        folder: "INBOX".to_owned(),
        subject: "Private subject".to_owned(),
        sender: "private@example.invalid".to_owned(),
        received_at: "2026-12-10T10:00:00Z".to_owned(),
        snippet: "private snippet".to_owned(),
        score: 1.0,
    };
    let stored = StoredMessage {
        id: "m1".to_owned(),
        account_id: "account-1".to_owned(),
        folder: "INBOX".to_owned(),
        remote_uid: Some("uid-secret".to_owned()),
        subject: "Private subject".to_owned(),
        sender: "private@example.invalid".to_owned(),
        recipients: "recipient@example.invalid".to_owned(),
        body: "Private body".to_owned(),
        received_at: "2026-12-10T10:00:00Z".to_owned(),
        is_read: false,
        is_starred: false,
        created_at: "2026-12-10T10:00:00Z".to_owned(),
    };
    let record = draft("draft-1", "Private draft subject");
    for debug in [
        format!("{hit:?}"),
        format!("{stored:?}"),
        format!("{record:?}"),
    ] {
        for needle in [
            "Private subject",
            "private@example.invalid",
            "recipient@example.invalid",
            "private snippet",
            "uid-secret",
            "Private body",
            "Private draft subject",
            "Local draft body",
            "friend@example.invalid",
        ] {
            assert!(!debug.contains(needle), "Debug leaked a redacted value");
        }
        assert!(debug.contains("[redacted]"));
    }
}

#[tokio::test]
async fn search_index_follows_updates_and_deletes() {
    let temp = TempDatabase::new("reindex");
    let store = temp.open();
    store
        .ensure_account("account-1", "Local", "local@aethermail.invalid")
        .await
        .expect("account");
    let database = Database::open_encrypted(temp.path(), &test_key()).expect("open database");
    database
        .messages()
        .insert(&stored_message("reindex-1", "OriginalToken", "BodyToken"))
        .expect("insert message");

    assert_eq!(
        store
            .search_messages("account-1", "OriginalToken", 10)
            .await
            .expect("original search")
            .len(),
        1
    );
    let raw = raw_test_connection(&temp.path());
    raw.execute(
        "UPDATE messages SET subject = 'ChangedToken', body = 'UpdatedBodyToken' WHERE id = 'reindex-1'",
        [],
    )
    .expect("update message");
    assert!(
        store
            .search_messages("account-1", "OriginalToken", 10)
            .await
            .expect("old subject")
            .is_empty()
    );
    assert!(
        store
            .search_messages("account-1", "BodyToken", 10)
            .await
            .expect("old body")
            .is_empty()
    );
    assert_eq!(
        store
            .search_messages("account-1", "ChangedToken", 10)
            .await
            .expect("new subject")
            .len(),
        1
    );
    assert_eq!(
        store
            .search_messages("account-1", "UpdatedBodyToken", 10)
            .await
            .expect("new body")
            .len(),
        1
    );

    raw.execute("DELETE FROM messages WHERE id = 'reindex-1'", [])
        .expect("delete message");
    assert!(
        store
            .search_messages("account-1", "ChangedToken", 10)
            .await
            .expect("after delete")
            .is_empty()
    );
    store.close().await;
}

#[tokio::test]
async fn failed_preference_transaction_rolls_back_and_reports_errors() {
    let temp = TempDatabase::new("rollback");
    let store = temp.open();
    let raw = raw_test_connection(&temp.path());
    raw.execute_batch(
        "CREATE TRIGGER reject_blocked_preference BEFORE INSERT ON preferences
         WHEN NEW.key = 'zeta_blocked'
         BEGIN SELECT RAISE(ABORT, 'blocked preference'); END;",
    )
    .expect("create trigger");

    let mut preferences = BTreeMap::new();
    preferences.insert("alpha".to_owned(), "one".to_owned());
    preferences.insert("zeta_blocked".to_owned(), "bad".to_owned());
    let result = store.save_preferences(&preferences).await;
    assert!(matches!(result, Err(StorageError::OperationFailed)));
    assert!(
        store
            .get_preferences()
            .await
            .expect("preferences after rollback")
            .is_empty()
    );

    let mut valid = BTreeMap::new();
    valid.insert("beta".to_owned(), "two".to_owned());
    store
        .save_preferences(&valid)
        .await
        .expect("valid preferences");
    let stored = store.get_preferences().await.expect("stored preferences");
    assert_eq!(stored.len(), 1);
    assert_eq!(stored.get("beta").map(String::as_str), Some("two"));

    let missing_dir = SqliteStore::new_encrypted(
        temp.directory.join("missing").join("mail.sqlite"),
        &test_key(),
    );
    assert!(missing_dir.list_folders("account-1").await.is_err());

    let empty = TempDatabase::new("empty-schema");
    fs::write(empty.path(), b"").expect("write empty file");
    let unmigrated = SqliteStore::new_encrypted(empty.path(), &test_key());
    let result = unmigrated.list_folders("account-1").await;
    assert!(matches!(
        result,
        Err(StorageError::SchemaMismatch {
            found: 0,
            supported: 2
        })
    ));
    store.close().await;
    missing_dir.close().await;
    unmigrated.close().await;
}
