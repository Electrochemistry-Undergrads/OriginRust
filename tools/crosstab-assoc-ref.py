"""Reference numbers for crates/calc/tests/it/crosstab_association_reference.rs (mpmath, scipy, statsmodels; not Origin).

Values from the definitions with 40 digits. Two standard errors of each measure:
- "se": the closed formula of OriginLab's algorithm page of the cross tabulation (for gamma, tau-b, Somers' D and the
  uncertainty coefficient the error under independence). For the symmetric uncertainty coefficient the page has a 1/N
  where the other two and the mathematics have N; N is used here.
- "ase": the delta method by numeric differentiation: a measure g does not change when all counts are multiplied by one
  number, so its variance is sum f (dg/df)^2.
Lambda has no derivative where a largest count or total is tied: its errors are NaN there.
scipy.stats.somersd and contingency.association are compared on the way. Tarone's statistic is statsmodels'
StratifiedTable.test_equal_odds(adjust=True). usage: python crosstab-assoc-ref.py > fixtures/crosstab_association.rs"""
import numpy as np
from mpmath import mp, mpf
from scipy.stats import contingency, somersd
from statsmodels.stats.contingency_tables import StratifiedTable

mp.dps = 40
FEMALE = [[25, 5, 12], [10, 7, 6], [4, 21, 11]]
MALE = [[9, 11, 9], [16, 16, 11], [7, 16, 11]]
TABLES = {
    'tutorial, first layer': FEMALE,
    'tutorial, second layer': MALE,
    'tutorial, total': (np.array(FEMALE) + MALE).tolist(),
    '2 x 3': [[12, 5, 2], [3, 9, 8]],
    '2 x 2': [[21, 5], [10, 15]],
    '2 x 2 falling': [[3, 17], [11, 4]],
    'zero cells': [[6, 0, 1], [2, 7, 0], [0, 3, 9], [1, 1, 4]],
    'large counts': [[812345, 401234, 90123], [300123, 700456, 523456]],
    'falling': [[1, 2, 14], [3, 11, 4], [17, 5, 2]],
    'nearly independent': [[100000, 200001, 300000], [200000, 400000, 600001]],
}
STRATA = [[[12, 5], [3, 9]], [[7, 8], [6, 10]], [[4, 11], [9, 5]]]


def parts(f):
    f = [[mpf(x) for x in row] for row in f]
    rows, cols = range(len(f)), range(len(f[0]))
    r = [sum(x) for x in f]
    c = [sum(f[i][j] for i in rows) for j in cols]
    corner = lambda i, j, sign: sum(f[h][k] for h in rows for k in cols if (h - i) * (k - j) * sign > 0)
    net = [[corner(i, j, 1) - corner(i, j, -1) for j in cols] for i in rows]
    p = sum(f[i][j] * corner(i, j, 1) for i in rows for j in cols)
    q = sum(f[i][j] * corner(i, j, -1) for i in rows for j in cols)
    return f, r, c, sum(r), net, p, q


def entropies(f, r, c, n):
    h = lambda v: -sum(x / n * mp.log(x / n) for x in v if x > 0)
    return h(r), h(c), h([x for row in f for x in row])


def measures(table):
    f, r, c, n, _, p, q = parts(table)
    s, m = p - q, min(len(r), len(c))
    dr, dc = n * n - sum(x * x for x in r), n * n - sum(x * x for x in c)
    row_max, col_max = sum(max(x) for x in f), sum(max(x) for x in zip(*f))
    hx, hy, hxy = entropies(f, r, c, n)
    info = hx + hy - hxy
    return [
        s / (p + q), s / mp.sqrt(dr * dc), s * m / (n * n * (m - 1)), s / dr, s / dc, 2 * s / (dr + dc),
        (row_max - max(c)) / (n - max(c)), (col_max - max(r)) / (n - max(r)),
        (row_max + col_max - max(c) - max(r)) / (2 * n - max(c) - max(r)),
        info / hy, info / hx, 2 * info / (hx + hy),
    ]


def delta(table):
    f = [[mpf(int(x)) for x in row] for row in table]
    out = [mpf(0)] * 12
    for i, row in enumerate(f):
        for j, x in enumerate(row):
            if x == 0:
                continue
            h = x * mpf(10) ** -12
            up, down = [y[:] for y in f], [y[:] for y in f]
            up[i][j] += h
            down[i][j] -= h
            out = [o + x * ((a - b) / (2 * h)) ** 2 for o, a, b in zip(out, measures(up), measures(down))]
    return [mp.sqrt(o) for o in out]


def published(table):
    f, r, c, n, net, p, q = parts(table)
    rows, cols, s, m = range(len(r)), range(len(c)), p - q, min(len(r), len(c))
    dr, dc = n * n - sum(x * x for x in r), n * n - sum(x * x for x in c)
    g = mp.sqrt(sum(f[i][j] * net[i][j] ** 2 for i in rows for j in cols) - s * s / n)
    li = [x.index(max(x)) for x in f]
    kj = [list(x).index(max(x)) for x in zip(*f)]
    l, k = c.index(max(c)), r.index(max(r))
    fi, fj = [max(x) for x in f], [max(x) for x in zip(*f)]

    def one(maxima, where, modal, total):
        same = sum(x for x, w in zip(maxima, where) if w == modal)
        return mp.sqrt((n - sum(maxima)) / (n - total) ** 3 * (sum(maxima) + total - 2 * same))

    w, v = 2 * n - r[k] - c[l], 2 * n - sum(fi) - sum(fj)
    x = sum(a for a, b in zip(fi, li) if b == l) + sum(a for a, b in zip(fj, kj) if b == k) + fi[k] + fj[l]
    y = 8 * n - w - v - 2 * x
    both = sum(fi[i] for i in rows if kj[li[i]] == i)
    symmetric = mp.sqrt(w * v * y - 2 * w * w * (n - both) - 2 * v * v * (n - f[k][l])) / w ** 2
    hx, hy, hxy = entropies(f, r, c, n)
    logs = sum(f[i][j] * mp.log(r[i] * c[j] / (f[i][j] * n)) ** 2 for i in rows for j in cols if f[i][j] > 0)
    u = mp.sqrt(logs - n * (hx + hy - hxy) ** 2) / n
    return [
        2 * g / (p + q), 2 * g / mp.sqrt(dr * dc), 2 * g * m / (n * n * (m - 1)), 2 * g / dr, 2 * g / dc,
        4 * g / (dr + dc), one(fi, li, l, c[l]), one(fj, kj, k, r[k]), symmetric, u / hy, u / hx, 2 * u / (hx + hy),
    ]


def tied(table):
    t = np.array(table)
    lines = [*t, *t.T, t.sum(0), t.sum(1)]
    return any(sorted(x)[-1] == sorted(x)[-2] for x in lines)


def number(x):
    return 'f64::NAN' if mp.isnan(x) else mp.nstr(x, 17)


print('// Written by tools/crosstab-assoc-ref.py (mpmath, statsmodels). Do not edit by hand.')
print('#![allow(clippy::excessive_precision)]\n')
print("""pub struct Reference {
    pub name: &'static str,
    pub counts: &'static [&'static [usize]],
    /// Phi without its sign, Cramer's V and the contingency coefficient.
    pub chi: [f64; 3],
    /// Value, published standard error, asymptotic standard error of gamma, tau-b, tau-c, Somers' D (C|R, R|C,
    /// symmetric), lambda and the uncertainty coefficient (the same three).
    pub measures: [[f64; 3]; 12],
}

pub const TABLES: &[Reference] = &[""")
for name, table in TABLES.items():
    value, se, ase = measures(table), published(table), delta(table)
    if tied(table):
        se[6:9] = ase[6:9] = [mp.nan] * 3
    # tau-c and lambda: the published formula is the delta method (an exact 0 has the noise of the differences).
    ase = [mpf(0) if x == 0 and y < 1e-15 else y for x, y in zip(se, ase)]
    assert all(mp.isnan(se[i]) or abs(se[i] - ase[i]) <= 1e-9 * se[i] for i in (2, 6, 7, 8)), name
    if np.sum(table) < 10000:
        assert abs(somersd(table).statistic - value[3]) < 1e-12
        assert abs(somersd(np.transpose(table)).statistic - value[4]) < 1e-12
    f, r, c, n, *_ = parts(table)
    phi2 = sum((n * f[i][j] - r[i] * c[j]) ** 2 / (n * n * r[i] * c[j]) for i in range(len(r)) for j in range(len(c)))
    chi = [mp.sqrt(phi2), mp.sqrt(phi2 / (min(len(r), len(c)) - 1)), mp.sqrt(phi2 / (1 + phi2))]
    for method, x in (('cramer', chi[1]), ('pearson', chi[2])):
        assert abs(contingency.association(np.array(table), method=method) - x) < 1e-9
    print('    Reference {')
    print(f'        name: "{name}",')
    print('        counts: &[' + ', '.join('&' + str(row) for row in table) + '],')
    print('        chi: [' + ', '.join(map(number, chi)) + '],')
    print('        measures: [')
    for row in zip(value, se, ase):
        print('            [' + ', '.join(map(number, row)) + '],')
    print('        ],\n    },')
print('];\n')
t = StratifiedTable([np.array(x, float) for x in STRATA])
bd, tarone = t.test_equal_odds(adjust=False), t.test_equal_odds(adjust=True)
print('/// Three layers for the tests of equal odds ratios.')
print('pub const STRATA: [[[f64; 2]; 2]; 3] = ' + str([[[float(x) for x in r] for r in s] for s in STRATA]) + ';')
for name, x in (('BRESLOW_DAY', bd.statistic), ('BRESLOW_DAY_P', bd.pvalue), ('TARONE', tarone.statistic),
                ('TARONE_P', tarone.pvalue), ('ODDS_RATIO', t.oddsratio_pooled), ('LOG_ODDS_RATIO_SE', t.logodds_pooled_se)):
    print(f'pub const {name}: f64 = {float(x)!r};')
