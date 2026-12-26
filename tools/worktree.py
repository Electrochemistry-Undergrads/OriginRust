#!/usr/bin/env python3
"""Makes the worktree of a task, with the libraries already compiled.

    python3 tools/worktree.py NAME [--start REF]     new branch NAME in .claude/worktrees/NAME

Most of a first build is the libraries from crates.io, and they are the same in every worktree. This links the compiled ones
from the build folder of the main checkout (or of the worktree that has the most of them) into the new one: no time, no space.
Argos's own crates are never taken over: cargo compares only file times, and could take old code for new.
"""

from __future__ import annotations

import argparse
import os
import re
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path


def git(*args: str, cwd: Path | None = None) -> str:
    done = subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True, encoding="utf-8")
    if done.returncode:
        sys.exit(f"git {' '.join(args)}: {done.stderr.strip()}")
    return done.stdout


def shared_libraries(lock: str) -> set[str]:
    """The packages of a Cargo.lock that come from crates.io and need nothing from this repository."""
    needs, local = {}, set()
    for package in lock.split("[[package]]")[1:]:
        name = re.search(r'^name = "(.+)"$', package, re.M)[1]
        needs.setdefault(name, set()).update(re.findall(r'^ "([^" ]+)', package, re.M))
        if not re.search(r'^source = "registry\+', package, re.M):
            local.add(name)
    while more := {name for name, of in needs.items() if name not in local and of & local}:
        local |= more
    return set(needs) - local


def take_over(source: Path, target: Path, names: set[str]) -> int:
    """Links the compiled libraries of one build folder into another; returns how many."""

    def unit(folder: Path) -> bool:
        new, notes = target / folder.relative_to(source), folder / "fingerprint"
        if new.exists():
            return False
        try:
            # Cargo writes NAME (a hash) and NAME.json last. While it compiles, or after an error, one is missing or empty.
            finished = {n: n.with_suffix("").read_bytes() for n in notes.glob("*.json") if n.with_suffix("").is_file()}
            if not finished or not all(finished.values()):
                return False
            # What a build script wrote is copied: a later run may write into the same file. The compiler makes new files.
            script = any(n.name.startswith("run-build-script") for n in finished)
            for file in [f for f in folder.rglob("*") if f.is_file()]:
                to = new / file.relative_to(folder)
                to.parent.mkdir(parents=True, exist_ok=True)
                try:
                    if script or file.suffix not in LINKED:
                        raise OSError
                    os.link(file, to)
                except OSError:
                    shutil.copy2(file, to)
            if all(n.with_suffix("").read_bytes() == was for n, was in finished.items()):
                return True
        except OSError:
            pass  # cargo is at work in that folder and took a file away
        shutil.rmtree(new, ignore_errors=True)
        return False

    units = [u for n in names if (source / "debug/build" / n).is_dir() for u in (source / "debug/build" / n).iterdir() if u.is_dir()]
    with ThreadPoolExecutor(8) as pool:
        return sum(pool.map(unit, units))


LINKED = {".rlib", ".rmeta", ".so", ".dylib", ".dll", ".exe", ".pdb"}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("name", help="the branch, also the name of the folder")
    parser.add_argument("--start", help="where the branch starts (default: main, else origin/main)")
    args = parser.parse_args()

    here = Path(__file__).resolve().parents[1]
    trees = [Path(line[9:]) for line in git("worktree", "list", "--porcelain", cwd=here).splitlines() if line.startswith("worktree ")]
    main_checkout = trees[0]
    known = git("for-each-ref", "--format=%(refname:short)", "refs/heads/main", "refs/remotes/origin/main", cwd=here).split()
    start = args.start or (known[0] if known else "HEAD")
    new = main_checkout / ".claude" / "worktrees" / args.name.replace("/", "-")
    git("worktree", "add", "--no-track", str(new), "-b", args.name, start, cwd=main_checkout)

    folders = [f for tree in trees for f in [tree / "target", *(tree / "target").glob("wt-*")] if (f / "debug/build").is_dir()]
    taken = 0
    if folders:
        names = shared_libraries((new / "Cargo.lock").read_text(encoding="utf-8"))
        best = max(folders, key=lambda f: sum(1 for n in names if (f / "debug/build" / n).is_dir()))
        taken = take_over(best, new / "target", names)
    print(f"{new}\nbranch {args.name} from {start}, {taken} compiled libraries taken over")
    if not taken and any((tree / "target/debug/.fingerprint").is_dir() for tree in trees):
        print("The build folders are from an older cargo, whose libraries cannot be taken over: run `rustup update stable`. "
              "The first build here takes minutes.")
    elif not taken:
        print("No build folder has any yet: the first build here takes minutes. To save that next time, run once in the main checkout:\n"
              f"  cd {main_checkout} && cargo test --workspace --no-run && cargo clippy --workspace --all-targets")


if __name__ == "__main__":
    main()
