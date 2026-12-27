# python3 tools/pivot-combine-ref.py > crates/core/tests/data/pivot_combine.json: the combined pivot table done with pandas,
# the small categories merged by relabelling their records.
import json, numpy as np, pandas as pd

rng = np.random.default_rng(811)
n = 90
rows = rng.choice(['r0','r1','r2','r3','r4','r5'], n, p=[.35,.25,.18,.12,.07,.03])
cols = rng.choice(['c0','c1','c2','c3','c4','c5'], n, p=[.33,.27,.2,.1,.06,.04])
vals = np.round(rng.gamma(2.0, 10.0, n), 2)
vals[rng.choice(n, 8, replace=False)] = np.nan
records = [[r, c, None if np.isnan(v) else float(v)] for r, c, v in zip(rows, cols, vals)]
df = pd.DataFrame({'r': rows, 'c': cols, 'v': vals})

def agg(g, method):
    return g.size() if method == 'count' else g['v'].agg(method)

cases = []
for method in ['count', 'sum', 'mean', 'min', 'max']:
    d = df if method == 'count' else df.dropna(subset=['v'])
    for direction in ['column', 'row']:
        axis, other = ('c', 'r') if direction == 'column' else ('r', 'c')
        ref = 'r1' if direction == 'column' else 'c1'
        grand = len(d) if method == 'count' else getattr(d['v'], method)()
        for mode in ['percent', 'ref-percent', 'top', 'ref-top']:
            # threshold chosen so that some categories merge and some stay
            totals = agg(d.groupby(axis), method)
            names = sorted(totals.index)
            if mode.startswith('ref'):
                sub = d[d[other] == ref]
                present = agg(sub.groupby(axis), method)
                empty = 0.0 if method in ('count', 'sum') else np.nan
                value = pd.Series({k: present.get(k, empty) for k in names})
                total = len(sub) if method == 'count' else getattr(sub['v'], method)()
            else:
                value, total = totals, grand
            if mode.endswith('percent'):
                share = value / total * 100
                threshold = float(np.floor(np.nanmedian(share))) + 0.5
                small = [k for k in names if not share[k] >= threshold]
            else:
                threshold = 2.0
                order = sorted(names, key=lambda k: (np.isnan(value[k]), -value[k] if not np.isnan(value[k]) else 0, k))
                small = [k for k in names if k not in order[:2]]
            m = d.copy()
            m.loc[m[axis].isin(small), axis] = '~Others'
            cell = agg(m.groupby(['r', 'c']), method)
            rk, ck = sorted(m['r'].unique()), sorted(m['c'].unique())  # '~' sorts after letters
            num = lambda x: None if pd.isna(x) else float(x)
            cells = [[num(cell.get((r, c), 0.0)) for c in ck] for r in rk]
            rt = agg(m.groupby('r'), method)
            ct = agg(m.groupby('c'), method)
            fix = lambda ks: ['Others' if k == '~Others' else k for k in ks]
            cases.append(dict(method=method, direction=direction, mode=mode, threshold=threshold,
                              reference=ref if mode.startswith('ref') else '', merged=small,
                              rows=fix(rk), columns=fix(ck), cells=cells,
                              row_totals=[num(rt[r]) for r in rk], column_totals=[num(ct[c]) for c in ck],
                              grand=num(grand)))
print(json.dumps(dict(about='pandas %s; made by tools/pivot-combine-ref.py' % pd.__version__,
                      records=records, cases=cases), separators=(',', ':')))
