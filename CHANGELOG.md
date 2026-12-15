# Changelog

All notable changes to this project are recorded in this file. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses semantic versioning for releases.

## [Unreleased]

### Added

- Apache-2.0 licence, `NOTICE`, DCO contribution terms, BDFL governance and trademark policy.
- Frozen repository layout for the Rust core, security, storage, mail, AI, search, localization, SDK and platform clients.
- Cargo workspace with `aethermail-core`, `aethermail-security`,
  `aethermail-storage` and `aethermail-cli`.
- SQLite storage crate with versioned migrations, a message repository, FTS5
  search, account-scoped get, delete and search, and paginated mailbox listing.
- Core storage guard that checks `mail.sync`, writes storage access audit events
  and opens the local store in standard mode.
- Startup config validation rejects an explicit empty data directory before
  policy and audit startup.
- Built-in capability policy, local JSON Lines audit log and safe mode.
- `SecretStore` interface and `OsSecretStore` backend for macOS Keychain,
  Windows Credential Manager and Linux Secret Service. The backend is not
  wired into core startup or the CLI yet.
- CLI commands `status`, `policy`, `audit` and `storage`. The `storage` commands are `add` (one JSON message on standard input), `list`, `show`, `search` and `delete`. They call only the core guard, so policy and audit checks apply.
- Project roadmap in `ROADMAP.md`.
- GitHub Actions for CI, CodeQL, DCO checks and releases, plus a cargo-deny policy and Dependabot configuration. CI also checks the security crate for the macOS and Windows keyring targets.

### Security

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
- The SQLite store is unencrypted. Encryption remains roadmap work.
- OS secret-store errors use fixed messages and never include secret values or
  raw platform text.
- The audit log uses private permissions on Unix. It is not tamper-evident.
- No mail, OAuth, AI, PGP, attachment, plugin or TUI code exists in this slice.
