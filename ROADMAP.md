# Roadmap

AetherMail AI aims to be a trusted, secure, accessible, reliable and maintainable open-source email platform. It does not aim to have the most features, the most AI or the most integrations. The code is open source under Apache-2.0, and users keep the rights that licence gives them: use, modify, fork, distribute, sell services around the code and build commercial products on it.

Status: **Proposed roadmap for v0.1–v1.0.** The
[project constitution](CONSTITUTION.md) records the proposed mission, safety
gates and open-source commitment. Neither document approves a gate. The slice 3
entry gates stay open except the design amendment gate, which the
[closure checklist](docs/superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md)
records as closed.

The project can sustain itself with an open core or paid services around the open-source code. Such services must not remove the rights that Apache-2.0 gives users. See "Open-source commitment and revenue model" below for the component list and the DCO limits.

The source of truth for security status is [docs/security/controls.md](docs/security/controls.md). Do not describe a control as working until it is implemented and verified.

Phase 1 design and status links: [Architecture](docs/architecture.md), [Threat model](docs/threat-model.md), [Phase 1 roadmap](docs/roadmap.md) and [ADR-001 Foundation](docs/adr/ADR-001-foundation.md).

## Current status

The repository is a Phase 2 terminal interface with encrypted local storage and search. It does not read or send real mail, use AI providers, open attachments, load plugins or provide a desktop, mobile or web client. Local storage uses SQLCipher encryption with a key in the operating-system credential store. It rejects plaintext databases until the explicit migration command encrypts them. The CLI can back up the database key as a recovery phrase or passphrase-encrypted file, recover it, and rotate it with a verified temp-file swap. Native macOS (ARM64 and x86_64) and Windows (x86_64) CI checks passed for those key paths, including recovery, crash rotation recovery, confirmed plaintext migration and crash migration recovery (run 51017968280), and run 51053316458 passed the native x86_64 macOS check and release app builds on macOS and Windows. Clean-tree Syft SBOM check passed locally with Syft v1.57.2. Workflow jobs, timeouts and recorded run status are in the [CI and repository settings checklist](docs/ci-and-repository-settings-checklist.md#workflow-run-status). No SBOM has been published yet. The slice 3 plan is not approved, and its entry gates remain open.

What exists now:

- Rust workspace under `crates/` with `aethermail-app`, `aethermail-core`, `aethermail-security`, `aethermail-keymap`, `aethermail-ui`, `aethermail-storage`, `aethermail-mail`, `aethermail-ai` and `aethermail-localization`.
- Domain models, pure reducer and validated configuration in `crates/core`.
- SQLCipher-encrypted SQLite storage in `crates/storage` with migrations, FTS5 search, account scoping and paginated listing. Plaintext databases are rejected at startup until `aethermail storage migrate --confirm` encrypts known schema versions 1 and 2. The core storage guard checks `mail.sync` and writes audit events. The `aethermail-app` package provides the `aethermail` CLI with `storage add`, `list`, `show`, `search` and `delete` commands that use the guard.
- Key backup, recovery and rotation in the `aethermail storage key` CLI commands: passphrase-encrypted backup file, recovery from a phrase or file in standard or safe mode, and rotation with a verified temp-file swap. Plaintext recovery phrase output is disabled. Verified on Linux and by native macOS (ARM64 and x86_64) and Windows (x86_64) CI checks (runs 51017968280 and 51053316458), including recovery, crash recovery and release app builds.
- Ratatui and Crossterm terminal application in `crates/app` and `crates/ui` with keyboard navigation, command palette, help overlay, search and compose views. Keymap validation is in `crates/keymap`, the deterministic mock mailbox is in `crates/mail`, English localisation and fallback are in `crates/localization`, and terminal-independent view models are in `crates/ui`.
- Explicit permissions, built-in policy engine with secure defaults, local JSON Lines audit log and `--safe-mode`. Safe mode denies every capability, ignores custom configuration and keybindings, and does not open storage.
- Structured logging with redaction for private values.
- `SecretStore` trait and OS credential store backend in `crates/security` for macOS Keychain, Windows Credential Manager and Linux Secret Service. Core startup and confirmed migration use it to store and read the database key. Missing, denied or unavailable entries stop startup with fixed errors. Safe mode does not call it.
- Startup configuration validation that rejects an empty data directory before policy and audit startup.
- CI configuration runs formatting, lint, tests, cross-platform security checks, native macOS (ARM64 and x86_64) Keychain and Windows Credential Manager checks, release app builds on macOS and Windows, dependency policy, audit, workflow lint and policy checks, CodeQL and documentation checks. Workflow jobs, job timeouts and recorded run status are in the [CI and repository settings checklist](docs/ci-and-repository-settings-checklist.md#workflow-run-status). Repository settings still need verification.
- Governance files under Apache-2.0, DCO workflow, CodeQL, pinned actions, cargo-deny policy and Dependabot.
- Release workflow prepared with checksums, Sigstore signing, an SPDX JSON SBOM, a separate `cargo audit` security audit job and a separate `publish` job for releases only. A manual `dry-run` mode runs checks, SBOM generation and signing without publishing a release; a `v*` tag push still publishes. No release has been made and no dry-run or test-tag run is recorded.

## Proposed release plan (v0.1–v1.0)

This plan sets release targets. It does not approve a slice, a design or an
entry gate. Start dates and feature scope stay flexible, but the safety gates
below are not optional.

### v0.1 — Terminal

- Terminal interface, local SQLite storage, local search, IMAP, SMTP and
  OAuth2.
- **Encryption before real mail access.** Baseline encrypted local storage
  exists and is verified on Linux and by native macOS (ARM64 and x86_64) and
  Windows (x86_64) CI checks for key backup, key recovery, key rotation,
  confirmed plaintext migration and crash recovery, including native release
  app builds in run 51053316458. SBOM generation now has a passing clean-tree Syft check and a passing CI
  `sbom` job (see [workflow run status](docs/ci-and-repository-settings-checklist.md#workflow-run-status)); the release validation check is added but not
  run, and no SBOM is published yet. The open entry gates
  must close before any real mailbox account, token or message is accessed or
  stored. Until then, mail work uses fixed test data only. The slice 3 plan
  and its open entry gates still govern further work. This roadmap does not
  approve them.
- **Localisation starts here.** Multilingual output, RTL layout and
  accessibility work start with the terminal interface, not later. v0.1 must
  not lock the design to left-to-right English-only text.
- OAuth2 uses PKCE. Secrets go through the native secret store. No token is
  logged or put in command-line arguments.

### v0.2 — AI Summary, AI Reply, localisation and accessibility

- AI Summary and AI Reply.
- **AI safety gates first.** No AI provider adapter and no AI feature may be
  added before the prompt firewall, AI output validation, user consent flow,
  policy checks and audit events exist and pass tests. AI capabilities stay
  denied by default until a recorded policy decision allows them.
- Expand localisation, RTL layout and accessibility coverage. Accessibility is
  tested, not only listed as a goal.

### v0.3 — Desktop app, policies and encryption hardening

- Tauri desktop client as a thin interface over the Rust core.
- Policies: add policy configuration loading and controlled policy updates
  beyond the built-in defaults. Policy, audit and safe mode keep priority.
  Safe mode still denies every capability.
- Encryption hardening: extend encrypted data scope. Native x86_64 macOS and
  release app builds for key backup, key recovery and key rotation passed in
  CI run 51053316458. These key controls exist in the CLI and were verified on
  Linux and by native macOS and Windows CI checks. SBOM generation now has a passing clean-tree Syft check and a passing CI
  `sbom` job (see [workflow run status](docs/ci-and-repository-settings-checklist.md#workflow-run-status)); the release validation check is added but not
  run, and no SBOM is published yet. The remaining slice 3
  gates must pass before real mail access.

### v0.4 — Mobile app, notifications and translation

- Flutter mobile client with a Rust FFI boundary and mobile-native secret
  storage.
- Notifications. They follow policy, privacy and audit rules.
- Translation of message content. This is separate from interface
  localisation. Localisation covers interface text, layout, RTL and
  accessibility.

### v1.0 — Stable release

- Terminal, desktop, mobile and web clients. A web client cannot use IMAP or
  SMTP directly, so it needs an approved server-side boundary or WASM-safe
  subset design before code is written.
- Multilingual, accessible, secure and provider neutral.
- **Provider neutral** means every mail and AI provider follows the same
  capability, policy, audit and safety rules. Provider adapters sit behind
  shared interfaces. No provider gets a shortcut around the core.
- All required security controls are implemented and verified, and the release
  requirements below are met. No compliance or security claim is made before
  that.

## Sync layer design requirement

The proposed plan uses a sync layer for mail synchronisation. The current
architecture freeze in [docs/architecture/overview.md](docs/architecture/overview.md)
does not include a `sync/` layer, and no `crates/sync/` folder exists in the
repository.

Adding a `sync/` layer is an architecture change. It needs a public design
note and approval under [GOVERNANCE.md](GOVERNANCE.md) before the folder, crate
or any sync code is added. The design note must define:

- the boundary between a future `crates/sync/` layer (a planning path only),
  `crates/core/`, `crates/storage/`, `crates/mail/`, `crates/security/` and
  the clients;
- policy, audit and safe-mode checks for every sync action;
- encrypted storage and key access, and how sync never bypasses them;
- offline queue, conflict handling, retries and failure recovery;
- provider-neutral behaviour and tests;
- how real mailbox data stays blocked until the encryption gate passes.

Until that design note is approved, `crates/sync/` is a planning name only. The
existing `mail.sync` capability protects current storage access. It does not
mean mail sync exists.

## Open-source commitment and revenue model

Keep open source genuinely open. The proposed open components are:

- Core
- CLI
- Desktop
- Search
- Security
- Localization

All code currently in the repository is licensed under Apache-2.0. The
proposed list does not include `crates/storage/`, `crates/mail/`, `crates/ai/`,
or the planned `crates/sync/`, `crates/sdk/`, `crates/mobile/` and `crates/web/`
paths. Those components are undecided. Do not describe them as
closed. A public decision is needed before any of them is treated as closed or
paid-only. See the [draft decision note](docs/superpowers/reviews/2026-12-17-open-source-component-decisions.md)
for the trade-offs and open questions. It records no decision.

The DCO sets the limit on this model:

- Contributors keep copyright in their contributions and licence them under
  Apache-2.0. There is no CLA at launch.
- The project cannot relicense existing contributions under different terms
  without permission from the relevant copyright holders.
- A component that is already open under Apache-2.0 stays open for existing
  code unless the rights holders agree otherwise.
- Paid services and an open core may exist around the open code. They must not
  remove the rights Apache-2.0 gives users.

## Required CI checks (target)

The target is that every pull request runs:

- `cargo fmt --check`
- `cargo clippy -- -D warnings`
- `cargo test`
- `cargo audit`
- `cargo deny`
- CodeQL

Current state: `.github/workflows/ci.yml` runs formatting, lint and tests on
Linux, SBOM generation and validation, cross-platform security checks,
`cargo deny`, a `cargo audit` job that uses the pinned RustSec `audit-check`
action, a `workflow-lint` job, and a `docs-links` job. The `workflow-lint` job
runs `python3 scripts/check-workflow-policy.py`, `actionlint` and `zizmor`.
The `docs-links` job runs
`python3 scripts/check-docs-links.py` to check relative Markdown links and
heading anchors, `python3 scripts/check-status-docs.py` to keep this page,
`SECURITY.md` and the review status index aligned with code features,
`python3 scripts/check-slice-3-email-packet.py` to check the slice 3 email
packet matches its bundle note, and `python3 scripts/check-ci-docs.py` to check
the documented workflow jobs and timeouts against the workflow YAML.
`.github/workflows/native.yml` runs formatting,
lint, build and tests on macOS (ARM64 and x86_64) and Windows, native macOS
Keychain and Windows Credential Manager checks, and release app builds on
macOS and Windows. It runs when platform paths change or on manual dispatch.
`.github/workflows/codeql.yml` runs CodeQL, `.github/workflows/dco.yml` checks
commit sign-offs, and `.github/workflows/release.yml` handles dry-run and
release runs with a separate `cargo audit` job.
Workflow jobs, job timeouts and recorded run status are in the [CI and
repository settings checklist](docs/ci-and-repository-settings-checklist.md#workflow-run-status).
Branch protection, required checks and other repository settings still need
setup. Do not claim these checks are required and passing on every pull
request until they are configured and pass.

## Build order

1. **Finish the foundation.** Keep security boundaries, tests and checks strong. Do not wire new features around policy or audit. Complete the remaining slice 3 entry gates and SBOM verification for encrypted local storage before real mail access, and keep all current gates open until their records exist.
2. **Core and terminal client.** Extend the existing keyboard-only terminal interface and grow the CLI storage commands. Add fast local search, offline access and instant startup. Extend multilingual, RTL and accessible output. Add screen reader support and improve the existing high-contrast theme.
3. **Sync design and mail providers.** Write and approve the `sync/` design note before sync code. Add IMAP, SMTP, Gmail and Microsoft 365. Use PKCE OAuth. Add refresh token rotation. Wire the native secret store into the login flow. Real mail access waits for the encryption gate.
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

The workflow already prepares checksums, keyless Sigstore signing and an SBOM on Linux x86_64, runs a separate `cargo audit` job, and has a manual `dry-run` mode. It has not run yet. Tag protection and release approvals remain repository settings.

Before a release tag is created, run `python3 scripts/check-main-ci-run.py` on `main` to record the passing main CI run for the merge commit in `docs/release-evidence/main-ci-run.json`. The record file is stored in a later commit, so the tag must point to the recorded merge commit, not to the record commit. Then run `python3 scripts/check-release-readiness.py --tag vX.Y.Z` (optionally with `--commit <recorded merge commit>`) or start the manual **Release readiness** workflow. The readiness check reads the recorded commit from the record and checks that an existing tag points to it. It verifies the recorded main CI run against GitHub for the CI jobs. It also verifies the CodeQL `Analyze Rust` check run for the recorded commit against GitHub by commit and check name instead of a workflow run lookup on a branch. It checks that the tag matches the app version and that the recorded commit passed the required CI, licence and security checks. It does not create a tag or publish a release. The **Main CI record** workflow runs on each push to `main`, waits for the passing CI run, verifies the record against GitHub, and opens or updates a pull request for the record file. It skips commits that change only the record file, so it does not create a record-only commit loop. The record pull request still needs review and the required checks. No approval or gate status changes.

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

Prefer a smaller trusted system over a larger feature list. Every new feature must respect policy, audit, safe mode, least privilege and the layer boundaries in [docs/architecture/overview.md](docs/architecture/overview.md), and the rules in [CONSTITUTION.md](CONSTITUTION.md).
