// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Scan files left by key, recovery, rotation and migration flows for
//! plaintext secrets or message text. The test uses the test-only file secret
//! store and never touches the real operating-system credential store.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
#[cfg(debug_assertions)]
use std::time::{Duration, Instant};
use std::time::{SystemTime, UNIX_EPOCH};

use aethermail_core::{App, AppConfig, DraftRecord};
use aethermail_security::FileSecretStore;

const MESSAGE_ID: &str = "msg-leak";
const ACCOUNT_ID: &str = "account-leak";
const MESSAGE_SENDER: &str = "leak-sender@example.invalid";
const MESSAGE_RECIPIENTS: &str = "leak-recipient@example.invalid";
const MESSAGE_SUBJECT: &str = "PLAINTEXT-LEAK-SUBJECT-4b19c2";
const MESSAGE_BODY: &str = "PLAINTEXT-LEAK-BODY-9d7e3a";
const DRAFT_ID: &str = "draft-leak";
const DRAFT_RECIPIENT: &str = "leak-draft-to@example.invalid";
const DRAFT_SUBJECT: &str = "PLAINTEXT-LEAK-DRAFT-SUBJECT-2e7a1c";
const DRAFT_BODY: &str = "PLAINTEXT-LEAK-DRAFT-BODY-c8b4d5";
const PASSPHRASE: &str = "PLAINTEXT-LEAK-PASSPHRASE-6c1e9a";
const WRONG_PASSPHRASE: &str = "WRONG-PASSPHRASE-LEAK-MARKER-3a8f";
const MIGRATION_SUBJECT: &str = "PLAINTEXT-LEAK-MIGRATION-SUBJECT-7f2d4e";
const MIGRATION_BODY: &str = "PLAINTEXT-LEAK-MIGRATION-BODY-1a9b6c";
const SCHEMA_V1: &str = include_str!("../../storage/migrations/0001_create_messages.sql");

struct TempTree(PathBuf);

impl TempTree {
    fn new(label: &str) -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock is before the Unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "aethermail-plaintext-leaks-{label}-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp tree");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempTree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MarkerKind {
    Key,
    Phrase,
    Passphrase,
    Content,
}

#[derive(Debug)]
struct Marker {
    label: &'static str,
    bytes: Vec<u8>,
    kind: MarkerKind,
}

fn key_file(workdir: &Path, label: &str) -> PathBuf {
    workdir.join(format!("{label}-keyring.json"))
}

fn command(data_dir: &Path, key_file: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_aethermail"));
    command
        .env("AETHERMAIL_DATA_DIR", data_dir)
        .env("AETHERMAIL_TEST_KEY_FILE", key_file)
        .args(args);
    command
}

fn run(data_dir: &Path, key_file: &Path, args: &[&str]) -> Output {
    command(data_dir, key_file, args)
        .output()
        .expect("run aethermail")
}

fn run_with_input(data_dir: &Path, key_file: &Path, args: &[&str], input: &str) -> Output {
    let mut child = command(data_dir, key_file, args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn aethermail");

    {
        let mut stdin = child.stdin.take().expect("open stdin");
        stdin.write_all(input.as_bytes()).expect("write stdin");
    }

    child.wait_with_output().expect("wait for aethermail")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_success(output: &Output) {
    assert!(output.status.success(), "command failed");
}

fn path_str(path: &Path) -> &str {
    path.to_str().expect("temp path is UTF-8")
}

fn add_marker(
    markers: &mut Vec<Marker>,
    kind: MarkerKind,
    label: &'static str,
    bytes: impl Into<Vec<u8>>,
) {
    let bytes = bytes.into();
    if markers.iter().any(|marker| marker.bytes == bytes) {
        return;
    }
    markers.push(Marker { label, bytes, kind });
}

fn add_phrase_markers(phrase: &str, markers: &mut Vec<Marker>) {
    let normalized = phrase.split_whitespace().collect::<Vec<_>>().join(" ");
    add_marker(
        markers,
        MarkerKind::Phrase,
        "recovery phrase",
        normalized.as_bytes().to_vec(),
    );

    let words = normalized.split(' ').collect::<Vec<_>>();
    for pair in words.windows(2) {
        add_marker(
            markers,
            MarkerKind::Phrase,
            "recovery phrase word pair",
            pair.join(" ").into_bytes(),
        );
    }
}

fn secret_entries(key_file: &Path) -> Vec<String> {
    if !key_file.exists() {
        return Vec::new();
    }
    let raw = fs::read(key_file).expect("read test key file");
    let value: serde_json::Value = serde_json::from_slice(&raw).expect("test key file is JSON");
    let mut entries = value
        .as_object()
        .expect("test key file is an object")
        .values()
        .filter_map(|value| value.as_str().map(str::to_owned))
        .collect::<Vec<_>>();
    entries.sort();
    entries
}

fn add_key_markers_from_file(key_file: &Path, markers: &mut Vec<Marker>) {
    for entry in secret_entries(key_file) {
        add_marker(
            markers,
            MarkerKind::Key,
            "database key entry",
            entry.as_bytes().to_vec(),
        );
        if let Some(hex) = entry.strip_prefix("v1:") {
            add_marker(
                markers,
                MarkerKind::Key,
                "raw database key",
                hex.as_bytes().to_vec(),
            );
        }
    }
}

fn assert_key_file_drops(key_file: &Path, old_entries: &[String]) {
    let current = secret_entries(key_file);
    assert!(
        old_entries
            .iter()
            .all(|old_entry| !current.contains(old_entry)),
        "test key store retained an old database key after rotation"
    );
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn collect_files(root: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries {
        let entry = entry.expect("read temp tree entry");
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path).expect("read temp tree metadata");
        if metadata.is_dir() {
            collect_files(&path, files);
        } else if metadata.is_file() {
            files.push(path);
        }
    }
}

fn scan_tree(
    context: &str,
    root: &Path,
    markers: &[Marker],
    key_files: &[PathBuf],
    plaintext_content_files: &[PathBuf],
) {
    let mut files = Vec::new();
    collect_files(root, &mut files);
    files.sort();

    let mut leaks = Vec::new();
    for path in files {
        let bytes = fs::read(&path).expect("read file for plaintext scan");
        let skip_key_markers = key_files.iter().any(|key| key == &path);
        let skip_content_markers = plaintext_content_files.iter().any(|plain| plain == &path);
        for marker in markers {
            if marker.kind == MarkerKind::Key && skip_key_markers {
                continue;
            }
            if marker.kind == MarkerKind::Content && skip_content_markers {
                continue;
            }
            if contains(&bytes, &marker.bytes) {
                let relative = path.strip_prefix(root).unwrap_or(&path);
                leaks.push(format!("{}: {}", relative.display(), marker.label));
            }
        }
    }
    leaks.sort();
    leaks.dedup();
    assert!(
        leaks.is_empty(),
        "{context}: plaintext markers found: {}",
        leaks.join(", ")
    );
}

fn assert_failure_safe(output: &Output, expected: &str, markers: &[Marker]) {
    assert!(!output.status.success(), "command unexpectedly succeeded");
    let error = stderr(output);
    assert!(
        error.contains(expected),
        "expected fixed error {expected:?}, got different output"
    );
    let combined = format!("{}\n{}", stdout(output), error);
    for marker in markers {
        assert!(
            !contains(combined.as_bytes(), &marker.bytes),
            "failure output exposed {}",
            marker.label
        );
    }
}

fn assert_no_leaks(
    context: &str,
    root: &Path,
    markers: &[Marker],
    key_files: &[PathBuf],
    plaintext_content_files: &[PathBuf],
) {
    scan_tree(context, root, markers, key_files, plaintext_content_files);
}

fn plaintext_store_files(data_dir: &Path) -> Vec<PathBuf> {
    [
        "aethermail.sqlite",
        "aethermail.sqlite-wal",
        "aethermail.sqlite-shm",
    ]
    .into_iter()
    .map(|name| data_dir.join(name))
    .filter(|path| path.exists())
    .collect()
}

fn backup_phrase(data_dir: &Path, key_file: &Path) -> String {
    let output = run(data_dir, key_file, &["storage", "key", "backup-phrase"]);
    assert_success(&output);
    let phrase = stdout(&output)
        .lines()
        .find(|line| line.split_whitespace().count() == 24)
        .unwrap_or("")
        .to_owned();
    assert_eq!(phrase.split_whitespace().count(), 24);
    phrase
}

fn assert_message_readable(data_dir: &Path, key_file: &Path) {
    let output = run(
        data_dir,
        key_file,
        &["storage", "show", ACCOUNT_ID, MESSAGE_ID],
    );
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains(MESSAGE_SUBJECT));
    assert!(text.contains(MESSAGE_BODY));
}

async fn assert_draft_readable(data_dir: &Path, key_file: &Path) {
    let store = FileSecretStore::new(key_file);
    {
        let app = App::start_with_secret_store(
            AppConfig {
                safe_mode: false,
                data_dir: Some(data_dir.to_path_buf()),
            },
            &store,
        )
        .expect("reopen app for draft check");
        let drafts = app
            .list_drafts_async(ACCOUNT_ID)
            .await
            .expect("list drafts");
        assert!(drafts.iter().any(|draft| {
            draft.id == DRAFT_ID
                && draft.recipient == DRAFT_RECIPIENT
                && draft.subject == DRAFT_SUBJECT
                && draft.body == DRAFT_BODY
        }));
        app.close_async().await;
    }
}

fn create_plaintext_migration_database(data_dir: &Path) {
    fs::create_dir_all(data_dir).expect("create migration data dir");
    let path = data_dir.join("aethermail.sqlite");
    let connection = rusqlite::Connection::open(&path).expect("open plaintext migration db");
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
        .execute_batch(&format!(
            "INSERT INTO messages
             (id, account_id, folder, remote_uid, subject, sender, recipients, body, received_at, is_read, created_at)
             VALUES
             ('m1', 'account-1', 'INBOX', 'uid-1', '{MIGRATION_SUBJECT}', 'migrate-sender@example.invalid', 'migrate-recipient@example.invalid', '{MIGRATION_BODY}', '2026-12-20T10:00:00Z', 0, '2026-12-20T10:00:01.000Z');"
        ))
        .expect("seed plaintext migration message");
}

#[cfg(debug_assertions)]
fn wait_for_crash_marker(path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !path.exists() {
        assert!(
            Instant::now() < deadline,
            "the crashing process did not reach its crash point"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(debug_assertions)]
fn spawn_crash(
    data_dir: &Path,
    key_file: &Path,
    args: &[&str],
    crash_point: &str,
) -> std::process::Child {
    let marker = data_dir.join(".crash-marker");
    let _ = fs::remove_file(&marker);
    command(data_dir, key_file, args)
        .env("AETHERMAIL_CRASH_POINT", crash_point)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("spawn crashing aethermail")
}

#[tokio::test]
async fn key_recovery_migration_and_rotation_leave_no_plaintext_markers() {
    let tree = TempTree::new("flow");
    let root = tree.path();
    let data_dir = root.join("main");
    fs::create_dir_all(&data_dir).expect("create main data dir");
    let main_key = key_file(root, "main");
    let mut key_files = vec![main_key.clone()];
    let mut markers = Vec::new();

    add_marker(
        &mut markers,
        MarkerKind::Content,
        "message sender",
        MESSAGE_SENDER.as_bytes().to_vec(),
    );
    add_marker(
        &mut markers,
        MarkerKind::Content,
        "message recipients",
        MESSAGE_RECIPIENTS.as_bytes().to_vec(),
    );
    add_marker(
        &mut markers,
        MarkerKind::Content,
        "message subject",
        MESSAGE_SUBJECT.as_bytes().to_vec(),
    );
    add_marker(
        &mut markers,
        MarkerKind::Content,
        "message body",
        MESSAGE_BODY.as_bytes().to_vec(),
    );
    add_marker(
        &mut markers,
        MarkerKind::Content,
        "draft recipient",
        DRAFT_RECIPIENT.as_bytes().to_vec(),
    );
    add_marker(
        &mut markers,
        MarkerKind::Content,
        "draft subject",
        DRAFT_SUBJECT.as_bytes().to_vec(),
    );
    add_marker(
        &mut markers,
        MarkerKind::Content,
        "draft body",
        DRAFT_BODY.as_bytes().to_vec(),
    );
    add_marker(
        &mut markers,
        MarkerKind::Content,
        "migration subject",
        MIGRATION_SUBJECT.as_bytes().to_vec(),
    );
    add_marker(
        &mut markers,
        MarkerKind::Content,
        "migration body",
        MIGRATION_BODY.as_bytes().to_vec(),
    );
    add_marker(
        &mut markers,
        MarkerKind::Passphrase,
        "backup passphrase",
        PASSPHRASE.as_bytes().to_vec(),
    );
    add_marker(
        &mut markers,
        MarkerKind::Passphrase,
        "wrong backup passphrase",
        WRONG_PASSPHRASE.as_bytes().to_vec(),
    );

    // Prepare an account and a draft through the guarded core API with the
    // test-only file secret store.
    {
        let store = FileSecretStore::new(&main_key);
        let app = App::start_with_secret_store(
            AppConfig {
                safe_mode: false,
                data_dir: Some(data_dir.clone()),
            },
            &store,
        )
        .expect("start core app");
        app.prepare_account_async(
            ACCOUNT_ID,
            "Plaintext Leak Check",
            "leak-account@example.invalid",
        )
        .await
        .expect("prepare account");
        app.save_draft_async(&DraftRecord {
            id: DRAFT_ID.to_owned(),
            account_id: ACCOUNT_ID.to_owned(),
            recipient: DRAFT_RECIPIENT.to_owned(),
            subject: DRAFT_SUBJECT.to_owned(),
            body: DRAFT_BODY.to_owned(),
        })
        .await
        .expect("save draft");
        app.close_async().await;
    }
    add_key_markers_from_file(&main_key, &mut markers);

    let message = serde_json::json!({
        "id": MESSAGE_ID,
        "account_id": ACCOUNT_ID,
        "folder": "INBOX",
        "remote_uid": "uid-leak",
        "subject": MESSAGE_SUBJECT,
        "sender": MESSAGE_SENDER,
        "recipients": MESSAGE_RECIPIENTS,
        "body": MESSAGE_BODY,
        "received_at": "2026-12-20T10:00:00Z",
        "is_read": false
    })
    .to_string();
    let add = run_with_input(&data_dir, &main_key, &["storage", "add"], &message);
    assert_success(&add);
    assert_message_readable(&data_dir, &main_key);
    assert_no_leaks("initial encrypted storage", root, &markers, &key_files, &[]);

    // Back up by recovery phrase and passphrase-encrypted file.
    let phrase = backup_phrase(&data_dir, &main_key);
    add_phrase_markers(&phrase, &mut markers);
    let backup_path = root.join("initial-backup.aeb");
    let backup = run_with_input(
        &data_dir,
        &main_key,
        &[
            "storage",
            "key",
            "backup-file",
            "--output",
            path_str(&backup_path),
        ],
        PASSPHRASE,
    );
    assert_success(&backup);
    assert!(backup_path.is_file());
    assert_no_leaks("phrase and file backups", root, &markers, &key_files, &[]);

    // Simulate loss of the test credential-store entry.
    let database_path = data_dir.join("aethermail.sqlite");
    let database_before = fs::read(&database_path).expect("read database before missing key");
    fs::remove_file(&main_key).expect("remove test credential entry");
    let missing = run(&data_dir, &main_key, &["status"]);
    assert_failure_safe(
        &missing,
        "database key is missing; restore the key or a backup",
        &markers,
    );
    assert_eq!(
        fs::read(&database_path).expect("read database after missing key"),
        database_before
    );
    assert!(!main_key.exists());

    // A rotation attempt with a missing key must fail closed.
    let failed_rotation = run(
        &data_dir,
        &main_key,
        &["storage", "key", "rotate", "--confirm"],
    );
    assert_failure_safe(
        &failed_rotation,
        "database key is missing; restore the key or a backup",
        &markers,
    );
    assert!(!main_key.exists());

    // Make a valid phrase from another store so wrong-key recovery is tested
    // without writing any secret to a file.
    let other_dir = root.join("other");
    fs::create_dir_all(&other_dir).expect("create other data dir");
    let other_key = key_file(root, "other");
    let other_status = run(&other_dir, &other_key, &["status"]);
    assert_success(&other_status);
    add_key_markers_from_file(&other_key, &mut markers);
    key_files.push(other_key.clone());
    let other_phrase = backup_phrase(&other_dir, &other_key);
    add_phrase_markers(&other_phrase, &mut markers);

    let wrong_recovery = run_with_input(
        &data_dir,
        &main_key,
        &["storage", "key", "recover-phrase"],
        &format!("{other_phrase}\n"),
    );
    assert_failure_safe(
        &wrong_recovery,
        "recovered key does not match the active database",
        &markers,
    );
    assert!(!main_key.exists());

    // Recover the main store from the correct phrase.
    let phrase_recovery = run_with_input(
        &data_dir,
        &main_key,
        &["storage", "key", "recover-phrase"],
        &format!("{phrase}\n"),
    );
    assert_success(&phrase_recovery);
    assert_message_readable(&data_dir, &main_key);
    assert_draft_readable(&data_dir, &main_key).await;
    add_key_markers_from_file(&main_key, &mut markers);
    assert_no_leaks("phrase recovery", root, &markers, &key_files, &[]);

    // Lose the key again and check a wrong file passphrase, then recover from
    // the backup file.
    fs::remove_file(&main_key).expect("remove recovered test credential entry");
    let wrong_file = run_with_input(
        &data_dir,
        &main_key,
        &[
            "storage",
            "key",
            "recover-file",
            "--input",
            path_str(&backup_path),
        ],
        WRONG_PASSPHRASE,
    );
    assert_failure_safe(&wrong_file, "storage is unreadable", &markers);
    assert!(!main_key.exists());

    let file_recovery = run_with_input(
        &data_dir,
        &main_key,
        &[
            "storage",
            "key",
            "recover-file",
            "--input",
            path_str(&backup_path),
        ],
        PASSPHRASE,
    );
    assert_success(&file_recovery);
    assert_message_readable(&data_dir, &main_key);
    add_key_markers_from_file(&main_key, &mut markers);
    assert_no_leaks("file recovery", root, &markers, &key_files, &[]);

    // Rotate the key and confirm the data. Old backups must stop working.
    let old_entries = secret_entries(&main_key);
    let rotate_preview = run(&data_dir, &main_key, &["storage", "key", "rotate"]);
    assert_success(&rotate_preview);
    assert!(stdout(&rotate_preview).contains("No changes made."));
    assert_eq!(secret_entries(&main_key), old_entries);

    let rotate = run(
        &data_dir,
        &main_key,
        &["storage", "key", "rotate", "--confirm"],
    );
    assert_success(&rotate);
    assert_key_file_drops(&main_key, &old_entries);
    add_key_markers_from_file(&main_key, &mut markers);
    assert_message_readable(&data_dir, &main_key);
    assert_draft_readable(&data_dir, &main_key).await;

    let stale_phrase = run_with_input(
        &data_dir,
        &main_key,
        &["storage", "key", "check-phrase"],
        &format!("{phrase}\n"),
    );
    assert_failure_safe(
        &stale_phrase,
        "backup key does not match the active database key",
        &markers,
    );
    let stale_file = run_with_input(
        &data_dir,
        &main_key,
        &[
            "storage",
            "key",
            "check-file",
            "--input",
            path_str(&backup_path),
        ],
        PASSPHRASE,
    );
    assert_failure_safe(
        &stale_file,
        "backup key does not match the active database key",
        &markers,
    );
    assert_no_leaks("key rotation", root, &markers, &key_files, &[]);

    // Simulate crash during rotation and scan the crash artifacts before and
    // after recovery.
    #[cfg(debug_assertions)]
    {
        let pre_crash_entries = secret_entries(&main_key);
        let mut child = spawn_crash(
            &data_dir,
            &main_key,
            &["storage", "key", "rotate", "--confirm"],
            "AfterRenameTempToActive",
        );
        let marker = data_dir.join(".crash-marker");
        wait_for_crash_marker(&marker);
        child.kill().expect("kill crashing rotation");
        let _ = child.wait();

        assert!(data_dir.join("aethermail.sqlite.rotation-old").is_file());
        assert!(!data_dir.join("aethermail.sqlite.rotation-tmp").exists());
        add_key_markers_from_file(&main_key, &mut markers);
        assert_no_leaks("crash rotation artifacts", root, &markers, &key_files, &[]);

        let recovered = run(&data_dir, &main_key, &["status"]);
        assert_success(&recovered);
        assert!(!data_dir.join("aethermail.sqlite.rotation-old").exists());
        assert!(!data_dir.join("aethermail.sqlite.rotation-tmp").exists());
        assert_key_file_drops(&main_key, &pre_crash_entries);
        add_key_markers_from_file(&main_key, &mut markers);
        assert_message_readable(&data_dir, &main_key);
        assert_draft_readable(&data_dir, &main_key).await;
        assert_no_leaks("rotation crash recovery", root, &markers, &key_files, &[]);
    }

    // Failed plaintext migration: an unknown table leaves the plaintext
    // database active by design. Only that plaintext store is exempt from
    // content-marker checks; its audit and temporary files must stay clean.
    let migration_fail_dir = root.join("migration-fail");
    fs::create_dir_all(&migration_fail_dir).expect("create failed migration dir");
    let migration_fail_key = key_file(root, "migration-fail");
    key_files.push(migration_fail_key.clone());
    create_plaintext_migration_database(&migration_fail_dir);
    let migration_fail_db = migration_fail_dir.join("aethermail.sqlite");
    {
        let connection =
            rusqlite::Connection::open(&migration_fail_db).expect("open failed migration db");
        connection
            .execute_batch("CREATE TABLE unknown_table (id TEXT PRIMARY KEY);")
            .expect("add unknown migration table");
    }
    let plaintext_before = fs::read(&migration_fail_db).expect("read failed migration db");
    let failed_migration = run(
        &migration_fail_dir,
        &migration_fail_key,
        &["storage", "migrate", "--confirm"],
    );
    assert_failure_safe(
        &failed_migration,
        "plaintext storage is not valid for migration",
        &markers,
    );
    assert_eq!(
        fs::read(&migration_fail_db).expect("read failed migration db after failure"),
        plaintext_before
    );
    assert!(
        !migration_fail_dir
            .join("aethermail.sqlite.encrypt-tmp")
            .exists()
    );
    assert!(
        !migration_fail_dir
            .join("aethermail.sqlite.plaintext-old")
            .exists()
    );
    assert_no_leaks(
        "failed plaintext migration",
        root,
        &markers,
        &key_files,
        &plaintext_store_files(&migration_fail_dir),
    );

    // Successful plaintext migration.
    let migration_dir = root.join("migration");
    fs::create_dir_all(&migration_dir).expect("create migration dir");
    let migration_key = key_file(root, "migration");
    key_files.push(migration_key.clone());
    create_plaintext_migration_database(&migration_dir);
    let migration_db = migration_dir.join("aethermail.sqlite");
    let migration_before = fs::read(&migration_db).expect("read plaintext migration db");
    let mut plaintext_allow = plaintext_store_files(&migration_dir);
    plaintext_allow.extend(plaintext_store_files(&migration_fail_dir));

    let blocked = run(&migration_dir, &migration_key, &["status"]);
    assert_failure_safe(
        &blocked,
        "run 'aethermail storage migrate --confirm' to encrypt it",
        &markers,
    );
    assert_eq!(
        fs::read(&migration_db).expect("read plaintext migration db after startup block"),
        migration_before
    );
    assert!(!migration_key.exists());
    assert_no_leaks(
        "plaintext startup block",
        root,
        &markers,
        &key_files,
        &plaintext_allow,
    );

    let preview = run(&migration_dir, &migration_key, &["storage", "migrate"]);
    assert_success(&preview);
    assert!(stdout(&preview).contains("No changes made."));
    assert_eq!(
        fs::read(&migration_db).expect("read plaintext migration db after preview"),
        migration_before
    );
    assert!(!migration_key.exists());
    assert_no_leaks(
        "migration preview",
        root,
        &markers,
        &key_files,
        &plaintext_allow,
    );

    let migrate = run(
        &migration_dir,
        &migration_key,
        &["storage", "migrate", "--confirm"],
    );
    assert_success(&migrate);
    assert!(stdout(&migrate).contains("Migration complete."));
    assert!(
        !migration_dir
            .join("aethermail.sqlite.plaintext-old")
            .exists()
    );
    assert!(!migration_dir.join("aethermail.sqlite.encrypt-tmp").exists());
    assert!(migration_key.is_file());
    add_key_markers_from_file(&migration_key, &mut markers);
    let encrypted = fs::read(&migration_db).expect("read encrypted migration db");
    assert!(!contains(&encrypted, b"SQLite format 3\0"));
    let migrated_show = run(
        &migration_dir,
        &migration_key,
        &["storage", "show", "account-1", "m1"],
    );
    assert_success(&migrated_show);
    let migrated_text = stdout(&migrated_show);
    assert!(migrated_text.contains(MIGRATION_SUBJECT));
    assert!(migrated_text.contains(MIGRATION_BODY));
    assert_no_leaks(
        "successful plaintext migration",
        root,
        &markers,
        &key_files,
        &plaintext_store_files(&migration_fail_dir),
    );

    // Crash during plaintext migration, scan crash artifacts, then recover.
    #[cfg(debug_assertions)]
    {
        let crash_migration_dir = root.join("crash-migration");
        fs::create_dir_all(&crash_migration_dir).expect("create crash migration dir");
        let crash_migration_key = key_file(root, "crash-migration");
        key_files.push(crash_migration_key.clone());
        create_plaintext_migration_database(&crash_migration_dir);
        let crash_plaintext_old = crash_migration_dir.join("aethermail.sqlite.plaintext-old");
        let mut crash_plaintext_allow = vec![
            crash_plaintext_old.clone(),
            crash_migration_dir.join("aethermail.sqlite.plaintext-old-wal"),
            crash_migration_dir.join("aethermail.sqlite.plaintext-old-shm"),
        ];
        crash_plaintext_allow.extend(plaintext_store_files(&migration_fail_dir));
        let mut child = spawn_crash(
            &crash_migration_dir,
            &crash_migration_key,
            &["storage", "migrate", "--confirm"],
            "AfterRenameToOld",
        );
        let crash_marker = crash_migration_dir.join(".crash-marker");
        wait_for_crash_marker(&crash_marker);
        child.kill().expect("kill crashing migration");
        let _ = child.wait();

        assert!(!crash_migration_dir.join("aethermail.sqlite").exists());
        assert!(crash_plaintext_old.is_file());
        assert!(
            crash_migration_dir
                .join("aethermail.sqlite.encrypt-tmp")
                .is_file()
        );
        add_key_markers_from_file(&crash_migration_key, &mut markers);
        assert_no_leaks(
            "crash migration artifacts",
            root,
            &markers,
            &key_files,
            &crash_plaintext_allow,
        );

        let incomplete = run(&crash_migration_dir, &crash_migration_key, &["status"]);
        assert_failure_safe(
            &incomplete,
            "local storage has an incomplete migration or extra database file",
            &markers,
        );
        let first_retry = run(
            &crash_migration_dir,
            &crash_migration_key,
            &["storage", "migrate", "--confirm"],
        );
        assert_failure_safe(
            &first_retry,
            "storage migration did not complete; plaintext storage is still active",
            &markers,
        );
        let second_retry = run(
            &crash_migration_dir,
            &crash_migration_key,
            &["storage", "migrate", "--confirm"],
        );
        assert_success(&second_retry);
        assert!(stdout(&second_retry).contains("Migration complete."));
        assert!(!crash_plaintext_old.exists());
        assert!(
            !crash_migration_dir
                .join("aethermail.sqlite.encrypt-tmp")
                .exists()
        );
        add_key_markers_from_file(&crash_migration_key, &mut markers);
        let crash_show = run(
            &crash_migration_dir,
            &crash_migration_key,
            &["storage", "show", "account-1", "m1"],
        );
        assert_success(&crash_show);
        let crash_show_text = stdout(&crash_show);
        assert!(crash_show_text.contains(MIGRATION_SUBJECT));
        assert!(crash_show_text.contains(MIGRATION_BODY));
    }

    assert_no_leaks(
        "final scan after all flows",
        root,
        &markers,
        &key_files,
        &plaintext_store_files(&migration_fail_dir),
    );
}
