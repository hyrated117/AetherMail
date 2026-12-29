# Changelog

All notable changes to this project are recorded in this file. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses semantic versioning for releases.

## [Unreleased]

### Added

- Apache-2.0 licence, `NOTICE`, DCO contribution terms, BDFL governance and trademark policy.
- Frozen repository layout for the Rust core, security, storage, mail, AI, search, localization, SDK and platform clients.
- Cargo workspace with `aethermail-core`, `aethermail-security`,
  `aethermail-storage`, `aethermail-mail`, `aethermail-ai`,
  `aethermail-localization`, `aethermail-keymap`, `aethermail-ui` and
  `aethermail-app`.
- SQLCipher-encrypted SQLite storage crate with versioned migrations, a message
  repository, FTS5 search, account-scoped get, delete and search, paginated
  mailbox listing, and explicit plaintext migration.
- Terminal UI with keyboard navigation, command palette, help overlay, search
  and compose views. Untrusted text is escaped before display.
- Core storage guard that checks `mail.sync`, writes storage access audit events
  and opens the local store in standard mode.
- Startup config validation rejects an explicit empty data directory before
  policy and audit startup.
- Built-in capability policy, local JSON Lines audit log and safe mode.
- `SecretStore` interface and `OsSecretStore` backend for macOS Keychain,
  Windows Credential Manager and Linux Secret Service. Core startup and
  confirmed migration store and read the database key through the OS credential
  store. Safe mode does not call it.
- CLI commands `status`, `policy`, `audit` and `storage`. The `storage` commands are `add` (one JSON message on standard input), `list`, `show`, `search` and `delete`. They call only the core guard, so policy and audit checks apply.
- Key backup, recovery and rotation through `aethermail storage key` CLI commands: write or read a passphrase-encrypted backup file (Argon2id and XChaCha20-Poly1305), check a phrase or file against the active key, recover from a phrase or file in safe mode after checking the key against the active database read-only, and rotate the key after `--confirm` with a crash-safe verified temp-file swap. Rotation keeps the old database and a pending credential-store entry until the new key is saved, and the next run completes or rolls back an interrupted rotation. Recovery phrases and backup passphrases are read from standard input. Verified on Linux and by native macOS (ARM64 and x86_64) Keychain and Windows Credential Manager CI checks (runs 51017968280 and 51053316458).
- Native macOS (ARM64 and x86_64) and Windows (x86_64) CI checks cover key recovery, confirmed plaintext migration from a fixed schema version 1 fixture, process-crash recovery for rotation and migration, and release app builds on macOS and Windows (runs 51017968280 and 51053316458).
- Clean-tree SPDX SBOM check using Syft v1.57.2 and `scripts/check-spdx-sbom.py`; CI and release workflows now generate and validate `dist/aethermail-linux-x86_64.spdx.json` for `sqlcipher-src` and `openssl-src`. The CI `sbom` job passed in run 51068294248; the release workflow has not run and no SBOM has been published.
- Manual `workflow_dispatch` dry-run mode for the Release workflow. It runs tests, dependency policy, SBOM generation, release build, checksums and keyless Sigstore signing without publishing a GitHub release, then uploads the signed files as a 7-day workflow artifact. Manual release runs publish only from a `v*` tag ref through a separate `publish` job with only `contents: write`.
- Release workflow `Security audit` job using the pinned RustSec `audit-check` action, with only `contents: read` and `checks: write`. The build and sign job depends on it and has only `contents: read` and `id-token: write`, so neither job can publish with `github.token`; only the release-only `publish` job has `contents: write`. `cargo audit` and `cargo deny check` scan locked dependencies and do not replace CodeQL.
- Project roadmap in `ROADMAP.md`.
- GitHub Actions for CI, CodeQL, DCO checks and releases, plus a cargo-deny policy and Dependabot configuration. CI also checks the security crate for the macOS and Windows keyring targets.

### Security

- Plaintext recovery phrase output is disabled. `aethermail storage key backup-phrase` checks policy and prints a fixed disabled message after the safe-mode and policy check. Existing recovery phrases still work with `check-phrase` and `recover-phrase`.
- Key recovery holds the exclusive `storage.lock` across database verification and the credential-store write, so it cannot race with rotation. Interactive recovery phrase and backup passphrase prompts disable terminal echo. Backup files are created with mode `0600` at open time on Unix, and backup reads accept only the fixed backup file size.
- Safe mode denies every capability, including the CLI storage commands.
- Storage access checks `mail.sync` and writes an audit event before each read
  or write.
- CLI output escapes terminal control characters in storage results and audit
  details to prevent terminal escape injection. `storage add` reads message
  JSON from standard input so message text does not go in command-line
  arguments, and parse errors show only the line and column.
- A workspace test fails if any crate except `aethermail-core` depends directly
  on `aethermail-storage`.
- SQLite sidecar files, including WAL, shared-memory and journal files, are
  checked and restricted to mode `0600` on Unix before open, before each
  storage operation and after each storage operation. A tampered sidecar
  blocks reads and writes.
- AI (local and remote), plugins and telemetry are denied by default.
- SQLCipher encrypts database pages, FTS5 shadow tables, WAL frames and
  rollback journal pages. Missing or wrong keys fail closed. Plaintext
  databases are rejected until explicit migration succeeds.
- OS secret-store errors use fixed messages and never include secret values or
  raw platform text.
- First database key and key identifier creation hold the exclusive `storage.lock`, so concurrent first starts or plaintext migrations cannot overwrite the same credential. Plaintext audit details replace account identifiers with `account=redacted`. Audit log append opens use `O_NOFOLLOW` and set mode `0600` on the opened file descriptor, so a path swap cannot redirect writes or permission changes. The audit log is not tamper-evident.
- CLI output escapes Unicode bidi controls in single-line fields and bodies, matching the terminal UI. Pagination cursor values are shell-quoted before printing, so crafted message metadata cannot inject shell syntax when pasted.
- Key backup, recovery and rotation use fixed error text and expose no key, phrase, passphrase or path. Recovery phrases and backup passphrases are read from standard input, not command-line arguments, so they do not appear in shell history or process lists. Audit failures stop recovery. A failed backup or a failed recovery that does not match the active database leaves the active database and credential-store key unchanged. `rotate` without `--confirm` only warns and changes nothing. Backup checks are read-only and reject a stale backup with `backup key does not match the active database key`. Recovery checks the recovered key against the active database and rejects a wrong key with `recovered key does not match the active database`. Interrupted rotation is completed or rolled back on the next run from the pending credential-store entry, with `stage=rotation-recovery` audit events. Invalid check input fails with `recovery phrase is invalid`, `backup file is invalid`, `backup passphrase is invalid` or `backup file operation failed` instead of `storage is unreadable`.
- Mail, OAuth, AI, PGP, attachments and plugins are not implemented.
