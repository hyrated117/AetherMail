# Mail Layer

This crate holds the read-only `MailboxProvider` interface and the deterministic fictional mock mailbox used in Phase 1. It does not contain IMAP, SMTP, Gmail, Microsoft 365 or OAuth2 code and makes no network requests. Later OAuth will use PKCE and secrets will go through the native secret-store backend. See [docs/architecture.md](../../docs/architecture.md).
