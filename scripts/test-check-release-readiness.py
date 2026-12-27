#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Tests for scripts/check-release-readiness.py."""

from __future__ import annotations

import contextlib
import importlib.util
import io
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "check-release-readiness.py"
COMMIT = "a" * 40

sys.dont_write_bytecode = True


def load_script():
    spec = importlib.util.spec_from_file_location("release_readiness", SCRIPT)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def make_workspace(root: Path, *, app_version: str | None = None) -> None:
    (root / "scripts").mkdir(parents=True)
    (root / "crates" / "app").mkdir(parents=True)
    shutil.copy2(SCRIPT, root / "scripts" / SCRIPT.name)
    (root / "Cargo.toml").write_text(
        '[workspace.package]\nversion = "0.1.0"\n', encoding="utf-8"
    )
    version_line = (
        "version.workspace = true"
        if app_version is None
        else f'version = "{app_version}"'
    )
    (root / "crates" / "app" / "Cargo.toml").write_text(
        '[package]\nname = "aethermail-app"\n' f"{version_line}\n",
        encoding="utf-8",
    )


class ReleaseReadinessTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_script()
        cls.ci_path = ".github/workflows/ci.yml"
        cls.codeql_path = ".github/workflows/codeql.yml"
        cls.ci_jobs = [
            {"name": name, "conclusion": "success"}
            for name in cls.module.REQUIRED_WORKFLOWS[cls.ci_path]
        ]
        cls.codeql_jobs = [
            {"name": name, "conclusion": "success"}
            for name in cls.module.REQUIRED_WORKFLOWS[cls.codeql_path]
        ]

    def run_cli(
        self, root: Path, *args: str
    ) -> subprocess.CompletedProcess[str]:
        env = dict(os.environ)
        env.pop("GITHUB_TOKEN", None)
        return subprocess.run(
            [sys.executable, str(root / "scripts" / SCRIPT.name), *args],
            cwd=root,
            env=env,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=False,
        )

    def test_app_version_resolves_workspace_and_literal(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            make_workspace(root)
            self.assertEqual(self.module.resolve_app_version(root), "0.1.0")
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            make_workspace(root, app_version="0.2.0")
            self.assertEqual(self.module.resolve_app_version(root), "0.2.0")

    def test_tag_mismatch_fails_before_github(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            make_workspace(root)
            result = self.run_cli(
                root, "--tag", "v0.2.0", "--commit", COMMIT
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(
                "does not match aethermail-app version 0.1.0", result.stderr
            )

    def test_matching_tag_requires_token(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            make_workspace(root)
            result = self.run_cli(
                root, "--tag", "v0.1.0", "--commit", COMMIT
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("Set GITHUB_TOKEN", result.stderr)

    def test_invalid_commit_fails(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            make_workspace(root)
            result = self.run_cli(
                root, "--tag", "v0.1.0", "--commit", "abc"
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("full 40-character SHA", result.stderr)

    def test_latest_run_for_workflow_passes_and_uses_newest(self) -> None:
        runs = [
            {
                "id": 10,
                "path": self.ci_path,
                "head_sha": COMMIT,
                "status": "completed",
                "conclusion": "failure",
            },
            {
                "id": 20,
                "path": self.ci_path,
                "head_sha": COMMIT,
                "status": "completed",
                "conclusion": "success",
            },
            {"id": 30, "path": self.codeql_path, "head_sha": COMMIT},
        ]
        with mock.patch.object(
            self.module, "fetch_jobs", return_value=self.ci_jobs
        ) as fetch_jobs:
            run_id = self.module.check_workflow_run(
                "owner/repo",
                COMMIT,
                "token",
                self.ci_path,
                self.module.REQUIRED_WORKFLOWS[self.ci_path],
                runs,
            )
        self.assertEqual(run_id, 20)
        fetch_jobs.assert_called_once_with("owner/repo", 20, "token")

    def test_failed_or_unfinished_run_fails(self) -> None:
        for fields, message in (
            ({"status": "in_progress", "conclusion": None}, "not complete"),
            ({"status": "completed", "conclusion": "failure"}, "did not pass"),
        ):
            run = {
                "id": 20,
                "path": self.ci_path,
                "head_sha": COMMIT,
                **fields,
            }
            with mock.patch.object(
                self.module, "fetch_jobs"
            ) as fetch_jobs:
                with self.assertRaisesRegex(ValueError, message):
                    self.module.check_workflow_run(
                        "owner/repo",
                        COMMIT,
                        "token",
                        self.ci_path,
                        self.module.REQUIRED_WORKFLOWS[self.ci_path],
                        [run],
                    )
                fetch_jobs.assert_not_called()

    def test_missing_or_failed_required_job_fails(self) -> None:
        required = self.module.REQUIRED_WORKFLOWS[self.ci_path]
        with self.assertRaisesRegex(ValueError, "missing required job"):
            self.module.check_required_jobs(
                self.ci_path, 20, self.ci_jobs[:-1], required
            )
        failed = [dict(job) for job in self.ci_jobs]
        failed[0]["conclusion"] = "skipped"
        with self.assertRaisesRegex(ValueError, "did not pass"):
            self.module.check_required_jobs(
                self.ci_path, 20, failed, required
            )

    def test_missing_workflow_run_fails(self) -> None:
        with self.assertRaisesRegex(ValueError, "No .* run found"):
            self.module.latest_workflow_run([], self.ci_path, COMMIT)

    def test_main_passes_with_fake_github_data(self) -> None:
        runs = [
            {
                "id": 20,
                "path": self.ci_path,
                "head_sha": COMMIT,
                "status": "completed",
                "conclusion": "success",
            },
            {
                "id": 30,
                "path": self.codeql_path,
                "head_sha": COMMIT,
                "status": "completed",
                "conclusion": "success",
            },
        ]

        def fake_fetch_jobs(repo: str, run_id: int, token: str):
            self.assertEqual((repo, token), ("owner/repo", "test-token"))
            return {
                20: self.ci_jobs,
                30: self.codeql_jobs,
            }[run_id]

        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            make_workspace(root)
            with (
                mock.patch.object(self.module, "ROOT", root),
                mock.patch.dict(os.environ, {"GITHUB_TOKEN": "test-token"}),
                mock.patch.object(
                    self.module, "fetch_runs", return_value=runs
                ),
                mock.patch.object(
                    self.module, "fetch_jobs", side_effect=fake_fetch_jobs
                ),
                mock.patch.object(
                    sys,
                    "argv",
                    [
                        "check-release-readiness.py",
                        "--tag",
                        "v0.1.0",
                        "--commit",
                        COMMIT,
                        "--repo",
                        "owner/repo",
                    ],
                ),
                contextlib.redirect_stdout(io.StringIO()) as output,
            ):
                self.assertEqual(self.module.main(), 0)
        self.assertIn("matches aethermail-app version 0.1.0", output.getvalue())
        self.assertIn("passed required CI, licence and security checks", output.getvalue())


if __name__ == "__main__":
    unittest.main()
