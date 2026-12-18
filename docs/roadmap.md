# Roadmap

This page summarises the implementation roadmap. The full proposed release plan is in [ROADMAP.md](../ROADMAP.md).

## Phase 1 — Secure foundation (current)

- Rust workspace with clear crate boundaries.
- Domain models, pure reducer and validated configuration.
- Security policy, explicit permissions, safe mode and baseline interfaces.
- Keymap validation, mock mailbox, localisation foundation and structured logging with redaction.
- Existing local SQLite storage slice with policy and audit guard.
- Apache-2.0, DCO and CI configuration.

Phase 1 is a foundation, not a production mail client.

## Next priorities

1. Encrypted local storage and key-lifecycle work before any real account, token or message is stored. Keep real mail access blocked until the encryption gate passes.
2. Terminal interface with Ratatui, accessibility checks and RTL-ready layout.
3. Sync design and provider-neutral mail adapters with PKCE OAuth and native secret storage.
4. AI safety controls: prompt firewall hardening, output validation, consent and audit before any AI provider.
5. Attachment sandbox and capability-based plugins before preview, opening or loading.
6. Desktop client with Tauri, mobile client with Flutter and web client with Next.js, each over the shared core.
7. Releases with signed artifacts, checksums, SBOM, release notes and security scan results.

## Platform targets

- Terminal: Ratatui
- Desktop: Tauri
- Mobile: Flutter
- Web: Next.js

Desktop, mobile and web applications are not part of Phase 1. No dates or release promises are set here.
