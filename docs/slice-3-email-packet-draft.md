# Slice 3 Legal and Maintainer Review Email Packet

Status: Draft email packet only. Nothing has been sent. This file records no decision, approval or gate change. All slice 3 review items remain open.

Date: 2026-12-18

Fill the bracketed placeholders before sending. Send each email only to the named reviewer.

## Shared attachment details

- Attach file: `slice-3-review-evidence-de84f97.tar.gz`
- Local source file: `dist/slice-3-review-evidence-de84f97.tar.gz`
- Bundle commit: `de84f973e203a4f4bf2ae6496ba5754aff2278a7` (`de84f97`)
- Bundle SHA-256: `e04d98ea2d725c76479b2d15ef98c82e242815789650e79900762f23fb74dd25`

Ask the reviewer to check the SHA-256 before extracting the bundle. Then ask them to run `sha256sum -c SHA256SUMS` in the extracted folder.

## Email 1: Legal reviewer

**To:** [LEGAL REVIEWER NAME] <[LEGAL REVIEWER EMAIL]>

**From:** [SENDER NAME] <[SENDER EMAIL]>

**Subject:** Slice 3 licence and notice review request (D1–D5)

Hello [LEGAL REVIEWER NAME],

Please review slice 3 licence and notice decisions D1–D5 together with the maintainer reviewer. All answers must be recorded before slice 3 can start.

I attached the offline evidence bundle:

- File: `slice-3-review-evidence-de84f97.tar.gz`
- Commit: `de84f973e203a4f4bf2ae6496ba5754aff2278a7`
- SHA-256: `e04d98ea2d725c76479b2d15ef98c82e242815789650e79900762f23fb74dd25`

Check the SHA-256 before you extract the file. Then run `sha256sum -c SHA256SUMS` in the extracted folder.

Start with `docs/superpowers/reviews/2026-12-17-slice-3-review-cover-sheet.md`. It points to the licence packet and the D1–D5 decision note.

Please also answer this question. The `rsqlite-vfs` crate archive has no `LICENSE` file. The upstream repository root at the recorded commit has an MIT `LICENSE` file with `Copyright (c) 2024 Spxg`. Does this upstream MIT licence cover the crate archive? Please answer yes or no and state any condition. See `docs/superpowers/reviews/2026-12-15-slice-3-licence-notice-review/evidence/rsqlite-vfs-licence-gap.md` in the bundle.

Please record answers only after a real review. Do not fill a field or check a box before then.

Thank you,

[SENDER NAME]

## Email 2: Maintainer reviewer

**To:** [MAINTAINER REVIEWER NAME] <[MAINTAINER REVIEWER EMAIL]>

**From:** [SENDER NAME] <[SENDER EMAIL]>

**Subject:** Open slice 3 review questions

Hello [MAINTAINER REVIEWER NAME],

Please help answer these open slice 3 questions:

1. D1–D5 in the licence packet, together with the legal reviewer.
2. How should we handle the lockfile drift? A fresh fetch takes `sqlite-wasm-rs 0.7.1` and `sqlcipher-src 422.0.0`. The packet uses `0.7.0` and `421.0.0`.
3. What steps close the OpenSSL provider review gate, and who can answer section 8?
4. What is the `cipher_memory_security` decision, ON or OFF? If ON, please also give native benchmark results.
5. Who can run the native macOS and Windows spikes on real native machines?

I attached the offline evidence bundle:

- File: `slice-3-review-evidence-de84f97.tar.gz`
- Commit: `de84f973e203a4f4bf2ae6496ba5754aff2278a7`
- SHA-256: `e04d98ea2d725c76479b2d15ef98c82e242815789650e79900762f23fb74dd25`

Check the SHA-256 before you extract the file. Then run `sha256sum -c SHA256SUMS` in the extracted folder.

Start with `docs/superpowers/reviews/2026-12-17-slice-3-review-cover-sheet.md`. The bundle also holds the review records and the open-question list.

Please record answers only after a real review. Do not fill a field or check a box before then.

Thank you,

[SENDER NAME]
