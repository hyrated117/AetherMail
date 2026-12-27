# Slice 3 Decision-Ready Review Sheets

Status: **Draft review aid only. Not approved. This file records no decision and
closes no gate.**

Date: 2026-12-26

These sheets turn the open slice 3 gates into review-ready items. Each item
names one proposed accountable owner, any required co-signer, one recommended
answer, evidence links and a copy-ready sign-off line.

**The owner roles in this file are recommendations, not recorded decisions.**
No role or person is appointed by this file. The source records still control:
the [review status index](../../review-status.md), the
[slice 3 entry-gate closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md)
and the linked decision records. If this file and a source record disagree,
the source record controls.

Do not fill a sign-off line as an approval until a real reviewer has reviewed
the item. Follow [GOVERNANCE.md](../../../GOVERNANCE.md) and the
[review outcome guide](../../review-outcome-guide.md). Record reviewer name,
role or relevant basis, date, scope and commit, evidence link, outcome in the
reviewer's own words and any conditions. Copy the result into the source record
or a dated record linked from it. Do not change a status or checklist box
without that record.

## Fact check before sign-off

The licence packet was refreshed on 2026-12-27 from the current workspace
[`Cargo.lock`](../../../Cargo.lock). The packet inventories now match the
lockfile with 0 missing and 0 stale rows. The lockfile contains
`sqlcipher-src 420.0.0+sqlcipher-4.20.0-sqlite-3.54.1-libtomcrypt-1.18.2`,
`sqlite-wasm-rs 0.6.3`, `openssl-src 300.6.1+3.6.3` and
`openssl-sys 0.9.118`. The workspace [`Cargo.toml`](../../../Cargo.toml)
selects `bundled-sqlcipher-vendored-openssl`. Item E1 records the remaining
maintainer sign-off for the frozen baseline. This note records no decision.

## Summary

| ID | Item | Proposed accountable owner | Required co-signer | Recommended answer |
| --- | --- | --- | --- | --- |
| L1 | D1 licence policy for `sqlcipher-src` | Legal reviewer | Maintainer reviewer | Narrow exceptions for `sqlcipher-src` only; keep the global allow list. |
| L2 | D2 SQLite `blessing` notice | Legal reviewer | Maintainer reviewer | Include the proposed public-domain statement, or legal replacement wording. |
| L3 | D3 LibTomCrypt notice | Legal reviewer | Maintainer reviewer | Include the exact bundled-source text with the OpenSSL provider label. |
| L4 | D4 whole-binary notice set | Maintainer reviewer | Legal reviewer | Approve the proposed include and exclude rules for the refreshed release inventory. |
| L5 | D5 notice placement and final files | Maintainer reviewer | Legal reviewer | Approve the placement draft as written. |
| L6 | `rsqlite-vfs` missing licence file | Legal reviewer | None | Accept the declared MIT licence as the review basis and record the missing-file gap. |
| E1 | Lockfile drift and frozen baseline | Maintainer reviewer | None | Freeze one lockfile and refresh the packet before any sign-off. |
| O1 | OpenSSL provider review and section 8 | Maintainer reviewer | None | Approve with the listed confirmations and conditions, after E1. |
| C1 | `cipher_memory_security` | Maintainer reviewer | None | Keep it OFF with the written reason from the decision note. |
| N1 | Native macOS and Windows spike gate | Project Owner | Maintainer reviewer | Accept the recorded native runs, after E1, and update the report records. |
| A1 | Legal and maintainer reviewer roles | Project Owner | None | Appoint one named reviewer for each role in a dated record. |
| S1 | Slice 2 key contract merge sign-off | Project Owner | None | Sign only after a remote merge or base-branch link is recorded. |
| G1 | Slice 3 plan approval | Project Owner | None | Approve only after every entry-gate record exists. |

## Licence and notice decisions

### L1 — D1: licence policy for `sqlcipher-src`

- **Open question:** What answer does D1 need?
- **Proposed accountable owner:** Legal reviewer.
- **Required co-signer:** Maintainer reviewer.
- **Recommended answer:** Approve narrow exceptions for `sqlcipher-src` for
  `BSD-3-Clause`, `blessing` and `WTFPL`. Keep the global allow list unchanged.
  Confirm that existing OR-expressions need no new entry. Step 1 must confirm
  that `cargo deny` accepts the narrow scope. If it does not, stop and record a
  new legal and maintainer decision before using global entries. Resolve E1
  before final sign-off.
- **Evidence:** [D1–D5 decision note](2026-12-16-slice-3-licence-notice-decisions.md),
  [licence packet](2026-12-15-slice-3-licence-notice-review/README.md),
  [D1 narrow-exception dry run](2026-12-15-slice-3-licence-notice-review/evidence/d1-narrow-exception-dry-run.md),
  [SQLCipher spike report](../specs/2026-12-15-sqlcipher-build-spike-report.md),
  [closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md) and
  [slice 3 plan](../plans/2026-12-15-encrypted-local-storage-slice-3-plan.md).
- **Copy-ready sign-off line:**

```text
D1 sign-off — Legal reviewer: <name>, Maintainer reviewer: <name>, Date: <YYYY-MM-DD>, Scope: D1 licence policy for sqlcipher-src at the frozen lockfile commit <sha>, Decision: approve narrow exceptions for sqlcipher-src for BSD-3-Clause, blessing and WTFPL; keep the global allow list unchanged; existing OR-expressions need no new entry; Step 1 must confirm cargo deny accepts this scope or stop for a new decision; Evidence: <review record link>, Outcome: <reviewers' own words>, Conditions: <text or none>.
```

### L2 — D2: SQLite `blessing` notice

- **Open question:** What answer does D2 need?
- **Proposed accountable owner:** Legal reviewer.
- **Required co-signer:** Maintainer reviewer.
- **Recommended answer:** Include the proposed SQLite public-domain statement
  in the new-components notice draft unchanged, unless legal supplies
  replacement wording. If legal chooses omission, record the written reason.
  The archive has no separate `blessing` file.
- **Evidence:** [D1–D5 decision note](2026-12-16-slice-3-licence-notice-decisions.md),
  [licence packet findings](2026-12-15-slice-3-licence-notice-review/README.md),
  [new-components notice draft](2026-12-15-slice-3-licence-notice-review/notice-drafts/THIRD_PARTY_NOTICES.new-components.draft.md),
  [sqlcipher-src README evidence](2026-12-15-slice-3-licence-notice-review/evidence/sqlcipher-src-README.md)
  and [closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md).
- **Copy-ready sign-off line:**

```text
D2 sign-off — Legal reviewer: <name>, Maintainer reviewer: <name>, Date: <YYYY-MM-DD>, Scope: D2 SQLite blessing notice at the frozen lockfile commit <sha>, Decision: include the proposed SQLite public-domain statement from the new-components draft unchanged (or replacement wording: <exact wording or none>; or omit with written reason: <reason>); Evidence: <review record link>, Outcome: <reviewers' own words>, Conditions: <text or none>.
```

### L3 — D3: LibTomCrypt notice

- **Open question:** What answer does D3 need?
- **Proposed accountable owner:** Legal reviewer.
- **Required co-signer:** Maintainer reviewer.
- **Recommended answer:** Include the exact
  `sqlcipher/LICENSE-libtomcrypt` text in `THIRD_PARTY_NOTICES.md`. Label it as
  bundled source, not the selected runtime provider. OpenSSL remains the
  runtime provider. If legal chooses omission, record the written reason.
- **Evidence:** [D1–D5 decision note](2026-12-16-slice-3-licence-notice-decisions.md),
  [licence packet](2026-12-15-slice-3-licence-notice-review/README.md),
  [exact LibTomCrypt licence text](2026-12-15-slice-3-licence-notice-review/licence-files/release/sqlcipher-src-420.0.0+sqlcipher-4.20.0-sqlite-3.54.1-libtomcrypt-1.18.2/sqlcipher/LICENSE-libtomcrypt),
  [OpenSSL provider review](2026-12-15-openssl-provider-review.md) and
  [closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md).
- **Copy-ready sign-off line:**

```text
D3 sign-off — Legal reviewer: <name>, Maintainer reviewer: <name>, Date: <YYYY-MM-DD>, Scope: D3 LibTomCrypt notice at the frozen lockfile commit <sha>, Decision: include the exact sqlcipher/LICENSE-libtomcrypt text in THIRD_PARTY_NOTICES.md with a label that it is bundled source and not the selected runtime provider (OpenSSL) (or omit with written reason: <reason>); Evidence: <review record link>, Outcome: <reviewers' own words>, Conditions: <text or none>.
```

### L4 — D4: whole-binary notice set

- **Open question:** What answer does D4 need, including the lockfile-only
  packages and the Perl build helper?
- **Proposed accountable owner:** Maintainer reviewer.
- **Required co-signer:** Legal reviewer.
- **Recommended answer:** Approve the existing scope rule using the
  refreshed inventory for the current release lockfile: include every release
  component in the x86 binary notice file, including existing dependencies;
  record a written treatment for components with no licence file, including
  `bitcoin_hashes`; exclude the 102 lockfile-only packages and the
  `openssl-src` Perl `Text-Template` build helper with written reasons. Keep
  all excluded items in the packet and SBOM record. Record that `rsqlite-vfs`
  and the other packages with no licence file must be reviewed before any
  release that ships them. These exclusions hold only while every shipped
  target excludes them.
- **Evidence:** [D1–D5 decision note](2026-12-16-slice-3-licence-notice-decisions.md),
  [whole-binary notice index draft](2026-12-15-slice-3-licence-notice-review/notice-drafts/THIRD_PARTY_NOTICES.whole-binary-index.draft.md),
  [release crate inventory](2026-12-15-slice-3-licence-notice-review/inventory/release-crates.md),
  [lockfile-only crate inventory](2026-12-15-slice-3-licence-notice-review/inventory/lockfile-only-crates.md),
  [rsqlite-vfs gap evidence](2026-12-15-slice-3-licence-notice-review/evidence/rsqlite-vfs-licence-gap.md),
  [licence packet](2026-12-15-slice-3-licence-notice-review/README.md) and
  [closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md).
- **Copy-ready sign-off line:**

```text
D4 sign-off — Maintainer reviewer: <name>, Legal reviewer: <name>, Date: <YYYY-MM-DD>, Scope: D4 whole-binary notice set for the refreshed release lockfile at commit <sha>, Decision: include every x86 release component in the refreshed inventory (273 components in the current packet) in THIRD_PARTY_NOTICES.md, including existing dependencies; record a written treatment for components with no licence file, including bitcoin_hashes; exclude the 102 lockfile-only packages and the openssl-src Perl Text-Template build helper with written reasons; keep excluded items in the packet and SBOM; record that rsqlite-vfs and the other packages with no licence file must be reviewed before any release ships them; exclusions hold only while shipped targets exclude the items; Evidence: <review record link>, Outcome: <reviewers' own words>, Conditions: <text or none>.
```

### L5 — D5: notice placement and final files

- **Open question:** What answer does D5 need?
- **Proposed accountable owner:** Maintainer reviewer.
- **Required co-signer:** Legal reviewer.
- **Recommended answer:** Approve the placement draft as written after L1–L4
  and the D4 decisions are recorded: create root `THIRD_PARTY_NOTICES.md` from
  the approved exact texts, add the pointer to `NOTICE` with the existing
  trademark text kept, link it from `README.md`, `storage/README.md`,
  `docs/security/controls.md` and release notes, and attach `LICENSE`, `NOTICE`
  and `THIRD_PARTY_NOTICES.md` to release assets and source archives.
- **Evidence:** [D1–D5 decision note](2026-12-16-slice-3-licence-notice-decisions.md),
  [placement draft](2026-12-15-slice-3-licence-notice-review/notice-drafts/placement.draft.md),
  [NOTICE pointer draft](2026-12-15-slice-3-licence-notice-review/notice-drafts/NOTICE.pointer.draft.txt),
  [licence packet](2026-12-15-slice-3-licence-notice-review/README.md) and
  [closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md).
- **Copy-ready sign-off line:**

```text
D5 sign-off — Maintainer reviewer: <name>, Legal reviewer: <name>, Date: <YYYY-MM-DD>, Scope: D5 notice placement at commit <sha>, Decision: approve the placement plan as written: create root THIRD_PARTY_NOTICES.md from the approved exact texts; add the pointer to NOTICE and keep the existing trademark text; link from README.md, storage/README.md, docs/security/controls.md and release notes; attach LICENSE, NOTICE and THIRD_PARTY_NOTICES.md to release assets and source archives (or approved changes: <text>); Evidence: <review record link>, Outcome: <reviewers' own words>, Conditions: <text or none>.
```

### L6 — `rsqlite-vfs` missing licence file

- **Open question:** Does the upstream MIT licence cover the `rsqlite-vfs`
  crate archive when the archive has no `LICENSE` file?
- **Proposed accountable owner:** Legal reviewer.
- **Required co-signer:** None.
- **Recommended answer:** Treat the MIT licence declared in the crate metadata
  as the licence for review, and record the missing `LICENSE` file as a
  documented evidence gap. Keep `rsqlite-vfs` in the packet and SBOM record.
  Keep it out of the x86 binary notice set under L4. Do not ship it in any
  release until a separate notice decision with usable licence text is
  recorded.
- **Evidence:** [rsqlite-vfs licence gap evidence](2026-12-15-slice-3-licence-notice-review/evidence/rsqlite-vfs-licence-gap.md),
  [lockfile-only crate inventory](2026-12-15-slice-3-licence-notice-review/inventory/lockfile-only-crates.md),
  [licence packet facts](2026-12-15-slice-3-licence-notice-review/README.md),
  [D1–D5 decision note](2026-12-16-slice-3-licence-notice-decisions.md) and
  [closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md).
- **Copy-ready sign-off line:**

```text
rsqlite-vfs licence sign-off — Legal reviewer: <name>, Date: <YYYY-MM-DD>, Scope: rsqlite-vfs 0.2.0 crate archive gap at commit <sha>, Decision: accept the declared MIT licence as the review basis; record that the crate archive has no LICENSE file; keep rsqlite-vfs in the packet and SBOM with this gap; keep it out of the x86 binary notice set under D4; do not ship it in any release until a separate notice decision records usable licence text; Evidence: <review record link>, Outcome: <reviewer's own words>, Conditions: <text or none>.
```

## Evidence baseline and gate decisions

### E1 — Lockfile drift and frozen baseline

- **Open question:** How should we handle lockfile drift between the packet
  and a fresh fetch?
- **Proposed accountable owner:** Maintainer reviewer.
- **Required co-signer:** None.
- **Recommended answer:** Do not sign the licence packet, provider review or
  D1–D5 against mismatched versions. Freeze the exact reviewed commit and
  refresh the packet inventories and notice candidates from its `Cargo.lock`.
  Rerun the checks that version changes require, including `cargo deny`, SBOM
  and affected native checks. Send any changed licence terms back to the legal
  reviewer. On 2026-12-27 the packet inventories, licence files and notice
  candidates were refreshed from the workspace `Cargo.lock` with 0 missing and
  0 stale rows. Maintainer sign-off for the frozen baseline remains open. The
  refreshed packet still needs review before L4, O1 and N1 sign-off.
- **Evidence:** [review status index](../../review-status.md),
  [licence packet](2026-12-15-slice-3-licence-notice-review/README.md),
  [lockfile refresh record](2026-12-15-slice-3-licence-notice-review/evidence/lockfile-refresh-2026-12-27.md),
  [D1 narrow-exception dry run](2026-12-15-slice-3-licence-notice-review/evidence/d1-narrow-exception-dry-run.md),
  [lockfile-only crate inventory](2026-12-15-slice-3-licence-notice-review/inventory/lockfile-only-crates.md),
  [workspace `Cargo.lock`](../../../Cargo.lock),
  [workspace `Cargo.toml`](../../../Cargo.toml) and the
  [slice 3 plan](../plans/2026-12-15-encrypted-local-storage-slice-3-plan.md).
- **Copy-ready sign-off line:**

```text
Lockfile baseline sign-off — Maintainer reviewer: <name>, Date: <YYYY-MM-DD>, Scope: frozen review baseline at commit <sha> with sqlcipher-src <version>, openssl-src <version>, sqlite-wasm-rs <version>, Decision: accept this frozen lockfile as the sole baseline for the refreshed licence packet, notice set, provider review and affected native checks; no older packet snapshot or unlocked fetch may be used for sign-off; Evidence: <packet diff and check links>, Outcome: <reviewer's own words>, Conditions: <text or none>.
```

### O1 — OpenSSL provider review and section 8 approval

- **Open questions covered:** What steps close the OpenSSL provider review
  gate? Who can answer section 8, the maintainer approval block?
- **Proposed accountable owner:** Maintainer reviewer.
- **Required co-signer:** None. The review confirms that D1–D5 stay separate.
- **Recommended answer:** A maintainer reviewer answers section 8. Approve
  with the listed conditions after E1 updates the review to the frozen
  provider versions. Confirm the build uses
  `bundled-sqlcipher-vendored-openssl`, `openssl-src 300.6.1+3.6.3` and
  OpenSSL 3.6.3, with no system OpenSSL library and no `sqlcipher`
  system-library feature. Confirm runtime provider `openssl`, not LibTomCrypt.
  Accept the licence and notice terms as facts subject to D1–D5. Confirm this
  review does not approve D1–D5. Approve the update rules in section 5, accept
  the build tool requirements in section 6, keep native runs as a separate
  gate, and sign section 8 with name, date, scope, evidence and outcome.
- **Evidence:** [OpenSSL provider review](2026-12-15-openssl-provider-review.md),
  [closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md),
  [slice 3 plan](../plans/2026-12-15-encrypted-local-storage-slice-3-plan.md)
  and [SQLCipher spike report](../specs/2026-12-15-sqlcipher-build-spike-report.md).
- **Copy-ready sign-off line:**

```text
OpenSSL provider approval — Maintainer reviewer: <name>, Date: <YYYY-MM-DD>, Scope: OpenSSL provider review at commit <sha> with frozen lockfile commit <sha>, Decision: approve with conditions (or approve / reject: <choice>); confirm bundled-sqlcipher-vendored-openssl, openssl-src 300.6.1+3.6.3, OpenSSL 3.6.3, no system OpenSSL library and no sqlcipher system-library feature: yes/no; confirm runtime provider openssl and not LibTomCrypt: yes/no; accept licence and notice terms as facts subject to separate D1–D5 decisions: yes/no; confirm this review does not approve D1–D5: yes/no; approve update rules in section 5: yes/no; accept build tool requirements in section 6: yes/no; keep native runs as a separate gate: yes/no; Evidence: <review record link>, Outcome: <reviewer's own words>, Conditions or changes: <text or none>.
```

### C1 — `cipher_memory_security` decision

- **Open question:** What is the `cipher_memory_security` decision, ON or OFF?
- **Proposed accountable owner:** Maintainer reviewer.
- **Required co-signer:** None.
- **Recommended answer:** Keep `cipher_memory_security` **OFF** for slice 3
  and record the written reason from the decision note. No native benchmark or
  lock-limit result exists for ON. Revisit only after measured native Linux,
  macOS and Windows benchmarks and a new decision.
- **Evidence:** [`cipher_memory_security` decision note](2026-12-16-cipher-memory-security-decision.md),
  [closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md),
  [OpenSSL provider review](2026-12-15-openssl-provider-review.md) and
  [slice 3 plan](../plans/2026-12-15-encrypted-local-storage-slice-3-plan.md).
- **Copy-ready sign-off line:**

```text
cipher_memory_security sign-off — Maintainer reviewer: <name>, Date: <YYYY-MM-DD>, Scope: cipher_memory_security entry-gate decision at commit <sha>, Decision: OFF (keep the SQLCipher default); Written reason: Slice 3 provides encryption at rest. SQLCipher already protects its internal cryptographic allocations, and the Rust key buffers are cleared. Enabling the extended option adds a cost to every SQLite allocation, depends on operating-system lock limits, and affects the whole process for its lifetime. The project has no performance measurement for mail and FTS5 workloads yet. Slice 3 should document the remaining memory and swap limits. Revisit this setting only after measured native Linux, macOS and Windows benchmarks and a new decision.; Evidence: <review record link and link from provider review or entry-gate record>, Outcome: <reviewer's own words>, Conditions: <text or none>.
```

### N1 — Native macOS and Windows spike gate

- **Open questions covered:** Who can run the native macOS and Windows spikes
  on real native machines? What reviewer sign-off closes the native spike
  gate?
- **Proposed accountable owner:** Project Owner.
- **Required co-signer:** Maintainer reviewer.
- **Recommended answer:** The Project Owner or a maintainer reviewer with
  access to native GitHub runners can run the spikes. Runs are already
  recorded, so no new run is needed once E1 freezes provider versions that
  match the runs. Accept the recorded evidence for macOS ARM64, macOS x86_64
  and Windows x86_64 in CI runs 51017968280 and 51053316458, confirm the spike
  report matrix and stop-condition wording are updated, and record the gate
  sign-off. A changed provider or lockfile needs a new native run.
- **Evidence:** [native spike runbook](2026-12-16-native-macos-windows-spike-runbook.md),
  [SQLCipher spike report](../specs/2026-12-15-sqlcipher-build-spike-report.md),
  [closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md),
  [CI run 51017968280](https://github.com/hyrated117/AetherMail/actions/runs/51017968280)
  and [CI run 51053316458](https://github.com/hyrated117/AetherMail/actions/runs/51053316458).
- **Copy-ready sign-off line:**

```text
Native spike gate sign-off — Project Owner: <name>, Maintainer reviewer: <name>, Date: <YYYY-MM-DD>, Scope: native macOS (ARM64 and x86_64) and Windows x86_64 spike gate with frozen provider baseline from E1, Decision: accept CI runs 51017968280 and 51053316458 as the native evidence for build, tests, credential-store checks and release builds; confirm the spike report matrix and stop-condition wording are updated; no new native run is required while the frozen provider matches those runs; a changed provider or lockfile needs a new native run; Evidence: <run links and report update link>, Outcome: <reviewers' own words>, Conditions: <text or none>.
```

### A1 — Legal and maintainer reviewer roles

- **Open question:** Who is the legal reviewer and who is the maintainer
  reviewer for the open slice 3 questions?
- **Proposed accountable owner:** Project Owner.
- **Required co-signer:** None.
- **Recommended answer:** Appoint one named legal reviewer and one named
  maintainer reviewer in a dated record. Link the appointment from the review
  status index and closure checklist. Use those reviewers for D1–D5, the
  OpenSSL provider review, the memory decision, the native gate and the slice 2
  sign-off. Until then these roles are unfilled and the gates stay open.
- **Evidence:** [review status index](../../review-status.md),
  [closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md),
  [GOVERNANCE.md](../../../GOVERNANCE.md),
  [review outcome guide](../../review-outcome-guide.md) and
  [sign-off template](../../review-outcome-sign-off-template.md).
- **Copy-ready sign-off line:**

```text
Reviewer appointment — Project Owner: <name>, Date: <YYYY-MM-DD>, Scope: reviewer roles for the open slice 3 gates, Legal reviewer: <name and relevant qualification or basis>, Maintainer reviewer: <name>, Evidence: <appointment record link>, Notes or conditions: <text or none>.
```

### S1 — Slice 2 key contract merge sign-off

- **Open question:** Which role can give the slice 2 key contract merge
  sign-off?
- **Proposed accountable owner:** Project Owner.
- **Required co-signer:** None.
- **Recommended answer:** The Project Owner is the recorded deciding role.
  Sign only after a remote merge or remote base-branch record exists for
  slice 2 commit `4a2139f`. The current record shows a local merge commit
  `528cd3a` on `freebuff-base` and no remote merge, review, test or CI result.
  Record the merge commit or pull request link and confirm the base branch
  contains `4a2139f`. Update the closure checklist boxes only after that
  record exists.
- **Evidence:** [closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md),
  [review status index](../../review-status.md),
  [slice 2 plan](../plans/2026-12-15-encrypted-local-storage-slice-2-plan.md)
  and [GOVERNANCE.md](../../../GOVERNANCE.md).
- **Copy-ready sign-off line:**

```text
Slice 2 merge sign-off — Project Owner: <name>, Date: <YYYY-MM-DD>, Scope: slice 2 key contract commit 4a2139f, Decision: confirm slice 2 is merged into the recorded base branch and accept the merge evidence; Base branch: <branch>, Merge commit or pull request link: <remote link>, Contains 4a2139f: yes/no, Evidence: <remote link and checks>, Outcome: <reviewer's own words>, Conditions: <text or none>.
```

### G1 — Slice 3 plan approval

- **Open question:** When can the Project Owner approve the revised slice 3
  plan? This is not an entry gate.
- **Proposed accountable owner:** Project Owner.
- **Required co-signer:** None.
- **Recommended answer:** Do not approve the plan yet. Approve only after every
  slice 3 entry gate has a signed record under the source records and the plan
  matches the reviewed lockfile and implementation state. Record the approval
  in the plan status or a dated record linked from it. Keep the plan status
  "Not approved" until then.
- **Evidence:** [slice 3 plan](../plans/2026-12-15-encrypted-local-storage-slice-3-plan.md),
  [closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md),
  [review status index](../../review-status.md) and
  [GOVERNANCE.md](../../../GOVERNANCE.md).
- **Copy-ready sign-off line:**

```text
Slice 3 plan approval — Project Owner: <name>, Date: <YYYY-MM-DD>, Scope: revised slice 3 plan at commit <sha> after every entry-gate record exists, Decision: approve the revised slice 3 plan; Entry-gate evidence index: <link>, Conditions: <text or none>.
```

## Recording rules

- These sign-off lines are templates. A line pasted below with placeholders
  still filled records nothing.
- Copy a completed sign-off into the source approval block or a dated record
  linked from the source record.
- Update the source status only after the reviewer name, role, date, scope,
  evidence and outcome are recorded.
- Do not use this sheet to check closure checklist boxes, approve a gate or
  change any plan status.
