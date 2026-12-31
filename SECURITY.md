# Security Policy

## Current status

AetherMail AI is at the **Phase 2 terminal interface and local storage** stage. No production release exists.

The current code contains built-in policy decisions, a local audit log, an encrypted SQLCipher local store, a keyboard-driven terminal UI, a safe mode, and an operating-system credential store backend that holds the database key. Plaintext databases are rejected until `aethermail storage migrate --confirm` encrypts them. The terminal UI uses fictional demo data or local mock messages only. The code does not read or send real mail and does not contain OAuth login, IMAP, SMTP, AI providers, PGP, attachment opening, plugins or desktop, mobile and web clients. The CLI can write a passphrase-encrypted backup file, restore the key from a recovery phrase or backup file after checking it against the active database read-only, and rotate the key with a crash-safe verified temp-file swap. Plaintext recovery phrase output is disabled. Rotation keeps the old database and a pending credential-store entry until the new key is saved, and the next run completes or rolls back an interrupted rotation. Recovery phrases and backup passphrases are read from standard input, not command-line arguments. Loss of the database key without a backup means loss of the data. These key commands were verified on Linux and by native macOS (ARM64 and x86_64) Keychain and Windows Credential Manager CI checks (runs 51017968280 and 51053316458), including phrase and backup-file recovery, process-crash rotation recovery, confirmed plaintext migration and release app builds. Do not use it with a real mailbox, real secrets or sensitive data.

See [docs/security/controls.md](docs/security/controls.md) for the exact status of every planned control. That page is the single status source for security controls, and `scripts/check-status-docs.py` checks that this page, the roadmap and the review status index stay aligned with code features. The project makes no end-to-end encryption or compliance claim at this stage.

## Reporting a vulnerability

Report vulnerabilities privately. Use **Security → Report a vulnerability** in the GitHub repository to open a private advisory. Private vulnerability reporting is enabled. The same private reporting contact is listed in [`.well-known/security.txt`](.well-known/security.txt).

Do not open a public issue, pull request or discussion for a security problem.

Please include:

- the affected commit, version or branch;
- the security impact and the attack path;
- the smallest reproduction you can provide;
- any logs or files, with tokens, secrets and personal data removed.

Do not test against other people's accounts, mailboxes or data. Do not run denial-of-service tests against project infrastructure.

## What to expect

The Project Owner will acknowledge the report as soon as practical, investigate it, and agree on a fix and disclosure plan with the reporter. There is no bug bounty at this time. Credit will be offered unless you ask to stay anonymous.

## Repository settings

Branch protection on `main`, private vulnerability reporting, secret scanning and push protection are enabled. These settings were verified via GitHub API on 2026-12-31; see the [repository settings table](docs/ci-and-repository-settings-checklist.md#repository-settings).

Branch protection on `main` requires pull requests, one code owner approval and the 12 required CI, DCO and CodeQL checks. Force pushes and branch deletion are blocked. Administrator bypass stays allowed. No branch ruleset targets `main`; classic branch protection provides the branch rules.

Private vulnerability reporting lets security reporters open a private GitHub advisory. Secret scanning checks the repository for known secret patterns. Push protection blocks pushes that contain detected secrets before they reach the repository.

These are GitHub repository settings. They are not created by files in this repository.
