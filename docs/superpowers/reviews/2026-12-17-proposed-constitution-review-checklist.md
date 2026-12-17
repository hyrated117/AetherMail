# Proposed Constitution Review Checklist

Status: **Draft checklist for reviewer use. No review is recorded. No item is
checked. This checklist approves nothing.**

Date: 2026-12-17

Use this checklist with the [proposed constitution](../../../CONSTITUTION.md)
and [GOVERNANCE.md](../../../GOVERNANCE.md). The constitution says it needs
recorded architecture, security, open-source, legal, accessibility,
localisation, platform and maintainability review. It stays proposed until
those reviews and the Project Owner approval are recorded under
GOVERNANCE.md. The [review status index](../../review-status.md) records that
none of these reviews exists. This checklist records no review, name, date or decision.

For each area, follow the
[review outcome recording guide](../../review-outcome-guide.md). Record a real
outcome with the [blank sign-off template](../../review-outcome-sign-off-template.md)
in a dated record under `docs/superpowers/reviews/`, then link it from that
section. Leave a section open until its reviewer has answered. Do not fill a
field until a real review exists.

Each section has questions for the reviewer and a sign-off line. Answer with
reasons, or record another outcome.

## 1. Architecture review

Questions:

- Does the constitution match Architecture Freeze v1.0 and the layer
  boundaries in [docs/architecture/overview.md](../../architecture/overview.md)?
- Is the rule for layer boundary changes clear: a public design note and
  approval under GOVERNANCE.md?
- Does the sync layer section stay a requirement, with `sync/` a planning name
  only until approval?
- Are client boundaries consistent with the roadmap: thin clients, Rust core,
  a Rust FFI boundary for mobile and a web boundary design before web code?

Sign-off record: not recorded.

## 2. Security review

Questions:

- Are the mandatory gates clear: encryption before real mail access, AI safety
  gates, localisation timing and the sync layer design requirement?
- Does the text keep AI denied by default in standard and safe mode until a
  recorded policy decision allows it?
- Does it require that a control is not described as working until it is
  implemented and verified in
  [docs/security/controls.md](../../security/controls.md)?
- Are policy, audit and safe mode required in every path, with safe mode
  denying every capability?

Sign-off record: not recorded.

## 3. Open-source review

Questions:

- Is the proposed open component list named as proposed: Core, CLI, Desktop,
  Search, Security and Localization?
- Does the text keep all seven undecided components (`storage/`, `mail/`,
  `sync/`, `ai/`, `sdk/`, `mobile/` and `web/`) described as undecided, with
  none closed or paid-only?
- Do the DCO and licence rules match GOVERNANCE.md: contributors keep
  copyright under Apache-2.0, there is no CLA, and existing contributions
  cannot be relicensed without permission?
- Is the revenue model wording consistent with the roadmap and the open-source
  component decision note?

Sign-off record: not recorded.

## 4. Legal review

Questions:

- Are the licence, copyright and DCO statements consistent with Apache-2.0
  and GOVERNANCE.md? Does the text need a trademark statement, as
  GOVERNANCE.md and TRADEMARKS.md cover brand and trademarks?
- Does the text avoid describing a control as working before it is
  implemented and verified?
- Are the licence statements accurate: no CLA at launch, contributors keep
  copyright, and existing contributions cannot be relicensed without
  permission?
- Does any statement need legal review before adoption, such as the
  open-source and revenue model text?

Sign-off record: not recorded.

## 5. Accessibility review

Questions:

- Does the constitution commit to accessibility work starting with the
  terminal interface in v0.1, not later?
- Does the text state what the accessibility work must cover?
- Does the text require v1.0 to be multilingual and accessible?

Sign-off record: not recorded.

## 6. Localisation review

Questions:

- Is the timing clear: localisation, RTL layout and accessibility start in
  v0.1 with the terminal interface?
- Is the boundary clear between interface localisation and translation of
  message content in v0.4?
- Does the text reject an English-only left-to-right interface as a base for
  later localisation?
- Is v1.0 required to be multilingual and accessible?

Sign-off record: not recorded.

## 7. Platform review

Questions:

- Are the client platform statements consistent with the roadmap: terminal,
  Tauri desktop, Flutter mobile and web clients?
- Is the web rule clear: an approved server-side boundary or WASM-safe subset
  design before code is written?
- The roadmap records OS credential store backends for macOS Keychain,
  Windows Credential Manager and Linux Secret Service, and mobile-native
  secret storage in v0.4. Does the constitution need a rule for them?

Sign-off record: not recorded.

## 8. Maintainability review

Questions:

- Are the review, adoption and changes rules clear: the eight reviews and the
  Project Owner approval recorded under GOVERNANCE.md, and a public design
  note and approval for later changes?
- Do the CI and quality baseline and its current-state paragraph match
  [ROADMAP.md](../../../ROADMAP.md) and
  [.github/workflows/ci.yml](../../../.github/workflows/ci.yml)?
- Does the status wording match the text: proposed draft for review, not
  adopted, no entry gate closed?
- Are the source references clear enough to keep current as the project
  changes?

Sign-off record: not recorded.

This checklist records no review, decision or approval. All eight review areas
and the Project Owner approval stay open until dated sign-off records with real
reviewer names, dates, evidence and outcomes exist.
