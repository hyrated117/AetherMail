# Architecture

## Shared Rust core strategy

All clients use one shared Rust core. Policy, audit, permissions, domain models, reducer logic and local storage boundaries live in the Rust workspace. Clients request actions; they do not decide whether an action is allowed. This prevents security shortcuts per platform and keeps behaviour consistent across terminal, desktop, mobile and web.

Dependency direction:

- `aethermail-app`: CLI parsing, startup bootstrap, terminal lifecycle, keyboard dispatch and async session orchestration. Depends on core, security, keymap, mail, ui, localization, Ratatui, Crossterm and Tokio.
- `aethermail-core`: domain models, pure reducer, validated configuration, user preferences, palette metadata and the policy/audit storage guard for synchronous and asynchronous storage. Depends on security, storage and localization. It has no terminal or UI dependency.
- `aethermail-security`: capabilities, permissions, policy engine, audit service, secret-store contract, prompt-firewall interface, attachment-policy interface and redaction.
- `aethermail-keymap`: parsed key strokes, key sequences, scope inheritance, trie validation and lookup.
- `aethermail-ui`: pure rendering with Ratatui and testable view components. Depends on core and localization. It never runs SQL or async side effects.
- `aethermail-storage`: local SQLite storage, migrations, FTS5 search and message, draft, folder and preference repositories. Uses `rusqlite` for the synchronous Phase 1 repository and `sqlx` for asynchronous Phase 2 access on the same encrypted SQLCipher file. Only core may depend on it directly.
- `aethermail-mail`: mailbox provider interface and deterministic fictional mock mailbox.
- `aethermail-ai`: AI provider interface and always-disabled provider. No provider adapter exists.
- `aethermail-localization`: locale parsing, English messages, English fallback and layout direction metadata.

There are no circular dependencies and no microservices. A workspace test enforces that only `aethermail-core` depends on `aethermail-storage`.

## Boundaries

- The Rust core holds shared logic and rendering-independent state. `aethermail-ui` depends only on core types and localization.
- State changes go through `reduce(state, action)`. The reducer is deterministic and has no network, database, filesystem or terminal access.
- Side effects run in the app dispatcher (`crates/app/src/tui.rs`) through async core methods. UI components never execute SQL.
- Policy decisions are explicit. Denied actions return errors.
- Safe mode denies every capability, ignores custom configuration and keybindings, does not open storage and shows an empty state.
- No network service starts. Demo and mock data are fixed and use `.invalid` addresses.
- Storage uses SQLCipher encryption with a key in the OS credential store. Normal startup never migrates plaintext automatically; `aethermail storage migrate` previews and `aethermail storage migrate --confirm` runs the explicit verified migration under the `mail.sync` guard. Safe mode does not read the key or open storage. The audit log remains plaintext.
- Untrusted mail text is escaped by `aethermail-ui::safe_text` before display. Private values use redaction wrappers and never appear in structured diagnostic fields.

## Terminal application flow

1. Startup loads configuration and keybindings, initializes structured logging and starts the core app. In standard mode the core app opens the audit log, opens the encrypted SQLite store and applies schema migrations if needed. Plaintext stores fail closed until explicit migration. The migration command does not start the app core; it uses the core migration API directly.
2. `tui::run` creates a `Session` and loads preferences, optional demo data, the active account, folders and the current folder through core async methods.
3. `Session::initialize` logs one non-sensitive `session_ready` event with duration and counts. It does not log mail content.
4. The terminal guard enables raw mode and enters the alternate screen. The event loop polls every 100 ms and redraws only when dirty.
5. Normal-mode keys resolve through `aethermail-keymap`. Compose, Search and Palette handle text input directly.
6. The dispatcher maps actions to pure reducer actions or async core storage calls. Search, message open, compose save, draft discard, archive, delete and flags use the core guard.
7. On quit or recoverable error the guard restores raw mode, leaves the alternate screen and shows the cursor.

## Storage layers and migration

- Phase 1 synchronous access: `Database` and `MessageRepository` via `rusqlite`.
- Phase 2 asynchronous access: `SqliteStore` via SQLx with one connection, WAL mode, foreign keys, busy timeout and schema version check.
- Both use `aethermail.sqlite`. Migration 2 extends the schema with accounts, folders, drafts, preferences, attachment metadata and `messages.is_starred`. Plaintext migration copies schema version 1 or 2 into the encrypted schema and verifies the result.
- Normal sessions hold a shared `storage.lock`; plaintext migration holds an exclusive lock for the copy and swap.
- Each list and search query is bounded. Related writes use transactions. Parameterised SQL is used everywhere.
- See [storage.md](storage.md) and [search.md](search.md).

## Future platform targets

- Terminal: implemented in Phase 2 with Ratatui and Crossterm.
- Desktop: Tauri. Not implemented.
- Mobile: Flutter. Not implemented.
- Web: Next.js. Not implemented.

Desktop, mobile and web clients will remain thin interfaces over the core. A web client cannot use IMAP or SMTP directly and will need a future server-side or WASM-safe boundary design.

The earlier layer freeze remains in [docs/architecture/overview.md](architecture/overview.md) for historical context.
