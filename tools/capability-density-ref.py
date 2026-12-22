"""Prints crates/calc/tests/fixtures/capability_density_reference.rs: the density of every process capability model for
`argos_calc::capability::fitted_density` (T760), and the expected parts per million above the upper limit, from mpmath.

Everything is computed from the data with 400 digits: the Box-Cox transform (x^lambda - 1) / lambda and its mean and
deviation, the log mean and log deviation (divisor n), and the Weibull likelihood equation solved for the shape. The
density is the normal density of the transformed value times the derivative of the transform, or the textbook formula.
The Johnson transformation is given: only its density is checked.

Usage: python3 tools/capability-density-ref.py > crates/calc/tests/fixtures/capability_density_reference.rs
None of these numbers come from Origin.
"""
from mpmath import asinh, exp, findroot, log, mp, mpf, ncdf, pi, sqrt

mp.dps = 400
# Fourteen parts, about 1.00 with a deviation of 4 %, and a wide skewed sample.
NARROW = [0.93, 1.02, 0.98, 1.05, 0.96, 1.01, 1.08, 0.99, 1.03, 0.95, 1.0, 1.04, 0.97, 1.06]
WIDE = [0.4, 1.9, 0.9, 3.1, 0.6, 1.2, 0.8, 2.4, 1.0, 0.7]


def phi(z, s):
    return exp(-z * z / 2) / (s * sqrt(2 * pi))


def moments(y, ddof):
    m = sum(y) / len(y)
    return m, sqrt(sum((v - m) ** 2 for v in y) / (len(y) - ddof))


def boxcox(x, lam):
    t = (lambda v: log(v)) if lam == 0 else (lambda v: (v ** lam - 1) / lam)
    m, s = moments([t(v) for v in x], 1)
    return lambda v: phi((t(v) - m) / s, s) * v ** (lam - 1), lambda v: ncdf((m - t(v)) / s)


def lognormal(x):
    m, s = moments([log(v) for v in x], 0)
    return lambda v: phi((log(v) - m) / s, s) / v, lambda v: ncdf((m - log(v)) / s)


def normal(x):
    m, s = moments(x, 1)
    return lambda v: phi((v - m) / s, s), lambda v: ncdf((m - v) / s)


def weibull(x, start):
    top = max(x)
    l = [log(v / top) for v in x]
    ml = sum(l) / len(l)
    k = findroot(lambda k: sum(a * exp(k * a) for a in l) / sum(exp(k * a) for a in l) - 1 / k - ml, start)
    c = top * (sum(exp(k * a) for a in l) / len(l)) ** (1 / k)
    return lambda v: k / c * (v / c) ** (k - 1) * exp(-((v / c) ** k)), lambda v: exp(-((v / c) ** k))


def num(v):
    return repr(float(v))


def main():
    print("// Made by tools/capability-density-ref.py (mpmath, 400 digits). Do not edit.")
    print("/// (model, lambda given, data, usl, [(x, density)], expected parts per million above the upper limit)")
    print("#[allow(clippy::type_complexity)]")
    print("pub const CASES: &[(&str, Option<f64>, &[f64], f64, &[(f64, f64)], f64)] = &[")
    cases = [("boxcox", lam, base, unit) for lam in [-20.0, -5.0, -3.0, 0.0, 0.5, 1.0, 5.0, 20.0]
             for base, unit in [(NARROW, 5e4), (NARROW, 1e-6), (WIDE, 1.0), (WIDE, 1e12), (NARROW, 1e-12)]]
    cases += [(m, None, base, unit) for m in ["normal", "lognormal", "weibull"]
              for base, unit in [(WIDE, 1.0), (NARROW, 5e4), (NARROW, 1e-12)]]
    for model, lam, base, unit in cases:
        data = [float(v * unit) for v in base]
        x = [mpf(v) for v in data]
        f, tail = {
            "boxcox": lambda: boxcox(x, mpf(lam)), "normal": lambda: normal(x), "lognormal": lambda: lognormal(x),
            "weibull": lambda: weibull(x, 30 if base is NARROW else 1.5),
        }[model]()
        lo, hi = min(data), max(data)
        at = [lo + (hi - lo) * t for t in ([-0.3, 0.0, 0.1, 0.35, 0.6, 1.0, 1.2] if base is NARROW
                                           else [-0.1, 0.0, 0.1, 0.35, 0.6, 1.0, 1.2])]
        usl = hi + 0.5 * (hi - lo)
        points = ", ".join(f"({num(v)}, {num(f(mpf(v)))})" for v in at)
        print(f'    ("{model}", {"None" if lam is None else f"Some({num(lam)})"}, &{data}, {num(usl)}, &[{points}], '
              f"{num(tail(mpf(usl)) * 10 ** 6)}),")
    print("];\n")
    print("/// ([mean, sd, family, gamma, eta, epsilon, lambda], [(x, density)])")
    print("pub const JOHNSON: &[([f64; 7], &[(f64, f64)])] = &[")
    for unit in [1.0, 5e4, 1e-12]:
        for family, gamma, eta, eps, lam in [(0, 0.3, 0.8, -1.0, 3.0), (1, -0.4, 1.5, 0.5, 1.0), (2, 0.6, 1.3, 0.2, 0.7)]:
            shift = eta * float(log(unit)) if family == 1 else 0.0
            p = [0.05, 1.1, float(family), gamma - shift, eta, eps * unit, lam if family == 1 else lam * unit]
            m, s, _, g, e, ep, la = (mpf(v) for v in p)

            def f(v):
                d = v - ep
                if family == 2:
                    y, slope = asinh(d / la), 1 / sqrt(d * d + la * la)
                elif d <= 0 or (family == 0 and d >= la):
                    return mpf(0)
                elif family == 1:
                    y, slope = log(d), 1 / d
                else:
                    y, slope = log(d / (la - d)), la / (d * (la - d))
                return phi((g + e * y - m) / s, s) * e * slope

            at = [v * unit for v in [-1.5, -0.9, 0.25, 0.7, 1.4, 1.95, 2.5]]
            points = ", ".join(f"({num(v)}, {num(f(mpf(v)))})" for v in at)
            print(f"    ({[float(v) for v in p]}, &[{points}]),")
    print("];")


main()
