# Terminal Interface

Status: Phase 2 implementation. The terminal interface is usable for local demo data, search and local drafts. It does not read or send real mail.

## Start

```sh
cargo run -p aethermail-app -- --demo
cargo run -p aethermail-app --
cargo run -p aethermail-app -- --safe-mode
```

- No arguments: open the terminal interface with the local account and database.
- `--demo`: seed missing fictional demo rows, then open the demo account.
- `--safe-mode`: open with empty state, storage disabled and factory defaults.

The existing CLI commands (`status`, `policy`, `audit`, `storage`, `mock-mailbox`) still work when a subcommand is given.

## Layout

The interface adapts to the terminal width:

- Three panes at width 96 columns or more: Folders (18 columns), Messages, Message viewer.
- Two panes at width 56 to 95 columns: Folders (18 columns) and the main pane. The main pane shows the message list in Inbox mode and the viewer in Message mode.
- One pane below 56 columns: the focused pane only.

The bottom status bar shows mode, folder, offline status, storage status, safe-mode status and shortcuts. Notifications and errors also appear in the status bar.

Panels:

- **Folders**: folder names, unread counts and a `>` selection marker.
- **Messages**: two lines per row: unread marker, star marker, sender; then subject and received date. The title shows position such as `1/5`.
- **Message**: subject, sender, recipients, date, attachment metadata and plain-text body. The body scrolls with `PageUp` and `PageDown` when the viewer has focus.
- **Help overlay**: context shortcuts for the current mode. `Esc` closes it.
- **Command palette**: searchable command list. Disabled commands show a reason, such as safe mode or disabled optional features.
- **Search view**: query text, result count, result list with sender, subject and snippet, or a clear error/empty message.
- **Compose view**: recipient, subject and body fields with a local save message. It never sends mail.

Focus is shown with text `[ACTIVE]` on the focused pane title, not by colour alone. Unread state uses `[U]` and `[ ]`. Starred messages use `*`. Two themes exist (`default` and `high-contrast`), chosen from configuration or stored preferences. Every status also has text.

## Keys

Global and Inbox/Message keys are resolved by the Phase 1 keymap engine:

| Mode | Key | Action |
| --- | --- | --- |
| Global | `Tab` / `Shift+Tab` | Next / previous pane |
| Global | `Ctrl+P` | Command palette |
| Global | `?` | Help |
| Global | `q` | Quit (saves preferences) |
| Global | `Esc` | Back or close overlay |
| Global | `/` | Search |
| Inbox | `j` / `k` | Move down / up |
| Inbox | `Enter` | Open selected message, draft or folder |
| Inbox | `c` | New local draft |
| Inbox | `a` | Archive selected message locally |
| Inbox | `d` | Delete selected message with confirmation (`y`/`n`) |
| Inbox | `u` | Toggle unread |
| Inbox | `*` | Toggle star |
| Inbox | `g i`, `g s`, `g d`, `g a` | Inbox, Sent, Drafts, Archive |
| Message | `j` / `k` | Next / previous message |
| Message | `h` | Back to Inbox |
| Message | `r` | Open reply draft |
| Message | `a`, `d`, `u`, `*` | Archive, delete, unread, star |
| Message | `PageUp` / `PageDown` | Scroll body |
| Compose | Text keys | Edit the active field |
| Compose | `Tab` / `Shift+Tab` | Next / previous field |
| Compose | `Enter` | Newline in body, next field otherwise |
| Compose | `Ctrl+S` | Save draft locally |
| Compose | `Esc` | Ask before discarding unsaved changes (`y`/`n`) |
| Search | `Enter` | Submit query, or open selected result |
| Search | `Ctrl+U` | Clear query |
| Search | `Up` / `Down` | Move in results |
| Palette | Type, `Up`, `Down`, `Enter`, `Esc` | Filter, select, run, close |

Reserved recovery keys: `Ctrl+C` and `Ctrl+Alt+Esc` quit immediately and restore the terminal.

Compose, Search and Palette handle text input directly. In these modes, ordinary letters are never treated as navigation shortcuts. Normal mode uses the keymap engine, including `g` prefix handling. No binding is both an immediate action and a prefix in the same mode.

## Compose and drafts

- `c` opens a new draft when storage is available.
- Drafts are stored in the `drafts` table with recipient, subject, body and account.
- `Ctrl+S` saves or updates the draft and shows "Draft saved locally. No message was sent."
- `g d` opens Drafts. `Enter` reopens the selected draft for editing.
- `Esc` on unsaved changes asks for confirmation. `y` discards and deletes a saved draft row for that draft id; `n` cancels.
- Safe mode denies compose, search, folder changes and flags with a clear error notification.

## Terminal lifecycle

- Startup enables raw mode, enters the alternate screen and hides the cursor.
- A drop guard restores raw mode, leaves the alternate screen and shows the cursor on normal exit and on recoverable errors.
- The event loop polls for input every 100 ms and redraws only after a change or resize. It does not busy-loop.
- `Ctrl+C` is read as a key event in raw mode and handled as a clean quit.
- The run path does not call `Terminal::clear`, which queries the cursor position and fails on terminals that do not answer device-status requests. The alternate screen starts blank.
- Ordinary I/O errors return from `run` instead of panicking.

## Message and attachment safety

All untrusted text is escaped by `aethermail-ui::safe_text` before rendering. C0 controls, DEL, ESC, bidirectional controls and other format characters are shown as visible escapes. Very long text is bounded: bodies are limited to 64,000 characters and wrapping is bounded by the render area. Attachments show metadata only: filename, declared content type and size, capped at four rows plus `...`. Attachments are never opened or executed, and HTML, remote images and scripts are never loaded.

## Localisation

All visible labels, errors, help sections and status messages come from `aethermail-localization` keys. English is the default. Missing keys render as empty text and tests render the screens to show gaps. Arabic RTL metadata exists, but full RTL layout is not implemented. Colour and layout are not yet verified by accessibility experts.

## Verification

Automated tests:

- Reducer tests for modes, focus, selection bounds, search, compose and flags.
- Ratatui TestBackend snapshots for main inbox, viewer, compose, search results, palette, help, empty inbox and compact layout.
- Rendering security test with ESC, bidi, control characters, oversized bodies and small sizes.
- Session tests that drive the real key handler, async dispatcher and SQLite store for demo navigation, open, search, open result, compose, save, reopen, discard, quit and preference restore.
- Safe mode session test.

Manual pseudo-terminal check with the built binary observed:

- Normal, demo and safe mode started and quit with exit code 0.
- Demo folder list, message list, viewer body and attachment metadata, search results, draft save message and saved draft row in SQLite.
- Restart restored the selected folder (Drafts) and showed the saved draft.
- Fresh normal mode created the database and showed empty folder text.
- Safe mode showed the safe-mode and storage-disabled status and did not create a database.
- Alternate screen leave and cursor show sequences were emitted on exit.

## Platform limitations

- Paths use platform data directories. See [storage.md](storage.md).
- PTY verification was done on Linux only. macOS and Windows terminal behaviour is not tested in this workspace.
- Terminals that do not support alternate screen or common ANSI sequences are not verified.
- Wide characters and combining marks use Ratatui cell widths; complex grapheme rendering is not specially tested.
- No mouse support, no RTL layout, no screen reader verification.
