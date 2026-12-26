# Open-Source Component Decisions Public Review Request

Status: **Prepared for public review. Not yet published. No decision or
approval is recorded.**

Date: 2026-12-17

This request asks for public review of the
[Undecided Open-Source Components decision note](2026-12-17-open-source-component-decisions.md)
before legal and open-source review and any Project Owner decision under
[GOVERNANCE.md](../../../GOVERNANCE.md).

The note lists trade-offs and open questions for seven undecided components:
`storage/`, `mail/`, `sync/`, `ai/`, `sdk/`, `mobile/` and `web/`. No component
is decided, closed or paid-only. This request records no decision, closes no
gate and changes no licence, file, architecture or gate. This workspace has no
remote configured, so this request has not been posted or sent yet.

## What is requested

Public comments on the decision note. The note is an open discussion draft and
records no decision.

Please give reasons for each answer and point to the section of the note that
supports your view. Raise any missing risk, licence term, dependency, interface
boundary or funding model you find. Do not treat any option in the note as
accepted.

## Questions for reviewers

These are the eight open questions in the
[decision note](2026-12-17-open-source-component-decisions.md#open-questions-for-public-review):

1. Should all seven components stay Apache-2.0, with revenue from paid
   services and support around the open code?
2. If any component should not be open, which one, why, and what exact licence
   or service model is proposed?
3. How can the project keep the boundary clear so a closed component cannot
   bypass core policy, audit, safe mode, encryption or provider-neutral rules?
4. Which decisions need legal and open-source review before the Project Owner
   makes a final call under `GOVERNANCE.md`?
5. Should each component be decided before its first code is added, to avoid
   mixing licences or closing Apache-2.0 code later?
6. What paid services could fund open development without reducing user
   rights?
7. How should third-party dependencies, model weights, vendor SDKs, app store
   terms and provider API terms be checked for each component?
8. Should the sync decision wait for the sync architecture review, and should
   the web decision wait for the server-side boundary design?

## Scope to check

- The current state, trade-offs and open questions for `storage/`, `mail/`,
  `sync/`, `ai/`, `sdk/`, `mobile/` and `web/`.
- The proposed open component list: Core, CLI, Desktop, Search, Security and
  Localization. This request does not change that list.
- The DCO 1.1 terms and the no-CLA limit: contributors keep copyright, and
  existing Apache-2.0 code cannot move under other terms without permission
  from its copyright holders.
- The rule that a closed component must not bypass core policy, audit, safe
  mode, encryption or provider-neutral rules.
- How each model affects user rights, fork options, self-hosting and the
  "open-source email platform" mission.
- Funding options around open code, such as paid services and support, and
  their privacy, security and cost limits.
- Which choices need legal and open-source review before a Project Owner
  decision is recorded.
- The links to the [roadmap](../../../ROADMAP.md),
  [proposed constitution](../../../CONSTITUTION.md) and
  [sync design note](../specs/2026-12-17-sync-layer-design.md).

The hard preconditions in the decision note also apply. All seven components
remain undecided. The slice 3 entry gates stay open except the design amendment
gate, which the
[closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md) records
as closed. `sync/` is a planning name only, with no folder, crate or code. AI
stays denied by default. Encrypted local storage exists and is verified on
Linux and native macOS and Windows CI. Real mailbox data, accounts, tokens and
messages stay blocked until the open slice 3 entry gates close and the slice 3
plan is approved.

## Reviewers needed

This request is open to public contributors, maintainers, and legal and
open-source reviewers. Useful experience includes open-source licensing,
security review, revenue models around open code, mail protocols, AI safety,
SDK design, mobile clients and web trust boundaries. This request names no
reviewer and commits no reviewer to take part.

## Reviewer answer template

After this request is published, copy this template into the public review
record. Leave fields blank until a real reviewer gives an answer. Do not write
a reviewer name, date or decision in this request file.

```text
Reviewer name or handle:
Date:
Role or relevant experience (optional):
Conflict of interest, if any:

1. Should all seven components stay Apache-2.0, with revenue from paid
   services and support around the open code?
   Answer:

2. If any component should not be open, which one, why, and what exact licence
   or service model is proposed?
   Answer:

3. How can the project keep the boundary clear so a closed component cannot
   bypass core policy, audit, safe mode, encryption or provider-neutral rules?
   Answer:

4. Which decisions need legal and open-source review before the Project Owner
   makes a final call under GOVERNANCE.md?
   Answer:

5. Should each component be decided before its first code is added, to avoid
   mixing licences or closing Apache-2.0 code later?
   Answer:

6. What paid services could fund open development without reducing user
   rights?
   Answer:

7. How should third-party dependencies, model weights, vendor SDKs, app store
   terms and provider API terms be checked for each component?
   Answer:

8. Should the sync decision wait for the sync architecture review, and should
   the web decision wait for the server-side boundary design?
   Answer:

Additional risks, corrections or questions:
```

## Review outcome and next steps

Under [GOVERNANCE.md](../../../GOVERNANCE.md), a licence change needs a public
design note or issue first, a recorded review and a Project Owner final
decision.

1. Record the public review comments and the answers to the eight questions in
   a public review record.
2. Record the legal and open-source review findings.
3. The Project Owner records a decision under `GOVERNANCE.md`.
4. If a decision changes component terms, update the decision note, roadmap and
   constitution together. Do not mark a component as closed, open or paid-only
   before that record exists.

Until those steps are complete, all seven components remain undecided. Any code
still needs its own approved plan and must pass every gate that applies to it.
This request records no decision or approval, closes no gate and publishes
nothing.
