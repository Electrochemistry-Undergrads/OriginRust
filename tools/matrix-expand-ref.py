"""Reference for Worksheet > Convert to Matrix > Expand (Origin's documented wexpand2m). T818.

NOT measured in Origin. Written from public documentation read as web search extracts, before any code.

DOCUMENTED: `expand` (default 1) is the number of worksheet rows (columns) that make up one matrix row
(column); `order` is Row (default) or Col; the first group fills the first matrix row (column), and so on
until every row (column) is used.
INFERRED: inside a group the pieces are joined end to end (the purpose is undoing wrapped lines).
ARGOS'S CHOICE: padding of an incomplete last group and of short columns with missing cells, text = missing,
then the trim of all-missing matrix rows and columns that Direct does, the ranges, and the errors.

Usage: python3 tools/matrix-expand-ref.py     checks crates/core/tests/data/matrix_expand.json, exit code 1 on a
difference. Needs numpy.
"""
import json
import math
import os
import sys

MAX_CELLS = 200_000_000  # Argos's matrix limit


def number(cell):
    """A cell as a number; text (numeric-looking text too) and null are missing (NaN)."""
    if isinstance(cell, bool) or not isinstance(cell, (int, float)):
        return math.nan
    return float(cell)


def expand(columns, factor=1, order="rows"):
    """The matrix before trimming, as a list of rows. `columns` are the worksheet columns, left to right."""
    if not columns:
        raise ValueError("no columns")
    if isinstance(factor, bool) or not isinstance(factor, int) or factor < 1:
        raise ValueError("expand must be a whole number of at least 1")
    n, w = max(len(c) for c in columns), len(columns)  # n: rows of the longest column
    if n == 0:
        raise ValueError("no rows")
    if order == "rows":
        rows, cols = -(-n // factor), w * factor
    elif order == "columns":
        rows, cols = n * factor, -(-w // factor)
    else:
        raise ValueError("order")
    if rows * cols > MAX_CELLS:
        raise ValueError("too large")
    m = [[math.nan] * cols for _ in range(rows)]
    for c, column in enumerate(columns):
        for r, cell in enumerate(column):
            if order == "rows":
                m[r // factor][(r % factor) * w + c] = number(cell)
            else:
                m[(c % factor) * n + r][c // factor] = number(cell)
    return m


def trim(m):
    """Direct's trim: (matrix, x range, y range). Coordinates are 1, 2, 3, ... before the trim."""
    rk = [r for r, row in enumerate(m) if any(not math.isnan(v) for v in row)]
    ck = [c for c in range(len(m[0])) if any(not math.isnan(row[c]) for row in m)]
    if not rk:
        raise ValueError("no numbers")
    return [[m[r][c] for c in ck] for r in rk], [ck[0] + 1, ck[-1] + 1], [rk[0] + 1, rk[-1] + 1]


def expand_numpy(columns, factor, order):
    """The same mapping by padding and reshaping, as an independent check of the index formula."""
    import numpy as np
    n, w = max(len(c) for c in columns), len(columns)
    a = np.full((n, w), np.nan)
    for c, column in enumerate(columns):
        a[: len(column), c] = [number(v) for v in column]
    if order == "rows":
        a = np.vstack([a, np.full((-n % factor, w), np.nan)])
        return a.reshape(-1, w * factor).tolist()
    a = np.hstack([a, np.full((n, -w % factor), np.nan)])
    return a.T.reshape(-1, n * factor).T.tolist()


def same(a, b):
    """Exact comparison: same shape, same bits (so -0.0 differs from 0.0), null = NaN."""
    def key(v):
        v = number(v)
        return "missing" if math.isnan(v) else v.hex()
    return [[key(v) for v in r] for r in a] == [[key(v) for v in r] for r in b]


def check(case):
    args = case["columns"], case["expand"], case["order"]
    if case.get("error"):
        try:
            trim(expand(*args))
        except ValueError:
            return True
        return False
    full = expand(*args)
    m, x, y = trim(full)
    ok = same(m, case["matrix"]) and x == case["x"] and y == case["y"]
    ok = ok and [len(m), len(m[0])] == [case["rows"], case["cols"]]
    ok = ok and same(full, case.get("before_trim", case["matrix"]))
    ok = ok and same(full, expand_numpy(*args))
    if case["expand"] == 1:  # Direct: the worksheet grid itself, whatever the order
        n = max(map(len, args[0]))
        ok = ok and same(full, [[c[r] if r < len(c) else None for c in args[0]] for r in range(n)])
    return ok


if __name__ == "__main__":
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../crates/core/tests/data/matrix_expand.json")
    with open(path) as f:
        cases = json.load(f)["cases"]
    bad = [c["name"] for c in cases if not check(c)]
    print(f"{len(cases)} cases, {len(bad)} wrong", *bad)
    sys.exit(bool(bad))
