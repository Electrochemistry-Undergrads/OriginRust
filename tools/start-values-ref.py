#!/usr/bin/env python3
"""Smallest sums of squares for crates/fit/tests/it/start_values.rs, from scipy (task T749).

Reads the cases (function, true parameters, X range) from the test and the formulas from the library's table, makes the
same data (true curve plus 0.5 % of its range times sin(37 i)) and fits them with scipy.optimize.least_squares from the
true parameters and from points around them. Writes crates/fit/tests/fixtures/start_values.rs. scipy is a check only.

    pip install numpy scipy
    python3 tools/start-values-ref.py
"""

import json
import re
import warnings
from pathlib import Path

import numpy as np
from scipy import special
from scipy.optimize import least_squares

ROOT = Path(__file__).resolve().parent.parent
warnings.filterwarnings("ignore")


def translate(text):
    """A formula of the library as a Python expression."""
    depth, question = 0, None
    for i, ch in enumerate(text):
        depth += (ch in "([") - (ch in ")]")
        if ch == "?" and depth == 0:
            question = i
            break
    if question is not None:
        level = 0
        for i in range(question + 1, len(text)):
            depth += (text[i] in "([") - (text[i] in ")]")
            if depth == 0 and text[i] == "?":
                level += 1
            if depth == 0 and text[i] == ":":
                if level == 0:
                    a, b, c = text[:question], text[question + 1 : i], text[i + 1 :]
                    return f"where({translate(a)}, {translate(b)}, {translate(c)})"
                level -= 1
    # Conditionals inside parentheses.
    out, i = "", 0
    while i < len(text):
        if text[i] == "(":
            d, j = 1, i + 1
            while d:
                d += (text[j] == "(") - (text[j] == ")")
                j += 1
            inner = text[i + 1 : j - 1]
            out += "(" + (translate(inner) if "?" in inner else inner.replace("^", "**")) + ")"
            i = j
        else:
            out += "**" if text[i] == "^" else text[i]
            i += 1
    return out


NAMES = {
    "exp": np.exp, "ln": np.log, "sqrt": np.sqrt, "abs": np.abs, "sin": np.sin, "cos": np.cos, "sinh": np.sinh,
    "cosh": np.cosh, "tanh": np.tanh, "atan": np.arctan, "floor": np.floor, "erf": special.erf,
    "gamma": special.gamma, "pi": np.pi, "log10": np.log10, "log": np.log10, "erfc": special.erfc, "where": np.where, "na": lambda: np.nan,
}  # fmt: skip


def gauss_mod(x, y0, area, xc, w, t0):
    u = (x - xc) / w
    return y0 + area / (2 * t0) * np.exp(-0.5 * u * u) * special.erfcx((w / t0 - u) / np.sqrt(2))


def voigt(x, y0, xc, area, wg, wl):
    return y0 + area * special.voigt_profile(x - xc, wg / np.sqrt(8 * np.log(2)), wl / 2)


def giddings(x, y0, xc, w, A):
    # The modified Bessel function I1 scaled by exp(-z) (i1e), so that large arguments stay finite.
    z = 2 * np.sqrt(xc * np.abs(x)) / w
    body = A / w * np.sqrt(xc / np.abs(x)) * special.i1e(z) * np.exp(z - (np.abs(x) + xc) / w)
    at_zero = A * xc / w**2 * np.exp(-xc / w)
    return y0 + np.where(x > 0, body, np.where(x == 0, at_zero, 0.0))


def pearson_iv(x, y0, A, m, v, alpha, lam):
    t = (x - lam) / alpha
    k = 2 ** (2 * m - 2) * np.abs(special.gamma(m + 1j * v / 2)) ** 2 / (np.pi * alpha * special.gamma(2 * m - 1))
    return y0 + A * k * (1 + t * t) ** (-m) * np.exp(-v * np.arctan(t))


CODE = {
    "GaussMod": gauss_mod,
    "Voigt": voigt,
    "GammaCDF": lambda x, y0, a1, a, b: y0 + a1 * special.gammainc(a, x / b),
    "Giddings": giddings,
    "PearsonIV": pearson_iv,
}


def model(entry):
    if entry["name"] in CODE:
        return CODE[entry["name"]]
    code = compile(translate(entry["formula"]), entry["name"], "eval")
    names = [p["name"] for p in entry["params"]]
    return lambda x, *p: eval(code, dict(NAMES), {"x": x, **dict(zip(names, p))}) + 0 * x


def smallest(f, x, y, truth):
    rng = np.random.default_rng(1)
    best = np.inf
    for k in range(12):
        start = truth * (1 + (0 if k == 0 else 0.03 * k / 3) * rng.normal(size=len(truth)))
        far = 1e6 * np.ptp(y)
        residuals = lambda p: np.nan_to_num(f(x, *p) - y, nan=far, posinf=far, neginf=-far)
        for _ in range(3):
            try:
                r = least_squares(residuals, start, x_scale="jac", method="lm" if k % 2 else "trf",
                                  ftol=1e-15, xtol=1e-15, gtol=1e-15, max_nfev=4000)  # fmt: skip
            except ValueError:
                break
            start = r.x
            best = min(best, 2 * r.cost)
    return best


def main():
    table = {e["name"]: e for e in json.loads((ROOT / "crates/fit/data/functions.json").read_text())}
    # The functions of the published reference (T780) are written in the page's form.
    for e in json.loads((ROOT / "crates/fit/data/documented_functions.json").read_text()):
        table[e["name"]] = e
    cases = (ROOT / "crates/fit/tests/start_values/cases.rs").read_text()
    rows = []
    for name, truth, x0, x1 in re.findall(r'c\("(\w+)", &\[([^\]]*)\], ([-\d.]+), ([-\d.]+),', cases):
        truth = np.array([float(v) for v in truth.split(",")])
        n = 13 if name == "Poisson" else 60
        x = float(x0) + (float(x1) - float(x0)) * np.arange(n) / (n - 1)
        f = model(table.get(name, {"name": name}))
        v = f(x, *truth)
        size = np.ptp(v) if np.ptp(v) > 0 else np.max(np.abs(v))
        y = v + 0.005 * size * np.sin(37.0 * np.arange(1, n + 1))
        rows.append((name, smallest(f, x, y, truth)))
        print(*rows[-1], flush=True)
    out = "// Smallest sums of squares from scipy (tools/start-values-ref.py, task T749); none from Origin.\n"
    out += "pub const SMALLEST: &[(&str, f64)] = &[\n"
    out += "".join(f'    ("{name}", {rss:.9e}),\n' for name, rss in rows) + "];\n"
    (ROOT / "crates/fit/tests/fixtures/start_values.rs").write_text(out)


if __name__ == "__main__":
    main()
