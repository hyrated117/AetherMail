// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Small shared rendering helpers for terminal components.

use aethermail_localization::Translator;
use ratatui::Frame;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::safe_text::{single_line, truncate};
use crate::theme::Theme;

/// Translate a key. Missing keys render as an empty string; tests catch gaps.
pub fn t(translator: &Translator, key: &str) -> &'static str {
    translator.text(key).unwrap_or("")
}

/// Build a bordered pane block with a text focus indicator.
pub fn pane_block(title: &str, focused: bool, active_label: &str, theme: &Theme) -> Block<'static> {
    let title = if focused {
        format!("{title} [{active_label}]")
    } else {
        title.to_owned()
    };
    let border_style = if focused {
        Style::default()
            .fg(theme.focus)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme.border)
    };
    Block::default()
        .borders(Borders::ALL)
        .title(Line::from(single_line(&title)))
        .border_style(border_style)
}

/// Compute a visible window start that keeps the selected index on screen.
pub fn visible_offset(scroll: usize, selected: usize, visible: usize, total: usize) -> usize {
    if total == 0 || visible == 0 {
        return 0;
    }
    let max_start = total.saturating_sub(visible);
    let mut start = scroll.min(max_start);
    if selected < start {
        start = selected;
    } else if selected >= start + visible {
        start = selected + 1 - visible;
    }
    start.min(max_start)
}

/// Build a centered rectangle bounded by maximum and minimum sizes.
pub fn centered_rect(
    area: ratatui::layout::Rect,
    max_width: u16,
    max_height: u16,
) -> ratatui::layout::Rect {
    let width = area
        .width
        .saturating_sub(4)
        .min(max_width)
        .max(area.width.min(20))
        .min(area.width);
    let height = area
        .height
        .saturating_sub(2)
        .min(max_height)
        .max(area.height.min(6))
        .min(area.height);
    ratatui::layout::Rect {
        x: area.x + (area.width.saturating_sub(width)) / 2,
        y: area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    }
}

/// Render a bounded paragraph in a pane.
pub fn render_lines(
    frame: &mut Frame<'_>,
    area: ratatui::layout::Rect,
    lines: Vec<Line<'static>>,
    block: Block<'static>,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

/// Return the inner width and height of a bordered pane.
pub fn inner_size(area: ratatui::layout::Rect) -> (usize, usize) {
    (
        area.width.saturating_sub(2) as usize,
        area.height.saturating_sub(2) as usize,
    )
}

/// Truncate a sanitized single-line label to an inner width.
pub fn fit(text: &str, width: usize) -> String {
    truncate(&single_line(text), width)
}

/// Convert a label to a safe single-line string of at most `width` chars.
pub fn folder_label(name: &str, translator: &Translator) -> String {
    let key = match name {
        "INBOX" => "folder.inbox",
        "Sent" => "folder.sent",
        "Drafts" => "folder.drafts",
        "Archive" => "folder.archive",
        _ => "",
    };
    if key.is_empty() {
        single_line(name)
    } else {
        t(translator, key).to_owned()
    }
}

/// Mode localization key.
pub fn mode_label(mode: aethermail_core::AppMode, translator: &Translator) -> String {
    let key = match mode {
        aethermail_core::AppMode::Inbox => "mode.inbox",
        aethermail_core::AppMode::Message => "mode.message",
        aethermail_core::AppMode::Compose => "mode.compose",
        aethermail_core::AppMode::Search => "mode.search",
        aethermail_core::AppMode::Palette => "mode.palette",
        aethermail_core::AppMode::Help => "mode.help",
    };
    t(translator, key).to_owned()
}
