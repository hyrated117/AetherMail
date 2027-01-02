# CI and Repository Settings Checklist

Status: **Draft checklist. Repository settings and the Release dry-run run
are verified via GitHub API; release approval and publication are still not
verified. This checklist is the source for current workflow jobs, job timeouts
and the latest recorded run status.**

Date: 2026-12-25
Checked: 2026-12-27

This checklist gathers the pending CI checks and repository settings from
[docs/security/controls.md](security/controls.md),
[ROADMAP.md](../ROADMAP.md), [SECURITY.md](../SECURITY.md) and the workflows in
`.github/workflows/`. Other documents keep their own historical run records.
Use the workflow sections here for current workflow jobs, timeouts and latest
run status.

Use GitHub repository settings or a real workflow run to confirm an item.
Record the date and a link to the evidence. Do not mark an item verified
without evidence. This checklist approves nothing and changes no gate status.

## Workflow jobs and timeouts

`scripts/check-ci-docs.py` checks this table against the workflow YAML.
`scripts/check-workflow-policy.py` checks that each job sets a positive
`timeout-minutes`, each `uses:` reference pins a full 40-character commit SHA,
and each workflow has a top-level `permissions` block that grants no write
access. A job may add explicit permissions, including write scopes, when it
needs them. Update the workflow and this table together.

| Workflow file | Job ID | Timeout |
| --- | --- | --- |
| [ci.yml](../.github/workflows/ci.yml) | `rust` | 15 minutes |
| [ci.yml](../.github/workflows/ci.yml) | `rust-minimum` | 15 minutes |
| [ci.yml](../.github/workflows/ci.yml) | `sbom` | 15 minutes |
| [ci.yml](../.github/workflows/ci.yml) | `cross-platform` | 15 minutes |
| [ci.yml](../.github/workflows/ci.yml) | `licence-files` | 15 minutes |
| [ci.yml](../.github/workflows/ci.yml) | `supply-chain` | 15 minutes |
| [ci.yml](../.github/workflows/ci.yml) | `audit` | 15 minutes |
| [ci.yml](../.github/workflows/ci.yml) | `workflow-lint` | 15 minutes |
| [ci.yml](../.github/workflows/ci.yml) | `docs-links` | 15 minutes |
| [native.yml](../.github/workflows/native.yml) | `platform-tests` | 60 minutes |
| [codeql.yml](../.github/workflows/codeql.yml) | `analyze` | 30 minutes |
| [dco.yml](../.github/workflows/dco.yml) | `signoff` | 10 minutes |
| [release.yml](../.github/workflows/release.yml) | `security-audit` | 15 minutes |
| [release.yml](../.github/workflows/release.yml) | `release` | 60 minutes |
| [release.yml](../.github/workflows/release.yml) | `publish` | 15 minutes |
| [release-readiness.yml](../.github/workflows/release-readiness.yml) | `readiness` | 10 minutes |
| [main-ci-record.yml](../.github/workflows/main-ci-record.yml) | `record` | 20 minutes |

## Workflow run status

Last recorded commit for the CI, Native CI, CodeQL and DCO rows: `ac6c087`.

| Workflow | Trigger | Latest recorded run | Earlier recorded runs and notes |
| --- | --- | --- | --- |
| [CI](../.github/workflows/ci.yml) | Push to `main`, every pull request and manual dispatch. | Run 51800586352 on commit `ac6c087` failed before any job started (empty steps, empty runner name). | Run 51791315440 on commit `aa3aecf` failed before any job started. Run 51477969853 on commit `29ece18` also failed before any job started. CI runs 51017968280, 51053316458 and 51068999847 passed before the workflow split and timeout changes. The `sbom` job passed in runs 51068294248, 51068999847, 51071762335 and 51072366657. Run 51073429563 passed before the split for the SBOM, dependency policy, audit, documentation, cross-platform security, and macOS and Windows checks. It did not include the `workflow-lint` job, which has not run on GitHub Actions yet. |
| [Native CI](../.github/workflows/native.yml) | Push to `main` and pull requests that change platform paths, plus manual dispatch. | Run 51791315439 failed before any job started. | Run 51477969784 on commit `29ece18` also failed before any job started. Native checks passed on macOS ARM64 (`macos-latest`), macOS x86_64 (`macos-15-intel`) and Windows (`windows-latest`) in run 51053316458 before the split. Not verified in the current workflow. |
| [CodeQL](../.github/workflows/codeql.yml) | Push to `main`, pull requests to `main` and a weekly schedule (Monday 03:27 UTC). | Run 51869963106 attempt 2 on pull request #5 (commit `40c4ef2`) succeeded: job `160371279580` `Analyze Rust` completed 2026-12-26T00:44:11Z; SARIF uploaded, analysis `2488130984`, 0 results, 27 rules, CodeQL 2.27.7. | Run 51800586461 on commit `ac6c087` failed before any job started (job `160142624887`, `Analyze Rust`; empty steps, empty runner name). Run 51791315447 on commit `aa3aecf` failed before any job started. Run 51477969772 on commit `29ece18` also failed before any job started. Run 51074757496 analyzed 62 Rust files with 0 extraction errors, then failed at upload because code scanning was not enabled for the private repository. The repository is now public and the advanced CodeQL workflow uploads SARIF. |
| [DCO](../.github/workflows/dco.yml) | Every pull request. | Run 51800586393 on commit `ac6c087` failed before any job started (job `160142624700`, `Check commit sign-offs`; empty steps, empty runner name). | Run 51791315572 on commit `aa3aecf` failed before any job started. Run 51477969790 on commit `29ece18` also failed before any job started. DCO run 51071762424 passed on pull request #3 before the timeout was added. |
| [Release](../.github/workflows/release.yml) | Push to a `v*` tag, or manual `workflow_dispatch` with `mode=dry-run` or `mode=release`. | Run 52049558480 on `main` (commit `7407763`, run 1, attempt 1) completed with success: manual `workflow_dispatch` with `mode=dry-run`. `Security audit` job `160937122127` passed at 2026-12-27T03:20:25Z. `Build and sign` job `160938097863` passed at 2026-12-27T03:26:39Z. `Publish GitHub release` job `160940200789` was skipped. Artifact `release-artifacts` (id `17952610860`, 6,507,934 bytes, digest `sha256:015489f314615ac9c95883179d63c1655a148660ff7eef71c12e99792c86cc35`, expires 2027-01-03) was downloaded and verified. See the [dry-run record](superpowers/reviews/2026-12-22-release-workflow-test-tag-evidence.md#manual-dry-run-on-main). | No earlier Release run is recorded. No tag, release or release asset was created. A `dry-run` run never publishes; a manual `mode=release` run publishes only from a `v*` tag ref. |

CI, Native CI and DCO runs on commit `ac6c087` failed before any job started
until the account block was fixed. The repository is now public, so the Actions
billing block no longer applies; CodeQL run 51869963106 succeeded. Follow the
steps in [Account block recovery](#account-block-recovery) only if a run still
fails before any job starts.

## Account block recovery

### Fix the billing block

The repository is now public, so GitHub Actions minutes are not billed and the
billing block no longer applies. These steps remain for reference if the
repository is made private again.

1. Sign in as the repository owner and open **Settings → Billing and plans**.
2. Add or correct the payment method and clear any billing block on the account.
3. Open **Budgets and alerts**. This is the new name for the old spending limit
   setting. Create or edit an Actions budget of **$5** and turn on **Stop usage
   when budget limit is reached**. Save the budget. A budget without **Stop
   usage when budget limit is reached** only sends alerts; it does not stop
   usage.
4. Confirm Actions billing is no longer blocked before you rerun jobs. The
   project `GITHUB_TOKEN` cannot read the billing API; it returns
   `403 Resource not accessible by personal access token`. The owner must make
   the billing change in GitHub.

### Rerun failed runs

1. Open pull request #5 or the Actions page and find the failed runs for commit
   `ac6c087`: CI 51800586352, DCO 51800586393 and CodeQL 51800586461 (also the
   earlier failed runs for commit `aa3aecf`: CI 51791315440, Native CI 51791315439,
   DCO 51791315572 and CodeQL 51791315447).
2. Use **Re-run all jobs** for each run. With a maintainer `gh` login,
   `gh run rerun <run-id>` does the same. The project `GITHUB_TOKEN` cannot
   rerun runs; the API returns `403`.
3. Check that each job starts on a runner. A run that fails before any job
   starts, with no steps, is still blocked by billing.
4. Push the branch for new runs with the current workflow files. Native CI runs
   only when platform paths change, so use its **Run workflow** button if the
   new commit does not touch those paths.

### Refresh the run status

1. After the reruns and new runs end, update the
   [workflow run status](#workflow-run-status) section above. Set the last
   recorded commit, then record the latest run ID and result for each workflow.
   Keep one row per workflow and do not copy these values into other documents.
2. If a workflow changed, update the
   [workflow jobs and timeouts](#workflow-jobs-and-timeouts) table too.
3. Run `python3 scripts/check-local.py` from the repository root.
4. Do not mark a repository setting, required check or release gate verified
   until real GitHub state or a passing run supports it.

## Repository settings

| Item | What to verify | Status | Source |
| --- | --- | --- | --- |
| Branch protection on `main` | Require pull requests before merge. | Enabled (verified via GitHub API on 2026-12-27): pull requests required, force pushes and branch deletion blocked, stale reviews dismissed. Administrator bypass stays allowed. | [Security controls](security/controls.md) |
| Code owner review | Require review from code owners. | Enabled (verified via GitHub API on 2026-12-27): review from code owners required, one approving review required. | [Security controls](security/controls.md) |
| Required CI and DCO checks | Require the CI and DCO checks listed below on pull requests. CodeQL is required now that code scanning is enabled. | Enabled (verified via GitHub API on 2026-12-27): the 11 checks listed below are required on `main`. | [Security controls](security/controls.md), [roadmap](../ROADMAP.md) |
| Secret scanning | Enable secret scanning for the repository. | Enabled (verified via GitHub API). | [Security controls](security/controls.md), [security policy](../SECURITY.md) |
| Push protection | Enable secret scanning push protection. | Enabled (verified via GitHub API). | [Security controls](security/controls.md), [security policy](../SECURITY.md) |
| Private vulnerability reporting | Enable private vulnerability reporting. | Enabled (verified via GitHub API on 2026-12-27). | [Security controls](security/controls.md), [security policy](../SECURITY.md) |
| CodeQL code scanning | The repository is public and the advanced CodeQL workflow uploads SARIF. Default code scanning setup remains not configured. | Verified: run 51869963106 succeeded with SARIF uploaded (analysis 2488130984, 0 results, 27 rules). | [Security controls](security/controls.md) |
| Release tags and environment | Restrict who can create release tags, or require approval for the release environment. | Enabled (verified via GitHub API on 2026-12-27): active tag ruleset `Protect v* release tags` targets `refs/tags/v*` and restricts creation, update and deletion, and blocks force pushes. The repository owner is the only bypass actor. The `release` environment requires approval from the repository owner and allows only tags matching `v*`; administrator bypass stays allowed. The `publish` job uses the `release` environment. | [Security controls](security/controls.md), [roadmap](../ROADMAP.md) |

## Required checks to configure

The target from [ROADMAP.md](../ROADMAP.md) is formatting, lint, tests,
`cargo audit`, `cargo deny` and CodeQL on every pull request. The DCO workflow
supports the required DCO check named in
[docs/security/controls.md](security/controls.md). Confirm the exact check
names that GitHub shows after the first successful run before you select them
as required checks. The checks below are configured as required checks on
`main` (verified via GitHub API on 2026-12-27).

CodeQL code scanning runs through the advanced workflow on the now-public
repository (run 51869963106, SARIF uploaded, 0 results). The release
workflow's security scan is `cargo audit`, run through the pinned RustSec
`audit-check` action in a separate `Security audit` job with only `contents:
read` and `checks: write`. The build and sign job depends on it, has only
`contents: read` and `id-token: write`, and runs `cargo deny check`. A separate
`publish` job has only `contents: write` and runs only for a release from a
`v*` tag. Both scan locked dependencies in `Cargo.lock`; they do not scan
source code or the release binary and do not replace CodeQL.

| Check name in workflow | Workflow and job | What it runs |
| --- | --- | --- |
| Format, lint and test | [ci.yml](../.github/workflows/ci.yml), `rust` job | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked` and `cargo test --workspace --doc --locked`. |
| Rust 1.94.0 minimum version | [ci.yml](../.github/workflows/ci.yml), `rust-minimum` job | `cargo test --workspace --all-targets --locked` with Rust 1.94.0. |
| Check SPDX SBOM coverage | [ci.yml](../.github/workflows/ci.yml), `sbom` job | Runs `scripts/test-check-spdx-sbom.py` and `scripts/test-enrich-spdx-licences.py`, generates `dist/aethermail-linux-x86_64.spdx.json` with Syft v1.58.0 on a clean tree, sets declared licences with `scripts/enrich-spdx-licences.py`, and runs `python3 scripts/check-spdx-sbom.py Cargo.lock dist/aethermail-linux-x86_64.spdx.json` for full coverage. |
| Check x86_64-apple-darwin security crate | [ci.yml](../.github/workflows/ci.yml), `cross-platform` job | `cargo check -p aethermail-security --target x86_64-apple-darwin --locked`. |
| Check x86_64-pc-windows-msvc security crate | [ci.yml](../.github/workflows/ci.yml), `cross-platform` job | `cargo check -p aethermail-security --target x86_64-pc-windows-msvc --locked`. |
| Missing licence files | [ci.yml](../.github/workflows/ci.yml), `licence-files` job | Runs `scripts/test-check-missing-licence-files.py` and `python3 scripts/check-missing-licence-files.py`. The check fails when a package has no licence file and is not in `missing-licence-file-baseline.json`, or when a baseline entry now has a licence file. |
| Dependency policy | [ci.yml](../.github/workflows/ci.yml), `supply-chain` job | `cargo deny check` with Rust 1.94.0 through the pinned `cargo-deny-action`. |
| Security audit | [ci.yml](../.github/workflows/ci.yml), `audit` job; [release.yml](../.github/workflows/release.yml), `security-audit` job | `cargo audit` through the pinned RustSec `audit-check` action, with `checks: write`. The Release `security-audit` job has only `contents: read` and `checks: write`, and the `release` job depends on it. The `publish` job has only `contents: write`. |
| Check commit sign-offs | [dco.yml](../.github/workflows/dco.yml), `signoff` job | `Signed-off-by` line with the commit author's email on each non-merge commit. Dependabot pull requests are skipped. |
| Analyze Rust | [codeql.yml](../.github/workflows/codeql.yml), `analyze` job | CodeQL Rust analysis with build mode `none`. |
| Check pre-tag release readiness | [release-readiness.yml](../.github/workflows/release-readiness.yml), `readiness` job | Runs `scripts/test-check-release-readiness.py` and `scripts/test-check-main-ci-run.py`, and runs `python3 scripts/check-release-readiness.py --tag <tag>`. The readiness check reads the recorded commit from `docs/release-evidence/main-ci-run.json`, checks that an existing tag points to that recorded commit (the record file may be stored in a later commit), verifies the main CI record against GitHub for the CI jobs, verifies the CodeQL `Analyze Rust` check run for the recorded commit against GitHub by commit and check name instead of a workflow run lookup on a branch, and checks that the tag matches the app version and that the recorded commit passed the required CI, licence and security checks. It fails closed when the check run is missing, incomplete, failed or from another app. It never creates a tag or a release. |
| Workflow lint and policy | [ci.yml](../.github/workflows/ci.yml), `workflow-lint` job | `python3 scripts/check-workflow-policy.py` checks job timeouts, full commit SHA action pins, a read-only top-level `permissions` block and explicit scopes in job-level `permissions` blocks, `actionlint` checks workflow syntax and `zizmor` checks workflow security. |
| Documentation links | [ci.yml](../.github/workflows/ci.yml), `docs-links` job | `python3 scripts/check-docs-links.py` checks that every relative Markdown link and heading anchor resolves, `python3 scripts/check-status-docs.py` checks status documents match code features, `python3 scripts/check-slice-3-email-packet.py` checks the slice 3 email packet matches its bundle note, and `python3 scripts/check-ci-docs.py` checks this checklist's documented jobs and timeouts against the workflow YAML. |

The minimum Rust version moved from 1.89.0 to 1.94.0 because `sqlx` 0.9
requires Rust 1.94.0. The required check name changed from `Rust 1.89.0 minimum
version` to `Rust 1.94.0 minimum version`.

### Required-check setup

These steps are complete for `main`; they remain as a reference for a future
change. Configure required checks only after the billing block is fixed and a
run has passed, so GitHub lists the exact check names. Only a repository owner
or administrator can change these settings.

1. Open the repository **Settings → Branches** (or **Settings → Rules →
   Rulesets**) and add a rule for `main`.
2. Require a pull request before merging and require review from code owners.
3. Enable **Require status checks to pass before merging**.
4. Select the checks from the table above after you confirm their exact names
   in GitHub. For matrix jobs, GitHub shows a separate check for each target;
   select the exact names GitHub shows.
5. Confirm on pull request #3 or a test pull request that the required checks
   appear and block merge until they pass. Record the date and an evidence link
   in the [Repository settings](#repository-settings) table above, and change
   only the items you confirmed.

## Start the Release workflow without publishing

The Release workflow has a manual `dry-run` mode. After the workflow file is
on the default branch, start a dry-run run with one of these methods:

- **GitHub web interface:** open **Actions**, select **Release**, select **Run
  workflow**, choose the `main` branch, set **Mode** to `dry-run`, and select
  **Run workflow**.
- **GitHub CLI:** authenticate with `gh auth login`, then run:

  ```sh
  gh workflow run release.yml --ref main -f mode=dry-run
  ```

The `security-audit` job runs `cargo audit`; the `release` job depends on it
and runs the same checks, SBOM generation, release build, checksum creation and
keyless cosign signing steps as a release, then uploads the signed files as a
7-day workflow artifact. The separate `publish` job depends on `release`, has
only `contents: write`, uses the protected `release` environment, and runs only
for a `v*` tag push or a manual `mode=release` run from a `v*` tag ref. The
environment requires approval from the repository owner before the job starts.
The job downloads the artifact and publishes the GitHub release. A dry-run run
skips `publish` and creates no tag, release or release asset. You need
repository write access to start the workflow. Manual dry-run run `52049558480`
on `main` (commit `7407763`) passed on 2026-12-27; its artifact verification is
recorded in the [evidence record](superpowers/reviews/2026-12-22-release-workflow-test-tag-evidence.md#manual-dry-run-on-main).
No release run is recorded yet.

## Main CI record automation

[main-ci-record.yml](../.github/workflows/main-ci-record.yml) runs on every
push to `main`. Its `record` job waits for the `CI` push run for the pushed
commit, runs `python3 scripts/check-main-ci-run.py --commit <sha> --wait
--skip-if-not-head --skip-record-only --require-main-head`, verifies the
record against GitHub, and opens or updates the `main-ci-record` pull request
when `docs/release-evidence/main-ci-run.json` changes.

The job skips a commit that changes only `docs/release-evidence/main-ci-run.json`
and skips when `main` has moved to a newer commit. A record pull request merge
changes only the record file, so it does not start another record pull request.
The job has only `actions: read`, `contents: write` and `pull-requests: write`,
pins every action to a full commit SHA, and sets a 20-minute timeout. It creates
no approval and changes no gate status. The record pull request still needs the
normal review and required checks before merge.

Run `python3 scripts/check-main-ci-run.py --verify --commit <sha>` to verify a
record against GitHub without writing it. Run
`python3 scripts/test-check-main-ci-run.py` when you change the script or the
workflow.

## Release requirements

Release requirements are tracked in one place only: the
[pre-release verification checklist](pre-release-verification-checklist.md).
Every item there is not verified. Do not duplicate those rows here.
