# Native macOS and Windows SQLCipher Spike Runbook

Status: **Draft procedure. No gate is approved. No code or dependency change is
made by this runbook.**

Date: 2026-12-16

Use this runbook to fill the two open native rows in the
[SQLCipher build spike report](../specs/2026-12-15-sqlcipher-build-spike-report.md):
macOS x86_64 and Windows x86_64. The evidence supports the native macOS and
Windows entry gate in the
[slice 3 plan](../plans/2026-12-15-encrypted-local-storage-slice-3-plan.md) and
the [closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md).
Read the spike test requirements in
[slice 1 plan Step 3](../plans/2026-12-15-encrypted-local-storage-slice-1-plan.md)
and the build tools in the
[OpenSSL provider review](2026-12-15-openssl-provider-review.md).

## Before starting

- Use one native x86_64 macOS runner and one native x86_64 Windows runner. Do
  not use a Linux cross-target run as a substitute.
- Record the runner label, OS version and actual architecture. On macOS check
  `uname -m` returns `x86_64`. On Windows check
  `$env:PROCESSOR_ARCHITECTURE` is `AMD64`.
- Install Rust stable and Cargo. On macOS check the Apple command line tools,
  C compiler, `make` and Perl. On Windows check the MSVC C/C++ build tools and
  Perl. Both Perl and the native C toolchain must be on `PATH`.
- Use fixed test keys only. Do not use the real OS credential store or real
  mail data.
- Use a remote or CI service that can give public run links. This local clone
  has no remote configured. If you use GitHub Actions, reuse the pinned
  checkout and Rust setup actions from `.github/workflows/ci.yml`.
- Pick the baseline commit and record its full SHA. Use the current branch HEAD
  unless a maintainer names another commit.

## 1. Prepare the throwaway run

Use a temporary `workflow_dispatch` workflow or a draft pull request with one
macOS x86_64 job and one Windows x86_64 job. Do not merge the workflow or the
scratch changes. Do not add them to the real workspace.

In each job, copy the tracked tree to a scratch directory. For example on
macOS:

```sh
mkdir -p "$RUNNER_TEMP/aethermail-spike"
git archive HEAD | tar -x -C "$RUNNER_TEMP/aethermail-spike"
cd "$RUNNER_TEMP/aethermail-spike"
```

On Windows, copy the tracked tree to a scratch directory such as
`$env:RUNNER_TEMP\aethermail-spike` and work there with PowerShell. Keep the
checkout clean.

Record for each job:

- run link (the workflow job URL);
- runner label, OS version and architecture;
- date and time in UTC;
- `rustc --version`, `cargo --version`, C compiler version and `perl -v`
  version;
- baseline commit SHA.

## 2. Apply the scratch-only spike setup

In the scratch copy only:

1. Change the workspace `rusqlite` feature in `Cargo.toml` from
   `["bundled"]` to `["bundled-sqlcipher-vendored-openssl"]`. Keep version
   `0.44` and `default-features = false`. Do not use a system `sqlcipher` or
   system OpenSSL feature.
2. Add the temporary test `storage/tests/sqlcipher_spike.rs` from slice 1 plan
   Step 3. Do not copy it back to the real workspace. Use fixed test keys only.
3. Run `cargo fetch` in the scratch copy without `--locked`, so the scratch
   `Cargo.lock` gains the SQLCipher and OpenSSL packages. Confirm the scratch
   lockfile adds only the seven packages in the
   [licence and notice packet](2026-12-15-slice-3-licence-notice-review/README.md)
   and does not remove packages or change unrelated versions. Stop and record
   the difference if it does.
4. Make fresh work and temporary directories for the spike test.

macOS:

```sh
export SPIKE_WORKDIR="$RUNNER_TEMP/aethermail-spike/work"
export SQLITE_TMPDIR="$RUNNER_TEMP/aethermail-spike/tmp"
mkdir -p "$SPIKE_WORKDIR" "$SQLITE_TMPDIR"
```

Windows PowerShell:

```powershell
$root = Join-Path $env:RUNNER_TEMP "aethermail-spike"
$env:SPIKE_WORKDIR = Join-Path $root "work"
$env:TMP = Join-Path $root "tmp"
$env:TEMP = $env:TMP
New-Item -ItemType Directory -Force $env:SPIKE_WORKDIR, $env:TMP | Out-Null
```

On Windows, SQLite uses `TMP` and `TEMP`. Do not rely on `SQLITE_TMPDIR` alone.

## 3. Run the spike test and release build

Run these in the scratch copy. The first build compiles OpenSSL and SQLCipher
from source, so allow time for it. Capture the full log.

macOS:

```sh
cargo test -p aethermail-storage --test sqlcipher_spike --locked -- --nocapture
/usr/bin/time -p cargo build --release --locked -p aethermail-cli
ls -l target/release/aethermail
```

Windows PowerShell:

```powershell
cargo test -p aethermail-storage --test sqlcipher_spike --locked -- --nocapture
$start = Get-Date
cargo build --release --locked -p aethermail-cli
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$seconds = ((Get-Date) - $start).TotalSeconds
Write-Host "release_build_seconds=$seconds"
Get-Item target\release\aethermail.exe
```

Record the exit status of the spike test and the release build. Record the
release build wall time and binary size as extra evidence. The matrix requires
pass or fail for both jobs.

Check the spike test log against the Linux baseline in the spike report under
“Commands run and raw results”. The run must show the same pinned values or
record any difference:

- `spike_result=pass`;
- `key_api=rusqlite::Connection::key`;
- SQLite `3.54.1`, SQLCipher `4.21.0 community`, provider `openssl`, and
  OpenSSL `3.6.3 9 Jun 2026`;
- pinned cipher settings, `temp_store_after_set=2`, and FTS5 encrypted hit
  count `1`;
- marker and SQLite magic text absent from the encrypted database and
  sidecars while open;
- encrypted reopen count `1`, wrong-key open rejected, and plaintext read and
  FTS5 hit count `1`;
- no files left in the isolated temporary directory.

Wrong-key SQLCipher `ERROR CORE` lines may appear on stderr or the Apple
console. Record them. They are expected in this spike and are not a failure
of the spike.

If any check fails, stop. Record the exact error and the run link. Do not patch
workspace code or the real manifests to make the run pass.

## 4. Fill the spike report

Add a native run record to the spike report for each job with:

- run link and baseline commit SHA;
- runner label, OS version, x86_64 architecture and UTC date;
- Rust, Cargo, C compiler and Perl versions;
- spike test result and key output lines;
- release build result, wall time and binary size;
- any failure or difference from Linux.

Then update both native rows in the
[platform matrix](../specs/2026-12-15-sqlcipher-build-spike-report.md). After
build, spike test and release build pass, each row shows `Pass` in those three
columns and a verified status. Record the run link in the native run record.
Replace the `Unverified; stop gate open` status only when the run records
exist. Update the
report status, recommendation and stop-condition wording so they no longer
say the native runs were not done. Leave the Linux rows unchanged.

Do not mark any other gate approved. Do not change `Cargo.toml`,
`Cargo.lock`, `deny.toml`, storage code, startup code or notices in the real
workspace. Confirm the final diff contains documentation changes only and
passes `git diff --check`.

## 5. Clean up

Remove the temporary scratch copy and temporary test files. Close the draft
workflow or branch and do not merge it. Keep the run links and result record
in the spike report.
