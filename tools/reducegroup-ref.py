"""Prints crates/calc/tests/fixtures/reducegroup_reference.rs: Reduce by Group of random uneven data for
`argos_calc::reduce_by_group` (T801). The groups are found with exact fractions of the decimal X values, the statistics
with pandas groupby. None of these numbers come from Origin.

Usage: python3 tools/reducegroup-ref.py > crates/calc/tests/fixtures/reducegroup_reference.rs
"""
import math
from fractions import Fraction as F

import numpy as np
import pandas as pd

rng = np.random.default_rng(801)
NAN = float("nan")


def data(name):
    """X as decimal text (exact) and Y."""
    n = 48
    steps = np.where(rng.random(n) < 0.12, rng.integers(60, 190, n), rng.integers(1, 30, n))
    x = [F(int(v), 100) for v in np.cumsum(steps)]
    y = [float(v) for v in np.round(rng.normal(3.0, 2.0, n), 3)]
    y[7] = y[8]  # a tie
    if name == "falling":
        x.reverse()
    if name == "missing":
        for i in (0, 5, 6, 20, 47):
            y[i] = NAN
        x[11] = None
    if name == "level":
        # Date-time numbers of 2022 in steps of 36 s and Y on a level of 1e9.
        x = [2459612 + v / 24 for v in x]
        y = [1e9 + v for v in y]
    if name == "small":
        x = [v / 10**12 for v in x]
        y = [v * 1e-200 for v in y]
    if name == "steps":
        x = [F(i, 10) for i in range(n)]
    return x, y


def rust(v):
    v = float(v)
    return "NAN" if math.isnan(v) else repr(v) + ("" if any(c in repr(v) for c in ".e") else ".0")


CONFIGS = {
    # method, value, divide, start and end as places in the X range (None: Auto)
    "every 7": ("EveryN", 7, "SourceX", None),
    "9 groups": ("Groups", 9, "SourceX", None),
    "9 groups, own range": ("Groups", 9, "SourceX", (F(1, 10), F(7, 10))),
    "9 bins": ("Groups", 9, "BinningX", (F(1, 10), F(7, 10))),
    "increment": ("Increment", None, "SourceX", None),
    "increment, own range": ("Increment", None, "SourceX", (F(-1, 10), F(11, 10))),
    "increment bins": ("Increment", None, "BinningX", (F(1, 10), F(7, 10))),
}


def case(name, x, y, label, config):
    method, value, divide, places = config
    rows = [i for i in range(len(x)) if x[i] is not None and not math.isnan(y[i])]
    lo, hi = min(x[i] for i in rows), max(x[i] for i in rows)
    unit = {"level": F(1, 24), "small": F(1, 10**12)}.get(name, F(1))
    start = end = None
    if places:
        # On the decimal grid of X, so that ends of ranges meet points.
        start, end = (lo + round((hi - lo) * p / (unit / 10)) * (unit / 10) for p in places)
    s, e = (start if places else lo), (end if places else hi)
    key, out_rows = {}, []
    if method == "EveryN":
        key = {i: k // value for k, i in enumerate(rows)}
        opts = f"points: Some({value})"
    else:
        if method == "Groups":
            count, width = value, (e - s) / value
            source = (hi - lo) / value if divide == "SourceX" else width
            opts = f"groups: Some({value})"
        else:
            width = source = unit * F(7, 10)
            count = (e - s) // width + 1
            opts = f"increment: Some({rust(width)})"
        base = lo if divide == "SourceX" else s
        for i in rows:
            if divide == "BinningX" and not s <= x[i] <= e:
                continue
            k = (x[i] - base) // source
            if method == "Groups":
                k = min(k, count - 1)
            key[i] = int(k)
        out_rows = [(s + k * width, s + (k + F(1, 2)) * width, s + (k + 1) * width, k) for k in range(count)]
    f = pd.DataFrame({"k": key, "x": {i: float(x[i]) for i in key}, "y": {i: y[i] for i in key}}).sort_index()
    g = f.groupby("k", sort=True)
    big, small = name == "level", name == "small"
    # Exact shift and scale of Y, so that the reference keeps its digits.
    ys = (f["y"] - 1e9 if big else f["y"] * 1e200 if small else f["y"]).groupby(f["k"])
    a, b = (1e9, 1.0) if big else (0.0, 1e-200) if small else (0.0, 1.0)
    members, index = [], {}
    for m, (k, t) in enumerate(g):
        index[int(k)] = m
        yk = ys.get_group(k)
        n = len(t)
        xm = float(sum(x[i] for i in t.index) / n)
        xs = sorted(x[i] for i in t.index)
        xmed = float((xs[(n - 1) // 2] + xs[n // 2]) / 2)
        members.append((
            [xm, xmed, t.x.iloc[0], t.x.iloc[-1], t.x.loc[yk.idxmin()], t.x.loc[yk.idxmax()]],
            [a + b * yk.mean(), a + b * yk.min(), a + b * yk.max(), a + b * yk.median(), t.y.iloc[0], t.y.iloc[-1],
             n * a + b * yk.sum(), b * yk.std(), b * yk.sem(),
             math.sqrt(math.fsum(v * v for v in t.y) / n) if not small else b * math.sqrt((yk**2).mean())],
        ))
    print("    Case {")
    print(f'        name: "{name}, {label}",')
    print("        x: &[" + ", ".join("NAN" if v is None else rust(v) for v in x) + "],")
    print("        y: &[" + ", ".join(rust(v) for v in y) + "],")
    ends = f"start: Some({rust(start)}), end: Some({rust(end)})" if places else "start: None, end: None"
    print(f"        opts: GroupReduceOptions {{ method: GroupMethod::{method}, {opts}, divide: GroupDivide::{divide}, "
          f"{ends}, ..NONE }},")
    print("        members: &[")
    for xs, yv in members:
        print("            ([" + ", ".join(map(rust, xs)) + "], [" + ", ".join(map(rust, yv)) + "]),")
    print("        ],")
    print("        rows: &[")
    for p, c, q, k in out_rows:
        m = index.get(k)
        print(f"            ([{rust(p)}, {rust(c)}, {rust(q)}], {'None' if m is None else f'Some({m})'}),")
    print("        ],")
    print("    },")


print("// Made by tools/reducegroup-ref.py (T801); do not edit.")
print("#[allow(clippy::approx_constant)]")
print("const CASES: &[Case] = &[")
for name in ("plain", "falling", "missing", "level", "small", "steps"):
    x, y = data(name)
    for label, config in CONFIGS.items():
        case(name, x, y, label, config)
print("];")
