# Undecided Open-Source Components — Proposed Decision Note

Status: **Open — discussion draft only. No decision is recorded. No component
is closed or paid-only.**

Date: 2026-12-17

The [roadmap](../../../ROADMAP.md) and the
[proposed constitution](../../../CONSTITUTION.md) list seven components as
undecided: `storage/`, `mail/`, `sync/`, `ai/`, `sdk/`, `mobile/` and `web/`.
This note lists the trade-offs and open questions for a public decision under
[GOVERNANCE.md](../../../GOVERNANCE.md). It records no decision and changes no
licence, file, architecture or gate. The prepared
[public review request](2026-12-17-open-source-component-public-review-request.md)
is not yet published.

## Current facts

- All code currently in the repository is licensed under Apache-2.0.
- The proposed open components are Core, CLI, Desktop, Search, Security and
  Localization. This note does not change that list.
- `storage/` contains Apache-2.0 code. `mail/`, `ai/`, `sdk/`, `mobile/` and
  `web/` contain only placeholder README files. No `sync/` folder exists, and
  the [sync design note](../specs/2026-12-17-sync-layer-design.md) is still a
  proposed draft for public review.
- The project uses DCO 1.1 and no CLA. Contributors keep copyright and license
  their contributions under Apache-2.0. The project cannot relicense existing
  contributions under other terms without permission from the relevant
  copyright holders.
- A component already open under Apache-2.0 stays open for existing code
  unless the rights holders agree otherwise.
- Paid services and an open core may exist around the open code. They must
  not remove the rights Apache-2.0 gives users.
- The slice 3 entry gates stay open except the design amendment gate, which
  the [closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md)
  records as closed. This note does not approve a gate.

## Cross-cutting trade-offs

### Keep a component open under Apache-2.0

Benefits:

- Users keep the Apache-2.0 rights: use, modify, fork, distribute, sell
  services and build commercial products.
- The code stays open to audit and review, which matters for a security and
  trust product.
- Outside contributors can fix bugs, add provider support and take part in
  design. DCO contributions fit this model with no CLA.
- Provider-neutral rules and thin clients are easier to trust when the code is
  public.

Costs and limits:

- Direct licence revenue is not available for open code. Funding must come from
  paid services, support, hosting, sponsorships or other work around the open
  code.
- Maintainers must review a wider public contribution stream and keep quality
  and security gates strong.
- A future licence change is not possible for existing contributions without
  permission from the copyright holders.

### Keep a future component closed, paid-only or under other terms

Benefits:

- The project could sell licences or subscriptions for that component.
- The project could control commercial features and release timing.

Costs and limits:

- Users lose the Apache-2.0 rights for that component.
- Existing Apache-2.0 code cannot be moved under other terms without the
  copyright holders' agreement. A decision to close a component applies only
  to new code that is not yet contributed under Apache-2.0.
- Closed code is harder to audit. This can weaken trust in security-critical
  paths such as credentials, encryption, sync and AI data handling.
- Closed components need a clear interface with the open core. They must not
  bypass policy, audit, safe mode, encryption or provider-neutral rules.
- Packaging, testing, security review, support and licence compatibility with
  Apache-2.0 code add cost and complexity.
- The "open-source email platform" mission and public roadmap are harder to
  defend when user-facing parts are closed.
- A dual-licence model usually needs a CLA or copyright permission. The
  project has no CLA at launch. Licensing new code under other terms needs
  permission from its copyright holders.

### Other possible models

- **Open code plus paid services.** The code stays open, and the project sells
  hosting, support, backup, relay or managed services. This keeps the code
  rights clear, but needs service cost, privacy and data-handling reviews.
- **Separate optional component.** A new optional component, plugin or add-on
  could have different terms if it stays outside the open core and cannot
  bypass core rules. This needs an approved boundary design before code.
- **Source-available licence.** Code may be visible under restrictive terms.
  It is not open source under Apache-2.0 and does not give users the same
  rights. Do not describe it as open source.

## Component trade-offs and questions

### `storage/`

Current state: Apache-2.0 Rust crate for encrypted local SQLite storage with
SQLCipher, migrations, search, account scoping, explicit plaintext migration
and CLI key backup, recovery and rotation. The database key is held in the OS
credential store.

Trade-offs:

- Open storage lets users inspect the data format, audit the encryption
  implementation and keep control of local data. `core` depends on it, so
  closing the existing crate would leave the open core unable to build from
  open source alone.
- A separate closed storage feature or paid backup service could fund work,
  but it adds an interface boundary and needs a separate security review.
- Storage holds encrypted local mail data. Closed code would make that
  control harder to verify.

Questions:

- Should `storage/` stay Apache-2.0 because `core` depends on it and it holds
  local mail data?
- Can any paid storage feature live in a separate optional component without
  changing the open crate?
- Does the decision need to wait until the open slice 3 licence and notice
  decisions are settled?

### `mail/`

Current state: placeholder README only. Planned code covers IMAP, SMTP,
Gmail, Microsoft 365 and OAuth2 with PKCE and the native secret store.

Trade-offs:

- Open adapters let the community add providers and review token handling.
  They also fit the provider-neutral rule that no provider gets a shortcut
  around the core.
- Closed or paid connectors could support commercial providers, but users
  cannot audit how their credentials and mail are handled. Each closed
  connector also needs a clear interface to the open core and the same
  policy, audit and safe-mode checks.
- Provider app registration, API terms and support costs apply even when the
  adapter code is open.

Questions:

- Should every mail adapter be open under Apache-2.0?
- Can third parties ship extra adapters without closing the core or skipping
  policy, audit and capability checks?
- How should provider app credentials and OAuth settings be handled without
  putting secrets in the repository?
- Would a paid service mean hosted mail relay or support, while the adapter
  code stays open?

### `sync/`

Current state: no folder exists. The sync layer design note is a proposed
draft for public review and needs an architecture decision before any code.

Trade-offs:

- Sync rules for queues, retries, conflicts and uncertain sends are
  safety-critical. Open code allows users and reviewers to check that no mail
  is lost, duplicated or overwritten.
- The `sync/` layer must sit with the core, storage, security and mail
  layers. Core and security are proposed open. Storage and mail are still
  undecided. Closing `sync/` would add a mixed-licence boundary and could make
  forks harder to build.
- Any code added later starts with the licence chosen at that time, so this
  decision should be recorded before the first contribution. Existing open
  code stays open.
- A paid hosted relay, push or backup service could fund work while the sync
  engine stays open.

Questions:

- Should the proposed `sync/` layer be Apache-2.0 if the architecture change
  is approved?
- Should any paid sync feature be a hosted service with open client code, not
  closed sync logic?
- How does this decision interact with the public review of the sync design
  note?
- What keeps provider adapters or future closed add-ons from bypassing the
  sync rules and core checks?

### `ai/`

Current state: placeholder README only. No AI code exists. The prompt
firewall, output validation, user consent, policy checks and audit events must
exist and pass tests before any AI feature or provider adapter is added. AI
stays denied by default.

Trade-offs:

- Open safety controls and local model adapters help users audit privacy and
  consent behaviour. Open remote adapters also fit provider neutrality.
- Vendor AI SDKs, model weights and hosted endpoints have their own terms and
  costs. They may not be Apache-2.0 even when the client code is open.
- A closed adapter or paid AI service could raise revenue, but it must still
  pass core policy, audit, consent and safe-mode checks. Hiding that path
  makes trust and review harder.
- Local inference may need extra model files and resources with separate
  licence terms.

Questions:

- Should the prompt firewall, output validation and consent controls always
  be open?
- Should all local and remote AI adapters be Apache-2.0?
- May the project offer a paid hosted AI service while client code and
  contracts stay open?
- How should model, runtime and vendor SDK licences be reviewed before they
  are added?
- How will the project prove that no adapter bypasses consent, policy, audit
  or the deny-by-default rule?

### `sdk/`

Current state: placeholder README only. The SDK is planned to hold
capability-scoped interfaces for future clients and plugins. There is no
plugin loader and no published SDK.

Trade-offs:

- An open SDK helps third-party clients and plugins, supports thin clients and
  makes the capability boundary public for review.
- A closed commercial SDK could be sold, but it can also block an extension
  ecosystem and hide how callers reach core checks. It needs a clear public
  contract even if some helper code is closed.
- The plugin model needs deny-by-default permissions and immutable security
  shortcuts. The SDK must not create a private path around those rules.

Questions:

- Should `sdk/` code and interface definitions be open under Apache-2.0?
- If some commercial SDK tooling is closed, can the public interface,
  capability rules and generated bindings stay open?
- How will capability-scoped interfaces and plugin permissions stay enforced
  in the core?
- Are third-party commercial plugins allowed, and on what terms?

### `mobile/`

Current state: placeholder README only. A Flutter mobile client is planned for
v0.4 with a Rust FFI boundary and mobile-native secret storage.

Trade-offs:

- An open mobile client lets users audit privacy and security behaviour and
  lets the community build compatible forks. The thin-client rule keeps
  policy, audit and capabilities in the core.
- A paid mobile app could raise revenue, but it loses the open rights for that
  client and adds store listing, packaging and signing costs.
- Mobile platform rules, native plugins and secret-store wiring need separate
  review. A closed client must still call the open core and follow its
  checks.
- Paid hosted services, support or other services can fund an open client
  without closing the app code.

Questions:

- Should the mobile client code stay Apache-2.0?
- Does a paid mobile app make sense, or should revenue come from services?
- How will app store terms and third-party Flutter plugins be reviewed?
- How does an open or closed mobile client keep the thin-client rule and
  native secret-store boundary?

### `web/`

Current state: placeholder README only. A Next.js web client is planned for
v1.0. A browser cannot use IMAP or SMTP directly, so the client needs an
approved server-side boundary or WASM-safe subset design before code.

Trade-offs:

- The web client creates the largest new trust boundary. A server-side
  boundary would hold or relay data and needs policy, audit, encryption and
  privacy review. Open client and server code makes that boundary easier to
  audit and lets users self-host.
- Closing the web client or server boundary could support a paid hosted
  service, but it removes open rights for that part and may block community
  self-hosting. It must still follow core security rules and must not claim
  end-to-end encryption.
- A WASM-safe subset could reduce server work, but no design exists yet.
  Hosting costs and service privacy terms exist even with open code.

Questions:

- Should the web client source be Apache-2.0?
- If a server-side boundary is needed, should that server code be open, or is
  it a paid hosted service with an open client and public interface?
- How will user data, keys, policy and audit work on a server-side boundary?
- Is self-hosting a goal for the web client?
- Does the web decision wait for the server-side boundary design and its
  security review?

## Open questions for public review

1. Should all seven components stay Apache-2.0, with revenue from paid
   services and support around the open code?
2. If any component should not be open, which one, why, and what exact licence
   or service model is proposed?
3. How can the project keep the boundary clear so a closed component cannot
   bypass core policy, audit, safe mode, encryption or provider-neutral rules?
4. Which decisions need legal and open-source review before the Project Owner
   makes a final call under `GOVERNANCE.md`?
5. Should each component be decided before its first code is added, to avoid
   mixing licences or closing Apache-2.0 code later?
6. What paid services could fund open development without reducing user
   rights?
7. How should third-party dependencies, model weights, vendor SDKs, app store
   terms and provider API terms be checked for each component?
8. Should the sync decision wait for the sync architecture review, and should
   the web decision wait for the server-side boundary design?

## Decision record

**No decision is recorded.** Each component remains undecided. No component is
closed or paid-only. This note approves nothing and closes no gate.

- `storage/`: not decided
- `mail/`: not decided
- `sync/`: not decided
- `ai/`: not decided
- `sdk/`: not decided
- `mobile/`: not decided
- `web/`: not decided

After public review, legal and open-source review and a recorded Project Owner
decision under [GOVERNANCE.md](../../../GOVERNANCE.md), update this note, the
roadmap and the constitution together. Do not record a decision here without
that record.
