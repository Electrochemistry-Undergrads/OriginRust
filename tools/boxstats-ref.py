"""Reference numbers for the ranges of box charts (T783): writes crates/calc/tests/fixtures/boxstats.rs.

The formulas are those of OriginLab's published description of the Box tab, written out here with numpy and scipy:
percentiles are numpy's `averaged_inverted_cdf` (Origin's measured quartile rule), the confidence intervals
`scipy.stats.t.interval`, the geometric quantities `scipy.stats.gmean`, `gstd`. Nothing here comes from Origin or Argos.

    python tools/boxstats-ref.py > crates/calc/tests/fixtures/boxstats.rs
"""

import numpy as np
from scipy import stats

SAMPLES = {
    # (75 - 1/2)/100-like positions, ties, an outlier beyond 1.5 and one beyond 3 interquartile ranges
    "ties and outliers": [12, 15, 15, 15, 17, 18, 18, 19, 21, 22, 22, 24, 25, 31.5, 36, 58],
    "two values": [3.5, 4.75],
    "shifted by a million": [1e6 + v for v in (0.125, 0.5, 0.75, 1.5, 2.25, 2.5, 4.0)],
    "negative and zero": [-8.5, -3, -1.25, 0, 0.5, 2, 2, 2.75, 9],
    "one hundred and thirty": [round(40 + 11 * float(stats.norm.ppf((i - 0.5) / 130)) + (i % 7) / 4, 3) for i in range(1, 131)],
}


def q(v, p):
    return float(np.quantile(v, p / 100, method="averaged_inverted_cdf"))


def ranges(v):
    v = np.sort(np.asarray(v, dtype=float))
    n, m, sd = len(v), v.mean(), v.std(ddof=1)
    se = stats.sem(v)
    q1, q3 = q(v, 25), q(v, 75)

    def outlier(k):
        inside = v[(v >= q1 - k * (q3 - q1)) & (v <= q3 + k * (q3 - q1))]
        return inside.min(), inside.max()

    rows = [
        ("Sd(1.0)", (m - sd, m + sd)),
        ("Sd(2.5)", (m - 2.5 * sd, m + 2.5 * sd)),
        ("Se(1.0)", (m - se, m + se)),
        ("Se(3.0)", (m - 3 * se, m + 3 * se)),
        ("Constant(1.5)", (m - 1.5, m + 1.5)),
        *((f"Percentiles({float(p)})", (q(v, p), q(v, 100 - p))) for p in (1, 5, 10, 25, 30, 37.5)),
        ("Percentiles(70.0)", (q(v, 30), q(v, 70))),
        ("Outlier(1.5)", outlier(1.5)),
        ("Outlier(3.0)", outlier(3)),
        ("MinMax", (v[0], v[-1])),
        *((f"Confidence({float(c)})", stats.t.interval(c / 100, n - 1, m, se)) for c in (90, 95, 99.9)),
    ]
    if v[0] > 0:
        gm, gsd = stats.gmean(v), stats.gstd(v)
        log_se = np.log(gsd) / np.sqrt(n)
        t = stats.t.ppf(0.975, n - 1)
        rows += [
            ("GeometricSd(1.0)", (gm / gsd, gm * gsd)),
            ("GeometricSd(2.0)", (gm / gsd**2, gm * gsd**2)),
            ("GeometricSe(1.0)", (gm / np.exp(log_se), gm * np.exp(log_se))),
            ("GeometricConfidence(95.0)", (gm * np.exp(-t * log_se), gm * np.exp(t * log_se))),
        ]
    return rows


def num(x):
    return repr(float(x))


print("// Made by tools/boxstats-ref.py with numpy and scipy; not from Origin.")
print("use argos_calc::boxstats::Spread::{self, *};")
print("use argos_calc::boxstats::Summary;")
print()
print("pub struct Case {")
print("    pub name: &'static str,")
print("    pub values: &'static [f64],")
print("    pub limits: &'static [(Spread, f64, f64)],")
print("    pub notch: (f64, f64),")
print("    pub summaries: &'static [(Summary, f64)],")
print("}")
print()
print("#[rustfmt::skip]")
print("pub const CASES: &[Case] = &[")
for name, values in SAMPLES.items():
    v = np.sort(np.asarray(values, dtype=float))
    half = 1.58 * (q(v, 75) - q(v, 25)) / np.sqrt(len(v))
    print("    Case {")
    print(f'        name: "{name}",')
    print(f"        values: &[{', '.join(num(x) for x in values)}],")
    print("        limits: &[")
    for spread, (a, b) in ranges(values):
        print(f"            ({spread}, {num(a)}, {num(b)}),")
    print("        ],")
    print(f"        notch: ({num(q(v, 50) - half)}, {num(q(v, 50) + half)}),")
    rows = [
        ("Mean", v.mean()),
        ("Count", len(v)),
        ("Median", np.median(v)),
        ("Min", v.min()),
        ("Max", v.max()),
        ("Sum", v.sum()),
        ("Sd", v.std(ddof=1)),
        ("Se", stats.sem(v)),
    ]
    if v[0] > 0:
        rows.append(("GeometricMean", stats.gmean(v)))
    print(f"        summaries: &[{', '.join(f'(Summary::{n}, {num(x)})' for n, x in rows)}],")
    print("    },")
print("];")
