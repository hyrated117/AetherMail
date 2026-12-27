// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Terminal colour themes. Focus and status never rely on colour alone.

use ratatui::style::Color;

/// Colours used by the terminal renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// Main text colour.
    pub text: Color,
    /// Muted helper text.
    pub muted: Color,
    /// Border colour.
    pub border: Color,
    /// Focus and selection accent.
    pub focus: Color,
    /// Success accent.
    pub success: Color,
    /// Error accent.
    pub error: Color,
    /// Informational accent.
    pub info: Color,
}

impl Theme {
    /// Select a theme by validated preference name.
    pub fn for_name(name: &str) -> Self {
        match name {
            "high-contrast" => Self {
                text: Color::White,
                muted: Color::White,
                border: Color::White,
                focus: Color::LightYellow,
                success: Color::LightGreen,
                error: Color::LightRed,
                info: Color::LightCyan,
            },
            _ => Self {
                text: Color::Reset,
                muted: Color::DarkGray,
                border: Color::DarkGray,
                focus: Color::Cyan,
                success: Color::Green,
                error: Color::Red,
                info: Color::Yellow,
            },
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::for_name("default")
    }
}

#[cfg(test)]
mod tests {
    use super::Theme;
    use ratatui::style::Color;

    #[test]
    fn high_contrast_theme_uses_bright_accent_colours_and_plain_text() {
        let theme = Theme::for_name("high-contrast");
        assert_eq!(theme.text, Color::White);
        assert_eq!(theme.muted, Color::White);
        assert_eq!(theme.border, Color::White);
        assert_eq!(theme.focus, Color::LightYellow);
        assert_eq!(theme.success, Color::LightGreen);
        assert_eq!(theme.error, Color::LightRed);
        assert_eq!(theme.info, Color::LightCyan);
        for colour in [theme.focus, theme.success, theme.error, theme.info] {
            assert!(!matches!(
                colour,
                Color::Reset | Color::Black | Color::DarkGray | Color::Gray
            ));
            assert_ne!(colour, theme.text);
        }
    }

    #[test]
    fn unknown_theme_name_falls_back_to_default() {
        assert_eq!(Theme::for_name("unknown"), Theme::default());
    }
}
