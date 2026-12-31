#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Fixture tests for the Native CI Retry jq target and guard filters."""

from __future__ import annotations

import json
import re
import subprocess
import textwrap
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WORKFLOW = ROOT / ".github" / "workflows" / "native-retry.yml"

TARGET_FILTER_RE = re.compile(
    r"""job_id=\$\(jq -r '(.*?)' <<<"\$jobs"\)""", re.DOTALL
)
OTHER_FILTER_RE = re.compile(
    r"""other_problems=\$\(jq --argjson target "\$job_id" '(.*?)' <<<"\$jobs"\)""",
    re.DOTALL,
)
NEWER_FILTER_RE = re.compile(
    r"""newer_runs=\$\(jq --argjson run_id "\$RUN_ID" --arg branch "\$HEAD_BRANCH" --arg repo "\$HEAD_REPO" '(.*?)' <<<"\$runs"\)""",
    re.DOTALL,
)

MACOS_ARM64_JOB = "Format, lint, build and test on macos-latest"
MACOS_INTEL_JOB = "Format, lint, build and test on macos-15-intel"
WINDOWS_JOB = "Format, lint, build and test on windows-latest"
BRANCH = "feature/native-retry"
REPO = "owner/repo"


def extract_filter(workflow: str, pattern: re.Pattern[str], label: str) -> str:
    match = pattern.search(workflow)
    if match is None:
        raise AssertionError(f"{label} jq filter not found in {WORKFLOW}")
    return textwrap.dedent(match.group(1)).strip()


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
    @classmethod
    def setUpClass(cls) -> None:
        workflow = WORKFLOW.read_text(encoding="utf-8")
        cls.target_filter = extract_filter(workflow, TARGET_FILTER_RE, "target")
        cls.other_filter = extract_filter(workflow, OTHER_FILTER_RE, "other-jobs guard")
        cls.newer_filter = extract_filter(workflow, NEWER_FILTER_RE, "newer-run guard")

    def run_jq(self, program: str, data: dict, *args: str) -> str:
        result = subprocess.run(
            ["jq", *args, program],
            input=json.dumps(data),
            text=True,
            capture_output=True,
            check=False,
        )
        if result.returncode != 0:
            self.fail(f"jq failed ({result.returncode}): {result.stderr.strip()}")
        return result.stdout.strip()

    def run_other_guard(self, jobs: list[dict], target: int = 11) -> int:
        return int(
            self.run_jq(
                self.other_filter,
                {"jobs": jobs},
                "--argjson",
                "target",
                str(target),
            )
        )

    def run_newer_guard(self, runs: list[dict], run_id: int = 100) -> int:
        return int(
            self.run_jq(
                self.newer_filter,
                {"workflow_runs": runs},
                "--argjson",
                "run_id",
                str(run_id),
                "--arg",
                "branch",
                BRANCH,
                "--arg",
                "repo",
                REPO,
            )
        )

    def test_target_selects_cancelled_macos_job_without_runner(self) -> None:
        for runner_id in (0, None):
            jobs = make_jobs()
            jobs[1]["runner_id"] = runner_id
            with self.subTest(runner_id=runner_id):
                self.assertEqual(
                    self.run_jq(self.target_filter, {"jobs": jobs}, "-r"), "11"
                )
        jobs = make_jobs()
        del jobs[1]["runner_id"]
        self.assertEqual(self.run_jq(self.target_filter, {"jobs": jobs}, "-r"), "11")

    def test_target_rejects_acquired_runner(self) -> None:
        jobs = make_jobs()
        jobs[1]["runner_id"] = 42
        self.assertEqual(self.run_jq(self.target_filter, {"jobs": jobs}, "-r"), "")

    def test_target_rejects_wrong_state_or_runner_label(self) -> None:
        for conclusion in ("success", "failure", "timed_out", "skipped"):
            jobs = make_jobs()
            jobs[1]["conclusion"] = conclusion
            with self.subTest(conclusion=conclusion):
                self.assertEqual(
                    self.run_jq(self.target_filter, {"jobs": jobs}, "-r"), ""
                )
        for name in (MACOS_INTEL_JOB, WINDOWS_JOB):
            jobs = make_jobs()
            jobs[1]["name"] = name
            with self.subTest(name=name):
                self.assertEqual(
                    self.run_jq(self.target_filter, {"jobs": jobs}, "-r"), ""
                )

    def test_other_guard_allows_target_and_success_or_skipped_jobs(self) -> None:
        self.assertEqual(self.run_other_guard(make_jobs()), 0)

    def test_other_guard_counts_other_problem_jobs(self) -> None:
        for conclusion in ("failure", "cancelled", "timed_out", None):
            jobs = make_jobs()
            jobs[0]["conclusion"] = conclusion
            with self.subTest(conclusion=conclusion):
                self.assertEqual(self.run_other_guard(jobs), 1)
        jobs = make_jobs()
        jobs[0]["conclusion"] = "failure"
        jobs[2]["conclusion"] = "cancelled"
        self.assertEqual(self.run_other_guard(jobs), 2)

    def test_newer_guard_ignores_current_and_older_runs(self) -> None:
        self.assertEqual(self.run_newer_guard([make_run(100), make_run(90)]), 0)

    def test_newer_guard_detects_newer_run_same_branch_and_repo(self) -> None:
        self.assertEqual(self.run_newer_guard([make_run(101), make_run(100)]), 1)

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
        self.assertEqual(self.run_newer_guard(runs), 0)


if __name__ == "__main__":
    unittest.main()
