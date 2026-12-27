// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Local SQLite storage for AetherMail AI.
//!
//! This crate provides versioned migrations, a message repository,
//! account-scoped records, FTS5 search and paginated mailbox listing. Database
//! files use SQLCipher page encryption with a caller-supplied key. This crate
//! does not contain mail transport, OAuth, AI, policy decisions, audit logging
//! or OS credential store access.
//!
//! The core storage guard checks policy and writes audit events before it uses
//! this crate. The CLI `storage` commands use the core guard and do not call
//! this crate directly.

#![forbid(unsafe_code)]

mod database;
mod error;
mod lock;
mod message;
mod migration;
mod migrations;
mod phase2;
mod query;

pub use database::{
    Database, get_encrypted_preference_unlocked, set_encrypted_preference_unlocked,
};
pub use error::StorageError;
pub use lock::{STORAGE_LOCK_FILE_NAME, StorageLock, acquire_exclusive, acquire_shared};
pub use message::{
    MailboxCursor, MailboxPage, MessageRepository, MessageSummary, NewMessage, SearchHit,
    StoredMessage,
};
pub use migration::{
    KeyRotationState, MigrationCounts, MigrationFolderCount, MigrationOutcome, MigrationPreview,
    MigrationState, begin_key_rotation, finish_key_rotation, inspect_key_rotation,
    inspect_migration_state, migrate_plaintext_database, preview_plaintext_migration,
    rollback_key_rotation, rotate_encrypted_database, verify_encrypted_database,
    verify_rotated_old_database,
};
pub use phase2::{
    DEFAULT_FOLDERS, DEMO_ACCOUNT_ID, DraftRecord, FolderSummary, MessageDetail, SqliteStore,
    StoredAttachment,
};
