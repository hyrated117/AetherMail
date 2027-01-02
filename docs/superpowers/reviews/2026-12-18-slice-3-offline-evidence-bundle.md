# Slice 3 Review Offline Evidence Bundle

Status: **Bundle note. No decision or approval is recorded here. All open
slice 3 entry gates stay open.**

Date: 2026-12-18

This note explains how to make and share one offline bundle of the slice 3
review files. The bundle is a single `.tar.gz` file. It holds the review
records at one exact commit, the commit hash, and a `SHA256SUMS` file with a
SHA-256 checksum for each file.

## What the bundle holds

- `BUNDLE-METADATA.md`: the exact commit hash and the file count.
- `SHA256SUMS`: the SHA-256 checksum of each review file.
- The files under `docs/superpowers/reviews/`, plus the records the cover
  sheet links to: `docs/review-status.md`,
  `docs/slice-3-reviewer-messages-draft.md`, the review outcome guide and
  sign-off template, the pre-release verification checklist, the SQLCipher
  build spike report, and the slice 1, 2 and 3 plans.

The bundle is a copy. The files in the repository control. The bundle records
no decision, approval or gate change.

## Commit and checksums

| Item | Value |
| --- | --- |
| Commit in the bundle | `de84f973e203a4f4bf2ae6496ba5754aff2278a7` (`de84f97`) |
| Bundle file | `dist/slice-3-review-evidence-de84f97.tar.gz` |
| Bundle SHA-256 | `e04d98ea2d725c76479b2d15ef98c82e242815789650e79900762f23fb74dd25` |

The bundle commit is before the final bundle values appear in this note and
the reviewer messages. The bundle copy of this note uses placeholders, so the
bundle holds no stale bundle values.

`dist/` is ignored by git, so the bundle file is not committed. Make it again
with the script below. The script uses fixed order, fixed timestamps and fixed
owners, so the same commit gives the same bundle checksum.

## Build the bundle

Run from the repository root:

```sh
python3 scripts/make-slice-3-evidence-bundle.py --commit de84f97
```

The script reads each file from the commit, not the working tree. It prints
the output path, the full commit hash, the file count and the bundle SHA-256.

Check a bundle, before and after extract:

```sh
sha256sum slice-3-review-evidence-de84f97.tar.gz
mkdir slice-3-bundle
tar -xzf slice-3-review-evidence-de84f97.tar.gz -C slice-3-bundle
cd slice-3-bundle
sha256sum -c SHA256SUMS
```

The first command must print the bundle SHA-256 in the table above. The last
command must print `OK` for each file.

## How to share the bundle

1. Send only the `.tar.gz` file. Do not send a local path.
2. In the message, give the commit hash `de84f97` and the bundle SHA-256.
3. Tell the reviewer to compare the bundle SHA-256, then extract the file and
   run `sha256sum -c SHA256SUMS`.
4. Ask the reviewer to use the local copy first. The links in the files are
   local paths. Tell the reviewer which files to read in order: start with
   `docs/superpowers/reviews/2026-12-17-slice-3-review-cover-sheet.md`.
5. Do not publish the bundle. Share it only with the named reviewers.
6. Do not edit the files in the bundle to record a review answer. Record the
   answer in the source record in the repository, using the
   [review outcome recording guide](../../review-outcome-guide.md).

The draft messages in
[docs/slice-3-reviewer-messages-draft.md](../../slice-3-reviewer-messages-draft.md)
still apply. Attach this bundle with each message.

## Status boundary

This note and the bundle approve nothing. Every open slice 3 gate and every
licence and notice decision D1–D5 stays open. No reviewer is named yet.
