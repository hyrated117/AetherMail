#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Check workflow policy for timeouts, pinned actions and permissions.

Every job in .github/workflows/ must set a positive timeout-minutes, every
uses: reference must pin a full 40-character commit SHA, every workflow must
have a top-level permissions block that grants no write access, and job-level
permissions must list explicit read, write or none scopes.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WORKFLOW_DIR = ROOT / ".github/workflows"
WORKFLOW_REL = WORKFLOW_DIR.relative_to(ROOT).as_posix()

JOBS_LINE_RE = re.compile(r"^jobs:\s*(?:#.*)?$")
JOB_ID_RE = re.compile(r"^([A-Za-z0-9_-]+):\s*(?:#.*)?$")
TIMEOUT_LINE_RE = re.compile(r"^timeout-minutes:\s*(.+?)\s*$")
PERMISSIONS_LINE_RE = re.compile(r"^permissions:\s*(.*)$")
PERMISSION_ENTRY_RE = re.compile(
    r"^([a-z][a-z0-9-]*):\s*(read|write|none)\s*(?:#.*)?$"
)
USES_LINE_RE = re.compile(r"^(?:-\s+)?uses:\s*(.+?)\s*$")
PINNED_USE_RE = re.compile(
    r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+(?:/[A-Za-z0-9_.-]+)*@[0-9a-f]{40}$"
)
BLOCK_SCALAR_RE = re.compile(r":\s*[|>][0-9+-]*\s*(?:#.*)?$")


def workflow_files() -> list[Path]:
    return sorted(
        path
        for path in WORKFLOW_DIR.iterdir()
        if path.is_file() and path.suffix.lower() in {".yml", ".yaml"}
    )


def strip_comment(value: str) -> str:
    value = re.split(r"\s+#", value, maxsplit=1)[0].strip()
    return value.strip("'\"")


def yaml_lines(text: str) -> list[tuple[int, int, str]]:
    """Return (line number, indent, content) for YAML lines we can inspect."""
    lines: list[tuple[int, int, str]] = []
    block_indent = None
    for number, raw in enumerate(text.splitlines(), 1):
        line = raw.rstrip()
        content = line.lstrip(" ")
        indent = len(line) - len(content)
        if block_indent is not None:
            if not content or indent > block_indent:
                continue
            block_indent = None
        if not content or content.startswith("#"):
            continue
        lines.append((number, indent, content))
        if BLOCK_SCALAR_RE.search(content):
            block_indent = indent
    return lines


def parse_permissions(
    lines: list[tuple[int, int, str]],
    start: int,
    block_indent: int,
    workflow: str,
    allow_write: bool,
    errors: list[str],
) -> int:
    number, _, content = lines[start]
    match = PERMISSIONS_LINE_RE.match(content)
    value = strip_comment(match.group(1)) if match else ""
    if value:
        if value == "{}":
            return start + 1
        if value in {"read-all", "write-all"}:
            errors.append(
                f"{workflow}:{number}: permissions must list explicit scopes, "
                f"not {value}"
            )
        else:
            errors.append(
                f"{workflow}:{number}: permissions must be a block mapping or {{}}"
            )
        return start + 1

    scopes: dict[str, str] = {}
    index = start + 1
    while index < len(lines) and lines[index][1] > block_indent:
        entry_number, _, entry_content = lines[index]
        index += 1
        entry_match = PERMISSION_ENTRY_RE.match(entry_content)
        if not entry_match:
            errors.append(
                f"{workflow}:{entry_number}: invalid permission entry: {entry_content}"
            )
            continue
        scope, access = entry_match.group(1), entry_match.group(2)
        if access == "write" and not allow_write:
            errors.append(
                f"{workflow}:{entry_number}: workflow-level permission "
                f"{scope!r} must not grant write"
            )
        scopes[scope] = access

    if not scopes:
        errors.append(
            f"{workflow}:{number}: empty permissions block; use permissions: {{}}"
        )
    return index


def check_workflow(path: Path) -> tuple[int, int, list[str]]:
    workflow = path.relative_to(ROOT).as_posix()
    lines = yaml_lines(path.read_text(encoding="utf-8"))
    errors: list[str] = []

    uses_count = 0
    for number, _, content in lines:
        uses_match = USES_LINE_RE.match(content)
        if not uses_match:
            continue
        uses_count += 1
        value = strip_comment(uses_match.group(1))
        if not PINNED_USE_RE.match(value):
            errors.append(
                f"{workflow}:{number}: uses must pin a full 40-character "
                f"commit SHA: {value}"
            )

    top_permissions = [
        index
        for index, (_, indent, content) in enumerate(lines)
        if indent == 0 and PERMISSIONS_LINE_RE.match(content)
    ]
    if not top_permissions:
        errors.append(f"{workflow}: missing top-level permissions block")
    elif len(top_permissions) > 1:
        errors.append(f"{workflow}: duplicate top-level permissions block")
    else:
        parse_permissions(lines, top_permissions[0], 0, workflow, False, errors)

    jobs: dict[str, tuple[int, int | None]] = {}
    in_jobs = False
    current_job = None
    index = 0
    while index < len(lines):
        number, indent, content = lines[index]
        if indent == 0:
            in_jobs = bool(JOBS_LINE_RE.match(content))
            current_job = None
            index += 1
            continue
        if not in_jobs:
            index += 1
            continue
        if indent == 2:
            job_match = JOB_ID_RE.match(content)
            if job_match:
                job_id = job_match.group(1)
                if job_id in jobs:
                    errors.append(
                        f"{workflow}:{number}: duplicate job id {job_id!r}"
                    )
                else:
                    jobs[job_id] = (number, None)
                current_job = job_id
            else:
                current_job = None
            index += 1
            continue
        if current_job is None or indent != 4:
            index += 1
            continue
        timeout_match = TIMEOUT_LINE_RE.match(content)
        if timeout_match:
            value = strip_comment(timeout_match.group(1))
            line, existing = jobs[current_job]
            if not value.isdigit() or int(value) <= 0:
                errors.append(
                    f"{workflow}:{number}: job {current_job} timeout-minutes "
                    f"must be a positive integer: {value}"
                )
            elif existing is not None:
                errors.append(
                    f"{workflow}:{number}: duplicate timeout-minutes for "
                    f"job {current_job}"
                )
            else:
                jobs[current_job] = (line, int(value))
            index += 1
            continue
        if PERMISSIONS_LINE_RE.match(content):
            index = parse_permissions(lines, index, 4, workflow, True, errors)
            continue
        index += 1

    if not jobs:
        errors.append(f"{workflow}: no jobs found")
    for job_id, (line, timeout) in jobs.items():
        if timeout is None:
            errors.append(
                f"{workflow}:{line}: job {job_id} has no timeout-minutes"
            )

    return len(jobs), uses_count, errors


def main() -> int:
    files = workflow_files()
    if not files:
        print(f"{WORKFLOW_REL}: no workflow files found", file=sys.stderr)
        return 1

    errors: list[str] = []
    job_count = 0
    uses_count = 0
    for path in files:
        try:
            jobs, uses, workflow_errors = check_workflow(path)
        except OSError as error:
            errors.append(f"{path.relative_to(ROOT).as_posix()}: {error}")
            continue
        job_count += jobs
        uses_count += uses
        errors.extend(workflow_errors)

    if errors:
        for error in errors:
            print(error, file=sys.stderr)
        print(
            f"Workflow policy check failed: {len(errors)} problem(s).",
            file=sys.stderr,
        )
        return 1
    print(
        f"Checked {len(files)} workflow files, {job_count} jobs and "
        f"{uses_count} action references: workflow policy passed."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
