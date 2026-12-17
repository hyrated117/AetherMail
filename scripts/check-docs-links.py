#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Check that every relative Markdown link and heading anchor resolves."""

import re
import sys
from pathlib import Path
from urllib.parse import unquote

ROOT = Path(__file__).resolve().parent.parent
SKIP_DIRS = {".git", "target"}
LINK_RE = re.compile(r"!?\[[^\]]*\]\(([^)]+)\)")
HEADING_RE = re.compile(r"^ {0,3}#{1,6}[ \t]+(.*?)[ \t]*#*[ \t]*$")
SCHEME_RE = re.compile(r"^[A-Za-z][A-Za-z0-9+.-]*:")


def markdown_lines(text: str):
    """Yield (line number, line) pairs outside fenced code blocks."""
    fence = None
    for number, line in enumerate(text.splitlines(), 1):
        match = re.match(r"^\s{0,3}(`{3,}|~{3,})", line)
        if match:
            marker = match.group(1)[0]
            if fence is None:
                fence = marker
                continue
            if fence == marker:
                fence = None
                continue
        if fence is None:
            yield number, line


def github_slug(heading: str) -> str:
    """Turn a Markdown heading into a GitHub-style anchor."""
    heading = heading.replace("`", "").strip().lower()
    heading = re.sub(r"[^\w\- ]", "", heading, flags=re.UNICODE)
    return heading.replace(" ", "-")


def heading_anchors(text: str) -> set[str]:
    anchors = set()
    for _, line in markdown_lines(text):
        match = HEADING_RE.match(line)
        if not match:
            continue
        base = github_slug(match.group(1))
        anchor = base
        suffix = 1
        while anchor in anchors:
            anchor = f"{base}-{suffix}"
            suffix += 1
        anchors.add(anchor)
    return anchors


def link_target(raw: str) -> str:
    raw = raw.strip()
    if raw.startswith("<"):
        end = raw.find(">")
        if end != -1:
            return raw[1:end]
    match = re.match(r"^(\S+)(?:\s+[\"'][^\"']*[\"'])?$", raw)
    return match.group(1) if match else raw


def markdown_files() -> list[Path]:
    files = []
    for path in sorted(ROOT.rglob("*.md")):
        if any(part in SKIP_DIRS for part in path.relative_to(ROOT).parts):
            continue
        files.append(path)
    return files


def check() -> tuple[int, int, list[str]]:
    files = markdown_files()
    anchor_cache: dict[Path, set[str]] = {}
    errors: list[str] = []
    link_count = 0

    for path in files:
        text = path.read_text(encoding="utf-8", errors="replace")
        for number, raw_line in markdown_lines(text):
            line = re.sub(r"(`+).*?\1", "", raw_line)
            for match in LINK_RE.finditer(line):
                target = link_target(match.group(1))
                if not target or SCHEME_RE.match(target):
                    continue
                link_count += 1
                file_part, separator, fragment = target.partition("#")
                file_part = unquote(file_part)
                if not file_part:
                    target_path = path
                elif file_part.startswith("/"):
                    target_path = ROOT / file_part.lstrip("/")
                else:
                    target_path = path.parent / file_part

                relative_source = path.relative_to(ROOT).as_posix()
                if not target_path.exists():
                    errors.append(
                        f"{relative_source}:{number}: missing target: {target}"
                    )
                    continue
                if separator and fragment and target_path.suffix.lower() == ".md":
                    target_path = target_path.resolve()
                    if target_path not in anchor_cache:
                        anchor_cache[target_path] = heading_anchors(
                            target_path.read_text(encoding="utf-8", errors="replace")
                        )
                    if unquote(fragment) not in anchor_cache[target_path]:
                        errors.append(
                            f"{relative_source}:{number}: missing anchor: {target}"
                        )
    return len(files), link_count, errors


def main() -> int:
    file_count, link_count, errors = check()
    if errors:
        for error in errors:
            print(error)
        print(
            f"Checked {file_count} Markdown files and {link_count} local links: "
            f"{len(errors)} failed."
        )
        return 1
    print(
        f"Checked {file_count} Markdown files and {link_count} local links: "
        "all resolved."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
