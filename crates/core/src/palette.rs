// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Command palette command metadata shared by the dispatcher and UI.

use aethermail_localization::Translator;

use crate::state::{AppState, StorageStatus};

/// Commands shown in the command palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaletteCommand {
    /// Open search.
    Search,
    /// Open help.
    Help,
    /// Compose a new local draft.
    Compose,
    /// Quit the application.
    Quit,
    /// AI summary, disabled by policy.
    AiSummary,
    /// Plugin manager, disabled by policy.
    Plugins,
    /// Remote images, disabled by policy.
    RemoteImages,
    /// Send message, not permitted.
    Send,
}

impl PaletteCommand {
    /// Every command in display order.
    pub const ALL: [Self; 8] = [
        Self::Search,
        Self::Help,
        Self::Compose,
        Self::Quit,
        Self::AiSummary,
        Self::Plugins,
        Self::RemoteImages,
        Self::Send,
    ];

    /// Localization key for the command name.
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Search => "palette.command.search",
            Self::Help => "palette.command.help",
            Self::Compose => "palette.command.compose",
            Self::Quit => "palette.command.quit",
            Self::AiSummary => "palette.command.ai_summary",
            Self::Plugins => "palette.command.plugins",
            Self::RemoteImages => "palette.command.remote_images",
            Self::Send => "palette.command.send",
        }
    }

    /// Localization key for the command description.
    pub const fn description_key(self) -> &'static str {
        match self {
            Self::Search => "palette.desc.search",
            Self::Help => "palette.desc.help",
            Self::Compose => "palette.desc.compose",
            Self::Quit => "palette.desc.quit",
            Self::AiSummary => "palette.desc.ai_summary",
            Self::Plugins => "palette.desc.plugins",
            Self::RemoteImages => "palette.desc.remote_images",
            Self::Send => "palette.desc.send",
        }
    }

    /// Reason key when the command is disabled, or `None` when enabled.
    pub fn disabled_reason(self, state: &AppState) -> Option<&'static str> {
        match self {
            Self::Help | Self::Quit => None,
            Self::Search | Self::Compose => {
                if state.safe_mode {
                    Some("palette.disabled.safe_mode")
                } else if state.storage_status != StorageStatus::Available {
                    Some("palette.disabled.storage")
                } else {
                    None
                }
            }
            Self::AiSummary => Some("palette.disabled.ai"),
            Self::Plugins => Some("palette.disabled.plugins"),
            Self::RemoteImages => Some("palette.disabled.remote_images"),
            Self::Send => Some("palette.disabled.send"),
        }
    }
}

/// Filter commands using localized names and descriptions.
pub fn filtered_commands(filter: &str, translator: &Translator) -> Vec<PaletteCommand> {
    let needle = filter.trim().to_lowercase();
    PaletteCommand::ALL
        .into_iter()
        .filter(|command| {
            if needle.is_empty() {
                return true;
            }
            let label = translator.text(command.label_key()).unwrap_or("");
            let description = translator.text(command.description_key()).unwrap_or("");
            label.to_lowercase().contains(&needle) || description.to_lowercase().contains(&needle)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{PaletteCommand, filtered_commands};
    use crate::state::{AppState, StorageStatus};
    use aethermail_localization::{Locale, Translator};

    #[test]
    fn disabled_commands_have_explicit_reasons() {
        let state = AppState::new(vec![]);
        assert_eq!(
            PaletteCommand::AiSummary.disabled_reason(&state),
            Some("palette.disabled.ai")
        );
        assert_eq!(
            PaletteCommand::Send.disabled_reason(&state),
            Some("palette.disabled.send")
        );
        assert_eq!(PaletteCommand::Help.disabled_reason(&state), None);

        let mut safe = state.clone();
        safe.safe_mode = true;
        assert_eq!(
            PaletteCommand::Search.disabled_reason(&safe),
            Some("palette.disabled.safe_mode")
        );

        let mut unavailable = state;
        unavailable.storage_status = StorageStatus::Unavailable;
        assert_eq!(
            PaletteCommand::Compose.disabled_reason(&unavailable),
            Some("palette.disabled.storage")
        );
    }

    #[test]
    fn filter_matches_labels_and_descriptions() {
        let translator = Translator::new(Locale::english()).expect("translator");
        assert_eq!(
            filtered_commands("search", &translator),
            vec![PaletteCommand::Search]
        );
        assert!(filtered_commands("zzzz", &translator).is_empty());
        assert_eq!(
            filtered_commands("", &translator).len(),
            PaletteCommand::ALL.len()
        );
    }
}
