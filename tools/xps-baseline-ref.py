"""References of crates/calc/tests/fixtures/xps_baseline.rs (T781): the Shirley and Tougaard baselines of
docs/spec/analysis-tools.md 11.9 on our own spectrum. The Shirley factor k is found by a root search over the
linear system B = k C (f - B), so the iteration of the Rust code is not repeated here.
Run: python tools/xps-baseline-ref.py (numpy, scipy)."""
import numpy as np
import scipy.integrate as si
import scipy.optimize as so

i = np.arange(41)
X = np.round(280 + i * 0.4 + 0.12 * np.sin(i), 3)


def gauss(x, c, s, h):
    return h * np.exp(-((x - c) ** 2) / 2 / s**2)


def step(x, c):
    return 1 / (1 + np.exp(-(x - c) / 0.6))


Y = 2.5 + gauss(X, 286, 0.8, 9) + gauss(X, 291, 1.0, 4) + 1.4 * step(X, 286) + 0.6 * step(X, 291)
Y = np.round(Y + 0.05 * np.sin(3 * i), 3)


def shirley(x, y, height):
    n = len(x)
    f = y - height
    c = np.zeros((n, n))  # running trapezoid integral as a matrix
    for a in range(1, n):
        c[a] = c[a - 1]
        h = (x[a] - x[a - 1]) / 2
        c[a, a - 1] += h
        c[a, a] += h

    def solve(k):
        return np.linalg.solve(np.eye(n) + k * c, k * c @ f)

    top = 8 * abs(f[-1]) / abs((c @ f)[-1])
    k = so.brentq(lambda k: solve(k)[-1] - f[-1], 1e-9, top, xtol=1e-15, rtol=1e-14)
    return solve(k), k


def tougaard(x, y, height, k=None):
    f = y - height
    b = []
    for a in range(len(x)):
        s = x[a] - x[: a + 1]
        b.append(si.trapezoid(f[: a + 1] * s / (1643 + s**2) ** 2, x[: a + 1]))
    b = np.array(b)
    k = f[-1] / b[-1] if k is None else k
    return k * b, k


def out(name, v):
    print(f"pub const {name}: &[f64] = &[{', '.join(repr(float(q)) for q in v)}];")


out("X", X)
out("Y", Y)
for name, (b, k) in [
    ("SHIRLEY", shirley(X, Y, Y[0])),
    ("SHIRLEY_H22", shirley(X, Y, 2.2)),
    ("SHIRLEY_ROWS", shirley(X[5:35], Y[5:35], Y[5])),
    ("TOUGAARD", tougaard(X, Y, Y[0])),
    ("TOUGAARD_2866", tougaard(X, Y, Y[0], 2866.0)),
]:
    out(name, b)
    print("// k =", repr(float(k)))
for end in (60, 35):
    g = lambda s: np.exp(-((s - 20) ** 2) / 8) * (end - s) / (1643 + (end - s) ** 2) ** 2
    print("// quad to", end, repr(si.quad(g, 0, end, points=[20], epsabs=0, epsrel=1e-12)[0]))
