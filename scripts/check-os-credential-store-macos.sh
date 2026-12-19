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
trap 'rm -rf "$workdir"' EXIT

data_dir="$workdir/data"
test_key_file="$workdir/ignored-test-key.json"
mkdir -p "$data_dir"
export AETHERMAIL_DATA_DIR="$data_dir"
export AETHERMAIL_TEST_KEY_FILE="$test_key_file"

message='{"id":"m1","account_id":"account-1","folder":"INBOX","remote_uid":"uid-1","subject":"Keyring check subject","sender":"sender@example.com","recipients":"recipient@example.com","body":"Keyring check body","received_at":"2026-12-19T10:00:00Z","is_read":false}'
printf '%s' "$message" | "$binary" storage add >/dev/null || fail "storage add failed"

show_output="$("$binary" storage show account-1 m1)" || fail "reopening encrypted storage in a new process failed"
printf '%s\n' "$show_output" | grep -Fq 'Subject: Keyring check subject' || fail "reopened storage did not return the subject"
printf '%s\n' "$show_output" | grep -Fq 'Keyring check body' || fail "reopened storage did not return the body"
[[ ! -e "$test_key_file" ]] || fail "the normal build created the test key file"

echo "macOS Keychain check passed with the normal build."
