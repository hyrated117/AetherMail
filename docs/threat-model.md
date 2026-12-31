# Threat Model

Status: Phase 2 threat model. It records current boundaries and gaps. It claims no certification or complete protection.

## Assets

- Email content, subjects, recipients and attachment metadata.
- Account credentials, OAuth tokens, refresh tokens and API keys.
- AI prompts and selected context.
- Local SQLite data, drafts, preferences and audit events.
- Policy, keybinding and configuration integrity.
- User safety and terminal integrity.

## Actors and entry points

- A local user running `aethermail`.
- Malicious or compromised email content (currently local demo/mock data, future mail access).
- Malicious attachment metadata.
- Untrusted configuration or keybinding files.
- Bad or corrupted local preferences.
- Untrusted repositories, dependencies and CI workflows.
- A future plugin, AI provider or attachment.
- A local process or administrator with file access.

## Threats and current controls

| Threat | Phase 2 control | Status and gap |
| --- | --- | --- |
| Permission bypass in the terminal client | Core async storage guard checks policy and appends audit before every SQLx call; UI never runs SQL | Implemented and tested for Phase 2 operations |
| Unsafe feature defaults | AI, plugins, telemetry, remote images, HTML email and attachment auto-open default off; palette shows disabled reasons | Implemented and tested; optional features have no implementation |
| Recovery blocked by bad config, preferences or storage | Safe mode forces factory defaults, ignores custom config/keybindings/preferences, disables storage and shows an empty state | Implemented and tested |
| Keybinding conflict or reserved-key override | Parsed key sequences, trie validation, duplicate/prefix/inheritance checks and reserved keys; TUI text modes handle input directly | Implemented and tested |
| Terminal escape injection from mail or search results | UI safe-text renderer and CLI helpers escape ESC, C0/C1 controls, DEL and bidi controls; CLI pagination cursor values are shell-quoted; HTML, remote images and scripts are never rendered | Implemented and tested in snapshot, security and CLI tests |
| Oversized message or terminal overflow | Body bound of 64,000 chars, wrapped rendering, attachment row cap and small terminal size tests | Implemented and tested |
| Terminal left unusable after exit or error | Drop guard restores raw mode, leaves alternate screen and shows cursor; `Ctrl+C` handled; no cursor-position query in startup | Implemented; tested with Linux PTY run. macOS/Windows not verified |
| Unsafe attachment metadata | Filename, declared type and size are escaped before display; attachments never opened or executed | Implemented for metadata display; no sandbox or malware scan exists |
| Sensitive values in logs or audit details | Audit details hold operation, message/draft id, folder and limit; account identifiers use the fixed `account=redacted` placeholder; queries, content, subjects, recipients, preference values and drafts are excluded | Implemented and tested |
| SQL injection in storage or search | Parameterised SQL everywhere; search terms quoted and joined with `AND`; account filter bound | Implemented and tested including injection attempts |
| FTS5 malformed syntax or runaway results | Query builder treats input as literal terms; lists and search clamped to 100 rows; TUI requests at most 50 search results | Implemented and tested |
| Foreign key or partial write corruption | `PRAGMA foreign_keys=ON`; related writes use transactions; schema version checked before use | Implemented and tested including rollback |
| Database replaced or destroyed automatically | Missing file is created; corrupt, invalid, locked or mismatched schema returns explicit error; no automatic deletion | Implemented; recovery steps documented |
| Draft loss on accidental exit | Dirty compose asks before discarding; drafts save with explicit `Ctrl+S` and transactional upsert | Implemented and tested; no autosave |
| Local data at rest | SQLCipher page encryption for database, FTS5 index and sidecars; key in OS credential store; key identifier file; Unix permissions; policy/audit guard | **Implemented on Linux; native macOS (ARM64 and x86_64) and Windows (x86_64) CI checks passed in runs 51017968280 and 51053316458, including release builds in run 51053316458.** First key identifier and credential-store key creation are serialized under the exclusive `storage.lock`. Explicit confirmed migration from known plaintext schemas verifies copies before cleanup. The CLI writes a passphrase-encrypted backup file, restores a key from a recovery phrase or backup file, and rotates the key with a verified temp-file swap. Plaintext recovery phrase output is disabled. These key paths are verified on Linux and by native CI checks, including recovery and process-crash rotation recovery. Loss of the key without a backup means loss of the data. Live-session, swap and core-dump exposure remains |
| Plaintext migration | Explicit preview and `--confirm`; exclusive `storage.lock`; known table inventory; integrity, FTS5, schema and row verification; encrypted active check; old plaintext cleanup | **Implemented on Linux; native macOS (ARM64 and x86_64) and Windows (x86_64) CI checks passed in runs 51017968280 and 51053316458.** Native checks cover preview, confirmed migration from a fixed schema version 1 fixture and crash migration recovery; run 51053316458 also passed release app builds. Automatic migration never runs. Unknown schemas fail closed. Deletion does not guarantee physical erasure from backups, snapshots or free space |
| Audit log tampering | Append-only convention, restricted Unix permissions, no-follow append opens and mode changes on the opened file descriptor | Not tamper-evident against a local administrator |
| Credential exposure | `SecretStore` contract, redacted values, OS credential backend, hidden interactive secret input, exclusive storage lock for recovery | Wired into encrypted storage startup and the key backup, recovery and rotation commands. Recovery holds the exclusive `storage.lock` across verification and the credential-store write. Interactive recovery phrase and backup passphrase prompts disable terminal echo. The key is passed to SQLCipher without SQL, logs or audit details. OS credential store compromise is out of scope |
| Supply-chain compromise | Committed lockfile, pinned workflow actions, Dependabot, cargo-deny and cargo-audit workflow configuration | CI runs 51017968280 and 51053316458 passed on Linux, macOS (ARM64 and x86_64) and Windows, including release app builds in run 51053316458; branch protection and required-check settings are enabled and verified via GitHub API on 2026-12-31 ([repository settings](ci-and-repository-settings-checklist.md#repository-settings)) |
| Prompt injection | Conservative baseline prompt firewall interface | Interface only; not a complete defence; no AI provider exists |

## Out of scope or not implemented in Phase 2

- Real account access, OAuth/PKCE, IMAP/SMTP, mail sync and sending.
- Attachment sandboxing, malware scanning and HTML sanitisation.
- End-to-end encryption, PGP, custom cryptography, automatic migration, unknown-schema migration and automatic key backup or rotation.
- Plugin loading and permissions.
- AI provider calls and telemetry.
- Full RTL layout, translations beyond English and accessibility verification.
- macOS and Windows terminal verification.
- Compliance claims for GDPR, CCPA or other regimes.

## Security reporting

Follow [SECURITY.md](../SECURITY.md). Do not include real mailbox data or secrets in reports.
