# Storage Layer

This crate is the local SQLite storage layer for AetherMail AI. It contains:

- versioned migrations applied through `PRAGMA user_version`;
- a `messages` table for local message records;
- an FTS5 index over subject, sender, recipients and body;
- a `MessageRepository` with `insert`, `get`, `delete` and `search`.

It does not contain mail transport, OAuth, AI, policy decisions or audit
logging. The CLI does not open this crate yet.

## Security boundary

The database is **not encrypted**. On Unix, the database file is created with
mode `0600` or set to mode `0600` before SQLite opens it. Existing sidecar
files are also set to mode `0600`. A symlinked or non-regular database path is
rejected. These measures do not replace encryption. Do not store real mail in
this store until encrypted storage is implemented.

Callers must check the policy and write the required audit event before they
use this crate. The storage layer does not make policy decisions and does not
write audit events.

## Schema

Migration `0001` creates:

- `messages`, keyed by a local text `id`;
- `messages_account_folder_received_idx` for account and folder listing;
- `messages_fts`, an FTS5 external-content table over `subject`, `sender`,
  `recipients` and `body`;
- insert, update and delete triggers that keep the FTS5 index in sync.

The FTS5 tokenizer is `unicode61 remove_diacritics 2`.

## Search

`MessageRepository::search` treats each whitespace-separated term as a literal
word and joins the terms with `AND`. FTS5 operators and punctuation in user
input do not become query syntax. The result limit is capped at 100. A blank
query returns an empty result.

## Tests

```sh
cargo test -p aethermail-storage
```

The tests cover migrations and idempotence, schema-too-new rejection without
modification, insert/get/delete, FTS5 search, snippets, limits, quoted input,
index updates, deletion, file persistence, private file permissions, existing
sidecar permissions, symlink rejection and non-regular path rejection.
