# Contributing to AetherMail AI

Thank you for your interest in AetherMail AI. This project uses the Developer Certificate of Origin (DCO) 1.1 instead of a Contributor Licence Agreement (CLA).

## Copyright and licence split

- **You keep copyright** in the code, documentation and other work you create.
- **You licence your contribution** to the project and to recipients under the Apache License, Version 2.0. You do not assign copyright.
- **The Project Owner keeps copyright** in the original project work they created.
- **The Project Owner owns the brand.** Rights in the AetherMail AI name and logo stay with the Project Owner and are not granted by the Apache License. See [TRADEMARKS.md](TRADEMARKS.md).
- **The DCO is a sign-off, not a copyright assignment.** It records that you have the right to submit the work under this project's licence.
- **The collective source header** `Copyright © 2026 AetherMail Contributors` does not transfer your copyright. Keep existing copyright and SPDX notices. You may add your own copyright line for new files or substantial changes.
- **No CLA at launch.** The project cannot relicense your contributions under different terms without the permission of the relevant copyright holders. If a CLA is introduced later, it applies only to future contributions unless existing contributors separately agree.

## Sign your work

Every commit in a pull request must include this trailer:

```text
Signed-off-by: Your Name <you@example.com>
```

Use your real name and an email address you control. The email in the sign-off must match the email of the commit author. Add the trailer with:

```sh
git commit -s
```

If you forgot the sign-off on the last commit:

```sh
git commit --amend -s --no-edit
```

For several commits, rebase and add the sign-off to each commit. Automated dependency pull requests from Dependabot are exempt and are checked by review instead.

## Developer Certificate of Origin 1.1

Developer Certificate of Origin
Version 1.1

Copyright (C) 2004, 2006 The Linux Foundation and its contributors.

Everyone is permitted to copy and distribute verbatim copies of this license document, but changing it is not allowed.

Developer's Certificate of Origin 1.1

By making a contribution to this project, I certify that:

(a) The contribution was created in whole or in part by me and I have the right to submit it under the open source license indicated in the file; or

(b) The contribution is based upon previous work that, to the best of my knowledge, is covered under an appropriate open source license and I have the right under that license to submit that work with modifications, whether created in whole or in part by me, under the same open source license (unless I am permitted to submit under a different license), as indicated in the file; or

(c) The contribution was provided directly to me by some other person who certified (a), (b) or (c) and I have not modified it.

(d) I understand and agree that this project and the contribution are public and that a record of the contribution (including all personal information I submit with it, including my sign-off) is maintained indefinitely and may be redistributed consistent with this project or the open source license(s) involved.

The full DCO 1.1 text is available at <https://developercertificate.org/>.

## Pull requests

1. Keep changes small and focused.
2. Add or update tests for behaviour changes.
3. Update documentation when security behaviour or control status changes.
4. Run the local checks before opening a pull request:

   ```sh
   python3 scripts/check-local.py
   ```

   It runs the docs checks, workflow checks and Rust `fmt`, `clippy` and `test` commands from CI. It needs Python 3, Cargo, `actionlint` and `zizmor`. `zizmor` runs online audits by default and needs network access to GitHub. Set `ZIZMOR_OFFLINE=true` to run only offline audits. Install `shellcheck` too so `actionlint` also checks the shell scripts in workflows. It exits with status 1 if any check fails.

5. Do not commit secrets, access tokens, private keys or real mailbox data.
6. Do not describe a security control as implemented unless code and tests exist. See [docs/security/controls.md](docs/security/controls.md).
7. New dependencies need a clear reason. They must pass `cargo deny check` and fit the licence policy in `deny.toml`.
8. Before you create a release tag, run `python3 scripts/check-main-ci-run.py` on `main` to record the passing main CI run for the merge commit in `docs/release-evidence/main-ci-run.json`. The record file is stored in a later commit, so the tag must point to the recorded merge commit, not to the record commit. Then run `python3 scripts/check-release-readiness.py --tag vX.Y.Z` (optionally with `--commit <recorded merge commit>`) or start the manual **Release readiness** workflow. The readiness check reads the recorded commit from the record, checks that an existing tag points to that commit, compares the tag with the app version, checks the recorded main CI run against GitHub for the CI jobs, verifies the CodeQL `Analyze Rust` check run for the recorded commit against GitHub by commit and check name instead of a workflow run lookup on a branch, and confirms that the recorded commit passed the required CI, licence and security checks. It does not create a tag or publish a release. The **Main CI record** workflow also runs after each push to `main`, waits for the passing CI run, verifies the record against GitHub, and opens or updates a pull request for `docs/release-evidence/main-ci-run.json`. It skips commits that change only the record file. You can still run the commands by hand; use `python3 scripts/check-main-ci-run.py --verify --commit <sha>` to verify a record against GitHub without writing it.
9. Run `python3 scripts/check-missing-licence-files.py` and `python3 scripts/test-check-missing-licence-files.py` when you change `Cargo.lock` or the slice 3 licence packet. The guard records the known packages with no licence file in `missing-licence-file-baseline.json` and fails when a new package has no licence file, or when a baseline entry now has one. It records no approval and changes no gate decision.
10. For a Syft SPDX SBOM, run `python3 scripts/enrich-spdx-licences.py <sbom.json>` to set the declared licence from `release-crates.csv`, then run `python3 scripts/check-spdx-sbom.py Cargo.lock <sbom.json>`. Syft 1.58.0 writes `NOASSERTION` as the declared licence for every Cargo crate, so the check fails on a raw Syft file. The CI `sbom` job runs both steps on push to `main` and on pull requests, before any tag. The release workflow runs both steps for a tag. Run `python3 scripts/test-check-spdx-sbom.py` and `python3 scripts/test-enrich-spdx-licences.py` when you change the scripts. The check compares every release component, version and declared licence in the SBOM with `Cargo.lock` and `release-crates.csv`, and fails on missing, extra or mismatched entries. It records no approval and changes no gate decision.

## Documentation checks

When you change documentation, check these items before you open a pull request:

Run the local link check from the repository root:

```sh
python3 scripts/check-docs-links.py
```

It checks every relative Markdown link and heading anchor. It ignores example links inside fenced code blocks and inline code. It prints each error and exits with status 1 if any fail. Fix every error it prints.

When you change a workflow file or the CI and repository settings checklist, run `python3 scripts/check-ci-docs.py` to check that the documented jobs and timeouts match the workflow YAML, and `python3 scripts/check-workflow-policy.py` to check job timeouts, full commit SHA action pins, a read-only top-level `permissions` block and explicit scopes in job-level `permissions` blocks. The CI `docs-links` job runs the documentation checks. The `workflow-lint` job runs the policy check, actionlint and zizmor.

- **Gate wording:** match the gate wording to the source record. Use the [review status index](docs/review-status.md) and the [slice 3 entry-gate closure checklist](docs/superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md). Do not change a gate status or add an approval unless a real review record supports it. Follow the [review outcome recording guide](docs/review-outcome-guide.md) and use the [blank sign-off template](docs/review-outcome-sign-off-template.md).
- **Unchecked boxes:** confirm a review checklist box stays unchecked until a real review exists. A draft, a request, a comment or a docs fix is not a real review. Do not check any box in a documentation-only change.
- **Review status index:** if you add, rename or remove an open gate, review record or draft note, or change its recorded status, update [docs/review-status.md](docs/review-status.md). Keep each link working and use the same status as the source record.

A documentation change never records a decision, approves a gate or checks a gate box.

Report security vulnerabilities privately as described in [SECURITY.md](SECURITY.md). Do not open a public issue for a vulnerability.

By contributing, you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).
