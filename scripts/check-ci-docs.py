#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Check documented CI jobs and timeouts against the workflow YAML.

The workflow jobs and timeouts table in
docs/ci-and-repository-settings-checklist.md must list every job in
.github/workflows/ with the same timeout-minutes value as the workflow file.
"""

import re
import sys
from pathlib import Path
from urllib.parse import unquote

ROOT = Path(__file__).resolve().parent.parent
DOC_PATH = ROOT / "docs/ci-and-repository-settings-checklist.md"
DOC_REL = DOC_PATH.relative_to(ROOT).as_posix()
WORKFLOW_DIR = ROOT / ".github/workflows"
WORKFLOW_REL = WORKFLOW_DIR.relative_to(ROOT).as_posix()
SECTION_HEADING = "## Workflow jobs and timeouts"

JOBS_LINE_RE = re.compile(r"^jobs:\s*(?:#.*)?$")
JOB_LINE_RE = re.compile(r"^  ([A-Za-z0-9_-]+):\s*(?:#.*)?$")
TIMEOUT_LINE_RE = re.compile(r"^    timeout-minutes:\s*([0-9]+)\s*(?:#.*)?$")
LINK_TARGET_RE = re.compile(r"^\[[^\]]*\]\(([^)]+)\)$")
JOB_ID_RE = re.compile(r"^`([A-Za-z0-9_-]+)`$")
TIMEOUT_VALUE_RE = re.compile(r"^([0-9]+) minutes$")


def workflow_files() -> list[Path]:
    return sorted(
        path
        for path in WORKFLOW_DIR.iterdir()
        if path.is_file() and path.suffix.lower() in {".yml", ".yaml"}
    )


def parse_workflow(path: Path) -> dict[str, int | None]:
    """Return job IDs and their timeout-minutes from a workflow file."""
    jobs: dict[str, int | None] = {}
    in_jobs = False
    current = None

    for number, raw_line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        line = raw_line.rstrip()
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        if not line.startswith(" "):
            if in_jobs:
                break
            in_jobs = bool(JOBS_LINE_RE.match(line))
            continue
        if not in_jobs:
            continue

        job_match = JOB_LINE_RE.match(line)
        if job_match:
            job_id = job_match.group(1)
            if job_id in jobs:
                raise ValueError(f"{path.name}:{number}: duplicate job id {job_id!r}")
            jobs[job_id] = None
            current = job_id
            continue

        timeout_match = TIMEOUT_LINE_RE.match(line)
        if timeout_match and current is not None:
            if jobs[current] is not None:
                raise ValueError(
                    f"{path.name}:{number}: duplicate timeout-minutes for job {current!r}"
                )
            jobs[current] = int(timeout_match.group(1))

    if not jobs:
        raise ValueError(f"{path.name}: no jobs found")
    return jobs


def table_cells(line: str) -> list[str]:
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


def documented_rows(text: str) -> tuple[list[tuple[str, str, int]], list[str]]:
    """Return (workflow path, job id, timeout minutes) rows from the doc table."""
    lines = text.splitlines()
    if SECTION_HEADING not in lines:
        return [], [f"{DOC_REL}: missing heading {SECTION_HEADING!r}"]

    rows: list[tuple[str, str, int]] = []
    errors: list[str] = []
    for line in lines[lines.index(SECTION_HEADING) + 1 :]:
        if line.startswith("## "):
            break
        if not line.startswith("|"):
            continue
        cells = table_cells(line)
        if len(cells) != 3:
            errors.append(f"{DOC_REL}: expected 3 table cells: {line}")
            continue
        if cells[0] == "Workflow file" or set(cells[0]) <= {"-", ":", " "}:
            continue

        link_match = LINK_TARGET_RE.match(cells[0])
        if not link_match:
            errors.append(f"{DOC_REL}: workflow cell must be a Markdown link: {cells[0]}")
            continue
        target = unquote(link_match.group(1).split("#", 1)[0])
        workflow_path = (DOC_PATH.parent / target).resolve()
        try:
            workflow_rel = workflow_path.relative_to(ROOT).as_posix()
        except ValueError:
            errors.append(f"{DOC_REL}: workflow link leaves the repository: {cells[0]}")
            continue

        job_match = JOB_ID_RE.match(cells[1])
        if not job_match:
            errors.append(
                f"{DOC_REL}: job cell must hold one backticked job ID: {cells[1]}"
            )
            continue

        timeout_match = TIMEOUT_VALUE_RE.match(cells[2])
        if not timeout_match:
            errors.append(
                f"{DOC_REL}: timeout cell must be '<N> minutes': {cells[2]}"
            )
            continue

        rows.append((workflow_rel, job_match.group(1), int(timeout_match.group(1))))

    return rows, errors


def check() -> tuple[int, int, list[str]]:
    errors: list[str] = []
    if not DOC_PATH.exists():
        return 0, 0, [f"{DOC_REL}: file is missing"]

    try:
        files = workflow_files()
    except OSError as error:
        return 0, 0, [f"{WORKFLOW_REL}: {error}"]
    if not files:
        return 0, 0, [f"{WORKFLOW_REL}: no workflow files found"]

    actual: dict[tuple[str, str], int | None] = {}
    for path in files:
        try:
            jobs = parse_workflow(path)
        except (OSError, ValueError) as error:
            errors.append(str(error))
            continue
        workflow_rel = path.relative_to(ROOT).as_posix()
        for job_id, timeout in jobs.items():
            actual[(workflow_rel, job_id)] = timeout
            if timeout is None:
                errors.append(f"{workflow_rel}: job {job_id} has no timeout-minutes")

    rows, doc_errors = documented_rows(DOC_PATH.read_text(encoding="utf-8"))
    errors.extend(doc_errors)

    documented: dict[tuple[str, str], int] = {}
    for workflow_rel, job_id, timeout in rows:
        key = (workflow_rel, job_id)
        if key in documented:
            errors.append(f"{DOC_REL}: duplicate row for {workflow_rel} job {job_id}")
            continue
        documented[key] = timeout
        if key not in actual:
            errors.append(
                f"{DOC_REL}: documents {workflow_rel} job {job_id}, "
                "but the workflow has no such job"
            )

    for key, timeout in sorted(actual.items()):
        workflow_rel, job_id = key
        if key not in documented:
            errors.append(f"{DOC_REL}: missing row for {workflow_rel} job {job_id}")
        elif timeout is not None and documented[key] != timeout:
            errors.append(
                f"{DOC_REL}: {workflow_rel} job {job_id} timeout is "
                f"{documented[key]} minutes, but timeout-minutes is {timeout}"
            )

    return len(files), len(actual), errors


def main() -> int:
    file_count, job_count, errors = check()
    if errors:
        for error in errors:
            print(error, file=sys.stderr)
        print(f"CI docs check failed: {len(errors)} problem(s).", file=sys.stderr)
        return 1
    print(
        f"Checked {file_count} workflow files and {job_count} jobs: "
        "documented jobs and timeouts match."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
