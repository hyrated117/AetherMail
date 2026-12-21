// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Message list pane. It renders bounded rows without relying on colour alone.

use aethermail_core::AppState;
use aethermail_localization::Translator;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use crate::safe_text::single_line;
use crate::theme::Theme;
use crate::widgets::{fit, inner_size, pane_block, render_lines, t, visible_offset};

fn short_date(value: &str) -> String {
    let sanitized = single_line(value);
    sanitized.chars().take(10).collect()
}

fn selected_style(theme: &Theme) -> Style {
    Style::default()
        .fg(theme.focus)
        .add_modifier(Modifier::BOLD | Modifier::REVERSED)
}

fn normal_style(theme: &Theme) -> Style {
    Style::default().fg(theme.text)
}

/// Render the message list or the saved draft list for the Drafts folder.
pub fn render_message_list(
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
    let count = state.current_list_len();
    let selected = state.selected_index.filter(|index| *index < count);
    let title = if count > 0 {
        format!(
            "{} {}/{}",
            t(translator, "panel.messages"),
            selected.map(|index| index + 1).unwrap_or(0),
            count
        )
    } else {
        t(translator, "panel.messages").to_owned()
    };
    let block = pane_block(&title, focused, t(translator, "focus.active"), theme);
    let (width, height) = inner_size(area);
    if width == 0 || height == 0 {
        render_lines(frame, area, Vec::new(), block);
        return;
    }

    let rows = if state.current_folder == "Drafts" {
        state.drafts.len()
    } else {
        state.messages.len()
    };
    if rows == 0 {
        let mut lines = vec![
            Line::from(t(translator, "mailbox.empty")),
            Line::from(t(translator, "status.empty_folder")),
        ];
        lines.truncate(height);
        render_lines(frame, area, lines, block);
        return;
    }

    let visible_rows = (height / 2).max(1);
    let selected_index = selected.unwrap_or(0);
    let start = visible_offset(state.scroll.messages, selected_index, visible_rows, rows);
    let mut lines = Vec::new();

    if state.current_folder == "Drafts" {
        for (index, draft) in state
            .drafts
            .iter()
            .enumerate()
            .skip(start)
            .take(visible_rows)
        {
            let is_selected = Some(index) == selected;
            let style = if is_selected {
                selected_style(theme)
            } else {
                normal_style(theme)
            };
            let marker = if is_selected { "> " } else { "  " };
            let recipient = if draft.recipient.trim().is_empty() {
                t(translator, "message.no_recipient").to_owned()
            } else {
                single_line(&draft.recipient)
            };
            let subject = if draft.subject.trim().is_empty() {
                t(translator, "message.no_subject").to_owned()
            } else {
                single_line(&draft.subject)
            };
            let first = format!("{marker}{} {recipient}", t(translator, "message.draft"));
            lines.push(Line::from(Span::styled(fit(&first, width), style)));
            lines.push(Line::from(Span::styled(
                fit(&format!("    {subject}"), width),
                style,
            )));
        }
    } else {
        for (index, message) in state
            .messages
            .iter()
            .enumerate()
            .skip(start)
            .take(visible_rows)
        {
            let is_selected = Some(index) == selected;
            let style = if is_selected {
                selected_style(theme)
            } else {
                normal_style(theme)
            };
            let marker = if is_selected { "> " } else { "  " };
            let unread = if message.is_read {
                t(translator, "message.read")
            } else {
                t(translator, "message.unread")
            };
            let star = if message.is_starred {
                t(translator, "message.starred")
            } else {
                t(translator, "message.unstarred")
            };
            let date = short_date(&message.received_at);
            let first = format!(
                "{marker}{unread}{star} {}",
                single_line(message.from.as_str())
            );
            let subject = if message.subject.trim().is_empty() {
                t(translator, "message.no_subject").to_owned()
            } else {
                single_line(&message.subject)
            };
            lines.push(Line::from(Span::styled(fit(&first, width), style)));
            lines.push(Line::from(Span::styled(
                fit(&format!("    {subject} {date}"), width),
                style,
            )));
            if lines.len() >= height {
                break;
            }
        }
    }

    lines.truncate(height);
    render_lines(frame, area, lines, block);
}
