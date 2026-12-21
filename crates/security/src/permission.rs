// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Explicit permissions and the deny-by-default permission service.

use std::fmt;

use serde::{Deserialize, Serialize};

/// A permission checked by the policy engine before a protected action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Permission {
    /// Read or synchronise mail.
    MailSync,
    /// Send mail.
    MailSend,
    /// Use a local AI model.
    AiLocal,
    /// Use a remote AI provider.
    AiCloud,
    /// Load plugins.
    Plugins,
    /// Send telemetry.
    Telemetry,
    /// Load remote images in message content.
    RemoteImages,
    /// Render HTML email content.
    HtmlEmail,
    /// Open attachments automatically.
    AttachmentAutoOpen,
}

impl Permission {
    /// Stable identifier for output and tests.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MailSync => "mail.sync",
            Self::MailSend => "mail.send",
            Self::AiLocal => "ai.local",
            Self::AiCloud => "ai.cloud",
            Self::Plugins => "plugins",
            Self::Telemetry => "telemetry",
            Self::RemoteImages => "remote_images",
            Self::HtmlEmail => "html_email",
            Self::AttachmentAutoOpen => "attachment_auto_open",
        }
    }
}

impl fmt::Display for Permission {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Explicit permission failure. There is no silent permissive fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionDenied {
    permission: Permission,
}

impl PermissionDenied {
    /// Create a denial for one permission.
    pub const fn new(permission: Permission) -> Self {
        Self { permission }
    }

    /// The permission that was denied.
    pub const fn permission(self) -> Permission {
        self.permission
    }
}

impl fmt::Display for PermissionDenied {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "permission denied: {}", self.permission)
    }
}

impl std::error::Error for PermissionDenied {}

/// A service that checks explicit permissions.
pub trait PermissionService {
    /// Return `Ok(())` only when the permission is allowed.
    fn check_permission(&self, permission: Permission) -> Result<(), PermissionDenied>;

    /// Non-error query form for display and adaptation code.
    fn is_permitted(&self, permission: Permission) -> bool {
        self.check_permission(permission).is_ok()
    }
}

/// Secure defaults for optional capabilities. Every flag defaults to false.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SecuritySettings {
    /// Enable local or remote AI capability decisions.
    pub ai_enabled: bool,
    /// Enable plugin capability decisions.
    pub plugins_enabled: bool,
    /// Enable telemetry capability decisions.
    pub telemetry_enabled: bool,
    /// Allow remote image loading.
    pub remote_images_enabled: bool,
    /// Allow HTML email rendering.
    pub html_email_enabled: bool,
    /// Allow automatic attachment opening.
    pub attachment_auto_open: bool,
}

impl SecuritySettings {
    /// Return the safe-mode settings. Every optional capability is off.
    pub const fn safe_mode() -> Self {
        Self {
            ai_enabled: false,
            plugins_enabled: false,
            telemetry_enabled: false,
            remote_images_enabled: false,
            html_email_enabled: false,
            attachment_auto_open: false,
        }
    }
}
