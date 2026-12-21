# Slice 3 Reviewer Message Drafts

Draft messages for the legal reviewer, the maintainer reviewer and the Project
Owner. This file records no decision or approval and closes no gate. The links
are local repository paths because the repository has no remote. Attach the
files or replace the paths with shared links before sending.

Each message names the offline evidence bundle to attach. The bundle is one
`.tar.gz` file with the slice 3 review files at one commit and a checksum
list. See the
[offline evidence bundle note](superpowers/reviews/2026-12-18-slice-3-offline-evidence-bundle.md)
for how to build, check and share it.

## Legal reviewer

**Subject:** Slice 3 licence and notice review request (D1–D5)

Hello,

Please review slice 3 licence and notice decisions D1–D5 together with the
maintainer reviewer. These answers must be in place before slice 3 can start.

Start with the review cover sheet:
[slice 3 review cover sheet](superpowers/reviews/2026-12-17-slice-3-review-cover-sheet.md).

Attach this offline evidence bundle:
- File: `slice-3-review-evidence-d194b84.tar.gz`
- Commit: `d194b84b97c1962f2aba9fe6411bb8c901c51854`
- SHA-256: `788f3c8ecd3e0366ca4c2cb537ea2524a91718d69e046c734015ab0304aa2dbd`

Check the SHA-256 before you extract the file. Then run
`sha256sum -c SHA256SUMS` in the extracted folder.

The evidence is in the licence packet:
[licence and notice review packet](superpowers/reviews/2026-12-15-slice-3-licence-notice-review/README.md).

The decision note is here:
[D1–D5 licence and notice decision note](superpowers/reviews/2026-12-16-slice-3-licence-notice-decisions.md).

The open-question list is here:
[review status index](review-status.md).

One more question: the `rsqlite-vfs` crate archive has no `LICENSE` file. The
upstream repository root at the recorded commit has an MIT `LICENSE` file with
`Copyright (c) 2024 Spxg`. Does this upstream MIT licence cover the crate
archive? Please say yes or no, and state any condition. See the
[rsqlite-vfs licence gap evidence](superpowers/reviews/2026-12-15-slice-3-licence-notice-review/evidence/rsqlite-vfs-licence-gap.md).

Please record your answers only after a real review. Do not fill a field or
check a box before then.

Thank you.

## Maintainer reviewer

**Subject:** Open slice 3 review questions

Hello,

Please answer these open slice 3 questions:

1. D1–D5 in the licence packet, together with the legal reviewer.
   - [Slice 3 review cover sheet](superpowers/reviews/2026-12-17-slice-3-review-cover-sheet.md)
   - [Licence and notice review packet](superpowers/reviews/2026-12-15-slice-3-licence-notice-review/README.md)
   - [D1–D5 licence and notice decision note](superpowers/reviews/2026-12-16-slice-3-licence-notice-decisions.md)
2. How should we handle the lockfile drift? A fresh fetch takes
   `sqlite-wasm-rs 0.7.1` and `sqlcipher-src 422.0.0`. The packet uses `0.7.0`
   and `421.0.0`. The packet link is above.
3. What steps close the OpenSSL provider review gate, and who can answer
   section 8?
   - [OpenSSL provider review](superpowers/reviews/2026-12-15-openssl-provider-review.md)
4. What is the `cipher_memory_security` decision, ON or OFF? If ON, please also
   give native benchmark results.
   - [`cipher_memory_security` decision note](superpowers/reviews/2026-12-16-cipher-memory-security-decision.md)
5. Who can run the native macOS and Windows spikes on real native machines?
   - [Native macOS and Windows spike runbook](superpowers/reviews/2026-12-16-native-macos-windows-spike-runbook.md)

The full open-question list is here:
[review status index](review-status.md).

Attach this offline evidence bundle:
- File: `slice-3-review-evidence-d194b84.tar.gz`
- Commit: `d194b84b97c1962f2aba9fe6411bb8c901c51854`
- SHA-256: `788f3c8ecd3e0366ca4c2cb537ea2524a91718d69e046c734015ab0304aa2dbd`

Check the SHA-256 before you extract the file. Then run
`sha256sum -c SHA256SUMS` in the extracted folder.

Please record answers only after a real review. Do not fill a field or check a
box before then.

Thank you.

## Project Owner

**Subject:** Open slice 3 roles and owners

Hello,

Please help with these open questions:

1. Who is the legal reviewer and who is the maintainer reviewer for the open
   slice 3 questions? The current records do not name them.
2. Which role can give the slice 2 key contract merge sign-off, and who holds
   that role now?
   - [Encrypted local storage slice 2 plan](superpowers/plans/2026-12-15-encrypted-local-storage-slice-2-plan.md)
   - [Slice 3 entry-gate closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md)
3. Who can run the native macOS and Windows spikes on real native machines?
   - [Native macOS and Windows spike runbook](superpowers/reviews/2026-12-16-native-macos-windows-spike-runbook.md)

The full open-question list is here:
[review status index](review-status.md).

Attach this offline evidence bundle:
- File: `slice-3-review-evidence-d194b84.tar.gz`
- Commit: `d194b84b97c1962f2aba9fe6411bb8c901c51854`
- SHA-256: `788f3c8ecd3e0366ca4c2cb537ea2524a91718d69e046c734015ab0304aa2dbd`

Check the SHA-256 before you extract the file. Then run
`sha256sum -c SHA256SUMS` in the extracted folder.

Please give names or roles only. Do not record a decision or approval until a
real review takes place.

Thank you.
