// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Application startup for AetherMail AI.
//!
//! This crate composes the security boundaries that exist in the foundation
//! slice: runtime mode, built-in policy and the local audit log. Mail, storage
//! and AI services are not part of this slice.

#![forbid(unsafe_code)]

use std::error::Error;
use std::fmt;
use std::path::PathBuf;

use aethermail_security::{AuditAction, AuditError, AuditLog, PolicyEngine, RuntimeMode};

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

/// A started application core with its effective policy and audit log.
#[derive(Debug)]
pub struct App {
    mode: RuntimeMode,
    policy: PolicyEngine,
    audit: AuditLog,
}

/// Errors that stop the application from starting.
#[derive(Debug)]
pub enum StartupError {
    /// No data directory could be found. Set `AETHERMAIL_DATA_DIR`.
    DataDirUnavailable,
    /// The local audit log could not be opened or written.
    Audit(AuditError),
}

impl fmt::Display for StartupError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DataDirUnavailable => formatter.write_str(
                "no data directory is available; set AETHERMAIL_DATA_DIR or a home directory",
            ),
            Self::Audit(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for StartupError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::DataDirUnavailable => None,
            Self::Audit(error) => Some(error),
        }
    }
}

impl From<AuditError> for StartupError {
    fn from(error: AuditError) -> Self {
        Self::Audit(error)
    }
}

impl App {
    /// Start the application core.
    ///
    /// Startup prepares the runtime mode and policy, opens the local audit log
    /// and records an `app_started` event. If the audit log cannot be opened or
    /// written, startup fails. Later stages load secrets and start mail or AI
    /// services only after this step, and only when the policy allows them.
    pub fn start(config: AppConfig) -> Result<Self, StartupError> {
        let data_dir = match config.data_dir {
            Some(directory) => directory,
            None => default_data_dir()?,
        };
        let mode = if config.safe_mode {
            RuntimeMode::Safe
        } else {
            RuntimeMode::Standard
        };
        let policy = PolicyEngine::builtin(mode);
        let audit = AuditLog::open(&data_dir)?;

        audit.append(
            AuditAction::AppStarted,
            &format!("version={VERSION}; mode={}", mode.as_str()),
        )?;

        Ok(Self {
            mode,
            policy,
            audit,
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

#[cfg(target_os = "windows")]
fn platform_data_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

#[cfg(target_os = "macos")]
fn platform_data_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(|home| {
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
        })
}

#[cfg(all(unix, not(target_os = "macos")))]
fn platform_data_dir() -> Option<PathBuf> {
    if let Some(directory) = std::env::var_os("XDG_DATA_HOME").filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(directory));
    }

    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(|home| PathBuf::from(home).join(".local").join("share"))
}

#[cfg(not(any(unix, target_os = "windows")))]
fn platform_data_dir() -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::{App, AppConfig};
    use aethermail_security::{AuditAction, Capability, Decision, RuntimeMode};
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
    fn safe_mode_start_denies_all_capabilities_and_writes_audit_event() {
        let dir = TestDir::new("safe-mode");
        let app = App::start(AppConfig {
            safe_mode: true,
            data_dir: Some(dir.path().to_path_buf()),
        })
        .expect("start app");

        assert_eq!(app.mode(), RuntimeMode::Safe);
        for capability in Capability::ALL {
            assert_eq!(
                app.policy().check(capability),
                Decision::Deny,
                "{capability}"
            );
        }

        let events = app.audit().tail(10).expect("read audit log");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].action, AuditAction::AppStarted);
        assert!(events[0].detail.contains("mode=safe_mode"));
    }
}
