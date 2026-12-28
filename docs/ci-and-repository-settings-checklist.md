# CI and Repository Settings Checklist

Status: **Draft checklist. Repository settings are not verified. This checklist
is the source for current workflow jobs, job timeouts and the latest recorded
run status.**

Date: 2026-12-26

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

CI, Native CI, CodeQL and DCO set `concurrency` with
`cancel-in-progress: true`, so a new push to the same pull request or branch
cancels the older run. Release sets `cancel-in-progress: false` so a real tag
publish is not cancelled. Release uses two jobs: `build` has `contents: read`
and `id-token: write`, and the tag-only `publish` job has `contents: write`
and `actions: read`. Manual rehearsal dispatch cannot start `publish`.

| Workflow file | Job ID | Timeout |
| --- | --- | --- |
| [ci.yml](../.github/workflows/ci.yml) | `rust` | 15 minutes |
| [ci.yml](../.github/workflows/ci.yml) | `rust-minimum` | 15 minutes |
| [ci.yml](../.github/workflows/ci.yml) | `sbom` | 15 minutes |
| [ci.yml](../.github/workflows/ci.yml) | `cross-platform` | 15 minutes |
| [ci.yml](../.github/workflows/ci.yml) | `supply-chain` | 15 minutes |
| [ci.yml](../.github/workflows/ci.yml) | `audit` | 15 minutes |
| [ci.yml](../.github/workflows/ci.yml) | `workflow-lint` | 15 minutes |
| [ci.yml](../.github/workflows/ci.yml) | `docs-links` | 15 minutes |
| [native.yml](../.github/workflows/native.yml) | `platform-tests` | 60 minutes |
| [codeql.yml](../.github/workflows/codeql.yml) | `analyze` | 30 minutes |
| [dco.yml](../.github/workflows/dco.yml) | `signoff` | 10 minutes |
| [release.yml](../.github/workflows/release.yml) | `build` | 60 minutes |
| [release.yml](../.github/workflows/release.yml) | `publish` | 15 minutes |

## Workflow run status

Last recorded commit: `89495f7`.

| Workflow | Trigger | Latest recorded run | Earlier recorded runs and notes |
| --- | --- | --- | --- |
| [CI](../.github/workflows/ci.yml) | Push to `main`, every pull request and manual dispatch. | Run 51833532419 on pull request #6 passed all 9 jobs. | Runs 51017968280, 51053316458, 51068999847 and 51073429563 passed before the workflow split; run 51073429563 did not include the `workflow-lint` job. |
| [Native CI](../.github/workflows/native.yml) | Push to `main` and pull requests that change platform paths, plus manual dispatch. | Run 51833532249 on pull request #6 passed all 3 jobs. | Native checks passed in run 51053316458 before the split. |
| [CodeQL](../.github/workflows/codeql.yml) | Push to `main`, pull requests to `main` and a weekly schedule (Monday 03:27 UTC). | Run 51833532303 on pull request #6 passed. | Run 51074757496 failed at upload because code scanning is not enabled for this private repository. The workflow sets `upload: never` and saves the `codeql-rust-sarif` artifact. Run 51833532303 is the first passing CodeQL run recorded. |
| [DCO](../.github/workflows/dco.yml) | Every pull request. | Run 51833532329 on pull request #6 passed. | DCO run 51071762424 passed on pull request #3 before the timeout was added. |
| [Release](../.github/workflows/release.yml) | Push to a `v*` tag (publish path) or manual dispatch (rehearsal only, cannot publish). | No run is recorded. | No release has been made. A manual rehearsal has not run. |

The billing block is fixed. Runs for commit `89495f7` passed on pull request #6; earlier failures came from the billing block, not workflow errors.

## Account block recovery (historical)

The billing block is fixed. Keep these steps for reference if it returns.

### Fix the billing block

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

1. Before the fix, pull request #6 head commit `81f76a1` had failed runs: CI
   51812546784, Native CI 51812546737, DCO 51812546813 and CodeQL
   51812546760. `python3 scripts/check-pr-runs.py` prints the current run IDs.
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
as required checks. None of the checks below is configured as a required check
yet.

| Check name in workflow | Workflow and job | What it runs |
| --- | --- | --- |
| Generate and validate SPDX SBOM | [ci.yml](../.github/workflows/ci.yml), `sbom` job | Generates `dist/aethermail-linux-x86_64.spdx.json` with Syft and runs `python3 scripts/check-spdx-sbom.py Cargo.lock dist/aethermail-linux-x86_64.spdx.json --commit "$GITHUB_SHA"` to check that Syft v1.57.2 made the SBOM from the release commit, check the `sqlcipher-src` and `openssl-src` versions and compare every release component and version with `Cargo.lock` and `inventory/release-crates.csv`. |
| Format, lint and test | [ci.yml](../.github/workflows/ci.yml), `rust` job | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --all-targets --locked`, `cargo test --workspace --doc --locked` and `python3 scripts/check-licence-packet-inventories.py`. |
| Rust 1.94.0 minimum version | [ci.yml](../.github/workflows/ci.yml), `rust-minimum` job | `cargo test --workspace --all-targets --locked` with Rust 1.94.0. |
| Check x86_64-apple-darwin security crate | [ci.yml](../.github/workflows/ci.yml), `cross-platform` job | `cargo check -p aethermail-security --target x86_64-apple-darwin --locked`. |
| Check x86_64-pc-windows-msvc security crate | [ci.yml](../.github/workflows/ci.yml), `cross-platform` job | `cargo check -p aethermail-security --target x86_64-pc-windows-msvc --locked`. |
| Dependency policy | [ci.yml](../.github/workflows/ci.yml), `supply-chain` job | `cargo deny check` with Rust 1.94.0 through the pinned `cargo-deny-action`. |
| Security audit | [ci.yml](../.github/workflows/ci.yml), `audit` job | `cargo audit` through the pinned RustSec `audit-check` action, with `checks: write`. |
| Check commit sign-offs | [dco.yml](../.github/workflows/dco.yml), `signoff` job | `Signed-off-by` line with the commit author's email on each non-merge commit. Dependabot pull requests are skipped. |
| Analyze Rust | [codeql.yml](../.github/workflows/codeql.yml), `analyze` job | CodeQL Rust analysis with build mode `none`. |
| Workflow lint and policy | [ci.yml](../.github/workflows/ci.yml), `workflow-lint` job | `python3 scripts/check-workflow-policy.py` checks job timeouts, full commit SHA action pins, a read-only top-level `permissions` block and explicit scopes in job-level `permissions` blocks, `actionlint` checks workflow syntax and `zizmor` checks workflow security. |
| Documentation links | [ci.yml](../.github/workflows/ci.yml), `docs-links` job | `python3 scripts/check-docs-links.py` checks relative links and anchors, `scripts/check-status-docs.py` checks status documents and stale claims, `scripts/check-slice-3-email-packet.py` checks the slice 3 packet, `scripts/check-licence-packet.py` checks generated licence inventories and the pinned drift baseline, `scripts/test-check-licence-packet.py`, `scripts/test-check-licence-packet-inventories.py`, `scripts/test-check-release-readiness.py`, `scripts/test-check-spdx-sbom.py`, `scripts/test-check-local-sbom.py` and `scripts/test-verify-release.py` test the licence guards, pre-tag release readiness check, SPDX SBOM check, local clean-tree SBOM command and release verifier, and `scripts/check-ci-docs.py` checks documented jobs and timeouts against the workflow YAML. |

### Required-check setup

Configure required checks only after the billing block is fixed and a run has
passed, so GitHub lists the exact check names. Only a repository owner or
administrator can change these settings.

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

## Maintenance

- Last reviewed: 2026-12-26.
- Next review: 2027-01-26, or after any workflow or checklist change.
- Run `python3 scripts/check-local.py` before each commit that changes
  workflows or this checklist.
- Run `python3 scripts/check-pr-runs.py` to print the run IDs for pull request
  #6. It needs `GITHUB_TOKEN` and does not change anything.
- Run `python3 scripts/report-ci-minutes.py` to read job wall-clock minutes by
  workflow and branch, or `python3 scripts/report-ci-minutes.py --run-id <ID>`
  for one run. It needs `GITHUB_TOKEN` and does not change anything.
- Configure required checks only after the billing block is fixed and one run
  passes. See [Required-check setup](#required-check-setup).

## Workflow cost notes

- Native CI is the largest cost. It runs on three operating systems and has a
  60-minute timeout.
- CI has 9 jobs. The Rust test jobs are the main cost.
- Cancellation: CI, Native CI, CodeQL and DCO cancel an older run when the same
  workflow gets a new push on the same branch or pull request. Release does
  not cancel in progress, to protect the tag publish path.
- Rust caching: the pinned `setup-rust-toolchain` action caches by default.
  Native CI and the `cross-platform` job set cache keys to separate the OS or
  target. Release sets `cache: "false"` because it builds the published
  artifacts.
- Measurement: `python3 scripts/report-ci-minutes.py` reports the sum of
  finished job durations as wall-clock job minutes. This is not billed
  minutes. The GitHub billing API returns `403 Resource not accessible by
  personal access token` for the project token, so billed minutes need an
  owner token with billing access.
- Before baseline from recorded runs on commit `89495f7`: run `51833532419`
  (CI, 9 jobs, 12.3 minutes), run `51833532249` (Native CI, 3 jobs, 40.2
  minutes), run `51833532303` (CodeQL, 1 job, 11.1 minutes) and run
  `51833532329` (DCO, 1 job, 0.1 minutes). Total: 14 timed jobs, 63.6
  wall-clock job minutes. Reproduce it with:

  ```sh
  python3 scripts/report-ci-minutes.py --run-id 51833532419 \
    --run-id 51833532249 --run-id 51833532303 --run-id 51833532329
  ```

- After measurement is pending. Run the same command on the new workflow runs
  after they execute and compare totals. Do not claim a saving before this
  measurement exists.
- Keep the GitHub Actions budget at $5 with **Stop usage when budget limit is
  reached**.

## Release requirements

Release requirements are tracked in one place only: the
[pre-release verification checklist](pre-release-verification-checklist.md).
Every item there is not verified. Do not duplicate those rows here.
