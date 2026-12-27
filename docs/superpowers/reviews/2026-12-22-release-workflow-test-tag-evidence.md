# Release Workflow Test-Tag and Settings Evidence

Status: **Evidence record. A manual `dry-run` Release run on `main` completed
with success on 2026-12-27, and its downloaded artifact was verified. No test
tag was created or pushed. No GitHub release or release asset was created. No
release approval is recorded, and public release publication remains
unverified.**

Date: 2026-12-22
Updated: 2026-12-27

This record collects local, GitHub API and downloaded-artifact evidence
observed from this Linux workspace and through the connected GitHub
integration. The 2026-12-27
[manual dry-run on main](#manual-dry-run-on-main) records the run result and
artifact verification. Earlier sections keep their dated read-only
observations. This record does not claim a test-tag push, a public release,
release approval or any setting that was not observed. The
[pre-release verification checklist](../../pre-release-verification-checklist.md)
and [CI and repository settings checklist](../../ci-and-repository-settings-checklist.md)
remain the source checklists. Current workflow jobs, timeouts and latest run
status are tracked in the
[CI and repository settings checklist](../../ci-and-repository-settings-checklist.md#workflow-run-status).

## Local checks and workflow inspection

| Check | Observed result |
| --- | --- |
| Local Git tags (`git tag --list`) | No tags exist in this clone. |
| Remote | `origin` points to `https://github.com/hyrated117/AetherMail.git`; no push, fetch or tag operation was performed for this record. |
| GitHub CLI and token | No `gh` executable and no GitHub token are available in this workspace. Earlier read-only evidence came through a connected GitHub app. The 2026-12-27 dry-run dispatch and artifact download used the connected GitHub integration; no tag, push or release was created. |
| Release workflow file | [`.github/workflows/release.yml`](../../../.github/workflows/release.yml) triggers on pushes to tags matching `v*` and on manual `workflow_dispatch` with `mode=dry-run` (default) or `mode=release`. It sets a 60-minute release job timeout, 15-minute security-audit and publish job timeouts, and concurrency without cancel-in-progress. |
| Release jobs and steps | The `security-audit` job (15-minute timeout) checks out the repository and runs `cargo audit` through the pinned RustSec `audit-check` action. The `release` job depends on it with `needs: security-audit` and has only `contents: read` and `id-token: write`. Its steps in order: checkout, Rust toolchain, create `dist/`, generate an SPDX JSON SBOM with Anchore Syft v1.57.2, validate the SPDX SBOM, run `cargo test --workspace --all-targets --locked`, run `cargo deny check`, build the release binary, install cosign, create `dist/SHA256SUMS`, sign artifacts with keyless cosign, package the files in `release-artifacts.tar`, and upload that file as a 7-day workflow artifact. The separate `publish` job depends on `release`, has only `contents: write`, runs only from a `v*` tag when the run is a tag push or `mode=release`, downloads and extracts the artifact, and publishes the GitHub release with `gh`. |
| Release assets prepared by the workflow | The build copies `target/release/aethermail` to `dist/aethermail-linux-x86_64`; checksums cover that binary and `dist/aethermail-linux-x86_64.spdx.json`; cosign signs those two files and `dist/SHA256SUMS`. The `publish` job uploads those files to the GitHub release; `release-artifacts.tar` only passes them between jobs. The workflow does not copy `LICENSE`, `NOTICE` or `THIRD_PARTY_NOTICES.md` into `dist/`. |
| Release security scan | The prepared workflow has a separate `security-audit` job that runs `cargo audit` through the pinned RustSec `audit-check` action with only `contents: read` and `checks: write`; the `release` job depends on it and runs tests and `cargo deny check`. It has no CodeQL step. `cargo audit` and `cargo deny` scan locked dependencies, not source code or the release binary, and do not replace CodeQL. The 2026-12-27 dry-run run 52049558480 passed the `Security audit` job and the `release` job `cargo deny check` step; see [Manual dry-run on main](#manual-dry-run-on-main). |

## Manual dry-run on main

Run 52049558480 was started on `main` at commit
`7407763a37041fbcb1820077c7297e3bc4f8aef4` with manual `workflow_dispatch`
input `mode=dry-run` on 2026-12-27. The run completed with conclusion `success`
at 2026-12-27T03:26:40Z. It created no tag, GitHub release or release asset.

| Item | Observed result |
| --- | --- |
| Workflow run | [Release run 52049558480](https://github.com/hyrated117/AetherMail/actions/runs/52049558480), run number 1, attempt 1, event `workflow_dispatch`, branch `main`, head `7407763`, actor `hyrated117`. Started 2026-12-27T03:17:31Z; completed 2026-12-27T03:26:40Z; conclusion `success`. |
| `Security audit` job | Job `160937122127` succeeded, started 2026-12-27T03:17:39Z, completed 2026-12-27T03:20:25Z. `cargo audit` passed through the pinned RustSec `audit-check` action. |
| `Build and sign` job | Job `160938097863` succeeded, started 2026-12-27T03:20:31Z, completed 2026-12-27T03:26:39Z. Checkout, Rust toolchain, SBOM generation, SPDX validation, tests, `cargo deny check`, release build, cosign install, checksums, signing, packaging and artifact upload all succeeded. |
| `Publish GitHub release` job | Job `160940200789` was skipped. No release or asset was published. |
| Releases and tags | GitHub API queries after the run returned no releases and no `v*` tags. |
| Workflow artifact | Artifact `release-artifacts`, id `17952610860`, 6,507,934 bytes, digest `sha256:015489f314615ac9c95883179d63c1655a148660ff7eef71c12e99792c86cc35`, created 2026-12-27T03:26:37Z, expires 2027-01-03T03:26:36Z. The downloaded ZIP SHA-256 matched the artifact digest. |

### Artifact verification

The downloaded ZIP contains `release-artifacts.tar`. Extraction gives these
files:

| File | Size (bytes) | Observed verification |
| --- | --- | --- |
| `aethermail-linux-x86_64` | 17,827,904 | SHA-256 `65b37debc155983663ca1cbad72818ccd5e600f236a789987ea5d8952975ed48` matches `SHA256SUMS`. ELF 64-bit x86-64 PIE executable. `./aethermail-linux-x86_64 --version` printed `aethermail 0.1.0`. |
| `aethermail-linux-x86_64.spdx.json` | 906,529 | SHA-256 `94850e4087aa40aeaffabea3ac9e14cec5e62546ed3ce0996f209aa20aff086f` matches `SHA256SUMS`. SPDX-2.3 SBOM created by Syft `1.57.2` at 2026-12-27T03:20:55Z with 407 packages and 1,747 relationships. `python3 scripts/check-spdx-sbom.py Cargo.lock ...` passed: `sqlcipher-src=420.0.0+sqlcipher-4.20.0-sqlite-3.54.1-libtomcrypt-1.18.2`, `openssl-src=300.6.1+3.6.3`. |
| `SHA256SUMS` | 190 | `sha256sum -c SHA256SUMS` reported `OK` for the binary and the SBOM. |
| `aethermail-linux-x86_64.sigstore.json`, `aethermail-linux-x86_64.spdx.json.sigstore.json`, `SHA256SUMS.sigstore.json` | 10,308 each | Sigstore bundle v0.3 files. `cosign verify-blob --bundle ... --certificate-identity https://github.com/hyrated117/AetherMail/.github/workflows/release.yml@refs/heads/main --certificate-oidc-issuer https://token.actions.githubusercontent.com` reported `Verified OK` for all three signed files. |

The artifact does not contain `LICENSE`, `NOTICE` or `THIRD_PARTY_NOTICES.md`
and it has not been published to a GitHub release. No release approval is
recorded. The pre-release verification checklist remains not verified.

## Read-only GitHub API observations on 2026-12-22

| Check | Observed result |
| --- | --- |
| Repository visibility and default branch | Repository `hyrated117/AetherMail` is private. Branch `main` head was `6cc6300c450cd618234a0c9b7b093fca066023a3` when queried. |
| Classic branch protection | The branch API returned `protected: false` with `protection.enabled: false` and `required_status_checks.enforcement_level: "off"`. No required status checks or classic review requirement is configured. |
| Branch rulesets | `GITHUB_GET_RULES_FOR_A_BRANCH` for `main` returned HTTP 403: `Upgrade to GitHub Pro or make this repository public to enable this feature.` Rulesets could not be read, so ruleset protection is unverified; the plan limitation prevents this endpoint from proving absence. |
| Workflows present in the repository | CI, Native CI, CodeQL, DCO, Release and Dependabot workflow files exist locally. Release workflow runs query returned `total_count: 0`. |
| Workflow runs | Read-only run listing on 2026-12-22 returned `total_count: 41`. The visible page included active runs for pull request #3 from another branch (CodeQL in progress, DCO success). An earlier 2026-12-22 query recorded the latest CI run as `50793600258` (success) and the latest CodeQL run as `50793600288` (failure); run IDs move as new runs start, so these are point-in-time observations only. Later runs are recorded in the [CI and repository settings checklist](../../ci-and-repository-settings-checklist.md#workflow-run-status). |
| Release workflow runs | `GITHUB_LIST_WORKFLOW_RUNS_FOR_A_WORKFLOW` with workflow `release.yml` returned `total_count: 0`. No release workflow run, test-tag run, signing result or SBOM publication is evidenced. |
| Release tag protection or environment approval | Not recorded in the repository and not verified from GitHub. No protected release environment or tag rule is evidenced here. |
| Other repository settings | Secret scanning, push protection, private vulnerability reporting, code-owner review and required checks are not verified. Read-only checks found that CodeQL code scanning is not enabled for this private repository and that GitHub Actions runs are blocked by an account billing issue; see the next sections. No settings screenshots or audit-log exports are stored. |
| Releases | No GitHub release, release approval record, signed artifact, SBOM file or checksum file from a release run exists in this workspace. |

## CodeQL run failure observations on 2026-12-25

These read-only GitHub API facts explain failed CodeQL runs. They are GitHub
account and repository settings, not local code or workflow faults. No local
edit can fix them.

| Check | Observed result |
| --- | --- |
| Earlier recorded CodeQL run | Run `51575715407` on pull request #3, dated 2026-12-24, did not start. Its check annotation says: “The job was not started because recent account payments have failed or your spending limit needs to be increased.” Job `159405115507` had zero steps and an empty runner name; its log was not available. |
| Earlier CodeQL run on `main` | Run `50793600288` on `main`, dated 2026-12-21, ran its steps and failed at `Analyze` with: “Code scanning is not enabled for this repository. Please enable code scanning in the repository settings.” |
| Code scanning alerts API | Returned that code scanning is not enabled for the repository and GitHub Advanced Security must be enabled to use code scanning features. |
| CodeQL workflow file | [`.github/workflows/codeql.yml`](../../../.github/workflows/codeql.yml) uses pinned `codeql-action` commit `536ab0cf61cdc964bbc218ac93b5274e7c297b2c` (v4.39.7) with `build-mode: none`, and uploads SARIF to code scanning when code scanning is enabled. No passing CodeQL run is recorded; later runs are in the [CI and repository settings checklist](../../ci-and-repository-settings-checklist.md#workflow-run-status). |

## Pull request #5 run observations on 2026-12-25 (commit `ac6c087`)

Read-only GitHub API facts for the runs on pull request #5. Every failed job
carries the same annotation: “The job was not started because recent account
payments have failed or your spending limit needs to be increased. Please check
the 'Billing & plans' section in your settings.” No job started on a runner, so
no workflow result exists for this commit.

| Check | Observed result |
| --- | --- |
| CI run | Run `51800586352` failed before any job started (empty steps, empty runner name). |
| DCO run | Run `51800586393` failed before any job started (job `160142624700`, `Check commit sign-offs`; empty steps, empty runner name). |
| CodeQL run | Run `51800586461` failed before any job started (job `160142624887`, `Analyze Rust`; empty steps, empty runner name). |
| Release workflow | No Release workflow run exists for this commit. |
| External checks | CodeRabbit `neutral` (“Review rate limited”); Vercel Preview Comments `success` (0 unresolved); Supabase Preview `skipped`; Cubic had no check run for this commit. |

## Release security scan addition on 2026-12-25

The smallest security scan that can run with the current workflows is
`cargo audit`. It reuses the pinned RustSec `audit-check` action from the CI
`audit` job and scans the Rust dependencies locked in `Cargo.lock` for known
advisories. `cargo deny check` stays for licence, ban, source and advisory
policy. Neither tool scans source code or the release binary, and neither
replaces CodeQL. GitHub code scanning is not enabled for this private
repository.

The separate `security-audit` job has only `contents: read` and `checks:
write`. It checks out the repository and runs `cargo audit`. The `release` job
depends on it with `needs: security-audit` and has only `contents: read` and
`id-token: write`, so it does not get `checks: write` or `contents: write`.
A separate `publish` job depends on `release`, has only `contents: write`, and
runs only for a `v*` tag push or `mode=release` from a `v*` tag ref. Both `security-audit` and `release` run in dry-run and release runs; `publish` is
skipped in dry-run runs. Dry-run run 52049558480 passed both the
`security-audit` job and the `release` job `cargo deny check` step; see
[Manual dry-run on main](#manual-dry-run-on-main).

## What a real test-tag run still needs

A truthful test-tag run needs a maintainer with repository write access who:

1. Confirms the test tag name and the commit to tag. A `v*` tag push publishes
   a GitHub release, so use a manual `dry-run` run when no public release is
   intended.
2. Starts a manual `dry-run` run (see
   [Start the Release workflow without publishing](../../ci-and-repository-settings-checklist.md#start-the-release-workflow-without-publishing)),
   or pushes an approved release tag and lets the Release workflow finish.
3. Records the workflow run link, commit SHA, tag name, job result and runner
   details.
4. Downloads the release assets and records verification of the binary, SBOM,
   `SHA256SUMS`, cosign signature bundles, release notes and notice files.
5. Records a real `cargo audit` and `cargo deny` security scan result and any
   release approval required by [GOVERNANCE.md](../../../GOVERNANCE.md).
6. Fixes the repository settings gaps and records the actual GitHub settings
   evidence for branch protection, required checks, secret scanning, push
   protection, private vulnerability reporting, CodeQL and tag or environment
   protection.

## Settings evidence

The 2026-12-22 read-only check observed that `main` was unprotected and classic
branch protection was disabled. It could not read rulesets because the private
repository plan returned 403. Later API checks on 2026-12-27 verified branch
protection, required checks, secret scanning, push protection, private
vulnerability reporting, CodeQL, the `Protect v* release tags` ruleset and the
`release` environment; see the
[repository settings table](../../ci-and-repository-settings-checklist.md#repository-settings).
No screenshots or audit-log exports from GitHub are stored in the repository.
This record changes no gate status.

## Status boundary

This record includes dated local, GitHub API and downloaded-artifact
inspection, plus one manual dry-run dispatch on `main` (run 52049558480). It
creates no tag, pushes nothing, publishes no release and approves no release
or gate. No release approval, public release assets or notice files are
recorded. The release requirements in the
[pre-release verification checklist](../../pre-release-verification-checklist.md)
remain not verified for a public release. The 2026-12-27 dry-run passed the
release `cargo audit` and `cargo deny` steps; earlier failed CodeQL evidence is
kept above as historical facts.
