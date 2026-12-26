# Accessibility and Right-to-Left Work

Status: **Started, partial.** This note records the accessibility work added on
2026-12-26. It does not claim a complete accessibility audit, full right-to-left
support or a closed gate.

## Keyboard-only terminal flows

All terminal flows can be driven with key events through the session API. The
tests in `crates/app/src/tui.rs` send `KeyEvent` values only. Existing tests
cover the main inbox, message viewer, folder switch, search, compose save and
discard flow, persistence, and safe mode. New focused tests cover:

- Folder pane navigation with `Tab`/`Shift+Tab`, `j` and `Enter`, and folder
  jumps with `g i`, `g s`, `g d` and `g a`.
- Message viewer actions: `u` unread toggle, `*` star toggle, `r` reply
  compose, `Esc` back, and `d` delete with `n` cancel and `y` confirm.
- Archive with `a` and return to Inbox.
- Command palette: `Ctrl+P`, filter typing, `Enter` on enabled and disabled
  commands, no-match feedback and `Esc`.
- Help overlay: `?` opens it, `h` or `Esc` closes it.
- Safe mode: storage actions, search, folder switch, palette commands, help and
  quit are handled without touching local storage.

Not covered: a screen reader session, terminal emulators that do not deliver
`BackTab` as expected, mouse input (not supported), and visual inspection of a
real terminal on every platform.

## High-contrast theme review

`crates/ui/src/theme.rs` keeps two named themes. The `high-contrast` theme now
uses white for text, muted text and borders, and explicit bright accent colours
(`LightYellow` focus, `LightGreen` success, `LightRed` error, `LightCyan`
info). The review assumes a dark terminal background or a user-selected
palette. Terminal palettes vary by font, background and colour scheme, so this
is not a measured WCAG contrast audit.

Focus and status do not rely on colour alone:

- The focused pane title includes the text marker `[ACTIVE]`.
- The selected folder and message rows use a `>` prefix and reverse video.
- Unread state uses `[U]` and `[ ]`; starred state uses `*`.
- Notifications use `[i]`, `[OK]` or `[ERR]`; errors also use bold text.
- The status bar always shows text for mode, folder, offline state, storage
  state, backup status and shortcuts.

Tests in `crates/ui/tests/snapshots.rs` check the text markers, reverse-video
selection and bright base colour with the high-contrast theme. The theme unit
tests check the chosen colour values and the default fallback.

## Right-to-left layout

The localisation layer already marks Arabic as right-to-left (RTL) and falls
back to English text because there is no Arabic catalog. The terminal renderer
now mirrors the mail pane layout when the active locale is RTL:

- Three-pane layout: message viewer on the left, message list in the middle,
  folder pane on the right.
- Two-pane layout: message list or viewer on the left, folder pane on the
  right.
- Narrow single-pane layout is unchanged.
- Status, compose, search, palette and help overlays keep their current layout.

A `TestBackend` test renders English and Arabic locales at 100 and 70 columns
and checks the pane order. It also checks that the Arabic locale still shows
English fallback text and does not invent Arabic labels.

Limits: there is no Arabic translation, no bidirectional text reordering or
shaping for message content, no RTL mirroring of overlays or the status bar,
and no real-terminal RTL verification. This is a start, not complete v0.1 RTL
support.

## Known gaps

- Arabic and other non-English catalogs are not written.
- Bidirectional text and shaping are not handled.
- Overlays and the status bar are not mirrored.
- No screen reader verification or expert accessibility review.
- No measured contrast audit across terminal palettes.
- Real terminal keyboard checks on macOS and Windows are still needed.
- GitHub CI has not run these new tests at the time of writing.
