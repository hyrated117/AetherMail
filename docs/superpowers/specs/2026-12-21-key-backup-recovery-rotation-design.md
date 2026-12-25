# Key Backup, Recovery and Rotation Design

## Intent

AetherMail stores the SQLCipher database key in the OS credential store. If that
entry is lost, the database cannot be opened. This design adds three controls:

- key backup: the user can export the current database key to a recovery phrase
  or a passphrase-encrypted file;
- key recovery: the user can restore the key from either backup into the OS
  credential store;
- key rotation: the user can replace the database key with a new key without
  losing data.

These controls keep the existing fail-closed behaviour. A missing or invalid
backup does not change the database or the credential store.

## Goals

- Let a user keep a backup outside the OS credential store.
- Let a user restore access after the credential store entry is lost.
- Let a user rotate the database key with a verified temp-file swap.
- Keep fixed error text and no secret leakage.
- Keep normal safe-mode startup unchanged; explicit key recovery may verify the active database read-only and restore the credential-store entry.

## Non-goals

- No automatic backup or rotation.
- No key export to plaintext by default.
- No cloud backup or sync.
- No change to the key identifier format.
- No recovery without the user's backup or passphrase.

## Approaches considered

### Backup and recovery

1. OS-store-only backup. Rejected: it does not solve OS store loss.
2. 24-word recovery phrase only. Good for simplicity, but no protection if the
   phrase is stolen.
3. Passphrase-encrypted backup file only. Stronger against theft, but adds a
   second secret to remember.
4. Support both. Chosen. The phrase is simple and offline. The file adds
   protection when the user wants it.

### Rotation

1. In-place SQLCipher rekey. Faster, but an interrupted rekey can leave the
   database unreadable.
2. Temp-file swap with SQLCipher export. Chosen. It builds and verifies a new
   database before replacing the active one.

## Design

### Recovery phrase

- The 32-byte database key is encoded as a 24-word BIP-39 mnemonic.
- Export prints the phrase once and never writes it to a file.
- Recovery parses the phrase, validates its checksum, decodes the key, checks
  that it opens the active database read-only, and stores it under the current
  key identifier.
- The phrase is the key. Anyone with the phrase can open the database.

### Passphrase-encrypted backup file

- The file stores: version byte, salt, nonce, ciphertext and authentication tag.
- The file key is derived from the passphrase with Argon2id.
- The database key is encrypted with XChaCha20-Poly1305.
- Export writes the file with mode 0600 on Unix.
- Recovery reads the file, derives the key, decrypts it, checks that the key
  opens the active database read-only, and stores it under the current key
  identifier.
- A wrong passphrase fails closed and changes nothing.

### Rotation

- Rotation generates a new 32-byte key.
- It saves the new key in a pending credential-store entry before it changes any database file.
- It holds the exclusive storage lock for the full rotation or recovery.
- It opens the active database with the current key, attaches `aethermail.sqlite.rotation-tmp` with the new key, and runs `sqlcipher_export` to copy schema and data.
- It verifies the temporary database: integrity, schema version, and row counts.
- It swaps the file into place and keeps the old database as `aethermail.sqlite.rotation-old`.
- It saves the new key in the active credential-store entry.
- It removes the old database and then the pending credential-store entry.
- If it stops, the next run uses the pending key to complete the rotation when the new key opens the active database, or rolls back to the old database when the old key opens the old database. Unrecoverable states fail closed with `key rotation needs recovery`.
- It keeps the same key identifier and removes the old credential entry only after the new key is stored.

### Error handling

- All failures use fixed text.
- No key, phrase, passphrase, path or raw OS text is exposed.
- Failures before the database swap leave the active database and key unchanged. If rotation stops after the swap, the pending key lets the next run complete or roll back; cleanup failures after the new key is stored finish on the next run.

### Security trade-offs

- Recovery phrase: easy to store offline, but it is the key. Theft of the phrase
  means theft of the data. There is no second factor.
- Backup file: stronger when the file is stolen alone, but the user must
  remember the passphrase. Losing both the file and the passphrase means lost
  data.
- Rotation temp-file swap: safer than in-place rekey, but it needs free disk
  space and leaves an old copy until cleanup completes.
- Neither backup protects against malware or a compromised user session on a
  live system.

## Implementation plan

1. Add crypto dependencies to the security crate.
2. Add recovery phrase and backup file functions.
3. Add rotation to storage/core with temp-file swap.
4. Add CLI commands.
5. Add unit and integration tests.
6. Update storage and security docs.