# ADR-001: Rust Shared Core and Phase 1 Foundation

- Status: Accepted for Phase 1 implementation
- Date: 2026-12-18
- Scope: AetherMail AI foundation

## Context

AetherMail AI needs one security boundary and shared behaviour across future terminal, desktop, mobile and web clients. Clients must not reimplement policy, audit, permissions or domain rules. The repository already contained a Rust foundation with policy, audit and local SQLite storage; Phase 1 extends it without discarding that work.

## Decision

1. Use a Rust Cargo workspace with edition 2024, resolver 2, stable toolchain and `unsafe_code = "forbid"`.
2. Organize crates under `crates/`: `app`, `core`, `security`, `keymap`, `ui`, `storage`, `mail`, `ai` and `localization`.
3. Keep the shared Rust core authoritative for domain models, reducer, configuration, policy, permissions, audit and keymap validation.
4. Use explicit permission APIs and secure defaults. Denied actions return errors. Safe mode forces factory defaults and denies every capability.
5. Keep Phase 1 free of network services and real account access. Use deterministic `.invalid` mock mail data.
6. Provide interfaces for later AI, prompt firewall, attachment policy, secret storage and platform clients, without claiming they are complete.
7. Use Apache-2.0 with DCO sign-off and no CLA.
8. Commit `Cargo.lock` for reproducible builds.

## Consequences

- Future clients can share the core logic and tests.
- Storage remains accessible only through the core guard, enforced by a workspace test.
- No real mail data is allowed until encrypted storage is implemented and verified.
- Some features are interfaces or scaffolds only. Documentation must say so and must not claim production readiness.
- CI checks formatting, clippy, tests and build. Additional security gates stay documented and are enabled only when configured and tested.
