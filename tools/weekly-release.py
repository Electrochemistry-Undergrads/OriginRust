#!/usr/bin/env python3
"""Says which commit the weekly release is made of: `packages.yml` runs it every Monday.

    python3 tools/weekly-release.py REPOSITORY      prints `sha=COMMIT`, or `sha=` when there is nothing to release

It is the newest commit of main that passed all tests, if a file of the app has changed since the last published release.
It needs the whole history (`fetch-depth: 0`) and `gh` with a token that may read releases and runs."""

import json
import subprocess
import sys

NOT_IN_THE_APP = ("docs/", "tools/", "installer/", ".github/")
LOOK_BACK = 50  # commits of main


def in_the_app(path: str) -> bool:
    """Whether the program can differ after a change of this file."""
    return not (path.startswith(NOT_IN_THE_APP) or path.endswith(".md") or "/tests/" in path or path == ".gitignore")


def due(commits: list[str], passed, changed) -> str:
    """The first of `commits` (the newest first, down to the released one) that `passed`, if the app `changed` since."""
    tested = next((c for c in commits if passed(c)), "")
    return tested if tested and any(in_the_app(f) for f in changed(tested)) else ""


def out(*command: str) -> str:
    return subprocess.run(command, check=True, capture_output=True, text=True, encoding="utf-8").stdout.strip()


def main() -> int:
    repository = sys.argv[1]
    tag = out("gh", "api", f"repos/{repository}/releases/latest", "--jq", ".tag_name")
    released = out("git", "rev-parse", f"refs/tags/{tag}^{{commit}}")

    def passed(commit: str) -> bool:
        # Only a run that did all its jobs is a success; a push without tests is `skipped`.
        runs = out("gh", "api", f"repos/{repository}/actions/workflows/ci.yml/runs?head_sha={commit}&status=success")
        return json.loads(runs)["total_count"] > 0

    commits = out("git", "rev-list", f"--max-count={LOOK_BACK}", f"{released}..origin/main").split()
    commit = due(commits, passed, lambda c: out("git", "diff", "--name-only", released, c).splitlines())
    print(f"last release {tag}, {len(commits)} commits since; to release: {commit or 'nothing'}", file=sys.stderr)
    print(f"sha={commit}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
