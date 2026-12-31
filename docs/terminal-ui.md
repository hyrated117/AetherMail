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
- **Search view**: query text, result count, result list with sender, subject and snippet, or a clear error/empty message. When more pages exist, a hint says to press `Down` on the last result. At most 500 results are kept in memory.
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
| Inbox | `l` | Open selected message, draft or folder |
| Inbox | `h` | Back |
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
| Search | `Up` / `Down` | Move in results; `Down` on the last result loads the next page |
| Palette | Type, `Up`, `Down`, `Enter`, `Esc` | Filter, select, run, close |

Reserved recovery keys: `Ctrl+C` and `Ctrl+Alt+Esc` quit immediately and restore the terminal.

Compose, Search and Palette handle text input directly. In these modes, ordinary letters are never treated as navigation shortcuts. Normal mode uses the keymap engine, including `g` prefix handling. No binding is both an immediate action and a prefix in the same mode. A pending multi-key prefix expires after 750 ms so a stale `g` cannot combine with a later key.

Input buffers are bounded. Search queries accept at most 512 UTF-8 bytes, the palette filter 128 bytes, compose recipient 1,024 bytes, subject 2,048 bytes and body 1 MiB. Input past a limit is ignored without splitting Unicode characters, and a saved draft that exceeds a buffer limit is rejected on open.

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

- Reducer tests for modes, focus, selection bounds, search pagination, input limits, compose and flags.
- Debug-output redaction tests for domain, state, storage records and search results.
- Ratatui TestBackend snapshots for main inbox, viewer, compose, search results, palette, help, empty inbox and compact layout.
- Responsive rendering assertions at exactly 120x40, 80x24, 60x20 and 40x15 in every mode, with line count and width checks.
- Keymap tests for `l`/`h`, multi-key timeout expiry and safe-mode recovery from malformed config and keybindings.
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

## Platform verification

This workspace is a Linux host with only the Linux Rust target installed. No macOS or Windows real terminal run was possible. The table below separates what was checked from what is expected but unverified.

| Area | Linux | macOS | Windows |
| --- | --- | --- | --- |
| Format, lint, build and automated tests | Run locally and in CI | CI job runs the same checks | CI job runs the same checks |
| Data directory rule | `XDG_DATA_HOME` or `HOME/.local/share`, then `aethermail`; tested | `HOME/Library/Application Support`, then `aethermail`; logic unit-tested | `LOCALAPPDATA` or `APPDATA`, then `aethermail`; logic unit-tested |
| Key handling | Real PTY run and unit tests | Expected same Crossterm mapping; no real run | Release events ignored; uppercase `Ctrl+S`, `Ctrl+U`, `Ctrl+C` accepted; `BackTab` mapped; unit-tested only |
| Display | TestBackend snapshots and PTY run | Expected same Ratatui rendering; no real run | Crossterm requires a virtual-terminal console (Windows Terminal or Windows 10+ conhost); no real run |
| Terminal restore | PTY run saw leave alternate screen and cursor show; exit 0 | Drop guard uses the same ANSI calls; no real run | Same guard; Windows raw mode restore handled by Crossterm; no real run |

The `.github/workflows/native.yml` `platform-tests` job runs `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo build --workspace --locked` and `cargo test --workspace --locked` on `macos-latest` (ARM64), `macos-15-intel` (x86_64) and `windows-latest`. The workflow runs when platform paths change or on manual dispatch; job timeouts and recorded run status are in the [CI and repository settings checklist](ci-and-repository-settings-checklist.md#workflow-run-status). Passing those jobs would show that the code formats, lints, builds and passes automated tests on those systems. It would not show that the terminal interface works in a real terminal.

Checks that still need a real terminal run on macOS and Windows:

- Start the built `aethermail` binary in a real terminal or console with `--demo`, normal mode and `--safe-mode`.
- Check the three-pane, two-pane and one-pane layouts at different window sizes, and resize while the app runs.
- Check display of borders, colours, selection markers and wide or non-ASCII text.
- Press every mode's keys in the real terminal: `j`/`k`, `Enter`, `h`, `Tab`/`Shift+Tab`, `/`, `Ctrl+P`, `?`, `c`, `Ctrl+S`, `Ctrl+U`, `q`, `Ctrl+C` and `Ctrl+Alt+Esc`.
- Check text entry in Compose, Search and Palette, including AltGr on Windows and Option on macOS.
- Confirm raw mode, the alternate screen and the cursor are restored after a normal quit and after an error exit.
- Check unsupported consoles and report the result in this document.


Checks done for all platforms:

- `platform_data_dir_for` has unit tests for the Windows, macOS, Linux and unknown-platform rules. Empty variables are skipped and fallbacks work.
- `BackTab` and `Tab+SHIFT` both resolve to the previous-pane action. Compose also treats both as the previous-field key. Many terminals send `BackTab` for Shift+Tab.
- Key release events are ignored before any action, so Windows release events do not repeat a key or trigger reserved `Ctrl+C`.
- `Ctrl+S`, `Ctrl+U` and `Ctrl+C` work with either letter case.

Known limits and unverified areas:

- No real macOS or Windows terminal run, resize test or display check was done. Do not treat those platforms as verified.
- Windows private file permissions are not applied. Unix sets directory mode `0700` and file mode `0600`; on Windows the inherited directory access control list applies. See [storage.md](storage.md).
- On some Windows keyboard layouts AltGr reports Control+Alt. Compose, Search and Palette ignore keys with Control or Alt, so AltGr characters are not entered. ASCII input works.
- On macOS the Option key can produce composed characters. This is not tested.
- Pasting text is not handled as bracketed paste. A paste arrives as key events and newlines can trigger field changes or submit actions.
- A hard kill, terminal window close, or a panic with abort enabled skips the drop guard and can leave the terminal unrestored. Normal exit, handled keys and unwind panics run the guard.
- Terminals without alternate-screen or ANSI support are not supported.
- Wide characters and combining marks use Ratatui cell widths; complex grapheme rendering is not specially tested.
- No mouse support, no RTL layout, no screen reader verification.
