#!/usr/bin/env python3
"""The checks of a task, with short output: one line for each step, the errors only, everything else in a log file.

    python3 tools/check.py               after an edit: formats the code, and `cargo check` of the crates you changed
    python3 tools/check.py test [NAME]   the tests of the crates you changed (only those with NAME in their path)
    python3 tools/check.py push          in a cloud session, once before the push: as `all`, but only the tests of the changed crates
                                         and of those that use them (the app's only if it changed); GitHub runs the others
    python3 tools/check.py all           once, after merging main and before the merge: everything CI checks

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


def with_users(crates: list[str]) -> list[str]:
    """The changed crates and all that depend on them, without the app unless it changed itself: its tests take longest."""
    if crates == ["--workspace"]:
        return crates
    manifests = {f"argos-{p.parent.name}": p.read_text(encoding="utf-8") for p in (ROOT / "crates").glob("*/Cargo.toml")}
    uses = {c: set(re.findall(r"^(argos-[a-z]+)\b", text, re.M)) for c, text in manifests.items()}
    chosen = {c for c in crates if c != "-p"}
    while more := {c for c, of in uses.items() if c not in chosen and c != "argos-app" and of & chosen}:
        chosen |= more
    return [a for c in sorted(chosen) for a in ("-p", c)]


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
    parser.add_argument("what", nargs="?", choices=["edit", "test", "push", "all"], default="edit")
    parser.add_argument("name", nargs="?", help="with test: only tests with this in their path")
    parser.add_argument("--base", help="the branch to compare with (default: origin/main, else main)")
    args = parser.parse_args()
    if args.name and args.what != "test":
        parser.error("NAME belongs to `test`")

    # A console or pipe of Windows may not know every character of a message.
    sys.stdout.reconfigure(errors="replace")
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
        tested = ["--workspace"] if args.what == "all" else with_users(crates)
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
            if tested:
                good = (good
                    and checks.step("build tests", ["cargo", "test", *tested, "--no-run", json_errors], "compiler")
                    and checks.step(f"run tests of {crate_names(tested)}", ["cargo", "test", *tested, "--no-fail-fast"], "tests"))
            if args.what == "push" and good:
                print("Not all tests ran. Push now, and merge into main only when GitHub's `ci` is green for that very commit.")
    elif not crates and not args.name:
        print("ok   no crate changed")
        good = True
    elif args.what == "edit":
        # What rustfmt cannot read is an error of the compiler too, which explains it better.
        subprocess.run(["cargo", "fmt", "--all"], cwd=ROOT, capture_output=True)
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
    if not good:
        print(f"full output: {checks.log}")
    return 0 if good else 1


if __name__ == "__main__":
    sys.exit(main())
