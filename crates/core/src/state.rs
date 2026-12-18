// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Application state, modes, actions and the pure reducer.

use std::fmt;

use crate::domain::{Draft, DraftId, EmailAddress, Message, MessageId};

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

/// Initial application actions handled by the pure reducer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    /// Move selection up.
    MoveUp,
    /// Move selection down.
    MoveDown,
    /// Open the selected message.
    OpenMessage,
    /// Reply to the open message.
    Reply,
    /// Archive the selected or open message.
    Archive,
    /// Delete the selected or open message.
    Delete,
    /// Open the command palette.
    OpenPalette,
    /// Open help.
    OpenHelp,
    /// Request application quit.
    Quit,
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
    InvalidMode { action: Action, mode: AppMode },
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

/// Complete pure state for the application shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppState {
    /// Current mode.
    pub mode: AppMode,
    /// Messages loaded into the mailbox view.
    pub messages: Vec<Message>,
    /// Selected index in `messages`, if any.
    pub selected_index: Option<usize>,
    /// Open message identifier in Message mode, if any.
    pub open_message: Option<MessageId>,
    /// Current draft in Compose mode, if any.
    pub draft: Option<Draft>,
    /// Whether quit was requested.
    pub quit_requested: bool,
    /// Short non-sensitive status text.
    pub status: Option<&'static str>,
}

impl AppState {
    /// Create inbox state from messages. Selects the first message when present.
    pub fn new(messages: Vec<Message>) -> Self {
        let selected_index = if messages.is_empty() { None } else { Some(0) };
        Self {
            mode: AppMode::Inbox,
            messages,
            selected_index,
            open_message: None,
            draft: None,
            quit_requested: false,
            status: None,
        }
    }

    /// Return the selected message, if any.
    pub fn selected_message(&self) -> Option<&Message> {
        self.selected_index
            .and_then(|index| self.messages.get(index))
    }

    /// Return the open message, if any.
    pub fn opened_message(&self) -> Option<&Message> {
        let id = self.open_message.as_ref()?;
        self.messages.iter().find(|message| &message.id == id)
    }

    fn clamp_selection(&mut self) {
        if self.messages.is_empty() {
            self.selected_index = None;
            return;
        }
        let index = self.selected_index.unwrap_or(0);
        self.selected_index = Some(index.min(self.messages.len() - 1));
    }
}

/// Pure reducer. It is deterministic, performs no network or database access
/// and returns explicit errors for invalid transitions.
pub fn reduce(state: &AppState, action: Action) -> Result<AppState, AppError> {
    let mut next = state.clone();
    match action {
        Action::MoveDown => match next.mode {
            AppMode::Inbox => {
                if let Some(index) = next.selected_index {
                    let last = next.messages.len().saturating_sub(1);
                    next.selected_index = Some((index + 1).min(last));
                }
                next.status = None;
            }
            AppMode::Message => move_open_message(&mut next, 1),
            mode => return Err(AppError::InvalidMode { action, mode }),
        },
        Action::MoveUp => match next.mode {
            AppMode::Inbox => {
                if let Some(index) = next.selected_index {
                    next.selected_index = Some(index.saturating_sub(1));
                }
                next.status = None;
            }
            AppMode::Message => move_open_message(&mut next, -1),
            mode => return Err(AppError::InvalidMode { action, mode }),
        },
        Action::OpenMessage => {
            if next.mode != AppMode::Inbox {
                return Err(AppError::InvalidMode {
                    action,
                    mode: next.mode,
                });
            }
            let selected = next
                .selected_message()
                .cloned()
                .ok_or(AppError::NoMessageSelected)?;
            next.mode = AppMode::Message;
            next.open_message = Some(selected.id);
            next.status = None;
        }
        Action::Reply => {
            if next.mode != AppMode::Message {
                return Err(AppError::InvalidMode {
                    action,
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
            next.mode = AppMode::Compose;
            next.draft = Some(draft);
            next.status = None;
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
                mode => return Err(AppError::InvalidMode { action, mode }),
            };
            remove_message(&mut next, &id);
            if next.mode == AppMode::Message {
                next.mode = AppMode::Inbox;
                next.open_message = None;
            }
            next.status = Some(match action {
                Action::Archive => "Message archived",
                Action::Delete => "Message deleted",
                _ => unreachable!(),
            });
            next.clamp_selection();
        }
        Action::OpenPalette => {
            next.mode = AppMode::Palette;
            next.status = None;
        }
        Action::OpenHelp => {
            next.mode = AppMode::Help;
            next.status = None;
        }
        Action::Quit => {
            next.quit_requested = true;
        }
    }
    Ok(next)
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
        state.open_message = Some(message.id.clone());
    }
    state.selected_index = Some(next_position);
}

fn remove_message(state: &mut AppState, id: &MessageId) {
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
    use super::{Action, AppError, AppMode, AppState, reduce};
    use crate::domain::{AccountId, EmailAddress, FolderId, Message, MessageId, ThreadId};

    fn message(id: &str, subject: &str) -> Message {
        Message::new(
            MessageId::new(id).expect("message id"),
            ThreadId::new(format!("thread-{id}")).expect("thread id"),
            AccountId::new("account-1").expect("account id"),
            FolderId::new("inbox").expect("folder id"),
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
                action: Action::OpenMessage,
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

        assert_eq!(
            reduce(&state(), Action::Reply),
            Err(AppError::InvalidMode {
                action: Action::Reply,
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
                action: Action::MoveDown,
                mode: AppMode::Palette
            })
        );
        assert_eq!(
            reduce(&palette, Action::Delete),
            Err(AppError::InvalidMode {
                action: Action::Delete,
                mode: AppMode::Palette
            })
        );
    }
}
