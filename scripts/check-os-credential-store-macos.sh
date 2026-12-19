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
  local pattern="$3"
  local output
  if output="$(AETHERMAIL_DATA_DIR="$target_dir" "$binary" status 2>&1)"; then
    fail "$label: startup succeeded"
  fi
  if ! printf '%s\n' "$output" | grep -Eq "$pattern"; then
    fail "$label: unexpected error: $output"
  fi
}

assert_message_output() {
  local output="$1"
  local label="$2"
  printf '%s\n' "$output" | grep -Fq 'Subject: Keyring check subject' || fail "$label did not return the subject"
  printf '%s\n' "$output" | grep -Fq 'Keyring check body' || fail "$label did not return the body"
}

[[ "$(uname -s)" == "Darwin" ]] || fail "this check must run on macOS"

binary="target/debug/aethermail"
[[ -x "$binary" ]] || fail "normal build binary not found or not executable: $binary"

# The production app must not include the test-only file store feature.
tree_output="$(cargo tree --locked -p aethermail-app --edges normal -e features)" || fail "cargo tree failed"
if printf '%s\n' "$tree_output" | grep -Fq 'feature "test-keys"'; then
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

# A missing key entry must stop startup and must not create a replacement key.
missing_dir="$workdir/missing-key"
mkdir -p "$missing_dir"
cp "$data_dir"/aethermail.sqlite* "$missing_dir/"
missing_key_id="v1:$(uuidgen | tr -d '-' | tr '[:upper:]' '[:lower:]')"
printf '%s' "$missing_key_id" > "$missing_dir/storage.key-id"
missing_pattern='^aethermail: database key is missing; restore the key or a backup$'
for attempt in 1 2; do
  run_expect_failure "missing key attempt $attempt" "$missing_dir" "$missing_pattern"
done
[[ "$(<"$missing_dir/storage.key-id")" == "$missing_key_id" ]] || fail "missing key check replaced the key identifier"
cmp -s "$data_dir/aethermail.sqlite" "$missing_dir/aethermail.sqlite" || fail "missing key check changed the database"

# An unusable default Keychain must stop startup and must not replace the
# existing key. macOS can report a corrupt Keychain as NoStorageAccess (fixed
# denied error) or as another Keychain error such as errSecAuthFailed, which
# apple-native-keyring-store maps to PlatformFailure (fixed failure error).
# Accept either fixed credential-store error and check that nothing changed.
unusable_keychain="$workdir/unusable.keychain-db"
key_id_before_unusable="$(<"$data_dir/storage.key-id")"
cp "$data_dir/aethermail.sqlite" "$workdir/before-unusable-keychain.sqlite"
security create-keychain -p "aethermail-check" "$unusable_keychain" >/dev/null || fail "could not create temporary Keychain"
security default-keychain -d user -s "$unusable_keychain" >/dev/null || fail "could not select temporary Keychain"
printf 'invalid' > "$unusable_keychain"
unusable_pattern='^aethermail: (operating system denied access to the credential store|operating system credential store failed)$'
run_expect_failure "unusable Keychain" "$data_dir" "$unusable_pattern"
security default-keychain -d user -s "$original_default" >/dev/null || fail "could not restore the default macOS Keychain"
original_default=""
[[ "$(<"$data_dir/storage.key-id")" == "$key_id_before_unusable" ]] || fail "unusable Keychain check replaced the key identifier"
cmp -s "$workdir/before-unusable-keychain.sqlite" "$data_dir/aethermail.sqlite" || fail "unusable Keychain check changed the database"

# The original key and encrypted message must still work after the failures.
final_output="$("$binary" storage show account-1 m1)" || fail "reopening encrypted storage after fail-closed checks failed"
assert_message_output "$final_output" "final reopen"
[[ ! -e "$test_key_file" ]] || fail "the normal build created the test key file"

echo "macOS Keychain check passed with the normal build."
