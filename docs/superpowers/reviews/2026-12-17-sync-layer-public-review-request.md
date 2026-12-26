# Sync Layer Design Public Review Request

Status: **Prepared for public review. Not yet published. No approval is
recorded.**

Date: 2026-12-17

This request asks for public review of the
[Sync Layer Design Note](../specs/2026-12-17-sync-layer-design.md) before any
Project Owner decision under [GOVERNANCE.md](../../../GOVERNANCE.md). The note
proposes a new `sync/` layer and the crate name `aethermail-sync`. No `sync/`
folder, crate or sync code exists.

This request records no approval, closes no gate and does not start an
implementation slice. This workspace has no remote configured, so this request
has not been posted or sent yet.

## What is requested

Public comments on the design note. The note is a proposed draft and is not
approved.

Please give reasons for each answer and point to the section of the note that
supports your view. Raise any missing risk, boundary or test case you find.

## Questions for reviewers

These are the four open questions in the
[design note](../specs/2026-12-17-sync-layer-design.md#open-questions-for-public-review):

1. Does the proposed split keep `sync/` small enough: planning and rules only,
   with all side effects in `core`?
2. Is pausing destructive or sending actions on a stale version acceptable,
   even when a provider could technically apply them?
3. Is the conservative send rule right: never auto-retry an uncertain send
   unless the provider can prove the message is absent?
4. Should a later policy design split sync capabilities, or keep `mail.sync`
   and `mail.send` as the only gates?

## Scope to check

- Layer boundaries for `sync/`, `core/`, `storage/`, `security/`, `mail/` and
  clients.
- Policy checks, audit events and safe-mode behaviour for every sync action.
- Encrypted storage, key access and token storage, with no plaintext fallback.
- The offline queue, retry rules, crash recovery and delivery-unknown sends.
- Conflict rules and the ban on silent last-writer-wins.
- Provider-neutral behaviour and adapter capability declarations.
- The testing plan, including tests that use only fixed synthetic data before
  a real provider adapter or sync implementation is approved.

The hard preconditions in the note also apply. Encrypted local storage exists
and is verified on Linux and native macOS and Windows CI. Real mailbox data,
accounts, OAuth tokens and messages stay blocked until the open slice 3 entry
gates close and the slice 3 plan is approved. The slice 3 entry gates stay
open except the design amendment gate, which the
[closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md) records
as closed.

## Reviewers needed

This request is open to public contributors and maintainers with experience in
architecture, security, encryption, mail protocols, offline sync or testing.
This request names no reviewer and commits no reviewer to take part.

## Reviewer answer template

After this request is published, copy this template into the public review
record. Leave fields blank until a real reviewer gives an answer. Do not write
a reviewer name, date or decision in this request file.

```text
Reviewer name or handle:
Date:
Role or relevant experience (optional):
Conflict of interest, if any:

1. Does the proposed split keep `sync/` small enough: planning and rules only,
   with all side effects in `core`?
   Answer:

2. Is pausing destructive or sending actions on a stale version acceptable,
   even when a provider could technically apply them?
   Answer:

3. Is the conservative send rule right: never auto-retry an uncertain send
   unless the provider can prove the message is absent?
   Answer:

4. Should a later policy design split sync capabilities, or keep `mail.sync`
   and `mail.send` as the only gates?
   Answer:

Additional risks, boundaries or test cases:
```

## Review outcome and next steps

Under [GOVERNANCE.md](../../../GOVERNANCE.md), an architecture change needs a
public design note and a Project Owner final decision after review.

1. Record the review comments and answers to the four questions in a public
   review record.
2. The Project Owner records a decision under `GOVERNANCE.md`.
3. If the note is approved, a separate approved architecture change updates
   [docs/architecture/overview.md](../../architecture/overview.md) to record
   the `sync/` layer.
4. Any implementation still needs its own approved plan and must pass every
   gate that applies to it.

Until those steps are complete, `sync/` is a planning name only. This request
approves no architecture change, slice or gate.
