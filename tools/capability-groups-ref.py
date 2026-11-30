"""Prints crates/calc/tests/fixtures/capability_groups_reference.rs: Process Capability with subgroups of unequal
sizes (T587) for `sheaf_calc::capability::capability_grouped`, from numpy and scipy.

Ranges: sigma = sum f_i R_i / d2_i / sum f_i with f_i = d2_i^2 / d3_i^2 (Sheaf's six-decimal d2 and d3 table, which
tools/capability-cp-ci-ref.py checks by integration), df = sum f_i / 2; pooled: sqrt(sum SS_i / d) / c4(d + 1) with
d = sum (n_i - 1) (scipy.special.gammaln). Cp's interval is the chi-square one with those df, Cpk's Bissell's.

Usage: python3 tools/capability-groups-ref.py > crates/calc/tests/fixtures/capability_groups_reference.rs
None of these numbers come from Origin.
"""
import math

import numpy as np
from scipy import special, stats

M = 2 ** 64
D2 = {2: 2 / math.sqrt(math.pi), 3: 1.692569, 4: 2.058751, 5: 2.325929, 6: 2.534413}
D3 = {2: 0.852502, 3: 0.888368, 4: 0.879808, 5: 0.864082, 6: 0.848040}


def uniforms(n, seed):
    st = seed
    out = []
    for _ in range(n):
        st = (st * 6364136223846793005 + 1442695040888963407) % M
        out.append(((st >> 11) + 0.5) / 2 ** 53)
    return out


def c4(n):
    return math.sqrt(2 / (n - 1)) * math.exp(special.gammaln(n / 2) - special.gammaln((n - 1) / 2))


def case(x, sizes, lsl, usl, level, pooled):
    x = np.asarray(x)
    groups, at = [], 0
    for m in sizes:
        groups.append(x[at:at + m])
        at += m
    if pooled:
        d = sum(len(g) - 1 for g in groups)
        sw = math.sqrt(sum(((g - g.mean()) ** 2).sum() for g in groups) / d) / c4(d + 1)
        nu = d
    else:
        num = den = 0.0
        for g in groups:
            m = len(g)
            if m < 2:
                continue
            f = D2[m] ** 2 / D3[m] ** 2
            num += f * (g.max() - g.min()) / D2[m]
            den += f
        sw, nu = num / den, den / 2
    n, mean = len(x), x.mean()
    a = 1 - level
    cp = (usl - lsl) / (6 * sw)
    cpk = min((mean - lsl) / (3 * sw), (usl - mean) / (3 * sw))
    lo = cp * math.sqrt(stats.chi2.ppf(a / 2, nu) / nu)
    hi = cp * math.sqrt(stats.chi2.ppf(1 - a / 2, nu) / nu)
    half = stats.norm.ppf(1 - a / 2) * math.sqrt(1 / (9 * n) + cpk ** 2 / (2 * nu))
    return [sw, nu, cp, lo, hi, cpk, cpk - half, cpk + half]


x = [10 + 0.4 * stats.norm.ppf(u) for u in uniforms(50, 7)]
sizes = [3, 5, 4, 2, 6, 4, 5, 3, 4, 5, 4, 1, 4]
assert sum(sizes) == 50


def vec(v):
    return "&[" + ", ".join(repr(float(a)) for a in v) + "]"


print("// Made by tools/capability-groups-ref.py (numpy, scipy). Do not edit.")
print("pub const X: &[f64] = " + vec(x) + ";")
print("pub const SIZES: &[usize] = &[" + ", ".join(str(s) for s in sizes) + "];")
print("/// (pooled, level, [within sd, df, Cp, Cp lower, Cp upper, Cpk, Cpk lower, Cpk upper]) with limits 9 and 11.2")
print("pub const CASES: &[(bool, f64, [f64; 8])] = &[")
for pooled, level in [(False, 0.95), (True, 0.90)]:
    r = case(x, sizes, 9.0, 11.2, level, pooled)
    print(f"    ({'true' if pooled else 'false'}, {level!r}, [{', '.join(repr(float(v)) for v in r)}]),")
print("];")
