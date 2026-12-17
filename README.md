# AetherMail AI

Secure, AI-assisted email for the terminal. Built in Rust around a security-first core.

> **Status: foundation slice with local storage.** This repository does not read or send mail yet. OAuth login, IMAP/SMTP, AI providers, PGP, attachments, plugins, mail sync and the terminal UI are not implemented. The core opens the SQLite store in standard mode through a policy and audit guard. The CLI has `storage` commands for add, list, show, search and delete. They call only the core guard. Do not use it with a real mailbox.

## What works now

- Apache-2.0 licence, DCO contribution process and BDFL governance.
- A Rust workspace with `aethermail-core`, `aethermail-security`,
  `aethermail-storage` and `aethermail-cli`.
- A local SQLite storage layer with versioned migrations, a message repository,
  account-scoped records, FTS5 search and paginated folder listing. The core
  opens it in standard mode through a policy and audit guard. The CLI has
  `storage` commands for add, list, show, search and delete that call the core
  guard. CLI output escapes terminal control characters.
- Built-in capability policy. Core mail capabilities are allowed; storage access checks `mail.sync`. All AI, plugins and telemetry are denied by default.
- A local append-only audit log in JSON Lines format.
- `--safe-mode`: denies every capability, including mail and AI.
- A `SecretStore` interface and operating-system credential store backend for macOS Keychain, Windows Credential Manager and Linux Secret Service. It is not wired into startup or the CLI yet.

## Quick start

Rust stable (edition 2024, minimum Rust 1.89) is required.

```sh
cargo run -p aethermail-cli -- status
cargo run -p aethermail-cli -- --safe-mode status
cargo run -p aethermail-cli -- policy
cargo run -p aethermail-cli -- audit --limit 10
cargo run -p aethermail-cli -- storage list account-1 INBOX
cargo run -p aethermail-cli -- storage show account-1 m1
cargo run -p aethermail-cli -- storage search account-1 invoice
cargo run -p aethermail-cli -- storage delete account-1 m1
cargo test --workspace --all-targets --locked
```

`storage add` reads one JSON message object from standard input (`cargo run -p
aethermail-cli -- storage add < message.json`). Message text never goes in
command-line arguments. Safe mode denies every `storage` command.

The audit log lives in the platform data directory under `aethermail/audit.jsonl` (`~/.local/share/aethermail/` on Linux, `~/Library/Application Support/aethermail/` on macOS, `%LOCALAPPDATA%\aethermail\` on Windows). Set `AETHERMAIL_DATA_DIR` to override it. On Unix, a new data directory uses mode `0700` and the log file uses mode `0600`.

## Policy decisions

These are built-in decisions, not a feature list:

| Capability  | Standard | Safe mode |
| ----------- | -------- | --------- |
| `mail.sync` | allow    | deny      |
| `mail.send` | allow    | deny      |
| `ai.local`  | deny     | deny      |
| `ai.cloud`  | deny     | deny      |
| `plugins`   | deny     | deny      |
| `telemetry` | deny     | deny      |

## Repository layout

- `core/`, `security/`, `storage/`, `cli/`: current workspace members.
- `mail/`, `ai/`, `search/`, `localization/`, `sdk/`: planned layers with README notes only. They contain no implementation yet.
- `desktop/`, `mobile/`, `web/`: future clients. Not started.
- `docs/`, `tests/`, `infrastructure/`: documentation, future cross-layer tests and operational assets.

See [docs/architecture/overview.md](docs/architecture/overview.md) for the frozen layer boundaries, [ROADMAP.md](ROADMAP.md) for the build order and proposed release plan, and [CONSTITUTION.md](CONSTITUTION.md) for the proposed mission, safety gates and open-source rules. See [docs/documentation-map.md](docs/documentation-map.md) for the documentation map and the meaning of status words.

## Security status

Do not treat this slice as production ready. It has no end-to-end encryption and makes no enterprise compliance claim. The SQLite store is unencrypted. Do not store real mail in it yet. See [docs/security/controls.md](docs/security/controls.md) for the exact status of each required control. The local audit log is append-only by convention, not tamper-evident against a local user with file access.

## Contributing

Contributions use the Developer Certificate of Origin (DCO). Sign off every commit with `git commit -s`. You keep copyright in your contributions. Read [CONTRIBUTING.md](CONTRIBUTING.md) and [GOVERNANCE.md](GOVERNANCE.md).

## Licence and trademarks

Code is licensed under [Apache-2.0](LICENSE). The AetherMail AI name and logo are project trademarks and are not licensed under Apache-2.0. See [TRADEMARKS.md](TRADEMARKS.md).
