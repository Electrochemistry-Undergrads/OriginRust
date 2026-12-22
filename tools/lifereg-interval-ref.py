"""Prints crates/calc/tests/fixtures/lifereg_interval_reference.rs: accelerated failure time regression with
arbitrary censoring for `argos_calc::lifereg::life_regression_arbitrary` (T515), from numpy and scipy.

Independent of Argos's code: the log-likelihood uses scipy.stats.gumbel_l (smallest extreme value: Weibull and
exponential) and scipy.stats.norm (lognormal) - exact rows logpdf(z) - ln sigma - ln t, right-censored logsf(z),
left-censored logcdf(z), interval-censored log(cdf(z_b) - cdf(z_a)) - maximized by scipy.optimize.minimize
(Nelder-Mead, then BFGS with numerical gradients, then Nelder-Mead), and the standard errors come from the inverse of a
central second-difference Hessian.

Usage: python3 tools/lifereg-interval-ref.py > crates/calc/tests/fixtures/lifereg_interval_reference.rs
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
    return np.array(out)


def loglik(theta, X, rows, dist):
    """Vectorized over the rows of each kind."""
    k = X.shape[1]
    ls = theta[k] if dist != "exponential" else 0.0
    s = math.exp(ls)
    D = stats.norm if dist == "lognormal" else stats.gumbel_l
    eta = X @ np.asarray(theta[:k])
    kind, a, b = rows
    ll = 0.0
    e = kind == 0
    za = (np.log(a[e]) - eta[e]) / s
    ll += (D.logpdf(za) - ls - np.log(a[e])).sum()
    r = kind == 1
    ll += D.logsf((np.log(a[r]) - eta[r]) / s).sum()
    lft = kind == 2
    ll += D.logcdf((np.log(b[lft]) - eta[lft]) / s).sum()
    iv = kind == 3
    za = (np.log(a[iv]) - eta[iv]) / s
    zb = (np.log(b[iv]) - eta[iv]) / s
    ll += np.log(D.cdf(zb) - D.cdf(za)).sum()
    return float(ll)


def fit(X, rows, dist):
    k = X.shape[1]
    x0 = [1.5] + [0.0] * (k - 1) + ([math.log(0.5)] if dist != "exponential" else [])
    f = lambda t: -loglik(t, X, rows, dist)
    r = optimize.minimize(f, x0, method="Nelder-Mead", options={"xatol": 1e-11, "fatol": 1e-13, "maxiter": 100000, "maxfev": 100000})
    r2 = optimize.minimize(f, r.x, method="BFGS", options={"gtol": 1e-10})
    best = r2 if r2.fun < r.fun else r
    r3 = optimize.minimize(f, best.x, method="Nelder-Mead", options={"xatol": 1e-12, "fatol": 1e-14, "maxiter": 100000, "maxfev": 100000})
    best = r3 if r3.fun < best.fun else best
    th = best.x
    m = len(th)
    H = np.zeros((m, m))
    h = 1e-4
    for i in range(m):
        for j in range(m):
            def at(di, dj):
                t = th.copy()
                t[i] += di
                t[j] += dj
                return loglik(t, X, rows, dist)
            H[i, j] = (at(h, h) - at(h, -h) - at(-h, h) + at(-h, -h)) / (4 * h * h)
    cov = np.linalg.inv(-H)
    se = np.sqrt(np.diag(cov))
    return th, se, -best.fun


def num(v):
    return "f64::NAN" if v != v else repr(float(v))


n = 60
u = uniforms(3 * n, 21)
x1 = np.round(u[:n] * 3, 3)
x2 = np.array([float(i % 2) for i in range(n)])
w = np.log(-np.log(u[n : 2 * n]))
life = np.exp(1.8 + 0.25 * x1 - 0.4 * x2 + 0.5 * w)
rows, starts, ends = [], [], []
for i in range(n):
    t = life[i]
    if i < 15:  # watched: exact to 0.01
        v = round(t, 2)
        rows.append(("exact", v, v))
        starts.append(v)
        ends.append(v)
    elif t > 12:
        rows.append(("right", 12.0, math.nan))
        starts.append(12.0)
        ends.append(math.nan)
    elif t <= 2:
        rows.append(("left", math.nan, 2.0))
        starts.append(math.nan)
        ends.append(2.0)
    else:
        hi = 2.0 * math.ceil(t / 2.0)
        rows.append(("interval", hi - 2.0, hi))
        starts.append(hi - 2.0)
        ends.append(hi)
X = np.column_stack([np.ones(n), x1, x2])
codes = {"exact": 0, "right": 1, "left": 2, "interval": 3}
rows = (np.array([codes[r[0]] for r in rows]), np.array([r[1] for r in rows]), np.array([r[2] for r in rows]))
print("// Made by tools/lifereg-interval-ref.py (numpy, scipy). Do not edit.")
print("pub const X: &[[f64; 2]] = &[" + ", ".join(f"[{float(a)!r}, {float(b)!r}]" for a, b in zip(x1, x2)) + "];")
print("pub const START: &[f64] = &[" + ", ".join(num(v) for v in starts) + "];")
print("pub const END: &[f64] = &[" + ", ".join(num(v) for v in ends) + "];")
print("/// (distribution, coefficients, standard errors, scale, log-likelihood)")
print("pub const FITS: &[(&str, [f64; 3], [f64; 3], f64, f64)] = &[")
for dist in ("weibull", "lognormal", "exponential"):
    th, se, ll = fit(X, rows, dist)
    scale = math.exp(th[3]) if dist != "exponential" else 1.0
    print(f'    ("{dist}", [{", ".join(num(v) for v in th[:3])}], [{", ".join(num(v) for v in se[:3])}], {num(scale)}, {num(ll)}),')
print("];")
