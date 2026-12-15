// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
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

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout is UTF-8")
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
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
    assert!(text.contains("Secret store: interface only; no native backend yet"));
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
