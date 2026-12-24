"""Prints crates/calc/tests/fixtures/capability_definitions_reference.rs: process capability by the formulas OriginLab
publishes for its Statistical Process Control app ("Algorithm for Capability Analysis", "Algorithm for Data
Transformation"), for `argos_calc::capability` (T775), written down here a second time with numpy and scipy.

- d2, d3 and d4 are integrated and rounded to the decimals of the printed tables.
- c4' is the mean of the root of a quadratic form, by quadrature over the eigenvalues of the difference matrix.
- One-sided bounds of a single limit solve the noncentral t equation, integrated over the chi-square distribution.
- The Box-Cox lambda comes from a grid and then a bounded search; Weibull and lognormal are maximum likelihood.

Usage: python3 tools/capability-definitions-ref.py > crates/calc/tests/fixtures/capability_definitions_reference.rs
None of these numbers come from Origin, and the data are made here.
"""
import functools
import math

import numpy as np
from scipy import integrate, optimize, stats
from scipy.special import gammaln

PHI = stats.norm
NAN = math.nan


def uniforms(n, seed):
    out = []
    for _ in range(n):
        seed = (seed * 6364136223846793005 + 1442695040888963407) % 2**64
        out.append(((seed >> 11) + 0.5) / 2**53)
    return np.array(out)


@functools.lru_cache
def range_constants(m):
    nodes, weights = np.polynomial.legendre.leggauss(300)
    x, wx = 9 * nodes, 9 * weights
    w, ww = 7 * (nodes + 1), 7 * weights

    def cdf(r):
        return m * np.sum(wx * PHI.pdf(x) * (PHI.cdf(x + r) - PHI.cdf(x)) ** (m - 1))

    above = np.array([1 - cdf(r) for r in w])
    d2 = np.sum(ww * above)
    d3 = math.sqrt(2 * np.sum(ww * w * above) - d2 * d2)
    d4 = optimize.brentq(lambda r: cdf(r) - 0.5, 0.1, 8)
    return round(d2, 3), round(d3, 4), round(d4, 3)


def c4(k):
    return math.sqrt(2 / (k - 1)) * math.exp(gammaln(k / 2) - gammaln((k - 1) / 2))


def c4_successive(n):
    e = (2 - 2 * np.cos(np.pi * np.arange(1, n) / n)) / (n - 1)
    f = lambda v: -np.expm1(-0.5 * np.sum(np.log1p(e * math.exp(v)))) * math.exp(-v / 2)
    return integrate.quad(f, -70, 90, points=[0, 5], epsabs=1e-13, epsrel=1e-13, limit=400)[0] / (
        2 * math.sqrt(math.pi)
    )


F_N = [(2, 0.88), (3, 0.92), (4, 0.94), (5, 0.95), (7, 0.96), (9, 0.97), (17, 0.98), (64, 0.99), (10**9, 1.0)]


def successive(x, how, w, unbias):
    n = len(x)
    if how == "mssd":
        s = math.sqrt(np.sum(np.diff(x) ** 2) / (2 * (n - 1)))
        return (s / c4_successive(n) if unbias else s), n - 1
    r = np.array([np.ptp(x[i : i + w]) for i in range(n - w + 1)])
    d2, _, d4 = range_constants(w)
    return (np.median(r) / d4 if how == "median" else r.mean() / d2), n - w + 1


def within(x, sizes, how, w, unbias):
    if max(sizes) == 1:
        return successive(x, "ranges" if how == "auto" else how, w, unbias)
    groups = np.split(x, np.cumsum(sizes)[:-1])
    many = [g for g in groups if len(g) > 1]
    d = sum(len(g) - 1 for g in groups)
    if how in ("auto", "pooled"):
        s = math.sqrt(sum(((g - g.mean()) ** 2).sum() for g in groups) / d)
        return (s / c4(d + 1) if unbias else s), d
    if how == "ranges":
        k = [range_constants(len(g)) for g in many]
        f = [(a / b) ** 2 for a, b, _ in k]
        return sum(fi * np.ptp(g) / a for fi, g, (a, _, _) in zip(f, many, k)) / sum(f), 0.9 * d
    size = round(np.mean(sizes))
    nu = next(f for top, f in F_N if size <= top) * d
    s = [g.std(ddof=1) for g in many]
    if not unbias:
        return np.mean(s), nu
    c = np.array([c4(len(g)) for g in many])
    h = c * c / (1 - c * c)
    return np.sum(h * s / c) / np.sum(h), nu


def between(x, sizes, sw, how, w, unbias):
    groups = np.split(x, np.cumsum(sizes)[:-1])
    means = np.array([g.mean() for g in groups])
    sx = successive(means, how, w, unbias)[0]
    n, l = len(x), len(sizes)
    sb = math.sqrt(max(0, sx * sx - sw * sw * np.mean(1 / np.array(sizes))))
    msb = sum(len(g) * (g.mean() - x.mean()) ** 2 for g in groups) / (l - 1)
    mse = sum(((g - g.mean()) ** 2).sum() for g in groups) / (n - l)
    m = (n * n - sum(s * s for s in sizes)) / (n * (l - 1))
    nu = ((msb + (m - 1) * mse) / m) ** 2 / (
        ((m - 1) / m) ** 2 * mse**2 / (n - l) + msb**2 / (m * m * (l - 1))
    )
    return sb, nu


@functools.lru_cache
def nct_cdf(t, nu, d):
    s = lambda q: math.sqrt(stats.chi2.ppf(q, nu) / nu)
    pts = [s(q) for q in (1e-6, 0.01, 0.5, 0.99, 1 - 1e-6)]
    density = lambda u: stats.chi2.pdf(nu * u * u, nu) * 2 * nu * u
    lo, hi = max(0, 2 * pts[0] - pts[2]), 2 * pts[4] - pts[2]
    f = lambda u: PHI.cdf(t * u - d) * density(u)
    return sum(
        integrate.quad(f, a, b, epsabs=1e-14, epsrel=1e-13, limit=200)[0]
        for a, b in zip([lo, *pts], [*pts, hi])
    )


def bench(zl, zu, n, nu, level, one):
    tail = 1 - level if one else (1 - level) / 2
    z = PHI.isf(tail)

    def single(v):
        if math.isnan(v) or math.isnan(nu):
            return [NAN] * 4
        if one:
            f = lambda d: nct_cdf(math.sqrt(n) * v, nu, math.sqrt(n) * d) - level
            low = optimize.brentq(f, v - 3 * abs(v) - 3, v + max(1, -v), xtol=1e-13, rtol=1e-14)
            return [low, NAN, NAN, 1e6 * PHI.sf(low)]
        h = z * math.sqrt(1 / n + v * v / (2 * nu))
        return [v - h, v + h, 1e6 * PHI.sf(v + h), 1e6 * PHI.sf(v - h)]

    a, b = single(zl), single(zu)
    if math.isnan(zl) or math.isnan(zu):
        v, s = (zu, b) if math.isnan(zl) else (zl, a)
        return [zl, zu, v, *s[:2], *a[2:], *b[2:], *s[2:]]
    p = PHI.sf(zl) + PHI.sf(zu)
    ci = [NAN] * 4
    if not math.isnan(nu):
        # In units of the deviation: mu = 0, LSL = -zl, USL = zu.
        by_mu = (PHI.pdf(zu) - PHI.pdf(-zl)) / (p * (1 - p))
        by_var = (zu * PHI.pdf(zu) + zl * PHI.pdf(-zl)) / (2 * p * (1 - p))
        h = z * math.sqrt(by_mu**2 / n + by_var**2 * 2 / nu)
        lp = math.log(p / (1 - p))
        low, high = (1 / (1 + math.exp(-(lp + d))) for d in (-h, h))
        ci = [PHI.isf(high), NAN if one else PHI.isf(low), NAN if one else 1e6 * low, 1e6 * high]
    return [zl, zu, PHI.isf(p), *ci[:2], *a[2:], *b[2:], *ci[2:]]


def nanmin(a, b):
    return b if math.isnan(a) else a if math.isnan(b) else min(a, b)


def observed(x, lsl, usl):
    b, a = 1e6 * np.mean(x < lsl), 1e6 * np.mean(x > usl)
    return [b, a, b + a]


def normal(x, lsl, usl, sizes, o):
    n = len(x)
    level, one, k = o.get("level", 0.95), o.get("one", False), o.get("tolerance", 6.0)
    raw = o.get("within_raw", False)
    m = o.get("mean", x.mean())
    so = x.std(ddof=1) / (c4(n) if o.get("overall_c4") else 1)
    how, w = o.get("within", "auto"), o.get("width", 2)
    if "sigma" in o:
        sw, nu = o["sigma"], NAN
    else:
        sw, nu = within(x, sizes, how, w, not raw)
    sb, sp = NAN, sw
    if "between" in o:
        sb, nu = between(x, sizes, sw, o["between"], w, not raw)
        sp = math.hypot(sb, sw)
    t = o.get("target", NAN)
    tail = 1 - level if one else (1 - level) / 2

    def index(s):
        l, u = (m - lsl) / (k / 2 * s), (usl - m) / (k / 2 * s)
        return [(usl - lsl) / (k * s), l, u, nanmin(l, u)]

    def chi(v, nu):
        ends = [v * math.sqrt(stats.chi2.ppf(q, nu) / nu) for q in (tail, 1 - tail)]
        return [min(ends), NAN if one else max(ends)]

    def norm(v, nu):
        h = PHI.isf(tail) * math.sqrt(1 / (n * (k / 2) ** 2) + v * v / (2 * nu)) if nu == nu else NAN
        return [v - h, NAN if one else v + h]

    cp, pp = index(sp), index(so)
    mid = t if t == t else (lsl + usl) / 2 if lsl == lsl and usl == usl else x.mean()
    ccpk = nanmin(mid - lsl, usl - mid) / (k / 2 * sp)
    cpm, cpm_ci, p = NAN, [NAN, NAN], NAN
    if t == t:
        rms = math.sqrt(np.mean((x - t) ** 2))
        if lsl == lsl and usl == usl and t == (lsl + usl) / 2:
            cpm = (usl - lsl) / (k * rms)
        else:
            cpm = nanmin(t - lsl, usl - t) / (k / 2 * rms)
        a2 = ((x.mean() - t) / so) ** 2
        cpm_ci = chi(cpm, n * (1 + a2) ** 2 / (1 + 2 * a2))
        p = stats.ttest_1samp(x, t).pvalue
    ppm = []
    for s in (sp, so):
        b = 1e6 * PHI.sf((m - lsl) / s) if lsl == lsl else 0.0
        a = 1e6 * PHI.sf((usl - m) / s) if usl == usl else 0.0
        ppm += [b, a, b + a]
    z = [bench((m - lsl) / s, (usl - m) / s, n, d, level, one) for s, d in ((sp, nu), (so, n - 1))]
    head = [m, so, sw, sb, sp, nu, *cp, ccpk, *pp, cpm]
    ci = [*chi(cp[0], nu), *norm(cp[3], nu), *chi(pp[0], n - 1), *norm(pp[3], n - 1), *cpm_ci]
    return head + ci + [p] + ppm + z[0] + z[1]


def power(x, l):
    return np.log(x) if l == 0 else np.power(x, l)


def boxcox_lambda(x, sizes):
    g = math.exp(np.log(x).mean())
    one = max(sizes) == 1

    def deviation(l):
        z = g * np.log(x) if abs(l) < 1e-12 else np.expm1(l * np.log(x / g)) / l * g
        if one:
            return np.abs(np.diff(z)).mean()
        return math.sqrt(sum(((v - v.mean()) ** 2).sum() for v in np.split(z, np.cumsum(sizes)[:-1])))

    grid = np.linspace(-5, 5, 1001)
    i = min(range(1001), key=lambda i: deviation(grid[i]))
    span = (max(-5, grid[i] - 0.01), min(5, grid[i] + 0.01))
    return optimize.minimize_scalar(deviation, bounds=span, method="bounded", options={"xatol": 1e-12}).x


def nonnormal(x, lsl, usl, model, iso):
    if model == "lognormal":
        a, b = np.log(x).mean(), np.log(x).std()
        d = stats.lognorm(b, scale=math.exp(a))
    else:
        lx = np.log(x)
        f = lambda k: np.sum(x**k * lx) / np.sum(x**k) - 1 / k - lx.mean()
        a = optimize.brentq(f, 0.05, 100, xtol=1e-14, rtol=1e-14)
        b = np.mean(x**a) ** (1 / a)
        d = stats.weibull_min(a, scale=b)
    if iso:
        lo, med, hi = (d.ppf(q) for q in (PHI.cdf(-3), 0.5, PHI.cdf(3)))
        i = [(usl - lsl) / (hi - lo), (med - lsl) / (med - lo), (usl - med) / (hi - med)]
    else:
        zl = -PHI.ppf(d.cdf(lsl)) if lsl == lsl else NAN
        zu = PHI.isf(d.sf(usl)) if usl == usl else NAN
        i = [(zu + zl) / 6, zl / 3, zu / 3]
    b1 = d.cdf(lsl) if lsl == lsl else 0.0
    a1 = d.sf(usl) if usl == usl else 0.0
    return [a, b, *i, nanmin(i[1], i[2]), 1e6 * b1, 1e6 * a1, 1e6 * (b1 + a1), 3 * i[1], 3 * i[2], PHI.isf(b1 + a1)]


def lit(v):
    return "f64::NAN" if v != v else repr(float(v))


def arr(v):
    return "&[" + ", ".join(lit(a) for a in v) + "]"


def opt(v):
    return "None" if v != v else f"Some({lit(v)})"


gauss = lambda n, seed, m, s: np.round(m + s * PHI.ppf(uniforms(n, seed)), 3)
steps = np.repeat(gauss(10, 77, 0, 0.5), 4)
A = gauss(60, 1, 10.1, 0.8)
B = np.round(gauss(40, 2, 50, 0.4) + steps, 3)
UNEVEN = [3, 5, 1, 4, 4, 2, 6, 3, 5, 7]
D = A[:3]
C = np.round(np.exp(gauss(60, 5, 0.4, 0.5)), 4)
ones = lambda x: [1] * len(x)
fours = [4] * 10
NORMAL = [
    ("moving ranges", A, 7.0, 13.5, ones(A), {"target": 10.25}),
    ("a target off the middle, 99 %", A, 7.0, 13.5, ones(A), {"target": 9.5, "level": 0.99, "width": 4}),
    ("median range, lower limit", A, 7.5, NAN, ones(A), {"within": "median", "target": 10.0}),
    ("mssd, upper limit", A, NAN, 12.0, ones(A), {"within": "mssd", "target": 10.0, "width": 3}),
    ("mssd without c4'", A, 7.0, 13.0, ones(A), {"within": "mssd", "within_raw": True, "overall_c4": True}),
    ("wide moving range, 8 sigma", A, 7.0, 13.0, ones(A), {"width": 7, "tolerance": 8.0, "target": 10.0}),
    ("given mean and deviation", A, 7.0, 13.0, ones(A), {"mean": 10.0, "sigma": 0.75, "target": 10.0}),
    ("given mean", A, 7.0, 13.0, ones(A), {"mean": 9.9}),
    ("pooled", B, 48.5, 51.2, fours, {"target": 50.0}),
    ("pooled without c4", B, 48.5, 51.2, fours, {"within": "pooled", "within_raw": True, "level": 0.9}),
    ("R bar", B, 48.5, 51.2, fours, {"within": "ranges", "target": 49.5}),
    ("S bar", B, 48.5, 51.2, fours, {"within": "sbar"}),
    ("uneven R bar", B, 48.5, 51.2, UNEVEN, {"within": "ranges"}),
    ("uneven S bar", B, 48.5, 51.2, UNEVEN, {"within": "sbar"}),
    ("uneven plain S bar", B, 48.5, 51.2, UNEVEN, {"within": "sbar", "within_raw": True}),
    ("uneven pooled", B, 48.5, 51.2, UNEVEN, {}),
    ("between, ranges", B, 48.5, 51.5, fours, {"between": "ranges", "target": 50.0}),
    ("between, median", B, 48.5, 51.5, UNEVEN, {"between": "median", "within": "sbar"}),
    ("between, mssd", B, 48.5, 51.5, fours, {"between": "mssd", "within": "ranges", "width": 3}),
    ("one-sided bounds", A, 7.0, 13.0, ones(A), {"one": True, "target": 10.0}),
    ("one-sided, lower limit", A, 7.0, NAN, ones(A), {"one": True, "level": 0.9}),
    ("one-sided, upper limit", B, NAN, 51.2, fours, {"one": True, "target": 50.0}),
    ("a limit beyond the mean", A, NAN, 9.5, ones(A), {"one": True}),
    ("a limit beyond the mean, 51 %", A, 15.0, NAN, ones(A), {"one": True, "level": 0.51}),
    ("a limit beyond the mean of 3 values, 51 %", D, 15.0, NAN, ones(D), {"one": True, "level": 0.51}),
    ("a limit beyond the mean of 3 values, 55 %", D, NAN, 2.0, ones(D), {"one": True, "level": 0.55}),
]
BOXCOX = [
    ("estimated", C, 0.4, 5.0, ones(C), NAN, False, 1.6),
    ("rounded", C, 0.4, 5.0, ones(C), NAN, True, 1.6),
    ("subgroups", C, 0.4, 5.0, [5] * 12, NAN, False, NAN),
    ("square root", C, 0.0, 5.0, ones(C), 0.5, True, 1.5),
    ("logarithm", C, 0.4, 5.0, ones(C), 0.0, True, 1.5),
    ("reciprocal", C, 0.4, 5.0, ones(C), -1.0, True, 1.5),
]
NONNORMAL = [
    ("lognormal", C, 0.4, 6.0),
    ("lognormal", C, NAN, 4.0),
    ("weibull", C, 0.2, 5.0),
    ("weibull", C, 0.3, NAN),
]
HOW = {"auto": "Auto", "ranges": "Ranges", "pooled": "Pooled", "sbar": "Sbar", "median": "MedianRange", "mssd": "Mssd"}

print("// Made by tools/capability-definitions-ref.py with numpy and scipy (T775); none of these numbers come from Origin.")
print("// See that script for what each value is.\n")
print("use argos_calc::capability::{BetweenSigma, CapOptions, WithinSigma};\n")
for name, x in (("A", A), ("B", B), ("C", C), ("D", D)):
    print(f"pub const {name}: &[f64] = {arr(x)};")
print("pub type Limits = (Option<f64>, Option<f64>);")
print("pub type NormalCase = (&'static str, &'static [f64], Limits, &'static [usize], CapOptions, &'static [f64]);")
print("pub fn normal_cases() -> Vec<NormalCase> {\n    let o = CapOptions::default();\n    vec![")
names = {id(A): "A", id(B): "B", id(C): "C", id(D): "D"}
sizes_of = lambda s: "&[" + ", ".join(map(str, s)) + "]"
for name, x, lsl, usl, sizes, o in NORMAL:
    s = f"within: WithinSigma::{HOW[o.get('within', 'auto')]}, "
    if "between" in o:
        s += f"between: Some(BetweenSigma::{HOW[o['between']]}), "
    for key, field in (("target", "target"), ("mean", "mean"), ("sigma", "sigma")):
        if key in o:
            s += f"{field}: Some({lit(o[key])}), "
    s += f"moving_range: {o.get('width', 2)}, tolerance: {lit(o.get('tolerance', 6.0))}, "
    s += f"confidence: {lit(o.get('level', 0.95))}, one_sided: {str(o.get('one', False)).lower()}, "
    s += f"unbias_within: {str(not o.get('within_raw', False)).lower()}, "
    s += f"unbias_overall: {str(o.get('overall_c4', False)).lower()}, ..o"
    r = normal(x, lsl, usl, sizes, o)
    where = f"{names[id(x)]}, ({opt(lsl)}, {opt(usl)}), {sizes_of(sizes)}"
    print(f'("{name}", {where}, CapOptions {{ {s} }}, {arr(r)}),')
print("]\n}")
print("/// Name, limits, sizes, given lambda, rounded, target; the estimated lambda; values at the lambda used, then as above.")
print("#[allow(clippy::type_complexity)]")
print("pub const BOXCOX: &[(&str, Limits, &[usize], Option<f64>, bool, Option<f64>, f64, &[f64])] = &[")
for name, x, lsl, usl, sizes, given, rounded, target in BOXCOX:
    fitted = boxcox_lambda(x, sizes)
    l = given if given == given else round(2 * fitted) / 2 if rounded else fitted
    y = power(x, l)
    f = lambda v: power(np.float64(v), l) if v == v and (v > 0 or l > 0) else NAN
    lo, hi, t = f(lsl), f(usl), f(target)
    if l < 0:
        # The scale runs the other way: x^lambda turned round keeps the lower limit the lower one.
        y, lo, hi, t = -y, -lo, -hi, -t
    o = {"target": t} if t == t else {}
    r = normal(y, lo, hi, sizes, o)
    if l < 0:
        r[0] = -r[0]
    print(f"(\"{name}\", ({opt(lsl)}, {opt(usl)}), {sizes_of(sizes)}, {opt(given)}, {str(rounded).lower()}, {opt(target)}, {lit(l)}, {arr(r)}),")
print("];")
print("/// Weibull or lognormal, limits, ISO method; values.")
print("#[allow(clippy::type_complexity)]")
print("pub const NONNORMAL: &[(bool, Limits, bool, &[f64])] = &[")
for name, x, lsl, usl in NONNORMAL:
    for iso in (False, True):
        r = nonnormal(x, lsl, usl, name, iso)
        print(f"({str(name == 'weibull').lower()}, ({opt(lsl)}, {opt(usl)}), {str(iso).lower()}, {arr(r)}),")
print("];")
print("/// The unbiasing constant of the mean squared successive difference.")
print("pub const C4_SUCCESSIVE: &[(usize, f64)] = &[")
print(", ".join(f"({n}, {lit(c4_successive(n))})" for n in (2, 3, 5, 10, 25, 100, 1000)))
print("];")
print("/// d2, d3 and d4 for 2 to 25 values.")
print("pub const RANGE_CONSTANTS: &[(f64, f64, f64)] = &[")
print(", ".join("({}, {}, {})".format(*map(lit, range_constants(m))) for m in range(2, 26)))
print("];")
