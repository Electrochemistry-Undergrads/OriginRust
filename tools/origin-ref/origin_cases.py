"""Data-driven Origin comparisons: case files -> LabTalk lines script -> raw output -> JSON fixtures.

    python -I origin_cases.py gen   [--exclude DONE.json] OUT.lines.txt OUT.map.json CASES.json...
    python -I origin_cases.py parse OUT.map.json RAW.out... --out-dir DIR [--keep-previous]

`gen` writes one lines script for `run-labtalk-safe.ps1` covering every case file given (one Origin session for
all of them) and a map file that `parse` needs. `parse` reads the raw output of one or more runs (a run that hit
the watchdog leaves its remaining cases "not_run"; a later run of those cases fills them in) and writes one fixture
per suite, `<suite>.json`, into DIR (crates/<crate>/tests/data/origin/; a `{crate}` in DIR is replaced by the case
file's `crate`, default calc). With --keep-previous a case that is not in
the raw output keeps the Origin record of the fixture already in DIR (used to re-parse after editing case files). Every case gets an Origin status: ok, error
(a command returned False or threw; the messages are kept), timeout or not_run. Nothing is dropped.

The case format is documented in README.md, section "Data-driven comparisons".
"""
import json, math, re, sys, os

MISSING = -1.23456789e-300  # what Origin returns for a missing value (NANUM)


# ---------------------------------------------------------------------------------------------- case files
def merge(base, over):
    """Deep merge for dicts; anything else in `over` replaces."""
    if isinstance(base, dict) and isinstance(over, dict):
        out = dict(base)
        for k, v in over.items():
            out[k] = merge(base[k], v) if k in base else v
        return out
    return over


def column_values(spec):
    """A column of a book: a list (None = missing) or {"expr": "...", "i": [first, last]}."""
    if isinstance(spec, list):
        return [None if v is None else float(v) for v in spec]
    env = {k: getattr(math, k) for k in dir(math) if not k.startswith('_')}
    lo, hi = spec['i']
    vals = []
    for i in range(lo, hi + 1):
        env['i'] = i
        v = eval(spec['expr'], {'__builtins__': {}}, env)  # our own case files only
        vals.append(None if v is None else float(v))
    if 'round' in spec:
        vals = [None if v is None else round(v, spec['round']) for v in vals]
    return vals


def profile(profiles, name, depth=0):
    """A profile with its "extends" chain merged in (the named profile wins)."""
    p = dict(profiles.get(name, {}))
    parent = p.pop('extends', None)
    if parent and depth < 10:
        p = merge(profile(profiles, parent, depth + 1), p)
    return p


def load_suite(path):
    s = json.load(open(path, encoding='utf-8'))
    books = {}
    for name, cols in s.get('books', {}).items():
        letters = list(cols)
        want = [chr(ord('A') + k) for k in range(len(letters))]
        if letters != want:
            sys.exit(f'{path}: book {name}: columns must be named {want}, in order (got {letters})')
        books[name] = {c: column_values(v) for c, v in cols.items()}
    cases = []
    seen = set()
    for c in s['cases']:
        prof = profile(s.get('profiles', {}), c.get('profile', c['tool']))
        full = merge(prof, c)
        full.pop('profile', None)
        if full['id'] in seen:
            sys.exit(f'{path}: duplicate case id {full["id"]}')
        seen.add(full['id'])
        if full.get('book') not in books:
            sys.exit(f'{path}: case {full["id"]}: unknown book {full.get("book")}')
        cases.append(full)
    return s, books, cases


def evaluate(expr, args):
    if isinstance(expr, (int, float)):
        return expr
    return eval(str(expr), {'__builtins__': {}, 'max': max, 'min': min}, dict(args))


def fmt_arg(v):
    if isinstance(v, bool):
        return '1' if v else '0'
    if isinstance(v, float):
        return repr(v)
    return str(v)


PLACE = re.compile(r'\{(@?)([A-Za-z_][A-Za-z0-9_]*)(\|index)?\}')


def render(template, args, var_prefix, outs, result_book=None, book_name=None):
    """Fill {arg}, {arg|index} (column letter -> 1-based number), {@output} (a fresh LabTalk variable) and
    {result_book} (the name of a book that the case makes, dumped after the case instead of the case's own book) and
    {book_name} (the short name of the case's own book, so that a case can rename a new book without renaming its own
    when the call that should make the new book is refused)."""
    def sub(m):
        at, name, idx = m.groups()
        if at:
            outs.append(name)
            return f'{var_prefix}{name}'
        if name == 'result_book' and name not in args and result_book:
            return result_book
        if name == 'book_name' and name not in args and book_name:
            return book_name
        if name not in args:
            raise KeyError(f'placeholder {{{name}}} has no argument')
        v = args[name]
        if idx:
            return str(ord(str(v)) - ord('A') + 1)
        return fmt_arg(v)
    return PLACE.sub(sub, template)


# ---------------------------------------------------------------------------------------------- gen
def gen(argv):
    exclude = set()
    if argv and argv[0] == '--exclude':
        exclude = set(json.load(open(argv[1])))
        argv = argv[2:]
    out_script, out_map, case_files = argv[0], argv[1], argv[2:]
    lines = ['newbook;']  # Origin's COM session starts with no window; one empty book keeps Project.ActiveLayer valid
    mp = {'suites': []}
    bk = 0
    cn = 0
    for path in case_files:
        s, books, cases = load_suite(path)
        suite = s['suite']
        entry = {'suite': suite, 'crate': s.get('crate', 'calc'), 'source': os.path.basename(path), 'about': s.get('about', ''),
                 'books': books, 'cases': []}
        # A recorded case (`"recorded": {"source": ..., "outputs": {...}}`) carries Origin's outputs in the case file
        # (a measurement that no script can make, such as a dialog-only tool); it is not run.
        todo = [c for c in cases if f'{suite}/{c["id"]}' not in exclude and not c.get('recorded')]
        if not todo:
            mp['suites'].append(entry | {'cases': [dict(c, skipped=True) for c in cases]})
            continue
        if s.get('setup'):
            lines.append(f'octag$ = "SETUP {suite}";')
            lines.extend(s['setup'])
        book_names = {}
        for name, cols in books.items():
            if not any(c['book'] == name for c in todo):
                continue
            bk += 1
            short = f'OC{bk}'
            book_names[name] = short
            lines.append(f'octag$ = "BOOK {suite} {name}";')
            lines.append(f'newbook; win -r %H {short}; wks.ncols = {len(cols)};')
            for letter, vals in cols.items():
                # NANUM inside the list gives a missing cell; `col(A)[2] = NANUM` afterwards does not always (measured).
                items = ["NANUM" if v is None else repr(v) for v in vals]
                # A LabTalk line of more than about 4000 characters closes Origin (measured: 5125 does, 3484 does not),
                # so a long column is written in pieces of at most 2500 characters through a range.
                pieces, cur, size = [], [], 0
                for it in items:
                    if cur and size + len(it) + 2 > 2500:
                        pieces.append(cur); cur, size = [], 0
                    cur.append(it); size += len(it) + 2
                pieces.append(cur)
                lines.append(f'col({letter}) = {{{", ".join(pieces[0])}}};')
                done = len(pieces[0])
                for piece in pieces[1:]:
                    lines.append(f'range oc_r = col({letter})[{done + 1}:{done + len(piece)}]; oc_r = {{{", ".join(piece)}}};')
                    done += len(piece)
            lines.append(f'#[{short}]Sheet1')
        for c in cases:
            key = f'{suite}/{c["id"]}'
            rec = dict(c)
            if c.get('recorded'):
                entry['cases'].append(rec)
                continue
            if key in exclude:
                rec['skipped'] = True
                entry['cases'].append(rec)
                continue
            cn += 1
            prefix = f'c{cn}_'
            outs = []
            call = c['origin']
            call = (call if isinstance(call, list) else [call]) + list(c.get('tail', []))
            rbook = f'OCR{cn}' if c.get('result_book') else None
            body = [render(l, c.get('args', {}), prefix, outs, rbook, book_names[c['book']]) for l in call]
            short = book_names[c['book']]
            lines.append(f'octag$ = "CASE {key}";')
            lines.append(f'win -a {short};')
            for l in c.get('pre', []):
                lines.append(render(l, c.get('args', {}), prefix, [], f'OCR{cn}'))
            if outs:
                lines.append(' '.join(f'double {prefix}{o} = NANUM;' for o in dict.fromkeys(outs)))
            lines.extend(body)
            for o in dict.fromkeys(outs):
                lines.append(f'?{prefix}{o}')
            sheet = {k: v for k, v in c.get('sheet', {}).items() if evaluate(v.get('if', True), c.get('args', {}))}
            if sheet:
                lines.append(f'#[{rbook or short}]{c.get("sheet_name", "Sheet1")}')
            rec.update(var_prefix=prefix, var_outputs=list(dict.fromkeys(outs)), sheet=sheet, origin_book=short)
            entry['cases'].append(rec)
        mp['suites'].append(entry)
    lines.append('octag$ = "END";')
    open(out_script, 'w', encoding='utf-8', newline='\n').write('\n'.join(lines) + '\n')
    json.dump(mp, open(out_map, 'w', encoding='utf-8'), indent=1)
    print(f'{cn} cases, {len(lines)} lines -> {out_script}')


# ---------------------------------------------------------------------------------------------- parse
TAG = re.compile(r'^\[(True|False|ERR)\] octag\$ = "(CASE|BOOK|SETUP|END) ?([^"]*)";')


def num(text):
    text = text.strip()
    if text == '' or text.startswith('ERR'):
        return None
    v = float(text)
    if v == MISSING or math.isnan(v):
        return None
    return v


def problems(lines):
    return [l for l in lines if l.startswith('[False]') or l.startswith('[ERR]') or l.startswith('#ERR')
            or l.startswith('#NOARRAY') or ' = ERR ' in l]


def split_sections(raw_lines):
    """Raw output -> list of (kind, key, lines) per tagged section, plus whether the run was cut short."""
    secs = []
    cur = ('PRE', '', [])
    cut = None
    for l in raw_lines:
        m = TAG.match(l)
        if m:
            secs.append(cur)
            cur = (m.group(2), m.group(3), [])
            continue
        if l.startswith('#TIMEOUT') or l.startswith('#EXC'):
            cut = l
        cur[2].append(l)
    secs.append(cur)
    return secs, cut


def held(got, sent):
    """Whether Origin's cell holds the value sent. A number written with 17 digits is sometimes read one unit in the
    last place off by Origin (measured: 4.6278420323600304 came back as 4.62784203236003), so 4e-16 relative is held."""
    if got == sent:
        return True
    if got is None or sent is None:
        return False
    return abs(got - sent) <= 4e-16 * abs(sent)


def sheets_in(lines):
    out = []
    i = 0
    while i < len(lines):
        m = re.match(r'#SHEET (\S+) (\d+) (\d+)', lines[i])
        if m:
            n = int(m.group(2))
            out.append([r.split('\t') for r in lines[i + 1:i + 1 + n]])
            i += n + 1
        else:
            i += 1
    return out


def read_cells(rows, spec, args, done=None):
    """`n` rows from `row` (every `row_step`-th), `ncols` columns from `col`, row-major.
    `rows` (a list expression) names the rows to read instead; `by_text` (a column) first orders the rows by the
    text of that column; `text` keeps the cells as text (a missing cell is "")."""
    col = evaluate(spec['col'], args)
    ncols = evaluate(spec.get('ncols', 1), args)
    n = len(done[spec['len_of']]) if 'len_of' in spec else evaluate(spec.get('n', 1), args)
    step = evaluate(spec.get('row_step', 1), args)
    if 'rows' in spec:
        picked = list(evaluate(spec['rows'], args))
    else:
        row = evaluate(spec.get('row', 0), args)
        picked = list(range(row, row + n * step, step))
    text = spec.get('text', False)

    def cell(r, c):
        try:
            return rows[r][c]
        except IndexError:
            return ''
    if 'by_text' in spec:
        key = evaluate(spec['by_text'], args)
        picked.sort(key=lambda r: cell(r, key))
    vals = []
    for r in picked:
        for c in range(col, col + ncols):
            vals.append(cell(r, c) if text else num(cell(r, c)))
    if spec.get('trim'):   # drop the empty cells at the end (a column whose length is not known beforehand)
        while vals and vals[-1] in (None, ''):
            vals.pop()
    return vals


def parse(argv):
    map_path = argv[0]
    out_dir = argv[argv.index('--out-dir') + 1]
    keep_previous = '--keep-previous' in argv
    raws = [a for a in argv[1:] if a not in ('--out-dir', out_dir, '--keep-previous')]
    mp = json.load(open(map_path, encoding='utf-8'))
    results = {}   # key -> origin record
    book_checks = {}
    setup_msgs = {}
    for raw in raws:
        lines = open(raw, encoding='utf-8', errors='replace').read().split('\n')
        secs, cut = split_sections(lines)
        last_case = None
        for kind, key, body in secs:
            if kind == 'BOOK':
                book_checks[key] = (sheets_in(body), problems(body))
            if kind == 'SETUP':
                setup_msgs[key] = problems(body)
            if kind != 'CASE':
                continue
            last_case = key
            results[key] = body
        if cut and last_case:
            results[last_case] = results[last_case] + ['#CUT ' + cut]
    summary = {'ok': 0, 'error': 0, 'timeout': 0, 'not_run': 0}
    out_pattern = out_dir
    for s in mp['suites']:
        suite = s['suite']
        out_dir = out_pattern.replace('{crate}', s.get('crate', 'calc'))
        os.makedirs(out_dir, exist_ok=True)
        fixture = {'suite': suite, 'about': s['about'],
                   'note': f'Made by tools/origin-ref/origin_cases.py from cases/{s["source"]}. Do not edit by hand.',
                   'books': s['books'], 'cases': []}
        prev_path = os.path.join(out_dir, f'{suite}.json')
        prev = {}
        if os.path.exists(prev_path):
            prev = {c['id']: c for c in json.load(open(prev_path, encoding='utf-8'))['cases']}
        book_msgs = {}
        for name, cols in s['books'].items():
            if f'{suite} {name}' not in book_checks:
                continue
            dumps, msgs = book_checks[f'{suite} {name}']
            book_msgs[name] = list(msgs)
            if not dumps:
                book_msgs[name].append(f'book {name}: no worksheet dump of the input data')
                continue
            rows = dumps[0]
            for k, (letter, vals) in enumerate(cols.items()):
                bad = [r for r, v in enumerate(vals)
                       if not held(num(rows[r][k]) if r < len(rows) and k < len(rows[r]) else None, v)]
                if bad:
                    book_msgs[name].append(f'book {name}: column {letter} row {bad[0] + 1}: Origin does not hold the value sent')
        for c in s['cases']:
            key = f'{suite}/{c["id"]}'
            out = {k: c[k] for k in ('id', 'tool', 'book', 'args', 'tol', 'known', 'origin_only', 'expect', 'refusal',
                                      'origin_expect', 'note') if k in c}
            if c.get('recorded'):
                out['origin'] = {'status': 'ok', 'messages': [], 'outputs': c['recorded']['outputs'],
                                 'recorded': c['recorded'].get('source', '')}
                summary['ok'] += 1
                fixture['cases'].append(out)
                continue
            if c.get('skipped') or key not in results:
                if (c.get('skipped') or keep_previous) and c['id'] in prev:
                    out['origin'] = prev[c['id']]['origin']
                else:
                    out['origin'] = {'status': 'not_run', 'messages': [], 'outputs': {}}
                summary[out['origin']['status']] += 1
                fixture['cases'].append(out)
                continue
            body = results[key]
            msgs = setup_msgs.get(suite, []) + book_msgs.get(c['book'], []) + problems(body)
            status = 'error' if msgs else 'ok'
            if any(l.startswith('#CUT') for l in body):
                status = 'timeout'
                msgs += [l[5:] for l in body if l.startswith('#CUT')]
            outputs = {}
            for o in c['var_outputs']:
                # By output name within the case's section, so a map regenerated after cases were added still reads it.
                hit = [l for l in body if re.match(rf'c\d+_{re.escape(o)} = ', l)]
                outputs[o] = num(hit[-1].split(' = ', 1)[1]) if hit else None
            if c['sheet']:
                dumps = sheets_in(body)
                if dumps:
                    for o, spec in c['sheet'].items():
                        outputs[o] = read_cells(dumps[-1], spec, c.get('args', {}), outputs)
                elif status == 'ok':
                    status = 'error'
                    msgs.append('no worksheet dump in the output')
            out['origin'] = {'status': status, 'messages': msgs, 'outputs': outputs}
            summary[status] += 1
            fixture['cases'].append(out)
        with open(prev_path, 'w', encoding='utf-8', newline='\n') as f:
            json.dump(fixture, f, indent=1)
            f.write('\n')
        print(f'{suite}: {len(fixture["cases"])} cases -> {prev_path}')
    print('Origin status: ' + ', '.join(f'{k} {v}' for k, v in summary.items()))
    not_run = [f'{s["suite"]}/{c["id"]}' for s in mp['suites'] for c in s['cases']
               if f'{s["suite"]}/{c["id"]}' not in results and not c.get('skipped')]
    json.dump(not_run, open(os.path.join(os.path.dirname(map_path) or '.', 'not_run.json'), 'w'))


if __name__ == '__main__':
    cmd, rest = sys.argv[1], sys.argv[2:]
    {'gen': gen, 'parse': parse}[cmd](rest)
