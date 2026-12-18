# Threat Model

Status: Phase 1 foundation threat model. It records current boundaries and gaps. It claims no certification or complete protection.

## Assets

- Email content, subjects, recipients and attachment metadata.
- Account credentials, OAuth tokens, refresh tokens and API keys.
- AI prompts and selected context.
- Local SQLite data and audit events.
- Policy, keybinding and configuration integrity.
- User safety and terminal integrity.

## Actors and entry points

- A local user running `aethermail`.
- Malicious or compromised email content (future mail access).
- Untrusted configuration or keybinding files.
- Untrusted repositories, dependencies and CI workflows.
- A future plugin, AI provider or attachment.
- A local process or administrator with file access.

## Threats and current controls

| Threat | Phase 1 control | Status and gap |
| --- | --- | --- |
| Permission bypass in clients | Central policy engine and explicit permission service | Implemented for the Phase 1 API; no real mail/AI clients exist yet |
| Unsafe feature defaults | AI, plugins, telemetry, remote images, HTML email and attachment auto-open default off | Implemented and tested |
| Recovery blocked by bad config | Safe mode forces factory defaults and ignores custom config/keybindings | Implemented and tested |
| Keybinding conflict or reserved-key override | Parsed key sequences, trie validation, duplicate/prefix/inheritance checks and reserved keys | Implemented and tested |
| Sensitive values in logs or Debug output | Redaction wrappers, private Debug implementations, fixed structured fields | Implemented and tested; callers must still avoid printing raw private values |
| Prompt injection | Conservative baseline prompt firewall interface | Interface only; not a complete defence; no AI provider exists |
| Malicious attachment | Baseline metadata policy denies active types and auto-open | Interface only; no sandbox or preview exists |
| Plaintext local data | SQLite file permissions and policy/audit guard | Storage is unencrypted; encryption is future work and required before real mail access |
| Audit log tampering | Append-only convention and restricted Unix permissions | Not tamper-evident against a local administrator |
| Credential exposure | `SecretStore` contract, redacted secret values, OS credential backend | Backend exists but is not wired into startup or CLI |
| Supply-chain compromise | Committed lockfile, pinned workflow actions, Dependabot, cargo-deny and cargo-audit workflow configuration | Workflows are configured but not run in this workspace |
| Output injection | CLI escapes terminal control characters in storage/audit output | Implemented for existing CLI output; future UI must keep escaping |

## Out of scope or not implemented in Phase 1

- Attachment sandboxing, malware scanning and HTML sanitisation.
- OAuth/PKCE, token rotation and real account access.
- End-to-end encryption, PGP, custom cryptography and encrypted local storage.
- Plugin loading and permissions.
- Full RTL layout, translations beyond English and accessibility verification.
- Compliance claims for GDPR, CCPA or other regimes.

## Security reporting

Follow [SECURITY.md](../SECURITY.md). Do not include real mailbox data or secrets in reports.
