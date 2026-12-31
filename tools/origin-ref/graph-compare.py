"""Graphs of Origin and of Argos side by side, all in one run.

    python graph-compare.py DIR [--no-origin] [--only NAME,NAME] [--argos PATH]

DIR/scripts/<name>.lines.txt   makes one graph in Origin, saves DIR/opj/<name>.opj and exports DIR/origin/<name>.png
                               (graph-cases.py writes these scripts)
DIR/argos/<name>.png           the same project, read and drawn by Argos
DIR/pairs/<name>.png           both pictures, Origin on the left
DIR/sheets/sheetNN.png         six pairs each, the most different graphs first
DIR/report.tsv                 difference in per cent, name, what went wrong

The scripts run through the Origin pool (origin-pool.ps1 start), so this takes seconds for each graph and one minute or
so for a hundred. The difference is the mean of |a - b| over both pictures after a light blur; it only ranks them.
"""
import argparse, concurrent.futures as cf, os, subprocess, sys, time
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageStat

here = os.path.dirname(os.path.abspath(__file__))
ap = argparse.ArgumentParser()
ap.add_argument("dir")
ap.add_argument("--no-origin", action="store_true")
ap.add_argument("--only", default="")
ap.add_argument("--argos", default=os.path.join(here, "..", "..", "target", "wt-origin-pool", "debug", "argos.exe"))
a = ap.parse_args()
D = os.path.abspath(a.dir)
a.argos = os.path.abspath(a.argos)  # a relative path is not found by CreateProcess
for s in ("opj", "origin", "argos", "pairs", "sheets", "out"):
    os.makedirs(os.path.join(D, s), exist_ok=True)
names = sorted(f[: -len(".lines.txt")] for f in os.listdir(os.path.join(D, "scripts")) if f.endswith(".lines.txt"))
if a.only:
    names = [n for n in names if n in a.only.split(",")]
t0 = time.time()
if not a.no_origin:
    for n in names:
        for f in (f"opj/{n}.opj", f"origin/{n}.png"):
            if os.path.exists(os.path.join(D, f)):
                os.remove(os.path.join(D, f))
    q = lambda p: "'" + p.replace("'", "''") + "'"
    cmd = "& %s run -Script %s -OutDir %s -WorkDir %s -TimeoutSec 60" % (
        q(os.path.join(here, "origin-pool.ps1")),
        ",".join(q(os.path.join(D, "scripts", n + ".lines.txt")) for n in names),
        q(os.path.join(D, "out")), q(D))
    subprocess.run(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", cmd], check=False)
    print("Origin: %.0f s for %d graphs" % (time.time() - t0, len(names)), flush=True)


def argos(n):
    src, dst = os.path.join(D, "opj", n + ".opj"), os.path.join(D, "argos", n + ".png")
    if os.path.exists(dst):
        os.remove(dst)
    if not os.path.exists(src):
        return "Origin saved no project"
    try:
        r = subprocess.run([a.argos, "export", src, "--dpi", "300", "--margin", "page", "--image-width", "800px", "-o", dst],
                           capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=60)
    except subprocess.TimeoutExpired:
        return "Argos took over 60 s"
    said = " / ".join(x.strip() for x in (r.stderr + "\n" + r.stdout).splitlines() if "warning" in x.lower() or "error" in x.lower())
    return said if os.path.exists(dst) else "Argos: " + (said or r.stderr.strip()[:300] or "no picture")


def pair(n):
    ps = [os.path.join(D, k, n + ".png") for k in ("origin", "argos")]
    im = [Image.open(p).convert("RGB") if os.path.exists(p) else Image.new("RGB", (800, 600), "#ddd") for p in ps]
    im = [i.resize((800, max(1, round(i.height * 800 / i.width)))) for i in im]
    h = max(i.height for i in im)
    pad = []
    for i in im:
        c = Image.new("RGB", (800, h), "white"); c.paste(i, (0, 0)); pad.append(c)
    d = ImageChops.difference(*[p.filter(ImageFilter.GaussianBlur(3)) for p in pad])
    score = sum(ImageStat.Stat(d).mean) / 3 / 2.55
    out = Image.new("RGB", (1610, h + 26), "black")
    out.paste(pad[0], (0, 26)); out.paste(pad[1], (810, 26))
    ImageDraw.Draw(out).text((6, 7), f"{n}   ORIGIN left | ARGOS right   difference {score:.2f} %", fill="yellow")
    out.save(os.path.join(D, "pairs", n + ".png"))
    return score


with cf.ThreadPoolExecutor(8) as ex:
    said = dict(zip(names, ex.map(argos, names)))
    score = dict(zip(names, ex.map(pair, names)))
rank = sorted(names, key=lambda n: -score[n])
with open(os.path.join(D, "report.tsv"), "w", encoding="utf-8") as f:
    for n in rank:
        f.write(f"{score[n]:.2f}\t{n}\t{said[n]}\n")
for f in os.listdir(os.path.join(D, "sheets")):
    os.remove(os.path.join(D, "sheets", f))
for k in range(0, len(rank), 6):
    im = [Image.open(os.path.join(D, "pairs", n + ".png")) for n in rank[k:k + 6]]
    im = [i.resize((960, round(i.height * 960 / i.width))) for i in im]
    rows = [im[j:j + 2] for j in range(0, len(im), 2)]
    sheet = Image.new("RGB", (1930, sum(max(i.height for i in r) + 8 for r in rows)), "#444")
    y = 0
    for r in rows:
        for j, i in enumerate(r):
            sheet.paste(i, (j * 970, y))
        y += max(i.height for i in r) + 8
    sheet.save(os.path.join(D, "sheets", f"sheet{k // 6 + 1:02d}.png"))
print("total: %.0f s" % (time.time() - t0))
sys.stdout.write(open(os.path.join(D, "report.tsv"), encoding="utf-8").read())
