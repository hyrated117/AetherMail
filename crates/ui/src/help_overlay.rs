// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Context-sensitive help overlay.

use aethermail_core::{AppMode, AppState, FocusedPane};
use aethermail_localization::Translator;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Clear;

use crate::theme::Theme;
use crate::widgets::{centered_rect, fit, inner_size, mode_label, pane_block, render_lines, t};

/// Render help for the mode that opened the overlay.
pub fn render_help_overlay(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &AppState,
    translator: &Translator,
    theme: &Theme,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let rect = centered_rect(area, 72, 24);
    frame.render_widget(Clear, rect);
    let block = pane_block(
        t(translator, "panel.help"),
        true,
        t(translator, "focus.active"),
        theme,
    );
    let (width, height) = inner_size(rect);
    if width == 0 || height == 0 {
        render_lines(frame, rect, Vec::new(), block);
        return;
    }

    let context_mode = if state.return_mode == AppMode::Help {
        AppMode::Inbox
    } else {
        state.return_mode
    };
    let mut lines = vec![Line::from(fit(
        &format!(
            "{}: {}",
            t(translator, "help.context"),
            mode_label(context_mode, translator)
        ),
        width,
    ))];

    let body_key = if context_mode == AppMode::Inbox && state.focused_pane == FocusedPane::Folders {
        "help.folders"
    } else {
        match context_mode {
            AppMode::Inbox => "help.inbox",
            AppMode::Message => "help.message",
            AppMode::Compose => "help.compose",
            AppMode::Search => "help.search",
            AppMode::Palette => "help.palette",
            AppMode::Help => "help.help",
        }
    };
    for line in t(translator, body_key).split('\n') {
        lines.push(Line::from(fit(line, width)));
    }
    if lines.len() < height {
        lines.push(Line::from(""));
        let close_line = format!(
            "{} - {}",
            t(translator, "help.close"),
            t(translator, "help.return")
        );
        lines.push(Line::from(Span::styled(
            fit(&close_line, width),
            Style::default().fg(theme.muted),
        )));
    }
    lines.truncate(height);
    render_lines(frame, rect, lines, block);
}
