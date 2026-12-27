"""Prints crates/calc/tests/fixtures/timeseries_reference.rs: reference numbers for `argos_calc::timeseries` and for
the forms of `argos_calc::expsmooth` that follow Origin's published algorithm pages (T776), from numpy, scipy and
statsmodels.

- decomposition by a trend line: numpy.convolve for the centred average, numpy.nanmedian, statsmodels' OLS;
- trend analysis: statsmodels' OLS (linear, quadratic, exponential growth), scipy's curve_fit (logistic);
- moving averages: numpy.convolve;
- smoothing: the published recursions written out, initial states by numpy.linalg.lstsq on indicator matrices, the
  variances of the additive forecasts from the recursion's own response to a unit error at each step;
- ARIMA smoothing constants: from the Toeplitz covariance matrix of the differenced series, the unconditional sum of
  squares (without a trend) or the Gaussian likelihood (with one), optimized by scipy.

Usage: python3 tools/timeseries-ref.py > crates/calc/tests/fixtures/timeseries_reference.rs
None of these numbers come from Origin.
"""
import math

import numpy as np
import statsmodels.api as sm
from scipy.linalg import toeplitz
from scipy.optimize import curve_fit, minimize
from scipy.stats import norm

M = 2**64
OUT = []


def uniforms(n, seed):
    st, out = seed, []
    for _ in range(n):
        st = (st * 6364136223846793005 + 1442695040888963407) % M
        out.append(((st >> 11) + 0.5) / 2**53)
    return np.array(out)


def put(name, values):
    text = ", ".join("f64::NAN" if math.isnan(v) else repr(float(v)) for v in np.atleast_1d(values))
    OUT.append(f'    ("{name}", &[{text}]),')


def table(r):
    """value, standard error, t and p of every coefficient of an OLS fit."""
    return np.array([r.params, r.bse, r.tvalues, r.pvalues]).T.ravel()


def accuracy(y, f):
    k = np.isfinite(f)
    e = y[k] - f[k]
    return [100 * np.mean(np.abs(e / y[k])), np.mean(np.abs(e)), np.mean(e**2)]


# ----- decomposition ---------------------------------------------------------------------------------------
def decomposition(name, y, m, mult, trend, h):
    n = len(y)
    w = np.full(m, 1 / m) if m % 2 else np.r_[0.5, np.ones(m - 1), 0.5] / m
    c = np.full(n, np.nan)
    c[m // 2 : n - m // 2] = np.convolve(y, w, "valid")
    d = y / c if mult else y - c
    s = np.array([np.nanmedian(d[k::m]) for k in range(m)])
    s = s / s.mean() if mult else s - s.mean()
    season = np.tile(s, n // m + 3)
    adj = y / season[:n] if mult else y - season[:n]
    t = np.arange(1, n + h + 1)
    if trend:
        r = sm.OLS(adj, sm.add_constant(t[:n].astype(float))).fit()
        line = r.params[0] + r.params[1] * t
        put(f"{name} coefficients", table(r))
    else:
        line = np.full(n + h, adj.mean())
        put(f"{name} coefficients", [adj.mean()])
    fit = line * season[: n + h] if mult else line + season[: n + h]
    det = y / line[:n] if mult else y - line[:n]
    sd = np.array([det[k::m].std(ddof=1) for k in range(m)])
    put(f"{name} y", y)
    put(f"{name} indices", s)
    put(f"{name} trend", line[:n])
    put(f"{name} fitted", fit[:n])
    put(f"{name} adjusted", adj)
    put(f"{name} detrended", det)
    put(f"{name} variation", 100 * sd / sd.sum())
    put(f"{name} accuracy", accuracy(y, fit[:n]))
    put(f"{name} forecast", fit[n:])


t = np.arange(48)
monthly = 50 + 0.8 * t + 6 * np.sin(2 * np.pi * t / 12) + 2 * (uniforms(48, 3) - 0.5)
quarterly = (100 + 2 * np.arange(23)) * np.array([1.1, 0.9, 0.95, 1.05])[np.arange(23) % 4]
quarterly = quarterly * (1 + 0.02 * (uniforms(23, 7) - 0.5))
weekly = 10 + np.array([0, 1, 2, 3, 2, -3, -5])[np.arange(31) % 7] + (uniforms(31, 11) - 0.5)
decomposition("monthly additive", monthly, 12, False, True, 5)
decomposition("quarterly multiplicative", quarterly, 4, True, True, 6)
decomposition("weekly seasonal only", weekly, 7, False, False, 9)
decomposition("quarterly seasonal only", quarterly, 4, True, False, 3)


# ----- trend analysis --------------------------------------------------------------------------------------
def trend(name, y, h):
    n = len(y)
    t, a = np.arange(1.0, n + 1), np.arange(1.0, n + h + 1)
    put(f"{name} y", y)
    for model, x, z in [
        ("linear", np.c_[np.ones(n + h), a], y),
        ("quadratic", np.c_[np.ones(n + h), a, a * a], y),
        ("exponential", np.c_[np.ones(n + h), a], np.log(y)),
    ]:
        r = sm.OLS(z, x[:n]).fit()
        f = x @ r.params
        v = table(r)
        if model == "exponential":
            f = np.exp(f)
            v = np.array([[np.exp(b), np.exp(b) * s, 1 / s] for b, s in zip(r.params, r.bse)]).ravel()
        put(f"{name} {model} coefficients", v)
        put(f"{name} {model} accuracy", accuracy(y, f[:n]))
        put(f"{name} {model} forecast", f[n:])


trend("growth", 40 * 1.03 ** np.arange(25) * (1 + 0.05 * (uniforms(25, 5) - 0.5)), 4)


def logistic(name, y, p0, h):
    n = len(y)
    a = np.arange(1.0, n + h + 1)
    g = lambda t, b0, b1, b2: 1 / (b0 + b1 * b2**t)
    p, c = curve_fit(g, a[:n], y, p0, xtol=1e-15, ftol=1e-15, gtol=1e-15, maxfev=20000)
    f = g(a, *p)
    put(f"{name} y", y)
    put(f"{name} coefficients", np.array([p, np.sqrt(np.diag(c))]).T.ravel())
    put(f"{name} accuracy", accuracy(y, f[:n]))
    put(f"{name} forecast", f[n:])


tt = np.arange(1.0, 31)
logistic("rising", 1 / (0.01 + 0.4 * 0.7**tt) + 2 * (uniforms(30, 9) - 0.5), [0.01, 0.4, 0.7], 3)
logistic("falling", 1 / (0.2 + 0.001 * 1.25**tt) + 0.05 * (uniforms(30, 13) - 0.5), [0.2, 0.001, 1.25], 3)


# ----- moving averages -------------------------------------------------------------------------------------
def moving(name, y, m):
    n = len(y)
    tr = np.r_[np.full(m - 1, np.nan), np.convolve(y, np.full(m, 1 / m), "valid")]
    w = np.full(m, 1 / m) if m % 2 else np.r_[0.5, np.ones(m - 1), 0.5] / m
    ce = np.full(n, np.nan)
    ce[m // 2 : n - m // 2] = np.convolve(y, w, "valid")
    fit = np.r_[np.nan, tr[:-1]]
    acc = accuracy(y, fit)
    half = norm.ppf(0.95) * math.sqrt(acc[2])
    put(f"{name} trailing", tr)
    put(f"{name} centred", ce)
    put(f"{name} accuracy", acc)
    put(f"{name} limits", [tr[-1] - half, tr[-1], tr[-1] + half])


put("moving y", weekly)
moving("moving 5", weekly, 5)
moving("moving 4", weekly, 4)


# ----- smoothing -------------------------------------------------------------------------------------------
def initial(y, m, mult, how):
    n = len(y)
    t = np.arange(1.0, n + 1)
    if how == "detrended":
        k = max(m, 4)
        s = 2 * (y.max() - y.min()) + 2 * abs(y.mean()) if mult else 0.0
        b, a = np.polyfit(t[:k], y[:k] + s, 1)
        b1, a1 = np.polyfit(t, y, 1)
        d = y / (a1 + b1 * t) if mult else y - (a1 + b1 * t)
        x = np.eye(m)[np.arange(n) % m]
        return a - s, b, np.linalg.lstsq(x, d, rcond=None)[0]
    if how == "first period":
        l = y[:m].mean()
        return l, (y[m : 2 * m].sum() - y[:m].sum()) / m**2, y[:m] / l if mult else y[:m] - l
    k = n if how == 0 else how
    if m == 0:
        return (y[:k].mean(), 0.0, []) if mult is None else (*np.polyfit(t[:k], y[:k], 1)[::-1], [])
    c = np.linalg.lstsq(np.c_[t[:k], np.eye(m)[np.arange(k) % m]], y[:k], rcond=None)[0]
    l = c[1:].mean()
    return l, c[0], c[1:] / l if mult else c[1:] - l


def recursion(y, mult, a, g, d, state):
    l, b, s = state[0], state[1], list(state[2])
    fit, smooth = [], []
    for i, v in enumerate(y):
        q = s[i]
        fit.append((l + b) * q if mult else l + b + q)
        smooth.append(l * q if mult else l + q)
        new = a * (v / q if mult else v - q) + (1 - a) * (l + b)
        b = g * (new - l) + (1 - g) * b
        l = new
        s.append(d * (v / l if mult else v - l) + (1 - d) * q)
    return np.array(fit), np.array(smooth), l, b, s


def winters(name, y, m, mult, how, c, h):
    a, g, d = c
    fit, smooth, l, b, s = recursion(y, mult, a, g, d, initial(y, m, mult, how))
    n = len(y)
    future = lambda l, b, s, k: (l + k * b) * s[len(s) - m + (k - 1) % m] if mult else l + k * b + s[len(s) - m + (k - 1) % m]
    fc = np.array([future(l, b, s, k) for k in range(1, h + 1)])
    msd = np.mean((y - fit) ** 2)
    last = s[-m:]
    var = []
    for k in range(1, h + 1):
        total = 1.0
        for j in range(1, k):
            if mult:
                psi = a * (1 + g * j) + (d * (1 - a) if j % m == 0 else 0)
                total += (psi * last[(k - 1) % m] / last[(k - j - 1) % m]) ** 2
            else:
                # The forecast of step j after a unit error, on a series that is 0 before it and follows its own
                # forecasts after it.
                z = [1.0]
                for _ in range(j):
                    _, _, l1, b1, s1 = recursion(z, False, a, g, d, (0.0, 0.0, [0.0] * m))
                    z.append(l1 + b1 + s1[len(z)])
                total += z[j] ** 2
        var.append(total)
    half = norm.ppf(0.975) * np.sqrt(msd * np.array(var))
    put(f"{name} fitted", fit)
    put(f"{name} smoothed", smooth)
    put(f"{name} accuracy", accuracy(y, fit))
    put(f"{name} forecast", fc)
    put(f"{name} half widths", half)


for how, tag in [(0, "all"), (13, "13"), ("first period", "first period"), ("detrended", "detrended")]:
    winters(f"additive {tag}", quarterly, 4, False, how, (0.3, 0.1, 0.4), 6)
    winters(f"multiplicative {tag}", quarterly, 4, True, how, (0.3, 0.1, 0.4), 6)


def holt(name, y, k, c):
    l, b, _ = initial(y, 0, False, k)
    fit = []
    for v in y:
        fit.append(l + b)
        new = c[0] * v + (1 - c[0]) * (l + b)
        b = c[1] * (new - l) + (1 - c[1]) * b
        l = new
    put(name, fit)


holt("holt all", monthly, 0, (0.4, 0.2))
holt("holt 6", monthly, 6, (0.4, 0.2))


# ----- ARIMA constants -------------------------------------------------------------------------------------
def weights(name, y, trend):
    w = np.diff(y, 2 if trend else 1)
    n = len(w)

    def ma(p):
        # alpha and gamma to the coefficients of e_t - m1 e_(t-1) - m2 e_(t-2).
        return (2 - p[0] - p[0] * p[1], p[0] - 1) if trend else (1 - p[0], 0.0)

    def loss(p):
        if not all(0 < v < 1 for v in p):
            return 1e30
        m1, m2 = ma(p)
        g = np.zeros(n)
        g[:3] = [1 + m1 * m1 + m2 * m2, -m1 + m1 * m2, -m2]
        v = toeplitz(g)
        sign, det = np.linalg.slogdet(v)
        if sign <= 0:
            return 1e30
        return n * math.log(w @ np.linalg.solve(v, w)) + (det if trend else 0.0)

    starts = [[a, b] for a in (0.2, 0.5, 0.8) for b in (0.1, 0.5)] if trend else [[0.2], [0.5], [0.8]]
    opt = dict(xatol=1e-11, fatol=1e-12, maxiter=5000)
    r = min((minimize(loss, s, method="Nelder-Mead", options=opt) for s in starts), key=lambda r: r.fun)
    put(f"{name} y", y)
    put(f"{name} weights", r.x)


e1, e2 = uniforms(60, 17) - 0.5, uniforms(80, 19) - 0.5
weights("level", 20 + np.r_[0, np.cumsum(0.4 * e1)[:-1]] + e1, False)
level, slope, walk = 5.0, 0.3, []
for e in e2:
    walk.append(level + slope + e)
    level, slope = level + slope + 0.6 * e, slope + 0.6 * 0.3 * e
weights("trend", np.array(walk), True)

print("// Made by tools/timeseries-ref.py (numpy, scipy, statsmodels). Do not edit.")
print("pub const VALUES: &[(&str, &[f64])] = &[")
print("\n".join(OUT))
print("];")
