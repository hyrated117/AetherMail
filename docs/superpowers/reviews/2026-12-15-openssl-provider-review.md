# OpenSSL Provider Review Record — Slice 3

Status: **Draft — awaiting maintainer approval. Not approved.**

Date: 2026-12-15

This record covers one remaining slice 3 entry gate: the separate OpenSSL
provider review. It is prepared from the SQLCipher build spike report and the
slice 3 licence and notice review packet. It does not approve licences,
notices, other entry gates or slice 3 implementation.

Sources:

- [Slice 3 entry-gate closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md)
- [SQLCipher build spike report](../specs/2026-12-15-sqlcipher-build-spike-report.md)
- [Slice 3 licence and notice review packet](2026-12-15-slice-3-licence-notice-review/README.md)
- [Slice 3 implementation plan](../plans/2026-12-15-encrypted-local-storage-slice-3-plan.md)
- [Encrypted local storage design](../specs/2026-12-15-encrypted-local-storage-design.md)

## 1. Review scope and evidence limits

This review checks the planned provider choice and build:

- the vendored SQLCipher build and pinned OpenSSL version;
- the runtime provider reported by SQLCipher;
- the licence and notice files for OpenSSL and its wrapper crates;
- the update rules for OpenSSL and SQLCipher;
- the build tools and platform prerequisites.

Evidence comes from the Linux spike and the packet archive checks. The spike
report says native macOS and Windows runs were not done. Those runs remain a
separate open entry gate. The Linux cross-target checks failed in the OpenSSL
build, so they do not count as native results.

The packet and spike work did not change tracked dependency, code, notice or
lock files. The current tracker still has the `bundled` feature. All build
facts below describe the planned feature change that slice 3 will apply after
approval.

Evidence environment and dates:

- Spike report date: 2026-12-15.
- Linux host: Ubuntu 24.04.5 LTS (Noble Numbat), Linux 7.0.0-38-generic
  x86_64, 2 vCPU, target `x86_64-unknown-linux-gnu`.
- Release toolchain: `rustc 1.100.1 (20ddd0171 2026-11-25)` and
  `cargo 1.100.1 (3acc79c0c 2026-11-05)`.
- Minimum Rust check at spike time: `rustc 1.89.0 (29483883e 2025-08-04)`.
- `cargo-deny`: `0.22.3`.
- Packet base commit: `6fcd5d0`; packet toolchain: `cargo 1.100.1`,
  `rustc 1.100.1`.
- Workspace check on 2026-12-17: root `Cargo.toml` still has
  `features = ["bundled"]`; the planned feature change is not applied.

## 2. Vendored build

Planned feature change in root `Cargo.toml`:

```text
rusqlite = { version = "0.44", default-features = false, features = ["bundled-sqlcipher-vendored-openssl"] }
```

Planned dependency path:

```text
aethermail-app
  -> aethermail-core
    -> aethermail-storage
      -> rusqlite 0.43.0
        -> libsqlite3-sys 0.40.0
          -> build-dependency: sqlcipher-src 420.0.0+sqlcipher-4.20.0-sqlite-3.54.1-libtomcrypt-1.18.2
          -> normal optional dependency: openssl-sys 0.9.118 (feature: vendored)
            -> build-dependency: openssl-src 300.6.1+3.6.3
```

Pinned versions and checksums from the spike and packet:

| Component | Pinned version | Role | Crate archive SHA-256 |
| --- | --- | --- | --- |
| SQLCipher | 4.20.0 community | Bundled cipher implementation | In `sqlcipher-src` below |
| SQLite | 3.54.1 | SQLite inside SQLCipher | In `sqlcipher-src` below |
| LibTomCrypt | 1.18.2 | Source shipped in `sqlcipher-src`; not the selected runtime provider | In `sqlcipher-src` below |
| `sqlcipher-src` | `420.0.0+sqlcipher-4.20.0-sqlite-3.54.1-libtomcrypt-1.18.2` | Build dependency that supplies SQLCipher source | `fd6b5280ed2593d07b2816ec531821c15c306903bcca224716f1fbcc2bbfedfe` |
| OpenSSL | 3.6.3 (9 Jun 2026) | Bundled crypto provider | In `openssl-src` below |
| `openssl-src` | `300.6.1+3.6.3` | Build dependency that supplies OpenSSL source | `46eb8fb9fb3b61ce1c0f8a026c4c1a0714d3a9e138e7fbde78753ce2babc3846` |
| `openssl-sys` | `0.9.118` | OpenSSL FFI linked into the release binary | `19c413d6ec9ebaf5e1c829d355cb3e9f783778d700f135be0921d52fce3c60ae` |

The archive SHA-256 values come from the packet inventories
[`release-crates.csv`](2026-12-15-slice-3-licence-notice-review/inventory/release-crates.csv)
and
[`lockfile-only-crates.csv`](2026-12-15-slice-3-licence-notice-review/inventory/lockfile-only-crates.csv).
The packet checked every archive checksum against `Cargo.lock` where one
exists.

Build facts:

- The scratch `Cargo.lock` added exactly seven packages and removed none.
- The current `Cargo.lock` uses `rusqlite 0.43.0` and `libsqlite3-sys 0.40.0`.
- The feature does not use the `sqlcipher` system-library feature.
- The feature does not use a system OpenSSL library. OpenSSL comes from the
  vendored `openssl-src` build.
- `sqlcipher-src` and `openssl-src` are build dependencies whose C sources are
  compiled into the release binary.
- The refreshed packet counts 273 release components for notice review across
  Linux, macOS and Windows: 271 normal packages plus the two bundled source
  components. `openssl-sys` is in all three normal release trees.
- The refreshed packet has 102 lockfile-only packages, including
  `rsqlite-vfs 0.2.0`, `sqlite-wasm-rs 0.6.3`, `thiserror 1.0.69` and
  `thiserror-impl 1.0.69`. They are not in the x86 release trees.
- The Linux spike reported these compile options:
  `ENABLE_FTS5`, `HAS_CODEC`, `MAX_MMAP_SIZE=0x7fff0000`, `TEMP_STORE=2` and
  `THREADSAFE=1`.
- The SQLCipher build passed all 66 existing workspace tests on Linux.

Linux build impact from the spike, for the record:

| Item | Baseline | Vendored build | Change |
| --- | ---: | ---: | --- |
| Release build wall time | 117.970 s | 305.238 s | +187.268 s, 2.59x |
| Release binary size | 4,308,712 bytes | 9,479,768 bytes | +5,171,056 bytes, 2.20x |

These measurements are from Linux x86_64 with Rust 1.100.1. Release time and
size were not measured with Rust 1.89.0. Native macOS and Windows measurements
do not exist yet.

## 3. Runtime provider

The Linux spike test reports:

| Check | Value |
| --- | --- |
| `sqlite_version` | `3.54.1` |
| `cipher_version` | `4.20.0 community` |
| `cipher_provider` | `openssl` |
| `cipher_provider_version` | `OpenSSL 3.6.3 9 Jun 2026` |
| `cipher_settings` | `kdf_iter=256000`, page size `4096`, HMAC enabled, plaintext header size `0`, HMAC-SHA512, PBKDF2-HMAC-SHA512 |
| FTS5 | `ENABLE_FTS5` present; keyed FTS5 test returned one hit |

The selected runtime provider is OpenSSL. LibTomCrypt source is present in the
`sqlcipher-src` archive, but the build did not select LibTomCrypt as the runtime
provider.

The spike also confirmed the planned key API and limits:

- `Connection::key` exists through the `codec` feature enabled by
  `bundled-sqlcipher-vendored-openssl`.
- A 67-byte ASCII BLOB literal, `x'<64 lowercase hex characters>'`, uses the
  32 key bytes directly.
- Passing 32 raw bytes as a passphrase uses PBKDF2 and does not open a database
  created with the BLOB form. Slice 3 must use the BLOB form.
- Runtime `PRAGMA temp_store` started at `0` despite compile option
  `TEMP_STORE=2`. Slice 3 must set and read back `PRAGMA temp_store = MEMORY`.
- A wrong key produced raw SQLCipher stderr lines. Slice 3 must disable SQLCipher
  logs on every connection and map errors to fixed text. This is slice 3 work,
  not a reason to change the provider.
- The `cipher_memory_security` decision required before slice 3 starts and
  before Step 2 is still open. This review does not choose it. See the
  [decision note](2026-12-16-cipher-memory-security-decision.md).

## 4. Licence and notice terms

Exact files are copied in the
[licence packet](2026-12-15-slice-3-licence-notice-review/README.md). The table
records what is present and what still needs a legal decision.

| Component | Declared licence | Exact files in the packet | Open legal or notice item |
| --- | --- | --- | --- |
| OpenSSL 3.6.3 | Apache-2.0 | `licence-files/release/openssl-src-300.6.1+3.6.3/openssl/LICENSE.txt` | Use the full Apache-2.0 text in the approved notice file. |
| `openssl-src 300.6.1+3.6.3` | `MIT/Apache-2.0` | `LICENSE-MIT`, `LICENSE-APACHE`, plus the OpenSSL file above and `openssl/external/perl/Text-Template-1.56/LICENSE` | Whole-binary scope D4 must decide whether the Perl build-helper licence is included in the binary notice file. |
| `openssl-sys 0.9.118` | `MIT` | `LICENSE-MIT` | Include in the approved whole-binary notice set. |
| `sqlcipher-src` | `MIT AND BSD-3-Clause AND blessing AND WTFPL` | `LICENSE`, `sqlcipher/LICENSE-sqlcipher`, `sqlcipher/LICENSE-libtomcrypt` | D1 must approve the licence identifiers or scoped exceptions. |
| SQLCipher 4.20.0 | BSD-3-Clause | `sqlcipher/LICENSE-sqlcipher` | Full copyright, conditions and disclaimer must be in the notice file. |
| SQLite 3.54.1 | `blessing` declared in crate metadata | No separate blessing file exists | D2 must approve wording or a written omission. |
| LibTomCrypt 1.18.2 | Public domain or WTFPL dual licence | `sqlcipher/LICENSE-libtomcrypt` | D3 must decide whether to include the notice or record an omission. The provider is OpenSSL, not LibTomCrypt. |

Filename correction: an earlier spike report draft named
`OPENSSL-LICENSE.txt`. The `openssl-src 300.6.1+3.6.3` archive contains
`openssl/LICENSE.txt` and no `OPENSSL-LICENSE.txt`. The spike report and this
review use the real path.

The OpenSSL and wrapper terms are present and can be placed in
`THIRD_PARTY_NOTICES.md` after approval. This review does not make the D1-D5
legal or maintainer decisions. Legal approval of the licence policy and notice
wording is still required before slice 3 Step 1.

## 5. Update rules

Current pins:

- `openssl-src` `300.6.1+3.6.3` pins OpenSSL 3.6.3.
- `openssl-sys` is pinned at `0.9.118`.
- `sqlcipher-src` is pinned to SQLCipher 4.20.0, SQLite 3.54.1 and
  LibTomCrypt 1.18.2.
- Release and CI builds use the committed `Cargo.lock` and `--locked`.

Proposed rule for maintainer approval:

1. Treat an OpenSSL, `openssl-src`, `openssl-sys`, SQLCipher or
   `sqlcipher-src` version change as a provider change, not a routine dependency
   update.
2. Do not merge a provider change in slice 3 or later without a new review
   record. A version change must stop the change until the review is approved.
3. For each provider change, re-check the vendored build, provider output,
   pinned cipher settings, licence terms and notice files. Add or update any
   new license file before release.
4. Re-run the clean-tree Syft check and confirm the `sqlcipher-src` and
   `openssl-src` SPDX entries match the new `Cargo.lock` versions.
5. Re-run native Linux, macOS and Windows builds and tests, plus the Rust 1.94.0
   check. Record the run links and results.
6. Review OpenSSL security advisories before a release and record the review.
   An advisory review does not replace the rebuild and tests in items 1-5.
7. Do not switch to a system OpenSSL or LibTomCrypt runtime provider as a
   workaround for an update. A provider change needs its own approval.

These update rules are a proposal. They are not active until a maintainer
approves this record.

## 6. Build tools and platform requirements

The vendored build compiles C and OpenSSL source. It needs more than the Rust
toolchain:

- Rust stable at the workspace minimum 1.94.0 or newer (updated from 1.89.0 on
  2026-12-25). The spike checked Rust 1.100.1 and Rust 1.89.0 on Linux;
  release time and size were measured only with 1.100.1.
- Do not pin `sqlx 0.8.6` to restore Rust 1.89.0: it conflicts with
  `rusqlite 0.43` and would change the pinned `sqlcipher-src 420.0.0` build to
  older bundled SQLCipher 4.5.7, a provider change under section 5. See the
  [slice 3 plan](../plans/2026-12-15-encrypted-local-storage-slice-3-plan.md).
- Cargo with `--locked` and the committed `Cargo.lock`.
- A C compiler and platform build toolchain.
- Perl for the OpenSSL configure and build scripts. The Windows cross-target
  attempt failed because `perl` was missing from the Linux environment.
- On macOS, native Apple command line tools, `make` and the platform SDK. The
  Linux cross-target attempt failed because the compiler did not accept the
  macOS version flag. A native runner is required.
- On Windows, native Visual Studio C/C++ build tools and Perl. The Linux
  cross-target attempt stopped while configuring `VC-WIN64A` because `perl` was
  missing.
- No system OpenSSL library should be selected. The vendored feature uses
  `openssl-src`; `pkg-config` and `vcpkg` appear as crate dependencies in the
  lockfile, but this review does not approve any system-library fallback.
- First vendored builds are slower because OpenSSL and SQLCipher compile from
  source. The Linux release build took 305.238 s on 2 vCPU. Slice 3 must review
  CI and release timeouts and caching.
- Syft is not an OpenSSL build tool. The clean-tree SPDX check passed
  locally with Syft v1.57.2, and the CI `sbom` job passed in run 51068294248.
  It is now a CI and release merge gate; the release workflow has not run. This
  review still does not approve the licence or notice decisions.

Native macOS and Windows runs must still confirm these tools are present and
that the vendored build passes. That is a separate open entry gate.

## 7. Findings and conditions

Recorded facts:

- The planned feature path is consistent with a vendored SQLCipher build that
  uses OpenSSL through `openssl-sys` and `openssl-src 300.6.1+3.6.3`.
- The Linux spike reported `cipher_provider=openssl` and the pinned OpenSSL
  provider version.
- LibTomCrypt is present only as source in `sqlcipher-src` and is not the
  runtime provider.
- The exact OpenSSL licence file is `openssl/LICENSE.txt`, and the spike report
  uses this path.
- The OpenSSL and wrapper licence files are present in the packet.
- Legal decisions D1-D5 are still open.

Conditions for maintainer approval of this provider review:

- Confirm the planned build uses `bundled-sqlcipher-vendored-openssl` and
  `openssl-src 300.6.1+3.6.3`, with no system OpenSSL feature.
- Confirm the runtime provider must be `openssl` with OpenSSL 3.6.3, and that
  LibTomCrypt is not the runtime provider.
- Approve the update rules in section 5, or record changes to them.
- Accept the build tool requirements in section 6 and keep the macOS and
  Windows native runs as a separate open gate.
- Confirm this review does not approve the D1-D5 licence and notice decisions.

## 8. Maintainer approval block

Fill this block after review. Until it is signed, the OpenSSL provider review
gate remains open and slice 3 must not start Step 1.

- Decision: approve / reject / approve with conditions (circle one)
- Maintainer: ______________________________
- Date: ____________________________________
- Scope or version reviewed (this review record and commit):
  __________________________________________
- Evidence link (review comment, issue or record):
  __________________________________________
- Outcome in the reviewer's own words:
  __________________________________________
- Build and version check confirmed (`bundled-sqlcipher-vendored-openssl`,
  `openssl-src 300.6.1+3.6.3`, OpenSSL 3.6.3, no system OpenSSL library and no
  `sqlcipher` system-library feature): yes / no
- Runtime provider check confirmed (`openssl`, OpenSSL 3.6.3 9 Jun 2026, no
  LibTomCrypt runtime provider): yes / no
- Licence and notice terms accepted as facts, subject to the separate legal and
  maintainer D1-D5 decisions: yes / no
- Confirmed that this review does not approve the D1-D5 licence and notice
  decisions: yes / no
- Update rules approved, or approved changes recorded below: yes / no
- Build tool requirements accepted: yes / no
- Native macOS and Windows runs kept as a separate open gate: yes / no
- Conditions or changes:
  ____________________________________________________________
  ____________________________________________________________
- Approval record or commit link:
  ____________________________________________________________

## 9. What this record does not change

- No code, `Cargo.toml`, `Cargo.lock`, `deny.toml`, `NOTICE`,
  `THIRD_PARTY_NOTICES.md`, `storage/`, `core/` or `cli/` file is changed.
- No licence or notice decision is approved.
- The OpenSSL provider gate stays open until the approval block is signed.
- Native macOS and Windows spike runs, the licence and notice decisions, the
  `cipher_memory_security` decision and all other entry gates stay open. The
  slice 2 key contract merge commit `528cd3a` on `freebuff-base` is recorded in
  the [closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md),
  but the checklist items stay open and no gate is approved.
