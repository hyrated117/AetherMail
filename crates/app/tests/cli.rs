// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use aethermail_security::{
    DatabaseKey, STORAGE_KEY_ID_FILE_NAME, SecretValue, recovery_phrase as security_recovery_phrase,
};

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
        let _ = fs::remove_file(test_key_file(&self.0));
    }
}

fn test_key_file(data_dir: &Path) -> PathBuf {
    let mut value = data_dir.as_os_str().to_os_string();
    value.push(".test-keyring.json");
    PathBuf::from(value)
}

fn run(data_dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_aethermail"))
        .env("AETHERMAIL_DATA_DIR", data_dir)
        .env("AETHERMAIL_TEST_KEY_FILE", test_key_file(data_dir))
        .args(args)
        .output()
        .expect("run aethermail")
}

fn run_with_input(data_dir: &Path, args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_aethermail"))
        .env("AETHERMAIL_DATA_DIR", data_dir)
        .env("AETHERMAIL_TEST_KEY_FILE", test_key_file(data_dir))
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

fn migrated_dir(label: &str) -> TestDir {
    let dir = TestDir::new(label);
    create_plaintext_database(dir.path());
    let migrate = run(dir.path(), &["storage", "migrate", "--confirm"]);
    assert_success(&migrate);
    dir
}

fn crash_marker(data_dir: &Path) -> PathBuf {
    data_dir.join(".crash-marker")
}

fn wait_for_crash_marker(path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !path.exists() {
        assert!(
            Instant::now() < deadline,
            "the crashing process did not reach its crash point"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

fn spawn_crashing_command(data_dir: &Path, args: &[&str], crash_point: &str) -> (Child, PathBuf) {
    let marker = crash_marker(data_dir);
    let _ = fs::remove_file(&marker);
    let child = Command::new(env!("CARGO_BIN_EXE_aethermail"))
        .env("AETHERMAIL_DATA_DIR", data_dir)
        .env("AETHERMAIL_TEST_KEY_FILE", test_key_file(data_dir))
        .env("AETHERMAIL_CRASH_POINT", crash_point)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn crashing aethermail");
    (child, marker)
}

#[cfg(debug_assertions)]
#[test]
fn process_crash_during_plaintext_migration_recovers_on_next_run() {
    let dir = TestDir::new("process-crash-migrate");
    create_plaintext_database(dir.path());

    let (mut child, marker) = spawn_crashing_command(
        dir.path(),
        &["storage", "migrate", "--confirm"],
        "AfterRenameToOld",
    );
    wait_for_crash_marker(&marker);
    child.kill().expect("kill crashing migration");
    let _ = child.wait();

    let status = run(dir.path(), &["status"]);
    assert!(!status.status.success());
    assert!(stderr(&status).contains("incomplete migration"));

    let first = run(dir.path(), &["storage", "migrate", "--confirm"]);
    assert!(!first.status.success());
    assert!(stderr(&first).contains("storage migration did not complete"));

    let second = run(dir.path(), &["storage", "migrate", "--confirm"]);
    assert_success(&second);
    let status = run(dir.path(), &["status"]);
    assert_success(&status);
    assert!(!dir.path().join("aethermail.sqlite.plaintext-old").exists());
}

#[cfg(debug_assertions)]
#[test]
fn process_crash_during_key_rotation_recovers_on_next_run() {
    let dir = migrated_dir("process-crash-rotate");

    let (mut child, marker) = spawn_crashing_command(
        dir.path(),
        &["storage", "key", "rotate", "--confirm"],
        "AfterRenameTempToActive",
    );
    wait_for_crash_marker(&marker);
    child.kill().expect("kill crashing rotation");
    let _ = child.wait();

    let status = run(dir.path(), &["status"]);
    assert_success(&status);
    assert!(!dir.path().join("aethermail.sqlite.rotation-old").exists());
    assert!(!dir.path().join("aethermail.sqlite.rotation-tmp").exists());
}

fn recovery_phrase(dir: &Path) -> String {
    let key_id =
        fs::read_to_string(dir.join(STORAGE_KEY_ID_FILE_NAME)).expect("read storage key id");
    let key_id_hex = key_id.strip_prefix("v1:").expect("storage key id prefix");
    let secret_id = format!("storage.sqlite.{key_id_hex}.key");
    let values: std::collections::BTreeMap<String, String> =
        serde_json::from_slice(&fs::read(test_key_file(dir)).expect("read test key store"))
            .expect("parse test key store");
    let encoded = values.get(&secret_id).expect("active database key");
    let key = DatabaseKey::decode(&SecretValue::new(encoded.clone())).expect("decode database key");
    security_recovery_phrase(&key)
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
    assert!(text.contains(
        "Secret store: OS credential store; holds the database key for encrypted local storage"
    ));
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
    assert!(lines[1].contains("schema=2"));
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
    assert!(events.contains("operation=insert; account=redacted; message=m1"));
    assert!(events.contains("operation=delete; account=redacted; message=m1"));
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
        "operation=list; account=redacted; folder=INBOX; limit=20; capability=mail.sync; mode=safe_mode"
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
fn storage_cursor_output_shell_quotes_unsafe_values() {
    let dir = TestDir::new("storage-cursor-quote");
    let crafted_id = "m2; echo 'PWNED'";
    let crafted_time = "2026-12-02T10:00:00Z; echo PWNED";
    for input in [
        message_json(crafted_id, "account-1", crafted_time, "Crafted", "Body"),
        message_json("m1", "account-1", "2026-12-01T10:00:00Z", "Older", "Body"),
    ] {
        let output = run_with_input(dir.path(), &["storage", "add"], &input);
        assert_success(&output);
    }

    let first = run(
        dir.path(),
        &["storage", "list", "account-1", "INBOX", "--limit", "1"],
    );
    assert_success(&first);
    let first_page = stdout(&first);
    let cursor_line = first_page
        .lines()
        .find(|line| line.starts_with("Next cursor:"))
        .expect("cursor line");
    assert_eq!(
        cursor_line,
        "Next cursor: --cursor-received-at '2026-12-02T10:00:00Z; echo PWNED' --cursor-id 'm2; echo '\\''PWNED'\\'''"
    );

    let second = run(
        dir.path(),
        &[
            "storage",
            "list",
            "account-1",
            "INBOX",
            "--limit",
            "1",
            "--cursor-received-at",
            crafted_time,
            "--cursor-id",
            crafted_id,
        ],
    );
    assert_success(&second);
    assert!(stdout(&second).lines().any(|line| line.contains("  m1  ")));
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

#[test]
fn storage_output_escapes_bidi_controls() {
    let dir = TestDir::new("storage-bidi");
    let input = serde_json::json!({
        "id": "m1",
        "account_id": "account-1",
        "folder": "INBOX",
        "subject": "Subject \u{202E}desrever",
        "sender": "sender\u{202E}@example.com",
        "recipients": "recipient@example.com",
        "body": "Body \u{2066}hidden\u{2069}",
        "received_at": "2026-12-01T10:00:00Z",
        "is_read": false
    })
    .to_string();
    let add = run_with_input(dir.path(), &["storage", "add"], &input);
    assert_success(&add);

    for args in [
        vec!["storage", "list", "account-1", "INBOX"],
        vec!["storage", "show", "account-1", "m1"],
        vec!["storage", "search", "account-1", "hidden"],
    ] {
        let output = run(dir.path(), &args);
        assert_success(&output);
        let text = stdout(&output);
        for control in ['\u{202E}', '\u{2066}', '\u{2069}'] {
            assert!(!text.contains(control), "{args:?}");
        }
    }

    let list = stdout(&run(dir.path(), &["storage", "list", "account-1", "INBOX"]));
    assert!(list.contains("\\u{202e}"));
    assert!(list.contains("sender\\u{202e}@example.com"));

    let show = stdout(&run(dir.path(), &["storage", "show", "account-1", "m1"]));
    assert!(show.contains("Subject \\u{202e}desrever"));
    assert!(show.contains("Body \\u{2066}hidden\\u{2069}"));
}

const SCHEMA_V1: &str = include_str!("../../storage/migrations/0001_create_messages.sql");

fn create_plaintext_database(data_dir: &Path) {
    fs::create_dir_all(data_dir).expect("create data dir");
    let path = data_dir.join("aethermail.sqlite");
    let connection = rusqlite::Connection::open(&path).expect("open plaintext");
    connection
        .pragma_update(None, "journal_mode", "WAL")
        .expect("set WAL");
    connection
        .execute_batch(SCHEMA_V1)
        .expect("apply schema v1");
    connection
        .pragma_update(None, "user_version", 1)
        .expect("set schema version");
    connection
        .execute_batch(
            "INSERT INTO messages
             (id, account_id, folder, remote_uid, subject, sender, recipients, body, received_at, is_read, created_at)
             VALUES
             ('m1', 'account-1', 'INBOX', 'uid-1', 'Invoice for December', 'sender@example.com', 'to@example.com', 'Please pay the invoice.', '2026-12-01T10:00:00Z', 0, '2026-12-01T10:00:01.000Z'),
             ('m2', 'account-2', 'Sent', NULL, 'Release checklist', 'me@example.com', 'team@example.com', 'Ship the release.', '2026-12-02T10:00:00Z', 1, '2026-12-02T10:00:01.000Z');",
        )
        .expect("seed plaintext messages");
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[test]
fn storage_command_rejects_plaintext_until_confirmed_migration_runs() {
    let dir = TestDir::new("migrate-confirm");
    create_plaintext_database(dir.path());
    let path = dir.path().join("aethermail.sqlite");
    let before = fs::read(&path).expect("read plaintext");

    let blocked = run(dir.path(), &["status"]);
    assert!(!blocked.status.success());
    assert!(stderr(&blocked).contains("run 'aethermail storage migrate --confirm' to encrypt it"));

    let preview = run(dir.path(), &["storage", "migrate"]);
    assert_success(&preview);
    let text = stdout(&preview);
    assert!(text.contains("Plaintext database migration preview"));
    assert!(text.contains("Schema version: 1"));
    assert!(text.contains("Messages: 2"));
    assert!(text.contains("account-1 / INBOX: 1"));
    assert!(text.contains("account-2 / Sent: 1"));
    assert!(text.contains("Warning: the database key is stored only in the OS credential store."));
    assert!(
        text.contains("Warning: deleting old plaintext files does not guarantee physical erasure")
    );
    assert!(text.contains("No changes made."));
    assert_eq!(fs::read(&path).expect("read plaintext"), before);
    assert!(!dir.path().join("storage.key-id").exists());
    assert!(!dir.path().join("storage.lock").exists());
    assert!(!test_key_file(dir.path()).exists());

    let migrate = run(dir.path(), &["storage", "migrate", "--confirm"]);
    assert_success(&migrate);
    let result = stdout(&migrate);
    assert!(result.contains("Migration complete."));
    assert!(result.contains("Schema version: 2"));
    assert!(result.contains("Messages: 2"));
    assert!(!dir.path().join("aethermail.sqlite.plaintext-old").exists());
    assert!(!dir.path().join("aethermail.sqlite.encrypt-tmp").exists());
    assert!(dir.path().join("storage.key-id").is_file());
    assert!(test_key_file(dir.path()).is_file());
    let encrypted = fs::read(&path).expect("read encrypted");
    assert!(!contains(&encrypted, b"SQLite format 3\0"));
    assert!(!contains(&encrypted, b"Please pay the invoice."));
    assert!(!contains(&encrypted, b"Invoice for December"));

    let list = run(dir.path(), &["storage", "list", "account-1", "INBOX"]);
    assert_success(&list);
    assert!(stdout(&list).contains("Invoice for December"));
    let search = run(dir.path(), &["storage", "search", "account-1", "invoice"]);
    assert_success(&search);
    assert!(stdout(&search).contains("m1"));
    let status = run(dir.path(), &["status"]);
    assert_success(&status);

    let audit = run(dir.path(), &["audit", "--limit", "50"]);
    assert_success(&audit);
    let events = stdout(&audit);
    assert!(events.contains("migration_started"));
    assert!(events.contains("migration_completed"));
    assert!(events.contains("format_version=1; schema=2; messages=2; accounts=0; folders=0; drafts=0; preferences=0; attachments=0"));
    assert!(!events.contains("Please pay the invoice."));
    assert!(!events.contains("Invoice for December"));

    let missing = run(dir.path(), &["storage", "migrate"]);
    assert!(!missing.status.success());
    assert!(stderr(&missing).contains("no plaintext database needs migration"));
}

#[test]
fn migration_in_safe_mode_is_denied_without_touching_plaintext_or_key_files() {
    let dir = TestDir::new("migrate-safe");
    create_plaintext_database(dir.path());
    let path = dir.path().join("aethermail.sqlite");
    let before = fs::read(&path).expect("read plaintext");

    let preview = run(dir.path(), &["--safe-mode", "storage", "migrate"]);
    assert!(!preview.status.success());
    assert!(
        stderr(&preview)
            .contains("storage access denied by policy: operation=migrate; capability=mail.sync")
    );
    let confirmed = run(
        dir.path(),
        &["--safe-mode", "storage", "migrate", "--confirm"],
    );
    assert!(!confirmed.status.success());
    assert!(
        stderr(&confirmed)
            .contains("storage access denied by policy: operation=migrate; capability=mail.sync")
    );
    assert_eq!(fs::read(&path).expect("read plaintext"), before);
    assert!(!dir.path().join("storage.key-id").exists());
    assert!(!dir.path().join("storage.lock").exists());
    assert!(!test_key_file(dir.path()).exists());
    let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
    assert!(audit.contains("operation=migrate; capability=mail.sync; mode=safe_mode"));
    assert!(!audit.contains("migration_started"));
}

#[test]
fn failed_cli_migration_leaves_plaintext_active_and_audited() {
    let dir = TestDir::new("migrate-fail");
    create_plaintext_database(dir.path());
    let path = dir.path().join("aethermail.sqlite");
    {
        let connection = rusqlite::Connection::open(&path).expect("open plaintext");
        connection
            .execute_batch("CREATE TABLE unknown_table (id TEXT PRIMARY KEY);")
            .expect("add unknown table");
    }
    let before = fs::read(&path).expect("read plaintext");

    let migrate = run(dir.path(), &["storage", "migrate", "--confirm"]);
    assert!(!migrate.status.success());
    assert!(stderr(&migrate).contains("plaintext storage is not valid for migration"));
    assert_eq!(fs::read(&path).expect("read plaintext"), before);
    assert!(!dir.path().join("aethermail.sqlite.encrypt-tmp").exists());
    assert!(!dir.path().join("aethermail.sqlite.plaintext-old").exists());
    assert!(dir.path().join("storage.lock").exists());
    let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
    assert!(audit.contains("migration_failed"));
    assert!(audit.contains("reason=migration_source_invalid"));
    assert!(!audit.contains("Please pay the invoice."));
}

#[test]
fn storage_key_backup_phrase_does_not_print_plaintext_recovery_phrase() {
    let dir = migrated_dir("key-phrase");
    let backup = run(dir.path(), &["storage", "key", "backup-phrase"]);
    assert_success(&backup);
    let text = stdout(&backup);
    assert!(text.contains("Plaintext recovery phrase output is disabled."));
    assert!(text.contains("backup-file --output <path>"));
    assert!(
        !text
            .lines()
            .any(|line| line.split_whitespace().count() == 24)
    );
}

#[test]
fn storage_key_backup_file_round_trips_after_key_loss() {
    let dir = migrated_dir("key-backup-file");

    let backup_path = dir.path().join("backup.bin");
    let backup = run_with_input(
        dir.path(),
        &[
            "storage",
            "key",
            "backup-file",
            "--output",
            backup_path.to_str().unwrap(),
        ],
        "passphrase\n",
    );
    assert_success(&backup);

    // Remove only the credential-store entry by deleting the test key file.
    let _ = std::fs::remove_file(test_key_file(dir.path()));

    let recover = run_with_input(
        dir.path(),
        &[
            "storage",
            "key",
            "recover-file",
            "--input",
            backup_path.to_str().unwrap(),
        ],
        "passphrase\n",
    );
    assert_success(&recover);

    let list = run(dir.path(), &["storage", "list", "account-1", "INBOX"]);
    assert_success(&list);
    assert!(stdout(&list).contains("Invoice for December"));
}

#[cfg(target_os = "linux")]
#[test]
fn interactive_secret_input_disables_terminal_echo() {
    use std::io::Read;

    let dir = migrated_dir("key-hidden-input");
    let backup_path = dir.path().join("interactive-backup.bin");
    let secret = "hidden-passphrase-42";
    let quote = |value: &str| format!("'{}'", value.replace('\'', "'\\''"));
    let command = format!(
        "{} storage key backup-file --output {}",
        quote(env!("CARGO_BIN_EXE_aethermail")),
        quote(backup_path.to_str().expect("backup path"))
    );
    let mut child = Command::new("script")
        .env("AETHERMAIL_DATA_DIR", dir.path())
        .env("AETHERMAIL_TEST_KEY_FILE", test_key_file(dir.path()))
        .args(["-q", "-e", "-c", &command, "/dev/null"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run aethermail in a pseudo-terminal");

    let mut stdin = child.stdin.take().expect("open script stdin");
    let mut script_stdout = child.stdout.take().expect("open script stdout");
    let mut script_stderr = child.stderr.take().expect("open script stderr");
    let mut output = Vec::new();
    let mut byte = [0u8; 1];
    while !output.ends_with(b"Backup passphrase: ") {
        script_stdout
            .read_exact(&mut byte)
            .expect("read passphrase prompt");
        output.push(byte[0]);
    }
    stdin
        .write_all(format!("{secret}\n").as_bytes())
        .expect("write passphrase");
    drop(stdin);
    script_stdout
        .read_to_end(&mut output)
        .expect("read script output");
    let mut errors = Vec::new();
    script_stderr
        .read_to_end(&mut errors)
        .expect("read script errors");
    let status = child.wait().expect("wait for script");
    assert!(
        status.success(),
        "script failed: {}",
        String::from_utf8_lossy(&errors)
    );
    let text = String::from_utf8_lossy(&output);
    assert!(text.contains("Wrote backup file"), "missing output: {text}");
    assert!(!text.contains(secret), "passphrase was echoed: {text}");
    assert!(backup_path.is_file());
}

#[test]
fn storage_key_rotation_keeps_data_readable() {
    let dir = migrated_dir("key-rotate");

    let rotate = run(dir.path(), &["storage", "key", "rotate", "--confirm"]);
    assert_success(&rotate);
    assert!(stdout(&rotate).contains("Rotated database key."));

    let list = run(dir.path(), &["storage", "list", "account-1", "INBOX"]);
    assert_success(&list);
    assert!(stdout(&list).contains("Invoice for December"));
}

#[test]
fn storage_key_rotation_requires_confirm_and_warns() {
    let dir = migrated_dir("key-rotate-confirm");

    let key_file = test_key_file(dir.path());
    let key_before = fs::read(&key_file).expect("read key file");

    let preview = run(dir.path(), &["storage", "key", "rotate"]);
    assert_success(&preview);
    let text = stdout(&preview);
    assert!(
        text.contains("Old recovery phrases and backup files will stop working after rotation.")
    );
    assert!(text.contains("No changes made."));
    assert!(text.contains("aethermail storage key rotate --confirm"));
    assert_eq!(fs::read(&key_file).expect("read key file"), key_before);

    let rotate = run(dir.path(), &["storage", "key", "rotate", "--confirm"]);
    assert_success(&rotate);
    let text = stdout(&rotate);
    assert!(
        text.contains("Old recovery phrases and backup files will stop working after rotation.")
    );
    assert!(text.contains("Rotated database key."));
    assert!(text.contains("Make a new backup now"));
    assert_ne!(fs::read(&key_file).expect("read key file"), key_before);

    let list = run(dir.path(), &["storage", "list", "account-1", "INBOX"]);
    assert_success(&list);
    assert!(stdout(&list).contains("Invoice for December"));
}

#[test]
fn storage_key_check_phrase_and_file_against_active_key() {
    let dir = migrated_dir("key-check");
    let phrase = recovery_phrase(dir.path());

    let backup_path = dir.path().join("backup.bin");
    let backup_file = run_with_input(
        dir.path(),
        &[
            "storage",
            "key",
            "backup-file",
            "--output",
            backup_path.to_str().unwrap(),
        ],
        "passphrase\n",
    );
    assert_success(&backup_file);

    let key_file = test_key_file(dir.path());
    let key_before = fs::read(&key_file).expect("read key file");
    let database_before = fs::read(dir.path().join("aethermail.sqlite")).expect("read database");
    let phrase_input = format!("{phrase}\n");

    let check_phrase = run_with_input(
        dir.path(),
        &["storage", "key", "check-phrase"],
        &phrase_input,
    );
    assert_success(&check_phrase);
    assert!(stdout(&check_phrase).contains("Recovery phrase matches the active database key."));

    let check_file = run_with_input(
        dir.path(),
        &[
            "storage",
            "key",
            "check-file",
            "--input",
            backup_path.to_str().unwrap(),
        ],
        "passphrase\n",
    );
    assert_success(&check_file);
    assert!(stdout(&check_file).contains("Backup file matches the active database key."));

    assert_eq!(fs::read(&key_file).expect("read key file"), key_before);
    assert_eq!(
        fs::read(dir.path().join("aethermail.sqlite")).expect("read database"),
        database_before
    );

    let rotate = run(dir.path(), &["storage", "key", "rotate", "--confirm"]);
    assert_success(&rotate);

    let stale_phrase = run_with_input(
        dir.path(),
        &["storage", "key", "check-phrase"],
        &phrase_input,
    );
    assert!(!stale_phrase.status.success());
    assert!(stderr(&stale_phrase).contains("backup key does not match the active database key"));

    let stale_file = run_with_input(
        dir.path(),
        &[
            "storage",
            "key",
            "check-file",
            "--input",
            backup_path.to_str().unwrap(),
        ],
        "passphrase\n",
    );
    assert!(!stale_file.status.success());
    assert!(stderr(&stale_file).contains("backup key does not match the active database key"));
}

#[test]
fn storage_key_check_reports_fixed_invalid_input_errors() {
    let dir = migrated_dir("key-check-invalid");

    let invalid_phrase = run_with_input(
        dir.path(),
        &["storage", "key", "check-phrase"],
        "not a valid phrase\n",
    );
    assert!(!invalid_phrase.status.success());
    assert!(stderr(&invalid_phrase).contains("recovery phrase is invalid"));
    assert!(!stderr(&invalid_phrase).contains("storage is unreadable"));
    assert!(!stderr(&invalid_phrase).contains("not a valid phrase"));

    let backup_path = dir.path().join("backup.bin");
    let backup = run_with_input(
        dir.path(),
        &[
            "storage",
            "key",
            "backup-file",
            "--output",
            backup_path.to_str().unwrap(),
        ],
        "passphrase\n",
    );
    assert_success(&backup);

    let invalid_passphrase = run_with_input(
        dir.path(),
        &[
            "storage",
            "key",
            "check-file",
            "--input",
            backup_path.to_str().unwrap(),
        ],
        "wrong-passphrase\n",
    );
    assert!(!invalid_passphrase.status.success());
    assert!(stderr(&invalid_passphrase).contains("backup passphrase is invalid"));
    assert!(!stderr(&invalid_passphrase).contains("storage is unreadable"));
    assert!(!stderr(&invalid_passphrase).contains("wrong-passphrase"));

    let invalid_path = dir.path().join("invalid.bin");
    fs::write(&invalid_path, b"not a backup file").expect("write invalid backup file");
    let invalid_file = run_with_input(
        dir.path(),
        &[
            "storage",
            "key",
            "check-file",
            "--input",
            invalid_path.to_str().unwrap(),
        ],
        "passphrase\n",
    );
    assert!(!invalid_file.status.success());
    assert!(stderr(&invalid_file).contains("backup file is invalid"));
    assert!(!stderr(&invalid_file).contains("storage is unreadable"));

    let missing_file = run_with_input(
        dir.path(),
        &[
            "storage",
            "key",
            "check-file",
            "--input",
            dir.path().join("missing.bin").to_str().unwrap(),
        ],
        "passphrase\n",
    );
    assert!(!missing_file.status.success());
    assert!(stderr(&missing_file).contains("backup file operation failed"));
    assert!(!stderr(&missing_file).contains("storage is unreadable"));
}

#[test]
fn storage_key_secrets_are_not_accepted_as_arguments() {
    let dir = migrated_dir("key-secret-args");

    let phrase_arg = run(
        dir.path(),
        &["storage", "key", "check-phrase", "not a valid phrase"],
    );
    assert!(!phrase_arg.status.success());
    assert!(stderr(&phrase_arg).contains("unexpected argument"));

    let backup_path = dir.path().join("backup.bin");
    let passphrase_arg = run(
        dir.path(),
        &[
            "storage",
            "key",
            "backup-file",
            "--output",
            backup_path.to_str().unwrap(),
            "--passphrase",
            "passphrase",
        ],
    );
    assert!(!passphrase_arg.status.success());
    assert!(stderr(&passphrase_arg).contains("unexpected argument"));
    assert!(!backup_path.exists());
}

#[test]
fn safe_mode_denies_storage_key_checks() {
    let dir = migrated_dir("key-check-safe");

    let check_phrase = run_with_input(
        dir.path(),
        &["--safe-mode", "storage", "key", "check-phrase"],
        "not a valid phrase\n",
    );
    assert!(!check_phrase.status.success());
    assert!(stderr(&check_phrase).contains("storage access denied by policy"));

    let check_file = run_with_input(
        dir.path(),
        &[
            "--safe-mode",
            "storage",
            "key",
            "check-file",
            "--input",
            dir.path().join("missing.bin").to_str().unwrap(),
        ],
        "passphrase\n",
    );
    assert!(!check_file.status.success());
    assert!(stderr(&check_file).contains("storage access denied by policy"));

    let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
    assert!(audit.contains("operation=migrate; capability=mail.sync; mode=safe_mode"));
}

#[test]
fn storage_key_recover_phrase_rejects_wrong_key_without_replacing_entry() {
    let dir = migrated_dir("key-recover-wrong");
    let other = migrated_dir("key-recover-wrong-other");
    let wrong_phrase = recovery_phrase(other.path());
    let key_file = test_key_file(dir.path());
    let key_before = fs::read(&key_file).expect("read key file");

    let recover = run_with_input(
        dir.path(),
        &["storage", "key", "recover-phrase"],
        &format!("{wrong_phrase}\n"),
    );
    assert!(!recover.status.success());
    assert!(stderr(&recover).contains("recovered key does not match the active database"));
    assert_eq!(fs::read(&key_file).expect("read key file"), key_before);

    let list = run(dir.path(), &["storage", "list", "account-1", "INBOX"]);
    assert_success(&list);
    assert!(stdout(&list).contains("Invoice for December"));
}

#[test]
fn storage_key_recover_phrase_round_trips_after_key_loss() {
    let dir = migrated_dir("key-recover-phrase");
    let phrase = recovery_phrase(dir.path());

    let _ = std::fs::remove_file(test_key_file(dir.path()));

    let recover = run_with_input(
        dir.path(),
        &["storage", "key", "recover-phrase"],
        &format!("{phrase}\n"),
    );
    assert_success(&recover);

    let list = run(dir.path(), &["storage", "list", "account-1", "INBOX"]);
    assert_success(&list);
    assert!(stdout(&list).contains("Invoice for December"));
}
#[test]
fn safe_mode_recovers_storage_key_from_phrase_and_audit() {
    let dir = migrated_dir("key-safe-recover-phrase");
    let phrase = recovery_phrase(dir.path());

    let _ = std::fs::remove_file(test_key_file(dir.path()));

    let recover = run_with_input(
        dir.path(),
        &["--safe-mode", "storage", "key", "recover-phrase"],
        &format!("{phrase}\n"),
    );
    assert_success(&recover);

    let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
    assert!(audit.contains("stage=recovery"));
    assert!(audit.contains("mode=safe"));

    let list = run(dir.path(), &["storage", "list", "account-1", "INBOX"]);
    assert_success(&list);
    assert!(stdout(&list).contains("Invoice for December"));
}

#[test]
fn safe_mode_recovers_storage_key_from_file_and_audit() {
    let dir = migrated_dir("key-safe-recover-file");

    let backup_path = dir.path().join("backup.bin");
    let backup = run_with_input(
        dir.path(),
        &[
            "storage",
            "key",
            "backup-file",
            "--output",
            backup_path.to_str().unwrap(),
        ],
        "passphrase\n",
    );
    assert_success(&backup);

    let _ = std::fs::remove_file(test_key_file(dir.path()));

    let recover = run_with_input(
        dir.path(),
        &[
            "--safe-mode",
            "storage",
            "key",
            "recover-file",
            "--input",
            backup_path.to_str().unwrap(),
        ],
        "passphrase\n",
    );
    assert_success(&recover);

    let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
    assert!(audit.contains("stage=recovery"));
    assert!(audit.contains("mode=safe"));

    let list = run(dir.path(), &["storage", "list", "account-1", "INBOX"]);
    assert_success(&list);
    assert!(stdout(&list).contains("Invoice for December"));
}

#[test]
fn safe_mode_denies_backup_and_rotation_with_fixed_error_and_audit() {
    let dir = migrated_dir("key-safe-denied");

    let backup = run(
        dir.path(),
        &["--safe-mode", "storage", "key", "backup-phrase"],
    );
    assert!(!backup.status.success());
    assert!(stderr(&backup).contains("storage access denied by policy"));

    let rotate = run(
        dir.path(),
        &["--safe-mode", "storage", "key", "rotate", "--confirm"],
    );
    assert!(!rotate.status.success());
    assert!(stderr(&rotate).contains("storage access denied by policy"));

    let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit");
    assert!(audit.contains("operation=migrate; capability=mail.sync; mode=safe_mode"));
}
