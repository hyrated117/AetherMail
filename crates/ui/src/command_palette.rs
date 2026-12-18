// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Searchable command palette overlay.

use aethermail_core::{AppState, filtered_commands};
use aethermail_localization::Translator;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Clear;

use crate::safe_text::single_line;
use crate::theme::Theme;
use crate::widgets::{centered_rect, fit, inner_size, pane_block, render_lines, t, visible_offset};

/// Render the command palette over the current screen area.
pub fn render_command_palette(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &AppState,
    translator: &Translator,
    theme: &Theme,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let rect = centered_rect(area, 68, 18);
    frame.render_widget(Clear, rect);
    let block = pane_block(
        t(translator, "panel.palette"),
        true,
        t(translator, "focus.active"),
        theme,
    );
    let (width, height) = inner_size(rect);
    if width == 0 || height == 0 {
        render_lines(frame, rect, Vec::new(), block);
        return;
    }

    let commands = filtered_commands(&state.palette_filter, translator);
    let selected = if commands.is_empty() {
        0
    } else {
        state.palette_selected.min(commands.len() - 1)
    };

    let mut lines = Vec::new();
    lines.push(Line::from(Span::styled(
        fit(
            &format!(
                "{}: {}{}",
                t(translator, "palette.filter"),
                single_line(&state.palette_filter),
                t(translator, "compose.cursor")
            ),
            width,
        ),
        Style::default()
            .fg(theme.focus)
            .add_modifier(Modifier::BOLD),
    )));

    let footer_lines = 3usize.min(height.saturating_sub(1));
    let list_height = height.saturating_sub(1 + footer_lines).max(1);
    if commands.is_empty() {
        lines.push(Line::from(fit(t(translator, "palette.no_matches"), width)));
    } else {
        let start = visible_offset(state.scroll.palette, selected, list_height, commands.len());
        for (index, command) in commands.iter().enumerate().skip(start).take(list_height) {
            let is_selected = index == selected;
            let disabled = command.disabled_reason(state);
            let label = t(translator, command.label_key());
            let suffix = if disabled.is_some() {
                format!(" [{}]", t(translator, "palette.disabled"))
            } else {
                String::new()
            };
            let marker = if is_selected { "> " } else { "  " };
            let style = if is_selected {
                Style::default()
                    .fg(theme.focus)
                    .add_modifier(Modifier::BOLD | Modifier::REVERSED)
            } else if disabled.is_some() {
                Style::default().fg(theme.muted)
            } else {
                Style::default().fg(theme.text)
            };
            lines.push(Line::from(Span::styled(
                fit(&format!("{marker}{label}{suffix}"), width),
                style,
            )));
        }
    }

    if let Some(command) = commands.get(selected) {
        lines.push(Line::from(fit(
            t(translator, command.description_key()),
            width,
        )));
        if let Some(reason) = command.disabled_reason(state) {
            lines.push(Line::from(Span::styled(
                fit(
                    &format!(
                        "{}: {}",
                        t(translator, "palette.disabled"),
                        t(translator, reason)
                    ),
                    width,
                ),
                Style::default().fg(theme.error),
            )));
        } else {
            lines.push(Line::from(Span::styled(
                fit(t(translator, "palette.enabled"), width),
                Style::default().fg(theme.success),
            )));
        }
    } else if height > 1 {
        lines.push(Line::from(fit(t(translator, "palette.select_hint"), width)));
    }

    lines.truncate(height);
    render_lines(frame, rect, lines, block);
}
