"""Reference values for the distribution and special functions of T786 (crates/expr/tests/it/dist_reference.rs).

Usage: python tools/expr-dist-ref.py [cases per function] [seed] [first letters of names] > crates/expr/tests/fixtures/dist_reference.tsv

Each line is a formula and its value, `nan` for a missing one. The values come from mpmath with 40 digits, from the
definitions (integrals, sums, incomplete beta and gamma functions), except the studentized range, which is scipy's.
Inverses are roots of the same definitions.
"""

import math
import random
import sys

import mpmath as mp
import scipy.stats as st

mp.mp.dps = 40
CASES = int(sys.argv[1]) if len(sys.argv) > 1 else 12
SEED = int(sys.argv[2]) if len(sys.argv) > 2 else 786
ONLY = tuple(sys.argv[3].split(",")) if len(sys.argv) > 3 else ("",)
inf = mp.inf
mpf = mp.mpf


def out(name, args, value):
    try:
        v = float(value.real if isinstance(value, mp.mpc) else value)
    except OverflowError:
        v = math.inf
    if abs(v) < 1e-300 and v != 0:
        return  # the last digits of such small numbers are lost in any double
    text = ", ".join(repr(a) for a in args)
    print(f"{name}({text})\t{'nan' if math.isnan(v) or math.isinf(v) else repr(v)}", flush=True)


def case(name):
    """Runs the decorated function CASES times, each time with its own seed."""

    def run(f):
        if name.startswith(ONLY):
            for i in range(CASES):
                random.seed(f"{SEED} {name} {i}")
                f(name)
        return f

    return run


def size(low, high, digits=None):
    """A positive number, evenly spread on a log scale, with a few digits as people type them or with all."""
    x = 10 ** random.uniform(low, high)
    return float(f"{x:.{digits or random.choice([1, 2, 3, 17])}g}")


def real(low=-1.5, high=1.0):
    return random.choice([-1, 1]) * size(low, high)


def unit():
    """A number between 0 and 1, often next to one of the ends."""
    kind = random.random()
    if kind < 0.6:
        return float(f"{random.uniform(0.001, 0.999):.{random.choice([2, 4, 17])}g}") or 0.5
    return size(-12, -1) if kind < 0.8 else 1 - size(-9, -1)


def tails(name, args, lower, upper, both=None, middle=None, zero=False):
    """The function without a tail, and with every code."""
    if random.random() < 0.3:
        out(name, args, lower())
    codes = [1, 2] + ([3, 4] if both else []) + ([0] if zero else [])
    code = random.choice(codes)
    value = {1: upper, 2: lower, 3: both, 4: middle, 0: lambda: 2 * min(lower(), upper())}[code]()
    out(name, args + [code], value)


# --- cumulative probabilities ---------------------------------------------------------------------------------
def ncdf(z):
    return mp.erfc(-z / mp.sqrt(2)) / 2


def beta_lower(a, b, x):
    return mp.betainc(a, b, 0, x, regularized=True)


def beta_upper(a, b, x):
    return mp.betainc(b, a, 0, 1 - mpf(x), regularized=True)


def gamma_lower(a, x):
    # The series of positive terms; mpmath's own subtracts from 1 in some ranges.
    a, x = mpf(a), mpf(x)
    if x == 0:
        return mpf(0)
    if x < a + 40 * mp.sqrt(a) + 60:
        s = t = 1 / a
        k = a
        while abs(t) > abs(s) * mpf(10) ** -38:
            k += 1
            t *= x / k
            s += t
        return s * mp.exp(a * mp.log(x) - x - mp.loggamma(a))
    return 1 - mp.gammainc(a, x, inf, regularized=True)


def gamma_upper(a, x):
    mp.mp.dps = 60
    v = mp.gammainc(mpf(a), mpf(x), inf, regularized=True)
    mp.mp.dps = 40
    return +v


def shape():
    return size(-1, 3.3) if random.random() < 0.85 else size(-3, -1)


@case("normcdf")
def _(n):
    x = real(-2, 1.5)
    z = mpf(x)
    tails(n, [x], lambda: ncdf(z), lambda: ncdf(-z), lambda: 2 * ncdf(-abs(z)), lambda: mp.erf(abs(z) / mp.sqrt(2)))


@case("cumul_normal")
def _(n):
    x = real(-2, 1.5)
    out(n, [x], ncdf(mpf(x)))
    out(n + "_complem", [x], ncdf(-mpf(x)))


@case("logncdf")
def _(n):
    x, m, s = size(-3, 3), real(-1, 0.7), size(-1, 1)
    z = (mp.log(mpf(x)) - mpf(m)) / mpf(s)
    tails(n, [x, m, s], lambda: ncdf(z), lambda: ncdf(-z), lambda: 2 * ncdf(-abs(z)), lambda: mp.erf(abs(z) / mp.sqrt(2)))


@case("tcdf")
def _(n):
    t, df = real(-2, 1.7), random.choice([1.0, 2.0, 30.0, 1 + size(-2, 1), size(0, 4)])
    x = mpf(df) / (mpf(df) + mpf(t) ** 2)
    both = lambda: beta_lower(mpf(df) / 2, mpf(1) / 2, x)
    middle = lambda: beta_lower(mpf(1) / 2, mpf(df) / 2, 1 - x)
    small, large = lambda: both() / 2, lambda: 1 - both() / 2
    tails(n, [t, df], small if t < 0 else large, large if t < 0 else small, both, middle)


@case("fcdf")
def _(n):
    f, a, b = size(-2, 2), shape(), shape()
    x = mpf(a) * mpf(f) / (mpf(a) * mpf(f) + mpf(b))
    tails(n, [f, a, b], lambda: beta_lower(mpf(a) / 2, mpf(b) / 2, x), lambda: beta_upper(mpf(a) / 2, mpf(b) / 2, x))


@case("incf")
def _(n):
    f, a, b = size(-2, 1), float(random.randint(1, 40)), float(random.randint(1, 40))
    x = mpf(a) * mpf(f) / (mpf(a) * mpf(f) + mpf(b))
    out(n, [f, a, b], beta_upper(mpf(a) / 2, mpf(b) / 2, x))


@case("betacdf")
def _(n):
    x, a, b = unit(), shape(), shape()
    tails(n, [x, a, b], lambda: beta_lower(mpf(a), mpf(b), mpf(x)), lambda: beta_upper(mpf(a), mpf(b), mpf(x)))


@case("chi2cdf")
def _(n):
    df = shape()
    x = df * size(-1, 0.7)
    tails(n, [x, df], lambda: gamma_lower(mpf(df) / 2, mpf(x) / 2), lambda: gamma_upper(mpf(df) / 2, mpf(x) / 2))


@case("gamcdf")
def _(n):
    a, b = shape(), size(-2, 2)
    x = a * b * size(-1, 0.7)
    tails(n, [x, a, b], lambda: gamma_lower(a, mpf(x) / mpf(b)), lambda: gamma_upper(a, mpf(x) / mpf(b)))


@case("incgamma")
def _(n):
    a = shape()
    x = a * size(-1, 0.7)
    out(n, [a, x], gamma_lower(a, x))


@case("poisscdf")
def _(n):
    l = size(-2, 3.5)
    k = max(0, int(l + random.gauss(0, 4) * math.sqrt(l) + random.choice([0, 3])))
    out(n, [k, l], mp.fsum(mp.exp(-mpf(l) + i * mp.log(mpf(l)) - mp.loggamma(i + 1)) for i in range(k + 1)))
    out("poisspdf", [k, l], mp.exp(-mpf(l) + k * mp.log(mpf(l)) - mp.loggamma(k + 1)))


@case("binocdf")
def _(n):
    t, p = random.choice([1, 5, 30, 400, 3000]), unit()
    k = min(t, max(0, int(t * p + random.gauss(0, 4) * math.sqrt(t * p * (1 - p)) + random.choice([0, 1]))))
    pmf = lambda i: mp.binomial(t, i) * mpf(p) ** i * (1 - mpf(p)) ** (t - i)
    out(n, [k, t, p], mp.fsum(pmf(i) for i in range(k + 1)))
    out("binopdf", [k, t, p], pmf(k))


@case("hygecdf")
def _(n):
    t = random.choice([10, 60, 500, 5000])
    m, l = random.randint(0, t), random.randint(0, t)
    sd = math.sqrt(m * l * (t - m) * (t - l) / t**3)
    k = min(m, l, max(0, m + l - t, int(m * l / t + random.gauss(0, 3) * sd)))
    ways = sum(math.comb(m, i) * math.comb(t - m, l - i) for i in range(max(0, m + l - t), k + 1))
    out(n, [k, m, t, l], mpf(ways) / math.comb(t, l))


@case("expcdf")
def _(n):
    x, l = real(-3, 2), size(-1, 1)
    h = max(mpf(0), mpf(x) * mpf(l))
    tails(n, [x, l], lambda: -mp.expm1(-h), lambda: mp.exp(-h), zero=True)


@case("raylcdf")
def _(n):
    x, b = real(-3, 1), size(-1, 1)
    h = (mpf(x) / mpf(b)) ** 2 / 2 if x > 0 else mpf(0)
    tails(n, [x, b], lambda: -mp.expm1(-h), lambda: mp.exp(-h), zero=True)


@case("logisticcdf")
def _(n):
    x, m, s = real(-1, 2), real(-1, 1), size(-1, 1)
    z = (mpf(x) - mpf(m)) / mpf(s)
    tails(n, [x, m, s], lambda: 1 / (1 + mp.exp(-z)), lambda: 1 / (1 + mp.exp(z)), zero=True)


@case("sevcdf")
def _(n):
    x, m, s = real(-1, 1.3), real(-1, 1), size(-0.5, 1)
    z = (mpf(x) - mpf(m)) / mpf(s)
    tails(n, [x, m, s], lambda: -mp.expm1(-mp.exp(z)), lambda: mp.exp(-mp.exp(z)), zero=True)
    tails("levcdf", [x, m, s], lambda: mp.exp(-mp.exp(-z)), lambda: -mp.expm1(-mp.exp(-z)), zero=True)


@case("wblcdf")
def _(n):
    a, b = size(-1, 1), size(-0.7, 1)
    x = a * size(-2, 0.5)
    out(n, [x, a, b], -mp.expm1(-((mpf(x) / mpf(a)) ** mpf(b))))


def folded(x, m, s):
    x, m, s = mpf(x), mpf(m), mpf(s)
    if x <= 0:
        return mpf(0)
    return (mp.erf((x + m) / s / mp.sqrt(2)) + mp.erf((x - m) / s / mp.sqrt(2))) / 2


@case("foldnormcdf")
def _(n):
    x, m, s = size(-3, 1), real(-1, 1), size(-0.3, 1)
    mp.mp.dps = 120
    v = folded(x, m, s)
    mp.mp.dps = 40
    out(n, [x, m, s], v)


@case("ncchi2cdf")
def _(n):
    df, l = random.choice([0.0, size(-1, 2)]), size(-1, 2.8)
    x = (df + l) * size(-1, 0.4)
    h = mpf(l) / 2
    v = mp.nsum(lambda j: mp.exp(-h) * h**j / mp.factorial(j) * (1 if df + j == 0 else gamma_lower(mpf(df) / 2 + j, mpf(x) / 2)), [0, inf], method="d") if l < 1 else mp.fsum(
        mp.exp(-h + j * mp.log(h) - mp.loggamma(j + 1)) * (1 if df + j == 0 else gamma_lower(mpf(df) / 2 + j, mpf(x) / 2))
        for j in range(int(h + 14 * math.sqrt(h) + 60))
    )
    out(n, [x, df, l], v)


def positive_integral(f, points):
    """mpmath stops at an absolute error, so a small integral is done again relative to its first value."""
    rough = mp.quad(f, points)
    return rough * mp.quad(lambda t: f(t) / rough, points)


def mix(l, f):
    h = mpf(l) / 2
    return mp.fsum(mp.exp(-h) * h**j / mp.factorial(j) * f(j) for j in range(int(h + 14 * math.sqrt(h) + 60)))


@case("ncbetacdf")
def _(n):
    x, a, b, l = unit(), size(-1, 2), size(-1, 2), size(-1, 2)
    out(n, [x, a, b, l], mix(l, lambda j: beta_lower(mpf(a) + j, mpf(b), mpf(x))))


@case("ncfcdf")
def _(n):
    f, a, b, l = size(-1, 1.3), size(-0.3, 2), size(0, 2), size(-1, 2)
    x = mpf(a) * mpf(f) / (mpf(a) * mpf(f) + mpf(b))
    out(n, [f, a, b, l], mix(l, lambda j: beta_lower(mpf(a) / 2 + j, mpf(b) / 2, x)))


@case("nctcdf")
def _(n):
    t, df, d = real(-1, 1.3), size(0, 2.3), real(-1, 0.9)
    a = mpf(df) / 2
    # The logarithm of U = sqrt(chi-square / df) as the variable.
    f = lambda s: 2 * mp.exp(a * mp.log(a) - mp.loggamma(a) + 2 * a * s - a * mp.exp(2 * s)) * ncdf(mpf(t) * mp.exp(s) - mpf(d))
    mp.mp.dps = 25
    v = positive_integral(f, [mpf(k) / 10 for k in (-600, -300, -150, -80, -50)] + [mpf(k) / 10 for k in range(-36, 31)])
    mp.mp.dps = 40
    out(n, [t, df, d], v)


@case("bivarnormcdf")
def _(n):
    x, y = real(-1, 0.8), real(-1, 0.8)
    r = random.choice([-1, 1]) * random.choice([size(-2, -0.05), 1 - size(-6, -1), 0.5])
    rho = mpf(r)
    c = mp.sqrt((1 - rho) * (1 + rho))
    f = lambda z: mp.npdf(z) * ncdf((mpf(y) - rho * z) / c)
    mp.mp.dps = 25
    kink = mpf(y) / rho
    points = [-40, -20] + [mpf(x) - k for k in (12, 8, 5, 3, 2, 1, 0.5)]
    points += [kink + k * c / abs(rho) for k in (-30, -15, -8, -4, -2, 0, 2, 4, 8, 15, 30)]
    points = sorted({p for p in points if -40 <= p < x}) + [mpf(x)]
    v = positive_integral(f, points)
    mp.mp.dps = 40
    out(n, [x, y, r], v)


def landau(x, m, s):
    """Upper tail and density from Landau's integral of exp(-t ln t - l t) sin(pi t)."""
    z = (mpf(x) - mpf(m)) / mpf(s) - 2 / mp.pi * mp.log(mpf(s))
    l = mp.pi / 2 * z + mp.log(mp.pi / 2)
    # The end: t ln t + l t = 100.
    end = mpf(1)
    while end * mp.log(end) + l * end < 100:
        end *= mpf("1.3")
    while end * mp.log(end) + l * end > 200:
        end /= mpf("1.3")
    grid = [end * mpf(k) / 24 for k in range(25)]
    grid = [0, grid[1] / 100, grid[1] / 10] + grid[1:]
    weight = lambda t: mp.exp(-t * mp.log(t) - l * t) * mp.sin(mp.pi * t) if t else mpf(0)
    upper = mp.quad(lambda t: weight(t) / t if t else mp.pi, grid) / mp.pi
    return upper, mp.quad(weight, grid) / 2 / mpf(s)


@case("landaucdf")
def _(n):
    mp.mp.dps = 70
    m, s = real(-1, 1), size(-1, 1)
    x = m + s * random.choice([random.uniform(-1.5, 4), size(0, 3)])
    upper, pdf = landau(x, m, s)
    tails(n, [x, m, s], lambda: 1 - upper, lambda: upper)
    out("landaupdf", [x, m, s], pdf)
    mp.mp.dps = 40


@case("srangecdf")
def _(n):
    q, df, k = size(-0.3, 1.2), random.choice([1.0, 2.0, 5.0, 10.0, 60.0, 1000.0]), random.randint(2, 20)
    out(n, [q, df, k], st.studentized_range.cdf(q, k, df))


# --- densities ------------------------------------------------------------------------------------------------
@case("betapdf")
def _(n):
    x, a, b = unit(), shape(), shape()
    out(n, [x, a, b], mpf(x) ** (mpf(a) - 1) * (1 - mpf(x)) ** (mpf(b) - 1) / mp.beta(a, b))


@case("gampdf")
def _(n):
    a, b = shape(), size(-2, 2)
    x = a * b * size(-1, 0.5)
    out(n, [x, a, b], mp.exp((mpf(a) - 1) * mp.log(x) - mpf(x) / mpf(b) - mpf(a) * mp.log(b) - mp.loggamma(a)))


@case("wblpdf")
def _(n):
    a, b = size(-1, 1), size(-0.7, 1)
    x = a * size(-2, 0.5)
    z = mpf(x) / mpf(a)
    out(n, [x, a, b], mpf(b) / mpf(a) * z ** (mpf(b) - 1) * mp.exp(-(z ** mpf(b))))


@case("normpdf")
def _(n):
    x, m, s = real(-1, 1.2), real(-1, 1), size(-1, 1)
    z = (mpf(x) - mpf(m)) / mpf(s)
    s = mpf(s)
    args = [x, m, float(s)]
    out(n, args, mp.npdf(z) / s)
    out("cauchypdf", args, 1 / (mp.pi * s * (1 + z * z)))
    out("lappdf", args, mp.exp(-abs(z)) / (2 * s))
    out("logisticpdf", args, mp.exp(-z) / (s * (1 + mp.exp(-z)) ** 2))
    out("sevpdf", args, mp.exp(z - mp.exp(z)) / s)
    out("levpdf", args, mp.exp(-z - mp.exp(-z)) / s)
    y = abs(x)
    args[0] = y
    out("foldnormpdf", args, (mp.npdf((mpf(y) - mpf(m)) / s) + mp.npdf((mpf(y) + mpf(m)) / s)) / s)
    z = (mp.log(mpf(y)) - mpf(m)) / s
    out("lognpdf", args, mp.npdf(z) / (s * mpf(y)))
    out("loglogisticpdf", args, mp.exp(-z) / (s * mpf(y) * (1 + mp.exp(-z)) ** 2))
    out("exppdf", args[::2], s * mp.exp(-s * mpf(y)))
    out("raylpdf", args[::2], mpf(y) / s**2 * mp.exp(-((mpf(y) / s) ** 2) / 2))


# --- inverses -------------------------------------------------------------------------------------------------
def root(f, density, p, start):
    """The root of the lower tail f = p, by Newton's method from a good start, checked by the residual."""
    x, p = mpf(start), mpf(p)
    for _ in range(60):
        step = (f(x) - p) / density(x)
        x -= step
        if abs(step) < abs(x) * mpf(10) ** -25:
            return x
    raise ValueError("no root")


@case("norminv")
def _(n):
    p = unit()
    out(n, [p], -mp.sqrt(2) * mp.erfinv(1 - 2 * mpf(p)) if p > 1e-3 else root(ncdf, mp.npdf, p, st.norm.ppf(p)))
    m, s = real(-1, 1), size(-1, 1)
    z = root(ncdf, mp.npdf, p, st.norm.ppf(p))
    out("logninv", [p, m, s], mp.exp(mpf(m) + mpf(s) * z))
    out("sevinv", [p, m, s], mpf(m) + mpf(s) * mp.log(-mp.log1p(-mpf(p))))
    out("levinv", [p, m, s], mpf(m) - mpf(s) * mp.log(-mp.log(mpf(p))))
    out("logisticinv", [p, m, s], mpf(m) + mpf(s) * mp.log(mpf(p) / (1 - mpf(p))))
    out("expinv", [p, s], -mp.log1p(-mpf(p)) / mpf(s))
    out("raylinv", [p, s], mpf(s) * mp.sqrt(-2 * mp.log1p(-mpf(p))))
    out("wblinv", [p, s, abs(m)], mpf(s) * (-mp.log1p(-mpf(p))) ** (1 / mpf(abs(m))))


@case("gaminv")
def _(n):
    p, a, b = unit(), size(-0.5, 3), size(-1, 1)
    start = st.gamma.ppf(p, a)
    x = root(lambda x: gamma_lower(a, x), lambda x: mp.exp((mpf(a) - 1) * mp.log(x) - x - mp.loggamma(a)), p, start)
    out(n, [p, a, b], x * mpf(b))
    out("chi2inv", [p, 2 * a], 2 * x)


@case("betainv")
def _(n):
    p, a, b = unit(), size(-0.3, 2.5), size(-0.3, 2.5)
    density = lambda a, b: lambda x: x ** (mpf(a) - 1) * (1 - x) ** (mpf(b) - 1) / mp.beta(a, b)
    lower = p < 0.5
    x = root(lambda x: beta_lower(mpf(a), mpf(b), x), density(a, b), p, st.beta.ppf(p, a, b))
    out(n, [p, a, b], x)
    out("finv", [p, 2 * a, 2 * b], mpf(b) / mpf(a) * x / (1 - x))


@case("tinv")
def _(n):
    p, df = unit(), random.choice([1.0, 2.0, 30.0, size(0, 3)])
    if p == 0.5:
        return
    side = min(mpf(p), 1 - mpf(p))
    a = mpf(df) / 2
    cdf = lambda t: beta_lower(a, mpf(1) / 2, mpf(df) / (mpf(df) + t * t)) / 2
    density = lambda t: -mp.gamma(a + 0.5) / mp.gamma(a) / mp.sqrt(mp.pi * df) * (1 + t * t / mpf(df)) ** (-a - 0.5)
    t = root(cdf, density, side, -st.t.ppf(float(side), df))
    out(n, [p, df], -t if p < 0.5 else t)


@case("foldnorminv")
def _(n):
    p, m, s = unit(), real(-1, 1), size(-0.3, 0.7)
    start = s * st.foldnorm.ppf(p, abs(m) / s)
    mp.mp.dps = 60
    x = root(lambda x: folded(x, m, s), lambda x: (mp.npdf((x - m) / s) + mp.npdf((x + m) / s)) / s, p, start)
    mp.mp.dps = 40
    out(n, [p, m, s], x)


@case("srangeinv")
def _(n):
    p, df, k = random.choice([0.01, 0.1, 0.5, 0.9, 0.95, 0.99, 0.999]), random.choice([1.0, 3.0, 12.0, 60.0]), random.randint(2, 12)
    out(n, [p, df, k], st.studentized_range.ppf(p, k, df))


# --- special functions ----------------------------------------------------------------------------------------
@case("erfinv")
def _(n):
    y = random.choice([-1, 1]) * unit()
    x = mp.erfinv(mpf(y))
    out(random.choice([n, "inverf"]), [y], x)
    out("invprob", [y], mp.sqrt(2) * x)


@case("erfcinv")
def _(n):
    y = random.choice([unit(), 2 - unit()])
    mp.mp.dps = 60
    v = mp.erfinv(1 - mpf(y))
    mp.mp.dps = 40
    out(n, [y], v)


@case("erfcx")
def _(n):
    x = random.choice([size(-3, 9), real(-2, 1.4)])
    out(n, [x], mp.exp(mpf(x) ** 2) * mp.erfc(x) if x < 1000 else mp.quad(lambda t: mp.exp(-t - (t / (2 * mpf(x))) ** 2), [0, 5, 20, 100]) / mpf(x) / mp.sqrt(mp.pi))
    x = real(-6, 1.42)
    out("erfi", [x], mp.erfi(x))
    out("prob", [x], mp.erf(mpf(x) / mp.sqrt(2)))


@case("incbeta")
def _(n):
    x, a, b = unit(), size(-1, 2), size(-1, 2)
    out(n, [x, a, b], beta_lower(mpf(a), mpf(b), mpf(x)))


@case("log_gamma")
def _(n):
    x = size(-9, 9)
    out(random.choice([n, "gammaln"]), [x], mp.loggamma(mpf(x)))


@case("real_polygamma")
def _(n):
    x, k = random.choice([size(-4, 5), -size(-3, 2.5)]), random.randint(0, 6)
    if x == round(x) and x <= 0:
        return
    out(n, [x, k], mp.psi(k, mpf(x)))


@case("jn")
def _(n):
    x, k = random.choice([size(-3, 1.5), size(-1, 3)]), random.randint(0, 60) if random.random() < 0.6 else random.randint(0, 3)
    out(n, [x, k], mp.besselj(k, mpf(x)))
    out("yn", [x, k], mp.bessely(k, mpf(x)))
    out(random.choice(["y0", "bessel_y0"]), [x], mp.bessely(0, mpf(x)))
    out(random.choice(["y1", "bessel_y1"]), [x], mp.bessely(1, mpf(x)))


@case("bessel")
def _(n):
    x, v = random.choice([size(-3, 2.5), size(-1, 1.5)]), random.choice([real(-1, 1.5), random.randint(-9, 9) + 0.5])
    z = mpf(x)
    out("besselj", [v, x], mp.besselj(mpf(v), z))
    out("bessely", [v, x], mp.bessely(mpf(v), z))
    out("besseli", [v, x], mp.besseli(mpf(v), z))
    out("besselk", [v, x], mp.besselk(mpf(v), z))
    out("besseli", [v, x, 1], mp.besseli(mpf(v), z) * mp.exp(-z))
    out("besselk", [v, x, 1], mp.besselk(mpf(v), z) * mp.exp(z))


@case("bessel_i0")
def _(_n):
    x = random.choice([size(-3, 2.8), size(-1, 1.5)])
    z = mpf(x)
    for order in (0, 1):
        i, k = mp.besseli(order, z), mp.besselk(order, z)
        out(f"bessel_i{order}", [x], i)
        out(f"bessel_i{order}_scaled", [x], i * mp.exp(-z))
        out(f"bessel_k{order}", [x], k)
        out(f"bessel_k{order}_scaled", [x], k * mp.exp(z))
    v = random.choice([-3, -2, -1, 1, 2, 3])
    i, k = mp.besseli(mpf(v) / 4, z), mp.besselk(mpf(v) / 4, z)
    out("bessel_i_nu", [x, v], i)
    out("bessel_i_nu_scaled", [x, v], i * mp.exp(-z))
    out("bessel_k_nu", [x, v], k)
    out("bessel_k_nu_scaled", [x, v], k * mp.exp(z))


@case("airy")
def _(n):
    x = random.choice([real(-2, 1.5), real(-1, 0.7), -size(1, 2)])
    out("airy_ai", [x], mp.airyai(mpf(x)))
    out("airy_bi", [x], mp.airybi(mpf(x)))
    out("airy_ai_deriv", [x], mp.airyai(mpf(x), derivative=1))
    out("airy_bi_deriv", [x], mp.airybi(mpf(x), derivative=1))


@case("kelvin")
def _(n):
    x = random.choice([size(-2, 1.3), size(0, 2.8)])
    mp.mp.dps = 60
    z = mpf(x) * mp.expjpi(mpf(1) / 4)
    first, second = mp.besseli(0, z), mp.besselk(0, z)
    out("kelvin_ber", [x], first.real)
    out("kelvin_bei", [x], first.imag)
    out("kelvin_ker", [x], second.real)
    out("kelvin_kei", [x], second.imag)
    mp.mp.dps = 40


@case("sin_integral")
def _(n):
    x = random.choice([size(-3, 1), size(-1, 5)])
    sign = random.choice([-1, 1])
    out(n, [sign * x], mp.si(mpf(x)) * sign)
    out("cos_integral", [x], mp.ci(mpf(x)))
    out("exp_integral", [x], mp.e1(mpf(x)))


@case("fresnel_c")
def _(n):
    x = random.choice([size(-3, 0.5), size(-1, 3)])
    out(n, [x], mp.fresnelc(mpf(x)))
    out("fresnel_s", [-x], -mp.fresnels(mpf(x)))


@case("elliptic")
def _(n):
    x, y, z = (random.choice([0.0, size(-6, 6)]), size(-6, 6), size(-6, 6)) if random.random() < 0.5 else (size(-1, 1) for _ in "xyz")
    r = random.choice([1, 1, -1]) * size(-3, 3)
    c = random.choice([1, 1, -1]) * y
    out("elliptic_integral_rc", [x, c], mp.elliprc(mpf(x), mpf(c)))
    out("elliptic_integral_rf", [x, y, z], mp.elliprf(mpf(x), mpf(y), mpf(z)))
    out("elliptic_integral_rd", [x, y, z], mp.elliprd(mpf(x), mpf(y), mpf(z)))
    out("elliptic_integral_rj", [x, y, z, r], mp.elliprj(mpf(x), mpf(y), mpf(z), mpf(r)))


@case("jacobian_theta")
def _(n):
    k, x, q = random.randint(0, 4), real(-2, 0.5), random.choice([unit(), random.random()])
    v = mp.jtheta(k or 4, mp.pi * mpf(x), mpf(q)) if q < 0.9 else None
    if v is None:
        return
    out(n, [k, x, q], v)


@case("lambertW")
def _(n):
    x = random.choice([size(-9, 1), size(0, 300), -size(-9, -0.44)])
    if x > -math.exp(-1):
        out(n, [x], mp.lambertw(mpf(x)))
        if x < 0:
            out(n, [x, -1], mp.lambertw(mpf(x), -1))
    d = size(-14, 1)
    out(n, [d, 0, 1], mp.lambertw(mpf(d) - mp.exp(-1)))
    if d < 0.3678:
        out(n, [d, -1, 1], mp.lambertw(mpf(d) - mp.exp(-1), -1))
