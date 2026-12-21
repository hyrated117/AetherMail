// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Folder navigation pane.

use aethermail_core::AppState;
use aethermail_localization::Translator;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use crate::theme::Theme;
use crate::widgets::{fit, folder_label, inner_size, pane_block, render_lines, t, visible_offset};

/// Render the folder pane. Focus is shown with an `ACTIVE` title marker and
/// selection uses both a `>` prefix and highlight style.
pub fn render_folder_pane(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &AppState,
    translator: &Translator,
    theme: &Theme,
    focused: bool,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let block = pane_block(
        t(translator, "panel.folders"),
        focused,
        t(translator, "focus.active"),
        theme,
    );
    let (width, height) = inner_size(area);
    if width == 0 || height == 0 {
        render_lines(frame, area, Vec::new(), block);
        return;
    }
    let current_index = state
        .folders
        .iter()
        .position(|folder| folder.name == state.current_folder);
    let highlight = if focused {
        state.selected_folder_index.or(current_index)
    } else {
        current_index
    };
    let start = visible_offset(
        state.scroll.folders,
        highlight.unwrap_or(0),
        height,
        state.folders.len(),
    );
    let mut lines = Vec::new();
    for (index, folder) in state.folders.iter().enumerate().skip(start).take(height) {
        let label = folder_label(&folder.name, translator);
        let text = if folder.unread_count > 0 {
            format!("{label} ({})", folder.unread_count)
        } else {
            label
        };
        let marker = if Some(index) == highlight { "> " } else { "  " };
        let style = if Some(index) == highlight {
            Style::default()
                .fg(theme.focus)
                .add_modifier(Modifier::BOLD | Modifier::REVERSED)
        } else {
            Style::default().fg(theme.text)
        };
        lines.push(Line::from(Span::styled(
            fit(&format!("{marker}{text}"), width),
            style,
        )));
    }
    if lines.is_empty() {
        lines.push(Line::from(t(translator, "mailbox.empty")));
    }
    render_lines(frame, area, lines, block);
}
