# Documentation Map and Status Words

Status: Guide only. No decision or approval is recorded here.

Date: 2026-12-18

This short map shows where to find each kind of document. It also explains
the status words used in document headers.

## Sources for current status

| Status area | Source file | How to use it |
| --- | --- | --- |
| Control status | [docs/security/controls.md](security/controls.md) | The source of truth for what exists in code. If a control is not marked implemented there, do not claim it. |
| Gate status | [docs/review-status.md](review-status.md) | The index of open gates, review records and draft notes. For slice 3 entry gates, the source record is the [slice 3 entry-gate closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md). The linked source record controls each gate. |
| Roadmap status | [ROADMAP.md](../ROADMAP.md) | The proposed roadmap, current status, build order and release requirements. |

If an index or summary disagrees with a source record, the source record
controls. Only a real sign-off recorded under
[GOVERNANCE.md](../GOVERNANCE.md) can change a review item or gate status.
Follow the [review outcome recording guide](review-outcome-guide.md).

## Documentation map

- [README.md](../README.md): quick start and current slice status.
- [docs/README.md](README.md): list of the main documents.
- [ROADMAP.md](../ROADMAP.md): proposed release plan, build order, required CI
  checks and release requirements.
- [CONSTITUTION.md](../CONSTITUTION.md): proposed mission, mandatory gates,
  rules and adoption.
- [docs/architecture.md](architecture.md): shared Rust core strategy,
  `crates/` layout and the `aethermail-app` package.
- [docs/architecture/overview.md](architecture/overview.md): frozen layers,
  `crates/` paths and startup order.
- [docs/storage.md](storage.md): SQLite location, schema, migrations,
  recovery and encryption limits.
- [docs/search.md](search.md): local FTS5 search design, limits and safety.
- [docs/terminal-ui.md](terminal-ui.md): terminal layouts, keys, compose,
  search, lifecycle and platform limits.
- [docs/threat-model.md](threat-model.md): Phase 2 threats, current controls
  and gaps.
- [docs/roadmap.md](roadmap.md): Phase 1 and Phase 2 summary and next priorities.
- [docs/adr/ADR-001-foundation.md](adr/ADR-001-foundation.md): workspace and
  shared-core decision for the Phase 1 foundation.
- [docs/adr/ADR-002-phase2-terminal-storage.md](adr/ADR-002-phase2-terminal-storage.md):
  Phase 2 terminal, storage and search decisions.
- [docs/security/controls.md](security/controls.md): control status.
- [docs/review-status.md](review-status.md): index of open gates, review
  records and draft notes.
- [docs/review-outcome-guide.md](review-outcome-guide.md) and the
  [blank sign-off template](review-outcome-sign-off-template.md): how to
  record a real review outcome.
- [docs/public-review-publication-runbook.md](public-review-publication-runbook.md):
  how to publish the two prepared public review requests and record real
  answers.
- [docs/ci-and-repository-settings-checklist.md](ci-and-repository-settings-checklist.md):
  pending CI checks, repository settings and release requirements. Repository
  settings and the Release dry-run are verified; release gates are not verified.
- [docs/pre-release-verification-checklist.md](pre-release-verification-checklist.md):
  release requirements from the roadmap and release workflow. All items are
  not verified.
- [docs/superpowers/](superpowers/): design notes, spike report, plans, review
  records, checklists, decision notes and draft notices.
- [CONTRIBUTING.md](../CONTRIBUTING.md), [GOVERNANCE.md](../GOVERNANCE.md) and
  [SECURITY.md](../SECURITY.md): contribution rules, decision roles and
  security reporting.

## Repository paths

Current code uses the `crates/` layout, for example `crates/app/`, `crates/core/`
and `crates/security/`. The CLI package name is `aethermail-app`, and its binary
is `aethermail`. Planned crate paths in the architecture documents are not
folders yet.

## Status words

- **Proposed:** put forward for review or adoption. A proposed note, plan or
  roadmap is not adopted or approved.
- **Draft:** a working version for review. It can change and is not final. It
  has no approval unless the source record shows a real sign-off.
- **Open:** waiting for a review, decision, evidence or condition. No outcome
  is recorded. Keep checklists and gates open until the source record has a
  real sign-off and evidence.
- **Prepared:** written and ready to use or publish, but not yet published or
  used. A prepared review request records no review outcome or approval.
- **Not approved:** the needed reviewer sign-off or Project Owner decision is
  absent. Do not start work or treat the item as accepted.

Other words such as "implemented" and "verified" describe code or test facts
in [docs/security/controls.md](security/controls.md). A status word in a
header does not approve a gate or close an item.
