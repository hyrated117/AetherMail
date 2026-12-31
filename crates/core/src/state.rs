// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Application state, modes, actions and the pure reducer.

use std::fmt;

use crate::domain::{Draft, DraftId, EmailAddress, Message, MessageId};
use crate::{DraftRecord, FolderSummary};

/// Folder names used by the local mailbox.
pub const FOLDERS: [&str; 4] = ["INBOX", "Sent", "Drafts", "Archive"];

/// Count of command palette entries. Kept here so selection stays bounded.
pub const PALETTE_COMMAND_COUNT: usize = crate::palette::PaletteCommand::ALL.len();

/// Maximum UTF-8 bytes kept in the search query input buffer.
pub const MAX_SEARCH_QUERY_BYTES: usize = 512;
/// Maximum UTF-8 bytes kept in the compose recipient buffer.
pub const MAX_COMPOSE_TO_BYTES: usize = 1024;
/// Maximum UTF-8 bytes kept in the compose subject buffer.
pub const MAX_COMPOSE_SUBJECT_BYTES: usize = 2048;
/// Maximum UTF-8 bytes kept in the compose body buffer.
pub const MAX_COMPOSE_BODY_BYTES: usize = 1024 * 1024;
/// Maximum UTF-8 bytes kept in the command palette filter.
pub const MAX_PALETTE_FILTER_BYTES: usize = 128;
/// Maximum search result rows kept in memory by the TUI.
pub const MAX_SEARCH_RESULTS: usize = 500;

/// Initial application modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppMode {
    /// Inbox list.
    Inbox,
    /// Read one message.
    Message,
    /// Compose a draft.
    Compose,
    /// Search view.
    Search,
    /// Command palette.
    Palette,
    /// Help view.
    Help,
}

impl AppMode {
    /// Stable identifier for output and localization keys.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Inbox => "inbox",
            Self::Message => "message",
            Self::Compose => "compose",
            Self::Search => "search",
            Self::Palette => "palette",
            Self::Help => "help",
        }
    }
}

/// Keyboard focus among the three main panes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FocusedPane {
    /// Folder navigation pane.
    Folders,
    /// Message list pane.
    Messages,
    /// Message viewer pane.
    Viewer,
}

impl FocusedPane {
    /// Next pane in tab order.
    pub const fn next(self) -> Self {
        match self {
            Self::Folders => Self::Messages,
            Self::Messages => Self::Viewer,
            Self::Viewer => Self::Folders,
        }
    }

    /// Previous pane in tab order.
    pub const fn previous(self) -> Self {
        match self {
            Self::Folders => Self::Viewer,
            Self::Messages => Self::Folders,
            Self::Viewer => Self::Messages,
        }
    }

    /// Stable label for output and rendering.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Folders => "folders",
            Self::Messages => "messages",
            Self::Viewer => "viewer",
        }
    }
}

/// Active field in compose view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ComposeField {
    /// Recipient field.
    To,
    /// Subject field.
    Subject,
    /// Plain-text body.
    Body,
}

impl ComposeField {
    /// Next field in tab order.
    pub const fn next(self) -> Self {
        match self {
            Self::To => Self::Subject,
            Self::Subject => Self::Body,
            Self::Body => Self::To,
        }
    }

    /// Previous field in tab order.
    pub const fn previous(self) -> Self {
        match self {
            Self::To => Self::Body,
            Self::Subject => Self::To,
            Self::Body => Self::Subject,
        }
    }
}

/// Notification severity. Colour is never the only indicator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotificationKind {
    /// Neutral information.
    Info,
    /// Successful local action.
    Success,
    /// Recoverable error.
    Error,
}

/// Non-sensitive notification referencing a localization key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Notification {
    /// Severity.
    pub kind: NotificationKind,
    /// Localization key.
    pub key: &'static str,
}

/// Scroll positions for independent content regions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ScrollPositions {
    /// Folder pane offset.
    pub folders: usize,
    /// Message list offset.
    pub messages: usize,
    /// Message viewer offset.
    pub viewer: u16,
    /// Search result offset.
    pub search: usize,
    /// Command palette offset.
    pub palette: usize,
}

/// Persistence status shown in the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StorageStatus {
    /// Local storage is available.
    Available,
    /// Safe mode disabled local storage.
    Disabled,
    /// Storage failed and needs attention.
    Unavailable,
}

/// One bounded search result row shown by the terminal UI.
#[derive(Clone, PartialEq, Eq)]
pub struct SearchResultItem {
    /// Local message identifier.
    pub id: String,
    /// Folder name.
    pub folder: String,
    /// Subject text.
    pub subject: String,
    /// Sender address.
    pub sender: String,
    /// Receive time.
    pub received_at: String,
    /// Safe-to-render snippet, sanitized again by the UI.
    pub snippet: String,
}

impl fmt::Debug for SearchResultItem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SearchResultItem")
            .field("id", &self.id)
            .field("folder", &self.folder)
            .field("subject", &"[redacted]")
            .field("sender", &"[redacted]")
            .field("received_at", &self.received_at)
            .field("snippet", &"[redacted]")
            .finish()
    }
}

/// Application actions handled by the pure reducer or side-effect dispatcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Move selection up.
    MoveUp,
    /// Move selection down.
    MoveDown,
    /// Open the selected message or search result.
    OpenMessage,
    /// Reply to the open message.
    Reply,
    /// Archive the selected or open message.
    Archive,
    /// Delete the selected or open message directly.
    Delete,
    /// Open the command palette.
    OpenPalette,
    /// Open help.
    OpenHelp,
    /// Request application quit.
    Quit,
    /// Move focus to the next pane.
    FocusNextPane,
    /// Move focus to the previous pane.
    FocusPreviousPane,
    /// Return from the current mode or cancel a prompt.
    Back,
    /// Switch the selected folder.
    SwitchFolder(String),
    /// Open search mode.
    OpenSearch,
    /// Append one character to the search query.
    SearchInput(char),
    /// Remove one character from the search query.
    SearchBackspace,
    /// Clear the search query and results.
    SearchClear,
    /// Submit the current search query for a side effect.
    SearchSubmit,
    /// Store the first page of search results and the next offset.
    SearchCompleted {
        /// Result rows for the first page.
        results: Vec<SearchResultItem>,
        /// Offset for the next page, when one exists.
        next_offset: Option<usize>,
    },
    /// Append one search result page.
    SearchPageAppended {
        /// Result rows for this page.
        results: Vec<SearchResultItem>,
        /// Offset for the next page, when one exists.
        next_offset: Option<usize>,
    },
    /// Store a localized search error key.
    SearchFailed(&'static str),
    /// Replace the folder list.
    FoldersLoaded(Vec<FolderSummary>),
    /// Replace the message list for the current folder.
    MessagesLoaded(Vec<Message>),
    /// Replace the saved draft list.
    DraftsLoaded(Vec<DraftRecord>),
    /// Store full text and attachment metadata for the open message.
    MessageLoaded(Message),
    /// Apply startup session data.
    SessionLoaded {
        /// Active account identifier.
        account_id: String,
        /// Selected folder name.
        folder: String,
        /// Locale tag.
        locale: String,
        /// Theme name.
        theme: String,
        /// Whether safe mode is active.
        safe_mode: bool,
        /// Whether local storage is available.
        storage_available: bool,
    },
    /// Store a non-sensitive notification.
    Notify(Notification),
    /// Update the local storage status indicator.
    SetStorageStatus(StorageStatus),
    /// Toggle the read flag on the selected or open message.
    ToggleUnread,
    /// Toggle the star flag on the selected or open message.
    ToggleStar,
    /// Ask for delete confirmation.
    RequestDelete,
    /// Confirm local delete.
    ConfirmDelete,
    /// Cancel local delete.
    CancelDelete,
    /// Start a new local draft.
    ComposeNew,
    /// Open one saved draft in compose mode.
    LoadDraft(DraftRecord),
    /// Append text to the active compose field.
    ComposeInput(char),
    /// Remove one character from the active compose field.
    ComposeBackspace,
    /// Insert a newline in the body or move to the next field.
    ComposeNewline,
    /// Move to the next compose field.
    ComposeNextField,
    /// Move to the previous compose field.
    ComposePreviousField,
    /// Store the saved draft identifier.
    DraftSaved {
        /// Saved draft identifier.
        id: String,
    },
    /// Ask for discard confirmation.
    RequestDiscard,
    /// Cancel discard.
    CancelDiscard,
    /// Confirm discard of the local draft.
    ConfirmDiscard,
    /// Move palette selection up.
    PaletteUp,
    /// Append a palette filter character.
    PaletteInput(char),
    /// Remove one palette filter character.
    PaletteBackspace,
    /// Move palette selection down.
    PaletteDown,
    /// Scroll the message viewer up.
    ScrollViewerUp,
    /// Scroll the message viewer down.
    ScrollViewerDown,
}

impl fmt::Display for Action {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::MoveUp => "MoveUp",
            Self::MoveDown => "MoveDown",
            Self::OpenMessage => "OpenMessage",
            Self::Reply => "Reply",
            Self::Archive => "Archive",
            Self::Delete => "Delete",
            Self::OpenPalette => "OpenPalette",
            Self::OpenHelp => "OpenHelp",
            Self::Quit => "Quit",
            Self::FocusNextPane => "FocusNextPane",
            Self::FocusPreviousPane => "FocusPreviousPane",
            Self::Back => "Back",
            Self::SwitchFolder(_) => "SwitchFolder",
            Self::OpenSearch => "OpenSearch",
            Self::SearchInput(_) => "SearchInput",
            Self::SearchBackspace => "SearchBackspace",
            Self::SearchClear => "SearchClear",
            Self::SearchSubmit => "SearchSubmit",
            Self::SearchCompleted { .. } => "SearchCompleted",
            Self::SearchPageAppended { .. } => "SearchPageAppended",
            Self::SearchFailed(_) => "SearchFailed",
            Self::FoldersLoaded(_) => "FoldersLoaded",
            Self::MessagesLoaded(_) => "MessagesLoaded",
            Self::DraftsLoaded(_) => "DraftsLoaded",
            Self::MessageLoaded(_) => "MessageLoaded",
            Self::SessionLoaded { .. } => "SessionLoaded",
            Self::Notify(_) => "Notify",
            Self::SetStorageStatus(_) => "SetStorageStatus",
            Self::ToggleUnread => "ToggleUnread",
            Self::ToggleStar => "ToggleStar",
            Self::RequestDelete => "RequestDelete",
            Self::ConfirmDelete => "ConfirmDelete",
            Self::CancelDelete => "CancelDelete",
            Self::ComposeNew => "ComposeNew",
            Self::LoadDraft(_) => "LoadDraft",
            Self::ComposeInput(_) => "ComposeInput",
            Self::ComposeBackspace => "ComposeBackspace",
            Self::ComposeNewline => "ComposeNewline",
            Self::ComposeNextField => "ComposeNextField",
            Self::ComposePreviousField => "ComposePreviousField",
            Self::DraftSaved { .. } => "DraftSaved",
            Self::RequestDiscard => "RequestDiscard",
            Self::CancelDiscard => "CancelDiscard",
            Self::ConfirmDiscard => "ConfirmDiscard",
            Self::PaletteUp => "PaletteUp",
            Self::PaletteInput(_) => "PaletteInput",
            Self::PaletteBackspace => "PaletteBackspace",
            Self::PaletteDown => "PaletteDown",
            Self::ScrollViewerUp => "ScrollViewerUp",
            Self::ScrollViewerDown => "ScrollViewerDown",
        })
    }
}

/// Explicit application errors. Security failures never fall back to permissive
/// behaviour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppError {
    /// A permission was denied.
    PermissionDenied(String),
    /// Input is malformed or invalid.
    InvalidInput(String),
    /// No message is selected for the action.
    NoMessageSelected,
    /// Action is not valid in the current mode.
    InvalidMode { action: Box<Action>, mode: AppMode },
    /// The referenced message is not present.
    MessageNotFound(MessageId),
}

impl fmt::Display for AppError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PermissionDenied(message) => write!(formatter, "permission denied: {message}"),
            Self::InvalidInput(message) => write!(formatter, "invalid input: {message}"),
            Self::NoMessageSelected => formatter.write_str("no message is selected"),
            Self::InvalidMode { action, mode } => {
                write!(
                    formatter,
                    "action {action} is not valid in {} mode",
                    mode.as_str()
                )
            }
            Self::MessageNotFound(id) => write!(formatter, "message {id} was not found"),
        }
    }
}

impl std::error::Error for AppError {}

/// Complete pure state for the terminal application.
#[derive(Clone, PartialEq, Eq)]
pub struct AppState {
    /// Current mode.
    pub mode: AppMode,
    /// Messages loaded into the mailbox view.
    pub messages: Vec<Message>,
    /// Saved local drafts shown in the Drafts folder.
    pub drafts: Vec<DraftRecord>,
    /// Folder list with unread counts.
    pub folders: Vec<FolderSummary>,
    /// Current folder name.
    pub current_folder: String,
    /// Selected index in `messages` or `drafts`.
    pub selected_index: Option<usize>,
    /// Selected folder index in `folders`.
    pub selected_folder_index: Option<usize>,
    /// Open message identifier in Message mode, if any.
    pub open_message: Option<MessageId>,
    /// Full message loaded for the open identifier.
    pub viewer_message: Option<Message>,
    /// Current draft in Compose mode, if any.
    pub draft: Option<Draft>,
    /// Persisted draft identifier, when the compose view has one.
    pub compose_draft_id: Option<String>,
    /// Raw recipient field buffer.
    pub compose_to: String,
    /// Subject field buffer.
    pub compose_subject: String,
    /// Plain-text body buffer.
    pub compose_body: String,
    /// Active compose field.
    pub compose_field: ComposeField,
    /// Whether compose has unsaved changes.
    pub compose_dirty: bool,
    /// Whether discard confirmation is visible.
    pub discard_confirm: bool,
    /// Whether delete confirmation is visible.
    pub delete_confirm: bool,
    /// Message id waiting for delete confirmation.
    pub confirm_delete_id: Option<MessageId>,
    /// Search query buffer.
    pub search_query: String,
    /// Bounded search results.
    pub search_results: Vec<SearchResultItem>,
    /// Selected search result index.
    pub selected_search_index: Option<usize>,
    /// Offset for the next search result page, when more rows exist.
    pub search_next_offset: Option<usize>,
    /// Localized search error key.
    pub search_error: Option<&'static str>,
    /// Focused main pane.
    pub focused_pane: FocusedPane,
    /// Independent scroll positions.
    pub scroll: ScrollPositions,
    /// Selected command palette index.
    pub palette_selected: usize,
    /// Command palette filter text.
    pub palette_filter: String,
    /// Latest localized notification.
    pub notification: Option<Notification>,
    /// Mode to return to after overlays or compose.
    pub return_mode: AppMode,
    /// Whether quit was requested.
    pub quit_requested: bool,
    /// Short non-sensitive status text kept for Phase 1 compatibility.
    pub status: Option<&'static str>,
    /// Local storage status.
    pub storage_status: StorageStatus,
    /// Whether safe mode is active.
    pub safe_mode: bool,
    /// Offline/local-only indicator.
    pub offline: bool,
    /// Active local account identifier.
    pub account_id: String,
    /// Active locale tag.
    pub locale: String,
    /// Active theme label.
    pub theme: String,
}

impl fmt::Debug for AppState {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AppState")
            .field("mode", &self.mode)
            .field("current_folder", &self.current_folder)
            .field("message_count", &self.messages.len())
            .field("draft_count", &self.drafts.len())
            .field("folder_count", &self.folders.len())
            .field("selected_index", &self.selected_index)
            .field("open_message", &self.open_message)
            .field("compose_field", &self.compose_field)
            .field("compose_dirty", &self.compose_dirty)
            .field("search_query_len", &self.search_query.len())
            .field("search_result_count", &self.search_results.len())
            .field("search_next_offset", &self.search_next_offset)
            .field("selected_search_index", &self.selected_search_index)
            .field("focused_pane", &self.focused_pane)
            .field("palette_selected", &self.palette_selected)
            .field("locale", &self.locale)
            .field("theme", &self.theme)
            .field("safe_mode", &self.safe_mode)
            .field("offline", &self.offline)
            .field("storage_status", &self.storage_status)
            .finish_non_exhaustive()
    }
}

impl AppState {
    /// Create inbox state from messages. Selects the first message when present.
    pub fn new(messages: Vec<Message>) -> Self {
        let selected_index = if messages.is_empty() { None } else { Some(0) };
        Self {
            mode: AppMode::Inbox,
            messages,
            drafts: Vec::new(),
            folders: default_folders(),
            current_folder: "INBOX".to_owned(),
            selected_index,
            selected_folder_index: Some(0),
            open_message: None,
            viewer_message: None,
            draft: None,
            compose_draft_id: None,
            compose_to: String::new(),
            compose_subject: String::new(),
            compose_body: String::new(),
            compose_field: ComposeField::To,
            compose_dirty: false,
            discard_confirm: false,
            delete_confirm: false,
            confirm_delete_id: None,
            search_query: String::new(),
            search_results: Vec::new(),
            selected_search_index: None,
            search_next_offset: None,
            search_error: None,
            focused_pane: FocusedPane::Messages,
            scroll: ScrollPositions::default(),
            palette_selected: 0,
            palette_filter: String::new(),
            notification: None,
            return_mode: AppMode::Inbox,
            quit_requested: false,
            status: None,
            storage_status: StorageStatus::Available,
            safe_mode: false,
            offline: true,
            account_id: "local".to_owned(),
            locale: "en".to_owned(),
            theme: "default".to_owned(),
        }
    }

    /// Return the selected message, if any.
    pub fn selected_message(&self) -> Option<&Message> {
        if self.current_folder == "Drafts" {
            return None;
        }
        self.selected_index
            .and_then(|index| self.messages.get(index))
    }

    /// Return the selected saved draft, if any.
    pub fn selected_draft(&self) -> Option<&DraftRecord> {
        if self.current_folder != "Drafts" {
            return None;
        }
        self.selected_index.and_then(|index| self.drafts.get(index))
    }

    /// Return the open message, if any.
    pub fn opened_message(&self) -> Option<&Message> {
        let id = self.open_message.as_ref()?;
        self.viewer_message
            .as_ref()
            .filter(|message| &message.id == id)
            .or_else(|| self.messages.iter().find(|message| &message.id == id))
    }

    /// Return the selected search result, if any.
    pub fn selected_result(&self) -> Option<&SearchResultItem> {
        self.selected_search_index
            .and_then(|index| self.search_results.get(index))
    }

    /// Identifier targeted by message actions.
    pub fn target_message_id(&self) -> Option<MessageId> {
        match self.mode {
            AppMode::Inbox => self.selected_message().map(|message| message.id.clone()),
            AppMode::Message => self.open_message.clone(),
            _ => None,
        }
    }

    /// Message targeted by flag actions.
    pub fn target_message(&self) -> Option<&Message> {
        match self.mode {
            AppMode::Inbox => self.selected_message(),
            AppMode::Message => self.opened_message(),
            _ => None,
        }
    }

    /// Current list length for selection bounds.
    pub fn current_list_len(&self) -> usize {
        if self.current_folder == "Drafts" {
            self.drafts.len()
        } else {
            self.messages.len()
        }
    }

    fn clamp_selection(&mut self) {
        let len = self.current_list_len();
        if len == 0 {
            self.selected_index = None;
            return;
        }
        let index = self.selected_index.unwrap_or(0);
        self.selected_index = Some(index.min(len - 1));
    }

    fn move_folder_selection(&mut self, delta: isize) {
        if self.folders.is_empty() {
            self.selected_folder_index = None;
            return;
        }
        let current = self.selected_folder_index.unwrap_or(0);
        let next = if delta < 0 {
            current.saturating_sub(delta.unsigned_abs())
        } else {
            (current + delta.unsigned_abs()).min(self.folders.len() - 1)
        };
        self.selected_folder_index = Some(next);
        self.scroll.folders = next;
    }
}

fn default_folders() -> Vec<FolderSummary> {
    FOLDERS
        .iter()
        .map(|name| FolderSummary {
            name: (*name).to_owned(),
            unread_count: 0,
        })
        .collect()
}

/// Pure reducer. It is deterministic, performs no network or database access
/// and returns explicit errors for invalid transitions.
pub fn reduce(state: &AppState, action: Action) -> Result<AppState, AppError> {
    let snapshot = action.clone();
    let mut next = state.clone();
    match action {
        Action::MoveDown => match next.mode {
            AppMode::Inbox => {
                if next.focused_pane == FocusedPane::Folders {
                    next.move_folder_selection(1);
                } else {
                    let len = next.current_list_len();
                    if let Some(index) = next.selected_index {
                        next.selected_index = Some((index + 1).min(len.saturating_sub(1)));
                    } else if len > 0 {
                        next.selected_index = Some(0);
                    }
                    next.scroll.messages = next.selected_index.unwrap_or(0);
                }
                next.status = None;
            }
            AppMode::Message => move_open_message(&mut next, 1),
            AppMode::Search => {
                if let Some(index) = next.selected_search_index {
                    let last = next.search_results.len().saturating_sub(1);
                    next.selected_search_index = Some((index + 1).min(last));
                    next.scroll.search = next.selected_search_index.unwrap_or(0);
                }
                next.status = None;
            }
            mode => {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode,
                });
            }
        },
        Action::MoveUp => match next.mode {
            AppMode::Inbox => {
                if next.focused_pane == FocusedPane::Folders {
                    next.move_folder_selection(-1);
                } else if let Some(index) = next.selected_index {
                    next.selected_index = Some(index.saturating_sub(1));
                    next.scroll.messages = next.selected_index.unwrap_or(0);
                }
                next.status = None;
            }
            AppMode::Message => move_open_message(&mut next, -1),
            AppMode::Search => {
                if let Some(index) = next.selected_search_index {
                    next.selected_search_index = Some(index.saturating_sub(1));
                    next.scroll.search = next.selected_search_index.unwrap_or(0);
                }
                next.status = None;
            }
            mode => {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode,
                });
            }
        },
        Action::OpenMessage => match next.mode {
            AppMode::Inbox => {
                let selected = next
                    .selected_message()
                    .cloned()
                    .ok_or(AppError::NoMessageSelected)?;
                next.mode = AppMode::Message;
                next.open_message = Some(selected.id);
                next.viewer_message = None;
                next.focused_pane = FocusedPane::Viewer;
                next.scroll.viewer = 0;
                next.status = None;
            }
            AppMode::Search => {
                let result = next
                    .selected_result()
                    .cloned()
                    .ok_or(AppError::NoMessageSelected)?;
                next.mode = AppMode::Message;
                next.open_message = MessageId::new(result.id)
                    .map_err(|error| AppError::InvalidInput(error.to_string()))
                    .ok();
                next.viewer_message = None;
                next.focused_pane = FocusedPane::Viewer;
                next.scroll.viewer = 0;
                next.status = None;
            }
            mode => {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode,
                });
            }
        },
        Action::Reply => {
            if next.mode != AppMode::Message {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            let open = next
                .opened_message()
                .cloned()
                .ok_or(AppError::NoMessageSelected)?;
            let subject = if open.subject.trim_start().starts_with("Re:") {
                open.subject.clone()
            } else {
                format!("Re: {}", open.subject)
            };
            let draft_id = DraftId::new(format!("draft-{}", open.id))
                .map_err(|error| AppError::InvalidInput(error.to_string()))?;
            let to: Vec<EmailAddress> = vec![open.from.clone()];
            let draft = Draft::new(
                draft_id,
                open.account_id,
                to,
                vec![],
                vec![],
                subject,
                String::new(),
                vec![],
            )
            .map_err(|error| AppError::InvalidInput(error.to_string()))?;
            next.return_mode = AppMode::Message;
            next.mode = AppMode::Compose;
            next.compose_draft_id = Some(draft.id.as_str().to_owned());
            next.compose_to = draft
                .to
                .iter()
                .map(|address| address.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            next.compose_subject = draft.subject.clone();
            next.compose_body = draft.body.clone();
            next.compose_field = ComposeField::Body;
            next.compose_dirty = false;
            next.discard_confirm = false;
            next.draft = Some(draft);
            next.status = None;
            next.notification = None;
        }
        Action::Archive | Action::Delete => {
            let id = match next.mode {
                AppMode::Inbox => next
                    .selected_message()
                    .map(|message| message.id.clone())
                    .ok_or(AppError::NoMessageSelected)?,
                AppMode::Message => next
                    .open_message
                    .clone()
                    .ok_or(AppError::NoMessageSelected)?,
                mode => {
                    return Err(AppError::InvalidMode {
                        action: Box::new(snapshot),
                        mode,
                    });
                }
            };
            remove_message(&mut next, &id);
            if next.mode == AppMode::Message {
                next.mode = AppMode::Inbox;
                next.open_message = None;
                next.viewer_message = None;
                next.focused_pane = FocusedPane::Messages;
            }
            let archived = matches!(snapshot, Action::Archive);
            next.status = Some(if archived {
                "Message archived"
            } else {
                "Message deleted"
            });
            next.notification = Some(Notification {
                kind: NotificationKind::Success,
                key: if archived {
                    "status.message_archived"
                } else {
                    "status.message_deleted"
                },
            });
            next.clamp_selection();
        }
        Action::OpenPalette => {
            if next.mode != AppMode::Palette {
                next.return_mode = next.mode;
            }
            next.mode = AppMode::Palette;
            next.palette_selected = 0;
            next.palette_filter.clear();
            next.notification = None;
            next.status = None;
        }
        Action::OpenHelp => {
            if next.mode != AppMode::Help {
                next.return_mode = next.mode;
            }
            next.mode = AppMode::Help;
            next.status = None;
        }
        Action::Quit => {
            next.quit_requested = true;
        }
        Action::FocusNextPane => {
            if !matches!(next.mode, AppMode::Inbox | AppMode::Message) {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            next.focused_pane = next.focused_pane.next();
        }
        Action::FocusPreviousPane => {
            if !matches!(next.mode, AppMode::Inbox | AppMode::Message) {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            next.focused_pane = next.focused_pane.previous();
        }
        Action::Back => {
            if next.discard_confirm {
                next.discard_confirm = false;
                return Ok(next);
            }
            if next.delete_confirm {
                next.delete_confirm = false;
                next.confirm_delete_id = None;
                return Ok(next);
            }
            match next.mode {
                AppMode::Message => {
                    next.mode = AppMode::Inbox;
                    next.open_message = None;
                    next.viewer_message = None;
                    next.focused_pane = FocusedPane::Messages;
                    next.scroll.viewer = 0;
                    next.status = None;
                }
                AppMode::Search => {
                    next.mode = AppMode::Inbox;
                    next.return_mode = AppMode::Inbox;
                    next.search_query.clear();
                    clear_search_results(&mut next);
                    next.status = None;
                }
                AppMode::Palette | AppMode::Help => {
                    next.mode = if next.return_mode == AppMode::Palette
                        || next.return_mode == AppMode::Help
                    {
                        AppMode::Inbox
                    } else {
                        next.return_mode
                    };
                    next.status = None;
                }
                AppMode::Compose => {
                    clear_compose(&mut next);
                    next.mode = if next.return_mode == AppMode::Compose {
                        AppMode::Inbox
                    } else {
                        next.return_mode
                    };
                    next.status = None;
                }
                AppMode::Inbox => {}
            }
        }
        Action::SwitchFolder(folder) => {
            if !FOLDERS.contains(&folder.as_str()) {
                return Err(AppError::InvalidInput(format!("unknown folder: {folder}")));
            }
            next.current_folder = folder;
            next.mode = AppMode::Inbox;
            next.return_mode = AppMode::Inbox;
            next.focused_pane = FocusedPane::Messages;
            next.messages.clear();
            next.selected_index = None;
            next.open_message = None;
            next.viewer_message = None;
            next.delete_confirm = false;
            next.confirm_delete_id = None;
            next.scroll.messages = 0;
            next.status = None;
            next.notification = None;
            next.selected_folder_index = next
                .folders
                .iter()
                .position(|item| item.name == next.current_folder)
                .or(Some(0));
        }
        Action::OpenSearch => {
            if !matches!(next.mode, AppMode::Inbox | AppMode::Message) {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            next.return_mode = next.mode;
            next.mode = AppMode::Search;
            next.search_error = None;
            next.delete_confirm = false;
            next.confirm_delete_id = None;
            next.selected_search_index = if next.search_results.is_empty() {
                None
            } else {
                Some(0)
            };
            next.status = None;
            next.notification = None;
        }
        Action::SearchInput(character) => {
            if next.mode != AppMode::Search {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            if !character.is_control()
                && next.search_query.len().saturating_add(character.len_utf8())
                    <= MAX_SEARCH_QUERY_BYTES
            {
                next.search_query.push(character);
                clear_search_results(&mut next);
            }
        }
        Action::SearchBackspace => {
            if next.mode != AppMode::Search {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            next.search_query.pop();
            clear_search_results(&mut next);
        }
        Action::SearchClear => {
            if next.mode != AppMode::Search {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            next.search_query.clear();
            clear_search_results(&mut next);
        }
        Action::SearchSubmit => {
            if next.mode != AppMode::Search {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
        }
        Action::SearchCompleted {
            results,
            next_offset,
        } => {
            if next.mode != AppMode::Search {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            next.search_results = results;
            next.search_results.truncate(MAX_SEARCH_RESULTS);
            next.search_error = None;
            next.selected_search_index = if next.search_results.is_empty() {
                None
            } else {
                Some(0)
            };
            next.search_next_offset = if next.search_results.len() >= MAX_SEARCH_RESULTS {
                None
            } else {
                next_offset
            };
            next.scroll.search = 0;
        }
        Action::SearchPageAppended {
            results,
            next_offset,
        } => {
            if next.mode != AppMode::Search {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            let remaining = MAX_SEARCH_RESULTS.saturating_sub(next.search_results.len());
            let mut results = results;
            results.truncate(remaining);
            next.search_results.extend(results);
            if next.selected_search_index.is_none() && !next.search_results.is_empty() {
                next.selected_search_index = Some(0);
            }
            next.scroll.search = next
                .selected_search_index
                .unwrap_or(0)
                .min(next.search_results.len().saturating_sub(1));
            next.search_error = None;
            next.search_next_offset = if next.search_results.len() >= MAX_SEARCH_RESULTS {
                None
            } else {
                next_offset
            };
        }
        Action::SearchFailed(key) => {
            if next.mode != AppMode::Search {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            clear_search_results(&mut next);
            next.search_error = Some(key);
        }
        Action::FoldersLoaded(folders) => {
            next.folders = if folders.is_empty() {
                default_folders()
            } else {
                folders
            };
            next.selected_folder_index = next
                .folders
                .iter()
                .position(|item| item.name == next.current_folder)
                .or(if next.folders.is_empty() {
                    None
                } else {
                    Some(0)
                });
        }
        Action::MessagesLoaded(messages) => {
            next.messages = messages;
            if next.current_folder == "Drafts" {
                next.selected_index = if next.drafts.is_empty() {
                    None
                } else {
                    Some(0)
                };
            } else {
                next.selected_index = if next.messages.is_empty() {
                    None
                } else {
                    Some(0)
                };
            }
            next.scroll.messages = 0;
        }
        Action::DraftsLoaded(drafts) => {
            next.drafts = drafts;
            if next.current_folder == "Drafts" {
                next.selected_index = if next.drafts.is_empty() {
                    None
                } else {
                    Some(0)
                };
                next.scroll.messages = 0;
            }
        }
        Action::MessageLoaded(message) => {
            let id = message.id.clone();
            if let Some(existing) = next.messages.iter_mut().find(|existing| existing.id == id) {
                *existing = message.clone();
            }
            if next.open_message.as_ref() == Some(&id) {
                next.viewer_message = Some(message);
            }
        }
        Action::SessionLoaded {
            account_id,
            folder,
            locale,
            theme,
            safe_mode,
            storage_available,
        } => {
            next.account_id = account_id;
            next.current_folder = if FOLDERS.contains(&folder.as_str()) {
                folder
            } else {
                "INBOX".to_owned()
            };
            next.locale = locale;
            next.theme = theme;
            next.safe_mode = safe_mode;
            next.storage_status = if storage_available {
                StorageStatus::Available
            } else {
                StorageStatus::Disabled
            };
            next.offline = true;
            next.mode = AppMode::Inbox;
            next.focused_pane = FocusedPane::Messages;
            next.selected_folder_index = next
                .folders
                .iter()
                .position(|item| item.name == next.current_folder)
                .or(Some(0));
            next.status = None;
        }
        Action::Notify(notification) => {
            next.notification = Some(notification);
        }
        Action::SetStorageStatus(status) => {
            next.storage_status = status;
        }
        Action::ToggleUnread | Action::ToggleStar => {
            if next.mode == AppMode::Inbox && next.current_folder == "Drafts" {
                return Err(AppError::NoMessageSelected);
            }
            let id = match next.mode {
                AppMode::Inbox => next
                    .selected_message()
                    .map(|message| message.id.clone())
                    .ok_or(AppError::NoMessageSelected)?,
                AppMode::Message => next
                    .open_message
                    .clone()
                    .ok_or(AppError::NoMessageSelected)?,
                mode => {
                    return Err(AppError::InvalidMode {
                        action: Box::new(snapshot),
                        mode,
                    });
                }
            };
            let toggle_unread = matches!(snapshot, Action::ToggleUnread);
            let mut flag_is_set = false;
            let mut message_found = false;
            if let Some(message) = next.messages.iter_mut().find(|message| message.id == id) {
                message_found = true;
                if toggle_unread {
                    message.is_read = !message.is_read;
                    flag_is_set = message.is_read;
                } else {
                    message.is_starred = !message.is_starred;
                    flag_is_set = message.is_starred;
                }
            }
            if let Some(viewer) = next
                .viewer_message
                .as_mut()
                .filter(|message| message.id == id)
            {
                message_found = true;
                if toggle_unread {
                    viewer.is_read = !viewer.is_read;
                    flag_is_set = viewer.is_read;
                } else {
                    viewer.is_starred = !viewer.is_starred;
                    flag_is_set = viewer.is_starred;
                }
            }
            if !message_found {
                return Err(AppError::NoMessageSelected);
            }
            next.notification = Some(Notification {
                kind: NotificationKind::Success,
                key: if toggle_unread {
                    if flag_is_set {
                        "status.message_read"
                    } else {
                        "status.message_unread"
                    }
                } else if flag_is_set {
                    "status.message_starred"
                } else {
                    "status.message_unstarred"
                },
            });
            next.status = None;
        }
        Action::RequestDelete => {
            let id = match next.mode {
                AppMode::Inbox => next
                    .selected_message()
                    .map(|message| message.id.clone())
                    .ok_or(AppError::NoMessageSelected)?,
                AppMode::Message => next
                    .open_message
                    .clone()
                    .ok_or(AppError::NoMessageSelected)?,
                mode => {
                    return Err(AppError::InvalidMode {
                        action: Box::new(snapshot),
                        mode,
                    });
                }
            };
            next.delete_confirm = true;
            next.confirm_delete_id = Some(id);
            next.notification = Some(Notification {
                kind: NotificationKind::Info,
                key: "status.delete_confirm",
            });
        }
        Action::CancelDelete => {
            next.delete_confirm = false;
            next.confirm_delete_id = None;
            next.status = None;
            next.notification = None;
        }
        Action::ConfirmDelete => {
            let id = next
                .confirm_delete_id
                .clone()
                .ok_or(AppError::NoMessageSelected)?;
            remove_message(&mut next, &id);
            if next.mode == AppMode::Message {
                next.mode = AppMode::Inbox;
                next.open_message = None;
                next.viewer_message = None;
                next.focused_pane = FocusedPane::Messages;
            }
            next.delete_confirm = false;
            next.confirm_delete_id = None;
            next.clamp_selection();
            next.status = Some("Message deleted");
            next.notification = Some(Notification {
                kind: NotificationKind::Success,
                key: "status.message_deleted",
            });
        }
        Action::ComposeNew => {
            if next.mode != AppMode::Compose {
                next.return_mode = next.mode;
            }
            next.mode = AppMode::Compose;
            next.draft = None;
            next.compose_draft_id = None;
            next.compose_to.clear();
            next.compose_subject.clear();
            next.compose_body.clear();
            next.compose_field = ComposeField::To;
            next.compose_dirty = false;
            next.discard_confirm = false;
            next.delete_confirm = false;
            next.confirm_delete_id = None;
            next.status = None;
            next.notification = None;
        }
        Action::LoadDraft(record) => {
            if record.recipient.len() > MAX_COMPOSE_TO_BYTES
                || record.subject.len() > MAX_COMPOSE_SUBJECT_BYTES
                || record.body.len() > MAX_COMPOSE_BODY_BYTES
            {
                return Err(AppError::InvalidInput(
                    "draft exceeds local size limit".to_owned(),
                ));
            }
            if next.mode != AppMode::Compose {
                next.return_mode = next.mode;
            }
            next.mode = AppMode::Compose;
            next.draft = None;
            next.compose_draft_id = Some(record.id);
            next.compose_to = record.recipient;
            next.compose_subject = record.subject;
            next.compose_body = record.body;
            next.compose_field = ComposeField::To;
            next.compose_dirty = false;
            next.discard_confirm = false;
            next.status = None;
            next.notification = None;
        }
        Action::ComposeInput(character) => {
            if next.mode != AppMode::Compose {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            if !character.is_control() {
                let (current_len, limit) = match next.compose_field {
                    ComposeField::To => (next.compose_to.len(), MAX_COMPOSE_TO_BYTES),
                    ComposeField::Subject => {
                        (next.compose_subject.len(), MAX_COMPOSE_SUBJECT_BYTES)
                    }
                    ComposeField::Body => (next.compose_body.len(), MAX_COMPOSE_BODY_BYTES),
                };
                if current_len.saturating_add(character.len_utf8()) <= limit {
                    match next.compose_field {
                        ComposeField::To => next.compose_to.push(character),
                        ComposeField::Subject => next.compose_subject.push(character),
                        ComposeField::Body => next.compose_body.push(character),
                    }
                    next.compose_dirty = true;
                    next.notification = None;
                }
            }
        }
        Action::ComposeBackspace => {
            if next.mode != AppMode::Compose {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            let changed = match next.compose_field {
                ComposeField::To => next.compose_to.pop().is_some(),
                ComposeField::Subject => next.compose_subject.pop().is_some(),
                ComposeField::Body => next.compose_body.pop().is_some(),
            };
            if changed {
                next.compose_dirty = true;
            }
            next.notification = None;
        }
        Action::ComposeNewline => {
            if next.mode != AppMode::Compose {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            if next.compose_field == ComposeField::Body {
                if next.compose_body.len() < MAX_COMPOSE_BODY_BYTES {
                    next.compose_body.push('\n');
                    next.compose_dirty = true;
                }
            } else {
                next.compose_field = next.compose_field.next();
            }
        }
        Action::ComposeNextField => {
            if next.mode != AppMode::Compose {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            next.compose_field = next.compose_field.next();
        }
        Action::ComposePreviousField => {
            if next.mode != AppMode::Compose {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            next.compose_field = next.compose_field.previous();
        }
        Action::DraftSaved { id } => {
            if next.mode != AppMode::Compose {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            next.compose_draft_id = Some(id);
            next.compose_dirty = false;
            next.discard_confirm = false;
            next.notification = Some(Notification {
                kind: NotificationKind::Success,
                key: "status.draft_saved",
            });
        }
        Action::RequestDiscard => {
            if next.mode != AppMode::Compose {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            next.discard_confirm = true;
            next.notification = Some(Notification {
                kind: NotificationKind::Info,
                key: "status.discard_confirm",
            });
        }
        Action::CancelDiscard => {
            next.discard_confirm = false;
            next.notification = None;
        }
        Action::ConfirmDiscard => {
            if next.mode != AppMode::Compose {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            clear_compose(&mut next);
            next.mode = if next.return_mode == AppMode::Compose {
                AppMode::Inbox
            } else {
                next.return_mode
            };
            next.notification = Some(Notification {
                kind: NotificationKind::Info,
                key: "status.draft_discarded",
            });
            next.status = None;
        }
        Action::PaletteInput(character) => {
            if next.mode != AppMode::Palette {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            if !character.is_control()
                && next
                    .palette_filter
                    .len()
                    .saturating_add(character.len_utf8())
                    <= MAX_PALETTE_FILTER_BYTES
            {
                next.palette_filter.push(character);
                next.palette_selected = 0;
                next.scroll.palette = 0;
            }
        }
        Action::PaletteBackspace => {
            if next.mode != AppMode::Palette {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            next.palette_filter.pop();
            next.palette_selected = 0;
            next.scroll.palette = 0;
        }
        Action::PaletteUp => {
            if next.mode != AppMode::Palette {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            next.palette_selected = next.palette_selected.saturating_sub(1);
            next.scroll.palette = next.palette_selected;
        }
        Action::PaletteDown => {
            if next.mode != AppMode::Palette {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            next.palette_selected =
                (next.palette_selected + 1).min(PALETTE_COMMAND_COUNT.saturating_sub(1));
            next.scroll.palette = next.palette_selected;
        }
        Action::ScrollViewerUp => {
            if next.mode != AppMode::Message {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            next.scroll.viewer = next.scroll.viewer.saturating_sub(1);
        }
        Action::ScrollViewerDown => {
            if next.mode != AppMode::Message {
                return Err(AppError::InvalidMode {
                    action: Box::new(snapshot),
                    mode: next.mode,
                });
            }
            next.scroll.viewer = next.scroll.viewer.saturating_add(1).min(10_000);
        }
    }
    Ok(next)
}

fn clear_compose(state: &mut AppState) {
    state.draft = None;
    state.compose_draft_id = None;
    state.compose_to.clear();
    state.compose_subject.clear();
    state.compose_body.clear();
    state.compose_field = ComposeField::To;
    state.compose_dirty = false;
    state.discard_confirm = false;
}

fn clear_search_results(state: &mut AppState) {
    state.search_results.clear();
    state.selected_search_index = None;
    state.search_next_offset = None;
    state.search_error = None;
    state.scroll.search = 0;
}

fn move_open_message(state: &mut AppState, delta: isize) {
    let Some(open_id) = state.open_message.clone() else {
        return;
    };
    let Some(position) = state
        .messages
        .iter()
        .position(|message| message.id == open_id)
    else {
        return;
    };
    let next_position = if delta < 0 {
        position.saturating_sub(delta.unsigned_abs())
    } else {
        (position + delta.unsigned_abs()).min(state.messages.len().saturating_sub(1))
    };
    if let Some(message) = state.messages.get(next_position) {
        if state.open_message.as_ref() != Some(&message.id) {
            state.viewer_message = None;
            state.scroll.viewer = 0;
        }
        state.open_message = Some(message.id.clone());
    }
    state.selected_index = Some(next_position);
    state.scroll.messages = next_position;
}

fn remove_message(state: &mut AppState, id: &MessageId) {
    if state.open_message.as_ref() == Some(id) {
        state.viewer_message = None;
    }
    if let Some(position) = state.messages.iter().position(|message| &message.id == id) {
        state.messages.remove(position);
        if let Some(index) = state.selected_index
            && (position < index || index >= state.messages.len())
        {
            state.selected_index = Some(index.saturating_sub(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Action, AppError, AppMode, AppState, ComposeField, FocusedPane, NotificationKind,
        SearchResultItem, reduce,
    };
    use crate::domain::{AccountId, EmailAddress, FolderId, Message, MessageId, ThreadId};

    fn message(id: &str, subject: &str) -> Message {
        Message::new(
            MessageId::new(id).expect("message id"),
            ThreadId::new(format!("thread-{id}")).expect("thread id"),
            AccountId::new("account-1").expect("account id"),
            FolderId::new("INBOX").expect("folder id"),
            EmailAddress::new("sender@example.invalid").expect("sender"),
            vec![EmailAddress::new("recipient@example.invalid").expect("recipient")],
            subject,
            "Body",
            "2026-01-01T00:00:00Z",
            false,
            vec![],
        )
        .expect("message")
    }

    fn state() -> AppState {
        AppState::new(vec![message("m1", "First"), message("m2", "Second")])
    }

    #[test]
    fn initial_state_selects_first_message_or_none_when_empty() {
        let state = state();
        assert_eq!(state.mode, AppMode::Inbox);
        assert_eq!(state.selected_index, Some(0));
        assert_eq!(
            state.selected_message().map(|message| message.id.as_str()),
            Some("m1")
        );
        let empty = AppState::new(vec![]);
        assert_eq!(empty.selected_index, None);
    }

    #[test]
    fn move_actions_clamp_in_inbox_and_message_modes() {
        let mut inbox = state();
        inbox = reduce(&inbox, Action::MoveUp).expect("move up at start");
        assert_eq!(inbox.selected_index, Some(0));
        inbox = reduce(&inbox, Action::MoveDown).expect("move down");
        assert_eq!(inbox.selected_index, Some(1));
        inbox = reduce(&inbox, Action::MoveDown).expect("move down at end");
        assert_eq!(inbox.selected_index, Some(1));

        let empty = AppState::new(vec![]);
        let empty_next = reduce(&empty, Action::MoveDown).expect("empty move");
        assert_eq!(empty_next.selected_index, None);

        let opened = reduce(&inbox, Action::OpenMessage).expect("open message");
        assert_eq!(opened.mode, AppMode::Message);
        let moved = reduce(&opened, Action::MoveUp).expect("move open up");
        assert_eq!(
            moved.opened_message().map(|message| message.id.as_str()),
            Some("m1")
        );
    }

    #[test]
    fn open_message_requires_inbox_and_selected_message() {
        let opened = reduce(&state(), Action::OpenMessage).expect("open message");
        assert_eq!(opened.mode, AppMode::Message);
        assert_eq!(
            opened.open_message.as_ref().map(MessageId::as_str),
            Some("m1")
        );

        let empty = AppState::new(vec![]);
        assert_eq!(
            reduce(&empty, Action::OpenMessage),
            Err(AppError::NoMessageSelected)
        );
        assert_eq!(
            reduce(&opened, Action::OpenMessage),
            Err(AppError::InvalidMode {
                action: Box::new(Action::OpenMessage),
                mode: AppMode::Message
            })
        );
    }

    #[test]
    fn reply_creates_deterministic_draft_from_open_message() {
        let opened = reduce(&state(), Action::OpenMessage).expect("open message");
        let compose = reduce(&opened, Action::Reply).expect("reply");
        assert_eq!(compose.mode, AppMode::Compose);
        let draft = compose.draft.as_ref().expect("draft");
        assert_eq!(draft.subject, "Re: First");
        assert_eq!(draft.to.len(), 1);
        assert_eq!(draft.to[0].as_str(), "sender@example.invalid");
        assert_eq!(compose.status, None);
        assert_eq!(compose.compose_subject, "Re: First");
        assert_eq!(compose.compose_to, "sender@example.invalid");
        assert_eq!(compose.compose_field, ComposeField::Body);

        assert_eq!(
            reduce(&state(), Action::Reply),
            Err(AppError::InvalidMode {
                action: Box::new(Action::Reply),
                mode: AppMode::Inbox
            })
        );
        let empty = AppState::new(vec![]);
        let opened_empty = AppState {
            mode: AppMode::Message,
            ..empty
        };
        assert_eq!(
            reduce(&opened_empty, Action::Reply),
            Err(AppError::NoMessageSelected)
        );
    }

    #[test]
    fn archive_and_delete_remove_selected_or_open_message() {
        let archived = reduce(&state(), Action::Archive).expect("archive");
        assert_eq!(archived.messages.len(), 1);
        assert_eq!(archived.status, Some("Message archived"));
        assert_eq!(
            archived
                .selected_message()
                .map(|message| message.id.as_str()),
            Some("m2")
        );

        let opened = reduce(&state(), Action::OpenMessage).expect("open message");
        let deleted = reduce(&opened, Action::Delete).expect("delete open");
        assert_eq!(deleted.mode, AppMode::Inbox);
        assert_eq!(deleted.open_message, None);
        assert_eq!(deleted.messages.len(), 1);
        assert_eq!(deleted.status, Some("Message deleted"));

        let empty = AppState::new(vec![]);
        assert_eq!(
            reduce(&empty, Action::Delete),
            Err(AppError::NoMessageSelected)
        );
    }

    #[test]
    fn palette_help_and_quit_transitions_are_deterministic() {
        let palette = reduce(&state(), Action::OpenPalette).expect("open palette");
        assert_eq!(palette.mode, AppMode::Palette);
        let help = reduce(&state(), Action::OpenHelp).expect("open help");
        assert_eq!(help.mode, AppMode::Help);
        let quit = reduce(&state(), Action::Quit).expect("quit");
        assert!(quit.quit_requested);
        assert_eq!(quit.mode, AppMode::Inbox);

        assert_eq!(
            reduce(&state(), Action::MoveDown),
            reduce(&state(), Action::MoveDown)
        );
    }

    #[test]
    fn invalid_mode_transitions_are_explicit_errors() {
        let palette = reduce(&state(), Action::OpenPalette).expect("open palette");
        assert_eq!(
            reduce(&palette, Action::MoveDown),
            Err(AppError::InvalidMode {
                action: Box::new(Action::MoveDown),
                mode: AppMode::Palette
            })
        );
        assert_eq!(
            reduce(&palette, Action::Delete),
            Err(AppError::InvalidMode {
                action: Box::new(Action::Delete),
                mode: AppMode::Palette
            })
        );
    }

    #[test]
    fn focus_and_folder_selection_bounds_work() {
        let state = reduce(&state(), Action::SwitchFolder("Archive".to_owned())).expect("folder");
        assert_eq!(state.current_folder, "Archive");
        assert_eq!(state.selected_folder_index, Some(3));

        assert_eq!(state.focused_pane, FocusedPane::Messages);
        let folders = reduce(&state, Action::FocusPreviousPane).expect("focus");
        assert_eq!(folders.focused_pane, FocusedPane::Folders);
        let viewer = reduce(&folders, Action::FocusPreviousPane).expect("focus");
        assert_eq!(viewer.focused_pane, FocusedPane::Viewer);
        let top = reduce(&folders, Action::MoveUp).expect("move up");
        let bottom = reduce(&top, Action::MoveDown).expect("move down");
        assert_eq!(top.selected_folder_index, Some(2));
        assert_eq!(bottom.selected_folder_index, Some(3));
    }

    #[test]
    fn search_state_handles_input_results_navigation_and_back() {
        let opening = reduce(&state(), Action::OpenSearch).expect("search");
        let typed = reduce(&opening, Action::SearchInput('i')).expect("input");
        let typed = reduce(&typed, Action::SearchInput('n')).expect("input");
        assert_eq!(typed.search_query, "in");
        let item = SearchResultItem {
            id: "m2".to_owned(),
            folder: "INBOX".to_owned(),
            subject: "Second".to_owned(),
            sender: "sender@example.invalid".to_owned(),
            received_at: "2026-01-01T00:00:00Z".to_owned(),
            snippet: "match".to_owned(),
        };
        let results = reduce(
            &typed,
            Action::SearchCompleted {
                results: vec![item.clone(), item.clone()],
                next_offset: Some(50),
            },
        )
        .expect("results");
        assert_eq!(results.selected_search_index, Some(0));
        assert_eq!(results.search_next_offset, Some(50));
        let moved = reduce(&results, Action::MoveDown).expect("move");
        assert_eq!(moved.selected_search_index, Some(1));
        let appended = reduce(
            &results,
            Action::SearchPageAppended {
                results: vec![item],
                next_offset: None,
            },
        )
        .expect("page");
        assert_eq!(appended.search_results.len(), 3);
        assert_eq!(appended.selected_search_index, Some(0));
        assert_eq!(appended.search_next_offset, None);
        let failed = reduce(&typed, Action::SearchFailed("error.search_failed")).expect("error");
        assert_eq!(failed.search_error, Some("error.search_failed"));
        let back = reduce(&results, Action::Back).expect("back");
        assert_eq!(back.mode, AppMode::Inbox);
        assert!(back.search_query.is_empty());
    }

    #[test]
    fn input_buffers_enforce_size_limits_without_splitting_unicode() {
        let mut search = reduce(&state(), Action::OpenSearch).expect("search");
        for _ in 0..(super::MAX_SEARCH_QUERY_BYTES / 2 + 10) {
            search = reduce(&search, Action::SearchInput('é')).expect("unicode input");
        }
        assert!(search.search_query.len() <= super::MAX_SEARCH_QUERY_BYTES);
        assert!(
            search
                .search_query
                .is_char_boundary(search.search_query.len())
        );

        let mut compose = reduce(&state(), Action::ComposeNew).expect("compose");
        compose = reduce(&compose, Action::ComposeNextField).expect("field");
        compose = reduce(&compose, Action::ComposeNextField).expect("field");
        assert_eq!(compose.compose_field, ComposeField::Body);
        compose.compose_body = "x".repeat(super::MAX_COMPOSE_BODY_BYTES - 1);
        let at_limit = reduce(&compose, Action::ComposeInput('x')).expect("boundary input");
        assert_eq!(at_limit.compose_body.len(), super::MAX_COMPOSE_BODY_BYTES);
        assert!(at_limit.compose_body.ends_with('x'));
        let capped = reduce(&at_limit, Action::ComposeInput('x')).expect("over limit");
        assert_eq!(capped.compose_body.len(), super::MAX_COMPOSE_BODY_BYTES);
        assert_eq!(capped.compose_body, at_limit.compose_body);
        let rejected_unicode =
            reduce(&compose, Action::ComposeInput('é')).expect("unicode over limit");
        assert_eq!(
            rejected_unicode.compose_body.len(),
            super::MAX_COMPOSE_BODY_BYTES - 1
        );
        assert_eq!(rejected_unicode.compose_body, compose.compose_body);

        let palette = reduce(&state(), Action::OpenPalette).expect("palette");
        let mut palette = palette;
        for _ in 0..(super::MAX_PALETTE_FILTER_BYTES + 5) {
            palette = reduce(&palette, Action::PaletteInput('x')).expect("filter");
        }
        assert_eq!(
            palette.palette_filter.len(),
            super::MAX_PALETTE_FILTER_BYTES
        );

        let search = reduce(&state(), Action::OpenSearch).expect("search");
        let item = SearchResultItem {
            id: "m1".to_owned(),
            folder: "INBOX".to_owned(),
            subject: "Subject".to_owned(),
            sender: "sender@example.invalid".to_owned(),
            received_at: "2026-01-01T00:00:00Z".to_owned(),
            snippet: "match".to_owned(),
        };
        let full = vec![item.clone(); super::MAX_SEARCH_RESULTS];
        let search = reduce(
            &search,
            Action::SearchCompleted {
                results: full,
                next_offset: Some(500),
            },
        )
        .expect("full");
        assert_eq!(search.search_results.len(), super::MAX_SEARCH_RESULTS);
        assert_eq!(search.search_next_offset, None);
        let capped = reduce(
            &search,
            Action::SearchPageAppended {
                results: vec![item],
                next_offset: Some(550),
            },
        )
        .expect("capped");
        assert_eq!(capped.search_results.len(), super::MAX_SEARCH_RESULTS);
        assert_eq!(capped.search_next_offset, None);
    }

    #[test]
    fn app_state_debug_output_redacts_private_content() {
        let opened = reduce(&state(), Action::OpenMessage).expect("open");
        let debug = format!("{opened:?}");
        for secret in [
            "First",
            "Second",
            "sender@example.invalid",
            "recipient@example.invalid",
            "Body",
        ] {
            assert!(!debug.contains(secret), "leaked {secret}");
        }
        assert!(debug.contains("AppState"));
        assert!(debug.contains("message_count"));

        let compose = reduce(&opened, Action::ComposeNew).expect("compose");
        let typed = reduce(&compose, Action::ComposeInput('s')).expect("typing");
        let typed = reduce(&typed, Action::ComposeInput('e')).expect("typing");
        let typed = reduce(&typed, Action::ComposeInput('c')).expect("typing");
        let debug = format!("{typed:?}");
        assert!(!debug.contains("sec"));

        let search = reduce(&opened, Action::OpenSearch).expect("search");
        let search = reduce(&search, Action::SearchInput('q')).expect("query");
        let debug = format!("{search:?}");
        assert!(!debug.contains("search_query\": \"q"));
    }

    #[test]
    fn compose_buffers_save_discard_and_dirty_flag_work() {
        let compose = reduce(&state(), Action::ComposeNew).expect("compose");
        assert_eq!(compose.mode, AppMode::Compose);
        assert_eq!(compose.compose_field, ComposeField::To);
        let typed = reduce(&compose, Action::ComposeInput('a')).expect("typing");
        assert!(typed.compose_dirty);
        let next = reduce(&typed, Action::ComposeNextField).expect("next field");
        assert_eq!(next.compose_field, ComposeField::Subject);
        let typed = reduce(&next, Action::ComposeInput('S')).expect("typing");
        let saved = reduce(
            &typed,
            Action::DraftSaved {
                id: "draft-1".to_owned(),
            },
        )
        .expect("saved");
        assert_eq!(saved.compose_draft_id.as_deref(), Some("draft-1"));
        assert!(!saved.compose_dirty);
        let confirm = reduce(&saved, Action::RequestDiscard).expect("discard");
        assert!(confirm.discard_confirm);
        let cancelled = reduce(&confirm, Action::CancelDiscard).expect("cancel");
        assert!(!cancelled.discard_confirm);
        let confirmed = reduce(&confirm, Action::ConfirmDiscard).expect("confirm");
        assert_eq!(confirmed.mode, AppMode::Inbox);
        assert!(confirmed.compose_body.is_empty());
    }

    #[test]
    fn delete_confirmation_and_flags_are_reducer_driven() {
        let request = reduce(&state(), Action::RequestDelete).expect("request");
        assert!(request.delete_confirm);
        let cancel = reduce(&request, Action::CancelDelete).expect("cancel");
        assert!(!cancel.delete_confirm);
        let request = reduce(&state(), Action::RequestDelete).expect("request");
        let deleted = reduce(&request, Action::ConfirmDelete).expect("confirm");
        assert_eq!(deleted.messages.len(), 1);
        assert_eq!(deleted.status, Some("Message deleted"));

        let unread = reduce(&state(), Action::ToggleUnread).expect("unread");
        assert!(unread.messages[0].is_read);
        assert_eq!(
            unread.notification.map(|item| item.kind),
            Some(NotificationKind::Success)
        );
        let starred = reduce(&state(), Action::ToggleStar).expect("star");
        assert!(starred.messages[0].is_starred);
        assert_eq!(
            starred.notification.map(|item| item.key),
            Some("status.message_starred")
        );
        let unstarred = reduce(&starred, Action::ToggleStar).expect("unstar");
        assert!(!unstarred.messages[0].is_starred);
        assert_eq!(
            unstarred.notification.map(|item| item.key),
            Some("status.message_unstarred")
        );
    }

    #[test]
    fn message_loaded_updates_open_viewer_and_palette_bounds_work() {
        let opened = reduce(&state(), Action::OpenMessage).expect("open");
        let mut full = message("m1", "First");
        full.body = "Full local body".to_owned();
        let loaded = reduce(&opened, Action::MessageLoaded(full)).expect("loaded");
        assert_eq!(
            loaded.opened_message().map(|message| message.body.as_str()),
            Some("Full local body")
        );

        let palette = reduce(&state(), Action::OpenPalette).expect("palette");
        let down = reduce(&palette, Action::PaletteDown).expect("down");
        assert_eq!(down.palette_selected, 1);
        let up = reduce(&down, Action::PaletteUp).expect("up");
        assert_eq!(up.palette_selected, 0);
    }
}
