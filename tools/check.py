#!/usr/bin/env python3
"""The checks of a task, with short output: one line for each step, the errors only, everything else in a log file.

    python3 tools/check.py               after an edit: formats the code, and `cargo check` of the crates you changed
    python3 tools/check.py test [NAME]   the tests of the crates you changed (only those with NAME in their path)
    python3 tools/check.py push          when the task is finished and committed: merges main in, checks, tests what changed, and
                                         pushes; GitHub then runs all tests and merges the branch into main
    python3 tools/check.py wait          after `push`, in the background: ends when GitHub has merged it, or with the errors
    python3 tools/check.py all           everything GitHub checks, here (only for when GitHub is down)

"Changed" is everything since the branch left `main` (`--base REF` for another one), committed or not. When only task
documents changed, `all` leaves out what needs the compiler: `main` has passed it with the same code.
"""

from __future__ import annotations

import argparse
import functools
import json
import os
import re
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# No program and no test reads these. The other documents may be part of a test (menus.rs reads a specification).
ONLY_READ_BY_PEOPLE = re.compile(r"docs/(tasks|archive|perf)/.+|(AGENTS|CLAUDE|HANDOFF|README|CONTRIBUTING|ATTRIBUTION)\.md")
TEST_CODE = re.compile(r"^crates/.*(/|_)(tests?|benches|examples)(/|\.rs$)")
TEST_FUNCTION = re.compile(r"#\[test\]\s*(?:(?:#\[[^\n]*\]|//[^\n]*)\s*)*(?:pub\s+)?fn\s+(\w+)")
MARK = "Merge-When-Green: yes"  # ci.yml looks for it
EDITION = "2024"  # of all crates, in Cargo.toml
SHOWN = 8  # errors or failed tests
LINES = 14  # of each


def git(*args: str) -> str:
    done = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
    if done.returncode:
        sys.exit(f"git {' '.join(args)}: {done.stderr.strip()}")
    return done.stdout


def changed_files(base: str | None) -> list[str]:
    for ref in [base] if base else ["origin/main", "main"]:
        if base or subprocess.run(["git", "rev-parse", "-q", "--verify", ref], cwd=ROOT, capture_output=True).returncode == 0:
            start = git("merge-base", ref, "HEAD").strip()
            names = git("diff", "--name-only", "--no-renames", "-z", start) + git("ls-files", "-o", "--exclude-standard", "-z")
            return sorted({n for n in names.split("\0") if n})
    sys.exit("neither origin/main nor main is here; name the branch to compare with: --base REF")


def crates_of(files: list[str]) -> list[str]:
    """The packages that hold the files; all of them for a file that every crate depends on."""
    manifest = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    # A folder in third-party counts when it replaces a library, not when it only holds texts.
    replaced = {f for f in files if f.startswith("third-party/") and "/".join(f.split("/")[:2]) in manifest}
    if replaced or any(f in ("Cargo.toml", "Cargo.lock") or f.startswith(".cargo/") for f in files):
        return ["--workspace"]
    names = sorted({f.split("/")[1] for f in files if f.startswith("crates/") and f.count("/") > 1})
    return [a for n in names if (ROOT / "crates" / n / "Cargo.toml").is_file() for a in ("-p", f"argos-{n}")]


@functools.cache
def names_of_tests() -> list[tuple[str, list[str], list[str]]]:
    """For each source file with tests: the package, the cargo arguments of its test program, the names in its tests' paths."""
    files = []
    for file in sorted((ROOT / "crates").rglob("*.rs")):
        parts = file.relative_to(ROOT / "crates").parts
        if len(parts) < 3 or parts[1] not in ("src", "tests"):
            continue
        text = file.read_text(encoding="utf-8", errors="replace")
        tests = TEST_FUNCTION.findall(text)
        if not tests:
            continue
        source = ROOT / "crates" / parts[0] / "src"
        kinds = [k for k, f in (("--lib", "lib.rs"), ("--bins", "main.rs"), ("--bins", "bin")) if (source / f).exists()]
        programs = kinds if parts[1] == "src" else [f"--test {parts[2].removesuffix('.rs')}"]
        names = [*(p.removesuffix(".rs") for p in parts[1:]), *re.findall(r"\bmod\s+(\w+)\s*\{", text), *tests]
        files.append((f"argos-{parts[0]}", programs, names))
    return files


def tests_named(name: str, crates: list[str]) -> list[str]:
    """The cargo arguments for only the test programs that can hold a test with `name` in its path.

    Looks in the changed crates, then in all. It may take one program too many; if it finds none (a test made by a macro, for
    example), the changed crates are tested whole."""
    wanted = [part for part in name.split("::") if part]
    found: dict[str, set[str]] = {}
    for package, programs, names in names_of_tests():
        if wanted and all(any(part in n for n in names) for part in wanted):
            found.setdefault(package, set()).update(programs)
    chosen = {c for c in found if c in crates or crates == ["--workspace"]} or set(found)
    if not chosen:
        return crates
    programs = sorted(set().union(*(found[c] for c in chosen)))
    return [a for c in sorted(chosen) for a in ("-p", c)] + [a for p in programs for a in p.split()]


def crate_names(arguments: list[str]) -> str:
    return " ".join(a.removeprefix("argos-") for a in arguments if a.startswith("argos-")) or "all crates"


def tests_before_a_push(files: list[str], crates: list[str]) -> list[list[str]]:
    """The arguments of `cargo test`: the changed crates, but of the app only the modules that changed, as its tests take minutes."""
    if crates == ["--workspace"]:
        return []  # GitHub runs them all; here Clippy has compiled everything
    others = [a for c in crates if c not in ("-p", "argos-app") for a in ("-p", c)]
    stems = {Path(f).stem for f in files if re.match(r"crates/app/src/.+\.rs$", f)} - {"app", "main", "mod", "lib"}
    known = [n for package, _, names in names_of_tests() if package == "argos-app" for n in names]
    modules = sorted(m for m in stems if any(m in n for n in known))
    return ([others] if others else []) + ([["-p", "argos-app", "--", *modules]] if modules else [])


def on_github() -> str:
    """The name of this branch on GitHub, which tests only `claude/...`."""
    branch = git("branch", "--show-current").strip()
    if branch in ("", "main"):
        sys.exit("FAIL be on the branch of your task, not on main")
    return branch if branch.startswith("claude/") else f"claude/{branch}"


def push() -> int:
    """Checks, and gives the branch to GitHub, which tests everything and then merges it into main."""
    there = on_github()
    if git("status", "--porcelain").strip():
        sys.exit("FAIL commit your changes first")
    git("fetch", "-q", "origin", "main")
    # GitHub may have merged main into the branch there and found an error then.
    mine = git("ls-remote", "origin", f"refs/heads/{there}").split()[:1]
    if mine:
        git("fetch", "-q", "origin", f"refs/heads/{there}")
    for other in [*mine, "origin/main"]:
        if not subprocess.run(["git", "merge", "-q", "--no-edit", other], cwd=ROOT, capture_output=True).returncode:
            continue
        print("FAIL conflict with main; correct these files and commit, then again:\n" + git("diff", "--name-only", "--diff-filter=U"))
        return 1
    return 0


def send() -> int:
    there = on_github()
    if git("rev-parse", "HEAD").strip() == git("rev-parse", "origin/main").strip():
        print("ok   nothing to merge: main has all of this branch")
        return 0
    # The mark belongs to the last commit. One that is on GitHub already must not be rewritten.
    new = not git("branch", "-r", "--contains", "HEAD").strip()
    git("commit", "-q", "--no-verify", *(["--amend"] if new else ["--allow-empty", "-m", "chore: ready to merge"]), *(["--no-edit"] if new else []), "--trailer", MARK)
    done = subprocess.run(["git", "push", "-q", "origin", f"HEAD:refs/heads/{there}"], cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
    if done.returncode:
        print(f"FAIL git push: {done.stderr.strip()[-600:]}")
        return 1
    print(f"ok   pushed as {there}. GitHub runs all tests, then merges it into main: about 7 minutes.\n"
          "Now run `python3 tools/check.py wait` in the background; it ends with one line, or with the errors.")
    return 0


def wait(minutes: float = 60, pause: float = 20) -> int:
    """Waits for the result of GitHub for the pushed commit."""
    there = on_github()
    asked = git("rev-parse", "HEAD").strip()
    end = time.monotonic() + minutes * 60
    seen, rounds = "", 0
    while time.monotonic() < end:
        listed = subprocess.run(["git", "ls-remote", "origin", f"refs/ci-result/{there}"], cwd=ROOT, capture_output=True, text=True).stdout.split()
        if listed and listed[0] != seen:
            seen = listed[0]
            git("fetch", "-q", "origin", f"refs/ci-result/{there}")
            text, _, mark = git("log", "-1", "--format=%B", "FETCH_HEAD").strip().rpartition("\n\nasked: ")
            if mark == asked and text.startswith("merged"):
                git("fetch", "-q", "origin", "main")
                subprocess.run(["git", "merge", "-q", "--ff-only", text.split()[1]], cwd=ROOT, capture_output=True)
                print(f"ok   {text}")
                return 0
            if mark == asked and text.startswith("failed"):
                print(f"FAIL {text.removeprefix('failed: ')}")
                return 1
        # Should the result be missing, main itself says it.
        rounds += 1
        if rounds % 6 == 0:
            git("fetch", "-q", "origin", "main")
            if subprocess.run(["git", "merge-base", "--is-ancestor", asked, "origin/main"], cwd=ROOT).returncode == 0:
                print("ok   merged: main has this commit")
                return 0
            now = git("ls-remote", "origin", f"refs/heads/{there}").split()[:1]
            if now and now[0] != asked:
                git("fetch", "-q", "origin", f"refs/heads/{there}")
                if subprocess.run(["git", "merge-base", "--is-ancestor", asked, now[0]], cwd=ROOT).returncode or MARK not in git("log", "-1", "--format=%B", now[0]) and not git("log", "-1", "--format=%s", now[0]).startswith("Merge main into"):
                    print("FAIL a newer push of this branch replaced this one")
                    return 1
        time.sleep(pause)
    print(f"FAIL no result after {minutes:.0f} minutes; look at the runs of {there} on GitHub")
    return 1


def compiler_errors(output: str) -> tuple[list[str], str]:
    """The messages of `--message-format=json`, and the same output as people read it."""
    errors, text = [], []
    for line in output.splitlines():
        if not line.startswith("{"):
            text.append(line)
            continue
        item = json.loads(line)
        if item.get("reason") == "compiler-message":
            message = item["message"]
            text.append(message["rendered"] or message["message"])
            # A crate and its test build give the same message twice; "aborting due to ..." says nothing new.
            if message["level"].startswith("error") and message["spans"] and text[-1] not in errors:
                errors.append(text[-1])
    return errors, "\n".join(text)


def test_failures(output: str) -> tuple[list[str], str]:
    """The failed tests with their messages, and the number of tests that passed."""
    parts = re.findall(r"^---- (.+?) stdout ----\n(.*?)(?=^---- .+? stdout ----$|^failures:$|\Z)", output, re.M | re.S)
    failed = [f"{name}\n{body.strip()}" for name, body in parts]
    # A program that ended early (a crash, a missing file) prints no such part.
    if not failed:
        failed = re.findall(r"^(?:error|Caused by).*(?:\n(?!error).+)*", output, re.M)
    counts = [int(n) for n in re.findall(r"^test result: .*? (\d+) passed", output, re.M)]
    return failed, f"{sum(counts)} tests"


def short(items: list[str]) -> str:
    out = []
    for item in items[:SHOWN]:
        lines = [line for line in item.rstrip().splitlines() if line.strip() and "RUST_BACKTRACE" not in line]
        out += lines[:LINES] + ([f"   ... {len(lines) - LINES} more lines in the log"] if len(lines) > LINES else [])
    if len(items) > SHOWN:
        out.append(f"... and {len(items) - SHOWN} more in the log")
    return "\n".join("    " + line for line in out)


def format_code(files: list[str]) -> None:
    """Formats these files only: `cargo fmt` reads all crates each time, and rustfmt given a path reads the modules below it too."""

    if any("/fixtures/" in f for f in files):
        # Some are declared or included in a way that only `cargo fmt` follows.
        subprocess.run(["cargo", "fmt", "--all"], cwd=ROOT, capture_output=True)
        return
    # A module that is not to be formatted says so where it is declared.
    marked = subprocess.run(["git", "grep", "-h", "-A3", "rustfmt::skip", "--", "crates/*.rs"], cwd=ROOT, capture_output=True, text=True, encoding="utf-8").stdout
    skip = {Path(path).stem or name for path, name in re.findall(r'rustfmt::skip\]\s*(?:#\[(?:path = "([^"]+)")?[^\n]*\]\s*)*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+);', marked)}

    def one(file: Path) -> None:
        text = file.read_bytes()
        done = subprocess.run(["rustfmt", "--edition", EDITION], input=text, cwd=ROOT, capture_output=True)
        # What rustfmt cannot read is an error of the compiler too, which explains it better.
        if done.returncode == 0 and done.stdout and done.stdout != text:
            file.write_bytes(done.stdout)

    with ThreadPoolExecutor() as pool:
        list(pool.map(one, [ROOT / f for f in files if re.fullmatch(r"crates/.+\.rs", f) and Path(f).stem not in skip and (ROOT / f).is_file()]))


class Checks:
    def __init__(self, log: Path):
        self.log = log
        log.parent.mkdir(parents=True, exist_ok=True)
        log.write_text("", encoding="utf-8")

    def step(self, name: str, command: list[str], kind: str = "plain", some: bool = False) -> bool:
        start = time.monotonic()
        env = {**os.environ, "PYTHONDONTWRITEBYTECODE": "1", "CARGO_TERM_COLOR": "never"}
        try:
            done = subprocess.run(command, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            code, output = done.returncode, done.stdout.decode("utf-8", "replace").replace("\r\n", "\n")
        except OSError as e:
            code, output = 1, str(e)
        problems, note = [], ""
        if kind == "compiler":
            problems, output = compiler_errors(output)
        elif kind == "tests":
            problems, note = test_failures(output)
            if some and code == 0 and note == "0 tests":
                code, problems = 1, ["no test has this name in its path, so nothing was tested"]
        with self.log.open("a", encoding="utf-8") as f:
            f.write(f"\n===== {name}: {' '.join(command)}\n{output}\n")
        seconds = time.monotonic() - start
        print(f"{'ok  ' if code == 0 else 'FAIL'} {name} {seconds:.0f} s{', ' + note if note else ''}", flush=True)
        if code:
            print(short(problems or [output.strip()[-1500:]]), flush=True)
        return code == 0

    def together(self, steps: list[tuple[str, list[str]]]) -> bool:
        with ThreadPoolExecutor() as pool:
            return all(list(pool.map(lambda s: self.step(*s), steps)))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("what", nargs="?", choices=["edit", "test", "push", "wait", "all"], default="edit")
    parser.add_argument("name", nargs="?", help="with test: only tests with this in their path")
    parser.add_argument("--base", help="the branch to compare with (default: origin/main, else main)")
    args = parser.parse_args()
    if args.name and args.what != "test":
        parser.error("NAME belongs to `test`")

    # A console or pipe of Windows may not know every character of a message.
    sys.stdout.reconfigure(errors="replace")
    if args.what == "wait":
        return wait()
    if args.what == "push" and push():
        return 1
    checks = Checks(Path(os.environ.get("CARGO_TARGET_DIR") or ROOT / "target").joinpath("check.log"))
    if not os.environ.get("CARGO_TARGET_DIR") and not (ROOT / "target/debug/build").is_dir():
        # The first build of this checkout, in a cloud session for example.
        subprocess.run([sys.executable, str(ROOT / "tools/worktree.py"), "--here"], cwd=ROOT)
    files = changed_files(args.base)
    crates = crates_of(files)
    fmt = ("format", ["cargo", "fmt", "--all", "--", "--check"])
    json_errors = "--message-format=json"
    python = sys.executable
    if args.what in ("push", "all"):
        tested = [["--workspace"]] if args.what == "all" else tests_before_a_push(files, crates)
        good = checks.together([
            fmt,
            ("greyed items", [python, "tools/greyed-count.py", "--check"]),
            ("feature sets", [python, "tools/feature-sets.py"]),
            ("tools", [python, "-m", "unittest", "discover", "-s", "tools/tests"]),
        ])
        if good and all(ONLY_READ_BY_PEOPLE.fullmatch(f) for f in files):
            print("ok   nothing to compile: only task documents changed")
        else:
            # Also after a failure above, so that one run shows all there is to correct.
            good = checks.step("clippy", ["cargo", "clippy", "--workspace", "--all-targets", json_errors, "--", "-D", "warnings"], "compiler") and good
            for some in tested if good else []:
                packages, names = some[:some.index("--")] if "--" in some else some, some[some.index("--"):] if "--" in some else []
                good = (good
                    and checks.step("build tests", ["cargo", "test", *packages, "--no-run", json_errors], "compiler")
                    and checks.step(f"run tests of {crate_names(packages)}", ["cargo", "test", *packages, "--no-fail-fast", *names], "tests"))
    elif not crates and not args.name:
        print("ok   no crate changed")
        good = True
    elif args.what == "edit":
        format_code(files)
        # argos-features keeps the settings of the libraries equal; without it cargo compiles them a second time.
        same = [] if crates == ["--workspace"] else ["-p", "argos-features"]
        # The tests of a crate take as long to compile as the crate, so only for a change in them.
        tests = any(TEST_CODE.search(f) for f in files)
        name = "compile with tests" if tests else "compile (not the tests)"
        good = checks.step(name, ["cargo", "check", *crates, *same, *(["--all-targets"] if tests else []), json_errors], "compiler")
    else:
        only = [args.name] if args.name else []
        if args.name:
            crates = tests_named(args.name, crates)
        if not crates:
            print(f"FAIL no test has {args.name} in its path, and no crate changed")
            return 1
        good = (checks.step("build tests", ["cargo", "test", *crates, "--no-run", json_errors], "compiler")
            and checks.step(f"run tests of {crate_names(crates)}", ["cargo", "test", *crates, "--no-fail-fast", *only], "tests", some=bool(only)))
    if args.what == "push" and good:
        return send()
    if not good:
        print(f"full output: {checks.log}")
    return 0 if good else 1


if __name__ == "__main__":
    sys.exit(main())
