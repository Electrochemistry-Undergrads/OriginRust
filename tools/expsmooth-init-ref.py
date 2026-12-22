"""Prints crates/calc/tests/fixtures/expsmooth_init_reference.rs: exponential smoothing with estimated initial states
for `argos_calc::expsmooth::smooth_with_init(.., Init::Estimated)` (T528), from numpy and statsmodels.

For given constants the script runs its own recursions (additive models, damped or not) and finds the initial states
by numpy.linalg.lstsq on the columns the one-step forecasts gain per unit of each state (the last seasonal minus the
others' sum). The SSE must agree with statsmodels' ExponentialSmoothing(initialization_method="estimated") fitted with
the same fixed constants (its optimizer then moves the initial states only) to 1e-6 relative, and so must the
forecasts, except those that use the season the last value updated (T529 adds the multiplicative season, whose
initial states scipy.optimize.least_squares finds from the heuristic ones, the seasonals averaging 1): statsmodels' forecasts read a different value
there (even with known initial states, whose fitted values agree with these recursions to 1e-14), while Argos and
this script use the component-form update `s = gamma (y - l - phi b) + (1 - gamma) s` for the last value too. With fitted constants statsmodels' full optimum is written too: Argos's SSE may not exceed it by more than
1e-6 relative.

Usage: python3 tools/expsmooth-init-ref.py > crates/calc/tests/fixtures/expsmooth_init_reference.rs
None of these numbers come from Origin.
"""
import math
import warnings

import numpy as np
from scipy.optimize import least_squares
from statsmodels.tsa.holtwinters import ExponentialSmoothing

warnings.simplefilter("ignore")
M = 2 ** 64


def uniforms(n, seed):
    st = seed
    out = []
    for _ in range(n):
        st = (st * 6364136223846793005 + 1442695040888963407) % M
        out.append(((st >> 11) + 0.5) / 2 ** 53)
    return out


def fitted(y, kind, m, c, phi, l, b, s):
    a = c[0]
    beta = c[1] if len(c) > 1 else 0.0
    gamma = c[2] if len(c) > 2 else 0.0
    s = list(s)
    out = []
    for t, v in enumerate(y):
        if kind == "mul":
            season = s[t % m]
            f = (l + phi * b) * season
            out.append(f)
            nl = a * v / season + (1 - a) * (l + phi * b)
            s[t % m] = gamma * v / (l + phi * b) + (1 - gamma) * season
            b = beta * (nl - l) + (1 - beta) * phi * b
            l = nl
            continue
        season = s[t % m] if kind == "add" else 0.0
        f = l + phi * b + season
        out.append(f)
        nl = a * (v - season) + (1 - a) * (l + phi * b)
        if kind == "add":
            s[t % m] = gamma * (v - l - phi * b) + (1 - gamma) * season
        if kind != "simple":
            b = beta * (nl - l) + (1 - beta) * phi * b
        l = nl
    return np.array(out), l, b, s


def state(kind, m, theta):
    if kind == "simple":
        return theta[0], 0.0, []
    if kind == "holt":
        return theta[0], theta[1], []
    s = list(theta[2:])
    return theta[0], theta[1], s + [(m if kind == "mul" else 0) - sum(s)]


def estimate(y, kind, m, c, phi):
    if kind == "mul":
        l0 = sum(y[:m]) / m
        b0 = sum((y[m + j] - y[j]) / m for j in range(m)) / m
        start = [l0, b0] + [v / l0 for v in y[: m - 1]]
        res = least_squares(lambda t: np.asarray(y) - fitted(y, kind, m, c, phi, *state(kind, m, t))[0], start,
                            xtol=1e-15, ftol=1e-15, gtol=1e-15, max_nfev=20000)
        l, b, s = state(kind, m, res.x)
        f, l1, b1, s1 = fitted(y, kind, m, c, phi, l, b, s)
        return [l, b] + list(s), float(((np.asarray(y) - f) ** 2).sum()), (l1, b1, s1)
    d = {"simple": 1, "holt": 2}.get(kind, m + 1)
    base = fitted(y, kind, m, c, phi, *state(kind, m, np.zeros(d)))[0]
    cols = []
    for i in range(d):
        e = np.zeros(d)
        e[i] = 1
        cols.append(fitted(y, kind, m, c, phi, *state(kind, m, e))[0] - base)
    theta = np.linalg.lstsq(np.array(cols).T, np.asarray(y) - base, rcond=None)[0]
    l, b, s = state(kind, m, theta)
    f, l1, b1, s1 = fitted(y, kind, m, c, phi, l, b, s)
    sse = float(((np.asarray(y) - f) ** 2).sum())
    return [l, b] + list(s), sse, (l1, b1, s1)


def forecast(kind, m, n, phi, l, b, s, h):
    out = []
    for k in range(1, h + 1):
        damp = sum(phi ** i for i in range(1, k + 1))
        if kind == "mul":
            out.append((l + damp * b) * s[(n + k - 1) % m])
        else:
            out.append(l + damp * b + (s[(n + k - 1) % m] if kind == "add" else 0.0))
    return out


def statsmodels_fit(y, kind, m, c, phi):
    kw = dict(initialization_method="estimated")
    if kind != "simple":
        kw["trend"] = "add"
        kw["damped_trend"] = phi != 1.0
    if kind in ("add", "mul"):
        kw.update(seasonal=kind, seasonal_periods=m)
    model = ExponentialSmoothing(np.asarray(y), **kw)
    fix = {}
    if c is not None:
        fix["smoothing_level"] = c[0]
        if kind != "simple":
            fix["smoothing_trend"] = c[1]
        if kind in ("add", "mul"):
            fix["smoothing_seasonal"] = c[2]
        if kind != "simple" and phi != 1.0:
            fix["damping_trend"] = phi
    return model.fit(optimized=True, **fix)


u = uniforms(200, 528)
noise = [(v - 0.5) * 0.8 for v in u]
level = [10 + noise[i] for i in range(30)]
line = [3 + 1.5 * i + 2 * noise[i + 30] for i in range(30)]
seas = [20 + 0.3 * i + [3.0, -2.0, 1.0, -2.0][i % 4] + noise[i + 60] for i in range(32)]
mul = [(10 + 0.2 * i) * [1.2, 0.9, 1.05, 0.85][i % 4] + noise[i + 100] for i in range(32)]
cases = [
    ("simple 0.4", level, "simple", 0, [0.4], 1.0),
    ("holt 0.3 0.1", line, "holt", 0, [0.3, 0.1], 1.0),
    ("damped holt 0.5 0.2 phi 0.9", line, "holt", 0, [0.5, 0.2], 0.9),
    ("additive 0.3 0.1 0.2", seas, "add", 4, [0.3, 0.1, 0.2], 1.0),
    ("multiplicative 0.3 0.1 0.2", mul, "mul", 4, [0.3, 0.1, 0.2], 1.0),
]
H = 4


def vec(v):
    return "&[" + ", ".join(repr(float(a)) for a in v) + "]"


print("// Made by tools/expsmooth-init-ref.py (numpy, statsmodels). Do not edit.")
print("pub struct Case {")
for f in ["name: &'static str", "y: &'static [f64]", "model: &'static str", "period: usize",
          "constants: &'static [f64]", "phi: f64", "initial: &'static [f64]", "sse: f64",
          "forecast: &'static [f64]"]:
    print(f"    pub {f},")
print("}")
print("pub const CASES: &[Case] = &[")
for name, y, kind, m, c, phi in cases:
    init, sse, (l, b, s) = estimate(y, kind, m, c, phi)
    fc = forecast(kind, m, len(y), phi, l, b, s, H)
    sm = statsmodels_fit(y, kind, m, c, phi)
    assert abs(sm.sse - sse) <= 1e-6 * sse, (name, sm.sse, sse)
    keep = [k for k in range(H) if kind not in ("add", "mul") or (len(y) + k) % m != (len(y) - 1) % m]
    assert np.allclose(np.asarray(sm.forecast(H))[keep], np.asarray(fc)[keep], rtol=1e-5, atol=1e-6), (name, sm.forecast(H), fc)
    print("    Case {")
    print(f'        name: "{name}",')
    print(f"        y: {vec(y)},")
    print(f'        model: "{kind}",')
    print(f"        period: {m},")
    print(f"        constants: {vec(c)},")
    print(f"        phi: {phi!r},")
    print(f"        initial: {vec(init)},")
    print(f"        sse: {sse!r},")
    print(f"        forecast: {vec(fc)},")
    print("    },")
print("];")
print("/// (name, y, model, period, statsmodels' SSE with all constants fitted)")
print("pub const FITTED: &[(&str, &[f64], &str, usize, f64)] = &[")
for name, y, kind, m in [("simple", level, "simple", 0), ("holt", line, "holt", 0), ("additive", seas, "add", 4),
                             ("multiplicative", mul, "mul", 4)]:
    sm = statsmodels_fit(y, kind, m, None, 1.0)
    print(f'    ("{name}", {vec(y)}, "{kind}", {m}, {float(sm.sse)!r}),')
print("];")
