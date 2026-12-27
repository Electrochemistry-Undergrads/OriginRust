#!/usr/bin/env python3
"""Makes the worktree of a task, with the libraries already compiled.

    python3 tools/worktree.py NAME [--start REF]     new branch NAME in .claude/worktrees/NAME
    python3 tools/worktree.py --here                 only the libraries, for the checkout this file is in (check.py does it too)
    python3 tools/worktree.py --libraries            compiles the libraries into a store in the home folder, for all checkouts

Most of a first build is the libraries from crates.io, and they are the same in every worktree. This links the compiled ones
from the build folder that has the most of them (another worktree's or the store) into the new one: no time, no space.
Argos's own crates are never taken over: cargo compares only file times, and could take old code for new.
"""

from __future__ import annotations

import argparse
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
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


MADE_BY = "made-by-rust.txt"
STORE = Path.home() / ".cache" / "argos-libraries"


def worktrees(here: Path) -> list[Path]:
    """All worktrees; the main checkout is the first."""
    return [Path(line[9:]) for line in git("worktree", "list", "--porcelain", cwd=here).splitlines() if line.startswith("worktree ")]


def compiler(tree: Path) -> str:
    """The line that tells one Rust compiler from another."""
    done = subprocess.run(["rustc", "-vV"], cwd=tree, capture_output=True, text=True, encoding="utf-8")
    found = re.search(r"commit-hash: \w+", done.stdout)
    return found[0] if found else "unknown compiler"


def made_by(folder: Path, rust: str) -> bool:
    """Whether the last build in a build folder used this compiler; cargo takes no library of another one."""
    # Cargo writes its note at the end, so a store that was stopped at the time limit needs one of ours.
    notes = [folder / ".rustc_info.json", folder / MADE_BY]
    return any(n.is_file() and rust in n.read_text(encoding="utf-8", errors="replace") for n in notes)


def fill(tree: Path, trees: list[Path]) -> int:
    """Gives a checkout the compiled libraries of the build folder that has the most of them; returns how many."""
    places = [STORE, *(f for t in trees if t != tree for f in [t / "target", *(t / "target").glob("wt-*")])]
    rust = compiler(tree)
    folders = [f for f in places if (f / "debug/build").is_dir() and made_by(f, rust)]
    if not folders:
        return 0
    names = shared_libraries((tree / "Cargo.lock").read_text(encoding="utf-8"))
    return take_over(max(folders, key=lambda f: sum(1 for n in names if (f / "debug/build" / n).is_dir())), tree / "target", names)


def without_code(tree: Path, copy: Path) -> None:
    """Copies the workspace with every source file of our crates empty: cargo then compiles the libraries and hardly anything else."""
    for name in git("ls-files", "-z", "--", "Cargo.toml", "Cargo.lock", ".cargo", "rust-toolchain*", "third-party", "crates", cwd=tree).split("\0"):
        ours = name.startswith("crates/")
        if not name or not (tree / name).is_file() or ours and not name.endswith((".rs", "Cargo.toml")):
            continue
        (copy / name).parent.mkdir(parents=True, exist_ok=True)
        if ours and name.endswith(".rs"):
            (copy / name).write_text("fn main() {}\n", encoding="utf-8")
        else:
            shutil.copy2(tree / name, copy / name)


def compile_libraries(tree: Path, limit: float | None) -> int:
    """Compiles all libraries into the store. After `limit` seconds it stops; what is finished stays and counts."""
    end = time.monotonic() + limit if limit else None
    env = {k: v for k, v in os.environ.items() if not k.startswith("CARGO_PROFILE_")} | {"CARGO_TARGET_DIR": str(STORE)}
    rust = compiler(tree)
    if STORE.is_dir() and not made_by(STORE, rust):
        shutil.rmtree(STORE)  # of an older Rust
    STORE.mkdir(parents=True, exist_ok=True)
    (STORE / MADE_BY).write_text(rust, encoding="utf-8")
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        without_code(tree, Path(folder))
        for command in (["check", "--workspace", "--all-targets"], ["test", "--workspace", "--no-run"]):
            start = time.monotonic()
            run = subprocess.Popen(["cargo", *command, "--locked", "-q"], cwd=folder, env=env,
                                   stderr=subprocess.PIPE, start_new_session=os.name == "posix")
            try:
                errors = run.communicate(timeout=max(1.0, end - start) if end else None)[1].decode("utf-8", "replace")
            except BaseException as e:
                # The compilers cargo has started too.
                if os.name == "posix":
                    os.killpg(run.pid, signal.SIGKILL)
                else:
                    subprocess.run(["taskkill", "/F", "/T", "/PID", str(run.pid)], capture_output=True)
                run.communicate()
                if not isinstance(e, subprocess.TimeoutExpired):
                    raise
                print(f"cargo {command[0]}: stopped at the time limit; the libraries that are finished stay")
                return 0
            if run.returncode:
                print(errors[-2000:])
                return run.returncode
            print(f"cargo {command[0]}: {time.monotonic() - start:.0f} s")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("name", nargs="?", help="the branch, also the name of the folder")
    parser.add_argument("--start", help="where the branch starts (default: origin/main, else main)")
    parser.add_argument("--here", action="store_true", help="only take the libraries over, into this checkout")
    parser.add_argument("--libraries", action="store_true", help="compile the libraries into the store")
    parser.add_argument("--limit", type=float, help="with --libraries: stop after so many seconds")
    args = parser.parse_args()
    if bool(args.name) + args.here + args.libraries != 1:
        parser.error("give a NAME, --here or --libraries")

    here = Path(__file__).resolve().parents[1]
    if args.libraries:
        return compile_libraries(here, args.limit)
    trees = worktrees(here)
    if args.here:
        print(f"{fill(here, trees)} compiled libraries taken over")
        return 0
    # GitHub merges into origin/main; a local main may be old.
    subprocess.run(["git", "fetch", "-q", "origin", "main"], cwd=here, capture_output=True)
    known = git("for-each-ref", "--format=%(refname:short)", "refs/remotes/origin/main", "refs/heads/main", cwd=here).split()
    start = args.start or ("origin/main" if "origin/main" in known else known[0] if known else "HEAD")
    new = trees[0] / ".claude" / "worktrees" / args.name.replace("/", "-")
    git("worktree", "add", "--no-track", str(new), "-b", args.name, start, cwd=trees[0])
    taken = fill(new, trees)
    print(f"{new}\nbranch {args.name} from {start}, {taken} compiled libraries taken over")
    if not taken and any((tree / "target/debug/.fingerprint").is_dir() for tree in trees):
        print("The build folders are from an older cargo, whose libraries cannot be taken over: run `rustup update stable`. "
              "The first build here takes minutes.")
    elif not taken:
        print("No build folder has any for this version of Rust: the first build here takes minutes. "
              "To save that next time, run `python3 tools/worktree.py --libraries` once.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
