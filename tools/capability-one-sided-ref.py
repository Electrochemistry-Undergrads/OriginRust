"""Prints crates/calc/tests/fixtures/capability_one_sided_reference.rs: one-sided lower confidence bounds of Pp, Ppk,
Cp, Cpk and Cpm for `argos_calc::capability::capability_with` with `one_sided` (T525), from numpy and scipy.

Each bound uses the one-sided quantile directly: chi-square bounds `index * sqrt(chi2.ppf(a, nu) / nu)` and Bissell's
`index - norm.ppf(1 - a) * sqrt(1 / 9n + index^2 / 2 nu)` at the level 1 - a, with nu = n - 1 for the overall indices,
the within sigma's degrees of freedom for Cp and Cpk (moving ranges, subgroup ranges or the pooled deviation, as in
tools/capability-cp-ci-ref.py and tools/capability-pooled-ref.py) and Boyles's nu for Cpm. The script also checks
by simulation that the Pp bound covers the true Pp at its level (within 0.01).

Usage: python3 tools/capability-one-sided-ref.py > crates/calc/tests/fixtures/capability_one_sided_reference.rs
None of these numbers come from Origin.
"""
import math

import numpy as np
from scipy import special, stats

M = 2 ** 64
D2 = {2: 2 / math.sqrt(math.pi), 3: 1.692569, 4: 2.058751, 5: 2.325929}
D3 = {2: 0.852502, 3: 0.888368, 4: 0.879808, 5: 0.864082}
RHO = (math.sqrt(3) / 2 + math.pi / 12 - 1) / (math.pi / 2 - 1)


def uniforms(n, seed):
    st = seed
    out = []
    for _ in range(n):
        st = (st * 6364136223846793005 + 1442695040888963407) % M
        out.append(((st >> 11) + 0.5) / 2 ** 53)
    return out


def c4(n):
    return math.sqrt(2 / (n - 1)) * math.exp(special.gammaln(n / 2) - special.gammaln((n - 1) / 2))


def within(x, m, pooled):
    n = len(x)
    if pooled:
        ss, d = 0.0, 0
        for i in range(0, n, m):
            g = x[i:i + m]
            ss += ((g - g.mean()) ** 2).sum()
            d += len(g) - 1
        return math.sqrt(ss / d) / c4(d + 1), d
    if m == 1:
        r = n - 1
        nu = r * r * D2[2] ** 2 / (2 * D3[2] ** 2 * (r + 2 * (r - 1) * RHO))
        return np.abs(np.diff(x)).mean() / D2[2], nu
    k = n // m
    g = x[: k * m].reshape(k, m)
    return (g.max(axis=1) - g.min(axis=1)).mean() / D2[m], k * D2[m] ** 2 / (2 * D3[m] ** 2)


# The one-sided Pp bound covers the true Pp at its level.
rng = np.random.default_rng(525)
for n in (10, 40):
    s = rng.normal(0, 1, (100_000, n)).std(axis=1, ddof=1)
    bound = (1 / s) * np.sqrt(stats.chi2.ppf(0.05, n - 1) / (n - 1))
    assert abs((bound <= 1).mean() - 0.95) < 0.01


def bc(v, lam):
    return math.log(v) if lam == 0 else math.expm1(lam * math.log(v)) / lam


def case(x, lsl, usl, m, level, target, lam, pooled):
    x = np.asarray(x, dtype=float)
    if lam is not None:
        x = np.array([bc(v, lam) for v in x])
        lsl = None if lsl is None else bc(lsl, lam)
        usl = None if usl is None else bc(usl, lam)
        target = None if target is None else bc(target, lam)
    n = len(x)
    mean, s = x.mean(), x.std(ddof=1)
    sw, nu = within(x, m, pooled)
    a = 1 - level
    z = stats.norm.ppf(1 - a)
    both = lsl is not None and usl is not None
    chi = lambda v, df: v * math.sqrt(stats.chi2.ppf(a, df) / df) if v == v else math.nan

    def k(sd):
        sides = [v for v in ((mean - lsl) / (3 * sd) if lsl is not None else None,
                             (usl - mean) / (3 * sd) if usl is not None else None) if v is not None]
        return min(sides)

    pp = (usl - lsl) / (6 * s) if both else math.nan
    cp = (usl - lsl) / (6 * sw) if both else math.nan
    ppk, cpk = k(s), k(sw)
    out = [chi(pp, n - 1), ppk - z * math.sqrt(1 / (9 * n) + ppk ** 2 / (2 * (n - 1))),
           chi(cp, nu), cpk - z * math.sqrt(1 / (9 * n) + cpk ** 2 / (2 * nu))]
    if target is not None and both:
        cpm = (usl - lsl) / (6 * math.sqrt(s * s + (mean - target) ** 2))
        d = ((mean - target) / s) ** 2
        out.append(chi(cpm, n * (1 + d) ** 2 / (1 + 2 * d)))
    else:
        out.append(math.nan)
    return out


norm_data = [10 + 0.4 * stats.norm.ppf(u) for u in uniforms(50, 7)]
skew = [2.0 * (-math.log(u)) ** (1 / 1.7) for u in uniforms(60, 11)]


def vec(v):
    return "&[" + ", ".join(repr(float(a)) for a in v) + "]"


def opt(v):
    return "None" if v is None else f"Some({float(v)!r})"


def num(v):
    return "f64::NAN" if v != v else repr(float(v))


print("// Made by tools/capability-one-sided-ref.py (numpy, scipy). Do not edit.")
print("/// (name, data, lsl, usl, subgroup, level, target, Box-Cox lambda, pooled,")
print("///  [Pp bound, Ppk bound, Cp bound, Cpk bound, Cpm bound])")
print("#[allow(clippy::type_complexity)]")
print("pub const CASES: &[(&str, &[f64], Option<f64>, Option<f64>, usize, f64, Option<f64>, Option<f64>, bool, [f64; 5])] = &[")
for name, x, lsl, usl, m, level, target, lam, pooled in [
    ("moving ranges, 95 %, target", norm_data, 9.0, 11.2, 1, 0.95, 10.0, None, False),
    ("subgroups of 5, 90 %", norm_data, 9.0, 11.2, 5, 0.90, None, None, False),
    ("pooled subgroups of 4, 99 %", norm_data, 9.0, 11.2, 4, 0.99, 10.2, None, True),
    ("upper only, 95 %", norm_data, None, 10.8, 1, 0.95, None, None, False),
    ("Box-Cox lambda 0.5, subgroups of 3", skew, 0.2, 6.0, 3, 0.95, 2.0, 0.5, False),
]:
    r = case(x, lsl, usl, m, level, target, lam, pooled)
    print(f'    ("{name}", {vec(x)}, {opt(lsl)}, {opt(usl)}, {m}, {level!r}, {opt(target)}, {opt(lam)}, '
          f'{"true" if pooled else "false"}, [{", ".join(num(v) for v in r)}]),')
print("];")
