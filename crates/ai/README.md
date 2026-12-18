# AI Layer

This crate holds AI provider interfaces for Phase 1. It has no model adapter and the included provider is always disabled. AI remains denied by default by the security policy. No provider adapter may be added before the prompt firewall, output validation, user consent and audit controls exist. See [docs/security/controls.md](../../docs/security/controls.md).
