#!/usr/bin/env python3
"""Writes crates/calc/tests/fixtures/origin_distfit.rs from the Origin 2016 measurements of Distribution Fit
(fixtures.json of re-workspace/scratch/stats-origin/m2/distfit, made with tools/origin-ref).
Usage: origin-distfit-fixtures.py <m2 folder> <output folder>."""
import json, sys, os

m2, out = sys.argv[1], sys.argv[2]
MISSING = -1.23456789e-300


def num(t):
    t = t.strip()
    return float('nan') if t in ('--', '') else float(t)


def f(v):
    if v != v:
        return 'f64::NAN'
    return repr(float(v)) if repr(float(v)).replace('-', '').replace('.', '').replace('e', '').replace('+', '').isalnum() else repr(float(v))


def arr(vs):
    return '&[' + ', '.join(f(v) for v in vs) + ']'


def distfit():
    d = json.load(open(os.path.join(m2, 'distfit', 'fixtures.json')))
    data = {}
    for c in d['cases']:
        if c['name'].endswith('_all'):
            data[c['name'][0]] = c['inputs']['data']
    A = data['A']
    extra = {
        'miss': A + [float('nan')],
        'n3': [2.1, 3.4, 5.9],
        'n2': [2.1, 3.4],
        'zero_norm': A + [0.0],
        'zero_exp': A + [0.0],
        'neg_norm': A + [-1.5],
    }
    lines = ['//! Origin 2016 numbers for Distribution Fit (tools/origin-distfit-fixtures.py). Origin printed every number with',
             '//! 5 decimals, p-values as text. Do not edit by hand.', '#![allow(clippy::excessive_precision, clippy::approx_constant, dead_code)]', '',
             'pub struct ParamRow { pub family: &\'static str, pub name: &\'static str, pub est: f64, pub lo: f64, pub hi: f64 }',
             'pub struct GofRow { pub family: &\'static str, pub test: &\'static str, pub stat: f64, pub p: &\'static str, pub decision: &\'static str }',
             'pub struct Case { pub name: &\'static str, pub data: &\'static [f64], pub params: &\'static [ParamRow], pub gof: &\'static [GofRow] }',
             '', 'pub const CASES: &[Case] = &[']
    for c in d['cases']:
        o = c['origin_outputs']
        if 'parameter_estimates' in o:
            name = c['name']
            ds = data[name[0]]
            params = [(p['dist'], p['param'], p['estimate'], p['lower95'], p['upper95']) for p in o['parameter_estimates']]
            gof = [(g['dist'], g['test'], g['stat'], g['p'], g['decision']) for g in o['goodness_of_fit']]
        elif 'param_rows' in o and c['name'] in extra:
            name = c['name']
            ds = extra[name]
            fam = ''
            params = []
            for r in o['param_rows']:
                fam = r[0] or fam
                params.append((fam, r[1], r[2], r[3], r[4]))
            gof = []
            fam = ''
            for r in o['gof_rows']:
                fam = r[0] or fam
                gof.append((fam, r[1], r[2], r[3], r[4]))
        else:
            continue
        # fill the family of the continuation rows
        fam = ''
        pp = []
        for p in params:
            fam = p[0] or fam
            pp.append((fam,) + p[1:])
        fam = ''
        gg = []
        for g in gof:
            fam = g[0] or fam
            gg.append((fam,) + g[1:])
        lines.append(f'    Case {{ name: "{name}", data: {arr(ds)}, params: &[')
        for p in pp:
            lines.append(f'        ParamRow {{ family: "{p[0]}", name: "{p[1]}", est: {f(num(p[2]))}, lo: {f(num(p[3]))}, hi: {f(num(p[4]))} }},')
        lines.append('    ], gof: &[')
        for g in gg:
            lines.append(f'        GofRow {{ family: "{g[0]}", test: "{g[1]}", stat: {f(num(g[2]))}, p: "{g[3]}", decision: "{g[4]}" }},')
        lines.append('    ] },')
    lines.append('];')
    open(os.path.join(out, 'origin_distfit.rs'), 'w', encoding='utf-8').write('\n'.join(lines) + '\n')


distfit()
