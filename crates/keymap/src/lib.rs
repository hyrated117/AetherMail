// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Mode-scoped keybindings for AetherMail AI.
//!
//! Key specs are parsed into [`KeyStroke`] values and multi-key sequences into
//! [`KeySequence`] values. A sequence is never split into individual
//! characters. Binding validation uses a trie so duplicate bindings and prefix
//! conflicts are rejected before a keymap is used.
//!
//! Safe mode recovery controls are reserved and cannot be rebound.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

/// Maximum number of strokes in one key sequence.
pub const MAX_SEQUENCE_KEYS: usize = 4;

/// Modifier keys for one [`KeyStroke`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Modifiers {
    /// Control modifier.
    pub ctrl: bool,
    /// Alt modifier.
    pub alt: bool,
    /// Shift modifier.
    pub shift: bool,
}

impl Modifiers {
    /// Create modifiers from explicit flags.
    pub const fn new(ctrl: bool, alt: bool, shift: bool) -> Self {
        Self { ctrl, alt, shift }
    }

    /// Return true when no modifier is set.
    pub const fn is_none(self) -> bool {
        !self.ctrl && !self.alt && !self.shift
    }
}

/// Parsed key code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyCode {
    /// A single Unicode character.
    Char(char),
    /// Enter or Return.
    Enter,
    /// Escape.
    Escape,
    /// Tab.
    Tab,
    /// Backspace.
    Backspace,
    /// Space bar.
    Space,
    /// Up arrow.
    Up,
    /// Down arrow.
    Down,
    /// Left arrow.
    Left,
    /// Right arrow.
    Right,
}

impl KeyCode {
    fn name(self) -> String {
        match self {
            Self::Char(character) => character.to_string(),
            Self::Enter => "Enter".to_owned(),
            Self::Escape => "Esc".to_owned(),
            Self::Tab => "Tab".to_owned(),
            Self::Backspace => "Backspace".to_owned(),
            Self::Space => "Space".to_owned(),
            Self::Up => "Up".to_owned(),
            Self::Down => "Down".to_owned(),
            Self::Left => "Left".to_owned(),
            Self::Right => "Right".to_owned(),
        }
    }
}

/// One parsed key stroke with modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeyStroke {
    /// Key code.
    pub code: KeyCode,
    /// Modifiers held with the key.
    pub modifiers: Modifiers,
}

impl KeyStroke {
    /// Create a key stroke from a key code and modifiers.
    pub const fn new(code: KeyCode, modifiers: Modifiers) -> Self {
        Self { code, modifiers }
    }

    /// Parse one key definition such as `j`, `?`, `Enter` or `Ctrl+P`.
    ///
    /// Modifier names are case-insensitive. An alphabetic key is normalized
    /// to lowercase unless `Shift` is held.
    pub fn parse(input: &str) -> Result<Self, KeymapError> {
        if input.trim().is_empty() {
            return Err(KeymapError::EmptyKeyDefinition);
        }
        if input.trim() != input || input.chars().any(char::is_whitespace) {
            return Err(KeymapError::InvalidKeyDefinition(input.to_owned()));
        }

        let mut rest = input;
        let mut modifiers = Modifiers::default();
        loop {
            if let Some(after) = strip_modifier(rest, "ctrl") {
                if modifiers.ctrl {
                    return Err(KeymapError::DuplicateModifier("Ctrl"));
                }
                modifiers.ctrl = true;
                rest = after;
            } else if let Some(after) = strip_modifier(rest, "alt") {
                if modifiers.alt {
                    return Err(KeymapError::DuplicateModifier("Alt"));
                }
                modifiers.alt = true;
                rest = after;
            } else if let Some(after) = strip_modifier(rest, "shift") {
                if modifiers.shift {
                    return Err(KeymapError::DuplicateModifier("Shift"));
                }
                modifiers.shift = true;
                rest = after;
            } else {
                break;
            }
            if rest.is_empty() {
                return Err(KeymapError::InvalidKeyDefinition(input.to_owned()));
            }
        }

        if rest.is_empty() {
            return Err(KeymapError::InvalidKeyDefinition(input.to_owned()));
        }

        let mut characters = rest.chars();
        let first = characters
            .next()
            .expect("non-empty key name has a character");
        if characters.next().is_none() {
            if first.is_whitespace() || first.is_control() {
                return Err(KeymapError::InvalidKeyDefinition(input.to_owned()));
            }
            let mapped: Vec<char> = if first.is_alphabetic() {
                if modifiers.shift {
                    first.to_uppercase().collect()
                } else {
                    first.to_lowercase().collect()
                }
            } else {
                vec![first]
            };
            if mapped.len() != 1 {
                return Err(KeymapError::InvalidKeyDefinition(input.to_owned()));
            }
            return Ok(Self::new(KeyCode::Char(mapped[0]), modifiers));
        }

        let code = match rest.to_ascii_lowercase().as_str() {
            "enter" | "return" => KeyCode::Enter,
            "esc" | "escape" => KeyCode::Escape,
            "tab" => KeyCode::Tab,
            "backspace" => KeyCode::Backspace,
            "space" => KeyCode::Space,
            "up" => KeyCode::Up,
            "down" => KeyCode::Down,
            "left" => KeyCode::Left,
            "right" => KeyCode::Right,
            _ => return Err(KeymapError::UnknownKeyName(rest.to_owned())),
        };

        Ok(Self::new(code, modifiers))
    }
}

impl fmt::Display for KeyStroke {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.modifiers.ctrl {
            formatter.write_str("Ctrl+")?;
        }
        if self.modifiers.alt {
            formatter.write_str("Alt+")?;
        }
        if self.modifiers.shift {
            formatter.write_str("Shift+")?;
        }
        formatter.write_str(&self.code.name())
    }
}

fn strip_modifier<'a>(rest: &'a str, name: &str) -> Option<&'a str> {
    let bytes = rest.as_bytes();
    let name_bytes = name.as_bytes();
    if bytes.len() > name_bytes.len()
        && bytes[..name_bytes.len()].eq_ignore_ascii_case(name_bytes)
        && bytes[name_bytes.len()] == b'+'
    {
        Some(&rest[name_bytes.len() + 1..])
    } else {
        None
    }
}

/// Parsed sequence of one or more key strokes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySequence(Vec<KeyStroke>);

impl KeySequence {
    /// Build a sequence from parsed key strokes.
    pub fn new(strokes: Vec<KeyStroke>) -> Result<Self, KeymapError> {
        if strokes.is_empty() {
            return Err(KeymapError::EmptySequence);
        }
        if strokes.len() > MAX_SEQUENCE_KEYS {
            return Err(KeymapError::SequenceTooLong {
                max: MAX_SEQUENCE_KEYS,
            });
        }
        Ok(Self(strokes))
    }

    /// Parse a whitespace-separated key sequence such as `g g` or `Ctrl+P`.
    pub fn parse(input: &str) -> Result<Self, KeymapError> {
        if input.trim().is_empty() {
            return Err(KeymapError::EmptySequence);
        }
        let parts: Vec<&str> = input.split_whitespace().collect();
        if parts.len() > MAX_SEQUENCE_KEYS {
            return Err(KeymapError::SequenceTooLong {
                max: MAX_SEQUENCE_KEYS,
            });
        }
        let mut strokes = Vec::with_capacity(parts.len());
        for part in parts {
            strokes.push(KeyStroke::parse(part)?);
        }
        Ok(Self(strokes))
    }

    /// Borrow the parsed strokes.
    pub fn strokes(&self) -> &[KeyStroke] {
        &self.0
    }

    /// Number of strokes in the sequence.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// A valid sequence always has at least one stroke.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Return true when `self` is a proper prefix of `other`.
    pub fn is_prefix_of(&self, other: &Self) -> bool {
        self.0.len() < other.0.len() && other.0.starts_with(&self.0)
    }
}

impl fmt::Display for KeySequence {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, stroke) in self.0.iter().enumerate() {
            if index > 0 {
                formatter.write_str(" ")?;
            }
            write!(formatter, "{stroke}")?;
        }
        Ok(())
    }
}

/// Application modes that can hold their own bindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Mode {
    /// Bindings that apply to every mode.
    Global,
    /// Inbox list mode.
    Inbox,
    /// One open message.
    Message,
    /// Message composer.
    Compose,
    /// Search view.
    Search,
    /// Command palette.
    Palette,
    /// Help view.
    Help,
}

impl Mode {
    /// Every mode known to the keymap.
    pub const ALL: [Mode; 7] = [
        Self::Global,
        Self::Inbox,
        Self::Message,
        Self::Compose,
        Self::Search,
        Self::Palette,
        Self::Help,
    ];
}

impl fmt::Display for Mode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Global => "global",
            Self::Inbox => "inbox",
            Self::Message => "message",
            Self::Compose => "compose",
            Self::Search => "search",
            Self::Palette => "palette",
            Self::Help => "help",
        })
    }
}

/// Action produced by a binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyAction {
    /// Move selection up.
    MoveUp,
    /// Move selection down.
    MoveDown,
    /// Open the selected message.
    OpenMessage,
    /// Reply to the open message.
    Reply,
    /// Archive the selected message.
    Archive,
    /// Delete the selected message.
    Delete,
    /// Open the command palette.
    OpenPalette,
    /// Open help.
    OpenHelp,
    /// Quit the application.
    Quit,
    /// Go back or close the current overlay.
    Back,
    /// Focus the next pane.
    NextPane,
    /// Focus the previous pane.
    PreviousPane,
    /// Open search.
    Search,
    /// Toggle unread status.
    ToggleUnread,
    /// Toggle star status.
    ToggleStar,
    /// Start a new local draft.
    Compose,
    /// Save the local draft.
    /// Switch to the Inbox folder.
    OpenInbox,
    /// Switch to the Sent folder.
    OpenSent,
    /// Switch to the Drafts folder.
    OpenDrafts,
    /// Switch to the Archive folder.
    OpenArchive,
}

impl KeyAction {
    /// Stable action name used in configuration files.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MoveUp => "MoveUp",
            Self::MoveDown => "MoveDown",
            Self::OpenMessage => "OpenMessage",
            Self::Reply => "Reply",
            Self::Archive => "Archive",
            Self::Delete => "Delete",
            Self::OpenPalette => "OpenPalette",
            Self::OpenHelp => "OpenHelp",
            Self::Quit => "Quit",
            Self::Back => "Back",
            Self::NextPane => "NextPane",
            Self::PreviousPane => "PreviousPane",
            Self::Search => "Search",
            Self::ToggleUnread => "ToggleUnread",
            Self::ToggleStar => "ToggleStar",
            Self::Compose => "Compose",
            Self::OpenInbox => "OpenInbox",
            Self::OpenSent => "OpenSent",
            Self::OpenDrafts => "OpenDrafts",
            Self::OpenArchive => "OpenArchive",
        }
    }
}

impl FromStr for KeyAction {
    type Err = KeymapError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        match input {
            "MoveUp" => Ok(Self::MoveUp),
            "MoveDown" => Ok(Self::MoveDown),
            "OpenMessage" => Ok(Self::OpenMessage),
            "Reply" => Ok(Self::Reply),
            "Archive" => Ok(Self::Archive),
            "Delete" => Ok(Self::Delete),
            "OpenPalette" => Ok(Self::OpenPalette),
            "OpenHelp" => Ok(Self::OpenHelp),
            "Quit" => Ok(Self::Quit),
            "Back" => Ok(Self::Back),
            "NextPane" => Ok(Self::NextPane),
            "PreviousPane" => Ok(Self::PreviousPane),
            "Search" => Ok(Self::Search),
            "ToggleUnread" => Ok(Self::ToggleUnread),
            "ToggleStar" => Ok(Self::ToggleStar),
            "Compose" => Ok(Self::Compose),
            "OpenInbox" => Ok(Self::OpenInbox),
            "OpenSent" => Ok(Self::OpenSent),
            "OpenDrafts" => Ok(Self::OpenDrafts),
            "OpenArchive" => Ok(Self::OpenArchive),
            _ => Err(KeymapError::UnknownAction(input.to_owned())),
        }
    }
}

/// Explicit keymap validation and lookup errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeymapError {
    /// One key definition was empty.
    EmptyKeyDefinition,
    /// A key definition was malformed.
    InvalidKeyDefinition(String),
    /// An unknown key name was used.
    UnknownKeyName(String),
    /// A modifier was specified more than once.
    DuplicateModifier(&'static str),
    /// A sequence had no key strokes.
    EmptySequence,
    /// A sequence had too many key strokes.
    SequenceTooLong {
        /// Maximum accepted count.
        max: usize,
    },
    /// An unknown action name was used.
    UnknownAction(String),
    /// The same sequence is bound twice in one scope.
    DuplicateBinding {
        /// Scope of the second binding.
        mode: Mode,
        /// Conflicting sequence.
        sequence: KeySequence,
    },
    /// One sequence is a prefix of another in the same effective scope.
    PrefixConflict {
        /// Scope being validated.
        mode: Mode,
        /// Existing sequence.
        first: KeySequence,
        /// New sequence that conflicts.
        second: KeySequence,
    },
    /// A child scope tried to replace an inherited binding without explicit intent.
    ImplicitOverride {
        /// Scope of the child binding.
        mode: Mode,
        /// Sequence that would be overridden.
        sequence: KeySequence,
    },
    /// A reserved recovery sequence was bound or overridden.
    ReservedKey {
        /// Rejected sequence.
        sequence: KeySequence,
    },
    /// A scope has invalid inheritance.
    InvalidInheritance(&'static str),
    /// Parent links form a cycle.
    InheritanceCycle {
        /// Mode whose parent chain contains a cycle.
        mode: Mode,
    },
}

impl fmt::Display for KeymapError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyKeyDefinition => formatter.write_str("key definition must not be empty"),
            Self::InvalidKeyDefinition(value) => {
                write!(formatter, "invalid key definition: {value}")
            }
            Self::UnknownKeyName(value) => write!(formatter, "unknown key name: {value}"),
            Self::DuplicateModifier(name) => write!(formatter, "duplicate modifier: {name}"),
            Self::EmptySequence => formatter.write_str("key sequence must not be empty"),
            Self::SequenceTooLong { max } => {
                write!(formatter, "key sequence must have at most {max} keys")
            }
            Self::UnknownAction(value) => write!(formatter, "unknown key action: {value}"),
            Self::DuplicateBinding { mode, sequence } => {
                write!(formatter, "duplicate binding in {mode}: {sequence}")
            }
            Self::PrefixConflict {
                mode,
                first,
                second,
            } => {
                write!(formatter, "prefix conflict in {mode}: {first} and {second}")
            }
            Self::ImplicitOverride { mode, sequence } => {
                write!(
                    formatter,
                    "implicit override of inherited binding in {mode}: {sequence}"
                )
            }
            Self::ReservedKey { sequence } => {
                write!(formatter, "reserved key cannot be bound: {sequence}")
            }
            Self::InvalidInheritance(reason) => write!(formatter, "invalid inheritance: {reason}"),
            Self::InheritanceCycle { mode } => {
                write!(formatter, "inheritance cycle in mode {mode}")
            }
        }
    }
}

impl std::error::Error for KeymapError {}

/// Result of looking up a key sequence in one mode's effective trie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lookup {
    /// The sequence resolves to one action.
    Exact(KeyAction),
    /// The sequence is a prefix of at least one longer binding.
    Incomplete,
    /// The sequence matches no binding.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Binding {
    mode: Mode,
    sequence: KeySequence,
    action: KeyAction,
    override_inherited: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct TrieNode {
    action: Option<KeyAction>,
    children: BTreeMap<KeyStroke, TrieNode>,
}

impl TrieNode {
    fn insert(&mut self, sequence: &KeySequence, action: KeyAction) {
        let mut node = self;
        for stroke in sequence.strokes() {
            node = node.children.entry(*stroke).or_default();
        }
        node.action = Some(action);
    }

    fn lookup(&self, sequence: &KeySequence) -> Lookup {
        let mut node = self;
        for stroke in sequence.strokes() {
            match node.children.get(stroke) {
                Some(child) => node = child,
                None => return Lookup::Unknown,
            }
        }
        match node.action {
            Some(action) => Lookup::Exact(action),
            None if !node.children.is_empty() => Lookup::Incomplete,
            None => Lookup::Unknown,
        }
    }
}

/// Mode-scoped keymap with inheritance and trie validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keymap {
    parents: BTreeMap<Mode, Option<Mode>>,
    bindings: Vec<Binding>,
}

impl Default for Keymap {
    fn default() -> Self {
        Self::new()
    }
}

impl Keymap {
    /// Create an empty keymap. Every non-global mode inherits `Global` by default.
    pub fn new() -> Self {
        let mut parents = BTreeMap::new();
        for mode in Mode::ALL {
            let parent = if mode == Mode::Global {
                None
            } else {
                Some(Mode::Global)
            };
            parents.insert(mode, parent);
        }
        Self {
            parents,
            bindings: Vec::new(),
        }
    }

    /// Factory keymap with the initial Phase 1 shortcuts.
    pub fn builtin() -> Self {
        let mut keymap = Self::new();
        let bindings = [
            (Mode::Global, "Ctrl+P", "OpenPalette"),
            (Mode::Global, "?", "OpenHelp"),
            (Mode::Global, "q", "Quit"),
            (Mode::Global, "Tab", "NextPane"),
            (Mode::Global, "Shift+Tab", "PreviousPane"),
            (Mode::Global, "Esc", "Back"),
            (Mode::Inbox, "j", "MoveDown"),
            (Mode::Inbox, "k", "MoveUp"),
            (Mode::Inbox, "l", "OpenMessage"),
            (Mode::Inbox, "h", "Back"),
            (Mode::Inbox, "Enter", "OpenMessage"),
            (Mode::Inbox, "/", "Search"),
            (Mode::Inbox, "c", "Compose"),
            (Mode::Inbox, "a", "Archive"),
            (Mode::Inbox, "d", "Delete"),
            (Mode::Inbox, "u", "ToggleUnread"),
            (Mode::Inbox, "*", "ToggleStar"),
            (Mode::Inbox, "g i", "OpenInbox"),
            (Mode::Inbox, "g s", "OpenSent"),
            (Mode::Inbox, "g d", "OpenDrafts"),
            (Mode::Inbox, "g a", "OpenArchive"),
            (Mode::Message, "j", "MoveDown"),
            (Mode::Message, "k", "MoveUp"),
            (Mode::Message, "h", "Back"),
            (Mode::Message, "r", "Reply"),
            (Mode::Message, "a", "Archive"),
            (Mode::Message, "d", "Delete"),
            (Mode::Message, "u", "ToggleUnread"),
            (Mode::Message, "*", "ToggleStar"),
            (Mode::Message, "/", "Search"),
            (Mode::Help, "h", "Back"),
        ];
        for (mode, keys, action) in bindings {
            let sequence = KeySequence::parse(keys).expect("builtin sequence is valid");
            let action = KeyAction::from_str(action).expect("builtin action is valid");
            keymap
                .bind(mode, sequence, action)
                .expect("builtin bindings are valid");
        }
        keymap
    }

    /// Return the configured parent scope of a mode.
    pub fn parent(&self, mode: Mode) -> Option<Mode> {
        self.parents.get(&mode).copied().flatten()
    }

    /// Set a parent scope. Pass `None` to detach a non-global scope.
    pub fn set_parent(&mut self, mode: Mode, parent: Option<Mode>) -> Result<(), KeymapError> {
        if mode == Mode::Global {
            return if parent.is_none() {
                Ok(())
            } else {
                Err(KeymapError::InvalidInheritance(
                    "global mode cannot inherit another mode",
                ))
            };
        }
        if parent == Some(mode) {
            return Err(KeymapError::InvalidInheritance(
                "a mode cannot inherit from itself",
            ));
        }
        let previous = self.parents.insert(mode, parent);
        match self.validate() {
            Ok(()) => Ok(()),
            Err(error) => {
                self.parents.insert(mode, previous.flatten());
                Err(error)
            }
        }
    }

    /// Add a binding in one scope. Overriding an inherited sequence needs
    /// [`Keymap::bind_override`].
    pub fn bind(
        &mut self,
        mode: Mode,
        sequence: KeySequence,
        action: KeyAction,
    ) -> Result<(), KeymapError> {
        self.add_binding(mode, sequence, action, false)
    }

    /// Add a binding and explicitly override an inherited sequence if one exists.
    pub fn bind_override(
        &mut self,
        mode: Mode,
        sequence: KeySequence,
        action: KeyAction,
    ) -> Result<(), KeymapError> {
        self.add_binding(mode, sequence, action, true)
    }

    /// Parse and add one binding in the form `keys = Action`.
    pub fn bind_spec(&mut self, mode: Mode, spec: &str) -> Result<(), KeymapError> {
        let (keys, action) = parse_binding_spec(spec)?;
        self.bind(mode, keys, action)
    }

    /// Validate inheritance, reserved keys, duplicates and prefix conflicts.
    pub fn validate(&self) -> Result<(), KeymapError> {
        self.validate_inheritance()?;
        for mode in Mode::ALL {
            let _trie = self.build_trie(mode)?;
        }
        Ok(())
    }

    /// Resolve a sequence in one mode's effective trie.
    pub fn resolve(&self, mode: Mode, sequence: &KeySequence) -> Lookup {
        match self.build_trie(mode) {
            Ok(trie) => trie.lookup(sequence),
            Err(_) => Lookup::Unknown,
        }
    }

    /// Borrow all bindings in insertion order.
    pub fn bindings(&self) -> impl Iterator<Item = (Mode, &KeySequence, KeyAction)> + '_ {
        self.bindings
            .iter()
            .map(|binding| (binding.mode, &binding.sequence, binding.action))
    }

    fn add_binding(
        &mut self,
        mode: Mode,
        sequence: KeySequence,
        action: KeyAction,
        override_inherited: bool,
    ) -> Result<(), KeymapError> {
        if is_reserved_prefix(&sequence) {
            return Err(KeymapError::ReservedKey { sequence });
        }
        self.bindings.push(Binding {
            mode,
            sequence,
            action,
            override_inherited,
        });
        match self.validate() {
            Ok(()) => Ok(()),
            Err(error) => {
                self.bindings.pop();
                Err(error)
            }
        }
    }

    fn validate_inheritance(&self) -> Result<(), KeymapError> {
        if self.parent(Mode::Global).is_some() {
            return Err(KeymapError::InvalidInheritance(
                "global mode cannot inherit another mode",
            ));
        }
        for mode in Mode::ALL {
            let mut seen = BTreeSet::new();
            let mut current = Some(mode);
            while let Some(scope) = current {
                if !seen.insert(scope) {
                    return Err(KeymapError::InheritanceCycle { mode });
                }
                if scope == Mode::Global {
                    break;
                }
                current = self.parent(scope);
            }
        }
        Ok(())
    }

    fn ancestor_chain(&self, mode: Mode) -> Vec<Mode> {
        let mut chain = Vec::new();
        let mut current = Some(mode);
        while let Some(scope) = current {
            chain.push(scope);
            if scope == Mode::Global {
                break;
            }
            current = self.parent(scope);
        }
        chain.reverse();
        chain
    }

    fn build_trie(&self, mode: Mode) -> Result<TrieNode, KeymapError> {
        let mut effective: BTreeMap<KeySequence, KeyAction> = BTreeMap::new();

        for scope in self.ancestor_chain(mode) {
            let mut seen_in_scope = BTreeSet::new();
            for binding in self.bindings.iter().filter(|binding| binding.mode == scope) {
                if is_reserved_prefix(&binding.sequence) {
                    return Err(KeymapError::ReservedKey {
                        sequence: binding.sequence.clone(),
                    });
                }
                if !seen_in_scope.insert(binding.sequence.clone()) {
                    return Err(KeymapError::DuplicateBinding {
                        mode: scope,
                        sequence: binding.sequence.clone(),
                    });
                }

                if effective.contains_key(&binding.sequence) && !binding.override_inherited {
                    return Err(KeymapError::ImplicitOverride {
                        mode: scope,
                        sequence: binding.sequence.clone(),
                    });
                }

                if let Some(existing) = effective.keys().find(|existing| {
                    *existing != &binding.sequence
                        && (existing.is_prefix_of(&binding.sequence)
                            || binding.sequence.is_prefix_of(existing))
                }) {
                    return Err(KeymapError::PrefixConflict {
                        mode: scope,
                        first: existing.clone(),
                        second: binding.sequence.clone(),
                    });
                }

                effective.insert(binding.sequence.clone(), binding.action);
            }
        }

        let mut trie = TrieNode::default();
        for (sequence, action) in &effective {
            trie.insert(sequence, *action);
        }
        Ok(trie)
    }
}

/// Parse one `keys = Action` definition.
pub fn parse_binding_spec(spec: &str) -> Result<(KeySequence, KeyAction), KeymapError> {
    let (keys, action) = spec
        .split_once('=')
        .ok_or_else(|| KeymapError::InvalidKeyDefinition(spec.to_owned()))?;
    let sequence = KeySequence::parse(keys.trim())?;
    if action.trim().is_empty() {
        return Err(KeymapError::InvalidKeyDefinition(spec.to_owned()));
    }
    let action = KeyAction::from_str(action.trim())?;
    Ok((sequence, action))
}

/// Reserved recovery controls that no binding may use or shadow.
pub fn reserved_sequences() -> Vec<KeySequence> {
    vec![
        KeySequence(vec![KeyStroke::new(
            KeyCode::Char('c'),
            Modifiers::new(true, false, false),
        )]),
        KeySequence(vec![KeyStroke::new(
            KeyCode::Escape,
            Modifiers::new(true, true, false),
        )]),
    ]
}

fn is_reserved_prefix(sequence: &KeySequence) -> bool {
    reserved_sequences()
        .iter()
        .any(|reserved| reserved == sequence || reserved.is_prefix_of(sequence))
}

#[cfg(test)]
mod tests {
    use super::{
        KeyAction, KeyCode, KeySequence, KeyStroke, Keymap, KeymapError, Lookup, MAX_SEQUENCE_KEYS,
        Mode, Modifiers, parse_binding_spec, reserved_sequences,
    };

    fn seq(text: &str) -> KeySequence {
        KeySequence::parse(text).expect("valid key sequence")
    }

    #[test]
    fn parses_strokes_and_multi_key_sequences() {
        assert_eq!(
            KeyStroke::parse("j"),
            Ok(KeyStroke::new(KeyCode::Char('j'), Modifiers::default()))
        );
        assert_eq!(
            KeyStroke::parse("Ctrl+P"),
            Ok(KeyStroke::new(
                KeyCode::Char('p'),
                Modifiers::new(true, false, false)
            ))
        );
        assert_eq!(
            KeyStroke::parse("Shift+J"),
            Ok(KeyStroke::new(
                KeyCode::Char('J'),
                Modifiers::new(false, false, true)
            ))
        );
        assert_eq!(
            KeyStroke::parse("enter"),
            Ok(KeyStroke::new(KeyCode::Enter, Modifiers::default()))
        );
        assert_eq!(
            KeyStroke::parse("?"),
            Ok(KeyStroke::new(KeyCode::Char('?'), Modifiers::default()))
        );

        let sequence = seq("g g");
        assert_eq!(sequence.len(), 2);
        assert_eq!(sequence.to_string(), "g g");
        assert_eq!(sequence.strokes()[0].code, KeyCode::Char('g'));
        assert_eq!(sequence.strokes()[1].code, KeyCode::Char('g'));
        assert_eq!(
            seq("Ctrl+P"),
            KeySequence::new(vec![KeyStroke::parse("ctrl+p").expect("stroke")]).expect("sequence")
        );
    }

    #[test]
    fn rejects_empty_sequences_and_malformed_key_definitions() {
        assert_eq!(KeySequence::parse(""), Err(KeymapError::EmptySequence));
        assert_eq!(
            KeySequence::parse("   \t "),
            Err(KeymapError::EmptySequence)
        );
        assert_eq!(
            KeySequence::new(Vec::new()),
            Err(KeymapError::EmptySequence)
        );
        assert_eq!(KeyStroke::parse(""), Err(KeymapError::EmptyKeyDefinition));
        assert!(matches!(
            KeyStroke::parse("Ctrl+"),
            Err(KeymapError::InvalidKeyDefinition(_))
        ));
        assert!(matches!(
            KeyStroke::parse("+P"),
            Err(KeymapError::UnknownKeyName(_))
        ));
        assert!(matches!(
            KeyStroke::parse("Ctrl+Shift"),
            Err(KeymapError::UnknownKeyName(_))
        ));
        assert_eq!(
            KeyStroke::parse("Ctrl+Ctrl+P"),
            Err(KeymapError::DuplicateModifier("Ctrl"))
        );
        assert!(matches!(
            KeyStroke::parse("F13"),
            Err(KeymapError::UnknownKeyName(_))
        ));
        assert!(matches!(
            KeyStroke::parse("ab"),
            Err(KeymapError::UnknownKeyName(_))
        ));
        assert!(matches!(
            KeyStroke::parse("Shift+ß"),
            Err(KeymapError::InvalidKeyDefinition(_))
        ));
        assert!(matches!(
            KeyStroke::parse("İ"),
            Err(KeymapError::InvalidKeyDefinition(_))
        ));
        assert_eq!(
            KeySequence::parse("g g g g g"),
            Err(KeymapError::SequenceTooLong {
                max: MAX_SEQUENCE_KEYS
            })
        );
    }

    #[test]
    fn duplicate_bindings_in_one_scope_are_rejected() {
        let mut keymap = Keymap::new();
        keymap
            .bind(Mode::Inbox, seq("j"), KeyAction::MoveDown)
            .expect("first binding");

        let error = keymap
            .bind(Mode::Inbox, seq("j"), KeyAction::OpenHelp)
            .expect_err("duplicate binding must fail");
        assert!(matches!(
            error,
            KeymapError::DuplicateBinding {
                mode: Mode::Inbox,
                ..
            }
        ));
        assert_eq!(
            keymap.resolve(Mode::Inbox, &seq("j")),
            Lookup::Exact(KeyAction::MoveDown)
        );
    }

    #[test]
    fn prefix_collisions_are_rejected() {
        let mut keymap = Keymap::new();
        keymap
            .bind(Mode::Inbox, seq("g"), KeyAction::MoveUp)
            .expect("short binding");
        let error = keymap
            .bind(Mode::Inbox, seq("g g"), KeyAction::MoveDown)
            .expect_err("longer prefix conflict must fail");
        assert!(matches!(
            error,
            KeymapError::PrefixConflict {
                mode: Mode::Inbox,
                ..
            }
        ));

        let mut reverse = Keymap::new();
        reverse
            .bind(Mode::Inbox, seq("g g"), KeyAction::MoveDown)
            .expect("long binding");
        let error = reverse
            .bind(Mode::Inbox, seq("g"), KeyAction::MoveUp)
            .expect_err("shorter prefix conflict must fail");
        assert!(matches!(
            error,
            KeymapError::PrefixConflict {
                mode: Mode::Inbox,
                ..
            }
        ));
    }

    #[test]
    fn prefix_collision_with_inherited_binding_is_rejected() {
        let mut keymap = Keymap::new();
        keymap
            .bind(Mode::Global, seq("q"), KeyAction::Quit)
            .expect("global binding");
        let error = keymap
            .bind(Mode::Inbox, seq("q q"), KeyAction::MoveDown)
            .expect_err("child prefix conflict must fail");
        assert!(matches!(
            error,
            KeymapError::PrefixConflict {
                mode: Mode::Inbox,
                ..
            }
        ));
    }

    #[test]
    fn different_mode_scopes_can_reuse_the_same_sequence() {
        let mut keymap = Keymap::new();
        keymap
            .bind(Mode::Inbox, seq("x"), KeyAction::MoveDown)
            .expect("inbox binding");
        keymap
            .bind(Mode::Message, seq("x"), KeyAction::Reply)
            .expect("message binding");

        assert_eq!(
            keymap.resolve(Mode::Inbox, &seq("x")),
            Lookup::Exact(KeyAction::MoveDown)
        );
        assert_eq!(
            keymap.resolve(Mode::Message, &seq("x")),
            Lookup::Exact(KeyAction::Reply)
        );
    }

    #[test]
    fn invalid_inheritance_is_rejected() {
        let mut keymap = Keymap::new();
        let error = keymap
            .set_parent(Mode::Global, Some(Mode::Inbox))
            .expect_err("global parent must fail");
        assert!(matches!(error, KeymapError::InvalidInheritance(_)));

        let error = keymap
            .set_parent(Mode::Inbox, Some(Mode::Inbox))
            .expect_err("self parent must fail");
        assert!(matches!(error, KeymapError::InvalidInheritance(_)));
        assert_eq!(keymap.parent(Mode::Inbox), Some(Mode::Global));
    }

    #[test]
    fn inheritance_cycles_are_rejected_and_rolled_back() {
        let mut keymap = Keymap::new();
        keymap
            .set_parent(Mode::Message, Some(Mode::Inbox))
            .expect("valid parent");

        let error = keymap
            .set_parent(Mode::Inbox, Some(Mode::Message))
            .expect_err("cycle must fail");
        assert!(matches!(error, KeymapError::InheritanceCycle { .. }));
        assert_eq!(keymap.parent(Mode::Inbox), Some(Mode::Global));
        assert_eq!(keymap.parent(Mode::Message), Some(Mode::Inbox));
    }

    #[test]
    fn reserved_recovery_keys_cannot_be_bound_or_overridden() {
        let reserved = reserved_sequences();
        assert!(reserved.iter().any(|item| item.to_string() == "Ctrl+c"));
        assert!(
            reserved
                .iter()
                .any(|item| item.to_string() == "Ctrl+Alt+Esc")
        );

        let mut keymap = Keymap::new();
        let error = keymap
            .bind(Mode::Global, seq("Ctrl+C"), KeyAction::Quit)
            .expect_err("Ctrl+C is reserved");
        assert!(matches!(error, KeymapError::ReservedKey { .. }));

        let error = keymap
            .bind(Mode::Inbox, seq("Ctrl+Alt+Esc"), KeyAction::OpenHelp)
            .expect_err("recovery control is reserved");
        assert!(matches!(error, KeymapError::ReservedKey { .. }));

        let error = keymap
            .bind(Mode::Inbox, seq("Ctrl+C x"), KeyAction::OpenHelp)
            .expect_err("reserved prefix is rejected");
        assert!(matches!(error, KeymapError::ReservedKey { .. }));

        keymap
            .bind(Mode::Global, seq("q"), KeyAction::Quit)
            .expect("normal binding");
        let error = keymap
            .bind_override(Mode::Inbox, seq("Ctrl+C"), KeyAction::Quit)
            .expect_err("override cannot use reserved key");
        assert!(matches!(error, KeymapError::ReservedKey { .. }));
    }

    #[test]
    fn explicit_inherited_override_replaces_only_the_child_binding() {
        let mut keymap = Keymap::new();
        keymap
            .bind(Mode::Global, seq("Ctrl+P"), KeyAction::OpenPalette)
            .expect("global binding");
        keymap
            .bind_override(Mode::Inbox, seq("Ctrl+P"), KeyAction::OpenHelp)
            .expect("explicit override");

        assert_eq!(
            keymap.resolve(Mode::Global, &seq("Ctrl+P")),
            Lookup::Exact(KeyAction::OpenPalette)
        );
        assert_eq!(
            keymap.resolve(Mode::Inbox, &seq("Ctrl+P")),
            Lookup::Exact(KeyAction::OpenHelp)
        );
        assert_eq!(
            keymap.resolve(Mode::Message, &seq("Ctrl+P")),
            Lookup::Exact(KeyAction::OpenPalette)
        );
    }

    #[test]
    fn implicit_override_of_inherited_binding_is_rejected() {
        let mut keymap = Keymap::new();
        keymap
            .bind(Mode::Global, seq("Ctrl+P"), KeyAction::OpenPalette)
            .expect("global binding");

        let error = keymap
            .bind(Mode::Inbox, seq("Ctrl+P"), KeyAction::OpenHelp)
            .expect_err("implicit override must fail");
        assert!(matches!(
            error,
            KeymapError::ImplicitOverride {
                mode: Mode::Inbox,
                ..
            }
        ));
        assert_eq!(
            keymap.resolve(Mode::Inbox, &seq("Ctrl+P")),
            Lookup::Exact(KeyAction::OpenPalette)
        );
    }

    #[test]
    fn builtin_matches_the_initial_shortcuts() {
        let keymap = Keymap::builtin();
        keymap.validate().expect("builtin keymap is valid");

        assert_eq!(
            keymap.resolve(Mode::Global, &seq("Ctrl+P")),
            Lookup::Exact(KeyAction::OpenPalette)
        );
        assert_eq!(
            keymap.resolve(Mode::Global, &seq("?")),
            Lookup::Exact(KeyAction::OpenHelp)
        );
        assert_eq!(
            keymap.resolve(Mode::Global, &seq("q")),
            Lookup::Exact(KeyAction::Quit)
        );
        assert_eq!(
            keymap.resolve(Mode::Inbox, &seq("j")),
            Lookup::Exact(KeyAction::MoveDown)
        );
        assert_eq!(
            keymap.resolve(Mode::Inbox, &seq("k")),
            Lookup::Exact(KeyAction::MoveUp)
        );
        assert_eq!(
            keymap.resolve(Mode::Inbox, &seq("Enter")),
            Lookup::Exact(KeyAction::OpenMessage)
        );
        assert_eq!(
            keymap.resolve(Mode::Inbox, &seq("l")),
            Lookup::Exact(KeyAction::OpenMessage)
        );
        assert_eq!(
            keymap.resolve(Mode::Inbox, &seq("h")),
            Lookup::Exact(KeyAction::Back)
        );
        assert_eq!(
            keymap.resolve(Mode::Message, &seq("h")),
            Lookup::Exact(KeyAction::Back)
        );
        assert_eq!(
            keymap.resolve(Mode::Message, &seq("Ctrl+P")),
            Lookup::Exact(KeyAction::OpenPalette)
        );
        assert_eq!(keymap.resolve(Mode::Inbox, &seq("j j")), Lookup::Unknown);
    }

    #[test]
    fn trie_reports_exact_incomplete_and_unknown_sequences() {
        let mut keymap = Keymap::new();
        keymap
            .bind(Mode::Inbox, seq("g g"), KeyAction::OpenHelp)
            .expect("sequence binding");

        assert_eq!(keymap.resolve(Mode::Inbox, &seq("g")), Lookup::Incomplete);
        assert_eq!(
            keymap.resolve(Mode::Inbox, &seq("g g")),
            Lookup::Exact(KeyAction::OpenHelp)
        );
        assert_eq!(keymap.resolve(Mode::Inbox, &seq("g x")), Lookup::Unknown);
        assert_eq!(keymap.resolve(Mode::Inbox, &seq("x")), Lookup::Unknown);
    }

    #[test]
    fn binding_specs_are_parsed_explicitly() {
        let (keys, action) =
            parse_binding_spec("Ctrl+P = OpenPalette").expect("valid binding spec");
        assert_eq!(keys, seq("Ctrl+P"));
        assert_eq!(action, KeyAction::OpenPalette);

        assert!(matches!(
            parse_binding_spec("Ctrl+P"),
            Err(KeymapError::InvalidKeyDefinition(_))
        ));
        assert!(matches!(
            parse_binding_spec("j = Unknown"),
            Err(KeymapError::UnknownAction(_))
        ));
        assert!(matches!(
            parse_binding_spec("j = "),
            Err(KeymapError::InvalidKeyDefinition(_))
        ));
    }
}
