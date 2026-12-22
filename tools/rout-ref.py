"""Prints crates/fit/tests/fixtures/rout_reference.rs: the ROUT robust fit and outlier test (T535) for
`argos_fit::rout::rout`, from numpy and scipy.

Independent of Argos's iteratively reweighted least squares: the robust fit alternates scipy.optimize.least_squares
with `loss="cauchy"` and `f_scale = RSDR` (which minimizes sum ln(1 + (r / RSDR)^2) at that scale) with recomputing
RSDR (numpy.percentile(|r|, 68.27) * N / (N - K)) until RSDR stops changing; the outliers are those of the
Benjamini-Hochberg procedure at Q on the two-sided P values of |r| / RSDR (scipy.stats.t, N - K df); the final fit is
least squares without them. Cases: a dose-response curve (Origin's DoseResp, A1 + (A2 - A1) / (1 + 10^((LOGx0 - x)
p))) with two planted outliers, and a line with one.

Usage: python3 tools/rout-ref.py > crates/fit/tests/fixtures/rout_reference.rs
None of these numbers come from Origin.
"""
import math

import numpy as np
from scipy import optimize, stats

M = 2 ** 64


def uniforms(n, seed):
    st = seed
    out = []
    for _ in range(n):
        st = (st * 6364136223846793005 + 1442695040888963407) % M
        out.append(((st >> 11) + 0.5) / 2 ** 53)
    return out


def doseresp(p, x):
    a1, a2, logx0, h = p
    return a1 + (a2 - a1) / (1 + 10 ** ((logx0 - x) * h))


def line(p, x):
    return p[0] + p[1] * x


def rsdr(r, k):
    return np.percentile(np.abs(r), 68.27) * len(r) / (len(r) - k)


def rout(f, x, y, p0, q):
    k = len(p0)
    res = lambda p: y - f(p, x)
    ls = optimize.least_squares(res, p0, xtol=1e-15, ftol=1e-15, gtol=1e-15)
    p = ls.x
    s = rsdr(res(p), k)
    for _ in range(500):
        rb = optimize.least_squares(res, p, loss="cauchy", f_scale=s, xtol=1e-15, ftol=1e-15, gtol=1e-15,
                                    max_nfev=10000)
        p = rb.x
        s_new = rsdr(res(p), k)
        if abs(s_new - s) <= 1e-13 * s:
            s = s_new
            break
        s = s_new
    else:
        raise SystemExit("no convergence")
    r = res(p)
    n = len(r)
    pv = 2 * stats.t.sf(np.abs(r) / s, n - k)
    order = np.argsort(pv)
    last = -1
    for j in range(n):
        if pv[order[j]] < q * (j + 1) / n:
            last = j
    out = sorted(order[: last + 1].tolist())
    keep = np.array([i not in out for i in range(n)])
    fin = optimize.least_squares(lambda pp: y[keep] - f(pp, x[keep]), p, xtol=1e-15, ftol=1e-15, gtol=1e-15)
    return p, s, out, fin.x


u = uniforms(100, 535)
xd = np.array([-9 + 0.25 * i for i in range(25)])
yd = np.array([doseresp([5.0, 100.0, -7.0, 1.2], v) + 3.0 * (u[i] - 0.5) for i, v in enumerate(xd)])
yd[6] += 40.0
yd[17] -= 35.0
xl = np.arange(20, dtype=float)
yl = 1 + 2 * xl + 0.4 * (np.array(u[30:50]) - 0.5)
yl[11] += 6.0
cases = [
    ("dose-response, two outliers", "doseresp", xd, yd, [0.0, 90.0, -6.5, 1.0], 0.01),
    ("line, one outlier", "line", xl, yl, [0.0, 1.0], 0.01),
    ("line, Q 10 %", "line", xl, yl, [0.0, 1.0], 0.10),
]


def vec(v):
    return "&[" + ", ".join(repr(float(a)) for a in v) + "]"


print("// Made by tools/rout-ref.py (numpy, scipy). Do not edit.")
print("pub struct Case {")
for fld in ["name: &'static str", "model: &'static str", "x: &'static [f64]", "y: &'static [f64]",
            "start: &'static [f64]", "q: f64", "robust: &'static [f64]", "rsdr: f64", "outliers: &'static [usize]",
            "final_params: &'static [f64]"]:
    print(f"    pub {fld},")
print("}")
print("pub const CASES: &[Case] = &[")
for name, model, x, y, p0, q in cases:
    f = doseresp if model == "doseresp" else line
    p, s, out, fin = rout(f, x, y, np.array(p0), q)
    print("    Case {")
    print(f'        name: "{name}",')
    print(f'        model: "{model}",')
    print(f"        x: {vec(x)},")
    print(f"        y: {vec(y)},")
    print(f"        start: {vec(p0)},")
    print(f"        q: {q!r},")
    print(f"        robust: {vec(p)},")
    print(f"        rsdr: {float(s)!r},")
    print(f"        outliers: &[{', '.join(str(i) for i in out)}],")
    print(f"        final_params: {vec(fin)},")
    print("    },")
print("];")
