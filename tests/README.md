# Cross-Layer Tests

Current unit and integration tests live with their crates under `crates/`:

- `crates/core/tests/` checks the storage dependency boundary.
- `crates/security/tests/` checks the storage key contract.
- `crates/storage/tests/` checks SQLite storage, migrations and permissions.
- `crates/app/tests/` checks CLI behaviour end to end.

Top-level cross-layer tests can be added here as mail, sync, UI and AI layers grow. Phase 1 does not add a top-level Cargo package.
