# Encrypted Local Storage Slice 1 Implementation Plan

Status: Spike plan record. The Linux spike is recorded complete in the
[SQLCipher build spike report](../specs/2026-12-15-sqlcipher-build-spike-report.md).
Stop conditions remain open, and slice 3 is not approved. This plan records no
approval. It does not change workspace dependencies, storage code, startup, the
CLI or the user-visible encryption status.

## Goal

Prove that SQLCipher through `rusqlite` can meet the project licence, build
and platform needs before slice 2 or slice 3 starts. Record the result and get
explicit approval.

Approval covers:

- the SQLCipher and OpenSSL licences and required notice texts;
- a bundled SQLCipher build with the vendored OpenSSL provider;
- FTS5 support and reading the current plaintext schema without a key;
- temporary-store behavior;
- release build time and binary size on Linux, macOS and Windows.

## Scope

In scope:

- Read licence and notice terms from the exact pinned crate sources.
- Build and measure a throwaway copy of the workspace.
- Verify native Linux, macOS and Windows results.
- Write one decision report with measurements and a recommendation.

Out of scope:

- No edits to `Cargo.toml`, `Cargo.lock`, `deny.toml` or `NOTICE`.
- No edits to `security/`, `storage/`, `core/` or `cli/`.
- No key generation or storage code from slice 2.
- No keyed open path, schema changes or data migration from slice 3.
- No real OS credential store access and no real mail data.
- No new workspace crate or committed test fixture.

## Starting point

- Workspace minimum Rust version: 1.94.0 (updated from 1.89 on 2026-12-25).
- `rusqlite` in `Cargo.toml` is version 0.44 with `default-features = false`
  and feature `bundled`.
- `deny.toml` allows only Apache-2.0, MIT and Unicode-3.0.
- CI runs Rust checks and tests on Ubuntu. Its macOS and Windows jobs run
  `cargo check -p aethermail-security` only.
- The release workflow builds Linux x86_64, runs tests and cargo-deny, creates
  checksums, signs artifacts with cosign and creates an SPDX JSON SBOM with
  Syft.

## Step 1: Prepare a scratch copy

Use an ignored directory inside the project. Do not change tracked files.

```sh
mkdir -p target/sqlcipher-spike/baseline target/sqlcipher-spike/sqlcipher
tar --exclude=./target --exclude=./.git -cf - . \
  | tar -xf - -C target/sqlcipher-spike/baseline
tar --exclude=./target --exclude=./.git -cf - . \
  | tar -xf - -C target/sqlcipher-spike/sqlcipher
```

Keep the baseline copy unmodified for the size and build-time comparison.

In the scratch `sqlcipher` copy only:

- Change the workspace `rusqlite` feature from `bundled` to
  `bundled-sqlcipher-vendored-openssl`.
- Do not use the `sqlcipher` system-library feature.
- Do not touch the real workspace manifests or lockfile.
- Expect the scratch lockfile to add SQLCipher and OpenSSL crates.

## Step 2: Review licences and notices

Use the scratch lockfile and crate sources, not memory.

1. List the added crates with `cargo tree -p aethermail-storage` and
   `cargo metadata --format-version 1`.
2. Record the exact versions and licence identifiers for SQLCipher,
   `sqlcipher-src`, OpenSSL, `openssl-sys`, `openssl-src` and any new build
   helpers.
3. Read the licence files bundled with those exact crate versions. Confirm
   the copyright lines, licence text and any notice requirements.
4. In the scratch copy only, make a candidate `deny.toml` that adds the
   needed licence identifiers. Run `cargo deny check` there. If an identifier
   is outside Apache-2.0, MIT, Unicode-3.0, BSD-3-Clause or the OpenSSL
   licence, stop and record it for review.
5. Draft the exact text for `NOTICE` and the user-accessible notice location.
   SQLCipher requires its copyright notice and full licence text in a
   user-accessible place. Include required OpenSSL notices.
6. Note that the real `deny.toml`, `NOTICE` and dependency change land
   together in slice 3, after approval.

Stop condition: stop if the licence terms are not acceptable or if the notice
text cannot be placed where users can read it.

## Step 3: Add the scratch spike test

Add one temporary integration test in the scratch copy at
`storage/tests/sqlcipher_spike.rs`. Do not copy it back to the real workspace.
The test uses fixed test keys only and never touches the OS credential store.

The test must check:

1. **Cipher build:** `PRAGMA cipher_version` returns a non-empty value.
   Record the version and provider (`PRAGMA cipher_provider` if available) and
   the cipher settings. Confirm FTS5 is compiled and can be enabled.
2. **Keyed encrypted database:** create a file database, set a fixed raw
   256-bit test key, apply
   `storage/migrations/0001_create_messages.sql`, insert a message, search it
   with FTS5 and read it back. Close, checkpoint and reopen with the key.
3. **At-rest spot check:** inspect the raw database file and sidecars for the
   SQLite magic text and a marker string from the message. They must not
   appear. This is a spike check; full at-rest tests belong to slice 3.
4. **Wrong key:** reopening with a different key fails and returns no message
   data. Record the error shape that slice 3 must map to a fixed message.
5. **Plaintext reader:** create a plaintext schema version 1 database with the
   same build and no key. Insert a message and check FTS5. Close it. Reopen it
   with no key and confirm the row and FTS5 search are readable. This proves
   the migration reader path can work.
6. **Temporary store:** set `temp_store = MEMORY`, run a sort or FTS5 query,
   confirm the pragma value and check that no plaintext temporary database
   appears in the temporary directory. Record the compile-time temp-store
   behavior of the bundled build.
7. **Key API:** record how `rusqlite` 0.44 accepts a raw key and whether it
   exposes a safe key method or needs a private pragma helper. Do not design
   the final key wrapper here.

If a claim fails, record the exact error and stop. Do not patch workspace code
to make the spike pass.

## Step 4: Measure build time and size on Linux

Use the same toolchain and machine for baseline and spike measurements.

1. Build the baseline release binary in a fresh target directory:
   `cargo build --release --locked -p aethermail-cli`.
2. Build the spike release binary in its own fresh target directory.
   The first vendored build compiles OpenSSL and SQLCipher, so allow enough
   time and run it in the background with a log if needed.
3. Record wall time, Rust and Cargo versions, target triple, OS, binary size
   and the change in size. Treat timing as approximate.
4. Run the existing workspace tests in the scratch spike copy. Record whether
   they pass or fail when the same build opens plaintext test databases
   without a key. Do not hide a failure.
5. Run `cargo test -p aethermail-storage --test sqlcipher_spike -- --nocapture`
   and save the output.

Suggested measurements to record:

| Item | Baseline | Spike | Notes |
| --- | --- | --- | --- |
| Release build wall time | ? | ? | Same machine and toolchain |
| Release binary bytes | ? | ? | `aethermail` binary |
| Cipher version and provider | n/a | ? | From spike output |
| Existing workspace tests | ? | ? | Record pass or fail |
| Spike test result | n/a | ? | FTS5, plaintext read, temp store |

## Step 5: Verify on native macOS and Windows runners

The existing Ubuntu cross-target `cargo check` cannot build the bundled C and
OpenSSL code. Native runners are required.

- Use a draft pull request or a temporary `workflow_dispatch` workflow with
  `ubuntu-latest`, `macos-latest` and `windows-latest`.
- Each job copies the workspace to a scratch directory, applies the same
  `rusqlite` feature change there, adds the same spike test and runs the spike
  test and release build.
- Do not merge the temporary workflow or any scratch dependency change.
- Record workflow run links and results in the report.
- If native macOS or Windows runs are not available, stop and mark the spike
  unverified. Do not approve slice 3.

## Step 6: SBOM spot check

- If Syft is available locally or in CI, generate an SPDX JSON file for the
  spike copy and check that SQLCipher and OpenSSL appear as components.
- If Syft is not available in the spike, record that as unverified. Add it to
  the slice 3 release and CI verification gate. Do not claim it works.

## Step 7: Write the decision report

Create one report at
`docs/superpowers/specs/2026-12-15-sqlcipher-build-spike-report.md` with:

- status: spike result, date and tool versions;
- exact crate versions and licences found;
- required notice text draft and proposed placement;
- commands run and raw result summary;
- Linux, macOS and Windows matrix with pass or fail evidence;
- baseline and spike build time and binary size;
- FTS5, plaintext reader, raw key API and temp-store findings;
- cargo-deny result from the scratch copy;
- SBOM result or why it is unverified;
- risks: build time, binary size, OpenSSL updates and notices, licence
  obligations, platform toolchain needs;
- clear recommendation: approve, reject or run more checks.

## Approval gate and stop conditions

Stop and ask for approval before slice 2 starts. Do not start slice 2 or slice
3 as part of this work.

Stop early if any of these occurs:

- a licence is not accepted or a required notice can not be placed for users;
- the vendored SQLCipher build fails on Rust 1.94 or any required platform;
- FTS5 is missing or the plaintext schema cannot be read without a key;
- the temp store writes plaintext files and `temp_store = MEMORY` does not
  prevent it;
- native macOS or Windows build results are missing;
- build time or binary size is rejected by maintainers.

The design note must be updated and reviewed before slice 2 if a stop
condition changes the chosen approach.

## Final checks for this slice

This slice adds only the plan and report documents. It makes no code or
dependency change.

- Confirm `git status --short` shows only the report document change after
  execution.
- Check the report for trailing whitespace and clear English.
- Do not run or claim new encryption behavior.
- Keep the design note, `ROADMAP.md`, `README.md` and the security controls
  page saying the store is unencrypted until slice 3 lands.

## Cleanup

Remove the scratch workspace tree under `target/sqlcipher-spike` and any
temporary CI workflow or draft branch changes after recording results. Leave
the report for review. Do not commit or push unless asked.
