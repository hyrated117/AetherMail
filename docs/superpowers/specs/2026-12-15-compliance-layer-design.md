# Regional Compliance Layer Design

Status: Proposed design. This note does not implement compliance features and
is not legal advice. Do not claim compliance with any law until the controls
exist, tests pass and qualified legal review is complete.

## Intent

Add a future regional compliance layer for the EU GDPR, UK GDPR, the Australian
Privacy Act 1988 and the California Consumer Privacy Act as amended by the CPRA
(CCPA). The layer must support data-subject rights, retention limits, consent
records, data residency rules and auditable access without weakening the
security boundaries.

## Goals

- Make privacy rules explicit and data-driven instead of scattered checks.
- Support local access, export, deletion, correction where local data allows
  it, retention and consent records.
- Keep every compliance operation under core control, policy and audit.
- Keep the CLI and future clients thin over the core API.
- Leave room for cloud features to enforce data residency later.
- Fail closed when a profile or data category is unknown.
- Avoid legal claims that the code cannot support.

## Non-goals

- No legal advice, legal text generator or automatic compliance certificate.
- No cloud compliance service, analytics or geolocation.
- No deletion of mail on a provider server unless the user explicitly asks for
  that separate action in the mail layer.
- No new cryptography, encrypted export format or backup system in this design.
- No AI, mail provider, plugin or client implementation.
- No promise of physical erasure from backups, snapshots, storage hardware or
  copies the user made.

## Constraints

- Follow Architecture Freeze v1.0. The next implementation stays inside
  `security`, `storage`, `core` and `cli`.
- Keep `cli` and core startup unwired for this design note. Wiring happens only
  in an approved implementation plan.
- No new `unsafe` code.
- Tests must not touch the real OS credential store.
- Secret values, tokens, message bodies and attachment contents must not appear
  in audit details or error messages.
- Policy and safe mode keep priority over every compliance setting.

## Approaches

1. **Cross-cutting module inside the existing crates (chosen).** `security`
   owns compliance types, profiles, consent contracts and audit action names.
   `storage` owns SQLite inventory, export queries, deletion, retention and
   consent records. `core` owns the guarded service that joins them. No frozen
   layer boundary changes, and clients still use only the core API.
2. **A new `compliance` workspace crate.** This gives one clear owner, but it
   changes the frozen repository layout and adds a dependency across layers.
   Defer it until the code is large enough to justify an approved architecture
   note.
3. **A separate cloud compliance service.** Reject it for the core product.
   Local-first storage is a privacy strength. A paid service around the
   open-source code could read encrypted or exported data later, but it must not
   become a dependency for local rights or trust.
4. **Policy flags only.** Reject it. A policy table can describe a rule, but it
   cannot provide inventory, export, deletion, retention or consent records.

## Design

### Ownership and flow

- `security` defines jurisdiction identifiers, versioned compliance profiles,
  data-category names, consent types and compliance audit actions. It does not
  read database files.
- `storage` implements account-scoped inventory, export queries, deletion,
  retention purge, consent records and future tombstones. It keeps existing
  sidecar permission checks and transactions.
- `core` exposes a `ComplianceService`. It checks policy, writes audit events,
  calls guarded storage operations and writes export files. Clients request an
  action; they do not decide if it is allowed.
- `cli` and future clients call only the core service. They do not open SQLite
  or read the OS credential store directly.

### Jurisdiction profiles

- Model explicit profiles for `eu`, `uk`, `au` and `us-ca`, plus an unset
  baseline. Do not infer location from IP addresses or system locale.
- The user or an organization chooses the profile. Store the choice locally and
  record each change in the audit log.
- The unset baseline uses conservative controls: export and deletion are
  available, telemetry and AI remain denied, and retention does not delete data
  until the user enables it. This is a product baseline, not a legal status.
- Each profile carries a version and data fields for supported rights, retention
  defaults or limits, consent purposes and residency requirements. No profile
  may weaken the security policy, audit or safe mode.
- Unknown profile names fail closed. A software update must not silently use an
  old consent for a new purpose or broaden processing.
- User-facing notices and statutory deadlines stay in reviewed text outside
  code. Add them only after legal review. Code records the notice version that
  the user accepted.

### Data inventory and subject scope

- Current categories: account identifiers and message fields in SQLite,
  including the FTS5 search index; local app settings when they exist; the JSON
  Lines audit log; and OS credential-store entries. Exports and backups are
  user-managed copies outside the app.
- Future categories must be registered before release: attachments, cached
  bodies, drafts, outbox, contacts, tombstones, consent records and AI context.
- The subject scope is one local account and its local data. It is not every
  sender or recipient in a mailbox. Remote mailbox data belongs to the mail
  provider and is handled by the provider.
- Add a storage schema inventory test in implementation. It must fail when a
  new personal-data table is not classified for export and deletion, or is not
  marked as non-personal.

### Access and export

- Export one account into a versioned JSON document. Include account metadata,
  messages and applicable settings, consent records and account-scoped audit
  events. Include the export format version and app version.
- Never include OS credentials, OAuth tokens, session secrets or internal file
  paths. Do not log message content or the full export path.
- Write to a temporary file and rename it only after success. Reject symbolic
  links. On Unix, create the final file with mode `0600`. Do not overwrite an
  existing file unless the user explicitly confirms.
- The export is plain text unless a future encrypted export option is added.
  Warn the user before writing it.

### Correction

- Correct editable local metadata through the core service.
- Mail content and mailbox state are authoritative at the provider. Tell the
  user to correct them at the provider. Do not pretend a local-only change
  corrected server data.

### Deletion

- Offer a dry run that shows counts by category. Destructive execution requires
  explicit confirmation.
- Delete data in one SQLite transaction per account where possible. Existing
  triggers keep the FTS5 index in step with deleted messages. Delete settings,
  consent records and future account data in the same scope.
- Delete the matching OS credential-store entry through `SecretStore` as a
  separate, idempotent step. SQLite and the OS store cannot commit together.
  Report partial failure and allow a safe retry. Do not report success until
  every step succeeds.
- Run SQLite checkpoint and vacuum work after deletion to reduce recoverable
  content in the local database. Say clearly that this is not proof of
  physical erasure from backups, snapshots, SSDs or user copies.
- Deleting local data must not delete mail on the provider. A future mail layer
  can offer a separate explicit "delete on server" action with its own policy
  check and audit trail.
- For synced accounts, record a local tombstone for purged or erased messages so
  the next sync does not download them again.

### Retention

- Retention is local and disabled by default until the user enables it. It must
  not surprise the user with automatic deletion.
- The first scope is messages older than a configured age, using the existing
  UTC `received_at` value. Future categories follow the same preview-and-confirm
  path.
- A retention run previews counts, purges only the selected account scope, adds
  tombstones and writes an audit event. It never deletes server mail or the
  audit log's record of the run.
- Audit log retention is a separate setting. No plugin can change retention.

### Consent records

- Store a local consent ledger with account or global scope, purpose, notice
  version, decision and UTC time. Purposes include future remote AI, local AI,
  telemetry and optional diagnostics.
- Policy and consent must both allow an action. Consent alone never overrides a
  deny decision. Withdrawal takes effect before the next action and is audited.
- New purposes and new notice versions need a new decision. Deleting an account
  deletes its consent records; deletion does not keep a secret copy.

### Data residency

- Today all app data is local on the device. The app does not claim that the
  device or a mail provider is in a chosen region.
- Future cloud features must declare their processing regions. The network
  boundary must check that metadata against the selected profile and deny when
  the region is unknown or not allowed.
- Before a user connects a mail or AI provider, show where data will be sent.
  A provider that stores data outside the selected region must be refused or
  clearly require an explicit choice allowed by the profile.
- No compliance layer can control where a third-party mail server stores mail.
  Keep that limit in user-facing text.

### Policy, audit and safe mode

- Add dedicated local-data capabilities for export and deletion in the
  implementation. Standard mode can allow them; safe mode denies them like
  every other capability. Do not overload `mail.sync` or `mail.send`.
- Plugins must never receive these capabilities. Clients cannot grant them.
- Audit actions should cover profile selection, export, deletion, retention and
  consent changes. Record outcomes and counts, not content, secrets or export
  paths. Follow the existing rule: if the audit write fails, the operation does
  not run or does not report completion.
- Add an optional structured account field to future audit records so export
  can select events for one account. Old records must still parse.
- Safe mode denies all capabilities. Local storage is not opened in safe mode,
  so export and deletion wait until the user restarts in standard mode.

### Versioning and compatibility

- Version the compliance profile data, consent notice and export format.
- Unknown or newer formats fail closed with a fixed error message.
- Keep profile changes and new personal-data categories behind migrations and
  tests so a future feature cannot silently bypass export or deletion.

## Testing plan

- Storage tests: account isolation for inventory, export and deletion; FTS5
  clearing after delete; transaction rollback on failure; retention cutoff
  boundaries; tombstone creation; schema inventory completeness.
- Security tests: profile lookup for every jurisdiction, unknown profile
  rejection, policy and safe-mode denial, fixed error messages without content.
- Core tests: audit failure blocks the action; export has the expected version
  and no secrets; symlink and overwrite rejection; dry run changes nothing;
  partial keyring failure stays visible; consent withdrawal blocks the next
  action.
- Use in-memory SQLite and the mock keyring store. Never touch the real OS
  credential store.
- Update `docs/security/controls.md` and the changelog only when each control is
  implemented and verified.

## Rollout slices (not started)

1. Add compliance types, baseline profile, inventory, account export, deletion
   and dry-run tests inside existing crates.
2. Add consent records, retention, tombstones and distinct policy capabilities
   after the mail and identity data model exists.
3. Add region-specific fields and reviewed notices after legal review.
4. Enforce residency at the future cloud boundary.
5. Add CLI commands as thin wrappers over the core service.

This design note starts none of these slices.
