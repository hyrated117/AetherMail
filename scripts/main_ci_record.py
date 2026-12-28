#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Load and check the recorded main CI run for a merge commit.

The record is a JSON file committed with the release candidate. It holds one
passing CI workflow run on main for the merge commit, with the job results.
The release readiness check reads this record for the CI jobs. It does not
need to find a push run on a branch for the commit. The record records no
approval and changes no gate status.
"""

from __future__ import annotations

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_RECORD = ROOT / "docs" / "release-evidence" / "main-ci-run.json"
SCHEMA_VERSION = 1
WORKFLOW = "ci.yml"
WORKFLOW_NAME = "CI"
REQUIRED_CI_JOB_NAMES = (
    "Format, lint and test",
    "Check x86_64-apple-darwin security crate",
    "Check x86_64-pc-windows-msvc security crate",
    "Dependency policy",
    "Missing licence files",
    "Check SPDX SBOM coverage",
)
REQUIRED_TEXT_FIELDS = (
    "repository",
    "workflow_name",
    "run_url",
    "event",
    "branch",
    "head_sha",
    "status",
    "conclusion",
    "created_at",
)


def display(path: Path) -> str:
    try:
        return str(path.relative_to(ROOT))
    except ValueError:
        return str(path)


def load_record(path: Path) -> dict:
    try:
        with path.open(encoding="utf-8") as handle:
            data = json.load(handle)
    except OSError as error:
        raise ValueError(f"could not read {display(path)}: {error}") from error
    except json.JSONDecodeError as error:
        raise ValueError(f"could not parse {display(path)}: {error}") from error
    if not isinstance(data, dict):
        raise ValueError(f"{display(path)} must be a JSON object")
    return data


def check_record(
    data: dict, commit: str, repository: str | None = None
) -> list[str]:
    prefix = "main CI record: "
    if not isinstance(data, dict):
        return [f"{prefix}record must be a JSON object"]
    errors: list[str] = []

    schema_version = data.get("schema_version")
    if isinstance(schema_version, bool) or schema_version != SCHEMA_VERSION:
        errors.append(f"{prefix}schema_version must be {SCHEMA_VERSION}")

    if data.get("workflow") != WORKFLOW:
        errors.append(f"{prefix}workflow must be {WORKFLOW!r}")

    for field in REQUIRED_TEXT_FIELDS:
        value = data.get(field)
        if not isinstance(value, str) or not value.strip():
            errors.append(f"{prefix}{field} must be a non-empty string")

    if data.get("event") != "push":
        errors.append(f"{prefix}event must be 'push'")
    if data.get("branch") != "main":
        errors.append(f"{prefix}branch must be 'main'")

    if (
        repository is not None
        and isinstance(data.get("repository"), str)
        and data["repository"].strip() != repository
    ):
        errors.append(
            f"{prefix}repository is {data['repository']!r}, expected {repository!r}"
        )

    if data.get("workflow_name") != WORKFLOW_NAME:
        errors.append(f"{prefix}workflow_name must be {WORKFLOW_NAME!r}")

    run_id = data.get("run_id")
    if isinstance(run_id, bool) or not isinstance(run_id, int) or run_id <= 0:
        errors.append(f"{prefix}run_id must be a positive integer")

    if data.get("head_sha") != commit:
        errors.append(
            f"{prefix}commit is {data.get('head_sha')!r}, expected {commit!r}"
        )

    if data.get("status") != "completed":
        errors.append(f"{prefix}run status is {data.get('status')!r}, not completed")
    if data.get("conclusion") != "success":
        errors.append(
            f"{prefix}run conclusion is {data.get('conclusion')!r}, not success"
        )

    jobs = data.get("jobs")
    if not isinstance(jobs, list) or not jobs:
        errors.append(f"{prefix}jobs must be a non-empty list")
        return errors

    names: set[str] = set()
    for index, job in enumerate(jobs):
        if not isinstance(job, dict):
            errors.append(f"{prefix}job {index} is not an object")
            continue
        name = job.get("name")
        if not isinstance(name, str) or not name.strip():
            errors.append(f"{prefix}job {index} has no name")
            continue
        name = name.strip()
        if name in names:
            errors.append(f"{prefix}duplicate job {name!r}")
            continue
        names.add(name)
        job_status = job.get("status")
        job_conclusion = job.get("conclusion")
        if job_status != "completed":
            errors.append(
                f"{prefix}job {name!r} is not complete (status: {job_status!r})"
            )
        elif job_conclusion != "success":
            errors.append(
                f"{prefix}job {name!r} did not pass (conclusion: {job_conclusion!r})"
            )

    for name in REQUIRED_CI_JOB_NAMES:
        if name not in names:
            errors.append(f"{prefix}required job {name!r} is missing")

    return errors


def load_and_check(
    path: Path, commit: str, repository: str | None = None
) -> tuple[list[str], dict | None]:
    try:
        data = load_record(path)
    except ValueError as error:
        return [f"main CI record: {error}"], None
    return check_record(data, commit, repository), data
