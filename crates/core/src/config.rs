// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Configuration loading, validation and safe-mode enforcement.

use std::fmt;
use std::fs;
use std::path::Path;

use aethermail_localization::{Locale, Translator};
use aethermail_security::SecuritySettings;
use serde::{Deserialize, Serialize};

/// Embedded factory configuration. Tests check that `configs/default.toml`
/// matches this file.
pub const DEFAULT_CONFIG_TOML: &str = include_str!("../../../configs/default.toml");

/// UI settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UiSettings {
    /// Theme name. Safe mode always uses the factory theme.
    pub theme: String,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            theme: "default".to_owned(),
        }
    }
}

/// Localization settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LocalizationSettings {
    /// Locale tag. English fallback remains available for every locale.
    pub locale: String,
}

impl Default for LocalizationSettings {
    fn default() -> Self {
        Self {
            locale: "en".to_owned(),
        }
    }
}

/// Effective application configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ApplicationConfig {
    /// Security flags.
    pub security: SecuritySettings,
    /// UI settings.
    pub ui: UiSettings,
    /// Localization settings.
    pub localization: LocalizationSettings,
}

/// Configuration errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// The configuration file could not be read.
    Io(String),
    /// The TOML configuration is malformed.
    Parse(String),
    /// A value failed validation.
    Validation(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(message) => write!(formatter, "configuration I/O failed: {message}"),
            Self::Parse(message) => write!(formatter, "configuration parse failed: {message}"),
            Self::Validation(message) => write!(formatter, "invalid configuration: {message}"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl ApplicationConfig {
    /// Factory defaults with every optional security toggle off.
    pub fn factory() -> Self {
        Self::default()
    }

    /// Parse and validate configuration TOML.
    pub fn from_toml_str(text: &str) -> Result<Self, ConfigError> {
        let config: Self =
            toml::from_str(text).map_err(|error| ConfigError::Parse(error.to_string()))?;
        config.validate()?;
        Ok(config)
    }

    /// Load configuration.
    ///
    /// Safe mode ignores the supplied path and always returns factory defaults.
    /// Without a path, the embedded default configuration is loaded.
    pub fn load(safe_mode: bool, path: Option<&Path>) -> Result<Self, ConfigError> {
        if safe_mode {
            return Ok(Self::factory());
        }
        match path {
            Some(path) => {
                let text =
                    fs::read_to_string(path).map_err(|error| ConfigError::Io(error.to_string()))?;
                Self::from_toml_str(&text)
            }
            None => Self::from_toml_str(DEFAULT_CONFIG_TOML),
        }
    }

    /// Validate all configuration values.
    pub fn validate(&self) -> Result<(), ConfigError> {
        validate_label("ui.theme", &self.ui.theme)?;
        validate_locale(&self.localization.locale)?;
        Ok(())
    }

    /// Convert configuration into effective security settings. Safe mode
    /// always forces the safe-mode settings and ignores unsafe values.
    pub fn effective_security(&self, safe_mode: bool) -> SecuritySettings {
        if safe_mode {
            SecuritySettings::safe_mode()
        } else {
            self.security
        }
    }
}

fn validate_label(name: &str, value: &str) -> Result<(), ConfigError> {
    let valid = !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'));
    if valid {
        Ok(())
    } else {
        Err(ConfigError::Validation(format!("{name} is invalid")))
    }
}

fn validate_locale(value: &str) -> Result<(), ConfigError> {
    let locale = Locale::parse(value)
        .map_err(|_| ConfigError::Validation("localization.locale is invalid".to_owned()))?;
    Translator::new(locale)
        .map_err(|_| ConfigError::Validation("localization.locale is not supported".to_owned()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{ApplicationConfig, ConfigError};
    use aethermail_security::SecuritySettings;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_file(label: &str, content: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "aethermail-config-{label}-{}-{unique}.toml",
            std::process::id()
        ));
        fs::write(&path, content).expect("write config");
        path
    }

    #[test]
    fn default_file_matches_factory_defaults() {
        let config = ApplicationConfig::from_toml_str(super::DEFAULT_CONFIG_TOML)
            .expect("default config parses");
        assert_eq!(config, ApplicationConfig::factory());
        assert_eq!(config.security, SecuritySettings::default());
        assert!(!config.security.ai_enabled);
        assert!(!config.security.plugins_enabled);
        assert!(!config.security.telemetry_enabled);
        assert!(!config.security.remote_images_enabled);
        assert!(!config.security.html_email_enabled);
        assert!(!config.security.attachment_auto_open);
    }

    #[test]
    fn malformed_and_unknown_config_is_rejected() {
        assert!(matches!(
            ApplicationConfig::from_toml_str("not = [valid"),
            Err(ConfigError::Parse(_))
        ));
        assert!(matches!(
            ApplicationConfig::from_toml_str("[security]\nunknown = true\n"),
            Err(ConfigError::Parse(_))
        ));
        assert!(matches!(
            ApplicationConfig::from_toml_str("[ui]\ntheme = \"bad theme!\"\n"),
            Err(ConfigError::Validation(_))
        ));
        assert!(matches!(
            ApplicationConfig::from_toml_str("[localization]\nlocale = \"\"\n"),
            Err(ConfigError::Validation(_))
        ));
    }

    #[test]
    fn safe_mode_ignores_unsafe_configuration_file() {
        let unsafe_config = r#"
[security]
ai_enabled = true
plugins_enabled = true
telemetry_enabled = true
remote_images_enabled = true
html_email_enabled = true
attachment_auto_open = true

[ui]
theme = "custom-theme"

[localization]
locale = "fr"
"#;
        let path = temp_file("unsafe", unsafe_config);
        let standard = ApplicationConfig::load(false, Some(&path)).expect("standard config");
        assert!(standard.security.ai_enabled);
        assert_eq!(standard.ui.theme, "custom-theme");

        let safe = ApplicationConfig::load(true, Some(&path)).expect("safe config");
        assert_eq!(safe, ApplicationConfig::factory());
        assert_eq!(safe.security, SecuritySettings::safe_mode());
        assert_eq!(safe.ui.theme, "default");
        assert_eq!(safe.effective_security(true), SecuritySettings::safe_mode());
        let _ = fs::remove_file(path);
    }

    #[test]
    fn locale_validation_matches_localization_rules() {
        assert!(ApplicationConfig::from_toml_str("[localization]\nlocale = \"zh-CN\"\n").is_ok());
        for locale in ["e", "en_US", "not-a-locale"] {
            assert!(matches!(
                ApplicationConfig::from_toml_str(&format!(
                    "[localization]\nlocale = \"{locale}\"\n"
                )),
                Err(ConfigError::Validation(message))
                    if message == "localization.locale is invalid"
            ));
        }
        assert!(matches!(
            ApplicationConfig::from_toml_str("[localization]\nlocale = \"xx\"\n"),
            Err(ConfigError::Validation(message))
                if message == "localization.locale is not supported"
        ));
    }

    #[test]
    fn missing_config_file_is_an_explicit_error() {
        let path = std::env::temp_dir().join("aethermail-config-does-not-exist.toml");
        assert!(matches!(
            ApplicationConfig::load(false, Some(&path)),
            Err(ConfigError::Io(_))
        ));
        assert!(ApplicationConfig::load(true, Some(&path)).is_ok());
    }
}
