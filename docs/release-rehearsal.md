# Release Rehearsal and Verification

Status: **Manual rehearsal mode is added to the release workflow. No rehearsal
run, tag push or public release is recorded.** This note approves no gate and
does not make a release. The [pre-release verification
checklist](pre-release-verification-checklist.md) stays the source for release
gates.

## Why a rehearsal

The [release workflow](../.github/workflows/release.yml) builds and signs files
for a `v*` tag push, then a separate tag-only job can publish them. A first tag
push would exercise that path for the first time. Use the manual rehearsal path
before any public tag.

## Run a manual rehearsal

1. In GitHub, open **Actions → Release → Run workflow**.
2. Select the branch to test and start the workflow. Manual mode has no input.
3. Wait for the `build` job to finish. The `publish` job is skipped.

Manual mode runs the build, sign and verify steps:

- Generates the SPDX JSON SBOM with Syft and the source name
  `aethermail@<commit>`. It validates that Syft v1.57.2 made the SBOM and that
  the source name matches the release commit. It checks the `sqlcipher-src` and
  `openssl-src` versions. It compares every release component and version in
  the SBOM with `Cargo.lock` and the release inventory.
- Runs the workspace tests and `cargo deny check`.
- Builds the Linux x86_64 release binary.
- Creates `SHA256SUMS` for the binary and SBOM.
- Signs the binary, SBOM and checksum file with keyless Sigstore.
- Runs `scripts/verify-release.py` to check the checksums, SBOM and every
  cosign bundle with the workflow identity for the current ref.
- Uploads the `dist/` files as the Actions artifact
  `release-artifacts-<run id>-<run attempt>` for 7 days.

Manual mode cannot publish. The workflow uses two jobs with separate
permissions:

- `build` has `contents: read` and `id-token: write`. It has no write access to
  repository contents. It runs for manual dispatch and tag pushes.
- `publish` has `contents: write` and `actions: read`. It runs only when this
  condition is true:

```yaml
if: github.event_name == 'push' && startsWith(github.ref, 'refs/tags/v')
```

A manual run has the event name `workflow_dispatch`, even if it starts from a
tag. Therefore GitHub does not start the `publish` job in manual mode. Only a
push of a `v*` tag can start it. The publish job downloads the uploaded
artifacts, re-runs the checksum and signature checks with the tag workflow
identity, runs `scripts/check-spdx-sbom.py` to check the downloaded SBOM
metadata and coverage against the tag commit, and then creates or updates the
GitHub release.

## Where the rehearsal result stays

The rehearsal files stay in the repository's GitHub Actions artifact storage.
They are not attached to a release and are not published. Access follows
repository read access. If the repository becomes public, repository artifacts
can become visible, so do not treat a rehearsal artifact as a secret. The
artifact has no real mailbox data or credentials.

## Check the real SBOM locally

Use [scripts/check-local-sbom.py](../scripts/check-local-sbom.py) from a clean Git tree before a push. Install Syft v1.57.2 first and put it in `PATH`, or pass its path with `--syft`.

```sh
python3 scripts/check-local-sbom.py
```

The command:

- Fails with status 1 if the Git working tree is not clean.
- Checks that the Syft executable reports version 1.57.2.
- Exports `HEAD` to a temporary directory without `target/` or untracked files.
- Generates `dist/aethermail-linux-x86_64.spdx.json` with `SYFT_SOURCE_NAME=aethermail@<HEAD commit>`.
- Runs `scripts/check-spdx-sbom.py` on that file with the `HEAD` commit and the release inventory from `HEAD`.

It does not commit, push, tag or publish.

## Check readiness before a tag

Run the read-only readiness check before you create a `v*` tag. It needs a
`GITHUB_TOKEN` that can read Actions runs for the repository.

```sh
python3 scripts/check-release-readiness.py --tag v0.1.0
```

The [readiness script](../scripts/check-release-readiness.py):

- Reads `crates/app/Cargo.toml` and resolves `version.workspace` from
  `Cargo.toml`. The tag must equal `v<version>`.
- Uses the current `HEAD` commit by default. Pass `--commit <full SHA>` to
  check another commit.
- Reads the latest `CI` and `CodeQL` runs for the commit from GitHub Actions.
- Requires both runs to be complete and successful. It also requires every
  named job in `CI` and `CodeQL`, including the licence inventory, licence
  packet guard, SBOM, cargo-deny and audit checks, to be successful.
- Fails closed when the tag or commit is wrong, the token is missing, a run is
  missing or unfinished, a required job is missing, or a check did not pass.
- Prints only the matched version, commit, workflow paths and run IDs. It never
  creates a tag, pushes, signs or publishes a release.

`--repo owner/name` selects a different repository. The default is
`GITHUB_REPOSITORY` or `hyrated117/AetherMail`.

The readiness check has not run against GitHub from this workspace. Its tests
in [scripts/test-check-release-readiness.py](../scripts/test-check-release-readiness.py)
use synthetic run data.

## Verify a downloaded release

Use [scripts/verify-release.py](../scripts/verify-release.py) after downloading
the release files into one directory. Install `cosign` first and put it in
`PATH`, or pass its path with `--cosign`.

```sh
python3 scripts/verify-release.py --dir dist --tag v0.1.0 --commit <full 40-character SHA>
```

The script:

- Checks that `aethermail-linux-x86_64`,
  `aethermail-linux-x86_64.spdx.json`, `SHA256SUMS` and all three
  `.sigstore.json` bundles exist and are regular files.
- Parses `SHA256SUMS`, rejects unsafe names and verifies every listed SHA-256
  hash.
- Checks that the SBOM is SPDX 2.3 JSON made with Syft v1.57.2, has the source
  name `aethermail@<commit>` for the release commit, and has one `sqlcipher-src`
  entry and one `openssl-src` entry, each with a version. The metadata rules
  come from the shared `scripts/spdx_metadata.py` module that
  `scripts/check-spdx-sbom.py` also uses.
- Runs `cosign verify-blob` for each signed file with issuer
  `https://token.actions.githubusercontent.com` and the exact release workflow
  identity for the given tag.
- Prints fixed progress lines and a clear error. It does not print file
  contents, keys or cosign output.

Help and options:

```sh
python3 scripts/verify-release.py --help
```

- `--commit <full 40-character SHA>` is required. It must match the release
  commit in the SBOM source name.
- `--tag v0.1.0` is required for a normal release verification. It pins the
  identity to that release tag.
- `--identity` takes an exact certificate identity instead. For a rehearsal
  built from `main`, the identity is
  `https://github.com/hyared117/AetherMail/.github/workflows/release.yml@refs/heads/main`.
- You must pass `--tag` or `--identity`. The script does not accept any `v*`
  tag by wildcard.
- `--repo owner/name` changes the repository used by the tag identity.
- `--cosign path` selects a specific cosign executable.

The script checks the files in the directory you pass. It does not prove that
the release code is free of bugs or malware. It makes the supplied checksums,
SBOM and signatures easy to confirm.

## Verification limits

- The manual rehearsal workflow has not run in this workspace. No GitHub
  environment is available here to start it.
- No release exists and no release workflow run is recorded.
- The release verifier was checked locally with synthetic files and a fake
  `cosign` command. Its unit tests run in `scripts/test-verify-release.py`.
  Real keyless verification needs a real signed release or rehearsal artifact
  and a real `cosign` install.
