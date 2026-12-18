// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Built-in capability policy.
//!
//! This is the foundation policy engine. It has no configuration file loader
//! and no runtime policy updates yet. Any capability that is missing from the
//! decision table is denied.

use std::collections::BTreeMap;
use std::fmt;

use crate::capability::Capability;
use crate::permission::{Permission, PermissionDenied, PermissionService, SecuritySettings};

/// How the application was started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeMode {
    /// Normal startup with the built-in standard policy.
    Standard,
    /// Recovery startup. Every capability is denied.
    Safe,
}

impl RuntimeMode {
    /// Stable identifier used in output and audit details.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Safe => "safe_mode",
        }
    }
}

impl fmt::Display for RuntimeMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// The policy result for one capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// The capability may be used when its feature exists.
    Allow,
    /// The capability must not be used.
    Deny,
}

impl Decision {
    /// Stable identifier used in output.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
        }
    }
}

impl fmt::Display for Decision {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Evaluates capabilities against the built-in policy for the current mode.
#[derive(Debug, Clone)]
pub struct PolicyEngine {
    mode: RuntimeMode,
    settings: SecuritySettings,
    decisions: BTreeMap<Capability, Decision>,
}

impl PolicyEngine {
    /// Build the built-in policy for the selected runtime mode.
    ///
    /// Standard mode allows the core mail capabilities only. Local AI, remote
    /// AI, plugins and telemetry are denied by default until consent and safety
    /// controls exist. Safe mode denies all.
    pub fn builtin(mode: RuntimeMode) -> Self {
        Self::with_settings(mode, SecuritySettings::default())
    }

    /// Build the policy from validated settings.
    ///
    /// Safe mode always ignores the supplied settings and denies every
    /// capability, including mail, AI, plugins, telemetry, remote images, HTML
    /// email and automatic attachment opening.
    pub fn with_settings(mode: RuntimeMode, settings: SecuritySettings) -> Self {
        let settings = match mode {
            RuntimeMode::Safe => SecuritySettings::safe_mode(),
            RuntimeMode::Standard => settings,
        };
        let mut decisions = BTreeMap::new();

        for capability in Capability::ALL {
            let decision = match mode {
                RuntimeMode::Safe => Decision::Deny,
                RuntimeMode::Standard => match capability {
                    Capability::MailSync | Capability::MailSend => Decision::Allow,
                    Capability::AiLocal | Capability::AiCloud => {
                        if settings.ai_enabled {
                            Decision::Allow
                        } else {
                            Decision::Deny
                        }
                    }
                    Capability::Plugins => {
                        if settings.plugins_enabled {
                            Decision::Allow
                        } else {
                            Decision::Deny
                        }
                    }
                    Capability::Telemetry => {
                        if settings.telemetry_enabled {
                            Decision::Allow
                        } else {
                            Decision::Deny
                        }
                    }
                },
            };
            decisions.insert(capability, decision);
        }

        Self {
            mode,
            settings,
            decisions,
        }
    }

    /// The effective security settings after mode enforcement.
    pub fn settings(&self) -> SecuritySettings {
        self.settings
    }

    /// The mode this policy was built for.
    pub fn mode(&self) -> RuntimeMode {
        self.mode
    }

    /// Return the decision for one capability. Missing entries are denied.
    pub fn check(&self, capability: Capability) -> Decision {
        self.decisions
            .get(&capability)
            .copied()
            .unwrap_or(Decision::Deny)
    }

    /// Iterate over all capabilities and their decisions in stable order.
    pub fn iter(&self) -> impl Iterator<Item = (Capability, Decision)> + '_ {
        self.decisions
            .iter()
            .map(|(capability, decision)| (*capability, *decision))
    }
}

impl PermissionService for PolicyEngine {
    fn check_permission(&self, permission: Permission) -> Result<(), PermissionDenied> {
        let allowed = match permission {
            Permission::MailSync => self.check(Capability::MailSync) == Decision::Allow,
            Permission::MailSend => self.check(Capability::MailSend) == Decision::Allow,
            Permission::AiLocal => self.check(Capability::AiLocal) == Decision::Allow,
            Permission::AiCloud => self.check(Capability::AiCloud) == Decision::Allow,
            Permission::Plugins => self.check(Capability::Plugins) == Decision::Allow,
            Permission::Telemetry => self.check(Capability::Telemetry) == Decision::Allow,
            Permission::RemoteImages => {
                self.mode == RuntimeMode::Standard && self.settings.remote_images_enabled
            }
            Permission::HtmlEmail => {
                self.mode == RuntimeMode::Standard && self.settings.html_email_enabled
            }
            Permission::AttachmentAutoOpen => {
                self.mode == RuntimeMode::Standard && self.settings.attachment_auto_open
            }
        };
        if allowed {
            Ok(())
        } else {
            Err(PermissionDenied::new(permission))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Decision, PolicyEngine, RuntimeMode};
    use crate::capability::Capability;
    use crate::permission::{Permission, PermissionService, SecuritySettings};

    #[test]
    fn standard_defaults_allow_core_mail_only() {
        let policy = PolicyEngine::builtin(RuntimeMode::Standard);

        for capability in [Capability::MailSync, Capability::MailSend] {
            assert_eq!(policy.check(capability), Decision::Allow, "{capability}");
        }

        for capability in [
            Capability::AiLocal,
            Capability::AiCloud,
            Capability::Plugins,
            Capability::Telemetry,
        ] {
            assert_eq!(policy.check(capability), Decision::Deny, "{capability}");
        }
    }

    #[test]
    fn safe_mode_denies_every_capability() {
        let policy = PolicyEngine::builtin(RuntimeMode::Safe);

        assert_eq!(policy.mode(), RuntimeMode::Safe);
        for capability in Capability::ALL {
            assert_eq!(policy.check(capability), Decision::Deny, "{capability}");
        }
        assert_eq!(policy.iter().count(), Capability::ALL.len());
    }

    #[test]
    fn newer_controls_are_denied_by_default() {
        let policy = PolicyEngine::builtin(RuntimeMode::Standard);
        for permission in [
            Permission::RemoteImages,
            Permission::HtmlEmail,
            Permission::AttachmentAutoOpen,
        ] {
            assert_eq!(
                policy.check_permission(permission),
                Err(crate::permission::PermissionDenied::new(permission)),
                "{permission}"
            );
        }
    }

    #[test]
    fn safe_mode_ignores_permissive_settings() {
        let permissive = SecuritySettings {
            ai_enabled: true,
            plugins_enabled: true,
            telemetry_enabled: true,
            remote_images_enabled: true,
            html_email_enabled: true,
            attachment_auto_open: true,
        };
        let policy = PolicyEngine::with_settings(RuntimeMode::Safe, permissive);
        assert_eq!(policy.settings(), SecuritySettings::default());
        for permission in [
            Permission::MailSync,
            Permission::MailSend,
            Permission::AiLocal,
            Permission::AiCloud,
            Permission::Plugins,
            Permission::Telemetry,
            Permission::RemoteImages,
            Permission::HtmlEmail,
            Permission::AttachmentAutoOpen,
        ] {
            assert!(policy.check_permission(permission).is_err(), "{permission}");
        }
    }

    #[test]
    fn standard_mode_uses_explicit_settings() {
        let settings = SecuritySettings {
            ai_enabled: true,
            ..SecuritySettings::default()
        };
        let policy = PolicyEngine::with_settings(RuntimeMode::Standard, settings);
        assert!(policy.check_permission(Permission::AiLocal).is_ok());
        assert!(policy.check_permission(Permission::AiCloud).is_ok());
        assert!(policy.check_permission(Permission::RemoteImages).is_err());
        assert!(!policy.is_permitted(Permission::AttachmentAutoOpen));
    }

    #[test]
    fn standard_mode_allows_explicit_optional_permissions() {
        let permissive = SecuritySettings {
            ai_enabled: true,
            plugins_enabled: true,
            telemetry_enabled: true,
            remote_images_enabled: true,
            html_email_enabled: true,
            attachment_auto_open: true,
        };
        let policy = PolicyEngine::with_settings(RuntimeMode::Standard, permissive);
        for permission in [
            Permission::AiLocal,
            Permission::AiCloud,
            Permission::Plugins,
            Permission::Telemetry,
            Permission::RemoteImages,
            Permission::HtmlEmail,
            Permission::AttachmentAutoOpen,
        ] {
            assert!(policy.is_permitted(permission), "{permission}");
        }
    }
}
