// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Core-owned policy and audit guard for local storage access.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use aethermail_security::{AuditAction, AuditError, Capability, Decision};
use aethermail_storage::{
    Database, DraftRecord, FolderSummary, MailboxCursor, MailboxPage, MessageDetail,
    MessageSummary, NewMessage, SearchHit, SearchPage, SqliteStore, StorageError, StoredMessage,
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
    }

    /// Read one message in one account.
    pub fn get_message(
        &self,
        account_id: &str,
        id: &str,
    ) -> Result<Option<StoredMessage>, StorageAccessError> {
        let detail = format!("operation=get; account=redacted; message={id}");
        let database = self.authorize_storage(AuditAction::StorageRead, "get", &detail)?;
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
        let detail = format!("operation=list; account=redacted; folder={folder}; limit={limit}");
        let database = self.authorize_storage(AuditAction::StorageRead, "list", &detail)?;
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
        let detail = format!("operation=search; account=redacted; limit={limit}");
        let database = self.authorize_storage(AuditAction::StorageRead, "search", &detail)?;
        database
            .messages()
            .search(account_id, query, limit)
            .map_err(StorageAccessError::Storage)
    }

    /// Search one account's messages and return one bounded page.
    pub fn search_messages_page(
        &self,
        account_id: &str,
        query: &str,
        limit: usize,
        offset: usize,
    ) -> Result<SearchPage, StorageAccessError> {
        let detail =
            format!("operation=search_page; account=redacted; limit={limit}; offset={offset}");
        let database = self.authorize_storage(AuditAction::StorageRead, "search_page", &detail)?;
        database
            .messages()
            .search_page(account_id, query, limit, offset)
            .map_err(StorageAccessError::Storage)
    }

    /// Insert one message.
    pub fn insert_message(&self, message: &NewMessage) -> Result<(), StorageAccessError> {
        let detail = format!("operation=insert; account=redacted; message={}", message.id);
        let database = self.authorize_storage(AuditAction::StorageWrite, "insert", &detail)?;
        database
            .messages()
            .insert(message)
            .map_err(StorageAccessError::Storage)
    }

    /// Delete one message in one account.
    pub fn delete_message(&self, account_id: &str, id: &str) -> Result<bool, StorageAccessError> {
        let detail = format!("operation=delete; account=redacted; message={id}");
        let database = self.authorize_storage(AuditAction::StorageWrite, "delete", &detail)?;
        database
            .messages()
            .delete(account_id, id)
            .map_err(StorageAccessError::Storage)
    }

    /// Save or update one local draft through SQLx. Draft content is not
    /// written to the audit log.
    pub async fn save_draft_async(&self, draft: &DraftRecord) -> Result<(), StorageAccessError> {
        let detail = format!("operation=draft_save; account=redacted; draft={}", draft.id);
        let store = self.authorize_phase2(AuditAction::StorageWrite, "draft_save", &detail)?;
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
        let detail = "operation=draft_list; account=redacted";
        let store = self.authorize_phase2(AuditAction::StorageRead, "draft_list", detail)?;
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
        let detail = format!("operation=draft_delete; account=redacted; draft={id}");
        let store = self.authorize_phase2(AuditAction::StorageWrite, "draft_delete", &detail)?;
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
        let detail = "operation=account_prepare; account=redacted";
        let store = self.authorize_phase2(AuditAction::StorageWrite, "account_prepare", detail)?;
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
        let detail = "operation=account_resolve";
        let store = self.authorize_phase2(AuditAction::StorageRead, "account_resolve", detail)?;
        store
            .resolve_account(preferred)
            .await
            .map_err(StorageAccessError::Storage)
    }

    /// Seed deterministic demo data. Existing rows are never overwritten.
    pub async fn seed_demo_data_async(&self) -> Result<usize, StorageAccessError> {
        let detail = "operation=seed_demo";
        let store = self.authorize_phase2(AuditAction::StorageWrite, "seed_demo", detail)?;
        store.seed_demo().await.map_err(StorageAccessError::Storage)
    }

    /// List folders with unread counts through SQLx.
    pub async fn list_folders_async(
        &self,
        account_id: &str,
    ) -> Result<Vec<FolderSummary>, StorageAccessError> {
        let detail = "operation=folders; account=redacted";
        let store = self.authorize_phase2(AuditAction::StorageRead, "folders", detail)?;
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
        let detail =
            format!("operation=list_bounded; account=redacted; folder={folder}; limit={limit}");
        let store = self.authorize_phase2(AuditAction::StorageRead, "list_bounded", &detail)?;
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
        let detail = format!("operation=detail; account=redacted; message={id}");
        let store = self.authorize_phase2(AuditAction::StorageRead, "detail", &detail)?;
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
        let detail = format!("operation=search_fts; account=redacted; limit={limit}");
        let store = self.authorize_phase2(AuditAction::StorageRead, "search_fts", &detail)?;
        store
            .search_messages(account_id, query, limit)
            .await
            .map_err(StorageAccessError::Storage)
    }

    /// Search one account with FTS5 through SQLx and return one bounded page.
    /// Query text is not written to the audit log.
    pub async fn search_messages_page_async(
        &self,
        account_id: &str,
        query: &str,
        limit: usize,
        offset: usize,
    ) -> Result<SearchPage, StorageAccessError> {
        let detail =
            format!("operation=search_page_fts; account=redacted; limit={limit}; offset={offset}");
        let store = self.authorize_phase2(AuditAction::StorageRead, "search_page_fts", &detail)?;
        store
            .search_messages_page(account_id, query, limit, offset)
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
        let detail = format!("operation=set_read; account=redacted; message={id}; read={is_read}");
        let store = self.authorize_phase2(AuditAction::StorageWrite, "set_read", &detail)?;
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
        let detail =
            format!("operation=set_starred; account=redacted; message={id}; starred={is_starred}");
        let store = self.authorize_phase2(AuditAction::StorageWrite, "set_starred", &detail)?;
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
        let detail = format!("operation=move; account=redacted; message={id}; folder={folder}");
        let store = self.authorize_phase2(AuditAction::StorageWrite, "move", &detail)?;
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
        let detail = format!("operation=delete_async; account=redacted; message={id}");
        let store = self.authorize_phase2(AuditAction::StorageWrite, "delete_async", &detail)?;
        store
            .delete_message(account_id, id)
            .await
            .map_err(StorageAccessError::Storage)
    }

    /// Load preferences through SQLx. Values are not written to the audit log.
    pub async fn load_preferences_async(
        &self,
    ) -> Result<BTreeMap<String, String>, StorageAccessError> {
        let detail = "operation=preferences_load";
        let store = self.authorize_phase2(AuditAction::StorageRead, "preferences_load", detail)?;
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
        let detail = "operation=preferences_save; keys=preferences";
        let store = self.authorize_phase2(AuditAction::StorageWrite, "preferences_save", detail)?;
        store
            .save_preferences(preferences)
            .await
            .map_err(StorageAccessError::Storage)
    }

    fn authorize_phase2(
        &self,
        action: AuditAction,
        operation: &'static str,
        detail: &str,
    ) -> Result<&SqliteStore, StorageAccessError> {
        if self.policy.check(Capability::MailSync) == Decision::Deny {
            self.audit
                .append(
                    AuditAction::StorageDenied,
                    &format!(
                        "{detail}; capability={}; mode={}",
                        Capability::MailSync,
                        self.mode.as_str()
                    ),
                )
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
            .append(action, detail)
            .map_err(StorageAccessError::Audit)?;
        Ok(store)
    }

    fn authorize_storage(
        &self,
        action: AuditAction,
        operation: &'static str,
        detail: &str,
    ) -> Result<&Database, StorageAccessError> {
        if self.policy.check(Capability::MailSync) == Decision::Deny {
            self.audit
                .append(
                    AuditAction::StorageDenied,
                    &format!(
                        "{detail}; capability={}; mode={}",
                        Capability::MailSync,
                        self.mode.as_str()
                    ),
                )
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
            .append(action, detail)
            .map_err(StorageAccessError::Audit)?;
        Ok(database)
    }
}
