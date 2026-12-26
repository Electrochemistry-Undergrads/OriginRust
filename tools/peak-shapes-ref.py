"""Reference numbers of crates/fit/tests/it/peak_shapes.rs (T800): the maximum, widths, areas and moments of the 28
functions of Origin's Peak Analyzer, from the published formulas with mpmath. Run: python tools/peak-shapes-ref.py"""

from mpmath import mp, mpf, exp, log, sqrt, pi, erf, gamma, cos, sin, atan, tanh, quad, inf, findroot, diff, nan

mp.dps = 25
ln2 = log(2)


def voigt(x, xc, A, wG, wL):
    s = wG / sqrt(8 * ln2)
    g = wL / 2
    from mpmath import erfc, mpc, re

    z = mpc(x - xc, g) / (s * sqrt(2))
    return A * re(exp(-z * z) * erfc(-1j * z)) / (s * sqrt(2 * pi))


def psd(x, xc, A, wG, wL, mu):
    d = (x - xc) ** 2
    return A * (mu * 2 / pi * wL / (4 * d + wL**2) + (1 - mu) * sqrt(4 * ln2 / pi) / wG * exp(-4 * ln2 * d / wG**2))


def weibull(x, xc, A, w1, w2):
    e = (w2 - 1) / w2
    u = (x - xc) / w1 + e ** (1 / w2)
    return A * e ** (-e) * u ** (w2 - 1) * exp(e - u**w2) if u > 0 else mpf(0)


def fraser(x, xc, A, w, a3):
    v = 1 + 2 * a3 * (x - xc) / w
    return A * exp(-ln2 * (log(v) / a3) ** 2) if v > 0 else mpf(0)


def ecs(x, xc, A, w, a3, a4):
    z = (x - xc) / w
    return (
        A / (w * sqrt(2 * pi)) * exp(-z * z / 2)
        * (1 + a3 / 6 * z * (z**2 - 3) + a4 / 24 * (z**4 - 6 * z**3 + 3)
           + 10 * a3**2 / 720 * (z**6 - 15 * z**4 + 45 * z**2 - 15))
    )


def gcas(x, xc, A, w, a3, a4):
    z = (x - xc) / w
    return A / (w * sqrt(2 * pi)) * exp(-z * z / 2) * (1 + abs(a3 / 6 * (z**3 - 3 * z) + a4 / 24 * (z**4 - 6 * z**3 + 3)))


def cce(x, xc1, A, w, k2, xc2, B, k3, xc3):
    return A * (exp(-(x - xc1) ** 2 / (2 * w))
                + (1 - (1 - tanh(k2 * (x - xc2))) / 2) * B * exp(-k3 / 2 * (abs(x - xc3) + (x - xc3))))


def hvl(x, xc, A, w, d):
    return (A * w * exp(-((x - xc) ** 2) / w**2 / 2) / (d * sqrt(2 * pi) * xc)
            / (exp(1 - d * xc / w**2) + (1 + erf((x - xc) / w / sqrt(2))) / 2))


def doniach(x, xc, H, w, a):
    return H * cos(a * pi / 2 + (1 - a) * atan((x - xc) / w)) / (w**2 + (x - xc) ** 2) ** ((1 - a) / 2)


gmod = lambda x, A, xc, w, t0: A / t0 * exp((w / t0) ** 2 / 2 - (x - xc) / t0) * (erf(((x - xc) / w - w / t0) / sqrt(2)) + 1) / 2
invs = lambda x, xc, w, A, a, b, c: A / (1 + a * (2 * (x - xc) / w) ** 2 + b * (2 * (x - xc) / w) ** 4 + c * (2 * (x - xc) / w) ** 6)
glc = lambda x, xc, A, w, s: A / (1 + s * ((x - xc) / w) ** 2 * exp((1 - s) * ((x - xc) / w) ** 2 / 2))
pvii = lambda x, xc, A, w, m: (A * 2 * gamma(m) * sqrt(2 ** (1 / m) - 1) / (sqrt(pi) * w * gamma(m - mpf(1) / 2))
                               * (1 + 4 * (2 ** (1 / m) - 1) / w**2 * (x - xc) ** 2) ** (-m))

# name in Rust, function, parameters, first guess of the maximum, support and special points, highest moment
CASES = [
    ("Gauss", lambda x, xc, w, A: A / (w * sqrt(pi / 2)) * exp(-2 * ((x - xc) / w) ** 2), (5, 1.4, -3), 5, [-inf, 5, inf], 4),
    ("Lorentz", lambda x, xc, w, A: 2 * A / pi * w / (4 * (x - xc) ** 2 + w**2), (5, 1.4, 3), 5, [-inf, 5, inf], 0),
    ("Voigt", voigt, (5, 3, 1.2, 0.8), 5, [-inf, 5, inf], 0),
    ("Asym2Sig", lambda x, xc, A, a, b, c: A / (1 + exp(-(x - xc + a / 2) / b)) * (1 - 1 / (1 + exp(-(x - xc - a / 2) / c))),
     (5, 3, 1.5, 0.2, 0.5), 5, [-inf, 4, 5, 6, inf], 4),
    ("Bigaussian", lambda x, xc, H, a, b: H * exp(-(((x - xc) / (a if x < xc else b)) ** 2) / 2), (5, 3, 0.5, 0.9), 5, [-inf, 5, inf], 4),
    ("Bwf", lambda x, xc, H, w, q: H * (1 + (x - xc) / (q * w)) ** 2 / (1 + ((x - xc) / w) ** 2), (5, 3, 0.6, 5), 5.1, None, 0),
    ("Cce", cce, (5, 3, 0.3, 2, 6, 0.4, 1.5, 6.5), 5, [-inf, 3, 5, 6, 6.5, 9, inf], 4),
    ("ConsGaussian", lambda x, xc, A, a, b: A * exp(-0.5 * ((x - xc) / (a + b * xc)) ** 2) / sqrt(2 * pi) / (a + b * xc),
     (5, 3, 0.2, 0.1), 5, [-inf, 5, inf], 4),
    ("DoniachSunjic", doniach, (5, 3, 0.6, 0.1), 4.95, None, 0),
    ("Ecs", ecs, (5, 3, 0.7, 0.3, 0.2), 5, [-inf, 3, 5, 7, inf], 4),
    ("FraserSuzuki", fraser, (5, 3, 1.5, 0.35), 5, [5 - mpf(1.5) / 2 / mpf(0.35), 5, 7, inf], 4),
    ("GaussAmp", lambda x, xc, w, A: A * exp(-0.5 * ((x - xc) / w) ** 2), (5, 0.7, 3), 5, [-inf, 5, inf], 4),
    ("Gaussian", lambda x, xc, A, w: A / (w * sqrt(pi / (4 * ln2))) * exp(-4 * ln2 * (x - xc) ** 2 / w**2), (5, 3, 1.4), 5, [-inf, 5, inf], 4),
    ("GaussianLorenCross", glc, (5, 3, 0.8, 0.4), 5, [-inf, 5, inf], 4),
    ("GaussMod", gmod, (3, 5, 0.5, 0.8), 5.4, [-inf, 3, 5, 7, 10, inf], 4),
    ("Gcas", gcas, (5, 3, 0.7, 0.3, 0.2), 5, None, 4),
    ("Hvl", hvl, (5, 3, 0.8, 0.3), 5, [-inf, 3, 5, 7, inf], 4),
    ("InvsPoly", invs, (5, 1.5, 3, 0.5, 0.3, 0.2), 5, [-inf, 5, inf], 4),
    ("LogNormal", lambda x, xc, w, A: A / (sqrt(2 * pi) * w * x) * exp(-(log(x / xc) ** 2) / (2 * w**2)) if x > 0 else mpf(0),
     (5, 0.3, 3), 4.6, [0, 2, 5, 10, inf], 4),
    ("PearsonVII", pvii, (5, 3, 1.4, 4), 5, [-inf, 5, inf], 4),
    ("PsdVoigt1", lambda x, xc, A, w, mu: psd(x, xc, A, w, w, mu), (5, 3, 1.4, 0.3), 5, [-inf, 5, inf], 0),
    ("PsdVoigt2", psd, (5, 3, 1.2, 0.8, 0.4), 5, [-inf, 5, inf], 0),
    ("Pulse", lambda x, x0, A, a, P, b: A * (1 - exp(-(x - x0) / a)) ** P * exp(-(x - x0) / b) if x >= x0 else mpf(0),
     (4, 3, 0.5, 1.5, 0.9), 4.6, [4, 5, 7, inf], 4),
    ("SchulzFlory", lambda x, xc, w, A: A * exp((xc - x) / w) * (x / xc) ** (xc / w) if x > 0 else mpf(0), (5, 0.4, 3), 5, [0, 3, 5, 8, inf], 4),
    ("Weibull3", weibull, (5, 3, 1.5, 2.3), 5, None, 4),
]


def num(v):
    return "f64::NAN" if v != v else mp.nstr(v, 17, min_fixed=-30, max_fixed=30)


for name, raw, p, guess, points, top_moment in CASES:
    p = [mpf(str(v)) for v in p]
    f = lambda x: raw(mpf(x), *p)
    # The maximum: a root of the slope, or the corner of a function that has one there.
    peak = mpf(guess)
    if name not in ("Bigaussian",):
        peak = findroot(lambda x: diff(f, x), mpf(guess), tol=1e-15, verify=False)
    h = f(peak)

    def cross(level, side):
        step = mpf("0.01")
        while f(peak + side * step) / h > level:
            step *= mpf("1.02")
        a, b = peak + side * step / mpf("1.02"), peak + side * step
        for _ in range(80):
            m = (a + b) / 2
            a, b = (m, b) if f(m) / h > level else (a, m)
        return (a + b) / 2

    fwhm = cross(mpf("0.5"), 1) - cross(mpf("0.5"), -1)
    lo, hi = cross(mpf("0.1"), -1), cross(mpf("0.1"), 1)
    tenth = hi - lo
    if name == "Gcas":
        z = [findroot(lambda z: p[3] / 6 * (z**3 - 3 * z) + p[4] / 24 * (z**4 - 6 * z**3 + 3), s) for s in (-1.7, 0.2, 2.0)]
        cuts = sorted([p[0] + v * p[2] for v in z])
        points = [-inf, *cuts, inf]
    if name == "Weibull3":
        points = [p[0] - p[2] * ((p[3] - 1) / p[3]) ** (1 / p[3]), 5, 7, inf]
    clip = lambda a, b: [a, *[q for q in (points or [5]) if a < q < b], b]
    above = quad(f, clip(lo, hi)) - h / 10 * tenth
    inside = quad(f, clip(mpf(4), mpf(7)))
    m = [nan] * 5
    left = nan
    if points:
        m[0] = quad(f, points)
        left = quad(f, clip(points[0], peak + mpf("0.5")))
        if top_moment:
            m[1] = quad(lambda x: x * f(x), points) / m[0]
            for k in (2, 3, 4):
                m[k] = quad(lambda x: (x - m[1]) ** k * f(x), points) / m[0]
    if name == "Voigt":
        # The error function overflows far out; the area is the parameter.
        m[0], left = p[1], p[1] / 2 + quad(f, [peak, peak + mpf("0.5")])
    m = [mpf(0) if abs(v) < 1e-15 else v for v in m]
    print(f"    (PeakShape::{name}, &[{', '.join(num(v) for v in p)}], [{', '.join(num(v) for v in [peak, h, fwhm, tenth, *m, above, inside, left])}]),")
