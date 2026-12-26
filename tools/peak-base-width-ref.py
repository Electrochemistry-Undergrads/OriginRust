"""Base widths of GaussMod peaks with a very sharp rise, for crates/fit/tests/it/peak_shapes.rs (T800): the distance between
the feet of the tangents at the two inflection points, with mpmath. Prints w, t0 and the width for area 3."""

from mpmath import erf, exp, mp, mpf, nstr, pi, sqrt

mp.dps = 60


def root(f, a, b):
    """The zero of f between a (f > 0) and b (f < 0)."""
    for _ in range(200):
        m = (a + b) / 2
        a, b = (m, b) if f(m) > 0 else (a, m)
    return (a + b) / 2


for w, t0 in (("2e-5", "2"), ("0.0006", "2"), ("0.0067", "2")):
    w, t0, area = mpf(w), mpf(t0), mpf(3)
    f = lambda x: area / t0 * exp((w / t0) ** 2 / 2 - x / t0) * (erf((x / w - w / t0) / sqrt(2)) + 1) / 2
    normal = lambda x: exp(-((x / w) ** 2) / 2) / (w * sqrt(2 * pi))
    slope = lambda x: (area * normal(x) - f(x)) / t0
    bend = lambda x: (-area * normal(x) * x / w**2 - slope(x)) / t0
    top = root(slope, w, 30 * w)
    rise = root(bend, -3 * w, 3 * w)
    fall = root(lambda x: -bend(x), top, top + 30 * w)
    foot = lambda x: x - f(x) / slope(x)
    print(nstr(w, 5), nstr(t0, 5), nstr(foot(fall) - foot(rise), 17))

# GCAS has corners, where its slope jumps; here the steepest point of the right side is one: the slope before it.
a3, a4 = mpf("0.1"), mpf("0.6")
part = lambda z: a3 / 6 * (z**3 - 3 * z) + a4 / 24 * (z**4 - 6 * z**3 + 3)
dpart = lambda z: a3 / 6 * (3 * z**2 - 3) + a4 / 24 * (4 * z**3 - 18 * z**2)
sign = lambda v: 1 if v >= 0 else -1
g = lambda z: exp(-(z**2) / 2) * (1 + abs(part(z)))
dg = lambda z: exp(-(z**2) / 2) * (sign(part(z)) * dpart(z) - z * (1 + abs(part(z))))


def scan(a, b, key):
    """The place of the largest key between a and b: a grid, refined."""
    for _ in range(12):
        h = (b - a) / 400
        best = max((a + k * h for k in range(401)), key=key)
        a, b = best - h, best + h
    return (a + b) / 2


top = scan(mpf(-3), mpf(3), g)
feet = []
for side in (-1, 1):
    end = root(lambda z: g(top + side * z) - g(top) / 20, mpf(0), mpf(6))
    at = scan(mpf("1e-6"), end, lambda z: -side * dg(top + side * z))
    z = top + side * at
    steep = max(-side * dg(z + mpf(k) * mpf("1e-24")) for k in (-1, 1))
    feet.append(at + g(z) / steep)
    print("GCAS side", side, "top", nstr(top, 8), "steepest", nstr(z, 12), "corner term", nstr(part(z), 3))
print("GCAS", nstr(sum(feet), 17))
