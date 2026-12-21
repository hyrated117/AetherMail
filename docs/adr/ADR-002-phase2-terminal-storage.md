# ADR-002: Phase 2 Terminal Interface, Local Storage and Search

- Status: Implemented for Phase 2
- Date: 2026-12-18
- Scope: AetherMail AI Phase 2
- Related: [ADR-001](ADR-001-foundation.md)

## Context

Phase 1 provided the secure foundation: a workspace, pure reducer, policy and audit, keymap validation, localisation and a synchronous `rusqlite` message repository with FTS5. Phase 2 needs a working keyboard-driven terminal application with persistent local data, FTS5 search, local drafts, preferences and safe mode. Phase 1 controls must stay in place. Real mail access, sending, encryption, AI and plugins stay out of scope.

## Decision

1. **Keep both storage drivers on one file.** Keep the Phase 1 synchronous `rusqlite::Database` and add an async `SqliteStore` using SQLx with Tokio on the same `aethermail.sqlite` file. Align `rusqlite` to `0.40` so both crates share one `libsqlite3-sys` version and avoid duplicate SQLite links.
2. **Enforce the policy and audit guard in core for async calls.** Add `App` async methods in `crates/core/src/storage.rs`. Every call checks `mail.sync` and appends an audit event before using SQLx. Audit details include operation, account id, message or draft id, folder and limit, but never content, subjects, recipients or search queries.
3. **Use versioned SQL migrations.** Add migration 2 for `accounts`, `folders`, `drafts`, `preferences`, `attachments_metadata` and `messages.is_starred`. Foreign keys are on, WAL mode is used, the SQLx pool has one connection and a five second busy timeout, and `PRAGMA user_version` is checked before use. Existing schema triggers keep the FTS5 index in sync.
4. **Bound all list and search results.** Async lists and search are capped at 100 rows. The TUI loads at most 100 message summaries and at most 50 search results.
5. **Treat search text as literal terms.** Convert user text to quoted FTS5 terms joined with `AND`, bind it as a parameter and ignore terms with no letters or digits. Bad operators then behave as literal text instead of syntax errors.
6. **Keep the reducer pure and side effects in the app dispatcher.** Extend `AppState`, `Action` and `AppError` for Phase 2. UI components render from state only. The TUI `Session` in `crates/app/src/tui.rs` dispatches keys to reducers and async core methods.
7. **Use Ratatui and Crossterm with a guarded lifecycle.** Enter raw mode and alternate screen through a drop guard. Poll every 100 ms and redraw only when state or size changes. Handle text-entry modes directly so typing is not intercepted as navigation. Do not call `Terminal::clear`, because it sends a cursor-position query that fails on terminals that do not answer it.
8. **Render untrusted text through one safe renderer.** Escape control and bidirectional characters, bound body text and wrap to the render area. Show attachment metadata only.
9. **Keep safe mode a read-only recovery mode.** In safe mode the TUI shows an empty state, does not open the database, ignores stored preferences, shows safe-mode and storage-disabled indicators and denies write or search actions with a clear message.
10. **Keep localisation behind the translator.** UI labels and messages use localisation keys. English is the default; full translations and RTL layout remain future work.

## Consequences

- The app has both synchronous and asynchronous storage APIs with the same policy gate and one database file.
- The database stays plaintext. Encryption is still required before real mail data.
- FTS5 search supports local Unicode-aware word search, but not phrase syntax, filters or pagination beyond the result cap.
- Snapshot tests lock in layouts and must be reviewed before updating. They run with `UPDATE_SNAPSHOTS=1` only for deliberate changes.
- The terminal UI is tested with TestBackend and session tests, and checked manually on Linux with a pseudo-terminal. macOS and Windows terminal behaviour is not verified yet.
- New documentation covers [storage](../storage.md), [search](../search.md) and the [terminal interface](../terminal-ui.md).
