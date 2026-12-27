// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Core-owned policy and audit guard for local storage access.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use aethermail_security::{AuditAction, AuditEntry, AuditError, AuditReason, Capability, Decision};
use aethermail_storage::{
    Database, DraftRecord, FolderSummary, MailboxCursor, MailboxPage, MessageDetail,
    MessageSummary, NewMessage, SearchHit, SqliteStore, StorageError, StoredMessage,
};

use crate::App;

/// File name of the SQLite database inside the application data directory.
pub(crate) const DATABASE_FILE_NAME: &str = "aethermail.sqlite";

/// Errors from guarded storage access.
#[derive(Debug)]
pub enum StorageAccessError {
    /// Policy denied the storage operation.
    Denied {
        /// Operation name used in audit output.
        operation: &'static str,
        /// Capability that was denied.
        capability: Capability,
    },
    /// The audit log could not be written.
    Audit(AuditError),
    /// Policy allows storage, but the database is not open.
    Unavailable,
    /// The storage operation failed.
    Storage(StorageError),
}

impl fmt::Display for StorageAccessError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Denied {
                operation,
                capability,
            } => write!(
                formatter,
                "storage access denied by policy: operation={operation}; capability={capability}"
            ),
            Self::Audit(error) => write!(formatter, "{error}"),
            Self::Unavailable => formatter.write_str("storage is not available"),
            Self::Storage(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for StorageAccessError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Denied { .. } | Self::Unavailable => None,
            Self::Audit(error) => Some(error),
            Self::Storage(error) => Some(error),
        }
    }
}

impl App {
    /// Close the asynchronous SQLx pool and wait for its worker thread to stop.
    ///
    /// Call this before process exit. Dropping a connection only signals its
    /// worker to stop, and that cleanup can race SQLCipher process-exit cleanup.
    pub async fn close_async(&self) {
        if let Some(store) = &self.phase2 {
            store.close().await;
        }
        let _ = self.audit.checkpoint();
    }

    /// Read one message in one account.
    pub fn get_message(
        &self,
        account_id: &str,
        id: &str,
    ) -> Result<Option<StoredMessage>, StorageAccessError> {
        let database = self.authorize_storage(AuditAction::StorageRead, "get")?;
        database
            .messages()
            .get(account_id, id)
            .map_err(StorageAccessError::Storage)
    }

    /// List one mailbox folder in pages.
    pub fn list_messages(
        &self,
        account_id: &str,
        folder: &str,
        limit: usize,
        cursor: Option<&MailboxCursor>,
    ) -> Result<MailboxPage, StorageAccessError> {
        let database = self.authorize_storage(AuditAction::StorageRead, "list")?;
        database
            .messages()
            .list(account_id, folder, limit, cursor)
            .map_err(StorageAccessError::Storage)
    }

    /// Search one account's messages.
    pub fn search_messages(
        &self,
        account_id: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<SearchHit>, StorageAccessError> {
        let database = self.authorize_storage(AuditAction::StorageRead, "search")?;
        database
            .messages()
            .search(account_id, query, limit)
            .map_err(StorageAccessError::Storage)
    }

    /// Insert one message.
    pub fn insert_message(&self, message: &NewMessage) -> Result<(), StorageAccessError> {
        let database = self.authorize_storage(AuditAction::StorageWrite, "insert")?;
        database
            .messages()
            .insert(message)
            .map_err(StorageAccessError::Storage)
    }

    /// Delete one message in one account.
    pub fn delete_message(&self, account_id: &str, id: &str) -> Result<bool, StorageAccessError> {
        let database = self.authorize_storage(AuditAction::StorageWrite, "delete")?;
        database
            .messages()
            .delete(account_id, id)
            .map_err(StorageAccessError::Storage)
    }

    /// Save or update one local draft through SQLx. Draft content is not
    /// written to the audit log.
    pub async fn save_draft_async(&self, draft: &DraftRecord) -> Result<(), StorageAccessError> {
        let store = self.authorize_phase2(AuditAction::StorageWrite, "draft_save")?;
        store
            .save_draft(draft)
            .await
            .map_err(StorageAccessError::Storage)
    }

    /// List local drafts through SQLx.
    pub async fn list_drafts_async(
        &self,
        account_id: &str,
    ) -> Result<Vec<DraftRecord>, StorageAccessError> {
        let store = self.authorize_phase2(AuditAction::StorageRead, "draft_list")?;
        store
            .list_drafts(account_id)
            .await
            .map_err(StorageAccessError::Storage)
    }

    /// Delete one local draft through SQLx.
    pub async fn delete_draft_async(
        &self,
        account_id: &str,
        id: &str,
    ) -> Result<bool, StorageAccessError> {
        let store = self.authorize_phase2(AuditAction::StorageWrite, "draft_delete")?;
        store
            .delete_draft(account_id, id)
            .await
            .map_err(StorageAccessError::Storage)
    }

    /// Prepare a local account and its default folders.
    pub async fn prepare_account_async(
        &self,
        account_id: &str,
        display_name: &str,
        address: &str,
    ) -> Result<(), StorageAccessError> {
        let store = self.authorize_phase2(AuditAction::StorageWrite, "account_prepare")?;
        store
            .ensure_account(account_id, display_name, address)
            .await
            .map_err(StorageAccessError::Storage)
    }

    /// Resolve the active local account without logging private values.
    pub async fn resolve_account_async(
        &self,
        preferred: Option<&str>,
    ) -> Result<String, StorageAccessError> {
        let store = self.authorize_phase2(AuditAction::StorageRead, "account_resolve")?;
        store
            .resolve_account(preferred)
            .await
            .map_err(StorageAccessError::Storage)
    }

    /// Seed deterministic demo data. Existing rows are never overwritten.
    pub async fn seed_demo_data_async(&self) -> Result<usize, StorageAccessError> {
        let store = self.authorize_phase2(AuditAction::StorageWrite, "seed_demo")?;
        store.seed_demo().await.map_err(StorageAccessError::Storage)
    }

    /// List folders with unread counts through SQLx.
    pub async fn list_folders_async(
        &self,
        account_id: &str,
    ) -> Result<Vec<FolderSummary>, StorageAccessError> {
        let store = self.authorize_phase2(AuditAction::StorageRead, "folders")?;
        store
            .list_folders(account_id)
            .await
            .map_err(StorageAccessError::Storage)
    }

    /// List bounded message summaries for one folder through SQLx.
    pub async fn list_folder_messages_async(
        &self,
        account_id: &str,
        folder: &str,
        limit: usize,
    ) -> Result<Vec<MessageSummary>, StorageAccessError> {
        let store = self.authorize_phase2(AuditAction::StorageRead, "list_bounded")?;
        store
            .list_messages(account_id, folder, limit)
            .await
            .map_err(StorageAccessError::Storage)
    }

    /// Load full message text and attachment metadata through SQLx.
    pub async fn load_message_detail_async(
        &self,
        account_id: &str,
        id: &str,
    ) -> Result<Option<MessageDetail>, StorageAccessError> {
        let store = self.authorize_phase2(AuditAction::StorageRead, "detail")?;
        store
            .get_message_detail(account_id, id)
            .await
            .map_err(StorageAccessError::Storage)
    }

    /// Search one account with FTS5 through SQLx. The query text is not
    /// written to the audit log.
    pub async fn search_messages_async(
        &self,
        account_id: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<SearchHit>, StorageAccessError> {
        let store = self.authorize_phase2(AuditAction::StorageRead, "search_fts")?;
        store
            .search_messages(account_id, query, limit)
            .await
            .map_err(StorageAccessError::Storage)
    }

    /// Set the read flag through SQLx.
    pub async fn set_message_read_async(
        &self,
        account_id: &str,
        id: &str,
        is_read: bool,
    ) -> Result<bool, StorageAccessError> {
        let store = self.authorize_phase2(AuditAction::StorageWrite, "set_read")?;
        store
            .set_message_read(account_id, id, is_read)
            .await
            .map_err(StorageAccessError::Storage)
    }

    /// Set the star flag through SQLx.
    pub async fn set_message_starred_async(
        &self,
        account_id: &str,
        id: &str,
        is_starred: bool,
    ) -> Result<bool, StorageAccessError> {
        let store = self.authorize_phase2(AuditAction::StorageWrite, "set_starred")?;
        store
            .set_message_starred(account_id, id, is_starred)
            .await
            .map_err(StorageAccessError::Storage)
    }

    /// Move one message to another local folder through SQLx.
    pub async fn move_message_async(
        &self,
        account_id: &str,
        id: &str,
        folder: &str,
    ) -> Result<bool, StorageAccessError> {
        let store = self.authorize_phase2(AuditAction::StorageWrite, "move")?;
        store
            .move_message(account_id, id, folder)
            .await
            .map_err(StorageAccessError::Storage)
    }

    /// Delete one message through SQLx.
    pub async fn delete_message_async(
        &self,
        account_id: &str,
        id: &str,
    ) -> Result<bool, StorageAccessError> {
        let store = self.authorize_phase2(AuditAction::StorageWrite, "delete_async")?;
        store
            .delete_message(account_id, id)
            .await
            .map_err(StorageAccessError::Storage)
    }

    /// Load preferences through SQLx. Values are not written to the audit log.
    pub async fn load_preferences_async(
        &self,
    ) -> Result<BTreeMap<String, String>, StorageAccessError> {
        let store = self.authorize_phase2(AuditAction::StorageRead, "preferences_load")?;
        store
            .get_preferences()
            .await
            .map_err(StorageAccessError::Storage)
    }

    /// Save preferences through SQLx in one transaction.
    pub async fn save_preferences_async(
        &self,
        preferences: &BTreeMap<String, String>,
    ) -> Result<(), StorageAccessError> {
        let store = self.authorize_phase2(AuditAction::StorageWrite, "preferences_save")?;
        store
            .save_preferences(preferences)
            .await
            .map_err(StorageAccessError::Storage)
    }

    /// Record or clear the last successful key backup timestamp.
    ///
    /// The timestamp is non-sensitive metadata stored in the encrypted
    /// preferences table. Passing `None` clears it after key rotation because
    /// older backups no longer match the active database key.
    pub async fn set_key_backup_time_async(
        &self,
        backup_at: Option<u64>,
    ) -> Result<(), StorageAccessError> {
        let mut preferences = self.load_preferences_async().await?;
        let value = backup_at.map(|timestamp| timestamp.to_string());
        preferences.insert(
            crate::preferences::KEY_KEY_BACKUP_AT.to_owned(),
            value.unwrap_or_default(),
        );
        self.save_preferences_async(&preferences).await
    }

    fn authorize_phase2(
        &self,
        action: AuditAction,
        operation: &'static str,
    ) -> Result<&SqliteStore, StorageAccessError> {
        if self.policy.check(Capability::MailSync) == Decision::Deny {
            let reason = if self.mode == aethermail_security::RuntimeMode::Safe {
                AuditReason::SafeMode
            } else {
                AuditReason::PolicyDenied
            };
            self.audit
                .append(AuditEntry::denied(AuditAction::StorageDenied, reason))
                .map_err(StorageAccessError::Audit)?;
            return Err(StorageAccessError::Denied {
                operation,
                capability: Capability::MailSync,
            });
        }

        let store = self
            .phase2
            .as_ref()
            .ok_or(StorageAccessError::Unavailable)?;
        self.audit
            .append(AuditEntry::ok(action))
            .map_err(StorageAccessError::Audit)?;
        Ok(store)
    }

    fn authorize_storage(
        &self,
        action: AuditAction,
        operation: &'static str,
    ) -> Result<&Database, StorageAccessError> {
        if self.policy.check(Capability::MailSync) == Decision::Deny {
            let reason = if self.mode == aethermail_security::RuntimeMode::Safe {
                AuditReason::SafeMode
            } else {
                AuditReason::PolicyDenied
            };
            self.audit
                .append(AuditEntry::denied(AuditAction::StorageDenied, reason))
                .map_err(StorageAccessError::Audit)?;
            return Err(StorageAccessError::Denied {
                operation,
                capability: Capability::MailSync,
            });
        }

        let database = self
            .storage
            .as_ref()
            .ok_or(StorageAccessError::Unavailable)?;
        self.audit
            .append(AuditEntry::ok(action))
            .map_err(StorageAccessError::Audit)?;
        Ok(database)
    }
}
