#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Tests for scripts/check-spdx-sbom.py helper and check functions."""

from __future__ import annotations

import contextlib
import importlib.util
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock
from urllib.parse import quote

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "check-spdx-sbom.py"
SYFT_FIXTURE = ROOT / "scripts" / "fixtures" / "syft-spdx-1.57.2.json"

sys.dont_write_bytecode = True


def load_script():
    spec = importlib.util.spec_from_file_location("check_spdx_sbom", SCRIPT)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def write_lock(path: Path, packages: list[tuple[str, str, bool]]) -> None:
    lines = ["version = 4", ""]
    for name, version, third_party in packages:
        lines.append("[[package]]")
        lines.append(f'name = "{name}"')
        lines.append(f'version = "{version}"')
        if third_party:
            lines.append('source = "registry+https://github.com/rust-lang/crates.io-index"')
            lines.append('checksum = "' + "0" * 64 + '"')
        lines.append("")
    path.write_text("\n".join(lines), encoding="utf-8")


def write_inventory(path: Path, rows: list[tuple[str, str]]) -> None:
    lines = ["package,version"]
    lines.extend(f"{name},{version}" for name, version in rows)
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def spdx_entry(
    name: str, version: str, *, purl: str | None = None
) -> dict[str, object]:
    if purl is None:
        purl = f"pkg:cargo/{quote(name)}@{quote(version)}"
    entry: dict[str, object] = {"name": name, "versionInfo": version}
    if purl:
        entry["externalRefs"] = [
            {
                "referenceCategory": "PACKAGE-MANAGER",
                "referenceType": "purl",
                "referenceLocator": purl,
            }
        ]
    return entry


def write_spdx(path: Path, entries: list[dict[str, object]]) -> None:
    path.write_text(
        json.dumps({"spdxVersion": "SPDX-2.3", "packages": entries}),
        encoding="utf-8",
    )


class SpdxSbomTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_script()
        cls.sqlcipher = "420.0.0+sqlcipher-4.20.0-sqlite-3.54.1-libtomcrypt-1.18.2"
        cls.openssl = "300.6.1+3.6.3"

    def base_lock(self) -> list[tuple[str, str, bool]]:
        return [
            ("sqlcipher-src", self.sqlcipher, True),
            ("openssl-src", self.openssl, True),
            ("release-crate", "1.2.3", True),
            ("lockfile-only-crate", "2.0.0", True),
            ("aethermail-app", "0.1.0", False),
        ]

    def base_inventory(self) -> list[tuple[str, str]]:
        return [
            ("sqlcipher-src", self.sqlcipher),
            ("openssl-src", self.openssl),
            ("release-crate", "1.2.3"),
        ]

    def base_entries(self) -> list[dict[str, object]]:
        return [
            spdx_entry("sqlcipher-src", self.sqlcipher),
            spdx_entry("openssl-src", self.openssl),
            spdx_entry("release-crate", "1.2.3"),
        ]

    def run_with_paths(
        self, lock: Path, inventory: Path, spdx: Path
    ) -> tuple[int, str, str]:
        stdout = io.StringIO()
        stderr = io.StringIO()
        argv = [
            "check-spdx-sbom.py",
            str(lock),
            str(spdx),
            "--release-inventory",
            str(inventory),
        ]
        with (
            mock.patch.object(sys, "argv", argv),
            contextlib.redirect_stdout(stdout),
            contextlib.redirect_stderr(stderr),
        ):
            try:
                status = self.module.main()
            except SystemExit as error:
                status = int(error.code)
        return status, stdout.getvalue(), stderr.getvalue()

    def run_main(
        self,
        directory: Path,
        lock_packages: list[tuple[str, str, bool]],
        inventory_rows: list[tuple[str, str]],
        spdx_entries: list[dict[str, object]],
    ) -> tuple[int, str, str]:
        lock = directory / "Cargo.lock"
        inventory = directory / "release-crates.csv"
        spdx = directory / "sbom.spdx.json"
        write_lock(lock, lock_packages)
        write_inventory(inventory, inventory_rows)
        write_spdx(spdx, spdx_entries)
        return self.run_with_paths(lock, inventory, spdx)

    def write_fixture_inputs(self, directory: Path) -> tuple[Path, Path]:
        lock = directory / "Cargo.lock"
        inventory = directory / "release-crates.csv"
        write_lock(
            lock,
            [
                ("sqlcipher-src", self.sqlcipher, True),
                ("openssl-src", self.openssl, True),
                ("aead", "0.6.1", True),
                ("rsqlite-vfs", "0.2.0", True),
            ],
        )
        write_inventory(
            inventory,
            [
                ("sqlcipher-src", self.sqlcipher),
                ("openssl-src", self.openssl),
                ("aead", "0.6.1"),
            ],
        )
        return lock, inventory

    def test_all_release_components_match_and_non_cargo_packages_are_ignored(self) -> None:
        entries = self.base_entries() + [
            spdx_entry("lockfile-only-crate", "2.0.0"),
            spdx_entry("aethermail-app", "0.1.0"),
            spdx_entry("not-a-crate", "9.9.9", purl=""),
        ]
        with tempfile.TemporaryDirectory() as raw:
            status, stdout, stderr = self.run_main(
                Path(raw), self.base_lock(), self.base_inventory(), entries
            )
        self.assertEqual(status, 0, stderr)
        self.assertIn("SPDX SBOM check passed:", stdout)
        self.assertIn(
            "Full SPDX SBOM coverage check passed: 3 release components and versions "
            "match Cargo.lock and the release inventory.",
            stdout,
        )

    def test_missing_release_component_fails(self) -> None:
        entries = self.base_entries()[:-1]
        with tempfile.TemporaryDirectory() as raw:
            status, _, stderr = self.run_main(
                Path(raw), self.base_lock(), self.base_inventory(), entries
            )
        self.assertEqual(status, 1)
        self.assertIn("missing release components: release-crate 1.2.3", stderr)

    def test_release_component_with_unknown_version_fails(self) -> None:
        entries = self.base_entries()[:-1] + [spdx_entry("release-crate", "9.9.9")]
        with tempfile.TemporaryDirectory() as raw:
            status, _, stderr = self.run_main(
                Path(raw), self.base_lock(), self.base_inventory(), entries
            )
        self.assertEqual(status, 1)
        self.assertIn(
            "SPDX SBOM has cargo package release-crate 9.9.9 that is not in Cargo.lock",
            stderr,
        )

    def test_release_component_with_other_lock_version_fails(self) -> None:
        entries = self.base_entries()[:-1] + [spdx_entry("release-crate", "0.9.0")]
        lock_packages = self.base_lock() + [("release-crate", "0.9.0", True)]
        with tempfile.TemporaryDirectory() as raw:
            status, _, stderr = self.run_main(
                Path(raw), lock_packages, self.base_inventory(), entries
            )
        self.assertEqual(status, 1)
        self.assertIn("missing release components: release-crate 1.2.3", stderr)

    def test_extra_cargo_package_not_in_lock_fails(self) -> None:
        entries = self.base_entries() + [spdx_entry("ghost-crate", "0.1.0")]
        with tempfile.TemporaryDirectory() as raw:
            status, _, stderr = self.run_main(
                Path(raw), self.base_lock(), self.base_inventory(), entries
            )
        self.assertEqual(status, 1)
        self.assertIn(
            "SPDX SBOM has cargo package ghost-crate 0.1.0 that is not in Cargo.lock",
            stderr,
        )

    def test_inventory_entry_not_in_lock_fails(self) -> None:
        entries = self.base_entries() + [spdx_entry("ghost-crate", "0.1.0")]
        with tempfile.TemporaryDirectory() as raw:
            status, _, stderr = self.run_main(
                Path(raw),
                self.base_lock(),
                self.base_inventory() + [("ghost-crate", "0.1.0")],
                entries,
            )
        self.assertEqual(status, 1)
        self.assertIn(
            "release inventory entry ghost-crate 0.1.0 is not a third-party "
            "package in Cargo.lock",
            stderr,
        )

    def test_duplicate_spdx_cargo_entry_fails(self) -> None:
        entries = self.base_entries() + [spdx_entry("release-crate", "1.2.3")]
        with tempfile.TemporaryDirectory() as raw:
            status, _, stderr = self.run_main(
                Path(raw), self.base_lock(), self.base_inventory(), entries
            )
        self.assertEqual(status, 1)
        self.assertIn(
            "SPDX SBOM has 2 entries for cargo package release-crate 1.2.3; "
            "expected exactly one",
            stderr,
        )

    def test_cargo_purl_version_must_match_version_info(self) -> None:
        entries = self.base_entries()[:-1] + [
            spdx_entry("release-crate", "1.2.3", purl="pkg:cargo/release-crate@9.9.9")
        ]
        with tempfile.TemporaryDirectory() as raw:
            status, _, stderr = self.run_main(
                Path(raw), self.base_lock(), self.base_inventory(), entries
            )
        self.assertEqual(status, 1)
        self.assertIn(
            "SPDX versionInfo for release-crate is '1.2.3'; "
            "cargo purl version is '9.9.9'",
            stderr,
        )

    def test_required_sqlcipher_version_mismatch_fails(self) -> None:
        entries = self.base_entries()
        entries[0] = spdx_entry("sqlcipher-src", "421.0.0")
        with tempfile.TemporaryDirectory() as raw:
            status, _, stderr = self.run_main(
                Path(raw), self.base_lock(), self.base_inventory(), entries
            )
        self.assertEqual(status, 1)
        self.assertIn("SPDX versionInfo for sqlcipher-src is '421.0.0'", stderr)

    def test_real_syft_spdx_fixture_passes(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            lock, inventory = self.write_fixture_inputs(Path(raw))
            status, stdout, stderr = self.run_with_paths(
                lock, inventory, SYFT_FIXTURE
            )
        self.assertEqual(status, 0, stderr)
        self.assertIn(
            "Full SPDX SBOM coverage check passed: 3 release components and versions "
            "match Cargo.lock and the release inventory.",
            stdout,
        )

    def test_real_syft_spdx_fixture_missing_release_fails(self) -> None:
        document = json.loads(SYFT_FIXTURE.read_text(encoding="utf-8"))
        document["packages"] = [
            package
            for package in document["packages"]
            if package.get("name") != "aead"
        ]
        with tempfile.TemporaryDirectory() as raw:
            directory = Path(raw)
            lock, inventory = self.write_fixture_inputs(directory)
            spdx = directory / "real-spdx.json"
            spdx.write_text(json.dumps(document), encoding="utf-8")
            status, _, stderr = self.run_with_paths(lock, inventory, spdx)
        self.assertEqual(status, 1)
        self.assertIn("missing release components: aead 0.6.1", stderr)


if __name__ == "__main__":
    unittest.main()
