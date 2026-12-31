#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Tests for the Native CI Retry target and guard helpers."""

from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "native_ci_retry.py"

spec = importlib.util.spec_from_file_location("native_ci_retry", SCRIPT)
assert spec is not None and spec.loader is not None
native_ci_retry = importlib.util.module_from_spec(spec)
spec.loader.exec_module(native_ci_retry)

MACOS_ARM64_JOB = "Format, lint, build and test on macos-latest"
MACOS_INTEL_JOB = "Format, lint, build and test on macos-15-intel"
WINDOWS_JOB = "Format, lint, build and test on windows-latest"
BRANCH = "feature/native-retry"
REPO = "owner/repo"


def make_job(
    job_id: int,
    name: str,
    conclusion: str | None,
    runner_id: int | None = 0,
) -> dict:
    return {
        "id": job_id,
        "name": name,
        "conclusion": conclusion,
        "runner_id": runner_id,
    }


def make_jobs() -> list[dict]:
    return [
        make_job(10, WINDOWS_JOB, "success", 5),
        make_job(11, MACOS_ARM64_JOB, "cancelled", 0),
        make_job(12, MACOS_INTEL_JOB, "skipped", None),
    ]


def make_run(run_id: int, branch: str = BRANCH, repo: str = REPO) -> dict:
    return {
        "id": run_id,
        "head_branch": branch,
        "head_repository": {"full_name": repo},
    }


class NativeRetryFilterTests(unittest.TestCase):
    def test_target_selects_cancelled_macos_job_without_runner(self) -> None:
        for runner_id in (0, None):
            jobs = make_jobs()
            jobs[1]["runner_id"] = runner_id
            with self.subTest(runner_id=runner_id):
                self.assertEqual(
                    native_ci_retry.target_job_id({"jobs": jobs}), 11
                )
        jobs = make_jobs()
        del jobs[1]["runner_id"]
        self.assertEqual(native_ci_retry.target_job_id({"jobs": jobs}), 11)

    def test_target_rejects_acquired_runner(self) -> None:
        jobs = make_jobs()
        jobs[1]["runner_id"] = 42
        self.assertIsNone(native_ci_retry.target_job_id({"jobs": jobs}))

    def test_target_rejects_wrong_state_or_runner_label(self) -> None:
        for conclusion in ("success", "failure", "timed_out", "skipped"):
            jobs = make_jobs()
            jobs[1]["conclusion"] = conclusion
            with self.subTest(conclusion=conclusion):
                self.assertIsNone(
                    native_ci_retry.target_job_id({"jobs": jobs})
                )
        for name in (MACOS_INTEL_JOB, WINDOWS_JOB):
            jobs = make_jobs()
            jobs[1]["name"] = name
            with self.subTest(name=name):
                self.assertIsNone(
                    native_ci_retry.target_job_id({"jobs": jobs})
                )

    def test_other_guard_allows_target_and_success_or_skipped_jobs(self) -> None:
        self.assertEqual(
            native_ci_retry.other_problem_count({"jobs": make_jobs()}, 11), 0
        )

    def test_other_guard_counts_other_problem_jobs(self) -> None:
        for conclusion in ("failure", "cancelled", "timed_out", None):
            jobs = make_jobs()
            jobs[0]["conclusion"] = conclusion
            with self.subTest(conclusion=conclusion):
                self.assertEqual(
                    native_ci_retry.other_problem_count({"jobs": jobs}, 11), 1
                )
        jobs = make_jobs()
        jobs[0]["conclusion"] = "failure"
        jobs[2]["conclusion"] = "cancelled"
        self.assertEqual(
            native_ci_retry.other_problem_count({"jobs": jobs}, 11), 2
        )

    def test_newer_guard_ignores_current_and_older_runs(self) -> None:
        self.assertEqual(
            native_ci_retry.newer_run_count(
                {"workflow_runs": [make_run(100), make_run(90)]},
                100,
                BRANCH,
                REPO,
            ),
            0,
        )

    def test_newer_guard_detects_newer_run_same_branch_and_repo(self) -> None:
        self.assertEqual(
            native_ci_retry.newer_run_count(
                {"workflow_runs": [make_run(101), make_run(100)]},
                100,
                BRANCH,
                REPO,
            ),
            1,
        )

    def test_newer_guard_ignores_other_branch_or_repository(self) -> None:
        runs = [
            make_run(100),
            make_run(101, branch="other-branch"),
            make_run(102, repo="fork/repo"),
            {
                "id": 103,
                "head_branch": BRANCH,
                "head_repository": None,
            },
        ]
        self.assertEqual(
            native_ci_retry.newer_run_count(
                {"workflow_runs": runs}, 100, BRANCH, REPO
            ),
            0,
        )

    def test_cli_target_job(self) -> None:
        result = subprocess.run(
            [sys.executable, str(SCRIPT), "target-job"],
            input=json.dumps({"jobs": make_jobs()}),
            text=True,
            capture_output=True,
            check=True,
        )
        self.assertEqual(result.stdout.strip(), "11")

    def test_cli_other_problems(self) -> None:
        result = subprocess.run(
            [
                sys.executable,
                str(SCRIPT),
                "other-problems",
                "--target",
                "11",
            ],
            input=json.dumps({"jobs": make_jobs()}),
            text=True,
            capture_output=True,
            check=True,
        )
        self.assertEqual(result.stdout.strip(), "0")

    def test_cli_newer_runs(self) -> None:
        result = subprocess.run(
            [
                sys.executable,
                str(SCRIPT),
                "newer-runs",
                "--run-id",
                "100",
                "--branch",
                BRANCH,
                "--repo",
                REPO,
            ],
            input=json.dumps(
                {"workflow_runs": [make_run(101), make_run(100)]}
            ),
            text=True,
            capture_output=True,
            check=True,
        )
        self.assertEqual(result.stdout.strip(), "1")


if __name__ == "__main__":
    unittest.main()
