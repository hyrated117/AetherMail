// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Ratatui terminal rendering and responsive layout.

use aethermail_core::{AppMode, AppState, FocusedPane};
use aethermail_localization::{TextDirection, Translator};
use ratatui::Frame;
use ratatui::layout::Rect;

use crate::command_palette::render_command_palette;
use crate::compose_view::render_compose_view;
use crate::folder_pane::render_folder_pane;
use crate::help_overlay::render_help_overlay;
use crate::message_list::render_message_list;
use crate::message_viewer::render_message_viewer;
use crate::search_view::render_search_view;
use crate::status_bar::render_status_bar;
use crate::theme::Theme;

/// Render the complete terminal interface into the current frame.
pub fn render_terminal(
    frame: &mut Frame<'_>,
    state: &AppState,
    translator: &Translator,
    theme: &Theme,
) {
    let area = frame.area();
    if area.width == 0 || area.height == 0 {
        return;
    }
    let status_height = if area.height >= 2 { 1 } else { 0 };
    let main_height = area.height.saturating_sub(status_height);
    let main = Rect {
        x: area.x,
        y: area.y,
        width: area.width,
        height: main_height,
    };
    let status = Rect {
        x: area.x,
        y: area.y + main_height,
        width: area.width,
        height: status_height,
    };

    if main_height > 0 {
        match state.mode {
            AppMode::Search => render_search_view(frame, main, state, translator, theme),
            AppMode::Compose => render_compose_view(frame, main, state, translator, theme),
            AppMode::Palette => {
                render_mail_layout(frame, main, state, translator, theme);
                render_command_palette(frame, main, state, translator, theme);
            }
            AppMode::Help => {
                render_mail_layout(frame, main, state, translator, theme);
                render_help_overlay(frame, main, state, translator, theme);
            }
            AppMode::Inbox | AppMode::Message => {
                render_mail_layout(frame, main, state, translator, theme);
            }
        }
    }
    if status_height > 0 {
        render_status_bar(frame, status, state, translator, theme);
    }
}

fn render_mail_layout(
    frame: &mut Frame<'_>,
    area: Rect,
    state: &AppState,
    translator: &Translator,
    theme: &Theme,
) {
    let active = matches!(state.mode, AppMode::Inbox | AppMode::Message);
    let focus = state.focused_pane;
    let is_rtl = translator.locale().direction() == TextDirection::Rtl;

    if area.width >= 96 {
        let folder_width = 18u16.min(area.width);
        let message_width = 36u16.min(area.width.saturating_sub(folder_width));
        let viewer_width = area.width.saturating_sub(folder_width + message_width);
        let folder_area = Rect {
            x: if is_rtl {
                area.x + area.width - folder_width
            } else {
                area.x
            },
            y: area.y,
            width: folder_width,
            height: area.height,
        };
        let message_area = Rect {
            x: if is_rtl {
                folder_area.x - message_width
            } else {
                area.x + folder_width
            },
            y: area.y,
            width: message_width,
            height: area.height,
        };
        let viewer_area = Rect {
            x: if is_rtl {
                area.x
            } else {
                area.x + folder_width + message_width
            },
            y: area.y,
            width: viewer_width,
            height: area.height,
        };
        render_folder_pane(
            frame,
            folder_area,
            state,
            translator,
            theme,
            active && focus == FocusedPane::Folders,
        );
        render_message_list(
            frame,
            message_area,
            state,
            translator,
            theme,
            active && focus == FocusedPane::Messages,
        );
        render_message_viewer(
            frame,
            viewer_area,
            state,
            translator,
            theme,
            active && focus == FocusedPane::Viewer,
        );
        return;
    }

    if area.width >= 56 {
        let folder_width = 18u16.min(area.width);
        let main_width = area.width.saturating_sub(folder_width);
        let folder_area = Rect {
            x: if is_rtl {
                area.x + area.width - folder_width
            } else {
                area.x
            },
            y: area.y,
            width: folder_width,
            height: area.height,
        };
        let right_area = Rect {
            x: if is_rtl {
                area.x
            } else {
                area.x + folder_width
            },
            y: area.y,
            width: main_width,
            height: area.height,
        };
        render_folder_pane(
            frame,
            folder_area,
            state,
            translator,
            theme,
            active && focus == FocusedPane::Folders,
        );
        let show_viewer =
            state.mode == AppMode::Message || (active && focus == FocusedPane::Viewer);
        if show_viewer {
            render_message_viewer(
                frame,
                right_area,
                state,
                translator,
                theme,
                active && focus == FocusedPane::Viewer,
            );
        } else {
            render_message_list(
                frame,
                right_area,
                state,
                translator,
                theme,
                active && focus == FocusedPane::Messages,
            );
        }
        return;
    }

    let show_viewer = state.mode == AppMode::Message || (active && focus == FocusedPane::Viewer);
    let show_folders = active && focus == FocusedPane::Folders;
    if show_folders {
        render_folder_pane(frame, area, state, translator, theme, true);
    } else if show_viewer {
        render_message_viewer(frame, area, state, translator, theme, active);
    } else {
        render_message_list(frame, area, state, translator, theme, active);
    }
}
