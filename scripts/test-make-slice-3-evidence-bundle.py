#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Tests for the slice 3 evidence bundle stale-value check."""

from __future__ import annotations

import importlib.util
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "make-slice-3-evidence-bundle.py"

sys.dont_write_bytecode = True


def load_script():
    spec = importlib.util.spec_from_file_location(
        "make_slice_3_evidence_bundle", SCRIPT
    )
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


class StaleBundleValueTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_script()

    def stale(self, text: str) -> list[str]:
        return self.module.stale_bundle_values(
            {"docs/review-example.md": text.encode("utf-8")}
        )

    def test_real_bundle_values_fail(self) -> None:
        full = "abc1234" + "d" * 33
        short = full[:7]
        sha256 = "e" * 64
        cases = {
            "bundle file": f"slice-3-review-evidence-{short}.tar.gz",
            "table commit": f"| Commit in the bundle | `{full}` (`{short}`) |",
            "message commit": f"- Commit: `{full}`",
            "command commit": (
                "python3 scripts/make-slice-3-evidence-bundle.py "
                f"--commit {short}"
            ),
            "status commit": f"offline bundle for commit `{short}`.",
            "table checksum": f"| Bundle SHA-256 | `{sha256}` |",
            "message checksum": f"- SHA-256: `{sha256}`",
        }
        for name, text in cases.items():
            with self.subTest(name=name):
                found = self.stale(text)
                self.assertEqual(len(found), 1)
                self.assertTrue(
                    found[0].startswith("docs/review-example.md: "), found[0]
                )

    def test_unrelated_artifact_hashes_pass(self) -> None:
        sha256 = "f" * 64
        text = f"sha256:{sha256}\nSHA-256 `{sha256}` matches SHA256SUMS.\n"
        self.assertEqual(self.stale(text), [])

    def test_placeholder_bundle_values_pass(self) -> None:
        text = (
            "| Commit in the bundle | `<bundle commit>` |\n"
            "| Bundle SHA-256 | `<bundle SHA-256>` |\n"
            "- File: `slice-3-review-evidence-<bundle commit>.tar.gz`\n"
            "- Commit: `<bundle commit>`\n"
            "- SHA-256: `<bundle SHA-256>`\n"
        )
        self.assertEqual(self.stale(text), [])


if __name__ == "__main__":
    unittest.main()
