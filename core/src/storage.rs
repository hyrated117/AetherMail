// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Core-owned policy and audit guard for local storage access.

use std::error::Error;
use std::fmt;

use aethermail_security::{AuditAction, AuditError, Capability, Decision};
use aethermail_storage::{
    Database, MailboxCursor, MailboxPage, NewMessage, SearchHit, StorageError, StoredMessage,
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
    /// Read one message in one account.
    pub fn get_message(
        &self,
        account_id: &str,
        id: &str,
    ) -> Result<Option<StoredMessage>, StorageAccessError> {
        let detail = format!("operation=get; account={account_id}; message={id}");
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
        let detail =
            format!("operation=list; account={account_id}; folder={folder}; limit={limit}");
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
        let detail = format!("operation=search; account={account_id}; limit={limit}");
        let database = self.authorize_storage(AuditAction::StorageRead, "search", &detail)?;
        database
            .messages()
            .search(account_id, query, limit)
            .map_err(StorageAccessError::Storage)
    }

    /// Insert one message.
    pub fn insert_message(&self, message: &NewMessage) -> Result<(), StorageAccessError> {
        let detail = format!(
            "operation=insert; account={}; message={}",
            message.account_id, message.id
        );
        let database = self.authorize_storage(AuditAction::StorageWrite, "insert", &detail)?;
        database
            .messages()
            .insert(message)
            .map_err(StorageAccessError::Storage)
    }

    /// Delete one message in one account.
    pub fn delete_message(&self, account_id: &str, id: &str) -> Result<bool, StorageAccessError> {
        let detail = format!("operation=delete; account={account_id}; message={id}");
        let database = self.authorize_storage(AuditAction::StorageWrite, "delete", &detail)?;
        database
            .messages()
            .delete(account_id, id)
            .map_err(StorageAccessError::Storage)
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
