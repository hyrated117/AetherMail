// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Validated, non-sensitive terminal UI preferences.

use std::collections::BTreeMap;

use aethermail_localization::{Locale, Translator};

use crate::state::FOLDERS;

/// Preference keys stored in the local `preferences` table.
pub const KEY_SELECTED_FOLDER: &str = "selected_folder";
/// Preferred locale tag.
pub const KEY_LOCALE: &str = "locale";
/// Preferred theme label.
pub const KEY_THEME: &str = "theme";
/// Last active terminal view name.
pub const KEY_LAST_VIEW: &str = "last_view";
/// Last selected local account identifier.
pub const KEY_SELECTED_ACCOUNT: &str = "selected_account";
/// Unix timestamp in seconds of the last successful key backup.
pub const KEY_KEY_BACKUP_AT: &str = "key_backup_at";

const ALLOWED_VIEWS: [&str; 6] = ["inbox", "message", "search", "compose", "palette", "help"];
const ALLOWED_THEMES: [&str; 2] = ["default", "high-contrast"];

/// Non-sensitive preferences restored on startup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserPreferences {
    /// Selected folder name (`INBOX`, `Sent`, `Drafts` or `Archive`).
    pub selected_folder: String,
    /// Locale tag.
    pub locale: String,
    /// Theme label.
    pub theme: String,
    /// Last active view name.
    pub last_view: String,
    /// Selected local account identifier, or empty when not set.
    pub selected_account: String,
    /// Unix timestamp in seconds of the last successful key backup.
    pub last_key_backup_at: Option<u64>,
}

impl Default for UserPreferences {
    fn default() -> Self {
        Self {
            selected_folder: "INBOX".to_owned(),
            locale: "en".to_owned(),
            theme: "default".to_owned(),
            last_view: "inbox".to_owned(),
            selected_account: String::new(),
            last_key_backup_at: None,
        }
    }
}

impl UserPreferences {
    /// Sanitize stored values. Invalid values fall back to safe defaults.
    /// Safe mode ignores all stored and custom values.
    pub fn from_stored(
        stored: &BTreeMap<String, String>,
        safe_mode: bool,
        config_locale: &str,
        config_theme: &str,
    ) -> Self {
        let mut preferences = Self::default();
        if safe_mode {
            return preferences;
        }

        if let Some(folder) = stored
            .get(KEY_SELECTED_FOLDER)
            .filter(|value| FOLDERS.contains(&value.as_str()))
        {
            preferences.selected_folder = folder.clone();
        }

        if let Some(locale) = stored.get(KEY_LOCALE) {
            if valid_locale(locale) {
                preferences.locale = locale.clone();
            }
        } else if valid_locale(config_locale) {
            preferences.locale = config_locale.to_owned();
        }

        if let Some(theme) = stored
            .get(KEY_THEME)
            .filter(|value| ALLOWED_THEMES.contains(&value.as_str()))
        {
            preferences.theme = theme.clone();
        } else if ALLOWED_THEMES.contains(&config_theme) {
            preferences.theme = config_theme.to_owned();
        }

        if let Some(view) = stored
            .get(KEY_LAST_VIEW)
            .filter(|value| ALLOWED_VIEWS.contains(&value.as_str()))
        {
            preferences.last_view = view.clone();
        }

        if let Some(account) = stored
            .get(KEY_SELECTED_ACCOUNT)
            .filter(|value| valid_account_id(value))
        {
            preferences.selected_account = account.clone();
        }

        preferences.last_key_backup_at = stored
            .get(KEY_KEY_BACKUP_AT)
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|timestamp| *timestamp > 0);

        preferences
    }

    /// Convert preferences to rows for the `preferences` table.
    pub fn to_map(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        map.insert(KEY_SELECTED_FOLDER.to_owned(), self.selected_folder.clone());
        map.insert(KEY_LOCALE.to_owned(), self.locale.clone());
        map.insert(KEY_THEME.to_owned(), self.theme.clone());
        map.insert(KEY_LAST_VIEW.to_owned(), self.last_view.clone());
        map.insert(
            KEY_SELECTED_ACCOUNT.to_owned(),
            self.selected_account.clone(),
        );
        if let Some(timestamp) = self.last_key_backup_at {
            map.insert(KEY_KEY_BACKUP_AT.to_owned(), timestamp.to_string());
        }
        map
    }
}

fn valid_locale(value: &str) -> bool {
    Locale::parse(value)
        .ok()
        .and_then(|locale| Translator::new(locale).ok())
        .is_some()
}

fn valid_account_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value.trim() == value
        && !value.chars().any(char::is_whitespace)
        && !value.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::{KEY_KEY_BACKUP_AT, UserPreferences, valid_account_id, valid_locale};
    use std::collections::BTreeMap;

    #[test]
    fn invalid_values_fall_back_to_defaults() {
        let mut stored = BTreeMap::new();
        stored.insert("selected_folder".to_owned(), "Unknown".to_owned());
        stored.insert("locale".to_owned(), "bad locale".to_owned());
        stored.insert("theme".to_owned(), "bad theme!".to_owned());
        stored.insert("last_view".to_owned(), "other".to_owned());
        stored.insert("selected_account".to_owned(), "bad account".to_owned());
        stored.insert(KEY_KEY_BACKUP_AT.to_owned(), "not a timestamp".to_owned());

        let preferences = UserPreferences::from_stored(&stored, false, "en", "default");
        assert_eq!(preferences, UserPreferences::default());
    }

    #[test]
    fn safe_mode_ignores_custom_preferences() {
        let mut stored = BTreeMap::new();
        stored.insert("selected_folder".to_owned(), "Archive".to_owned());
        stored.insert("locale".to_owned(), "fr".to_owned());
        stored.insert("theme".to_owned(), "high-contrast".to_owned());
        stored.insert("last_view".to_owned(), "message".to_owned());
        stored.insert("selected_account".to_owned(), "account-1".to_owned());
        stored.insert(KEY_KEY_BACKUP_AT.to_owned(), "1700000000".to_owned());

        assert_eq!(
            UserPreferences::from_stored(&stored, true, "fr", "high-contrast"),
            UserPreferences::default()
        );
    }

    #[test]
    fn valid_preferences_round_trip_and_locale_fallback_is_safe() {
        assert!(valid_locale("fr"));
        assert!(!valid_locale("xx"));
        assert!(!valid_locale(""));
        assert!(!valid_account_id("bad account"));
        assert!(valid_account_id("account-1"));

        let mut stored = BTreeMap::new();
        stored.insert("selected_folder".to_owned(), "Drafts".to_owned());
        stored.insert("locale".to_owned(), "en".to_owned());
        stored.insert("theme".to_owned(), "high-contrast".to_owned());
        stored.insert("last_view".to_owned(), "inbox".to_owned());
        stored.insert("selected_account".to_owned(), "account-1".to_owned());
        let preferences = UserPreferences::from_stored(&stored, false, "en", "default");
        assert_eq!(preferences.to_map(), stored);

        stored.insert(KEY_KEY_BACKUP_AT.to_owned(), "1700000000".to_owned());
        let preferences = UserPreferences::from_stored(&stored, false, "en", "default");
        assert_eq!(preferences.last_key_backup_at, Some(1_700_000_000));
        assert_eq!(preferences.to_map(), stored);
    }

    #[test]
    fn empty_backup_timestamp_is_treated_as_no_backup() {
        let mut stored = BTreeMap::new();
        stored.insert(KEY_KEY_BACKUP_AT.to_owned(), String::new());
        let preferences = UserPreferences::from_stored(&stored, false, "en", "default");
        assert_eq!(preferences.last_key_backup_at, None);
        assert!(!preferences.to_map().contains_key(KEY_KEY_BACKUP_AT));
    }
}
