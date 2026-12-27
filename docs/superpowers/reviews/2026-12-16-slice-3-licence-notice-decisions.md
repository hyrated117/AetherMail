# Slice 3 Licence and Notice Decisions D1–D5 — Decision Note

Status: **Open — recommendations only. No decision is recorded.**

Date: 2026-12-16

This note supports the two slice 3 licence and notice entry gates. Legal
reviewers and maintainers must answer D1–D5 before slice 3 starts. The full
evidence is in the
[licence and notice review packet](2026-12-15-slice-3-licence-notice-review/README.md).
No licence, notice, dependency or code change is approved by this note.

## Current position

The refreshed packet covers all 375 third-party packages in the current
`Cargo.lock`. The release set has 271 normal packages plus `sqlcipher-src` and
`openssl-src`: 273 components for the x86 binaries. 102 packages are in the
lockfile but not in those release trees. The current `deny.toml` allows only
`Apache-2.0`, `MIT` and `Unicode-3.0`. No `THIRD_PARTY_NOTICES.md` exists yet.

## D1 — Licence policy for `sqlcipher-src`

**Question:** Add `BSD-3-Clause`, `blessing` and `WTFPL` to `deny.toml`
globally, or allow them only for `sqlcipher-src`?

**Trade-offs:**

- A global allow entry is simpler and keeps all policy in one list. It also
  lets future packages with these licences enter without a new policy change.
  `WTFPL` and the custom `blessing` identifier deserve a separate review.
- A narrow exception allows the three identifiers only for `sqlcipher-src`.
  This keeps the global list small, as the repository policy asks. It adds
  scoped configuration that must be checked with `cargo deny`.
- Existing OR-expressions already pass through `MIT` and `Apache-2.0`. They
  need no new allow entry.

**Recommendation:** Use narrow exceptions for `sqlcipher-src` for
`BSD-3-Clause`, `blessing` and `WTFPL`. Keep the global allow list unchanged.
Confirm in Step 1 that `cargo deny` accepts this scope. If it does not, stop
and ask legal and maintainers before using a global entry. See the
[D1 narrow exception dry run](2026-12-15-slice-3-licence-notice-review/evidence/d1-narrow-exception-dry-run.md)
for the scratch test result.

## D2 — SQLite `blessing` notice wording

**Question:** Include the proposed public-domain statement, use replacement
wording, or omit a separate SQLite notice?

**Trade-offs:**

- The `sqlcipher-src` archive has no separate SQLite licence file. It declares
  `blessing`, and its README says SQLite is public domain. The proposed wording
  comes from the SQLite project page, not from a file in the archive.
- Including the statement makes the public-domain status clear to readers and
  explains the `blessing` identifier. It is short. Legal must still approve
  the exact wording because it is not a copied upstream licence file.
- Omitting it is allowed only with a written reason. That is shorter, but it
  leaves a gap between the declared identifier and the notice file.

**Recommendation:** Include the proposed SQLite public-domain statement in
[the new-components draft](2026-12-15-slice-3-licence-notice-review/notice-drafts/THIRD_PARTY_NOTICES.new-components.draft.md)
unchanged, unless legal supplies replacement wording.

## D3 — LibTomCrypt notice

**Question:** Include the exact dual public-domain/WTFPL text, or omit it with
a written reason because OpenSSL is the selected provider?

**Trade-offs:**

- `sqlcipher-src` ships LibTomCrypt source and its exact licence file.
  LibTomCrypt is not the selected runtime provider.
- Including the exact file is low cost and records the shipped source terms.
  It also removes doubt about whether the bundled source needs a notice. The
  notice must say clearly that LibTomCrypt is bundled source, not the selected
  provider.
- Omitting it makes the notice shorter and avoids naming an unused provider.
  It relies on the written reason that no LibTomCrypt code is selected or
  linked.

**Recommendation:** Include the exact
`sqlcipher/LICENSE-libtomcrypt` text in `THIRD_PARTY_NOTICES.md`, with a clear
label that it is bundled source and not the selected provider.

## D4 — Whole-binary notice set

**Question:** Which packages belong in the notice file for the shipped x86
binaries?

**Trade-offs:**

- The proposed set has all 273 release components. It matches the code linked
  into the binaries and covers existing dependencies, not only new packages.
- The 102 lockfile-only packages are not in the Linux, macOS or Windows
  release trees. Including them would add notices for software that is not
  shipped. Nine lockfile-only packages, including `rsqlite-vfs`, have no
  licence file in their crate archives. The release component `bitcoin_hashes`
  also has no licence file in its archive, so its notice treatment needs a
  written decision.
- The `openssl-src` Perl `Text-Template` licence covers a build helper for
  OpenSSL configuration. It is not linked into the binary. The exact file can
  stay in the packet and build-source record.
- Excluding these items is safe only while all shipped targets stay excluded.
  A later wasm release or a source bundle that ships these files needs a new
  review.

**Recommendation:** Approve the 273 release components for
`THIRD_PARTY_NOTICES.md`. Record a written treatment for `bitcoin_hashes` and
any other component with no licence file. Exclude the 102 lockfile-only
packages and the Perl `Text-Template` build helper from the binary notice file,
with these reasons recorded. Keep their details and files in the packet and
software bill of materials record. Record that `rsqlite-vfs` and the other
packages with no licence file must be reviewed before any release that ships
them. See the
[lockfile refresh record](2026-12-15-slice-3-licence-notice-review/evidence/lockfile-refresh-2026-12-27.md)
and the
[rsqlite-vfs licence gap evidence](2026-12-15-slice-3-licence-notice-review/evidence/rsqlite-vfs-licence-gap.md)
for the archive facts.

## D5 — Notice placement and final files

**Question:** Approve the placement plan as written, or change it?

**Trade-offs:**

- A complete root `THIRD_PARTY_NOTICES.md` gives one clear file with the exact
  required texts. Pointers from `NOTICE`, `README.md`, `storage/README.md` and
  the security controls page make it easy to find.
- Attaching `LICENSE`, `NOTICE` and `THIRD_PARTY_NOTICES.md` to release assets
  and source archives keeps the notices with each distributed copy. The file
  is copied unchanged, so it adds to release size and must be regenerated when
  dependencies change.
- Links alone are not enough. A hyperlink can break and does not include the
  required full texts. The existing AetherMail notice and trademark paragraph
  in `NOTICE` must stay.

**Recommendation:** Approve the
[placement draft](2026-12-15-slice-3-licence-notice-review/notice-drafts/placement.draft.md)
as written: root notice file, `NOTICE` pointer with the trademark text kept,
links in the three docs, release notes link, and all three files attached to
release assets and source archives. Do not replace required texts with links.

## Summary recommendation

- **D1:** Narrow `sqlcipher-src` exceptions; keep the global allow list.
- **D2:** Include the proposed SQLite public-domain statement.
- **D3:** Include the exact LibTomCrypt text and label the provider correctly.
- **D4:** Include 273 release components; exclude the 102 lockfile-only
  packages and the Perl build helper with written reasons, and record a
treatment for packages with no licence file.
- **D5:** Approve the placement plan as written.

These are recommendations only. Slice 3 stays blocked until legal and
maintainers record all five decisions.

## Decision record

Decisions: **Open. None selected.** Mark one choice for each item after review.

- D1 (licence policy): open
  - [ ] Narrow exceptions for `sqlcipher-src` (recommended)
  - [ ] Global allow entries
  - [ ] Reject or change
- D2 (SQLite `blessing` notice): open
  - [ ] Include proposed public-domain statement (recommended)
  - [ ] Include replacement wording
  - [ ] Omit with written reason
- D3 (LibTomCrypt notice): open
  - [ ] Include exact dual-licence text (recommended)
  - [ ] Omit with written reason
- D4 (whole-binary notice set): open
  - [ ] 273 release components; exclude the 102 lockfile-only packages and
        Perl build helper with written reasons, and record a treatment for
        packages with no licence file (recommended)
  - [ ] Include lockfile-only packages
  - [ ] Include Perl build helper
  - [ ] Change scope
- D5 (placement and final files): open
  - [ ] Approve placement draft as written (recommended)
  - [ ] Approve with changes

- Legal reviewer: ____________________________________
- Maintainer reviewer: ________________________________
- Date: ______________________________________________
- Scope or version reviewed (document and commit):
  ____________________________________________________________
- Evidence links (review comment, issue or record for each reviewer):
  ____________________________________________________________
- Outcome in each reviewer's own words:
  ____________________________________________________________
- Conditions or changes:
  ____________________________________________________________
- Approval record or link (to be filled after approval):
  ____________________________________________________________

## Sources

- [Slice 3 entry-gate closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md)
- [Slice 3 licence and notice review packet](2026-12-15-slice-3-licence-notice-review/README.md)
- [New-components notice draft](2026-12-15-slice-3-licence-notice-review/notice-drafts/THIRD_PARTY_NOTICES.new-components.draft.md)
- [Notice placement draft](2026-12-15-slice-3-licence-notice-review/notice-drafts/placement.draft.md)
- [Lockfile-only package inventory](2026-12-15-slice-3-licence-notice-review/inventory/lockfile-only-crates.md)
- [D1 narrow exception dry run](2026-12-15-slice-3-licence-notice-review/evidence/d1-narrow-exception-dry-run.md)
- [Slice 3 plan](../plans/2026-12-15-encrypted-local-storage-slice-3-plan.md)
