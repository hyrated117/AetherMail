# Review Status Index

This index links the open gates, review records and draft notes in this
repository. It records no decision and closes or approves no gate. Checked on
2026-12-24; release security scan updated on 2026-12-25; repository settings
updated on 2026-12-31.

The source records still control. Use
[docs/security/controls.md](security/controls.md) for control status and the
[slice 3 entry-gate closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md)
for slice 3 gate records. If this index and a source record disagree, the
source record controls. `scripts/check-status-docs.py` checks that this index,
[ROADMAP.md](../ROADMAP.md) and [SECURITY.md](../SECURITY.md) stay aligned with
code features. Use the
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
| Native macOS and Windows spike runs | Recorded. macOS (ARM64), macOS (x86_64) and Windows (x86_64) native CI runs passed in run 51053316458, including release builds; run 51017968280 recorded the extended OS credential-store checks. Clean-tree Syft SBOM check passed locally with Syft v1.57.2. The CI `sbom` job passed in run 51068294248 (job 157682001737). The Release workflow manual dry-run passed in run 52049558480 (publish job skipped); no release or SBOM is published yet. No reviewer sign-off recorded; checklist boxes stay open. | [Native spike runbook](superpowers/reviews/2026-12-16-native-macos-windows-spike-runbook.md), [SQLCipher build spike report](superpowers/specs/2026-12-15-sqlcipher-build-spike-report.md), [closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md) |
| Slice 2 key contract merge | Open checklist items. Local merge commit `528cd3a` is recorded, and the checklist boxes stay unchecked. | [Closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md), [slice 2 plan](superpowers/plans/2026-12-15-encrypted-local-storage-slice-2-plan.md) |
| Project Owner approval of the revised slice 3 plan | Open. Plan status is not approved. This is not an entry gate. | [Slice 3 plan](superpowers/plans/2026-12-15-encrypted-local-storage-slice-3-plan.md), [reviewer checklist](superpowers/reviews/2026-12-17-slice-3-reviewer-checklist.md), [closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md) |

## Open slice 3 questions from reviewer drafts

This table lists the open questions from the reviewer drafts. It records no
answer, decision or approval. No reviewer is named in the records yet.

| Open question | Reviewer role it waits on |
| --- | --- |
| What answer does each of D1–D5 need? | Legal reviewer and maintainer reviewer, together |
| Does the upstream MIT licence cover the `rsqlite-vfs` crate archive, which has no `LICENSE` file? | Legal reviewer |
| What steps close the OpenSSL provider review gate? | Maintainer reviewer |
| Who can answer section 8, the maintainer approval block, in the OpenSSL provider review? | Maintainer reviewer |
| How should we handle the lockfile drift? A fresh fetch takes `sqlite-wasm-rs 0.7.1` and `sqlcipher-src 422.0.0`, but the packet uses `0.7.0` and `421.0.0`. | Maintainer reviewer |
| What is the `cipher_memory_security` decision, ON or OFF? If ON, also give native benchmark results. | Maintainer reviewer |
| Who can run the native macOS and Windows spikes on real native machines? | Project Owner and maintainer reviewer |
| Who is the legal reviewer and who is the maintainer reviewer for the open slice 3 questions? | Project Owner |
| Which role can give the slice 2 key contract merge sign-off? | Project Owner |

## Other open gates and decisions

| Open item | Status | Records |
| --- | --- | --- |
| Encryption before real mail access | Open. Encrypted SQLCipher storage, explicit plaintext migration, and CLI key backup, recovery and rotation are in the code and verified on Linux. Native macOS (ARM64 and x86_64) and Windows (x86_64) OS credential-store checks passed in CI runs 51017968280 and 51053316458, including key lifecycle, recovery, rotation crash recovery, confirmed plaintext migration and crash migration recovery; run 51053316458 also passed native release app builds on macOS and Windows. Clean-tree Syft SBOM check passed locally with Syft v1.57.2. The CI `sbom` job passed in run 51068294248 (job 157682001737). The Release workflow manual dry-run passed in run 52049558480 (publish job skipped); no release or SBOM is published yet. Real mailbox accounts, tokens and messages stay blocked. | [Proposed constitution](../CONSTITUTION.md), [roadmap](../ROADMAP.md), [security controls](security/controls.md), [slice 3 closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md) |
| Sync layer design and architecture change | Open. Draft note not approved. No `sync/` folder, crate or code exists. Review request not published. | [Sync design note](superpowers/specs/2026-12-17-sync-layer-design.md), [sync review request](superpowers/reviews/2026-12-17-sync-layer-public-review-request.md), [architecture overview](architecture/overview.md), [proposed constitution](../CONSTITUTION.md), [roadmap](../ROADMAP.md) |
| AI safety gates | Open. Only AI interfaces exist and the provider stays disabled. Prompt firewall, output validation, consent, policy checks and audit events are not complete. AI stays denied by default. | [Security controls](security/controls.md), [proposed constitution](../CONSTITUTION.md), [roadmap](../ROADMAP.md) |
| Localisation timing | Open. English localisation code exists for the terminal interface. Translations beyond English, full RTL layout and accessibility verification are not done. | [Localization README](../crates/localization/README.md), [proposed constitution](../CONSTITUTION.md), [roadmap](../ROADMAP.md) |
| Open-source component decisions | Open. All seven components are undecided. None is closed or paid-only. Review request not published. | [Open-source component decision note](superpowers/reviews/2026-12-17-open-source-component-decisions.md), [open-source review request](superpowers/reviews/2026-12-17-open-source-component-public-review-request.md), [roadmap](../ROADMAP.md), [proposed constitution](../CONSTITUTION.md) |
| Proposed constitution adoption | Open. Proposed draft, not adopted. Architecture, security, open-source, legal, accessibility, localisation, platform and maintainability reviews are not recorded. | [Proposed constitution](../CONSTITUTION.md), [constitution review checklist](superpowers/reviews/2026-12-17-proposed-constitution-review-checklist.md) |
| Release checks and repository settings | Open. No release has been made. Workflow jobs, timeouts and recorded run status are in the [CI and repository settings checklist](ci-and-repository-settings-checklist.md#workflow-run-status). The prepared release workflow has a manual `dry-run` mode, a separate `Security audit` job for `cargo audit`, and a separate `publish` job with `contents: write` that runs only on release; the manual dry-run passed in run 52049558480 (Security audit and Build and sign jobs passed; publish skipped); no release, test tag, release signing result or published SBOM is evidenced. Branch protection, code owner review, the 12 required checks, secret scanning, push protection, private vulnerability reporting, CodeQL code scanning, the active `Protect v* release tags` tag ruleset and the `release` environment approval are configured (verified via GitHub API on 2026-12-31). No branch ruleset targets `main`; classic branch protection provides the branch rules. | [Security controls](security/controls.md), [roadmap](../ROADMAP.md), [security policy](../SECURITY.md), [CI and repository settings checklist](ci-and-repository-settings-checklist.md), [pre-release verification checklist](pre-release-verification-checklist.md), [release test-tag evidence record](superpowers/reviews/2026-12-22-release-workflow-test-tag-evidence.md) |
| Proposed roadmap | Open. Proposed roadmap for v0.1–v1.0. It approves no gate. | [Roadmap](../ROADMAP.md) |

## Decisions needed and where to record them

This table gathers the deciding role and the place to record the outcome from
the source records in this index. It records no decision and approves nothing.
Where a role is not named, the item stays open.

| Open item | Who decides, as recorded | Where the outcome is recorded |
| --- | --- | --- |
| Licence decisions D1–D3 and SQLCipher notices | Legal reviewer and maintainer reviewer, together. | Licence packet approval block and D1–D5 decision note. |
| Whole-binary notice set and placement D4–D5 | Legal reviewer and maintainer reviewer, together. | Same packet approval block and D1–D5 decision note. |
| OpenSSL provider review | Maintainer reviewer. | Section 8 approval block in the OpenSSL provider review. Update the status only after the block is signed. |
| `cipher_memory_security` decision | Maintainer reviewer. | Decision record in the decision note, or the entry-gate record linked from the provider review. |
| Native macOS and Windows spike runs | No reviewer decision recorded. Real native runs recorded for macOS (ARM64 and x86_64) and Windows (x86_64) in CI runs 51017968280 and 51053316458, including recovery, migration, crash recovery and release builds. Clean-tree Syft SBOM check passed locally; the CI `sbom` job passed in run 51068294248; the Release workflow manual dry-run passed in run 52049558480 (publish job skipped); no SBOM is published yet. | Native run records and native rows in the spike report. A reviewer signature does not replace a run. |
| Slice 2 key contract merge | No deciding role is named in the records. | Closure checklist section 6. Local merge commit `528cd3a` is recorded, and the items stay open. |
| Project Owner approval of the revised slice 3 plan | Project Owner. This is not an entry gate. | Slice 3 plan status or an approval record linked from it. Change the status only after all gate records exist. |
| Encryption before real mail access | No deciding role is named in the records. | Constitution, roadmap, security controls and closure checklist. The SQLCipher store is encrypted with a key in the OS credential store. CLI key backup, recovery and rotation exist and were verified on Linux and in native macOS and Windows CI runs (runs 51017968280 and 51053316458), including native x86_64 macOS and release app builds. Clean-tree Syft SBOM check passed locally, the CI `sbom` job passed in run 51068294248, and the Release workflow manual dry-run passed in run 52049558480 (publish job skipped); no SBOM is published yet; real mail stays blocked. |
| Sync layer design and architecture change | Project Owner final decision under GOVERNANCE.md after public review. | Public review record, then a dated Project Owner decision record linked to the evidence. If approved, a separate approved change updates the architecture overview. |
| AI safety gates | GOVERNANCE.md gives the Project Owner the final decision on security changes. No gate decision is recorded. | No outcome record is named. Security controls, constitution and roadmap state that AI stays denied by default until a recorded policy decision allows it. |
| Localisation timing | No deciding role is named in the records. | Constitution, roadmap and the localization README. |
| Open-source component decisions | Project Owner final decision after public review and legal and open-source review. | Public review record, legal and open-source review findings, then a Project Owner decision under GOVERNANCE.md. If terms change, update the decision note, roadmap and constitution together. |
| Proposed constitution adoption | The eight review areas and Project Owner approval under GOVERNANCE.md. | Dated review sign-offs and a Project Owner approval record under GOVERNANCE.md. Use the constitution review checklist. |
| Release checks and repository settings | No deciding role is named for each item. Confirm from GitHub repository settings or a real workflow run. | [CI checklist](ci-and-repository-settings-checklist.md) with date and evidence link. Release requirements go in the [pre-release verification checklist](pre-release-verification-checklist.md). |
| Proposed roadmap | No deciding role is recorded in the index. | The roadmap. It approves no gate. |

## Evidence missing where no deciding role is named

This section lists evidence that is absent from the source records for items
that name no deciding role. It names no role, records no decision and changes
no gate status.

### Slice 2 key contract merge

- No named person or role is recorded to verify or accept the section 6
  items.
- The three boxes in
  [closure checklist section 6](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md#6-slice-2-key-contract-merge)
  stay unchecked. No dated sign-off record with a reviewer name, role, scope,
  evidence link and outcome exists.
- The record shows a local merge commit `528cd3a` with parents `fc3b1d4` and
  `4a2139f` on `freebuff-base`, with a check dated 2026-12-17. It records no
  remote merge, review, test result or CI result for that merge.

### Encryption before real mail access

- The code contains encrypted local storage and explicit plaintext migration.
  [Security controls](security/controls.md) mark both as implemented and
  verified on Linux and by native macOS (ARM64 and x86_64) and Windows
  (x86_64) CI checks (runs 51017968280 and 51053316458). Native release app
  builds passed in run 51053316458. Clean-tree Syft SBOM check passed locally; the CI `sbom` job passed in run 51068294248; the Release workflow manual dry-run passed in run 52049558480 (publish job skipped); no SBOM is published yet. No signed
  gate record closes the gate, and the slice 3 entry gate boxes stay unchecked.
- No real mailbox flow exists. Real mailbox accounts, tokens and messages stay
  blocked.
- The slice 3 entry gate records lack real reviewer names, dates and decisions:
  D1–D5 licence and notice approvals, OpenSSL provider approval, the
  `cipher_memory_security` decision, SBOM verification, and slice 2 merge
  sign-off. The design amendment is the one closed gate.
- The revised slice 3 plan is not approved. The
  [closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md)
  still says slice 3 must not start until the entry gates close and the Project
  Owner records plan approval, even though the encrypted storage code and
  migration command are present.
- No deciding role for this gate is named in the records.

### Localisation timing

- English localisation keys exist for the terminal UI, and the TUI and keymap
  system are present. Translations beyond English, full RTL layout and
  accessibility verification are not done
  ([localization/README.md](../crates/localization/README.md),
  [security controls](security/controls.md)).
- No localisation review is recorded: no reviewer name, role, date, scope,
  evidence link or outcome exists in the
  [constitution review checklist](superpowers/reviews/2026-12-17-proposed-constitution-review-checklist.md).
  The [proposed constitution](../CONSTITUTION.md) is not adopted and stays
  proposed until all eight reviews and the Project Owner approval are recorded
  under GOVERNANCE.md. The [roadmap](../ROADMAP.md) is a proposed roadmap and
  approves no gate.
- No deciding role for the timing item is named in the records.

### Release checks and repository settings

- Repository settings are verified in the
  [CI and repository settings checklist](ci-and-repository-settings-checklist.md):
  branch protection, code owner review, the 12 required CI and DCO checks,
  secret scanning, push protection, private vulnerability reporting, CodeQL
  code scanning, and release tag and release environment approval are enabled
  (verified via GitHub API on 2026-12-31). The repository is public. No branch
  ruleset targets `main`; classic branch protection provides the branch rules.
  The `Protect v* release tags` tag ruleset is separate.
- Workflow jobs, job timeouts and recorded run status are in the
  [CI and repository settings checklist](ci-and-repository-settings-checklist.md#workflow-run-status).
  Required-check configuration is verified. Recorded run status is listed
  there.
- The prepared Release workflow runs `cargo audit` in a separate `Security
  audit` job with only `contents: read` and `checks: write`; the build and sign
  job depends on it, has only `contents: read` and `id-token: write`, and runs
  `cargo deny check`. A separate `publish` job has only `contents: write` and
  runs only for a release from a `v*` tag. Both scans check locked dependencies
  and do not replace CodeQL. CodeQL code scanning is enabled and the advanced
  workflow uploads SARIF (run 51869963106, analysis 2488130984, 0 results). The
  repository is public, so the Actions billing block no longer applies. The
  workflow has a manual `dry-run` mode; the manual dry-run passed in run 52049558480 (Security audit and Build and sign
  jobs passed; publish skipped); no release, test tag, release signing result or published SBOM is recorded. The [release test-tag evidence record](superpowers/reviews/2026-12-22-release-workflow-test-tag-evidence.md)
  records the observed read-only API facts and missing evidence.
- Every item in the
  [pre-release verification checklist](pre-release-verification-checklist.md)
  is not verified: signed artifacts, checksums, SBOM, release notes, notices,
  security scan, release approval and release workflow run. No release has
  been made.
- No deciding role is named for each item. Confirm from GitHub repository
  settings or a real workflow run, with a date and an evidence link.

## Review records and draft notes

| Record or draft | Status | Link |
| --- | --- | --- |
| Review outcome recording guide | Guide only. No decision or approval recorded. | [Recording guide](review-outcome-guide.md) |
| Review outcome sign-off template | Blank template. No review outcome or sign-off recorded. | [Sign-off template](review-outcome-sign-off-template.md) |
| Slice 3 entry-gate closure checklist | Draft. No box is checked. This checklist approves no gate. | [Closure checklist](superpowers/reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md) |
| Slice 3 reviewer checklist | Draft for reviewer use. No decision recorded. This checklist approves no gate. | [Reviewer checklist](superpowers/reviews/2026-12-17-slice-3-reviewer-checklist.md) |
| Slice 3 review cover sheet | Draft entry page for reviewers. No review outcome or decision recorded. | [Review cover sheet](superpowers/reviews/2026-12-17-slice-3-review-cover-sheet.md) |
| Slice 3 reviewer messages draft | Draft messages for the legal reviewer, maintainer reviewer and Project Owner. No decision or approval recorded. | [Reviewer messages draft](slice-3-reviewer-messages-draft.md) |
| Slice 3 offline evidence bundle note | How to make, verify and share the offline bundle for commit `<bundle commit>`. No decision or approval recorded. | [Offline evidence bundle note](superpowers/reviews/2026-12-18-slice-3-offline-evidence-bundle.md) |
| Release workflow test-tag and settings evidence | Recorded 2026-12-22, updated 2026-12-25. Read-only GitHub API facts and observed CodeQL run failures recorded. No test tag, Release workflow run, release scan result, signing result or SBOM evidence. Release checks unverified. | [Release test-tag evidence](superpowers/reviews/2026-12-22-release-workflow-test-tag-evidence.md) |
| Proposed constitution review checklist | Draft for reviewer use. No review recorded. This checklist approves nothing. | [Constitution review checklist](superpowers/reviews/2026-12-17-proposed-constitution-review-checklist.md) |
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
| SQLCipher build spike report | Linux spike complete. Native macOS (ARM64 and x86_64) and Windows (x86_64) runs recorded in CI runs 51017968280 and 51053316458, including release builds. Clean-tree Syft SBOM check passed locally with Syft v1.57.2. The CI `sbom` job passed in run 51068294248 (job 157682001737). The Release workflow manual dry-run passed in run 52049558480 (publish job skipped); no release or SBOM is published yet. | [SQLCipher build spike report](superpowers/specs/2026-12-15-sqlcipher-build-spike-report.md) |
| Sync layer design note | Proposed draft for public review. Not approved. | [Sync design note](superpowers/specs/2026-12-17-sync-layer-design.md) |
| Sync layer public review request | Prepared. Not yet published. No approval recorded. | [Sync review request](superpowers/reviews/2026-12-17-sync-layer-public-review-request.md) |
| Open-source component decision note | Open discussion draft. No decision recorded. Seven components undecided. | [Open-source component decision note](superpowers/reviews/2026-12-17-open-source-component-decisions.md) |
| Open-source component public review request | Prepared. Not yet published. No decision or approval recorded. | [Open-source review request](superpowers/reviews/2026-12-17-open-source-component-public-review-request.md) |
| Encrypted local storage slice 3 plan | Plan only. Not approved. | [Slice 3 plan](superpowers/plans/2026-12-15-encrypted-local-storage-slice-3-plan.md) |
| Encrypted local storage slice 1 plan | Spike plan record. Linux spike complete. Stop conditions open. The plan records no approval. | [Slice 1 plan](superpowers/plans/2026-12-15-encrypted-local-storage-slice-1-plan.md) |
| Regional compliance layer design | Proposed design. Not implemented. Legal review not recorded. | [Compliance layer design](superpowers/specs/2026-12-15-compliance-layer-design.md) |

This index approves nothing and closes no gate. All open items stay open until
their source records hold real reviewer names, dates and decisions.
