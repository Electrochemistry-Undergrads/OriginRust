"""Parse #[Book]Sheet dumps of the EPW probe (cols A=x, B=y, C=bx, D=by) and print the anchor rows:
rows whose baseline equals the data, and whether the baseline is piecewise linear between them."""
import re, sys

def sheets(path):
    out, cur, name = {}, None, None
    for line in open(path, encoding='utf-8', errors='replace'):
        m = re.match(r'#SHEET \[(\w+)\]', line)
        if m:
            name = m.group(1); cur = []; out[name] = cur; continue
        if cur is not None:
            parts = line.rstrip('\n').split('\t')
            if len(parts) >= 4:
                try:
                    cur.append(tuple(float(p) for p in parts[:4]))
                except ValueError:
                    cur = None
    return out

for name, rows in sheets(sys.argv[1]).items():
    n = len(rows)
    anchors = [i for i, (x, y, bx, by) in enumerate(rows) if abs(by - y) <= 1e-12 * max(1, abs(y))]
    xsame = all(abs(r[0] - r[2]) < 1e-12 for r in rows)
    print(name, 'rows', n, 'x same', xsame, 'anchors', len(anchors))
    print('  ', anchors)
