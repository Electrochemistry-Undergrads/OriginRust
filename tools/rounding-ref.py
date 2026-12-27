#!/usr/bin/env python3
"""Reference numbers for a small spread on a high level (T762): crates/calc/tests/it/rounding_limits.rs and
crates/fit/tests/it/exact_data.rs.

The tests add 1e9 (or 1e12) to the numbers below, which changes none of these results in exact arithmetic. Synthetic data.
Needs numpy, scipy and statsmodels:  python tools/rounding-ref.py
"""
import numpy as np
from scipy import special, stats
import statsmodels.api as sm

V = np.array([3, 1, 4, 1, 5, 9, 2, 6, 5, 3], float)
W = np.array([2, 7, 1, 8, 2, 8, 1, 8, 2, 8], float)
Z = np.array([1, 2, 2, 5, 3, 7, 7, 8, 4, 6], float)


def show(name, *numbers):
    print(f"{name}:", ", ".join(repr(float(v)) for v in numbers))


show("paired t test of V - W", *stats.ttest_rel(V, W))
show("Pearson r, p of V and W", *stats.pearsonr(V, W))
show("Shapiro-Wilk W, p of V", *stats.shapiro(V))
show("Grubbs G of V", (V.max() - V.mean()) / V.std(ddof=1))

rv, rw = (sm.OLS(a, sm.add_constant(Z)).fit().resid for a in (V, W))
r = rv @ rw / np.sqrt((rv @ rv) * (rw @ rw))
t = r * np.sqrt(7 / (1 - r * r))
show("partial r, p of V and W given Z", r, 2 * stats.t.sf(abs(t), 7))

show("lag 1 autocorrelation of V", (V - V.mean())[1:] @ (V - V.mean())[:-1] / ((V - V.mean()) @ (V - V.mean())))

# K-means: the clusters of (0, V) are the rows with V below and from 5 on.
low, high = V[V < 5], V[V >= 5]
show("ANOVA of V in the clusters", *stats.f_oneway(low, high))

# Western blot: the lanes of a loading band of 1 have the ratios R.
R = {"c": [1, 1.25, 1.5], "a": [2, 2.5, 2.25], "h": [1, 1.5, 1.25]}
fold = [np.array(v) / 1.25 for v in R.values()]
show("western F, p", *stats.f_oneway(*fold))
show("western Tukey p", *(stats.tukey_hsd(*fold).pvalue[i, j] for i, j in ((0, 1), (0, 2), (1, 2))))
show("western Welch p", *(stats.ttest_ind(g, fold[0], equal_var=False).pvalue for g in fold[1:]))

# Fits of V on W, and on W and Z.
for name, x in (("line", W), ("plane", np.column_stack([W, Z])), ("parabola", np.column_stack([W, W**2]))):
    m = sm.OLS(V, sm.add_constant(x)).fit()
    show(f"{name}: coefficients", *m.params)
    show(f"{name}: errors", *m.bse)
    show(f"{name}: R2, adjusted, F, p, RSS", m.rsquared, m.rsquared_adj, m.fvalue, m.f_pvalue, m.ssr)

# The studentized range far out: P(Q > q) is the integral over the range w of its probability times the density of the
# scale w / q. Gauss-Legendre with 60 points on every unit of w (and of z within).
node, weight = np.polynomial.legendre.leggauss(60)


def grid(a, b):
    k = np.arange(a, b)
    return (k[:, None] + 0.5 + node / 2).ravel(), np.tile(weight / 2, b - a)


def studentized(q, k, df):
    w, ww = grid(0, 16)
    z, wz = grid(-9, 26)
    cdf, before = stats.norm.cdf(z), stats.norm.cdf(z[None, :] - w[:, None])
    beyond = k * (stats.norm.pdf(z) * (cdf ** (k - 1) - (cdf - before) ** (k - 1))) @ wz
    h = df / 2
    log_density = np.log(2) + h * np.log(h) - special.gammaln(h) + (df - 1) * np.log(w / q) - h * (w / q) ** 2
    return (np.exp(log_density) * beyond / q) @ ww


show("P(Q > 1e4), 3 means, 2 df", studentized(1e4, 3, 2))
show("P(Q > 1e5), 4 means, 1 df", studentized(1e5, 4, 1))
show("P(Q > 10), 3 means, 6 df, and scipy", studentized(10, 3, 6), stats.studentized_range.sf(10, 3, 6))
