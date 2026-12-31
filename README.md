# AetherMail AI

Secure, AI-assisted, multilingual, cross-platform email built around a local-first Rust core. Licensed under Apache-2.0.

> **Status: Phase 2 terminal interface, local storage and search.** A keyboard-driven terminal application runs locally with SQLite persistence, SQLite FTS5 search, local drafts and preferences. It uses fictional demo data or local mock messages only. It does **not** read or send real mail. OAuth, IMAP/SMTP, AI providers, PGP, plugins, attachment opening, mail sync and attachment sandboxing are not implemented. Local storage uses SQLCipher encryption with a key in the operating-system credential store. Existing plaintext databases are not migrated automatically; run `aethermail storage migrate` for a preview and `aethermail storage migrate --confirm` to encrypt them. Read the key handling and limits in [docs/storage.md](docs/storage.md).

## Mission

AetherMail AI aims to be a trusted, privacy-conscious, accessible and reliable email platform. It is local-first: the Rust core owns shared logic, local data and security decisions. It is AI-assisted only after explicit policy, consent and safety controls exist. It is open source under Apache-2.0, and contributors keep their copyright under the DCO.

## Installation

Prerequisites:

- Rust stable (edition 2024, minimum Rust 1.94) with `cargo`, `rustfmt` and `clippy`.
- Linux, macOS or Windows.
- No mail account, credential or network connection is needed.

```sh
cargo build --workspace
```

The binary is `target/debug/aethermail` (or `cargo run -p aethermail-app -- <args>`).

## Running AetherMail

```sh
# Open the terminal interface with the local account.
cargo run -p aethermail-app --

# Demo mode: seed missing fictional demo messages, then open the demo account.
cargo run -p aethermail-app -- --demo

# Safe mode: recovery mode with empty state and storage disabled.
cargo run -p aethermail-app -- --safe-mode

# Existing Phase 1 CLI commands still work.
cargo run -p aethermail-app -- --help
cargo run -p aethermail-app -- status
cargo run -p aethermail-app -- policy
cargo run -p aethermail-app -- audit
cargo run -p aethermail-app -- mock-mailbox
```

A terminal at least 56 columns wide supports the compact two-pane layout. At 96 columns or more the three-pane layout shows Folders, Messages and Message. Below 56 columns one focused pane is shown. Resize events redraw the layout.

## Demo mode

`--demo` creates the `demo-account` row, default folders and five fictional messages only when they are missing: CEO Update, Security Alert, Meeting Notes, Invoice Reminder and Release Checklist. All addresses use `.invalid`. It never overwrites existing rows and makes no network request.

## Keyboard shortcuts

| Key | Action |
| --- | --- |
| `j` / `k` | Move down / up |
| `Enter` | Open selected message, draft or folder |
| `h` | Back |
| `Tab` / `Shift+Tab` | Next / previous pane |
| `/` | Search |
| `Ctrl+P` | Command palette |
| `?` | Help overlay |
| `c` | New local draft |
| `r` | Reply draft when a message is open |
| `a` | Archive selected message locally |
| `d` | Delete locally; press `y` to confirm or `n` to cancel |
| `u` | Toggle unread |
| `*` | Toggle star |
| `g i`, `g s`, `g d`, `g a` | Switch to Inbox, Sent, Drafts, Archive |
| `Ctrl+S` (compose) | Save draft locally |
| `Ctrl+U` (search) | Clear query |
| `PageUp` / `PageDown` (viewer) | Scroll the message body |
| `q` | Quit and save preferences |
| `Ctrl+C` or `Ctrl+Alt+Esc` | Quit immediately |

In Compose, Search and Command Palette screens, letters are text input and are not treated as shortcuts. See [docs/terminal-ui.md](docs/terminal-ui.md) for full mode-specific keys.

## Search

Press `/`, type a query and press `Enter`. Search uses SQLite FTS5 over subject, sender, recipients and body. It works offline. Each term is treated as literal text and joined with `AND`, so FTS5 operators do not cause syntax errors. Results are capped and scoped to the active account. `Up`/`Down` selects a result and `Enter` opens it. `Esc` returns to Inbox.

See [docs/search.md](docs/search.md) for the index design, limits and safety tests.

## Local draft saving

Press `c` to compose. Enter a recipient, subject and plain-text body. Press `Ctrl+S` to save. The status bar shows "Draft saved locally. No message was sent." Open Drafts with `g d` and press `Enter` to reopen a saved draft. Leaving a dirty draft asks before discarding. Drafts are saved in SQLite; nothing is sent.

## Database location and limitations

The application data directory is:

- Linux: `$XDG_DATA_HOME/aethermail` or `$HOME/.local/share/aethermail`.
- macOS: `$HOME/Library/Application Support/aethermail`.
- Windows: `%LOCALAPPDATA%\aethermail` or `%APPDATA%\aethermail`.

Set `AETHERMAIL_DATA_DIR` to override it. The database file is `aethermail.sqlite`. The application never writes the database into the source repository.

Limitations:

- **Encrypted local storage needs the OS credential store.** SQLCipher encrypts the database and FTS5 index. The key is held in macOS Keychain, Windows Credential Manager or Linux Secret Service. Headless Linux without Secret Service fails closed. Existing plaintext databases are rejected at startup and are left unchanged. Use `aethermail storage migrate` to preview counts and `aethermail storage migrate --confirm` to encrypt the known schema versions 1 and 2. Migration warns that the key is held only in the OS credential store and that deleting old files does not guarantee physical erasure. Lost keys cannot be recovered unless you have a backup. The CLI can write a passphrase-encrypted backup file, check a phrase or file against the active key, restore the key from a recovery phrase or backup file, and rotate the key with a verified temp-file swap. Plaintext recovery phrase output is disabled; use `backup-file` to make a backup. Recovery phrases and backup passphrases are read from standard input, not command-line arguments. Rotation needs `--confirm` and warns that old recovery phrases and backup files stop working. Recovery commands work in safe mode because they do not open storage; backup, check, rotation and migration stay blocked. These key commands and confirmed plaintext migration passed Linux tests and native macOS (ARM64 and x86_64) Keychain and Windows Credential Manager CI checks (runs 51017968280 and 51053316458), including process-crash recovery. Release app builds passed on macOS and Windows in run 51053316458. The audit log is not encrypted. Do not use real mailbox data yet.
- No passwords, OAuth tokens or refresh tokens are stored.
- The local audit log records storage operations and denials, not message content, subjects, recipients, account identifiers or search queries.
- Attachments are metadata only: filename, declared content type and size. They are never opened or executed.
- Database write and search lists are bounded. There is no real mail sync.

See [docs/storage.md](docs/storage.md) for schema, migrations, error handling and recovery.

## Safe-mode recovery

Start with `--safe-mode` if configuration, keybindings or preferences are damaged, or if storage fails. Safe mode:

- denies every capability and disables storage,
- ignores custom configuration, keybindings and stored preferences,
- forces factory defaults,
- shows an empty state with "Safe mode" and "Storage disabled" in the status bar,
- never creates or opens the database.

## Key backup, recovery and rotation

```sh
aethermail storage key backup-file --output key.bin
aethermail storage key check-phrase
aethermail storage key check-file --input key.bin
aethermail storage key recover-phrase
aethermail storage key recover-file --input key.bin
aethermail storage key rotate
aethermail storage key rotate --confirm
```

`backup-phrase` does not print the database key. It checks policy and prints a fixed message that plaintext recovery phrase output is disabled. Use `backup-file` to make a backup. Existing recovery phrases still work with `check-phrase` and `recover-phrase`.

Commands that need a recovery phrase or backup passphrase read it from standard input, not command-line arguments. This keeps the secret out of shell history and process lists. When standard input is a terminal, the command prompts on standard error and turns off terminal echo while it reads the secret. To pipe the value, for example:

```sh
printf '%s\n' "$PASSPHRASE" | aethermail storage key backup-file --output key.bin
```

`rotate` without `--confirm` shows a warning and changes nothing. Rotation replaces the database key, so old recovery phrases and backup files stop working. Make a new backup after rotation. Rotation keeps the old database and a pending credential-store entry until the new key is saved; if it stops, the next run completes or rolls it back. Recovery holds the exclusive `storage.lock` while it checks that the recovered key opens the active database read-only and replaces the credential-store entry; a wrong key fails with `recovered key does not match the active database`, and a held lock fails with `storage is in use`. `check-phrase` and `check-file` compare a backup with the active key and change nothing. Invalid check input fails with a fixed error: `recovery phrase is invalid`, `backup file is invalid`, `backup passphrase is invalid` or `backup file operation failed`. Recovery works in safe mode; backup, check, rotation and migration are blocked there. See [docs/storage.md](docs/storage.md).

## Testing

```sh
cargo fmt --all -- --check
cargo build --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --all-targets --locked
cargo test -p aethermail-storage --test performance -- --nocapture
```

`cargo test --workspace --all-targets --locked` runs unit tests, database integration tests, async storage guard tests, session tests, UI snapshot tests and security tests. Tests use temporary databases and need no network or real account.

Snapshots live in `crates/ui/tests/snapshots/`. To update snapshots after a deliberate UI change, review the diff, then run `UPDATE_SNAPSHOTS=1 cargo test -p aethermail-ui --test snapshots` and review the changed files.

## Troubleshooting

- **"Storage unavailable" or a storage error at startup:** check `AETHERMAIL_DATA_DIR` and file permissions. Ensure the database path is a regular file, not a directory or symbolic link. Ensure disk space is free.
- **Database lock:** close other processes using the same database and retry. The SQLx connection waits five seconds.
- **Schema mismatch:** the database version does not match the application. Keep the file and use a matching version. The application does not delete or replace it.
- **Bad display or artifacts:** resize the terminal or press `Ctrl+C` to quit and restore the terminal. For damaged config or preferences use `--safe-mode`.
- **Preferences look wrong:** safe mode ignores them. Start normally, switch folder, and quit to write fresh valid preferences. Invalid stored values fall back to defaults.
- **No demo messages:** run with `--demo`. Seeding never overwrites existing rows and only adds missing demo ids.
- **Search returns nothing:** press `/`, enter a word or words with letters or digits and press `Enter`. Punctuation-only queries return no results.

## Current implementation status

**Implemented and tested in Phase 2:**

- Ratatui and Crossterm terminal application with three-pane, two-pane and single-pane layouts, resize support, guarded terminal lifecycle, status bar, notifications and safe mode.
- Keyboard navigation through the Phase 1 keymap engine, including prefix bindings, mode-scoped keys, help overlay, searchable command palette and reserved recovery keys.
- Components: FolderPane, MessageList, MessageViewer, StatusBar, CommandPalette, HelpOverlay, SearchView and ComposeView.
- SQLite migrations version 2: accounts, folders, drafts, preferences, attachments metadata and starred flag, with foreign keys, WAL and transactions.
- SQLCipher page encryption for the database, FTS5 index and sidecars, with a random 256-bit key in the OS credential store and a `storage.key-id` identifier file. Safe mode does not read the key or open storage.
- Key backup, recovery and rotation through `aethermail storage key` CLI commands: write or read a passphrase-encrypted backup file, check a phrase or file against the active key, recover from a phrase or file in safe mode by checking the key against the active database read-only, and rotate the key with a crash-safe verified temp-file swap after `--confirm`. Plaintext recovery phrase output is disabled. Verified on Linux and by native macOS (ARM64 and x86_64) and Windows (x86_64) CI checks (runs 51017968280 and 51053316458), including safe-mode file recovery, process-crash rotation recovery and release app builds.
- Async SQLx repositories behind the core policy and audit guard, with privacy-safe audit details.
- Demo mode `aethermail --demo` with deterministic fictional data that is never overwritten.
- SQLite FTS5 search over subject, sender, recipients and body, with literal term handling, bounds, snippets, index triggers and injection resistance.
- Local draft create, edit, save, reopen and discard with confirmation. No sending exists.
- Preference persistence for folder, locale, theme, last view and account, with safe defaults for invalid values.
- Safe text rendering for untrusted mail and attachment metadata, with size bounds and scrolling.
- Localisation keys for the terminal interface in English.
- TestBackend snapshots and rendering security tests, reducer tests, storage and search integration tests, async guard tests and TUI session tests.
- Documentation and CI steps for format, lint, build and all workspace test targets, including database integration and UI snapshot tests.

**Scaffolded / interface only:**

- AI crate provider interfaces with an always-disabled provider.
- Prompt firewall baseline interface; not a complete prompt-injection defence.
- Attachment policy metadata check only; no sandbox, download or preview.
- Arabic RTL metadata exists; full RTL layout is not implemented.
- Two themes exist (`default` and `high-contrast`) and are selected from configuration or stored preferences; there is no theme picker in the TUI. Other theme values fall back to `default`.

**Not implemented:**

- Real account login, OAuth/PKCE, token rotation, IMAP, SMTP, mail sync and sending.
- Automatic plaintext migration, PGP, attachment sandboxing, plugin loading, AI calls, telemetry, HTML mail or remote images.
- Desktop, mobile or web clients.
- Full translations and accessibility verification.

## Security philosophy

- Secure by default: AI, plugins, telemetry, remote images, HTML mail and attachment auto-open are off in policy.
- Every storage call goes through the core policy and audit guard.
- Safe mode denies every capability and does not open storage.
- Email content is untrusted: plain text only, with escaped control and bidi control characters.
- Never log message content, subjects, addresses, search queries, drafts, passwords or tokens.
- No custom cryptography. SQLCipher uses SQLCipher Community Edition with bundled OpenSSL; the key stays in the OS credential store and never goes into SQL, logs or audit details. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
- No control is complete until it is implemented and tested. See [docs/security/controls.md](docs/security/controls.md).

## Repository architecture

```text
Cargo.toml, Cargo.lock, rust-toolchain.toml
crates/
  app/           CLI, terminal lifecycle, key dispatch, async session orchestration
  core/          domain models, reducer, configuration, preferences, palette, policy/audit storage guard
  security/      policy, permissions, audit, prompt firewall, attachment policy, redaction
  keymap/        parsed key strokes, trie validation and mode-scoped bindings
  ui/            Ratatui components, safe text rendering, themes and localized view models
  storage/       SQLite migrations, rusqlite and SQLx repositories, FTS5 search
  mail/          mailbox interface and deterministic mock mailbox
  ai/            AI provider interface only; no provider
  localization/  locale identifiers, English messages and fallback
configs/         default.toml and keybindings.toml
docs/            architecture, storage, search, terminal UI, threat model, roadmap, ADRs, security controls
tests/           cross-layer tests where needed (current tests live with their crates)
.github/         CI workflows, Dependabot and pull request template
```

Dependency direction: `app -> core/security/keymap/mail/ui/localization`; `core -> security/storage/localization`; `mail` and `ui` use core/localization; only `aethermail-core` depends directly on `aethermail-storage`, enforced by a workspace test. See [docs/architecture.md](docs/architecture.md), [ADR-001](docs/adr/ADR-001-foundation.md) and [ADR-002](docs/adr/ADR-002-phase2-terminal-storage.md).

## Contribution information

Contributions use the Developer Certificate of Origin (DCO). Sign off every commit with `git commit -s`. There is no CLA; contributors keep copyright in their contributions. Read [CONTRIBUTING.md](CONTRIBUTING.md), [GOVERNANCE.md](GOVERNANCE.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) and [SECURITY.md](SECURITY.md).

## Roadmap

Phase 1 delivered the secure foundation. Phase 2 adds the terminal interface, local storage and search. Later phases add encrypted local storage before real mail access, sync and mail providers, AI safety controls, attachment sandboxing and desktop, mobile and web clients. See [ROADMAP.md](ROADMAP.md) and [docs/roadmap.md](docs/roadmap.md).

## Honest limitations

- The application is **not production-ready**.
- No real email account, network transport, OAuth, token rotation, plugin loader or AI provider exists.
- Local storage is encrypted, has explicit plaintext migration, and has CLI key backup, recovery and rotation verified on Linux and by native macOS (ARM64 and x86_64) and Windows (x86_64) CI checks, including process-crash recovery and release app builds (run 51053316458). Transport encryption, PGP and end-to-end encryption do not exist. Do not store real mail.
- Terminal UI visual layout and keyboard flows were checked with TestBackend snapshots, session tests and Linux pseudo-terminal runs only. Platform path rules and BackTab/release key handling have unit tests. CI runs 51017968280 and 51053316458 ran formatting, lint, build and tests on macOS (ARM64 and x86_64) and Windows, and run 51053316458 built the release app on macOS and Windows, but real terminal runs on macOS and Windows are still needed. See [docs/terminal-ui.md](docs/terminal-ui.md).
- Full RTL layout, accessibility verification and translations beyond English are not implemented.
- Attachment sandboxing, malware scanning and HTML email rendering are not implemented.
- The prompt firewall baseline is not a complete injection defence.
- The release workflow has run only in manual `dry-run` mode (run 52049558480); no test tag was created, no release was published, and public release signing, SBOM publication and release security scan are not verified. GitHub repository settings, including branch protection, the 12 required checks and CodeQL, are verified in the [CI and repository settings checklist](docs/ci-and-repository-settings-checklist.md#repository-settings). The workflow has a manual `dry-run` mode that runs checks, the security audit, SBOM generation and signing without publishing a release. See [how to start it](docs/ci-and-repository-settings-checklist.md#start-the-release-workflow-without-publishing).
- Basic storage latency was measured once on a temporary debug build; it is not a benchmark or guarantee.

## Licence and trademarks

Code is licensed under [Apache-2.0](LICENSE). See [NOTICE](NOTICE). The AetherMail AI name and logo are project trademarks and are not licensed under Apache-2.0; see [TRADEMARKS.md](TRADEMARKS.md).
