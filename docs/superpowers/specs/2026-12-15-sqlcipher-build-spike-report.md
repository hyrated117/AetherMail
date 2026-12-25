# SQLCipher Build Spike Decision Report

Status: Linux spike complete. Native macOS (ARM64 and x86_64) and Windows
(x86_64) runs recorded in CI runs 51017968280 and 51053316458, including
release builds. Clean-tree Syft SBOM check passed locally. The new CI `sbom`
job passed in run 51068294248. The release workflow now runs the same check but
has not run. SBOM is not published yet. Do not approve slice 3 yet.

Date: 2026-12-15

Plan: `docs/superpowers/plans/2026-12-15-encrypted-local-storage-slice-1-plan.md`

Rust minimum note (2026-12-25): the current workspace minimum is Rust 1.94.0.
The Rust 1.89.0 results in this report are historical spike results. Do not pin
`sqlx 0.8.6` to restore Rust 1.89.0 because it would change the pinned
SQLCipher build; see the
[slice 3 plan](../plans/2026-12-15-encrypted-local-storage-slice-3-plan.md).

## Recommendation

Run more checks before slice 3 starts. The technical spike passed on Linux,
including Rust 1.89.0, but one plan stop condition is open and the release
SBOM check is unverified:

1. **Licence review:** `sqlcipher-src` declares
   `MIT AND BSD-3-Clause AND blessing AND WTFPL`. The identifiers `blessing`
   and `WTFPL` are outside the identifiers named in plan Step 2. They need
   explicit licence review before `deny.toml`, `NOTICE` and the dependency
   change are approved.
2. **Native macOS and Windows verification:** native CI runs are now recorded
   for macOS (ARM64 and x86_64) and Windows (x86_64) in runs 51017968280 and
   51053316458, including OS credential-store key lifecycle checks, key
   recovery, confirmed plaintext migration, process-crash recovery and release
   builds. The release SBOM check has not run.
3. **SBOM check:** A clean-tree Syft v1.57.2 run generated
   `dist/aethermail-linux-x86_64.spdx.json` with 400 packages. The SPDX
   validation script passed for `sqlcipher-src` and `openssl-src`. The new CI
   `sbom` job passed in run 51068294248 (job 157682001737). The release workflow
   now runs the same check but has not run. No SBOM has been published yet.

The SQLCipher approach itself is viable on Linux. No technical blocker was
found. No workspace dependency, code or storage file was changed. Only this
report is added.

## Environment and scope

- All spike work ran in an ignored scratch copy under
  `target/sqlcipher-spike/`.
- The baseline copy stayed unchanged.
- The scratch `sqlcipher` copy changed only:
  - the `rusqlite` feature from `bundled` to
    `bundled-sqlcipher-vendored-openssl`;
  - its generated `Cargo.lock`;
  - a candidate `deny.toml` allowlist;
  - two temporary tests under `storage/tests/`.
- No `Cargo.toml`, `Cargo.lock`, `deny.toml`, `NOTICE`, `security/`,
  `storage/`, `core/` or `cli/` file in the real workspace changed.
- Only fixed test keys and temporary test data were used. No real OS
  credential store or mail data was touched.

| Item | Value |
| --- | --- |
| OS | Ubuntu 24.04.5 LTS (Noble Numbat), Linux 7.0.0-38-generic x86_64 |
| CPU | 2 vCPU |
| Rust for release measurements | `rustc 1.100.1 (20ddd0171 2026-11-25)` |
| Cargo for release measurements | `cargo 1.100.1 (3acc79c0c 2026-11-05)` |
| Target | `x86_64-unknown-linux-gnu` |
| Minimum Rust check at spike time | `rustc 1.89.0 (29483883e 2025-08-04)` |
| Cargo feature | `rusqlite = { version = "0.44", default-features = false, features = ["bundled-sqlcipher-vendored-openssl"] }` |
| Runtime cipher | SQLCipher 4.21.0 community |
| Runtime provider | OpenSSL 3.6.3 (9 Jun 2026) |
| SQLite inside SQLCipher | 3.54.1 |
| `cargo-deny` | 0.22.3 |

## Crate versions and licences

The scratch lockfile added seven packages and removed none. Existing package
versions did not change. `rusqlite 0.44.0` and `libsqlite3-sys 0.41.0` stayed
at the same versions, but `libsqlite3-sys` now bundles SQLCipher.

| Crate | Version | Declared licence | Licence files and copyright found |
| --- | --- | --- | --- |
| `sqlcipher-src` | `421.0.0+sqlcipher-4.21.0-sqlite-3.54.1-libtomcrypt-1.18.2` | `MIT AND BSD-3-Clause AND blessing AND WTFPL` | `LICENSE`: MIT, Copyright (c) 2026 Luca Cappelletti. `sqlcipher/LICENSE-sqlcipher`: BSD-3-Clause, Copyright (c) 2025, ZETETIC LLC. `sqlcipher/LICENSE-libtomcrypt`: dual choice, public domain or WTFPL. No separate `blessing` file was present. The crate README says the crate is MIT, SQLCipher is BSD-3-Clause, SQLite is public domain, and libtomcrypt is public domain or WTFPL. |
| `openssl-src` | `300.6.1+3.6.3` | `MIT/Apache-2.0` | Bundles OpenSSL 3.6.3. `LICENSE-MIT`: Copyright (c) 2014 Alex Crichton. `LICENSE-APACHE`: Apache-2.0. `openssl/LICENSE.txt`: Apache-2.0; no specific copyright line in that file. |
| `openssl-sys` | `0.9.118` | `MIT` | `LICENSE-MIT`: Copyright (c) 2014 Alex Crichton. |
| `rsqlite-vfs` | `0.2.0` | `MIT` | No licence file in the crate archive. Lockfile-only via wasm; not in the x86 release tree. |
| `sqlite-wasm-rs` | `0.7.0` | `MIT` | `LICENSE`: MIT. Lockfile-only via wasm; not in the x86 release tree. |
| `thiserror` | `2.0.21` | `MIT OR Apache-2.0` | `LICENSE-MIT`, `LICENSE-APACHE`. Lockfile-only via wasm; not in the x86 release tree. |
| `thiserror-impl` | `2.0.21` | `MIT OR Apache-2.0` | `LICENSE-MIT`, `LICENSE-APACHE`. Lockfile-only proc-macro dependency; not in the x86 release tree. |

SQLCipher reports `cipher_provider=openssl`. The build did not select
LibTomCrypt as the runtime provider. The source crate still contains the
LibTomCrypt files and declares `WTFPL` in its package metadata.

### Licence review stop condition

The real `deny.toml` allows only `Apache-2.0`, `MIT` and `Unicode-3.0`.
In the scratch copy only, these extra identifiers were added:

- `BSD-3-Clause`
- `blessing`
- `WTFPL`

`cargo deny check` exited 0 in the scratch copy with:

```text
advisories ok, bans ok, licenses ok, sources ok
```

It printed only existing duplicate-version warnings for `syn`,
`windows-link` and `windows-sys`.

The plan says to stop and record any identifier outside Apache-2.0, MIT,
Unicode-3.0, BSD-3-Clause or the OpenSSL licence. `blessing` and `WTFPL` meet
that stop condition. Maintainers and legal review must decide whether to
allow them globally or use a narrow scoped exception for `sqlcipher-src` if
`cargo-deny` supports it. `BSD-3-Clause` also needs formal approval as the
SQLCipher licence, even though the plan expected it. Do not edit the real
`deny.toml` before that review.

## Required notice draft and placement

SQLCipher's BSD-3-Clause licence requires the copyright notice, the list of
conditions and the disclaimer to be kept in source distributions and
reproduced in the documentation or other materials for binary
distributions. It also forbids using the ZETETIC LLC name for endorsement
without prior written permission. The design note also says SQLCipher needs
its full notice in a place users can read.

### Proposed placement

Use the
[notice placement draft](../reviews/2026-12-15-slice-3-licence-notice-review/notice-drafts/placement.draft.md).
Slice 3 should:

- add a root file, `THIRD_PARTY_NOTICES.md`, with the full licence texts;
- add a short pointer in `NOTICE` (currently it lists only the AetherMail
  project notice) to `THIRD_PARTY_NOTICES.md`, and keep the existing
  AetherMail notice and trademark paragraph;
- link the file from `README.md`, `storage/README.md`,
  `docs/security/controls.md` and release notes;
- attach `LICENSE`, `NOTICE` and `THIRD_PARTY_NOTICES.md` to release assets
  and source archives so binary users can open the notices without the source
  tree.

Confirm this placement with maintainers and legal review before slice 3.

All real notice edits land in slice 3 with the `deny.toml` and dependency
changes. Do not change `NOTICE` in slice 1.

### SQLCipher notice text

Copy this text verbatim from the packet file
`licence-files/release/sqlcipher-src-421.0.0+sqlcipher-4.21.0-sqlite-3.54.1-libtomcrypt-1.18.2/sqlcipher/LICENSE-sqlcipher`
in the
[licence and notice packet](../reviews/2026-12-15-slice-3-licence-notice-review/README.md)
into `THIRD_PARTY_NOTICES.md` under a `SQLCipher 4.21.0 (Community Edition)`
heading:

```text
Copyright (c) 2025, ZETETIC LLC
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:
    * Redistributions of source code must retain the above copyright
      notice, this list of conditions and the following disclaimer.
    * Redistributions in binary form must reproduce the above copyright
      notice, this list of conditions and the following disclaimer in the
      documentation and/or other materials provided with the distribution.
    * Neither the name of the ZETETIC LLC nor the
      names of its contributors may be used to endorse or promote products
      derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY ZETETIC LLC ''AS IS'' AND ANY
EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL ZETETIC LLC BE LIABLE FOR ANY
DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND
ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### Other required notice texts

Slice 3 should copy the exact files below verbatim. Do not retype them.

| Component | Source file in the pinned crate | Required notice |
| --- | --- | --- |
| SQLCipher 4.21.0 | `sqlcipher/LICENSE-sqlcipher` | Full BSD-3-Clause text and copyright line above. |
| `sqlcipher-src` | `LICENSE` | MIT text, Copyright (c) 2026 Luca Cappelletti. |
| LibTomCrypt 1.18.2 | `sqlcipher/LICENSE-libtomcrypt` | Dual-licence file (public domain or WTFPL). Legal review must confirm the wording and whether a notice is still needed when the OpenSSL provider is selected. |
| OpenSSL 3.6.3 | `openssl/LICENSE.txt` | Full Apache-2.0 text. |
| `openssl-src` | `LICENSE-MIT` and `LICENSE-APACHE` | MIT notice, Copyright (c) 2014 Alex Crichton, and Apache-2.0 text. |
| `openssl-sys` | `LICENSE-MIT` | MIT notice, Copyright (c) 2014 Alex Crichton. |
| SQLite (inside SQLCipher) | no separate `blessing` file found | Crate metadata declares `blessing`; legal review must confirm how to record the public-domain blessing. |

Existing dependencies already built into the binary (for example `rusqlite`
and `libsqlite3-sys`) are not listed in the current `NOTICE`. Slice 3 should
review the whole binary notice set, not only the new crates.

## Commands run and raw results

### 1. Scratch setup and licence check

```sh
# Copies were made only under target/sqlcipher-spike/.
# Scratch Cargo.toml feature changed to bundled-sqlcipher-vendored-openssl.
cargo fetch
cargo metadata --format-version 1
# Scratch deny.toml added BSD-3-Clause, blessing and WTFPL.
cargo deny check
```

Result: `cargo deny check` exited 0. Licence findings are above.

### 2. Baseline release build

```sh
CARGO_TARGET_DIR=../baseline-target cargo build --release --locked -p aethermail-cli
```

Raw result:

```text
status=0
duration_s=117.970
binary_bytes=4308712
```

### 3. Spike integration test, Rust 1.100.1

```sh
SPIKE_WORKDIR=.../work SQLITE_TMPDIR=.../tmp \
  CARGO_TARGET_DIR=../spike-test-target \
  cargo test -p aethermail-storage --test sqlcipher_spike --locked -- --nocapture
```

Raw result: status 0. Compile took 149.623 s on the first build; the test took
0.67 s. Key output:

```text
key_api=rusqlite::Connection::key
sqlite_version=3.54.1
cipher_version=4.21.0 community
cipher_provider=openssl
cipher_provider_version=OpenSSL 3.6.3 9 Jun 2026
cipher_settings=PRAGMA kdf_iter = 256000;
cipher_settings=PRAGMA cipher_page_size = 4096;
cipher_settings=PRAGMA cipher_use_hmac = 1;
cipher_settings=PRAGMA cipher_plaintext_header_size = 0;
cipher_settings=PRAGMA cipher_hmac_algorithm = HMAC_SHA512;
cipher_settings=PRAGMA cipher_kdf_algorithm = PBKDF2_HMAC_SHA512;
initial_temp_store=0
temp_store_after_set=2
fts5_encrypted_hits=1
encrypted_files_open=["encrypted.sqlite", "encrypted.sqlite-wal", "encrypted.sqlite-shm"]
at_rest_open_marker_absent=true
at_rest_open_sqlite_magic_absent=true
encrypted_files_closed=[("encrypted.sqlite", 32768)]
encrypted_reopen_count=1
wrong_key_error=file is not a database
plaintext_read_count=1 plaintext_fts_hits=1
sqlite_tmpdir_files_before=0 after=0
spike_result=pass
```

The wrong-key open also printed these lines directly to stderr:

```text
ERROR CORE sqlcipher_page_cipher: hmac check failed for pgno=1
ERROR CORE sqlite3Codec: error decrypting page 1 data: 1
ERROR CORE sqlcipher_codec_ctx_set_error: 1 lock=0
```

### 4. Spike integration test, Rust 1.89.0 minimum

```sh
SPIKE_WORKDIR=.../work SQLITE_TMPDIR=.../tmp \
  CARGO_TARGET_DIR=../spike-msrv-target cargo +1.89.0 \
  test -p aethermail-storage --test sqlcipher_spike --locked -- --nocapture
```

Raw result: status 0, duration 159.223 s for a clean debug build and test. The
test passed with the same cipher, provider, FTS5, plaintext-read and at-rest
results. Release time and size were not measured with Rust 1.89.0.

### 5. Existing workspace tests under the SQLCipher build

```sh
CARGO_TARGET_DIR=../spike-test-target \
  cargo test --workspace --all-targets --locked
```

Raw result: status 0, duration 62.868 s. All 66 existing workspace tests
passed with the SQLCipher build opening plaintext test databases without a
key. The temporary spike test also passed, for 67 tests total.

### 6. Raw-key API and compile option checks

```sh
SPIKE_WORKDIR=.../work SQLITE_TMPDIR=.../tmp \
  CARGO_TARGET_DIR=../spike-test-target \
  cargo test -p aethermail-storage --test sqlcipher_spike_extra --locked -- --nocapture
```

Raw result: status 0. Key output:

```text
raw_blob_reopen_count=1
raw_blob_pragma_count=1
raw_blob_with_32_byte_key_result=rejected: file is not a database
kdf_bytes_reopen_count=1
kdf_bytes_with_blob_key_result=rejected: file is not a database
compile_option=ENABLE_FTS5
compile_option=HAS_CODEC
compile_option=MAX_MMAP_SIZE=0x7fff0000
compile_option=TEMP_STORE=2
compile_option=THREADSAFE=1
memory_db_initial_temp_store=0
```

### 7. Spike release build

```sh
CARGO_TARGET_DIR=../spike-release-target \
  cargo build --release --locked -p aethermail-cli
```

Raw result:

```text
status=0
duration_s=305.238
binary_bytes=9479768
```

### 8. Cross-target checks (not a native substitute)

Run in the scratch copy on Linux:

```sh
cargo check -p aethermail-storage --target x86_64-apple-darwin --locked
cargo check -p aethermail-storage --target x86_64-pc-windows-msvc --locked
```

Both failed with status 101 while building OpenSSL, as expected without native
toolchains:

- macOS: `cc: error: unrecognized command-line option '-mmacosx-version-min=10.7'`
  then `Error building OpenSSL: 'make' reported failure with exit status: 2`.
- Windows: `Error configuring OpenSSL build: 'perl' reported failure with exit
  status: 127` while configuring `VC-WIN64A`.

### 9. Native macOS, Windows and SBOM

- Native macOS run: GitHub Actions run 51017968280, job 157510466987
  (`macos-latest`, ARM64). Format, lint, build, workspace tests, normal-app
  build and `scripts/check-os-credential-store-macos.sh` all passed (step 9
  success). Keychain-backed checks passed for key lifecycle (backup phrase,
  backup file, check phrase, check file, rotate), stale backups after
  rotation, key recovery from the phrase and from the backup file in safe
  mode, process-crash rotation recovery, migration preview, confirmed
  plaintext migration from the fixed schema version 1 fixture, and
  process-crash migration recovery. Earlier run 50961513229 recorded the first
  native lifecycle checks.
- Native Windows run: GitHub Actions run 51017968280, job 157510467142
  (`windows-latest`, x86_64). Format, lint, build, workspace tests, normal-app
  build and `scripts/check-os-credential-store-windows.ps1` all passed (step 10
  success). Credential Manager-backed checks passed for the same flows.
- Native x86_64 macOS and release builds: GitHub Actions run 51053316458 on
  commit `982c0add1f0fdfacf08aa48b8f88e620979aabeb` added a `macos-15-intel`
  x86_64 job and release app builds on macOS and Windows. Jobs 157630663468
  (`macos-15-intel`, x86_64), 157630663626 (`macos-latest`, ARM64) and
  157630663467 (`windows-latest`, x86_64) all passed formatting, lint,
  workspace build, workspace tests, normal-app build, the platform
  credential-store check and the release app build (steps 6, 7, 8, 9, 10, 11
  and 13 on macOS; steps 6, 7, 8, 9, 10, 12 and 14 on Windows). Release builds
  printed `aethermail 0.1.0`; crash-hook checks stay on debug builds. Release
  results: macOS ARM64 72 s and 10,619,984 bytes; macOS x86_64 362 s and
  11,240,904 bytes; Windows x86_64 796.39 s and 10,708,992 bytes.
- Clean-tree Syft v1.57.2 run passed on 2026-12-22: generated
  `dist/aethermail-linux-x86_64.spdx.json` (400 packages,
  870 KiB, SHA-256 `9d4898c637a261c50f7528d60a1ee3d5de64e407ba86c2070d87ba806a8f985e`).
  `scripts/check-spdx-sbom.py` passed: `sqlcipher-src=420.0.0+sqlcipher-4.20.0-sqlite-3.54.1-libtomcrypt-1.18.2`,
  `openssl-src=300.6.1+3.6.3`. The generated file was removed after the check.
  The new CI `sbom` job passed in run 51068294248 (job 157682001737) on commit
  `708ac5ce8d841b06f9719871769079346debab22`: steps 2 to 6 passed and validation
  printed the same `sqlcipher-src` and `openssl-src` versions. CI and release
  workflows now run the same generation and validation steps. The release
  workflow has not run. No SBOM has been published yet.

## Linux, macOS and Windows matrix

The [slice 3 entry-gate closure checklist](../reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md)
lists the records and approvals still needed to close each open slice 3 entry
gate. Native macOS and Windows runs are recorded in runs 51017968280 and
51053316458; the closure checklist still records no reviewer sign-off.

| Platform | Build | Spike test | Release build | Status |
| --- | --- | --- | --- | --- |
| Linux x86_64 native, Rust 1.100.1 | Pass | Pass | Pass | Verified |
| Linux x86_64 native, Rust 1.89.0 | Pass | Pass | Not measured | Spike test verified |
| macOS (GitHub Actions `macos-latest`, ARM64) | Pass | Pass | Pass | Verified — CI run 51053316458, job 157630663626 |
| Windows x86_64 (GitHub Actions `windows-latest`) | Pass | Pass | Pass | Verified — CI run 51053316458, job 157630663467 |
| macOS x86_64 native (GitHub Actions `macos-15-intel`) | Pass | Pass | Pass | Verified — CI run 51053316458, job 157630663468 |
| Linux cross-check to macOS | Failed in OpenSSL build | Not applicable | Not applicable | Not a native result |
| Linux cross-check to Windows | Failed in OpenSSL setup | Not applicable | Not applicable | Not a native result |

## Native run record template (blank)

Status: **Blank template. No native run is recorded.**

Use this template with the
[native macOS and Windows spike runbook](../reviews/2026-12-16-native-macos-windows-spike-runbook.md).
Copy it for each native run and fill it only with real run results. A reviewer
signature does not replace a run.

```text
### Native run record — <macOS x86_64 | Windows x86_64>

- Run link:
- Baseline commit SHA:
- Runner label:
- OS version:
- Architecture:
- UTC date and time:
- Rust version:
- Cargo version:
- C compiler version:
- Perl version:
- Spike test result:
- Key output lines:
- Release build result:
- Release build wall time:
- Release binary size:
- Differences from Linux or failures:
```

## Native run records (filled)

### Native run record — macOS (GitHub Actions `macos-latest`, ARM64)

- Run link: https://github.com/hyrated117/AetherMail/actions/runs/51017968280/job/157510466987
- Baseline commit SHA: 0d428cfca726c18400aa5aef5c23c3e06f535201
- Runner label: macos-latest (ARM64)
- OS version: macOS (GitHub-hosted runner)
- Architecture: arm64
- UTC date and time: 2026-12-22T09:06:05Z (run start)
- Rust version: toolchain installed by CI (rustup)
- Cargo version: CI default
- C compiler version: CI default
- Perl version: CI default
- Spike test result: Pass (workspace tests + extended OS credential store check)
- Key output lines: step 9 "Check macOS Keychain with the normal build" success; `macOS Keychain check passed with the normal build.`
- Release build result: Not measured
- Release build wall time: Not measured
- Release binary size: Not measured
- Differences from Linux or failures: None recorded. Earlier run 50961513229 recorded the first lifecycle checks. Native x86_64 macOS was recorded in later CI run 51053316458.

### Native run record — Windows (GitHub Actions `windows-latest`, x86_64)

- Run link: https://github.com/hyrated117/AetherMail/actions/runs/51017968280/job/157510467142
- Baseline commit SHA: 0d428cfca726c18400aa5aef5c23c3e06f535201
- Runner label: windows-latest (x86_64)
- OS version: Windows (GitHub-hosted runner)
- Architecture: x86_64
- UTC date and time: 2026-12-22T09:06:05Z (run start)
- Rust version: toolchain installed by CI (rustup)
- Cargo version: CI default
- C compiler version: CI default (MSVC)
- Perl version: CI default
- Spike test result: Pass (workspace tests + extended OS credential store check)
- Key output lines: step 10 "Check Windows Credential Manager with the normal build" success; `Windows Credential Manager check passed with the normal build.`
- Release build result: Not measured
- Release build wall time: Not measured
- Release binary size: Not measured
- Differences from Linux or failures: None recorded.

### Native run record — macOS x86_64 (GitHub Actions `macos-15-intel`)

- Run link: https://github.com/hyrated117/AetherMail/actions/runs/51053316458/job/157630663468
- Baseline commit SHA: 982c0add1f0fdfacf08aa48b8f88e620979aabeb
- Runner label: macos-15-intel (x86_64)
- OS version: macOS 15.8.3 (build 24H241)
- Architecture: x86_64
- UTC date and time: 2026-12-22T12:07:17Z (job start)
- Rust version: rustc 1.100.1 (20ddd0171 2026-11-25)
- Cargo version: cargo 1.100.1 (3acc79c0c 2026-11-05)
- C compiler version: Apple clang version 17.0.0 (clang-1700.0.13.5)
- Perl version: perl 5, version 44, subversion 0 (v5.44.0) built for darwin-thread-multi-2level
- Spike test result: Pass (workspace tests + extended OS credential store check)
- Key output lines: `runner_arch=x86_64`; `macOS Keychain check passed with the normal build.`; `release_build_seconds=362`; `release_binary_bytes=11240904`; `release_binary_sha256=673224c265c1edccfee4bd6d79ad1949a8addc39cb21f8f783c828d6135ac66b`; `aethermail 0.1.0`
- Release build result: Pass
- Release build wall time: 362 s
- Release binary size: 11,240,904 bytes (10.72 MiB)
- Differences from Linux or failures: None recorded. Format, lint, workspace build and tests, normal-app build, Keychain check and release build all passed (steps 6, 7, 8, 9, 10, 11 and 13 success).

### Native run record — macOS ARM64 release build (GitHub Actions `macos-latest`, CI run 51053316458)

- Run link: https://github.com/hyrated117/AetherMail/actions/runs/51053316458/job/157630663626
- Baseline commit SHA: 982c0add1f0fdfacf08aa48b8f88e620979aabeb
- Runner label: macos-latest (ARM64)
- OS version: macOS 26.7.3 (build 25G342)
- Architecture: arm64
- UTC date and time: 2026-12-22T12:07:16Z (job start)
- Rust version: rustc 1.100.1 (20ddd0171 2026-11-25)
- Cargo version: cargo 1.100.1 (3acc79c0c 2026-11-05)
- C compiler version: Apple clang version 21.0.0 (clang-2100.1.1.101)
- Perl version: perl 5, version 44, subversion 0 (v5.44.0) built for darwin-thread-multi-2level
- Spike test result: Pass (workspace tests + extended OS credential store check)
- Key output lines: `runner_arch=arm64`; `macOS Keychain check passed with the normal build.`; `release_build_seconds=72`; `release_binary_bytes=10619984`; `release_binary_sha256=3f5e396126cf18805f93266dd0976916bced6289c347d607d72330057f987c08`; `aethermail 0.1.0`
- Release build result: Pass
- Release build wall time: 72 s
- Release binary size: 10,619,984 bytes (10.13 MiB)
- Differences from Linux or failures: None recorded. Format, lint, workspace build and tests, normal-app build, Keychain check and release build all passed (steps 6, 7, 8, 9, 10, 11 and 13 success).

### Native run record — Windows x86_64 release build (GitHub Actions `windows-latest`, CI run 51053316458)

- Run link: https://github.com/hyrated117/AetherMail/actions/runs/51053316458/job/157630663467
- Baseline commit SHA: 982c0add1f0fdfacf08aa48b8f88e620979aabeb
- Runner label: windows-latest (x86_64)
- OS version: Microsoft Windows NT 10.0.26100.0
- Architecture: AMD64 (x86_64)
- UTC date and time: 2026-12-22T12:07:18Z (job start)
- Rust version: rustc 1.100.1 (20ddd0171 2026-11-25)
- Cargo version: cargo 1.100.1 (3acc79c0c 2026-11-05)
- C compiler version: MSVC (GitHub-hosted runner default; version not printed)
- Perl version: perl 5, version 42, subversion 0 (v5.42.0) built for MSWin32-x64-multi-thread
- Spike test result: Pass (workspace tests + extended OS credential store check)
- Key output lines: `runner_arch=AMD64`; `Windows Credential Manager check passed with the normal build.`; `release_build_seconds=796.3889548`; `release_binary_bytes=10708992`; `release_binary_sha256=494de34721055c2d7bbce34c002b90735c9abf394bb6361ca0aefe28fa6d5c00`; `aethermail 0.1.0`
- Release build result: Pass
- Release build wall time: 796.39 s
- Release binary size: 10,708,992 bytes (10.21 MiB)
- Differences from Linux or failures: None recorded. Format, lint, workspace build and tests, normal-app build, Credential Manager check and release build all passed (steps 6, 7, 8, 9, 10, 12 and 14 success).

## Baseline and spike measurements

Same machine and Rust 1.100.1 toolchain. Both release builds used fresh target
directories. Timing is approximate.

| Item | Baseline | Spike | Notes |
| --- | --- | --- | --- |
| Release build wall time | 117.970 s | 305.238 s | +187.268 s, +158.7%, 2.59x |
| Release binary bytes | 4,308,712 | 9,479,768 | +5,171,056 bytes, +120.0%, 2.20x |
| Release binary size | 4.11 MiB | 9.04 MiB | `aethermail` binary |
| Cipher version and provider | n/a | SQLCipher 4.21.0 community, OpenSSL 3.6.3 | SQLite 3.54.1 |
| Existing workspace tests | Not run in baseline copy | Pass: 66 existing tests | SQLCipher build reads plaintext test databases |
| Spike test result | n/a | Pass | FTS5, plaintext read, at-rest check, temp store |

## Findings

### Cipher build and FTS5

- `PRAGMA cipher_version` returned `4.21.0 community`.
- `PRAGMA cipher_provider` returned `openssl`; provider version was
  `OpenSSL 3.6.3 9 Jun 2026`.
- The default cipher settings matched the expected SQLCipher 4 values:
  `kdf_iter=256000`, page size 4096, HMAC enabled, plaintext header size 0,
  HMAC-SHA512 and PBKDF2-HMAC-SHA512.
- `ENABLE_FTS5` is in the compiled options. A keyed database accepted the
  schema migration, inserted a message, returned one FTS5 hit and reopened
  with the key.
- At-rest spot check: while the keyed database was open, the database file,
  WAL and SHM files did not contain the message marker or SQLite magic text.
  After clean close, only the encrypted database file remained. This is a
  limited spike check; full at-rest tests belong to slice 3.

### Wrong key and raw error shape

A wrong key fails at the first read with the raw error text
`file is not a database`. No message row is returned. SQLCipher also writes
internal error lines directly to stderr, as shown above. These lines contain
no key or message content, but slice 3 must map the error to a fixed user
error and control or suppress the stderr log output. Add tests for both.

### Plaintext reader

The SQLCipher build can create and reopen a schema version 1 plaintext
database with no key. It reads the message row and returns one FTS5 hit. All
66 existing workspace tests also pass under this build. This supports the
migration reader path. Slice 3 must still test explicit no-write behavior,
integrity checks and checkpoint behavior.

### Raw-key API

`rusqlite 0.44` enables its `codec` feature through
`bundled-sqlcipher-vendored-openssl`. It exposes the safe method
`Connection::key(db_name, key_bytes, rekey)`. No private pragma helper was
needed.

Two key formats behave differently:

- Passing 32 raw key bytes to `Connection::key` runs PBKDF2 key derivation.
  A database created this way opens with those bytes and rejects the BLOB
  form.
- Passing a 67-byte ASCII BLOB literal, `x'<64 hex characters>'`, uses the
  bytes as a raw 256-bit key without key derivation. A database created with
  the BLOB form opens with the same BLOB and with
  `PRAGMA key = "x'<64 hex>'"`, and rejects the 32-byte form.

Slice 3 must encode the stored 256-bit key as the BLOB literal form when
calling `Connection::key`, with `rekey=false`. It must not pass 32 raw bytes
as a passphrase and must not log the key. Make this encoding explicit in the
slice 3 plan or design note before coding.

### Temporary store

The build reports compile option `TEMP_STORE=2` and `HAS_CODEC`. Runtime
`PRAGMA temp_store` still reported `0` before setting it, so code must set
`PRAGMA temp_store = MEMORY` on every connection. After setting it, the value
was `2`. No files appeared in the configured `SQLITE_TMPDIR` during the small
spike workload. The workload was small, so slice 3 still needs larger sort
and FTS5 tests that try to force temporary files, plus a check that memory
failure returns a fixed error instead of falling back to files.

### SBOM

Syft v1.57.2 is available for this check. A clean tree with no `target/`
directory produced `dist/aethermail-linux-x86_64.spdx.json` with 400 packages.
The SPDX validation script passed for `sqlcipher-src` and `openssl-src`, with
versions matching `Cargo.lock`. The CI and release workflows now generate and
validate the same file. The new CI `sbom` job passed in run 51068294248. The
release workflow has not run, and no SBOM has been published yet.

## Risks and follow-up gates

- **Build time:** release build time increased by 158.7% (2.59x) on this
  2-vCPU Linux machine. The first vendored build compiles OpenSSL and
  SQLCipher. Native release builds in run 51053316458 took 72 s on
  `macos-latest` (ARM64), 362 s on `macos-15-intel` (x86_64) and 796.39 s on
  `windows-latest` (x86_64). Review CI and release timeouts and caching.
- **Binary size:** the release binary grew by 120.0% (2.20x) to 9.04 MiB.
  Check release packaging, signing and user download size.
- **Licence and notices:** resolve `blessing` and `WTFPL` in `sqlcipher-src`,
  approve `BSD-3-Clause`, and approve the full notice text and placement.
  Legal review is still required. `NOTICE` does not currently contain
  third-party notices.
- **OpenSSL updates:** `openssl-src 300.6.1+3.6.3` pins OpenSSL 3.6.3.
  Updates need new licence, SBOM and notice checks. OpenSSL builds need a C
  toolchain and platform build tools (Perl, SDK or Visual Studio tools).
- **Platform support:** native macOS (ARM64 and x86_64) and Windows x86_64
  builds, workspace tests, OS credential-store checks and release builds
  passed in CI runs 51017968280 and 51053316458. The current release workflow
  is Linux-only; slice 3 still needs the release SBOM check and the other open
  gates before approval.
- **Rust 1.89 (historical):** the spike test passed on Rust 1.89.0. Release
  time and size were only measured on Rust 1.100.1.
- **Error logging and temp store:** slice 3 must handle SQLCipher stderr logs,
  map raw errors to fixed errors, and test temp-store behavior with larger
  workloads.

## Cleanup

The scratch workspace tree under `target/sqlcipher-spike/` is removed after
recording these results. The spike added only this report to the real
workspace. The report is committed with a DCO sign-off and pushed to pull
request #3; pull request #3 is open and not merged. `ROADMAP.md`, `README.md`
and the security controls page now describe the SQLCipher-encrypted store,
explicit plaintext migration and their limits.
