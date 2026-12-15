# Architecture Overview

This document records **Architecture Freeze v1.0**. The layer boundaries are fixed. Changing a boundary or a mandatory control needs a public design note and approval under [GOVERNANCE.md](../../GOVERNANCE.md).

A layer existing in this layout does not mean it has code. The exact status of security controls is in [docs/security/controls.md](../security/controls.md).

## Layers and repository paths

| Path | Layer | Status |
| ---- | ----- | ------ |
| `core/` | Rust application core and startup | Started: startup, mode, policy and audit wiring |
| `security/` | Capabilities, policy, audit, secret-store contract and future security controls | Started: built-in policy, local audit, secret-store trait |
| `storage/` | Local SQLite state, cache, outbox and FTS5 index | Started: SQLite migrations, message repository, FTS5 search, account-scoped search and paginated folder listing. No sync, outbox or encryption. |
| `search/` | Query and indexing layer over local search | Not implemented; the FTS5 index lives in `storage/` for now. |
| `mail/` | IMAP, SMTP, Gmail, Microsoft 365 and OAuth2 | Not implemented |
| `ai/` | Provider adapters for local and remote models | Not implemented |
| `localization/` | Languages, left-to-right and right-to-left layout, accessibility | Not implemented |
| `sdk/` | Capability-scoped interfaces for future clients | Not implemented |
| `cli/` | Terminal client | Started: non-interactive foundation commands only; no TUI yet |
| `desktop/` | Tauri desktop client | Not started |
| `mobile/` | Flutter mobile client | Not started |
| `web/` | Next.js web client | Not started |
| `docs/` | Architecture, security and project documentation | Current |
| `tests/` | Cross-layer tests when multiple layers exist | Not started; crate tests live with each crate |
| `infrastructure/` | Future operational assets | Not started; CI lives in `.github/workflows` |

Only `core`, `security`, `storage` and `cli` are Cargo workspace members. Future layers join the workspace when real code exists. Empty layers hold a short README note, not placeholder code.

## Boundaries

- **The Rust core holds shared logic.** Policy, audit and capability checks live in `core` and `security`, not in a client. A client requests an action; it does not decide whether the action is allowed.
- **Mail servers stay the authority for mailbox data.** The SQLite store now holds local message records and the FTS5 index, but the CLI does not open it yet. Sync will reconcile it with the mail provider; SQLite is not an independent source of truth for messages or folders.
- **No AI path around the safety gate.** AI provider code must not be added until the prompt firewall, output validator and consent flow exist. The model receives selected context, not direct mailbox access.
- **No network path around policy.** Future OAuth, mail sync and telemetry code must check the policy for the matching capability before acting.
- **Clients are thin.** CLI and desktop can link the Rust core directly. Mobile needs a Rust FFI boundary. A web client cannot use IMAP or SMTP from a browser, so it will need a server-side boundary or a WASM-safe subset. That design comes later; it is not part of this slice.

## Startup order

The current slice performs these steps in order:

1. Read the runtime mode (`--safe-mode` or standard).
2. Build the built-in policy. Safe mode denies every capability.
3. Resolve the data directory.
4. Open the local audit log. Startup fails if the log cannot be opened or written.
5. Append the `app_started` audit event.
6. Run the requested command (`status`, `policy` or `audit`).

The storage layer is not opened by the CLI in this stage. When it is wired in,
it must start after policy and audit, and storage access must be audited.

Future stages keep security ahead of network and AI work. Configuration is validated, secrets are read only through the secret-store contract, and mail or AI services start only after policy and audit are ready. None of those future stages exist yet.
