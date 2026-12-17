# CI and Repository Settings Checklist

Status: **Draft checklist. Every item is not verified. No approval or gate status
is recorded here.**

Date: 2026-12-17

This checklist gathers the pending CI checks and repository settings from
[docs/security/controls.md](security/controls.md),
[ROADMAP.md](../ROADMAP.md), [SECURITY.md](../SECURITY.md) and the workflows in
`.github/workflows/`. No workflow has run yet and no release has been made.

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
| CodeQL code scanning | Confirm code scanning is enabled for the repository. | Not verified | [Security controls](security/controls.md) |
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
| Format, lint and test | [ci.yml](../.github/workflows/ci.yml), `rust` job | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked` and a release build. | Not verified |
| Check x86_64-apple-darwin security crate | [ci.yml](../.github/workflows/ci.yml), `cross-platform` job | `cargo check -p aethermail-security --target x86_64-apple-darwin --locked`. | Not verified |
| Check x86_64-pc-windows-msvc security crate | [ci.yml](../.github/workflows/ci.yml), `cross-platform` job | `cargo check -p aethermail-security --target x86_64-pc-windows-msvc --locked`. | Not verified |
| Dependency policy | [ci.yml](../.github/workflows/ci.yml), `supply-chain` job | `cargo deny check` with Rust 1.89.0 through the pinned `cargo-deny-action`. | Not verified |
| Security audit | [ci.yml](../.github/workflows/ci.yml), `audit` job | `cargo audit` through the pinned RustSec `audit-check` action, with `checks: write`. | Not verified |
| Check commit sign-offs | [dco.yml](../.github/workflows/dco.yml), `signoff` job | `Signed-off-by` line with the commit author's email on each non-merge commit. Dependabot pull requests are skipped. | Not verified |
| Analyze Rust | [codeql.yml](../.github/workflows/codeql.yml), `analyze` job | CodeQL Rust analysis with build mode `none`. | Not verified |

## Workflows to run and verify

| Workflow | Trigger | Jobs or checks | Status |
| --- | --- | --- | --- |
| [CI](../.github/workflows/ci.yml) | Push to `main` and every pull request. | `rust`, `cross-platform`, `supply-chain` and `audit`. | Not verified. No run is recorded. |
| [CodeQL](../.github/workflows/codeql.yml) | Push to `main`, pull requests to `main` and a weekly schedule (Monday 03:27 UTC). | `analyze` for Rust. | Not verified. No run is recorded. |
| [DCO](../.github/workflows/dco.yml) | Every pull request. | `signoff`. | Not verified. No run is recorded. |
| [Release](../.github/workflows/release.yml) | Push to a `v*` tag. | SBOM, tests, dependency policy, release build, SHA-256 checksums, cosign signing and GitHub release publish. | Not verified. No run is recorded and no release has been made. |

## Release requirements to verify before the first release

[ROADMAP.md](../ROADMAP.md) requires these items in each public release. The
[release workflow](../.github/workflows/release.yml) prepares part of this
list, but it has not run.

| Requirement | Prepared item or step | Status |
| --- | --- | --- |
| Signed artifacts | Keyless Sigstore cosign signatures for the binary, SBOM and checksum file. | Not verified |
| SHA-256 checksums | `dist/SHA256SUMS`. | Not verified |
| SBOM | SPDX JSON file `dist/aethermail-linux-x86_64.spdx.json` from Anchore Syft. | Not verified |
| Release notes | `gh release create ... --generate-notes`. | Not verified |
| Security scan result | Required by the roadmap. No security scan result is recorded yet. | Not verified |

No workflow has been verified, no public release exists and no item in this
checklist approves a gate.
