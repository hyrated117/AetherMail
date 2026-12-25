#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Print GitHub Actions run IDs for pull request #6.

Set GITHUB_TOKEN first. This script only reads data.
"""

import json
import os
import sys
import urllib.error
import urllib.request

OWNER = "hyrated117"
REPO = "AetherMail"
PULL_REQUEST = 6


def read_json(url: str, token: str) -> object:
    request = urllib.request.Request(
        url,
        headers={
            "Authorization": f"Bearer {token}",
            "Accept": "application/vnd.github+json",
            "X-GitHub-Api-Version": "2022-11-28",
        },
    )
    with urllib.request.urlopen(request) as response:
        return json.load(response)


def main() -> int:
    token = os.environ.get("GITHUB_TOKEN")
    if not token:
        print("Set GITHUB_TOKEN to read pull request runs.", file=sys.stderr)
        return 1

    try:
        pull_request = read_json(
            f"https://api.github.com/repos/{OWNER}/{REPO}/pulls/{PULL_REQUEST}",
            token,
        )
        head = pull_request["head"]["sha"]
        runs = read_json(
            f"https://api.github.com/repos/{OWNER}/{REPO}/actions/runs"
            f"?head_sha={head}&per_page=100",
            token,
        )["workflow_runs"]
    except (KeyError, TypeError, urllib.error.HTTPError, urllib.error.URLError) as error:
        print(f"Could not read pull request runs: {error}", file=sys.stderr)
        return 1

    print(f"Pull request #{PULL_REQUEST}: {head}")
    if not runs:
        print("No workflow runs found.")
        return 0

    for run in sorted(runs, key=lambda item: item["id"]):
        print(f"- {run['name']}: {run['id']} ({run['status']}, {run['conclusion']})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
