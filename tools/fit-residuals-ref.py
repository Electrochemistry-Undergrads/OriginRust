#!/usr/bin/env python3
"""Reference numbers for the residual analysis of fits (T799), written to crates/fit/tests/data/residuals_ref.json.

Leverage, studentized and studentized deleted residuals, Cook's distance and the lack-of-fit test come from statsmodels
(OLSInfluence and anova_lm). A weighted fit is the unweighted fit of the rows times sqrt(w); a nonlinear fit is the
linear one on its analytic derivatives at the minimum that scipy finds.

    python tools/fit-residuals-ref.py
"""
import json
import pathlib

import numpy as np
import pandas as pd
import statsmodels.api as sm
import statsmodels.formula.api as smf
from scipy.optimize import least_squares


def influence(design, residual, w=None):
    """The analysis of a fit from its design matrix and its raw residuals."""
    design, residual = np.asarray(design, float), np.asarray(residual, float)
    root = np.ones(len(residual)) if w is None else np.sqrt(np.asarray(w, float))
    f, r = design * root[:, None], residual * root
    # The residuals of a least-squares fit are orthogonal to the design, so fitting them gives them back.
    i = sm.OLS(r, f).fit().get_influence()
    n, p = f.shape
    outer = i.resid_studentized_external
    h = i.hat_matrix_diag
    return {
        "residual": residual,
        "leverage": h,
        "standardized": r / np.sqrt(r @ r / (n - p)),
        "studentized": i.resid_studentized_internal,
        "deleted": outer,
        "cook": i.cooks_distance[0],
        "atkinson": np.abs(i.dffits[0]) * np.sqrt((n - p) / p),
    }


def linear(design, y, offset=0.0, w=None):
    design, y = np.asarray(design, float), np.asarray(y, float)
    root = np.ones(len(y)) if w is None else np.sqrt(np.asarray(w, float))
    b = np.linalg.lstsq(design * root[:, None], (y - offset) * root, rcond=None)[0]
    return influence(design, y - offset - design @ b, w)


x = np.array([1, 1, 2, 2, 2, 3.5, 3.5, 5, 5, 6.25, 7, 8])
y = np.array([2.31, 2.02, 2.95, 3.3, 3.11, 4.6, 5.9, 5.52, 5.21, 6.6, 6.93, 9.4])
w = np.array([1, 2, 1, 0.5, 1, 3, 0.25, 1, 1, 2, 1, 0.75])
z = np.array([0.3, 1.9, -0.7, 2.2, 0.4, 1.1, -1.3, 0.8, 2.6, -0.2, 1.5, 0.1])
one = np.ones_like(x)
cases = {
    "line": linear(np.c_[one, x], y),
    "line_fixed_intercept": linear(np.c_[x], y, 1.25),
    "line_weighted": linear(np.c_[one, x], y, w=w),
    # The centred design spans the same space and keeps the digits.
    "line_far": linear(np.c_[one, x - x.mean()], y),
    "parabola": linear(np.c_[one, x, x**2], y),
    "two_variables": linear(np.c_[one, x, z], y),
    "two_variables_fixed_intercept": linear(np.c_[x, z], y, 1.25),
}

# Polynomials and nearly equal variables far from zero. The designs span the same curves in columns that stay apart.
xf = np.arange(2000.0, 2015.0)
yf = np.array([3.1, 2.7, 3.6, 3.3, 4.1, 3.9, 4.6, 4.2, 5.3, 4.8, 5.1, 5.9, 5.2, 6.4, 9.0])
zf = xf + 1e-8 * np.array([3, -13, 8, 4, -5, 11, -9, 1, 6, -14, 2, 12, -7, -3, 5])
u = (xf - 2007) / 7
cases["cubic_far"] = linear(np.vander(u, 4), yf)
cases["quartic_far_fixed_intercept"] = linear(np.vander(u, 4) * (xf / 2014)[:, None], yf)
cases["nearly_equal_variables"] = linear(np.c_[np.ones_like(u), u, (zf - xf) * 1e8], yf)

xe = np.arange(12) * 0.5
ye = 1 + 5 * np.exp(-xe / 1.7) + 0.12 * np.sin(5 * xe + 1)
ye2 = 0.4 + 3 * np.exp(-xe / 1.7) + 0.1 * np.cos(4 * xe)


def solve(res, start):
    return least_squares(res, start, xtol=1e-15, ftol=1e-15, gtol=1e-15, x_scale="jac").x


y0, a, t = solve(lambda p: ye - p[0] - p[1] * np.exp(-xe / p[2]), [1, 5, 1.7])
decay = lambda a, t: np.c_[np.ones_like(xe), np.exp(-xe / t), a * xe / t**2 * np.exp(-xe / t)]
cases["decay"] = influence(decay(a, t), ye - y0 - a * np.exp(-xe / t))
# Two decays with one shared time constant.
q = solve(lambda p: np.r_[ye - p[0] - p[1] * np.exp(-xe / p[4]), ye2 - p[2] - p[3] * np.exp(-xe / p[4])], [1, 5, 0.4, 3, 1.7])
d1, d2 = decay(q[1], q[4]), decay(q[3], q[4])
none = np.zeros((len(xe), 2))
f = np.r_[np.c_[d1[:, :2], none, d1[:, 2]], np.c_[none, d2[:, :2], d2[:, 2]]]
r = np.r_[ye - q[0] - q[1] * np.exp(-xe / q[4]), ye2 - q[2] - q[3] * np.exp(-xe / q[4])]
cases["two_decays_shared_t"] = influence(f, r)


def lack(formula, group, data, weights=None):
    fit = lambda m: (smf.ols(m, data) if weights is None else smf.wls(m, data, weights=weights)).fit()
    small, full = fit(formula), fit(group)
    t = sm.stats.anova_lm(small, full)
    return {
        "lack_df": t.df_diff.iloc[1],
        "lack_ss": t.ss_diff.iloc[1],
        "pure_df": t.df_resid.iloc[1],
        "pure_ss": t.ssr.iloc[1],
        "f": t.F.iloc[1],
        "prob": t["Pr(>F)"].iloc[1],
    }


data = pd.DataFrame({"x": x, "y": y, "y1": y - 1.25})
tests = {
    "line": lack("y ~ x", "y ~ C(x)", data),
    "line_fixed_intercept": lack("y1 ~ x - 1", "y1 ~ C(x)", data),
    "line_weighted": lack("y ~ x", "y ~ C(x)", data, w),
    "parabola": lack("y ~ x + I(x**2)", "y ~ C(x)", data),
}

out = {
    "x": x, "y": y, "w": w, "z": z, "xf": xf, "yf": yf, "zf": zf, "xe": xe, "ye": ye, "ye2": ye2, "cases": cases, "lack_of_fit": tests,
}
path = pathlib.Path(__file__).parent.parent / "crates/fit/tests/data/residuals_ref.json"
number = lambda v: v.tolist() if hasattr(v, "tolist") else float(v)
path.write_text(json.dumps(out, indent=1, default=number) + "\n", encoding="utf-8")
print("wrote", path)
