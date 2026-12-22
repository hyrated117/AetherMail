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
  if [[ -n "$original_default" ]]; then
    security default-keychain -d user -s "$original_default" >/dev/null 2>&1 || true
  fi
  if [[ -n "$unusable_keychain" ]]; then
    security delete-keychain "$unusable_keychain" >/dev/null 2>&1 || true
  fi
  rm -rf "$workdir"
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

# Migration preview must report no plaintext database for an encrypted store.
migration_output="$("$binary" storage migrate 2>&1)" || true
[[ "$migration_output" == *'no plaintext database needs migration'* ]] || fail "migration preview on encrypted store was unexpected: $migration_output"

# The original key and encrypted message must still work after the failures.
final_output="$("$binary" storage show account-1 m1)" || fail "reopening encrypted storage after fail-closed checks failed"
assert_message_output "$final_output" "final reopen"
[[ ! -e "$test_key_file" ]] || fail "the normal build created the test key file"

echo "macOS Keychain check passed with the normal build."
