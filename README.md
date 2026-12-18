# AetherMail AI

Secure, AI-assisted, multilingual, cross-platform email built around a local-first Rust core. Licensed under Apache-2.0.

> **Status: Phase 1 secure foundation plus existing local storage slice.** This repository does not read or send real mail yet. OAuth, IMAP/SMTP, AI providers, PGP, attachment opening, plugins, mail sync, encryption and the terminal UI are not implemented. The CLI has `status`, `policy`, `audit`, `storage` and `mock-mailbox` commands. Do not use it with a real mailbox. The local SQLite store is plaintext and unencrypted.

## Mission

AetherMail AI aims to be a trusted, privacy-conscious, accessible and reliable email platform. It is local-first: the Rust core owns shared logic, local data and security decisions. It is AI-assisted only after explicit policy, consent and safety controls exist. It is open source under Apache-2.0, and contributors keep their copyright under the DCO.

## Current implementation status

**Implemented and tested in Phase 1 foundation:**

- Rust workspace (edition 2024, resolver 2, no `unsafe`) with `aethermail-app`, `aethermail-core`, `aethermail-security`, `aethermail-keymap`, `aethermail-ui`, `aethermail-storage`, `aethermail-mail`, `aethermail-ai` and `aethermail-localization`.
- Strongly typed domain models: `Account`, `Folder`, `Message`, `MessageId`, `ThreadId`, `Draft`, `AttachmentMetadata`, `AccountId`, `FolderId`, `DraftId`, `EmailAddress`.
- Pure deterministic reducer `reduce(state, action)` with `AppState`, `AppMode`, `Action` and `AppError`. It has no network or database access.
- Explicit security permissions and deny-by-default policy decisions. Secure defaults: `ai_enabled=false`, `plugins_enabled=false`, `telemetry_enabled=false`, `remote_images_enabled=false`, `html_email_enabled=false`, `attachment_auto_open=false`.
- Foundational interfaces for `PolicyEngine`, `AuditService`, `PermissionService`, `PromptFirewall`, `SecretStore` and `AttachmentPolicy`, plus redaction wrappers.
- `--safe-mode` enforced at runtime: it denies every capability, ignores custom configuration and custom keybindings, forces factory defaults and skips opening storage.
- Mode-scoped keymap crate with parsed `KeyStroke`/`KeySequence`, trie validation, duplicate and prefix checks, inheritance with explicit overrides and reserved recovery keys.
- Deterministic fictional mock mailbox with five messages: CEO Update, Security Alert, Meeting Notes, Invoice Reminder, Release Checklist. All addresses use `.invalid`. No network requests.
- Localisation crate with validated locale identifiers, English lookup, English fallback, missing-key errors and Unicode-safe handling. Arabic RTL metadata is prepared but full RTL support is not implemented.
- Structured logging with `tracing` and `tracing-subscriber`, and redacted debug output for private values.
- Existing local SQLite storage slice: versioned migrations, message repository, FTS5 search, account-scoped access, paginated listing and a core policy/audit guard. The store is not encrypted.
- Apache-2.0 licence, NOTICE, DCO contribution process, BDFL governance, GitHub Actions CI, Dependabot, CodeQL, DCO workflow and release workflow files.

**Scaffolded / interface only:**

- AI crate has provider interfaces and an always-disabled provider; no model adapter exists.
- UI crate has localized, terminal-independent view models; no Ratatui screen exists.
- Prompt firewall has a conservative baseline interface; it is not a complete prompt-injection defence.
- Attachment policy checks metadata only; no attachment sandbox, download or automatic opening exists.
- Secret store has an OS credential backend but is not wired into startup or any command.
- Desktop (Tauri), mobile (Flutter), web (Next.js), sync and search layers are not implemented.

**Not implemented:**

- Real account login, OAuth/PKCE, token rotation, IMAP, SMTP, mail sync, sending, PGP, attachment preview, plugins, telemetry and encryption.
- No compliance or enterprise security certification is claimed.

## Security philosophy

- Secure by default: optional and dangerous features are off.
- Policy checks use explicit APIs, not scattered booleans.
- Denied permissions return explicit errors; security failures never silently fall back to permissive behaviour.
- Safe mode is a recovery mode: it denies all capabilities and ignores untrusted custom configuration and keybindings.
- Never log passwords, OAuth tokens, refresh tokens, API keys, email bodies, attachments or private prompts.
- No custom cryptography. Do not claim that attachment sandboxing, OAuth, token rotation or encryption is complete in Phase 1.
- The local audit log is append-only by convention with restricted permissions; it is not tamper-evident against a local administrator.
- No control is complete until it is implemented and tested. See [docs/security/controls.md](docs/security/controls.md).

## Installation prerequisites

- Rust stable (edition 2024, minimum Rust 1.89) with `cargo`, `rustfmt` and `clippy`.
- A supported operating system for the CLI: Linux, macOS or Windows.
- No mail account, credential or network access is needed for the foundation tests.

## Build instructions

```sh
cargo build --workspace
cargo run -p aethermail-app -- --help
cargo run -p aethermail-app -- --version
cargo run -p aethermail-app -- status
cargo run -p aethermail-app -- --safe-mode status
cargo run -p aethermail-app -- mock-mailbox
```

`Cargo.lock` is committed for reproducible application builds. Do not run the storage commands with real mailbox data: the SQLite store is plaintext.

## Testing instructions

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
```

Unit tests cover domain validation, reducer transitions and empty states, configuration parsing, security defaults, safe mode, policy enforcement, keybinding conflicts and inheritance, localisation fallback, mock mail data and redaction of sensitive diagnostic values. No test uses a real mailbox or network service.

## Repository architecture

```text
Cargo.toml, Cargo.lock, rust-toolchain.toml
crates/
  app/           CLI bootstrap, tracing setup and keymap config
  core/          domain models, reducer, configuration, policy/audit storage guard
  security/      policy, permissions, audit, prompt firewall, attachment policy, redaction
  keymap/        parsed key strokes, trie validation and mode-scoped bindings
  ui/            terminal-independent localized view models
  storage/       local SQLite storage, migrations and FTS5 search
  mail/          mailbox interface and deterministic mock mailbox
  ai/            AI provider interface only; no provider in Phase 1
  localization/  locale identifiers, English messages and fallback
configs/         default.toml and keybindings.toml
docs/            architecture, threat model, roadmap, ADRs, security controls and review records
tests/           future cross-layer tests (current tests live with their crates)
.github/         CI workflows, Dependabot and pull request template
```

Dependency direction: `app -> core/security/keymap/mail`; `core -> security/storage/localization`; `mail` uses `core`; `ui` uses `core` and `localization`; no cycles. Only `aethermail-core` may depend directly on `aethermail-storage`, enforced by a workspace test. See [docs/architecture.md](docs/architecture.md) and [docs/adr/ADR-001-foundation.md](docs/adr/ADR-001-foundation.md).

## Contribution information

Contributions use the Developer Certificate of Origin (DCO). Sign off every commit with `git commit -s`. There is no CLA; contributors keep copyright in their contributions. Read [CONTRIBUTING.md](CONTRIBUTING.md), [GOVERNANCE.md](GOVERNANCE.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) and [SECURITY.md](SECURITY.md).

## Roadmap

Phase 1 delivers the secure local foundation only. Later phases add the terminal interface (Ratatui), encrypted local storage before real mail access, sync and mail providers, AI safety controls before AI features, desktop (Tauri), mobile (Flutter) and web (Next.js) clients. See [ROADMAP.md](ROADMAP.md) and [docs/roadmap.md](docs/roadmap.md).

## Honest limitations

- The application is **not production-ready**.
- No real email account, network transport, OAuth, token rotation, encryption, plugin loader or AI provider exists.
- The SQLite store is unencrypted; do not store real mail.
- Full RTL layout, accessibility verification and translations beyond English are not implemented.
- The terminal UI is not implemented; the UI crate contains view models only.
- Attachment sandboxing, malware scanning and HTML email rendering are not implemented.
- CI workflows are configured but have not been run in this workspace; branch protection and repository settings are not verified.
- The prompt firewall baseline is not a complete injection defence.

## Licence and trademarks

Code is licensed under [Apache-2.0](LICENSE). See [NOTICE](NOTICE). The AetherMail AI name and logo are project trademarks and are not licensed under Apache-2.0; see [TRADEMARKS.md](TRADEMARKS.md).
