// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Terminal UI components, safe text rendering and read-only view models.

#![forbid(unsafe_code)]

use aethermail_core::{AppMode, AppState};
use aethermail_localization::{Locale, LocalizationError, Translator};

pub mod command_palette;
pub mod compose_view;
pub mod folder_pane;
pub mod help_overlay;
pub mod message_list;
pub mod message_viewer;
pub mod safe_text;
pub mod search_view;
pub mod status_bar;
pub mod terminal;
pub mod theme;
mod widgets;

pub use terminal::render_terminal;
pub use theme::Theme;

/// One message row in a view model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageRow {
    /// Message identifier.
    pub id: String,
    /// Subject text.
    pub subject: String,
    /// Read flag.
    pub is_read: bool,
}

/// Read-only view model built from application state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewModel {
    /// Localized application title.
    pub title: String,
    /// Localized mode name.
    pub mode: String,
    /// Message rows in state order.
    pub messages: Vec<MessageRow>,
    /// Selected index, if any.
    pub selected_index: Option<usize>,
    /// Current open message id, if any.
    pub open_message: Option<String>,
    /// Short non-sensitive status text.
    pub status: Option<String>,
    /// Whether quit was requested.
    pub quit_requested: bool,
}

/// Mode localization key.
pub const fn mode_key(mode: AppMode) -> &'static str {
    match mode {
        AppMode::Inbox => "mode.inbox",
        AppMode::Message => "mode.message",
        AppMode::Compose => "mode.compose",
        AppMode::Search => "mode.search",
        AppMode::Palette => "mode.palette",
        AppMode::Help => "mode.help",
    }
}

/// Build a localized, read-only view model from state.
pub fn build_view(state: &AppState, locale: &Locale) -> Result<ViewModel, LocalizationError> {
    let translator = Translator::new(locale.clone())?;
    let title = translator.text("app_name")?.to_owned();
    let mode = translator.text(mode_key(state.mode))?.to_owned();
    let messages = if state.messages.is_empty() {
        Vec::new()
    } else {
        state
            .messages
            .iter()
            .map(|message| MessageRow {
                id: message.id.as_str().to_owned(),
                subject: message.subject.clone(),
                is_read: message.is_read,
            })
            .collect()
    };
    Ok(ViewModel {
        title,
        mode,
        messages,
        selected_index: state.selected_index,
        open_message: state.open_message.as_ref().map(|id| id.as_str().to_owned()),
        status: state.status.map(str::to_owned),
        quit_requested: state.quit_requested,
    })
}

#[cfg(test)]
mod tests {
    use super::build_view;
    use aethermail_core::{AccountId, AppMode, AppState};
    use aethermail_localization::Locale;

    #[test]
    fn view_uses_localized_title_and_mode_and_safe_empty_state() {
        let locale = Locale::parse("en").expect("locale");
        let view = build_view(&AppState::new(vec![]), &locale).expect("view");
        assert_eq!(view.title, "AetherMail AI");
        assert_eq!(view.mode, "Inbox");
        assert!(view.messages.is_empty());
        assert_eq!(view.selected_index, None);
        assert!(!view.quit_requested);
        let _ = AccountId::new("account-1").expect("id");
        assert_eq!(AppMode::Inbox.as_str(), "inbox");
    }

    #[test]
    fn planned_locale_falls_back_to_english_mode_label() {
        let locale = Locale::parse("fr").expect("locale");
        let view = build_view(&AppState::new(vec![]), &locale).expect("view");
        assert_eq!(view.mode, "Inbox");
    }
}
