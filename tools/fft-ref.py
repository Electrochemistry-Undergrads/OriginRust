"""Prints crates/calc/tests/fixtures/fft_reference.rs: FFT and inverse FFT of real and complex signals for
`argos_calc::fft` (T765), from mpmath (40 digits) with the window formulas of analysis-tools.md 15.

The transforms are the plain sums over the exact values of the doubles, so the references hold for data on a high
level too. The windows are checked against scipy.signal.windows while the file is written.

Usage (then cargo fmt): python3 tools/fft-ref.py > crates/calc/tests/fixtures/fft_reference.rs
None of these numbers come from Origin.
"""
import mpmath as mp
import numpy as np
from scipy.signal import windows

mp.mp.dps = 40
M = 2 ** 64


def uniforms(n, seed):
    st = seed
    out = []
    for _ in range(n):
        st = (st * 6364136223846793005 + 1442695040888963407) % M
        out.append(((st >> 11) + 0.5) / 2 ** 53)
    return out


def window(name, n):
    m = mp.mpf(n - 1)
    c = m / 2
    a = [2 * mp.pi * i / m for i in range(n)]
    w = {
        "Rectangle": lambda i: mp.mpf(1),
        "Welch": lambda i: 1 - ((i - c) / (mp.mpf(n + 1) / 2)) ** 2,
        "Triangular": lambda i: 1 - abs(i - c) / ((n + 1) // 2),
        "Bartlett": lambda i: 1 - abs(i - c) / c,
        "Hanning": lambda i: (1 - mp.cos(a[i])) / 2,
        "Hamming": lambda i: mp.mpf("0.54") - mp.mpf("0.46") * mp.cos(a[i]),
        "Blackman": lambda i: mp.mpf("0.42") - mp.cos(a[i]) / 2 + mp.mpf("0.08") * mp.cos(2 * a[i]),
    }[name]
    w = [w(i) for i in range(n)]
    scipy_name = {"Triangular": "triang", "Bartlett": "bartlett", "Hanning": "hann", "Hamming": "hamming",
                  "Blackman": "blackman"}.get(name)
    if scipy_name:
        assert np.allclose([float(v) for v in w], getattr(windows, scipy_name)(n), atol=1e-15), (name, n)
    return w


def factor(correction, w):
    n = len(w)
    return {"None": mp.mpf(1), "Amplitude": n / mp.fsum(w), "Power": mp.sqrt(n / mp.fsum(v * v for v in w))}[correction]


def dft(v, sign):
    n = len(v)
    return [mp.fsum(v[i] * mp.expjpi(sign * mp.mpf(2 * (i * k % n)) / n) for i in range(n)) for k in range(n)]


def fmt(v):
    v = [float(x) for x in v]
    return "&[" + ", ".join(repr(x + 0.0) if abs(x) > 1e-36 else "0.0" for x in v) + "]"


def main():
    print("// Printed by tools/fft-ref.py (mpmath, 40 digits); see there.")
    print("#![allow(clippy::approx_constant, clippy::excessive_precision, clippy::type_complexity)]")
    print("/// Signal (real, imaginary), window, correction, science, spectrum in FFT order (real, imaginary).")
    print("pub const FFT: &[(&[f64], &[f64], &str, &str, bool, &[f64], &[f64])] = &[")
    cases = [(7, "Triangular", "Amplitude", False, 1.0, 0.0), (8, "Triangular", "Power", True, 1.0, 0.0),
             (9, "Blackman", "Amplitude", False, 1e-12, 0.0), (6, "Hanning", "Power", False, 1e12, 0.0),
             (5, "Welch", "None", True, 1.0, 0.0), (8, "Rectangle", "Amplitude", False, 1.0, 1e6),
             (11, "Hamming", "Amplitude", True, 1.0, -1e6), (4, "Bartlett", "Power", False, 1.0, 0.0)]
    for seed, (n, win, corr, science, unit, level) in enumerate(cases, 1):
        u = uniforms(2 * n, seed)
        re = [float((round(4 * x - 2, 4) + level) * unit) for x in u[:n]]
        im = [float(round(4 * x - 2, 4) * unit) for x in u[n:]]
        w = window(win, n)
        f = factor(corr, w)
        x = dft([mp.mpc(a, b) * v * f for a, b, v in zip(re, im, w)], 1 if science else -1)
        print(f"    ({fmt(re)}, {fmt(im)}, \"{win}\", \"{corr}\", {str(science).lower()}, "
              f"{fmt([c.real for c in x])}, {fmt([c.imag for c in x])}),")
    print("];")
    print("/// Spectrum rows (real, imaginary), window applied to them, correction, signal (real, imaginary); no shift.")
    print("pub const IFFT: &[(&[f64], &[f64], &str, &str, &[f64], &[f64])] = &[")
    for seed, (n, win, corr) in enumerate([(6, "Hanning", "Amplitude"), (7, "Triangular", "Power")], 21):
        u = uniforms(2 * n, seed)
        re = [round(4 * x - 2, 4) for x in u[:n]]
        im = [round(4 * x - 2, 4) for x in u[n:]]
        w = window(win, n)
        f = factor(corr, w)
        x = [c / n for c in dft([mp.mpc(a, b) * v * f for a, b, v in zip(re, im, w)], 1)]
        print(f"    ({fmt(re)}, {fmt(im)}, \"{win}\", \"{corr}\", {fmt([c.real for c in x])}, "
              f"{fmt([c.imag for c in x])}),")
    print("];")


main()
