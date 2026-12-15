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
    decisions: BTreeMap<Capability, Decision>,
}

impl PolicyEngine {
    /// Build the built-in policy for the selected runtime mode.
    ///
    /// Standard mode allows the core mail capabilities only. Local AI, remote
    /// AI, plugins and telemetry are denied by default until consent and safety
    /// controls exist. Safe mode denies all.
    pub fn builtin(mode: RuntimeMode) -> Self {
        let mut decisions = BTreeMap::new();

        for capability in Capability::ALL {
            let decision = match mode {
                RuntimeMode::Safe => Decision::Deny,
                RuntimeMode::Standard => match capability {
                    Capability::MailSync | Capability::MailSend => Decision::Allow,
                    Capability::AiLocal
                    | Capability::AiCloud
                    | Capability::Plugins
                    | Capability::Telemetry => Decision::Deny,
                },
            };
            decisions.insert(capability, decision);
        }

        Self { mode, decisions }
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

#[cfg(test)]
mod tests {
    use super::{Decision, PolicyEngine, RuntimeMode};
    use crate::capability::Capability;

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
}
