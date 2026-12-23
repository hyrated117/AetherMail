# CI and Repository Settings Checklist

Status: **Draft checklist. Repository settings are not verified. The DCO and CI
workflow runs below are recorded. No approval or gate status is recorded here.**

Date: 2026-12-17

This checklist gathers the pending CI checks and repository settings from
[docs/security/controls.md](security/controls.md),
[ROADMAP.md](../ROADMAP.md), [SECURITY.md](../SECURITY.md) and the workflows in
`.github/workflows/`. DCO workflow run 51071762424 and CI runs 51017968280,
51053316458 and 51068999847 are recorded. No release has been made.

Use GitHub repository settings or a real workflow run to confirm an item.
Record the date and a link to the evidence. Do not mark an item verified
without evidence. This checklist approves nothing and changes no gate status.

## Repository settings

| Item | What to verify | Status | Source |
| --- | --- | --- | --- |
| Branch protection on `main` | Require pull requests before merge. | Not verified | [Security controls](security/controls.md) |
| Code owner review | Require review from code owners. | Not verified | [Security controls](security/controls.md) |
| Required CI and DCO checks | Require the CI, CodeQL and DCO checks listed below on pull requests. | Not verified | [Security controls](security/controls.md), [roadmap](../ROADMAP.md) |
| Secret scanning | Enable secret scanning for the repository. | Not verified | [Security controls](security/controls.md), [security policy](../SECURITY.md) |
| Push protection | Enable secret scanning push protection. | Not verified | [Security controls](security/controls.md), [security policy](../SECURITY.md) |
| Private vulnerability reporting | Enable private vulnerability reporting. | Not verified | [Security controls](security/controls.md), [security policy](../SECURITY.md) |
| CodeQL code scanning | Confirm code scanning is enabled for the repository. | Not verified. GitHub API reports code scanning is not enabled for this private repository. | [Security controls](security/controls.md) |
| Release tags and environment | Restrict who can create release tags, or require approval for the release environment. | Not verified | [Security controls](security/controls.md), [roadmap](../ROADMAP.md) |

## Required checks to configure

The target from [ROADMAP.md](../ROADMAP.md) is formatting, lint, tests,
`cargo audit`, `cargo deny` and CodeQL on every pull request. The DCO workflow
supports the required DCO check named in
[docs/security/controls.md](security/controls.md). Confirm the exact check
names that GitHub shows after the first run before you select them as required
checks.

| Check name in workflow | Workflow and job | What it runs | Status |
| --- | --- | --- | --- |
| Format, lint and test | [ci.yml](../.github/workflows/ci.yml), `rust` job | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked` and a release build. | Passed in runs 51017968280, 51053316458, 51068999847, 51072366657 and 51073429563; not configured as a required check |
| Check x86_64-apple-darwin security crate | [ci.yml](../.github/workflows/ci.yml), `cross-platform` job | `cargo check -p aethermail-security --target x86_64-apple-darwin --locked`. | Passed in runs 51017968280, 51053316458, 51068999847, 51072366657 and 51073429563; not configured as a required check |
| Check x86_64-pc-windows-msvc security crate | [ci.yml](../.github/workflows/ci.yml), `cross-platform` job | `cargo check -p aethermail-security --target x86_64-pc-windows-msvc --locked`. | Passed in runs 51017968280, 51053316458, 51068999847, 51072366657 and 51073429563; not configured as a required check |
| Dependency policy | [ci.yml](../.github/workflows/ci.yml), `supply-chain` job | `cargo deny check` with Rust 1.89.0 through the pinned `cargo-deny-action`. | Passed in runs 51017968280, 51053316458, 51068999847, 51072366657 and 51073429563; not configured as a required check |
| Security audit | [ci.yml](../.github/workflows/ci.yml), `audit` job | `cargo audit` through the pinned RustSec `audit-check` action, with `checks: write`. | Passed in runs 51017968280, 51053316458, 51068999847, 51072366657 and 51073429563; not configured as a required check |
| Check commit sign-offs | [dco.yml](../.github/workflows/dco.yml), `signoff` job | `Signed-off-by` line with the commit author's email on each non-merge commit. Dependabot pull requests are skipped. | Passed in run 51071762424 (pull request #3); not configured as a required check |
| Analyze Rust | [codeql.yml](../.github/workflows/codeql.yml), `analyze` job | CodeQL Rust analysis with build mode `none`. | Not verified. Run 51074757496 analyzed 62 Rust files with 0 extraction errors, then failed at upload because code scanning is not enabled for this private repository. The workflow now sets `upload: never` and saves the SARIF result as the `codeql-rust-sarif` artifact; not configured as a required check |
| Documentation links | [ci.yml](../.github/workflows/ci.yml), `docs-links` job | `python3 scripts/check-docs-links.py` checks that every relative Markdown link and heading anchor resolves. | Passed in runs 51017968280, 51053316458, 51068999847, 51072366657 and 51073429563; not configured as a required check |

## Workflows to run and verify

| Workflow | Trigger | Jobs or checks | Status |
| --- | --- | --- | --- |
| [CI](../.github/workflows/ci.yml) | Push to `main` and every pull request. | `rust`, `cross-platform`, `supply-chain`, `audit`, `docs-links` and `sbom`. | Runs 51017968280, 51053316458 and 51068999847 passed. The new `sbom` job passed in runs 51068294248, 51068999847, 51071762335 and 51072366657; runs 51068294248, 51071762335 and 51072366657 are still in progress. Not configured as a required check. |
| [Native CI](../.github/workflows/native.yml) | Push to `main` and pull requests that change platform paths, plus manual dispatch. | `platform-tests` on macOS ARM64 (`macos-latest`), macOS x86_64 (`macos-15-intel`) and Windows (`windows-latest`). | Not verified. No run is recorded for this workflow. Recent CI runs failed before any job started. Not configured as a required check. |
| [CodeQL](../.github/workflows/codeql.yml) | Push to `main`, pull requests to `main` and a weekly schedule (Monday 03:27 UTC). | `analyze` for Rust, then upload the SARIF result as an artifact. | Not verified. Run 51074757496 failed at the upload step because code scanning is not enabled for this private repository. The workflow now uses `upload: never` and uploads the `codeql-rust-sarif` artifact. Later run 51080831488 failed before any job started. |
| [DCO](../.github/workflows/dco.yml) | Every pull request. | `signoff`. | Passed in run 51071762424 on pull request #3. Not configured as a required check. |
| [Release](../.github/workflows/release.yml) | Push to a `v*` tag. | SBOM, tests, dependency policy, release build, SHA-256 checksums, cosign signing and GitHub release publish. | Not verified. No run is recorded and no release has been made. |

## Release requirements

Release requirements are tracked in one place only: the
[pre-release verification checklist](pre-release-verification-checklist.md).
Every item there is not verified. Do not duplicate those rows here.

The DCO workflow passed in run 51071762424. CI runs 51017968280, 51053316458
and 51068999847 passed, and the `sbom` job passed in the runs listed above.
CodeQL run 51074757496 is recorded as failed because code scanning is not
enabled for this private repository. The workflow now saves the SARIF result as
an artifact and does not upload to code scanning. The release workflow has not
run, no public release exists and no item in this checklist approves a gate.
