#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Shared GitHub API and repository-slug helpers for repository checks."""

from __future__ import annotations

import json
import os
import re
import subprocess
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SLUG_RE = re.compile(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$")
USER_AGENT = "aethermail-release-checks"


def run_git(*args: str, root: Path = ROOT) -> str:
    try:
        return subprocess.check_output(
            ["git", *args], cwd=root, text=True, stderr=subprocess.PIPE
        ).strip()
    except FileNotFoundError as error:
        raise ValueError("git is not installed") from error
    except subprocess.CalledProcessError as error:
        detail = (error.stderr or "").strip()
        message = f"git {' '.join(args)} failed"
        if detail:
            message += f": {detail}"
        raise ValueError(message) from error


def validate_slug(slug: str) -> str:
    if not SLUG_RE.fullmatch(slug):
        raise ValueError(f"repository {slug!r} is not in the form OWNER/REPO")
    return slug


def slug_from_remote(remote: str) -> str:
    patterns = (
        r"^https?://[^/]+/(?P<slug>[^/]+/[^/]+?)(?:\.git)?/?$",
        r"^ssh://[^/]+/(?P<slug>[^/]+/[^/]+?)(?:\.git)?/?$",
        r"^[^@]+@[^:]+:(?P<slug>[^/]+/[^/]+?)(?:\.git)?/?$",
    )
    for pattern in patterns:
        match = re.match(pattern, remote.strip())
        if match:
            return validate_slug(match.group("slug"))
    raise ValueError(f"could not parse repository from origin URL: {remote}")


def repository_slug(repo: str | None = None) -> str:
    if repo:
        return validate_slug(repo)
    env_repo = os.environ.get("GITHUB_REPOSITORY", "").strip()
    if env_repo:
        return validate_slug(env_repo)
    try:
        remote = run_git("remote", "get-url", "origin")
    except ValueError as error:
        raise ValueError(
            "could not find repository; pass --repo or set GITHUB_REPOSITORY"
        ) from error
    return slug_from_remote(remote)


def github_token() -> str:
    token = os.environ.get("GITHUB_TOKEN") or os.environ.get("GH_TOKEN")
    if not token:
        raise ValueError("GITHUB_TOKEN or GH_TOKEN is required")
    return token


def github_json(url: str, token: str, opener=urllib.request.urlopen) -> object:
    request = urllib.request.Request(
        url,
        headers={
            "Accept": "application/vnd.github+json",
            "Authorization": f"Bearer {token}",
            "User-Agent": USER_AGENT,
            "X-GitHub-Api-Version": "2022-11-28",
        },
    )
    try:
        with opener(request, timeout=30) as response:
            return json.load(response)
    except urllib.error.HTTPError as error:
        raise ValueError(
            f"GitHub API request failed: HTTP {error.code} for {url}"
        ) from error
    except (urllib.error.URLError, OSError, json.JSONDecodeError) as error:
        raise ValueError(f"GitHub API request failed for {url}: {error}") from error
