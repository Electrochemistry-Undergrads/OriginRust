#!/usr/bin/env python3
"""The last job of `ci`: moves `main` to the commit that was just tested, when its message asks for it (`check.py push`).

Main never gets code that was not tested. If main has moved on, this merges main into the branch and starts `ci` again; only when
nothing but task documents came in, it merges at once. The result is a text in refs/ci-result/BRANCH, for `check.py wait`.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check  # noqa: E402

RESULT = "refs/ci-result/"
TRIES = 3


class Refused(Exception):
    pass


def git(*args: str, may_fail: bool = False) -> str:
    done = subprocess.run(["git", *args], capture_output=True, text=True, encoding="utf-8", errors="replace")
    if done.returncode and not may_fail:
        raise Refused(f"git {args[0]}: {done.stderr.strip()[-600:]}")
    return done.stdout.strip() if not done.returncode else ""


def works(*args: str) -> bool:
    return subprocess.run(["git", *args], capture_output=True).returncode == 0


def say(branch: str, asked: str, text: str) -> None:
    """Leaves the result where `git fetch` finds it: no login, no limit of calls."""
    tree = subprocess.run(["git", "mktree"], input="", capture_output=True, text=True, check=True).stdout.strip()
    note = git("commit-tree", tree, "-m", f"{text}\n\nasked: {asked}")
    git("push", "-q", "--force", "origin", f"{note}:{RESULT}{branch}")
    print(text)


def merge(branch: str, sha: str, asked: str, tries: int, target: str, start_again) -> bool:
    """Returns whether all is well: merged, or being tested again."""
    git("update-ref", "refs/merge/tested", sha)
    for _ in range(5):
        git("fetch", "-q", "origin", f"+{target}:refs/merge/target")
        if works("merge-base", "--is-ancestor", "refs/merge/target", sha):
            files = git("diff", "--name-only", "refs/merge/target", sha).splitlines()
            if any(f.startswith(".github/workflows/") for f in files):
                say(branch, asked, f"failed: the tests are green, but GitHub lets no job change .github/workflows. Merge by hand: git push origin {sha}:{target}")
                return False
            if works("push", "-q", "origin", f"{sha}:{target}"):
                say(branch, asked, f"merged: {sha}")
                return True
            continue  # somebody else was quicker
        base = git("merge-base", "refs/merge/target", sha)
        came = git("diff", "--name-only", base, "refs/merge/target").splitlines()
        mine = git("diff", "--name-only", base, sha).splitlines()
        git("checkout", "-q", "--detach", sha)
        if not works("merge", "-q", "--no-edit", "-m", f"Merge main into {branch}", "refs/merge/target"):
            files = git("diff", "--name-only", "--diff-filter=U").splitlines()
            git("merge", "--abort", may_fail=True)
            say(branch, asked, "failed: conflict with main in " + ", ".join(files) + ". Merge origin/main, correct it, then `check.py push` again")
            return False
        both = git("rev-parse", "HEAD")
        if any(all(check.ONLY_READ_BY_PEOPLE.fullmatch(f) for f in files) for files in (came, mine)) and lists_are_right():
            sha = both  # the code is that of the branch or that of main, and both were tested
            continue
        if tries >= TRIES:
            say(branch, asked, f"failed: main moved on {TRIES} times during the tests. Run `check.py push` again")
            return False
        if not works("push", "-q", "origin", f"{both}:refs/heads/{branch}"):
            if git("ls-remote", "origin", f"refs/heads/{branch}").split("\t")[0] != git("rev-parse", "refs/merge/tested"):
                print("the branch has a newer push, which has its own run")
                return True
            say(branch, asked, "failed: main moved on, and GitHub lets no job bring the branch up to date. Merge origin/main, then `check.py push` again")
            return False
        start_again(branch, asked, tries + 1)
        say(branch, asked, f"testing again: main moved on, try {tries + 1}")
        return True
    say(branch, asked, "failed: could not push to main. Run `check.py push` again")
    return False


def lists_are_right() -> bool:
    return subprocess.run([sys.executable, "tools/greyed-count.py", "--check"], capture_output=True).returncode == 0


def start_again(branch: str, asked: str, tries: int) -> None:
    subprocess.run(["gh", "workflow", "run", "ci.yml", "--ref", branch, "-f", f"asked={asked}", "-f", f"tries={tries}"], check=True)


def what_failed(repository: str, run: str) -> str:
    """The failed steps of this run with their errors."""

    def api(path: str) -> str:
        # The log of a job that has just ended may not be there yet.
        for pause in (0, 5, 10, 20, 0):
            done = subprocess.run(["gh", "api", *(["--allow-escape-sequences"] if path.endswith("/logs") else []), path], capture_output=True, text=True, encoding="utf-8", errors="replace")
            if done.returncode == 0 and done.stdout.strip():
                break
            time.sleep(pause)
        return done.stdout if done.returncode == 0 else f"(GitHub gave no log: {done.stderr.strip()[:200]})"

    out = []
    for job in json.loads(api(f"repos/{repository}/actions/runs/{run}/jobs?per_page=50")).get("jobs", []):
        # A job that reached its time limit counts as cancelled.
        if job["status"] == "completed" and job["conclusion"] not in ("success", "skipped"):
            steps = [f"{s['name']} ({s['conclusion']})" for s in job["steps"] if s["conclusion"] not in ("success", "skipped", None)]
            logs = f"repos/{repository}/actions/jobs/{job['id']}/logs"
            out.append(f"{job['name']}: {', '.join(steps)}\n{errors_in(api(logs))}")
    return "\n".join(out)


def errors_in(log: str) -> str:
    text = re.sub(r"\x1b\[[0-9;]*m", "", "\n".join(re.sub(r"^\S+Z ", "", line) for line in log.lstrip("\ufeff").splitlines()))
    found = check.test_failures(text)[0] if "---- " in text else []
    found = found or re.findall(r"^(?:error(?:\[|:)|FAIL|Diff in|AssertionError).*(?:\n(?!error|##\[)[^\n]*\S[^\n]*){0,12}", text, re.M)
    return check.short(found or [text[-1500:]])


def main() -> int:
    e = os.environ
    branch, sha = e["BRANCH"], git("rev-parse", "HEAD")
    asked, tries = e.get("ASKED") or sha, int(e.get("TRIES") or 1)
    git("config", "user.name", "github-actions[bot]")
    git("config", "user.email", "41898282+github-actions[bot]@users.noreply.github.com")
    try:
        if e["GOOD"] != "true":
            say(branch, asked, "failed: tests on GitHub\n" + what_failed(e["GITHUB_REPOSITORY"], e["GITHUB_RUN_ID"]))
            return 0  # the failed job is red already
        return 0 if merge(branch, sha, asked, tries, e.get("TARGET") or "refs/heads/main", start_again) else 1
    except (Refused, subprocess.CalledProcessError) as error:
        say(branch, asked, f"failed: {error}")
        return 1


if __name__ == "__main__":
    sys.exit(main())
