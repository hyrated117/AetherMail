# Notice placement draft for slice 3 (not applied)

Status: proposal for decision D5. This packet does not edit any of the files
below. Apply these changes in slice 3 only after legal and maintainer approval.

## 1. Final repository files

| Path | Proposed change | Notes |
| --- | --- | --- |
| `THIRD_PARTY_NOTICES.md` | Create at repository root | Assemble from the approved `inventory/release-crates.csv` set and the new components. Copy the exact licence files. Do not replace required full texts with hyperlinks. Resolve D1-D4 first. |
| `NOTICE` | Append the paragraph in `NOTICE.pointer.draft.txt` | Keep the existing AetherMail notice and trademark paragraph. The pointer does not replace the full notice file. |
| `deny.toml` | Add approved licence identifiers from D1, globally or scoped | Do not change before D1 approval. Keep the existing `MIT`, `Apache-2.0` and `Unicode-3.0` entries. |
| `README.md` | In `Licence and trademarks`, add the prose line shown in section 3. | Link to the full file. |
| `storage/README.md` | Add a short `## Notices` section that links to `../THIRD_PARTY_NOTICES.md` | Place it after `## Security boundary` or before `## Tests`. State that bundled SQLCipher and OpenSSL are covered by the root notice file. |
| `docs/security/controls.md` | Add a link to `THIRD_PARTY_NOTICES.md` in the `Supply-chain enforcement` notes or in an adjacent row | Do not mark encrypted storage implemented here; that belongs to the slice 3 encryption change. |
| Release notes template or release body | Add `Third-party notices: THIRD_PARTY_NOTICES.md` and a link when a public URL exists | Use the same wording as the release asset file name. |

## 2. Release assets and source archives

When the release workflow is changed in slice 3:

- Copy the repository root `LICENSE`, `NOTICE` and `THIRD_PARTY_NOTICES.md` into
  the release bundle and attach all three files to the release.
- Keep the existing `SHA256SUMS` and Sigstore cosign steps over the bundle
  including these files.
- Include the same three files in every source archive. Git tag archives include
  tracked root files; any custom source tarball must copy all three explicitly.
- Confirm the attachment names match the links in `README.md`, release notes and
  the release body.
- Keep the `THIRD_PARTY_NOTICES.md` copy byte-identical to the committed file.

## 3. Proposed wording for linked documents

`README.md` under `Licence and trademarks`:

```text
Third-party notices are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
```

`storage/README.md` new section:

```markdown
## Notices

The bundled SQLCipher and OpenSSL components and the other third-party
dependencies are listed in [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md).
```

Release body line:

```text
Third-party notices: THIRD_PARTY_NOTICES.md (attached to this release).
```

## 4. Checks before merge in slice 3

- `THIRD_PARTY_NOTICES.md` exists and is not a link-only stub.
- `NOTICE` points to it and keeps the trademark text.
- `deny.toml` contains the D1-approved identifiers and `cargo deny check`
  passes on the updated lockfile.
- Every exact file in the approved inventory is present in
  `THIRD_PARTY_NOTICES.md` or in a clearly linked file that ships in the same
  release bundle and source archive.
- Release assets and source archives contain `LICENSE`, `NOTICE` and
  `THIRD_PARTY_NOTICES.md`.
- The controls page does not claim encryption is implemented until the slice 3
  code and tests land.

## 5. Not changed by this draft

- No edits to `NOTICE`, `deny.toml`, `README.md`, `storage/README.md`,
  `docs/security/controls.md`, release workflows or release notes.
- No new `THIRD_PARTY_NOTICES.md` in this packet.
- No release or publish action.
