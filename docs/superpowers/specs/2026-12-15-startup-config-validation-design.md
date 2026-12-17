# Startup Config Validation Design

Status: Implemented design record, foundation scope. Startup rejects an
explicit empty `AppConfig.data_dir` before policy, audit or storage. The policy
is built in and there is no config file loader yet.

## Intent

Validate startup configuration before the application builds policy or opens
local files. This is the first Core and Security slice. It adds one guard
without adding a config file format or future startup scaffolding.

## Goals

- Reject an explicit empty `AppConfig.data_dir` before policy, audit or storage
  startup.
- Return a clear `StartupError::Config` error.
- Keep the startup order clear: validate config, resolve the data directory,
  set policy, open audit, then open storage when policy allows.
- Keep CLI behavior and storage guard behavior unchanged.

## Non-goals

- No config file format, parser or new config fields.
- No secret-store backend, database integrity check, keymap validation, prompt
  firewall, mail sync or UI startup.
- No change to the audit-before-storage order. Audit opens before storage so
  storage failures can be recorded. Missing stages are not added as empty
  placeholders.

## Constraints

- No new dependencies.
- No unsafe code.
- Validation must not create files or directories.
- Existing `AETHERMAIL_DATA_DIR` handling stays: empty values are ignored.

## Approaches

1. Validate the existing in-memory config in core (chosen). This is small and
   local, and it adds no new format.
2. Add a config file loader now. This adds a format, parser and migration work
   before the config needs are known. Rejected under the design freeze.
3. Validate in the CLI. Rejected because core must own startup rules for every
   client.

## Design

- Add `StartupError::Config(&'static str)`.
- Add a private core helper that checks `AppConfig.data_dir` when it is set and
  returns the config error when the path is empty.
- Call the helper at the start of `App::start`, before resolving the data
  directory, building policy or opening audit.
- Keep later startup steps unchanged.
- Document the startup order and why audit stays before storage.
- Add a core test with `data_dir: Some(PathBuf::new())` that checks the config
  error and its message.
