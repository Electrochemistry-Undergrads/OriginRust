"""Prints crates/calc/tests/fixtures/capability_johnson_reference.rs: Johnson transformations (Slifker-Shapiro
percentile fits, chosen by the Anderson-Darling p-value) and the capability on the transformed scale, for
`argos_calc::capability` (T461), from numpy and scipy.

The quantiles are numpy's Hyndman-Fan type 5 (`method="hazen"`), the families' formulas are Slifker and Shapiro's,
the Anderson-Darling statistic is computed from scipy.stats.norm with D'Agostino and Stephens' p-value, and the script
asserts that each chosen transformation makes its sample normal (p above 0.2), which checks the formulas beyond
agreeing with Argos. d2 for the within deviation is integrated numerically.

Usage: python3 tools/capability-johnson-ref.py > crates/calc/tests/fixtures/capability_johnson_reference.rs
None of these numbers come from Origin.
"""
import math

import numpy as np
from scipy import integrate, stats

M = 2 ** 64


def uniforms(n, seed):
    st = seed
    out = []
    for _ in range(n):
        st = (st * 6364136223846793005 + 1442695040888963407) % M
        out.append(((st >> 11) + 0.5) / 2 ** 53)
    return np.array(out)


def ad_p(y):
    y = np.sort(y)
    n = len(y)
    m, s = y.mean(), y.std(ddof=1)
    cdf = np.clip(stats.norm.cdf((y - m) / s), 1e-300, 1 - 1e-16)
    i = np.arange(n)
    a2 = -n - ((2 * i + 1) * (np.log(cdf) + np.log(1 - cdf[::-1]))).sum() / n
    a = a2 * (1 + 0.75 / n + 2.25 / n ** 2)
    if a >= 0.6:
        p = math.exp(1.2937 - 5.709 * a + 0.0186 * a * a)
    elif a >= 0.34:
        p = math.exp(0.9177 - 4.279 * a - 1.38 * a * a)
    elif a >= 0.2:
        p = 1 - math.exp(-8.318 + 42.796 * a - 59.938 * a * a)
    else:
        p = 1 - math.exp(-13.436 + 101.14 * a - 223.73 * a * a)
    return min(max(p, 0.0), 1.0)


def transform(fam, g, e, eps, lam, x):
    x = np.asarray(x, dtype=float)
    if fam == "SU":
        return g + e * np.arcsinh((x - eps) / lam)
    if fam == "SB":
        with np.errstate(all="ignore"):
            return np.where((x > eps) & (x < eps + lam), g + e * np.log((x - eps) / (eps + lam - x)), np.nan)
    with np.errstate(all="ignore"):
        return np.where(x > eps, g + e * np.log(x - eps), np.nan)


def fit_at(x, z):
    q = lambda k: float(np.quantile(x, stats.norm.cdf(k * z), method="hazen"))
    x3m, x1m, x1, x3 = q(-3), q(-1), q(1), q(3)
    m, n, p = x3 - x1, x1m - x3m, x1 - x1m
    if not (m > 0 and n > 0 and p > 0):
        return None
    qr = m * n / p ** 2
    mid = (x1 + x1m) / 2
    if abs(qr - 1) <= 1e-3:
        mp = m / p
        e = 2 * z / math.log(mp)
        g = e * math.log((mp - 1) / (p * math.sqrt(mp)))
        return ("SL", g, e, mid - p / 2 * (mp + 1) / (mp - 1), 1.0)
    if qr > 1:
        mp, np_ = m / p, n / p
        e = 2 * z / math.acosh((mp + np_) / 2)
        g = e * math.asinh((np_ - mp) / (2 * math.sqrt(mp * np_ - 1)))
        lam = 2 * p * math.sqrt(mp * np_ - 1) / ((mp + np_ - 2) * math.sqrt(mp + np_ + 2))
        return ("SU", g, e, mid + p * (np_ - mp) / (2 * (mp + np_ - 2)), lam)
    pm, pn = p / m, p / n
    both = (1 + pm) * (1 + pn)
    e = z / math.acosh(0.5 * math.sqrt(both))
    g = e * math.asinh((pn - pm) * math.sqrt(both - 4) / (2 * (pm * pn - 1)))
    lam = p * math.sqrt((both - 2) ** 2 - 4) / (pm * pn - 1)
    return ("SB", g, e, mid - lam / 2 + p * (pn - pm) / (2 * (pm * pn - 1)), lam)


def johnson(x):
    best = None
    for i in range(101):
        z = 0.25 + i * 0.01
        f = fit_at(x, z)
        if f is None:
            continue
        y = transform(*f, x)
        if not np.all(np.isfinite(y)):
            continue
        p = ad_p(y)
        if best is None or p > best[1]:
            best = (f, p, z)
    return best


def d2(n):
    f = lambda t: 1 - stats.norm.cdf(t) ** n - stats.norm.sf(t) ** n
    return integrate.quad(f, -np.inf, np.inf, epsabs=1e-13, epsrel=1e-13)[0]


nrm = stats.norm
logn = np.exp(0.6 * nrm.ppf(uniforms(150, 3)))
bounded = uniforms(150, 5) ** 2
heavy = np.sinh(2 * nrm.ppf(uniforms(150, 7)))
cases = [("lognormal", logn, 0.3, 4.0), ("bounded", bounded, None, 0.9), ("heavy", heavy, -30.0, 30.0)]


def num(v):
    return "f64::NAN" if v != v else repr(float(v))


def vec(v):
    return "&[" + ", ".join(num(a) for a in v) + "]"


print("// Made by tools/capability-johnson-ref.py (numpy, scipy). Do not edit.")
print("/// (name, data, lsl, usl, family, [z, gamma, eta, epsilon, lambda, AD p], [Pp, PPL, PPU, Ppk, sd within])")
print("#[allow(clippy::type_complexity)]")
print("pub const CASES: &[(&str, &[f64], Option<f64>, Option<f64>, &str, [f64; 6], [f64; 5])] = &[")
for name, x, lsl, usl in cases:
    (fam, g, e, eps, lam), p, z = johnson(x)
    assert p > 0.2, (name, p)
    y = transform(fam, g, e, eps, lam, x)
    tl = None if lsl is None else float(transform(fam, g, e, eps, lam, [lsl])[0])
    tu = None if usl is None else float(transform(fam, g, e, eps, lam, [usl])[0])
    tl = tl if tl is not None and math.isfinite(tl) else None
    tu = tu if tu is not None and math.isfinite(tu) else None
    mean, so = y.mean(), y.std(ddof=1)
    sw = np.abs(np.diff(y)).mean() / d2(2)
    lo = tl if tl is not None else math.nan
    hi = tu if tu is not None else math.nan
    pp = (hi - lo) / (6 * so)
    ppl, ppu = (mean - lo) / (3 * so), (hi - mean) / (3 * so)
    ppk = ppu if math.isnan(ppl) else (ppl if math.isnan(ppu) else min(ppl, ppu))
    lo_s = "None" if lsl is None else f"Some({float(lsl)!r})"
    hi_s = "None" if usl is None else f"Some({float(usl)!r})"
    print(f'    ("{name}", {vec(x)}, {lo_s}, {hi_s}, "{fam}", [{num(z)}, {num(g)}, {num(e)}, {num(eps)}, {num(lam)}, {num(p)}], '
          f"[{num(pp)}, {num(ppl)}, {num(ppu)}, {num(ppk)}, {num(sw)}]),")
print("];")
