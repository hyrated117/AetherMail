// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

struct TestDir(PathBuf);

impl TestDir {
    fn new(label: &str) -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock is before the Unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "aethermail-cli-{label}-{}-{unique}",
            std::process::id()
        ));
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(data_dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_aethermail"))
        .env("AETHERMAIL_DATA_DIR", data_dir)
        .args(args)
        .output()
        .expect("run aethermail")
}

fn run_with_input(data_dir: &Path, args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_aethermail"))
        .env("AETHERMAIL_DATA_DIR", data_dir)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run aethermail");

    {
        let mut stdin = child.stdin.take().expect("open stdin");
        stdin.write_all(input.as_bytes()).expect("write stdin");
    }

    child.wait_with_output().expect("wait for aethermail")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout is UTF-8")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn message_json(
    id: &str,
    account_id: &str,
    received_at: &str,
    subject: &str,
    body: &str,
) -> String {
    serde_json::json!({
        "id": id,
        "account_id": account_id,
        "folder": "INBOX",
        "remote_uid": format!("uid-{id}"),
        "subject": subject,
        "sender": "sender@example.com",
        "recipients": "recipient@example.com",
        "body": body,
        "received_at": received_at,
        "is_read": false
    })
    .to_string()
}

#[test]
fn status_reports_the_foundation_state() {
    let dir = TestDir::new("status");
    let output = run(dir.path(), &["status"]);

    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("Mode: standard"));
    assert!(text.contains("Allowed capabilities: mail.sync, mail.send"));
    assert!(text.contains("Denied capabilities: ai.local, ai.cloud, plugins, telemetry"));
    assert!(text.contains("Secret store: OS backend exists; not wired into startup or CLI yet"));
    assert!(dir.path().join("audit.jsonl").is_file());
}

#[test]
fn safe_mode_denies_every_capability_and_is_audited() {
    let dir = TestDir::new("safe-mode");
    let output = run(dir.path(), &["status", "--safe-mode"]);

    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("Mode: safe mode"));
    assert!(text.contains("Allowed capabilities: none"));
    assert!(text.contains(
        "Denied capabilities: mail.sync, mail.send, ai.local, ai.cloud, plugins, telemetry"
    ));

    let raw = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit log");
    let record: serde_json::Value = serde_json::from_str(raw.lines().next().expect("audit event"))
        .expect("audit event is valid JSON");
    assert_eq!(record["action"], "app_started");
    assert!(
        record["detail"]
            .as_str()
            .expect("audit detail is text")
            .contains("mode=safe_mode")
    );
}

#[test]
fn policy_lists_builtin_decisions() {
    let dir = TestDir::new("policy");
    let output = run(dir.path(), &["policy"]);

    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("Policy mode: standard"));
    assert!(text.contains("mail.sync"));
    assert!(text.contains("ai.local"));
    assert!(text.contains("ai.cloud"));
    assert!(text.contains("telemetry"));
    assert!(
        text.lines()
            .any(|line| line.split_whitespace().take(2).eq(["ai.local", "deny"]))
    );
    assert!(text.contains("do not mean the feature is implemented"));
}

#[test]
fn audit_shows_only_the_requested_number_of_recent_events() {
    let dir = TestDir::new("audit");
    let previous = run(dir.path(), &["status"]);
    assert_success(&previous);
    let output = run(dir.path(), &["audit", "--limit", "2"]);

    assert_success(&output);
    let text = stdout(&output);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("app_started"));
    assert!(lines[0].contains("version=0.1.0; mode=standard"));
    assert!(lines[1].contains("storage_opened"));
    assert!(lines[1].contains("schema=1"));
}

#[test]
fn storage_commands_work_through_the_core_guard() {
    let dir = TestDir::new("storage-round-trip");
    for (id, subject, body, received_at) in [
        ("m1", "First message", "Plain body", "2026-12-01T10:00:00Z"),
        (
            "m2",
            "Invoice for December",
            "Please pay the invoice.",
            "2026-12-02T10:00:00Z",
        ),
    ] {
        let input = message_json(id, "account-1", received_at, subject, body);
        let output = run_with_input(dir.path(), &["storage", "add"], &input);
        assert_success(&output);
        assert!(stdout(&output).contains(&format!("Added message {id} in account account-1.")));
    }

    let list = run(
        dir.path(),
        &["storage", "list", "account-1", "INBOX", "--limit", "10"],
    );
    assert_success(&list);
    let listed = stdout(&list);
    let m2_position = listed.find("m2").expect("m2 is listed");
    let m1_position = listed.find("m1").expect("m1 is listed");
    assert!(m2_position < m1_position);
    assert!(listed.contains("Invoice for December"));
    assert!(listed.contains("unread"));
    assert!(!listed.contains("Next cursor:"));

    let search = run(
        dir.path(),
        &["storage", "search", "account-1", "invoice", "--limit", "10"],
    );
    assert_success(&search);
    let searched = stdout(&search);
    assert!(searched.contains("m2"));
    assert!(
        searched
            .lines()
            .any(|line| line.starts_with("  ") && line.to_lowercase().contains("invoice"))
    );
    assert!(!searched.contains("m1"));

    let show = run(dir.path(), &["storage", "show", "account-1", "m1"]);
    assert_success(&show);
    let shown = stdout(&show);
    assert!(shown.contains("Id: m1"));
    assert!(shown.contains("Subject: First message"));
    assert!(shown.contains("Body:\nPlain body\n"));

    let delete = run(dir.path(), &["storage", "delete", "account-1", "m1"]);
    assert_success(&delete);
    assert!(stdout(&delete).contains("Deleted message m1 in account account-1."));

    let missing = run(dir.path(), &["storage", "show", "account-1", "m1"]);
    assert!(!missing.status.success());
    assert!(stderr(&missing).contains("message m1 was not found in account account-1"));

    let audit = run(dir.path(), &["audit", "--limit", "50"]);
    assert_success(&audit);
    let events = stdout(&audit);
    assert!(events.contains("storage_write"));
    assert!(events.contains("operation=insert; account=account-1; message=m1"));
    assert!(events.contains("operation=delete; account=account-1; message=m1"));
    assert!(!events.contains("Plain body"));
    assert!(!events.contains("Please pay the invoice."));
}

#[test]
fn safe_mode_denies_storage_commands_and_does_not_open_storage() {
    let dir = TestDir::new("storage-safe");
    let list = run(
        dir.path(),
        &["--safe-mode", "storage", "list", "account-1", "INBOX"],
    );
    assert!(!list.status.success());
    assert!(
        stderr(&list)
            .contains("storage access denied by policy: operation=list; capability=mail.sync")
    );

    let add = run_with_input(
        dir.path(),
        &["--safe-mode", "storage", "add"],
        &message_json("m1", "account-1", "2026-12-01T10:00:00Z", "Subject", "Body"),
    );
    assert!(!add.status.success());
    assert!(
        stderr(&add)
            .contains("storage access denied by policy: operation=insert; capability=mail.sync")
    );

    assert!(!dir.path().join("aethermail.sqlite").exists());
    let raw = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit log");
    assert!(raw.contains("\"action\":\"storage_denied\""));
    assert!(raw.contains(
        "operation=list; account=account-1; folder=INBOX; limit=20; capability=mail.sync; mode=safe_mode"
    ));
}

#[test]
fn storage_list_paginates_with_a_cursor() {
    let dir = TestDir::new("storage-pages");
    for index in 1..=3 {
        let input = message_json(
            &format!("m{index}"),
            "account-1",
            &format!("2026-12-0{index}T10:00:00Z"),
            &format!("Message {index}"),
            "Body",
        );
        let output = run_with_input(dir.path(), &["storage", "add"], &input);
        assert_success(&output);
    }

    let first = run(
        dir.path(),
        &["storage", "list", "account-1", "INBOX", "--limit", "2"],
    );
    assert_success(&first);
    let first_page = stdout(&first);
    assert!(first_page.lines().any(|line| line.contains("  m3  ")));
    assert!(first_page.lines().any(|line| line.contains("  m2  ")));
    assert!(!first_page.lines().any(|line| line.contains("  m1  ")));
    assert!(
        first_page
            .contains("Next cursor: --cursor-received-at 2026-12-02T10:00:00Z --cursor-id m2")
    );

    let second = run(
        dir.path(),
        &[
            "storage",
            "list",
            "account-1",
            "INBOX",
            "--limit",
            "2",
            "--cursor-received-at",
            "2026-12-02T10:00:00Z",
            "--cursor-id",
            "m2",
        ],
    );
    assert_success(&second);
    let second_page = stdout(&second);
    assert!(second_page.lines().any(|line| line.contains("  m1  ")));
    assert!(!second_page.lines().any(|line| line.contains("  m2  ")));
    assert!(!second_page.contains("Next cursor:"));

    let incomplete = run(
        dir.path(),
        &["storage", "list", "account-1", "INBOX", "--cursor-id", "m2"],
    );
    assert!(!incomplete.status.success());
    assert!(
        stderr(&incomplete).contains("--cursor-received-at and --cursor-id must be used together")
    );
}

#[test]
fn storage_add_rejects_bad_input() {
    let dir = TestDir::new("storage-bad-input");
    let bad_json = run_with_input(dir.path(), &["storage", "add"], "{not json");
    assert!(!bad_json.status.success());
    assert!(stderr(&bad_json).contains("invalid message JSON"));

    let wrong_type = run_with_input(dir.path(), &["storage", "add"], "\"secret message body\"");
    assert!(!wrong_type.status.success());
    let error = stderr(&wrong_type);
    assert!(error.contains("invalid message JSON at line 1, column "));
    assert!(!error.contains("secret message body"));

    let missing_field = run_with_input(dir.path(), &["storage", "add"], r#"{"id":"m1"}"#);
    assert!(!missing_field.status.success());
    assert!(stderr(&missing_field).contains("invalid message JSON"));

    let unknown_field = run_with_input(
        dir.path(),
        &["storage", "add"],
        r#"{"id":"m1","account_id":"account-1","folder":"INBOX","subject":"S","sender":"s@example.com","recipients":"r@example.com","body":"B","received_at":"2026-12-01T10:00:00Z","unexpected":true}"#,
    );
    assert!(!unknown_field.status.success());
    assert!(stderr(&unknown_field).contains("invalid message JSON"));

    let empty_id = run_with_input(
        dir.path(),
        &["storage", "add"],
        &message_json("", "account-1", "2026-12-01T10:00:00Z", "Subject", "Body"),
    );
    assert!(!empty_id.status.success());
    assert!(stderr(&empty_id).contains("message id must not be empty"));

    let list = run(dir.path(), &["storage", "list", "account-1", "INBOX"]);
    assert_success(&list);
    assert!(stdout(&list).contains("No messages found."));
}

#[test]
fn storage_output_escapes_terminal_control_characters() {
    let dir = TestDir::new("storage-escapes");
    let input = message_json(
        "m1",
        "account-1",
        "2026-12-01T10:00:00Z",
        "Subject \u{1b}[31mred",
        "Body \u{1b}[32mgreen\nSecond line",
    );
    let add = run_with_input(dir.path(), &["storage", "add"], &input);
    assert_success(&add);

    for args in [
        vec!["storage", "list", "account-1", "INBOX"],
        vec!["storage", "show", "account-1", "m1"],
        vec!["storage", "search", "account-1", "green"],
    ] {
        let output = run(dir.path(), &args);
        assert_success(&output);
        let text = stdout(&output);
        assert!(!text.contains('\u{1b}'), "{args:?}");
    }

    let list = stdout(&run(dir.path(), &["storage", "list", "account-1", "INBOX"]));
    assert!(list.contains("\\u{1b}"));

    let show = stdout(&run(dir.path(), &["storage", "show", "account-1", "m1"]));
    assert!(show.contains("\\u{1b}"));
    assert!(show.contains("Second line"));

    let control_folder = run(
        dir.path(),
        &["storage", "list", "account-1", "INBOX\u{1b}[31m"],
    );
    assert_success(&control_folder);

    let audit = run(dir.path(), &["audit", "--limit", "20"]);
    assert_success(&audit);
    let events = stdout(&audit);
    assert!(!events.contains('\u{1b}'));
    assert!(events.contains("folder=INBOX\\u{1b}[31m"));
}
