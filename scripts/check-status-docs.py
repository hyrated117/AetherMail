#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Keep status documents aligned with features in the code.

Code markers detect each feature. docs/security/controls.md remains the source
of truth for control status and detail. This check fails when a feature exists
in the code but a status document does not mention it, or repeats an old claim
that the feature does not exist.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CHECKED_DOCS = (
    "README.md",
    "ROADMAP.md",
    "SECURITY.md",
    "CHANGELOG.md",
    "docs/roadmap.md",
    "docs/threat-model.md",
    "docs/review-status.md",
    "docs/security/controls.md",
)

# Current status, design and review documents that do not need to describe
# every feature, but must not repeat stale claims about features that exist.
STALE_CLAIM_DOCS = (
    "CONSTITUTION.md",
    "docs/storage.md",
    "docs/architecture.md",
    "docs/architecture/overview.md",
    "docs/public-review-publication-runbook.md",
    "docs/superpowers/specs/2026-12-17-sync-layer-design.md",
    "docs/superpowers/reviews/2026-12-17-sync-layer-public-review-request.md",
    "docs/superpowers/reviews/2026-12-17-open-source-component-decisions.md",
    "docs/superpowers/reviews/2026-12-17-open-source-component-public-review-request.md",
    "docs/superpowers/reviews/2026-12-15-slice-3-licence-notice-review/README.md",
)

# Each entry has a feature name, code markers, a description pattern and old
# claims that must not return while the feature exists.
FEATURES = (
    (
        "terminal UI",
        (
            ("crates/app/Cargo.toml", "ratatui"),
            ("crates/app/src/tui.rs", "CrosstermBackend"),
        ),
        r"\b(?:terminal\s+(?:ui|interface|application|client)|tui)\b",
        (
            r"\bdoes not contain\b[^.;]*\b(?:tui|terminal ui)\b",
            r"\bno\b[^.;]*\b(?:tui|terminal ui)\b[^.;]*\b(?:exists?|code)\b",
        ),
    ),
    (
        "encrypted storage",
        (
            ("Cargo.toml", "bundled-sqlcipher-vendored-openssl"),
            ("crates/storage/src/database.rs", "open_encrypted"),
        ),
        r"\bsqlcipher\b",
        (
            r"(?:^|[.!?]\s+|[-*+]\s+)(?:the )?(?:local )?(?:sqlite )?(?:store|storage) is unencrypted\b",
            r"\ban unencrypted local sqlite storage layer\b",
            r"\bencryption (?:remains|is|stays) (?:roadmap|future) work\b",
            r"\bmarks?\b[^.]*\bsqlite (?:store|storage) as unencrypted\b",
            r"\bmarks?\b[^.]*\bencrypted (?:local )?storage as roadmap\b",
            r"(?:^|[.!?]\s+|[-*+]\s+)(?:the\s+)?(?:current\s+)?(?:local\s+)?(?:sqlite\s+)?(?:store|storage)\s+(?:is|stays|remains)\s+plaintext\b",
            r"\bslice\s+3\s+encryption\s+is\s+not\s+implemented\b",
            r"\bencryption\s+is\s+not\s+implemented(?:\s+yet)?\b",
            r"\b(?:(?:stay|stays|remains)\s+)?blocked\s+until\s+encrypted\s+(?:local\s+)?storage\s+is\s+implemented\s+and\s+verified\b",
            r"\bbefore encrypted storage is verified\b",
        ),
    ),
    (
        "key backup and rotation",
        (
            ("crates/security/src/backup.rs", "export_backup_file"),
            ("crates/core/src/lib.rs", "backup_storage_key_file"),
            ("crates/core/src/lib.rs", "rotate_storage_key"),
        ),
        r"\b(?:key backup|key rotation|recovery phrase|backup file)\b",
        (
            r"\bkey backup\b[^.;]*\bdo(?:es)? not exist\b",
            r"\bkey backup\b[^.;]*\b(?:is|are) not done\b",
            r"\bkey rotation, key backup or recovery\b",
            r"\bno key backup or rotation\b",
        ),
    ),
    (
        "wired OS credential store",
        (("crates/core/src/lib.rs", "open_default_secret_store()"),),
        r"\b(?:credential store|secret store|keychain|credential manager)\b",
        (
            r"\bnot(?: yet)? wired into\b[^.;]*\b(?:core|cli|startup)\b",
            r"\bno command or startup flow uses\b",
        ),
    ),
)


def read(relative: str) -> str:
    path = ROOT / relative
    if not path.exists():
        return ""
    return path.read_text(encoding="utf-8", errors="replace")


def normalize(text: str) -> str:
    return " ".join(text.split())


def feature_exists(markers: tuple[tuple[str, str], ...]) -> bool:
    return all(marker in read(path) for path, marker in markers)


def stale_claim_errors(relative: str, text: str, active: list[tuple]) -> list[str]:
    errors: list[str] = []
    for name, _, _, stale_claims in active:
        for pattern in stale_claims:
            match = re.search(pattern, text, re.IGNORECASE)
            if match:
                errors.append(
                    f"{relative}: code has {name}, but the document repeats a "
                    f"stale claim: {match.group(0).strip(' .')!r}"
                )
    return errors


def check() -> list[str]:
    errors: list[str] = []
    active = [feature for feature in FEATURES if feature_exists(feature[1])]

    for relative in CHECKED_DOCS:
        if not (ROOT / relative).exists():
            errors.append(f"{relative}: file is missing")
            continue
        text = normalize(read(relative))
        for name, _, described_by, _ in active:
            if not re.search(described_by, text, re.IGNORECASE):
                errors.append(
                    f"{relative}: code has {name}, but the document does not describe it"
                )
        errors.extend(stale_claim_errors(relative, text, active))

    for relative in STALE_CLAIM_DOCS:
        if relative in CHECKED_DOCS:
            continue
        if not (ROOT / relative).exists():
            errors.append(f"{relative}: file is missing")
            continue
        errors.extend(stale_claim_errors(relative, normalize(read(relative)), active))
    return errors


def main() -> int:
    errors = check()
    if errors:
        for error in errors:
            print(error, file=sys.stderr)
        print(
            f"Status document check failed: {len(errors)} problem(s).",
            file=sys.stderr,
        )
        return 1
    print(
        f"Status documents match code features in {len(CHECKED_DOCS)} files; "
        f"{len(STALE_CLAIM_DOCS)} more files pass the stale-claim guard."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
