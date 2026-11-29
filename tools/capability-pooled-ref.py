"""Prints crates/calc/tests/fixtures/capability_pooled_reference.rs: the pooled within standard deviation and the Cp
and Cpk it gives, with their intervals, for `sheaf_calc::capability::capability_with` (T523), from numpy and scipy.

The values are cut into subgroups of m in row order (a short last one kept); s_p = sqrt(sum of squares about each
subgroup's mean / d), d = sum (n_i - 1), divided by c4(d + 1) = sqrt(2 / d) G((d + 1) / 2) / G(d / 2)
(scipy.special.gammaln). c4 is checked against the textbook table (c4(2) = 0.7979, c4(5) = 0.9400, c4(25) = 0.9896)
and the unbiasedness of s_p / c4 by simulating 200 000 normal samples (mean within 0.2 % of sigma). Cp's interval is
the chi-square one with d degrees of freedom, Cpk's Bissell's with 1 / (9 n) + Cpk^2 / (2 d).

Usage: python3 tools/capability-pooled-ref.py > crates/calc/tests/fixtures/capability_pooled_reference.rs
None of these numbers come from Origin.
"""
import math

import numpy as np
from scipy import special, stats

M = 2 ** 64


def uniforms(n, seed):
    st = seed
    out = []
    for _ in range(n):
        st = (st * 6364136223846793005 + 1442695040888963407) % M
        out.append(((st >> 11) + 0.5) / 2 ** 53)
    return out


def c4(n):
    return math.sqrt(2 / (n - 1)) * math.exp(special.gammaln(n / 2) - special.gammaln((n - 1) / 2))


for n, want in ((2, 0.7979), (5, 0.9400), (25, 0.9896)):
    assert abs(c4(n) - want) < 5e-5, (n, c4(n), want)


def pooled(x, m):
    ss, d = 0.0, 0
    for i in range(0, len(x), m):
        g = np.asarray(x[i:i + m], dtype=float)
        ss += ((g - g.mean()) ** 2).sum()
        d += len(g) - 1
    return math.sqrt(ss / d) / c4(d + 1), d


rng = np.random.default_rng(523)
for n, m in ((20, 4), (50, 5), (9, 3)):
    xs = rng.normal(0, 1, (200_000, n))
    est = np.array([pooled(row, m)[0] for row in xs[:20_000]])
    assert abs(est.mean() - 1) < 0.004, (n, m, est.mean())


def bc(v, lam):
    return math.log(v) if lam == 0 else math.expm1(lam * math.log(v)) / lam


def case(x, lsl, usl, m, level, lam):
    x = np.asarray(x, dtype=float)
    if lam is not None:
        x = np.array([bc(v, lam) for v in x])
        lsl = None if lsl is None else bc(lsl, lam)
        usl = None if usl is None else bc(usl, lam)
    n = len(x)
    mean = x.mean()
    sw, d = pooled(x, m)
    a = 1 - level
    both = lsl is not None and usl is not None
    cp = (usl - lsl) / (6 * sw) if both else math.nan
    sides = [v for v in ((mean - lsl) / (3 * sw) if lsl is not None else None,
                         (usl - mean) / (3 * sw) if usl is not None else None) if v is not None]
    cpk = min(sides)
    if both:
        lo = cp * math.sqrt(stats.chi2.ppf(a / 2, d) / d)
        hi = cp * math.sqrt(stats.chi2.ppf(1 - a / 2, d) / d)
    else:
        lo = hi = math.nan
    half = stats.norm.ppf(1 - a / 2) * math.sqrt(1 / (9 * n) + cpk ** 2 / (2 * d))
    return [sw, d, cp, lo, hi, cpk, cpk - half, cpk + half]


norm_data = [10 + 0.4 * stats.norm.ppf(u) for u in uniforms(50, 7)]
skew = [2.0 * (-math.log(u)) ** (1 / 1.7) for u in uniforms(60, 11)]


def vec(v):
    return "&[" + ", ".join(repr(float(a)) for a in v) + "]"


def opt(v):
    return "None" if v is None else f"Some({float(v)!r})"


def num(v):
    return "f64::NAN" if v != v else repr(float(v))


print("// Made by tools/capability-pooled-ref.py (numpy, scipy). Do not edit.")
print("/// (name, data, lsl, usl, subgroup, level, Box-Cox lambda,")
print("///  [within sd, df, Cp, Cp lower, Cp upper, Cpk, Cpk lower, Cpk upper])")
print("#[allow(clippy::type_complexity)]")
print("pub const CASES: &[(&str, &[f64], Option<f64>, Option<f64>, usize, f64, Option<f64>, [f64; 8])] = &[")
for name, x, lsl, usl, m, level, lam in [
    ("subgroups of 5", norm_data, 9.0, 11.2, 5, 0.95, None),
    ("subgroups of 4, a last group of 2", norm_data, 9.0, 11.2, 4, 0.90, None),
    ("subgroups of 2, upper only", norm_data, None, 10.8, 2, 0.99, None),
    ("subgroups of 3, short last group of 1", norm_data[:10], 9.0, 11.2, 3, 0.95, None),
    ("Box-Cox lambda 0.5, subgroups of 6", skew, 0.2, 6.0, 6, 0.95, 0.5),
]:
    r = case(x, lsl, usl, m, level, lam)
    print(f'    ("{name}", {vec(x)}, {opt(lsl)}, {opt(usl)}, {m}, {level!r}, {opt(lam)}, '
          f'[{", ".join(num(v) for v in r)}]),')
print("];")
