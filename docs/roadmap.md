# Roadmap

This page summarises the implementation roadmap. The full proposed release plan is in [ROADMAP.md](../ROADMAP.md).

## Phase 1 — Secure foundation (done)

- Rust workspace with clear crate boundaries.
- Domain models, pure reducer and validated configuration.
- Security policy, explicit permissions, safe mode and baseline interfaces.
- Keymap validation, mock mailbox, localisation foundation and structured logging with redaction.
- Local SQLite message repository with FTS5, policy and audit guard.
- Apache-2.0, DCO and CI configuration.

## Phase 2 — Terminal interface, local storage and search (current, implemented)

- Ratatui and Crossterm terminal application with responsive three-pane, two-pane and one-pane layouts.
- Keyboard navigation, command palette, help overlay, search view and compose view.
- SQLite migration 2 with accounts, folders, drafts, preferences and attachment metadata.
- Async SQLx repositories behind the core policy and audit guard.
- SQLite FTS5 search over subject, sender, recipients and body.
- SQLCipher encrypted local storage with a key in the operating-system credential store and a `storage.key-id` identifier file.
- Explicit plaintext migration with preview, confirmation, verification, old-file cleanup, fixed errors and `storage.lock` coordination.
- Key backup, recovery and rotation through `aethermail storage key` CLI commands: passphrase-encrypted backup file, phrase or file recovery, safe-mode recovery, and rotation with a verified temp-file swap. Plaintext recovery phrase output is disabled. Verified on Linux and by native macOS (ARM64 and x86_64) and Windows (x86_64) CI checks (runs 51017968280 and 51053316458), including release app builds.
- Local draft saving, reopening and discard confirmation.
- Preferences restore for folder, locale, theme, view and account.
- Safe mode empty state with storage disabled.
- TestBackend snapshots, storage and search integration tests, security tests and session tests.
- Documentation and CI runs all workspace test targets, including database and snapshot tests.

Phase 2 is still not production-ready. Storage is encrypted, has explicit confirmed migration from known plaintext schemas, and has CLI key backup, recovery and rotation verified on Linux and by native macOS (ARM64 and x86_64) and Windows (x86_64) CI checks (runs 51017968280 and 51053316458), including confirmed plaintext migration, crash recovery and release app builds. Clean-tree Syft SBOM check passed locally; the CI `sbom` job passed in run 51068294248; the release validation check is added but not run; no SBOM published yet. The slice 3 entry gates are still open. Real mail is not supported, and headless Linux without Secret Service fails closed.

## Next priorities (Phase 3 and later)

1. Keep the clean-tree Syft SBOM check and CI/release SPDX validation passing, and close the remaining slice 3 entry gates: licence and notice decisions, the OpenSSL provider review, `cipher_memory_security`, native macOS and Windows spike runs, and slice 2 key-contract merge. Obtain Project Owner plan approval separately. Also extend migration recovery beyond the documented states. Keep real mail access blocked until those controls and gates pass.
2. Attachment sandbox and malware scanning before attachment preview, opening or archives.
3. Real account access with PKCE OAuth, native secret storage, token rotation and sync adapters.
4. AI safety controls: prompt firewall hardening, output validation, explicit consent and audit before any AI provider.
5. Accessibility verification, full RTL layout and translation tests beyond English.
6. Desktop client with Tauri, mobile client with Flutter and web client with Next.js, each over the shared core.
7. Releases with signed artifacts, checksums, SBOM, release notes and security scan results.

## Platform targets

- Terminal: Ratatui (Phase 2)
- Desktop: Tauri (planned)
- Mobile: Flutter (planned)
- Web: Next.js (planned)

No dates or release promises are set here.
