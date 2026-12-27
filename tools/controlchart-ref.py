#!/usr/bin/env python3
"""Reference numbers for crates/calc/tests/it/controlchart_reference.rs (T792).

Written from OriginLab's published page "Algorithm for Control Charts" (and the range estimates of "Algorithm for
Capability Analysis"), separately from the Rust code: plain numpy, the tests for special causes by brute force over
windows. The data are random numbers from a fixed seed. Writes crates/calc/tests/data/controlchart_reference.json.
"""
import json
import math
import pathlib

import numpy as np
from scipy.special import gammaln

# Mean, standard deviation and median of the range of n standard normal values, three and four decimals as the usual
# tables have them.
D2 = {2: 1.128, 3: 1.693, 4: 2.059, 5: 2.326, 6: 2.534, 7: 2.704}
D3 = {2: 0.8525, 3: 0.8884, 4: 0.8798, 5: 0.8641, 6: 0.8480, 7: 0.8332}


def c4(n):
    return math.sqrt(2 / (n - 1)) * math.exp(gammaln(n / 2) - gammaln((n - 1) / 2))


def sigma_of(groups, method):
    big = [g for g in groups if len(g) > 1]
    if method == "pooled":
        df = sum(len(g) - 1 for g in big)
        return math.sqrt(sum(((g - g.mean()) ** 2).sum() for g in big) / df) / c4(df + 1)
    if method == "rbar":
        f = [D2[len(g)] ** 2 / D3[len(g)] ** 2 for g in big]
        return sum(fi * np.ptp(g) / D2[len(g)] for fi, g in zip(f, big)) / sum(f)
    if method == "sbar":
        h = [c4(len(g)) ** 2 / (1 - c4(len(g)) ** 2) for g in big]
        return sum(hi * g.std(ddof=1) / c4(len(g)) for hi, g in zip(h, big)) / sum(h)
    if method == "mr":
        x = np.concatenate(groups)
        return np.abs(np.diff(x)).mean() / D2[2]
    raise ValueError(method)


def brute_tests(points, center, sd, k, up_to):
    """Failed points (from 0) of each test: a point fails when a window ending at it has the pattern."""
    n = len(points)
    z = [(p - c) / s if s > 0 else 0.0 for p, c, s in zip(points, center, sd)]
    out = {}

    def window(i, length):
        if i - length + 1 < 0:
            return None
        w = range(i - length + 1, i + 1)
        return None if any(math.isnan(points[j]) for j in w) else list(w)

    def steps(w):
        return [np.sign(points[b] - points[a]) for a, b in zip(w, w[1:])]

    for t in range(1, up_to + 1):
        K = int(k[t - 1])
        bad = []
        for i in range(n):
            if math.isnan(points[i]):
                continue
            if t == 1:
                ok = abs(z[i]) > k[0]
            elif t == 2:
                w = window(i, K)
                ok = w is not None and abs(sum(np.sign(z[j]) for j in w)) == K
            elif t == 3:
                w = window(i, K)
                ok = w is not None and abs(sum(steps(w))) == K - 1
            elif t == 4:
                w = window(i, K)
                s = steps(w) if w else []
                ok = w is not None and all(v != 0 for v in s) and all(a == -b for a, b in zip(s, s[1:]))
            elif t in (5, 6):
                far = 2 if t == 5 else 1
                ok = False
                for side in (1, -1):
                    if side * z[i] > far:
                        near = [j for j in range(max(0, i - K), i + 1) if side * z[j] > far]
                        ok = ok or len(near) >= K
            else:
                w = window(i, K)
                if t == 7:
                    ok = w is not None and all(abs(z[j]) < 1 for j in w)
                else:
                    ok = w is not None and all(abs(z[j]) > 1 for j in w)
            if ok:
                bad.append(i)
        if bad:
            out[str(t)] = bad
    return out


def panel(points, center, sd, k, up_to, floor=None, ceil=None):
    lcl = [c - k[0] * s for c, s in zip(center, sd)]
    ucl = [c + k[0] * s for c, s in zip(center, sd)]
    if floor is not None:
        lcl = [v if v != v else max(floor, v) for v in lcl]
    if ceil is not None:
        ucl = [min(m, v) for m, v in zip(ceil, ucl)]
    clean = lambda v: [None if math.isnan(x) else float(x) for x in v]
    return {
        "points": clean(points),
        "center": clean(center),
        "lcl": clean(lcl),
        "ucl": clean(ucl),
        "failed": brute_tests(points, center, sd, k, up_to),
    }


def measured(chart, groups, k, method, mean=None, v=3, w=0.2, h=4.0, slack=0.5, fir=None, reset=False, target=None):
    x = np.concatenate(groups)
    sizes = [len(g) for g in groups]
    mu = x.mean() if mean is None else mean
    s = sigma_of(groups, method)
    means = [g.mean() for g in groups]
    msd = [s / math.sqrt(n) for n in sizes]
    m = len(groups)
    panels = []
    if chart in ("xbar-r", "xbar-s", "xbar", "i-mr"):
        panels.append(panel(means, [mu] * m, msd, k, 8))
    if chart == "xbar-r":
        panels.append(panel([np.ptp(g) for g in groups], [D2[n] * s for n in sizes], [D3[n] * s for n in sizes], k, 4, 0))
    if chart == "xbar-s":
        panels.append(panel(
            [g.std(ddof=1) for g in groups],
            [c4(n) * s for n in sizes],
            [math.sqrt(1 - c4(n) ** 2) * s for n in sizes], k, 4, 0))
    if chart == "i-mr":
        mr = [math.nan] + list(np.abs(np.diff(x)))
        panels.append(panel(mr, [D2[2] * s] * m, [D3[2] * s] * m, k, 4, 0))
    if chart == "ma":
        pts = [np.mean(means[max(0, i - v + 1): i + 1]) for i in range(m)]
        sd = [s * math.sqrt(sum(1 / n for n in sizes[max(0, i - v + 1): i + 1])) / len(sizes[max(0, i - v + 1): i + 1])
              for i in range(m)]
        panels.append(panel(pts, [mu] * m, sd, k, 1))
    if chart == "ewma":
        pts, sd, z = [], [], mu
        for i in range(m):
            z = w * means[i] + (1 - w) * z
            pts.append(z)
            sd.append(w * s * math.sqrt(sum((1 - w) ** (2 * (i - j)) / sizes[j] for j in range(i + 1))))
        panels.append(panel(pts, [mu] * m, sd, k, 1))
    if chart == "cusum":
        t = x.mean() if target is None else target
        start = 0.0 if fir is None else fir * msd[0]
        cu, cl, up, lo, bad = start, -start, [], [], []
        for i in range(m):
            cu = max(0.0, cu + means[i] - (t + slack * msd[i]))
            cl = min(0.0, cl + means[i] - (t - slack * msd[i]))
            up.append(cu)
            lo.append(cl)
            above, below = cu > h * msd[i], cl < -h * msd[i]
            if above or below:
                bad.append(i)
            if reset and above:
                cu = start
            if reset and below:
                cl = -start
        panels.append({
            "points": up, "lower": lo, "center": [0.0] * m,
            "lcl": [-h * a for a in msd], "ucl": [h * a for a in msd],
            "failed": {"1": bad} if bad else {},
        })
    return {"sigma": s, "panels": panels}


def counted(chart, counts, sizes, k):
    m = len(counts)
    sigma_z = None
    if chart == "c":
        c = counts.mean()
        pts, cen, sd, ceil = counts, [c] * m, [math.sqrt(c)] * m, None
    else:
        p = counts.sum() / sizes.sum()
        var = p * (1 - p) if chart in ("p", "np", "laney-p") else p
        if chart == "np":
            pts, cen = counts, list(sizes * p)
            sd, ceil = [math.sqrt(n * var) for n in sizes], list(sizes)
        else:
            pts, cen = counts / sizes, [p] * m
            sd = [math.sqrt(var / n) for n in sizes]
            ceil = [1.0] * m if chart in ("p", "laney-p") else None
        if chart.startswith("laney"):
            z = (pts - p) / np.array(sd)
            sigma_z = np.abs(np.diff(z)).mean() / 1.128
            sd = [a * sigma_z for a in sd]
    return {"sigma_z": sigma_z, "panels": [panel(list(pts), cen, sd, k, 4, 0, ceil)]}


def main():
    rng = np.random.default_rng(792)
    k = [2.0, 4, 3, 4, 2, 3, 4, 3]  # small K so that every test finds something
    cases = []

    def values(sizes, shift=0.0):
        level = 50 + shift
        groups = []
        for i, n in enumerate(sizes):
            drift = 1.5 * math.sin(i / 3) + (2.0 if 18 <= i < 24 else 0.0)
            groups.append(np.round(level + drift + rng.normal(0, 1, n), 3))
        return groups

    unequal = [int(n) for n in rng.integers(2, 8, 40)]
    for chart, sizes, method in [
        ("xbar-r", unequal, "rbar"),
        ("xbar-s", unequal, "sbar"),
        ("xbar", unequal, "pooled"),
        ("xbar-r", [5] * 40, "rbar"),
        ("i-mr", [1] * 60, "mr"),
        ("ma", unequal, "pooled"),
        ("ma", [1] * 30, "mr"),
        ("ewma", unequal, "pooled"),
    ]:
        groups = values(sizes)
        cases.append({"chart": chart, "sizes": sizes, "values": [float(v) for g in groups for v in g], "k": k,
                      "expected": measured(chart, groups, k, method)})
    for fir, reset in [(None, False), (2.0, False), (None, True), (2.0, True)]:
        sizes = unequal
        groups = values(sizes)
        cases.append({"chart": "cusum", "sizes": sizes, "values": [float(v) for g in groups for v in g], "k": k,
                      "fir": fir, "reset": reset, "target": 50.5,
                      "expected": measured("cusum", groups, k, "pooled", fir=fir, reset=reset, target=50.5)})
    # Coarse values: many ties and points level with the centre.
    for seed in range(6):
        x = np.random.default_rng(seed).integers(-3, 4, 80).astype(float)
        groups = [np.array([v]) for v in x]
        cases.append({"chart": "i-mr", "sizes": [1] * 80, "values": x.tolist(), "k": k,
                      "expected": measured("i-mr", groups, k, "mr")})
    sizes = rng.integers(40, 200, 30).astype(float)
    for chart in ("p", "np", "u", "c", "laney-p", "laney-u"):
        rate = 0.08 + 0.05 * (np.arange(30) >= 22)
        counts = rng.binomial(sizes.astype(int), rate).astype(float)
        cases.append({"chart": chart, "counts": counts.tolist(), "sizes": sizes.tolist(), "k": k,
                      "expected": counted(chart, counts, sizes, k)})
    out = pathlib.Path(__file__).resolve().parent.parent / "crates/calc/tests/data/controlchart_reference.json"
    out.write_text(json.dumps(cases, separators=(",", ":")) + "\n")
    tests = sorted({t for c in cases for p in c["expected"]["panels"] for t in p["failed"]})
    print(len(cases), "cases; tests that found points:", tests, out.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
