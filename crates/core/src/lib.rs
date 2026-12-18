// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Application startup for AetherMail AI.
//!
//! This crate composes the foundation boundaries: startup configuration
//! validation, runtime mode, built-in policy, the local audit log and guarded
//! local storage. Mail and AI services are not part of this slice.

#![forbid(unsafe_code)]

use std::error::Error;
use std::fmt;
use std::path::PathBuf;

use aethermail_security::{
    AuditAction, AuditError, AuditLog, Capability, Decision, PolicyEngine, RuntimeMode,
};
use aethermail_storage::{Database, SqliteStore};

use crate::storage::DATABASE_FILE_NAME;

mod storage;

pub mod config;
pub mod domain;
pub mod palette;
pub mod preferences;
pub mod state;

pub use aethermail_storage::{
    DEFAULT_FOLDERS, DEMO_ACCOUNT_ID, DraftRecord, FolderSummary, MailboxCursor, MailboxPage,
    MessageDetail, MessageSummary, NewMessage, SearchHit, StorageError, StoredAttachment,
    StoredMessage,
};
pub use config::{ApplicationConfig, ConfigError, LocalizationSettings, UiSettings};
pub use domain::{
    Account, AccountId, AttachmentMetadata, DomainError, Draft, DraftId, EmailAddress, Folder,
    FolderId, Message, MessageId, ThreadId,
};
pub use palette::{PaletteCommand, filtered_commands};
pub use preferences::{
    KEY_LAST_VIEW, KEY_LOCALE, KEY_SELECTED_ACCOUNT, KEY_SELECTED_FOLDER, KEY_THEME,
    UserPreferences,
};
pub use state::{
    Action, AppError, AppMode, AppState, ComposeField, FOLDERS, FocusedPane, Notification,
    NotificationKind, PALETTE_COMMAND_COUNT, ScrollPositions, SearchResultItem, StorageStatus,
    reduce,
};
pub use storage::StorageAccessError;

/// Product name used in output.
pub const APP_NAME: &str = "AetherMail AI";

/// Version of the core crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Environment variable that overrides the application data directory.
pub const DATA_DIR_ENV: &str = "AETHERMAIL_DATA_DIR";

/// Startup options for the application core.
#[derive(Debug, Clone, Default)]
pub struct AppConfig {
    /// When true, safe mode denies every capability.
    pub safe_mode: bool,
    /// Override the application data directory. Used by tests and development.
    pub data_dir: Option<PathBuf>,
}

/// A started application core with its effective policy, audit log and optional
/// local storage.
#[derive(Debug)]
pub struct App {
    mode: RuntimeMode,
    policy: PolicyEngine,
    audit: AuditLog,
    storage: Option<Database>,
    phase2: Option<SqliteStore>,
}

/// Errors that stop the application from starting.
#[derive(Debug)]
pub enum StartupError {
    /// No data directory could be found. Set `AETHERMAIL_DATA_DIR`.
    DataDirUnavailable,
    /// The startup configuration is invalid.
    Config(&'static str),
    /// The local audit log could not be opened or written.
    Audit(AuditError),
    /// The local storage database could not be opened.
    Storage(StorageError),
}

impl fmt::Display for StartupError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DataDirUnavailable => formatter.write_str(
                "no data directory is available; set AETHERMAIL_DATA_DIR or a home directory",
            ),
            Self::Config(message) => write!(formatter, "invalid configuration: {message}"),
            Self::Audit(error) => write!(formatter, "{error}"),
            Self::Storage(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for StartupError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::DataDirUnavailable | Self::Config(_) => None,
            Self::Audit(error) => Some(error),
            Self::Storage(error) => Some(error),
        }
    }
}

impl From<AuditError> for StartupError {
    fn from(error: AuditError) -> Self {
        Self::Audit(error)
    }
}

impl From<StorageError> for StartupError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

impl App {
    /// Start the application core.
    ///
    /// Startup validates the configuration, resolves the data directory,
    /// prepares the runtime mode and policy, opens the local audit log and
    /// records an `app_started` event. If the audit log cannot be opened or
    /// written, startup fails. If the policy allows `mail.sync`, startup opens
    /// the local SQLite store and records a `storage_opened` event. Later
    /// stages load secrets and start mail or AI services only after this step,
    /// and only when the policy allows them.
    pub fn start(config: AppConfig) -> Result<Self, StartupError> {
        let mode = if config.safe_mode {
            RuntimeMode::Safe
        } else {
            RuntimeMode::Standard
        };
        let policy = PolicyEngine::builtin(mode);
        Self::start_with_policy(config, policy)
    }

    /// Start the application core with an explicit policy.
    ///
    /// The policy mode must match the startup mode. Safe mode policy settings
    /// are always forced by [`PolicyEngine`]. Startup validates the config,
    /// resolves the data directory, opens the audit log and records startup
    /// before it opens storage when `mail.sync` is allowed.
    pub fn start_with_policy(
        config: AppConfig,
        policy: PolicyEngine,
    ) -> Result<Self, StartupError> {
        validate_config(&config)?;
        let mode = if config.safe_mode {
            RuntimeMode::Safe
        } else {
            RuntimeMode::Standard
        };
        if policy.mode() != mode {
            return Err(StartupError::Config(
                "policy mode does not match startup mode",
            ));
        }
        let data_dir = match config.data_dir {
            Some(directory) => directory,
            None => default_data_dir()?,
        };
        let audit = AuditLog::open(&data_dir)?;

        audit.append(
            AuditAction::AppStarted,
            &format!("version={VERSION}; mode={}", mode.as_str()),
        )?;

        let (storage, phase2) = if policy.check(Capability::MailSync) == Decision::Allow {
            let database_path = data_dir.join(DATABASE_FILE_NAME);
            let database = Database::open(&database_path)?;
            let schema = database.schema_version()?;
            audit.append(AuditAction::StorageOpened, &format!("schema={schema}"))?;
            (Some(database), Some(SqliteStore::new(database_path)))
        } else {
            (None, None)
        };

        Ok(Self {
            mode,
            policy,
            audit,
            storage,
            phase2,
        })
    }

    /// The mode the application started in.
    pub fn mode(&self) -> RuntimeMode {
        self.mode
    }

    /// The effective built-in policy.
    pub fn policy(&self) -> &PolicyEngine {
        &self.policy
    }

    /// The local audit log.
    pub fn audit(&self) -> &AuditLog {
        &self.audit
    }
}

fn validate_config(config: &AppConfig) -> Result<(), StartupError> {
    if config
        .data_dir
        .as_ref()
        .is_some_and(|directory| directory.as_os_str().is_empty())
    {
        return Err(StartupError::Config("data directory must not be empty"));
    }
    Ok(())
}

/// Resolve the application data directory.
///
/// `AETHERMAIL_DATA_DIR` takes priority when it is set and not empty. Otherwise
/// the platform data directory is used, with `aethermail` appended.
pub fn default_data_dir() -> Result<PathBuf, StartupError> {
    if let Some(directory) = std::env::var_os(DATA_DIR_ENV).filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(directory));
    }

    let base = platform_data_dir().ok_or(StartupError::DataDirUnavailable)?;
    Ok(base.join("aethermail"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Platform {
    Windows,
    MacOs,
    Linux,
    Other,
}

impl Platform {
    fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(unix) {
            Self::Linux
        } else {
            Self::Other
        }
    }
}

fn platform_data_dir() -> Option<PathBuf> {
    platform_data_dir_for(Platform::current(), |key| std::env::var_os(key))
}

/// Resolve the base data directory for a platform using the given environment lookup.
fn platform_data_dir_for(
    platform: Platform,
    env: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    let non_empty = |key: &str| {
        env(key)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    match platform {
        Platform::Windows => non_empty("LOCALAPPDATA").or_else(|| non_empty("APPDATA")),
        Platform::MacOs => {
            non_empty("HOME").map(|home| home.join("Library").join("Application Support"))
        }
        Platform::Linux => non_empty("XDG_DATA_HOME")
            .or_else(|| non_empty("HOME").map(|home| home.join(".local").join("share"))),
        Platform::Other => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{App, AppConfig, NewMessage, StartupError, StorageAccessError};
    use aethermail_security::{AuditAction, Capability, Decision, PolicyEngine, RuntimeMode};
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
                "aethermail-core-{label}-{}-{unique}",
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
    fn platform_data_dirs_follow_each_platform_rule() {
        use super::{Platform, platform_data_dir_for};
        use std::collections::BTreeMap;
        use std::ffi::OsString;

        let lookup = |entries: &BTreeMap<&str, &str>| {
            let map: BTreeMap<String, String> = entries
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect();
            move |key: &str| map.get(key).map(OsString::from)
        };

        let windows = BTreeMap::from([
            ("LOCALAPPDATA", "local-app-data"),
            ("APPDATA", "roaming-app-data"),
        ]);
        assert_eq!(
            platform_data_dir_for(Platform::Windows, lookup(&windows)),
            Some(PathBuf::from("local-app-data"))
        );
        let roaming = BTreeMap::from([("LOCALAPPDATA", ""), ("APPDATA", "roaming-app-data")]);
        assert_eq!(
            platform_data_dir_for(Platform::Windows, lookup(&roaming)),
            Some(PathBuf::from("roaming-app-data"))
        );
        assert_eq!(
            platform_data_dir_for(Platform::Windows, lookup(&BTreeMap::new())),
            None
        );

        let macos = BTreeMap::from([("HOME", "home-dir")]);
        assert_eq!(
            platform_data_dir_for(Platform::MacOs, lookup(&macos)),
            Some(
                PathBuf::from("home-dir")
                    .join("Library")
                    .join("Application Support")
            )
        );
        assert_eq!(
            platform_data_dir_for(Platform::MacOs, lookup(&BTreeMap::new())),
            None
        );

        let linux_xdg = BTreeMap::from([("XDG_DATA_HOME", "xdg-dir"), ("HOME", "home-dir")]);
        assert_eq!(
            platform_data_dir_for(Platform::Linux, lookup(&linux_xdg)),
            Some(PathBuf::from("xdg-dir"))
        );
        assert_eq!(
            platform_data_dir_for(Platform::Linux, lookup(&macos)),
            Some(PathBuf::from("home-dir").join(".local").join("share"))
        );
        assert_eq!(
            platform_data_dir_for(Platform::Linux, lookup(&BTreeMap::new())),
            None
        );
        assert_eq!(
            platform_data_dir_for(Platform::Other, lookup(&linux_xdg)),
            None
        );
    }

    fn start_app(dir: &TestDir, safe_mode: bool) -> App {
        App::start(AppConfig {
            safe_mode,
            data_dir: Some(dir.path().to_path_buf()),
        })
        .expect("start app")
    }

    fn message(id: &str, account_id: &str) -> NewMessage {
        NewMessage {
            id: id.to_owned(),
            account_id: account_id.to_owned(),
            folder: "INBOX".to_owned(),
            remote_uid: None,
            subject: "Subject".to_owned(),
            sender: "sender@example.com".to_owned(),
            recipients: "recipient@example.com".to_owned(),
            body: "Body".to_owned(),
            received_at: "2026-12-01T10:00:00Z".to_owned(),
            is_read: false,
        }
    }

    #[test]
    fn empty_config_data_dir_is_rejected() {
        let error = App::start(AppConfig {
            safe_mode: false,
            data_dir: Some(PathBuf::new()),
        })
        .expect_err("empty data directory should fail");

        assert_eq!(
            error.to_string(),
            "invalid configuration: data directory must not be empty"
        );
        match error {
            StartupError::Config(message) => {
                assert_eq!(message, "data directory must not be empty");
            }
            other => panic!("expected a config error, got {other:?}"),
        }
    }

    #[test]
    fn start_with_policy_rejects_mismatched_mode() {
        let dir = TestDir::new("mode-mismatch");
        let result = App::start_with_policy(
            AppConfig {
                safe_mode: true,
                data_dir: Some(dir.path().to_path_buf()),
            },
            PolicyEngine::builtin(RuntimeMode::Standard),
        );

        assert!(matches!(
            result,
            Err(StartupError::Config(
                "policy mode does not match startup mode"
            ))
        ));
        assert!(!dir.path().join("audit.jsonl").exists());
    }

    #[test]
    fn storage_open_failure_stops_startup() {
        let dir = TestDir::new("storage-failure");
        fs::create_dir_all(dir.path()).expect("create data directory");
        fs::create_dir(dir.path().join("aethermail.sqlite")).expect("create invalid database path");

        let result = App::start(AppConfig {
            safe_mode: false,
            data_dir: Some(dir.path().to_path_buf()),
        });
        assert!(matches!(result, Err(StartupError::Storage(_))));

        let raw = fs::read_to_string(dir.path().join("audit.jsonl")).expect("read audit log");
        assert!(raw.contains("app_started"));
    }

    #[test]
    fn standard_start_opens_storage_and_writes_audit_event() {
        let dir = TestDir::new("standard-start");
        let app = start_app(&dir, false);

        assert_eq!(app.mode(), RuntimeMode::Standard);
        assert!(dir.path().join("aethermail.sqlite").is_file());

        let events = app.audit().tail(10).expect("read audit log");
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].action, AuditAction::AppStarted);
        assert_eq!(events[1].action, AuditAction::StorageOpened);
        assert_eq!(events[1].detail, "schema=2");
    }

    #[test]
    fn safe_mode_start_denies_all_capabilities_and_writes_audit_event() {
        let dir = TestDir::new("safe-mode");
        let app = start_app(&dir, true);

        assert_eq!(app.mode(), RuntimeMode::Safe);
        for capability in Capability::ALL {
            assert_eq!(
                app.policy().check(capability),
                Decision::Deny,
                "{capability}"
            );
        }

        assert!(!dir.path().join("aethermail.sqlite").exists());
        let events = app.audit().tail(10).expect("read audit log");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].action, AuditAction::AppStarted);
        assert!(events[0].detail.contains("mode=safe_mode"));
    }

    #[test]
    fn safe_mode_storage_access_is_denied_and_audited() {
        let dir = TestDir::new("safe-denied");
        let app = start_app(&dir, true);

        let error = app
            .list_messages("account-1", "INBOX", 10, None)
            .expect_err("storage access should be denied");
        match error {
            StorageAccessError::Denied {
                operation,
                capability,
            } => {
                assert_eq!(operation, "list");
                assert_eq!(capability, Capability::MailSync);
            }
            other => panic!("expected a policy denial, got {other:?}"),
        }

        assert!(!dir.path().join("aethermail.sqlite").exists());
        let events = app.audit().tail(10).expect("read audit log");
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].action, AuditAction::AppStarted);
        assert_eq!(events[1].action, AuditAction::StorageDenied);
        assert_eq!(
            events[1].detail,
            "operation=list; account=account-1; folder=INBOX; limit=10; capability=mail.sync; mode=safe_mode"
        );
    }

    #[test]
    fn guard_audits_reads_and_writes_without_query_text() {
        let dir = TestDir::new("guard");
        let app = start_app(&dir, false);

        app.insert_message(&message("m1", "account-1"))
            .expect("insert message");
        assert!(
            app.search_messages("account-1", "secretquery", 10)
                .expect("search messages")
                .is_empty()
        );
        let page = app
            .list_messages("account-1", "INBOX", 10, None)
            .expect("list messages");
        assert_eq!(page.messages.len(), 1);
        let stored = app
            .get_message("account-1", "m1")
            .expect("get message")
            .expect("message");
        assert_eq!(stored.subject, "Subject");
        assert!(
            app.delete_message("account-1", "m1")
                .expect("delete message")
        );

        let events = app.audit().tail(20).expect("read audit log");
        let actions: Vec<AuditAction> = events.iter().map(|event| event.action).collect();
        assert_eq!(
            actions,
            vec![
                AuditAction::AppStarted,
                AuditAction::StorageOpened,
                AuditAction::StorageWrite,
                AuditAction::StorageRead,
                AuditAction::StorageRead,
                AuditAction::StorageRead,
                AuditAction::StorageWrite,
            ]
        );
        assert_eq!(
            events[2].detail,
            "operation=insert; account=account-1; message=m1"
        );
        assert_eq!(
            events[3].detail,
            "operation=search; account=account-1; limit=10"
        );
        assert_eq!(
            events[4].detail,
            "operation=list; account=account-1; folder=INBOX; limit=10"
        );
        assert_eq!(
            events[5].detail,
            "operation=get; account=account-1; message=m1"
        );
        assert_eq!(
            events[6].detail,
            "operation=delete; account=account-1; message=m1"
        );
        assert!(
            !events
                .iter()
                .any(|event| event.detail.contains("secretquery"))
        );
    }

    #[test]
    fn audit_failure_prevents_storage_access() {
        let dir = TestDir::new("audit-failure");
        let app = start_app(&dir, false);
        let audit_path = app.audit().path().to_path_buf();
        fs::remove_file(&audit_path).expect("remove audit log");
        fs::create_dir(&audit_path).expect("replace audit log with a directory");

        let result = app.insert_message(&message("m1", "account-1"));
        assert!(matches!(result, Err(StorageAccessError::Audit(_))));

        fs::remove_dir(&audit_path).expect("remove audit directory");
        assert!(
            app.get_message("account-1", "m1")
                .expect("get message")
                .is_none()
        );
    }

    #[test]
    fn get_and_delete_are_scoped_to_account() {
        let dir = TestDir::new("account-scope");
        let app = start_app(&dir, false);
        app.insert_message(&message("b1", "account-2"))
            .expect("insert message");

        assert!(
            app.get_message("account-1", "b1")
                .expect("get other account")
                .is_none()
        );
        assert!(
            !app.delete_message("account-1", "b1")
                .expect("delete other account")
        );
        assert!(
            app.get_message("account-2", "b1")
                .expect("get own account")
                .is_some()
        );
        assert!(
            app.delete_message("account-2", "b1")
                .expect("delete own account")
        );

        let events = app.audit().tail(20).expect("read audit log");
        assert!(
            events
                .iter()
                .any(|event| event.detail == "operation=get; account=account-1; message=b1")
        );
        assert!(
            events
                .iter()
                .any(|event| event.detail == "operation=delete; account=account-1; message=b1")
        );
    }
}
