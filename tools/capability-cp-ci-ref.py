"""Prints crates/calc/tests/fixtures/capability_cp_ci_reference.rs: confidence intervals of Cp, Cpk and Cpm for
`argos_calc::capability::capability_with` (T522), from numpy and scipy.

The within sigma is R bar / d2 (subgroups of m, complete ones only) or the mean moving range of two over d2(2). Its
degrees of freedom nu make the estimate's relative variance that of a sample standard deviation:
Var(sigma_hat) / sigma^2 = 1 / (2 nu). Checked here three ways:
- d2 and d3 by numerical integration of the range distribution (scipy.integrate.quad), against Argos's six-decimal
  table (to 5e-7; the cases then use the table values, as Argos does);
- the correlation of neighbouring moving ranges, E|X||Y| for normals of correlation -1/2, by scipy.integrate.dblquad,
  against the closed form;
- nu for subgroups and for moving ranges by simulating 200 000 normal samples (within 3 %).
Cp's interval is the chi-square one with nu degrees of freedom (scipy.stats.chi2, non-integer nu), Cpk's Bissell's
with 1 / (9 n) + Cpk^2 / (2 nu), Cpm's Boyles's chi-square with nu = n (1 + d^2)^2 / (1 + 2 d^2), d = (mean - T) / s.

Usage: python3 tools/capability-cp-ci-ref.py > crates/calc/tests/fixtures/capability_cp_ci_reference.rs
None of these numbers come from Origin.
"""
import math

import numpy as np
from scipy import integrate, stats

M = 2 ** 64
TABLE = {2: (2 / math.sqrt(math.pi), 0.852502), 3: (1.692569, 0.888368), 4: (2.058751, 0.879808),
         5: (2.325929, 0.864082), 6: (2.534413, 0.848040)}


def uniforms(n, seed):
    st = seed
    out = []
    for _ in range(n):
        st = (st * 6364136223846793005 + 1442695040888963407) % M
        out.append(((st >> 11) + 0.5) / 2 ** 53)
    return out


def range_moments(m):
    """E[R] and SD[R] of the range of m standard normals by integration."""
    phi, Phi = stats.norm.pdf, stats.norm.cdf
    e1 = integrate.quad(lambda w: 1 - Phi(w) ** m - (1 - Phi(w)) ** m, -12, 12, limit=200)[0]
    # E[R^2] = 2 * int int_{x<y} (1 - Phi(y)^m - (1 - Phi(x))^m + (Phi(y) - Phi(x))^m) dx dy
    f = lambda x, y: 1 - Phi(y) ** m - (1 - Phi(x)) ** m + (Phi(y) - Phi(x)) ** m
    e2 = 2 * integrate.dblquad(lambda x, y: f(x, y), -10, 10, lambda y: -10, lambda y: y, epsabs=1e-11)[0]
    return e1, math.sqrt(e2 - e1 * e1)


for m, (d2, d3) in TABLE.items():
    e1, sd = range_moments(m)
    assert abs(e1 - d2) < 5e-7 and abs(sd - d3) < 5e-7, (m, e1, d2, sd, d3)

# Neighbouring moving ranges |x2 - x1| and |x3 - x2| are |X|, |Y| for X, Y ~ N(0, 2) of correlation -1/2.
rho_n = -0.5
dens = lambda x, y: math.exp(-(x * x - 2 * rho_n * x * y + y * y) / (2 * (1 - rho_n ** 2))) / (
    2 * math.pi * math.sqrt(1 - rho_n ** 2))
exy = integrate.dblquad(lambda y, x: abs(x) * abs(y) * dens(x, y), -9, 9, -9, 9, epsabs=1e-12)[0]
ea, va = math.sqrt(2 / math.pi), 1 - 2 / math.pi
rho_abs = (exy - ea * ea) / va
closed = (math.sqrt(3) / 2 + math.pi / 12 - 1) / (math.pi / 2 - 1)
assert abs(rho_abs - closed) < 1e-8, (rho_abs, closed)


def within(x, m):
    if m == 1:
        r = np.abs(np.diff(x))
        return r.mean() / TABLE[2][0]
    k = len(x) // m
    g = np.asarray(x[: k * m]).reshape(k, m)
    return (g.max(axis=1) - g.min(axis=1)).mean() / TABLE[m][0]


def nu_of(n, m):
    if m == 1:
        r = n - 1
        d2, d3 = TABLE[2]
        return r * r * d2 * d2 / (2 * d3 * d3 * (r + 2 * (r - 1) * closed))
    d2, d3 = TABLE[m]
    return (n // m) * d2 * d2 / (2 * d3 * d3)


rng = np.random.default_rng(522)
for n, m in ((30, 1), (100, 1), (50, 5), (40, 4)):
    xs = rng.normal(0, 1, (200_000, n))
    if m == 1:
        est = np.abs(np.diff(xs, axis=1)).mean(axis=1) / TABLE[2][0]
    else:
        k = n // m
        g = xs[:, : k * m].reshape(-1, k, m)
        est = (g.max(axis=2) - g.min(axis=2)).mean(axis=1) / TABLE[m][0]
    nu_sim = 1 / (2 * est.var())
    assert abs(nu_sim / nu_of(n, m) - 1) < 0.03, (n, m, nu_sim, nu_of(n, m))


def bc(v, lam):
    return math.log(v) if lam == 0 else math.expm1(lam * math.log(v)) / lam


def case(x, lsl, usl, m, level, target, lam):
    x = np.asarray(x, dtype=float)
    if lam is not None:
        x = np.array([bc(v, lam) for v in x])
        lsl = None if lsl is None else bc(lsl, lam)
        usl = None if usl is None else bc(usl, lam)
        target = None if target is None else bc(target, lam)
    n = len(x)
    mean, s = x.mean(), x.std(ddof=1)
    sw = within(x, m)
    nu = nu_of(n, m)
    a = 1 - level
    z = stats.norm.ppf(1 - a / 2)
    both = lsl is not None and usl is not None
    cp = (usl - lsl) / (6 * sw) if both else math.nan
    sides = [v for v in ((mean - lsl) / (3 * sw) if lsl is not None else None,
                         (usl - mean) / (3 * sw) if usl is not None else None) if v is not None]
    cpk = min(sides)
    chi = lambda v, df: (v * math.sqrt(stats.chi2.ppf(a / 2, df) / df), v * math.sqrt(stats.chi2.ppf(1 - a / 2, df) / df))
    cp_lo, cp_hi = chi(cp, nu) if both else (math.nan, math.nan)
    half = z * math.sqrt(1 / (9 * n) + cpk ** 2 / (2 * nu))
    if target is not None and both:
        cpm = (usl - lsl) / (6 * math.sqrt(s * s + (mean - target) ** 2))
        d = ((mean - target) / s) ** 2
        cpm_lo, cpm_hi = chi(cpm, n * (1 + d) ** 2 / (1 + 2 * d))
    else:
        cpm = cpm_lo = cpm_hi = math.nan
    return [nu, cp, cp_lo, cp_hi, cpk, cpk - half, cpk + half, cpm, cpm_lo, cpm_hi]


norm_data = [10 + 0.4 * stats.norm.ppf(u) for u in uniforms(50, 7)]
skew = [2.0 * (-math.log(u)) ** (1 / 1.7) for u in uniforms(60, 11)]


def vec(v):
    return "&[" + ", ".join(repr(float(a)) for a in v) + "]"


def opt(v):
    return "None" if v is None else f"Some({float(v)!r})"


def num(v):
    return "f64::NAN" if v != v else repr(float(v))


print("// Made by tools/capability-cp-ci-ref.py (numpy, scipy). Do not edit.")
print("/// (name, data, lsl, usl, subgroup, level, target, Box-Cox lambda,")
print("///  [nu, Cp, Cp lower, Cp upper, Cpk, Cpk lower, Cpk upper, Cpm, Cpm lower, Cpm upper])")
print("#[allow(clippy::type_complexity)]")
print("pub const CASES: &[(&str, &[f64], Option<f64>, Option<f64>, usize, f64, Option<f64>, Option<f64>, [f64; 10])] = &[")
for name, x, lsl, usl, m, level, target, lam in [
    ("moving ranges, 95 %, target", norm_data, 9.0, 11.2, 1, 0.95, 10.0, None),
    ("subgroups of 5, 90 %", norm_data, 9.0, 11.2, 5, 0.90, None, None),
    ("subgroups of 4 (two values left), target off centre", norm_data, 9.0, 11.2, 4, 0.95, 10.4, None),
    ("upper limit only, 99 %", norm_data, None, 10.8, 1, 0.99, None, None),
    ("short sample", norm_data[:8], 9.0, 11.2, 1, 0.95, 10.1, None),
    ("Box-Cox lambda 0.5, subgroups of 3", skew, 0.2, 6.0, 3, 0.95, 2.0, 0.5),
]:
    r = case(x, lsl, usl, m, level, target, lam)
    print(f'    ("{name}", {vec(x)}, {opt(lsl)}, {opt(usl)}, {m}, {level!r}, {opt(target)}, {opt(lam)}, '
          f'[{", ".join(num(v) for v in r)}]),')
print("];")
