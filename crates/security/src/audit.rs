// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Local append-only audit log.
//!
//! Events are JSON Lines records with a UTC timestamp, an action and a short
//! detail string. Key and migration details contain only format version,
//! schema version, counts and outcomes. Callers must never put a key, key
//! identifier, secret, token, message body, attachment content, search term,
//! full path or full email address in the detail.
//!
//! On Unix, the log file is created with mode 0600. Append opens use
//! `O_NOFOLLOW` and set permissions on the opened file descriptor, so a path
//! swap cannot redirect writes or mode changes. A symlinked data directory is
//! rejected. The log is append-only by convention: the application does not
//! rewrite old records. It is not tamper-evident against a local user who can
//! modify files.

use std::collections::VecDeque;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// File name of the audit log inside the application data directory.
pub const AUDIT_FILE_NAME: &str = "audit.jsonl";

/// Security-relevant actions recorded by the foundation slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditAction {
    /// The application completed startup preparation.
    AppStarted,
    /// The local storage was opened and migrations completed.
    StorageOpened,
    /// A storage read was allowed and is about to run.
    StorageRead,
    /// A storage write was allowed and is about to run.
    StorageWrite,
    /// A storage operation was denied by policy.
    StorageDenied,
    /// A database key operation failed.
    KeyFailure,
    /// A storage migration could not start.
    MigrationBlocked,
    /// A storage migration started.
    MigrationStarted,
    /// A storage migration completed.
    MigrationCompleted,
    /// A storage migration failed.
    MigrationFailed,
}

impl AuditAction {
    /// Stable identifier used in output.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AppStarted => "app_started",
            Self::StorageOpened => "storage_opened",
            Self::StorageRead => "storage_read",
            Self::StorageWrite => "storage_write",
            Self::StorageDenied => "storage_denied",
            Self::KeyFailure => "key_failure",
            Self::MigrationBlocked => "migration_blocked",
            Self::MigrationStarted => "migration_started",
            Self::MigrationCompleted => "migration_completed",
            Self::MigrationFailed => "migration_failed",
        }
    }
}

impl fmt::Display for AuditAction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// One audit record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditEvent {
    /// UTC timestamp in RFC 3339 format.
    pub timestamp: String,
    /// The action that occurred.
    pub action: AuditAction,
    /// Short context. Key and migration details contain only format version,
    /// schema version, counts and outcomes. Must not contain a key, key
    /// identifier, message content, search term, full path or other sensitive
    /// data.
    pub detail: String,
}

/// Errors from opening, writing or reading the audit log.
#[derive(Debug)]
pub enum AuditError {
    /// A file-system operation failed.
    Io(std::io::Error),
    /// A record could not be encoded as JSON.
    Json(serde_json::Error),
    /// The current time could not be formatted.
    Time(time::error::Format),
    /// A line in the log is not a valid audit record.
    CorruptEntry {
        /// One-based line number in the log.
        line: usize,
        /// The JSON parsing error.
        source: serde_json::Error,
    },
}

impl fmt::Display for AuditError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "audit log I/O failed: {error}"),
            Self::Json(error) => write!(formatter, "audit record encoding failed: {error}"),
            Self::Time(error) => write!(formatter, "audit timestamp formatting failed: {error}"),
            Self::CorruptEntry { line, source } => {
                write!(formatter, "audit log line {line} is invalid: {source}")
            }
        }
    }
}

impl std::error::Error for AuditError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Json(error) => Some(error),
            Self::Time(error) => Some(error),
            Self::CorruptEntry { source, .. } => Some(source),
        }
    }
}

impl From<std::io::Error> for AuditError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for AuditError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

/// Service interface for recording security audit events.
pub trait AuditService {
    /// Append one audit event and flush it.
    fn record(&self, action: AuditAction, detail: &str) -> Result<AuditEvent, AuditError>;
}

/// Handle to the local audit log.
#[derive(Debug, Clone)]
pub struct AuditLog {
    path: PathBuf,
}

impl AuditService for AuditLog {
    fn record(&self, action: AuditAction, detail: &str) -> Result<AuditEvent, AuditError> {
        self.append(action, detail)
    }
}

impl AuditLog {
    /// Open the audit log in `data_dir`, creating the directory and file if needed.
    ///
    /// An existing data directory keeps its current permissions. A new data
    /// directory is created with mode 0700 on Unix. On Unix, a symlinked data
    /// directory is rejected, and log appends open without following symbolic
    /// links and set mode 0600 on the opened file.
    pub fn open(data_dir: &Path) -> Result<Self, AuditError> {
        reject_symlink(data_dir, "data directory")?;
        create_data_dir(data_dir)?;
        let path = data_dir.join(AUDIT_FILE_NAME);
        let _file = open_append(&path)?;

        Ok(Self { path })
    }

    /// Full path of the audit log file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Append one record and flush it to disk.
    pub fn append(&self, action: AuditAction, detail: &str) -> Result<AuditEvent, AuditError> {
        let timestamp = OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .map_err(AuditError::Time)?;
        let event = AuditEvent {
            timestamp,
            action,
            detail: detail.to_owned(),
        };

        let mut line = serde_json::to_string(&event)?;
        line.push('\n');

        let mut file = open_append(&self.path)?;
        file.write_all(line.as_bytes())?;
        file.sync_data()?;

        Ok(event)
    }

    /// Read up to `limit` of the most recent records, oldest first.
    ///
    /// A malformed line returns [`AuditError::CorruptEntry`] with its line
    /// number. A limit of zero returns an empty list.
    pub fn tail(&self, limit: usize) -> Result<Vec<AuditEvent>, AuditError> {
        if limit == 0 {
            return Ok(Vec::new());
        }

        let file = File::open(&self.path)?;
        let reader = BufReader::new(file);
        let mut events = VecDeque::with_capacity(limit.min(1024));

        for (index, line) in reader.lines().enumerate() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }

            let event = serde_json::from_str(&line).map_err(|source| AuditError::CorruptEntry {
                line: index + 1,
                source,
            })?;

            if events.len() == limit {
                events.pop_front();
            }
            events.push_back(event);
        }

        Ok(events.into())
    }
}

#[cfg(unix)]
fn create_data_dir(data_dir: &Path) -> Result<(), std::io::Error> {
    use std::os::unix::fs::DirBuilderExt;

    if data_dir.exists() {
        return Ok(());
    }

    let mut builder = fs::DirBuilder::new();
    builder.recursive(true).mode(0o700);
    builder.create(data_dir)
}

#[cfg(not(unix))]
fn create_data_dir(data_dir: &Path) -> Result<(), std::io::Error> {
    fs::create_dir_all(data_dir)
}

#[cfg(unix)]
fn reject_symlink(path: &Path, label: &str) -> Result<(), std::io::Error> {
    use std::io::{Error, ErrorKind};

    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(Error::new(
            ErrorKind::InvalidInput,
            format!("{label} must not be a symbolic link: {}", path.display()),
        )),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(not(unix))]
fn reject_symlink(_path: &Path, _label: &str) -> Result<(), std::io::Error> {
    Ok(())
}

#[cfg(unix)]
fn open_append_file(path: &Path) -> std::io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;

    OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
}

#[cfg(unix)]
fn open_append(path: &Path) -> Result<File, AuditError> {
    use std::io::{Error, ErrorKind};
    use std::os::unix::fs::PermissionsExt;

    let file = open_append_file(path).map_err(|error| {
        if error.raw_os_error() == Some(libc::ELOOP) {
            AuditError::Io(Error::new(
                ErrorKind::InvalidInput,
                format!("audit log must not be a symbolic link: {}", path.display()),
            ))
        } else {
            AuditError::Io(error)
        }
    })?;
    if !file.metadata()?.file_type().is_file() {
        return Err(AuditError::Io(Error::new(
            ErrorKind::InvalidInput,
            format!("audit log must be a regular file: {}", path.display()),
        )));
    }
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    Ok(file)
}

#[cfg(not(unix))]
fn open_append(path: &Path) -> Result<File, AuditError> {
    Ok(OpenOptions::new().create(true).append(true).open(path)?)
}

#[cfg(test)]
mod tests {
    use super::{AUDIT_FILE_NAME, AuditAction, AuditError, AuditLog};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(label: &str) -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock is before the Unix epoch")
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "aethermail-audit-{label}-{}-{unique}",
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

    #[test]
    fn new_key_and_migration_actions_have_stable_names_and_json() {
        let cases = [
            (AuditAction::KeyFailure, "key_failure"),
            (AuditAction::MigrationBlocked, "migration_blocked"),
            (AuditAction::MigrationStarted, "migration_started"),
            (AuditAction::MigrationCompleted, "migration_completed"),
            (AuditAction::MigrationFailed, "migration_failed"),
        ];

        for (action, text) in cases {
            assert_eq!(action.as_str(), text);
            assert_eq!(action.to_string(), text);
            let json = serde_json::to_string(&action).expect("encode audit action");
            assert_eq!(json, format!("\"{text}\""));
            let decoded: AuditAction = serde_json::from_str(&json).expect("decode audit action");
            assert_eq!(decoded, action);
        }
    }

    #[test]
    fn append_writes_a_json_line_and_tail_reads_it_back() {
        let dir = TestDir::new("round-trip");
        let log = AuditLog::open(dir.path()).expect("open audit log");

        let written = log
            .append(AuditAction::AppStarted, "version=0.1.0; mode=standard")
            .expect("append audit event");
        let events = log.tail(10).expect("read audit log");

        assert_eq!(events, vec![written]);
        assert_eq!(events[0].action, AuditAction::AppStarted);
        assert_eq!(events[0].detail, "version=0.1.0; mode=standard");
        assert!(events[0].timestamp.ends_with('Z'));

        let raw = fs::read_to_string(dir.path().join(AUDIT_FILE_NAME)).expect("read raw log");
        let record: serde_json::Value =
            serde_json::from_str(raw.lines().next().expect("first audit line"))
                .expect("audit line is valid JSON");
        assert_eq!(record["action"], "app_started");
    }

    #[test]
    fn tail_keeps_only_the_most_recent_events_in_order() {
        let dir = TestDir::new("tail");
        let log = AuditLog::open(dir.path()).expect("open audit log");

        for index in 0..3 {
            log.append(AuditAction::AppStarted, &format!("event={index}"))
                .expect("append audit event");
        }

        let events = log.tail(2).expect("read audit log");
        let details: Vec<&str> = events.iter().map(|event| event.detail.as_str()).collect();
        assert_eq!(details, vec!["event=1", "event=2"]);
        assert!(log.tail(0).expect("zero limit").is_empty());
    }

    #[test]
    fn a_corrupt_line_reports_its_line_number() {
        let dir = TestDir::new("corrupt");
        let log = AuditLog::open(dir.path()).expect("open audit log");
        fs::write(log.path(), "not-json\n").expect("write corrupt audit log");

        match log.tail(10) {
            Err(AuditError::CorruptEntry { line, .. }) => assert_eq!(line, 1),
            other => panic!("expected a corrupt entry error, got {other:?}"),
        }
    }

    #[cfg(unix)]
    #[test]
    fn new_log_and_directory_use_private_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let dir = TestDir::new("permissions");
        let log = AuditLog::open(dir.path()).expect("open audit log");

        let dir_mode = fs::metadata(dir.path())
            .expect("read directory metadata")
            .permissions()
            .mode()
            & 0o777;
        let file_mode = fs::metadata(log.path())
            .expect("read file metadata")
            .permissions()
            .mode()
            & 0o777;

        assert_eq!(dir_mode, 0o700);
        assert_eq!(file_mode, 0o600);
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_audit_log_is_rejected_without_changing_the_target() {
        use std::io::ErrorKind;
        use std::os::unix::fs::{PermissionsExt, symlink};

        let dir = TestDir::new("symlink-log");
        fs::create_dir_all(dir.path()).expect("create test dir");
        let target = dir.path().join("target.txt");
        fs::write(&target, "do not touch").expect("write target");
        fs::set_permissions(&target, fs::Permissions::from_mode(0o644))
            .expect("set target permissions");
        symlink(&target, dir.path().join(AUDIT_FILE_NAME)).expect("create symlink");

        match AuditLog::open(dir.path()) {
            Err(AuditError::Io(error)) => assert_eq!(error.kind(), ErrorKind::InvalidInput),
            other => panic!("expected an invalid input error, got {other:?}"),
        }
        assert_eq!(
            fs::read_to_string(&target).expect("read target"),
            "do not touch"
        );
        assert_eq!(
            fs::metadata(&target)
                .expect("read target metadata")
                .permissions()
                .mode()
                & 0o777,
            0o644
        );
    }

    #[cfg(unix)]
    #[test]
    fn nofollow_open_rejects_a_symlink_without_a_prior_check() {
        use super::open_append_file;
        use std::os::unix::fs::symlink;

        let dir = TestDir::new("nofollow-open");
        fs::create_dir_all(dir.path()).expect("create test dir");
        let target = dir.path().join("target.txt");
        fs::write(&target, "do not touch").expect("write target");
        let link = dir.path().join("link.txt");
        symlink(&target, &link).expect("create symlink");

        let error = open_append_file(&link).expect_err("symlink must not open");
        assert_eq!(error.raw_os_error(), Some(libc::ELOOP));
        assert_eq!(
            fs::read_to_string(&target).expect("read target"),
            "do not touch"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_data_directory_is_rejected() {
        use std::io::ErrorKind;
        use std::os::unix::fs::symlink;

        let target = TestDir::new("symlink-dir-target");
        fs::create_dir_all(target.path()).expect("create target dir");
        let link = TestDir::new("symlink-dir-link");
        symlink(target.path(), link.path()).expect("create directory symlink");

        match AuditLog::open(link.path()) {
            Err(AuditError::Io(error)) => assert_eq!(error.kind(), ErrorKind::InvalidInput),
            other => panic!("expected an invalid input error, got {other:?}"),
        }
    }
}
