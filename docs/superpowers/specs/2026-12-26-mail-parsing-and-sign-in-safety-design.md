# Mail Parsing and Sign-In Safety Design

Status: **Proposed design for review. Not approved. No code is added.** This
note approves no gate and changes no control status. Real mailbox accounts,
OAuth tokens and messages stay blocked until the open slice 3 entry gates
close and the slice 3 plan is approved under the
[closure checklist](../reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md).

Date: 2026-12-26

## Intent

Set strict safety rules before any mail code exists. The rules cover untrusted
messages and safe OAuth2 sign-in for the terminal app. Design work and tests
use fixed synthetic data and local fake servers only.

## Scope and ownership

- `mail` owns protocol parsing, provider adapters and OAuth2 flows.
- `core` owns startup, policy checks, audit events, guarded storage and the
  `SecretStore` calls. `security` owns the secret contract, redaction and
  maintained crypto and encoding libraries.
- No client or provider adapter may skip policy, audit, safe mode or these
  parser rules. No `sync/` layer or mail provider is added by this note.
- Every mail action needs an allowed capability in `core`. Safe mode denies
  every capability and does not read keys or tokens, bind a socket, open a
  browser or open storage.
- Out of scope: HTML rendering, remote content, attachment opening or
  sandboxing, PGP, sender authentication checks, mail sync and sending.

## Message parsing

All providers use the same parser and limits. A provider adapter may map its
payload into the common message form, but it may not add a lenient parser or a
private path around `core`.

### Hard limits

| Item | Limit |
| --- | --- |
| Whole raw message | 10 MiB |
| Header block | 64 KiB |
| Header fields | 1,000 |
| One header line | 8 KiB |
| MIME nesting depth | 16 |
| MIME parts | 200 |
| Decoded body text | 1 MiB before the existing 64,000 character view cap |
| Decoded header text | 64 KiB total |
| Attachment metadata entries | 100 |

Any value over a limit rejects the whole message with a fixed error. Do not
show a partial body, a guessed sender or a guessed date. A bad message must
not stop other messages or delete the server copy.

### Encodings and charsets

- Use a maintained encoding library. Allow only a fixed list of reviewed
  charsets: UTF-8, US-ASCII, ISO-8859-1 and Windows-1252 for the first design.
- Validate UTF-8 strictly. Reject unknown charset labels, malformed sequences,
  overlong forms, UTF-7 and mid-body charset changes. Do not replace invalid
  bytes silently.
- Accept only bounded 7bit, 8bit, binary, base64 and quoted-printable
  transfer encodings. Reject malformed base64 padding, bad quoted-printable
  escapes, trailing data and unknown encodings.
- Reject compressed bodies and parts. Add them later only with a reviewed size
  limit, so a small input cannot expand without bound.
- Decode RFC 2047 header words once, within the header text limit. Do not
  interpret decoded text as another encoded value.

### Malformed MIME and headers

- A missing boundary, wrong length, invalid multipart structure, invalid
  content type or missing required part rejects the message with a fixed
  error. Do not guess a repair.
- Treat every header value as untrusted text. Reject conflicting duplicate
  `From`, `To`, `Subject` or `Date` fields. Keep repeated trace fields such as
  `Received` within the field limit.
- No header value proves who sent a message. Do not show a sender as verified.
  The UI always passes text through the existing safe-text renderer.
- HTML, CSS, scripts, forms, SVG, remote images, fonts and tracking pixels are
  never loaded or rendered. A message with no allowed plain-text body shows a
  fixed unsupported-message notice. HTML is not used as a fallback.
- Attachments are metadata only: filename, declared type and size. Escape it
  for display. Never download, open, preview, execute or sniff content. Do not
  open links automatically.
- A missing or unknown parser policy, charset list or limit set fails closed.
  Startup or parser setup must not fall back to a loose mode.

## OAuth2 sign-in safety

### Flow and callback

- Use OAuth2 Authorization Code with PKCE `S256` only. Do not use implicit,
  password or device-code flows without a separate design. A flow that needs
  a client secret is not supported in the terminal app; it needs a separate
  approved server-side design.
- Open the system browser. Do not use an embedded browser view.
- Listen only on IPv4 or IPv6 loopback (`127.0.0.1` or `::1`) on a local port.
  Never bind a wildcard, LAN or public address. Use one fixed callback path
  and accept one request only.
- Check the exact scheme, host, port and path before reading the query. Reject
  every other request. Do not follow redirects. Return a fixed text page that
  does not reflect request values or tokens, then close the listener.
- Stop on cancel or timeout. Set a short login deadline, such as five minutes.

### State, nonce and PKCE

- Generate `state` from operating-system random bytes with at least 128 bits of
  entropy. Keep it for one pending sign-in only and compare it without leaking
  timing. Reject a mismatch, replay or expired state.
- Bind the pending sign-in to the provider and account. Ignore callbacks for a
  different login or provider.
- Generate a fresh PKCE verifier and challenge for every attempt. Do not log,
  audit, display or store the verifier after the code exchange.
- If the provider uses OpenID Connect, generate and verify `nonce` and check the
  ID token issuer, audience and expiry exactly. Never use an ID token as an
  access token. For plain OAuth2, do not pretend a nonce exists.

### Tokens and refresh

- Exchange and refresh tokens only over TLS with normal certificate checks,
  timeouts and a bounded response size. Do not disable certificate checks or
  add an insecure development switch to production builds.
- Never log tokens, authorization codes, PKCE values, raw provider errors or
  callback query text. Never pass a token as a command-line argument or put it
  in a URL, audit event, database row or error message.
- Store access and refresh tokens only in the OS credential store through
  `SecretStore`, with a separate entry per provider and account. Other account
  metadata such as issuer, scopes and expiry may live in encrypted storage.
- Serialize refresh per account. With refresh token rotation, save the new
  refresh token before the new access token. If the save fails or the provider
  invalidates the old token, require a new sign-in. Do not replay the old
  refresh token in a loop.
- On an authentication failure, mark the account as needing sign-in and keep
  the fixed error. Do not repeat the request or expose provider text. Sign-out
  removes local token entries and is audited.

### Policy, audit and tests

- Sign-in and token refresh need the matching allowed capability, such as
  `mail.sync` for reading mail and `mail.send` for sending. `core` writes the
  audit event before the network step. A failed audit write stops the step.
- Proposed audit events are sign-in started, completed, denied or failed,
  token refreshed, and sign-out. Details hold fixed outcome and reason codes
  only, with no email address, token, code, URL or provider text.
- Tests use fixed synthetic messages and a local fake OAuth server. Cover each
  parser limit and malformed input, charset and transfer-encoding errors,
  header conflicts, nesting and part counts, no HTML or remote fetch,
  attachment metadata only, state and PKCE mismatch, replay, wrong redirect,
  timeout, refresh rotation and a crash between token saves.
- Tests must show that logs, audit files, errors and command arguments contain
  no token or secret. Safe mode tests must show no network, owner, browser,
  credential-store or storage call. Default tests use no real account,
  credential or external network. Optional sandbox tests wait for all gates.

This note starts no implementation slice and approves no gate.
