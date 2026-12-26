"""Reference numbers of crates/calc/tests/it/peak_integration.rs (T800): two skewed peaks on a slope,
integrated with numpy and scipy. Run: python tools/peak-integration-ref.py"""

import numpy as np
from scipy.optimize import brentq


def skewed(x, h, c, w, a):
    v = 1 + 2 * a * (x - c) / w
    return np.where(v > 0, h * np.exp(-np.log(2) * (np.log(np.maximum(v, 1e-300)) / a) ** 2), 0.0)


x = np.arange(301) * 0.1
y = 0.3 + 0.02 * x + skewed(x, 5, 6, 1.7, 0.4) + skewed(x, 3, 18, 2.1, -0.3)
line = y[0] + (y[-1] - y[0]) * (x - x[0]) / (x[-1] - x[0])


def report(name, corrected, integrand, left, right):
    f = lambda t: np.interp(t, x, integrand)
    for lo, hi in ((0, 120), (120, 301)):
        p = lo + int(np.argmax(corrected[lo:hi]))
        a, b = max(x[p] - left, x[0]), min(x[p] + right, x[-1])
        inner = x[(x > a) & (x < b)]
        nodes = np.concatenate([[a], inner, [b]])
        area = np.trapezoid(f(nodes), nodes)
        # Simpson's rule is exact for x times a straight line.
        mid = (nodes[1:] + nodes[:-1]) / 2
        h = np.diff(nodes)
        moment = np.sum(h / 6 * (nodes[:-1] * f(nodes[:-1]) + 4 * mid * f(mid) + nodes[1:] * f(nodes[1:])))
        half = lambda t: np.interp(t, x, corrected) - corrected[p] / 2
        l = x[p] - brentq(half, x[p] - 3, x[p], xtol=1e-15)
        r = brentq(half, x[p], x[p] + 3, xtol=1e-15) - x[p]
        total = np.trapezoid(integrand, x)
        print(name, p, *(repr(float(v)) for v in (area, moment / area, l, r, total)))


report("baseline", y - line, y - line, 1.03, 2.57)
report("zero", y - line, y, 1.03, 2.57)
