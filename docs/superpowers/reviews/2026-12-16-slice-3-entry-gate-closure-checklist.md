# Slice 3 Entry-Gate Closure Checklist

Status: **Draft. No gate is approved by this checklist. No box is checked.**

Date: 2026-12-16

This checklist lists the records and approvals still needed to close each
open slice 3 entry gate. It does not approve any gate. Use it with the
[slice 3 plan](../plans/2026-12-15-encrypted-local-storage-slice-3-plan.md),
which says to stop while any gate is open.

The design amendment gate is already closed: the amendment is approved by the
Project Owner (@hyrated117) on 2026-12-15 in the design change record and
committed in `6fcd5d0`. All other entry gates are listed below.

## 1. Licence decisions and SQLCipher notices (D1–D3)

Record in the approval block of the
[licence and notice review packet](2026-12-15-slice-3-licence-notice-review/README.md):

- [ ] Legal reviewer name and date.
- [ ] Maintainer reviewer name and date.
- [ ] D1 decision: approve `BSD-3-Clause`, `blessing` and `WTFPL` globally, or
      record narrow exceptions for `sqlcipher-src`. State the exact
      identifiers and scope. If narrow exceptions are chosen, record that
      Step 1 must confirm `cargo deny` accepts them. If it does not, stop and
      record a new legal and maintainer decision before using global entries.
      If global entries are chosen, record that decision instead. Confirm that
      existing OR-expressions need no new entry.
- [ ] D2 decision: approve the exact SQLite public-domain notice wording,
      provide replacement wording, or approve a written omission and reason.
- [ ] D3 decision: include the exact LibTomCrypt notice text with a clear
      label that it is bundled source and not the selected runtime provider, or
      approve a written omission and reason because OpenSSL is the runtime
      provider.
- [ ] Conditions or notes, if any, and an approval record or link. The
      packet's approved commit/change record is filled during slice 3.
- [ ] After both reviewers approve, complete the chosen D1–D5 options and
      approval fields in the
      [D1–D5 decision note](2026-12-16-slice-3-licence-notice-decisions.md),
      or link the signed packet approval block there. Update the packet and
      decision note status only after both reviewers approve.

## 2. Whole-binary notice set and placement (D4–D5)

Use the same packet approval block and reviewer approvals as section 1.
Record:

- [ ] D4 decision: approve the 273 release components for the x86 binary
      notice file, including existing dependencies. Record how to handle the
      release component with no licence file in its archive
      (`bitcoin_hashes 0.14.101`).
- [ ] D4 decision for the 102 lockfile-only packages: include them or exclude
      them with a written reason. Record that nine of them have no licence
      file in their archives, including `rsqlite-vfs 0.2.0`, and that each must
      be reviewed before any release that ships it. Keep all 102 packages in
      the packet and SBOM record.
- [ ] D4 decision for the `openssl-src` Perl `Text-Template` build-helper
      licence: include it or exclude it with a written reason. Keep the file
      in the packet and build-source record.
- [ ] If D4 excludes the lockfile-only packages or the Perl helper, record
      that the exclusion holds only while all shipped targets exclude them. A
      later release or source bundle that ships them needs a new review.
- [ ] D5 decision: approve the
      [placement plan](2026-12-15-slice-3-licence-notice-review/notice-drafts/placement.draft.md)
      as written, or record the approved changes.
- [ ] Any D4 or D5 conditions or notes, and an approval record or link. The
      packet's approved commit/change record is filled during slice 3.

## 3. OpenSSL provider review

Complete the maintainer approval block in
[the provider review](2026-12-15-openssl-provider-review.md):

- [ ] Decision: approve, reject, or approve with conditions.
- [ ] Maintainer name and date.
- [ ] Confirm the planned `bundled-sqlcipher-vendored-openssl` build uses
      OpenSSL 3.6.3 through `openssl-src 300.6.1+3.6.3`, with no system OpenSSL
      library and no `sqlcipher` system-library feature.
- [ ] Confirm the runtime provider is `openssl` with OpenSSL 3.6.3, with no
      system-library fallback, and that LibTomCrypt is not the runtime
      provider.
- [ ] Accept the licence and notice terms as facts, subject to the separate
      D1–D5 legal and maintainer decisions.
- [ ] Confirm that this review does not approve the D1–D5 licence and notice
      decisions.
- [ ] Approve the update rules, or record approved changes.
- [ ] Accept the build tool requirements, and keep the native macOS and
      Windows runs as a separate open gate.
- [ ] Record conditions or changes, if any, and an approval record or link.
- [ ] Update the review status only after the block is signed.

## 4. `cipher_memory_security` decision

Complete one decision record in the
[decision note](2026-12-16-cipher-memory-security-decision.md#decision-to-record):

- [ ] Maintainer name and date.
- [ ] Choose **OFF** or **ON**. Do not leave both choices selected.
- [ ] If **OFF**, record the written reason.
- [ ] If **ON**, record the Step 2 setup and test condition: enable
      `PRAGMA cipher_memory_security = ON` after the cipher settings and before
      the key-check query, read it back, and add tests. Record the native
      benchmark results, lock-limit checks, and the benchmark or review link
      required by the decision note.
- [ ] Record notes or conditions, if any.
- [ ] Link the completed decision from the provider review.
- [ ] Update the decision status only after the record is complete.

## 5. Native macOS and Windows spike runs

Use the
[native macOS and Windows spike runbook](2026-12-16-native-macos-windows-spike-runbook.md)
to prepare the two native runs. Record in the
[SQLCipher build spike report](../specs/2026-12-15-sqlcipher-build-spike-report.md):

- [ ] Native macOS x86_64 build, spike test and release build pass.
- [ ] Native Windows x86_64 build, spike test and release build pass.
- [ ] Run links and results for both native runs, with runner OS and
      architecture, toolchain and date.
- [ ] Update both native rows in the platform matrix with the pass results and
      a verified status. Replace the “Unverified; stop gate open” status.
      Cross-target runs do not count.
- [ ] Update the report status, recommendation and stop-condition wording so
      the native macOS and Windows stop point is closed.

## 6. Slice 2 key contract merge

The slice 2 plan is already approved, and commit `4a2139f` contains the key
contract. Merge commit `528cd3a` on `freebuff-base` merges `4a2139f` into the
base locally, recorded on 2026-12-17. Check on 2026-12-17: `freebuff-base`
contains `4a2139f`, and merge commit `528cd3a` has parents `fc3b1d4` and
`4a2139f`. The items below stay open. This record closes no gate.

- [ ] Merge slice 2 into `freebuff-base`.
- [ ] Record the merge commit or link.
- [ ] Confirm `freebuff-base` contains `4a2139f`.

## Before slice 3 starts

After all entry gates close, record the plan approval separately:

- [ ] Project Owner approval of the revised slice 3 plan, with name and date.
      Record it in the plan status or an approval record linked from it.
- [ ] Change the plan status from “Not approved” to approved only after all
      gate records exist.

This plan approval is not an entry gate. Slice 3 must not start until the
entry gates and this approval are complete.
