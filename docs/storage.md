# Local Storage

Status: Phase 2 implementation with encrypted local storage. The local database uses SQLCipher page encryption and a key in the operating-system credential store. Read the key handling and limits before you store any data.

## Location

AetherMail stores its files in one application data directory:

- Linux: `$XDG_DATA_HOME/aethermail`, or `$HOME/.local/share/aethermail`.
- macOS: `$HOME/Library/Application Support/aethermail`.
- Windows: `%LOCALAPPDATA%\aethermail`, or `%APPDATA%\aethermail`.

Set `AETHERMAIL_DATA_DIR` to override the directory. Tests use temporary directories and never write to the source repository.

Files in the directory:

- `aethermail.sqlite`: encrypted SQLCipher database file.
- `aethermail.sqlite-wal`, `aethermail.sqlite-shm`, `aethermail.sqlite-journal`: SQLite sidecar files. Database pages and WAL frames are encrypted. The `-shm` file is a transient WAL index with private permissions.
- `storage.key-id`: non-secret key identifier for this data directory.
- `storage.lock`: empty lock file for shared normal sessions and exclusive migration. The OS releases the lock when a process exits; the file stays in place.
- `audit.jsonl`: append-only local audit log. It is not encrypted.

On Unix (Linux and macOS), the database, sidecar, key identifier, lock and audit log files are checked and set to mode `0600` before use. Symbolic links and non-regular files are rejected. Audit log appends open with `O_NOFOLLOW` and set mode on the opened file descriptor, so a path swap cannot redirect writes or mode changes. On Windows these mode calls are no-ops; the directory access control list applies. File permissions are an extra layer; SQLCipher encrypts database content. Platform path rules have unit tests for Linux, macOS and Windows, but the app has only been run on Linux.

## Layers

- `aethermail-storage` owns SQLite access. It uses `rusqlite` for the Phase 1 synchronous repository and `sqlx` with Tokio for Phase 2 asynchronous repositories. Both use the same `aethermail.sqlite` file.
- `aethermail-core` is the only crate that depends on `aethermail-storage`. A workspace test enforces this boundary.
- `aethermail-app` calls storage only through `App` async methods. Every async method calls `authorize_phase2`: it checks the `mail.sync` capability in the policy engine and appends an audit event before it touches SQL.
- Safe mode denies `mail.sync`. The TUI then shows an empty state and never opens the database. Safe mode also does not read the key identifier, call the credential store or create key files.

## SQLCipher and SQLx connection settings

Every file connection requires a key and uses the bundled SQLCipher build (`rusqlite` feature `bundled-sqlcipher-vendored-openssl`, SQLCipher 4.20.0 community, OpenSSL 3.6.3). `SqliteStore` creates a lazy pool with one connection. Both `rusqlite` and SQLx connections apply:

- `PRAGMA cipher_log_level = NONE` before the key is set.
- `PRAGMA temp_store = MEMORY` so temporary sorts and FTS5 data stay in memory.
- Raw 256-bit key via `x'<64 hex>'` BLOB key syntax.
- `PRAGMA cipher_page_size = 4096`.
- `PRAGMA cipher_use_hmac = ON`.
- `PRAGMA cipher_plaintext_header_size = 0`.
- `PRAGMA cipher_hmac_algorithm = HMAC_SHA512`.
- `PRAGMA cipher_kdf_algorithm = PBKDF2_HMAC_SHA512`.
- `PRAGMA kdf_iter = 256000`.
- `PRAGMA foreign_keys = ON`.
- WAL journal mode and a five second busy timeout.

A new database is built in a sibling temporary file `<database>.open-tmp` and renamed after the schema is created. A missing or zero-byte database with a sidecar or temporary file is rejected unchanged. An existing plaintext SQLite file is rejected without changes during normal startup. Use the explicit migration command below to encrypt it. Normal sessions hold a shared `storage.lock`; migration holds an exclusive lock. Key identifier and credential-store key creation for a new store or plaintext migration also hold the exclusive `storage.lock`, so concurrent first starts or migrations cannot overwrite the same key. Startup never replaces or migrates a database automatically.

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

Storage errors use fixed text. They do not contain keys, ciphertext, message content, search terms, file paths, raw SQLite text or raw OS text, and they expose no error source. Possible startup storage failures:

- Invalid path or non-regular file: `storage path is invalid`; the path is not modified.
- Missing file: created and migrated with a new key and key identifier.
- Plaintext SQLite file: `local storage is plaintext; run 'aethermail storage migrate --confirm' to encrypt it`. The file is not changed by normal startup.
- Wrong key, tampered file or unsupported format: `storage is unreadable`. Startup does not say which cause applied and does not change the file.
- Missing key identifier for an existing database: `storage key identifier is missing for the encrypted database`. Startup does not create a new identifier.
- Missing key in the credential store: `database key is missing; restore the key or a backup`. Startup does not generate a replacement key.
- Invalid key or identifier format: a fixed key error. Startup does not replace either value.
- Credential store unavailable, denied or failed: a fixed operating-system credential store error. There is no key-file, passphrase or plaintext fallback.
- Schema mismatch or newer schema: a fixed schema error with only the two version numbers. Do not downgrade or delete the file unless you have a backup.
- Schema migration failure: the schema migration transaction rolls back and reports only the migration version. Startup stops.
- Migration command errors: `no plaintext database needs migration`, `plaintext storage is not valid for migration`, `storage migration needs recovery or has an unknown file state`, `storage migration did not complete; plaintext storage is still active`, or `encrypted storage is active, but plaintext cleanup failed; run migration again`. Each error uses fixed text with no paths or content.
- Key check command errors: `backup key does not match the active database key` when a checked phrase or file holds a different key. Invalid check input fails with a fixed error that exposes no secret, passphrase or path: `recovery phrase is invalid`, `backup file is invalid`, `backup passphrase is invalid` or `backup file operation failed`. A pending rotation blocks checks with `key rotation needs recovery`.
- Key recovery and rotation errors: a recovered key that does not open the active database fails with `recovered key does not match the active database` and does not replace the credential store entry. Interrupted rotation artifacts that cannot be repaired fail with `key rotation needs recovery`. Cleanup failure after the new key is saved fails with `key rotation is complete, but old database cleanup failed`; the next run finishes cleanup.
- Database lock: `storage is in use`. Close other processes that use the file and retry.
- Disk full or permission error: `storage file operation failed`. Free disk space or fix permissions, then retry.
- Corrupt database: `storage is unreadable`. Keep the file for diagnosis. The application does not replace it for you.

To recover from bad preferences, configuration or an unavailable credential store, start with `aethermail --safe-mode`. Safe mode ignores stored preferences, custom configuration and custom keybindings, and normal startup does not open the database or read the key. Recovery commands can run in safe mode because they restore the credential-store key; recovery takes the exclusive `storage.lock` and verifies the key by opening the active database read-only before it replaces the credential-store entry. Backup, check, rotation and migration commands remain blocked.

## Plaintext migration

Normal startup never migrates a plaintext database automatically. The explicit migration command is:

```sh
aethermail storage migrate
aethermail storage migrate --confirm
```

- `aethermail storage migrate` prints a dry-run preview: schema version, row counts, and message counts by account and folder. It warns that the key is held only in the OS credential store and that deleting files does not guarantee physical erasure. It does not read the key, create `storage.key-id`, take `storage.lock` or change the database.
- `aethermail storage migrate --confirm` is the explicit confirmation. It runs the same operation in standard mode under the `mail.sync` policy. Safe mode denies migration before any file or key access and records `storage_denied`.
- The command takes the exclusive `storage.lock`. Another open normal session holds a shared lock and causes a fixed `storage is in use` error.
- The plaintext source must be schema version 1 or 2 with the known table inventory. Unknown tables, views, triggers or columns fail closed without changes.
- The source must pass `PRAGMA integrity_check`, `PRAGMA foreign_key_check`, FTS5 integrity check and `PRAGMA wal_checkpoint(TRUNCATE)`.
- The migration builds `aethermail.sqlite.encrypt-tmp` with mode `0600` and a new or existing key, applies the current schema, and copies rows in one transaction through the known tables. FTS5 shadow tables are rebuilt by the existing message insert triggers, not copied by hand. It copies all columns, including `created_at`, `is_starred` for schema version 2, drafts, preferences and attachment metadata.
- A fresh keyed connection verifies cipher settings, SQLite integrity, FTS5 integrity, schema version, counts and ordered row values against the source before the swap.
- The swap renames the active plaintext file to `aethermail.sqlite.plaintext-old`, renames the temporary encrypted file to `aethermail.sqlite`, verifies the active encrypted file again, then deletes the old plaintext file and plaintext sidecars. Deletion does not guarantee physical erasure from backups, snapshots, SSDs or free space.
- On failure before the swap, the plaintext database stays active and the temporary encrypted file is removed. Key identifier and key may remain for a safe retry.
- Known interrupted states can be recovered: a temporary copy next to plaintext is removed and the migration retries; `plaintext-old` plus `encrypt-tmp` without an active file, or `plaintext-old` alone, restores the plaintext file and reports that migration did not complete; an encrypted active file plus `plaintext-old` is verified with the key and then the old file is deleted, or the plaintext file is restored if verification fails. Cleanup removes sidecar files before the old plaintext file, so an interrupted or failed cleanup leaves the old file for a retry. Any other file mix or symlinked artifact fails closed.
- Audit events are `migration_started`, `migration_completed` and `migration_failed` with fixed format, schema and count fields only. Message content, subjects, keys and full paths never go to the audit log.

## Encryption, key handling and limits

### What is encrypted

SQLCipher encrypts database pages, rollback journal pages and WAL frames. That covers messages, accounts, folders, drafts, preferences, attachment metadata, schema, indexes and FTS5 shadow tables. The default encrypted header is used (`cipher_plaintext_header_size = 0`), so the file does not contain the SQLite magic text. The transient `-shm` file does not hold page data.

### Key handling

- Each data directory gets one random 32-byte key from operating-system random bytes (`getrandom`) and one random 128-bit identifier.
- The key identifier is stored in `storage.key-id` next to the database as `v1:<32 lowercase hex characters>`. It is not secret. It is created with create-new semantics, mode `0600` on Unix, and symlinks and non-regular files are rejected.
- The key is stored in the operating-system credential store through `SecretStore`: macOS Keychain, Windows Credential Manager or Linux Secret Service, under service name `AetherMail AI`. The entry id is `storage.sqlite.<32 hex identifier>.key`. The stored value is `v1:<64 lowercase hex characters>`.
- Startup in standard mode reads the key identifier and the key. If the database is missing, it creates the identifier and key when they are absent while holding the exclusive `storage.lock`. If an encrypted database exists, a missing identifier or key stops startup without replacement.
- Confirmed migration creates the identifier and key before changing data files when the plaintext database is active. Recovery of an encrypted active file requires the existing identifier and key. A preview does not read the key identifier, call the credential store or create key files.
- The raw key goes to SQLCipher only through the safe `rusqlite::Connection::key` API as the 67-byte BLOB literal `x'<64 lowercase hex characters>'`. The key is not put in SQL text, logs, errors, debug output, audit details or message content. Keys use zeroizing memory wrappers where the code owns the buffer. SQLx copies the key pragma into its connection options, so that path does not guarantee zeroization of all copies.
- Safe mode stops before the key identifier, credential store or database. Audit events record fixed reasons such as `key_missing` or `storage_unreadable`, never key values or identifiers.

### Limits

- **Migration is explicit and limited.** Normal startup never migrates automatically. Migration supports only the known schema version 1 and 2 inventories and fails closed on unknown tables, columns, views, triggers or corrupted plaintext. There is no downgrade or rollback after cleanup. The old plaintext file is deleted, but physical erasure is not guaranteed. Recovery states outside the documented table need manual recovery.
- **Linux needs Secret Service.** Headless Linux, servers and containers without a D-Bus Secret Service session fail closed in standard mode. The CLI reports a fixed credential store error, and standard TUI startup stops. Production builds have no key-file or environment-variable key fallback. Tests use an in-memory store or, only with the `test-keys` Cargo feature, a test-only file store selected by `AETHERMAIL_TEST_KEY_FILE`; these tests do not skip when the OS credential store is unavailable. The production binary does not include that switch. Native macOS (ARM64 and x86_64) and Windows CI checks run the normal build against Keychain and Credential Manager and check fail-closed startup errors; see Native platform limits. Runs 51017968280 and 51053316458 passed these checks against the real OS stores, including key recovery, process-crash rotation recovery, confirmed plaintext migration and crash migration recovery. Run 51053316458 also built the release app on macOS (ARM64 and x86_64) and Windows x86_64. The app was not run end to end with a real OS credential store in this workspace beyond those CI checks.
- **Lost key means lost data unless a backup exists.** The CLI can write the current key as a passphrase-encrypted backup file, check a phrase or file against the active key, restore a key from a recovery phrase or backup file, and rotate the database key with a verified temp-file swap. Plaintext recovery phrase output is disabled; use `backup-file` to make a backup. If no backup exists and the credential entry is lost or the store is reset, the encrypted database cannot be opened. The OS credential store may back up or sync entries; the key is not guaranteed to be device-bound.
- **Key backup, recovery and rotation are CLI-only and verified on Linux and in native CI.** `aethermail storage key backup-phrase` runs the policy check and prints a fixed message that plaintext recovery phrase output is disabled. It does not print the database key. `backup-file` creates a passphrase-encrypted file with mode `0600` at open time on Unix. Backup reads accept only the fixed backup file size; larger files fail with `backup file is invalid`. Existing recovery phrases still work with `check-phrase` and `recover-phrase`. Commands that need a recovery phrase or backup passphrase read it from standard input, not command-line arguments, so it does not appear in shell history or process lists; when standard input is a terminal, the command prompts on standard error and disables terminal echo while it reads the secret. `check-phrase` and `check-file` compare a phrase or file with the active key and change no database, key identifier or credential-store entry; they record `stage=verify` audit events with `result=match` or `reason=key_mismatch`, and reject invalid input with fixed errors. `recover-phrase` and `recover-file` hold the exclusive `storage.lock` while they verify that the recovered key opens the active database read-only and replace the credential-store entry, and work in safe mode. A held lock fails with `storage is in use`. A wrong phrase or file from another database fails with `recovered key does not match the active database` and leaves the existing entry unchanged. `rotate` needs `--confirm`; without it, it prints a warning and changes nothing. Rotation replaces the database key with a verified temp-file swap, so old recovery phrases and backup files stop matching afterwards. Make a new backup after rotation. Backup, check and rotation are blocked in safe mode.
- Rotation is crash-safe. Before it changes the database, it saves the new key in a pending credential-store entry. It keeps the old database as `aethermail.sqlite.rotation-old` and the temporary copy as `aethermail.sqlite.rotation-tmp`. It saves the new key in the active credential-store entry before it removes the old database and the pending entry. If a rotation stops, the next run checks the pending key: it completes the rotation when the new key opens the active database, or rolls back to the old database and removes the pending key. Recovery records `stage=rotation-recovery; result=completed` or `result=rolled_back`; unrecoverable states record `stage=rotation-recovery; reason=rotation_recovery_required` and fail closed. Runs 51017968280 and 51053316458 passed native macOS (ARM64 and x86_64) and Windows checks for rotation and process-crash rotation recovery; run 51053316458 also built release apps on macOS and Windows (version smoke check only; crash hooks run only on debug builds).
- **No protection in a live session.** Encryption protects data at rest from someone who copies the database files without the key. It does not protect against malware, a keylogger, a compromised user account or OS, a compromised credential store, memory dumps, swap, hibernation or core dumps. SQLCipher memory locking is not enabled.
- **The audit log is not encrypted.** `audit.jsonl` stays plaintext with restricted permissions. It holds no message content, search terms or account identifiers; account fields use the fixed placeholder `account=redacted`. It can contain message and draft IDs, folder names and storage operation details.
- **Outside this control:** exports, backups, copied files, mail on a provider server and transport encryption. This is not end-to-end encryption.
- **Temporary storage uses memory only.** `temp_store = MEMORY` keeps sorts and FTS5 temporary data out of files. A large operation can fail if memory runs out; the database does not fall back to file temporary storage.
- **One writer path at a time.** Normal sessions take a shared `storage.lock`; key identifier and key creation, migration, key recovery and key rotation take an exclusive lock for their creation or operation. The OS releases locks on process exit. SQLite file locking still applies to individual connections. Do not edit database files by hand while a session runs.
- **Native platform limits.** Storage encryption tests ran on Linux in this workspace. macOS and Windows CI jobs build the normal app (no `test-keys`) and run against Keychain and Credential Manager. Run 51017968280 passed both: macOS stored and reopened the key, missing key failed twice with the fixed missing-key error, the corrupt temporary default Keychain failed closed, state stayed unchanged, the original key reopened the database, and no test-key file was created; Windows stored and reopened the key, missing key failed twice with the fixed missing-key error, the malformed credential failed twice with the fixed credential-store error and stayed malformed, state stayed unchanged, the original key reopened the database, and no test-key file was created. The same run also passed native macOS and Windows checks for backup-phrase before output was disabled, plus backup-file, check-phrase, check-file, rotation, rejection of old backups after rotation, recovery from the phrase and from the backup file in safe mode, process-crash rotation recovery, migration preview, confirmed plaintext migration from the fixed schema version 1 fixture with encrypted-byte checks, and process-crash migration recovery. The native scripts now check that `backup-phrase` prints the disabled message and cover backup-file, check-file, rotation, safe-mode file recovery, process-crash rotation recovery and the migration checks. Both scripts reject a normal dependency tree with `test-keys`, confirm the `AETHERMAIL_TEST_KEY_FILE` path is not created, check that startup with an existing encrypted database and a missing key entry exits with the fixed missing-key error without changing the key identifier or database, and remove test credential entries. The macOS script also corrupts a temporary default Keychain, checks that startup stops with a fixed error (missing key, denied or failed), restores the default, checks that the key identifier and database do not change, and checks that the original key still opens the database. The Windows script also writes a malformed credential for a temporary key identifier, checks that startup stops with a fixed credential-store error (denied or failed), removes the temporary credential, checks that the key identifier and database do not change, and checks that the original key still opens the database. The backends are covered by code and unit tests; runs 51017968280 and 51053316458 are the real native OS store records. Run 51053316458 repeated the checks on macOS ARM64, macOS x86_64 (`macos-15-intel`) and Windows x86_64, and built the release app on all three runners.
- **Dependency size and build time.** The bundled SQLCipher and vendored OpenSSL build takes longer and produces a larger binary than plain SQLite. See `THIRD_PARTY_NOTICES.md` for licence notices.

## Tests

```sh
cargo test -p aethermail-storage
cargo test -p aethermail-storage --test encryption
cargo test -p aethermail-storage --test migration
cargo test -p aethermail-core
cargo test -p aethermail-app
cargo test -p aethermail-storage --test performance -- --nocapture
```

Storage tests use temporary databases with fixed test keys and cover migrations, foreign keys, draft and preference persistence, restart, transaction rollback, indexing, injection resistance, invalid paths and the policy/audit guard. Encryption tests inspect raw file bytes for markers and the SQLite magic text, check raw BLOB key handling against a 32-byte passphrase attempt, check pinned cipher settings, reject wrong keys and plaintext files without changes, and check fixed error output. Migration tests cover schema version 1 and 2 copies, counts, `created_at`, FTS5 search after migration, at-rest markers, unknown tables, corrupt sources, exclusive lock blocking, temporary-copy retry, interrupted swap restore, old-plaintext-only restore, failed active verification rollback, cleanup retry and interruption at each migration step. Core tests inject an in-memory secret store and cover key creation, reopen, missing key, missing identifier, wrong key, unavailable and denied credential stores, safe mode, migration preview, confirmed migration, fixed failure audit, cleanup recovery, key backup and recovery, rotation, backup checks, invalid check input and stale backups after rotation. CLI tests cover preview, required confirmation, key rotation confirmation and warning, key backup checks, invalid check input errors, secrets read from standard input, rejected command-line secrets, safe mode denial, fixed errors and audit output. Cargo tests never use a real OS credential store; CLI subprocess tests use the test-only key file enabled by `test-keys`. The macOS and Windows CI scripts build the normal app without `test-keys`, exercise Keychain and Credential Manager, and check fail-closed missing-key startup. The macOS script also checks fail-closed startup with an unusable temporary default Keychain. The Windows script also checks fail-closed startup with a malformed credential entry for a temporary key identifier. Both scripts also check that `backup-phrase` reports that plaintext output is disabled, and cover backup-file, check-file, rotation, safe-mode file recovery, process-crash rotation recovery, confirmed plaintext migration from the fixed schema version 1 fixture and process-crash migration recovery. Phrase check and recovery commands are covered by workspace CLI tests on Linux, macOS and Windows. CI runs 51017968280 and 51053316458 passed the backup, rotation, recovery, migration and release build checks on native macOS (ARM64 and x86_64) and Windows x86_64 before plaintext phrase output was disabled, and run 51053316458 also built the release app on macOS and Windows.

## Measured smoke values

See the output of `cargo test -p aethermail-storage --test performance -- --nocapture` on your machine for local debug-build values. Numbers are environment-specific smoke values, not performance guarantees or production benchmarks. SQLCipher page encryption adds work to every read and write.
