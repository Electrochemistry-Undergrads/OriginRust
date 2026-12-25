"""Data-driven Origin comparisons: case files -> LabTalk lines script -> raw output -> JSON fixtures.

    python -I origin_cases.py gen   [--exclude DONE.json] [--shard N] OUT.lines.txt OUT.map.json CASES.json...
    python -I origin_cases.py parse OUT.map.json RAW.out... --out-dir DIR [--keep-previous]

`gen` writes one lines script for `run-labtalk-safe.ps1` covering every case file given (one Origin session for
all of them) and a map file that `parse` needs. `parse` reads the raw output of one or more runs (a run that hit
the watchdog leaves its remaining cases "not_run"; a later run of those cases fills them in) and writes one fixture
per suite, `<suite>.json`, into DIR (crates/<crate>/tests/data/origin/; a `{crate}` in DIR is replaced by the case
file's `crate`, default calc). With --keep-previous a case that is not in
the raw output keeps the Origin record of the fixture already in DIR (used to re-parse after editing case files). Every case gets an Origin status: ok, error
(a command returned False or threw; the messages are kept), timeout or not_run. Nothing is dropped.

With --shard N, `gen` writes OUT.<k>.lines.txt scripts of at most N cases of one suite each instead of one script, so
that several Origins (origin-pool.ps1) can work at once; each script makes the books its cases need. The map is the
same, and `parse` takes the raw outputs of all of them. A suite with `"one_session": true` is not split.

The case format is documented in README.md, section "Data-driven comparisons".
"""
import json, math, re, sys, os

LINE_MAX = 2800  # longest command line sent to Origin (a longer one closes Origin, measured: 2900 ok, 3600 not)
MISSING = -1.23456789e-300  # what Origin returns for a missing value (NANUM)


def write_atomic(path, text):
    """Write a file so that a reader (a cargo test started by another run) never sees a half-written one: nothing
    is touched when the content is the same, else the text goes to a temporary file that replaces the old one."""
    data = text.encode('utf-8')
    try:
        if open(path, 'rb').read() == data:
            return
    except OSError:
        pass
    tmp = f'{path}.{os.getpid()}.tmp'
    with open(tmp, 'wb') as f:
        f.write(data)
    os.replace(tmp, path)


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
    env['__builtins__'] = {}  # math names are globals, so that a lambda in an expression sees them
    lo, hi = spec['i']
    vals = []
    for i in range(lo, hi + 1):
        env['i'] = i
        v = eval(spec['expr'], env)  # our own case files only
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
    {book_name}, also written {book} (the short name of the case's own book; an argument of that name wins, so that a case can rename a new book without renaming its own
    when the call that should make the new book is refused)."""
    def sub(m):
        at, name, idx = m.groups()
        if at:
            outs.append(name)
            return f'{var_prefix}{name}'
        if name == 'result_book' and name not in args and result_book:
            return result_book
        if name in ('book_name', 'book') and name not in args and book_name:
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
    shard = 0
    if argv and argv[0] == '--shard':
        shard = int(argv[1])
        argv = argv[2:]
    out_script, out_map, case_files = argv[0], argv[1], argv[2:]
    lines = ['newbook;']  # Origin's COM session starts with no window; one empty book keeps Project.ActiveLayer valid
    scripts = [lines]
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
        size = shard if shard and not s.get('one_session') else len(todo)
        recs = {}
        for at in range(0, len(todo), size):
            group = todo[at:at + size]
            if shard:
                lines = ['newbook;']
                scripts.append(lines)
                bk = 0
            if s.get('setup'):
                lines.append(f'octag$ = "SETUP {suite}";')
                lines.extend(s['setup'])
            book_names = {}
            for name, cols in books.items():
                if not any(c['book'] == name for c in group):
                    continue
                bk += 1
                short = f'OC{bk}'
                book_names[name] = short
                lines.append(f'octag$ = "BOOK {suite} {name}";')
                lines.append(f'newbook; win -r %H {short}; wks.ncols = {len(cols)};')
                for letter, vals in cols.items():
                    # NANUM inside the list gives a missing cell; `col(A)[2] = NANUM` afterwards does not always (measured).
                    as_list = f'col({letter}) = {{{", ".join("NANUM" if v is None else repr(v) for v in vals)}}};'
                    if len(as_list) <= LINE_MAX:
                        lines.append(as_list)
                        continue
                    # A longer column is written in pieces through a range variable, each command shorter than LINE_MAX:
                    # Origin closes (RPC failure) when one command line is longer than about 3000 characters (measured).
                    start = 0
                    while start < len(vals):
                        end, body = start, ''
                        while end < len(vals):
                            item = 'NANUM' if vals[end] is None else repr(vals[end])
                            longer = f'{body}, {item}' if body else item
                            if body and len(longer) + 60 > LINE_MAX:
                                break
                            body, end = longer, end + 1
                        if start == 0:
                            lines.append(f'col({letter}) = {{{body}}};')
                        else:
                            lines.append(f'range oc = col({letter})[{start + 1}:{end}]; oc = {{{body}}};')
                        start = end
                lines.append(f'#[{short}]Sheet1')
            for c in group:
                key = f'{suite}/{c["id"]}'
                rec = dict(c)
                cn += 1
                prefix = f'c{cn}_'
                outs = []
                call = c['origin']
                call = (call if isinstance(call, list) else [call]) + list(c.get('tail', []))
                rbook = f'OCR{cn}' if c.get('result_book') else None
                body = [render(l, c.get('args', {}), prefix, outs, rbook, book_names[c['book']]) for l in call]
                short = book_names[c['book']]
                lines.append(f'octag$ = "CASE {key}";')
                # The data sheet too: the report of the case before is the active sheet, and a range such as (1) means it.
                lines.append(f'win -a {short}; page.active = 1;')
                for l in c.get('pre', []):
                    lines.append(render(l, c.get('args', {}), prefix, [], f'OCR{cn}', short))
                if outs:
                    lines.append(' '.join(f'double {prefix}{o} = NANUM;' for o in dict.fromkeys(outs)))
                lines.extend(body)
                for o in dict.fromkeys(outs):
                    lines.append(f'?{prefix}{o}')
                sheet = {k: dict(v) for k, v in c.get('sheet', {}).items() if evaluate(v.get('if', True), c.get('args', {}))}
                # Each output may name its own sheet (`"in"`, filled in like the origin lines); the sheets are dumped in
                # the order of first use, the case's `sheet_name` (default Sheet1) for outputs without one.
                order = []
                for k, v in sheet.items():
                    v['in'] = render(v.get('in', c.get('sheet_name', 'Sheet1')), c.get('args', {}), '', [])
                    if v['in'] not in order:
                        order.append(v['in'])
                for name in order:
                    lines.append(f'#[{rbook or short}]{name}')
                rec.update(var_prefix=prefix, var_outputs=list(dict.fromkeys(outs)), sheet=sheet, origin_book=short,
                           sheet_order=order)
                recs[c['id']] = rec
        entry['cases'] = [recs[c['id']] if c['id'] in recs else dict(c) if c.get('recorded') else dict(c, skipped=True) for c in cases]
        mp['suites'].append(entry)
    if shard:
        scripts = scripts[1:]   # the first one holds nothing but the empty book
        base = re.sub(r'\.lines\.txt$', '', out_script)
        names = [f'{base}.{k}.lines.txt' for k in range(1, len(scripts) + 1)]
    else:
        names = [out_script]
    for name, script in zip(names, scripts):
        script.append('octag$ = "END";')
        write_atomic(name, '\n'.join(script) + '\n')
    write_atomic(out_map, json.dumps(mp, indent=1))
    print(f'{cn} cases, {sum(map(len, scripts))} lines -> {len(names)} script(s) {names[0] if names else ""}')


# ---------------------------------------------------------------------------------------------- parse
TAG = re.compile(r'^\[(True|False|ERR)\] octag\$ = "(CASE|BOOK|SETUP|END) ?([^"]*)";')


def num(text):
    text = text.strip()
    if text == '' or text == '--' or text.startswith('ERR'):
        return None   # "--" is a report cell with nothing to show
    if text.endswith('%'):
        text = text[:-1]   # a percentage cell reads as the number before the sign (56.31% -> 56.31)
    try:
        v = float(text)
    except ValueError:
        return None   # a sentence in place of the number ("Bowker's test unavailable when ..."): no number shown
    if v == MISSING or math.isnan(v):
        return None
    if math.isinf(v):  # JSON has no infinity: kept as a string, read back as infinity by origin_value
        return 'Infinity' if v > 0 else '-Infinity'
    return v


def problems(lines):
    return [l for l in lines if l.startswith('[False]') or l.startswith('[ERR]') or l.startswith('#ERR')
            or l.startswith('#NOARRAY') or l.startswith('#DIALOG') or ' = ERR ' in l]


def split_sections(raw_lines):
    """Raw output -> list of (kind, key, lines) per tagged section."""
    secs = []
    cur = ('PRE', '', [])
    for l in raw_lines:
        m = TAG.match(l)
        if m:
            secs.append(cur)
            cur = (m.group(2), m.group(3), [])
            continue
        cur[2].append(l)
    secs.append(cur)
    return secs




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
    text of that column; `text` keeps the cells as text (a missing cell is ""); `"text": "bound"` reads numbers
    but keeps a cell that starts with > or < as text (a p-value of which only a bound is shown)."""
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
            shown = cell(r, c)
            keep = text and (text != 'bound' or shown.strip().startswith(('>', '<')))
            vals.append(shown.strip() if text == 'bound' and keep else shown if keep else num(shown))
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
        secs = split_sections(lines)
        for kind, key, body in secs:
            if kind == 'BOOK':
                book_checks[key] = (sheets_in(body), problems(body))
            if kind == 'SETUP':
                setup_msgs[key] = problems(body)
            if kind != 'CASE':
                continue
            # The line is in the section of the case that hung; a pool worker goes on with the next case after it.
            results[key] = body + ['#CUT ' + l for l in body if l.startswith(('#TIMEOUT', '#EXC'))]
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
        prev_books = {}
        prev_notes = []
        if os.path.exists(prev_path):
            prev_fixture = json.load(open(prev_path, encoding='utf-8'))
            prev = {c['id']: c for c in prev_fixture['cases']}
            prev_books = prev_fixture.get('books', {})
            prev_notes = prev_fixture.get('book_notes', [])
        book_msgs = {}
        book_notes = []
        for name, cols in s['books'].items():
            if f'{suite} {name}' not in book_checks:
                # No dump of this book in the raw output (a re-parse without Origin): keep the values Origin held
                # in the earlier fixture where they are the sent values within the parser's rounding.
                book_notes += [n for n in prev_notes if n.startswith(f'book {name} ')]
                for letter, vals in cols.items():
                    old = prev_books.get(name, {}).get(letter, [])
                    for r, v in enumerate(vals):
                        if v is not None and r < len(old) and old[r] is not None and old[r] != v and abs(old[r] - v) <= 4 * math.ulp(v):
                            vals[r] = old[r]
                continue
            dumps, msgs = book_checks[f'{suite} {name}']
            book_msgs[name] = list(msgs)
            if not dumps:
                book_msgs[name].append(f'book {name}: no worksheet dump of the input data')
                continue
            rows = dumps[0]
            for k, (letter, vals) in enumerate(cols.items()):
                bad = []
                for r, v in enumerate(vals):
                    got = num(rows[r][k]) if r < len(rows) and k < len(rows[r]) else None
                    if got == v:
                        continue
                    if got is not None and v is not None and abs(got - v) <= 4 * math.ulp(v):
                        # Origin's text-to-number conversion is not exact for some numbers written with an exponent
                        # (measured: 1 unit in the last place). The fixture keeps the value Origin holds, so Argos
                        # computes from the same number.
                        book_notes.append(f'book {name} column {letter} row {r + 1}: sent {v!r}, Origin holds {got!r}')
                        vals[r] = got
                        continue
                    bad.append(r)
                if bad:
                    book_msgs[name].append(f'book {name}: column {letter} row {bad[0] + 1}: Origin does not hold the value sent')
        for c in s['cases']:
            key = f'{suite}/{c["id"]}'
            out = {k: c[k] for k in ('id', 'tool', 'book', 'args', 'tol', 'known', 'origin_only', 'expect', 'refusal',
                                      'origin_expect', 'note', 'other_ending') if k in c}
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
                        at = c['sheet_order'].index(spec['in'])
                        if at >= len(dumps):
                            status = 'error'
                            msgs.append(f'no worksheet dump of {spec["in"]}')
                            break
                        outputs[o] = read_cells(dumps[at], spec, c.get('args', {}), outputs)
                elif status == 'ok':
                    status = 'error'
                    msgs.append('no worksheet dump in the output')
            out['origin'] = {'status': status, 'messages': msgs, 'outputs': outputs}
            summary[status] += 1
            fixture['cases'].append(out)
        if book_notes:
            fixture['book_notes'] = book_notes
        write_atomic(prev_path, json.dumps(fixture, indent=1) + '\n')
        print(f'{suite}: {len(fixture["cases"])} cases -> {prev_path}')
    print('Origin status: ' + ', '.join(f'{k} {v}' for k, v in summary.items()))
    not_run = [f'{s["suite"]}/{c["id"]}' for s in mp['suites'] for c in s['cases']
               if f'{s["suite"]}/{c["id"]}' not in results and not c.get('skipped')]
    write_atomic(os.path.join(os.path.dirname(map_path) or '.', 'not_run.json'), json.dumps(not_run))


if __name__ == '__main__':
    cmd, rest = sys.argv[1], sys.argv[2:]
    {'gen': gen, 'parse': parse}[cmd](rest)
