#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Check that .well-known/security.txt has valid contact, expiry and policy fields.

The file follows RFC 9116. This check requires at least one http(s) Contact URL,
exactly one future Expires date and at least one http(s) Policy link.
"""

from datetime import datetime, timezone
from pathlib import Path
from urllib.parse import urlparse
import sys

ROOT = Path(__file__).resolve().parent.parent
SECURITY_TXT = ROOT / ".well-known" / "security.txt"


def is_http_url(value: str) -> bool:
    parsed = urlparse(value)
    return parsed.scheme in ("http", "https") and bool(parsed.netloc)


def parse_fields(text: str) -> tuple[dict[str, list[str]], list[str]]:
    fields: dict[str, list[str]] = {}
    errors: list[str] = []
    for number, raw_line in enumerate(text.splitlines(), 1):
        line = raw_line.strip()
        if not line or line.startswith("#"):
            continue
        name, separator, value = line.partition(":")
        if not separator:
            errors.append(f"line {number}: expected 'Name: value'")
            continue
        key = name.strip().lower()
        if not key:
            errors.append(f"line {number}: empty field name")
            continue
        fields.setdefault(key, []).append(value.strip())
    return fields, errors


def parse_expires(value: str) -> datetime | None:
    try:
        parsed = datetime.fromisoformat(value)
    except ValueError:
        return None
    if parsed.tzinfo is None:
        return None
    return parsed


def check() -> list[str]:
    if not SECURITY_TXT.exists():
        return [f"{SECURITY_TXT.relative_to(ROOT)}: file is missing"]

    try:
        text = SECURITY_TXT.read_text(encoding="utf-8")
    except OSError as error:
        return [f".well-known/security.txt: could not read file: {error}"]

    fields, errors = parse_fields(text)

    contacts = [value for value in fields.get("contact", []) if value]
    if not contacts:
        errors.append(".well-known/security.txt: missing Contact field")
    for value in contacts:
        if not is_http_url(value):
            errors.append(
                f".well-known/security.txt: Contact is not an http(s) URL: {value!r}"
            )

    expires_values = [value for value in fields.get("expires", []) if value]
    if not expires_values:
        errors.append(".well-known/security.txt: missing Expires field")
    elif len(expires_values) > 1:
        errors.append(".well-known/security.txt: Expires must appear once")
    else:
        expires = parse_expires(expires_values[0])
        if expires is None:
            errors.append(
                ".well-known/security.txt: Expires is not an ISO 8601 date "
                f"with a time zone: {expires_values[0]!r}"
            )
        elif expires.astimezone(timezone.utc) <= datetime.now(timezone.utc):
            errors.append(
                ".well-known/security.txt: Expires must be in the future: "
                f"{expires_values[0]}"
            )

    policies = [value for value in fields.get("policy", []) if value]
    if not policies:
        errors.append(".well-known/security.txt: missing Policy field")
    for value in policies:
        if not is_http_url(value):
            errors.append(
                f".well-known/security.txt: Policy is not an http(s) URL: {value!r}"
            )

    return errors


def main() -> int:
    errors = check()
    if errors:
        for error in errors:
            print(error, file=sys.stderr)
        print(
            f"security.txt check failed: {len(errors)} problem(s).",
            file=sys.stderr,
        )
        return 1
    print(
        "security.txt check passed: Contact URL, future Expires date and Policy "
        "link are valid."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
