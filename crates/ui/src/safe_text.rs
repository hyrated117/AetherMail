// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Safe terminal text rendering helpers for untrusted email content.

/// Maximum characters rendered from one message body or snippet block.
pub const MAX_DISPLAY_CHARS: usize = 64_000;

/// Escape terminal control characters and bidi overrides.
///
/// Newlines and tabs are kept only when `allow_newlines` is true. All other
/// control characters use Rust's printable escape form, so an email cannot
/// inject terminal escape sequences.
pub fn escape_controls(text: &str, allow_newlines: bool) -> String {
    let mut output = String::new();
    for character in text.chars().take(MAX_DISPLAY_CHARS) {
        if allow_newlines && character == '\n' {
            output.push('\n');
        } else if allow_newlines && character == '\t' {
            output.push_str("    ");
        } else if character == '\n' || character == '\r' || character == '\t' {
            output.push(' ');
        } else if character.is_control() || is_bidi_control(character) {
            output.extend(character.escape_default());
        } else {
            output.push(character);
        }
    }
    if text.chars().count() > MAX_DISPLAY_CHARS {
        output.push_str("...");
    }
    output
}

/// Sanitize one single-line value.
pub fn single_line(text: &str) -> String {
    escape_controls(text, false)
}

/// Sanitize multi-line text, keeping newlines and expanding tabs.
pub fn multiline(text: &str) -> String {
    escape_controls(text, true)
}

/// Truncate a string by character count with a simple ellipsis.
pub fn truncate(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_owned();
    }
    let mut output: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    output.push('…');
    output
}

/// Wrap sanitized text to a visible width and bound total lines.
///
/// Word boundaries are preferred. Words longer than the width are split.
pub fn wrap_bounded(text: &str, width: usize, max_chars: usize) -> Vec<String> {
    let width = width.max(1);
    let sanitized = escape_controls(text, true);
    let chars: Vec<char> = sanitized.chars().take(max_chars).collect();
    let truncated = sanitized.chars().count() < text.chars().count();
    let sanitized: String = chars.into_iter().collect();
    let mut lines = Vec::new();
    for raw_line in sanitized.split('\n') {
        if raw_line.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut current = String::new();
        let mut current_len = 0usize;
        for word in raw_line.split(' ') {
            let word_len = word.chars().count();
            if current_len > 0 && current_len + 1 + word_len <= width {
                current.push(' ');
                current.push_str(word);
                current_len += 1 + word_len;
                continue;
            }
            if current_len > 0 {
                lines.push(std::mem::take(&mut current));
            }
            if word_len <= width {
                current.push_str(word);
                current_len = word_len;
            } else {
                let mut chunk = String::new();
                let mut chunk_len = 0usize;
                for character in word.chars() {
                    if chunk_len >= width {
                        lines.push(std::mem::take(&mut chunk));
                        chunk_len = 0;
                    }
                    chunk.push(character);
                    chunk_len += 1;
                }
                current = chunk;
                current_len = chunk_len;
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    if truncated {
        lines.push("...".to_owned());
    }
    lines
}

fn is_bidi_control(character: char) -> bool {
    matches!(
        character,
        '\u{061C}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
    )
}

#[cfg(test)]
mod tests {
    use super::{escape_controls, multiline, single_line, truncate, wrap_bounded};

    #[test]
    fn terminal_escape_sequences_are_rendered_as_text() {
        let value = single_line("Subject \u{1b}[31mred\nnext");
        assert!(!value.contains('\u{1b}'));
        assert!(!value.contains('\n'));
        assert!(value.contains("\\u{1b}"));
        assert!(value.contains("next"));
    }

    #[test]
    fn bidi_controls_are_escaped() {
        let value = single_line("safe\u{202E}txt");
        assert!(!value.contains('\u{202E}'));
        assert!(value.contains("\\u{202e}"));
    }

    #[test]
    fn multiline_keeps_newlines_and_expands_tabs() {
        let value = multiline("line1\n\tline2\u{7}");
        assert!(value.contains('\n'));
        assert!(value.contains("    line2"));
        assert!(!value.contains('\u{7}'));
    }

    #[test]
    fn display_text_is_bounded_and_wrapped() {
        let long = "a".repeat(super::MAX_DISPLAY_CHARS + 100);
        let sanitized = escape_controls(&long, true);
        assert!(sanitized.len() <= super::MAX_DISPLAY_CHARS + 3);
        assert_eq!(truncate("abcdef", 4), "abc…");
        assert_eq!(truncate("abc", 4), "abc");
        assert_eq!(wrap_bounded("abc\ndef", 2, 100), vec!["ab", "c", "de", "f"]);
    }
}
