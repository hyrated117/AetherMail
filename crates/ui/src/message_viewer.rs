// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Message viewer pane. Renders plain text only and never opens attachments.

use aethermail_core::AppState;
use aethermail_localization::Translator;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use crate::safe_text::{MAX_DISPLAY_CHARS, single_line, wrap_bounded};
use crate::theme::Theme;
use crate::widgets::{fit, inner_size, pane_block, render_lines, t};

const MAX_ATTACHMENT_LINES: usize = 4;

/// Render the open message with headers, attachment metadata and scrollable
/// plain-text body.
pub fn render_message_viewer(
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
        t(translator, "panel.viewer"),
        focused,
        t(translator, "focus.active"),
        theme,
    );
    let (width, height) = inner_size(area);
    if width == 0 || height == 0 {
        render_lines(frame, area, Vec::new(), block);
        return;
    }

    let Some(message) = state.opened_message() else {
        let lines = vec![
            Line::from(t(translator, "viewer.no_message")),
            Line::from(t(translator, "viewer.empty_folder")),
        ];
        render_lines(frame, area, lines.into_iter().take(height).collect(), block);
        return;
    };

    let mut header: Vec<Line<'static>> = Vec::new();
    let subject = if message.subject.trim().is_empty() {
        t(translator, "message.no_subject").to_owned()
    } else {
        single_line(&message.subject)
    };
    header.push(Line::from(Span::styled(
        fit(&subject, width),
        Style::default().fg(theme.text).add_modifier(Modifier::BOLD),
    )));
    header.push(Line::from(fit(
        &format!(
            "{}: {}",
            t(translator, "viewer.from"),
            single_line(message.from.as_str())
        ),
        width,
    )));
    let recipients = message
        .to
        .iter()
        .map(|address| single_line(address.as_str()))
        .collect::<Vec<_>>()
        .join(", ");
    header.push(Line::from(fit(
        &format!("{}: {}", t(translator, "viewer.to"), recipients),
        width,
    )));
    header.push(Line::from(fit(
        &format!(
            "{}: {}",
            t(translator, "viewer.date"),
            single_line(&message.received_at)
        ),
        width,
    )));
    if message.attachments.is_empty() {
        header.push(Line::from(fit(
            &format!(
                "{}: {}",
                t(translator, "viewer.attachments"),
                t(translator, "viewer.no_attachments")
            ),
            width,
        )));
    } else {
        header.push(Line::from(fit(
            &format!("{}:", t(translator, "viewer.attachments")),
            width,
        )));
        for attachment in message.attachments.iter().take(MAX_ATTACHMENT_LINES) {
            let line = format!(
                "  {} ({}, {} {})",
                single_line(&attachment.filename),
                single_line(&attachment.media_type),
                attachment.size_bytes,
                t(translator, "viewer.bytes")
            );
            header.push(Line::from(fit(&line, width)));
        }
        if message.attachments.len() > MAX_ATTACHMENT_LINES {
            header.push(Line::from(fit("  ...", width)));
        }
    }
    header.push(Line::from(fit(t(translator, "viewer.scroll_hint"), width)));
    header.truncate(height);
    let body_height = height.saturating_sub(header.len());
    let mut lines = header;

    let body = if message.body.trim().is_empty() {
        vec![t(translator, "viewer.empty_body").to_owned()]
    } else {
        wrap_bounded(&message.body, width, MAX_DISPLAY_CHARS)
    };
    let scroll = usize::from(state.scroll.viewer);
    let max_start = body.len().saturating_sub(body_height);
    let start = scroll.min(max_start);
    for line in body.iter().skip(start).take(body_height) {
        lines.push(Line::from(fit(line, width)));
    }
    render_lines(frame, area, lines, block);
}
