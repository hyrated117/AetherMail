// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Factory keybinding loading with safe-mode enforcement.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::Path;

use aethermail_keymap::{Keymap, KeymapError, Mode};
use serde::Deserialize;

/// Embedded factory keybindings. Tests check that `configs/keybindings.toml`
/// matches this file.
pub const DEFAULT_KEYBINDINGS_TOML: &str = include_str!("../../../configs/keybindings.toml");

/// Keybinding loading errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeymapLoadError {
    /// The file could not be read.
    Io(String),
    /// The TOML is malformed.
    Parse(String),
    /// The configuration refers to an unknown mode.
    UnknownMode(String),
    /// A key binding failed validation.
    Invalid(KeymapError),
}

impl fmt::Display for KeymapLoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(message) => write!(formatter, "keybindings I/O failed: {message}"),
            Self::Parse(message) => write!(formatter, "keybindings parse failed: {message}"),
            Self::UnknownMode(mode) => write!(formatter, "unknown keybinding mode: {mode}"),
            Self::Invalid(error) => write!(formatter, "invalid keybindings: {error}"),
        }
    }
}

impl std::error::Error for KeymapLoadError {}

impl From<KeymapError> for KeymapLoadError {
    fn from(error: KeymapError) -> Self {
        Self::Invalid(error)
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeybindingsFile {
    bindings: BTreeMap<String, Vec<String>>,
}

fn parse_mode(name: &str) -> Result<Mode, KeymapLoadError> {
    match name {
        "global" => Ok(Mode::Global),
        "inbox" => Ok(Mode::Inbox),
        "message" => Ok(Mode::Message),
        "compose" => Ok(Mode::Compose),
        "search" => Ok(Mode::Search),
        "palette" => Ok(Mode::Palette),
        "help" => Ok(Mode::Help),
        other => Err(KeymapLoadError::UnknownMode(other.to_owned())),
    }
}

fn keymap_from_toml(text: &str) -> Result<Keymap, KeymapLoadError> {
    let file: KeybindingsFile =
        toml::from_str(text).map_err(|error| KeymapLoadError::Parse(error.to_string()))?;
    let mut keymap = Keymap::new();
    for (mode_name, specs) in file.bindings {
        let mode = parse_mode(&mode_name)?;
        for spec in specs {
            keymap.bind_spec(mode, &spec)?;
        }
    }
    keymap.validate()?;
    Ok(keymap)
}

/// Load a validated keymap.
///
/// Safe mode ignores any supplied path and returns the factory keymap.
/// Standard mode reads the supplied path or the embedded factory file.
pub fn load_keymap(safe_mode: bool, path: Option<&Path>) -> Result<Keymap, KeymapLoadError> {
    if safe_mode {
        return Ok(Keymap::builtin());
    }
    match path {
        Some(path) => {
            let text =
                fs::read_to_string(path).map_err(|error| KeymapLoadError::Io(error.to_string()))?;
            keymap_from_toml(&text)
        }
        None => keymap_from_toml(DEFAULT_KEYBINDINGS_TOML),
    }
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_KEYBINDINGS_TOML, KeymapLoadError, load_keymap};
    use aethermail_keymap::{KeyAction, KeySequence, Lookup, Mode};
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_file(label: &str, content: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "aethermail-keymap-{label}-{}-{unique}.toml",
            std::process::id()
        ));
        fs::write(&path, content).expect("write keybindings");
        path
    }

    #[test]
    fn factory_file_loads_initial_shortcuts() {
        assert!(!DEFAULT_KEYBINDINGS_TOML.is_empty());
        let keymap = load_keymap(false, None).expect("factory keymap");
        assert_eq!(
            keymap.resolve(Mode::Inbox, &KeySequence::parse("j").expect("j sequence")),
            Lookup::Exact(KeyAction::MoveDown)
        );
        assert_eq!(
            keymap.resolve(
                Mode::Global,
                &KeySequence::parse("Ctrl+P").expect("Ctrl+P sequence")
            ),
            Lookup::Exact(KeyAction::OpenPalette)
        );
        assert_eq!(
            keymap.resolve(
                Mode::Inbox,
                &KeySequence::parse("Enter").expect("Enter sequence")
            ),
            Lookup::Exact(KeyAction::OpenMessage)
        );
        for (sequence, action) in [("l", KeyAction::OpenMessage), ("h", KeyAction::Back)] {
            assert_eq!(
                keymap.resolve(
                    Mode::Inbox,
                    &KeySequence::parse(sequence).expect("inbox sequence")
                ),
                Lookup::Exact(action)
            );
        }
        let builtin = aethermail_keymap::Keymap::builtin();
        for (mode, sequence, action) in builtin.bindings() {
            assert_eq!(keymap.resolve(mode, sequence), Lookup::Exact(action));
        }
        assert_eq!(keymap.bindings().count(), builtin.bindings().count());
    }

    #[test]
    fn safe_mode_ignores_custom_keybindings_and_rejects_bad_file_for_standard() {
        let bad = temp_file("bad", "[bindings]\ninbox = [\"Ctrl+C = Quit\"]\n");
        assert!(load_keymap(false, Some(&bad)).is_err());
        let safe = load_keymap(true, Some(&bad)).expect("safe mode ignores custom file");
        assert_eq!(
            safe.resolve(Mode::Inbox, &KeySequence::parse("j").expect("j sequence")),
            Lookup::Exact(KeyAction::MoveDown)
        );

        let unknown = temp_file("unknown", "[bindings]\nnowhere = [\"x = Quit\"]\n");
        assert!(matches!(
            load_keymap(false, Some(&unknown)),
            Err(KeymapLoadError::UnknownMode(_))
        ));
        let _ = fs::remove_file(bad);
        let _ = fs::remove_file(unknown);
    }
}
