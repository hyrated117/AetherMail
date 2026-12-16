# Slice 3 Entry-Gate Closure Checklist

Status: **Draft. No gate is approved. No box is checked.**

Date: 2026-12-16

This checklist lists the records and approvals still needed to close each
open slice 3 entry gate. It does not approve any gate. Use it with the
[slice 3 plan](../plans/2026-12-15-encrypted-local-storage-slice-3-plan.md),
which says to stop while any gate is open.

The design amendment gate is already closed: the amendment is approved and
committed in `6fcd5d0`. All other entry gates are listed below.

## 1. Licence decisions and SQLCipher notices (D1–D3)

Record in the approval block of the
[licence and notice review packet](2026-12-15-slice-3-licence-notice-review/README.md):

- [ ] Legal reviewer name and date.
- [ ] Maintainer reviewer name and date.
- [ ] D1 decision: approve `BSD-3-Clause`, `blessing` and `WTFPL` globally, or
      record narrow exceptions for `sqlcipher-src`. State the exact
      identifiers and scope. If scoped entries are chosen, record that
      `cargo deny` accepts them. If global entries are chosen, record that
      decision instead. Confirm that existing OR-expressions need no new
      entry.
- [ ] D2 decision: approve the exact SQLite public-domain notice wording,
      provide replacement wording, or approve a written omission and reason.
- [ ] D3 decision: include the exact LibTomCrypt notice text, or approve a
      written omission and reason because OpenSSL is the runtime provider.
- [ ] Conditions, if any, and the approval record or commit link.
- [ ] Update the packet and
      [D1–D5 decision note](2026-12-16-slice-3-licence-notice-decisions.md)
      status only after both reviewers approve.

## 2. Whole-binary notice set and placement (D4–D5)

Use the same packet approval block and record:

- [ ] D4 decision: approve the 143 release components for the x86 binary
      notice file, including existing dependencies.
- [ ] D4 decision for the four lockfile-only packages (`rsqlite-vfs`,
      `sqlite-wasm-rs`, `thiserror`, `thiserror-impl`): include them or exclude
      them with a written reason. Record that `rsqlite-vfs` has no licence
      file in its archive.
- [ ] D4 decision for the `openssl-src` Perl `Text-Template` build-helper
      licence: include it or exclude it with a written reason.
- [ ] D5 decision: approve the
      [placement plan](2026-12-15-slice-3-licence-notice-review/notice-drafts/placement.draft.md)
      as written, or record the approved changes.
- [ ] Approval record or commit link for D4 and D5.

## 3. OpenSSL provider review

Complete the maintainer approval block in
[the provider review](2026-12-15-openssl-provider-review.md):

- [ ] Decision: approve, reject, or approve with conditions.
- [ ] Maintainer name and date.
- [ ] Confirm the vendored `openssl-src 300.6.1+3.6.3` build uses OpenSSL
      3.6.3, with no system OpenSSL feature.
- [ ] Confirm the runtime provider is `openssl`, and LibTomCrypt is not the
      runtime provider.
- [ ] Accept the licence and notice facts, subject to the separate D1–D5
      legal and maintainer decisions.
- [ ] Approve the update rules, or record approved changes.
- [ ] Accept the build tool requirements.
- [ ] Record conditions, if any, and the approval record or commit link.
- [ ] Update the review status only after the block is signed.

## 4. `cipher_memory_security` decision

Complete one decision record in the
[decision note](2026-12-16-cipher-memory-security-decision.md), or in the
entry-gate record linked from the provider review:

- [ ] Maintainer name and date.
- [ ] Choose **OFF** or **ON**. Do not leave both choices selected.
- [ ] If **OFF**, record the written reason.
- [ ] If **ON**, record the Step 2 setup and test condition, and the benchmark
      or review link required by the decision note.
- [ ] Link the decision from the provider review or the entry-gate record.
- [ ] Update the decision status only after the record is complete.

## 5. Native macOS and Windows spike runs

Record in the
[SQLCipher build spike report](../specs/2026-12-15-sqlcipher-build-spike-report.md):

- [ ] Native macOS x86_64 build and spike test pass.
- [ ] Native Windows x86_64 build and spike test pass.
- [ ] Run links for both native runs, with toolchain, result and date.
- [ ] Replace the two “Not run” and “Unverified” rows in the platform matrix.
      Cross-target runs do not count.

## 6. Slice 2 key contract merge

The slice 2 plan is already approved, and commit `4a2139f` contains the key
contract. Record the merge:

- [ ] Merge slice 2 into `freebuff-base`.
- [ ] Record the merge commit or link.
- [ ] Confirm `freebuff-base` contains `4a2139f`.

## Before slice 3 starts

After all entry gates close, record the plan approval separately:

- [ ] Project Owner approval of the revised slice 3 plan, with name and date.
- [ ] Change the plan status from “Plan only. Not approved.” to approved only
      after all gate records exist.

This plan approval is not an entry gate. Slice 3 must not start until the
entry gates and this approval are complete.
