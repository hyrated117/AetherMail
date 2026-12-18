// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Foundational attachment policy interface. No attachment sandbox exists yet.

use std::fmt;

/// Metadata used for a policy decision before an attachment is opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentDescriptor {
    /// File name shown to the user.
    pub filename: String,
    /// Declared media type.
    pub media_type: String,
    /// Size in bytes.
    pub size_bytes: u64,
}

/// Maximum attachment size for the baseline metadata policy (25 MiB).
pub const MAX_ATTACHMENT_BYTES: u64 = 25 * 1024 * 1024;

/// What the policy allows for an attachment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentDecision {
    /// Show metadata only. Never open or execute.
    MetadataOnly,
    /// The attachment is denied.
    Deny(&'static str),
}

/// Errors from the attachment policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentPolicyError {
    /// The descriptor is incomplete.
    InvalidDescriptor,
}

impl fmt::Display for AttachmentPolicyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("attachment descriptor is invalid")
    }
}

impl std::error::Error for AttachmentPolicyError {}

/// Interface for attachment safety decisions.
pub trait AttachmentPolicy {
    /// Decide what may be done with an attachment.
    fn evaluate(
        &self,
        attachment: &AttachmentDescriptor,
    ) -> Result<AttachmentDecision, AttachmentPolicyError>;

    /// Whether automatic opening is allowed. Secure defaults return false.
    fn auto_open_allowed(&self) -> bool {
        false
    }
}

/// Baseline policy: metadata only for inert types, deny active or malformed
/// types, and never allow automatic opening.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultAttachmentPolicy;

impl AttachmentPolicy for DefaultAttachmentPolicy {
    fn evaluate(
        &self,
        attachment: &AttachmentDescriptor,
    ) -> Result<AttachmentDecision, AttachmentPolicyError> {
        if attachment.filename.trim().is_empty() || attachment.media_type.trim().is_empty() {
            return Err(AttachmentPolicyError::InvalidDescriptor);
        }
        if attachment.size_bytes > MAX_ATTACHMENT_BYTES {
            return Ok(AttachmentDecision::Deny("attachment exceeds size limit"));
        }
        let media = attachment
            .media_type
            .trim()
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let name = attachment.filename.trim().to_ascii_lowercase();
        let denied_type = media.starts_with("application/x-")
            || media.contains("executable")
            || matches!(
                media.as_str(),
                "image/svg+xml"
                    | "text/html"
                    | "application/xhtml+xml"
                    | "application/javascript"
                    | "text/javascript"
            )
            || [
                ".exe", ".dll", ".bat", ".cmd", ".com", ".scr", ".js", ".vbs", ".ps1", ".sh",
                ".svg", ".html", ".htm",
            ]
            .iter()
            .any(|suffix| name.ends_with(suffix));
        if denied_type {
            return Ok(AttachmentDecision::Deny(
                "active attachment type is not allowed",
            ));
        }
        Ok(AttachmentDecision::MetadataOnly)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AttachmentDecision, AttachmentDescriptor, AttachmentPolicy, AttachmentPolicyError,
        DefaultAttachmentPolicy, MAX_ATTACHMENT_BYTES,
    };

    fn descriptor(filename: &str, media_type: &str, size_bytes: u64) -> AttachmentDescriptor {
        AttachmentDescriptor {
            filename: filename.to_owned(),
            media_type: media_type.to_owned(),
            size_bytes,
        }
    }

    #[test]
    fn auto_open_is_always_denied_by_default() {
        assert!(!DefaultAttachmentPolicy.auto_open_allowed());
    }

    #[test]
    fn inert_attachment_is_metadata_only() {
        assert_eq!(
            DefaultAttachmentPolicy
                .evaluate(&descriptor("invoice.pdf", "application/pdf", 1024))
                .expect("evaluate attachment"),
            AttachmentDecision::MetadataOnly
        );
    }

    #[test]
    fn active_and_oversized_attachments_are_denied() {
        for item in [
            descriptor("setup.exe", "application/octet-stream", 10),
            descriptor("page.html", "text/html", 10),
            descriptor("diagram.svg", "image/svg+xml", 10),
            descriptor(
                "large.pdf",
                "application/pdf",
                MAX_ATTACHMENT_BYTES.saturating_add(1),
            ),
        ] {
            assert!(
                matches!(
                    DefaultAttachmentPolicy
                        .evaluate(&item)
                        .expect("evaluate attachment"),
                    AttachmentDecision::Deny(_)
                ),
                "{item:?}"
            );
        }
    }

    #[test]
    fn padded_and_parameterized_active_types_are_denied() {
        for item in [
            descriptor(" setup.exe ", "application/octet-stream", 10),
            descriptor("notes.txt", " text/html ; charset=utf-8 ", 10),
            descriptor("notes.txt", "application/xhtml+xml", 10),
            descriptor("script.txt", " application/javascript ", 10),
        ] {
            assert!(
                matches!(
                    DefaultAttachmentPolicy
                        .evaluate(&item)
                        .expect("evaluate attachment"),
                    AttachmentDecision::Deny(_)
                ),
                "{item:?}"
            );
        }
    }

    #[test]
    fn malformed_descriptor_is_rejected() {
        assert_eq!(
            DefaultAttachmentPolicy
                .evaluate(&descriptor("", "application/pdf", 1))
                .expect_err("empty name"),
            AttachmentPolicyError::InvalidDescriptor
        );
        assert_eq!(
            DefaultAttachmentPolicy
                .evaluate(&descriptor("file.pdf", "", 1))
                .expect_err("empty media type"),
            AttachmentPolicyError::InvalidDescriptor
        );
    }
}
