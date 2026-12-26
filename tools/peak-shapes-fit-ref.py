"""Reference of an_exponentially_modified_gauss_fit_matches_scipy in crates/fit/tests/it/peak_shapes.rs (T800).
Run: python tools/peak-shapes-fit-ref.py"""

import numpy as np
from scipy.optimize import curve_fit
from scipy.special import erfc


def emg(x, a, xc, w, t):
    return a / (2 * t) * np.exp(0.5 * (w / t) ** 2 - (x - xc) / t) * erfc((w / t - (x - xc) / w) / np.sqrt(2))


def model(x, y0, m, *p):
    return y0 + m * x + emg(x, *p[:4]) + emg(x, *p[4:])


i = np.arange(300)
x = i * 0.05
truth = [0.5, 0.02, 5, 6, 0.5, 0.8, 3, 9, 0.6, 0.5]
y = model(x, *truth) + 0.01 * np.sin(37.0 * i) + 0.007 * np.cos(91.0 * i)
p, cov = curve_fit(model, x, y, truth, xtol=1e-15, ftol=1e-15, gtol=1e-15, method="lm", maxfev=100000)
for name, v, e in zip(["y0", "m", "A1", "xc1", "w1", "t0__1", "A2", "xc2", "w2", "t0__2"], p, np.sqrt(np.diag(cov))):
    print(f'    ("{name}", {float(v)!r}, {float(e)!r}),')
