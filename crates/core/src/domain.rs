// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Strongly typed domain models for AetherMail AI.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Validation errors for domain models.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainError {
    /// An identifier is empty, has leading or trailing whitespace, contains
    /// control characters, or is too long.
    InvalidId(&'static str),
    /// An email address has an invalid basic shape.
    InvalidEmailAddress,
    /// A required text field is empty or too long.
    InvalidText(&'static str),
    /// A thread identifier is required but missing.
    InvalidThread(&'static str),
    /// An attachment descriptor is incomplete.
    InvalidAttachment(&'static str),
}

impl fmt::Display for DomainError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId(kind) => write!(formatter, "invalid {kind} identifier"),
            Self::InvalidEmailAddress => formatter.write_str("invalid email address"),
            Self::InvalidText(kind) => write!(formatter, "invalid {kind}"),
            Self::InvalidThread(kind) => write!(formatter, "invalid thread field: {kind}"),
            Self::InvalidAttachment(kind) => write!(formatter, "invalid attachment field: {kind}"),
        }
    }
}

impl std::error::Error for DomainError {}

fn validate_id(value: &str, kind: &'static str) -> Result<(), DomainError> {
    let valid = !value.is_empty()
        && value.len() <= 128
        && value.trim() == value
        && !value.chars().any(char::is_whitespace)
        && !value.chars().any(char::is_control);
    if valid {
        Ok(())
    } else {
        Err(DomainError::InvalidId(kind))
    }
}

macro_rules! id_type {
    ($name:ident, $label:literal) => {
        /// Strongly typed identifier.
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub struct $name(String);

        impl $name {
            /// Validate and create the identifier.
            pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
                let value = value.into();
                validate_id(&value, $label)?;
                Ok(Self(value))
            }

            /// View the identifier as text.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }
    };
}

id_type!(AccountId, "account");
id_type!(FolderId, "folder");
id_type!(MessageId, "message");
id_type!(ThreadId, "thread");
id_type!(DraftId, "draft");

/// A validated email address. It is a basic shape check, not RFC validation.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EmailAddress(String);

impl fmt::Debug for EmailAddress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("EmailAddress([redacted])")
    }
}

impl EmailAddress {
    /// Validate a basic `local@domain` email address.
    pub fn new(value: impl Into<String>) -> Result<Self, DomainError> {
        let value = value.into();
        let valid = value.len() <= 320
            && value.trim() == value
            && !value.chars().any(char::is_whitespace)
            && !value.chars().any(char::is_control)
            && value.matches('@').count() == 1;
        if !valid {
            return Err(DomainError::InvalidEmailAddress);
        }
        let (local, domain) = value
            .split_once('@')
            .ok_or(DomainError::InvalidEmailAddress)?;
        if local.is_empty() || domain.is_empty() || !domain.contains('.') {
            return Err(DomainError::InvalidEmailAddress);
        }
        Ok(Self(value))
    }

    /// View the address as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for EmailAddress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A local mail account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// Local account identifier.
    pub id: AccountId,
    /// Display name for the account.
    pub display_name: String,
    /// Account email address.
    pub address: EmailAddress,
}

impl Account {
    /// Validate and create an account.
    pub fn new(
        id: AccountId,
        display_name: impl Into<String>,
        address: EmailAddress,
    ) -> Result<Self, DomainError> {
        let display_name = display_name.into();
        if display_name.trim().is_empty() || display_name.len() > 256 {
            return Err(DomainError::InvalidText("display name"));
        }
        Ok(Self {
            id,
            display_name,
            address,
        })
    }
}

/// A folder inside one account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    /// Folder identifier.
    pub id: FolderId,
    /// Owning account identifier.
    pub account_id: AccountId,
    /// Folder name shown to the user.
    pub name: String,
}

impl Folder {
    /// Validate and create a folder.
    pub fn new(
        id: FolderId,
        account_id: AccountId,
        name: impl Into<String>,
    ) -> Result<Self, DomainError> {
        let name = name.into();
        if name.trim().is_empty() || name.len() > 255 || name.contains('\0') {
            return Err(DomainError::InvalidText("folder name"));
        }
        Ok(Self {
            id,
            account_id,
            name,
        })
    }
}

/// Metadata for one attachment. No content is held here.
#[derive(Clone, PartialEq, Eq)]
pub struct AttachmentMetadata {
    /// File name.
    pub filename: String,
    /// Declared media type.
    pub media_type: String,
    /// Size in bytes.
    pub size_bytes: u64,
}

impl fmt::Debug for AttachmentMetadata {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AttachmentMetadata")
            .field("filename", &"[redacted]")
            .field("media_type", &"[redacted]")
            .field("size_bytes", &self.size_bytes)
            .finish()
    }
}

impl AttachmentMetadata {
    /// Validate and create attachment metadata.
    pub fn new(
        filename: impl Into<String>,
        media_type: impl Into<String>,
        size_bytes: u64,
    ) -> Result<Self, DomainError> {
        let filename = filename.into();
        let media_type = media_type.into();
        if filename.trim().is_empty() || filename.len() > 255 || filename.contains('\0') {
            return Err(DomainError::InvalidAttachment("filename"));
        }
        if media_type.trim().is_empty() || media_type.len() > 128 {
            return Err(DomainError::InvalidAttachment("media type"));
        }
        Ok(Self {
            filename,
            media_type,
            size_bytes,
        })
    }
}

/// A message record.
#[derive(Clone, PartialEq, Eq)]
pub struct Message {
    /// Message identifier.
    pub id: MessageId,
    /// Thread identifier.
    pub thread_id: ThreadId,
    /// Owning account identifier.
    pub account_id: AccountId,
    /// Folder identifier.
    pub folder_id: FolderId,
    /// Sender address.
    pub from: EmailAddress,
    /// Recipient addresses.
    pub to: Vec<EmailAddress>,
    /// Subject line.
    pub subject: String,
    /// Plain-text body. Never write this to logs.
    pub body: String,
    /// Receive time as an RFC 3339 string supplied by the caller.
    pub received_at: String,
    /// Read flag.
    pub is_read: bool,
    /// Local star flag.
    pub is_starred: bool,
    /// Attachment metadata only.
    pub attachments: Vec<AttachmentMetadata>,
}

impl fmt::Debug for Message {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Message")
            .field("id", &self.id)
            .field("thread_id", &self.thread_id)
            .field("account_id", &self.account_id)
            .field("folder_id", &self.folder_id)
            .field("from", &"[redacted]")
            .field("to_count", &self.to.len())
            .field("subject", &"[redacted]")
            .field("body_len", &self.body.len())
            .field("received_at", &self.received_at)
            .field("is_read", &self.is_read)
            .field("is_starred", &self.is_starred)
            .field("attachment_count", &self.attachments.len())
            .finish()
    }
}

impl Message {
    /// Validate and create a message.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: MessageId,
        thread_id: ThreadId,
        account_id: AccountId,
        folder_id: FolderId,
        from: EmailAddress,
        to: Vec<EmailAddress>,
        subject: impl Into<String>,
        body: impl Into<String>,
        received_at: impl Into<String>,
        is_read: bool,
        attachments: Vec<AttachmentMetadata>,
    ) -> Result<Self, DomainError> {
        let subject = subject.into();
        let body = body.into();
        let received_at = received_at.into();
        if subject.len() > 998 {
            return Err(DomainError::InvalidText("subject"));
        }
        if body.len() > 10 * 1024 * 1024 {
            return Err(DomainError::InvalidText("body"));
        }
        if received_at.trim().is_empty() || received_at.len() > 64 {
            return Err(DomainError::InvalidText("received time"));
        }
        if to.is_empty() {
            return Err(DomainError::InvalidThread("message needs a recipient"));
        }
        Ok(Self {
            id,
            thread_id,
            account_id,
            folder_id,
            from,
            to,
            subject,
            body,
            received_at,
            is_read,
            is_starred: false,
            attachments,
        })
    }
}

/// A local draft message.
#[derive(Clone, PartialEq, Eq)]
pub struct Draft {
    /// Draft identifier.
    pub id: DraftId,
    /// Owning account identifier.
    pub account_id: AccountId,
    /// Primary recipients.
    pub to: Vec<EmailAddress>,
    /// Carbon-copy recipients.
    pub cc: Vec<EmailAddress>,
    /// Blind carbon-copy recipients.
    pub bcc: Vec<EmailAddress>,
    /// Subject line.
    pub subject: String,
    /// Plain-text body. Never write this to logs.
    pub body: String,
    /// Attachment metadata only.
    pub attachments: Vec<AttachmentMetadata>,
}

impl fmt::Debug for Draft {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Draft")
            .field("id", &self.id)
            .field("account_id", &self.account_id)
            .field("to_count", &self.to.len())
            .field("cc_count", &self.cc.len())
            .field("bcc_count", &self.bcc.len())
            .field("subject", &"[redacted]")
            .field("body_len", &self.body.len())
            .field("attachment_count", &self.attachments.len())
            .finish()
    }
}

impl Draft {
    /// Validate and create a draft.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: DraftId,
        account_id: AccountId,
        to: Vec<EmailAddress>,
        cc: Vec<EmailAddress>,
        bcc: Vec<EmailAddress>,
        subject: impl Into<String>,
        body: impl Into<String>,
        attachments: Vec<AttachmentMetadata>,
    ) -> Result<Self, DomainError> {
        let subject = subject.into();
        let body = body.into();
        if subject.len() > 998 {
            return Err(DomainError::InvalidText("subject"));
        }
        if body.len() > 10 * 1024 * 1024 {
            return Err(DomainError::InvalidText("body"));
        }
        Ok(Self {
            id,
            account_id,
            to,
            cc,
            bcc,
            subject,
            body,
            attachments,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Account, AccountId, AttachmentMetadata, DomainError, Draft, DraftId, EmailAddress, Folder,
        FolderId, Message, MessageId, ThreadId,
    };

    fn account() -> AccountId {
        AccountId::new("account-1").expect("account id")
    }

    fn email(value: &str) -> EmailAddress {
        EmailAddress::new(value).expect("email address")
    }

    fn base_message() -> Message {
        Message::new(
            MessageId::new("message-1").expect("message id"),
            ThreadId::new("thread-1").expect("thread id"),
            account(),
            FolderId::new("inbox").expect("folder id"),
            email("sender@example.invalid"),
            vec![email("recipient@example.invalid")],
            "Subject",
            "Body",
            "2026-01-01T00:00:00Z",
            false,
            vec![],
        )
        .expect("message")
    }

    #[test]
    fn ids_reject_empty_and_unsafe_values() {
        for value in ["", " ", "has space", "line\nbreak", " leading", "trailing "] {
            assert_eq!(
                MessageId::new(value).expect_err("invalid message id"),
                DomainError::InvalidId("message")
            );
        }
        assert!(MessageId::new("x".repeat(129)).is_err());
        assert!(AccountId::new("a".repeat(128)).is_ok());
        assert!(ThreadId::new("thread-1").is_ok());
    }

    #[test]
    fn email_addresses_require_a_basic_shape() {
        assert!(EmailAddress::new("person@example.com").is_ok());
        for value in [
            "",
            "plain",
            "@example.com",
            "person@",
            "a b@example.com",
            "a@b",
        ] {
            assert_eq!(
                EmailAddress::new(value).expect_err("invalid email"),
                DomainError::InvalidEmailAddress
            );
        }
    }

    #[test]
    fn account_folder_and_attachment_validate_inputs() {
        assert!(Account::new(account(), "Test Account", email("user@example.com")).is_ok());
        assert!(Account::new(account(), "  ", email("user@example.com")).is_err());
        assert!(
            Folder::new(
                FolderId::new("inbox").expect("folder id"),
                account(),
                "Inbox"
            )
            .is_ok()
        );
        assert!(Folder::new(FolderId::new("inbox").expect("folder id"), account(), "").is_err());
        assert!(AttachmentMetadata::new("file.pdf", "application/pdf", 10).is_ok());
        assert!(AttachmentMetadata::new("", "application/pdf", 10).is_err());
        assert!(AttachmentMetadata::new("file.pdf", "", 10).is_err());
    }

    #[test]
    fn message_and_draft_validate_required_fields() {
        let message = base_message();
        assert_eq!(message.id.as_str(), "message-1");
        assert_eq!(message.thread_id.as_str(), "thread-1");

        assert!(
            Message::new(
                MessageId::new("m").expect("id"),
                ThreadId::new("t").expect("thread"),
                account(),
                FolderId::new("inbox").expect("folder"),
                email("sender@example.invalid"),
                vec![],
                "Subject",
                "Body",
                "2026-01-01T00:00:00Z",
                false,
                vec![],
            )
            .is_err()
        );

        let draft = Draft::new(
            DraftId::new("draft-1").expect("draft id"),
            account(),
            vec![email("recipient@example.invalid")],
            vec![],
            vec![],
            "Re: Subject",
            "Draft body",
            vec![],
        )
        .expect("draft");
        assert_eq!(draft.subject, "Re: Subject");
    }

    #[test]
    fn debug_output_redacts_message_and_draft_content() {
        let message = base_message();
        let message_debug = format!("{message:?}");
        for needle in [
            "sender@example.invalid",
            "recipient@example.invalid",
            "Subject",
            "Body",
        ] {
            assert!(!message_debug.contains(needle), "leaked a redacted value");
        }
        assert!(message_debug.contains("[redacted]"));

        let address_debug = format!("{:?}", email("person@example.com"));
        assert!(!address_debug.contains("person@example.com"));

        let draft = Draft::new(
            DraftId::new("draft-1").expect("draft id"),
            account(),
            vec![email("recipient@example.invalid")],
            vec![],
            vec![],
            "Private subject",
            "Private body",
            vec![],
        )
        .expect("draft");
        let draft_debug = format!("{draft:?}");
        for needle in [
            "recipient@example.invalid",
            "Private subject",
            "Private body",
        ] {
            assert!(!draft_debug.contains(needle), "leaked a redacted value");
        }
    }
}
