#!/usr/bin/env python3
"""Opens the window of a finished app once, as a person would: python3 tools/try-window.py PROGRAM

Makes a graph from a small file, fits it, opens the project in the window with `--screenshot` and checks that a picture of
the window comes back. The picture is printed as base64 between two marks, so that it can be taken from the log of a run on
a computer nobody sits at (`packages.yml`)."""

import base64
import math
import subprocess
import sys
import tempfile
from pathlib import Path


def main() -> int:
    program = str(Path(sys.argv[1]).resolve())
    with tempfile.TemporaryDirectory() as folder:
        data, project, figure, picture = (Path(folder, n) for n in ("wave.csv", "wave.argos", "wave.png", "window.png"))
        rows = [f"{i / 10},{2 + 5 * math.exp(-(((i / 10 - 5) / 1.5) ** 2)) + 0.1 * math.sin(i * 7)}" for i in range(101)]
        data.write_text("Time,Signal\n" + "\n".join(rows) + "\n", encoding="utf-8")
        steps = [
            ["fit", str(data), "-m", "Gauss"],
            ["plot", str(data), "-o", str(figure), "--save", str(project)],
            ["--no-recovery", "--screenshot", str(picture), str(project)],
        ]
        for step in steps:
            done = subprocess.run([program, *step], capture_output=True, timeout=180)
            text = (done.stdout + done.stderr).decode("utf-8", "replace").strip()
            print(f"{step[0]}: exit code {done.returncode}\n{text[-1500:]}")
            if done.returncode != 0:
                return 1
        for file in (figure, picture):
            if not file.is_file() or file.stat().st_size < 5_000:
                print(f"error: no picture {file.name}")
                return 1
        print("PICTURE BEGINS")
        print(base64.encodebytes(picture.read_bytes()).decode())
        print("PICTURE ENDS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
