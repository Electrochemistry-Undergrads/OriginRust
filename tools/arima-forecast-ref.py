"""Reference forecast standard errors for crates/calc/src/arima.rs (T624): statsmodels 0.15 ARIMA filtered at FIXED
parameters (no estimation), so only the state-space forecast variance is compared.

Run: python3 tools/arima-forecast-ref.py (prints the numbers pasted into the calc test).
"""
import warnings

import numpy as np
from statsmodels.tsa.arima.model import ARIMA

warnings.filterwarnings("ignore")


def noise(n):
    return [((t * 7919 + 13) % 101) / 101.0 - 0.5 for t in range(n)]


e = noise(150)
arma, walk, sar = [], [], []
for t in range(120):
    prev_w = arma[t - 1] - 5.0 if t > 0 else 0.0
    prev_e = e[t - 1] if t > 0 else 0.0
    arma.append(5.0 + 0.6 * prev_w + e[t] + 0.3 * prev_e)
level, prev_e = 0.0, 0.0
for t in range(150):
    level += e[t] - 0.4 * prev_e
    prev_e = e[t]
    walk.append(level)
for t in range(120):
    v = 2.0 + e[t]
    if t >= 1:
        v += 0.5 * (sar[t - 1] - 2.0)
    if t >= 4:
        v += 0.3 * (sar[t - 4] - 2.0)
    sar.append(v)

cases = [
    # name, series, order, seasonal_order, trend, params (statsmodels order: const?, ar, ma, seasonal ar/ma, sigma2)
    ("arma21", arma, (2, 0, 1), (0, 0, 0, 0), "c", [5.0, 0.55, 0.05, 0.35, 0.09]),
    ("ima11", walk, (0, 1, 1), (0, 0, 0, 0), "n", [-0.4, 0.08]),
    ("arima212", walk, (2, 1, 2), (0, 0, 0, 0), "n", [0.3, -0.2, -0.5, 0.25, 0.08]),
    ("sar", sar, (1, 0, 0), (0, 1, 1, 4), "n", [0.5, -0.6, 0.09]),
    # Short series near a unit MA root: the state is not yet known, so the exact errors exceed the psi weights.
    ("short_ima", walk[:12], (0, 1, 1), (0, 0, 0, 0), "n", [-0.95, 0.08]),
    ("short_arma", arma[:10], (1, 0, 1), (0, 0, 0, 0), "c", [5.0, 0.5, -0.9, 0.09]),
]
for name, y, order, sorder, trend, params in cases:
    mod = ARIMA(np.asarray(y), order=order, seasonal_order=sorder, trend=trend)
    res = mod.filter(np.asarray(params))
    f = res.get_forecast(8)
    print(name, "se", ", ".join(f"{v:.15g}" for v in f.se_mean))
    print(name, "mean", ", ".join(f"{v:.15g}" for v in f.predicted_mean))
