# Local Storage

Status: Phase 2 implementation. The local database is plaintext SQLite. It is not encrypted. Do not store real mail in it.

## Location

AetherMail stores its files in one application data directory:

- Linux: `$XDG_DATA_HOME/aethermail`, or `$HOME/.local/share/aethermail`.
- macOS: `$HOME/Library/Application Support/aethermail`.
- Windows: `%LOCALAPPDATA%\aethermail`, or `%APPDATA%\aethermail`.

Set `AETHERMAIL_DATA_DIR` to override the directory. Tests use temporary directories and never write to the source repository.

Files in the directory:

- `aethermail.sqlite`: main database file.
- `aethermail.sqlite-wal`, `aethermail.sqlite-shm`, `aethermail.sqlite-journal`: SQLite sidecar files.
- `audit.jsonl`: append-only local audit log.

On Unix (Linux and macOS), the database and sidecar files are checked and set to mode `0600` before use. Symbolic links and non-regular files are rejected. On Windows these mode calls are no-ops; the directory access control list applies. This protects file permissions only; it does not encrypt content. Platform path rules have unit tests for Linux, macOS and Windows, but the app has only been run on Linux.

## Layers

- `aethermail-storage` owns SQLite access. It uses `rusqlite` for the Phase 1 synchronous repository and `sqlx` with Tokio for Phase 2 asynchronous repositories. Both use the same `aethermail.sqlite` file.
- `aethermail-core` is the only crate that depends on `aethermail-storage`. A workspace test enforces this boundary.
- `aethermail-app` calls storage only through `App` async methods. Every async method calls `authorize_phase2`: it checks the `mail.sync` capability in the policy engine and appends an audit event before it touches SQL.
- Safe mode denies `mail.sync`. The TUI then shows an empty state and never opens the database.

## SQLx connection settings

`SqliteStore` creates a lazy pool with one connection and these settings:

- `PRAGMA foreign_keys = ON`.
- WAL journal mode.
- Five second busy timeout.
- Schema check on first use: `PRAGMA user_version` must equal the latest migration version. Older or newer schemas return `SchemaMismatch` or `SchemaTooNew`.

The database file is never deleted or replaced automatically. A missing file is created and migrated on startup. A corrupt file, invalid path, permission error or migration failure stops startup with an explicit error. There is no automatic recovery that destroys user data.

## Migrations

Migrations are ordered SQL files in `crates/storage/migrations/` and are applied in a transaction. `PRAGMA user_version` records the schema version.

Version 1 (Phase 1):

- `messages`: message rows with account, folder, headers, plain-text body, received time, read flag and timestamps.
- `messages_fts`: FTS5 external-content index over `subject`, `sender`, `recipients`, `body`, with insert, update and delete triggers.
- Index on `(account_id, folder, received_at DESC)`.

Version 2 (Phase 2, `0002_phase2_terminal.sql`):

- `accounts`: local account id, display name and address. No passwords or tokens.
- `folders`: account id and folder name, with foreign key to `accounts`.
- `drafts`: local drafts with recipient, subject, body and timestamps, plus an account index.
- `preferences`: key/value table for selected folder, locale, theme, last view and selected account.
- `attachments_metadata`: filename, declared content type and size, with foreign key to `messages`. Metadata only.
- `messages.is_starred`: new checked integer column with default 0.

Foreign keys are enabled on every connection. Drafts and attachments reference accounts or messages. Attachments are deleted with their message.

## Transactions and bounds

Related writes use transactions:

- Saving a draft is one upsert transaction.
- Saving preferences writes all keys in one transaction.
- Moving a message updates the row in a transaction.
- Seeding demo data runs in one transaction and inserts only missing demo rows. It never overwrites existing rows.
- Saving a draft or deleting it uses parameterised SQL. No user text is concatenated into SQL.

Message and draft lists are bounded. `list_messages` and `list_drafts` return at most 100 rows. Message detail reads one row and its attachments. The TUI loads at most 100 message summaries for the open folder.

## Demo data

`aethermail --demo` calls the demo seeder before the mailbox loads. It creates the `demo-account` row, default folders and five fictional messages (`demo-msg-001` to `demo-msg-005`) only when their ids are absent. All addresses use `.invalid`. Running the command again does not duplicate or overwrite rows.

Demo data stays in the same local database as other accounts but uses a different account id. It is not connected to any network service.

## Errors and recovery

Possible startup storage failures:

- Invalid path or non-regular file: startup returns a storage error and does not modify the path.
- Missing file: created and migrated.
- Schema mismatch or newer schema: the async store refuses to open and reports a schema error. Do not downgrade or delete the file unless you have a backup.
- Migration failure: the migration transaction rolls back. Startup stops.
- Database lock: SQLx waits up to five seconds, then returns an error. Close other processes that use the file and retry.
- Disk full or permission error: the write fails and returns an error. Free disk space or fix permissions, then retry.
- Corrupt database: SQLite returns an error. Keep the file for diagnosis. If you choose to replace it, move the file to a backup path yourself and start again. The application does not replace it for you.

To recover from bad preferences or configuration, start with `aethermail --safe-mode`. Safe mode ignores stored preferences, custom configuration and custom keybindings, and it does not open the database.

## Encryption limitation

Encrypted storage is **not implemented**. SQLite writes plaintext content and metadata to disk. Anyone with file access and the same user permissions can read it. Do not store real mail, credentials or private data. Transport encryption, OAuth, PGP and attachment sandboxing also do not exist.

## Tests

```sh
cargo test -p aethermail-storage
cargo test -p aethermail-core --test phase2
cargo test -p aethermail-storage --test performance -- --nocapture
```

Storage tests use temporary databases and cover migrations, foreign keys, draft and preference persistence, restart, transaction rollback, indexing, injection resistance, invalid paths and the policy/audit guard.

## Measured smoke values

One local debug run of the performance measurement test with 200 messages reported:

- Insert 200 messages: about 55 ms total, about 0.28 ms each.
- First FTS5 search (opens the SQLx pool): about 3.2 ms.
- 100 bounded FTS5 searches (limit 50): about 183 ms total, about 1.8 ms each.
- 100 bounded folder lists (limit 100): about 103 ms total, about 1.0 ms each.

These are single debug-build smoke values on a temporary database. They are not guarantees or production benchmarks.
