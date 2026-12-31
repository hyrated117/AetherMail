// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Message records and the local repository.

use rusqlite::{OptionalExtension, params};

use crate::database::Database;
use crate::error::StorageError;
use crate::query::build_match_query;

const MAX_LIMIT: usize = 100;
const MAX_SEARCH_OFFSET: usize = 10_000;

/// A message to insert into the local store.
#[derive(Clone, PartialEq, Eq)]
pub struct NewMessage {
    /// Local stable identifier.
    pub id: String,
    /// Local account identifier. This is not an OAuth credential.
    pub account_id: String,
    /// Mailbox folder name.
    pub folder: String,
    /// Provider-specific message identifier, when one exists.
    pub remote_uid: Option<String>,
    /// Message subject.
    pub subject: String,
    /// Sender address.
    pub sender: String,
    /// Recipient addresses.
    pub recipients: String,
    /// Plain-text message body.
    pub body: String,
    /// UTC RFC 3339 receive time.
    pub received_at: String,
    /// Whether the message is marked as read.
    pub is_read: bool,
}

impl std::fmt::Debug for NewMessage {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NewMessage")
            .field("id", &self.id)
            .field("account_id", &"[redacted]")
            .field("folder", &self.folder)
            .field("remote_uid", &"[redacted]")
            .field("subject", &"[redacted]")
            .field("sender", &"[redacted]")
            .field("recipients", &"[redacted]")
            .field("body_len", &self.body.len())
            .field("received_at", &self.received_at)
            .field("is_read", &self.is_read)
            .finish()
    }
}

/// A message read from the local store.
#[derive(Clone, PartialEq, Eq)]
pub struct StoredMessage {
    /// Local stable identifier.
    pub id: String,
    /// Local account identifier.
    pub account_id: String,
    /// Mailbox folder name.
    pub folder: String,
    /// Provider-specific message identifier, when one exists.
    pub remote_uid: Option<String>,
    /// Message subject.
    pub subject: String,
    /// Sender address.
    pub sender: String,
    /// Recipient addresses.
    pub recipients: String,
    /// Plain-text message body.
    pub body: String,
    /// UTC RFC 3339 receive time.
    pub received_at: String,
    /// Whether the message is marked as read.
    pub is_read: bool,
    /// Whether the message is marked with a local star.
    pub is_starred: bool,
    /// Local insert time.
    pub created_at: String,
}

impl std::fmt::Debug for StoredMessage {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredMessage")
            .field("id", &self.id)
            .field("account_id", &"[redacted]")
            .field("folder", &self.folder)
            .field("remote_uid", &"[redacted]")
            .field("subject", &"[redacted]")
            .field("sender", &"[redacted]")
            .field("recipients", &"[redacted]")
            .field("body_len", &self.body.len())
            .field("received_at", &self.received_at)
            .field("is_read", &self.is_read)
            .field("is_starred", &self.is_starred)
            .field("created_at", &self.created_at)
            .finish()
    }
}

/// One FTS5 search result for one account.
#[derive(Clone, PartialEq)]
pub struct SearchHit {
    /// Local message identifier.
    pub id: String,
    /// Mailbox folder name.
    pub folder: String,
    /// Message subject.
    pub subject: String,
    /// Sender address.
    pub sender: String,
    /// UTC RFC 3339 receive time.
    pub received_at: String,
    /// Snippet with `[...]` around the matching text.
    pub snippet: String,
    /// BM25 score. Lower values rank first.
    pub score: f64,
}

impl std::fmt::Debug for SearchHit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SearchHit")
            .field("id", &self.id)
            .field("folder", &self.folder)
            .field("subject", &"[redacted]")
            .field("sender", &"[redacted]")
            .field("received_at", &self.received_at)
            .field("snippet", &"[redacted]")
            .field("score", &self.score)
            .finish()
    }
}

/// One bounded page of FTS5 search results.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchPage {
    /// Result rows for this page, ordered by BM25 score.
    pub hits: Vec<SearchHit>,
    /// Offset for the next page, when more rows exist.
    pub next_offset: Option<usize>,
}

/// A message summary for mailbox listing.
#[derive(Clone, PartialEq, Eq)]
pub struct MessageSummary {
    /// Local message identifier.
    pub id: String,
    /// Message subject.
    pub subject: String,
    /// Sender address.
    pub sender: String,
    /// Recipient addresses.
    pub recipients: String,
    /// UTC RFC 3339 receive time.
    pub received_at: String,
    /// Whether the message is marked as read.
    pub is_read: bool,
    /// Whether the message is marked with a local star.
    pub is_starred: bool,
}

impl std::fmt::Debug for MessageSummary {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MessageSummary")
            .field("id", &self.id)
            .field("subject", &"[redacted]")
            .field("sender", &"[redacted]")
            .field("recipients", &"[redacted]")
            .field("received_at", &self.received_at)
            .field("is_read", &self.is_read)
            .field("is_starred", &self.is_starred)
            .finish()
    }
}

/// Cursor for the next page of a mailbox listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailboxCursor {
    /// UTC RFC 3339 receive time of the last message on the previous page.
    pub received_at: String,
    /// Identifier of the last message on the previous page.
    pub id: String,
}

/// One page of messages from a mailbox folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailboxPage {
    /// Messages in the requested folder, newest first.
    pub messages: Vec<MessageSummary>,
    /// Cursor for the next page, when more messages exist.
    pub next_cursor: Option<MailboxCursor>,
}

/// Repository for local message records.
#[derive(Debug)]
pub struct MessageRepository<'a> {
    database: &'a Database,
}

impl<'a> MessageRepository<'a> {
    pub(crate) fn new(database: &'a Database) -> Self {
        Self { database }
    }

    /// Insert one message and update the FTS5 index through the database trigger.
    pub fn insert(&self, message: &NewMessage) -> Result<(), StorageError> {
        self.database.restrict_sidecars()?;
        self.database.connection().execute(
            "INSERT INTO messages (
                id, account_id, folder, remote_uid, subject, sender, recipients, body, received_at, is_read
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                message.id,
                message.account_id,
                message.folder,
                message.remote_uid,
                message.subject,
                message.sender,
                message.recipients,
                message.body,
                message.received_at,
                if message.is_read { 1_i64 } else { 0_i64 },
            ],
        )?;
        self.database.restrict_sidecars()
    }

    /// Read one message in one account by local identifier.
    pub fn get(&self, account_id: &str, id: &str) -> Result<Option<StoredMessage>, StorageError> {
        self.database.restrict_sidecars()?;
        let message = self
            .database
            .connection()
            .query_row(
                "SELECT id, account_id, folder, remote_uid, subject, sender, recipients, body,
                        received_at, is_read, is_starred, created_at
                 FROM messages
                 WHERE account_id = ?1 AND id = ?2",
                params![account_id, id],
                |row| {
                    Ok(StoredMessage {
                        id: row.get(0)?,
                        account_id: row.get(1)?,
                        folder: row.get(2)?,
                        remote_uid: row.get(3)?,
                        subject: row.get(4)?,
                        sender: row.get(5)?,
                        recipients: row.get(6)?,
                        body: row.get(7)?,
                        received_at: row.get(8)?,
                        is_read: row.get::<_, i64>(9)? != 0,
                        is_starred: row.get::<_, i64>(10)? != 0,
                        created_at: row.get(11)?,
                    })
                },
            )
            .optional()
            .map_err(StorageError::from)?;
        self.database.restrict_sidecars()?;
        Ok(message)
    }

    /// Delete one message in one account by local identifier.
    ///
    /// Returns `true` when a row was deleted. The FTS5 index is updated by the
    /// database trigger.
    pub fn delete(&self, account_id: &str, id: &str) -> Result<bool, StorageError> {
        self.database.restrict_sidecars()?;
        let changed = self.database.connection().execute(
            "DELETE FROM messages WHERE account_id = ?1 AND id = ?2",
            params![account_id, id],
        )?;
        self.database.restrict_sidecars()?;
        Ok(changed > 0)
    }

    /// Search one account's subject, sender, recipients and body with FTS5.
    ///
    /// The limit is capped at 100. A blank query or a limit of zero returns an
    /// empty result. Search terms are treated as literal words, not FTS5
    /// operators.
    pub fn search(
        &self,
        account_id: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<SearchHit>, StorageError> {
        self.search_page(account_id, query, limit, 0)
            .map(|page| page.hits)
    }

    /// Search one account and return one bounded page.
    ///
    /// `limit` is capped at 100 and `offset` at 10,000. `next_offset` is set
    /// only when another page can exist. An empty or oversized query returns
    /// an empty page.
    pub fn search_page(
        &self,
        account_id: &str,
        query: &str,
        limit: usize,
        offset: usize,
    ) -> Result<SearchPage, StorageError> {
        self.database.restrict_sidecars()?;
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
        let mut statement = self.database.connection().prepare(
            "SELECT m.id, m.folder, m.subject, m.sender, m.received_at,
                    snippet(messages_fts, -1, '[', ']', '...', 16) AS snippet,
                    bm25(messages_fts) AS score
             FROM messages_fts
             JOIN messages AS m ON m.rowid = messages_fts.rowid
             WHERE messages_fts MATCH ?1
               AND m.account_id = ?2
             ORDER BY score, m.received_at DESC, m.id
             LIMIT ?3 OFFSET ?4",
        )?;

        let rows = statement.query_map(
            params![match_query, account_id, fetch_limit, offset as i64],
            |row| {
                Ok(SearchHit {
                    id: row.get(0)?,
                    folder: row.get(1)?,
                    subject: row.get(2)?,
                    sender: row.get(3)?,
                    received_at: row.get(4)?,
                    snippet: row.get(5)?,
                    score: row.get(6)?,
                })
            },
        )?;

        let mut hits = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)?;
        let has_more = hits.len() > limit;
        hits.truncate(limit);
        let next_offset = offset
            .checked_add(limit)
            .filter(|next| has_more && *next < MAX_SEARCH_OFFSET);
        self.database.restrict_sidecars()?;
        Ok(SearchPage { hits, next_offset })
    }

    /// List one mailbox folder in pages, newest first.
    ///
    /// Messages are ordered by `received_at` and then by `id`, both descending.
    /// The limit is capped at 100. A limit of zero returns an empty page. Pass
    /// the `next_cursor` from a page to read the next page.
    pub fn list(
        &self,
        account_id: &str,
        folder: &str,
        limit: usize,
        cursor: Option<&MailboxCursor>,
    ) -> Result<MailboxPage, StorageError> {
        self.database.restrict_sidecars()?;
        let limit = limit.min(MAX_LIMIT);
        if limit == 0 {
            return Ok(MailboxPage {
                messages: Vec::new(),
                next_cursor: None,
            });
        }

        let fetch_limit = (limit + 1) as i64;
        let cursor_received_at = cursor.map(|cursor| cursor.received_at.as_str());
        let cursor_id = cursor.map(|cursor| cursor.id.as_str());

        let mut statement = self.database.connection().prepare(
            "SELECT id, subject, sender, recipients, received_at, is_read, is_starred
             FROM messages
             WHERE account_id = ?1
               AND folder = ?2
               AND (?3 IS NULL OR (received_at, id) < (?3, ?4))
             ORDER BY received_at DESC, id DESC
             LIMIT ?5",
        )?;
        let rows = statement.query_map(
            params![
                account_id,
                folder,
                cursor_received_at,
                cursor_id,
                fetch_limit
            ],
            message_summary,
        )?;
        let mut messages = rows.collect::<Result<Vec<_>, _>>()?;
        self.database.restrict_sidecars()?;

        let next_cursor = if messages.len() > limit {
            messages.pop();
            messages.last().map(|message| MailboxCursor {
                received_at: message.received_at.clone(),
                id: message.id.clone(),
            })
        } else {
            None
        };

        Ok(MailboxPage {
            messages,
            next_cursor,
        })
    }
}

fn message_summary(row: &rusqlite::Row<'_>) -> rusqlite::Result<MessageSummary> {
    Ok(MessageSummary {
        id: row.get(0)?,
        subject: row.get(1)?,
        sender: row.get(2)?,
        recipients: row.get(3)?,
        received_at: row.get(4)?,
        is_read: row.get::<_, i64>(5)? != 0,
        is_starred: row.get::<_, i64>(6)? != 0,
    })
}
