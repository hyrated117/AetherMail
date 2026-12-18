# Architecture

## Shared Rust core strategy

All clients use one shared Rust core. Policy, audit, permissions, domain models, reducer logic and local storage boundaries live in the Rust workspace. Clients request actions; they do not decide whether an action is allowed. This prevents security shortcuts per platform and keeps behaviour consistent across terminal, desktop, mobile and web.

Dependency direction:

- `aethermail-app`: CLI parsing and startup bootstrap. Depends on core, security, keymap and mail.
- `aethermail-core`: domain models, pure reducer, validated configuration and the policy/audit storage guard. Depends on security, storage and localization.
- `aethermail-security`: capabilities, permissions, policy engine, audit service, secret-store contract, prompt-firewall interface, attachment-policy interface and redaction.
- `aethermail-keymap`: parsed key strokes, key sequences, scope inheritance, trie validation and lookup.
- `aethermail-ui`: terminal-independent, localized view models. Depends on core and localization. No Ratatui code in Phase 1.
- `aethermail-storage`: local SQLite storage, migrations, FTS5 search and message repository. Only core may depend on it directly.
- `aethermail-mail`: mailbox provider interface and deterministic fictional mock mailbox.
- `aethermail-ai`: AI provider interface and always-disabled provider. No provider adapter in Phase 1.
- `aethermail-localization`: locale parsing, English messages, English fallback and layout direction metadata.

There are no circular dependencies and no microservices.

## Boundaries

- The Rust core holds shared logic.
- Policy decisions are explicit. Denied actions return errors.
- Safe mode denies every capability and ignores custom configuration and keybindings.
- No network service starts in Phase 1. Mock mail data is fixed and uses `.invalid` addresses.
- Storage is plaintext SQLite and is blocked in safe mode. Encryption remains future work.
- Private values use redaction wrappers and never appear in structured diagnostic fields.

## Startup sequence

1. Parse CLI arguments with `clap`.
2. Determine safe-mode status.
3. Load configuration (`configs/default.toml` or explicit path; safe mode forces factory defaults).
4. Validate configuration.
5. Initialize the security policy with validated settings.
6. Initialize application state from the deterministic mock mailbox.
7. Load and validate keybindings (safe mode ignores custom keybindings).
8. Initialize structured logging with `tracing` and `tracing-subscriber`.
9. Start the core application, opening the audit log and optionally the SQLite store.

## Future platform targets

- Terminal: Ratatui
- Desktop: Tauri
- Mobile: Flutter
- Web: Next.js

These clients are not implemented in Phase 1. They will remain thin interfaces over the core. A web client cannot use IMAP or SMTP directly and will need a future server-side or WASM-safe boundary design.

The earlier layer freeze remains in [docs/architecture/overview.md](architecture/overview.md) for historical context; Phase 1 adds the `crates/` workspace layout and foundation crates described here.
