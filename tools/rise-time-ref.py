"""Reference for crates/calc/src/risetime.rs (T788): the Rise Time gadget's published algorithm in numpy.

Written from OriginLab's page of the gadget (section Algorithm) and the choices noted in docs/spec/graphing.md
("Rise Time gadget"), apart from the Rust code. Synthetic noisy steps with fixed seeds, no data of Origin.

    python3 tools/rise-time-ref.py > crates/calc/tests/fixtures/rise_time_reference.rs
"""

import numpy as np


def smooth(y, points):
    """Adjacent averaging; the window shrinks evenly at the ends."""
    h, n = points // 2, len(y)
    return np.array([y[i - k : i + k + 1].mean() for i in range(n) for k in [min(h, i, n - 1 - i)]])


def levels(x, y, rising, method):
    if method[0] == "linear":
        s, k = smooth(y, method[1]), max(1, len(y) // 100)
        if method[2] == "maximal":
            return s.min(), s.max()
        ends = s[:k].mean(), s[-k:].mean()
        return ends if rising else ends[::-1]
    if method[0] == "histogram":
        count, edges = np.histogram(y, method[1])
        side = int(0.4 * method[1])
        low = np.argmax(count[:side])
        high = len(count) - 1 - np.argmax(count[::-1][:side])
        inside = lambda b: y[(y >= edges[b]) & ((y < edges[b + 1]) | (b == len(count) - 1))]
        assert len(inside(low)) == count[low] and len(inside(high)) == count[high]
        return inside(low).mean(), inside(high).mean()
    # Area of the triangle of each point with the two end points, signed by its side.
    ends = np.array([x[-1] - x[0], y[-1] - y[0]])
    area = 0.5 * (ends[0] * (y - y[0]) - ends[1] * (x - x[0]))
    return y[np.argmin(area)], y[np.argmax(area)]


def rise_time(x, y, rising, method, lo=10.0, hi=90.0, area_points=1):
    low, high = levels(x, y, rising, method)
    ref = low + lo / 100 * (high - low), low + hi / 100 * (high - low)
    c = smooth(y, area_points)
    first, second = ref if rising else ref[::-1]
    s = 1 if rising else -1
    over = lambda level: [i for i in range(len(c) - 1) if s * c[i] < s * level <= s * c[i + 1]]
    a, b = next((max(j for j in over(first) if j <= i), i) for i in over(second) if min(over(first)) <= i)
    at = lambda i, level: np.interp(s * level, s * c[i : i + 2], x[i : i + 2])
    t = at(a, first), at(b, second)
    steep = (s * np.diff(c) / np.diff(x))[a : b + 1].max()
    noise = np.std(y[: a + 1], ddof=1), np.std(y[b + 1 :], ddof=1)
    if not rising:
        t, noise = t[::-1], noise[::-1]
    dt = abs(t[1] - t[0])
    return [low, high, *ref, *t, dt, (ref[1] - ref[0]) / dt, steep, *noise]


METHODS = {
    "AVERAGE": ("linear", 50, "average"),
    "AVERAGE_SMOOTH_3": ("linear", 3, "average"),
    "MAXIMAL_MEAN": ("linear", 50, "maximal"),
    "HISTOGRAM": ("histogram", 256),
    "HISTOGRAM_40": ("histogram", 40),
    "TRIANGLE": ("triangle",),
}


def rust(name, values):
    print(f"pub const {name}: &[f64] = &[{', '.join(repr(float(v)) for v in values)}];")


print("// Written by tools/rise-time-ref.py (numpy); do not edit.")
for case, (seed, n, rising, offset) in enumerate([(1, 61, True, 0.0), (2, 420, True, -3.0), (3, 350, False, 1000.0)]):
    rng = np.random.default_rng(seed)
    x = np.round(np.cumsum(rng.uniform(0.05, 0.15, n)), 4)
    mid, width = x[n // 2], 0.02 * (x[-1] - x[0])
    y = 5 / (1 + np.exp(-(x - mid) / width)) + rng.normal(0, 0.06, n)
    y = np.round(offset + (y if rising else 5 - y), 4)
    rust(f"X{case}", x)
    rust(f"Y{case}", y)
    for name, method in METHODS.items():
        rust(f"{name}{case}", rise_time(x, y, rising, method))
    rust(f"AREA{case}", rise_time(x, y, rising, METHODS["AVERAGE"], 20, 80, area_points=7))
