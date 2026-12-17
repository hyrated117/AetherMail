# Slice 3 Review Cover Sheet

Status: **Draft entry page for reviewers. No decision or approval is recorded
here. All open slice 3 entry gates stay open.**

Date: 2026-12-17

Use this sheet with the
[slice 3 entry-gate closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md)
and the [review outcome recording guide](../../review-outcome-guide.md). It
points to the review records that need a maintainer reviewer, or a legal
reviewer and a maintainer reviewer. The source records control. This sheet
records no review answer, name, date or decision.

Do not fill a field until a real review exists. Use the
[blank sign-off template](../../review-outcome-sign-off-template.md) and record
the outcome in the source record. Leave every field blank until a reviewer has
answered.

## Review records and sign-off places

| Review item | Reviewer(s) | Source record and sign-off place | Current status |
| --- | --- | --- | --- |
| OpenSSL provider review | Maintainer reviewer | [OpenSSL provider review](2026-12-15-openssl-provider-review.md), [section 8 approval block](2026-12-15-openssl-provider-review.md#8-maintainer-approval-block) | Draft. Awaiting maintainer review. No approval recorded. Gate open. |
| `cipher_memory_security` decision | Maintainer reviewer | [`cipher_memory_security` decision note](2026-12-16-cipher-memory-security-decision.md), [decision to record](2026-12-16-cipher-memory-security-decision.md#decision-to-record), or the entry-gate record linked from the provider review | Open. Recommendation only. No decision recorded. |
| Slice 3 licence and notice decisions D1–D5 | Legal reviewer and maintainer reviewer, together | [Licence packet approval block](2026-12-15-slice-3-licence-notice-review/README.md#approval-block), then the [D1–D5 decision record](2026-12-16-slice-3-licence-notice-decisions.md#decision-record) | Open. Recommendations only. No reviewer names, dates or decisions recorded. Both gates open. |

## Questions to answer

### OpenSSL provider review

Maintainer reviewer only. Answer the questions in the
[section 8 approval block](2026-12-15-openssl-provider-review.md#8-maintainer-approval-block):

- Decide: approve, reject, or approve with conditions.
- Give the maintainer name, date, scope or version reviewed, evidence link and
  outcome in your own words.
- Confirm the planned build and runtime provider:
  - `bundled-sqlcipher-vendored-openssl` with `openssl-src 300.6.1+3.6.3` and
    OpenSSL 3.6.3;
  - no system OpenSSL library and no `sqlcipher` system-library feature;
  - runtime provider `openssl`, with LibTomCrypt not the runtime provider.
- Accept the licence and notice terms as facts, subject to the separate D1–D5
  decisions.
- Confirm that this review does not approve the D1–D5 licence and notice
  decisions.
- Approve the update rules, or record approved changes.
- Accept the build tool requirements and keep the native macOS and Windows runs
  as a separate open gate.
- Record conditions or changes, and an approval record or commit link.
- Update the review status only after the block is signed.

### `cipher_memory_security` decision

Maintainer reviewer only. Record the answer in the
[decision note](2026-12-16-cipher-memory-security-decision.md#decision-to-record)
or the entry-gate record linked from the provider review:

- Give the maintainer name, date, scope or version reviewed, evidence link and
  outcome in your own words.
- Choose **OFF** or **ON**. Do not leave both choices selected.
- If **OFF**, record the written reason.
- If **ON**, record the Step 2 setup and test condition, native benchmark
  results, lock-limit checks, and the benchmark or review link.
- Record notes or conditions, if any. Link the decision from the provider
  review or the entry-gate record.
- Update the decision status only after the record is complete.

The recommendation in the decision note is not a decision.

### Slice 3 licence and notice decisions D1–D5

Legal reviewer and maintainer reviewer, together. Record the answer in the
[licence packet approval block](2026-12-15-slice-3-licence-notice-review/README.md#approval-block)
and the [D1–D5 decision note](2026-12-16-slice-3-licence-notice-decisions.md#decision-record):

- **D1 — licence policy for `sqlcipher-src`:** approve `BSD-3-Clause`,
  `blessing` and `WTFPL` globally, or record narrow exceptions for
  `sqlcipher-src` with the exact identifiers and scope. If narrow exceptions
  are chosen, record that Step 1 must confirm `cargo deny` accepts them. If it
  does not, stop and record a new legal and maintainer decision before using
  global entries. Confirm that existing OR-expressions need no new entry.
- **D2 — SQLite `blessing` notice:** approve the exact SQLite public-domain
  notice wording, provide replacement wording, or approve a written omission
  and reason.
- **D3 — LibTomCrypt notice:** include the exact LibTomCrypt notice text with
  a clear label that it is bundled source and not the selected runtime
  provider, or approve a written omission and reason because OpenSSL is the
  runtime provider.
- **D4 — whole-binary notice set:** approve the 143 release components for the
  x86 binary notice file, including existing dependencies. Decide whether the
  four lockfile-only packages (`rsqlite-vfs`, `sqlite-wasm-rs`, `thiserror`,
  `thiserror-impl`) are included or excluded, with a written reason. Record
  that `rsqlite-vfs` has no licence file in its archive and must be reviewed
  before any release that ships it. Keep the four packages in the packet and
  SBOM record.
- **D4 — Perl build helper:** include or exclude the `openssl-src` Perl
  `Text-Template` build-helper licence, with a written reason. Keep the file in
  the packet and build-source record.
- **D4 — exclusion limit:** if the lockfile-only packages or Perl helper are
  excluded, record that the exclusion holds only while all shipped targets
  exclude them. A later release or source bundle that ships them needs a new
  review.
- **D5 — notice placement:** approve the
  [placement plan](2026-12-15-slice-3-licence-notice-review/notice-drafts/placement.draft.md)
  as written, or record the approved changes.
- Record each reviewer's name, date, scope or version reviewed, evidence links,
  outcome in your own words, and conditions or notes. Fill the packet's
  approved commit/change record during slice 3.
- After both reviewers sign, complete the chosen D1–D5 options and approval
  fields in the [D1–D5 decision note](2026-12-16-slice-3-licence-notice-decisions.md),
  or link the signed packet approval block there. Update the packet and
  decision note status only to match the recorded outcome.

The recommendations in the decision note are not decisions.

## Other open slice 3 entry gates

These items do not use a reviewer approval block in this sheet:

- **Native macOS and Windows spike runs.** Real native runs are required.
  Record the runs with the
  [blank native run record template](../specs/2026-12-15-sqlcipher-build-spike-report.md#native-run-record-template-blank)
  and update both native rows in the spike report. A reviewer signature does
  not replace a run. See [closure checklist section 5](2026-12-16-slice-3-entry-gate-closure-checklist.md)
  and the [native spike runbook](2026-12-16-native-macos-windows-spike-runbook.md).
- **Slice 2 key contract merge.** The local merge commit `528cd3a` is recorded.
  The [closure checklist section 6](2026-12-16-slice-3-entry-gate-closure-checklist.md#6-slice-2-key-contract-merge)
  boxes stay open. No deciding role is named in the records.
- **Project Owner approval of the revised slice 3 plan.** This is not an entry
  gate. The plan status is not approved. Record the approval only after all
  entry gate records exist. See [closure checklist "Before slice 3 starts"](2026-12-16-slice-3-entry-gate-closure-checklist.md#before-slice-3-starts).

## Status boundary

This sheet approves nothing. Every option in the source records stays open.
The [design amendment gate](2026-12-16-slice-3-entry-gate-closure-checklist.md)
is recorded as closed. No other slice 3 entry gate is closed. The
[slice 3 plan](../plans/2026-12-15-encrypted-local-storage-slice-3-plan.md)
says slice 3 must not start until all entry gates close and the Project Owner
records plan approval.
