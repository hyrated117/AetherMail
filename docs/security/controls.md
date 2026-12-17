# Security Controls Status

This page is the source of truth for what exists in the code. If a control is not marked **Implemented**, do not describe it as working.

The current repository is a foundation slice. It does not read or send mail,
call AI models, open attachments, load plugins or provide end-to-end
encryption. It now includes an unencrypted local SQLite store for message
records and an OS credential store backend for secrets. No command or startup
flow uses the secret store yet.

| Control | Status | Notes |
| ------- | ------ | ----- |
| Prompt firewall | Not implemented | No AI provider exists. AI code must pass through this gate before it is added. |
| AI output validation | Not implemented | No model output is accepted or rendered. |
| Attachment sandbox | Not implemented | No attachment is downloaded, opened or previewed. |
| PKCE OAuth | Not implemented | No sign-in flow exists. |
| Token rotation | Not implemented | No tokens are requested or stored. Rotation will depend on what each provider supports. |
| Native secret storage | Implemented, OS credential store | The `SecretStore` trait, redacted value type and `OsSecretStore` backend exist in `security/`. The backend uses macOS Keychain, Windows Credential Manager or Linux Secret Service. It is not wired into core startup or the CLI yet, and no command reads or writes secrets. Headless Linux without Secret Service returns `Unavailable`. |
| Encrypted storage | Roadmap | Not implemented. The SQLite storage layer exists and is unencrypted. Do not store real mail until encryption is added. |
| Storage file permissions | Implemented, Unix only | The database and its WAL, shared-memory and journal sidecar files are checked and set to mode `0600` before opening, before each storage operation and after storage operations. A tampered sidecar blocks the operation. This does not encrypt the data. |
| Storage account scoping | Implemented, core guard and CLI | `MessageRepository::search`, `list`, `get` and `delete` filter by account; listing also filters by folder. Core storage calls audit the account. The CLI has `storage add`, `list`, `show`, `search` and `delete` commands that call the core guard. CLI output escapes terminal control characters in message fields, bodies and audit details. |
| Storage policy and audit gate | Implemented, core guard and CLI | Core checks `mail.sync` before opening storage and before each read or write. It appends `storage_opened`, `storage_read`, `storage_write` or `storage_denied` events. A workspace test fails if any other crate depends directly on `aethermail-storage`. The CLI storage commands call only the core guard, and safe mode denies them. |
| Capability-based plugins | Not implemented | Capability identifiers and built-in deny-by-default policy decisions exist. There is no plugin loader. |
| Startup configuration validation | Implemented, foundation scope | Startup rejects an explicit empty data directory before policy, audit or storage. The policy is built in and there is no config file loader yet. |
| Safe Mode recovery | Implemented, foundation scope | `--safe-mode` denies all capabilities. There are no plugins or user configuration files to disable yet. |
| Audit service | Implemented, local foundation | Writes JSON Lines events to `audit.jsonl`. On Unix, a new directory is `0700`, the log file is `0600`, and symlinked data directories or log files are rejected. It records startup and storage access events. It is not tamper-evident against a local user and is not a remote or enterprise audit service. |
| Policy engine | Implemented, built-in only | Evaluates six capabilities. Standard mode allows mail sync and mail send only; local AI, remote AI, plugins and telemetry are denied. Safe mode denies all. There is no policy file or runtime update. |
| Opt-in telemetry | Not implemented | No telemetry code or endpoint exists. The telemetry capability is denied by default. |
| Supply-chain enforcement | Partially configured | Pinned GitHub Actions commit SHAs, committed `Cargo.lock`, cargo-deny policy, a `cargo audit` CI job that uses the pinned RustSec `audit-check` action, Dependabot and DCO workflow are in the repository. GitHub branch protection, secret scanning and required checks still need repository settings, and the workflows have not run yet. |
| Immutable security keybindings | Not implemented | No TUI or keymap system exists. |
| Signed releases | Workflow prepared, not run | `.github/workflows/release.yml` builds Linux x86_64, creates SHA-256 checksums and signs artifacts with Sigstore cosign in keyless mode. No release has been made. Tag protection and release approvals still need repository settings. |
| SBOM generation | Workflow prepared, not run | The release workflow generates an SPDX JSON SBOM with Anchore Syft and attaches it to the release. No SBOM has been published yet. |

## Claims to avoid

- Do not call this slice end-to-end encrypted. Transport encryption, OAuth and PGP do not exist yet.
- Do not call the local SQLite store encrypted. It is plaintext on disk.
- Do not call storage account scoping a complete access control. It is an API filter, a core guard and thin CLI commands. The store is still plaintext and has no user login.
- Do not call the local audit log secure against a local administrator. It is an append-only file with restricted permissions.
- Do not call the policy engine a full policy service. It has compiled-in defaults and no configuration loader.
- Do not call the OS secret store a vault or claim it protects secrets from a fully compromised user session. It stores credentials in the OS credential store and is not wired to any command yet.
- Do not list passkeys, MFA, malware scanning, compliance reports or a security score. None of those features exist.

## GitHub settings still needed

These are repository settings, not files:

- Protect `main`: require pull requests, the CI and DCO checks, and review from code owners.
- Enable secret scanning and push protection.
- Enable private vulnerability reporting.
- Restrict who can create release tags, or require approval for the release environment.
- Confirm CodeQL code scanning is enabled for the repository.
