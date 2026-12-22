"""Pack every probed case into cases.json: name, endsize, smoothwin, method, x, y, Origin's baseline by, anchors."""
import json, re, sys
exec(open('anchors.py').read().split("for name, rows")[0])
params = {}
def scan(txt):
    for m in re.finditer(r'newbook name:=(\w+);.*?argos_epw\(([\d.]+), (\d+), ([\d.]+)\)', open(txt).read(), re.S):
        params[m.group(1)] = (float(m.group(2)), int(m.group(3)), float(m.group(4)))
files = sys.argv[1:] or ['p1', 'p2', 'p3', 'p4']
out = []
for f in files:
    scan(f + '.txt')
    for name, rows in sheets(f + '.out').items():
        if name not in params or not rows: continue
        es, method, sw = params[name]
        x = [r[0] for r in rows]; y = [r[1] for r in rows]; by = [r[3] for r in rows]
        a = [i for i in range(len(y)) if abs(by[i] - y[i]) <= 1e-12 * max(1, abs(y[i]))]
        if len(a) == len(y): continue   # straight lines: every row lies on the baseline, no information
        out.append(dict(name=f + ':' + name, endsize=es, method=method, smoothwin=sw, x=x, y=y, by=by, anchors=a))
json.dump(out, open('cases.json', 'w'))
print(len(out), [c['name'] for c in out])
