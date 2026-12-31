// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Locale identifiers, translation lookup and English fallback.
//!
//! Phase 1 ships English text only. Locale metadata prepares the architecture
//! for later translations, bidirectional text and regional formatting, but it
//! does not claim complete right-to-left (RTL) support. No non-English text is
//! fabricated here.

#![forbid(unsafe_code)]

use std::fmt;

/// Languages that the localization architecture recognises.
///
/// Only English has a translation catalog in Phase 1. The other entries are
/// planned locales that fall back to English.
pub const SUPPORTED_LANGUAGES: [&str; 9] = ["en", "es", "fr", "de", "ar", "ja", "ko", "zh", "hi"];

/// Planned locales without translations yet.
pub const PLANNED_LOCALES: [&str; 8] = ["es", "fr", "de", "ar", "ja", "ko", "zh", "hi"];

/// Text direction metadata for a locale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextDirection {
    /// Left-to-right text.
    Ltr,
    /// Right-to-left text. Layout support is not complete in Phase 1.
    Rtl,
}

/// Errors from locale parsing and translation lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalizationError {
    /// The locale tag is empty or malformed.
    InvalidLocale(String),
    /// The locale is valid but its language is not supported.
    UnknownLocale(String),
    /// The translation key does not exist in the English catalog.
    MissingKey(String),
}

impl fmt::Display for LocalizationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLocale(tag) if tag.is_empty() => {
                formatter.write_str("locale tag must not be empty")
            }
            Self::InvalidLocale(tag) => write!(formatter, "invalid locale tag: {tag}"),
            Self::UnknownLocale(tag) => write!(formatter, "unknown locale: {tag}"),
            Self::MissingKey(key) => write!(formatter, "missing translation key: {key}"),
        }
    }
}

impl std::error::Error for LocalizationError {}

/// A validated locale identifier, such as `en`, `fr` or `zh-CN`.
///
/// Parsing normalizes the language to lowercase and the optional region to
/// uppercase. The original tag is not kept.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Locale {
    language: String,
    region: Option<String>,
    tag: String,
}

impl Locale {
    /// Parse and normalize a locale tag.
    ///
    /// The tag is a two- or three-letter language code, with an optional
    /// two-letter region or three-digit region separated by `-`. For example:
    /// `en`, `en-US`, `zh-CN`, `es-419`.
    pub fn parse(tag: &str) -> Result<Self, LocalizationError> {
        let mut parts = tag.split('-');
        let language_raw = parts.next().unwrap_or("");
        if !(2..=3).contains(&language_raw.len())
            || !language_raw.bytes().all(|byte| byte.is_ascii_alphabetic())
        {
            return Err(LocalizationError::InvalidLocale(tag.to_owned()));
        }
        let language = language_raw.to_ascii_lowercase();

        let region = match parts.next() {
            Some(region_raw) if parts.next().is_none() => {
                let valid_alpha = region_raw.len() == 2
                    && region_raw.bytes().all(|byte| byte.is_ascii_alphabetic());
                let valid_digits =
                    region_raw.len() == 3 && region_raw.bytes().all(|byte| byte.is_ascii_digit());
                if !valid_alpha && !valid_digits {
                    return Err(LocalizationError::InvalidLocale(tag.to_owned()));
                }
                Some(region_raw.to_ascii_uppercase())
            }
            Some(_) => return Err(LocalizationError::InvalidLocale(tag.to_owned())),
            None => None,
        };

        let normalized = match &region {
            Some(region) => format!("{language}-{region}"),
            None => language.clone(),
        };

        Ok(Self {
            language,
            region,
            tag: normalized,
        })
    }

    /// Return the English locale (`en`).
    pub fn english() -> Self {
        Self {
            language: "en".to_owned(),
            region: None,
            tag: "en".to_owned(),
        }
    }

    /// Normalized locale tag.
    pub fn tag(&self) -> &str {
        &self.tag
    }

    /// Normalized lowercase language code.
    pub fn language(&self) -> &str {
        &self.language
    }

    /// Normalized uppercase region code, when present.
    pub fn region(&self) -> Option<&str> {
        self.region.as_deref()
    }

    /// Whether the language is in the supported locale list.
    pub fn is_supported(&self) -> bool {
        SUPPORTED_LANGUAGES.contains(&self.language.as_str())
    }

    /// Whether this locale has translations in Phase 1.
    pub fn has_translations(&self) -> bool {
        self.language == "en"
    }

    /// Text direction metadata for this locale.
    pub fn direction(&self) -> TextDirection {
        match self.language.as_str() {
            "ar" => TextDirection::Rtl,
            _ => TextDirection::Ltr,
        }
    }
}

impl fmt::Display for Locale {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.tag)
    }
}

/// Result of a translation lookup, including fallback information.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lookup {
    /// Translated text.
    pub text: &'static str,
    /// True when English text was used because the locale has no translation.
    pub used_fallback: bool,
    /// Direction metadata of the requested locale.
    pub direction: TextDirection,
}

/// Translation lookup for one validated locale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translator {
    locale: Locale,
}

impl Translator {
    /// Create a translator for a supported locale.
    ///
    /// A valid locale whose language is not supported returns
    /// [`LocalizationError::UnknownLocale`].
    pub fn new(locale: Locale) -> Result<Self, LocalizationError> {
        if !locale.is_supported() {
            return Err(LocalizationError::UnknownLocale(locale.tag().to_owned()));
        }
        Ok(Self { locale })
    }

    /// The locale used by this translator.
    pub fn locale(&self) -> &Locale {
        &self.locale
    }

    /// Look up one key and report fallback status.
    pub fn lookup(&self, key: &str) -> Result<Lookup, LocalizationError> {
        let text =
            english_text(key).ok_or_else(|| LocalizationError::MissingKey(key.to_owned()))?;
        Ok(Lookup {
            text,
            used_fallback: !self.locale.has_translations(),
            direction: self.locale.direction(),
        })
    }

    /// Return translated text for one key.
    ///
    /// Supported locales without translations return the English text.
    pub fn text(&self, key: &str) -> Result<&'static str, LocalizationError> {
        self.lookup(key).map(|lookup| lookup.text)
    }
}

/// Translate a key for a locale. Supported locales without translations fall
/// back to English.
pub fn translate(locale: &Locale, key: &str) -> Result<&'static str, LocalizationError> {
    Translator::new(locale.clone())?.text(key)
}

fn english_text(key: &str) -> Option<&'static str> {
    match key {
        "app_name" => Some("AetherMail AI"),
        "mode.inbox" => Some("Inbox"),
        "mode.message" => Some("Message"),
        "mode.compose" => Some("Compose"),
        "mode.search" => Some("Search"),
        "mode.palette" => Some("Palette"),
        "mode.help" => Some("Help"),
        "panel.folders" => Some("Folders"),
        "panel.messages" => Some("Messages"),
        "panel.viewer" => Some("Message"),
        "panel.search" => Some("Search"),
        "panel.compose" => Some("Compose"),
        "panel.palette" => Some("Command palette"),
        "panel.help" => Some("Help"),
        "folder.inbox" => Some("Inbox"),
        "folder.sent" => Some("Sent"),
        "folder.drafts" => Some("Drafts"),
        "folder.archive" => Some("Archive"),
        "focus.active" => Some("ACTIVE"),
        "error.permission_denied" => Some("Permission denied"),
        "error.storage_unavailable" => Some("Local storage is unavailable"),
        "error.search_failed" => Some("Search failed. The query was not run."),
        "error.message_load_failed" => Some("Could not load the message."),
        "error.save_failed" => Some("Could not save the draft."),
        "error.delete_failed" => Some("Could not delete the item."),
        "error.archive_failed" => Some("Could not archive the message."),
        "error.flag_failed" => Some("Could not update the message."),
        "error.folder_failed" => Some("Could not open the folder."),
        "error.compose_discard_failed" => Some("Could not discard the draft."),
        "error.preferences_failed" => Some("Could not save preferences."),
        "error.safe_mode_readonly" => Some("This action is disabled in safe mode."),
        "error.selection_required" => Some("Select an item first."),
        "error.invalid_action" => Some("That action is not available here."),
        "status.safe_mode" => Some("Safe mode"),
        "status.offline" => Some("Offline"),
        "status.storage_ready" => Some("Storage ready"),
        "status.storage_disabled" => Some("Storage disabled"),
        "status.storage_error" => Some("Storage unavailable"),
        "status.empty_folder" => Some("This folder is empty"),
        "status.draft_saved" => Some("Draft saved locally. No message was sent."),
        "status.draft_discarded" => Some("Draft discarded"),
        "status.delete_confirm" => Some("Press y to delete, n to cancel"),
        "status.discard_confirm" => Some("Press y to discard, n to keep editing"),
        "status.message_archived" => Some("Message archived locally"),
        "status.message_deleted" => Some("Message deleted locally"),
        "status.message_read" => Some("Message marked read"),
        "status.message_unread" => Some("Message marked unread"),
        "status.message_starred" => Some("Message starred"),
        "status.message_unstarred" => Some("Message unstarred"),
        "mailbox.empty" => Some("No messages"),
        "notify.info" => Some("[i]"),
        "notify.success" => Some("[OK]"),
        "notify.error" => Some("[ERR]"),
        "shortcuts.inbox" => Some("j/k l h Enter / ? gi/gs/gd/ga"),
        "shortcuts.message" => Some("j/k h r a d u * ?"),
        "shortcuts.compose" => Some("Tab Ctrl+S Esc"),
        "shortcuts.search" => Some("Enter Esc Up/Down"),
        "shortcuts.palette" => Some("type Up/Down Enter Esc"),
        "shortcuts.help" => Some("h/Esc close"),
        "shortcuts.folders" => Some("j/k Enter Tab gi/gs/gd/ga"),
        "message.unread" => Some("[U]"),
        "message.read" => Some("[ ]"),
        "message.starred" => Some("*"),
        "message.unstarred" => Some(" "),
        "message.draft" => Some("[Draft]"),
        "message.no_recipient" => Some("(no recipient)"),
        "message.no_subject" => Some("(no subject)"),
        "viewer.from" => Some("From"),
        "viewer.to" => Some("To"),
        "viewer.date" => Some("Date"),
        "viewer.attachments" => Some("Attachments (metadata only)"),
        "viewer.no_attachments" => Some("None"),
        "viewer.no_message" => Some("Select a message to read"),
        "viewer.empty_folder" => Some("No message is open"),
        "viewer.empty_body" => Some("(empty body)"),
        "viewer.bytes" => Some("bytes"),
        "viewer.scroll_hint" => Some("PageUp/PageDown to scroll"),
        "search.input_label" => Some("Search"),
        "search.placeholder" => Some("Enter words from a subject, sender or body"),
        "search.results" => Some("Results"),
        "search.empty" => Some("No messages matched"),
        "search.help" => {
            Some("Enter runs search or opens the selected result. Esc returns to Inbox.")
        }
        "search.snippet_hint" => Some("Matched text is shown between [ and ]."),
        "search.more_available" => {
            Some("More results available. Press Down on the last result to load more.")
        }
        "search.limit_reached" => Some("Result limit reached. Use a narrower search."),
        "compose.to" => Some("To"),
        "compose.subject" => Some("Subject"),
        "compose.body" => Some("Body"),
        "compose.local_only" => Some("Local draft only. AetherMail does not send messages."),
        "compose.unsaved" => Some("Unsaved changes"),
        "compose.discard_title" => Some("Discard this local draft?"),
        "compose.discard_hint" => Some("Press y to discard, n to keep editing"),
        "compose.saved_note" => Some("Draft saved locally. No message was sent."),
        "compose.empty_to" => Some("(recipient not set)"),
        "compose.empty_subject" => Some("(no subject)"),
        "compose.empty_body" => Some("(empty body)"),
        "compose.cursor" => Some("_"),
        "palette.filter" => Some("Filter"),
        "palette.no_matches" => Some("No matching commands"),
        "palette.command.search" => Some("Search messages"),
        "palette.desc.search" => Some("Find local messages with SQLite FTS5"),
        "palette.command.help" => Some("Open help"),
        "palette.desc.help" => Some("Show shortcuts for the current mode"),
        "palette.command.compose" => Some("Compose new draft"),
        "palette.desc.compose" => Some("Create a local-only draft"),
        "palette.command.quit" => Some("Quit"),
        "palette.desc.quit" => Some("Restore the terminal and exit"),
        "palette.command.ai_summary" => Some("AI summary"),
        "palette.desc.ai_summary" => Some("Summarise a message with AI"),
        "palette.command.plugins" => Some("Plugins"),
        "palette.desc.plugins" => Some("Open the plugin manager"),
        "palette.command.remote_images" => Some("Load remote images"),
        "palette.desc.remote_images" => Some("Load images from the network"),
        "palette.command.send" => Some("Send message"),
        "palette.desc.send" => Some("Deliver the draft through SMTP"),
        "palette.disabled.ai" => Some("Disabled by security policy: AI is off"),
        "palette.disabled.plugins" => Some("Disabled by security policy: plugins are off"),
        "palette.disabled.remote_images" => {
            Some("Disabled by security policy: remote images are off")
        }
        "palette.disabled.send" => Some("Not available: SMTP sending is not permitted in Phase 2"),
        "palette.disabled.storage" => Some("Local storage is not available"),
        "palette.disabled.safe_mode" => Some("Disabled in safe mode"),
        "palette.enabled" => Some("Available"),
        "palette.disabled" => Some("Disabled"),
        "palette.select_hint" => Some("Up/Down select, Enter run, Esc close"),
        "help.context" => Some("Current mode"),
        "help.close" => Some("Press h or Esc to close"),
        "help.return" => Some("Returns to the previous view"),
        "help.inbox" => Some(
            "Inbox shortcuts:\nj/k move selection\nl or Enter open selected item\nh back\n/ search\nc compose new local draft\na archive locally\nd delete locally (with confirmation)\nu toggle unread\n* toggle star\ng i Inbox, g s Sent, g d Drafts, g a Archive\nTab / Shift+Tab change pane\nCtrl+P command palette\n? help\nq quit",
        ),
        "help.folders" => Some(
            "Folder pane shortcuts:\nj/k choose folder\nEnter open selected folder\nTab / Shift+Tab change pane\ng i Inbox, g s Sent, g d Drafts, g a Archive\nEsc return",
        ),
        "help.message" => Some(
            "Message shortcuts:\nj/k next or previous message\nPageUp/PageDown scroll the body\nh or Esc back to the list\nr reply with a local draft\na archive locally\nd delete locally (with confirmation)\nu toggle unread\n* toggle star\n/ search\nCtrl+P command palette\n? help",
        ),
        "help.compose" => Some(
            "Compose shortcuts:\nType in To, Subject or Body\nTab or Enter move to the next field\nEnter adds a newline in Body\nCtrl+S save local draft\nEsc discard with confirmation\nNo message is sent",
        ),
        "help.search" => Some(
            "Search shortcuts:\nType words and press Enter\nUp/Down select a result; Down at the last result loads more\nEnter opens the result once results exist\nEsc return to Inbox\nSearch uses local SQLite FTS5 only",
        ),
        "help.palette" => Some(
            "Command palette:\nType to filter commands\nUp/Down select a command\nEnter run the selected command\nEsc close\nDisabled commands show the policy reason",
        ),
        "help.help" => Some("Help shortcuts:\nh or Esc close help and return"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Locale, LocalizationError, PLANNED_LOCALES, SUPPORTED_LANGUAGES, TextDirection, Translator,
        translate,
    };

    #[test]
    fn locale_parse_normalizes_language_and_region() {
        assert_eq!(Locale::parse("en").expect("en").tag(), "en");
        assert_eq!(Locale::parse("EN-us").expect("en-US").tag(), "en-US");
        assert_eq!(Locale::parse("zh-cn").expect("zh-CN").tag(), "zh-CN");
        assert_eq!(Locale::parse("es-419").expect("es-419").tag(), "es-419");

        let locale = Locale::parse("pt-br").expect("valid tag");
        assert_eq!(locale.language(), "pt");
        assert_eq!(locale.region(), Some("BR"));
        assert_eq!(locale.direction(), TextDirection::Ltr);
        assert!(!locale.is_supported());
    }

    #[test]
    fn every_supported_language_parses() {
        for language in SUPPORTED_LANGUAGES {
            let locale = Locale::parse(language).expect("supported locale parses");
            assert_eq!(locale.tag(), language);
            assert!(locale.is_supported());
        }
        assert_eq!(PLANNED_LOCALES.len(), SUPPORTED_LANGUAGES.len() - 1);
    }

    #[test]
    fn invalid_locale_tags_are_rejected() {
        for tag in [
            "",
            "e",
            "en_",
            "en_US",
            "-en",
            "en-",
            "en--US",
            "en-US-extra",
            "en-u",
            "en-USA",
            "12",
            "english",
            "é",
            "en-É",
            " en",
            "en ",
        ] {
            match Locale::parse(tag) {
                Err(LocalizationError::InvalidLocale(_)) => {}
                other => panic!("expected invalid locale for {tag:?}, got {other:?}"),
            }
        }
    }

    #[test]
    fn translator_rejects_unknown_languages() {
        let locale = Locale::parse("xx").expect("valid syntax");
        match Translator::new(locale.clone()) {
            Err(LocalizationError::UnknownLocale(tag)) => assert_eq!(tag, "xx"),
            other => panic!("expected unknown locale, got {other:?}"),
        }
        match translate(&locale, "app_name") {
            Err(LocalizationError::UnknownLocale(tag)) => assert_eq!(tag, "xx"),
            other => panic!("expected unknown locale, got {other:?}"),
        }
    }

    #[test]
    fn english_lookup_has_no_fallback() {
        let translator = Translator::new(Locale::english()).expect("English translator");
        let lookup = translator.lookup("mode.inbox").expect("English key");
        assert_eq!(lookup.text, "Inbox");
        assert!(!lookup.used_fallback);
        assert_eq!(lookup.direction, TextDirection::Ltr);
        assert_eq!(
            translator.text("panel.folders").expect("folders"),
            "Folders"
        );
    }

    #[test]
    fn planned_locales_fall_back_to_english_without_fabricated_text() {
        let english = Translator::new(Locale::english()).expect("English translator");
        for language in PLANNED_LOCALES {
            let locale = Locale::parse(language).expect("planned locale");
            let translator = Translator::new(locale).expect("planned translator");
            assert!(!translator.locale().has_translations());
            for key in ["app_name", "mode.inbox", "error.permission_denied"] {
                let lookup = translator.lookup(key).expect("English fallback");
                assert_eq!(lookup.text, english.text(key).expect("English key"));
                assert!(lookup.used_fallback);
            }
        }
    }

    #[test]
    fn arabic_direction_is_metadata_not_claimed_rtl_support() {
        let locale = Locale::parse("ar").expect("Arabic locale");
        assert_eq!(locale.direction(), TextDirection::Rtl);
        let translator = Translator::new(locale).expect("Arabic translator");
        let lookup = translator.lookup("mode.inbox").expect("fallback");
        assert_eq!(lookup.text, "Inbox");
        assert!(lookup.used_fallback);
        assert_eq!(lookup.direction, TextDirection::Rtl);
    }

    #[test]
    fn missing_keys_return_an_error_including_unicode_keys() {
        let translator = Translator::new(Locale::english()).expect("English translator");
        match translator.text("no.such.key") {
            Err(LocalizationError::MissingKey(key)) => assert_eq!(key, "no.such.key"),
            other => panic!("expected missing key, got {other:?}"),
        }
        for key in ["", "ключ.нет", "日本語", "emoji.🙂"] {
            match translator.lookup(key) {
                Err(LocalizationError::MissingKey(found)) => assert_eq!(found, key),
                other => panic!("expected missing key for {key:?}, got {other:?}"),
            }
        }
    }

    #[test]
    fn errors_have_readable_messages() {
        assert_eq!(
            LocalizationError::InvalidLocale(String::new()).to_string(),
            "locale tag must not be empty"
        );
        assert_eq!(
            LocalizationError::InvalidLocale("bad".to_owned()).to_string(),
            "invalid locale tag: bad"
        );
        assert_eq!(
            LocalizationError::UnknownLocale("xx".to_owned()).to_string(),
            "unknown locale: xx"
        );
        assert_eq!(
            LocalizationError::MissingKey("missing".to_owned()).to_string(),
            "missing translation key: missing"
        );
    }
}
