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
        "action.move_up" => Some("Move up"),
        "action.move_down" => Some("Move down"),
        "action.open_message" => Some("Open message"),
        "action.reply" => Some("Reply"),
        "action.archive" => Some("Archive"),
        "action.delete" => Some("Delete"),
        "action.open_palette" => Some("Open command palette"),
        "action.open_help" => Some("Open help"),
        "action.quit" => Some("Quit"),
        "error.permission_denied" => Some("Permission denied"),
        "status.safe_mode" => Some("Safe mode"),
        "status.standard" => Some("Standard mode"),
        "mailbox.empty" => Some("No messages"),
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
        assert_eq!(translator.text("action.quit").expect("quit"), "Quit");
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
