"""Prints crates/calc/tests/fixtures/power_estimation_reference.rs: power and sample size of the pooled two-proportion
test, Levene's test of two variances and the Poisson rate tests, and the margins of error and sample sizes for
estimation, from scipy, for `argos_calc::rate_power_with` and `argos_calc::estimation_size` (T770).

The formulas are written out from OriginLab's published algorithm pages (power) and from the exact intervals
(estimation). The two-sample Poisson powers without a second exposure are also checked here against statsmodels. Sample
sizes come from a plain scan upward from the smallest size. None of the numbers come from Origin.

Usage: python3 tools/power-estimation-ref.py > crates/calc/tests/fixtures/power_estimation_reference.rs
"""
import math

from scipy import stats
from statsmodels.stats.rates import power_poisson_diff_2indep

norm = stats.norm
SIDES = {"Two": None, "Upper": 1, "Lower": -1}


def z_test(d, se0, se1, alpha, side):
    z = norm.isf(alpha / 2 if side == "Two" else alpha)
    up, down = norm.cdf((d - z * se0) / se1), norm.cdf((-d - z * se0) / se1)
    return {"Two": up + down, "Upper": up, "Lower": down}[side]


def power(kind, n, a, b, alpha, side, ratio, t1, t2):
    n2 = n * ratio
    if kind == "Pooled":
        p = (n * a + n2 * b) / (n + n2)
        return z_test(a - b, math.sqrt(p * (1 - p) * (1 / n + 1 / n2)),
                      math.sqrt(a * (1 - a) / n + b * (1 - b) / n2), alpha, side)
    if kind == "OneRate":
        return z_test(a - b, math.sqrt(b / (n * t1)), math.sqrt(a / (n * t1)), alpha, side)
    if kind == "TwoRates":
        c = (t1 * a + t2 * b) / (t1 + t2)
        return z_test(a - b, math.sqrt(c / n * (1 / t1 + 1 / t2)), math.sqrt(a / (n * t1) + b / (n * t2)), alpha, side)
    if kind == "Levene":
        rho = math.sqrt(a / b)
        theta = math.sqrt((rho**2 + n / n2) / (n * rho**2 / n2 + 1))
        t = stats.t.isf(alpha / 2 if side == "Two" else alpha, n + n2 - 2) / theta
        s = (rho - 1) / (math.sqrt(math.pi / 2 - 1) * math.sqrt(rho**2 / n + 1 / n2))
        up, down = norm.cdf(s - t), norm.cdf(-s - t)
        return {"Two": up + down, "Upper": up, "Lower": down}[side]
    r, d = a / b, stats.f(n - 1, n2 - 1)
    g = alpha / 2 if side == "Two" else alpha
    up, down = d.sf(d.isf(g) / r), d.cdf(d.ppf(g) / r)
    return {"Two": up + down, "Upper": up, "Lower": down}[side]


def scan(fits, first):
    n = first
    while not fits(n):
        n += 1
        if n > 5_000_000:
            raise SystemExit("too long a scan")
    return n


def margins(what, v, level, side, t, n):
    g = (1 - level) / 2 if side == "TwoSided" else 1 - level
    if what == "MeanKnown":
        lo = hi = norm.isf(g) * v / math.sqrt(n)
    elif what == "Mean":
        lo = hi = stats.t.isf(g, n - 1) * v / math.sqrt(n)
    elif what in ("StandardDeviation", "Variance"):
        e = 0.5 if what == "StandardDeviation" else 1
        lo = v - v * ((n - 1) / stats.chi2.isf(g, n - 1)) ** e
        hi = v * ((n - 1) / stats.chi2.ppf(g, n - 1)) ** e - v
    elif what == "Proportion":
        x = n * v
        lo, hi = v - stats.beta.ppf(g, x, n - x + 1), stats.beta.isf(g, x + 1, n - x) - v
    else:
        u = n * t
        x = u * v
        lo, hi = v - stats.chi2.ppf(g, 2 * x) / 2 / u, stats.chi2.isf(g, 2 * x + 2) / 2 / u - v
    return lo, hi


def largest(what, v, level, side, t, n):
    lo, hi = margins(what, v, level, side, t, n)
    return {"TwoSided": max(lo, hi), "LowerBound": lo, "UpperBound": hi}[side]


def f(v):
    t = repr(float(v))
    return "f64::NAN" if t == "nan" else t


print("// Made by tools/power-estimation-ref.py (scipy, statsmodels). Do not edit.")
print("/// Test, a, b, alpha, tail, ratio, exposures, (size, power) pairs, (wanted power, size) pairs.")
print("pub type PowerCase =")
print("    (&'static str, f64, f64, f64, &'static str, f64, (f64, f64), &'static [(f64, f64)], &'static [(f64, f64)]);")
print("pub const POWERS: &[PowerCase] = &[")
cases = []
for a, b, ratio in ((0.3, 0.15, 1.0), (0.4, 0.55, 1.0), (0.02, 0.05, 1.5), (0.97, 0.9, 0.5)):
    cases += [("Pooled", a, b, ratio, 1.0, 1.0)]
for a, b, ratio in ((0.75, 1.0, 1.0), (3.0, 1.0, 1.0), (1.0, 2.5, 2.0), (1e-6, 4e-6, 0.4)):
    cases += [("Levene", a, b, ratio, 1.0, 1.0), ("F", a, b, ratio, 1.0, 1.0)]
for a, b, t in ((8.0, 5.0, 1.0), (0.02, 0.05, 12.5), (110.0, 100.0, 0.5)):
    cases += [("OneRate", a, b, 1.0, t, 1.0)]
for a, b, t1, t2 in ((12.0, 8.0, 1.0, 1.0), (0.3, 0.7, 2.0, 5.0), (55.0, 50.0, 3.0, 0.25)):
    cases += [("TwoRates", a, b, 1.0, t1, t2)]
for kind, a, b, ratio, t1, t2 in cases:
    right = "Upper" if a > b else "Lower"
    for alpha, side in ((0.05, "Two"), (0.01, right), (0.1, "Upper" if right == "Lower" else "Lower")):
        first = 1 if "Rate" in kind else max(2, math.ceil(2 / ratio))
        at = lambda n: power(kind, n, a, b, alpha, side, ratio, t1, t2)
        ns = [first, first + 3, 40, 500]
        if kind == "TwoRates" and t1 == t2 == 1:
            for n in ns:
                sm = power_poisson_diff_2indep(a, b, n, 1, alpha, method_var="score",
                                               alternative={"Two": "two-sided", "Upper": "larger", "Lower": "smaller"}[side],
                                               return_results=False)
                assert abs(sm - at(n)) < 1e-12, (kind, n, side, sm, at(n))
        sizes = []
        if side in ("Two", right):
            for target in (0.8, 0.95):
                if at(first) < target or first == 1:
                    sizes.append((target, scan(lambda n: at(n) >= target, first)))
        body = ", ".join(f"({f(n)}, {f(at(n))})" for n in ns)
        need = ", ".join(f"({f(p)}, {f(n)})" for p, n in sizes)
        print(f'    ("{kind}", {f(a)}, {f(b)}, {f(alpha)}, "{side}", {f(ratio)}, ({f(t1)}, {f(t2)}), &[{body}], &[{need}]),')
print("];")
print("/// Parameter, value, confidence level, side, exposure, (size, lower margin, upper margin), (wanted margin, size).")
print("pub type EstimationCase =")
print("    (&'static str, f64, f64, &'static str, f64, &'static [(f64, f64, f64)], &'static [(f64, f64)]);")
print("pub const ESTIMATES: &[EstimationCase] = &[")
for what, v, t, wanted in (
    ("Mean", 200.0, 1.0, (25.0, 60.0, 400.0)),
    ("MeanKnown", 200.0, 1.0, (25.0, 60.0, 400.0)),
    ("StandardDeviation", 200.0, 1.0, (25.0, 60.0, 400.0)),
    ("Variance", 1.5, 1.0, (0.4, 1.0, 5.0)),
    ("Proportion", 0.02, 1.0, (0.01, 0.05, 0.2)),
    ("Proportion", 0.6, 1.0, (0.03, 0.1, 0.5)),
    ("PoissonRate", 0.8, 2.5, (0.1, 0.4, 2.0)),
    ("PoissonMean", 12.0, 1.0, (0.5, 2.0, 9.0)),
):
    for level, side in ((0.95, "TwoSided"), (0.99, "LowerBound"), (0.9, "UpperBound")):
        first = 2 if what in ("Mean", "StandardDeviation", "Variance") else 1
        rows = []
        for n in (first, 7, 50, 3000):
            lo, hi = margins(what, v, level, side, t, n)
            rows.append(f"({f(n)}, {f(lo)}, {f(hi)})")
        need = [(m, scan(lambda n: largest(what, v, level, side, t, n) <= m, first)) for m in wanted]
        # No larger sample may miss the margin again, or a search by halving could give another size.
        for m, n in need:
            assert all(largest(what, v, level, side, t, k) <= m for k in range(n, n + 300)), (what, side, m)
        print(f'    ("{what}", {f(v)}, {f(level)}, "{side}", {f(t)}, &[{", ".join(rows)}], '
              f'&[{", ".join(f"({f(m)}, {f(n)})" for m, n in need)}]),')
print("];")
