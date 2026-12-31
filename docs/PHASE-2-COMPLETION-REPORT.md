# Phase 2 Completion, Hardening and Readiness Report

Date: 2026-12-31

## 1. Executive summary

The Phase 2 repository was inspected, repaired and validated on the Linux workspace. Baseline validation passed before any edits. Ten confirmed defects and coverage gaps were fixed or verified, and 13 new test functions (2 ignored performance measurements) plus extended existing assertions and checks were added across keymap, reducer, storage, TUI, UI and CLI tests. Final validation passed: formatting, workspace build, clippy with `-D warnings`, workspace tests, all-features tests, rustdoc (exit 0 with 3 pre-existing warnings owned by open PR #32), `cargo deny check`, four documentation check scripts, scale measurements and a pseudo-terminal smoke run.

The implemented Phase 2 local feature set works offline with synthetic data: encrypted SQLCipher storage, SQLx repositories, versioned migrations, FTS5 search with bounded offset pagination, local drafts, preferences, safe mode, responsive Ratatui UI, keyboard navigation, command palette, help, notifications, empty states and English localization. AI, plugins, telemetry, remote images, HTML execution, attachment auto-open and SMTP sending remain disabled or absent. No real account was connected and no network client was started.

Decision: **PHASE 3 BLOCKED**. No unresolved critical or high code vulnerability was found, but Phase 3 entry gates (licence/notice decisions, SBOM verification and sign-offs), external code-owner approval for PR #6 and PR #32, real macOS/Windows terminal runs, translations/RTL, formal accessibility verification and release publication remain open. See section 15.

## 2. Repository baseline

- Workspace: 9 crates (`app`, `core`, `keymap`, `localization`, `mail`, `security`, `storage`, `ui`, `ai`); package `aethermail-app` builds binary `aethermail`.
- Key dependencies inspected in `Cargo.toml` files and `Cargo.lock`: Ratatui 0.30, Crossterm 0.29, SQLx 0.9 (SQLite), rusqlite 0.43 with bundled SQLCipher and vendored OpenSSL, Tokio 1, keyring-core 1.1 with OS stores, serde/toml, tracing, clap, zeroize. No HTTP, IMAP, SMTP or OAuth client library is present.
- Architecture docs, security controls, CI workflows (6 workflows, 16 jobs), migrations under `crates/storage/migrations/`, tests and snapshots were reviewed. Storage uses SQLCipher page encryption, WAL, foreign keys, versioned migrations, FTS5 triggers, an exclusive `storage.lock`, fail-closed key handling and explicit verified plaintext migration.
- Git baseline: branch `docs/branch-protection-settings`, HEAD `d407dd7`, working tree clean before edits, two unpushed docs commits above `origin/main`. PR #6 and PR #32 were left untouched and open.
- Baseline commands (before repairs): `cargo fmt --all -- --check` exit 0; `cargo build --workspace --locked` exit 0; `cargo clippy --workspace --all-targets --locked -- -D warnings` exit 0; `cargo test --workspace --locked` exit 0; `cargo test --workspace --all-features --locked` exit 0; `cargo doc --workspace --no-deps --locked` exit 0 with 3 pre-existing broken-intra-doc-link warnings (12.13s clippy, build 1m37s). No baseline failures were recorded.

## 3. Features completed

- **Terminal UI**: Ratatui lifecycle with alternate screen and raw-mode drop guard, Crossterm key events, three/two/one-pane responsive layouts, folder navigation, message list, viewer with scrolling, compose editor, search view with pagination hint, command palette, context help, status bar, notifications, loading/empty states and save/restore of preferences. No database query runs inside rendering functions; rendering consumes `AppState` view data only.
- **Keyboard navigation**: Phase 1 trie keymap integrated with mode-scoped bindings, duplicate/prefix/reserved-key/inheritance/override validation, `j/k`, `h`, `l`, `Enter`, `Tab`/`Shift+Tab`, `/`, `Ctrl+P`, `?`, `q`, `r`, `a`, `d`, `u`, `*`, `g i/s/d/a`. Added Inbox `l`/`h` bindings, 750 ms multi-key timeout and safe-mode fallback to factory keymap.
- **Application state**: deterministic pure reducer with bounded selections, modes, folder, focus, search query/results/next offset, draft state, scroll positions, notifications, storage status and safe-mode status. Added byte-bounded input buffers and redacted `Debug` output.
- **SQLite storage**: SQLCipher database creation, SQLx connection pool, versioned migrations, account/folder/message/draft/attachment-metadata/preferences repositories, parameterized SQL, transactions for related writes, foreign keys verified, error mapping to fixed errors, lock and corruption fail-closed tests. Existing behavior was verified; no new SQLite defect was found.
- **FTS5 search**: subject/sender/recipients/body indexing via triggers, Unicode tokenizer, literal term quoting, parameter binding, account scoping, bounded result limits, offset pagination (`SearchPage`, `next_offset`), TUI load-more on `Down` at the last result, opening results, consistent index updates/deletes, oversized-query bounds and sensitive-error privacy.
- **Local drafts**: create/edit/save/reopen/discard with unsaved-change confirmation, Unicode and long body support up to 1 MiB in the TUI, restart persistence through SQLite, storage-failure handling, explicit local-only messaging and no SMTP path.
- **Offline operation**: Inbox, messages, search, drafts, preferences and restart restore operate from local storage with `.invalid` synthetic demo data. No network client is initialized and no real account or credential is required.
- **Security and privacy**: untrusted message/header/attachment/search/config text handled as data; terminal safe-text escaping; control/bidi injection tests; default denials for AI/plugins/telemetry/remote images/HTML/attachment auto-open; structured tracing; redacted `Debug` for domain, state, storage and search records; safe-mode recovery tests.
- **Localization and accessibility**: all new UI labels/help use translation keys; English catalog completed; locale fallback tests remain; focus shown with text `[ACTIVE]`, unread/star markers and text notification kinds are non-colour indicators. Translations beyond English and full RTL layout are not implemented and are not claimed.

## 4. Defects discovered and finding records

Each finding records ID, severity, file and line (current repaired location where applicable), root cause, fix, regression test and status.

### F-01 — Missing Inbox `l`/`h` keybindings
- Finding ID: F-01
- Severity: Medium
- File and line: `crates/keymap/src/lib.rs:627-628`; `configs/keybindings.toml:16-17`
- Root cause: builtin keymap and factory TOML omitted required Inbox `l = OpenMessage` and `h = Back` bindings.
- Fix: added both bindings, help/shortcut text and documentation.
- Regression test: `builtin_matches_the_initial_shortcuts` (`crates/keymap/src/lib.rs:1196`), `factory_file_loads_initial_shortcuts` (`crates/app/src/keymap_config.rs:123`), `inbox_l_opens_message_and_h_returns_to_inbox` (`crates/app/src/tui.rs:1391`).
- Status: FIXED

### F-02 — Multi-key prefix had no timeout
- Finding ID: F-02
- Severity: Medium
- File and line: `crates/app/src/tui.rs:56`, `:91`, `:140-150`, `:941`
- Root cause: a pending `g` prefix remained indefinitely, so a later unrelated key could trigger an old folder shortcut.
- Fix: added `pending_since`, a 750 ms `MULTI_KEY_TIMEOUT`, expiry in the event loop and on each key, and explicit clearing in text modes.
- Regression test: `stale_multi_key_prefix_expires_after_timeout` (`crates/app/src/tui.rs:1404`).
- Status: FIXED

### F-03 — Unbounded search, compose and palette input buffers
- Finding ID: F-03
- Severity: Medium (resource exhaustion)
- File and line: `crates/core/src/state.rs:18-28`, `:996`, `:1328`, `:1352`
- Root cause: reducer appended characters without byte limits; oversized pasted/input data could grow memory without bound.
- Fix: added UTF-8 byte caps (search 512, palette 128, recipient 1,024, subject 2,048, body 1 MiB), ignored input past a cap without splitting Unicode, bounded total search rows to 500, and rejected oversized stored drafts on open with `InvalidInput`.
- Regression test: `input_buffers_enforce_size_limits_without_splitting_unicode` (`crates/core/src/state.rs:1856`).
- Status: FIXED

### F-04 — Derived `Debug` leaked private content
- Finding ID: F-04
- Severity: High (privacy/logging)
- File and line: `crates/core/src/domain.rs:201,264,353`; `crates/core/src/state.rs:195,514`; `crates/storage/src/message.rs:40,87,126,169`; `crates/storage/src/phase2.rs:73,93,118`
- Root cause: `#[derive(Debug)]` printed subjects, bodies, sender/recipient addresses, search queries/snippets, draft content and attachment filenames.
- Fix: custom redacted `Debug` implementations for `EmailAddress`, `AttachmentMetadata`, `Message`, `Draft`, `SearchResultItem`, `AppState`, `NewMessage`, `StoredMessage`, `SearchHit`, `MessageSummary`, `StoredAttachment`, `MessageDetail` and `DraftRecord`; only counts, IDs and redacted markers remain.
- Regression test: `debug_output_redacts_message_and_draft_content` (`crates/core/src/domain.rs:522`), `app_state_debug_output_redacts_private_content` (`crates/core/src/state.rs:1920`), `search_and_draft_debug_output_redacts_private_text` (`crates/storage/tests/phase2.rs:418`).
- Status: FIXED

### F-05 — Search pagination missing
- Finding ID: F-05
- Severity: Medium
- File and line: `crates/storage/src/message.rs:304` (`search_page`); `crates/storage/src/phase2.rs:522` (`search_messages_page`); `crates/core/src/storage.rs:293`; `crates/app/src/tui.rs:690`; `crates/core/src/state.rs:256,1064`
- Root cause: search exposed only a single `LIMIT` result list with no offset or next-page state; documentation stated pagination was absent.
- Fix: added `SearchPage { hits, next_offset }`, storage sync/async offset APIs with offset cap 10,000 and `limit + 1` lookahead, core guarded async API, `SearchCompleted { results, next_offset }` and `SearchPageAppended` actions, TUI load-more when `Down` is pressed at the last result, 500-result TUI memory cap, localized hint and updated `docs/search.md`.
- Regression test: `search_pagination_returns_stable_pages_and_bounded_offsets` (`crates/storage/tests/phase2.rs:352`), `search_down_at_last_result_loads_next_page` (`crates/app/src/tui.rs:1427`), reducer pagination assertions in `crates/core/src/state.rs`, guarded API assertions in `crates/core/tests/phase2.rs`.
- Status: FIXED

### F-06 — Oversized FTS query built unbounded MATCH expression
- Finding ID: F-06
- Severity: Medium
- File and line: `crates/storage/src/query.rs:7,33`
- Root cause: `build_match_query` split ALL whitespace-separated input terms and quoted each without a byte or term bound.
- Fix: truncate input to 512 bytes on a UTF-8 boundary and keep at most 16 terms before quoting; behavior documented in `docs/search.md`.
- Regression test: `oversized_queries_are_bounded` (`crates/storage/src/query.rs:76`).
- Status: FIXED

### F-07 — Responsive tests did not cover required exact sizes
- Finding ID: F-07
- Severity: Low
- File and line: `crates/ui/tests/snapshots.rs:331`
- Root cause: existing tests checked only a few arbitrary small sizes, not the required 120x40, 80x24, 60x20 and 40x15 layouts across modes.
- Fix: added exact-size rendering assertions for inbox, viewer, compose, search, palette and help, checking exact line count, line width and pane collapse behavior. No renderer overflow was found.
- Regression test: `required_responsive_sizes_render_without_overflow` (`crates/ui/tests/snapshots.rs:331`).
- Status: FIXED

### F-08 — Safe-mode corrupted-config recovery lacked regression coverage
- Finding ID: F-08
- Severity: Medium
- File and line: `crates/app/tests/foundation_cli.rs:135`
- Root cause: safe-mode behavior existed in `bootstrap`/`keymap_config`, but no CLI regression test proved malformed config and keybindings are ignored in safe mode while standard startup fails closed.
- Fix: added a CLI test for a corrupted TOML config and malformed keybinding file; safe mode returns success with factory defaults and no storage opening.
- Regression test: `safe_mode_starts_with_corrupted_config_and_keybindings`; existing `safe_mode_ignores_custom_keybindings_and_rejects_bad_file_for_standard`.
- Status: VERIFIED

### F-09 — Stale release dry-run documentation
- Finding ID: F-09
- Severity: Low
- File and line: `ROADMAP.md:223`; `docs/review-status.md:27,52,58,76`; `docs/security/controls.md:34`
- Root cause: documentation still said the Release workflow had never run although the CI checklist records successful manual dry-run 52049558480 with publish skipped.
- Fix: updated wording to record dry-run run 52049558480, successful `Security audit` and `Build and sign` jobs, skipped publish job, and no published release/tag/SBOM.
- Regression test: `scripts/check-status-docs.py`, `scripts/check-docs-links.py` (documentation checks, no code unit test).
- Status: FIXED

### F-10 — Performance tests covered only 200 messages and no UI rendering
- Finding ID: F-10
- Severity: Low
- File and line: `crates/storage/tests/performance.rs:251`; `crates/ui/tests/snapshots.rs:398`
- Root cause: no repeatable measurements for 100/1,000/10,000 message mailboxes, startup/open, inbox load, search latency, pagination or large-inbox rendering.
- Fix: added ignored storage scale measurement and UI render measurement; ran both and recorded real results in section 12. No serious regression was observed at 10,000 messages.
- Regression test: `mailbox_scale_measurement` (`crates/storage/tests/performance.rs:251`), `measure_large_inbox_rendering` (`crates/ui/tests/snapshots.rs:398`).
- Status: FIXED

### F-11 — PR #6 and PR #32 need external code-owner approval
- Finding ID: F-11
- Severity: High (Phase 3 blocker)
- File and line: governance/repository state; see `docs/ci-and-repository-settings-checklist.md` and `docs/review-status.md`
- Root cause: branch protection requires code-owner approval from another collaborator; only `@hyrated117` exists and the author cannot self-approve.
- Fix: none possible in code; PRs left open and independent; not pushed or merged.
- Regression test: not applicable.
- Status: OPEN

### F-12 — Real macOS and Windows terminal runs not verified
- Finding ID: F-12
- Severity: Medium
- File and line: `docs/terminal-ui.md` platform verification table
- Root cause: workspace host is Linux x86_64; only Linux Rust target and PTY were available. CI builds/tests native targets but does not run the TUI in a real macOS/Windows terminal.
- Fix: documented as unverified; no claim of native terminal support. Linux PTY smoke was rerun in this phase (section 12).
- Regression test: native terminal run unavailable.
- Status: OPEN

### F-13 — Broken intra-doc-link warnings remain
- Finding ID: F-13
- Severity: Low
- File and line: `crates/security/src/secret.rs:408-409`; `crates/app/src/logging.rs:26`
- Root cause: rustdoc links reference `FileSecretStore`, `TEST_SECRET_STORE_ENV` and `Redacted` outside the documentation scope/feature configuration.
- Fix: deferred to open PR #32 (`phase2-audit-rustdoc`), which owns rustdoc `-D warnings` enforcement; avoided duplicate work. `cargo doc --workspace --no-deps` exits 0 with 3 warnings.
- Regression test: not added locally; PR #32 owns strict rustdoc check.
- Status: OPEN

### F-14 — Localization beyond English and RTL layout not implemented
- Finding ID: F-14
- Severity: Medium (scope limitation)
- File and line: `crates/localization/src/lib.rs`; planned locale metadata entries; `docs/terminal-ui.md`
- Root cause: Phase 2 only ships English text; Spanish, French, German, Arabic, Japanese, Korean, Chinese and Hindi are metadata/fallback entries. Arabic direction is metadata only and no RTL layout exists. No translations were fabricated.
- Fix: new keys and help text were added to the English catalog; fallback and missing-key behavior remain tested. No RTL claim is made.
- Regression test: existing localization tests pass; no RTL rendering test exists.
- Status: NOT IMPLEMENTED (future scope)

### F-15 — Attachment sandbox, OAuth, token rotation and AI controls not implemented
- Finding ID: F-15
- Severity: Medium (future scope)
- File and line: `crates/security/src/attachment.rs`; `crates/mail/src/lib.rs`; `crates/ai/src/lib.rs`; `docs/security/controls.md`
- Root cause: these are Phase 3 or later controls and are outside Phase 2. Interfaces/interfaces-only placeholders exist; no real mail account, token, SMTP or AI provider is enabled.
- Fix: no production claim; defaults remain deny-by-default and disabled. Phase 2 completion does not claim these protections.
- Regression test: policy-default tests pass; no sandbox/OAuth implementation tests claimed.
- Status: NOT IMPLEMENTED (future scope)

### F-16 — Formal accessibility and screen-reader verification absent
- Finding ID: F-16
- Severity: Low
- File and line: `docs/terminal-ui.md` accessibility/localisation notes
- Root cause: keyboard-only operation, text focus markers, non-colour status indicators and compact layout are tested, but no screen-reader session or formal accessibility audit was performed.
- Fix: documented limitation; no compliance claim made.
- Regression test: keyboard/session/render tests cover keyboard operation and layout; screen-reader testing unavailable.
- Status: PARTIAL

### F-17 — `cargo audit` unavailable in this workspace
- Finding ID: F-17
- Severity: Medium (supply-chain verification gap)
- File and line: `Cargo.lock`, `.github/workflows/ci.yml`, `.github/workflows/release.yml`
- Root cause: `cargo audit` is not installed (`no such command: audit`). The CI audit job and release `Security audit` job exist and use RustSec, but local execution was not possible.
- Fix: ran `cargo deny check` successfully (advisories/bans/licenses/sources ok); no findings suppressed; documented local gap. Cargo.lock was not changed.
- Regression test: not applicable locally; CI owns the audit job.
- Status: PARTIAL

### F-18 — No kernel-level network isolation trace
- Finding ID: F-18
- Severity: Low
- File and line: workspace source (`crates/`), `Cargo.lock`
- Root cause: `strace` is absent and `unshare -n` is not permitted in this sandbox, so a syscall/network-namespace trace could not be run.
- Fix: verified by source and dependency inspection: no `TcpStream`/`UdpSocket`/HTTP/IMAP/SMTP client APIs in workspace code, no network client crate, and policy tests deny network capabilities. All smoke/test data was local and synthetic.
- Regression test: existing policy tests; no runtime network-isolation test.
- Status: PARTIAL

## 5. Fixes implemented

- Keymap/config: added Inbox `l`/`h` to `Keymap::builtin()` and `configs/keybindings.toml`; updated English help/shortcut strings and `docs/terminal-ui.md`.
- TUI: added 750 ms pending-sequence expiry, `clear_pending`, paged search submit/load-more, last-result `Down` loading, search limit notification, and search page helper conversion.
- Core state: added bounded input constants, `search_next_offset`, `SearchCompleted { results, next_offset }`, `SearchPageAppended`, bounded result accumulation, oversized-draft rejection, and redacted `Debug` implementations for `AppState` and `SearchResultItem`.
- Domain/storage privacy: added redacted `Debug` for domain message/draft/address/attachment types and storage message/summary/search/draft/attachment types; added `SearchPage` type and search page APIs in sync and async storage, plus guarded core sync/async methods.
- FTS query safety: bounded input bytes and term count in `build_match_query` with UTF-8-safe truncation.
- UI/tests/docs: added search pagination hint, exact responsive size tests, large-inbox render measurement, storage scale measurement, safe-mode corrupted-config CLI tests, PTY smoke verification, and stale dry-run documentation corrections.
- Snapshots: four snapshots (`main_inbox`, `empty_inbox`, `compact_layout`, `help_overlay`) were updated intentionally after reviewing diffs; only shortcut/help text changed.

## 6. Security findings

- F-02 (medium, FIXED): stale multi-key prefix could fire an unintended action; timeout and tests added.
- F-03 (medium, FIXED): unbounded input buffers could exhaust resources; byte caps and tests added.
- F-04 (high, FIXED): derived `Debug` leaked private message/draft/address/search/attachment content; redacted `Debug` and tests added.
- F-08 (medium, VERIFIED): safe mode ignores corrupted config and keybindings; a CLI regression test was added. Safe mode already forced factory config, empty state, storage disabled and all capabilities denied.
- Existing controls verified by passing tests: terminal escape/control/bidi escaping in safe-text rendering; policy defaults disable AI, plugins, telemetry, remote images, HTML execution and attachment auto-open; structured tracing; audit log excludes search query, draft content and message private values; storage key backup/recovery/rotation fail-closed tests; no test suppression or security findings suppressed.
- F-15 (medium, NOT IMPLEMENTED future scope): attachment sandboxing, OAuth, refresh-token rotation and AI safety controls are not implemented and are not claimed. F-17 (medium, PARTIAL): `cargo audit` unavailable locally; `cargo deny check` passed. F-18 (low, PARTIAL): no kernel-level network trace; source/dependency/policy inspection shows no network client path.

## 7. SQLite findings

- No new SQLite defect was confirmed in this pass. Existing storage tests passed after repairs, covering: encrypted database creation and reopen; SQLCipher key handling; versioned migrations (schema v1/v2/fixture migration and failure rollback); foreign-key enforcement for drafts/attachments; insert/update/delete and FTS trigger consistency; transaction rollback on failed preference writes; persistence after restart; invalid paths, lock contention and fail-closed corruption handling; explicit plaintext migration preview/confirm/recovery. Test databases are temporary and use synthetic data and fixed test keys only.
- New behavior: search pagination SQL uses bound parameters with `LIMIT ? OFFSET ?`, clamps `limit` to 100 and offsets at 10,000, and uses `limit + 1` lookahead; no raw database error or query text is exposed in audit details.
- Storage error mapping remains fixed (`StorageError`/`StorageAccessError`); private values are redacted from new `Debug` output. SQLCipher encryption is verified by existing tests; ordinary unencrypted SQLite is not claimed, and local storage limitations remain documented in `storage.md`.

## 8. Search findings

- F-05 (medium, FIXED): added bounded offset pagination end-to-end (storage sync/async, guarded core API, reducer, TUI load-more, docs) and tests for stable page boundaries, de-duplicated coverage, zero/oversized limits and out-of-range offsets.
- F-06 (medium, FIXED): oversized query input is bounded to 512 UTF-8 bytes and 16 terms before MATCH construction; tests cover 100,000-byte ASCII, 1,000 terms and multi-byte Unicode.
- Existing search tests verify subject/sender/body indexing, Unicode and diacritic folding, empty/punctuation-only queries, malformed FTS5-style input treated as literal text, injection attempts in query and account id, account isolation, index updates and deletions, zero/large limits, safe-mode denial with audit, and no query text in audit output. TUI pagination test inserts 60 synthetic messages, gets 50 + 10 results through `Down` at the last result, and stops with no next offset. Known limitation: offset pagination can shift if rows are inserted during a paged scan; TUI keeps at most 500 rows.

## 9. UI findings

- F-01 (medium, FIXED): Inbox `l`/`h` bindings added and tested at keymap, factory config and TUI session levels.
- F-02 (medium, FIXED): multi-key timeout added and tested through the real key handler.
- F-05 (medium, FIXED): search view shows a localized more-results hint when `next_offset` exists; results open and paginate through the real TUI dispatcher.
- F-07 (low, FIXED): responsive tests now cover exact 120x40, 80x24, 60x20 and 40x15 sizes in inbox, viewer, compose, search, palette and help modes. All rendered lines fit width and fill exact terminal height; narrow layouts collapse panes as documented. Existing snapshots were updated only for intentional shortcut/help text and reviewed.
- Terminal lifecycle verified by code inspection and PTY smoke: raw mode, alternate screen enter/leave and cursor restore on exit code 0; no `Terminal::clear`; rendering has no database calls. The PTY smoke exercised demo startup, Inbox `j`/`l` navigation, message viewer, `h` back, `/` search for `invoice`, result open, `g d` Drafts, compose local draft, `Ctrl+S` save message, `Esc`/`g d`/draft list, `q` clean exit, restart restore of the saved draft, normal empty startup, and safe-mode startup without creating a database.

## 10. Accessibility findings

- Keyboard-only operation is verified by TUI session tests and PTY smoke; no mouse or pointer dependency exists.
- Focus indication uses text `[ACTIVE]` on the focused pane; unread/read/star use text markers `[U]`, `[ ]`, `*`; notification kinds use `[i]`, `[OK]`, `[ERR]`; errors are rendered as localized text and repeated in the status bar. Two text-labelled themes (`default`, `high-contrast`) exist.
- Compact terminal operation is tested at 40x15 and 60x20, and help/context shortcuts are mode-scoped.
- F-16 (low, PARTIAL): screen-reader behavior and formal accessibility compliance were not tested or certified. F-14 (medium, NOT IMPLEMENTED): non-English translations and full RTL layout are not implemented; Arabic RTL direction metadata is not claimed as RTL support.

## 11. Tests added

- `crates/keymap/src/lib.rs`: Inbox `l`/`h` assertions in `builtin_matches_the_initial_shortcuts`.
- `crates/app/src/keymap_config.rs`: factory TOML resolution and binding-count parity with `Keymap::builtin()`.
- `crates/app/src/tui.rs`: `inbox_l_opens_message_and_h_returns_to_inbox`, `stale_multi_key_prefix_expires_after_timeout`, `search_down_at_last_result_loads_next_page`.
- `crates/core/src/domain.rs`: `debug_output_redacts_message_and_draft_content`.
- `crates/core/src/state.rs`: pagination state assertions, input-size-limit test, app-state Debug redaction test.
- `crates/storage/src/query.rs`: `oversized_queries_are_bounded`.
- `crates/storage/tests/phase2.rs`: `search_pagination_returns_stable_pages_and_bounded_offsets`, `search_and_draft_debug_output_redacts_private_text`.
- `crates/core/tests/phase2.rs`: guarded paginated search denial/round-trip assertions.
- `crates/app/tests/foundation_cli.rs`: `safe_mode_starts_with_corrupted_config_and_keybindings`.
- `crates/ui/tests/snapshots.rs`: `required_responsive_sizes_render_without_overflow`, `measure_large_inbox_rendering` (ignored performance measurement); four snapshots intentionally updated and reviewed.
- `crates/storage/tests/performance.rs`: `mailbox_scale_measurement` (ignored; 100, 1,000 and 10,000 synthetic messages).
- Workspace totals after review simplification: 301 passed, 0 failed, 2 ignored (both performance tests). Formatting, clippy, workspace tests and all-features tests were rerun after the review changes and passed.

## 12. Actual command results

Final validation run in `/workspace/chats/7e7ed2226c5739699d3000d2` with rustc/cargo 1.101.0:

| Command | Exit | Result |
| --- | --- | --- |
| `cargo fmt --all -- --check` | 0 | No formatting diff |
| `cargo build --workspace` | 0 | Finished dev profile; production binary rebuilt without test-key switch (`AETHERMAIL_TEST_KEY_FILE` string count 0) |
| `cargo clippy --workspace --all-targets -- -D warnings` | 0 | Finished with no warnings |
| `cargo test --workspace` | 0 | 301 passed, 0 failed, 2 ignored |
| `cargo test --workspace --all-features` | 0 | 301 passed, 0 failed, 2 ignored |
| `cargo doc --workspace --no-deps` | 0 | Generated docs; 3 pre-existing warnings (2 security, 1 app; owned by open PR #32) |

Additional checks:

- `cargo deny check` exit 0: `advisories ok, bans ok, licenses ok, sources ok` (duplicate-version warnings only, not suppressed).
- `cargo audit` exit 101: `error: no such command: audit`; tool is not installed locally. CI/release workflows retain the RustSec audit job.
- `python3 scripts/check-docs-links.py` exit 0: 75 Markdown files, 542 local links resolved.
- `python3 scripts/check-status-docs.py` exit 0: 8 files match code features.
- `python3 scripts/check-ci-docs.py` exit 0: 6 workflows, 16 jobs match documentation.
- `python3 scripts/check-workflow-policy.py` exit 0: 6 workflows, 16 jobs, 35 action references pass policy.
- PTY smoke (Python `pty`, 120x40, Linux, test-keys build for `AETHERMAIL_TEST_KEY_FILE`, temporary data directories, synthetic `.invalid` demo data): PASS. Demo: exit 0, alternate-screen enter/leave observed, `j`/`l` message open, `h` back, `/ invoice` search, result open, `g d`, compose, `Ctrl+S` draft save (`Draft saved locally`), `q`; restart with same data dir showed `Drafts` and `Phase 2 smoke draft`, exit 0; normal fresh start showed `This folder is empty` and created `aethermail.sqlite`, exit 0; `--safe-mode` fresh start showed `Safe mode`, `Storage disabled`, `Offline`, exit 0 and did not create `aethermail.sqlite`.
- Performance measurements (debug/unoptimized test profile, temporary encrypted SQLCipher DB, synthetic messages; host: Linux x86_64, 4 vCPUs on AMD Ryzen 7 3800X, 7.8 GiB RAM; single run, environment-specific measurements, not guarantees):

| Messages | Insert total | Reopen open | Inbox load (100 rows) | First search | Search average (10 runs) | Search page | Process RSS |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 100 | 48.69 ms | 0.71 ms | 2.447 ms | 1.937 ms | 1.363 ms | 1.246 ms | 11,384 KiB |
| 1,000 | 391.72 ms | 3.83 ms | 2.950 ms | 5.349 ms | 6.901 ms | 6.694 ms | 12,328 KiB |
| 10,000 | 3,846.52 ms | 0.77 ms | 3.459 ms | 27.742 ms | 30.001 ms | 29.484 ms | 15,432 KiB |

- UI render measurement: 10,000 messages, 120x40, 20 iterations: total 52.23 ms, average 2.611 ms. Process RSS is process-wide and includes test harness allocations; startup/reopen timing is storage open time, not full GUI process startup.

## 13. Known limitations

- No real mail accounts, OAuth, SMTP sending, IMAP sync, token rotation, attachment sandbox, AI provider, plugin manager, telemetry, remote images or HTML execution exist or are enabled in Phase 2. Palette entries for AI, plugins, remote images and send show policy-disabled reasons only.
- Localization ships English only. Spanish, French, German, Arabic, Japanese, Korean, Chinese and Hindi are planned/fallback metadata; no translations or full RTL layout were implemented or fabricated.
- Screen-reader testing and formal accessibility compliance were not performed. No RTL layout, mouse support, bracketed paste handling, or complex grapheme rendering support is claimed. Windows AltGr, macOS Option and real terminal resize behavior are untested.
- No real macOS or Windows terminal run was possible on this Linux host. CI native build/test evidence exists, but it does not prove TUI behavior in a real native terminal.
- Search pagination is offset-based and bounded (500 rows in TUI, offset cap 10,000); concurrent inserts during a paged scan can shift offsets. No ranking controls, folder/date filters, saved searches, phrase queries or incremental search exist.
- Draft buffers are bounded (recipient 1,024 bytes, subject 2,048 bytes, body 1 MiB); a stored draft exceeding a buffer limit is rejected on open. Storage itself can hold larger values, and no automatic truncation of existing user data is performed.
- SQLCipher encrypts the local database with an OS credential-store key, but local storage limitations and platform credential-store limits remain documented in `storage.md`; ordinary plaintext SQLite is not claimed as encrypted. The Linux workspace lacks a D-Bus Secret Service, so production-mode storage startup fails closed here; tests/PTY used test-only file/in-memory stores as documented.
- No kernel-level network-isolation trace was possible (`strace` unavailable, `unshare -n` denied). No network client code/dependency exists and policy denies network capabilities, but runtime syscall tracing remains unverified.
- `cargo audit` is not installed locally; `cargo deny check` passed against the local advisory database and CI retains the audit job. Three rustdoc link warnings remain under open PR #32.
- Release workflow dry-run 52049558480 passed with publish skipped, but no release, release tag, signed artifacts, published SBOM or release approval exists. Slice 3 licence/notice decisions, OpenSSL provider review, `cipher_memory_security` decision, SBOM verification and slice 2 sign-off remain open.

## 14. Outstanding risks

- **Phase 3 governance/release blockers (F-11, high):** PR #6 and PR #32 need approval from a second collaborator; only `@hyrated117` exists. Neither PR was modified, pushed or merged by this work.
- **Slice 3 entry gates:** licence/notice decisions D1-D5, OpenSSL provider approval, `cipher_memory_security` decision, SBOM verification, slice 2 key contract merge sign-off and revised slice 3 plan approval remain open per `docs/review-status.md`; real mailbox access remains blocked.
- **Privacy regression risk:** redaction tests cover current structs, but any new struct deriving `Debug` with message, draft, address, search or attachment fields could reintroduce leaks. Code review must keep custom redacted `Debug` or avoid `Debug` on sensitive types.
- **Input/resource limits:** byte caps and search result caps reduce exhaustion risk, but a hostile local database can still contain large rows read into memory; SQLx/rusqlite row size bounds are not a formal memory sandbox.
- **Cross-platform terminal risk (F-12):** Windows Crossterm event/release mapping, macOS Option/BackTab behavior, terminal resize, wide glyphs and Windows console restoration could differ from Linux and are unverified on real terminals.
- **Supply-chain verification gap (F-17, F-18):** local `cargo audit` and kernel network trace are missing; CI native/audit jobs and manual review must cover them before release.
- **Documentation drift risk (F-09):** release/dry-run and repository-setting records must be kept synchronized with actual CI runs; documentation checks catch structural drift but not every factual claim.
- **Localisation/accessibility risk (F-14, F-16):** shipping beyond English or claiming accessibility/RTL support without translations, layout implementation and user testing would create false assurance.

## 15. Phase 3 readiness decision

Phase 2 completion gate (Section 19):

- [x] Rust workspace builds
- [x] Terminal UI launches (Linux PTY smoke)
- [x] Responsive layout works (TestBackend exact 120x40, 80x24, 60x20, 40x15 all modes; real OS terminal resize unverified)
- [x] Keyboard navigation works (keymap tests, TUI session tests, Linux PTY)
- [x] Keybinding validation passes (trie, duplicate, prefix, reserved, inheritance, override, text-mask and timeout tests)
- [x] SQLite persistence works (storage/core tests and PTY restart)
- [x] Migrations succeed (migration, migration failure and recovery tests)
- [x] FTS5 search works (search, Unicode, injection and bounds tests)
- [x] Search indexes remain consistent (update/delete trigger tests)
- [x] Drafts persist (async storage, core, TUI and PTY restart)
- [x] Preferences persist (storage/core/TUI tests)
- [x] Offline mode works (all local paths and smoke used synthetic local data; runtime network-isolation trace unavailable, source/dependency inspection found no network client)
- [x] Safe mode works (session, CLI corrupted-config and PTY tests; no database created)
- [x] Security defaults remain enforced (policy-default tests and disabled palette entries)
- [x] No unauthorised network access occurs (source/dependency/policy inspection; no runtime syscall trace, see F-18)
- [x] Tests pass (301 passed, 0 failed, 2 ignored performance measurements; also passed with `--all-features`)
- [x] Clippy passes (`-D warnings`)
- [x] Formatting passes
- [x] Documentation is updated (Phase 2 docs, stale release wording, search/TUI docs and this report; doc check scripts pass; rustdoc warnings remain under PR #32)

**PHASE 3 BLOCKED**

Reason: although the repaired Phase 2 implementation builds, passes all automated tests and local PTY smoke on Linux, Phase 3 must not start while required external approvals and slice 3 entry gates remain open (PR #6 and PR #32 require another collaborator's approval; licence/notice, OpenSSL provider, `cipher_memory_security`, SBOM and sign-off records are incomplete; no release or SBOM is published). Real macOS/Windows terminal behavior, translations/RTL, formal accessibility/screen-reader checks, a local `cargo audit`, and kernel-level network-isolation verification also remain unverified. No Phase 3 functionality was implemented, no real account was connected, no credentials were requested, and AI/telemetry/SMTP remain disabled.
