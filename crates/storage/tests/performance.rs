// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Basic storage latency measurement on a temporary local database.
//!
//! Run with `cargo test -p aethermail-storage --test performance -- --nocapture`
//! to see the measured values. The numbers are environment-specific smoke
//! measurements, not performance guarantees.

use std::fs;
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use aethermail_security::DatabaseKey;
use aethermail_storage::{Database, NewMessage, SqliteStore};

fn test_key() -> DatabaseKey {
    DatabaseKey::from_fixed_bytes_for_tests([0x5a; 32])
}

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
            "aethermail-perf-{label}-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&directory).expect("create temp directory");
        Self { directory }
    }

    fn path(&self) -> PathBuf {
        self.directory.join("aethermail.sqlite")
    }
}

impl Drop for TempDatabase {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

#[tokio::test]
async fn basic_storage_latency_measurement() {
    const MESSAGES: usize = 200;
    const SEARCHES: usize = 100;
    const LISTS: usize = 100;

    let temp = TempDatabase::new("latency");
    let database = Database::open_encrypted(temp.path(), &test_key()).expect("open database");
    let store = SqliteStore::new_encrypted(temp.path(), &test_key());
    database
        .messages()
        .insert(&NewMessage {
            id: "seed-account".to_owned(),
            account_id: "account-1".to_owned(),
            folder: "INBOX".to_owned(),
            remote_uid: None,
            subject: "Seed".to_owned(),
            sender: "seed@example.invalid".to_owned(),
            recipients: "local@example.invalid".to_owned(),
            body: "Seed row".to_owned(),
            received_at: "2026-12-01T00:00:00Z".to_owned(),
            is_read: true,
        })
        .expect("insert seed");
    let insert_start = Instant::now();
    for index in 0..MESSAGES {
        let day = (index % 28) + 1;
        let minute = index % 60;
        database
            .messages()
            .insert(&NewMessage {
                id: format!("perf-{index:04}"),
                account_id: "account-1".to_owned(),
                folder: "INBOX".to_owned(),
                remote_uid: None,
                subject: format!("Performance message {index}"),
                sender: format!("sender{index}@example.invalid"),
                recipients: "local@example.invalid".to_owned(),
                body: format!(
                    "Checklist item {index}: keyboard navigation, local search and drafts."
                ),
                received_at: format!("2026-12-{day:02}T10:{minute:02}:00Z"),
                is_read: index % 2 == 0,
            })
            .expect("insert message");
    }
    let insert_elapsed = insert_start.elapsed();

    // First search opens the SQLx pool and prepares the FTS5 index.
    let first_start = Instant::now();
    let first = store
        .search_messages("account-1", "checklist", 50)
        .await
        .expect("first search");
    let first_elapsed = first_start.elapsed();
    assert_eq!(first.len(), 50);

    let search_start = Instant::now();
    for _ in 0..SEARCHES {
        let hits = store
            .search_messages("account-1", "keyboard drafts", 50)
            .await
            .expect("search");
        assert_eq!(hits.len(), 50);
    }
    let search_elapsed = search_start.elapsed();

    let list_start = Instant::now();
    for _ in 0..LISTS {
        let rows = store
            .list_messages("account-1", "INBOX", 100)
            .await
            .expect("list");
        assert_eq!(rows.len(), 100);
    }
    let list_elapsed = list_start.elapsed();

    println!(
        "measurement messages={} insert_total_ms={:.2} insert_avg_us={:.1}",
        MESSAGES,
        insert_elapsed.as_secs_f64() * 1000.0,
        insert_elapsed.as_secs_f64() * 1_000_000.0 / MESSAGES as f64
    );
    println!(
        "measurement first_search_ms={:.2} hits={}",
        first_elapsed.as_secs_f64() * 1000.0,
        first.len()
    );
    println!(
        "measurement search_count={} search_total_ms={:.2} search_avg_ms={:.3}",
        SEARCHES,
        search_elapsed.as_secs_f64() * 1000.0,
        search_elapsed.as_secs_f64() * 1000.0 / SEARCHES as f64
    );
    println!(
        "measurement list_count={} list_total_ms={:.2} list_avg_ms={:.3}",
        LISTS,
        list_elapsed.as_secs_f64() * 1000.0,
        list_elapsed.as_secs_f64() * 1000.0 / LISTS as f64
    );
    store.close().await;
}

fn process_rss_kb() -> Option<u64> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    status.lines().find_map(|line| {
        let rest = line.strip_prefix("VmRSS:")?;
        rest.split_whitespace().next()?.parse().ok()
    })
}

async fn measure_scale(messages: usize) {
    const SEARCHES: usize = 10;
    let temp = TempDatabase::new(&format!("scale-{messages}"));
    let insert_start = Instant::now();
    {
        let database = Database::open_encrypted(temp.path(), &test_key()).expect("open database");
        for index in 0..messages {
            let day = (index % 28) + 1;
            let minute = index % 60;
            database
                .messages()
                .insert(&NewMessage {
                    id: format!("scale-{messages}-{index:05}"),
                    account_id: "account-1".to_owned(),
                    folder: "INBOX".to_owned(),
                    remote_uid: None,
                    subject: format!("Scale message {index}"),
                    sender: format!("sender{index}@example.invalid"),
                    recipients: "local@example.invalid".to_owned(),
                    body: format!(
                        "Checklist item {index}: keyboard navigation, local search and drafts."
                    ),
                    received_at: format!("2026-12-{day:02}T10:{minute:02}:00Z"),
                    is_read: index % 2 == 0,
                })
                .expect("insert scale message");
        }
    }
    let insert_elapsed = insert_start.elapsed();

    let reopen_start = Instant::now();
    let _reopened = Database::open_encrypted(temp.path(), &test_key()).expect("reopen database");
    let reopen_elapsed = reopen_start.elapsed();
    let store = SqliteStore::new_encrypted(temp.path(), &test_key());

    let load_start = Instant::now();
    let rows = store
        .list_messages("account-1", "INBOX", 100)
        .await
        .expect("load inbox");
    let load_elapsed = load_start.elapsed();
    assert_eq!(rows.len(), messages.min(100));

    let first_start = Instant::now();
    let first = store
        .search_messages("account-1", "checklist keyboard", 50)
        .await
        .expect("first search");
    let first_elapsed = first_start.elapsed();
    assert_eq!(first.len(), messages.min(50));

    let search_start = Instant::now();
    for _ in 0..SEARCHES {
        let hits = store
            .search_messages("account-1", "checklist keyboard", 50)
            .await
            .expect("search");
        assert_eq!(hits.len(), messages.min(50));
    }
    let search_elapsed = search_start.elapsed();

    let page_start = Instant::now();
    let page = store
        .search_messages_page("account-1", "checklist keyboard", 50, 0)
        .await
        .expect("paged search");
    let page_elapsed = page_start.elapsed();
    assert_eq!(page.hits.len(), messages.min(50));
    if messages > 50 {
        assert_eq!(page.next_offset, Some(50));
    } else {
        assert_eq!(page.next_offset, None);
    }

    let rss = process_rss_kb();
    println!(
        "measurement scale_messages={messages} insert_ms={:.2} reopen_open_ms={:.2} inbox_load_ms={:.3} first_search_ms={:.3} search_avg_ms={:.3} search_page_ms={:.3} process_rss_kb={}",
        insert_elapsed.as_secs_f64() * 1000.0,
        reopen_elapsed.as_secs_f64() * 1000.0,
        load_elapsed.as_secs_f64() * 1000.0,
        first_elapsed.as_secs_f64() * 1000.0,
        search_elapsed.as_secs_f64() * 1000.0 / SEARCHES as f64,
        page_elapsed.as_secs_f64() * 1000.0,
        rss.map_or_else(|| "unavailable".to_owned(), |value| value.to_string())
    );
    store.close().await;
}

#[tokio::test]
#[ignore = "performance measurement for 100, 1000 and 10000 messages"]
async fn mailbox_scale_measurement() {
    for messages in [100usize, 1_000, 10_000] {
        measure_scale(messages).await;
    }
}
