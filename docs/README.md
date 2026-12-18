# Documentation

- [Architecture](architecture.md): shared Rust core strategy, crate boundaries and future platform targets.
- [Architecture overview](architecture/overview.md): frozen layers, repository layout and startup order.
- [Threat model](threat-model.md): Phase 1 threats, current controls and gaps.
- [Roadmap](roadmap.md): Phase 1 summary and next priorities.
- [ADR-001 Foundation](adr/ADR-001-foundation.md): workspace and shared-core decision.
- [Security controls](security/controls.md): what is implemented, what is only an interface, and what is still planned.
- [Project constitution](../CONSTITUTION.md): proposed mission, safety gates, open-source limits and review rules.
- [Documentation map and status words](documentation-map.md): where to find each document and what the status words mean.
- [Public review publication runbook](public-review-publication-runbook.md): how to publish the two prepared public review requests, where answers go and how to record a real outcome.
- [Review status index](review-status.md): links to every open gate, review record and draft note.
- [CI and repository settings checklist](ci-and-repository-settings-checklist.md): pending CI checks, repository settings and release requirements. All items are not verified.
- [Pre-release verification checklist](pre-release-verification-checklist.md): signed artifacts, checksums, SBOM, notices, security scan and release approval. All items are not verified.

The README is the quick start. Control status in `docs/security/controls.md` is the source of truth. If a control is not marked as implemented there, do not claim it.
