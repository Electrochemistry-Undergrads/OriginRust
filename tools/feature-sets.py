#!/usr/bin/env python3
"""Checks that every `cargo -p` selection builds the same Argos libraries (docs/perf/README.md, issue 3).

Cargo turns on the features that the selected packages need. When two selections differ, everything above the library
that differs is compiled twice. `crates/features` keeps them equal; this names what it lacks. Nothing is compiled.

    python3 tools/feature-sets.py [--target x86_64-pc-windows-msvc]
"""

import argparse
import json
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LIBRARIES = ["expr", "calc", "fit", "core", "io", "plot", "ops", "mcp"]
# The desktop app needs the most, so the others are compared with it.
REFERENCE = ["build", "-p", "argos-app"]
SELECTIONS = [
    *(["test", "--no-run", "-p", f"argos-{c}"] for c in [*LIBRARIES, "cli", "app"]),
    ["build", "-p", "argos-cli"],
    ["build", "-p", "argos-mcp"],
    ["test", "--no-run", "--workspace"],
    ["test", "--no-run", "--workspace", "--exclude", "argos-app"],
]


# What `check.py test NAME` builds: one test program. All of it must be there already after `cargo test --workspace`.
PROGRAMS = [["test", "--no-run", "-p", f"argos-{c}", "--test", "it"] for c in ["expr", "calc", "fit", "core", "io", "plot", "cli", "mcp"]]


def whole_keys(units):
    """Each unit with everything below it, as cargo tells one from another, and its name."""
    known = {}

    def one(i):
        if i not in known:
            u = units[i]
            below = tuple(sorted(one(d["index"]) for d in u["dependencies"]))
            known[i] = hash((key(u), tuple(u["features"]), json.dumps(u["profile"], sort_keys=True), below))
        return known[i]

    return {one(i): name(u) for i, u in enumerate(units)}


def unit_graph(selection, target):
    command = ["cargo", *selection, "--unit-graph", "-Z", "unstable-options"]
    if target:
        command += ["--target", target]
    # The unit graph is a nightly option; this lets the stable cargo print it.
    env = {**os.environ, "RUSTC_BOOTSTRAP": "1"}
    done = subprocess.run(command, cwd=ROOT, env=env, capture_output=True, text=True)
    if done.returncode:
        sys.exit(f"{' '.join(command)} failed:\n{done.stderr}")
    return json.loads(done.stdout)["units"]


def name(unit):
    package = unit["pkg_id"].rsplit("/", 1)[-1]
    return package if unit["target"]["kind"][0] != "custom-build" else f"{package} (build script)"


def key(unit):
    """What makes a unit the same one in two graphs."""
    return unit["pkg_id"], unit["target"]["name"], unit["target"]["kind"][0], unit["mode"], unit["platform"]


def settings(unit):
    profile = {k: v for k, v in unit["profile"].items() if k != "name"}
    return {**{f"feature {f}": True for f in unit["features"]}, **profile}


def library(units, crate):
    for i, u in enumerate(units):
        if u["target"]["name"] == f"argos_{crate}" and u["target"]["kind"][0] == "lib" and u["mode"] == "build":
            return i
    return None


def differences(a, i, b, j, seen, found):
    """Walks two graphs side by side and notes each package whose settings differ."""
    if (i, j) in seen:
        return
    seen.add((i, j))
    left, right = settings(a[i]), settings(b[j])
    for k in sorted(left.keys() | right.keys()):
        if left.get(k) != right.get(k):
            found.add(f"{name(a[i])}: {k} is {left.get(k, 'off')}, in the app {right.get(k, 'off')}")
    da = {key(a[d["index"]]): d["index"] for d in a[i]["dependencies"]}
    db = {key(b[d["index"]]): d["index"] for d in b[j]["dependencies"]}
    for k in da.keys() ^ db.keys():
        found.add(f"{name(a[i])}: depends on {k[0].rsplit('/', 1)[-1]} only {'here' if k in da else 'in the app'}")
    for k in da.keys() & db.keys():
        differences(a, da[k], b, db[k], seen, found)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--target", help="check the build for another platform")
    target = parser.parse_args().target
    with ThreadPoolExecutor(4) as pool:
        reference, *graphs = pool.map(lambda s: unit_graph(s, target), [REFERENCE, *SELECTIONS, *PROGRAMS])
    bad = False
    workspace = whole_keys(graphs[SELECTIONS.index(["test", "--no-run", "--workspace"])])
    for selection, units in zip(PROGRAMS, graphs[len(SELECTIONS):]):
        again = sorted({n for k, n in whole_keys(units).items() if k not in workspace})
        if again:
            bad = True
            print(f"cargo {' '.join(selection)} compiles again what cargo test --workspace has: {', '.join(again)}")
    for selection, units in zip(SELECTIONS, graphs):
        found = set()
        for crate in LIBRARIES:
            i, j = library(units, crate), library(reference, crate)
            if i is not None and j is not None:
                differences(units, i, reference, j, set(), found)
        if found:
            bad = True
            print(f"cargo {' '.join(selection)} builds other libraries than cargo {' '.join(REFERENCE)}:")
            for line in sorted(found):
                print(f"  {line}")
    if bad:
        sys.exit("Add what is missing to crates/features/Cargo.toml.")
    print("Every selection builds the same Argos libraries.")


if __name__ == "__main__":
    main()
