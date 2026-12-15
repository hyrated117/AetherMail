# Roadmap

AetherMail AI aims to be a trusted, secure, accessible, reliable and maintainable open-source email platform. It does not aim to have the most features, the most AI or the most integrations. The code is open source under Apache-2.0, and users keep the rights that licence gives them: use, modify, fork, distribute, sell services around the code and build commercial products on it.

The project can sustain itself with an open core or paid services around the open-source code. Such services must not remove the rights that Apache-2.0 gives users.

The source of truth for security status is [docs/security/controls.md](docs/security/controls.md). Do not describe a control as working until it is implemented and verified.

## Current status

The repository is a foundation slice. It does not read or send mail, use AI providers, open attachments, load plugins or provide a graphical, mobile or web client.

What exists now:

- Rust workspace with `aethermail-core`, `aethermail-security`, `aethermail-storage` and `aethermail-cli`.
- SQLite storage with migrations, FTS5 search, account scoping and paginated listing. The core storage guard checks `mail.sync` and writes audit events. The CLI has `storage add`, `list`, `show`, `search` and `delete` commands that use the guard.
- Built-in policy engine, local JSON Lines audit log and `--safe-mode`.
- `SecretStore` trait and OS credential store backend for macOS Keychain, Windows Credential Manager and Linux Secret Service. It is not wired into startup or the CLI yet.
- Startup configuration validation that rejects an empty data directory before policy and audit startup.
- CI checks the `aethermail-security` crate for the macOS and Windows keyring targets.
- Governance files under Apache-2.0, DCO workflow, CodeQL, pinned actions, cargo-deny policy and Dependabot.
- Release workflow prepared with checksums, Sigstore signing and an SPDX JSON SBOM. No release has been made.

## Build order

1. **Finish the foundation.** Keep security boundaries, tests and checks strong. Do not wire new features around policy or audit.
2. **Core and terminal client.** Add a keyboard-only terminal interface and grow the CLI storage commands. Add fast local search, offline access and instant startup. Add multilingual, RTL and accessible output from the start. Add screen reader support and a high-contrast mode when the interface exists.
3. **Mail providers and identity.** Add IMAP, SMTP, Gmail and Microsoft 365. Use PKCE OAuth. Add refresh token rotation. Wire the native secret store into the login flow.
4. **Regional compliance layer.** Design and add controls for GDPR, UK GDPR, the Australian Privacy Act and CCPA. This layer should support regional policy, data residency, retention limits, export, deletion, consent and auditable access. It must not claim legal compliance before implementation, tests and legal review.
5. **AI safety baseline.** Add the prompt firewall, AI output validation and user consent first. Only then add local and remote AI providers. AI stays denied by default.
6. **Attachments and plugins.** Add an attachment sandbox before attachment preview or opening. Add the capability-based plugin system with deny-by-default permissions. Make security shortcuts immutable.
7. **Clients.** Ship a desktop client, then mobile, then web. Each client stays a thin interface over the same Rust core logic.
8. **Releases.** Every release needs signed artifacts, checksums, an SBOM, release notes and a security scan. Run the prepared pipeline and verify each item before the first public release.

## Release requirements

Each public release must include:

- Signed artifacts.
- SHA-256 checksums.
- An SBOM.
- Release notes.
- A security scan result.

The workflow already prepares checksums, keyless Sigstore signing and an SBOM on Linux x86_64. It has not run yet. Tag protection and release approvals remain repository settings.

## Security baseline

The required baseline from day one is tracked in [docs/security/controls.md](docs/security/controls.md). It covers:

- Prompt firewall.
- AI output validation.
- Attachment sandbox.
- PKCE OAuth.
- Refresh token rotation.
- Native secret storage.
- Capability-based plugins.
- Safe mode recovery.
- Audit service.
- Policy engine.
- Supply chain security.
- Immutable security shortcuts.
- Signed releases.
- SBOM generation.

Some controls exist in a limited form. Many are not implemented yet because the code they protect does not exist. For example, AI code must not be added before the prompt firewall and output validation exist.

## Decision rule

Prefer a smaller trusted system over a larger feature list. Every new feature must respect policy, audit, safe mode, least privilege and the layer boundaries in [docs/architecture/overview.md](docs/architecture/overview.md).
