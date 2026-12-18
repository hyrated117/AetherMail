// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Local SQLite storage for AetherMail AI.
//!
//! This crate provides versioned migrations, a message repository,
//! account-scoped records, FTS5 search and paginated mailbox listing. It does
//! not contain mail transport, OAuth, AI, policy decisions or audit logging.
//! The database is not encrypted yet.
//!
//! The core storage guard checks policy and writes audit events before it uses
//! this crate. The CLI `storage` commands use the core guard and do not call
//! this crate directly.

#![forbid(unsafe_code)]

mod database;
mod error;
mod message;
mod migrations;
mod phase2;
mod query;

pub use database::Database;
pub use error::StorageError;
pub use message::{
    MailboxCursor, MailboxPage, MessageRepository, MessageSummary, NewMessage, SearchHit,
    StoredMessage,
};
pub use phase2::{
    DEFAULT_FOLDERS, DEMO_ACCOUNT_ID, DraftRecord, FolderSummary, MessageDetail, SqliteStore,
    StoredAttachment,
};
