// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Search input and result list view.

use aethermail_core::AppState;
use aethermail_localization::Translator;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use crate::safe_text::single_line;
use crate::theme::Theme;
use crate::widgets::{fit, inner_size, pane_block, render_lines, t, visible_offset};

/// Render the search view with a safe query input and bounded results.
pub fn render_search_view(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &AppState,
    translator: &Translator,
    theme: &Theme,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let block = pane_block(
        t(translator, "panel.search"),
        true,
        t(translator, "focus.active"),
        theme,
    );
    let (width, height) = inner_size(area);
    if width == 0 || height == 0 {
        render_lines(frame, area, Vec::new(), block);
        return;
    }

    let mut lines = Vec::new();
    let cursor = t(translator, "compose.cursor");
    lines.push(Line::from(Span::styled(
        fit(
            &format!(
                "{}: {}{}",
                t(translator, "search.input_label"),
                single_line(&state.search_query),
                cursor
            ),
            width,
        ),
        Style::default()
            .fg(theme.focus)
            .add_modifier(Modifier::BOLD),
    )));

    if let Some(error_key) = state.search_error {
        lines.push(Line::from(Span::styled(
            fit(
                &format!(
                    "{}: {}",
                    t(translator, "notify.error"),
                    t(translator, error_key)
                ),
                width,
            ),
            Style::default()
                .fg(theme.error)
                .add_modifier(Modifier::BOLD),
        )));
        lines.truncate(height);
        render_lines(frame, area, lines, block);
        return;
    }

    if state.search_results.is_empty() {
        let message = if state.search_query.trim().is_empty() {
            t(translator, "search.placeholder")
        } else {
            t(translator, "search.empty")
        };
        lines.push(Line::from(fit(message, width)));
        lines.push(Line::from(fit(t(translator, "search.help"), width)));
        lines.truncate(height);
        render_lines(frame, area, lines, block);
        return;
    }

    lines.push(Line::from(fit(
        &format!(
            "{}: {}",
            t(translator, "search.results"),
            state.search_results.len()
        ),
        width,
    )));
    lines.push(Line::from(fit(t(translator, "search.snippet_hint"), width)));
    if state.search_next_offset.is_some() {
        lines.push(Line::from(fit(
            t(translator, "search.more_available"),
            width,
        )));
    }
    let remaining = height.saturating_sub(lines.len());
    let visible_results = (remaining / 3).max(1);
    let selected = state
        .selected_search_index
        .filter(|index| *index < state.search_results.len())
        .unwrap_or(0);
    let start = visible_offset(
        state.scroll.search,
        selected,
        visible_results,
        state.search_results.len(),
    );
    for (index, result) in state
        .search_results
        .iter()
        .enumerate()
        .skip(start)
        .take(visible_results)
    {
        let is_selected = index == selected;
        let style = if is_selected {
            Style::default()
                .fg(theme.focus)
                .add_modifier(Modifier::BOLD | Modifier::REVERSED)
        } else {
            Style::default().fg(theme.text)
        };
        let marker = if is_selected { "> " } else { "  " };
        let subject = if result.subject.trim().is_empty() {
            t(translator, "message.no_subject").to_owned()
        } else {
            single_line(&result.subject)
        };
        lines.push(Line::from(Span::styled(
            fit(&format!("{marker}{subject}"), width),
            style,
        )));
        let date: String = single_line(&result.received_at).chars().take(10).collect();
        lines.push(Line::from(Span::styled(
            fit(
                &format!("    {}  {date}", single_line(&result.sender)),
                width,
            ),
            style,
        )));
        lines.push(Line::from(Span::styled(
            fit(&format!("    {}", single_line(&result.snippet)), width),
            style,
        )));
    }
    lines.truncate(height);
    render_lines(frame, area, lines, block);
}
