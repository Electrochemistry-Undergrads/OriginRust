#!/usr/bin/env python3
"""Writes the licence texts of the program: Argos's own files, the fonts embedded in the app, the
Rust standard library and every library that goes into argos-app for the given targets.

Run it after `cargo fetch --locked`. It uses only the standard library. The app shows the file in
Help > About > Licences: crates/app/build.rs copies it in when ARGOS_LICENSES names it.
"""
import argparse
import hashlib
import json
import re
import subprocess
import sys
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SPDX_DIR = ROOT / "third-party" / "spdx"
OWN_FILES = ["LICENSE-MIT", "LICENSE-APACHE", "NOTICE", "ATTRIBUTION.md"]
FONT_DIR = ROOT / "third-party" / "egui-default-fonts"
STD_FILE = "COPYRIGHT-library.html"
TARGETS = ["x86_64-pc-windows-msvc", "aarch64-apple-darwin", "x86_64-apple-darwin"]
# Ubuntu-font-1.0 is the licence of the fonts embedded through epaint_default_fonts (see ATTRIBUTION.md).
# A licence is shipped only when it is one of these, or an OR alternative is. GPL, LGPL, AGPL and
# MPL alone fail the check, and so does every licence this list does not know.
PERMISSIVE = {
    "0BSD", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "BSL-1.0", "CC0-1.0", "CDLA-Permissive-2.0",
    "ISC", "MIT", "MIT-0", "OFL-1.1", "Ubuntu-font-1.0", "Unicode-3.0", "Unicode-DFS-2016", "Unlicense", "Zlib",
}
LICENCE_FILE = re.compile(r"^(LICEN[CS]E|COPYING|NOTICE|UNLICEN[CS]E)", re.IGNORECASE)
# One capturing group per alternative; the group that matched says what the token is.
TOKEN = re.compile(r"\s*(?:(\()|(\))|(OR|AND|WITH)(?![\w.+-])|(/)|([A-Za-z0-9][A-Za-z0-9.+-]*))")


class LicenceError(Exception):
    pass


def parse_licence(expr):
    """The expression as a tree: ('id', name), ('and', [...]) or ('or', [...]). '/' means OR, as in old crates."""
    text = expr.strip()
    tokens, pos = [], 0
    while pos < len(text):
        m = TOKEN.match(text, pos)
        if not m:
            raise LicenceError(f"cannot read the licence expression {expr!r}")
        index = m.lastindex
        value = m.group(index)
        kind = {1: "(", 2: ")", 3: value, 4: "OR", 5: "ID"}[index]
        tokens.append((kind, value))
        pos = m.end()

    where = [0]

    def peek():
        return tokens[where[0]][0] if where[0] < len(tokens) else None

    def advance():
        where[0] += 1
        return tokens[where[0] - 1]

    def or_expr():
        items = [and_expr()]
        while peek() == "OR":
            advance()
            items.append(and_expr())
        return items[0] if len(items) == 1 else ("or", items)

    def and_expr():
        items = [atom()]
        while peek() == "AND":
            advance()
            items.append(atom())
        return items[0] if len(items) == 1 else ("and", items)

    def atom():
        if peek() is None:
            raise LicenceError(f"the licence expression {expr!r} ends too early")
        kind, value = advance()
        if kind == "(":
            node = or_expr()
            if peek() != ")":
                raise LicenceError(f"the licence expression {expr!r} has no closing bracket")
            advance()
            return node
        if kind != "ID":
            raise LicenceError(f"unexpected {value!r} in the licence expression {expr!r}")
        if peek() == "WITH":
            advance()
            if peek() != "ID":
                raise LicenceError(f"the licence exception is missing in {expr!r}")
            advance()
        return ("id", value)

    node = or_expr()
    if where[0] != len(tokens):
        raise LicenceError(f"unexpected {tokens[where[0]][1]!r} in the licence expression {expr!r}")
    return node


def licence_ids(node):
    if node[0] == "id":
        return [node[1]]
    return [name for child in node[1] for name in licence_ids(child)]


def accepted(node):
    if node[0] == "id":
        return node[1] in PERMISSIVE
    results = [accepted(child) for child in node[1]]
    return all(results) if node[0] == "and" else any(results)


def check_licence(name, expr):
    """Returns the parsed expression, or raises LicenceError naming the package."""
    if not expr:
        raise LicenceError(f"{name}: no licence expression in its Cargo.toml")
    try:
        node = parse_licence(expr)
    except LicenceError as error:
        raise LicenceError(f"{name}: {error}") from None
    if not accepted(node):
        refused = [i for i in licence_ids(node) if i not in PERMISSIVE]
        raise LicenceError(f"{name}: the licence {expr!r} is not allowed (not permissive or unknown: {', '.join(refused)})")
    return node


@dataclass
class Package:
    name: str
    version: str
    licence: str
    authors: list
    repository: str
    folder: Path
    files: list = field(default_factory=list)


def licence_files(folder):
    """The top-level files named LICENSE, COPYING, NOTICE and so on, and every file in a LICENSES folder."""
    found = [p for p in folder.iterdir() if p.is_file() and LICENCE_FILE.match(p.name)]
    licenses_dir = folder / "LICENSES"
    if licenses_dir.is_dir():
        found += [p for p in licenses_dir.iterdir() if p.is_file()]
    return sorted(found, key=lambda p: p.name)


def without_email(author):
    return re.sub(r"\s*<[^>]*>", "", author).strip()


def tree_pairs(tree_lines):
    """(name, version) of each line of `cargo tree --prefix none --format "{p}|{l}|{r}"`; a path package has its folder after its version."""
    pairs = set()
    for line in tree_lines:
        m = re.match(r"^(\S+) v?(\S+)(?: \(.*\))?$", line.split("|", 1)[0].strip())
        if m:
            pairs.add((m.group(1), m.group(2)))
    return pairs


def select_packages(metadata, pairs):
    """The packages of the pairs, without the workspace's own crates (their licence is the top file)."""
    members = set(metadata["workspace_members"])
    by_key = {(p["name"], p["version"]): p for p in metadata["packages"]}
    packages = []
    for name, version in sorted(pairs):
        pkg = by_key.get((name, version))
        if pkg is None:
            raise LicenceError(f"{name} {version} is not in the cargo metadata; run cargo fetch --locked")
        if pkg["id"] in members:
            continue
        folder = Path(pkg["manifest_path"]).parent
        packages.append(Package(
            name, version, pkg.get("license") or "", [without_email(a) for a in pkg.get("authors", [])],
            pkg.get("repository") or pkg.get("homepage") or "", folder, licence_files(folder)))
    return packages


def read_text(path):
    return path.read_bytes().decode("utf-8", "replace").replace("\r\n", "\n").rstrip() + "\n"


def standard_text(pkg, spdx_id, spdx_dir):
    """The standard text of a licence, for a package without a licence file. {{AUTHORS}} becomes the package's authors."""
    path = spdx_dir / f"{spdx_id}.txt"
    if not path.is_file():
        raise LicenceError(f"{pkg.name}: it has no licence file and third-party/spdx/{spdx_id}.txt does not exist")
    authors = ", ".join(pkg.authors) or f"the authors of {pkg.name}"
    return read_text(path).replace("{{AUTHORS}}", authors)


def build(packages, own, std, spdx_dir=SPDX_DIR):
    """The text of the file. own: [(owner, [paths])]. std: the path of the Rust standard library's licence, or None.

    Returns (text, packages without a licence file). Raises LicenceError with every problem found."""
    texts = {}  # digest -> [number, text, users]

    def ref(text, user):
        digest = hashlib.sha256(text.encode()).hexdigest()
        if digest not in texts:
            texts[digest] = [len(texts) + 1, text, []]
        texts[digest][2].append(user)
        return texts[digest][0]

    blocks, errors, without_file = [], [], 0
    for owner, paths in own:
        refs = [f"{p.name} [{ref(read_text(p), f'{owner} ({p.name})')}]" for p in paths]
        blocks.append("\n".join([owner, "  Licence files: " + ", ".join(refs)]))
    if std is None:
        blocks.append("Rust standard library\n  The file " + STD_FILE + " was not found in the Rust toolchain: "
                      "its licence texts are missing from this file.")
    else:
        blocks.append("Rust standard library\n  Licence file: " + STD_FILE + f" [{ref(read_text(std), 'Rust standard library (' + STD_FILE + ')')}]")

    for pkg in packages:
        user = f"{pkg.name} {pkg.version}"
        head = [user, f"  Licence: {pkg.licence or 'none given'}", f"  Repository: {pkg.repository or 'not given'}"]
        if pkg.authors:
            head.append("  Authors: " + ", ".join(pkg.authors))
        try:
            ids = sorted(set(licence_ids(check_licence(pkg.name, pkg.licence))))
            if pkg.files:
                refs = [f"{p.name} [{ref(read_text(p), f'{user} ({p.name})')}]" for p in pkg.files]
                head.append("  Licence files: " + ", ".join(refs))
            else:
                without_file += 1
                # Only the permissive alternatives: a GPL alternative of an OR is not shipped with the program.
                refs = [f"{spdx_id} [{ref(standard_text(pkg, spdx_id, spdx_dir), f'{user} (standard text of {spdx_id}, no licence file in the package)')}]" for spdx_id in ids if spdx_id in PERMISSIVE]
                head.append("  No licence file in the package; the standard text of its licence: " + ", ".join(refs))
        except LicenceError as error:
            errors.append(str(error))
            continue
        blocks.append("\n".join(head))
    if errors:
        raise LicenceError("\n".join(errors))

    out = ["Licence texts of Argos and the libraries it contains.",
           "Generated by tools/third-party-licenses.py.", ""]
    out += [block + "\n" for block in blocks]
    for number, text, users in sorted(texts.values()):
        out += ["=" * 72, f"[{number}] used by: " + "; ".join(sorted(set(users))), "=" * 72, text]
    return "\n".join(out), len(packages), without_file


def cargo(*args):
    # cargo writes UTF-8; on Windows Python would decode it with the ANSI code page and garble author names
    done = subprocess.run(["cargo", *args, "--locked"], cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
    if done.returncode != 0:
        raise LicenceError(f"cargo {' '.join(args)} failed:\n{done.stderr}")
    return done.stdout


def rust_std_licence():
    # same reason as in cargo(): the path is UTF-8 output
    sysroot = subprocess.run(["rustc", "--print", "sysroot"], capture_output=True, text=True, encoding="utf-8").stdout.strip()
    path = Path(sysroot) / "share" / "doc" / "rust" / STD_FILE
    return path if path.is_file() else None


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path, default=ROOT / "target" / "third-party-licenses.txt")
    parser.add_argument("--target", action="append", dest="targets", help="a target triple; the default is the three desktop targets")
    parser.add_argument("--strict", action="store_true", help="fail when the Rust standard library's licence file is missing")
    args = parser.parse_args(argv)
    try:
        pairs = set()
        for target in args.targets or TARGETS:
            tree = cargo("tree", "-p", "argos-app", "-e", "normal", "--target", target, "--prefix", "none", "--format", "{p}|{l}|{r}")
            pairs |= tree_pairs(tree.splitlines())
        metadata = json.loads(cargo("metadata", "--format-version", "1"))
        packages = select_packages(metadata, pairs)
        own = [("Argos", [ROOT / name for name in OWN_FILES]),
               ("Fonts embedded in Argos (epaint_default_fonts)", sorted(p for p in FONT_DIR.iterdir() if p.is_file()))]
        std = rust_std_licence()
        if std is None:
            message = f"{STD_FILE} was not found in the Rust toolchain"
            if args.strict:
                raise LicenceError(message)
            print(f"warning: {message}", file=sys.stderr)
        text, count, without_file = build(packages, own, std)
    except LicenceError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(text, encoding="utf-8")
    print(f"{count} packages, {without_file} without a licence file; {len(text.encode())} bytes written to {args.out}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
