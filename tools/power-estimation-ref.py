"""Prints crates/calc/tests/fixtures/power_estimation_reference.rs: power and sample size of the pooled two-proportion
test, Levene's test of two variances and the Poisson rate tests, and the margins of error and sample sizes for
estimation, from scipy, for `argos_calc::rate_power_with` and `argos_calc::estimation_size` (T770); as comments, powers of
large one-way ANOVAs from mpmath.

The formulas are written out from OriginLab's published algorithm pages (power) and from the exact intervals
(estimation). The two-sample Poisson powers without a second exposure are also checked here against statsmodels. Sample
sizes come from a plain scan upward from the smallest size. None of the numbers come from Origin.

Usage: python3 tools/power-estimation-ref.py > crates/calc/tests/fixtures/power_estimation_reference.rs
"""
import math

import mpmath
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


def halve(fits, last):
    """The smallest size that fits when all larger ones do."""
    lo, hi = 0, last
    assert fits(hi)
    while hi - lo > 1:
        mid = (lo + hi) // 2
        lo, hi = (lo, mid) if fits(mid) else (mid, hi)
    return hi


print("/// Large expected counts and samples, and a high level: parameter, value, confidence level, side, exposure, (size, lower margin, upper")
print("/// margin), (wanted margin, size).")
print("pub const LARGE_ESTIMATES: &[EstimationCase] = &[")
for what, v, level, side, t, sizes, wanted in (
    ("PoissonMean", 1e6, 0.95, "TwoSided", 1.0, (1, 100, 10_000, 1_000_000, 10_000_000), ()),
    ("PoissonMean", 1e9, 0.95, "TwoSided", 1.0, (10, 1000, 100_000, 1_000_000), (100.0,)),
    ("PoissonMean", 1e9, 0.5, "UpperBound", 1.0, (10, 1000), ()),
    ("PoissonRate", 500.0, 0.95, "TwoSided", 86400.0, (1, 3000), (1e-4,)),
    ("PoissonRate", 100.0, 0.95, "TwoSided", 3600.0, (1, 3000), (5e-4,)),
    ("PoissonRate", 1000.0, 0.95, "TwoSided", 1e6, (1, 3000), (1e-3, 1e-4)),
    ("Proportion", 0.4, 0.51, "UpperBound", 1.0, (10_000, 100_000, 1_000_000, 10_000_000), ()),
    ("Proportion", 0.4, 0.55, "LowerBound", 1.0, (10_000, 100_000, 1_000_000, 10_000_000), (1e-4,)),
    ("Proportion", 0.2, 0.5, "UpperBound", 1.0, (3_000_000,), ()),
    ("Proportion", 1e-5, 0.95, "TwoSided", 1.0, (1, 1000, 10_000_000), (5e-6,)),
    ("Proportion", 0.999, 0.9, "TwoSided", 1.0, (1, 1000, 10_000_000), (1e-4,)),
    ("StandardDeviation", 2.0, 0.51, "UpperBound", 1.0, (50_000, 200_000, 10_000_000), ()),
    ("StandardDeviation", 2.0, 0.999999, "TwoSided", 1.0, (2, 3, 10), ()),
    ("Variance", 2.0, 0.95, "TwoSided", 1.0, (50_000, 200_000, 10_000_000), (2e-3,)),
):
    rows = []
    for n in sizes:
        lo, hi = margins(what, v, level, side, t, n)
        if what == "Proportion" and v > 0.5:  # the mirror image keeps the digits
            hi, lo = margins(what, 1 - v, level, side, t, n)
        rows.append(f"({f(n)}, {f(lo)}, {f(hi)})")
    need = [(m, halve(lambda n: largest(what, v, level, side, t, n) <= m, 10_000_000)) for m in wanted]
    print(f'    ("{what}", {f(v)}, {f(level)}, "{side}", {f(t)}, &[{", ".join(rows)}], '
          f'&[{", ".join(f"({f(m)}, {f(n)})" for m, n in need)}]),')
print("];")
print("/// Two-sided F tests of large samples at 0.05: variance ratio, second group's size / first one's, (size, power).")
print("pub const LARGE_F: &[(f64, f64, &[(f64, f64)])] = &[")
for r, ratio in ((1.0012, 1.0), (1.004, 0.3), (0.998, 0.5)):
    rows = ", ".join(f"({f(n)}, {f(power('F', n, r, 1.0, 0.05, 'Two', ratio, 1, 1))})"
                     for n in (10_000, 1_000_000, 3_000_000, 10_000_000))
    print(f"    ({f(r)}, {f(ratio)}, &[{rows}]),")
print("];")


def anova(n, levels, css, alpha):
    """Power of the one-way ANOVA for a standard deviation of 1, with 30 digits."""
    d1, d2, h = mpmath.mpf(levels - 1), mpmath.mpf(levels) * (n - 1), mpmath.mpf(n) * mpmath.mpf(css) / 2

    def above(j, x):
        return 1 - mpmath.betainc(d1 / 2 + j, d2 / 2, 0, x, regularized=True)

    f0 = stats.f.isf(float(alpha), levels - 1, float(d2))
    x0 = d1 * f0 / (d1 * f0 + d2)
    point = mpmath.findroot(lambda x: above(0, x) - mpmath.mpf(alpha), (x0, x0 * (1 + mpmath.mpf(10) ** -6)))
    return sum(mpmath.exp(-h) * h**j / mpmath.factorial(j) * above(j, point) for j in range(80))


mpmath.mp.dps = 30
print("// One-way ANOVA of large samples (anova_powers_of_large_samples_match_mpmath): size, groups, sum of squares, alpha, power.")
for n, levels, css, alpha in (
    (3000, 5, "2e-3", "0.01"), (4000, 5, "2e-3", "0.01"), (10**6, 2, "1e-5", "0.05"), (5 * 10**8, 4, "3e-8", "0.05"),
):
    print(f"// {n}, {levels}, {css}, {alpha}, {mpmath.nstr(anova(n, levels, css, alpha), 14)}")
print("// The smallest sizes of 3 groups with power 0.8 at 0.05: sum of squares, size.")
for css in ("1e-3", "1e-5", "1e-7"):
    print(f"// {css}, {halve(lambda n: n > 1 and anova(n, 3, css, '0.05') >= 0.8, int(20 / float(css)))}")
