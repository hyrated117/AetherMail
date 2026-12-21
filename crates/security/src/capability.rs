// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Capabilities that a policy decision can allow or deny.

use std::fmt;

/// A capability that future mail, AI or plugin code must request before it acts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Capability {
    /// Read mailboxes and synchronise mail over the network.
    MailSync,
    /// Send messages through a configured mail server.
    MailSend,
    /// Send selected content to a local AI model, such as Ollama.
    AiLocal,
    /// Send selected content to a remote AI provider.
    AiCloud,
    /// Load third-party plugin code.
    Plugins,
    /// Send usage data to a remote collector.
    Telemetry,
}

impl Capability {
    /// Every capability known to the built-in policy.
    pub const ALL: [Capability; 6] = [
        Self::MailSync,
        Self::MailSend,
        Self::AiLocal,
        Self::AiCloud,
        Self::Plugins,
        Self::Telemetry,
    ];

    /// Stable identifier used in output and audit details.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MailSync => "mail.sync",
            Self::MailSend => "mail.send",
            Self::AiLocal => "ai.local",
            Self::AiCloud => "ai.cloud",
            Self::Plugins => "plugins",
            Self::Telemetry => "telemetry",
        }
    }

    /// Short explanation for policy output.
    pub const fn description(self) -> &'static str {
        match self {
            Self::MailSync => "Read mailboxes and synchronise mail over the network.",
            Self::MailSend => "Send messages through the configured mail server.",
            Self::AiLocal => "Send selected content to a local AI model, such as Ollama.",
            Self::AiCloud => "Send selected content to a remote AI provider.",
            Self::Plugins => "Load third-party plugin code.",
            Self::Telemetry => "Send usage data to a remote collector.",
        }
    }
}

impl fmt::Display for Capability {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::Capability;
    use std::collections::BTreeSet;

    #[test]
    fn identifiers_are_unique() {
        let identifiers: BTreeSet<&str> =
            Capability::ALL.iter().map(|item| item.as_str()).collect();
        assert_eq!(identifiers.len(), Capability::ALL.len());
    }
}
