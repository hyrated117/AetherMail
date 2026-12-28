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

   To check the real SPDX SBOM before a push, install Syft v1.57.2 and run this command from a clean tree:

   ```sh
   python3 scripts/check-local-sbom.py
   ```

   It fails with status 1 if the Git tree is not clean or the Syft version is not v1.57.2. It exports `HEAD` to a temporary directory without `target/` or untracked files, writes `dist/aethermail-linux-x86_64.spdx.json`, and runs `scripts/check-spdx-sbom.py` on that file with the `HEAD` commit. Pass `--syft <path>` to select the Syft executable. It does not commit, push, tag or publish.

5. Do not commit secrets, access tokens, private keys or real mailbox data.
6. Do not describe a security control as implemented unless code and tests exist. See [docs/security/controls.md](docs/security/controls.md).
7. New dependencies need a clear reason. They must pass `cargo deny check` and fit the licence policy in `deny.toml`.

## Documentation checks

When you change documentation, check these items before you open a pull request:

Run the local link check from the repository root:

```sh
python3 scripts/check-docs-links.py
```

It checks every relative Markdown link and heading anchor. It ignores example links inside fenced code blocks and inline code. It prints each error and exits with status 1 if any fail. Fix every error it prints.

When you change a workflow file or the CI and repository settings checklist, run `python3 scripts/check-ci-docs.py` to check that the documented jobs and timeouts match the workflow YAML, and `python3 scripts/check-workflow-policy.py` to check job timeouts, full commit SHA action pins, a read-only top-level `permissions` block and explicit scopes in job-level `permissions` blocks. The CI `docs-links` job runs the documentation checks. It also runs `python3 scripts/check-licence-packet.py` and fails when generated Cargo.lock crate lists, notice candidates, Markdown inventories or current drift differ from `Cargo.lock`, the existing packet inventories or the pinned `known-drift-baseline.json`. `--write` regenerates the snapshots only when the drift matches the pinned baseline. Update the baseline only after legal review with `python3 scripts/check-licence-packet.py --pin-baseline`. The job runs `python3 scripts/test-check-licence-packet.py`, `python3 scripts/test-verify-release.py`, `python3 scripts/test-check-release-readiness.py`, `python3 scripts/test-check-spdx-sbom.py` and `python3 scripts/test-check-local-sbom.py` to test the baseline guard, release verifier, pre-tag release readiness check, SPDX SBOM check and local clean-tree SBOM command. The `sbom` job runs `python3 scripts/check-spdx-sbom.py` to check that Syft v1.57.2 made the SPDX SBOM from the release commit, check the `sqlcipher-src` and `openssl-src` versions and compare every release component and version in the SPDX SBOM with `Cargo.lock` and `inventory/release-crates.csv`. The `rust` job runs `python3 scripts/check-licence-packet-inventories.py` to compare the four inventories and all licence files with `Cargo.lock` and the cached crate archives; it also fails when a new package has no licence file compared with `inventory/known-missing-licence-files.json`. Use `--write` to regenerate them. `python3 scripts/test-check-licence-packet-inventories.py` tests this check in the `docs-links` job. Run `python3 scripts/check-release-readiness.py --tag v0.1.0` before a release tag. The `workflow-lint` job runs the policy check, actionlint and zizmor.

- **Gate wording:** match the gate wording to the source record. Use the [review status index](docs/review-status.md) and the [slice 3 entry-gate closure checklist](docs/superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md). Do not change a gate status or add an approval unless a real review record supports it. Follow the [review outcome recording guide](docs/review-outcome-guide.md) and use the [blank sign-off template](docs/review-outcome-sign-off-template.md).
- **Unchecked boxes:** confirm a review checklist box stays unchecked until a real review exists. A draft, a request, a comment or a docs fix is not a real review. Do not check any box in a documentation-only change.
- **Review status index:** if you add, rename or remove an open gate, review record or draft note, or change its recorded status, update [docs/review-status.md](docs/review-status.md). Keep each link working and use the same status as the source record.

A documentation change never records a decision, approves a gate or checks a gate box.

Report security vulnerabilities privately as described in [SECURITY.md](SECURITY.md). Do not open a public issue for a vulnerability.

By contributing, you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).
