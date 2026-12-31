// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Async SQLx repositories for Phase 2 data: folders, flags, drafts,
//! attachment metadata and preferences.
//!
//! Schema changes are applied by the guarded sync `Database` during startup.
//! This layer opens the same file with SQLx, enables foreign keys and WAL, and
//! verifies the schema version before the first query.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use aethermail_security::DatabaseKey;

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{SqlitePool, Transaction};
use tokio::sync::OnceCell;
use zeroize::Zeroizing;

use crate::error::StorageError;
use crate::message::{SearchHit, SearchPage, StoredMessage};
use crate::migrations::latest_version;
use crate::query::build_match_query;

/// Maximum rows returned by a message list or search query.
const MAX_LIMIT: usize = 100;
const MAX_SEARCH_OFFSET: usize = 10_000;

type MessageDetailRow = (
    String,
    String,
    String,
    Option<String>,
    String,
    String,
    String,
    String,
    String,
    i64,
    i64,
    String,
);

/// Default folders created for a local account.
pub const DEFAULT_FOLDERS: [(&str, i64); 4] =
    [("INBOX", 0), ("Sent", 1), ("Drafts", 2), ("Archive", 3)];

/// Local account identifier used for explicit demo data.
pub const DEMO_ACCOUNT_ID: &str = "demo-account";

/// One folder with its unread count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderSummary {
    /// Folder name.
    pub name: String,
    /// Number of unread messages in the folder.
    pub unread_count: u32,
}

/// Attachment metadata. Metadata is untrusted text.
#[derive(Clone, PartialEq, Eq)]
pub struct StoredAttachment {
    /// Declared filename.
    pub filename: String,
    /// Declared media type.
    pub media_type: String,
    /// Declared size in bytes.
    pub size_bytes: u64,
}

impl std::fmt::Debug for StoredAttachment {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredAttachment")
            .field("filename", &"[redacted]")
            .field("media_type", &"[redacted]")
            .field("size_bytes", &self.size_bytes)
            .finish()
    }
}

/// One message and its attachment metadata.
#[derive(Clone, PartialEq, Eq)]
pub struct MessageDetail {
    /// Message record with plain-text body.
    pub message: StoredMessage,
    /// Attachment metadata only; no attachment content is stored or opened.
    pub attachments: Vec<StoredAttachment>,
}

impl std::fmt::Debug for MessageDetail {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MessageDetail")
            .field("message", &self.message)
            .field("attachment_count", &self.attachments.len())
            .finish()
    }
}

/// One local draft record.
#[derive(Clone, PartialEq, Eq)]
pub struct DraftRecord {
    /// Stable draft identifier.
    pub id: String,
    /// Owning local account.
    pub account_id: String,
    /// Raw recipient field text.
    pub recipient: String,
    /// Subject field text.
    pub subject: String,
    /// Plain-text body.
    pub body: String,
}

impl std::fmt::Debug for DraftRecord {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DraftRecord")
            .field("id", &self.id)
            .field("account_id", &"[redacted]")
            .field("recipient", &"[redacted]")
            .field("subject", &"[redacted]")
            .field("body_len", &self.body.len())
            .finish()
    }
}

/// Async SQLx store for Phase 2 features.
pub struct SqliteStore {
    path: PathBuf,
    key: Zeroizing<[u8; 67]>,
    pool: OnceCell<SqlitePool>,
}

impl std::fmt::Debug for SqliteStore {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SqliteStore")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl SqliteStore {
    /// Create a lazy store for an existing encrypted database file.
    ///
    /// The key is kept as the SQLCipher BLOB literal in a zeroizing buffer.
    pub fn new_encrypted(path: impl Into<PathBuf>, key: &DatabaseKey) -> Self {
        Self {
            path: path.into(),
            key: crate::database::key_literal(key),
            pool: OnceCell::new(),
        }
    }

    /// Close the SQLx connection pool and wait for its worker thread to stop.
    ///
    /// Call this before process exit. Dropping a connection only signals its
    /// worker to stop, and that cleanup can race SQLCipher process-exit cleanup.
    pub async fn close(&self) {
        // `get()` returns `None` while the first pool initialization is still
        // running. Use `get_or_try_init` with a sentinel initializer so `close`
        // waits for that in-progress initialization instead of returning early
        // and leaving its worker alive past shutdown. The sentinel never touches
        // the database and only runs when no initialization is in progress.
        if let Ok(pool) = self
            .pool
            .get_or_try_init(|| async { Err(StorageError::Unreadable) })
            .await
        {
            pool.close().await;
        }
    }

    fn check_sidecars(&self) -> Result<(), StorageError> {
        crate::database::restrict_sidecar_permissions(&self.path)
    }

    async fn pool(&self) -> Result<&SqlitePool, StorageError> {
        self.check_sidecars()?;
        let pool = self
            .pool
            .get_or_try_init(|| async {
                let literal = std::str::from_utf8(self.key.as_slice())
                    .map_err(|_| StorageError::Unreadable)?;
                let key_pragma = format!("\"{literal}\"");
                let options = SqliteConnectOptions::new()
                    .filename(&self.path)
                    .pragma("key", key_pragma)
                    .pragma("cipher_log_level", "NONE")
                    .pragma("temp_store", "MEMORY")
                    .pragma("cipher_page_size", "4096")
                    .pragma("cipher_use_hmac", "ON")
                    .pragma("cipher_plaintext_header_size", "0")
                    .pragma("cipher_hmac_algorithm", "HMAC_SHA512")
                    .pragma("cipher_kdf_algorithm", "PBKDF2_HMAC_SHA512")
                    .pragma("kdf_iter", "256000")
                    .foreign_keys(true)
                    .journal_mode(SqliteJournalMode::Wal)
                    .busy_timeout(Duration::from_secs(5));
                let pool = SqlitePoolOptions::new()
                    .max_connections(1)
                    .connect_with(options)
                    .await?;
                let version: i64 = sqlx::query_scalar("PRAGMA user_version")
                    .fetch_one(&pool)
                    .await?;
                let supported = latest_version();
                if version > supported {
                    pool.close().await;
                    return Err(StorageError::SchemaTooNew {
                        found: version,
                        supported,
                    });
                }
                if version != supported {
                    pool.close().await;
                    return Err(StorageError::SchemaMismatch {
                        found: version,
                        supported,
                    });
                }
                Ok(pool)
            })
            .await?;
        self.check_sidecars()?;
        Ok(pool)
    }

    /// Ensure an account row and the default folders exist. Existing rows are
    /// never overwritten.
    pub async fn ensure_account(
        &self,
        account_id: &str,
        display_name: &str,
        address: &str,
    ) -> Result<(), StorageError> {
        let pool = self.pool().await?;
        let mut transaction = pool.begin().await?;
        sqlx::query(
            "INSERT INTO accounts (id, display_name, address) VALUES (?, ?, ?)
             ON CONFLICT(id) DO NOTHING",
        )
        .bind(account_id)
        .bind(display_name)
        .bind(address)
        .execute(&mut *transaction)
        .await?;
        insert_default_folders(&mut transaction, account_id).await?;
        transaction.commit().await?;
        self.check_sidecars()
    }

    /// Resolve the account to show in the terminal interface. Preference wins
    /// when that account exists; otherwise the first existing account or a
    /// fresh local account is used.
    pub async fn resolve_account(&self, preferred: Option<&str>) -> Result<String, StorageError> {
        let pool = self.pool().await?;
        let mut account_id = None;
        if let Some(preferred) = preferred.filter(|value| !value.is_empty()) {
            let exists: Option<i64> = sqlx::query_scalar(
                "SELECT 1 FROM accounts WHERE id = ?
                 UNION ALL SELECT 1 FROM messages WHERE account_id = ?
                 LIMIT 1",
            )
            .bind(preferred)
            .bind(preferred)
            .fetch_optional(pool)
            .await?;
            if exists.is_some() {
                account_id = Some(preferred.to_owned());
            }
        }
        if account_id.is_none() {
            account_id = sqlx::query_scalar::<_, String>(
                "SELECT account_id FROM messages ORDER BY account_id LIMIT 1",
            )
            .fetch_optional(pool)
            .await?;
        }
        if account_id.is_none() {
            account_id =
                sqlx::query_scalar::<_, String>("SELECT id FROM accounts ORDER BY id LIMIT 1")
                    .fetch_optional(pool)
                    .await?;
        }
        let account_id = account_id.unwrap_or_else(|| "local".to_owned());
        self.ensure_account(&account_id, "Local Mailbox", "local@aethermail.invalid")
            .await?;
        Ok(account_id)
    }

    /// List folders for one account with unread counts.
    pub async fn list_folders(&self, account_id: &str) -> Result<Vec<FolderSummary>, StorageError> {
        let pool = self.pool().await?;
        let rows: Vec<(String, i64)> = sqlx::query_as(
            "SELECT f.name,
                    (SELECT COUNT(*) FROM messages m
                     WHERE m.account_id = f.account_id
                       AND m.folder = f.name
                       AND m.is_read = 0)
             FROM folders f
             WHERE f.account_id = ?
             ORDER BY f.sort_order, f.name",
        )
        .bind(account_id)
        .fetch_all(pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(name, count)| FolderSummary {
                name,
                unread_count: u32::try_from(count.max(0)).unwrap_or(u32::MAX),
            })
            .collect())
    }

    /// List bounded message summaries for one folder. Message bodies are not
    /// loaded here.
    pub async fn list_messages(
        &self,
        account_id: &str,
        folder: &str,
        limit: usize,
    ) -> Result<Vec<crate::message::MessageSummary>, StorageError> {
        let limit = limit.min(MAX_LIMIT);
        if limit == 0 {
            return Ok(Vec::new());
        }
        let pool = self.pool().await?;
        let rows: Vec<(String, String, String, String, String, i64, i64)> = sqlx::query_as(
            "SELECT id, subject, sender, recipients, received_at, is_read, is_starred
             FROM messages
             WHERE account_id = ? AND folder = ?
             ORDER BY received_at DESC, id DESC
             LIMIT ?",
        )
        .bind(account_id)
        .bind(folder)
        .bind(limit as i64)
        .fetch_all(pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(
                |(id, subject, sender, recipients, received_at, is_read, is_starred)| {
                    crate::message::MessageSummary {
                        id,
                        subject,
                        sender,
                        recipients,
                        received_at,
                        is_read: is_read != 0,
                        is_starred: is_starred != 0,
                    }
                },
            )
            .collect())
    }

    /// Read one full message and its attachment metadata.
    pub async fn get_message_detail(
        &self,
        account_id: &str,
        id: &str,
    ) -> Result<Option<MessageDetail>, StorageError> {
        let pool = self.pool().await?;
        let row: Option<MessageDetailRow> = sqlx::query_as(
            "SELECT id, account_id, folder, remote_uid, subject, sender, recipients, body,
                    received_at, is_read, is_starred, created_at
             FROM messages
             WHERE account_id = ? AND id = ?",
        )
        .bind(account_id)
        .bind(id)
        .fetch_optional(pool)
        .await?;
        let Some((
            id,
            account_id,
            folder,
            remote_uid,
            subject,
            sender,
            recipients,
            body,
            received_at,
            is_read,
            is_starred,
            created_at,
        )) = row
        else {
            return Ok(None);
        };
        let attachments: Vec<(String, String, i64)> = sqlx::query_as(
            "SELECT filename, media_type, size_bytes
             FROM attachments_metadata
             WHERE message_id = ?
             ORDER BY id",
        )
        .bind(&id)
        .fetch_all(pool)
        .await?;
        Ok(Some(MessageDetail {
            message: StoredMessage {
                id,
                account_id,
                folder,
                remote_uid,
                subject,
                sender,
                recipients,
                body,
                received_at,
                is_read: is_read != 0,
                is_starred: is_starred != 0,
                created_at,
            },
            attachments: attachments
                .into_iter()
                .map(|(filename, media_type, size_bytes)| StoredAttachment {
                    filename,
                    media_type,
                    size_bytes: u64::try_from(size_bytes).unwrap_or(0),
                })
                .collect(),
        }))
    }

    /// Set the read flag for one message in one account.
    pub async fn set_message_read(
        &self,
        account_id: &str,
        id: &str,
        is_read: bool,
    ) -> Result<bool, StorageError> {
        let pool = self.pool().await?;
        let changed =
            sqlx::query("UPDATE messages SET is_read = ? WHERE account_id = ? AND id = ?")
                .bind(i64::from(is_read))
                .bind(account_id)
                .bind(id)
                .execute(pool)
                .await?
                .rows_affected();
        Ok(changed > 0)
    }

    /// Set the star flag for one message in one account.
    pub async fn set_message_starred(
        &self,
        account_id: &str,
        id: &str,
        is_starred: bool,
    ) -> Result<bool, StorageError> {
        let pool = self.pool().await?;
        let changed =
            sqlx::query("UPDATE messages SET is_starred = ? WHERE account_id = ? AND id = ?")
                .bind(i64::from(is_starred))
                .bind(account_id)
                .bind(id)
                .execute(pool)
                .await?
                .rows_affected();
        Ok(changed > 0)
    }

    /// Move one message to another local folder in one account.
    pub async fn move_message(
        &self,
        account_id: &str,
        id: &str,
        folder: &str,
    ) -> Result<bool, StorageError> {
        let pool = self.pool().await?;
        let changed = sqlx::query("UPDATE messages SET folder = ? WHERE account_id = ? AND id = ?")
            .bind(folder)
            .bind(account_id)
            .bind(id)
            .execute(pool)
            .await?
            .rows_affected();
        Ok(changed > 0)
    }

    /// Delete one message in one account. Attachment metadata is removed by
    /// foreign-key cascade and the FTS5 index by trigger.
    pub async fn delete_message(&self, account_id: &str, id: &str) -> Result<bool, StorageError> {
        let pool = self.pool().await?;
        let mut transaction = pool.begin().await?;
        let changed = sqlx::query("DELETE FROM messages WHERE account_id = ? AND id = ?")
            .bind(account_id)
            .bind(id)
            .execute(&mut *transaction)
            .await?
            .rows_affected();
        transaction.commit().await?;
        self.check_sidecars()?;
        Ok(changed > 0)
    }

    /// Search one account's subject, sender and body using FTS5. Results are
    /// bounded and malformed FTS5 operators are treated as literal text.
    pub async fn search_messages(
        &self,
        account_id: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<SearchHit>, StorageError> {
        self.search_messages_page(account_id, query, limit, 0)
            .await
            .map(|page| page.hits)
    }

    /// Search one account and return one bounded page.
    ///
    /// `limit` is capped at 100 and `offset` at 10,000. `next_offset` is set
    /// only when another page can exist. An empty or oversized query returns
    /// an empty page.
    pub async fn search_messages_page(
        &self,
        account_id: &str,
        query: &str,
        limit: usize,
        offset: usize,
    ) -> Result<SearchPage, StorageError> {
        let limit = limit.min(MAX_LIMIT);
        if limit == 0 || offset >= MAX_SEARCH_OFFSET {
            return Ok(SearchPage {
                hits: Vec::new(),
                next_offset: None,
            });
        }
        let Some(match_query) = build_match_query(query) else {
            return Ok(SearchPage {
                hits: Vec::new(),
                next_offset: None,
            });
        };
        let fetch_limit = (limit + 1) as i64;
        let pool = self.pool().await?;
        let rows: Vec<(String, String, String, String, String, String, f64)> = sqlx::query_as(
            "SELECT m.id, m.folder, m.subject, m.sender, m.received_at,
                    snippet(messages_fts, -1, '[', ']', '...', 16) AS snippet,
                    bm25(messages_fts) AS score
             FROM messages_fts
             JOIN messages AS m ON m.rowid = messages_fts.rowid
             WHERE messages_fts MATCH ?
               AND m.account_id = ?
             ORDER BY score, m.received_at DESC, m.id
             LIMIT ? OFFSET ?",
        )
        .bind(match_query)
        .bind(account_id)
        .bind(fetch_limit)
        .bind(offset as i64)
        .fetch_all(pool)
        .await?;
        let mut hits: Vec<SearchHit> = rows
            .into_iter()
            .map(
                |(id, folder, subject, sender, received_at, snippet, score)| SearchHit {
                    id,
                    folder,
                    subject,
                    sender,
                    received_at,
                    snippet,
                    score,
                },
            )
            .collect();
        let has_more = hits.len() > limit;
        hits.truncate(limit);
        let next_offset = offset
            .checked_add(limit)
            .filter(|next| has_more && *next < MAX_SEARCH_OFFSET);
        Ok(SearchPage { hits, next_offset })
    }

    /// Save or update one local draft in a transaction.
    pub async fn save_draft(&self, draft: &DraftRecord) -> Result<(), StorageError> {
        let pool = self.pool().await?;
        let mut transaction = pool.begin().await?;
        sqlx::query(
            "INSERT INTO drafts (id, account_id, recipient, subject, body)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
                account_id = excluded.account_id,
                recipient = excluded.recipient,
                subject = excluded.subject,
                body = excluded.body,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        )
        .bind(&draft.id)
        .bind(&draft.account_id)
        .bind(&draft.recipient)
        .bind(&draft.subject)
        .bind(&draft.body)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        self.check_sidecars()
    }

    /// List drafts for one account, newest updated first.
    pub async fn list_drafts(&self, account_id: &str) -> Result<Vec<DraftRecord>, StorageError> {
        let pool = self.pool().await?;
        let rows: Vec<(String, String, String, String, String)> = sqlx::query_as(
            "SELECT id, account_id, recipient, subject, body
             FROM drafts
             WHERE account_id = ?
             ORDER BY updated_at DESC, id DESC
             LIMIT ?",
        )
        .bind(account_id)
        .bind(MAX_LIMIT as i64)
        .fetch_all(pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, account_id, recipient, subject, body)| DraftRecord {
                id,
                account_id,
                recipient,
                subject,
                body,
            })
            .collect())
    }

    /// Delete one draft.
    pub async fn delete_draft(&self, account_id: &str, id: &str) -> Result<bool, StorageError> {
        let pool = self.pool().await?;
        let changed = sqlx::query("DELETE FROM drafts WHERE account_id = ? AND id = ?")
            .bind(account_id)
            .bind(id)
            .execute(pool)
            .await?
            .rows_affected();
        Ok(changed > 0)
    }

    /// Load all key-value preferences.
    pub async fn get_preferences(&self) -> Result<BTreeMap<String, String>, StorageError> {
        let pool = self.pool().await?;
        let rows: Vec<(String, String)> =
            sqlx::query_as("SELECT key, value FROM preferences ORDER BY key")
                .fetch_all(pool)
                .await?;
        Ok(rows.into_iter().collect())
    }

    /// Save preferences in one transaction.
    pub async fn save_preferences(
        &self,
        preferences: &BTreeMap<String, String>,
    ) -> Result<(), StorageError> {
        let pool = self.pool().await?;
        let mut transaction = pool.begin().await?;
        for (key, value) in preferences {
            sqlx::query(
                "INSERT INTO preferences (key, value) VALUES (?, ?)
                 ON CONFLICT(key) DO UPDATE SET
                    value = excluded.value,
                    updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
            )
            .bind(key)
            .bind(value)
            .execute(&mut *transaction)
            .await?;
        }
        transaction.commit().await?;
        self.check_sidecars()
    }

    /// Seed deterministic fictional demo messages in the demo account.
    ///
    /// Existing rows are never overwritten. Each message is inserted only when
    /// its demo identifier does not exist. Returns the number of messages added.
    pub async fn seed_demo(&self) -> Result<usize, StorageError> {
        let pool = self.pool().await?;
        let mut transaction = pool.begin().await?;
        sqlx::query(
            "INSERT INTO accounts (id, display_name, address) VALUES (?, ?, ?)
             ON CONFLICT(id) DO NOTHING",
        )
        .bind(DEMO_ACCOUNT_ID)
        .bind("AetherMail Demo")
        .bind("owner@aethermail.invalid")
        .execute(&mut *transaction)
        .await?;
        insert_default_folders(&mut transaction, DEMO_ACCOUNT_ID).await?;

        let mut inserted = 0usize;
        let demo_messages = [
            (
                "demo-msg-001",
                "CEO Update",
                "ceo@aethermail.invalid",
                "team@aethermail.invalid",
                "Quarterly update: the local-first mail client is on track. Review the roadmap and send comments before Friday.",
                "2026-12-15T09:00:00Z",
                false,
                false,
                vec![("brief.pdf", "application/pdf", 184_320_i64)],
            ),
            (
                "demo-msg-002",
                "Security Alert",
                "security@aethermail.invalid",
                "owner@aethermail.invalid",
                "A new sign-in was recorded for the fictional demo account. No action is needed for this local demo data.",
                "2026-12-14T16:30:00Z",
                false,
                false,
                vec![],
            ),
            (
                "demo-msg-003",
                "Meeting Notes",
                "planner@aethermail.invalid",
                "team@aethermail.invalid",
                "Notes from the planning meeting: keyboard navigation, offline search and local draft saving are the top priorities.",
                "2026-12-13T11:15:00Z",
                true,
                false,
                vec![],
            ),
            (
                "demo-msg-004",
                "Invoice Reminder",
                "billing@aethermail.invalid",
                "owner@aethermail.invalid",
                "Fictional invoice reminder for demo purposes only. No payment is due and no real account exists.",
                "2026-12-12T08:45:00Z",
                true,
                true,
                vec![
                    ("invoice.pdf", "application/pdf", 92_160_i64),
                    ("receipt.txt", "text/plain", 512_i64),
                ],
            ),
            (
                "demo-msg-005",
                "Release Checklist",
                "releases@aethermail.invalid",
                "team@aethermail.invalid",
                "Checklist: formatting, clippy, workspace tests, snapshot review and documentation links before a local release.",
                "2026-12-11T13:20:00Z",
                false,
                false,
                vec![("checklist.txt", "text/plain", 2_048_i64)],
            ),
        ];

        for (
            id,
            subject,
            sender,
            recipients,
            body,
            received_at,
            is_read,
            is_starred,
            attachments,
        ) in demo_messages
        {
            let exists: Option<i64> =
                sqlx::query_scalar("SELECT 1 FROM messages WHERE id = ? LIMIT 1")
                    .bind(id)
                    .fetch_optional(&mut *transaction)
                    .await?;
            if exists.is_some() {
                continue;
            }
            sqlx::query(
                "INSERT INTO messages (
                    id, account_id, folder, remote_uid, subject, sender, recipients, body,
                    received_at, is_read, is_starred
                 ) VALUES (?, ?, 'INBOX', NULL, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(id)
            .bind(DEMO_ACCOUNT_ID)
            .bind(subject)
            .bind(sender)
            .bind(recipients)
            .bind(body)
            .bind(received_at)
            .bind(i64::from(is_read))
            .bind(i64::from(is_starred))
            .execute(&mut *transaction)
            .await?;
            for (filename, media_type, size_bytes) in attachments {
                sqlx::query(
                    "INSERT INTO attachments_metadata (message_id, filename, media_type, size_bytes)
                     VALUES (?, ?, ?, ?)",
                )
                .bind(id)
                .bind(filename)
                .bind(media_type)
                .bind(size_bytes)
                .execute(&mut *transaction)
                .await?;
            }
            inserted += 1;
        }

        transaction.commit().await?;
        self.check_sidecars()?;
        Ok(inserted)
    }
}

async fn insert_default_folders(
    transaction: &mut Transaction<'_, sqlx::Sqlite>,
    account_id: &str,
) -> Result<(), StorageError> {
    for (name, sort_order) in DEFAULT_FOLDERS {
        sqlx::query(
            "INSERT INTO folders (account_id, name, sort_order) VALUES (?, ?, ?)
             ON CONFLICT(account_id, name) DO NOTHING",
        )
        .bind(account_id)
        .bind(name)
        .bind(sort_order)
        .execute(&mut **transaction)
        .await?;
    }
    Ok(())
}
