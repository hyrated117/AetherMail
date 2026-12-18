// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Mailbox interfaces and deterministic mock mail data.
//!
//! Phase 1 has no network transport, no OAuth and no real account access. The
//! mock mailbox is deterministic and uses clearly fictional `.invalid`
//! addresses. The [`MailboxProvider`] interface can later be backed by SQLite
//! storage or a mail provider adapter.

#![forbid(unsafe_code)]

use std::fmt;

use aethermail_core::{
    AccountId, AttachmentMetadata, EmailAddress, FolderId, Message, MessageId, ThreadId,
};

/// Errors returned by a mailbox provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailboxError {
    /// The mailbox data is malformed.
    InvalidData(String),
    /// The provider is not available.
    Unavailable,
}

impl fmt::Display for MailboxError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidData(message) => write!(formatter, "invalid mailbox data: {message}"),
            Self::Unavailable => formatter.write_str("mailbox provider is unavailable"),
        }
    }
}

impl std::error::Error for MailboxError {}

impl From<aethermail_core::DomainError> for MailboxError {
    fn from(error: aethermail_core::DomainError) -> Self {
        Self::InvalidData(error.to_string())
    }
}

/// Read-only mailbox source interface.
///
/// Implementations must not perform network access in Phase 1. A future SQLite
/// repository or provider adapter can implement this trait without changing
/// callers.
pub trait MailboxProvider {
    /// Return the account identifier served by this provider.
    fn account_id(&self) -> &AccountId;

    /// List messages in deterministic order.
    fn list_messages(&self) -> Result<Vec<Message>, MailboxError>;

    /// Return one message by identifier.
    fn get_message(&self, id: &MessageId) -> Result<Option<Message>, MailboxError> {
        Ok(self
            .list_messages()?
            .into_iter()
            .find(|message| &message.id == id))
    }
}

/// Deterministic, clearly fictional mock mailbox.
#[derive(Debug, Clone)]
pub struct MockMailbox {
    account_id: AccountId,
    messages: Vec<Message>,
}

impl MockMailbox {
    /// Build the fixed mock mailbox. No network or filesystem access is used.
    pub fn new() -> Result<Self, MailboxError> {
        let account_id = AccountId::new("mock-account")?;
        let folder_id = FolderId::new("inbox")?;
        let recipient = EmailAddress::new("owner@aethermail.invalid")?;
        let entries = [
            (
                "msg-001",
                "thread-001",
                "ceo@northwind.example.invalid",
                "CEO Update",
                "Welcome to the fictional Northwind pilot. This message is test data only.",
                "2026-01-05T09:00:00Z",
                true,
            ),
            (
                "msg-002",
                "thread-002",
                "security@northwind.example.invalid",
                "Security Alert",
                "Review the fictional security notice and confirm the test checklist later.",
                "2026-01-05T10:00:00Z",
                false,
            ),
            (
                "msg-003",
                "thread-003",
                "ops@northwind.example.invalid",
                "Meeting Notes",
                "Notes from the fictional planning meeting. No real people or accounts are named.",
                "2026-01-05T11:00:00Z",
                false,
            ),
            (
                "msg-004",
                "thread-004",
                "billing@northwind.example.invalid",
                "Invoice Reminder",
                "This is a sample invoice reminder for local interface testing only.",
                "2026-01-05T12:00:00Z",
                false,
            ),
            (
                "msg-005",
                "thread-005",
                "release@northwind.example.invalid",
                "Release Checklist",
                "Sample release checklist for deterministic mock data. No release exists.",
                "2026-01-05T13:00:00Z",
                false,
            ),
        ];

        let mut messages = Vec::with_capacity(entries.len());
        for (id, thread, sender, subject, body, received_at, is_read) in entries {
            let from = EmailAddress::new(sender)?;
            let attachments = if id == "msg-004" {
                vec![AttachmentMetadata::new(
                    "sample-invoice.pdf",
                    "application/pdf",
                    2048,
                )?]
            } else {
                vec![]
            };
            messages.push(Message::new(
                MessageId::new(id)?,
                ThreadId::new(thread)?,
                account_id.clone(),
                folder_id.clone(),
                from,
                vec![recipient.clone()],
                subject,
                body,
                received_at,
                is_read,
                attachments,
            )?);
        }

        Ok(Self {
            account_id,
            messages,
        })
    }
}

impl MailboxProvider for MockMailbox {
    fn account_id(&self) -> &AccountId {
        &self.account_id
    }

    fn list_messages(&self) -> Result<Vec<Message>, MailboxError> {
        Ok(self.messages.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::{MailboxProvider, MockMailbox};
    use aethermail_core::MessageId;

    #[test]
    fn mock_mailbox_has_the_five_required_messages() {
        let mailbox = MockMailbox::new().expect("mock mailbox");
        let messages = mailbox.list_messages().expect("list messages");
        let subjects: Vec<&str> = messages
            .iter()
            .map(|message| message.subject.as_str())
            .collect();
        assert_eq!(
            subjects,
            vec![
                "CEO Update",
                "Security Alert",
                "Meeting Notes",
                "Invoice Reminder",
                "Release Checklist"
            ]
        );
        assert_eq!(messages.len(), 5);
    }

    #[test]
    fn mock_mailbox_uses_fictional_addresses_and_is_deterministic() {
        let first = MockMailbox::new().expect("first mailbox");
        let second = MockMailbox::new().expect("second mailbox");
        assert_eq!(first.list_messages(), second.list_messages());
        assert_eq!(first.account_id().as_str(), "mock-account");
        for message in first.list_messages().expect("list messages") {
            assert!(message.from.as_str().ends_with(".invalid"));
            for recipient in &message.to {
                assert!(recipient.as_str().ends_with(".invalid"));
            }
        }
    }

    #[test]
    fn get_message_returns_one_message_or_none() {
        let mailbox = MockMailbox::new().expect("mock mailbox");
        let id = MessageId::new("msg-002").expect("message id");
        let message = mailbox
            .get_message(&id)
            .expect("get message")
            .expect("message exists");
        assert_eq!(message.subject, "Security Alert");
        let missing = MessageId::new("msg-999").expect("message id");
        assert!(
            mailbox
                .get_message(&missing)
                .expect("get missing")
                .is_none()
        );
    }
}
