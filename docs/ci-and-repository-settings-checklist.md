# CI and Repository Settings Checklist

Status: **Draft checklist. Repository settings are not verified. The DCO, CI,
Native CI and CodeQL workflow runs below are recorded. No approval or gate
status is recorded here.**

Date: 2026-12-24

This checklist gathers the pending CI checks and repository settings from
[docs/security/controls.md](security/controls.md),
[ROADMAP.md](../ROADMAP.md), [SECURITY.md](../SECURITY.md) and the workflows in
`.github/workflows/`. Earlier runs recorded as passing include DCO run
51071762424 and CI runs 51017968280, 51053316458 and 51068999847, before the
workflow split and timeout changes. For commit `29ece18`, the latest runs failed before any job
started: CI 51477969853, Native CI 51477969784, DCO 51477969790 and CodeQL
51477969772. Each push triggers the same pre-start failure until the account
block is fixed. No release has been made.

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
names that GitHub shows after the first successful run before you select them
as required checks.

| Check name in workflow | Workflow and job | What it runs | Status |
| --- | --- | --- | --- |
| Format, lint and test | [ci.yml](../.github/workflows/ci.yml), `rust` job | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked` and `cargo build --workspace --locked`. | Passed before the workflow split (latest: run 51073429563). Latest run 51477969853 failed before any job started. Not configured as a required check |
| Check x86_64-apple-darwin security crate | [ci.yml](../.github/workflows/ci.yml), `cross-platform` job | `cargo check -p aethermail-security --target x86_64-apple-darwin --locked`. | Passed before the workflow split (latest: run 51073429563). Latest run 51477969853 failed before any job started. Not configured as a required check |
| Check x86_64-pc-windows-msvc security crate | [ci.yml](../.github/workflows/ci.yml), `cross-platform` job | `cargo check -p aethermail-security --target x86_64-pc-windows-msvc --locked`. | Passed before the workflow split (latest: run 51073429563). Latest run 51477969853 failed before any job started. Not configured as a required check |
| Dependency policy | [ci.yml](../.github/workflows/ci.yml), `supply-chain` job | `cargo deny check` with Rust 1.89.0 through the pinned `cargo-deny-action`. | Passed before the workflow split (latest: run 51073429563). Latest run 51477969853 failed before any job started. Not configured as a required check |
| Security audit | [ci.yml](../.github/workflows/ci.yml), `audit` job | `cargo audit` through the pinned RustSec `audit-check` action, with `checks: write`. | Passed before the workflow split (latest: run 51073429563). Latest run 51477969853 failed before any job started. Not configured as a required check |
| Check commit sign-offs | [dco.yml](../.github/workflows/dco.yml), `signoff` job | `Signed-off-by` line with the commit author's email on each non-merge commit. Dependabot pull requests are skipped. | Passed in run 51071762424 (pull request #3) before the timeout was added. Latest run 51477969790 failed before any job started. Not configured as a required check |
| Analyze Rust | [codeql.yml](../.github/workflows/codeql.yml), `analyze` job | CodeQL Rust analysis with build mode `none`. | Run 51074757496 analyzed 62 Rust files with 0 extraction errors, then failed at upload because code scanning is not enabled for this private repository. The workflow sets `upload: never` and saves the `codeql-rust-sarif` artifact. Latest run 51477969772 failed before any job started. Not configured as a required check |
| Documentation links | [ci.yml](../.github/workflows/ci.yml), `docs-links` job | `python3 scripts/check-docs-links.py` checks that every relative Markdown link and heading anchor resolves, `python3 scripts/check-status-docs.py` checks status documents match code features, and `python3 scripts/check-slice-3-email-packet.py` checks the slice 3 email packet matches its bundle note. | Passed before the workflow split (latest: run 51073429563). Latest run 51477969853 failed before any job started. Not configured as a required check |

## Workflows to run and verify

| Workflow | Trigger | Jobs or checks | Job timeout | Status |
| --- | --- | --- | --- | --- |
| [CI](../.github/workflows/ci.yml) | Push to `main`, every pull request and manual dispatch. | `rust`, `sbom`, `cross-platform`, `supply-chain`, `audit` and `docs-links`. | 15 minutes per job | Runs before the split passed, including runs 51017968280, 51053316458 and 51068999847. The `sbom` job passed in runs 51068294248, 51068999847, 51071762335 and 51072366657. Since the split, runs 51236468147, 51262520614, 51472776621, 51473295559 and 51477969853 failed before any job started. Each push triggers the same pre-start failure until the account block is fixed. Not configured as a required check. |
| [Native CI](../.github/workflows/native.yml) | Push to `main` and pull requests that change platform paths, plus manual dispatch. | `platform-tests` on macOS ARM64 (`macos-latest`), macOS x86_64 (`macos-15-intel`) and Windows (`windows-latest`). | 60 minutes | Not verified in the current workflow. Native checks passed on all three platforms in run 51053316458 before the split. Runs since the split 51236468218, 51262520496, 51472774150, 51473295555 and 51477969784 failed before any job started. Each push triggers the same pre-start failure until the account block is fixed. Not configured as a required check. |
| [CodeQL](../.github/workflows/codeql.yml) | Push to `main`, pull requests to `main` and a weekly schedule (Monday 03:27 UTC). | `analyze` for Rust, then upload the SARIF result as an artifact. | 30 minutes | Not verified. Run 51074757496 failed at the upload step because code scanning is not enabled for this private repository. The workflow uses `upload: never` and saves the `codeql-rust-sarif` artifact. Later runs 51080831488, 51236468429, 51262520601, 51472774094, 51473295599 and 51477969772 failed before any job started. Each push triggers the same pre-start failure until the account block is fixed. |
| [DCO](../.github/workflows/dco.yml) | Every pull request. | `signoff`. | 10 minutes | Passed in run 51071762424 on pull request #3 before the timeout was added. Later runs 51236468154, 51262520565, 51472774202, 51473295634 and 51477969790 failed before any job started. Each push triggers the same pre-start failure until the account block is fixed. Not configured as a required check. |
| [Release](../.github/workflows/release.yml) | Push to a `v*` tag. | SBOM, tests, dependency policy, release build, SHA-256 checksums, cosign signing and GitHub release publish. | 60 minutes | Not verified. No run is recorded and no release has been made. |

## Release requirements

Release requirements are tracked in one place only: the
[pre-release verification checklist](pre-release-verification-checklist.md).
Every item there is not verified. Do not duplicate those rows here.

The DCO workflow passed in run 51071762424 before the job timeout was added. CI
runs before the split passed, and the `sbom` job passed in the runs listed
above. For commit `29ece18`, the latest runs failed before any job started: CI
51477969853, Native CI 51477969784, DCO 51477969790 and CodeQL 51477969772.
Each push triggers the same pre-start failure until the account block is fixed.
CodeQL run 51074757496 is recorded as failed because code scanning is not
enabled for this private repository. The workflow saves the SARIF result as an
artifact and does not upload to code scanning. The release workflow has not
run, no public release exists and no item in this checklist approves a gate.
