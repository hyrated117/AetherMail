#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Tests for the full SPDX SBOM coverage check."""

from __future__ import annotations

import importlib.util
import io
import json
import shutil
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "check-spdx-sbom.py"
ENRICH = ROOT / "scripts" / "enrich-spdx-licences.py"
REAL_FIXTURE = ROOT / "scripts" / "fixtures" / "syft-1.58.0-trimmed.spdx.json"

sys.dont_write_bytecode = True


def load_script():
    spec = importlib.util.spec_from_file_location("check_spdx_sbom", SCRIPT)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def load_enrich():
    spec = importlib.util.spec_from_file_location("enrich_spdx_licences", ENRICH)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def spdx_package(name, version, license_declared, *, purl=None):
    package = {
        "name": name,
        "versionInfo": version,
        "licenseDeclared": license_declared,
    }
    if purl is not None:
        package["externalRefs"] = [
            {
                "referenceCategory": "PACKAGE-MANAGER",
                "referenceType": "purl",
                "referenceLocator": purl,
            }
        ]
    return package


class SbomCoverageTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_script()

    def write_fixture(
        self,
        root: Path,
        *,
        lock_packages: list[dict],
        inventory_rows: list[tuple[str, str, str]],
        sbom_packages: list[dict],
        spdx_version: str = "SPDX-2.3",
    ) -> tuple[Path, Path, Path]:
        lock_lines = []
        for package in lock_packages:
            lock_lines.append("[[package]]")
            lock_lines.append(f'name = "{package["name"]}"')
            lock_lines.append(f'version = "{package["version"]}"')
            if package.get("source"):
                lock_lines.append(f'source = "{package["source"]}"')
            if package.get("checksum"):
                lock_lines.append(f'checksum = "{package["checksum"]}"')
            lock_lines.append("")
        lock_path = root / "Cargo.lock"
        lock_path.write_text("\n".join(lock_lines), encoding="utf-8")

        inventory_path = root / "release-crates.csv"
        rows = ["package,version,declared_license"]
        for name, version, license_declared in inventory_rows:
            rows.append(f"{name},{version},{license_declared}")
        inventory_path.write_text("\n".join(rows) + "\n", encoding="utf-8")

        spdx_path = root / "sbom.spdx.json"
        spdx_path.write_text(
            json.dumps(
                {
                    "spdxVersion": spdx_version,
                    "packages": sbom_packages,
                }
            ),
            encoding="utf-8",
        )
        return lock_path, inventory_path, spdx_path

    def passing_fixture(self, root: Path):
        return self.write_fixture(
            root,
            lock_packages=[
                {
                    "name": "serde",
                    "version": "1.0.230",
                    "source": "registry+https://github.com/rust-lang/crates.io-index",
                    "checksum": "a" * 64,
                },
                {
                    "name": "lockfile-only",
                    "version": "0.1.0",
                    "source": "registry+https://github.com/rust-lang/crates.io-index",
                    "checksum": "b" * 64,
                },
                {"name": "aethermail-cli", "version": "0.1.0"},
            ],
            inventory_rows=[("serde", "1.0.230", "MIT OR Apache-2.0")],
            sbom_packages=[
                spdx_package(
                    "serde",
                    "1.0.230",
                    "MIT OR Apache-2.0",
                    purl="pkg:cargo/serde@1.0.230",
                ),
                spdx_package(
                    "lockfile-only",
                    "0.1.0",
                    "MIT",
                    purl="pkg:cargo/lockfile-only@0.1.0",
                ),
                spdx_package("aethermail-cli", "0.1.0", "Apache-2.0"),
            ],
        )

    def test_full_coverage_passes(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            lock, inventory, spdx = self.passing_fixture(Path(raw))
            errors, lock_count, release_count, sbom_count = module.check(
                lock, inventory, spdx
            )
            self.assertEqual(errors, [])
            self.assertEqual(lock_count, 2)
            self.assertEqual(release_count, 1)
            self.assertEqual(sbom_count, 3)

    def test_release_component_missing_from_sbom_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            lock, inventory, spdx = self.write_fixture(
                root,
                lock_packages=[
                    {
                        "name": "serde",
                        "version": "1.0.230",
                        "source": "registry+https://github.com/rust-lang/crates.io-index",
                    }
                ],
                inventory_rows=[("serde", "1.0.230", "MIT OR Apache-2.0")],
                sbom_packages=[
                    spdx_package(
                        "lockfile-only",
                        "0.1.0",
                        "MIT",
                        purl="pkg:cargo/lockfile-only@0.1.0",
                    )
                ],
            )
            errors, _, _, _ = module.check(lock, inventory, spdx)
            self.assertTrue(
                any(
                    "release component serde 1.0.230 is missing from the SPDX SBOM"
                    in error
                    for error in errors
                )
            )

    def test_release_version_mismatch_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            lock, inventory, spdx = self.write_fixture(
                root,
                lock_packages=[
                    {
                        "name": "serde",
                        "version": "1.0.230",
                        "source": "registry+https://github.com/rust-lang/crates.io-index",
                    }
                ],
                inventory_rows=[("serde", "1.0.230", "MIT OR Apache-2.0")],
                sbom_packages=[
                    spdx_package(
                        "serde",
                        "1.0.229",
                        "MIT OR Apache-2.0",
                        purl="pkg:cargo/serde@1.0.229",
                    )
                ],
            )
            errors, _, _, _ = module.check(lock, inventory, spdx)
            self.assertTrue(
                any(
                    "does not match SPDX SBOM versions: 1.0.229" in error
                    for error in errors
                )
            )

    def test_release_lock_version_mismatch_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            lock, inventory, spdx = self.write_fixture(
                root,
                lock_packages=[
                    {
                        "name": "serde",
                        "version": "1.0.229",
                        "source": "registry+https://github.com/rust-lang/crates.io-index",
                    }
                ],
                inventory_rows=[("serde", "1.0.230", "MIT OR Apache-2.0")],
                sbom_packages=[
                    spdx_package(
                        "serde",
                        "1.0.229",
                        "MIT OR Apache-2.0",
                        purl="pkg:cargo/serde@1.0.229",
                    )
                ],
            )
            errors, _, _, _ = module.check(lock, inventory, spdx)
            self.assertTrue(
                any(
                    "release component serde 1.0.230 does not match Cargo.lock "
                    "versions: 1.0.229" in error
                    for error in errors
                )
            )

    def test_release_component_missing_from_lock_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            lock, inventory, spdx = self.write_fixture(
                root,
                lock_packages=[
                    {
                        "name": "serde",
                        "version": "1.0.230",
                        "source": "registry+https://github.com/rust-lang/crates.io-index",
                    }
                ],
                inventory_rows=[("missing", "1.0.0", "MIT")],
                sbom_packages=[
                    spdx_package(
                        "serde",
                        "1.0.230",
                        "MIT OR Apache-2.0",
                        purl="pkg:cargo/serde@1.0.230",
                    ),
                    spdx_package(
                        "missing", "1.0.0", "MIT", purl="pkg:cargo/missing@1.0.0"
                    ),
                ],
            )
            errors, _, _, _ = module.check(lock, inventory, spdx)
            self.assertTrue(
                any(
                    "release component missing 1.0.0 is missing from Cargo.lock"
                    in error
                    for error in errors
                )
            )

    def test_declared_licence_mismatch_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            lock, inventory, spdx = self.write_fixture(
                root,
                lock_packages=[
                    {
                        "name": "serde",
                        "version": "1.0.230",
                        "source": "registry+https://github.com/rust-lang/crates.io-index",
                    }
                ],
                inventory_rows=[("serde", "1.0.230", "MIT OR Apache-2.0")],
                sbom_packages=[
                    spdx_package(
                        "serde",
                        "1.0.230",
                        "MIT",
                        purl="pkg:cargo/serde@1.0.230",
                    )
                ],
            )
            errors, _, _, _ = module.check(lock, inventory, spdx)
            self.assertTrue(
                any(
                    "declared licence 'MIT'; expected 'MIT OR Apache-2.0'" in error
                    for error in errors
                )
            )

    def test_noassertion_licence_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            lock, inventory, spdx = self.write_fixture(
                root,
                lock_packages=[
                    {
                        "name": "serde",
                        "version": "1.0.230",
                        "source": "registry+https://github.com/rust-lang/crates.io-index",
                    }
                ],
                inventory_rows=[("serde", "1.0.230", "MIT OR Apache-2.0")],
                sbom_packages=[
                    spdx_package(
                        "serde",
                        "1.0.230",
                        "NOASSERTION",
                        purl="pkg:cargo/serde@1.0.230",
                    )
                ],
            )
            errors, _, _, _ = module.check(lock, inventory, spdx)
            self.assertTrue(any("NOASSERTION" in error for error in errors))

    def test_extra_sbom_entry_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            lock, inventory, spdx = self.write_fixture(
                root,
                lock_packages=[
                    {
                        "name": "serde",
                        "version": "1.0.230",
                        "source": "registry+https://github.com/rust-lang/crates.io-index",
                    }
                ],
                inventory_rows=[("serde", "1.0.230", "MIT OR Apache-2.0")],
                sbom_packages=[
                    spdx_package(
                        "serde",
                        "1.0.230",
                        "MIT OR Apache-2.0",
                        purl="pkg:cargo/serde@1.0.230",
                    ),
                    spdx_package(
                        "extra", "9.9.9", "MIT", purl="pkg:cargo/extra@9.9.9"
                    ),
                ],
            )
            errors, _, _, _ = module.check(lock, inventory, spdx)
            self.assertEqual(len(errors), 1)
            self.assertIn("extra SPDX SBOM entry extra 9.9.9", errors[0])

    def test_non_cargo_package_is_ignored(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            lock, inventory, spdx = self.passing_fixture(root)
            document = json.loads(spdx.read_text(encoding="utf-8"))
            document["packages"].append(
                spdx_package(
                    "libssl",
                    "3.0.0",
                    "OpenSSL",
                    purl="pkg:deb/debian/libssl@3.0.0",
                )
            )
            spdx.write_text(json.dumps(document), encoding="utf-8")
            errors, _, _, sbom_count = module.check(lock, inventory, spdx)
            self.assertEqual(errors, [])
            self.assertEqual(sbom_count, 3)

    def test_lock_package_missing_from_sbom_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            lock, inventory, spdx = self.write_fixture(
                root,
                lock_packages=[
                    {
                        "name": "serde",
                        "version": "1.0.230",
                        "source": "registry+https://github.com/rust-lang/crates.io-index",
                    },
                    {
                        "name": "lockfile-only",
                        "version": "0.1.0",
                        "source": "registry+https://github.com/rust-lang/crates.io-index",
                    },
                ],
                inventory_rows=[("serde", "1.0.230", "MIT OR Apache-2.0")],
                sbom_packages=[
                    spdx_package(
                        "serde",
                        "1.0.230",
                        "MIT OR Apache-2.0",
                        purl="pkg:cargo/serde@1.0.230",
                    )
                ],
            )
            errors, _, _, _ = module.check(lock, inventory, spdx)
            self.assertEqual(len(errors), 1)
            self.assertIn(
                "Cargo.lock package lockfile-only 0.1.0 is missing from the SPDX SBOM",
                errors[0],
            )

    def test_duplicate_sbom_entry_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            lock, inventory, spdx = self.passing_fixture(root)
            document = json.loads(spdx.read_text(encoding="utf-8"))
            document["packages"].append(
                spdx_package(
                    "serde",
                    "1.0.230",
                    "MIT OR Apache-2.0",
                    purl="pkg:cargo/serde@1.0.230",
                )
            )
            spdx.write_text(json.dumps(document), encoding="utf-8")
            errors, _, _, _ = module.check(lock, inventory, spdx)
            self.assertEqual(len(errors), 1)
            self.assertIn("duplicate SPDX SBOM entry for serde 1.0.230", errors[0])

    def test_workspace_version_mismatch_in_sbom_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            lock, inventory, spdx = self.write_fixture(
                root,
                lock_packages=[
                    {
                        "name": "serde",
                        "version": "1.0.230",
                        "source": "registry+https://github.com/rust-lang/crates.io-index",
                    },
                    {"name": "aethermail-cli", "version": "0.1.0"},
                ],
                inventory_rows=[("serde", "1.0.230", "MIT OR Apache-2.0")],
                sbom_packages=[
                    spdx_package(
                        "serde",
                        "1.0.230",
                        "MIT OR Apache-2.0",
                        purl="pkg:cargo/serde@1.0.230",
                    ),
                    spdx_package("aethermail-cli", "0.2.0", "Apache-2.0"),
                ],
            )
            errors, _, _, _ = module.check(lock, inventory, spdx)
            self.assertTrue(
                any(
                    "does not match Cargo.lock workspace versions: 0.1.0" in error
                    for error in errors
                )
            )

    def test_cargo_purl_version_encoding_is_decoded(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            version = "300.6.1+3.6.3"
            lock, inventory, spdx = self.write_fixture(
                root,
                lock_packages=[
                    {
                        "name": "openssl-src",
                        "version": version,
                        "source": "registry+https://github.com/rust-lang/crates.io-index",
                    }
                ],
                inventory_rows=[("openssl-src", version, "MIT/Apache-2.0")],
                sbom_packages=[
                    spdx_package(
                        "openssl-src",
                        version,
                        "MIT/Apache-2.0",
                        purl="pkg:cargo/openssl-src@300.6.1%2B3.6.3",
                    )
                ],
            )
            errors, _, _, _ = module.check(lock, inventory, spdx)
            self.assertEqual(errors, [])

    def test_purl_name_mismatch_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            lock, inventory, spdx = self.write_fixture(
                root,
                lock_packages=[
                    {
                        "name": "serde",
                        "version": "1.0.230",
                        "source": "registry+https://github.com/rust-lang/crates.io-index",
                    }
                ],
                inventory_rows=[("serde", "1.0.230", "MIT OR Apache-2.0")],
                sbom_packages=[
                    spdx_package(
                        "serde",
                        "1.0.230",
                        "MIT OR Apache-2.0",
                        purl="pkg:cargo/other@1.0.230",
                    )
                ],
            )
            with self.assertRaises(ValueError):
                module.check(lock, inventory, spdx)

    def test_malformed_spdx_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            lock, inventory, spdx = self.passing_fixture(root)
            for text in ("not json", "{}", '{"spdxVersion": "SPDX-2.3", "packages": {}}'):
                spdx.write_text(text, encoding="utf-8")
                with self.assertRaises(ValueError):
                    module.check(lock, inventory, spdx)

    def test_invalid_inventory_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            lock, inventory, spdx = self.passing_fixture(root)
            inventory.write_text(
                "package,version\nserde,1.0.230\n", encoding="utf-8"
            )
            with self.assertRaises(ValueError):
                module.check(lock, inventory, spdx)
            inventory.write_text(
                "package,version,declared_license\n"
                "serde,1.0.230,MIT\nserde,1.0.230,MIT\n",
                encoding="utf-8",
            )
            with self.assertRaises(ValueError):
                module.check(lock, inventory, spdx)

    def test_main_success_and_failure(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            lock, inventory, spdx = self.passing_fixture(root)
            stdout = io.StringIO()
            with redirect_stdout(stdout):
                code = module.main(
                    [str(lock), str(spdx), "--inventory", str(inventory)]
                )
            self.assertEqual(code, 0)
            self.assertIn("SPDX SBOM check passed", stdout.getvalue())

            document = json.loads(spdx.read_text(encoding="utf-8"))
            document["packages"].append(
                spdx_package("extra", "9.9.9", "MIT", purl="pkg:cargo/extra@9.9.9")
            )
            spdx.write_text(json.dumps(document), encoding="utf-8")
            stderr = io.StringIO()
            with redirect_stderr(stderr):
                code = module.main(
                    [str(lock), str(spdx), "--inventory", str(inventory)]
                )
            self.assertEqual(code, 1)
            self.assertIn("extra SPDX SBOM entry extra 9.9.9", stderr.getvalue())


class RealSyftFixtureTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_script()
        cls.enrich_module = load_enrich()

    def make_fixture_support(self, root: Path):
        lock = root / "Cargo.lock"
        lock.write_text(
            "[[package]]\n"
            'name = "serde"\n'
            'version = "1.0.230"\n'
            'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
            f'checksum = "{"a" * 64}"\n\n'
            "[[package]]\n"
            'name = "autocfg"\n'
            'version = "1.5.2"\n'
            'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
            f'checksum = "{"b" * 64}"\n\n'
            "[[package]]\n"
            'name = "aethermail-cli"\n'
            'version = "0.1.0"\n',
            encoding="utf-8",
        )
        inventory = root / "release-crates.csv"
        inventory.write_text(
            "package,version,declared_license\n"
            "serde,1.0.230,MIT OR Apache-2.0\n",
            encoding="utf-8",
        )
        spdx = root / "sbom.spdx.json"
        shutil.copyfile(REAL_FIXTURE, spdx)
        return lock, inventory, spdx

    def test_fixture_is_real_syft_format_with_noassertion_licence(self) -> None:
        document = json.loads(REAL_FIXTURE.read_text(encoding="utf-8"))
        self.assertEqual(document["spdxVersion"], "SPDX-2.3")
        self.assertIn("syft-1.58.0", document["creationInfo"]["creators"][1])
        names = [package["name"] for package in document["packages"]]
        self.assertIn(".", names)
        self.assertIn("serde", names)
        self.assertIn("aethermail-cli", names)
        self.assertIn("EmbarkStudios/cargo-deny-action", names)
        for package in document["packages"]:
            if package["name"] in ("serde", "autocfg"):
                self.assertEqual(package["licenseDeclared"], "NOASSERTION")
                self.assertTrue(
                    any(
                        ref["referenceType"] == "purl"
                        and ref["referenceLocator"].startswith("pkg:cargo/")
                        for ref in package["externalRefs"]
                    )
                )

    def test_raw_real_syft_sbom_fails_on_noassertion_licence(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            lock, inventory, spdx = self.make_fixture_support(Path(raw))
            errors, lock_count, release_count, sbom_count = module.check(
                lock, inventory, spdx
            )
            self.assertEqual(lock_count, 2)
            self.assertEqual(release_count, 1)
            self.assertEqual(sbom_count, 3)
            self.assertEqual(len(errors), 1)
            self.assertIn("release component serde 1.0.230", errors[0])
            self.assertIn("NOASSERTION", errors[0])

    def test_real_syft_sbom_passes_after_licence_update(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            lock, inventory, spdx = self.make_fixture_support(root)
            updated, matched = self.enrich_module.enrich(spdx, inventory)
            self.assertEqual(updated, 1)
            self.assertEqual(matched, 0)
            errors, _, _, _ = module.check(lock, inventory, spdx)
            self.assertEqual(errors, [])
            document = json.loads(spdx.read_text(encoding="utf-8"))
            by_name = {package["name"]: package for package in document["packages"]}
            self.assertEqual(
                by_name["serde"]["licenseDeclared"], "MIT OR Apache-2.0"
            )
            self.assertEqual(by_name["autocfg"]["licenseDeclared"], "NOASSERTION")
            self.assertEqual(
                by_name["aethermail-cli"]["licenseDeclared"], "NOASSERTION"
            )
            self.assertEqual(
                by_name["EmbarkStudios/cargo-deny-action"]["licenseDeclared"],
                "NOASSERTION",
            )
            self.assertNotIn("versionInfo", by_name["."])

    def test_real_fixture_is_not_changed_by_tests(self) -> None:
        document = json.loads(REAL_FIXTURE.read_text(encoding="utf-8"))
        for package in document["packages"]:
            self.assertEqual(package["licenseDeclared"], "NOASSERTION")

    def test_real_fixture_missing_release_component_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            lock, inventory, spdx = self.make_fixture_support(Path(raw))
            document = json.loads(spdx.read_text(encoding="utf-8"))
            document["packages"] = [
                package
                for package in document["packages"]
                if package["name"] != "serde"
            ]
            spdx.write_text(json.dumps(document), encoding="utf-8")
            errors, _, _, sbom_count = module.check(lock, inventory, spdx)
            self.assertEqual(sbom_count, 2)
            self.assertEqual(len(errors), 1)
            self.assertIn(
                "release component serde 1.0.230 is missing from the SPDX SBOM",
                errors[0],
            )

    def test_real_fixture_extra_cargo_component_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            lock, inventory, spdx = self.make_fixture_support(Path(raw))
            self.assertEqual(self.enrich_module.enrich(spdx, inventory), (1, 0))
            document = json.loads(spdx.read_text(encoding="utf-8"))
            extra = next(
                package
                for package in document["packages"]
                if package["name"] == "serde"
            )
            extra = json.loads(json.dumps(extra))
            extra["name"] = "extra-crate"
            extra["SPDXID"] = "SPDXRef-Package-rust-crate-extra-crate-0000000000000000"
            extra["versionInfo"] = "9.9.9"
            extra["externalRefs"] = [
                {
                    "referenceCategory": "PACKAGE-MANAGER",
                    "referenceType": "purl",
                    "referenceLocator": "pkg:cargo/extra-crate@9.9.9",
                }
            ]
            document["packages"].append(extra)
            spdx.write_text(json.dumps(document), encoding="utf-8")
            errors, _, _, _ = module.check(lock, inventory, spdx)
            self.assertEqual(len(errors), 1)
            self.assertIn("extra SPDX SBOM entry extra-crate 9.9.9", errors[0])

    def test_real_fixture_wrong_declared_licence_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            lock, inventory, spdx = self.make_fixture_support(Path(raw))
            self.assertEqual(self.enrich_module.enrich(spdx, inventory), (1, 0))
            document = json.loads(spdx.read_text(encoding="utf-8"))
            for package in document["packages"]:
                if package["name"] == "serde":
                    package["licenseDeclared"] = "MIT"
            spdx.write_text(json.dumps(document), encoding="utf-8")
            errors, _, _, _ = module.check(lock, inventory, spdx)
            self.assertEqual(len(errors), 1)
            self.assertIn(
                "has SPDX declared licence 'MIT'; expected 'MIT OR Apache-2.0'",
                errors[0],
            )

    def test_real_fixture_wrong_version_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            lock, inventory, spdx = self.make_fixture_support(Path(raw))
            self.assertEqual(self.enrich_module.enrich(spdx, inventory), (1, 0))
            document = json.loads(spdx.read_text(encoding="utf-8"))
            for package in document["packages"]:
                if package["name"] == "serde":
                    package["versionInfo"] = "1.0.229"
                    for ref in package["externalRefs"]:
                        if ref["referenceType"] == "purl":
                            ref["referenceLocator"] = "pkg:cargo/serde@1.0.229"
            spdx.write_text(json.dumps(document), encoding="utf-8")
            errors, _, _, _ = module.check(lock, inventory, spdx)
            self.assertTrue(
                any(
                    "does not match SPDX SBOM versions: 1.0.229" in error
                    for error in errors
                )
            )
            self.assertTrue(
                any(
                    "does not match Cargo.lock versions: 1.0.230" in error
                    for error in errors
                )
            )


if __name__ == "__main__":
    unittest.main()
