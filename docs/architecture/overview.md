# Architecture Overview

This document records **Architecture Freeze v1.0** for the layer boundaries. Phase 1 implements the workspace under `crates/` as described in [Architecture](../architecture.md) and [ADR-001 Foundation](../adr/ADR-001-foundation.md). Changing a boundary or a mandatory control needs a public design note and approval under [GOVERNANCE.md](../../GOVERNANCE.md).

A layer existing in this layout does not mean it has code. The exact status of security controls is in [docs/security/controls.md](../security/controls.md). Phase 1 boundaries and gaps are in the [Phase 1 threat model](../threat-model.md). The current phase summary is in the [Phase 1 roadmap](../roadmap.md).

## Layers and repository paths

| Path | Layer | Status |
| ---- | ----- | ------ |
| `crates/app/` | CLI parsing, startup bootstrap, logging and keymap configuration | Started: package `aethermail-app` builds the `aethermail` binary with TUI startup plus `status`, `policy`, `audit`, `storage`, `storage migrate` and `mock-mailbox` commands |
| `crates/core/` | Rust application core and startup | Started: domain models, pure reducer, validated configuration, startup, mode, policy, audit and guarded storage API |
| `crates/security/` | Capabilities, policy, audit, secret-store contract and future security controls | Started: explicit permissions, built-in policy, local audit, secret-store trait and OS credential store backend wired to storage startup and confirmed migration, baseline prompt-firewall and attachment-policy interfaces, redaction |
| `crates/storage/` | Local SQLite state, cache, outbox and FTS5 index | Started: SQLCipher encrypted SQLite storage, migrations, message and Phase 2 repositories, FTS5 search, account-scoped access, paginated folder listing, `storage.lock` and explicit verified plaintext migration. The core guard opens it in standard mode and the `aethermail-app` CLI `storage` commands use the guard. No sync or outbox. |
| `crates/keymap/` | Parsed key strokes and sequences, scope inheritance and validation | Started: parsed strokes and sequences, trie validation, duplicate and prefix checks, reserved keys and factory shortcuts |
| `crates/ui/` | Terminal-independent, localised view models | Started: localized view models; no Ratatui screen in Phase 1 |
| `crates/mail/` | IMAP, SMTP, Gmail, Microsoft 365 and OAuth2 | Interface and deterministic fictional mock mailbox only; no network, OAuth or real account access |
| `crates/ai/` | Provider adapters for local and remote models | Interface and always-disabled provider only; no adapter and AI stays denied by default |
| `crates/localization/` | Languages, left-to-right and right-to-left layout, accessibility | Started: locale parsing and validation, English messages and fallback, layout direction metadata and initial RTL pane mirroring in the terminal renderer; no full RTL support or translations beyond English |
| `crates/search/` | Query and indexing layer over local search | Not implemented; the FTS5 index lives in `crates/storage/` for now. |
| `crates/sdk/` | Capability-scoped interfaces for future clients | Not implemented |
| `crates/desktop/` | Tauri desktop client | Not started |
| `crates/mobile/` | Flutter mobile client | Not started |
| `crates/web/` | Next.js web client | Not started |
| `docs/` | Architecture, security and project documentation | Current |
| `tests/` | Cross-layer tests when multiple layers exist | Not started; crate tests live with each crate under `crates/*/tests/` |
| `infrastructure/` | Future operational assets | Not started; CI lives in `.github/workflows` |

The Cargo workspace has nine members under `crates/`: `app`, `core`, `security`, `keymap`, `ui`, `storage`, `mail`, `ai` and `localization`. The `crates/app` package name is `aethermail-app`; it builds the `aethermail` binary. Future layers join the workspace under `crates/` when real code exists. Planned paths in the table are not folders yet.

## Boundaries

- **The Rust core holds shared logic.** Policy, audit and capability checks live in `crates/core` and `crates/security`, not in a client. A client requests an action; it does not decide whether the action is allowed.
- **Mail servers stay the authority for mailbox data.** The SQLite store in `crates/storage` now holds local message records and the FTS5 index. The core opens it in standard mode after policy and audit. The `aethermail-app` CLI `storage` commands use only the core guard and never open the database file. Sync will reconcile it with the mail provider; SQLite is not an independent source of truth for messages or folders.
- **No AI path around the safety gate.** AI provider code must not be added to `crates/ai` or elsewhere until the prompt firewall, output validator and consent flow exist. The model receives selected context, not direct mailbox access.
- **No network path around policy.** Future OAuth, mail sync and telemetry code must check the policy for the matching capability before acting.
- **Clients are thin.** CLI and desktop can link the Rust core directly. Mobile needs a Rust FFI boundary. A web client cannot use IMAP or SMTP from a browser, so it will need a server-side boundary or a WASM-safe subset. That design comes later; it is not part of this slice.

## Startup order

The Phase 1 application in `crates/app` performs these steps in order:

1. Parse CLI arguments with `clap`.
2. Determine safe-mode status (`--safe-mode` or standard).
3. Load configuration from `configs/default.toml` or an explicit path. Safe mode forces factory defaults.
4. Validate configuration. An explicit empty data directory is rejected before any other step.
5. Build the security policy with the validated settings. Safe mode denies every capability.
6. Initialize application state from the deterministic mock mailbox.
7. Load and validate keybindings. Safe mode ignores custom keybindings.
8. Initialize structured logging with `tracing` and `tracing-subscriber`.
9. Start the core application. It opens the local audit log, fails startup if the log cannot be opened or written, appends `app_started`, and opens the local SQLite database only if policy allows `mail.sync`. Safe mode skips storage and denies every storage command.

The `aethermail-app` CLI does not call the `crates/storage` crate directly. The `storage` commands call only the core API. The core storage guard opens the database only after policy and audit. Every storage read and write checks `mail.sync` and writes an audit event before it runs.

Standard startup uses the OS credential store for the database key, verifies the encrypted database and fails closed on plaintext files, missing keys or migration artifacts. Explicit plaintext migration runs through the core migration API before application startup and is denied in safe mode. Mail sync and prompt-firewall enforcement do not exist yet and are not added as empty placeholders. Audit stays before storage so storage startup failures can be recorded.
