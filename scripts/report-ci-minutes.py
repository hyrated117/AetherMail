#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Report GitHub Actions job wall-clock minutes and try the billing API.

Set GITHUB_TOKEN first. This script only reads data and never prints the token.

Wall-clock minutes are the sum of finished job durations:
    completed_at - started_at
They are a repeatable proxy for run cost, not billed minutes. GitHub billing
uses runner operating-system multipliers and included minutes. The billing API
needs a token with billing read access. If it returns 403, this script reports
that and still prints wall-clock minutes.

Examples:
    python3 scripts/report-ci-minutes.py --limit 20
    python3 scripts/report-ci-minutes.py --branch main --workflow CI
    python3 scripts/report-ci-minutes.py --run-id 51833532419 --run-id 51833532249
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import urllib.error
import urllib.parse
import urllib.request
from collections import defaultdict
from datetime import datetime

API_ROOT = "https://api.github.com"
DEFAULT_REPO = "hyrated117/AetherMail"
USER_AGENT = "aethermail-ci-minute-report"


class ApiError(Exception):
    """An API request failed without exposing request credentials."""

    def __init__(self, status: int, message: str) -> None:
        super().__init__(f"HTTP {status}: {message}")
        self.status = status
        self.message = message


def read_json(path: str, token: str) -> object:
    request = urllib.request.Request(
        f"{API_ROOT}{path}",
        headers={
            "Authorization": f"Bearer {token}",
            "Accept": "application/vnd.github+json",
            "X-GitHub-Api-Version": "2022-11-28",
            "User-Agent": USER_AGENT,
        },
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.load(response)
    except urllib.error.HTTPError as error:
        body = error.read().decode("utf-8", errors="replace")
        message = body[:300]
        try:
            parsed = json.loads(body)
            if isinstance(parsed, dict) and isinstance(parsed.get("message"), str):
                message = parsed["message"]
        except json.JSONDecodeError:
            pass
        raise ApiError(error.code, message) from error
    except urllib.error.URLError as error:
        raise ApiError(0, str(error.reason)) from error


def parse_time(value: object) -> datetime | None:
    if not isinstance(value, str) or not value:
        return None
    try:
        return datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError:
        return None


def job_seconds(job: dict) -> float | None:
    start = parse_time(job.get("started_at"))
    end = parse_time(job.get("completed_at"))
    if start is None or end is None:
        return None
    return max(0.0, (end - start).total_seconds())


def fetch_jobs(repo: str, run_id: int, token: str) -> list[dict]:
    jobs: list[dict] = []
    page = 1
    while True:
        query = urllib.parse.urlencode({"per_page": 100, "page": page})
        data = read_json(
            f"/repos/{repo}/actions/runs/{run_id}/jobs?{query}",
            token,
        )
        if not isinstance(data, dict) or not isinstance(data.get("jobs"), list):
            raise ApiError(0, f"run {run_id}: response has no jobs list")
        batch = [job for job in data["jobs"] if isinstance(job, dict)]
        jobs.extend(batch)
        total = data.get("total_count")
        if len(batch) < 100 or (isinstance(total, int) and len(jobs) >= total):
            return jobs
        page += 1


def fetch_run(repo: str, run_id: int, token: str) -> dict:
    data = read_json(f"/repos/{repo}/actions/runs/{run_id}", token)
    if not isinstance(data, dict):
        raise ApiError(0, f"run {run_id}: response is not an object")
    return data


def fetch_runs(
    repo: str,
    token: str,
    limit: int,
    branch: str | None,
    workflow: str | None,
) -> list[dict]:
    params: dict[str, str | int] = {"per_page": limit}
    if branch:
        params["branch"] = branch
    query = urllib.parse.urlencode(params)
    data = read_json(f"/repos/{repo}/actions/runs?{query}", token)
    if not isinstance(data, dict) or not isinstance(data.get("workflow_runs"), list):
        raise ApiError(0, "response has no workflow_runs list")
    runs = [run for run in data["workflow_runs"] if isinstance(run, dict)]
    if workflow:
        wanted = workflow.casefold()
        runs = [
            run
            for run in runs
            if str(run.get("name", "")).casefold() == wanted
            or str(run.get("path", "")).casefold().endswith(f"/{wanted}.yml")
            or str(run.get("path", "")).casefold().endswith(f"/{wanted}")
        ]
    return runs


def billing_status(repo: str, token: str) -> None:
    owner = repo.split("/", 1)[0]
    paths = (
        f"/orgs/{owner}/settings/billing/actions",
        f"/users/{owner}/settings/billing/actions",
    )
    for path in paths:
        try:
            data = read_json(path, token)
        except ApiError as error:
            if error.status == 404:
                continue
            print(
                f"Billing API unavailable ({error}). "
                "Billed minutes were not read; wall-clock minutes above are "
                "not billed minutes."
            )
            return
        if not isinstance(data, dict):
            print("Billing API returned an unexpected response.")
            return
        total = data.get("total_minutes_used", "unknown")
        included = data.get("included_minutes", "unknown")
        paid = data.get("total_paid_minutes_used", "unknown")
        print(
            "Billing API: "
            f"total_minutes_used={total}, included_minutes={included}, "
            f"total_paid_minutes_used={paid}"
        )
        return
    print("Billing API endpoint was not found for this repository owner.")


def print_table(headers: list[str], rows: list[list[str]]) -> None:
    widths = [
        max(len(headers[index]), *(len(row[index]) for row in rows))
        if rows
        else len(headers[index])
        for index in range(len(headers))
    ]
    print("  ".join(header.ljust(widths[index]) for index, header in enumerate(headers)))
    print("  ".join("-" * width for width in widths))
    for row in rows:
        print("  ".join(value.ljust(widths[index]) for index, value in enumerate(row)))


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description=(
            "Report GitHub Actions job wall-clock minutes and try to read "
            "billed minutes. Needs GITHUB_TOKEN in the environment."
        )
    )
    parser.add_argument(
        "--repo",
        default=os.environ.get("GITHUB_REPOSITORY", DEFAULT_REPO),
        help=f"owner/name (default: GITHUB_REPOSITORY or {DEFAULT_REPO})",
    )
    parser.add_argument("--branch", help="only read runs for this branch")
    parser.add_argument("--workflow", help="only read runs for this workflow name or file")
    parser.add_argument(
        "--limit",
        type=int,
        default=20,
        help="number of recent runs to read from the runs API (1-100, default: 20)",
    )
    parser.add_argument(
        "--run-id",
        type=int,
        action="append",
        default=[],
        help="read one specific run ID; repeat for more runs",
    )
    parser.add_argument(
        "--skip-billing",
        action="store_true",
        help="do not try the billing API",
    )
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    token = os.environ.get("GITHUB_TOKEN")
    if not token:
        print("Set GITHUB_TOKEN to read GitHub Actions runs.", file=sys.stderr)
        return 1
    if "/" not in args.repo:
        print("--repo must be owner/name.", file=sys.stderr)
        return 1
    if args.run_id and (args.branch or args.workflow or args.limit != 20):
        print(
            "--run-id cannot be combined with --branch, --workflow or --limit.",
            file=sys.stderr,
        )
        return 1
    if not 1 <= args.limit <= 100:
        print("--limit must be between 1 and 100.", file=sys.stderr)
        return 1

    try:
        if args.run_id:
            runs = [fetch_run(args.repo, run_id, token) for run_id in args.run_id]
        else:
            runs = fetch_runs(
                args.repo,
                token,
                args.limit,
                args.branch,
                args.workflow,
            )
            if args.workflow and not runs:
                print(
                    f"No runs matched workflow {args.workflow!r} in the last "
                    f"{args.limit} runs.",
                    file=sys.stderr,
                )
                return 1

        details: list[list[str]] = []
        groups: dict[tuple[str, str], dict[str, float]] = defaultdict(
            lambda: {"runs": 0, "jobs": 0, "timed_jobs": 0, "seconds": 0.0}
        )
        total_seconds = 0.0
        total_jobs = 0
        total_timed = 0

        for run in runs:
            run_id = run.get("id")
            if not isinstance(run_id, int):
                raise ApiError(0, "run has no integer id")
            jobs = fetch_jobs(args.repo, run_id, token)
            seconds = 0.0
            timed = 0
            for job in jobs:
                duration = job_seconds(job)
                if duration is not None:
                    seconds += duration
                    timed += 1
            workflow_name = str(run.get("name", "unknown"))
            branch = str(run.get("head_branch") or "(detached)")
            group = groups[(workflow_name, branch)]
            group["runs"] += 1
            group["jobs"] += len(jobs)
            group["timed_jobs"] += timed
            group["seconds"] += seconds
            total_seconds += seconds
            total_jobs += len(jobs)
            total_timed += timed
            details.append(
                [
                    str(run_id),
                    workflow_name,
                    branch,
                    str(run.get("status", "unknown")),
                    str(run.get("conclusion") or "-"),
                    str(len(jobs)),
                    f"{seconds / 60:.1f}",
                ]
            )

        if not runs:
            print("No workflow runs found.")
        else:
            print_table(
                [
                    "Run ID",
                    "Workflow",
                    "Head branch",
                    "Status",
                    "Conclusion",
                    "Jobs",
                    "Wall-clock min",
                ],
                details,
            )
            print()
            summary_rows = []
            for (workflow_name, branch), values in sorted(groups.items()):
                summary_rows.append(
                    [
                        workflow_name,
                        branch,
                        str(int(values["runs"])),
                        f"{int(values['timed_jobs'])}/{int(values['jobs'])}",
                        f"{values['seconds'] / 60:.1f}",
                    ]
                )
            print_table(
                [
                    "Workflow",
                    "Head branch",
                    "Runs",
                    "Timed jobs",
                    "Wall-clock min",
                ],
                summary_rows,
            )
            print()
            print(
                f"Total: {len(runs)} run(s), {total_timed}/{total_jobs} job(s) "
                f"timed, {total_seconds / 60:.1f} wall-clock job minutes."
            )

        if not args.skip_billing:
            billing_status(args.repo, token)
    except ApiError as error:
        print(f"Could not read CI minutes: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
