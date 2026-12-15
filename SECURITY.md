# Security Policy

## Current status

AetherMail AI is at the **foundation slice** stage. No production release exists.

The current code contains built-in policy decisions, local audit logging, an unencrypted local SQLite storage layer with FTS5 search, a safe mode flag, a secret-store interface and an operating-system credential store backend that no command or startup flow uses yet. It does not contain mail transport, OAuth login, AI providers, PGP, attachment handling, plugins or a terminal UI. Do not use it with a real mailbox, real secrets or sensitive data. The SQLite
store is unencrypted.

See [docs/security/controls.md](docs/security/controls.md) for the exact status of every planned control. The project makes no end-to-end encryption or compliance claim at this stage.

## Reporting a vulnerability

Report vulnerabilities privately. Use **Security → Report a vulnerability** in the GitHub repository to open a private advisory. If that feature is not enabled yet, contact the Project Owner privately through the contact method on the Project Owner's GitHub profile.

Do not open a public issue, pull request or discussion for a security problem.

Please include:

- the affected commit, version or branch;
- the security impact and the attack path;
- the smallest reproduction you can provide;
- any logs or files, with tokens, secrets and personal data removed.

Do not test against other people's accounts, mailboxes or data. Do not run denial-of-service tests against project infrastructure.

## What to expect

The Project Owner will acknowledge the report as soon as practical, investigate it, and agree on a fix and disclosure plan with the reporter. There is no bug bounty at this time. Credit will be offered unless you ask to stay anonymous.

## Repository settings needed

GitHub private vulnerability reporting, secret scanning, push protection and branch protection are repository settings. They must be enabled in GitHub. They are not created by files in this repository.
