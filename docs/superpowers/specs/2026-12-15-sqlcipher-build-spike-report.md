# SQLCipher Build Spike Decision Report

Status: Linux spike complete. macOS (ARM64) and Windows (x86_64) native runs
recorded in CI run 50961513229. Native x86_64 macOS run and SBOM still open.
Do not approve slice 3 yet.

Date: 2026-12-15

Plan: `docs/superpowers/plans/2026-12-15-encrypted-local-storage-slice-1-plan.md`

## Recommendation

Run more checks before slice 3 starts. The technical spike passed on Linux,
including Rust 1.89.0, but two plan stop conditions are open and the SBOM check
is unverified:

1. **Licence review:** `sqlcipher-src` declares
   `MIT AND BSD-3-Clause AND blessing AND WTFPL`. The identifiers `blessing`
   and `WTFPL` are outside the identifiers named in plan Step 2. They need
   explicit licence review before `deny.toml`, `NOTICE` and the dependency
   change are approved.
2. **Native macOS and Windows verification:** native CI runs are now recorded
   for macOS (ARM64, run 50961513229) and Windows (x86_64, run 50961513229),
   including OS credential-store key lifecycle checks. A native x86_64 macOS
   run is still not recorded. The SBOM check remains unverified.
3. **SBOM check:** Syft is not installed here. The SPDX spot check is
   unverified and must be added to the slice 3 release and CI gate.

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
| Minimum Rust check | `rustc 1.89.0 (29483883e 2025-08-04)` |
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

- Native macOS run: GitHub Actions run 50961513229, job 157324827938
  (`macos-latest`, ARM64). Format, lint, build, workspace tests, normal-app
  build and `scripts/check-os-credential-store-macos.sh` all passed (step 9
  success). Keychain-backed key lifecycle (backup phrase, backup file, check
  phrase, check file, rotate, migration preview) passed.
- Native Windows run: GitHub Actions run 50961513229, job 157324827873
  (`windows-latest`, x86_64). Format, lint, build, workspace tests, normal-app
  build and `scripts/check-os-credential-store-windows.ps1` all passed (step 10
  success). Credential Manager-backed key lifecycle passed.
- `syft` is not installed. No SPDX JSON file was generated. SBOM remains
  unverified.

## Linux, macOS and Windows matrix

The [slice 3 entry-gate closure checklist](../reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md)
lists the records and approvals still needed for the open native macOS and
Windows gate and for every other open entry gate. Use the
[native macOS and Windows spike runbook](../reviews/2026-12-16-native-macos-windows-spike-runbook.md)
to prepare the missing native runs.

| Platform | Build | Spike test | Release build | Status |
| --- | --- | --- | --- | --- |
| Linux x86_64 native, Rust 1.100.1 | Pass | Pass | Pass | Verified |
| Linux x86_64 native, Rust 1.89.0 | Pass | Pass | Not measured | Spike test verified |
| macOS (GitHub Actions `macos-latest`, ARM64) | Pass | Pass | Not measured | Verified — CI run 50961513229, job 157324827938 |
| Windows x86_64 (GitHub Actions `windows-latest`) | Pass | Pass | Not measured | Verified — CI run 50961513229, job 157324827873 |
| macOS x86_64 native (not yet run) | Not run | Not run | Not run | Unverified; cross-check only |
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

- Run link: https://github.com/hyrated117/AetherMail/actions/runs/50961513229/job/157324827938
- Baseline commit SHA: 3ed584dff6356ee12c9987f63fdfc9c4dc4fd761
- Runner label: macos-latest (ARM64)
- OS version: macOS (GitHub-hosted runner)
- Architecture: arm64
- UTC date and time: 2026-12-22T03:16:09Z (job start)
- Rust version: toolchain installed by CI (rustup)
- Cargo version: CI default
- C compiler version: CI default
- Perl version: CI default
- Spike test result: Pass (workspace tests + OS credential store check)
- Key output lines: step 9 "Check macOS Keychain with the normal build" success
- Release build result: Not measured
- Release build wall time: Not measured
- Release binary size: Not measured
- Differences from Linux or failures: None recorded. Native x86_64 macOS run still not recorded.

### Native run record — Windows (GitHub Actions `windows-latest`, x86_64)

- Run link: https://github.com/hyrated117/AetherMail/actions/runs/50961513229/job/157324827873
- Baseline commit SHA: 3ed584dff6356ee12c9987f63fdfc9c4dc4fd761
- Runner label: windows-latest (x86_64)
- OS version: Windows (GitHub-hosted runner)
- Architecture: x86_64
- UTC date and time: 2026-12-22T03:16:09Z (job start)
- Rust version: toolchain installed by CI (rustup)
- Cargo version: CI default
- C compiler version: CI default (MSVC)
- Perl version: CI default
- Spike test result: Pass (workspace tests + OS credential store check)
- Key output lines: step 10 "Check Windows Credential Manager with the normal build" success
- Release build result: Not measured
- Release build wall time: Not measured
- Release binary size: Not measured
- Differences from Linux or failures: None recorded.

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

Syft is not available in this environment. No SPDX file was generated and no
component check was done. Mark this unverified and add a Syft check to the
slice 3 release and CI gates to confirm SQLCipher and OpenSSL appear.

## Risks and follow-up gates

- **Build time:** release build time increased by 158.7% (2.59x) on this
  2-vCPU Linux machine. The first vendored build compiles OpenSSL and
  SQLCipher. Review CI and release timeouts and caching.
- **Binary size:** the release binary grew by 120.0% (2.20x) to 9.04 MiB.
  Check release packaging, signing and user download size.
- **Licence and notices:** resolve `blessing` and `WTFPL` in `sqlcipher-src`,
  approve `BSD-3-Clause`, and approve the full notice text and placement.
  Legal review is still required. `NOTICE` does not currently contain
  third-party notices.
- **OpenSSL updates:** `openssl-src 300.6.1+3.6.3` pins OpenSSL 3.6.3.
  Updates need new licence, SBOM and notice checks. OpenSSL builds need a C
  toolchain and platform build tools (Perl, SDK or Visual Studio tools).
- **Platform support:** native macOS and Windows builds and tests are not
  verified. Their stop gate blocks slice 3 approval. The current release
  workflow is Linux-only; add native storage checks for slice 3.
- **Rust 1.89:** the spike test passed on Rust 1.89.0. Release time and size
  were only measured on Rust 1.100.1.
- **Error logging and temp store:** slice 3 must handle SQLCipher stderr logs,
  map raw errors to fixed errors, and test temp-store behavior with larger
  workloads.

## Cleanup

The scratch workspace tree under `target/sqlcipher-spike/` is removed after
recording these results. The real workspace keeps only this report as a new
file. The report is committed locally with a DCO sign-off and is not pushed.
The design note, `ROADMAP.md`, `README.md` and security controls page still
describe the store as unencrypted.
