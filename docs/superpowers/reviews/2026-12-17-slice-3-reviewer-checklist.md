# Slice 3 Reviewer Checklist

Status: **Draft for reviewer use. No decision is recorded. No gate is approved by
this checklist.**

Date: 2026-12-17

This checklist names the decisions and confirmations still needed from the
legal reviewer, the maintainer reviewer and the Project Owner before slice 3
can start. Record each item in the linked source document. Do not write a
name, date or decision here without a real recorded review. The slice 3 entry
gates stay open except the design amendment gate, which the closure checklist
records as closed.

Use the [slice 3 review cover sheet](2026-12-17-slice-3-review-cover-sheet.md)
as the entry page for these reviews.

Sources:

- [Slice 3 entry-gate closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md)
- [Slice 3 licence and notice review packet](2026-12-15-slice-3-licence-notice-review/README.md)
- [D1–D5 decision note](2026-12-16-slice-3-licence-notice-decisions.md)
- [OpenSSL provider review](2026-12-15-openssl-provider-review.md)
- [`cipher_memory_security` decision note](2026-12-16-cipher-memory-security-decision.md)
- [Slice 3 plan](../plans/2026-12-15-encrypted-local-storage-slice-3-plan.md)
- [SQLCipher build spike report](../specs/2026-12-15-sqlcipher-build-spike-report.md)

## Legal reviewer

Record the legal reviewer name and date in the
[licence packet approval block](2026-12-15-slice-3-licence-notice-review/README.md#approval-block).
Then decide or confirm:

- [ ] **D1 — licence policy.** Approve `BSD-3-Clause`, `blessing` and `WTFPL`
      globally, or record narrow scoped exceptions for `sqlcipher-src` with
      the exact identifiers and scope. Confirm that existing OR-expressions
      need no new entry. If narrow exceptions are chosen, record that Step 1
      must confirm `cargo deny` accepts them; if it does not, stop and record
      a new legal and maintainer decision before using global entries.
- [ ] **D2 — SQLite notice.** Approve the exact SQLite public-domain notice
      wording, provide replacement wording, or approve a written omission and
      reason.
- [ ] **D3 — LibTomCrypt notice.** Include the exact LibTomCrypt notice text
      with a clear label that it is bundled source and not the selected
      runtime provider, or approve a written omission and reason because
      OpenSSL is the runtime provider.
- [ ] **D4 — whole-binary notice set.** Approve the 273 release components
      for the x86 binary notice file, including existing dependencies. Record
      how to handle the release component with no licence file in its archive
      (`bitcoin_hashes 0.14.101`). Decide whether the 102 lockfile-only
      packages are included or excluded, with a written reason. Record that
      nine of them have no licence file in their archives, including
      `rsqlite-vfs 0.2.0`, and that each must be reviewed before any release
      that ships it. Keep all 102 packages in the packet and SBOM record.
- [ ] **D4 — Perl build helper.** Include or exclude the `openssl-src` Perl
      `Text-Template` build-helper licence, with a written reason. Keep the
      file in the packet and build-source record.
- [ ] **D4 — exclusion limit.** If the lockfile-only packages or Perl helper
      are excluded, record that the exclusion holds only while all shipped
      targets exclude them. A later release or source bundle that ships them
      needs a new review.
- [ ] **D5 — notice placement.** Approve the
      [placement plan](2026-12-15-slice-3-licence-notice-review/notice-drafts/placement.draft.md)
      as written, or record the approved changes.
- [ ] Record conditions or notes, if any, and an approval record or link. The
      packet's approved commit/change record is filled during slice 3.
- [ ] After both reviewers approve, complete the chosen D1–D5 options and
      approval fields in the [D1–D5 decision note](2026-12-16-slice-3-licence-notice-decisions.md#decision-record),
      or link the completed packet approval block there. Update the packet and
      decision note status only after both reviewers approve.

## Maintainer reviewer

Record the maintainer reviewer name and date in the
[licence packet approval block](2026-12-15-slice-3-licence-notice-review/README.md#approval-block)
and co-approve the D1–D5 decisions with the legal reviewer.

### OpenSSL provider review

Complete the approval block in the
[OpenSSL provider review](2026-12-15-openssl-provider-review.md#8-maintainer-approval-block):

- [ ] Decision: approve, reject, or approve with conditions.
- [ ] Maintainer name and date.
- [ ] Confirm the planned `bundled-sqlcipher-vendored-openssl` build uses
      OpenSSL 3.6.3 through `openssl-src 300.6.1+3.6.3`, with no system
      OpenSSL library and no `sqlcipher` system-library feature.
- [ ] Confirm the runtime provider is `openssl` with OpenSSL 3.6.3
      (9 Jun 2026), with no system-library fallback, and that LibTomCrypt is
      not the runtime provider.
- [ ] Accept the licence and notice terms as facts, subject to the separate
      D1–D5 legal and maintainer decisions.
- [ ] Confirm that this review does not approve the D1–D5 licence and notice
      decisions.
- [ ] Approve the update rules, or record approved changes.
- [ ] Accept the build tool requirements, and keep the native macOS and
      Windows runs as a separate open gate.
- [ ] Record conditions or changes, if any, and an approval record or link.
- [ ] Update the review status only after the block is signed.

### `cipher_memory_security` decision

Complete one decision record in the
[`cipher_memory_security` decision note](2026-12-16-cipher-memory-security-decision.md#decision-to-record):

- [ ] Maintainer name and date.
- [ ] Choose **OFF** or **ON**. Do not select both.
- [ ] If **OFF**, record the written reason.
- [ ] If **ON**, record the Step 2 setup and test condition: enable
      `PRAGMA cipher_memory_security = ON` after the cipher settings and
      before the key-check query, read it back, and add tests. Record native
      benchmark results, lock-limit checks, and the benchmark or review link
      required by the decision note.
- [ ] Record notes or conditions, if any.
- [ ] Link the completed decision from the provider review.
- [ ] Update the decision status only after the record is complete.

## Project Owner

After all entry gates close, record in the
[slice 3 plan](../plans/2026-12-15-encrypted-local-storage-slice-3-plan.md):

- [ ] Project Owner approval of the revised slice 3 plan, with name and date,
      in the plan status or an approval record linked from it.
- [ ] Change the plan status from “Not approved” to approved only after all
      gate records exist.

This plan approval is not an entry gate. Slice 3 must not start until the
entry gates and this approval are complete.

## Not reviewer decisions

- Native macOS and Windows spike runs need real native runs. Record the run
  links, runner details, toolchain, date and results in the
  [spike report](../specs/2026-12-15-sqlcipher-build-spike-report.md). A
  reviewer signature does not replace a run.
- The slice 2 key contract merge is recorded in the
  [closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md) as
  merge commit `528cd3a`. Its checklist boxes stay open.
- The design amendment was approved by the Project Owner (@hyrated117) on
  2026-12-15 and recorded in `6fcd5d0`. The closure checklist records it as
  the one closed gate. No action is needed here for that closed gate.
- This checklist records no decision, checks no gate box and approves no gate.
