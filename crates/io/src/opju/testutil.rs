//! Test code that packs a project file the `.opj` writer made as an `.opju` file, so that the two readers can be
//! compared on everything the writer knows. It writes every coding the reader has to know: runs of
//! equal and of different cells, predicted and whole numbers, texts in the pool and in place, LZ4 and
//! plain blocks.

use super::coding::EMPTY;
use crate::opj::dataset::{MISSING, TYPE_MIXED};
use crate::opj::frame::Frames;
use crate::opj::strings::{c_bytes, decode_cp1252};
use crate::opj::tree::{self, TreeFolder};
use crate::opj::window;
use crate::opj::{OpjImport, read_opj_from};
use std::io::{Cursor, Read, Seek};
use std::path::Path;

/// Where the label of a window starts in its `.opj` header.
const LABEL_AT: usize = 195;
/// The preview picture of the test files: not a real picture, only bytes to step over.
const PREVIEW: &[u8] = b"\x89PNG\r\n\x1a\nnot a picture";

pub(crate) fn number(mut n: usize) -> Vec<u8> {
    let mut out = Vec::new();
    while n >= 0x80 {
        out.push((n & 0x7F) as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
    out
}

pub(crate) fn plain(body: &[u8]) -> Vec<u8> {
    if body.is_empty() {
        return vec![0];
    }
    [&number(body.len())[..], body, b"\n"].concat()
}

pub(crate) fn classic(body: &[u8]) -> Vec<u8> {
    if body.is_empty() {
        return EMPTY.to_vec();
    }
    [&(body.len() as u32).to_le_bytes()[..], b"\n", body, b"\n"].concat()
}

pub(crate) fn pack_runs(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut plain_from = 0;
    let mut at = 0;
    let flush = |out: &mut Vec<u8>, part: &[u8]| {
        for chunk in part.chunks(0x7F) {
            out.push(chunk.len() as u8);
            out.extend_from_slice(chunk);
        }
    };
    while at < b.len() {
        let same = b[at..].iter().take_while(|&&x| x == b[at]).count().min(0x3F + 3);
        if same < 3 {
            at += same;
            continue;
        }
        flush(&mut out, &b[plain_from..at]);
        if b[at] == 0 {
            out.push(0x80 | (same - 3) as u8);
        } else {
            out.extend([0xC0 | (same - 3) as u8, b[at]]);
        }
        at += same;
        plain_from = at;
    }
    flush(&mut out, &b[plain_from..]);
    out
}

pub(crate) fn record(body: &[u8]) -> Vec<u8> {
    if body.is_empty() {
        return vec![0];
    }
    let packed = pack_runs(body);
    [&[0x80][..], &number(packed.len()), &packed].concat()
}

/// An LZ4 block of literals, with the repeats of the byte before them as copies.
pub(crate) fn pack_lz4(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let more = |out: &mut Vec<u8>, n: usize| {
        if n >= 15 {
            let mut n = n - 15;
            while n >= 255 {
                out.push(255);
                n -= 255;
            }
            out.push(n as u8);
        }
    };
    let (mut from, mut at) = (0, 1);
    while at < b.len() {
        let same = b[at..].iter().take_while(|&&x| x == b[at - 1]).count();
        // a block ends with literals
        if same < 8 || at + same >= b.len() {
            at += same.max(1);
            continue;
        }
        let literals = at - from;
        out.push(((literals.min(15) as u8) << 4) | (same - 4).min(15) as u8);
        more(&mut out, literals);
        out.extend_from_slice(&b[from..at]);
        out.extend([1, 0]);
        more(&mut out, same - 4);
        at += same;
        from = at;
    }
    let literals = b.len() - from;
    out.push((literals.min(15) as u8) << 4);
    more(&mut out, literals);
    out.extend_from_slice(&b[from..]);
    out
}

/// A number written whole.
fn whole(bits: u64) -> Vec<u8> {
    if bits == MISSING.to_bits() {
        return vec![0x65];
    }
    if bits == 0 {
        return vec![0x64];
    }
    let bytes = bits.to_le_bytes();
    let n = 8 - bytes.iter().take_while(|&&b| b == 0).count();
    [&[(9 * n + 8) as u8][..], &bytes[8 - n..]].concat()
}

/// Different numbers, by the predictor that leaves the fewest bytes.
fn predicted(values: &[u64]) -> Vec<u8> {
    const BITS: u8 = 12;
    let mask = (1usize << BITS) - 1;
    let (mut by_value, mut by_step) = (vec![0u64; mask + 1], vec![0u64; mask + 1]);
    let (mut v_at, mut s_at, mut last) = (0usize, 0usize, 0u64);
    let mut out = vec![BITS];
    for pair in values.chunks(2) {
        let (mut tag, mut bytes) = (0u8, Vec::new());
        for (k, &v) in pair.iter().enumerate() {
            let (a, b) = (v ^ by_value[v_at], v ^ by_step[s_at].wrapping_add(last));
            let (flag, rest) = if b < a { (8u8, b) } else { (0, a) };
            let need = 8 - rest.leading_zeros() as usize / 8;
            let (code, n) = if need == 4 { (4, 5) } else { (need - usize::from(need > 4), need) };
            tag |= (flag | code as u8) << (4 * k);
            bytes.extend_from_slice(&rest.to_le_bytes()[..n]);
            by_value[v_at] = v;
            v_at = ((v_at << 6) ^ (v >> 48) as usize) & mask;
            let step = v.wrapping_sub(last);
            by_step[s_at] = step;
            s_at = ((s_at << 2) ^ (step >> 40) as usize) & mask;
            last = v;
        }
        out.push(tag);
        out.extend(bytes);
    }
    out
}

/// Numbers as runs of equal and runs of different ones.
fn numbers(values: &[u64]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < values.len() {
        let same = values[at..].iter().take_while(|&&v| v == values[at]).count();
        if same > 1 {
            out.extend(number(2 * same));
            out.extend(whole(values[at]));
            at += same;
            continue;
        }
        let rest = &values[at..];
        let n = rest.windows(2).position(|w| w[0] == w[1]).unwrap_or(rest.len());
        out.extend(number(2 * n - 1));
        out.extend(if n == 1 { whole(rest[0]) } else { predicted(&rest[..n]) });
        at += n;
    }
    out
}

enum Cell {
    Number(u64),
    Text(String),
}

/// The texts of a data set and where each starts, counted from 1.
#[derive(Default)]
struct Pool(Vec<u8>);

impl Pool {
    fn place(&mut self, text: &str) -> usize {
        if text.is_empty() {
            return 0;
        }
        self.0.extend_from_slice(text.as_bytes());
        self.0.push(0);
        self.0.len() - text.len()
    }

    /// The storage behind the values: another entry first, then the texts.
    fn storage(&self) -> Vec<u8> {
        if self.0.is_empty() {
            return Vec::new();
        }
        let entry = |name: &[u8], body: &[u8]| {
            let packed = [&(body.len() as u32).to_le_bytes()[..], &pack_lz4(body)].concat();
            [&number(2 * name.len() - 1)[..], name, &[5, 1], &number(packed.len()), &[0], &packed].concat()
        };
        let texts = [&[7u8; 24][..], &self.0].concat();
        [&[1][..], &entry(b"_Storage_Other_", &[9; 60]), &entry(b"_MSER_STRINGS_PSET", &texts)].concat()
    }
}

fn text_cell(text: &str, pool: Option<&mut Pool>) -> Vec<u8> {
    match pool {
        Some(p) => number(p.place(text)),
        None => [&number(text.len())[..], text.as_bytes()].concat(),
    }
}

/// The cells of a text-or-number column: single cells and sections of one kind.
fn mixed(cells: &[Cell], mut pool: Option<&mut Pool>) -> Vec<u8> {
    let mut out = Vec::new();
    let mut at = 0;
    let is_text = |c: &Cell| matches!(c, Cell::Text(_));
    while at < cells.len() {
        let kind = is_text(&cells[at]);
        let run = &cells[at..at + cells[at..].iter().take_while(|c| is_text(c) == kind).count()];
        at += run.len();
        if run.len() > 1 {
            out.extend([0xFF, 0xFF]);
            out.extend(number(run.len()));
            out.push(u8::from(kind));
        } else {
            out.extend([u8::from(kind), 0]);
        }
        let bits: Vec<u64> = run.iter().filter_map(|c| if let Cell::Number(b) = c { Some(*b) } else { None }).collect();
        let texts: Vec<&str> =
            run.iter().filter_map(|c| if let Cell::Text(t) = c { Some(&t[..]) } else { None }).collect();
        match (kind, run.len()) {
            (false, 1) => out.extend(whole(bits[0])),
            (false, _) => out.extend(numbers(&bits)),
            (true, 1) => out.extend(text_cell(texts[0], pool.as_deref_mut())),
            (true, n) if texts.iter().all(|t| *t == texts[0]) => {
                out.extend(number(2 * n));
                out.extend(text_cell(texts[0], pool.as_deref_mut()));
            }
            (true, n) => {
                out.extend(number(2 * n - 1));
                for t in texts {
                    out.extend(text_cell(t, pool.as_deref_mut()));
                }
            }
        }
    }
    out.extend([0xCE, 0xFA]);
    out
}

/// One data set. Every second one has its texts in the pool, every third one does not state the length of its
/// values, in one of the two ways that Origin has for it.
fn data_set(k: usize, header: &[u8], data: &[u8], mask: &[u8]) -> Vec<u8> {
    let kind = u16::from_le_bytes([header[0x16], header[0x17]]);
    let size = usize::from(header[0x3D]).max(1);
    let rows: Vec<&[u8]> = data.chunks_exact(size).collect();
    let bits = |b: &[u8]| u64::from_le_bytes(b[..8].try_into().unwrap());
    let mut pool = Pool::default();
    let pooled = k % 2 == 1;
    let place = pooled.then_some(&mut pool);
    let cells = if kind & TYPE_MIXED != 0 {
        let cells: Vec<Cell> = rows
            .iter()
            .map(|c| if c[0] == 1 { Cell::Text(decode_cp1252(c_bytes(&c[2..]))) } else { Cell::Number(bits(&c[2..])) })
            .collect();
        mixed(&cells, place)
    } else if kind & 0xF0 == 0x20 {
        let mut place = place;
        rows.iter().flat_map(|c| text_cell(&decode_cp1252(c_bytes(c)), place.as_deref_mut())).collect()
    } else {
        assert_eq!(size, 8, "only doubles are packed");
        numbers(&rows.iter().map(|c| bits(c)).collect::<Vec<_>>())
    };
    let values = [&[if pooled { 4 } else { 5 }][..], &number(rows.len()), &cells].concat();
    let stated = [&24u64.to_le_bytes()[..], &(values.len() as u64).to_le_bytes(), &[0x5A; 8]].concat();
    let about = match k % 6 {
        2 => Vec::new(),
        5 => [&24u64.to_le_bytes()[..], &[0x22; 16]].concat(),
        _ => stated,
    };
    let after = [plain(&pool.storage()), vec![0], plain(&pack_runs(mask)), vec![0]].concat();
    [record(header), plain(&about), values, after].concat()
}

fn utf8(b: &[u8]) -> Vec<u8> {
    let mut out = decode_cp1252(c_bytes(b)).into_bytes();
    out.push(0);
    out
}

fn list_end() -> Vec<u8> {
    [&[0][..], &EMPTY].concat()
}

fn window(w: &window::Window) -> Vec<u8> {
    let mut out = record(&w.header[..w.header.len().min(LABEL_AT)]);
    let label = utf8(w.header.get(LABEL_AT..).unwrap_or(&[]));
    out.extend([plain(&label), vec![0, 0]].concat());
    for l in &w.layers {
        out.extend(record(&l.header));
        let name = [l.name.as_bytes(), &[0]].concat();
        out.extend(if l.name.is_empty() { b"\0\n".to_vec() } else { plain(&name) });
        out.extend([0, 0]);
        for (k, a) in l.annotations.iter().enumerate() {
            out.extend(record(&a.header));
            out.push(0);
            if a.header[2] == 6 {
                // a formula or a long name
                out.push(0);
                out.extend(classic(&utf8(&a.block1)));
            } else {
                out.extend(record(&a.block1));
                if a.block1.is_empty() {
                    out.extend(EMPTY);
                }
            }
            let text = if a.block2.is_empty() { Vec::new() } else { utf8(&a.block2) };
            out.extend(match text.len() {
                0 => EMPTY.to_vec(),
                n if n >= 16 && k % 2 == 0 => {
                    let packed = pack_lz4(&text);
                    [&[0x81][..], &number(n), &number(packed.len()), &packed].concat()
                }
                _ => plain(&text),
            });
            out.extend(plain(&pack_runs(&a.block3)));
            out.extend([0, 0]);
        }
        out.extend(list_end());
        for c in &l.columns {
            // the plots of a graph have no texts in their second block
            let note =
                if l.axes.iter().any(|g| !g.is_empty()) || c.note.is_empty() { c.note.clone() } else { utf8(&c.note) };
            out.extend([record(&c.record), vec![0], plain(&pack_runs(&note)), vec![0]].concat());
        }
        out.extend(list_end());
        // the list of newer versions between the columns and the axes
        out.extend(record(&[3; 45]));
        out.extend(list_end());
        for group in &l.axes {
            out.extend(group.iter().flat_map(|b| record(b)));
            out.extend(list_end());
        }
        out.push(0);
    }
    out.extend(list_end());
    out.extend(plain(PREVIEW));
    out
}

fn folder(f: &TreeFolder) -> Vec<u8> {
    let mut times = [0; 32];
    times[16..24].copy_from_slice(&f.created.unwrap_or(0.0).to_le_bytes());
    times[24..32].copy_from_slice(&f.modified.unwrap_or(0.0).to_le_bytes());
    let mut out = [record(&times), vec![0], classic(&[f.name.as_bytes(), &[0]].concat())].concat();
    out.extend(number(2));
    out.extend([plain(b"property\0"), plain(&[1, 2, 3])].concat());
    let entries = f.windows.iter().map(|&w| (0u32, w)).chain(f.notes.iter().map(|&n| (0x0010_0000, n)));
    out.extend(number(2 * (f.windows.len() + f.notes.len())));
    for (kind, at) in entries {
        let entry = [kind.to_le_bytes(), (at as u32).to_le_bytes()].concat();
        out.extend([vec![0], record(&entry), vec![0]].concat());
    }
    out.extend(number(2 * f.folders.len()));
    out.extend(f.folders.iter().flat_map(folder));
    out
}

/// The body of the attribute record with the recalculation table.
fn recalc_table(opj: &[u8]) -> Option<&[u8]> {
    let head = [0x1000u32.to_le_bytes(), 2u32.to_le_bytes()].concat();
    let at = opj.windows(8).rposition(|w| w == head)?;
    let size = u32::from_le_bytes(opj.get(at + 8..at + 12)?.try_into().ok()?) as usize;
    let body = opj[at..].windows(4).position(|w| w == [0x25, 0x11, 0x11, 0x11])? + at;
    opj.get(body..body + size)
}

fn attributes(opj: &[u8]) -> Vec<u8> {
    let one = |index: u32, body: &[u8]| {
        [&0x1000u32.to_le_bytes()[..], &index.to_le_bytes(), &(body.len() as u32).to_le_bytes(), &[0; 16], body]
            .concat()
    };
    let mut out = [&8u32.to_le_bytes()[..], &[0; 8]].concat();
    out.extend(one(1, b"another record"));
    out.extend(one(2, recalc_table(opj).unwrap_or(&[])));
    plain(&pack_runs(&out))
}

fn frames<R: Read + Seek>(f: &mut Frames<R>) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let header = f.block().unwrap();
        if header.is_empty() {
            return out;
        }
        let (data, mask) = (f.block().unwrap(), f.block().unwrap());
        out.push(data_set(out.len(), &header, &data, &mask));
    }
}

/// The project of an `.opj` file as an `.opju` file.
pub(crate) fn opju_from(opj: &[u8]) -> Vec<u8> {
    let mut f = Frames::new(Cursor::new(opj)).unwrap();
    f.line(200).unwrap();
    let version = f.block().unwrap();
    f.block().unwrap();
    let mut out = b"CPYUA 4.3811 180\n".to_vec();
    out.extend([plain(b"head"), b"PrvwOPJU".to_vec(), 77u64.to_le_bytes().to_vec()].concat());
    out.extend([classic(&version), EMPTY.to_vec()].concat());
    out.extend(frames(&mut f).concat());
    out.extend(list_end());

    let (windows, damage) = window::scan(&mut f);
    assert_eq!(damage, None);
    out.push(0);
    out.extend(windows.iter().flat_map(window));
    out.extend(list_end());

    let tail = tree::scan(&mut f, windows.len());
    out.push(0);
    for name in ["XF", "NOTES"] {
        out.extend([name.as_bytes(), b"\n", &3.5f64.to_le_bytes(), b"\n"].concat());
    }
    out.extend(b"\0\n");
    out.extend(EMPTY);
    for n in &tail.notes {
        let (name, text) = n.as_ref().map_or(("ResultsLog", ""), |n| (&n.name[..], &n.text[..]));
        let text = [text.replace('\n', "\r\n").as_bytes(), &[0]].concat();
        out.extend([plain(PREVIEW), record(&[2; 80]), plain(&[name.as_bytes(), &[0]].concat())].concat());
        out.extend(if text.len() > 20 {
            classic(&[&(text.len() as u32).to_le_bytes()[..], &pack_lz4(&text)].concat())
        } else {
            plain(&text)
        });
    }
    out.extend([vec![0], list_end(), vec![0]].concat());
    out.extend([&9u32.to_le_bytes()[..], b"\n"].concat());
    let mut marker = tree::TREE_MARKER.to_vec();
    marker.resize(16, 0);
    out.extend(record(&marker));
    out.extend(folder(&tail.root.unwrap_or_default()));
    // the table of the preview pictures
    out.extend([&[0, 0][..], &1u32.to_le_bytes(), &[0; 8], &16u32.to_le_bytes(), &[0; 16]].concat());
    out.extend(attributes(opj));
    out
}

/// An import without what says from which kind of file it came.
fn content(imp: &OpjImport) -> String {
    let mut imp = imp.clone();
    imp.signature.clear();
    for w in &mut imp.workbooks {
        w.source = None;
    }
    format!("{imp:#?}")
}

/// Packs the `.opj` file as an `.opju` file and checks that both give the same import.
pub(crate) fn assert_same_as_opju(opj: &[u8]) {
    let path = Path::new("same.opj");
    let expected = content(&read_opj_from(Cursor::new(opj.to_vec()), path).unwrap());
    let found = content(&super::read_opju_bytes(&opju_from(opj), path).unwrap());
    if expected != found {
        let (a, b) = expected.lines().zip(found.lines()).find(|(a, b)| a != b).unwrap_or(("", "(the end)"));
        panic!("the .opju import differs from the .opj import:\n  .opj  {a}\n  .opju {b}");
    }
}
