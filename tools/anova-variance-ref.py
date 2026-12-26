"""Reference numbers of crates/calc/tests/it/anova_variance_reference.rs (T773).

Needs mpmath, scipy, statsmodels and pingouin. The F tests are computed with mpmath from the exact values of the stored
numbers and compared with scipy (levene), statsmodels (anova_oneway) and pingouin (welch_anova, pairwise_gameshowell).
The data are made up here.
"""
import itertools

import mpmath as mp
import numpy as np
import pandas as pd
import pingouin as pg
from scipy import stats
from statsmodels.stats.oneway import anova_oneway

mp.mp.dps = 60

GROUPS = [
    [4.1, 5.3, 3.8, 4.9, 6.2],
    [7.4, 9.9, 4.2, 12.1, 8.8, 6.0, 10.7],
    [5.0, 5.4, 5.1],
    [2.2, 8.9, 14.3, 6.6, 0.7, 11.8, 3.9, 9.5],
]


def fsf(f, a, b):
    x = b / (b + a * f)
    return mp.betainc(mp.mpf(b) / 2, mp.mpf(a) / 2, 0, x, regularized=True)


def mean(v):
    return mp.fsum(v) / len(v)


def oneway(z):
    n, k = sum(map(len, z)), len(z)
    grand = mean([x for g in z for x in g])
    ssm = mp.fsum(len(g) * (mean(g) - grand) ** 2 for g in z)
    sse = mp.fsum((x - mean(g)) ** 2 for g in z for x in g)
    f = (ssm / (k - 1)) / (sse / (n - k))
    return ssm, sse, f, fsf(f, k - 1, n - k)


def median(v):
    s = sorted(v)
    h = len(s) // 2
    return s[h] if len(s) % 2 else (s[h - 1] + s[h]) / 2


def show(name, values):
    print(name, ", ".join(mp.nstr(mp.mpf(v), 17) for v in values))


def run(groups):
    y = [[mp.mpf(v) for v in g] for g in groups]
    show("levene abs", oneway([[abs(v - mean(g)) for v in g] for g in y]))
    show("levene sq ", oneway([[(v - mean(g)) ** 2 for v in g] for g in y]))
    show("brown-f   ", oneway([[abs(v - median(g)) for v in g] for g in y]))
    k = len(y)
    n = [len(g) for g in y]
    m = [mean(g) for g in y]
    var = [mp.fsum((x - mi) ** 2 for x in g) / (len(g) - 1) for g, mi in zip(y, m)]
    w = [ni / v for ni, v in zip(n, var)]
    total = mp.fsum(w)
    c = mp.fsum(a * b for a, b in zip(w, m)) / total
    lam = mp.fsum((1 - a / total) ** 2 / (ni - 1) for a, ni in zip(w, n))
    f = mp.fsum(a * (b - c) ** 2 for a, b in zip(w, m)) / (k - 1) / (1 + 2 * (k - 2) * lam / (k * k - 1))
    df2 = (k * k - 1) / (3 * lam)
    show("welch     ", (f, df2, fsf(f, k - 1, df2)))
    for j in range(1, k):
        for i in range(j):
            a, b = var[i] / n[i], var[j] / n[j]
            se = mp.sqrt(a + b)
            df = (a + b) ** 2 / (a * a / (n[i] - 1) + b * b / (n[j] - 1))
            q = abs(m[j] - m[i]) / se * mp.sqrt(2)
            p = stats.studentized_range.sf(float(q), k, float(df))
            half = stats.studentized_range.isf(0.05, k, float(df)) / np.sqrt(2) * float(se)
            show(f"  {i} {j}", (m[j] - m[i], se, q, df, p, half))


run(GROUPS)
flat = [np.array(g) for g in GROUPS]
print("scipy levene mean", stats.levene(*flat, center="mean"), "median", stats.levene(*flat, center="median"))
print("statsmodels welch", anova_oneway(flat, use_var="unequal", welch_correction=True))
frame = pd.DataFrame([(str(i), v) for i, g in enumerate(GROUPS) for v in g], columns=["g", "y"])
print(pg.welch_anova(frame, dv="y", between="g").to_string())
print(pg.pairwise_gameshowell(frame, dv="y", between="g").to_string())

# Power of the F test of the one-way table and its effect sizes.
ssm, sse, f, p = oneway([[mp.mpf(v) for v in g] for g in GROUPS])
n, k = sum(map(len, GROUPS)), len(GROUPS)
show("anova", (ssm, sse, f, p))
mse = float(sse) / (n - k)
for size in (n, 50, 100, 200, 20000):
    d = size - k
    print("power", size, repr(stats.ncf.sf(stats.f.isf(0.05, k - 1, d), k - 1, d, float(ssm) / mse * size / n)))
