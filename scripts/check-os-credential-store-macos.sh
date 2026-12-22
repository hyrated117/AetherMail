#!/usr/bin/env bash
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0

# Exercise the normal production build against the real macOS Keychain.
# Run on macOS after: cargo build -p aethermail-app --locked

set -euo pipefail

fail() {
  echo "macOS Keychain check failed: $*" >&2
  exit 1
}

run_expect_failure() {
  local label="$1"
  local target_dir="$2"
  local output
  local expected
  local body
  local last_line
  local startup_log_re='^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9:.]+Z[[:space:]]+INFO[[:space:]]application[[:space:]]started[[:space:]]event="app_started"[[:space:]]mode="standard"[[:space:]]locale="en"[[:space:]]messages=5$'
  shift 2
  if output="$(AETHERMAIL_DATA_DIR="$target_dir" "$binary" status 2>&1)"; then
    fail "$label: startup succeeded"
  fi
  body="${output%$'\n'}"
  last_line="${body##*$'\n'}"
  if [[ "$body" == *$'\n'* ]]; then
    local prefix="${body%$'\n'*}"
    local line
    while IFS= read -r line; do
      [[ "$line" =~ $startup_log_re ]] || fail "$label: unexpected error output: $output"
    done <<< "$prefix"
  fi
  for expected in "$@"; do
    if [[ "$last_line" == "$expected" ]]; then
      return 0
    fi
  done
  fail "$label: unexpected error: $output"
}

assert_message_output() {
  local output="$1"
  local label="$2"
  [[ "$output" == *'Subject: Keyring check subject'* ]] || fail "$label did not return the subject"
  [[ "$output" == *'Keyring check body'* ]] || fail "$label did not return the body"
}

assert_no_state_change() {
  local label="$1"
  local dir="$2"
  local expected_key_id="$3"
  local expected_db="$4"
  [[ "$(<"$dir/storage.key-id")" == "$expected_key_id" ]] || fail "$label check replaced the key identifier"
  cmp -s "$expected_db" "$dir/aethermail.sqlite" || fail "$label check changed the database"
}

secret_prefix() {
  local dir="$1"
  local key_id
  key_id="$(<"$dir/storage.key-id")"
  [[ "$key_id" == v1:* ]] || fail "unexpected key identifier format in $dir"
  printf 'storage.sqlite.%s' "${key_id#v1:}"
}

delete_active_key() {
  local dir="$1"
  local account
  account="$(secret_prefix "$dir").key"
  security find-generic-password -s 'AetherMail AI' -a "$account" >/dev/null 2>&1 || fail "active Keychain key entry is missing before deletion"
  security delete-generic-password -s 'AetherMail AI' -a "$account" >/dev/null || fail "could not delete active Keychain key entry"
}

delete_test_key_entries() {
  local dir="$1"
  [[ -n "$dir" && -f "$dir/storage.key-id" ]] || return 0
  local key_id account suffix
  key_id="$(<"$dir/storage.key-id")"
  [[ "$key_id" == v1:* ]] || return 0
  for suffix in key pending-key; do
    account="storage.sqlite.${key_id#v1:}.${suffix}"
    security delete-generic-password -s 'AetherMail AI' -a "$account" >/dev/null 2>&1 || true
  done
}

wait_for_crash_marker() {
  local marker="$1"
  local deadline=$((SECONDS + 60))
  while [[ ! -e "$marker" ]]; do
    (( SECONDS < deadline )) || fail "the crashing process did not reach its crash point"
    sleep 0.1
  done
}

[[ "$(uname -s)" == "Darwin" ]] || fail "this check must run on macOS"

binary="target/debug/aethermail"
[[ -x "$binary" ]] || fail "normal build binary not found or not executable: $binary"

# The production app must not include the test-only file store feature.
tree_output="$(cargo tree --locked -p aethermail-app --edges normal -e features)" || fail "cargo tree failed"
if [[ "$tree_output" == *'feature "test-keys"'* ]]; then
  fail "normal dependency tree contains aethermail-security feature test-keys"
fi

base_temp="${RUNNER_TEMP:-${TMPDIR:-/tmp}}"
workdir="$(mktemp -d "${base_temp%/}/aethermail-os-store.XXXXXX")"
original_default=""
unusable_keychain=""
cleanup() {
  if [[ -n "${original_default:-}" ]]; then
    security default-keychain -d user -s "$original_default" >/dev/null 2>&1 || true
  fi
  local dir
  for dir in "${data_dir:-}" "${migration_dir:-}" "${crash_migrate_dir:-}"; do
    if [[ -n "$dir" ]]; then
      delete_test_key_entries "$dir"
    fi
  done
  if [[ -n "${unusable_keychain:-}" ]]; then
    security delete-keychain "$unusable_keychain" >/dev/null 2>&1 || true
  fi
  rm -rf "${workdir:-}"
}
trap cleanup EXIT

original_default="$(security default-keychain -d user | tr -d '"' | sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//')" || fail "could not read the default macOS Keychain"
[[ -n "$original_default" ]] || fail "could not read the default macOS Keychain"

data_dir="$workdir/data"
test_key_file="$workdir/ignored-test-key.json"
mkdir -p "$data_dir"
export AETHERMAIL_DATA_DIR="$data_dir"
export AETHERMAIL_TEST_KEY_FILE="$test_key_file"

message='{"id":"m1","account_id":"account-1","folder":"INBOX","remote_uid":"uid-1","subject":"Keyring check subject","sender":"sender@example.com","recipients":"recipient@example.com","body":"Keyring check body","received_at":"2026-12-19T10:00:00Z","is_read":false}'
printf '%s' "$message" | "$binary" storage add >/dev/null || fail "storage add failed"

show_output="$("$binary" storage show account-1 m1)" || fail "reopening encrypted storage in a new process failed"
assert_message_output "$show_output" "reopened storage"

original_key_id="$(<"$data_dir/storage.key-id")"
baseline_db="$workdir/before-failures.sqlite"
cp "$data_dir/aethermail.sqlite" "$baseline_db"

# A missing key entry must stop startup and must not create a replacement key.
missing_dir="$workdir/missing-key"
mkdir -p "$missing_dir"
cp "$data_dir"/aethermail.sqlite* "$missing_dir/"
missing_key_id="v1:$(uuidgen | tr -d '-' | tr '[:upper:]' '[:lower:]')"
printf '%s' "$missing_key_id" > "$missing_dir/storage.key-id"
missing_error='aethermail: database key is missing; restore the key or a backup'
for attempt in 1 2; do
  run_expect_failure "missing key attempt $attempt" "$missing_dir" "$missing_error"
done
assert_no_state_change "missing key" "$missing_dir" "$missing_key_id" "$baseline_db"

# An unusable default Keychain must stop startup and must not replace the
# existing key. A corrupt Keychain can surface as a missing entry, as
# NoStorageAccess (fixed denied error) or as PlatformFailure (fixed failure
# error), so accept any of these fixed startup errors.
unusable_keychain="$workdir/unusable.keychain-db"
security create-keychain -p "aethermail-check" "$unusable_keychain" >/dev/null || fail "could not create temporary Keychain"
security default-keychain -d user -s "$unusable_keychain" >/dev/null || fail "could not select temporary Keychain"
printf 'invalid' > "$unusable_keychain"
run_expect_failure "unusable Keychain" "$data_dir" \
  "$missing_error" \
  'aethermail: operating system denied access to the credential store' \
  'aethermail: operating system credential store failed'
security default-keychain -d user -s "$original_default" >/dev/null || fail "could not restore the default macOS Keychain"
original_default=""
assert_no_state_change "unusable Keychain" "$data_dir" "$original_key_id" "$baseline_db"

# Exercise key backup, check and rotation against the real Keychain.
phrase_output="$("$binary" storage key backup-phrase)" || fail "backup-phrase failed"
phrase="$(printf '%s\n' "$phrase_output" | awk 'NF==24 {print; exit}')"
[[ -n "$phrase" ]] || fail "backup-phrase did not print 24 words"
printf '%s\n' "$phrase" > "$workdir/recovery-phrase.txt"

check_phrase_output="$(printf '%s\n' "$phrase" | "$binary" storage key check-phrase)" || fail "check-phrase failed"
[[ "$check_phrase_output" == *'Recovery phrase matches the active database key.'* ]] || fail "check-phrase did not report a match"

printf 'native-check-passphrase\n' | "$binary" storage key backup-file --output "$workdir/backup.aeb" >/dev/null || fail "backup-file failed"
[[ -f "$workdir/backup.aeb" ]] || fail "backup-file did not create the file"

check_file_output="$(printf 'native-check-passphrase\n' | "$binary" storage key check-file --input "$workdir/backup.aeb")" || fail "check-file failed"
[[ "$check_file_output" == *'Backup file matches the active database key.'* ]] || fail "check-file did not report a match"

"$binary" storage key rotate --confirm >/dev/null || fail "rotate failed"
rotated_output="$("$binary" storage show account-1 m1)" || fail "reopening encrypted storage after rotation failed"
assert_message_output "$rotated_output" "rotated reopen"

# Old backups must stop matching after rotation, and new backups must be made
# for the recovery checks against the real Keychain.
if old_phrase_check="$(printf '%s\n' "$phrase" | "$binary" storage key check-phrase 2>&1)"; then
  fail "old recovery phrase still matched after rotation"
fi
[[ "$(printf '%s\n' "$old_phrase_check" | tail -n 1)" == 'aethermail: backup key does not match the active database key' ]] || fail "unexpected old phrase check error: $old_phrase_check"
if old_file_check="$(printf 'native-check-passphrase\n' | "$binary" storage key check-file --input "$workdir/backup.aeb" 2>&1)"; then
  fail "old backup file still matched after rotation"
fi
[[ "$(printf '%s\n' "$old_file_check" | tail -n 1)" == 'aethermail: backup key does not match the active database key' ]] || fail "unexpected old file check error: $old_file_check"

rotated_phrase_output="$("$binary" storage key backup-phrase)" || fail "backup-phrase after rotation failed"
rotated_phrase="$(printf '%s\n' "$rotated_phrase_output" | awk 'NF==24 {print; exit}')"
[[ -n "$rotated_phrase" ]] || fail "backup-phrase after rotation did not print 24 words"
printf 'native-recovery-passphrase\n' | "$binary" storage key backup-file --output "$workdir/recovery-backup.aeb" >/dev/null || fail "backup-file after rotation failed"
[[ -f "$workdir/recovery-backup.aeb" ]] || fail "backup-file after rotation did not create the file"

# Real key recovery: delete the active Keychain entry, then restore the key
# from the recovery phrase and, after a second loss, from the backup file in
# safe mode.
delete_active_key "$data_dir"
run_expect_failure "missing active key before phrase recovery" "$data_dir" 'aethermail: database key is missing; restore the key or a backup'
recover_phrase_output="$(printf '%s\n' "$rotated_phrase" | "$binary" storage key recover-phrase)" || fail "recover-phrase failed"
[[ "$recover_phrase_output" == *'Restored database key from recovery phrase.'* ]] || fail "recover-phrase did not report success: $recover_phrase_output"
phrase_recovered_output="$("$binary" storage show account-1 m1)" || fail "reopening storage after phrase recovery failed"
assert_message_output "$phrase_recovered_output" "phrase recovery reopen"

delete_active_key "$data_dir"
run_expect_failure "missing active key before file recovery" "$data_dir" 'aethermail: database key is missing; restore the key or a backup'
recover_file_output="$(printf 'native-recovery-passphrase\n' | "$binary" --safe-mode storage key recover-file --input "$workdir/recovery-backup.aeb")" || fail "safe-mode recover-file failed"
[[ "$recover_file_output" == *'Restored database key from backup file.'* ]] || fail "recover-file did not report success: $recover_file_output"
file_recovered_output="$("$binary" storage show account-1 m1)" || fail "reopening storage after file recovery failed"
assert_message_output "$file_recovered_output" "file recovery reopen"

# Crash recovery for key rotation on the real Keychain. The debug normal build
# contains the test-only crash hook, and the production feature test-keys stays
# off. The next run must finish the swap and remove the old database.
key_prefix="$(secret_prefix "$data_dir")"
pending_account="${key_prefix}.pending-key"
AETHERMAIL_DATA_DIR="$data_dir" AETHERMAIL_CRASH_POINT=AfterRenameTempToActive "$binary" storage key rotate --confirm </dev/null >/dev/null 2>&1 &
crashing_pid=$!
wait_for_crash_marker "$data_dir/.crash-marker"
kill -9 "$crashing_pid" || fail "could not kill the crashing rotation"
wait "$crashing_pid" 2>/dev/null || true
rm -f "$data_dir/.crash-marker"
[[ -f "$data_dir/aethermail.sqlite" ]] || fail "crash rotation left no active database"
[[ -f "$data_dir/aethermail.sqlite.rotation-old" ]] || fail "crash rotation did not leave the old database"
[[ ! -e "$data_dir/aethermail.sqlite.rotation-tmp" ]] || fail "crash rotation left the temporary database"
security find-generic-password -s 'AetherMail AI' -a "$pending_account" >/dev/null 2>&1 || fail "crash rotation left no pending Keychain key entry"
"$binary" status >/dev/null || fail "status after crash rotation did not recover"
[[ ! -e "$data_dir/aethermail.sqlite.rotation-old" ]] || fail "rotation recovery did not remove the old database"
[[ ! -e "$data_dir/aethermail.sqlite.rotation-tmp" ]] || fail "rotation recovery left the temporary database"
if security find-generic-password -s 'AetherMail AI' -a "$pending_account" >/dev/null 2>&1; then
  fail "rotation recovery did not remove the pending Keychain key entry"
fi
crash_rotated_output="$("$binary" storage show account-1 m1)" || fail "reopening storage after rotation crash recovery failed"
assert_message_output "$crash_rotated_output" "rotation crash recovery reopen"
crash_rotated_phrase_output="$("$binary" storage key backup-phrase)" || fail "backup-phrase after crash rotation failed"
crash_rotated_phrase="$(printf '%s\n' "$crash_rotated_phrase_output" | awk 'NF==24 {print; exit}')"
[[ -n "$crash_rotated_phrase" ]] || fail "backup-phrase after crash rotation did not print 24 words"
printf '%s\n' "$crash_rotated_phrase" | "$binary" storage key check-phrase >/dev/null || fail "new phrase after crash rotation does not match"
if old_runtime_check="$(printf '%s\n' "$rotated_phrase" | "$binary" storage key check-phrase 2>&1)"; then
  fail "recovery phrase from before crash rotation still matches"
fi
[[ "$(printf '%s\n' "$old_runtime_check" | tail -n 1)" == 'aethermail: backup key does not match the active database key' ]] || fail "unexpected pre-crash phrase check error: $old_runtime_check"

# Migration preview must report no plaintext database for an encrypted store.
migration_output="$("$binary" storage migrate 2>&1)" || true
[[ "$migration_output" == *'no plaintext database needs migration'* ]] || fail "migration preview on encrypted store was unexpected: $migration_output"

# Confirmed plaintext migration against the real Keychain using the fixed
# schema version 1 fixture.
fixture="scripts/fixtures/plaintext-v1.sqlite"
[[ -f "$fixture" ]] || fail "plaintext migration fixture not found: $fixture"
migration_dir="$workdir/migrate"
mkdir -p "$migration_dir"
cp "$fixture" "$migration_dir/aethermail.sqlite"
preview_output="$(AETHERMAIL_DATA_DIR="$migration_dir" "$binary" storage migrate)" || fail "plaintext migration preview failed"
[[ "$preview_output" == *'Plaintext database migration preview'* ]] || fail "migration preview did not show the preview"
[[ "$preview_output" == *'Schema version: 1'* ]] || fail "migration preview did not show schema version 1"
[[ "$preview_output" == *'Messages: 2'* ]] || fail "migration preview did not show two messages"
[[ "$preview_output" == *'No changes made.'* ]] || fail "migration preview did not say no changes were made"
[[ ! -e "$migration_dir/storage.key-id" ]] || fail "migration preview created a key identifier"
confirm_output="$(AETHERMAIL_DATA_DIR="$migration_dir" "$binary" storage migrate --confirm)" || fail "confirmed plaintext migration failed"
[[ "$confirm_output" == *'Migration complete.'* ]] || fail "confirmed migration did not report success"
[[ "$confirm_output" == *'Schema version: 2'* ]] || fail "confirmed migration did not reach schema version 2"
[[ "$confirm_output" == *'Messages: 2'* ]] || fail "confirmed migration did not report two messages"
[[ ! -e "$migration_dir/aethermail.sqlite.plaintext-old" ]] || fail "confirmed migration left the old plaintext database"
[[ ! -e "$migration_dir/aethermail.sqlite.encrypt-tmp" ]] || fail "confirmed migration left the temporary encrypted database"
[[ -f "$migration_dir/storage.key-id" ]] || fail "confirmed migration did not create a key identifier"
if LC_ALL=C grep -q 'SQLite format 3' "$migration_dir/aethermail.sqlite"; then
  fail "migrated database still contains SQLite magic text"
fi
if LC_ALL=C grep -q 'Keyring check subject' "$migration_dir/aethermail.sqlite"; then
  fail "migrated database still contains plaintext message text"
fi
migrated_show="$(AETHERMAIL_DATA_DIR="$migration_dir" "$binary" storage show account-1 m1)" || fail "reading migrated storage failed"
assert_message_output "$migrated_show" "migrated storage"

# Crash recovery for plaintext migration on the real Keychain.
crash_migrate_dir="$workdir/crash-migrate"
mkdir -p "$crash_migrate_dir"
cp "$fixture" "$crash_migrate_dir/aethermail.sqlite"
AETHERMAIL_DATA_DIR="$crash_migrate_dir" AETHERMAIL_CRASH_POINT=AfterRenameToOld "$binary" storage migrate --confirm </dev/null >/dev/null 2>&1 &
crashing_pid=$!
wait_for_crash_marker "$crash_migrate_dir/.crash-marker"
kill -9 "$crashing_pid" || fail "could not kill the crashing migration"
wait "$crashing_pid" 2>/dev/null || true
rm -f "$crash_migrate_dir/.crash-marker"
[[ ! -e "$crash_migrate_dir/aethermail.sqlite" ]] || fail "crash migration left an active database"
[[ -f "$crash_migrate_dir/aethermail.sqlite.plaintext-old" ]] || fail "crash migration did not leave the old plaintext database"
[[ -f "$crash_migrate_dir/aethermail.sqlite.encrypt-tmp" ]] || fail "crash migration did not leave the temporary encrypted database"
run_expect_failure "crash migration status" "$crash_migrate_dir" 'aethermail: local storage has an incomplete migration or extra database file'
if first_retry="$(AETHERMAIL_DATA_DIR="$crash_migrate_dir" "$binary" storage migrate --confirm 2>&1)"; then
  fail "crash migration first retry succeeded unexpectedly"
fi
[[ "$(printf '%s\n' "$first_retry" | tail -n 1)" == 'aethermail: storage migration did not complete; plaintext storage is still active' ]] || fail "crash migration first retry error was unexpected: $first_retry"
second_retry="$(AETHERMAIL_DATA_DIR="$crash_migrate_dir" "$binary" storage migrate --confirm)" || fail "crash migration second retry failed"
[[ "$second_retry" == *'Migration complete.'* ]] || fail "crash migration second retry did not report success"
[[ "$second_retry" == *'Messages: 2'* ]] || fail "crash migration second retry did not report two messages"
[[ ! -e "$crash_migrate_dir/aethermail.sqlite.plaintext-old" ]] || fail "crash migration retry left the old plaintext database"
[[ ! -e "$crash_migrate_dir/aethermail.sqlite.encrypt-tmp" ]] || fail "crash migration retry left the temporary encrypted database"
[[ -f "$crash_migrate_dir/storage.key-id" ]] || fail "crash migration retry did not create a key identifier"
crash_migrated_show="$(AETHERMAIL_DATA_DIR="$crash_migrate_dir" "$binary" storage show account-1 m1)" || fail "reading crash-migrated storage failed"
assert_message_output "$crash_migrated_show" "crash-migrated storage"

# The final key and encrypted message must still work after all checks.
final_output="$("$binary" storage show account-1 m1)" || fail "reopening encrypted storage after fail-closed checks failed"
assert_message_output "$final_output" "final reopen"
[[ ! -e "$test_key_file" ]] || fail "the normal build created the test key file"

echo "macOS Keychain check passed with the normal build."
