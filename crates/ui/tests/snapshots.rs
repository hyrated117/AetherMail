// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Ratatui TestBackend snapshots and rendering security tests.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use aethermail_core::{
    AccountId, Action, AppState, AttachmentMetadata, ComposeField, EmailAddress, FolderId,
    FolderSummary, Message, MessageId, SearchResultItem, ThreadId, reduce,
};
use aethermail_localization::{Locale, Translator};
use aethermail_ui::Theme;
use aethermail_ui::render_terminal;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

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

fn render_to_text(state: &AppState, width: u16, height: u16) -> String {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).expect("terminal");
    let translator = translator();
    let theme = Theme::default();
    terminal
        .draw(|frame| render_terminal(frame, state, &translator, &theme))
        .expect("draw");
    let buffer = terminal.backend().buffer();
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
    state = reduce(
        &state,
        Action::SearchCompleted {
            results,
            next_offset: None,
        },
    )
    .expect("results");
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
fn required_responsive_sizes_render_without_overflow() {
    let inbox = inbox_state();
    let viewer = apply(inbox_state(), &[Action::OpenMessage]);
    let compose = apply(
        inbox_state(),
        &[Action::ComposeNew, Action::ComposeNextField],
    );
    let mut search = apply(inbox_state(), &[Action::OpenSearch]);
    search = reduce(
        &search,
        Action::SearchCompleted {
            results: vec![SearchResultItem {
                id: "demo-msg-004".to_owned(),
                folder: "INBOX".to_owned(),
                subject: "A long subject that must be fitted into narrow terminals".to_owned(),
                sender: "billing@aethermail.invalid".to_owned(),
                received_at: "2026-12-12T08:45:00Z".to_owned(),
                snippet: "A long snippet with safe text that should fit the available width"
                    .to_owned(),
            }],
            next_offset: Some(50),
        },
    )
    .expect("search results");
    let palette = apply(inbox_state(), &[Action::OpenPalette]);
    let help = apply(inbox_state(), &[Action::OpenHelp]);

    for (width, height) in [(120, 40), (80, 24), (60, 20), (40, 15)] {
        for (name, state) in [
            ("inbox", &inbox),
            ("viewer", &viewer),
            ("compose", &compose),
            ("search", &search),
            ("palette", &palette),
            ("help", &help),
        ] {
            let text = render_to_text(state, width, height);
            assert_eq!(
                text.lines().count(),
                usize::from(height),
                "{name} at {width}x{height} must fill exactly the terminal height"
            );
            for line in text.lines() {
                assert!(
                    line.chars().count() <= usize::from(width),
                    "{name} at {width}x{height} overflowed: {line:?}"
                );
            }
        }
        let inbox_text = render_to_text(&inbox, width, height);
        if width >= 96 {
            assert!(inbox_text.contains("Folders"));
            assert!(inbox_text.contains("Messages"));
            assert!(inbox_text.contains("Message"));
        } else if width >= 56 {
            assert!(inbox_text.contains("Folders"));
            assert!(inbox_text.contains("Messages"));
            assert!(!inbox_text.contains("From"));
        } else {
            assert!(!inbox_text.contains("Folders"));
            assert!(inbox_text.contains("Messages"));
        }
    }
}

#[test]
#[ignore = "performance measurement"]
fn measure_large_inbox_rendering() {
    const MESSAGES: usize = 10_000;
    const ITERATIONS: usize = 20;
    let messages: Vec<Message> = (0..MESSAGES)
        .map(|index| {
            message(
                &format!("perf-{index:05}"),
                &format!("Performance message {index}"),
                "sender@aethermail.invalid",
                "Offline local body for render measurement.",
                "2026-12-15T09:00:00Z",
                (index % 2 == 0, false),
                vec![],
            )
        })
        .collect();
    let mut state = AppState::new(messages);
    state.selected_index = Some(MESSAGES / 2);
    state.scroll.messages = MESSAGES / 2;
    let start = Instant::now();
    let mut last = String::new();
    for _ in 0..ITERATIONS {
        last = render_to_text(&state, 120, 40);
    }
    let elapsed = start.elapsed();
    assert_eq!(last.lines().count(), 40);
    println!(
        "measurement ui_render messages={MESSAGES} size=120x40 iterations={ITERATIONS} total_ms={:.2} avg_ms={:.3}",
        elapsed.as_secs_f64() * 1000.0,
        elapsed.as_secs_f64() * 1000.0 / ITERATIONS as f64
    );
}
