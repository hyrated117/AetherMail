# Slice 3 licence and notice review packet

**Status: draft for legal and maintainer review. No approval is recorded here.**

This packet supports the two remaining slice 3 licence and notice entry gates:

1. licence review for SQLCipher, SQLite, LibTomCrypt, OpenSSL and the current crates;
2. whole-binary notice review and notice placement.

It does not change code, `Cargo.toml`, `Cargo.lock`, `deny.toml`, `NOTICE`,
`storage/`, `core/`, `cli/` or any other entry gate. The final
`THIRD_PARTY_NOTICES.md` is not created here. The packet is a review artifact
only. All open decisions and gates stay open.

**Not covered by this packet:** the OpenSSL provider review, native macOS and
Windows spike runs, and the slice 2 key contract. Those remain separate entry
gates and are not approved here. Slice 3 encryption exists and is verified on
Linux and native macOS and Windows CI. The slice 3 entry gates stay open.

The [slice 3 entry-gate closure checklist](../2026-12-16-slice-3-entry-gate-closure-checklist.md)
lists the records and approvals still needed to close all open entry gates.

## Snapshot and method

- Snapshot refreshed on 2026-12-27 from the current `Cargo.lock` on branch
  `freebuff/7e7ed2226c5739699d3000d2`, commit `165252f`.
- `Cargo.lock` did not change. It contains 375 third-party packages.
- Release trees were measured with
  `cargo tree --locked -p aethermail-app --edges normal` for
  `x86_64-unknown-linux-gnu`, `x86_64-apple-darwin` and
  `x86_64-pc-windows-msvc`. Bundled source reachability was checked with
  `--edges normal,build -i sqlcipher-src` and `-i openssl-src`.
- The refreshed inventories cover all 375 `Cargo.lock` packages:
  273 release components and 102 lockfile-only packages.
- Every `.crate` archive SHA-256 in the inventory matches its `Cargo.lock`
  checksum. Licence files were copied byte for byte with their upstream relative
  paths. No licence text was rewritten.
- The previous 2026-12-15 snapshot is in git history. The
  [2026-12-27 refresh record](evidence/lockfile-refresh-2026-12-27.md) lists the
  old and new versions and the method.
- `python3 scripts/check-licence-packet.py` checks the generated snapshots and
  the baseline in
  [`inventory/known-drift-baseline.json`](inventory/known-drift-baseline.json).
  The refreshed baseline has 0 missing rows and 0 stale rows. `--write` does
  not update the pin and fails when the drift changes. Update the pin only
  after review with `python3 scripts/check-licence-packet.py --pin-baseline`.
  The pin records the checked state and approves nothing.
- `python3 scripts/check-licence-packet-inventories.py` rebuilds the expected
  CSV and Markdown inventories and licence file bytes from `Cargo.lock`,
  `cargo tree` and the cached crate archives. It checks every archive SHA-256
  against `Cargo.lock` and compares all copied licence files byte for byte.
  It also compares packages with no licence file against
  [`inventory/known-missing-licence-files.json`](inventory/known-missing-licence-files.json).
  It fails when a new package version has no licence file or a recorded entry
  becomes stale. The record lists the ten current gaps and approves no
  treatment. Run the script with `--write` to repeat the refresh. It records no
  decision and approves nothing.

## Measured package counts

| Scope | Linux | macOS | Windows | Union |
| --- | ---: | ---: | ---: | ---: |
| Third-party packages in normal release tree | 256 | 209 | 208 | 271 |
| Bundled C source build dependencies compiled into the binary | 2 | 2 | 2 | 2 |
| Total release components for notice review | 258 | 211 | 210 | 273 |

The 271 union normal packages include 23 proc-macro packages. The two bundled
source components are `sqlcipher-src` (build dependency of `libsqlite3-sys`)
and `openssl-src` (build dependency of `openssl-sys`). `openssl-sys` is itself
in all three normal release trees.

The 102 lockfile-only packages are not in the x86 release trees. They include
`rsqlite-vfs 0.2.0`, `sqlite-wasm-rs 0.6.3`, `thiserror 1.0.69` and
`thiserror-impl 1.0.69`. `thiserror 2.0.21` and `thiserror-impl 2.0.21` are in
the current release trees.

## Current SQLCipher and OpenSSL packages

| Package | Version | Role in current graph | Declared licence | Exact files copied |
| --- | --- | --- | --- | --- |
| `sqlcipher-src` | `420.0.0+sqlcipher-4.20.0-sqlite-3.54.1-libtomcrypt-1.18.2` | Bundled SQLCipher source; build dependency | `MIT AND BSD-3-Clause AND blessing AND WTFPL` | `LICENSE`, `sqlcipher/LICENSE-sqlcipher`, `sqlcipher/LICENSE-libtomcrypt` |
| `openssl-src` | `300.6.1+3.6.3` | Bundled OpenSSL source; build dependency | `MIT/Apache-2.0` | `LICENSE-MIT`, `LICENSE-APACHE`, `openssl/LICENSE.txt`, `openssl/external/perl/Text-Template-1.56/LICENSE` |
| `openssl-sys` | `0.9.118` | OpenSSL FFI, in all three normal trees | `MIT` | `LICENSE-MIT` |
| `rusqlite` | `0.43.0` | SQLCipher SQLite wrapper, in all three normal trees | `MIT` | `LICENSE` |
| `libsqlite3-sys` | `0.40.0` | SQLCipher binding, in all three normal trees | `MIT` | `LICENSE` |

Archive SHA-256 values are in
[`inventory/release-crates.csv`](inventory/release-crates.csv) and
[`inventory/lockfile-only-crates.csv`](inventory/lockfile-only-crates.csv).
The full package tables with exact file paths are in
[`inventory/release-crates.md`](inventory/release-crates.md) and
[`inventory/lockfile-only-crates.md`](inventory/lockfile-only-crates.md).

## Facts that need a review decision

1. **Filename correction:** `openssl-src 300.6.1+3.6.3` contains
   `openssl/LICENSE.txt`. It does not contain `OPENSSL-LICENSE.txt`. An earlier
   spike report draft used the wrong name; the report now uses the real path.
   The packet records the real path and copies the real file.
2. **No separate SQLite `blessing` file:** `sqlcipher-src` declares `blessing`
   in its licence expression. Its README says SQLite is public domain, but the
   archive has no separate blessing or SQLite licence file. Legal must approve
   notice wording or a written omission (D2).
3. **LibTomCrypt is present but not the selected provider:** `sqlcipher-src`
   ships LibTomCrypt source and a dual public-domain/WTFPL file. Slice 3 selects
   the OpenSSL provider, not LibTomCrypt. Legal must decide whether to include
   the LibTomCrypt notice anyway or record an omission (D3).
4. **`rsqlite-vfs 0.2.0` has no licence file:** its `Cargo.toml` declares MIT
   and lists `LICENSE` in `include`, but the crate archive has no `LICENSE`
   file. It is not in the Linux, macOS or Windows release graph. It should be
   recorded with the lockfile-only decision (D4). See the
   [rsqlite-vfs licence gap evidence](evidence/rsqlite-vfs-licence-gap.md).
5. **`openssl-src` contains a build-helper licence:** the archive also contains
   `openssl/external/perl/Text-Template-1.56/LICENSE`. It is copied exactly.
   The draft does not put it in the binary notice by default (D4).
6. **Missing licence files in other archives:** the refreshed packet marks ten
   packages with no licence-like file in their crate archives. One is a release
   component: `bitcoin_hashes 0.14.101` (`CC0-1.0`). Nine are lockfile-only:
   `r-efi 5.3.0` and `7.2.0` (`MIT OR Apache-2.0 OR LGPL-2.1-or-later`),
   `ratatui-termina 0.1.0`, `rsqlite-vfs 0.2.0`, `valuable 0.1.1`,
   `vtparse 0.6.2` and `wezterm-input-types 0.1.0` (`MIT`), and
   `winapi-i686-pc-windows-gnu 0.4.0` and
   `winapi-x86_64-pc-windows-gnu 0.4.0` (`MIT/Apache-2.0`). These gaps need a
   written D4 decision before slice 3 starts. No decision is recorded here.
7. **Existing dependency licence expressions:** current packages include
   `MIT OR Apache-2.0`, `Apache-2.0 OR MIT`, `MIT/Apache-2.0`,
   `Unlicense OR MIT`, `(MIT OR Apache-2.0) AND Unicode-3.0` and
   `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT`. Exact files for the
   current release and lockfile-only packages are copied where the archive has
   them, including `LICENSE-THIRD-PARTY`, `COPYING`, `UNLICENSE` and `COPYRIGHT`
   files. The current `deny.toml` passes on the OR expressions by allowing MIT,
   Apache-2.0 and Unicode-3.0.

## Decision list

Each decision needs an explicit answer from legal and maintainers. See the
approval block below. The draft
[D1–D5 decision note](../2026-12-16-slice-3-licence-notice-decisions.md) gives
the trade-offs and recommendations. It leaves the decisions open.

### D1 — Licence policy for `sqlcipher-src`

Approve adding `BSD-3-Clause`, `blessing` and `WTFPL` to `deny.toml`, either
globally or as narrowly scoped exceptions for `sqlcipher-src`. The existing
allow list is only `Apache-2.0`, `MIT` and `Unicode-3.0`. A scratch
`cargo-deny 0.22.3` run passed with the three additions. A separate scratch
test of the narrow `sqlcipher-src` exception also passed; see the
[D1 narrow exception dry run](evidence/d1-narrow-exception-dry-run.md). Also
confirm that no extra allow-list entry is needed for existing OR-expressions
that already pass through MIT/Apache-2.0.

Deferred change: `deny.toml` is not edited in this packet.

### D2 — SQLite `blessing` notice wording

Choose one: approve the proposed SQLite public-domain notice in
[`notice-drafts/THIRD_PARTY_NOTICES.new-components.draft.md`](notice-drafts/THIRD_PARTY_NOTICES.new-components.draft.md),
provide replacement wording, or approve a written decision to omit a separate
SQLite notice. There is no upstream blessing file to copy.

### D3 — LibTomCrypt notice

Choose one: include the exact dual public-domain/WTFPL text from
`sqlcipher/LICENSE-libtomcrypt`, or approve a written omission because OpenSSL
is the selected runtime provider. The source is shipped in the
`sqlcipher-src` archive either way.

### D4 — Whole-binary notice set

Approve the package set for the shipped x86 binaries: all 273 release
components. Decide two scope questions:

- whether the 102 lockfile-only packages are excluded from the binary notice
  file with a recorded reason, or included anyway;
- whether the `openssl-src` Perl `Text-Template` build-helper licence is
  excluded from the binary notice file, or included anyway.

Also decide how to handle the ten packages that have no licence file in
their crate archives, including release component `bitcoin_hashes 0.14.101`.
Proposed default: include the 273 release components with a written treatment
for `bitcoin_hashes`, exclude the 102 lockfile-only packages and the Perl build
helper from the binary notice file, and keep all of them in the packet and SBOM
record. `rsqlite-vfs` and each other package with no licence file still need a
recorded decision.

### D5 — Notice placement and final artifact

Approve the final file and placement plan in
[`notice-drafts/placement.draft.md`](notice-drafts/placement.draft.md): create
root `THIRD_PARTY_NOTICES.md` from the approved exact texts, add a pointer to
`NOTICE`, link it from `README.md`, `storage/README.md` and
`docs/security/controls.md`, attach `LICENSE`, `NOTICE` and
`THIRD_PARTY_NOTICES.md` to release assets and source archives, and link it from
release notes. These are slice 3 implementation changes after approval, not
changes in this packet.

## Packet contents

- [`README.md`](README.md): this file, findings, decision list and approval
  block.
- [`inventory/release-crates.md`](inventory/release-crates.md): readable table of
  all 273 release components, declared licences and exact licence file paths.
- [`inventory/release-crates.csv`](inventory/release-crates.csv): same data plus
  archive names and SHA-256 checksums.
- [`inventory/lockfile-only-crates.md`](inventory/lockfile-only-crates.md) and
  [`inventory/lockfile-only-crates.csv`](inventory/lockfile-only-crates.csv):
  the 102 lockfile-only packages and the packages with no licence file.
- [`inventory/known-missing-licence-files.json`](inventory/known-missing-licence-files.json):
  the ten recorded packages with no licence file; this record approves no
  treatment.
- [`licence-files/release/`](licence-files/release/): exact licence files for
  the current release components, grouped by package and version.
- [`licence-files/lockfile-only/`](licence-files/lockfile-only/): exact licence
  files for the current lockfile-only packages that have them.
- [`evidence/lockfile-refresh-2026-12-27.md`](evidence/lockfile-refresh-2026-12-27.md):
  method and version changes for this refresh.
- [`notice-drafts/THIRD_PARTY_NOTICES.new-components.draft.md`](notice-drafts/THIRD_PARTY_NOTICES.new-components.draft.md):
  full notice draft for the new components, with optional SQLite and
  LibTomCrypt sections marked.
- [`notice-drafts/THIRD_PARTY_NOTICES.whole-binary-index.draft.md`](notice-drafts/THIRD_PARTY_NOTICES.whole-binary-index.draft.md):
  compact package-to-file index to assemble the full notice file.
- [`notice-drafts/NOTICE.pointer.draft.txt`](notice-drafts/NOTICE.pointer.draft.txt):
  proposed pointer paragraph for `NOTICE`.
- [`notice-drafts/placement.draft.md`](notice-drafts/placement.draft.md):
  placement, release asset and source archive plan.
- [`evidence/sqlcipher-src-README.md`](evidence/sqlcipher-src-README.md): exact
  README copied from an earlier `sqlcipher-src` crate, including its
  public-domain statement for SQLite. Historical evidence only.
- [`evidence/d1-narrow-exception-dry-run.md`](evidence/d1-narrow-exception-dry-run.md):
  scratch test of the narrow `sqlcipher-src` exception in `deny.toml`.
  Historical evidence only.
- [`evidence/rsqlite-vfs-licence-gap.md`](evidence/rsqlite-vfs-licence-gap.md):
  archive and upstream repository evidence for the missing `rsqlite-vfs`
  licence file.

## What is not approved by this packet

- No licence exception, `deny.toml` change or final notice text is approved.
- No `THIRD_PARTY_NOTICES.md` exists yet.
- No code, dependency, lockfile or workflow changes are made.
- The OpenSSL provider review gate, native macOS/Windows spike runs and slice 2
  key contract gate remain open.
- The packet records licence and notice evidence only. It approves no gate and
  closes none.

## Approval block

Fill after review. Do not merge the final slice 3 licence/notice changes until
legal and maintainer approval are recorded.

- Legal reviewer: ____________________  Date: ____________
- Maintainer reviewer: ________________  Date: ____________
- Scope or version reviewed (packet, decision note and commit):
  ____________________________________________________________
- Evidence links (review comment, issue or record for each reviewer):
  ____________________________________________________________
- D1 decision (licence policy): ______________________________
- D2 decision (SQLite blessing): _____________________________
- D3 decision (LibTomCrypt): _________________________________
- D4 decision (notice set and exclusions): ___________________
  - Lockfile-only packages: __________________________________
  - Perl Text-Template helper: ______________________________
  - Packages with no licence file: ___________________________
- D5 decision (placement and final files): ___________________
- Outcome in each reviewer's own words:
  ____________________________________________________________
- Conditions or notes: _______________________________________
- Approved commit/change record (to be filled during slice 3):
  ____________________________________________________________
