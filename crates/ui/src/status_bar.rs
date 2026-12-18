// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Bottom status bar with mode, folder, shortcuts and recovery indicators.

use aethermail_core::{AppMode, AppState, FocusedPane, NotificationKind, StorageStatus};
use aethermail_localization::Translator;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::safe_text::{single_line, truncate};
use crate::theme::Theme;
use crate::widgets::{folder_label, mode_label, t};

/// Render the one-line status bar.
pub fn render_status_bar(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &AppState,
    translator: &Translator,
    theme: &Theme,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let mut parts = vec![
        mode_label(state.mode, translator),
        folder_label(&state.current_folder, translator),
        t(translator, "status.offline").to_owned(),
    ];
    if state.safe_mode {
        parts.push(t(translator, "status.safe_mode").to_owned());
    }
    parts.push(
        match state.storage_status {
            StorageStatus::Available => t(translator, "status.storage_ready"),
            StorageStatus::Disabled => t(translator, "status.storage_disabled"),
            StorageStatus::Unavailable => t(translator, "status.storage_error"),
        }
        .to_owned(),
    );

    let shortcut_key = if state.mode == AppMode::Inbox && state.focused_pane == FocusedPane::Folders
    {
        "shortcuts.folders"
    } else {
        match state.mode {
            AppMode::Inbox => "shortcuts.inbox",
            AppMode::Message => "shortcuts.message",
            AppMode::Compose => "shortcuts.compose",
            AppMode::Search => "shortcuts.search",
            AppMode::Palette => "shortcuts.palette",
            AppMode::Help => "shortcuts.help",
        }
    };
    parts.push(t(translator, shortcut_key).to_owned());

    let mut style = Style::default().fg(theme.text);
    if let Some(notification) = state.notification {
        let marker_key = match notification.kind {
            NotificationKind::Info => "notify.info",
            NotificationKind::Success => "notify.success",
            NotificationKind::Error => "notify.error",
        };
        parts.push(format!(
            "{} {}",
            t(translator, marker_key),
            t(translator, notification.key)
        ));
        if notification.kind == NotificationKind::Error {
            style = style.fg(theme.error).add_modifier(Modifier::BOLD);
        }
    } else if let Some(status) = state.status {
        parts.push(single_line(status));
    }

    let line = single_line(&parts.join(" | "));
    let content = truncate(&line, usize::from(area.width));
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(content, style))),
        area,
    );
}
