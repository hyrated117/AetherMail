// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! One user-perspective recovery drill from backup through key loss, recovery,
//! rotation and a fresh backup.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use aethermail_core::{App, AppConfig, KEY_KEY_BACKUP_AT};
use aethermail_security::FileSecretStore;

const DRILL_ID: &str = "drill-secret";
const DRILL_ACCOUNT: &str = "account-1";
const DRILL_SUBJECT: &str = "Recovery drill subject 8a2b";
const DRILL_BODY: &str = "Recovery drill secret body 7f3a9c";
const BACKUP_PASSPHRASE: &str = "recovery drill passphrase 42d1";

struct TestDir(PathBuf);

impl TestDir {
    fn new(label: &str) -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock is before the Unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "aethermail-recovery-drill-{label}-{}-{unique}",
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
        stderr(output)
    );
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
             ('m1', 'account-1', 'INBOX', 'uid-1', 'Existing message', 'sender@example.com', 'to@example.com', 'Existing body.', '2026-12-01T10:00:00Z', 0, '2026-12-01T10:00:01.000Z');",
        )
        .expect("seed plaintext message");
}

fn message_json(id: &str, subject: &str, body: &str) -> String {
    serde_json::json!({
        "id": id,
        "account_id": DRILL_ACCOUNT,
        "folder": "INBOX",
        "remote_uid": format!("uid-{id}"),
        "subject": subject,
        "sender": "sender@example.com",
        "recipients": "recipient@example.com",
        "body": body,
        "received_at": "2026-12-20T12:00:00Z",
        "is_read": false
    })
    .to_string()
}

fn recovery_phrase(data_dir: &Path) -> String {
    let backup = run(data_dir, &["storage", "key", "backup-phrase"]);
    assert_success(&backup);
    let phrase = stdout(&backup)
        .lines()
        .find(|line| line.split_whitespace().count() == 24)
        .unwrap_or("")
        .to_owned();
    assert_eq!(phrase.split_whitespace().count(), 24);
    phrase
}

fn assert_drill_data(data_dir: &Path) {
    let show = run(data_dir, &["storage", "show", DRILL_ACCOUNT, DRILL_ID]);
    assert_success(&show);
    let shown = stdout(&show);
    assert!(shown.contains(&format!("Subject: {DRILL_SUBJECT}")));
    assert!(shown.contains(&format!("Body:\n{DRILL_BODY}\n")));

    let search = run(
        data_dir,
        &["storage", "search", DRILL_ACCOUNT, "Recovery drill"],
    );
    assert_success(&search);
    assert!(stdout(&search).contains(DRILL_ID));
}

async fn stored_backup_timestamp(data_dir: &Path) -> Option<u64> {
    let store = FileSecretStore::new(test_key_file(data_dir));
    let app = App::start_with_secret_store(
        AppConfig {
            safe_mode: false,
            data_dir: Some(data_dir.to_path_buf()),
        },
        &store,
    )
    .expect("open app to inspect preferences");
    let preferences = app
        .load_preferences_async()
        .await
        .expect("load preferences");
    app.close_async().await;
    preferences
        .get(KEY_KEY_BACKUP_AT)
        .and_then(|value| value.parse::<u64>().ok())
}

#[tokio::test]
async fn complete_user_recovery_drill() {
    let dir = TestDir::new("full");

    create_plaintext_database(dir.path());
    let migrate = run(dir.path(), &["storage", "migrate", "--confirm"]);
    assert_success(&migrate);

    let add = run_with_input(
        dir.path(),
        &["storage", "add"],
        &message_json(DRILL_ID, DRILL_SUBJECT, DRILL_BODY),
    );
    assert_success(&add);
    assert_drill_data(dir.path());

    // Back up the key both ways.
    let original_phrase = recovery_phrase(dir.path());
    assert!(
        stored_backup_timestamp(dir.path()).await.is_some(),
        "backup phrase must record a backup timestamp"
    );

    let old_backup = dir.path().join("drill-old-backup.bin");
    let backup_file = run_with_input(
        dir.path(),
        &[
            "storage",
            "key",
            "backup-file",
            "--output",
            old_backup.to_str().expect("backup path is UTF-8"),
        ],
        &format!("{BACKUP_PASSPHRASE}\n"),
    );
    assert_success(&backup_file);
    assert!(old_backup.is_file());

    // Lose the credential-store entry and recover from the phrase.
    let key_file = test_key_file(dir.path());
    fs::remove_file(&key_file).expect("remove test credential-store entry");
    assert!(!key_file.exists());
    let missing = run(dir.path(), &["status"]);
    assert!(!missing.status.success());
    assert!(stderr(&missing).contains("database key is missing"));

    let recover_phrase = run_with_input(
        dir.path(),
        &["storage", "key", "recover-phrase"],
        &format!("{original_phrase}\n"),
    );
    assert_success(&recover_phrase);
    assert!(stdout(&recover_phrase).contains("Restored database key from recovery phrase."));
    assert!(key_file.is_file());
    assert_drill_data(dir.path());

    // Lose the entry again and recover from the passphrase file.
    fs::remove_file(&key_file).expect("remove test credential-store entry again");
    let missing = run(dir.path(), &["status"]);
    assert!(!missing.status.success());
    assert!(stderr(&missing).contains("database key is missing"));

    let recover_file = run_with_input(
        dir.path(),
        &[
            "storage",
            "key",
            "recover-file",
            "--input",
            old_backup.to_str().expect("backup path is UTF-8"),
        ],
        &format!("{BACKUP_PASSPHRASE}\n"),
    );
    assert_success(&recover_file);
    assert!(stdout(&recover_file).contains("Restored database key from backup file."));
    assert_drill_data(dir.path());

    // Rotate. The old backups stop working, and the backup timestamp clears.
    let rotate = run(dir.path(), &["storage", "key", "rotate", "--confirm"]);
    assert_success(&rotate);
    assert!(stdout(&rotate).contains("Rotated database key."));
    assert_drill_data(dir.path());
    assert_eq!(stored_backup_timestamp(dir.path()).await, None);

    let old_phrase_check = run_with_input(
        dir.path(),
        &["storage", "key", "check-phrase"],
        &format!("{original_phrase}\n"),
    );
    assert!(!old_phrase_check.status.success());
    assert!(
        stderr(&old_phrase_check).contains("backup key does not match the active database key")
    );

    let old_file_check = run_with_input(
        dir.path(),
        &[
            "storage",
            "key",
            "check-file",
            "--input",
            old_backup.to_str().expect("backup path is UTF-8"),
        ],
        &format!("{BACKUP_PASSPHRASE}\n"),
    );
    assert!(!old_file_check.status.success());
    assert!(stderr(&old_file_check).contains("backup key does not match the active database key"));

    // Make and verify fresh backups after rotation.
    let fresh_phrase = recovery_phrase(dir.path());
    assert_ne!(fresh_phrase, original_phrase);
    let fresh_timestamp = stored_backup_timestamp(dir.path()).await;
    assert!(fresh_timestamp.is_some());

    let fresh_phrase_check = run_with_input(
        dir.path(),
        &["storage", "key", "check-phrase"],
        &format!("{fresh_phrase}\n"),
    );
    assert_success(&fresh_phrase_check);
    assert!(
        stdout(&fresh_phrase_check).contains("Recovery phrase matches the active database key.")
    );

    let fresh_backup = dir.path().join("drill-fresh-backup.bin");
    let fresh_file = run_with_input(
        dir.path(),
        &[
            "storage",
            "key",
            "backup-file",
            "--output",
            fresh_backup.to_str().expect("backup path is UTF-8"),
        ],
        &format!("{BACKUP_PASSPHRASE}\n"),
    );
    assert_success(&fresh_file);
    let fresh_file_check = run_with_input(
        dir.path(),
        &[
            "storage",
            "key",
            "check-file",
            "--input",
            fresh_backup.to_str().expect("backup path is UTF-8"),
        ],
        &format!("{BACKUP_PASSPHRASE}\n"),
    );
    assert_success(&fresh_file_check);
    assert!(stdout(&fresh_file_check).contains("Backup file matches the active database key."));
    assert_drill_data(dir.path());

    // The audit log must not hold message text or key material.
    let audit = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit log");
    assert!(!audit.contains(DRILL_BODY));
    assert!(!audit.contains(DRILL_SUBJECT));
    assert!(!audit.contains(&original_phrase));
    assert!(!audit.contains(&fresh_phrase));
    assert!(!audit.contains(BACKUP_PASSPHRASE));
    assert!(audit.contains("\"reason\":\"recovery\""));
    assert!(audit.contains("\"reason\":\"rotation\""));

    println!(
        "recovery drill complete: phrase backup, file backup, OS key removal, phrase recovery, file recovery, rotation, fresh backup, data confirmed"
    );
}
