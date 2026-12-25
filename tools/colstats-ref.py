"""Prints crates/calc/tests/fixtures/colstats_reference.rs: descriptive statistics with weights and variance divisors for
`argos_calc::stats_with` and `argos_calc::more_stats` (T763), from the formulas of Origin's documented Statistics on
Columns page, computed with mpmath at 60 digits. scipy checks the unweighted numbers.

Usage: python3 tools/colstats-ref.py > crates/calc/tests/fixtures/colstats_reference.rs
None of these numbers come from Origin; where Origin differs from its documentation (no standard error with the divisors N,
WDF and WS, no mode without a repeat, zeros left out of the geometric SD,
the geometric mean of an even number of negative values) the rules measured in Origin are used.
"""
import collections
import math

import mpmath as mp
import numpy as np
from scipy import stats

mp.mp.dps = 60
NAN = float("nan")

DATA = {
    "ordinary": [2.0, 3.5, 1.0, 6.0, 4.5, 3.0, NAN, 8.0, 3.5],
    "level": [1e9 + v for v in (0.25, 1.5, -0.75, 2.0, 0.25)],
    "small_unit": [3.1e-12, 4.7e-12, 2.2e-12, 9.9e-12],
    "large_unit": [3.1e12, 4.7e12, 2.2e12, 9.9e12, 4.7e12],
    "negative": [-3.0, 1.5, 0.0, 2.5, -1.0, 1.5],
    "with_zero": [0.0, 1.0, 2.0, 4.0],
    "constant": [0.1, 0.1, 0.1, 0.1],
    "one": [7.5],
    "far_products": [1e200, 1e180, 1e190, 1e-250],
}
WEIGHTS = [1.0, 2.0, 0.5, 1.5, 1.0, 3.0, 1.0, 0.25, 2.0]
DIVISORS = ("Df", "N", "Wdf", "Ws", "Wvr")


def weighted_quantile(pairs, p):
    """Origin's rule: a bisection for a running sum of the weights equal to p times their total."""
    pairs = sorted(pairs)
    if len({a[1] for a in pairs}) == 1:
        pairs = [(a[0], mp.mpf(1)) for a in pairs]
    sums = [sum(a[1] for a in pairs[: i + 1]) for i in range(len(pairs))]
    target = sums[-1] * p
    low, high = 0, len(pairs)
    while low < high:
        mid = (low + high) // 2
        if sums[mid] == target:
            return (pairs[mid][0] + pairs[mid + 1][0]) / 2 if mid + 1 < len(pairs) else pairs[mid][0]
        if sums[mid] > target:
            high = mid
        elif mid == low:
            break
        else:
            low = mid
    return next(a[0] for a, run in zip(pairs, sums) if run > target)


def spread_visible(x):
    """scipy takes the powers of the differences from a rounded mean, which are noise on a high level."""
    return max(map(abs, x)) < 1e3 * (max(x) - min(x))


def numbers(data, weights, divisor):
    rows = [(i, mp.mpf(x), mp.mpf(w)) for i, (x, w) in enumerate(zip(data, weights)) if not math.isnan(x)]
    x, w = [a[1] for a in rows], [a[2] for a in rows]
    n, total = len(x), sum(w)
    mean = sum(a * b for a, b in zip(x, w)) / total
    css = sum(b * (a - mean) ** 2 for a, b in zip(x, w))
    d = {"Df": n - 1, "N": n, "Wdf": total - 1, "Ws": total, "Wvr": total - sum(b * b for b in w) / total}[divisor]
    var = css / d if d > 0 else NAN
    sd = mp.sqrt(var)

    def power(k):
        return sum(b ** (mp.mpf(k) / 2) * ((a - mean) / sd) ** k for a, b in zip(x, w))

    skew = kurt = NAN
    if sd > 0 and divisor == "Df":
        if n > 2:
            skew = mp.mpf(n) / ((n - 1) * (n - 2)) * power(3)
        if n > 3:
            kurt = mp.mpf(n) * (n + 1) / ((n - 1) * (n - 2) * (n - 3)) * power(4)
            kurt -= mp.mpf(3) * (n - 1) ** 2 / ((n - 2) * (n - 3))
    elif sd > 0 and divisor in ("N", "Wvr"):
        skew, kurt = power(3) / d, power(4) / d - 3
    negative, zero = min(x) < 0, 0 in x
    odd = sum(a < 0 for a in x) % 2
    geomean = x[0] if n == 1 else 0 if zero else NAN if odd else mp.exp(sum(mp.log(abs(a)) for a in x) / n)
    geosd = NAN
    logs = [mp.log(a) for a in x if a > 0]
    log_d = len(logs) - (0 if divisor in ("N", "Ws") else 1)
    if not negative and log_d > 0:
        middle = sum(logs) / len(logs)
        geosd = mp.exp(mp.sqrt(sum((a - middle) ** 2 for a in logs) / log_d))
    harmonic = NAN if negative else 0 if zero else total / sum(b / a for a, b in zip(x, w))
    counts = collections.Counter(x)
    mode = min(a for a, c in counts.items() if c == max(counts.values())) if max(counts.values()) > 1 else NAN
    pairs = list(zip(x, w))
    q1, median, q3 = (weighted_quantile(pairs, mp.mpf(k) / 4) for k in (1, 2, 3))
    mad = weighted_quantile([(abs(a - median), b) for a, b in pairs], mp.mpf(1) / 2)
    robust = mad / (mp.sqrt(2) * mp.erfinv(mp.mpf(1) / 2)) / median
    if all(b == 1 for b in w) and divisor == "Df" and n > 4 and max(map(abs, x)) < 1e13 and spread_visible(x):
        v = np.array([float(a) for a in x])
        assert math.isclose(stats.skew(v, bias=False), skew, rel_tol=1e-6)
        assert math.isclose(stats.kurtosis(v, bias=False), kurt, rel_tol=1e-6)
        assert math.isclose(stats.median_abs_deviation(v), mad, rel_tol=1e-9)
        assert negative or not geomean > 0 or math.isclose(stats.gmean(v), geomean, rel_tol=1e-12)
        assert zero or not geosd > 0 or math.isclose(stats.gstd(v), geosd, rel_tol=1e-9)
        assert not harmonic > 0 or math.isclose(stats.hmean(v), harmonic, rel_tol=1e-12)
        assert math.isnan(mode) or stats.mode(v).mode == mode
    first = [1 + next(a[0] for a in rows if a[1] == wanted) for wanted in (min(x), max(x))]
    return [
        mean, sum(a * b for a, b in zip(x, w)), var, sd, sd / mp.sqrt(total) if divisor in ("Df", "Wvr") else NAN, skew, kurt, q1, median, q3,
        sum(b * a * a for a, b in zip(x, w)), css, sum(b * abs(a - mean) for a, b in zip(x, w)) / total, geomean, geosd,
        mode, total, harmonic, *first, mad, robust,
    ]


def lit(v):
    v = float(v)
    return "f64::NAN" if math.isnan(v) else "f64::INFINITY" if math.isinf(v) else repr(v)


print("// Generated by tools/colstats-ref.py (mpmath, 60 digits); none of these numbers come from Origin.")
print("// Fields of `want`: mean, sum, variance, SD, SEM, skewness, kurtosis, Q1, median, Q3, uncorrected and corrected")
print("// sum of squares, mean absolute deviation, geometric mean, geometric SD, mode, sum of weights, harmonic mean, index")
print("// of the minimum and of the maximum, median absolute deviation, robust CV.")
print("#[rustfmt::skip]")
print("const CASES: &[Case] = &[")
for name, data in DATA.items():
    for weighted in (False, True):
        for divisor in DIVISORS:
            weights = WEIGHTS[: len(data)] if weighted else [1.0] * len(data)
            want = ", ".join(lit(v) for v in numbers(data, weights, divisor))
            given = f"Some(&[{', '.join(map(lit, weights))}])" if weighted else "None"
            print(f'    Case {{ name: "{name}", data: &[{", ".join(map(lit, data))}], weights: {given}, '
                  f"divisor: VarianceDivisor::{divisor}, want: [{want}] }},")
print("];")
