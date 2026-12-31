#!/usr/bin/env python3
"""Makes the files that users download, and the list of them that the app reads to update itself.

    python3 tools/package.py zip SYSTEM PROGRAM OUT     windows: Argos.exe in a zip; macos, macos-intel: Argos.app in a zip
    python3 tools/package.py list OUT --build N --commit SHA --tag TAG --date DATE     writes OUT/argos.txt

SYSTEM is the name in crates/app/src/updater.rs, which reads the list. It uses only the standard library.
"""
import argparse
import hashlib
import plistlib
import re
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SYSTEMS = ["windows", "macos", "macos-intel"]


def version() -> str:
    return re.search(r'(?m)^\[workspace\.package\]\nversion = "([^"]+)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8"))[1]


def bundle(program: Path, app: Path) -> None:
    """The folder that macOS shows as one program."""
    (app / "Contents/MacOS").mkdir(parents=True)
    (app / "Contents/Resources").mkdir()
    shutil.copy(program, app / "Contents/MacOS/argos-app")
    (app / "Contents/MacOS/argos-app").chmod(0o755)
    shutil.copy(ROOT / "crates/app/assets/icon/Argos.icns", app / "Contents/Resources/Argos.icns")
    info = {
        "CFBundleName": "Argos", "CFBundleDisplayName": "Argos", "CFBundleIdentifier": "com.electrochemistry-undergrads.argos",
        "CFBundleExecutable": "argos-app", "CFBundleIconFile": "Argos", "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": version(), "CFBundleVersion": version(), "CFBundleInfoDictionaryVersion": "6.0",
        "LSApplicationCategoryType": "public.app-category.education", "LSMinimumSystemVersion": "11.0",
        "NSHighResolutionCapable": True,
    }
    (app / "Contents/Info.plist").write_bytes(plistlib.dumps(info))


def make_zip(system: str, program: Path, out: Path) -> Path:
    out.mkdir(parents=True, exist_ok=True)
    file = out / f"Argos-{system}.zip"
    file.unlink(missing_ok=True)
    if system == "windows":
        with zipfile.ZipFile(file, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
            z.write(program, "Argos.exe")
        return file
    app = out / f"{system}-bundle" / "Argos.app"
    shutil.rmtree(app.parent, ignore_errors=True)
    bundle(program, app)
    # Without a developer account of Apple the signature is one "of nobody": it shows only that no file was changed.
    subprocess.run(["codesign", "--force", "--deep", "--sign", "-", app], check=True)
    subprocess.run(["codesign", "--verify", "--deep", "--strict", app], check=True)
    subprocess.run(["ditto", "-c", "-k", "--keepParent", "--zlibCompressionLevel", "9", app, file], check=True)
    shutil.rmtree(app.parent)
    return file


def make_list(out: Path, build: str, commit: str, tag: str, date: str) -> str:
    """The text of argos.txt. Every system must be there: a missing one would get no updates."""
    if not re.fullmatch(r"\d{12}", build):
        raise SystemExit(f"error: the build is not yyyymmddhhmm: {build}")
    lines = [f"build={build}", f"commit={commit}", f"tag={tag}", f"version={version()}", f"date={date}"]
    for system in SYSTEMS:
        file = out / f"Argos-{system}.zip"
        if not file.is_file():
            raise SystemExit(f"error: {file} is missing")
        data = file.read_bytes()
        lines += [f"{system}.file={file.name}", f"{system}.size={len(data)}", f"{system}.sha256={hashlib.sha256(data).hexdigest()}"]
    return "\n".join(lines) + "\n"


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    one = commands.add_parser("zip")
    one.add_argument("system", choices=SYSTEMS)
    one.add_argument("program", type=Path)
    one.add_argument("out", type=Path)
    names = commands.add_parser("list")
    names.add_argument("out", type=Path)
    for option in ("build", "commit", "tag", "date"):
        names.add_argument(f"--{option}", required=True)
    args = parser.parse_args(argv)
    if args.command == "zip":
        file = make_zip(args.system, args.program, args.out)
        print(f"SIZE {file.name} installed {args.program.stat().st_size} download {file.stat().st_size}")
    else:
        text = make_list(args.out, args.build, args.commit, args.tag, args.date)
        (args.out / "argos.txt").write_text(text, encoding="utf-8", newline="\n")
        print(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
