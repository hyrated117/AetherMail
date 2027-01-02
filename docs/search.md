# Search

Status: Phase 2 implementation. Search is local only and uses SQLite FTS5. It makes no network request and does not call an AI service.

## Index design

The index is the FTS5 virtual table `messages_fts` in `crates/storage/migrations/0001_create_messages.sql`:

- Indexed columns: `subject`, `sender`, `recipients`, `body`.
- External content table: `messages`, linked by rowid.
- Tokenizer: `unicode61 remove_diacritics 2`. Case and common accents are folded. Unicode text is supported.
- Triggers keep the index in sync on insert, update and delete.

The Phase 2 async repository (`SqliteStore::search_messages` and `SqliteStore::search_messages_page`) and the Phase 1 synchronous repository (`MessageRepository::search` and `MessageRepository::search_page`) use the same index. The TUI uses the async core guard method `App::search_messages_page_async`.

## Query handling

The user's text is converted to an FTS5 MATCH expression in `crates/storage/src/query.rs`:

1. Split the input on whitespace.
2. Escape double quotes by doubling them.
3. Keep only terms that contain a letter or digit.
4. Wrap each kept term in double quotes and join them with `AND`.

This means FTS5 operators such as `*`, `-`, `OR`, `NEAR` and column filters are treated as literal text. An empty query, or a query with only punctuation, returns no results. A query with an unmatched quote or bad operator does not cause an FTS5 syntax error. Oversized query input is bounded to 512 bytes on a UTF-8 boundary and at most 16 terms before the MATCH expression is built, so an oversized request cannot create an unbounded expression.

The MATCH expression and the account id are bound as SQL parameters. No user text is concatenated into SQL. Results are filtered by `m.account_id = ?`, so one account cannot see another account's rows.

## Bounds and ordering

- `limit` is clamped to a maximum of 100.
- A limit of zero returns an empty list.
- `offset` is bounded to a maximum of 10,000. An offset at or above the bound returns an empty page.
- Results are ordered by BM25 score, then newest received time, then id.
- `next_offset` is set only when another page can exist. The query fetches one extra row to detect this without a second count query.
- The TUI requests 50 results per page and keeps at most 500 results in memory.
- The result list contains id, folder, subject, sender, received time and an FTS5 snippet with `[` and `]` match markers.

Search has offset pagination. The TUI loads the next page when `Down` is pressed on the last visible result. Folder listing and Phase 1 storage listing keep cursor pagination.

## Search screen

Press `/` in Inbox or Message mode. The Search screen supports:

- Typing a query. Text input is handled directly, so `j`, `k`, `q` and other keys are characters, not navigation shortcuts.
- `Enter` to submit the query when no results are shown.
- `Up` and `Down` to move through results. `Down` on the last result loads the next page when one exists; up to 500 results are kept in memory.
- `Enter` to open the selected result when results are shown.
- `Ctrl+U` to clear the query and results.
- `Esc` to return to Inbox.
- `Backspace` to edit the query.

Editing the query clears old results, so stale results are not opened. Empty results show "No messages matched". A storage error shows the localised error in the search view and status bar. Safe mode shows the safe-mode error and no result.

## Snippet safety

Result snippets, subjects, senders and all message text pass through the UI safe-text renderer before display. Control characters, including ESC, C0/C1 controls, DEL and bidirectional override characters, are shown as escaped text. They cannot emit terminal escape sequences. Search result content is only displayed; it is never executed.

## Privacy

The search query is not written to the audit log, log files or error messages. The core guard audit detail contains only the operation name, account id and result limit. The TUI does not print search text in diagnostics.

## Tests

```sh
cargo test -p aethermail-storage
cargo test -p aethermail-core --test phase2
```

Covered cases:

- Exact term and multiple term search.
- Unicode text and diacritic folding.
- Empty and punctuation-only queries.
- Malformed FTS5-style input treated as literal text.
- SQL injection attempts in query text and account id.
- Result limits, including zero and a very large requested limit.
- Index updates after message subject or body updates.
- Index removal after message delete.
- Deleted messages disappear from results.
- Search is denied with an audit event in safe mode.

## Limitations

- No ranking controls, filters by folder or date, saved searches or phrase queries.
- No incremental search while typing; submit runs the query.
- Offset pagination is bounded: the TUI keeps at most 500 results and the storage offset cap is 10,000. New rows inserted during a paged scan can shift offsets.
- No fixed latency claim is made. See [storage.md](storage.md) for one local smoke measurement.
