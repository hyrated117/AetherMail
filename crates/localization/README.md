# Localization

This crate provides validated locale identifiers, English translation lookup,
explicit missing-key errors, English fallback for planned locales and text
direction metadata.

Phase 1 ships English translations only. Spanish, French, German, Arabic,
Japanese, Korean, Chinese and Hindi are planned locales without fabricated
translations. Arab locales carry right-to-left metadata, and the terminal
renderer has initial mirrored pane layout for RTL locales, but complete RTL
layout support is not implemented yet.

See [docs/security/controls.md](../../docs/security/controls.md) for the
overall security status.
