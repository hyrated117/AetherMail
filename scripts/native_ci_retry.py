#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Helpers for the Native CI Retry workflow.

This module holds the filters that select a cancelled macOS ARM64 job and
guard the retry. Keeping them here lets the workflow and the tests use the
same code instead of duplicating jq programs.
"""

from __future__ import annotations

import argparse
import json
import sys
from typing import Any


def _jobs(payload: dict[str, Any]) -> list[dict[str, Any]]:
    return list(payload.get("jobs") or [])


def _runs(payload: dict[str, Any]) -> list[dict[str, Any]]:
    return list(payload.get("workflow_runs") or [])


def target_job_id(payload: Any) -> int | None:
    """Return the cancelled macOS ARM64 job that never acquired a runner."""
    for job in _jobs(payload):
        name = str(job.get("name", ""))
        if (
            "macos-latest" in name
            and job.get("conclusion") == "cancelled"
            and (job.get("runner_id") or 0) == 0
        ):
            job_id = job.get("id")
            return int(job_id) if job_id is not None else None
    return None


def other_problem_count(payload: dict[str, Any], target_id: int) -> int:
    """Count jobs that are neither the target nor success/skipped."""
    count = 0
    for job in _jobs(payload):
        if job.get("id") == target_id:
            continue
        if job.get("conclusion") not in {"success", "skipped"}:
            count += 1
    return count


def newer_run_count(
    payload: Any, run_id: int, branch: str, repository: str
) -> int:
    """Count newer runs for the same branch and repository."""
    count = 0
    for run in _runs(payload):
        run_repository = run.get("head_repository")
        repository_name = ""
        if isinstance(run_repository, dict):
            repository_name = str(run_repository.get("full_name", ""))
        try:
            run_identifier = int(run.get("id"))
        except (TypeError, ValueError):
            continue
        if (
            run_identifier > run_id
            and run.get("head_branch") == branch
            and repository_name == repository
        ):
            count += 1
    return count


def _read_stdin() -> Any:
    return json.load(sys.stdin)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    subparsers = parser.add_subparsers(dest="command", required=True)

    subparsers.add_parser("target-job", help="print the target job id")

    other_parser = subparsers.add_parser(
        "other-problems", help="count other non-success/skipped jobs"
    )
    other_parser.add_argument("--target", type=int, required=True)

    newer_parser = subparsers.add_parser(
        "newer-runs", help="count newer runs for one branch and repository"
    )
    newer_parser.add_argument("--run-id", type=int, required=True)
    newer_parser.add_argument("--branch", required=True)
    newer_parser.add_argument("--repo", required=True)

    args = parser.parse_args(argv)

    if args.command == "target-job":
        job_id = target_job_id(_read_stdin())
        print("" if job_id is None else job_id)
        return 0

    if args.command == "other-problems":
        print(other_problem_count(_read_stdin(), args.target))
        return 0

    if args.command == "newer-runs":
        print(
            newer_run_count(
                _read_stdin(), args.run_id, args.branch, args.repo
            )
        )
        return 0

    parser.error(f"unknown command: {args.command}")
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
