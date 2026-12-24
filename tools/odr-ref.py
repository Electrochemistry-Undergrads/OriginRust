"""Prints crates/fit/tests/fixtures/odr_reference.rs: nonlinear fits with errors in x and y (T764) for
`argos_fit::odr::fit_odr`, from scipy.odr (ODRPACK) and scipy.optimize.least_squares.

Independent of Argos's elimination of the shifts: ODRPACK iterates over the parameters and one shift per point
together, and its `sd_beta` come from the full Jacobian. Every minimum is confirmed by least_squares over the same
long vector (parameters and shifts), which must find the same sum of squares to 1e-9 and the same parameters.

Usage: python3 tools/odr-ref.py > crates/fit/tests/fixtures/odr_reference.rs
None of these numbers come from Origin.
"""
import math
import warnings

import numpy as np

warnings.filterwarnings("ignore")
from scipy import odr, optimize

M = 2 ** 64


def normals(n, seed):
    st = seed
    out = []
    while len(out) < n:
        u = []
        for _ in range(2):
            st = (st * 6364136223846793005 + 1442695040888963407) % M
            u.append(((st >> 11) + 0.5) / 2 ** 53)
        out.append(math.sqrt(-2 * math.log(u[0])) * math.cos(2 * math.pi * u[1]))
    return np.array(out)


def line(b, x):
    return b[0] + b[1] * x


def decay(b, x):
    return b[0] + b[1] * np.exp(-x / b[2])


def peak(b, x):
    return b[0] + b[1] * np.exp(-0.5 * ((x - b[2]) / b[3]) ** 2)


def sigmoid(b, x):
    return b[1] + (b[0] - b[1]) / (1 + np.exp((x - b[2]) / b[3]))


def cubic(b, x):
    return b[0] + x * (b[1] + x * (b[2] + x * b[3]))


FORMULA = {
    line: ("a + b*x", ["a", "b"]),
    decay: ("y0 + A*exp(-x/t)", ["y0", "A", "t"]),
    peak: ("y0 + A*exp(-0.5*((x - xc)/w)^2)", ["y0", "A", "xc", "w"]),
    cubic: ("a + b*x + c*x^2 + d*x^3", ["a", "b", "c", "d"]),
    sigmoid: ("A2 + (A1 - A2)/(1 + exp((x - x0)/dx))", ["A1", "A2", "x0", "dx"]),
}


# Exact derivatives by the complex step: ODRPACK's own differences are too coarse for a peak at x = 45000.
def by_parameters(f):
    def jac(b, x):
        out = []
        for k in range(len(b)):
            h = 1e-30 * (abs(b[k]) or 1.0)
            c = np.array(b, complex)
            c[k] += 1j * h
            out.append(np.imag(f(c, x) * np.ones_like(x)) / h)
        return np.array(out)

    return jac


def by_x(f):
    return lambda b, x: np.imag(f(b, x + 1e-30j * np.ptp(x))) / (1e-30 * np.ptp(x))


def reference(f, x, y, sx, sy, start, fixed):
    free = [k for k in range(len(start)) if k not in fixed]
    p = np.array(start, float)
    for _ in range(20):
        data = odr.RealData(x, y, sx=np.where(sx > 0, sx, 1.0), sy=sy)
        run = odr.ODR(data, odr.Model(f, fjacb=by_parameters(f), fjacd=by_x(f)), beta0=p, ifixb=[int(k in free) for k in range(len(p))],
                      ifixx=(sx > 0).astype(int), maxit=5000, sstol=1e-15, partol=1e-15)
        run.set_job(deriv=3)
        r = run.run()
        done = np.allclose(r.beta, p, rtol=1e-13, atol=0)
        p = r.beta
        if done:
            break

    # The same minimum with another program, over parameters (in their own size) and shifts (in x errors).
    size = np.abs(p[free])

    def residuals(v):
        b = p.copy()
        b[free] = v[: len(free)] * size
        d = v[len(free):] * sx
        return np.r_[(f(b, x + d) - y) / sy, v[len(free):]]

    def jacobian(v):
        b = p.copy()
        b[free] = v[: len(free)] * size
        at = x + v[len(free):] * sx
        above = np.c_[(by_parameters(f)(b, at)[free] * size[:, None] / sy).T, np.diag(by_x(f)(b, at) * sx / sy)]
        return np.r_[above, np.c_[np.zeros((len(x), len(free))), np.eye(len(x))]]

    # Of several minima it may find another from shifts of 0: then it must stay at this one.
    for shifts in (np.zeros(len(x)), r.delta / np.where(sx > 0, sx, 1.0)):
        s = optimize.least_squares(residuals, np.r_[p[free] / size, shifts], jacobian, xtol=1e-15, ftol=1e-15, gtol=1e-15)
        if abs(2 * s.cost / r.sum_square - 1) < 1e-9:
            break
    assert abs(2 * s.cost / r.sum_square - 1) < 1e-9, (2 * s.cost, r.sum_square)
    dof = len(x) - len(free)
    # ODRPACK counts the fixed parameters out as well, but only the points with a shift: scale with our own degrees.
    sd = np.sqrt(np.diag(r.cov_beta) * r.sum_square / dof)
    assert np.all(np.abs(s.x[: len(free)] * size - p[free]) < 1e-5 * sd[free]), (s.x[: len(free)] * size, p)
    return p, [sd[k] if k in free else 0.0 for k in range(len(p))], r.sum_square


def cases():
    # Pearson's data with York's weights.
    x = np.array([0.0, 0.9, 1.8, 2.6, 3.3, 4.4, 5.2, 6.1, 6.5, 7.4])
    y = np.array([5.9, 5.4, 4.4, 4.6, 3.5, 3.7, 2.8, 2.8, 2.4, 1.5])
    wx = np.array([1000.0, 1000.0, 500.0, 800.0, 200.0, 80.0, 60.0, 20.0, 1.8, 1.0])
    wy = np.array([1.0, 1.8, 4.0, 8.0, 20.0, 20.0, 70.0, 70.0, 100.0, 500.0])
    yield "York's line", line, x, y, wx ** -0.5, wy ** -0.5, [5.0, -0.5], []

    def noisy(f, b, x0, ex, ey, seed):
        e = normals(2 * len(x0), seed)
        ex, ey = np.broadcast_to(ex, x0.shape), np.broadcast_to(ey, x0.shape)
        return x0 + ex * e[: len(x0)], f(b, x0) + ey * e[len(x0):], ex.copy(), ey.copy()

    g = np.linspace(0, 10, 21)
    yield "decay", decay, *noisy(decay, [1, 8, 1.5], g, 0.15, 0.1, 1), [1, 8, 1.5], []
    yield "decay, t fixed", decay, *noisy(decay, [1, 8, 1.5], g, 0.15, 0.1, 1), [1, 8, 1.4], [2]
    yield "peak, own errors", peak, *noisy(peak, [1, 9, 5, 0.8], g, 0.05 + 0.01 * g, 0.1 + 0.02 * g, 2), [1, 9, 5, 0.8], []
    yield "steep sigmoid", sigmoid, *noisy(sigmoid, [0, 10, 5, 0.12], np.linspace(3, 7, 25), 0.1, 0.05, 3), [0, 10, 5, 0.12], []
    x, y, sx, sy = noisy(decay, [2, 5, 3], g, 0.2, 0.1, 4)
    sx[::3] = 0
    yield "x errors of 0 at some points", decay, x, y, sx, sy, [2, 5, 3], []
    x, y, sx, sy = noisy(peak, [1, 9, 5, 1.2], g, 0.05, 0.2, 5)
    yield "peak at x = 45000", peak, x + 45000, y, sx, sy, [1, 9, 45005, 1.2], []
    x, y, sx, sy = noisy(sigmoid, [0, 10, 5, 0.6], g, 0.1, 0.05, 6)
    yield "tiny x, huge y", sigmoid, x * 1e-9, y * 1e8, sx * 1e-9, sy * 1e8, [0.1e8, 10e8, 5e-9, 0.6e-9], []
    # Large x errors: points that look at the whole curve at once end in another minimum (10.483).
    yield "cubic with several minima", cubic, *noisy(cubic, [1, -2, 0.3, 0.4], np.linspace(-4, 4, 25), 0.6, 0.1, 144), [1, -2, 0.3, 0.4], []


def numbers(v):
    return "&[" + ", ".join(repr(float(q)) for q in v) + "]"


print("""//! Made by `tools/odr-ref.py` from scipy.odr (ODRPACK) and scipy.optimize.least_squares; do not edit by hand.

pub struct Case {
    pub name: &'static str,
    pub formula: &'static str,
    pub params: &'static [&'static str],
    pub x: &'static [f64],
    pub y: &'static [f64],
    pub sx: &'static [f64],
    pub sy: &'static [f64],
    pub start: &'static [f64],
    pub fixed: &'static [usize],
    pub beta: &'static [f64],
    /// Scaled by the reduced chi-square; 0 for a fixed parameter.
    pub sd: &'static [f64],
    pub sum_square: f64,
}

#[rustfmt::skip]
pub const CASES: &[Case] = &[""")
for name, f, x, y, sx, sy, start, fixed in cases():
    beta, sd, ss = reference(f, x, y, sx, sy, start, fixed)
    formula, params = FORMULA[f]
    print("    Case {")
    print(f'        name: "{name}",')
    print(f'        formula: "{formula}",')
    print("        params: &[" + ", ".join(f'"{p}"' for p in params) + "],")
    for key, v in [("x", x), ("y", y), ("sx", sx), ("sy", sy), ("start", start)]:
        print(f"        {key}: {numbers(v)},")
    print(f"        fixed: &{fixed},")
    print(f"        beta: {numbers(beta)},")
    print(f"        sd: {numbers(sd)},")
    print(f"        sum_square: {ss!r},")
    print("    },")
print("];")
