# Slice 3 Reviewer Message Drafts

Draft messages for the legal reviewer, the maintainer reviewer and the Project
Owner. This file records no decision or approval and closes no gate. The links
are repository paths, and they work in the attached offline bundle. Replace
them with shared links if you send a different copy.

Each message names the offline evidence bundle to attach. The bundle is one
`.tar.gz` file with the slice 3 review files at one commit and a checksum
list. See the
[offline evidence bundle note](superpowers/reviews/2026-12-18-slice-3-offline-evidence-bundle.md)
for how to build, check and share it.

## Legal reviewer

**Subject:** Slice 3 review request: licence and notice gates D1–D5

Hello,

Please review and sign these slice 3 entry gates, together with the maintainer
reviewer:

- Licence decisions D1–D3 and SQLCipher notices.
- Whole-binary notice set and placement D4–D5.

These gates must close before slice 3 can start.

**Records to update after a real review:**

1. [Licence and notice review packet, "Approval block"](superpowers/reviews/2026-12-15-slice-3-licence-notice-review/README.md#approval-block).
   Fill the legal reviewer name, date, scope or version reviewed, evidence
   link, D1–D5 decisions, outcome and conditions.
2. [D1–D5 decision note, "Decision record"](superpowers/reviews/2026-12-16-slice-3-licence-notice-decisions.md#decision-record).
   Complete the chosen D1–D5 options and approval fields, or link the
   completed packet approval block there. Update the packet and decision note
   status only after both reviewers approve.
3. [Source checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md):
   sections 1 and 2. Do not check its boxes until the review is recorded.

**Open questions to answer:**

1. What answer does each of D1–D5 need? Answer together with the maintainer
   reviewer.
   - D1: approve `BSD-3-Clause`, `blessing` and `WTFPL` globally, or record
     narrow exceptions for `sqlcipher-src` with the exact identifiers and
     scope. Confirm that existing OR-expressions need no new entry. If narrow
     exceptions are chosen, record that Step 1 must confirm `cargo deny`
     accepts them.
   - D2: approve the exact SQLite public-domain notice wording, provide
     replacement wording, or approve a written omission and reason.
   - D3: include the exact LibTomCrypt notice text with a clear label that it
     is bundled source and not the runtime provider, or approve a written
     omission and reason.
   - D4: approve the whole-binary notice set for the x86 binary, including
     existing dependencies. The closure checklist says 143 release components;
     the packet refresh for this checkout lists 245. Decide whether to include
     or exclude the four lockfile-only packages (`rsqlite-vfs`,
     `sqlite-wasm-rs`, `thiserror`, `thiserror-impl`) with a written reason,
     and keep them in the packet and SBOM record. Decide whether to include
     the `openssl-src` Perl `Text-Template` build-helper licence with a
     written reason. If you exclude either, record that the exclusion holds
     only while all shipped targets exclude them.
   - D5: approve the placement plan as written, or record approved changes.
2. Does the upstream MIT licence cover the `rsqlite-vfs` crate archive, which
   has no `LICENSE` file? The upstream repository root at the recorded commit
   has an MIT `LICENSE` file with `Copyright (c) 2024 Spxg`. Please say yes or
   no, and state any condition. See the
   [rsqlite-vfs licence gap evidence](superpowers/reviews/2026-12-15-slice-3-licence-notice-review/evidence/rsqlite-vfs-licence-gap.md).

Start with the [review cover sheet](superpowers/reviews/2026-12-17-slice-3-review-cover-sheet.md).

The evidence is in the [licence packet](superpowers/reviews/2026-12-15-slice-3-licence-notice-review/README.md).
The decision note is the [D1–D5 decision note](superpowers/reviews/2026-12-16-slice-3-licence-notice-decisions.md).
The full open-question list is the [review status index](review-status.md).

Attach this offline evidence bundle:

- File: `slice-3-review-evidence-de84f97.tar.gz`
- Commit: `de84f973e203a4f4bf2ae6496ba5754aff2278a7`
- SHA-256: `e04d98ea2d725c76479b2d15ef98c82e242815789650e79900762f23fb74dd25`

Check the SHA-256 before you extract the file. Then run
`sha256sum -c SHA256SUMS` in the extracted folder.

Please record your answers only after a real review. Do not fill a field or
check a box before then.

Thank you.

## Maintainer reviewer

**Subject:** Slice 3 review request: maintainer gates and open questions

Hello,

Please review and sign these slice 3 entry gates:

- Licence and notice decisions D1–D5, together with the legal reviewer.
- OpenSSL provider review.
- `cipher_memory_security` decision.

The native macOS and Windows spike runs need real native runs. A reviewer
signature does not replace a run. The slice 2 key contract merge has no named
signing role.

**Records to update after a real review:**

1. [Licence and notice review packet, "Approval block"](superpowers/reviews/2026-12-15-slice-3-licence-notice-review/README.md#approval-block).
   Record the maintainer reviewer name, date, scope, evidence link, D1–D5
   decisions, outcome and conditions, together with the legal reviewer.
2. [D1–D5 decision note, "Decision record"](superpowers/reviews/2026-12-16-slice-3-licence-notice-decisions.md#decision-record).
   Complete the chosen D1–D5 options and approval fields, or link the
   completed packet approval block there.
3. [OpenSSL provider review, "8. Maintainer approval block"](superpowers/reviews/2026-12-15-openssl-provider-review.md#8-maintainer-approval-block).
   Fill the decision, name, date, scope, evidence link, outcome,
   confirmations, conditions and approval link. Update the review status only
   after the block is signed.
4. [`cipher_memory_security` decision note, "Decision to record"](superpowers/reviews/2026-12-16-cipher-memory-security-decision.md#decision-to-record).
   Choose OFF or ON, and fill the name, date, scope, evidence link, outcome,
   written reason or benchmark link, and conditions. Link the completed
   decision from the provider review. Update the decision status only after
   the record is complete.
5. [Source checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md):
   sections 1–4.

**Open questions to answer:**

1. What answer does each of D1–D5 need? Answer together with the legal
   reviewer. The packet, decision note and questions are the same as in the
   legal reviewer message.
2. What steps close the OpenSSL provider review gate, and who can answer
   section 8? The answer is expected in the section 8 approval block. Please
   also confirm the planned build and runtime provider:
   - the build uses `bundled-sqlcipher-vendored-openssl` with
     `openssl-src 300.6.1+3.6.3` and OpenSSL 3.6.3, with no system OpenSSL
     library and no `sqlcipher` system-library feature;
   - the runtime provider is `openssl`, not LibTomCrypt;
   - the licence and notice terms are accepted as facts, subject to the
     separate D1–D5 decisions;
   - the update rules and build tool requirements are accepted;
   - the native macOS and Windows runs stay a separate open gate.
3. How should we handle the lockfile drift? A fresh unlock fetch takes
   `sqlite-wasm-rs 0.7.1` and `sqlcipher-src 422.0.0`, but the packet uses
   `0.7.0` and `421.0.0`. See the licence packet above.
4. What is the `cipher_memory_security` decision, ON or OFF? If OFF, record the
   written reason. If ON, also give the Step 2 setup and test condition,
   native benchmark results, lock-limit checks, and the benchmark or review
   link.
   See the [`cipher_memory_security` decision note](superpowers/reviews/2026-12-16-cipher-memory-security-decision.md).
5. Who can run the native macOS and Windows spikes on real native machines?
   See the [native macOS and Windows spike runbook](superpowers/reviews/2026-12-16-native-macos-windows-spike-runbook.md).

The full open-question list is the [review status index](review-status.md).

Start with the [review cover sheet](superpowers/reviews/2026-12-17-slice-3-review-cover-sheet.md).

Attach this offline evidence bundle:

- File: `slice-3-review-evidence-de84f97.tar.gz`
- Commit: `de84f973e203a4f4bf2ae6496ba5754aff2278a7`
- SHA-256: `e04d98ea2d725c76479b2d15ef98c82e242815789650e79900762f23fb74dd25`

Check the SHA-256 before you extract the file. Then run
`sha256sum -c SHA256SUMS` in the extracted folder.

Please record answers only after a real review. Do not fill a field or check a
box before then.

Thank you.

## Project Owner

**Subject:** Slice 3 review request: role owners and plan approval

Hello,

**Gate you must sign:**

- Project Owner approval of the revised slice 3 plan. This is not an entry
  gate. Record it only after all entry gates close. No entry gate needs your
  signature.
- The design amendment gate is already closed. It was approved by the Project
  Owner (@hyrated117) on 2026-12-15 and recorded in `6fcd5d0`. No action is
  needed for it.

**Record to update:**

1. [Slice 3 plan](superpowers/plans/2026-12-15-encrypted-local-storage-slice-3-plan.md),
   status or an approval record linked from it. Add your name and date.
   Change the status from "Not approved" to approved only after all
   entry-gate records exist.
2. Once you name the role holders, the source records that need those names
   are [section 5](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md#5-native-macos-and-windows-spike-runs)
   and [section 6](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md#6-slice-2-key-contract-merge)
   of the closure checklist. Do not check boxes until the work is done.

**Open questions to answer:**

1. Who is the legal reviewer and who is the maintainer reviewer for the open
   slice 3 questions? The current records do not name them.
2. Which role can give the slice 2 key contract merge sign-off, and who holds
   that role now? No deciding role is recorded in closure checklist section 6.
   See the [Encrypted local storage slice 2 plan](superpowers/plans/2026-12-15-encrypted-local-storage-slice-2-plan.md)
   and the [closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md#6-slice-2-key-contract-merge).
3. Who can run the native macOS and Windows spikes on real native machines?
   The maintainer reviewer is asked this too. See the
   [native macOS and Windows spike runbook](superpowers/reviews/2026-12-16-native-macos-windows-spike-runbook.md).

The full open-question list is the [review status index](review-status.md).

Start with the [review cover sheet](superpowers/reviews/2026-12-17-slice-3-review-cover-sheet.md).

Attach this offline evidence bundle:

- File: `slice-3-review-evidence-de84f97.tar.gz`
- Commit: `de84f973e203a4f4bf2ae6496ba5754aff2278a7`
- SHA-256: `e04d98ea2d725c76479b2d15ef98c82e242815789650e79900762f23fb74dd25`

Check the SHA-256 before you extract the file. Then run
`sha256sum -c SHA256SUMS` in the extracted folder.

Please give names or roles only. Do not record a decision or approval until a
real review takes place.

Thank you.
