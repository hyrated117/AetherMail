# Security Controls Status

This page is the source of truth for what exists in the code. If a control is not marked **Implemented**, do not describe it as working.

The current repository is Phase 2: a terminal interface over a secure local foundation. It does not read or send mail, call AI models, open attachments, load plugins or provide end-to-end encryption. It includes an encrypted SQLCipher local store for messages, folders, drafts, preferences and attachment metadata, a terminal UI with safe text rendering, and an OS credential store backend used to hold the database key.

| Control | Status | Notes |
| ------- | ------ | ----- |
| Prompt firewall | Baseline interface only | `PromptFirewall` trait and a conservative baseline exist in `crates/security/`. This is not a complete prompt-injection defence. No AI provider exists. |
| AI output validation | Not implemented | No model output is accepted or rendered. The AI crate has interfaces only; its provider is always disabled. |
| Attachment sandbox | Not implemented | No attachment is downloaded, opened or previewed. Attachment metadata (filename, declared type, size) is displayed as escaped text only. A metadata-only `AttachmentPolicy` interface exists and automatic opening is denied by default. |
| PKCE OAuth | Not implemented | No sign-in flow exists. |
| Token rotation | Not implemented | No tokens are requested or stored. Rotation will depend on what each provider supports. |
| Native secret storage | Implemented, OS credential store | The `SecretStore` trait, redacted value type and `OsSecretStore` backend exist in `crates/security/`. The backend uses macOS Keychain, Windows Credential Manager or Linux Secret Service. Core standard-mode startup and confirmed migration use it to store and read the database key under `storage.sqlite.<id>.key`. Safe mode does not call it. Headless Linux without Secret Service fails closed. Tests inject an in-memory store and never touch the real OS store. Subprocess tests use a test-only file store compiled only with the `test-keys` feature; production builds have no key-file switch. A macOS and Windows CI check builds the normal app without `test-keys`, confirms the test key file is ignored, and exercises Keychain and Credential Manager. Both scripts check that a missing key entry stops startup with the fixed error, does not create a replacement key identifier or change the database, and leaves the original key usable. The macOS script also checks that an unusable temporary default Keychain fails closed with a fixed credential-store error (denied or failed). The Windows script does not check locked or denied entries because Credential Manager has no per-entry lock state and no safe non-interactive deny switch for CI. No native run is recorded here. |
| Encrypted storage | Implemented, Linux verified | SQLCipher 4.20.0 community with bundled OpenSSL 3.6.3 encrypts database pages, FTS5 shadow tables, WAL frames and rollback journal pages. Pinned settings: page size 4096, HMAC-SHA512, PBKDF2-HMAC-SHA512, 256000 iterations, plaintext header size 0, raw 256-bit key via BLOB literal. Key text and `storage.key-id` use `v1` formats. Missing or wrong keys fail closed. Plaintext databases are rejected at startup until explicit migration succeeds. Native macOS and Windows runs are not verified here. Limits and key handling are in [../storage.md](../storage.md). |
| Plaintext migration | Implemented, Linux verified | `aethermail storage migrate` prints a read-only preview with counts and warnings. `aethermail storage migrate --confirm` takes an exclusive `storage.lock`, verifies and checkpoints the plaintext source, copies known schema version 1 and 2 tables in one transaction, verifies integrity, FTS5 and row values, swaps, verifies the encrypted active file, then deletes old plaintext files. Unknown tables, views, triggers, corrupt sources and wrong keys fail closed. Safe mode denies migration before file or key access. Deleting old files does not guarantee physical erasure. |
| Storage file permissions | Implemented, Unix only | The database, key identifier, `storage.lock` and WAL, shared-memory and journal sidecar files are checked and set to mode `0600` before opening and on storage operations. A tampered sidecar blocks the operation. File permissions are an extra layer; SQLCipher encrypts page content. |
| Storage account scoping | Implemented, core guard and CLI/TUI | Synchronous and asynchronous message, draft, search and folder queries filter by account. Core storage calls audit the account. CLI storage commands call the core guard. The TUI uses core async methods only. |
| Storage policy and audit gate | Implemented, core guard and async repositories | Core checks `mail.sync` before opening storage and before each read or write, including every Phase 2 async method. It appends `storage_opened`, `storage_read`, `storage_write` or `storage_denied` events. Audit details exclude message content, subjects, recipients, draft text, preference values and search queries. A workspace test fails if any other crate depends directly on `aethermail-storage`. Safe mode denies all calls. |
| SQL injection resistance | Implemented, storage | All queries use bound parameters. FTS5 input is converted to quoted literal terms joined with `AND`. Malformed operators are treated as text. Tested with injection attempts in query and account id. |
| Foreign key and transaction integrity | Implemented, SQLx storage | Foreign keys are on for SQLx connections. Related writes use transactions. Schema version is checked before use. Tested for foreign key errors, rollback and schema mismatch. |
| Bounded queries | Implemented, storage and TUI | Message, draft and search lists are clamped to 100 rows. The TUI loads at most 100 message summaries and 50 search results. |
| Terminal output injection | Implemented, UI safe-text renderer | Untrusted mail and metadata text is escaped: ESC, C0/C1 controls, DEL and bidi controls become visible text. Message body is plain text only with a 64,000 character bound. Snapshot security tests cover control characters, bidi, oversized bodies and small terminal sizes. |
| Terminal lifecycle safety | Implemented, TUI | Drop guard restores raw mode, leaves the alternate screen and shows the cursor on normal exit and recoverable errors. Reserved `Ctrl+C` and `Ctrl+Alt+Esc` quit. Event loop polls every 100 ms and avoids busy loops. Startup does not query cursor position. Manual Linux PTY run observed exit 0 and restore sequences. Platform path rules and BackTab/release key handling have unit tests. CI is configured to run formatting, lint, build and tests on macOS and Windows, but those runs and real macOS and Windows terminal runs are not verified. |
| Safe Mode recovery | Implemented, foundation and TUI | `--safe-mode` denies all capabilities, forces factory defaults, ignores custom config, keybindings and stored preferences, does not open storage and shows an empty state. Tested in CLI and session tests. |
| Audit service | Implemented, local foundation | Writes JSON Lines events to `audit.jsonl`. On Unix, a new directory is `0700`, the log file is `0600`, and symlinked data directories or log files are rejected. Records startup, storage access and denials. Not tamper-evident against a local user and not a remote or enterprise audit service. |
| Policy engine | Implemented, foundation scope | Evaluates built-in capability decisions and explicit permissions. Optional features are denied by default, safe mode denies all, and denied calls return explicit errors. There is no dynamic runtime policy service. |
| Opt-in telemetry | Not implemented | No telemetry code or endpoint exists. The telemetry capability is denied by default. |
| Supply-chain enforcement | Partially configured | Pinned GitHub Actions commit SHAs, committed `Cargo.lock`, cargo-deny policy, a `cargo audit` CI job that uses the pinned RustSec `audit-check` action, Dependabot and DCO workflow are in the repository. CI includes database integration and UI snapshot test steps. GitHub branch protection, secret scanning and required checks still need repository settings, and GitHub workflow runs are not verified in this workspace. |
| Immutable security keybindings | Implemented, used by TUI | Keymap crate parses key strokes, validates duplicates, prefixes and inheritance, protects reserved recovery keys and ignores custom keybindings in safe mode. The TUI resolves normal-mode keys through the keymap engine and handles Compose, Search and Palette text input directly. |
| Localisation | Implemented, English only | UI labels, status, errors, help, search and compose text use localisation keys with English fallback. Missing translations and RTL layout are not implemented. |
| Signed releases | Workflow prepared, not run | `.github/workflows/release.yml` builds Linux x86_64, creates SHA-256 checksums and signs artifacts with Sigstore cosign in keyless mode. No release has been made. Tag protection and release approvals still need repository settings. |
| SBOM generation | Workflow prepared, not run | The release workflow generates an SPDX JSON SBOM with Anchore Syft and attaches it to the release. No SBOM has been published yet. |

## Claims to avoid

- Do not call this slice end-to-end encrypted. Transport encryption, OAuth and PGP do not exist yet.
- Do not say the local store survives key loss, migrates plaintext databases automatically, supports unknown plaintext schemas, guarantees physical erasure, or works on headless Linux without Secret Service. Those claims are false.
- Do not call the local audit log encrypted. It is plaintext with restricted permissions. Do not say SQLCipher protects a live session, swap, hibernation or core dumps.
- Do not call storage account scoping a complete access control. It is an API filter, core guard and local UI. The store has no user login.
- Do not call the terminal interface fully accessible or RTL-ready. Accessibility checks and RTL layout are not done.
- Do not call the local audit log secure against a local administrator. It is an append-only file with restricted permissions.
- Do not call the policy engine a full policy service. It uses compiled-in defaults with validated startup settings and has no dynamic runtime policy updates.
- Do not call the OS secret store a vault or claim it protects secrets from a fully compromised user session. It holds the database key, and the OS store may back up or sync entries.
- Do not call attachment metadata display sandboxing. No attachment is opened, downloaded or scanned.
- Do not list passkeys, MFA, malware scanning, compliance reports or a security score. None of those features exist.

## GitHub settings still needed

These are repository settings, not files:

- Protect `main`: require pull requests, the CI and DCO checks, and review from code owners.
- Enable secret scanning and push protection.
- Enable private vulnerability reporting.
- Restrict who can create release tags, or require approval for the release environment.
- Confirm CodeQL code scanning is enabled for the repository.
