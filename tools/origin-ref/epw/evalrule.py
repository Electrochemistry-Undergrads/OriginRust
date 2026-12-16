"""Score a candidate End Points Weighted anchor rule against Origin's cases.
usage: python evalrule.py candidate.py [--verbose]
candidate.py defines anchors(x, y, endsize, smoothwin, method) -> iterable of 0-based row indices.
Prints, per case, the rows the candidate gets wrong, and the total mismatch (0 = reproduces Origin)."""
import json, sys, importlib.util
spec = importlib.util.spec_from_file_location('cand', sys.argv[1]); m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m)
cases = json.load(open(__file__.replace('evalrule.py', 'cases.json')))
total = 0
for c in cases:
    got = set(m.anchors(c['x'], c['y'], c['endsize'], c['smoothwin'], c['method']))
    want = set(c['anchors'])
    bad = sorted(got ^ want)
    total += len(bad)
    if bad or '--verbose' in sys.argv:
        print(f"{c['name']:12s} missing {sorted(want - got)[:20]} extra {sorted(got - want)[:20]}")
print('TOTAL MISMATCH', total, 'over', len(cases), 'cases')
