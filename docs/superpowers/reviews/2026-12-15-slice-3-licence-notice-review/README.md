# Slice 3 licence and notice review packet

**Status: draft for legal and maintainer review. No approval is recorded here.**

This packet supports the two remaining slice 3 licence and notice entry gates:

1. licence review for SQLCipher, SQLite, LibTomCrypt, OpenSSL and the new crates;
2. whole-binary notice review and notice placement.

It does not change code, `Cargo.toml`, `Cargo.lock`, `deny.toml`, `NOTICE`,
`storage/`, `core/`, `cli/` or any other entry gate. The final
`THIRD_PARTY_NOTICES.md` is not created here. The packet is a review artifact
only.

**Not covered by this packet:** the OpenSSL provider review, native macOS and
Windows spike runs, and the slice 2 key contract. Those remain separate entry
gates and are not approved here. Slice 3 encryption is not implemented.

The [slice 3 entry-gate closure checklist](../2026-12-16-slice-3-entry-gate-closure-checklist.md)
lists the records and approvals still needed to close all open entry gates.

## Inventory refresh for this checkout (2026-12-28)

The inventory tables and licence file copies were refreshed against this
checkout's `Cargo.lock`. They now record all 375 third-party packages in that
lockfile: 267 release components and 108 lockfile-only packages. The 267
release components are the 265 third-party packages in the
`aethermail-app` release tree for the three x86 targets (23 of them proc-macro
crates) plus the two bundled source build dependencies `openssl-src` and
`sqlcipher-src`. No package was added to or removed from the lockfile.

Twenty packages have no licence file in their `.crate` archive. The check
fails closed on any package that has no licence file and is not listed in
`inventory/missing-licence-file-baseline.json`; all twenty are recorded in
that baseline. The baseline records the gap only. It records no approval and
changes no gate decision.

The seven planned slice 3 packages from the original scratch snapshot are
kept for the open decisions in
[`inventory/planned-slice-3-release-crates.csv`](inventory/planned-slice-3-release-crates.csv)
(three rows) and
[`inventory/planned-slice-3-lockfile-only-crates.csv`](inventory/planned-slice-3-lockfile-only-crates.csv)
(four rows), and their copied licence files stay in `licence-files/`. Five of
the seven crates are now in this checkout's `Cargo.lock` and also appear in
the refreshed inventories at their locked versions. `sqlcipher-src` is locked
at `420.0.0+sqlcipher-4.20.0-sqlite-3.54.1-libtomcrypt-1.18.2` and
`sqlite-wasm-rs` at `0.6.3`. This refresh changes no decision and records no
approval. The snapshot sections below still describe the original planned
slice 3 graph.

## Snapshot and method

- Base: local commit `6fcd5d0`, clean working tree.
- Toolchain: `cargo 1.100.1`, `rustc 1.100.1`.
- A scratch copy was made from `git archive HEAD` under the ignored
  `target/review-packet/workspace/`.
- The only source change in that scratch copy is one line in root `Cargo.toml`:
  `rusqlite` feature `bundled` becomes `bundled-sqlcipher-vendored-openssl`.
- Scratch `cargo fetch` added exactly seven packages to `Cargo.lock`. No package
  was removed. `rusqlite` stays at `0.44.0` and `libsqlite3-sys` at `0.41.0`.
- Release trees were measured with
  `cargo tree --locked -p aethermail-cli --edges normal` for
  `x86_64-unknown-linux-gnu`, `x86_64-apple-darwin` and
  `x86_64-pc-windows-msvc`. Build-source reachability was checked with
  `--edges normal,build -i <crate>`.
- All 147 crate archives (143 release components plus 4 lockfile-only packages)
  were read from the Cargo cache. Every `.crate` archive SHA-256 in the
  inventory matches its `Cargo.lock` checksum where one exists. Licence files
  were copied byte for byte with their upstream relative paths. No licence text
  was rewritten.

**Lockfile drift note (2026-12-17):** a fresh unlocked `cargo fetch` resolves
`sqlite-wasm-rs 0.7.1` and `sqlcipher-src 422.0.0`, while this packet snapshot
uses `sqlite-wasm-rs 0.7.0` and `sqlcipher-src 421.0.0`. The
[D1 narrow exception dry run](evidence/d1-narrow-exception-dry-run.md) records
the same finding. This note records no decision.

## Measured package counts

| Scope | Linux | macOS | Windows | Union |
| --- | ---: | ---: | ---: | ---: |
| Third-party packages in normal release tree | 127 | 44 | 48 | 141 |
| Bundled C source build dependencies compiled into the binary | 2 | 2 | 2 | 2 |
| Total release components for notice review | 129 | 46 | 50 | 143 |

The 141 normal packages include 10 proc-macro packages. The two bundled source
components are `sqlcipher-src` (build dependency of `libsqlite3-sys`) and
`openssl-src` (build dependency of `openssl-sys`). `openssl-sys` is itself in
all three normal release trees.

Four new lockfile packages are not in the x86 release trees:
`rsqlite-vfs 0.2.0`, `sqlite-wasm-rs 0.7.0`, `thiserror 2.0.21` and
`thiserror-impl 2.0.21`.

## New packages and exact files

All seven added packages and the checksums used for their archives:

| Package | Version | Role in planned graph | Declared licence | Exact files copied |
| --- | --- | --- | --- | --- |
| `sqlcipher-src` | `421.0.0+sqlcipher-4.21.0-sqlite-3.54.1-libtomcrypt-1.18.2` | Bundled SQLCipher source; build dependency | `MIT AND BSD-3-Clause AND blessing AND WTFPL` | `LICENSE`, `sqlcipher/LICENSE-sqlcipher`, `sqlcipher/LICENSE-libtomcrypt` |
| `openssl-src` | `300.6.1+3.6.3` | Bundled OpenSSL source; build dependency | `MIT/Apache-2.0` | `LICENSE-MIT`, `LICENSE-APACHE`, `openssl/LICENSE.txt`, `openssl/external/perl/Text-Template-1.56/LICENSE` |
| `openssl-sys` | `0.9.118` | OpenSSL FFI, in all three normal trees | `MIT` | `LICENSE-MIT` |
| `rsqlite-vfs` | `0.2.0` | Lockfile-only via wasm | `MIT` | **None in `.crate` archive** |
| `sqlite-wasm-rs` | `0.7.0` | Lockfile-only via wasm | `MIT` | `LICENSE` |
| `thiserror` | `2.0.21` | Lockfile-only via wasm | `MIT OR Apache-2.0` | `LICENSE-MIT`, `LICENSE-APACHE` |
| `thiserror-impl` | `2.0.21` | Lockfile-only proc-macro | `MIT OR Apache-2.0` | `LICENSE-MIT`, `LICENSE-APACHE` |

Archive SHA-256 values for the current inventories are in
[`inventory/release-crates.csv`](inventory/release-crates.csv) and
[`inventory/lockfile-only-crates.csv`](inventory/lockfile-only-crates.csv).
The planned packages' rows are in
[`inventory/planned-slice-3-release-crates.csv`](inventory/planned-slice-3-release-crates.csv)
and
[`inventory/planned-slice-3-lockfile-only-crates.csv`](inventory/planned-slice-3-lockfile-only-crates.csv).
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
6. **Existing dependency licence expressions:** current packages include
   `MIT OR Apache-2.0`, `Apache-2.0 OR MIT`, `MIT/Apache-2.0`,
   `Unlicense OR MIT`, `(MIT OR Apache-2.0) AND Unicode-3.0` and
   `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT`. Exact files for all
   141 normal packages are copied, including `LICENSE-THIRD-PARTY`, `COPYING`,
   `UNLICENSE` and `COPYRIGHT` files. The current `deny.toml` passes on the OR
   expressions by allowing MIT, Apache-2.0 and Unicode-3.0.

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

Approve the package set for the shipped x86 binaries: all 141 normal release
packages plus `sqlcipher-src` and `openssl-src` (143 components). Decide two
scope questions:

- whether the four lockfile-only packages (`rsqlite-vfs`, `sqlite-wasm-rs`,
  `thiserror`, `thiserror-impl`) are excluded from the binary notice file with
  a recorded reason, or included anyway;
- whether the `openssl-src` Perl `Text-Template` build-helper licence is
  excluded from the binary notice file, or included anyway.

Proposed default: include the 143 release components, exclude the four
lockfile-only packages and the Perl build helper from the binary notice file,
and keep all of them in the packet and SBOM record. `rsqlite-vfs` still needs a
recorded decision for its missing licence file.

### D5 — Notice placement and final artifact

Approve the final file and placement plan in
[`notice-drafts/placement.draft.md`](notice-drafts/placement.draft.md):
create root `THIRD_PARTY_NOTICES.md` from the approved exact texts, add a pointer
to `NOTICE`, link it from `README.md`, `storage/README.md` and
`docs/security/controls.md`, attach `LICENSE`, `NOTICE` and
`THIRD_PARTY_NOTICES.md` to release assets and source archives, and link it from
release notes. These are slice 3 implementation changes after approval, not
changes in this packet.

## Packet contents

- [`README.md`](README.md): this file, findings, decision list and approval
  block.
- [`inventory/release-crates.md`](inventory/release-crates.md): readable table of
  the 267 release components in this checkout's `Cargo.lock`, declared
  licences and exact licence file paths.
- [`inventory/release-crates.csv`](inventory/release-crates.csv): same data plus
  archive names and SHA-256 checksums.
- [`inventory/lockfile-only-crates.md`](inventory/lockfile-only-crates.md) and
  [`inventory/lockfile-only-crates.csv`](inventory/lockfile-only-crates.csv):
  the 108 lockfile-only packages in this checkout's `Cargo.lock` and the
  missing licence files recorded in the baseline.
- [`inventory/planned-slice-3-release-crates.csv`](inventory/planned-slice-3-release-crates.csv)
  and
  [`inventory/planned-slice-3-lockfile-only-crates.csv`](inventory/planned-slice-3-lockfile-only-crates.csv):
  the seven planned slice 3 packages from the original snapshot, retained for
  the open decisions.
- [`licence-files/release/`](licence-files/release/): exact licence files for
  the current release components and the planned slice 3 release packages held
  for the open decisions, grouped by package and version.
- [`licence-files/lockfile-only/`](licence-files/lockfile-only/): exact licence
  files for the current and planned lockfile-only packages that have them.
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
  README copied from the `sqlcipher-src` crate, including its public-domain
  statement for SQLite.
- [`evidence/d1-narrow-exception-dry-run.md`](evidence/d1-narrow-exception-dry-run.md):
  scratch test of the narrow `sqlcipher-src` exception in `deny.toml`.
- [`evidence/rsqlite-vfs-licence-gap.md`](evidence/rsqlite-vfs-licence-gap.md):
  archive and upstream repository evidence for the missing `rsqlite-vfs`
  licence file.

## What is not approved by this packet

- No licence exception, `deny.toml` change or final notice text is approved.
- No `THIRD_PARTY_NOTICES.md` exists yet.
- No code, dependency, lockfile or workflow changes are made.
- The OpenSSL provider review gate, native macOS/Windows spike runs and slice 2
  key contract gate remain open.
- This packet makes no statement that slice 3 encryption is implemented.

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
- D5 decision (placement and final files): ___________________
- Outcome in each reviewer's own words:
  ____________________________________________________________
- Conditions or notes: _______________________________________
- Approved commit/change record (to be filled during slice 3):
  ____________________________________________________________
