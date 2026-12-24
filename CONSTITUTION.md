# AetherMail AI Project Constitution

Status: **Proposed draft for review. Not adopted or approved.** This document
records no approval and closes no entry gate. The slice 3 entry gates stay open
except the design amendment gate, which the
[closure checklist](docs/superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md)
records as closed. The source of truth for security status is
[docs/security/controls.md](docs/security/controls.md).

## Mission

Build the world's most trusted open-source AI-assisted email platform.

The project does not aim to have the most features, the most AI or the most
integrations. Trust means implemented and verified controls, honest limits and
respect for user rights.

## Proposed plan (v0.1–v1.0)

The [roadmap](ROADMAP.md) gives the release plan:

- **v0.1 Terminal:** terminal interface, SQLite storage, local search, IMAP,
  SMTP and OAuth2.
- **v0.2 AI Summary and AI Reply:** localisation and accessibility expansion.
- **v0.3 Desktop app:** desktop client, policy configuration and encryption
  hardening.
- **v0.4 Mobile app:** mobile client, notifications and message translation.
- **v1.0:** terminal, desktop, mobile and web clients; multilingual,
  accessible, secure and provider neutral.

This constitution and the roadmap are proposed. They do not approve a slice or
any current gate.

## Mandatory gates

### Encryption before real mail access

No real mailbox account, token or message may be accessed or stored by
AetherMail until encrypted local storage is implemented and verified. The
current SQLite store is plaintext and must not hold real mail. Mail work
before that point uses fixed test data only.

Encrypted local storage slice 3 stays behind its other entry gates. This
document does not approve slice 3, its plan or any of its gates.

### AI safety gates

No AI provider adapter and no AI feature may be added before the prompt
firewall, AI output validation, user consent flow, policy checks and audit
events exist and pass tests. AI Summary and AI Reply in v0.2 wait for this
gate. AI capabilities stay denied by default in standard and safe mode until a
recorded policy decision allows them.

### Localisation timing

Localisation, RTL layout and accessibility start with the terminal interface
in v0.1. They are not deferred to v0.2. v0.2 expands their coverage, and v1.0
must be multilingual and accessible.

Localisation covers interface text, layout, RTL and accessibility. Translation
of message content is a separate feature in v0.4. An English-only
left-to-right interface is not an acceptable base for later localisation.

### Sync layer design requirement

The current architecture freeze in
[docs/architecture/overview.md](docs/architecture/overview.md) has no `sync/`
layer, and no `sync/` folder exists. Adding a `sync/` layer is an architecture
change. It needs a public design note and approval under
[GOVERNANCE.md](GOVERNANCE.md) before the folder, crate or code is added.

The design note must define boundaries with core, storage, mail, security and
clients; policy, audit and safe-mode checks; encrypted storage and key access;
offline queue and conflict handling; provider-neutral behaviour; and tests.
Until approval, `sync/` is a planning name only.

## Open-source commitment and revenue model

Keep open source genuinely open. The proposed open components are:

- Core
- CLI
- Desktop
- Search
- Security
- Localization

All code currently in the repository is licensed under Apache-2.0. The list
above does not include `storage/`, `mail/`, `sync/`, `ai/`, `sdk/`, `mobile/`
or `web/`. Those components are undecided. Do not describe them as closed. A
public decision is needed before any of them is treated as closed or
paid-only. See the [draft decision note](docs/superpowers/reviews/2026-12-17-open-source-component-decisions.md)
for the trade-offs and open questions. It records no decision.

The DCO sets the limit:

- Contributors keep copyright in their contributions and licence them under
  Apache-2.0. There is no CLA at launch.
- The project cannot relicense existing contributions under different terms
  without permission from the relevant copyright holders.
- A component that is already open under Apache-2.0 stays open for existing
  code unless the rights holders agree otherwise.
- An open core or paid services may exist around the open code. They must not
  remove the rights Apache-2.0 gives users.

## Architecture and security rules

- Follow Architecture Freeze v1.0 and the layer boundaries in
  [docs/architecture/overview.md](docs/architecture/overview.md). A boundary
  change needs a public design note and approval under
  [GOVERNANCE.md](GOVERNANCE.md).
- Clients are thin. Shared policy, audit and capability checks stay in the
  Rust core and security layer. Mobile uses a Rust FFI boundary. Web needs an
  approved server-side boundary or WASM-safe subset design before code.
- Policy, audit and safe mode stay in every path. Safe mode denies every
  capability. Telemetry, plugins and AI stay denied by default.
- Do not describe a control as working until it is implemented and verified.
  Check [docs/security/controls.md](docs/security/controls.md) first.
- Provider neutral means every mail and AI provider follows the same
  capability, policy, audit and safety rules through shared interfaces. No
  provider gets a shortcut around the core.

## CI and quality baseline

Every pull request is expected to run:

- `cargo fmt --check`
- `cargo clippy -- -D warnings`
- `cargo test`
- `cargo audit`
- `cargo deny`
- CodeQL

Every commit needs a DCO sign-off.

Current state: `ci.yml` runs formatting, lint, tests, SBOM generation and
validation, cross-platform security checks, `cargo deny`, a `cargo audit` job
that uses the pinned RustSec `audit-check` action and documentation checks.
`native.yml` runs formatting, lint, build, tests and native credential store
checks on macOS and Windows when platform paths change. `codeql.yml` runs
CodeQL, `dco.yml` checks commit sign-offs and `release.yml` handles releases.
CI jobs have 15-minute timeouts; the native and release jobs have 60 minutes,
the CodeQL job has 30 minutes and the DCO job has 10 minutes. Earlier runs
passed before the workflow split and timeout changes, including CI run
51053316458 on Linux, macOS (ARM64 and x86_64) and Windows with release app
builds, and DCO run 51071762424 on pull request #3. For commit `29ece18`, the latest runs failed before any job
started: CI 51477969853, Native CI 51477969784, DCO 51477969790 and CodeQL
51477969772. Each push triggers the same pre-start failure until the account
block is fixed. CodeQL run 51074757496 failed because code scanning is not enabled
for this private repository; the workflow saves the SARIF result as an
artifact. Branch protection and required checks still need repository
settings, and the release workflow has not run. This baseline is a target
until it is configured and passes. Do not claim it is enforced before then.

## Review, adoption and changes

This text still needs recorded architecture, security, open-source, legal,
accessibility, localisation, platform and maintainability review. The
repository has no approval record for those reviews. Only slice-specific
review records exist, and several are open. In particular, the slice 3
licence and notice decisions D1–D5 are open, and the packet approval block and
decision note are blank.

This constitution is proposed until those reviews and the Project Owner
approval are recorded under [GOVERNANCE.md](GOVERNANCE.md). After adoption, it
should not change significantly before v1.0. Any change needs a public design
note and approval under GOVERNANCE.md.

## Entry gates still open

This document closes no gate. Open slice 3 gates are tracked in the
[closure checklist](docs/superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md).
They include the licence and notice decisions D1–D5, the OpenSSL provider
review, the `cipher_memory_security` decision, the native macOS and Windows
spike runs, the slice 2 merge into `freebuff-base`, and Project Owner approval
of the slice 3 plan. All remain open.
