// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Local-only draft composition view.

use aethermail_core::{AppState, ComposeField};
use aethermail_localization::Translator;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use crate::safe_text::{single_line, wrap_bounded};
use crate::theme::Theme;
use crate::widgets::{fit, inner_size, pane_block, render_lines, t};

/// Render the compose view with To, Subject and Body fields.
pub fn render_compose_view(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &AppState,
    translator: &Translator,
    theme: &Theme,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let title = if state.compose_dirty {
        format!("{} *", t(translator, "panel.compose"))
    } else {
        t(translator, "panel.compose").to_owned()
    };
    let block = pane_block(&title, true, t(translator, "focus.active"), theme);
    let (width, height) = inner_size(area);
    if width == 0 || height == 0 {
        render_lines(frame, area, Vec::new(), block);
        return;
    }

    let mut lines: Vec<Line<'static>> = Vec::new();
    lines.push(Line::from(fit(t(translator, "compose.local_only"), width)));
    if state.discard_confirm {
        lines.push(Line::from(Span::styled(
            fit(t(translator, "compose.discard_title"), width),
            Style::default()
                .fg(theme.error)
                .add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            fit(t(translator, "compose.discard_hint"), width),
            Style::default().fg(theme.info).add_modifier(Modifier::BOLD),
        )));
    } else if state.compose_dirty {
        lines.push(Line::from(Span::styled(
            fit(t(translator, "compose.unsaved"), width),
            Style::default().fg(theme.info),
        )));
    } else if state.compose_draft_id.is_some() {
        lines.push(Line::from(Span::styled(
            fit(t(translator, "compose.saved_note"), width),
            Style::default().fg(theme.success),
        )));
    }
    lines.push(Line::from(""));

    let cursor = t(translator, "compose.cursor");
    let active_style = Style::default()
        .fg(theme.focus)
        .add_modifier(Modifier::BOLD);
    let inactive_style = Style::default().fg(theme.text);

    for (field, label_key, value) in [
        (ComposeField::To, "compose.to", state.compose_to.as_str()),
        (
            ComposeField::Subject,
            "compose.subject",
            state.compose_subject.as_str(),
        ),
    ] {
        let active = state.compose_field == field;
        let marker = if active { "> " } else { "  " };
        let value = if value.trim().is_empty() {
            if active {
                cursor.to_owned()
            } else if field == ComposeField::To {
                t(translator, "compose.empty_to").to_owned()
            } else {
                t(translator, "compose.empty_subject").to_owned()
            }
        } else {
            let mut cleaned = single_line(value);
            if active {
                cleaned.push_str(cursor);
            }
            cleaned
        };
        let line = format!("{marker}{}: {value}", t(translator, label_key));
        lines.push(Line::from(Span::styled(
            fit(&line, width),
            if active { active_style } else { inactive_style },
        )));
    }

    let body_active = state.compose_field == ComposeField::Body;
    let body_style = if body_active {
        active_style
    } else {
        inactive_style
    };
    let marker = if body_active { "> " } else { "  " };
    let remaining = height.saturating_sub(lines.len());
    if remaining > 0 {
        let body = wrap_bounded(
            &state.compose_body,
            width.saturating_sub(4).max(1),
            crate::safe_text::MAX_DISPLAY_CHARS,
        );
        if state.compose_body.trim().is_empty() {
            let value = if body_active {
                cursor.to_owned()
            } else {
                t(translator, "compose.empty_body").to_owned()
            };
            lines.push(Line::from(Span::styled(
                fit(
                    &format!("{marker}{}: {value}", t(translator, "compose.body")),
                    width,
                ),
                body_style,
            )));
        } else {
            lines.push(Line::from(Span::styled(
                fit(
                    &format!("{marker}{}:", t(translator, "compose.body")),
                    width,
                ),
                body_style,
            )));
            let available = height.saturating_sub(lines.len());
            let start = body.len().saturating_sub(available);
            for (index, body_line) in body.iter().enumerate().skip(start) {
                let is_last = index + 1 == body.len();
                let mut content = format!("    {body_line}");
                if body_active && is_last {
                    content.push_str(cursor);
                }
                lines.push(Line::from(Span::styled(fit(&content, width), body_style)));
                if lines.len() >= height {
                    break;
                }
            }
        }
    }

    lines.truncate(height);
    render_lines(frame, area, lines, block);
}
