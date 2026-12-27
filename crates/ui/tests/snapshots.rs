// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Ratatui TestBackend snapshots and rendering security tests.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use aethermail_core::{
    AccountId, Action, AppState, AttachmentMetadata, ComposeField, EmailAddress, FolderId,
    FolderSummary, Message, MessageId, Notification, NotificationKind, SearchResultItem, ThreadId,
    reduce,
};
use aethermail_localization::{Locale, TextDirection, Translator};
use aethermail_ui::Theme;
use aethermail_ui::render_terminal;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};

fn translator() -> Translator {
    Translator::new(Locale::english()).expect("translator")
}

fn message(
    id: &str,
    subject: &str,
    from: &str,
    body: &str,
    received_at: &str,
    flags: (bool, bool),
    attachments: Vec<AttachmentMetadata>,
) -> Message {
    let (is_read, is_starred) = flags;
    let mut message = Message::new(
        MessageId::new(id).expect("id"),
        ThreadId::new(format!("thread-{id}")).expect("thread"),
        AccountId::new("demo-account").expect("account"),
        FolderId::new("INBOX").expect("folder"),
        EmailAddress::new(from).expect("from"),
        vec![EmailAddress::new("owner@aethermail.invalid").expect("to")],
        subject,
        body,
        received_at,
        is_read,
        attachments,
    )
    .expect("message");
    message.is_starred = is_starred;
    message
}

fn inbox_state() -> AppState {
    let messages = vec![
        message(
            "demo-msg-001",
            "CEO Update",
            "ceo@aethermail.invalid",
            "Quarterly update: the local-first mail client is on track. Review the roadmap and send comments before Friday.",
            "2026-12-15T09:00:00Z",
            (false, false),
            vec![AttachmentMetadata {
                filename: "brief.pdf".to_owned(),
                media_type: "application/pdf".to_owned(),
                size_bytes: 184_320,
            }],
        ),
        message(
            "demo-msg-002",
            "Security Alert",
            "security@aethermail.invalid",
            "A new sign-in was recorded for the fictional demo account. No action is needed for this local demo data.",
            "2026-12-14T16:30:00Z",
            (false, false),
            vec![],
        ),
        message(
            "demo-msg-003",
            "Meeting Notes",
            "planner@aethermail.invalid",
            "Notes from the planning meeting: keyboard navigation, offline search and local draft saving are the top priorities.",
            "2026-12-13T11:15:00Z",
            (true, false),
            vec![],
        ),
        message(
            "demo-msg-004",
            "Invoice Reminder",
            "billing@aethermail.invalid",
            "Fictional invoice reminder for demo purposes only.",
            "2026-12-12T08:45:00Z",
            (true, true),
            vec![],
        ),
        message(
            "demo-msg-005",
            "Release Checklist",
            "releases@aethermail.invalid",
            "Checklist: formatting, clippy, workspace tests, snapshot review and documentation links.",
            "2026-12-11T13:20:00Z",
            (false, false),
            vec![],
        ),
    ];
    let mut state = AppState::new(messages);
    state.folders = vec![
        FolderSummary {
            name: "INBOX".to_owned(),
            unread_count: 3,
        },
        FolderSummary {
            name: "Sent".to_owned(),
            unread_count: 0,
        },
        FolderSummary {
            name: "Drafts".to_owned(),
            unread_count: 0,
        },
        FolderSummary {
            name: "Archive".to_owned(),
            unread_count: 0,
        },
    ];
    state.account_id = "demo-account".to_owned();
    state
}

fn apply(state: AppState, actions: &[Action]) -> AppState {
    let mut current = state;
    for action in actions {
        current = reduce(&current, action.clone()).expect("reducer action");
    }
    current
}

fn type_text(mut state: AppState, text: &str) -> AppState {
    for character in text.chars() {
        state = reduce(&state, Action::ComposeInput(character)).expect("compose input");
    }
    state
}

fn render_buffer(
    state: &AppState,
    translator: &Translator,
    theme: &Theme,
    width: u16,
    height: u16,
) -> Buffer {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).expect("terminal");
    terminal
        .draw(|frame| render_terminal(frame, state, translator, theme))
        .expect("draw");
    terminal.backend().buffer().clone()
}

fn buffer_text(buffer: &Buffer, width: u16, height: u16) -> String {
    let mut output = String::new();
    for y in 0..height {
        let mut line = String::new();
        for x in 0..width {
            line.push_str(buffer[(x, y)].symbol());
        }
        output.push_str(line.trim_end());
        output.push('\n');
    }
    output
}

fn render_to_text_with(
    state: &AppState,
    translator: &Translator,
    theme: &Theme,
    width: u16,
    height: u16,
) -> String {
    let buffer = render_buffer(state, translator, theme, width, height);
    buffer_text(&buffer, width, height)
}

fn render_to_text(state: &AppState, width: u16, height: u16) -> String {
    let translator = translator();
    let theme = Theme::default();
    render_to_text_with(state, &translator, &theme, width, height)
}

fn assert_snapshot(name: &str, actual: &str) {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("snapshots");
    let path = directory.join(format!("{name}.snap"));
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        fs::create_dir_all(&directory).expect("snapshot directory");
        fs::write(&path, actual).expect("write snapshot");
        return;
    }
    let expected = fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "missing snapshot {} ({error}); run with UPDATE_SNAPSHOTS=1 after reviewing output",
            path.display()
        )
    });
    assert_eq!(
        actual,
        expected.replace("\r\n", "\n"),
        "snapshot mismatch: {name}"
    );
}

#[test]
fn snapshot_main_inbox_layout() {
    let state = inbox_state();
    assert_snapshot("main_inbox", &render_to_text(&state, 100, 24));
}

#[test]
fn snapshot_message_viewer() {
    let state = apply(inbox_state(), &[Action::OpenMessage]);
    assert_snapshot("message_viewer", &render_to_text(&state, 100, 24));
}

#[test]
fn snapshot_compose_screen() {
    let state = apply(inbox_state(), &[Action::ComposeNew]);
    let state = type_text(state, "team@aethermail.invalid");
    let state = apply(state, &[Action::ComposeNextField]);
    let state = type_text(state, "Local draft");
    let state = apply(state, &[Action::ComposeNextField]);
    let state = type_text(state, "Review the release checklist.");
    let state = apply(state, &[Action::ComposeNewline]);
    let state = type_text(state, "No message is sent.");
    assert_eq!(state.compose_field, ComposeField::Body);
    assert_snapshot("compose_screen", &render_to_text(&state, 100, 24));
}

#[test]
fn snapshot_search_results() {
    let mut state = apply(inbox_state(), &[Action::OpenSearch]);
    for character in "invoice".chars() {
        state = reduce(&state, Action::SearchInput(character)).expect("search input");
    }
    let results = vec![
        SearchResultItem {
            id: "demo-msg-004".to_owned(),
            folder: "INBOX".to_owned(),
            subject: "Invoice Reminder".to_owned(),
            sender: "billing@aethermail.invalid".to_owned(),
            received_at: "2026-12-12T08:45:00Z".to_owned(),
            snippet: "Fictional [invoice] reminder for demo purposes only.".to_owned(),
        },
        SearchResultItem {
            id: "demo-msg-001".to_owned(),
            folder: "INBOX".to_owned(),
            subject: "CEO Update".to_owned(),
            sender: "ceo@aethermail.invalid".to_owned(),
            received_at: "2026-12-15T09:00:00Z".to_owned(),
            snippet: "... review the roadmap and send [comments] ...".to_owned(),
        },
    ];
    state = reduce(&state, Action::SearchCompleted(results)).expect("results");
    assert_snapshot("search_results", &render_to_text(&state, 100, 24));
}

#[test]
fn snapshot_command_palette() {
    let state = apply(inbox_state(), &[Action::OpenPalette]);
    assert_snapshot("command_palette", &render_to_text(&state, 100, 24));
}

#[test]
fn snapshot_help_overlay() {
    let state = apply(inbox_state(), &[Action::OpenHelp]);
    assert_snapshot("help_overlay", &render_to_text(&state, 100, 24));
}

#[test]
fn snapshot_empty_inbox() {
    let mut state = AppState::new(vec![]);
    state.folders = vec![
        FolderSummary {
            name: "INBOX".to_owned(),
            unread_count: 0,
        },
        FolderSummary {
            name: "Sent".to_owned(),
            unread_count: 0,
        },
        FolderSummary {
            name: "Drafts".to_owned(),
            unread_count: 0,
        },
        FolderSummary {
            name: "Archive".to_owned(),
            unread_count: 0,
        },
    ];
    assert_snapshot("empty_inbox", &render_to_text(&state, 100, 24));
}

#[test]
fn snapshot_compact_layout() {
    let state = inbox_state();
    assert_snapshot("compact_layout", &render_to_text(&state, 70, 20));
}

#[test]
fn small_sizes_and_untrusted_content_are_safe() {
    let malicious = message(
        "malicious",
        "Subject \u{1b}[31mred",
        "sender@aethermail.invalid",
        "Body \u{1b}[32mgreen\u{7}\n\u{202E}rtl",
        "2026-12-15T09:00:00Z",
        (false, false),
        vec![AttachmentMetadata {
            filename: "bad\u{1b}[0m.pdf".to_owned(),
            media_type: "application/pdf".to_owned(),
            size_bytes: 100,
        }],
    );
    let state = apply(AppState::new(vec![malicious]), &[Action::OpenMessage]);
    let rendered = render_to_text(&state, 80, 20);
    assert!(!rendered.contains('\u{1b}'));
    assert!(rendered.contains("\\u{1b}"));
    assert!(!rendered.contains('\u{202E}'));

    for (width, height) in [(20, 5), (40, 12), (53, 10), (54, 10), (88, 10)] {
        let text = render_to_text(&inbox_state(), width, height);
        assert_eq!(text.lines().count(), usize::from(height));
    }

    let oversized = message(
        "oversized",
        "Large body",
        "sender@aethermail.invalid",
        &"x".repeat(400_000),
        "2026-12-15T09:00:00Z",
        (false, false),
        vec![],
    );
    let opened = apply(AppState::new(vec![oversized]), &[Action::OpenMessage]);
    let rendered = render_to_text(&opened, 60, 16);
    assert_eq!(rendered.lines().count(), 16);
    assert!(rendered.len() < 20_000);
}

#[test]
fn backup_status_shows_never_today_and_age() {
    let never = render_to_text(&inbox_state(), 100, 24);
    assert!(never.contains("Backup: never"));

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs();
    let today = apply(inbox_state(), &[Action::SetKeyBackupAt(Some(now))]);
    assert!(render_to_text(&today, 100, 24).contains("Backup: today"));

    let three_days = apply(
        inbox_state(),
        &[Action::SetKeyBackupAt(Some(now.saturating_sub(3 * 86_400)))],
    );
    assert!(render_to_text(&three_days, 100, 24).contains("Backup: 3d ago"));
}

#[test]
fn rtl_mirrors_pane_layout_without_claimed_translation() {
    let ltr = translator();
    let rtl = Translator::new(Locale::parse("ar").expect("Arabic locale")).expect("translator");
    assert_eq!(ltr.locale().direction(), TextDirection::Ltr);
    assert_eq!(rtl.locale().direction(), TextDirection::Rtl);

    let state = inbox_state();
    let ltr_text = render_to_text_with(&state, &ltr, &Theme::default(), 100, 24);
    let rtl_text = render_to_text_with(&state, &rtl, &Theme::default(), 100, 24);
    let ltr_header = ltr_text.lines().next().expect("LTR header");
    let rtl_header = rtl_text.lines().next().expect("RTL header");

    let ltr_folder = ltr_header.find("┌Folders").expect("LTR folder pane");
    let ltr_messages = ltr_header.find("┌Messages").expect("LTR message pane");
    let ltr_viewer = ltr_header.find("┌Message─").expect("LTR viewer pane");
    assert!(ltr_folder < ltr_messages && ltr_messages < ltr_viewer);

    let rtl_folder = rtl_header.find("┌Folders").expect("RTL folder pane");
    let rtl_messages = rtl_header.find("┌Messages").expect("RTL message pane");
    let rtl_viewer = rtl_header.find("┌Message─").expect("RTL viewer pane");
    assert!(rtl_viewer < rtl_messages && rtl_messages < rtl_folder);

    for pane in ["Inbox (3)", "CEO Update", "Select a message to read"] {
        assert!(rtl_text.contains(pane), "missing pane content: {pane}");
    }
    assert!(
        !rtl_text
            .chars()
            .any(|character| ('\u{0600}'..='\u{06FF}').contains(&character)),
        "Arabic locale must fall back to English text, not invent Arabic labels"
    );

    let ltr_compact = render_to_text_with(&state, &ltr, &Theme::default(), 70, 20);
    let rtl_compact = render_to_text_with(&state, &rtl, &Theme::default(), 70, 20);
    let ltr_compact_header = ltr_compact.lines().next().expect("LTR compact header");
    let rtl_compact_header = rtl_compact.lines().next().expect("RTL compact header");
    assert!(ltr_compact_header.find("┌Folders") < ltr_compact_header.find("┌Messages"));
    assert!(rtl_compact_header.find("┌Messages") < rtl_compact_header.find("┌Folders"));
}

#[test]
fn high_contrast_keeps_non_colour_focus_and_status_markers() {
    let state = inbox_state();
    let theme = Theme::for_name("high-contrast");
    let buffer = render_buffer(&state, &translator(), &theme, 100, 24);
    let rendered = buffer_text(&buffer, 100, 24);
    assert!(rendered.contains("[ACTIVE]"));
    assert!(rendered.contains("> "));
    assert!(rendered.contains("[U]"));
    assert!(rendered.contains("[ ]*"));
    assert!(
        buffer
            .content
            .iter()
            .any(|cell| cell.modifier.contains(Modifier::REVERSED)),
        "selected rows must keep a reverse-video cue in high contrast"
    );
    assert!(
        buffer.content.iter().any(|cell| cell.fg == Color::White),
        "high-contrast text must use the bright base colour"
    );

    let error_state = apply(
        inbox_state(),
        &[Action::Notify(Notification {
            kind: NotificationKind::Error,
            key: "error.storage_unavailable",
        })],
    );
    let error_text = render_to_text_with(&error_state, &translator(), &theme, 140, 24);
    assert!(error_text.contains("[ERR] Local storage is unavailable"));
}
