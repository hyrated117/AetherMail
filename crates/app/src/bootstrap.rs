// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Startup sequence for the Phase 1 application.

use std::error::Error;
use std::path::Path;

use aethermail_core::{App, AppConfig, AppState, ApplicationConfig};
use aethermail_keymap::Keymap;
use aethermail_mail::{MailboxProvider, MockMailbox};
use aethermail_security::{PolicyEngine, RuntimeMode};

use crate::keymap_config::load_keymap;
use crate::logging;

/// A fully started application with initialized state.
pub struct Started {
    /// Started core application.
    pub app: App,
    /// Initialized application state from the mock mailbox.
    pub state: AppState,
    /// Validated keybindings.
    pub keymap: Keymap,
    /// Validated application configuration.
    pub config: ApplicationConfig,
}

fn load_mode_policy(
    safe_mode: bool,
    config_path: Option<&Path>,
) -> Result<(ApplicationConfig, RuntimeMode, PolicyEngine), Box<dyn Error>> {
    let config = ApplicationConfig::load(safe_mode, config_path)?;
    let mode = if safe_mode {
        RuntimeMode::Safe
    } else {
        RuntimeMode::Standard
    };
    let policy = PolicyEngine::with_settings(mode, config.effective_security(safe_mode));
    Ok((config, mode, policy))
}

/// Prepare configuration and policy for the explicit migration command without
/// opening storage or constructing the application core.
pub fn migration_context(
    safe_mode: bool,
    config_path: Option<&Path>,
) -> Result<(AppConfig, PolicyEngine), Box<dyn Error>> {
    let (_, _, policy) = load_mode_policy(safe_mode, config_path)?;
    logging::init_logging()?;
    Ok((
        AppConfig {
            safe_mode,
            data_dir: None,
        },
        policy,
    ))
}

/// Start the application in the documented Phase 1 order:
///
/// 1. CLI parsing happens in `main`.
/// 2. Safe-mode status is supplied by the caller.
/// 3. Load default or requested configuration.
/// 4. Validate configuration.
/// 5. Initialize the security policy.
/// 6. Initialize application state from the mock mailbox.
/// 7. Load and validate keybindings.
/// 8. Initialize structured logging.
/// 9. Start the core application.
///
/// No network service is started and no real account is accessed. Safe mode
/// ignores custom configuration and custom keybindings.
pub fn start(
    safe_mode: bool,
    config_path: Option<&Path>,
    keybindings_path: Option<&Path>,
) -> Result<Started, Box<dyn Error>> {
    let (config, mode, policy) = load_mode_policy(safe_mode, config_path)?;

    let mailbox = MockMailbox::new()?;
    let messages = mailbox.list_messages()?;
    let state = AppState::new(messages);

    let keymap = load_keymap(safe_mode, keybindings_path)?;

    logging::init_logging()?;
    logging::record_started(
        mode.as_str(),
        &config.localization.locale,
        state.messages.len(),
    );

    let app = App::start_with_policy(
        AppConfig {
            safe_mode,
            data_dir: None,
        },
        policy,
    )?;

    Ok(Started {
        app,
        state,
        keymap,
        config,
    })
}
