//! nCode / Somat SIE files (`.sie`) as workbooks (T671; `docs/spec/import-sie.md`). The workbook follows Origin 2016's
//! SIE filter (`impSIE`, its Origin C `SomatSIE.C` on SoMat's libsie); the reading follows the file's own description.
//!
//! An SIE file is a run of blocks: size (u32, big-endian), group (u32), the magic 0x51EDA7A0, the payload, a checksum and
//! the size again. Group 0's payloads, joined, are an XML stream that describes everything else: `decoder` programs,
//! channels (`ch`, with `dim`ensions whose `data` names a decoder and one of its variables, an `xform` scale and offset
//! or a lookup into another channel's dimension, and `tag`s such as `core:label` and `core:units`), and `test`s that
//! list the recorded channels (each inheriting a `base` channel and reading the blocks of its `group`). A decoder is a
//! small program run over each block of a group: `read` (a number of 8 to 64 bits, signed, unsigned or float, either
//! byte order, or raw octets), `loop` (until the data ends, or a variable from `start` to `end` by `increment`), `set`
//! (an expression of `$variables`) and `sample` (one row of `v0`, `v1` ...).
//!
//! As Origin: one book; a sheet per test, "Test id <n>_<file name>"; for each channel of the test a column per
//! dimension, long name its `core:label`, units its `core:units`, X when the label is "Time" (and the sheet's first
//! column); user parameter rows "Channel Name" and the dimension's other tags (the name after the namespace); raw values
//! (messages) as lowercase hexadecimal text. Origin pads columns to the channel's output sample count and writes a
//! message column of a multi-channel test into the wrong columns; Sheaf writes the values the blocks hold.

use crate::error::IoError;
use crate::pzfx::{Element, Node, parse_xml};
use sheaf_core::ColumnId;
use sheaf_core::column::{Column, ColumnData, Designation, default_short_name};
use sheaf_core::worksheet::ImportSource;
use sheaf_core::{WindowId, Workbook, Worksheet};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

const MAGIC: u32 = 0x51ED_A7A0;
/// The most rows one channel may give, and the most steps a decoder may take per block.
const MAX_ROWS: usize = 50_000_000;
const MAX_STEPS: usize = 200_000_000;

/// What an SIE file gave.
#[derive(Debug, Clone)]
pub struct SieImport {
    pub workbook: Workbook,
    pub warnings: Vec<String>,
}

/// Whether `bytes` start with an SIE block (its magic at 8).
pub fn looks_like_sie(bytes: &[u8]) -> bool {
    bytes.len() >= 20 && bytes[8..12] == MAGIC.to_be_bytes()
}

/// A decoder variable.
#[derive(Debug, Clone, PartialEq)]
enum Val {
    Num(f64),
    Raw(Vec<u8>),
}

impl Val {
    fn num(&self) -> f64 {
        match self {
            Val::Num(v) => *v,
            Val::Raw(_) => f64::NAN,
        }
    }
}

// ---- expressions: {($size * 0x80) + ($t & 127)}, {!($t & 128)}, {$v0 + 1} ----

fn eval(text: &str, vars: &HashMap<String, Val>) -> f64 {
    let t = text.trim();
    let t = t.strip_prefix('{').and_then(|s| s.strip_suffix('}')).unwrap_or(t);
    let tokens = tokenize(t);
    let mut p = 0;
    let v = expr_or(&tokens, &mut p, vars);
    if v.is_finite() { v } else { 0.0 }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Var(String),
    Op(String),
}

fn tokenize(s: &str) -> Vec<Tok> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i] as char;
        if c.is_whitespace() {
            i += 1;
        } else if c == '$' {
            let start = i + 1;
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(Tok::Var(s[start..i].to_string()));
        } else if c.is_ascii_digit() || (c == '.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) {
            let start = i;
            if s[i..].starts_with("0x") || s[i..].starts_with("0X") {
                i += 2;
                while i < b.len() && b[i].is_ascii_hexdigit() {
                    i += 1;
                }
                out.push(Tok::Num(i64::from_str_radix(&s[start + 2..i], 16).unwrap_or(0) as f64));
            } else {
                while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.' || b[i] == b'e' || b[i] == b'E') {
                    i += 1;
                }
                out.push(Tok::Num(s[start..i].parse().unwrap_or(0.0)));
            }
        } else {
            let two = s.get(i..i + 2).unwrap_or("");
            if matches!(two, "==" | "!=" | "<=" | ">=" | "&&" | "||" | "<<" | ">>") {
                out.push(Tok::Op(two.to_string()));
                i += 2;
            } else {
                out.push(Tok::Op(c.to_string()));
                i += 1;
            }
        }
    }
    out
}

fn is_op(t: &[Tok], p: usize, ops: &[&str]) -> Option<String> {
    match t.get(p) {
        Some(Tok::Op(o)) if ops.contains(&o.as_str()) => Some(o.clone()),
        _ => None,
    }
}

fn expr_or(t: &[Tok], p: &mut usize, v: &HashMap<String, Val>) -> f64 {
    let mut a = expr_and(t, p, v);
    while let Some(op) = is_op(t, *p, &["||", "|"]) {
        *p += 1;
        let b = expr_and(t, p, v);
        a = if op == "||" { f64::from(a != 0.0 || b != 0.0) } else { ((a as i64) | (b as i64)) as f64 };
    }
    a
}

fn expr_and(t: &[Tok], p: &mut usize, v: &HashMap<String, Val>) -> f64 {
    let mut a = expr_cmp(t, p, v);
    while let Some(op) = is_op(t, *p, &["&&", "&"]) {
        *p += 1;
        let b = expr_cmp(t, p, v);
        a = if op == "&&" { f64::from(a != 0.0 && b != 0.0) } else { ((a as i64) & (b as i64)) as f64 };
    }
    a
}

fn expr_cmp(t: &[Tok], p: &mut usize, v: &HashMap<String, Val>) -> f64 {
    let mut a = expr_shift(t, p, v);
    while let Some(op) = is_op(t, *p, &["==", "!=", "<", ">", "<=", ">="]) {
        *p += 1;
        let b = expr_shift(t, p, v);
        a = f64::from(match op.as_str() {
            "==" => a == b,
            "!=" => a != b,
            "<" => a < b,
            ">" => a > b,
            "<=" => a <= b,
            _ => a >= b,
        });
    }
    a
}

fn expr_shift(t: &[Tok], p: &mut usize, v: &HashMap<String, Val>) -> f64 {
    let mut a = expr_add(t, p, v);
    while let Some(op) = is_op(t, *p, &["<<", ">>"]) {
        *p += 1;
        let b = expr_add(t, p, v) as u32 & 63;
        a = if op == "<<" { ((a as i64) << b) as f64 } else { ((a as i64) >> b) as f64 };
    }
    a
}

fn expr_add(t: &[Tok], p: &mut usize, v: &HashMap<String, Val>) -> f64 {
    let mut a = expr_mul(t, p, v);
    while let Some(op) = is_op(t, *p, &["+", "-"]) {
        *p += 1;
        let b = expr_mul(t, p, v);
        a = if op == "+" { a + b } else { a - b };
    }
    a
}

fn expr_mul(t: &[Tok], p: &mut usize, v: &HashMap<String, Val>) -> f64 {
    let mut a = expr_unary(t, p, v);
    while let Some(op) = is_op(t, *p, &["*", "/", "%"]) {
        *p += 1;
        let b = expr_unary(t, p, v);
        a = match op.as_str() {
            "*" => a * b,
            "/" => a / b,
            _ => a % b,
        };
    }
    a
}

fn expr_unary(t: &[Tok], p: &mut usize, v: &HashMap<String, Val>) -> f64 {
    match t.get(*p) {
        Some(Tok::Op(o)) if o == "!" => {
            *p += 1;
            f64::from(expr_unary(t, p, v) == 0.0)
        }
        Some(Tok::Op(o)) if o == "-" => {
            *p += 1;
            -expr_unary(t, p, v)
        }
        Some(Tok::Op(o)) if o == "(" => {
            *p += 1;
            let a = expr_or(t, p, v);
            if is_op(t, *p, &[")"]).is_some() {
                *p += 1;
            }
            a
        }
        Some(Tok::Num(n)) => {
            *p += 1;
            *n
        }
        Some(Tok::Var(name)) => {
            *p += 1;
            v.get(name).map_or(0.0, Val::num)
        }
        _ => {
            *p += 1;
            0.0
        }
    }
}

// ---- the decoder interpreter ----

struct Run<'a> {
    data: &'a [u8],
    at: usize,
    vars: HashMap<String, Val>,
    rows: Vec<BTreeMap<String, Val>>,
    steps: usize,
}

impl Run<'_> {
    /// Runs `e`'s children; `false` when the data ran out or a limit was reached.
    fn block(&mut self, e: &Element) -> bool {
        for c in e.elements() {
            self.steps += 1;
            if self.steps > MAX_STEPS || self.rows.len() > MAX_ROWS {
                return false;
            }
            let ok = match c.name.as_str() {
                "read" => self.read(c),
                "set" => {
                    if let Some(var) = c.attr("var") {
                        let v = eval(c.attr("value").unwrap_or("0"), &self.vars);
                        self.vars.insert(var.to_string(), Val::Num(v));
                    }
                    true
                }
                "sample" => {
                    let row = self
                        .vars
                        .iter()
                        .filter(|(k, _)| k.starts_with('v'))
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    self.rows.push(row);
                    true
                }
                "loop" => self.repeat(c),
                _ => true,
            };
            if !ok {
                return false;
            }
        }
        true
    }

    fn repeat(&mut self, e: &Element) -> bool {
        let var = e.attr("var").map(str::to_string);
        if let (Some(v), Some(s)) = (&var, e.attr("start")) {
            let s = eval(s, &self.vars);
            self.vars.insert(v.clone(), Val::Num(s));
        }
        let inc = e.attr("increment").map_or(1.0, |i| eval(i, &self.vars));
        loop {
            if let (Some(v), Some(end)) = (&var, e.attr("end")) {
                let x = self.vars.get(v).map_or(0.0, Val::num);
                if x >= eval(end, &self.vars) {
                    return true;
                }
            } else if self.at >= self.data.len() {
                return true;
            }
            let before = self.at;
            if !self.block(e) {
                return false;
            }
            if let Some(v) = &var {
                let x = self.vars.get(v).map_or(0.0, Val::num);
                self.vars.insert(v.clone(), Val::Num(x + inc));
            }
            // A loop with no end runs until the data are used up: one whose pass reads nothing would repeat that pass
            // (and its samples) forever. A damaged read inside it did that, sampling until memory ran out (T690).
            if e.attr("end").is_none() && before == self.at {
                return true;
            }
        }
    }

    fn read(&mut self, e: &Element) -> bool {
        let Some(var) = e.attr("var") else { return true };
        if let Some(n) = e.attr("octets") {
            let n = eval(n, &self.vars).max(0.0) as usize;
            let Some(s) = self.data.get(self.at..self.at + n) else { return false };
            self.at += n;
            self.vars.insert(var.to_string(), Val::Raw(s.to_vec()));
            return true;
        }
        let bits: usize = e.attr("bits").and_then(|b| b.trim().parse().ok()).unwrap_or(32);
        let n = bits / 8;
        let Some(s) = self.data.get(self.at..self.at + n) else { return false };
        self.at += n;
        let big = e.attr("endian") == Some("big");
        let mut u: u64 = 0;
        for k in 0..n {
            let byte = if big { s[k] } else { s[n - 1 - k] };
            u = (u << 8) | u64::from(byte);
        }
        let v = match (e.attr("type").unwrap_or("uint"), n) {
            ("float", 4) => f64::from(f32::from_bits(u as u32)),
            ("float", 8) => f64::from_bits(u),
            ("int", 1..=7) => {
                let shift = 64 - bits;
                ((u << shift) as i64 >> shift) as f64
            }
            ("int", _) => u as i64 as f64,
            _ => u as f64,
        };
        self.vars.insert(var.to_string(), Val::Num(v));
        true
    }
}

/// Runs a decoder over one block.
fn decode(decoder: &Element, data: &[u8]) -> Vec<BTreeMap<String, Val>> {
    let mut r = Run { data, at: 0, vars: HashMap::new(), rows: Vec::new(), steps: 0 };
    r.block(decoder);
    r.rows
}

// ---- the metadata ----

#[derive(Debug, Clone, Default)]
struct Dim {
    tags: Vec<(String, String)>,
    /// (decoder id, variable index).
    data: Option<(String, String)>,
    scale: Option<(f64, f64)>,
    /// (channel id, dimension index) of a lookup.
    lookup: Option<(String, usize)>,
}

#[derive(Debug, Clone, Default)]
struct Ch {
    name: String,
    base: Option<String>,
    group: Option<u32>,
    dims: BTreeMap<usize, Dim>,
}

fn text_of(e: &Element) -> String {
    e.children
        .iter()
        .filter_map(|n| if let Node::Text(t) = n { Some(t.as_str()) } else { None })
        .collect::<String>()
        .trim()
        .to_string()
}

fn channel(e: &Element) -> (String, Ch) {
    let mut ch = Ch {
        name: e.attr("name").unwrap_or("").to_string(),
        base: e.attr("base").map(str::to_string),
        group: e.attr("group").and_then(|g| g.trim().parse().ok()),
        dims: BTreeMap::new(),
    };
    for d in e.elements().filter(|d| d.name == "dim") {
        let index = d.attr("index").and_then(|i| i.trim().parse().ok()).unwrap_or(0);
        let mut dim = Dim::default();
        for c in d.elements() {
            match c.name.as_str() {
                "tag" => {
                    if let Some(id) = c.attr("id") {
                        dim.tags.push((id.to_string(), text_of(c)));
                    }
                }
                "data" => dim.data = Some((c.attr("decoder").unwrap_or("").into(), c.attr("v").unwrap_or("0").into())),
                "xform" => {
                    if let Some(ch) = c.attr("index_ch") {
                        let d = c.attr("index_dim").and_then(|i| i.trim().parse().ok()).unwrap_or(0);
                        dim.lookup = Some((ch.to_string(), d));
                    } else {
                        let num = |k: &str, z: f64| c.attr(k).and_then(|v| v.trim().parse().ok()).unwrap_or(z);
                        dim.scale = Some((num("scale", 1.0), num("offset", 0.0)));
                    }
                }
                _ => {}
            }
        }
        ch.dims.insert(index, dim);
    }
    (e.attr("id").unwrap_or("").to_string(), ch)
}

/// A channel with its bases' dimensions filled in (its own win), its name and group kept.
fn resolve(id: &str, chans: &HashMap<String, Ch>, depth: usize) -> Option<Ch> {
    let c = chans.get(id)?;
    let mut out = match (&c.base, depth < 16) {
        (Some(b), true) => resolve(b, chans, depth + 1).unwrap_or_default(),
        _ => Ch::default(),
    };
    for (k, d) in &c.dims {
        out.dims.insert(*k, d.clone());
    }
    if !c.name.is_empty() {
        out.name = c.name.clone();
    }
    if c.group.is_some() {
        out.group = c.group;
    }
    out.base = c.base.clone();
    Some(out)
}

struct Meta {
    decoders: HashMap<String, Element>,
    chans: HashMap<String, Ch>,
    /// Tests in order of first appearance: (id, channel ids).
    tests: Vec<(String, Vec<String>)>,
}

fn metadata(root: &Element) -> Meta {
    let mut m = Meta { decoders: HashMap::new(), chans: HashMap::new(), tests: Vec::new() };
    for e in root.elements() {
        match e.name.as_str() {
            "decoder" => {
                m.decoders.insert(e.attr("id").unwrap_or("").to_string(), e.clone());
            }
            "ch" => {
                let (id, c) = channel(e);
                m.chans.insert(id, c);
            }
            "test" => {
                let id = e.attr("id").unwrap_or("").to_string();
                let k = match m.tests.iter().position(|t| t.0 == id) {
                    Some(k) => k,
                    None => {
                        m.tests.push((id, Vec::new()));
                        m.tests.len() - 1
                    }
                };
                for c in e.elements().filter(|c| c.name == "ch") {
                    let (cid, ch) = channel(c);
                    if !m.tests[k].1.contains(&cid) {
                        m.tests[k].1.push(cid.clone());
                    }
                    m.chans.insert(cid, ch);
                }
            }
            _ => {}
        }
    }
    m
}

/// The values of each dimension of a channel (numbers, or raw bytes), by row.
fn channel_values(
    id: &str,
    m: &Meta,
    blocks: &HashMap<u32, Vec<&[u8]>>,
    cache: &mut HashMap<String, BTreeMap<usize, Vec<Val>>>,
    depth: usize,
) -> BTreeMap<usize, Vec<Val>> {
    if let Some(v) = cache.get(id) {
        return v.clone();
    }
    let mut out = BTreeMap::new();
    let Some(ch) = resolve(id, &m.chans, 0) else { return out };
    let Some(group) = ch.group else { return out };
    let mut rows_by_decoder: HashMap<String, Vec<BTreeMap<String, Val>>> = HashMap::new();
    for (k, d) in &ch.dims {
        let Some((dec, v)) = &d.data else { continue };
        let rows = rows_by_decoder.entry(dec.clone()).or_insert_with(|| {
            let Some(program) = m.decoders.get(dec) else { return Vec::new() };
            let mut rows = Vec::new();
            for b in blocks.get(&group).map(Vec::as_slice).unwrap_or(&[]) {
                rows.extend(decode(program, b));
                if rows.len() > MAX_ROWS {
                    break;
                }
            }
            rows
        });
        let var = format!("v{v}");
        let mut values: Vec<Val> = rows.iter().map(|r| r.get(&var).cloned().unwrap_or(Val::Num(f64::NAN))).collect();
        if let Some((scale, offset)) = d.scale {
            values.iter_mut().for_each(|x| {
                if let Val::Num(n) = x {
                    *n = *n * scale + offset;
                }
            });
        }
        if let Some((lch, ldim)) = &d.lookup
            && depth < 8
        {
            let table = channel_values(lch, m, blocks, cache, depth + 1);
            if let Some(t) = table.get(ldim) {
                values.iter_mut().for_each(|x| {
                    let i = x.num();
                    *x = if i >= 0.0 {
                        t.get(i as usize).cloned().unwrap_or(Val::Num(f64::NAN))
                    } else {
                        Val::Num(f64::NAN)
                    };
                });
            }
        }
        out.insert(*k, values);
    }
    cache.insert(id.to_string(), out.clone());
    out
}

/// Reads an SIE file; `source` is its path (its file name is part of the sheet names).
pub fn read_sie(bytes: &[u8], source: &str) -> Result<SieImport, IoError> {
    let file_name =
        Path::new(source).file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    let mut blocks: HashMap<u32, Vec<&[u8]>> = HashMap::new();
    let mut xml = Vec::new();
    let mut at = 0usize;
    let mut warnings = Vec::new();
    while at + 20 <= bytes.len() {
        let size = u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let group = u32::from_be_bytes(bytes[at + 4..at + 8].try_into().unwrap());
        if bytes[at + 8..at + 12] != MAGIC.to_be_bytes() || size < 20 || at + size > bytes.len() {
            warnings.push(format!("the blocks stop being readable at byte {at}"));
            break;
        }
        let payload = &bytes[at + 12..at + size - 8];
        if group == 0 {
            xml.extend_from_slice(payload);
        } else {
            blocks.entry(group).or_default().push(payload);
        }
        at += size;
    }
    if xml.is_empty() {
        return Err(fail("this is not an SIE file (no metadata block)".into()));
    }
    let mut text = String::from_utf8_lossy(&xml).into_owned();
    if !text.trim_end().ends_with("</sie>") {
        text.push_str("</sie>");
    }
    let root = parse_xml(&text).map_err(|e| fail(format!("the SIE metadata could not be read: {e}")))?;
    let mut m = metadata(&root);
    // As Origin 2016 (measured, T686): tests in id order, whatever their order in the file; sheets numbered from 0.
    m.tests.sort_by_key(|(id, _)| (id.parse::<i64>().is_err(), id.parse::<i64>().unwrap_or(0)));
    let mut cache = HashMap::new();
    let mut sheets = Vec::new();
    for (n, (_, chans)) in m.tests.iter().enumerate() {
        let full = format!("Test id {n}_{file_name}");
        let name: String = full.chars().take(31).collect();
        let mut sheet = Worksheet::new(name.clone());
        // A name cut short keeps the whole one as the sheet's long name (as Origin).
        if name != full {
            sheet.long_name = full;
        }
        for cid in chans {
            let Some(ch) = resolve(cid, &m.chans, 0) else { continue };
            let values = channel_values(cid, &m, &blocks, &mut cache, 0);
            for (k, d) in &ch.dims {
                let tag = |id: &str| d.tags.iter().find(|(t, _)| t == id).map(|(_, v)| v.clone());
                let label = tag("core:label").unwrap_or_default();
                let vals = values.get(k).cloned().unwrap_or_default();
                let data = if vals.iter().any(|v| matches!(v, Val::Raw(_))) {
                    ColumnData::text(
                        vals.iter()
                            .map(|v| match v {
                                Val::Raw(b) => b.iter().map(|x| format!("{x:02x}")).collect(),
                                Val::Num(n) if n.is_nan() => String::new(),
                                Val::Num(n) => n.to_string(),
                            })
                            .collect(),
                    )
                } else {
                    ColumnData::numeric(vals.iter().map(Val::num).collect())
                };
                let at = sheet.columns.len();
                let designation = if at == 0 || label == "Time" { Designation::X } else { Designation::Y };
                let mut col = Column::new(ColumnId(at as u64 + 1), default_short_name(at), designation, data);
                col.long_name = label;
                col.units = tag("core:units").unwrap_or_default();
                col.params.insert("Channel Name".into(), ch.name.clone());
                for (id, v) in &d.tags {
                    if id == "core:label" || id == "core:units" {
                        continue;
                    }
                    let key = id.split_once(':').map_or(id.as_str(), |(_, k)| k).to_string();
                    col.params.insert(key, if v.len() > 100 { String::new() } else { v.clone() });
                }
                sheet.columns.push(col);
            }
        }
        sheets.push(sheet);
    }
    if sheets.iter().all(|s| s.columns.is_empty()) {
        return Err(fail("the file has no test channels".into()));
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.clone();
    workbook.sheets = sheets;
    workbook.source = Some(ImportSource::new(source, "sie"));
    Ok(SieImport { workbook, warnings })
}

#[cfg(test)]
mod tests;
