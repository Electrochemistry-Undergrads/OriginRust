"""Sheaf's End Points Weighted anchors (T328): exact on smooth data and isolated outliers, approximate on noise."""
import math, numpy as np
A = 0.0011; STEP = 0.5; NMIN = 5
def anchors(x, y, endsize, smoothwin, method):
    y = np.asarray(y, float); n = len(y); m = endsize * n; L = math.floor(m); P = smoothwin * 2 * m
    W = max(1, math.floor(P)) | 1; h = W // 2
    r = np.full(n, np.nan)
    for k in range(h, n - h): r[k] = y[k] - y[k - h:k + h + 1].mean()
    w = math.ceil(P); b = w // 2; s = max(1, math.floor(P))
    le = L - 1 - b if w > 3 else L
    cand = list(range(s, le + 1)) + list(range(n - 1 - L + b, n - 1 - (math.floor(P) + 2) + 1))
    q = {j: np.abs(r[j:j + 3]).max() for j in cand if j + 3 <= n and not np.isnan(r[j:j + 3]).any()}
    R = y.max() - y.min(); T = A * R
    for _ in range(10000):
        out = {j for j, v in q.items() if v <= T}
        if len(out) >= NMIN or len(out) == len(q): return out
        T += STEP * A * R
    return out
