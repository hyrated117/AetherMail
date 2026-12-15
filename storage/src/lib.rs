// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Local SQLite storage for AetherMail AI.
//!
//! This crate provides versioned migrations, a message repository,
//! account-scoped FTS5 search and paginated mailbox listing. It does not
//! contain mail transport, OAuth, AI, policy decisions or audit logging. The
//! database is not encrypted yet.
//!
//! Callers must check the policy and write the required audit event before
//! they use this crate. The CLI does not open the storage layer in this stage.

#![forbid(unsafe_code)]

mod database;
mod error;
mod message;
mod migrations;
mod query;

pub use database::Database;
pub use error::StorageError;
pub use message::{
    MailboxCursor, MailboxPage, MessageRepository, MessageSummary, NewMessage, SearchHit,
    StoredMessage,
};
