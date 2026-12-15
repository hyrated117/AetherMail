// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Message records and the local repository.

use rusqlite::{Connection, OptionalExtension, params};

use crate::error::StorageError;
use crate::query::build_match_query;

/// A message to insert into the local store.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// RFC 3339 receive time.
    pub received_at: String,
    /// Whether the message is marked as read.
    pub is_read: bool,
}

/// A message read from the local store.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// RFC 3339 receive time.
    pub received_at: String,
    /// Whether the message is marked as read.
    pub is_read: bool,
    /// Local insert time.
    pub created_at: String,
}

/// One FTS5 search result.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    /// Local message identifier.
    pub id: String,
    /// Message subject.
    pub subject: String,
    /// Sender address.
    pub sender: String,
    /// RFC 3339 receive time.
    pub received_at: String,
    /// Snippet with `[...]` around the matching text.
    pub snippet: String,
    /// BM25 score. Lower values rank first.
    pub score: f64,
}

/// Repository for local message records.
#[derive(Debug)]
pub struct MessageRepository<'a> {
    connection: &'a Connection,
}

impl<'a> MessageRepository<'a> {
    pub(crate) fn new(connection: &'a Connection) -> Self {
        Self { connection }
    }

    /// Insert one message and update the FTS5 index through the database trigger.
    pub fn insert(&self, message: &NewMessage) -> Result<(), StorageError> {
        self.connection.execute(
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
        Ok(())
    }

    /// Read one message by local identifier.
    pub fn get(&self, id: &str) -> Result<Option<StoredMessage>, StorageError> {
        self.connection
            .query_row(
                "SELECT id, account_id, folder, remote_uid, subject, sender, recipients, body,
                        received_at, is_read, created_at
                 FROM messages
                 WHERE id = ?1",
                [id],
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
                        created_at: row.get(10)?,
                    })
                },
            )
            .optional()
            .map_err(StorageError::from)
    }

    /// Delete one message by local identifier.
    ///
    /// Returns `true` when a row was deleted. The FTS5 index is updated by the
    /// database trigger.
    pub fn delete(&self, id: &str) -> Result<bool, StorageError> {
        let changed = self
            .connection
            .execute("DELETE FROM messages WHERE id = ?1", [id])?;
        Ok(changed > 0)
    }

    /// Search subject, sender, recipients and body with FTS5.
    ///
    /// The limit is capped at 100. A blank query or a limit of zero returns an
    /// empty result. Search terms are treated as literal words, not FTS5
    /// operators.
    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>, StorageError> {
        let limit = limit.min(100);
        if limit == 0 {
            return Ok(Vec::new());
        }

        let Some(match_query) = build_match_query(query) else {
            return Ok(Vec::new());
        };

        let mut statement = self.connection.prepare(
            "SELECT m.id, m.subject, m.sender, m.received_at,
                    snippet(messages_fts, -1, '[', ']', '...', 16) AS snippet,
                    bm25(messages_fts) AS score
             FROM messages_fts
             JOIN messages AS m ON m.rowid = messages_fts.rowid
             WHERE messages_fts MATCH ?1
             ORDER BY score, m.received_at DESC
             LIMIT ?2",
        )?;

        let rows = statement.query_map(params![match_query, limit as i64], |row| {
            Ok(SearchHit {
                id: row.get(0)?,
                subject: row.get(1)?,
                sender: row.get(2)?,
                received_at: row.get(3)?,
                snippet: row.get(4)?,
                score: row.get(5)?,
            })
        })?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StorageError::from)
    }
}
