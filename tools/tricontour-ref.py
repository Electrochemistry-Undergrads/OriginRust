"""Reference numbers for contours on triangles (T784): writes crates/calc/tests/fixtures/tricontour.rs.

The triangles come from scipy.spatial.Delaunay, the values between the points from scipy.interpolate.LinearNDInterpolator.
The crossing points follow the formula OriginLab publishes for the sides of a triangle; the areas below a level come from
the closed formula for a plane over a triangle; the areas inside an outline from shapely's
intersection of polygons. Nothing here comes from Origin or Argos.

    python tools/tricontour-ref.py > crates/calc/tests/fixtures/tricontour.rs
"""

import numpy as np
import shapely
from scipy.interpolate import LinearNDInterpolator
from scipy.spatial import Delaunay

rng = np.random.default_rng(784)


def case(name, n, sx, ox, sy, oy, f, levels):
    u, v = rng.random(n), rng.random(n)
    x = np.array([float(f"{a:.12g}") for a in ox + sx * u])
    y = np.array([float(f"{a:.12g}") for a in oy + sy * v])
    z = np.array([float(f"{a:.9g}") for a in f(u, v)])
    # Centred and scaled by one factor, which keeps the triangles.
    scale = max(np.ptp(x), np.ptp(y))
    p = np.column_stack([(x - x.min()) / scale, (y - y.min()) / scale])
    return name, x, y, z, p, scale, levels


CASES = [
    case("60 points", 60, 4, -2, 3, 0, lambda u, v: np.sin(5 * u) * np.cos(4 * v) + u, [-0.75, 0.0, 0.5, 1.0, 1.25]),
    case("a million away", 45, 0.5, 1e6, 0.25, -3e5, lambda u, v: 1e-6 * (u * u - v), [-5e-7, 0.0, 2.5e-7]),
    case("wide and low", 40, 1000, 0, 5, 20, lambda u, v: 300 + 40 * u * v - 9 * v, [294.0, 300.0, 310.0]),
]


def wide(n, ratio):
    """Many points whose range of X is `ratio` (a power of two) times that of Y: the number of triangles and a sum over
    them that depends on every corner. All coordinates are exact, so the test makes the same points."""
    i = np.arange(n, dtype=np.int64)
    p = np.column_stack([(i * i * 31 + i * 7919) % 100003, (i * i * 6151 + i * 977) % 100003 / ratio])
    tri = np.sort(Delaunay(p / 100003).simplices, axis=1)
    key = sum((int(a) * 1_000_003 + int(b)) * 1_000_003 + int(c) for a, b, c in tri) % 2**64
    return n, ratio, len(tri), key


WIDE = [wide(1000, 2**7), wide(1000, 2**10), wide(3000, 2**14), wide(200, 2**20)]


def below(c, z, level):
    """Area of the part of a triangle where the plane through its corners is below the level."""
    whole = abs(np.linalg.det(np.array([c[1] - c[0], c[2] - c[0]]))) / 2
    a, b, d = np.sort(z)
    if level <= a:
        return 0.0
    if level >= d:
        return whole
    if level <= b:
        return whole * (level - a) ** 2 / ((b - a) * (d - a))
    return whole * (1 - (d - level) ** 2 / ((d - a) * (d - b)))


def crossings(p, z, sides, level):
    out = []
    for i, j in sides:
        if (z[i] > level) != (z[j] > level):
            out.append(p[i] + (p[j] - p[i]) / (z[j] - z[i]) * (level - z[i]))
    return np.array(sorted(map(tuple, out))).reshape(-1, 2)


def rust(v):
    return "&[" + ", ".join(repr(float(a)) for a in v) + "]"


print("//! Written by `tools/tricontour-ref.py` (numpy, scipy, shapely). None of these numbers comes from Origin.\n")
print("""pub struct Case {
    pub name: &'static str,
    pub x: &'static [f64],
    pub y: &'static [f64],
    pub z: &'static [f64],
    pub triangles: &'static [[usize; 3]],
    /// X, Y and the value there; NaN outside the hull.
    pub places: &'static [[f64; 3]],
    pub levels: &'static [Level],
    pub outline: (&'static [f64], &'static [f64]),
}

/// Of one level: the number of sides it crosses, the sums of the X and of the Y of the crossings counted from the
/// lowest X and Y, the length of the lines, the area below it, and that area inside the outline.
pub struct Level {
    pub level: f64,
    pub crossings: usize,
    pub sums: [f64; 2],
    pub length: f64,
    pub below: f64,
    pub below_inside: f64,
}
""")
print("""/// Points, ratio of the ranges of X and Y, triangles, and a sum over the corners of the triangles.
pub const WIDE: &[(u64, f64, usize, u64)] = &[""")
for n, ratio, count, key in WIDE:
    print(f"    ({n}, {float(ratio)}, {count}, {key}),")
print("];\n")
print("#[rustfmt::skip]\npub const CASES: &[Case] = &[")
for name, x, y, z, p, scale, levels in CASES:
    tri = Delaunay(p).simplices
    tri = np.array(sorted(tuple(sorted(int(i) for i in t)) for t in tri))
    sides = sorted({(t[a], t[b]) for t in tri for a, b in ((0, 1), (0, 2), (1, 2))})
    places = rng.random((25, 2)) * (p.max(axis=0) * 1.1)
    real = np.array([[float(f"{a * scale + x.min():.12g}"), float(f"{b * scale + y.min():.12g}")] for a, b in places])
    values = LinearNDInterpolator(Delaunay(p), z)((real - [x.min(), y.min()]) / scale)
    # A star with ten corners, wider than the points on one side.
    turn = np.arange(10) * np.pi / 5
    r = np.where(np.arange(10) % 2, 0.2, 0.62)
    star = np.column_stack([0.5 + r * np.cos(turn), 0.5 + r * np.sin(turn)]) * p.max(axis=0)
    star = np.array([[float(f"{a * scale + x.min():.12g}"), float(f"{b * scale + y.min():.12g}")] for a, b in star])
    inside = shapely.Polygon((star - [x.min(), y.min()]) / scale)
    print(f'    Case {{ name: "{name}", x: {rust(x)}, y: {rust(y)}, z: {rust(z)},')
    print("        triangles: &[" + ", ".join(f"[{a}, {b}, {c}]" for a, b, c in tri) + "],")
    row = [f"[{float(a)!r}, {float(b)!r}, {'f64::NAN' if np.isnan(v) else repr(float(v))}]" for (a, b), v in zip(real, values)]
    print("        places: &[" + ", ".join(row) + "],")
    print("        levels: &[")
    for level in levels:
        at = crossings(p, z, sides, level)
        length = area = part = 0.0
        for t in tri:
            c, zc = p[t], z[t]
            area += below(c, zc, level)
            ends = crossings(c, zc, [(0, 1), (0, 2), (1, 2)], level)
            if len(ends):
                length += np.hypot(*(ends[1] - ends[0]))
            # The corners below the level and the crossings are the corners of a convex polygon.
            corners = [tuple(q) for q, v in zip(c, zc) if v <= level] + [tuple(q) for q in ends]
            if len(corners) > 2:
                part += shapely.MultiPoint(corners).convex_hull.intersection(inside).area
        sums = at.sum(axis=0) * scale
        print(
            f"            Level {{ level: {level!r}, crossings: {len(at)}, sums: [{float(sums[0])!r}, {float(sums[1])!r}], "
            f"length: {float(length * scale)!r}, below: {float(area * scale**2)!r}, below_inside: {float(part * scale**2)!r} }},"
        )
    print("        ],")
    print(f"        outline: ({rust(star[:, 0])}, {rust(star[:, 1])}) }},")
print("];")
