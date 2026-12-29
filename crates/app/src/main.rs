// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

use std::error::Error;
use std::io::{self, IsTerminal, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use aethermail_core::{
    APP_NAME, App, MailboxCursor, MailboxPage, MigrationCounts, MigrationOutcome, MigrationPreview,
    NewMessage, SearchHit, StoredMessage, VERSION, authorize_storage_key_backup,
    authorize_storage_key_rotation, backup_storage_key_file, check_storage_key_file,
    check_storage_key_phrase, migrate_plaintext_storage, preview_plaintext_migration,
    recover_storage_key_from_file, recover_storage_key_from_phrase, rotate_storage_key,
};
use aethermail_security::{Decision, PolicyEngine, RuntimeMode};
use clap::{Parser, Subcommand};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};
use serde::Deserialize;

mod bootstrap;
mod keymap_config;
mod logging;
mod tui;

#[derive(Debug, Parser)]
#[command(
    name = "aethermail",
    version,
    about = "Secure, local-first email for the terminal."
)]
struct Cli {
    /// Deny every capability, including mail and AI.
    #[arg(long, global = true)]
    safe_mode: bool,

    /// Seed and open the deterministic local demo mailbox in the terminal UI.
    #[arg(long, global = true)]
    demo: bool,

    /// Load an explicit configuration file. Safe mode ignores it.
    #[arg(long, global = true)]
    config: Option<PathBuf>,

    /// Load explicit keybindings. Safe mode ignores them.
    #[arg(long, global = true)]
    keybindings: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Show the current runtime state.
    Status,
    /// Show built-in capability decisions.
    Policy,
    /// Show recent local audit events.
    Audit {
        /// Number of recent events to show.
        #[arg(
            long,
            default_value_t = 20,
            value_parser = clap::value_parser!(u16).range(1..=500)
        )]
        limit: u16,
    },
    /// Add, read, search or delete local message records.
    Storage {
        #[command(subcommand)]
        command: StorageCommand,
    },
    /// Show the deterministic fictional mock mailbox.
    MockMailbox,
}

#[derive(Debug, Subcommand)]
enum StorageCommand {
    /// Add one message from a JSON object on standard input.
    Add,
    /// List messages in a folder, newest first.
    List {
        /// Local account identifier.
        account: String,
        /// Mailbox folder name.
        folder: String,
        /// Maximum number of messages to show.
        #[arg(
            long,
            default_value_t = 20,
            value_parser = clap::value_parser!(u16).range(1..=100)
        )]
        limit: u16,
        /// Continue after this receive time. Use together with --cursor-id.
        #[arg(long)]
        cursor_received_at: Option<String>,
        /// Continue after this message ID. Use together with --cursor-received-at.
        #[arg(long)]
        cursor_id: Option<String>,
    },
    /// Show one message.
    Show {
        /// Local account identifier.
        account: String,
        /// Local message identifier.
        id: String,
    },
    /// Search messages in one account.
    Search {
        /// Local account identifier.
        account: String,
        /// Words to find in the subject, sender, recipients or body.
        query: String,
        /// Maximum number of results to show.
        #[arg(
            long,
            default_value_t = 20,
            value_parser = clap::value_parser!(u16).range(1..=100)
        )]
        limit: u16,
    },
    /// Delete one message.
    Delete {
        /// Local account identifier.
        account: String,
        /// Local message identifier.
        id: String,
    },
    /// Preview or run explicit migration from a plaintext database.
    Migrate {
        /// Run the migration. Without this flag, only show a preview.
        #[arg(long)]
        confirm: bool,
    },
    /// Back up, recover or rotate the database key.
    Key {
        #[command(subcommand)]
        command: KeyCommand,
    },
}

#[derive(Debug, Subcommand)]
enum KeyCommand {
    /// Disabled. Use backup-file to make a passphrase-protected backup.
    BackupPhrase,
    /// Write a passphrase-encrypted backup file. Reads the passphrase from standard input.
    BackupFile {
        /// Output file path.
        #[arg(long)]
        output: PathBuf,
    },
    /// Restore the key from a 24-word recovery phrase read from standard input.
    RecoverPhrase,
    /// Restore the key from a backup file. Reads the passphrase from standard input.
    RecoverFile {
        /// Input file path.
        #[arg(long)]
        input: PathBuf,
    },
    /// Check a recovery phrase from standard input against the active key.
    CheckPhrase,
    /// Check a backup file against the active key. Reads the passphrase from standard input.
    CheckFile {
        /// Input file path.
        #[arg(long)]
        input: PathBuf,
    },
    /// Rotate the database key with a verified temp-file swap. Requires --confirm.
    Rotate {
        /// Run the rotation. Without this flag, only show a warning.
        #[arg(long)]
        confirm: bool,
    },
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NewMessageInput {
    id: String,
    account_id: String,
    folder: String,
    #[serde(default)]
    remote_uid: Option<String>,
    subject: String,
    sender: String,
    recipients: String,
    body: String,
    received_at: String,
    #[serde(default)]
    is_read: bool,
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("aethermail: {error}");
            ExitCode::from(1)
        }
    }
}

async fn run() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();
    match cli.command {
        Some(Command::Storage {
            command: StorageCommand::Migrate { confirm },
        }) => run_migration(cli.safe_mode, cli.config.as_deref(), confirm),
        Some(Command::Storage {
            command: StorageCommand::Key { command },
        }) => run_key_command(cli.safe_mode, cli.config.as_deref(), command),
        command => {
            let started = bootstrap::start(
                cli.safe_mode,
                cli.config.as_deref(),
                cli.keybindings.as_deref(),
            )?;
            match command {
                None => tui::run(started, cli.demo).await?,
                Some(Command::Status) => print_status(&started.app),
                Some(Command::Policy) => print_policy(started.app.policy()),
                Some(Command::Audit { limit }) => print_audit(&started.app, usize::from(limit))?,
                Some(Command::Storage { command }) => run_storage(&started.app, command)?,
                Some(Command::MockMailbox) => print_mock_mailbox(&started.state.messages),
            }
            Ok(())
        }
    }
}

fn run_migration(
    safe_mode: bool,
    config_path: Option<&std::path::Path>,
    confirm: bool,
) -> Result<(), Box<dyn Error>> {
    let (config, policy) = bootstrap::migration_context(safe_mode, config_path)?;
    if !confirm {
        let preview = preview_plaintext_migration(config, policy)?;
        print_migration_preview(&preview);
        println!("No changes made. Run 'aethermail storage migrate --confirm' to migrate.");
        return Ok(());
    }

    let outcome = migrate_plaintext_storage(config, policy)?;
    print_migration_outcome(&outcome);
    Ok(())
}

fn run_key_command(
    safe_mode: bool,
    config_path: Option<&std::path::Path>,
    command: KeyCommand,
) -> Result<(), Box<dyn Error>> {
    let (config, policy) = bootstrap::migration_context(safe_mode, config_path)?;
    match command {
        KeyCommand::BackupPhrase => {
            authorize_storage_key_backup(config, policy)?;
            println!("Plaintext recovery phrase output is disabled.");
            println!(
                "Use 'aethermail storage key backup-file --output <path>' to create a passphrase-protected backup."
            );
        }
        KeyCommand::BackupFile { output } => {
            let passphrase = read_secret_line("Backup passphrase: ")?;
            backup_storage_key_file(config, policy, &passphrase, &output)?;
            println!("Wrote backup file {}.", output.display());
        }
        KeyCommand::RecoverPhrase => {
            let phrase = read_secret_line("Recovery phrase: ")?;
            recover_storage_key_from_phrase(config, policy, &phrase)?;
            println!("Restored database key from recovery phrase.");
        }
        KeyCommand::RecoverFile { input } => {
            let passphrase = read_secret_line("Backup passphrase: ")?;
            recover_storage_key_from_file(config, policy, &input, &passphrase)?;
            println!("Restored database key from backup file.");
        }
        KeyCommand::CheckPhrase => {
            let phrase = read_secret_line("Recovery phrase: ")?;
            check_storage_key_phrase(config, policy, &phrase)?;
            println!("Recovery phrase matches the active database key.");
        }
        KeyCommand::CheckFile { input } => {
            let passphrase = read_secret_line("Backup passphrase: ")?;
            check_storage_key_file(config, policy, &input, &passphrase)?;
            println!("Backup file matches the active database key.");
        }
        KeyCommand::Rotate { confirm } => {
            if !confirm {
                authorize_storage_key_rotation(config, policy)?;
                print_rotation_warning();
                println!(
                    "No changes made. Run 'aethermail storage key rotate --confirm' to rotate."
                );
                return Ok(());
            }
            print_rotation_warning();
            let outcome = rotate_storage_key(config, policy)?;
            println!("Rotated database key.");
            println!("Schema version: {}", outcome.schema_version);
            println!(
                "Reminder: old recovery phrases and backup files no longer work. Make a new backup now with 'aethermail storage key backup-file --output <path>'."
            );
        }
    }
    Ok(())
}

fn read_secret_line(prompt: &str) -> Result<String, Box<dyn Error>> {
    if !io::stdin().is_terminal() {
        let mut line = String::new();
        io::stdin().read_line(&mut line)?;
        return Ok(trim_secret_line(&line));
    }
    let line = read_hidden_secret_line(prompt);
    eprintln!();
    line
}

fn trim_secret_line(line: &str) -> String {
    line.trim_end_matches(&['\r', '\n'][..]).to_owned()
}

fn read_hidden_secret_line(prompt: &str) -> Result<String, Box<dyn Error>> {
    struct RawModeGuard;

    impl Drop for RawModeGuard {
        fn drop(&mut self) {
            let _ = disable_raw_mode();
        }
    }

    enable_raw_mode()?;
    let _guard = RawModeGuard;
    eprint!("{prompt}");
    io::stderr().flush()?;
    let mut line = String::new();
    loop {
        if let Event::Key(key) = event::read()? {
            match handle_secret_key(&mut line, key) {
                SecretKeyAction::Continue => {}
                SecretKeyAction::Submit => return Ok(line),
                SecretKeyAction::Cancel => return Err(invalid_input("secret input cancelled")),
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SecretKeyAction {
    Continue,
    Submit,
    Cancel,
}

fn handle_secret_key(line: &mut String, key: KeyEvent) -> SecretKeyAction {
    if !matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) {
        return SecretKeyAction::Continue;
    }
    match key.code {
        KeyCode::Enter => SecretKeyAction::Submit,
        KeyCode::Backspace => {
            line.pop();
            SecretKeyAction::Continue
        }
        KeyCode::Esc => SecretKeyAction::Cancel,
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            SecretKeyAction::Cancel
        }
        KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            if line.is_empty() {
                SecretKeyAction::Cancel
            } else {
                SecretKeyAction::Submit
            }
        }
        KeyCode::Char(character)
            if !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
        {
            line.push(character);
            SecretKeyAction::Continue
        }
        _ => SecretKeyAction::Continue,
    }
}

fn print_rotation_warning() {
    println!("Warning: key rotation replaces the database key.");
    println!("Old recovery phrases and backup files will stop working after rotation.");
}

fn print_migration_preview(preview: &MigrationPreview) {
    println!("Plaintext database migration preview");
    println!("Schema version: {}", preview.schema_version);
    print_migration_counts(&preview.counts);
    if preview.folders.is_empty() {
        println!("Messages by account and folder: none");
    } else {
        println!("Messages by account and folder:");
        for row in &preview.folders {
            println!(
                "  {} / {}: {}",
                single_line(&row.account_id),
                single_line(&row.folder),
                row.message_count
            );
        }
    }
    if preview.pending_cleanup {
        println!(
            "Note: encrypted storage is active. Migration will verify it and finish plaintext cleanup."
        );
    }
    if preview.restore_plaintext {
        println!(
            "Note: an interrupted swap left the plaintext database inactive. Confirmed migration will restore it first and stop for a retry."
        );
    }
    print_migration_warnings();
}

fn print_migration_outcome(outcome: &MigrationOutcome) {
    println!(
        "Migration complete{}.",
        if outcome.recovered {
            " (recovered)"
        } else {
            ""
        }
    );
    println!("Schema version: {}", outcome.schema_version);
    print_migration_counts(&outcome.counts);
    print_migration_warnings();
}

fn print_migration_counts(counts: &MigrationCounts) {
    println!("Messages: {}", counts.messages);
    println!("Accounts: {}", counts.accounts);
    println!("Folders: {}", counts.folders);
    println!("Drafts: {}", counts.drafts);
    println!("Preferences: {}", counts.preferences);
    println!("Attachments metadata: {}", counts.attachments);
}

fn print_migration_warnings() {
    println!(
        "Warning: the database key is stored only in the OS credential store. If that entry is lost, the encrypted database cannot be opened."
    );
    println!(
        "Warning: deleting old plaintext files does not guarantee physical erasure from backups, snapshots, SSDs or free space."
    );
}

fn print_mock_mailbox(messages: &[aethermail_core::Message]) {
    if messages.is_empty() {
        println!("No messages found.");
        return;
    }
    for message in messages {
        println!(
            "{}  {}  {}  {}",
            single_line(message.id.as_str()),
            if message.is_read { "read" } else { "unread" },
            single_line(message.from.as_str()),
            single_line(&message.subject)
        );
    }
}

fn print_status(app: &App) {
    println!("{APP_NAME} {VERSION}");

    let mode = match app.mode() {
        RuntimeMode::Safe => "safe mode",
        RuntimeMode::Standard => "standard",
    };
    println!("Mode: {mode}");
    println!("Policy: active policy");

    let mut allowed = Vec::new();
    let mut denied = Vec::new();
    for (capability, decision) in app.policy().iter() {
        match decision {
            Decision::Allow => allowed.push(capability.as_str()),
            Decision::Deny => denied.push(capability.as_str()),
        }
    }

    println!("Allowed capabilities: {}", format_list(&allowed));
    println!("Denied capabilities: {}", format_list(&denied));
    println!("Audit log: {}", app.audit().path().display());
    println!(
        "Secret store: OS credential store; holds the database key for encrypted local storage"
    );
    println!(
        "Status: Phase 2 terminal interface with local storage, FTS5 search and local drafts. Network mail and AI are not implemented."
    );
}

fn print_policy(policy: &PolicyEngine) {
    println!("Policy mode: {}", policy.mode());
    println!();
    println!("{:<12} {:<8} SCOPE", "CAPABILITY", "DECISION");

    for (capability, decision) in policy.iter() {
        println!(
            "{:<12} {:<8} {}",
            capability.as_str(),
            decision.as_str(),
            capability.description()
        );
    }

    println!();
    println!(
        "Policy decisions describe what future code may do. They do not mean the feature is implemented."
    );
}

fn print_audit(app: &App, limit: usize) -> Result<(), Box<dyn Error>> {
    let events = app.audit().tail(limit)?;

    if events.is_empty() {
        println!("No audit events recorded.");
        return Ok(());
    }

    for event in events {
        println!(
            "{}  {:<12}  {}",
            single_line(&event.timestamp),
            event.action.as_str(),
            single_line(&event.detail)
        );
    }

    Ok(())
}

fn run_storage(app: &App, command: StorageCommand) -> Result<(), Box<dyn Error>> {
    match command {
        StorageCommand::Add => {
            let message = read_new_message()?;
            app.insert_message(&message)?;
            println!(
                "Added message {} in account {}.",
                single_line(&message.id),
                single_line(&message.account_id)
            );
        }
        StorageCommand::List {
            account,
            folder,
            limit,
            cursor_received_at,
            cursor_id,
        } => {
            let cursor = match (cursor_received_at, cursor_id) {
                (Some(received_at), Some(id)) => Some(MailboxCursor { received_at, id }),
                (None, None) => None,
                _ => {
                    return Err(invalid_input(
                        "--cursor-received-at and --cursor-id must be used together",
                    ));
                }
            };
            let page = app.list_messages(&account, &folder, usize::from(limit), cursor.as_ref())?;
            print_mailbox_page(&page);
        }
        StorageCommand::Show { account, id } => {
            let message = app
                .get_message(&account, &id)?
                .ok_or_else(|| message_not_found(&account, &id))?;
            print_message(&message);
        }
        StorageCommand::Search {
            account,
            query,
            limit,
        } => {
            let hits = app.search_messages(&account, &query, usize::from(limit))?;
            print_search_hits(&hits);
        }
        StorageCommand::Delete { account, id } => {
            if app.delete_message(&account, &id)? {
                println!(
                    "Deleted message {} in account {}.",
                    single_line(&id),
                    single_line(&account)
                );
            } else {
                return Err(message_not_found(&account, &id));
            }
        }
        StorageCommand::Migrate { .. } => {
            return Err(invalid_input(
                "migration must run before application startup",
            ));
        }
        StorageCommand::Key { .. } => {
            return Err(invalid_input(
                "key commands must run before application startup",
            ));
        }
    }

    Ok(())
}

fn read_new_message() -> Result<NewMessage, Box<dyn Error>> {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;
    let message: NewMessageInput = serde_json::from_str(&input).map_err(|error| {
        invalid_input(format!(
            "invalid message JSON at line {}, column {}",
            error.line(),
            error.column()
        ))
    })?;

    for (label, value) in [
        ("id", message.id.as_str()),
        ("account_id", message.account_id.as_str()),
        ("folder", message.folder.as_str()),
        ("received_at", message.received_at.as_str()),
    ] {
        if value.is_empty() {
            return Err(invalid_input(format!("message {label} must not be empty")));
        }
    }

    Ok(NewMessage {
        id: message.id,
        account_id: message.account_id,
        folder: message.folder,
        remote_uid: message.remote_uid,
        subject: message.subject,
        sender: message.sender,
        recipients: message.recipients,
        body: message.body,
        received_at: message.received_at,
        is_read: message.is_read,
    })
}

fn print_message(message: &StoredMessage) {
    println!("Id: {}", single_line(&message.id));
    println!("Account: {}", single_line(&message.account_id));
    println!("Folder: {}", single_line(&message.folder));
    println!(
        "Remote UID: {}",
        message
            .remote_uid
            .as_deref()
            .map(single_line)
            .unwrap_or_else(|| "none".to_owned())
    );
    println!("Subject: {}", single_line(&message.subject));
    println!("From: {}", single_line(&message.sender));
    println!("To: {}", single_line(&message.recipients));
    println!("Received: {}", single_line(&message.received_at));
    println!("Read: {}", if message.is_read { "yes" } else { "no" });
    println!("Starred: {}", if message.is_starred { "yes" } else { "no" });
    println!("Created: {}", single_line(&message.created_at));
    println!("Body:");
    println!("{}", safe_body(&message.body));
}

fn print_mailbox_page(page: &MailboxPage) {
    if page.messages.is_empty() {
        println!("No messages found.");
    } else {
        for message in &page.messages {
            println!(
                "{}  {}  {}  {}  {}",
                single_line(&message.received_at),
                single_line(&message.id),
                if message.is_read { "read" } else { "unread" },
                single_line(&message.sender),
                single_line(&message.subject)
            );
        }
    }

    if let Some(cursor) = &page.next_cursor {
        println!(
            "Next cursor: --cursor-received-at {} --cursor-id {}",
            shell_argument(&cursor.received_at),
            shell_argument(&cursor.id)
        );
    }
}

fn print_search_hits(hits: &[SearchHit]) {
    if hits.is_empty() {
        println!("No messages found.");
        return;
    }

    for hit in hits {
        println!(
            "{}  {}  {}  {}",
            single_line(&hit.id),
            single_line(&hit.folder),
            single_line(&hit.received_at),
            single_line(&hit.subject)
        );
        println!("  {}", single_line(&hit.snippet));
    }
}

fn single_line(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\n' | '\r' | '\t' => output.push(' '),
            character if character.is_control() || is_bidi_control(character) => {
                output.extend(character.escape_default());
            }
            character => output.push(character),
        }
    }
    output
}

fn safe_body(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\n' | '\t' => output.push(character),
            character if character.is_control() || is_bidi_control(character) => {
                output.extend(character.escape_default());
            }
            character => output.push(character),
        }
    }
    output
}

fn is_bidi_control(character: char) -> bool {
    matches!(
        character,
        '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

fn shell_argument(value: &str) -> String {
    let sanitized = single_line(value);
    let safe = !sanitized.is_empty()
        && sanitized.chars().all(|character| {
            character.is_ascii_alphanumeric()
                || matches!(
                    character,
                    '-' | '_' | '.' | '/' | ':' | '@' | '+' | ',' | '='
                )
        });
    if safe {
        return sanitized;
    }

    let mut quoted = String::with_capacity(sanitized.len() + 2);
    quoted.push('\'');
    for character in sanitized.chars() {
        if character == '\'' {
            quoted.push_str("'\\''");
        } else {
            quoted.push(character);
        }
    }
    quoted.push('\'');
    quoted
}

fn invalid_input(message: impl Into<String>) -> Box<dyn Error> {
    Box::new(io::Error::new(io::ErrorKind::InvalidInput, message.into()))
}

fn message_not_found(account: &str, id: &str) -> Box<dyn Error> {
    invalid_input(format!(
        "message {} was not found in account {}",
        single_line(id),
        single_line(account)
    ))
}

fn format_list(items: &[&str]) -> String {
    if items.is_empty() {
        "none".to_owned()
    } else {
        items.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::{SecretKeyAction, handle_secret_key, trim_secret_line};
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    #[test]
    fn secret_line_trims_only_line_endings() {
        assert_eq!(trim_secret_line("secret phrase\r\n"), "secret phrase");
        assert_eq!(trim_secret_line("secret phrase"), "secret phrase");
    }

    #[test]
    fn hidden_secret_input_handles_editing_and_cancel_keys() {
        let mut line = String::new();
        for character in "pass".chars() {
            assert_eq!(
                handle_secret_key(
                    &mut line,
                    KeyEvent::new(KeyCode::Char(character), KeyModifiers::NONE)
                ),
                SecretKeyAction::Continue
            );
        }
        assert_eq!(
            handle_secret_key(
                &mut line,
                KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE)
            ),
            SecretKeyAction::Continue
        );
        assert_eq!(line, "pas");
        assert_eq!(
            handle_secret_key(&mut line, KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)),
            SecretKeyAction::Submit
        );
        assert_eq!(
            handle_secret_key(
                &mut line,
                KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)
            ),
            SecretKeyAction::Cancel
        );
    }
}
