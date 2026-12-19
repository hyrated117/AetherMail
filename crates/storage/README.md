# Storage Layer

This crate is the local SQLite storage layer for AetherMail AI. It contains:

- versioned migrations applied through `PRAGMA user_version`;
- a `messages` table for local message records;
- an FTS5 index over subject, sender, recipients and body;
- a `MessageRepository` with `insert`, `get`, `delete`, `search` and `list`.

It does not contain mail transport, OAuth, AI, policy decisions or audit
logging. The core storage guard checks policy and writes audit events before
it calls this crate. The CLI has `storage` commands for add, list, show, search,
delete and explicit migrate. They call only the core API and do not call this
crate directly.

## Security boundary

The database uses SQLCipher page encryption with a caller-supplied key. Normal file opens require a key; only the private migration module reads a plaintext database for preview or explicit migration. On Unix, the database file is created with
mode `0600` or set to mode `0600` before SQLite opens it. Sidecar files are
checked and set to mode `0600` before open, before each storage operation and
after each storage operation. This includes WAL, shared-memory and journal
files created later. A tampered sidecar blocks the operation before it runs. A
symlinked or non-regular database, sidecar or lock path is rejected. Normal
sessions hold a shared `storage.lock`; plaintext migration holds an exclusive
lock. SQLCipher encrypts page content; file permissions are an extra layer.
Explicit verified migration from schema versions 1 and 2 is in
`crates/storage/src/migration.rs`. Do not store real mail yet for other reasons.

The core storage guard is the only production caller. It checks policy and
writes the required audit event before it uses this crate. The storage layer
does not make policy decisions and does not write audit events. A workspace
test fails if any crate except `aethermail-core` depends directly on this
crate. Do not call this crate directly from a client. The CLI `storage`
commands use the core guard.

## Schema

Migration `0001` creates:

- `messages`, keyed by a local text `id`;
- `messages_account_folder_received_idx` for account and folder listing;
- `messages_fts`, an FTS5 external-content table over `subject`, `sender`,
  `recipients` and `body`;
- insert, update and delete triggers that keep the FTS5 index in sync.

The FTS5 tokenizer is `unicode61 remove_diacritics 2`.

## Search

`MessageRepository::search` takes an account ID and searches that account's
subject, sender, recipients and body. It treats each whitespace-separated term
as a literal word and joins the terms with `AND`. FTS5 operators and punctuation
in user input do not become query syntax. The result limit is capped at 100. A
blank query returns an empty result. Each hit includes the folder name.

## Listing

`MessageRepository::list` takes an account ID, a folder name, a limit and an
optional cursor. It returns message summaries without bodies, ordered by
`received_at` and then `id`, both descending. The limit is capped at 100. A
limit of zero returns an empty page. `next_cursor` is set when more messages
exist. Pass that cursor to read the next page. The cursor points at the last
returned message, so new messages do not shift later pages. Use UTC RFC 3339
values for `received_at` so text order matches time order.

## Get and delete

`MessageRepository::get` and `MessageRepository::delete` take an account ID
and a message ID. They only read or remove a message in that account.

## Tests

```sh
cargo test -p aethermail-storage
```

The tests cover migrations and idempotence, schema-too-new rejection without
modification, account-scoped insert/get/delete, account-scoped FTS5 search,
snippets, limits, quoted input, paginated folder listing, tie ordering, empty
pages, exact page boundaries, new messages between pages, the 100-row limit,
index updates, deletion, file persistence, private file permissions, sidecar
permissions before and after open, symlink rejection and non-regular path
rejection.
