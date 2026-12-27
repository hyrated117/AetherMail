// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Terminal lifecycle, keyboard handling and asynchronous action dispatcher.

use std::error::Error;
use std::io::{self, stdout};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aethermail_core::{
    AccountId, Action, App, AppError, AppMode, AppState, AttachmentMetadata, DEMO_ACCOUNT_ID,
    DraftRecord, EmailAddress, FOLDERS, FocusedPane, FolderId, Message, MessageDetail, MessageId,
    MessageSummary, Notification, NotificationKind, PaletteCommand, SearchResultItem,
    StorageAccessError, StorageStatus, ThreadId, UserPreferences, filtered_commands, reduce,
};
use aethermail_keymap::{
    KeyAction, KeyCode as MapKeyCode, KeySequence, KeyStroke, Keymap, Lookup, Mode, Modifiers,
};
use aethermail_localization::{Locale, Translator};
use aethermail_security::{Capability, Decision, RuntimeMode};
use aethermail_ui::{Theme, render_terminal};
use crossterm::cursor::{Hide, Show};
use crossterm::event::{
    self, Event, KeyCode as TermKeyCode, KeyEvent, KeyEventKind, KeyModifiers as TermModifiers,
};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use crate::bootstrap::Started;

struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> io::Result<Self> {
        enable_raw_mode()?;
        if let Err(error) = execute!(stdout(), EnterAlternateScreen, Hide) {
            let _ = disable_raw_mode();
            return Err(error);
        }
        Ok(Self)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(stdout(), LeaveAlternateScreen, Show);
    }
}

struct Session {
    app: App,
    state: AppState,
    keymap: Keymap,
    translator: Translator,
    preferences: UserPreferences,
    config_locale: String,
    config_theme: String,
    pending: Vec<KeyStroke>,
}

/// Run the terminal interface until quit. The terminal guard restores raw mode
/// and the alternate screen on normal exit and on recoverable errors.
pub async fn run(started: Started, demo: bool) -> Result<(), Box<dyn Error>> {
    let mut session = Session::new(started, demo).await;
    let result = run_loop(&mut session).await;
    session.app.close_async().await;
    result
}

async fn run_loop(session: &mut Session) -> Result<(), Box<dyn Error>> {
    let _guard = TerminalGuard::enter()?;
    let backend = CrosstermBackend::new(stdout());
    // Alternate screen starts blank. Do not call Terminal::clear here: it
    // queries the cursor position, which fails on terminals that do not answer
    // device-status requests.
    let mut terminal = Terminal::new(backend)?;

    let mut dirty = true;
    loop {
        if dirty {
            let theme = Theme::for_name(&session.state.theme);
            terminal.draw(|frame| {
                render_terminal(frame, &session.state, &session.translator, &theme);
            })?;
            dirty = false;
        }
        if session.state.quit_requested {
            break;
        }
        if event::poll(Duration::from_millis(100))? {
            match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => {
                    if session.handle_key(key).await {
                        dirty = true;
                    }
                }
                Event::Resize(_, _) => dirty = true,
                _ => {}
            }
        }
    }
    Ok(())
}

impl Session {
    async fn new(started: Started, demo: bool) -> Self {
        let Started {
            app,
            state: _,
            keymap,
            config,
        } = started;
        let mut session = Self {
            app,
            state: AppState::new(Vec::new()),
            keymap,
            translator: translator_for("en"),
            preferences: UserPreferences::default(),
            config_locale: config.localization.locale.clone(),
            config_theme: config.ui.theme.clone(),
            pending: Vec::new(),
        };
        session.initialize(demo).await;
        session
    }

    async fn initialize(&mut self, demo: bool) {
        let started_at = std::time::Instant::now();
        let safe_mode = self.app.mode() == RuntimeMode::Safe;
        let storage_available = policy_allows_storage(&self.app);
        let mut startup_error: Option<&'static str> = None;
        let mut preferences = UserPreferences::default();
        if storage_available {
            match self.app.load_preferences_async().await {
                Ok(stored) => {
                    preferences = UserPreferences::from_stored(
                        &stored,
                        false,
                        &self.config_locale,
                        &self.config_theme,
                    );
                }
                Err(error) => {
                    startup_error = Some(storage_error_key(&error, "error.preferences_failed"));
                }
            }
        }
        let translator = translator_for(&preferences.locale);
        preferences.locale = translator.locale().tag().to_owned();
        self.translator = translator;

        if demo
            && storage_available
            && let Err(error) = self.app.seed_demo_data_async().await
        {
            startup_error = Some(storage_error_key(&error, "error.storage_unavailable"));
        }

        let preferred = if demo {
            Some(DEMO_ACCOUNT_ID)
        } else if preferences.selected_account.is_empty() {
            None
        } else {
            Some(preferences.selected_account.as_str())
        };
        let mut account_id = if demo {
            DEMO_ACCOUNT_ID.to_owned()
        } else if preferences.selected_account.is_empty() {
            "local".to_owned()
        } else {
            preferences.selected_account.clone()
        };
        let mut account_resolved = false;
        if storage_available {
            match self.app.resolve_account_async(preferred).await {
                Ok(account) => {
                    account_id.clone_from(&account);
                    preferences.selected_account = account;
                    account_resolved = true;
                }
                Err(error) => {
                    startup_error = Some(storage_error_key(&error, "error.storage_unavailable"));
                }
            }
        }

        self.preferences = preferences.clone();
        self.apply(Action::SessionLoaded {
            account_id,
            folder: preferences.selected_folder.clone(),
            locale: preferences.locale.clone(),
            theme: preferences.theme.clone(),
            safe_mode,
            storage_available,
        });
        self.apply(Action::SetKeyBackupAt(preferences.last_key_backup_at));
        if account_resolved {
            self.load_current_folder().await;
        } else if storage_available {
            self.apply(Action::SetStorageStatus(StorageStatus::Unavailable));
        }
        if let Some(key) = startup_error {
            self.notify(NotificationKind::Error, key);
        }
        tracing::info!(
            event = "session_ready",
            duration_ms = u64::try_from(started_at.elapsed().as_millis()).unwrap_or(u64::MAX),
            folder_count = self.state.folders.len(),
            message_count = self.state.messages.len(),
            safe_mode = self.state.safe_mode,
            storage_ready = self.storage_ready()
        );
    }

    fn storage_ready(&self) -> bool {
        !self.state.safe_mode && self.state.storage_status == StorageStatus::Available
    }

    fn storage_denied_key(&self) -> &'static str {
        if self.state.safe_mode {
            "error.safe_mode_readonly"
        } else {
            "error.storage_unavailable"
        }
    }

    fn apply(&mut self, action: Action) {
        match reduce(&self.state, action) {
            Ok(next) => self.state = next,
            Err(error) => {
                let key = app_error_key(&error);
                self.notify(NotificationKind::Error, key);
            }
        }
    }

    fn notify(&mut self, kind: NotificationKind, key: &'static str) {
        if let Ok(next) = reduce(&self.state, Action::Notify(Notification { kind, key })) {
            self.state = next;
        }
    }

    async fn load_current_folder(&mut self) {
        if !self.storage_ready() {
            return;
        }
        let account = self.state.account_id.clone();
        let folder = self.state.current_folder.clone();
        let folders = match self.app.list_folders_async(&account).await {
            Ok(folders) => folders,
            Err(error) => {
                self.notify_storage_error(&error, "error.folder_failed");
                return;
            }
        };
        self.apply(Action::FoldersLoaded(folders));
        if folder == "Drafts" {
            match self.app.list_drafts_async(&account).await {
                Ok(drafts) => {
                    self.apply(Action::DraftsLoaded(drafts));
                    self.apply(Action::SetStorageStatus(StorageStatus::Available));
                }
                Err(error) => self.notify_storage_error(&error, "error.folder_failed"),
            }
        } else {
            match self
                .app
                .list_folder_messages_async(&account, &folder, 100)
                .await
            {
                Ok(summaries) => {
                    let messages: Vec<Message> = summaries
                        .iter()
                        .filter_map(|summary| message_from_summary(summary, &account, &folder))
                        .collect();
                    self.apply(Action::MessagesLoaded(messages));
                    self.apply(Action::SetStorageStatus(StorageStatus::Available));
                }
                Err(error) => self.notify_storage_error(&error, "error.folder_failed"),
            }
        }
    }

    async fn refresh_folders(&mut self) {
        if !self.storage_ready() {
            return;
        }
        let account = self.state.account_id.clone();
        match self.app.list_folders_async(&account).await {
            Ok(folders) => self.apply(Action::FoldersLoaded(folders)),
            Err(error) => self.notify_storage_error(&error, "error.folder_failed"),
        }
    }

    async fn refresh_drafts(&mut self) {
        if !self.storage_ready() {
            return;
        }
        let account = self.state.account_id.clone();
        match self.app.list_drafts_async(&account).await {
            Ok(drafts) => self.apply(Action::DraftsLoaded(drafts)),
            Err(error) => self.notify_storage_error(&error, "error.folder_failed"),
        }
    }

    fn notify_storage_error(&mut self, error: &StorageAccessError, fallback: &'static str) {
        let key = storage_error_key(error, fallback);
        self.notify(NotificationKind::Error, key);
    }

    async fn save_preferences(&mut self) -> Result<(), StorageAccessError> {
        self.preferences.selected_folder = self.state.current_folder.clone();
        self.preferences.locale = self.state.locale.clone();
        self.preferences.theme = self.state.theme.clone();
        self.preferences.last_view = self.state.mode.as_str().to_owned();
        if !self.state.account_id.is_empty() {
            self.preferences.selected_account = self.state.account_id.clone();
        }
        let map = self.preferences.to_map();
        self.app.save_preferences_async(&map).await
    }

    async fn persist_preferences_best_effort(&mut self) {
        if !self.storage_ready() {
            return;
        }
        if let Err(error) = self.save_preferences().await {
            let key = storage_error_key(&error, "error.preferences_failed");
            self.notify(NotificationKind::Error, key);
        }
    }

    async fn dispatch_switch_folder(&mut self, folder: &str) {
        if !FOLDERS.contains(&folder) {
            self.notify(NotificationKind::Error, "error.invalid_action");
            return;
        }
        if !self.storage_ready() {
            let key = self.storage_denied_key();
            self.notify(NotificationKind::Error, key);
            return;
        }
        self.apply(Action::SwitchFolder(folder.to_owned()));
        self.load_current_folder().await;
        self.persist_preferences_best_effort().await;
    }

    async fn load_message_detail(&mut self, id: &MessageId) {
        if !self.storage_ready() {
            self.notify(NotificationKind::Error, "error.storage_unavailable");
            return;
        }
        let account = self.state.account_id.clone();
        let id_text = id.as_str().to_owned();
        match self.app.load_message_detail_async(&account, &id_text).await {
            Ok(Some(detail)) => {
                if let Some(message) = message_from_detail(&detail) {
                    self.apply(Action::MessageLoaded(message));
                } else {
                    self.notify(NotificationKind::Error, "error.message_load_failed");
                    if self.state.mode == AppMode::Message {
                        self.apply(Action::Back);
                    }
                }
            }
            Ok(None) => {
                self.notify(NotificationKind::Error, "error.message_load_failed");
                if self.state.mode == AppMode::Message {
                    self.apply(Action::Back);
                }
            }
            Err(error) => {
                self.notify_storage_error(&error, "error.message_load_failed");
                if self.state.mode == AppMode::Message {
                    self.apply(Action::Back);
                }
            }
        }
    }

    async fn open_selected_message(&mut self) {
        match reduce(&self.state, Action::OpenMessage) {
            Ok(next) => {
                let open_id = next.open_message.clone();
                let opened = next.mode == AppMode::Message;
                self.state = next;
                if opened && let Some(id) = open_id {
                    self.load_message_detail(&id).await;
                }
            }
            Err(error) => {
                let key = app_error_key(&error);
                self.notify(NotificationKind::Error, key);
            }
        }
    }

    fn open_selected_draft(&mut self) {
        if let Some(record) = self.state.selected_draft().cloned() {
            self.apply(Action::LoadDraft(record));
        } else {
            self.notify(NotificationKind::Error, "error.selection_required");
        }
    }

    async fn dispatch_open_message(&mut self) {
        match self.state.mode {
            AppMode::Inbox => {
                if self.state.focused_pane == FocusedPane::Folders {
                    let folder = self
                        .state
                        .folders
                        .get(self.state.selected_folder_index.unwrap_or(0))
                        .map(|folder| folder.name.clone());
                    if let Some(folder) = folder {
                        self.dispatch_switch_folder(&folder).await;
                    } else {
                        self.notify(NotificationKind::Error, "error.selection_required");
                    }
                } else if self.state.current_folder == "Drafts" {
                    self.open_selected_draft();
                } else {
                    self.open_selected_message().await;
                }
            }
            AppMode::Search => self.open_selected_message().await,
            _ => {}
        }
    }

    async fn dispatch_archive(&mut self) {
        let Some(id) = self.state.target_message_id() else {
            self.notify(NotificationKind::Error, "error.selection_required");
            return;
        };
        if !self.storage_ready() {
            let key = self.storage_denied_key();
            self.notify(NotificationKind::Error, key);
            return;
        }
        let account = self.state.account_id.clone();
        match self
            .app
            .move_message_async(&account, id.as_str(), "Archive")
            .await
        {
            Ok(true) => {
                self.apply(Action::Archive);
                self.refresh_folders().await;
            }
            Ok(false) => self.notify(NotificationKind::Error, "error.archive_failed"),
            Err(error) => self.notify_storage_error(&error, "error.archive_failed"),
        }
    }

    fn dispatch_request_delete(&mut self) {
        if matches!(self.state.mode, AppMode::Inbox | AppMode::Message) {
            self.apply(Action::RequestDelete);
        }
    }

    async fn dispatch_confirm_delete(&mut self) {
        let Some(id) = self.state.confirm_delete_id.clone() else {
            self.apply(Action::CancelDelete);
            self.notify(NotificationKind::Error, "error.selection_required");
            return;
        };
        if !self.storage_ready() {
            self.apply(Action::CancelDelete);
            let key = self.storage_denied_key();
            self.notify(NotificationKind::Error, key);
            return;
        }
        let account = self.state.account_id.clone();
        match self.app.delete_message_async(&account, id.as_str()).await {
            Ok(true) => {
                self.apply(Action::ConfirmDelete);
                self.refresh_folders().await;
            }
            Ok(false) => {
                self.apply(Action::CancelDelete);
                self.notify(NotificationKind::Error, "error.delete_failed");
            }
            Err(error) => {
                self.apply(Action::CancelDelete);
                self.notify_storage_error(&error, "error.delete_failed");
            }
        }
    }

    async fn dispatch_toggle_unread(&mut self) {
        let Some(id) = self.state.target_message_id() else {
            self.notify(NotificationKind::Error, "error.selection_required");
            return;
        };
        let Some(target) = self.state.target_message() else {
            self.notify(NotificationKind::Error, "error.selection_required");
            return;
        };
        let new_read = !target.is_read;
        if !self.storage_ready() {
            let key = self.storage_denied_key();
            self.notify(NotificationKind::Error, key);
            return;
        }
        let account = self.state.account_id.clone();
        match self
            .app
            .set_message_read_async(&account, id.as_str(), new_read)
            .await
        {
            Ok(true) => {
                self.apply(Action::ToggleUnread);
                self.refresh_folders().await;
            }
            Ok(false) => self.notify(NotificationKind::Error, "error.flag_failed"),
            Err(error) => self.notify_storage_error(&error, "error.flag_failed"),
        }
    }

    async fn dispatch_toggle_star(&mut self) {
        let Some(id) = self.state.target_message_id() else {
            self.notify(NotificationKind::Error, "error.selection_required");
            return;
        };
        let Some(target) = self.state.target_message() else {
            self.notify(NotificationKind::Error, "error.selection_required");
            return;
        };
        let new_star = !target.is_starred;
        if !self.storage_ready() {
            let key = self.storage_denied_key();
            self.notify(NotificationKind::Error, key);
            return;
        }
        let account = self.state.account_id.clone();
        match self
            .app
            .set_message_starred_async(&account, id.as_str(), new_star)
            .await
        {
            Ok(true) => self.apply(Action::ToggleStar),
            Ok(false) => self.notify(NotificationKind::Error, "error.flag_failed"),
            Err(error) => self.notify_storage_error(&error, "error.flag_failed"),
        }
    }

    fn dispatch_compose_new(&mut self) {
        if !self.storage_ready() {
            let key = self.storage_denied_key();
            self.notify(NotificationKind::Error, key);
            return;
        }
        self.apply(Action::ComposeNew);
    }

    async fn dispatch_save_draft(&mut self) {
        if self.state.mode != AppMode::Compose || !self.storage_ready() {
            let key = self.storage_denied_key();
            self.notify(NotificationKind::Error, key);
            return;
        }
        let draft_id = self
            .state
            .compose_draft_id
            .clone()
            .unwrap_or_else(generate_draft_id);
        let draft = DraftRecord {
            id: draft_id.clone(),
            account_id: self.state.account_id.clone(),
            recipient: self.state.compose_to.clone(),
            subject: self.state.compose_subject.clone(),
            body: self.state.compose_body.clone(),
        };
        match self.app.save_draft_async(&draft).await {
            Ok(()) => {
                self.apply(Action::DraftSaved { id: draft_id });
                if self.state.current_folder == "Drafts" {
                    self.refresh_drafts().await;
                }
            }
            Err(error) => self.notify_storage_error(&error, "error.save_failed"),
        }
    }

    async fn dispatch_confirm_discard(&mut self) {
        if self.state.mode != AppMode::Compose {
            return;
        }
        if let Some(id) = self.state.compose_draft_id.clone()
            && self.storage_ready()
        {
            let account = self.state.account_id.clone();
            if let Err(error) = self.app.delete_draft_async(&account, &id).await {
                self.notify_storage_error(&error, "error.compose_discard_failed");
                return;
            }
        }
        let in_drafts = self.state.current_folder == "Drafts";
        self.apply(Action::ConfirmDiscard);
        if in_drafts {
            self.refresh_drafts().await;
        }
    }

    async fn dispatch_back(&mut self) {
        match self.state.mode {
            AppMode::Compose => {
                if self.state.compose_dirty {
                    self.apply(Action::RequestDiscard);
                } else {
                    let in_drafts = self.state.current_folder == "Drafts";
                    self.apply(Action::Back);
                    if in_drafts {
                        self.refresh_drafts().await;
                    }
                }
            }
            _ => self.apply(Action::Back),
        }
    }

    async fn dispatch_quit(&mut self) {
        if self.storage_ready()
            && let Err(error) = self.save_preferences().await
        {
            let key = storage_error_key(&error, "error.preferences_failed");
            self.notify(NotificationKind::Error, key);
            return;
        }
        self.apply(Action::Quit);
    }

    async fn dispatch_search_submit(&mut self) {
        if !self.storage_ready() {
            let key = self.storage_denied_key();
            self.apply(Action::SearchFailed(key));
            self.notify(NotificationKind::Error, key);
            return;
        }
        let account = self.state.account_id.clone();
        let query = self.state.search_query.clone();
        match self.app.search_messages_async(&account, &query, 50).await {
            Ok(hits) => {
                let items: Vec<SearchResultItem> = hits
                    .into_iter()
                    .map(|hit| SearchResultItem {
                        id: hit.id,
                        folder: hit.folder,
                        subject: hit.subject,
                        sender: hit.sender,
                        received_at: hit.received_at,
                        snippet: hit.snippet,
                    })
                    .collect();
                self.apply(Action::SearchCompleted(items));
            }
            Err(error) => {
                let key = storage_error_key(&error, "error.search_failed");
                self.apply(Action::SearchFailed(key));
                self.notify(NotificationKind::Error, key);
            }
        }
    }

    async fn execute_palette_command(&mut self, command: PaletteCommand) {
        if let Some(reason) = command.disabled_reason(&self.state) {
            self.notify(NotificationKind::Info, reason);
            return;
        }
        match command {
            PaletteCommand::Search => {
                self.apply(Action::Back);
                if !matches!(self.state.mode, AppMode::Inbox | AppMode::Message) {
                    self.apply(Action::Back);
                }
                if matches!(self.state.mode, AppMode::Inbox | AppMode::Message) {
                    self.apply(Action::OpenSearch);
                }
            }
            PaletteCommand::Help => {
                self.apply(Action::Back);
                self.apply(Action::OpenHelp);
            }
            PaletteCommand::Compose => {
                self.apply(Action::Back);
                self.dispatch_compose_new();
            }
            PaletteCommand::Quit => {
                self.apply(Action::Back);
                self.dispatch_quit().await;
            }
            PaletteCommand::AiSummary
            | PaletteCommand::Plugins
            | PaletteCommand::RemoteImages
            | PaletteCommand::Send => {}
        }
    }

    async fn handle_key_action(&mut self, action: KeyAction) {
        match action {
            KeyAction::Back => self.dispatch_back().await,
            KeyAction::NextPane => self.apply(Action::FocusNextPane),
            KeyAction::PreviousPane => self.apply(Action::FocusPreviousPane),
            KeyAction::OpenInbox => self.dispatch_switch_folder("INBOX").await,
            KeyAction::OpenSent => self.dispatch_switch_folder("Sent").await,
            KeyAction::OpenDrafts => self.dispatch_switch_folder("Drafts").await,
            KeyAction::OpenArchive => self.dispatch_switch_folder("Archive").await,
            KeyAction::Search => self.apply(Action::OpenSearch),
            KeyAction::Compose => self.dispatch_compose_new(),
            KeyAction::OpenPalette => self.apply(Action::OpenPalette),
            KeyAction::OpenHelp => self.apply(Action::OpenHelp),
            KeyAction::Quit => self.dispatch_quit().await,
            KeyAction::OpenMessage => self.dispatch_open_message().await,
            KeyAction::Reply => self.apply(Action::Reply),
            KeyAction::Archive => self.dispatch_archive().await,
            KeyAction::Delete => self.dispatch_request_delete(),
            KeyAction::ToggleUnread => self.dispatch_toggle_unread().await,
            KeyAction::ToggleStar => self.dispatch_toggle_star().await,
            KeyAction::MoveUp | KeyAction::MoveDown => {
                let old_open = self.state.open_message.clone();
                let core_action = if matches!(action, KeyAction::MoveUp) {
                    Action::MoveUp
                } else {
                    Action::MoveDown
                };
                self.apply(core_action);
                if self.state.mode == AppMode::Message
                    && self.state.open_message != old_open
                    && let Some(id) = self.state.open_message.clone()
                {
                    self.load_message_detail(&id).await;
                }
            }
        }
    }

    async fn handle_compose_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(TermModifiers::CONTROL);
        let alt = key.modifiers.contains(TermModifiers::ALT);
        let shift = key.modifiers.contains(TermModifiers::SHIFT);
        if self.state.discard_confirm {
            match key.code {
                TermKeyCode::Char('y') | TermKeyCode::Char('Y') => {
                    self.dispatch_confirm_discard().await;
                }
                TermKeyCode::Char('n') | TermKeyCode::Char('N') | TermKeyCode::Esc => {
                    self.apply(Action::CancelDiscard);
                }
                _ => {}
            }
            return;
        }
        if ctrl && !alt && matches!(key.code, TermKeyCode::Char('s' | 'S')) {
            self.dispatch_save_draft().await;
            return;
        }
        match key.code {
            TermKeyCode::Esc => {
                if self.state.compose_dirty {
                    self.apply(Action::RequestDiscard);
                } else {
                    self.dispatch_back().await;
                }
            }
            TermKeyCode::BackTab => self.apply(Action::ComposePreviousField),
            TermKeyCode::Tab if shift => self.apply(Action::ComposePreviousField),
            TermKeyCode::Tab => self.apply(Action::ComposeNextField),
            TermKeyCode::Backspace => self.apply(Action::ComposeBackspace),
            TermKeyCode::Enter => self.apply(Action::ComposeNewline),
            TermKeyCode::Char(character) if !ctrl && !alt && !character.is_control() => {
                self.apply(Action::ComposeInput(character));
            }
            _ => {}
        }
    }

    async fn handle_search_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(TermModifiers::CONTROL);
        let alt = key.modifiers.contains(TermModifiers::ALT);
        match key.code {
            TermKeyCode::Esc => self.dispatch_back().await,
            TermKeyCode::Backspace => self.apply(Action::SearchBackspace),
            TermKeyCode::Enter => {
                if self.state.search_results.is_empty() {
                    self.dispatch_search_submit().await;
                } else {
                    self.dispatch_open_message().await;
                }
            }
            TermKeyCode::Up => self.apply(Action::MoveUp),
            TermKeyCode::Down => self.apply(Action::MoveDown),
            TermKeyCode::Char('u' | 'U') if ctrl && !alt => self.apply(Action::SearchClear),
            TermKeyCode::Char(character) if !ctrl && !alt && !character.is_control() => {
                self.apply(Action::SearchInput(character));
            }
            _ => {}
        }
    }

    async fn handle_palette_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(TermModifiers::CONTROL);
        let alt = key.modifiers.contains(TermModifiers::ALT);
        match key.code {
            TermKeyCode::Esc => self.dispatch_back().await,
            TermKeyCode::Up => self.apply(Action::PaletteUp),
            TermKeyCode::Down => self.apply(Action::PaletteDown),
            TermKeyCode::Backspace => self.apply(Action::PaletteBackspace),
            TermKeyCode::Enter => {
                let commands = filtered_commands(&self.state.palette_filter, &self.translator);
                if commands.is_empty() {
                    self.notify(NotificationKind::Info, "palette.no_matches");
                } else {
                    let index = self.state.palette_selected.min(commands.len() - 1);
                    self.execute_palette_command(commands[index]).await;
                }
            }
            TermKeyCode::Char(character) if !ctrl && !alt && !character.is_control() => {
                self.apply(Action::PaletteInput(character));
            }
            _ => {}
        }
    }

    async fn handle_keymap_key(&mut self, key: KeyEvent) {
        if self.state.delete_confirm {
            match key.code {
                TermKeyCode::Char('y') | TermKeyCode::Char('Y') => {
                    self.dispatch_confirm_delete().await;
                }
                TermKeyCode::Char('n') | TermKeyCode::Char('N') | TermKeyCode::Esc => {
                    self.apply(Action::CancelDelete);
                }
                _ => {}
            }
            return;
        }
        let Some(stroke) = map_key_event(key) else {
            return;
        };
        let mode = keymap_mode(self.state.mode);
        let mut strokes = self.pending.clone();
        strokes.push(stroke);
        let Ok(sequence) = KeySequence::new(strokes.clone()) else {
            self.pending.clear();
            return;
        };
        match self.keymap.resolve(mode, &sequence) {
            Lookup::Exact(action) => {
                self.pending.clear();
                self.handle_key_action(action).await;
            }
            Lookup::Incomplete => {
                self.pending = strokes;
            }
            Lookup::Unknown => {
                self.pending.clear();
                if strokes.len() > 1
                    && let Ok(single) = KeySequence::new(vec![stroke])
                {
                    match self.keymap.resolve(mode, &single) {
                        Lookup::Exact(action) => self.handle_key_action(action).await,
                        Lookup::Incomplete => self.pending.push(stroke),
                        Lookup::Unknown => {}
                    }
                }
            }
        }
    }

    /// Handle one key event. Returns true when the screen should redraw.
    async fn handle_key(&mut self, key: KeyEvent) -> bool {
        if key.kind == KeyEventKind::Release {
            return false;
        }
        let ctrl = key.modifiers.contains(TermModifiers::CONTROL);
        let alt = key.modifiers.contains(TermModifiers::ALT);
        let reserved = (matches!(key.code, TermKeyCode::Char('c' | 'C')) && ctrl)
            || (key.code == TermKeyCode::Esc && ctrl && alt);
        if reserved {
            if self.storage_ready() {
                let _ = self.save_preferences().await;
            }
            self.apply(Action::Quit);
            return true;
        }
        match self.state.mode {
            AppMode::Compose => {
                self.pending.clear();
                self.handle_compose_key(key).await;
            }
            AppMode::Search => {
                self.pending.clear();
                self.handle_search_key(key).await;
            }
            AppMode::Palette => {
                self.pending.clear();
                self.handle_palette_key(key).await;
            }
            AppMode::Inbox | AppMode::Message | AppMode::Help => {
                self.handle_keymap_key(key).await;
            }
        }
        true
    }
}

fn policy_allows_storage(app: &App) -> bool {
    app.mode() == RuntimeMode::Standard
        && app.policy().check(Capability::MailSync) == Decision::Allow
}

fn translator_for(tag: &str) -> Translator {
    Locale::parse(tag)
        .ok()
        .and_then(|locale| Translator::new(locale).ok())
        .unwrap_or_else(|| Translator::new(Locale::english()).expect("English translator"))
}

fn keymap_mode(mode: AppMode) -> Mode {
    match mode {
        AppMode::Inbox => Mode::Inbox,
        AppMode::Message => Mode::Message,
        AppMode::Compose => Mode::Compose,
        AppMode::Search => Mode::Search,
        AppMode::Palette => Mode::Palette,
        AppMode::Help => Mode::Help,
    }
}

fn map_key_event(key: KeyEvent) -> Option<KeyStroke> {
    let ctrl = key.modifiers.contains(TermModifiers::CONTROL);
    let alt = key.modifiers.contains(TermModifiers::ALT);
    let shift = key.modifiers.contains(TermModifiers::SHIFT);
    let modifiers = Modifiers::new(ctrl, alt, shift);
    match key.code {
        TermKeyCode::Char(character) => {
            let normalized = if character.is_alphabetic() {
                character.to_lowercase().next().unwrap_or(character)
            } else {
                character
            };
            let modifiers = if ctrl || alt {
                Modifiers::new(ctrl, alt, false)
            } else {
                Modifiers::default()
            };
            Some(KeyStroke::new(MapKeyCode::Char(normalized), modifiers))
        }
        TermKeyCode::Enter => Some(KeyStroke::new(MapKeyCode::Enter, modifiers)),
        TermKeyCode::Esc => Some(KeyStroke::new(MapKeyCode::Escape, modifiers)),
        TermKeyCode::Tab => Some(KeyStroke::new(MapKeyCode::Tab, modifiers)),
        TermKeyCode::BackTab => Some(KeyStroke::new(
            MapKeyCode::Tab,
            Modifiers::new(false, false, true),
        )),
        TermKeyCode::Backspace => Some(KeyStroke::new(MapKeyCode::Backspace, modifiers)),
        TermKeyCode::Up => Some(KeyStroke::new(MapKeyCode::Up, modifiers)),
        TermKeyCode::Down => Some(KeyStroke::new(MapKeyCode::Down, modifiers)),
        TermKeyCode::Left => Some(KeyStroke::new(MapKeyCode::Left, modifiers)),
        TermKeyCode::Right => Some(KeyStroke::new(MapKeyCode::Right, modifiers)),
        _ => None,
    }
}

fn app_error_key(error: &AppError) -> &'static str {
    match error {
        AppError::PermissionDenied(_) => "error.permission_denied",
        AppError::InvalidMode { .. } | AppError::InvalidInput(_) => "error.invalid_action",
        AppError::NoMessageSelected | AppError::MessageNotFound(_) => "error.selection_required",
    }
}

fn storage_error_key(error: &StorageAccessError, fallback: &'static str) -> &'static str {
    match error {
        StorageAccessError::Denied { .. } => "error.permission_denied",
        StorageAccessError::Audit(_) => "error.storage_unavailable",
        StorageAccessError::Unavailable => "error.storage_unavailable",
        StorageAccessError::Storage(_) => fallback,
    }
}

fn generate_draft_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    format!("draft-local-{}-{nanos}", std::process::id())
}

fn safe_address(value: &str) -> EmailAddress {
    EmailAddress::new(value.trim()).unwrap_or_else(|_| {
        EmailAddress::new("unknown@aethermail.invalid").expect("fallback address is valid")
    })
}

fn first_recipient(value: &str) -> EmailAddress {
    value
        .split(',')
        .next()
        .map(safe_address)
        .unwrap_or_else(|| safe_address(""))
}

fn message_from_summary(
    summary: &MessageSummary,
    account_id: &str,
    folder: &str,
) -> Option<Message> {
    let id = MessageId::new(summary.id.clone()).ok()?;
    let thread = ThreadId::new(format!("thread-{}", summary.id)).ok()?;
    let account = AccountId::new(account_id).ok()?;
    let folder_id = FolderId::new(folder).ok()?;
    let mut message = Message::new(
        id,
        thread,
        account,
        folder_id,
        safe_address(&summary.sender),
        vec![first_recipient(&summary.recipients)],
        summary.subject.clone(),
        String::new(),
        summary.received_at.clone(),
        summary.is_read,
        Vec::new(),
    )
    .ok()?;
    message.is_starred = summary.is_starred;
    Some(message)
}

fn message_from_detail(detail: &MessageDetail) -> Option<Message> {
    let stored = &detail.message;
    let id = MessageId::new(stored.id.clone()).ok()?;
    let thread = ThreadId::new(format!("thread-{}", stored.id)).ok()?;
    let account = AccountId::new(stored.account_id.clone()).ok()?;
    let folder = FolderId::new(stored.folder.clone()).ok()?;
    let attachments: Vec<AttachmentMetadata> = detail
        .attachments
        .iter()
        .filter_map(|attachment| {
            AttachmentMetadata::new(
                attachment.filename.clone(),
                attachment.media_type.clone(),
                attachment.size_bytes,
            )
            .ok()
        })
        .collect();
    let mut message = Message::new(
        id,
        thread,
        account,
        folder,
        safe_address(&stored.sender),
        vec![first_recipient(&stored.recipients)],
        stored.subject.clone(),
        stored.body.clone(),
        stored.received_at.clone(),
        stored.is_read,
        attachments,
    )
    .ok()?;
    message.is_starred = stored.is_starred;
    Some(message)
}

#[cfg(test)]
mod tests {
    use super::{Session, map_key_event};
    use crate::bootstrap::Started;
    use aethermail_core::{
        App, AppConfig, AppMode, AppState, ApplicationConfig, FocusedPane, NotificationKind,
    };
    use aethermail_keymap::{KeyCode, KeyStroke, Modifiers};
    use aethermail_security::MemorySecretStore;
    use crossterm::event::{KeyCode as TermKeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(label: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "aethermail-tui-{label}-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("temp dir");
        path
    }

    fn test_store() -> &'static MemorySecretStore {
        static STORE: OnceLock<MemorySecretStore> = OnceLock::new();
        STORE.get_or_init(MemorySecretStore::new)
    }

    async fn new_session(dir: &Path, safe_mode: bool, demo: bool) -> Session {
        let app = App::start_with_secret_store(
            AppConfig {
                safe_mode,
                data_dir: Some(dir.to_path_buf()),
            },
            test_store(),
        )
        .expect("start app");
        let keymap = crate::keymap_config::load_keymap(false, None).expect("keymap");
        let started = Started {
            app,
            state: AppState::new(Vec::new()),
            keymap,
            config: ApplicationConfig::factory(),
        };
        Session::new(started, demo).await
    }

    #[tokio::test]
    async fn backup_status_persists_and_survives_preference_saves() {
        let dir = temp_dir("backup-status");
        let session = new_session(&dir, false, false).await;
        assert_eq!(session.state.last_key_backup_at, None);
        session
            .app
            .set_key_backup_time_async(Some(1_700_000_000))
            .await
            .expect("record backup time");
        session.app.close_async().await;
        drop(session);

        let mut reopened = new_session(&dir, false, false).await;
        assert_eq!(reopened.state.last_key_backup_at, Some(1_700_000_000));
        press(&mut reopened, TermKeyCode::Char('g'), KeyModifiers::NONE).await;
        press(&mut reopened, TermKeyCode::Char('s'), KeyModifiers::NONE).await;
        reopened.app.close_async().await;
        drop(reopened);

        let cleared = new_session(&dir, false, false).await;
        assert_eq!(cleared.state.last_key_backup_at, Some(1_700_000_000));
        cleared
            .app
            .set_key_backup_time_async(None)
            .await
            .expect("clear backup time");
        cleared.app.close_async().await;
        drop(cleared);

        let closed = new_session(&dir, false, false).await;
        assert_eq!(closed.state.last_key_backup_at, None);
        closed.app.close_async().await;
        let _ = fs::remove_dir_all(&dir);
    }

    async fn press(session: &mut Session, code: TermKeyCode, modifiers: KeyModifiers) {
        let _ = session.handle_key(KeyEvent::new(code, modifiers)).await;
    }

    async fn type_text(session: &mut Session, text: &str) {
        for character in text.chars() {
            press(session, TermKeyCode::Char(character), KeyModifiers::NONE).await;
        }
    }

    #[tokio::test]
    async fn demo_session_navigates_searches_composes_and_persists() {
        let dir = temp_dir("flow");
        let mut session = new_session(&dir, false, true).await;
        assert_eq!(session.state.current_folder, "INBOX");
        assert_eq!(session.state.messages.len(), 5);
        assert_eq!(session.state.folders.len(), 4);
        assert_eq!(
            session.state.storage_status,
            super::StorageStatus::Available
        );

        // A key release for Ctrl+C must not quit.
        let release = KeyEvent::new_with_kind(
            TermKeyCode::Char('c'),
            KeyModifiers::CONTROL,
            KeyEventKind::Release,
        );
        assert!(!session.handle_key(release).await);
        assert!(!session.state.quit_requested);

        // Shift+Tab arrives as Tab+SHIFT on some terminals and BackTab on others.
        assert_eq!(session.state.focused_pane, FocusedPane::Messages);
        press(&mut session, TermKeyCode::BackTab, KeyModifiers::SHIFT).await;
        assert_eq!(session.state.focused_pane, FocusedPane::Folders);
        press(&mut session, TermKeyCode::BackTab, KeyModifiers::NONE).await;
        assert_eq!(session.state.focused_pane, FocusedPane::Viewer);
        press(&mut session, TermKeyCode::Tab, KeyModifiers::NONE).await;
        assert_eq!(session.state.focused_pane, FocusedPane::Folders);
        press(&mut session, TermKeyCode::Tab, KeyModifiers::NONE).await;
        assert_eq!(session.state.focused_pane, FocusedPane::Messages);

        // Navigate to the second message and open it.
        press(&mut session, TermKeyCode::Char('j'), KeyModifiers::NONE).await;
        assert_eq!(session.state.selected_index, Some(1));
        press(&mut session, TermKeyCode::Enter, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Message);
        assert!(session.state.viewer_message.is_some());
        assert_eq!(
            session
                .state
                .viewer_message
                .as_ref()
                .expect("viewer")
                .subject,
            "Security Alert"
        );
        press(&mut session, TermKeyCode::Char('h'), KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Inbox);

        // Folder switching with multi-key bindings.
        press(&mut session, TermKeyCode::Char('g'), KeyModifiers::NONE).await;
        press(&mut session, TermKeyCode::Char('s'), KeyModifiers::NONE).await;
        assert_eq!(session.state.current_folder, "Sent");
        assert!(session.state.messages.is_empty());

        // Search and open a result.
        press(&mut session, TermKeyCode::Char('/'), KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Search);
        type_text(&mut session, "invoice").await;
        press(&mut session, TermKeyCode::Enter, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Search);
        assert_eq!(session.state.search_results.len(), 1);
        assert_eq!(session.state.search_results[0].id, "demo-msg-004");
        press(&mut session, TermKeyCode::Enter, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Message);
        assert_eq!(
            session
                .state
                .viewer_message
                .as_ref()
                .expect("viewer")
                .subject,
            "Invoice Reminder"
        );
        press(&mut session, TermKeyCode::Char('h'), KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Inbox);

        // Compose and save a local draft.
        press(&mut session, TermKeyCode::Char('g'), KeyModifiers::NONE).await;
        press(&mut session, TermKeyCode::Char('i'), KeyModifiers::NONE).await;
        press(&mut session, TermKeyCode::Char('c'), KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Compose);
        type_text(&mut session, "friend@aethermail.invalid").await;
        press(&mut session, TermKeyCode::Tab, KeyModifiers::NONE).await;
        type_text(&mut session, "Saved locally").await;
        press(&mut session, TermKeyCode::Tab, KeyModifiers::NONE).await;
        type_text(&mut session, "Draft body stays local.").await;
        press(&mut session, TermKeyCode::Char('s'), KeyModifiers::CONTROL).await;
        assert_eq!(session.state.mode, AppMode::Compose);
        assert_eq!(session.state.compose_subject, "Saved locally");
        assert!(!session.state.compose_dirty);
        let notification = session.state.notification.as_ref().expect("notification");
        assert_eq!(notification.kind, NotificationKind::Success);
        assert_eq!(notification.key, "status.draft_saved");

        press(&mut session, TermKeyCode::Esc, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Inbox);
        press(&mut session, TermKeyCode::Char('g'), KeyModifiers::NONE).await;
        press(&mut session, TermKeyCode::Char('d'), KeyModifiers::NONE).await;
        assert_eq!(session.state.current_folder, "Drafts");
        assert_eq!(session.state.drafts.len(), 1);
        assert_eq!(session.state.drafts[0].subject, "Saved locally");
        press(&mut session, TermKeyCode::Enter, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Compose);
        assert_eq!(session.state.compose_body, "Draft body stays local.");

        // Edit and discard with confirmation.
        type_text(&mut session, "x").await;
        assert!(session.state.compose_dirty);
        press(&mut session, TermKeyCode::Esc, KeyModifiers::NONE).await;
        assert!(session.state.discard_confirm);
        press(&mut session, TermKeyCode::Char('y'), KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Inbox);
        assert!(session.state.drafts.is_empty());
        assert!(session.state.notification.is_some());

        // Quit saves preferences. Reopen and confirm restore.
        press(&mut session, TermKeyCode::Char('q'), KeyModifiers::NONE).await;
        assert!(session.state.quit_requested);
        session.app.close_async().await;
        drop(session);

        let mut reopened = new_session(&dir, false, false).await;
        assert_eq!(reopened.state.current_folder, "Drafts");
        assert_eq!(reopened.state.account_id, "demo-account");
        assert!(reopened.state.drafts.is_empty());
        press(&mut reopened, TermKeyCode::Char('g'), KeyModifiers::NONE).await;
        press(&mut reopened, TermKeyCode::Char('i'), KeyModifiers::NONE).await;
        assert_eq!(reopened.state.current_folder, "INBOX");
        assert_eq!(reopened.state.messages.len(), 5);
        reopened.app.close_async().await;
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn safe_mode_session_shows_empty_state_and_denies_storage() {
        let dir = temp_dir("safe");
        let mut session = new_session(&dir, true, true).await;
        assert!(session.state.safe_mode);
        assert!(session.state.messages.is_empty());
        assert_eq!(session.state.storage_status, super::StorageStatus::Disabled);
        assert!(!dir.join("aethermail.sqlite").exists());

        press(&mut session, TermKeyCode::Char('c'), KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Inbox);
        assert_eq!(
            session
                .state
                .notification
                .as_ref()
                .expect("notification")
                .key,
            "error.safe_mode_readonly"
        );

        press(&mut session, TermKeyCode::Char('/'), KeyModifiers::NONE).await;
        type_text(&mut session, "invoice").await;
        press(&mut session, TermKeyCode::Enter, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Search);
        assert!(session.state.search_results.is_empty());
        assert_eq!(session.state.search_error, Some("error.safe_mode_readonly"));

        press(&mut session, TermKeyCode::Esc, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Inbox);
        press(&mut session, TermKeyCode::Char('g'), KeyModifiers::NONE).await;
        press(&mut session, TermKeyCode::Char('s'), KeyModifiers::NONE).await;
        assert_eq!(session.state.current_folder, "INBOX");
        press(&mut session, TermKeyCode::Char('p'), KeyModifiers::CONTROL).await;
        assert_eq!(session.state.mode, AppMode::Palette);
        type_text(&mut session, "search").await;
        press(&mut session, TermKeyCode::Enter, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Palette);
        assert_eq!(
            session
                .state
                .notification
                .as_ref()
                .expect("notification")
                .key,
            "palette.disabled.safe_mode"
        );
        press(&mut session, TermKeyCode::Esc, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Inbox);
        press(&mut session, TermKeyCode::Char('?'), KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Help);
        press(&mut session, TermKeyCode::Esc, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Inbox);
        press(&mut session, TermKeyCode::Char('q'), KeyModifiers::NONE).await;
        assert!(session.state.quit_requested);
        assert!(!dir.join("aethermail.sqlite").exists());
        session.app.close_async().await;
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn keyboard_only_folder_navigation_uses_enter() {
        let dir = temp_dir("keyboard-folders");
        let mut session = new_session(&dir, false, true).await;

        press(&mut session, TermKeyCode::BackTab, KeyModifiers::SHIFT).await;
        assert_eq!(session.state.focused_pane, FocusedPane::Folders);
        press(&mut session, TermKeyCode::Char('j'), KeyModifiers::NONE).await;
        assert_eq!(session.state.selected_folder_index, Some(1));
        press(&mut session, TermKeyCode::Enter, KeyModifiers::NONE).await;
        assert_eq!(session.state.current_folder, "Sent");
        assert!(session.state.messages.is_empty());
        assert_eq!(session.state.focused_pane, FocusedPane::Messages);

        press(&mut session, TermKeyCode::BackTab, KeyModifiers::SHIFT).await;
        press(&mut session, TermKeyCode::Char('j'), KeyModifiers::NONE).await;
        assert_eq!(session.state.selected_folder_index, Some(2));
        press(&mut session, TermKeyCode::Enter, KeyModifiers::NONE).await;
        assert_eq!(session.state.current_folder, "Drafts");

        press(&mut session, TermKeyCode::Char('g'), KeyModifiers::NONE).await;
        press(&mut session, TermKeyCode::Char('a'), KeyModifiers::NONE).await;
        assert_eq!(session.state.current_folder, "Archive");

        session.app.close_async().await;
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn keyboard_only_message_viewer_actions() {
        let dir = temp_dir("keyboard-viewer");
        let mut session = new_session(&dir, false, true).await;

        press(&mut session, TermKeyCode::Char('j'), KeyModifiers::NONE).await;
        press(&mut session, TermKeyCode::Enter, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Message);
        assert_eq!(
            session
                .state
                .viewer_message
                .as_ref()
                .expect("viewer")
                .subject,
            "Security Alert"
        );

        press(&mut session, TermKeyCode::Char('u'), KeyModifiers::NONE).await;
        let viewer = session.state.viewer_message.as_ref().expect("viewer");
        assert!(viewer.is_read);
        assert_eq!(
            session
                .state
                .notification
                .as_ref()
                .expect("notification")
                .key,
            "status.message_read"
        );
        press(&mut session, TermKeyCode::Char('u'), KeyModifiers::NONE).await;
        let viewer = session.state.viewer_message.as_ref().expect("viewer");
        assert!(!viewer.is_read);
        assert_eq!(
            session
                .state
                .notification
                .as_ref()
                .expect("notification")
                .key,
            "status.message_unread"
        );

        press(&mut session, TermKeyCode::Char('*'), KeyModifiers::NONE).await;
        assert!(
            session
                .state
                .viewer_message
                .as_ref()
                .expect("viewer")
                .is_starred
        );
        assert_eq!(
            session
                .state
                .notification
                .as_ref()
                .expect("notification")
                .key,
            "status.message_starred"
        );

        press(&mut session, TermKeyCode::Char('r'), KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Compose);
        assert_eq!(session.state.compose_to, "security@aethermail.invalid");
        assert_eq!(session.state.compose_subject, "Re: Security Alert");
        assert!(!session.state.compose_dirty);
        press(&mut session, TermKeyCode::Esc, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Message);

        press(&mut session, TermKeyCode::Char('d'), KeyModifiers::NONE).await;
        assert!(session.state.delete_confirm);
        assert!(session.state.confirm_delete_id.is_some());
        press(&mut session, TermKeyCode::Char('n'), KeyModifiers::NONE).await;
        assert!(!session.state.delete_confirm);
        assert_eq!(session.state.mode, AppMode::Message);

        press(&mut session, TermKeyCode::Char('d'), KeyModifiers::NONE).await;
        press(&mut session, TermKeyCode::Char('y'), KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Inbox);
        assert_eq!(session.state.messages.len(), 4);
        assert_eq!(
            session
                .state
                .notification
                .as_ref()
                .expect("notification")
                .key,
            "status.message_deleted"
        );

        session.app.close_async().await;
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn keyboard_only_archive_returns_to_inbox() {
        let dir = temp_dir("keyboard-archive");
        let mut session = new_session(&dir, false, true).await;

        press(&mut session, TermKeyCode::Enter, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Message);
        press(&mut session, TermKeyCode::Char('a'), KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Inbox);
        assert_eq!(session.state.messages.len(), 4);
        assert_eq!(
            session
                .state
                .notification
                .as_ref()
                .expect("notification")
                .key,
            "status.message_archived"
        );

        session.app.close_async().await;
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn keyboard_only_palette_and_help_flows() {
        let dir = temp_dir("keyboard-palette-help");
        let mut session = new_session(&dir, false, true).await;

        press(&mut session, TermKeyCode::Char('p'), KeyModifiers::CONTROL).await;
        assert_eq!(session.state.mode, AppMode::Palette);
        type_text(&mut session, "ai").await;
        press(&mut session, TermKeyCode::Enter, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Palette);
        let notification = session.state.notification.as_ref().expect("notification");
        assert_eq!(notification.kind, NotificationKind::Info);
        assert_eq!(notification.key, "palette.disabled.ai");
        press(&mut session, TermKeyCode::Esc, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Inbox);

        press(&mut session, TermKeyCode::Char('p'), KeyModifiers::CONTROL).await;
        type_text(&mut session, "zzzz").await;
        press(&mut session, TermKeyCode::Enter, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Palette);
        assert_eq!(
            session
                .state
                .notification
                .as_ref()
                .expect("notification")
                .key,
            "palette.no_matches"
        );
        press(&mut session, TermKeyCode::Esc, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Inbox);

        press(&mut session, TermKeyCode::Char('p'), KeyModifiers::CONTROL).await;
        type_text(&mut session, "search").await;
        press(&mut session, TermKeyCode::Enter, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Search);
        press(&mut session, TermKeyCode::Esc, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Inbox);

        press(&mut session, TermKeyCode::Char('p'), KeyModifiers::CONTROL).await;
        type_text(&mut session, "help").await;
        press(&mut session, TermKeyCode::Enter, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Help);
        press(&mut session, TermKeyCode::Char('h'), KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Inbox);

        press(&mut session, TermKeyCode::Char('?'), KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Help);
        press(&mut session, TermKeyCode::Esc, KeyModifiers::NONE).await;
        assert_eq!(session.state.mode, AppMode::Inbox);

        session.app.close_async().await;
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn key_event_mapping_normalizes_shifted_symbols_and_tab() {
        let question = KeyEvent::new(TermKeyCode::Char('?'), KeyModifiers::SHIFT);
        assert_eq!(
            map_key_event(question),
            Some(KeyStroke::new(KeyCode::Char('?'), Modifiers::default()))
        );
        let previous = KeyEvent::new(TermKeyCode::Tab, KeyModifiers::SHIFT);
        assert_eq!(
            map_key_event(previous),
            Some(KeyStroke::new(
                KeyCode::Tab,
                Modifiers::new(false, false, true)
            ))
        );
        let back_tab = map_key_event(KeyEvent::new(TermKeyCode::BackTab, KeyModifiers::SHIFT));
        assert_eq!(
            back_tab,
            Some(KeyStroke::new(
                KeyCode::Tab,
                Modifiers::new(false, false, true)
            ))
        );
        let ctrl_p = KeyEvent::new(TermKeyCode::Char('P'), KeyModifiers::CONTROL);
        assert_eq!(
            map_key_event(ctrl_p),
            Some(KeyStroke::new(
                KeyCode::Char('p'),
                Modifiers::new(true, false, false)
            ))
        );
    }
}
