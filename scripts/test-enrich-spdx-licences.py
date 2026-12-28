#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Tests for the SPDX declared licence update step."""

from __future__ import annotations

import importlib.util
import io
import json
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "enrich-spdx-licences.py"

sys.dont_write_bytecode = True


def load_script():
    spec = importlib.util.spec_from_file_location("enrich_spdx_licences", SCRIPT)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def package(
    name,
    version,
    license_declared="NOASSERTION",
    *,
    purl=None,
    spdx_id=None,
    **extra,
):
    result = {
        "name": name,
        "versionInfo": version,
        "licenseDeclared": license_declared,
        "SPDXID": spdx_id or f"SPDXRef-Package-{name}",
    }
    if purl is not None:
        result["externalRefs"] = [
            {
                "referenceCategory": "PACKAGE-MANAGER",
                "referenceType": "purl",
                "referenceLocator": purl,
            }
        ]
    result.update(extra)
    return result


class EnrichLicenceTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_script()

    def write_fixture(self, root: Path, packages, inventory_rows):
        spdx = root / "sbom.spdx.json"
        spdx.write_text(
            json.dumps({"spdxVersion": "SPDX-2.3", "packages": packages}),
            encoding="utf-8",
        )
        inventory = root / "release-crates.csv"
        rows = ["package,version,declared_license"]
        for name, version, license_declared in inventory_rows:
            rows.append(f"{name},{version},{license_declared}")
        inventory.write_text("\n".join(rows) + "\n", encoding="utf-8")
        return spdx, inventory

    def read_packages(self, spdx: Path) -> dict[str, dict]:
        document = json.loads(spdx.read_text(encoding="utf-8"))
        return {item["name"]: item for item in document["packages"]}

    def test_updates_noassertion_and_skips_other_entries(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            spdx, inventory = self.write_fixture(
                Path(raw),
                packages=[
                    package("serde", "1.0.230", purl="pkg:cargo/serde@1.0.230"),
                    package("autocfg", "1.5.2", purl="pkg:cargo/autocfg@1.5.2"),
                    package("aethermail-cli", "0.1.0"),
                    package(
                        "action",
                        "v1.0.0",
                        purl="pkg:github/owner/action@v1.0.0",
                    ),
                    package(
                        ".",
                        None,
                        spdx_id="SPDXRef-DocumentRoot-Directory-.",
                    ),
                ],
                inventory_rows=[("serde", "1.0.230", "MIT OR Apache-2.0")],
            )
            updated, matched = module.enrich(spdx, inventory)
            self.assertEqual(updated, 1)
            self.assertEqual(matched, 0)
            packages = self.read_packages(spdx)
            self.assertEqual(
                packages["serde"]["licenseDeclared"], "MIT OR Apache-2.0"
            )
            self.assertEqual(
                packages["autocfg"]["licenseDeclared"], "NOASSERTION"
            )
            self.assertEqual(
                packages["aethermail-cli"]["licenseDeclared"], "NOASSERTION"
            )
            self.assertEqual(packages["action"]["licenseDeclared"], "NOASSERTION")
            self.assertEqual(packages["."]["licenseDeclared"], "NOASSERTION")

    def test_keeps_matching_and_fills_empty_or_none(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            spdx, inventory = self.write_fixture(
                Path(raw),
                packages=[
                    package(
                        "serde",
                        "1.0.230",
                        " MIT  OR  Apache-2.0 ",
                        purl="pkg:cargo/serde@1.0.230",
                    ),
                    package(
                        "empty",
                        "1.0.0",
                        "",
                        purl="pkg:cargo/empty@1.0.0",
                    ),
                    package(
                        "none",
                        "1.0.0",
                        "NONE",
                        purl="pkg:cargo/none@1.0.0",
                    ),
                ],
                inventory_rows=[
                    ("serde", "1.0.230", "MIT OR Apache-2.0"),
                    ("empty", "1.0.0", "MIT"),
                    ("none", "1.0.0", "Apache-2.0"),
                ],
            )
            updated, matched = module.enrich(spdx, inventory)
            self.assertEqual(updated, 2)
            self.assertEqual(matched, 1)
            packages = self.read_packages(spdx)
            self.assertEqual(packages["empty"]["licenseDeclared"], "MIT")
            self.assertEqual(packages["none"]["licenseDeclared"], "Apache-2.0")

    def test_conflicting_declared_licence_fails_without_changes(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            spdx, inventory = self.write_fixture(
                Path(raw),
                packages=[
                    package(
                        "serde",
                        "1.0.230",
                        "Apache-2.0",
                        purl="pkg:cargo/serde@1.0.230",
                    )
                ],
                inventory_rows=[("serde", "1.0.230", "MIT OR Apache-2.0")],
            )
            before = spdx.read_bytes()
            with self.assertRaises(ValueError):
                module.enrich(spdx, inventory)
            self.assertEqual(spdx.read_bytes(), before)

    def test_update_is_idempotent(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            spdx, inventory = self.write_fixture(
                Path(raw),
                packages=[package("serde", "1.0.230", purl="pkg:cargo/serde@1.0.230")],
                inventory_rows=[("serde", "1.0.230", "MIT OR Apache-2.0")],
            )
            self.assertEqual(module.enrich(spdx, inventory), (1, 0))
            self.assertEqual(module.enrich(spdx, inventory), (0, 1))

    def test_invalid_input_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            spdx, inventory = self.write_fixture(
                root, packages=[], inventory_rows=[("serde", "1.0.230", "MIT")]
            )
            spdx.write_text("not json", encoding="utf-8")
            with self.assertRaises(ValueError):
                module.enrich(spdx, inventory)
            spdx.write_text('{"spdxVersion": "SPDX-2.3", "packages": []}', encoding="utf-8")
            inventory.write_text("package,version\nserde,1.0.230\n", encoding="utf-8")
            with self.assertRaises(ValueError):
                module.enrich(spdx, inventory)

    def test_main_exit_codes(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            spdx, inventory = self.write_fixture(
                Path(raw),
                packages=[package("serde", "1.0.230", purl="pkg:cargo/serde@1.0.230")],
                inventory_rows=[("serde", "1.0.230", "MIT OR Apache-2.0")],
            )
            stdout = io.StringIO()
            with redirect_stdout(stdout):
                code = module.main(
                    [str(spdx), "--inventory", str(inventory)]
                )
            self.assertEqual(code, 0)
            self.assertIn("set declared licence on 1 package", stdout.getvalue())

            spdx, inventory = self.write_fixture(
                Path(raw),
                packages=[package("serde", "1.0.230", "MIT", purl="pkg:cargo/serde@1.0.230")],
                inventory_rows=[("serde", "1.0.230", "Apache-2.0")],
            )
            stderr = io.StringIO()
            with redirect_stderr(stderr):
                code = module.main(
                    [str(spdx), "--inventory", str(inventory)]
                )
            self.assertEqual(code, 1)
            self.assertIn("conflicts", stderr.getvalue())


if __name__ == "__main__":
    unittest.main()
