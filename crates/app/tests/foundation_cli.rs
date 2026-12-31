// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "aethermail-foundation-{label}-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
        let _ = fs::remove_file(test_key_file(&self.0));
    }
}

fn test_key_file(data_dir: &std::path::Path) -> PathBuf {
    let mut value = data_dir.as_os_str().to_os_string();
    value.push(".test-keyring.json");
    PathBuf::from(value)
}

fn run(data_dir: &std::path::Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_aethermail"))
        .env("AETHERMAIL_DATA_DIR", data_dir)
        .env("AETHERMAIL_TEST_KEY_FILE", test_key_file(data_dir))
        .args(args)
        .output()
        .expect("run aethermail")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn help_version_and_safe_mode_flags_work() {
    let dir = TempDir::new("flags");

    let help = run(&dir.0, &["--help"]);
    assert!(help.status.success());
    let help_text = stdout(&help);
    assert!(help_text.contains("Usage: aethermail"));
    assert!(help_text.contains("--safe-mode"));

    let version = run(&dir.0, &["--version"]);
    assert!(version.status.success());
    assert!(stdout(&version).contains("aethermail 0.1.0"));

    let safe = run(&dir.0, &["--safe-mode", "status"]);
    assert!(safe.status.success());
    let safe_text = stdout(&safe);
    assert!(safe_text.contains("Mode: safe mode"));
    assert!(safe_text.contains("Allowed capabilities: none"));
    assert!(!dir.0.join("aethermail.sqlite").exists());
}

#[test]
fn mock_mailbox_command_lists_five_deterministic_messages() {
    let dir = TempDir::new("mock-mailbox");
    let first = run(&dir.0, &["mock-mailbox"]);
    let second = run(&dir.0, &["mock-mailbox"]);
    assert!(first.status.success());
    let text = stdout(&first);
    for subject in [
        "CEO Update",
        "Security Alert",
        "Meeting Notes",
        "Invoice Reminder",
        "Release Checklist",
    ] {
        assert!(text.contains(subject), "{subject}");
    }
    assert_eq!(stdout(&first), stdout(&second));
    assert!(text.contains(".invalid"));
    assert!(!text.contains("gmail.com"));
}

#[test]
fn safe_mode_ignores_unsafe_config_file_at_runtime() {
    let dir = TempDir::new("safe-config");
    let config_path = dir.0.join("unsafe.toml");
    fs::write(
        &config_path,
        "[security]\nai_enabled = true\nplugins_enabled = true\ntelemetry_enabled = true\n",
    )
    .expect("write unsafe config");

    let standard = run(
        &dir.0,
        &[
            "--config",
            config_path.to_str().expect("utf-8 path"),
            "status",
        ],
    );
    assert!(standard.status.success());
    assert!(
        stdout(&standard)
            .contains("Allowed capabilities: mail.sync, mail.send, ai.local, ai.cloud")
    );

    let safe = run(
        &dir.0,
        &[
            "--safe-mode",
            "--config",
            config_path.to_str().expect("utf-8 path"),
            "status",
        ],
    );
    assert!(safe.status.success());
    let safe_text = stdout(&safe);
    assert!(safe_text.contains("Mode: safe mode"));
    assert!(safe_text.contains("Allowed capabilities: none"));
}

#[test]
fn safe_mode_starts_with_corrupted_config_and_keybindings() {
    let dir = TempDir::new("safe-corrupt");
    let config_path = dir.0.join("corrupt.toml");
    let keybindings_path = dir.0.join("corrupt-keybindings.toml");
    fs::write(&config_path, "this is = [not valid toml\n\u{0}").expect("write corrupt config");
    fs::write(
        &keybindings_path,
        "[bindings\ninbox = [\"Ctrl+C = Quit\"]\n",
    )
    .expect("write corrupt keybindings");

    let standard = run(
        &dir.0,
        &[
            "--config",
            config_path.to_str().expect("utf-8 path"),
            "--keybindings",
            keybindings_path.to_str().expect("utf-8 path"),
            "status",
        ],
    );
    assert!(!standard.status.success());

    let safe = run(
        &dir.0,
        &[
            "--safe-mode",
            "--config",
            config_path.to_str().expect("utf-8 path"),
            "--keybindings",
            keybindings_path.to_str().expect("utf-8 path"),
            "status",
        ],
    );
    assert!(safe.status.success());
    let safe_text = stdout(&safe);
    assert!(safe_text.contains("Mode: safe mode"));
    assert!(safe_text.contains("Allowed capabilities: none"));
}

#[test]
fn safe_mode_ignores_malformed_keybindings_for_terminal_startup() {
    let dir = TempDir::new("safe-keymap");
    let keybindings_path = dir.0.join("malformed-keybindings.toml");
    fs::write(
        &keybindings_path,
        "[bindings]\nglobal = [\"Ctrl+C = Quit\"]\n",
    )
    .expect("write keybindings");
    let config_path = dir.0.join("malformed-config.toml");
    fs::write(&config_path, "\u{0}\u{1}not toml").expect("write config");
    let standard = run(
        &dir.0,
        &[
            "--config",
            config_path.to_str().expect("utf-8 path"),
            "status",
        ],
    );
    assert!(!standard.status.success());
    let safe = run(
        &dir.0,
        &[
            "--safe-mode",
            "--config",
            config_path.to_str().expect("utf-8 path"),
            "--keybindings",
            keybindings_path.to_str().expect("utf-8 path"),
            "status",
        ],
    );
    assert!(safe.status.success());
}
