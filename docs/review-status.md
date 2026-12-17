# Review Status Index

This index links the open gates, review records and draft notes in this
repository. It records no decision and closes or approves no gate. Checked on
2026-12-17.

The source records still control. Use
[docs/security/controls.md](security/controls.md) for control status and the
[slice 3 entry-gate closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md)
for slice 3 gate records. If this index and a source record disagree, the
source record controls. Use the
[review outcome recording guide](review-outcome-guide.md) and the
[blank sign-off template](review-outcome-sign-off-template.md) only after a
real review. Neither records a decision or approval.

## Open slice 3 entry gates

| Open item | Status | Records |
| --- | --- | --- |
| Licence decisions D1–D3 and SQLCipher notices | Open. No reviewer names, dates or decisions are recorded. | [Closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md), [licence and notice packet](superpowers/reviews/2026-12-15-slice-3-licence-notice-review/README.md), [D1–D5 decision note](superpowers/reviews/2026-12-16-slice-3-licence-notice-decisions.md) |
| Whole-binary notice set and placement D4–D5 | Open. The 143 release components, four lockfile-only packages and Perl build helper are undecided. | [Closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md), [licence and notice packet](superpowers/reviews/2026-12-15-slice-3-licence-notice-review/README.md), [D1–D5 decision note](superpowers/reviews/2026-12-16-slice-3-licence-notice-decisions.md), [placement draft](superpowers/reviews/2026-12-15-slice-3-licence-notice-review/notice-drafts/placement.draft.md) |
| OpenSSL provider review | Draft. Awaiting maintainer review. No approval recorded. | [OpenSSL provider review](superpowers/reviews/2026-12-15-openssl-provider-review.md), [closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md) |
| `cipher_memory_security` decision | Open. Recommendation only. No decision recorded. | [`cipher_memory_security` decision note](superpowers/reviews/2026-12-16-cipher-memory-security-decision.md), [closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md) |
| Native macOS and Windows spike runs | Open. Both native rows are not run and unverified. | [Native spike runbook](superpowers/reviews/2026-12-16-native-macos-windows-spike-runbook.md), [SQLCipher build spike report](superpowers/specs/2026-12-15-sqlcipher-build-spike-report.md), [closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md) |
| Slice 2 key contract merge | Open checklist items. Local merge commit `528cd3a` is recorded, and the checklist boxes stay unchecked. | [Closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md), [slice 2 plan](superpowers/plans/2026-12-15-encrypted-local-storage-slice-2-plan.md) |
| Project Owner approval of the revised slice 3 plan | Open. Plan status is not approved. This is not an entry gate. | [Slice 3 plan](superpowers/plans/2026-12-15-encrypted-local-storage-slice-3-plan.md), [reviewer checklist](superpowers/reviews/2026-12-17-slice-3-reviewer-checklist.md), [closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md) |

## Other open gates and decisions

| Open item | Status | Records |
| --- | --- | --- |
| Encryption before real mail access | Open. The SQLite store is unencrypted. Real mailbox accounts, tokens and messages stay blocked. | [Proposed constitution](../CONSTITUTION.md), [roadmap](../ROADMAP.md), [security controls](security/controls.md), [slice 3 closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md) |
| Sync layer design and architecture change | Open. Draft note not approved. No `sync/` folder, crate or code exists. Review request not published. | [Sync design note](superpowers/specs/2026-12-17-sync-layer-design.md), [sync review request](superpowers/reviews/2026-12-17-sync-layer-public-review-request.md), [architecture overview](architecture/overview.md), [proposed constitution](../CONSTITUTION.md), [roadmap](../ROADMAP.md) |
| AI safety gates | Open. No AI code exists. Prompt firewall, output validation, consent, policy checks and audit events are not implemented. AI stays denied by default. | [Security controls](security/controls.md), [proposed constitution](../CONSTITUTION.md), [roadmap](../ROADMAP.md) |
| Localisation timing | Open. No localisation code exists. The requirement starts with the v0.1 terminal interface. | [Localization README](../localization/README.md), [proposed constitution](../CONSTITUTION.md), [roadmap](../ROADMAP.md) |
| Open-source component decisions | Open. All seven components are undecided. None is closed or paid-only. Review request not published. | [Open-source component decision note](superpowers/reviews/2026-12-17-open-source-component-decisions.md), [open-source review request](superpowers/reviews/2026-12-17-open-source-component-public-review-request.md), [roadmap](../ROADMAP.md), [proposed constitution](../CONSTITUTION.md) |
| Proposed constitution adoption | Open. Proposed draft, not adopted. Architecture, security, open-source, legal, accessibility, localisation, platform and maintainability reviews are not recorded. | [Proposed constitution](../CONSTITUTION.md) |
| Release checks and repository settings | Open. No release has been made. Workflows have not run. Branch protection, required checks, secret scanning, private vulnerability reporting, tag protection and release approvals still need repository settings. | [Security controls](security/controls.md), [roadmap](../ROADMAP.md), [security policy](../SECURITY.md), [CI and repository settings checklist](ci-and-repository-settings-checklist.md), [pre-release verification checklist](pre-release-verification-checklist.md) |
| Proposed roadmap | Open. Proposed roadmap for v0.1–v1.0. It approves no gate. | [Roadmap](../ROADMAP.md) |

## Review records and draft notes

| Record or draft | Status | Link |
| --- | --- | --- |
| Review outcome recording guide | Guide only. No decision or approval recorded. | [Recording guide](review-outcome-guide.md) |
| Review outcome sign-off template | Blank template. No review outcome or sign-off recorded. | [Sign-off template](review-outcome-sign-off-template.md) |
| Slice 3 entry-gate closure checklist | Draft. No box is checked. This checklist approves no gate. | [Closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md) |
| Slice 3 reviewer checklist | Draft for reviewer use. No decision recorded. This checklist approves no gate. | [Reviewer checklist](superpowers/reviews/2026-12-17-slice-3-reviewer-checklist.md) |
| Licence and notice review packet | Draft for legal and maintainer review. No approval recorded. | [Licence and notice packet](superpowers/reviews/2026-12-15-slice-3-licence-notice-review/README.md) |
| Third-party notice draft for new components | Review draft only. Not final. | [New-components notice draft](superpowers/reviews/2026-12-15-slice-3-licence-notice-review/notice-drafts/THIRD_PARTY_NOTICES.new-components.draft.md) |
| Whole-binary notice assembly index | Review draft only. Not the final notice file. | [Whole-binary index draft](superpowers/reviews/2026-12-15-slice-3-licence-notice-review/notice-drafts/THIRD_PARTY_NOTICES.whole-binary-index.draft.md) |
| Notice placement draft | Proposal for D5. Not applied. | [Placement draft](superpowers/reviews/2026-12-15-slice-3-licence-notice-review/notice-drafts/placement.draft.md) |
| `NOTICE` pointer paragraph | Draft proposal. Not applied. | [`NOTICE.pointer.draft.txt`](superpowers/reviews/2026-12-15-slice-3-licence-notice-review/notice-drafts/NOTICE.pointer.draft.txt) |
| Licence packet evidence and inventory | Reference evidence for D1–D5. It decides no item. | [sqlcipher-src README evidence](superpowers/reviews/2026-12-15-slice-3-licence-notice-review/evidence/sqlcipher-src-README.md), [release crate inventory](superpowers/reviews/2026-12-15-slice-3-licence-notice-review/inventory/release-crates.md), [lockfile-only crate inventory](superpowers/reviews/2026-12-15-slice-3-licence-notice-review/inventory/lockfile-only-crates.md) |
| D1–D5 licence and notice decision note | Open. Recommendations only. No decision recorded. | [D1–D5 decision note](superpowers/reviews/2026-12-16-slice-3-licence-notice-decisions.md) |
| OpenSSL provider review record | Draft. Awaiting maintainer review. Not approved. | [OpenSSL provider review](superpowers/reviews/2026-12-15-openssl-provider-review.md) |
| `cipher_memory_security` decision note | Open. Recommendation only. No decision recorded. | [`cipher_memory_security` decision note](superpowers/reviews/2026-12-16-cipher-memory-security-decision.md) |
| Native macOS and Windows spike runbook | Draft procedure. No gate approved by it. | [Native spike runbook](superpowers/reviews/2026-12-16-native-macos-windows-spike-runbook.md) |
| SQLCipher build spike report | Linux spike complete. Stop conditions open. Native macOS and Windows rows unverified. SBOM unverified. | [SQLCipher build spike report](superpowers/specs/2026-12-15-sqlcipher-build-spike-report.md) |
| Sync layer design note | Proposed draft for public review. Not approved. | [Sync design note](superpowers/specs/2026-12-17-sync-layer-design.md) |
| Sync layer public review request | Prepared. Not yet published. No approval recorded. | [Sync review request](superpowers/reviews/2026-12-17-sync-layer-public-review-request.md) |
| Open-source component decision note | Open discussion draft. No decision recorded. Seven components undecided. | [Open-source component decision note](superpowers/reviews/2026-12-17-open-source-component-decisions.md) |
| Open-source component public review request | Prepared. Not yet published. No decision or approval recorded. | [Open-source review request](superpowers/reviews/2026-12-17-open-source-component-public-review-request.md) |
| Encrypted local storage slice 3 plan | Plan only. Not approved. | [Slice 3 plan](superpowers/plans/2026-12-15-encrypted-local-storage-slice-3-plan.md) |
| Encrypted local storage slice 1 plan | Spike plan record. Linux spike complete. Stop conditions open. The plan records no approval. | [Slice 1 plan](superpowers/plans/2026-12-15-encrypted-local-storage-slice-1-plan.md) |
| Regional compliance layer design | Proposed design. Not implemented. Legal review not recorded. | [Compliance layer design](superpowers/specs/2026-12-15-compliance-layer-design.md) |

This index approves nothing and closes no gate. All open items stay open until
their source records hold real reviewer names, dates and decisions.
