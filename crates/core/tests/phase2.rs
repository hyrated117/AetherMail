// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Phase 2 async storage guard tests: policy enforcement, draft and
//! preference round trips, FTS5 search and privacy-safe audit details.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aethermail_core::{App, AppConfig, DraftRecord, StorageAccessError};
use aethermail_security::{AuditAction, MemorySecretStore};

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "aethermail-core-phase2-{label}-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn start(dir: &TempDir, safe_mode: bool) -> App {
    let store = MemorySecretStore::new();
    App::start_with_secret_store(
        AppConfig {
            safe_mode,
            data_dir: Some(dir.path().to_path_buf()),
        },
        &store,
    )
    .expect("start app")
}

fn draft() -> DraftRecord {
    DraftRecord {
        id: "draft-secret".to_owned(),
        account_id: "account-private".to_owned(),
        recipient: "secret-recipient@example.invalid".to_owned(),
        subject: "Private Subject Line".to_owned(),
        body: "Private Body Text that must stay out of logs".to_owned(),
    }
}

#[tokio::test]
async fn safe_mode_denies_async_storage_and_does_not_create_a_database() {
    let dir = TempDir::new("safe");
    let app = start(&dir, true);

    let saved = app.save_draft_async(&draft()).await;
    assert!(matches!(
        saved,
        Err(StorageAccessError::Denied {
            operation: "draft_save",
            ..
        })
    ));
    let searched = app
        .search_messages_async("account-private", "private", 10)
        .await;
    assert!(matches!(
        searched,
        Err(StorageAccessError::Denied {
            operation: "search_fts",
            ..
        })
    ));
    let paged = app
        .search_messages_page_async("account-private", "private", 10, 0)
        .await;
    assert!(matches!(
        paged,
        Err(StorageAccessError::Denied {
            operation: "search_page_fts",
            ..
        })
    ));
    let preferences = app.load_preferences_async().await;
    assert!(matches!(
        preferences,
        Err(StorageAccessError::Denied {
            operation: "preferences_load",
            ..
        })
    ));
    let listed = app.list_folders_async("account-private").await;
    assert!(matches!(listed, Err(StorageAccessError::Denied { .. })));

    assert!(!dir.path().join("aethermail.sqlite").exists());
    let events = app.audit().tail(20).expect("audit log");
    let denied = events
        .iter()
        .filter(|event| event.action == AuditAction::StorageDenied)
        .count();
    assert_eq!(denied, 5);
    let raw = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
    assert!(!raw.contains("secret-recipient@example.invalid"));
    assert!(!raw.contains("Private Subject Line"));
    assert!(!raw.contains("Private Body Text"));
    app.close_async().await;
}

#[tokio::test]
async fn async_guard_round_trips_drafts_preferences_demo_and_search() {
    let dir = TempDir::new("roundtrip");
    let app = start(&dir, false);

    app.prepare_account_async("account-private", "Private", "private@example.invalid")
        .await
        .expect("prepare account");
    let account = app
        .resolve_account_async(Some("account-private"))
        .await
        .expect("resolve account");
    assert_eq!(account, "account-private");

    app.save_draft_async(&draft()).await.expect("save draft");
    let drafts = app
        .list_drafts_async("account-private")
        .await
        .expect("list drafts");
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].subject, "Private Subject Line");
    assert_eq!(drafts[0].recipient, "secret-recipient@example.invalid");
    assert!(
        app.delete_draft_async("account-private", "draft-secret")
            .await
            .expect("delete")
    );
    assert!(
        app.list_drafts_async("account-private")
            .await
            .expect("drafts after delete")
            .is_empty()
    );

    let mut preferences = BTreeMap::new();
    preferences.insert("selected_folder".to_owned(), "Archive".to_owned());
    preferences.insert("locale".to_owned(), "en".to_owned());
    app.save_preferences_async(&preferences)
        .await
        .expect("save preferences");
    let loaded = app
        .load_preferences_async()
        .await
        .expect("load preferences");
    assert_eq!(
        loaded.get("selected_folder").map(String::as_str),
        Some("Archive")
    );

    assert_eq!(app.seed_demo_data_async().await.expect("seed demo"), 5);
    assert_eq!(
        app.seed_demo_data_async().await.expect("seed demo again"),
        0
    );
    let hits = app
        .search_messages_async("demo-account", "roadmap", 10)
        .await
        .expect("search");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "demo-msg-001");
    let hits = app
        .search_messages_async("demo-account", "\" - *", 10)
        .await
        .expect("malformed syntax is safe");
    assert!(hits.is_empty());

    let folders = app
        .list_folders_async("demo-account")
        .await
        .expect("folders");
    assert_eq!(folders.len(), 4);
    let inbox = app
        .list_folder_messages_async("demo-account", "INBOX", 2)
        .await
        .expect("bounded list");
    assert_eq!(inbox.len(), 2);
    let detail = app
        .load_message_detail_async("demo-account", "demo-msg-001")
        .await
        .expect("detail")
        .expect("demo message");
    assert_eq!(detail.message.subject, "CEO Update");
    assert_eq!(detail.attachments.len(), 1);

    let page = app
        .search_messages_page_async("demo-account", "roadmap", 10, 0)
        .await
        .expect("paged search");
    assert_eq!(page.hits.len(), 1);
    assert_eq!(page.next_offset, None);

    let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
    for secret in [
        "secret-recipient@example.invalid",
        "Private Subject Line",
        "Private Body Text",
        "roadmap",
        "Quarterly",
        "Archive",
    ] {
        assert!(!audit.contains(secret), "audit leaked a private value");
    }
    assert!(audit.contains("operation=draft_save"));
    assert!(audit.contains("operation=search_fts"));
    app.close_async().await;
}
