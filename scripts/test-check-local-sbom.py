#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Tests for scripts/check-local-sbom.py with temporary Git repositories."""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.dont_write_bytecode = True

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "check-local-sbom.py"
CHECK_SCRIPT = ROOT / "scripts" / "check-spdx-sbom.py"
SPDX_METADATA = ROOT / "scripts" / "spdx_metadata.py"
INVENTORY = (
    "docs/superpowers/reviews/2026-12-15-slice-3-licence-notice-review/"
    "inventory/release-crates.csv"
)
SQLCIPHER = "420.0.0+sqlcipher-4.20.0-sqlite-3.54.1-libtomcrypt-1.18.2"
OPENSSL = "300.6.1+3.6.3"
ZERO = "0" * 64


def write_source_tree(repository: Path) -> None:
    (repository / "scripts").mkdir(parents=True)
    (repository / ".gitignore").write_text(
        "/target/\n/dist/\n", encoding="utf-8"
    )
    shutil.copy2(SCRIPT, repository / "scripts" / SCRIPT.name)
    shutil.copy2(CHECK_SCRIPT, repository / "scripts" / CHECK_SCRIPT.name)
    shutil.copy2(SPDX_METADATA, repository / "scripts" / SPDX_METADATA.name)
    (repository / "Cargo.lock").write_text(
        "version = 4\n\n"
        "[[package]]\n"
        'name = "sqlcipher-src"\n'
        f'version = "{SQLCIPHER}"\n'
        'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
        f'checksum = "{ZERO}"\n\n'
        "[[package]]\n"
        'name = "openssl-src"\n'
        f'version = "{OPENSSL}"\n'
        'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
        f'checksum = "{ZERO}"\n\n'
        "[[package]]\n"
        'name = "release-crate"\n'
        'version = "1.2.3"\n'
        'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
        f'checksum = "{ZERO}"\n',
        encoding="utf-8",
    )
    inventory = repository / INVENTORY
    inventory.parent.mkdir(parents=True)
    inventory.write_text(
        "package,version\n"
        f"sqlcipher-src,{SQLCIPHER}\n"
        f"openssl-src,{OPENSSL}\n"
        "release-crate,1.2.3\n",
        encoding="utf-8",
    )
    run_git(repository, "init", "-q")
    run_git(repository, "add", ".")
    run_git(
        repository,
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.com",
        "commit",
        "-qm",
        "initial",
    )


def run_git(repository: Path, *args: str) -> str:
    result = subprocess.run(
        ["git", *args],
        cwd=repository,
        text=True,
        capture_output=True,
        check=True,
    )
    return result.stdout.strip()


def write_fake_syft(path: Path) -> None:
    path.write_text(
        f"""#!/usr/bin/env python3
import json
import os
import sys

version = os.environ.get("FAKE_SYFT_VERSION", "1.57.2")
if sys.argv[1:4] == ["version", "-o", "json"]:
    print(json.dumps({{"application": "syft", "version": version}}))
    sys.exit(0)
if sys.argv[1] != "scan":
    sys.exit(2)
scan_path = next(arg[4:] for arg in sys.argv[2:] if arg.startswith("dir:"))
if os.path.exists(os.path.join(scan_path, "target")):
    sys.exit(3)
output = next(
    arg.split("=", 1)[1]
    for arg in sys.argv[2:]
    if arg.startswith("spdx-json=")
)
commit = os.environ["SYFT_SOURCE_NAME"].split("@", 1)[1]

def entry(name, version):
    return {{
        "name": name,
        "versionInfo": version,
        "externalRefs": [{{
            "referenceCategory": "PACKAGE-MANAGER",
            "referenceType": "purl",
            "referenceLocator": f"pkg:cargo/{{name}}@{{version}}",
        }}],
    }}

document = {{
    "spdxVersion": "SPDX-2.3",
    "name": f"aethermail@{{commit}}",
    "creationInfo": {{
        "creators": ["Organization: Anchore, Inc", f"Tool: syft-{{version}}"]
    }},
    "packages": [
        entry("sqlcipher-src", {SQLCIPHER!r}),
        entry("openssl-src", {OPENSSL!r}),
        entry("release-crate", "1.2.3"),
    ],
}}
with open(output, "w", encoding="utf-8") as handle:
    json.dump(document, handle)
""",
        encoding="utf-8",
    )
    path.chmod(0o755)


class CheckLocalSbomTests(unittest.TestCase):
    def prepare(
        self, raw: Path
    ) -> tuple[Path, Path, Path]:
        repository = raw / "repository"
        repository.mkdir()
        write_source_tree(repository)
        fake_syft = raw / "fake-syft"
        write_fake_syft(fake_syft)
        output = raw / "output.spdx.json"
        return repository, fake_syft, output

    def run_command(
        self,
        repository: Path,
        fake_syft: Path,
        output: Path,
        *,
        version: str = "1.57.2",
    ) -> subprocess.CompletedProcess[str]:
        environment = os.environ.copy()
        environment["FAKE_SYFT_VERSION"] = version
        return subprocess.run(
            [
                sys.executable,
                str(repository / "scripts" / SCRIPT.name),
                "--syft",
                str(fake_syft),
                "--output",
                str(output),
            ],
            cwd=repository,
            env=environment,
            text=True,
            capture_output=True,
            check=False,
        )

    def test_clean_tree_sbom_is_generated_and_validated(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            directory = Path(raw)
            repository, fake_syft, output = self.prepare(directory)
            (repository / "target").mkdir()
            (repository / "target" / "ignored.txt").write_text(
                "ignored\n", encoding="utf-8"
            )
            commit = run_git(repository, "rev-parse", "HEAD")
            result = self.run_command(repository, fake_syft, output)
            document = json.loads(output.read_text(encoding="utf-8"))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("SPDX SBOM check passed", result.stdout)
        self.assertIn("Clean-tree SPDX SBOM passed", result.stdout)
        self.assertEqual(document["name"], f"aethermail@{commit}")

    def test_wrong_syft_version_fails(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            directory = Path(raw)
            repository, fake_syft, output = self.prepare(directory)
            result = self.run_command(
                repository, fake_syft, output, version="1.58.0"
            )
            exists = output.exists()
        self.assertEqual(result.returncode, 1)
        self.assertIn("needs Syft v1.57.2", result.stderr)
        self.assertFalse(exists)

    def test_dirty_tree_fails(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            directory = Path(raw)
            repository, fake_syft, output = self.prepare(directory)
            lock = repository / "Cargo.lock"
            lock.write_text(
                lock.read_text(encoding="utf-8") + "\n", encoding="utf-8"
            )
            result = self.run_command(repository, fake_syft, output)
        self.assertEqual(result.returncode, 1)
        self.assertIn("working tree is not clean", result.stderr)

    def test_untracked_file_fails(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            directory = Path(raw)
            repository, fake_syft, output = self.prepare(directory)
            (repository / "untracked.txt").write_text(
                "new\n", encoding="utf-8"
            )
            result = self.run_command(repository, fake_syft, output)
        self.assertEqual(result.returncode, 1)
        self.assertIn("working tree is not clean", result.stderr)


if __name__ == "__main__":
    unittest.main()
