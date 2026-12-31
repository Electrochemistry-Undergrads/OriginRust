//! Hand-made sas7bdat files: a header, a meta page of subheaders and data pages, or one mix page.

use super::unpack::{rdc, rle};
use super::*;

/// A column: name, label, format, text width (0 for a number) and the width in the row.
struct C {
    name: &'static str,
    label: &'static str,
    format: &'static str,
    text: bool,
    width: usize,
}

fn c(name: &'static str, label: &'static str, format: &'static str, text: bool, width: usize) -> C {
    C { name, label, format, text, width }
}

/// Little-endian integer of `n` bytes.
fn le(v: u64, n: usize) -> Vec<u8> {
    v.to_le_bytes()[..n].to_vec()
}

/// The subheaders describing `cols` (row length, total rows, rows on a mix page).
fn subheaders(wide: bool, cols: &[C], rows: usize, mix_rows: usize) -> Vec<Vec<u8>> {
    let w = if wide { 8 } else { 4 };
    let sig = |s: [u8; 4]| {
        let mut b = s.to_vec();
        if wide {
            b.extend(if s[0] == 0xF7 || s[0] == 0xF6 { [0u8; 4] } else { [0xFF; 4] });
        }
        b
    };
    let row_len: usize = cols.iter().map(|c| c.width).sum();
    let mut rs = sig([0xF7; 4]);
    rs.resize(16 * w, 0);
    rs[5 * w..5 * w + w].copy_from_slice(&le(row_len as u64, w));
    rs[6 * w..6 * w + w].copy_from_slice(&le(rows as u64, w));
    rs[15 * w..15 * w + w].copy_from_slice(&le(mix_rows as u64, w));
    let mut cs = sig([0xF6; 4]);
    cs.extend(le(cols.len() as u64, w));
    cs.resize(3 * w, 0);
    // Column text: names, formats and labels, each 4-byte aligned, offsets after the signature.
    let mut text = sig([0xFD, 0xFF, 0xFF, 0xFF]);
    let mut refs: Vec<[(u16, u16); 3]> = Vec::new();
    for col in cols {
        let mut r = [(0u16, 0u16); 3];
        for (k, s) in [col.name, col.format, col.label].iter().enumerate() {
            let off = (text.len() - w) as u16;
            text.extend(s.as_bytes());
            while !text.len().is_multiple_of(4) {
                text.push(b' ');
            }
            r[k] = (off, s.len() as u16);
        }
        refs.push(r);
    }
    let reference = |b: &mut Vec<u8>, at: usize, (off, len): (u16, u16)| {
        b[at..at + 2].copy_from_slice(&0u16.to_le_bytes());
        b[at + 2..at + 4].copy_from_slice(&off.to_le_bytes());
        b[at + 4..at + 6].copy_from_slice(&len.to_le_bytes());
    };
    let first = if wide { 16 } else { 12 };
    let tail = if wide { 28 } else { 20 };
    let mut names = sig([0xFF; 4]);
    names.resize(first + 8 * cols.len() + tail - first, 0);
    names.resize(tail + 8 * cols.len(), 0);
    for (j, r) in refs.iter().enumerate() {
        reference(&mut names, first + 8 * j, r[0]);
    }
    let e = if wide { 16 } else { 12 };
    let mut attrs = sig([0xFC, 0xFF, 0xFF, 0xFF]);
    attrs.resize(tail + e * cols.len(), 0);
    let mut offset = 0;
    for (j, col) in cols.iter().enumerate() {
        let at = (j + 1) * e;
        attrs[at..at + w].copy_from_slice(&le(offset, w));
        attrs[at + w..at + w + 4].copy_from_slice(&(col.width as u32).to_le_bytes());
        attrs[at + w + 6] = if col.text { 2 } else { 1 };
        offset += col.width as u64;
    }
    let mut out = vec![rs, cs, text, names, attrs];
    let (fa, la) = if wide { (46, 52) } else { (34, 40) };
    for r in &refs {
        let mut fl = sig([0xFE, 0xFB, 0xFF, 0xFF]);
        fl.resize(64, 0);
        reference(&mut fl, fa, r[1]);
        reference(&mut fl, la, r[2]);
        out.push(fl);
    }
    out
}

const PAGE: usize = 4096;

/// A page of `kind` holding `subs` (placed from the end) and `rows` (raw) after the pointer table.
fn page(wide: bool, kind: u16, subs: &[Vec<u8>], data_rows: u16, rows: &[u8]) -> Vec<u8> {
    let plain: Vec<(Vec<u8>, u8, u8)> = subs.iter().map(|s| (s.clone(), 0, 0)).collect();
    page_with(wide, kind, &plain, data_rows, rows)
}

/// `page`, each subheader with its pointer's compression and type bytes (4 and 1 for a compressed row).
fn page_with(wide: bool, kind: u16, subs: &[(Vec<u8>, u8, u8)], data_rows: u16, rows: &[u8]) -> Vec<u8> {
    let base = if wide { 32 } else { 16 };
    let w = if wide { 8 } else { 4 };
    let e = if wide { 24 } else { 12 };
    let mut p = vec![0u8; PAGE];
    p[base..base + 2].copy_from_slice(&kind.to_le_bytes());
    p[base + 2..base + 4].copy_from_slice(&data_rows.to_le_bytes());
    p[base + 4..base + 6].copy_from_slice(&(subs.len() as u16).to_le_bytes());
    let mut end = PAGE;
    for (k, (s, compression, typ)) in subs.iter().enumerate() {
        end -= s.len().div_ceil(8) * 8;
        p[end..end + s.len()].copy_from_slice(s);
        let at = base + 8 + k * e;
        p[at..at + w].copy_from_slice(&le(end as u64, w));
        p[at + w..at + 2 * w].copy_from_slice(&le(s.len() as u64, w));
        p[at + 2 * w] = *compression;
        p[at + 2 * w + 1] = *typ;
    }
    let start = (base + 8 + subs.len() * e).div_ceil(8) * 8;
    p[start..start + rows.len()].copy_from_slice(rows);
    p
}

fn file(wide: bool, pages: &[Vec<u8>]) -> Vec<u8> {
    let a1 = if wide { 4 } else { 0 };
    let header = 1024;
    let mut h = vec![0u8; header];
    if wide {
        h[32] = 0x33;
        h[35] = 0x33;
    }
    h[37] = 1;
    h[84..92].copy_from_slice(b"SAS FILE");
    h[196 + a1..200 + a1].copy_from_slice(&(header as u32).to_le_bytes());
    h[200 + a1..204 + a1].copy_from_slice(&(PAGE as u32).to_le_bytes());
    h[204 + a1..208 + a1].copy_from_slice(&(pages.len() as u32).to_le_bytes());
    for p in pages {
        h.extend(p);
    }
    h
}

/// A row: numbers (width 8 or less: the high bytes of the double) and texts padded with spaces.
fn row(cols: &[C], cells: &[Result<f64, &str>]) -> Vec<u8> {
    let mut r = Vec::new();
    for (col, cell) in cols.iter().zip(cells) {
        match cell {
            Ok(v) => r.extend(&v.to_le_bytes()[8 - col.width..]),
            Err(s) => {
                let mut b = s.as_bytes().to_vec();
                b.resize(col.width, b' ');
                r.extend(b);
            }
        }
    }
    r
}

fn cols() -> Vec<C> {
    vec![
        c("x", "Dose", "", false, 8),
        c("name", "", "", true, 6),
        c("day", "", "DATE", false, 8),
        c("t", "", "TIME", false, 8),
        c("short", "", "", false, 4),
    ]
}

fn check(r: &SasImport) {
    let s = &r.workbook.sheets[0];
    assert_eq!(s.name, "trial");
    let names: Vec<&str> = s.columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names, ["x", "name", "day", "t", "short"]);
    assert_eq!(s.columns[0].comments, "Dose");
    // As Origin 2016 (measured): the first column X, the others Y.
    assert_eq!((s.columns[0].designation, s.columns[1].designation), (Designation::X, Designation::Y));
    assert_eq!(s.columns[0].numeric().unwrap(), [1.5, -2.0, 3.25]);
    assert_eq!((s.columns[1].cell_text(0).as_str(), s.columns[1].cell_text(2).as_str()), ("alpha", "c"));
    // Days from 1960: 0 is 1960-01-01, Origin's day number 2436934.
    assert_eq!(s.columns[2].numeric().unwrap()[0], 2_436_934.0);
    assert_eq!(s.columns[2].format, NumberFormat::Date(DatePattern::default()));
    assert_eq!(s.columns[3].numeric().unwrap()[1], 0.5);
    // A 4-byte number keeps the high 4 bytes of the double: 2.5 is exact.
    assert_eq!(s.columns[4].numeric().unwrap(), [2.5, 0.75, -8.0]);
}

fn data_rows(cols: &[C]) -> Vec<u8> {
    [
        row(cols, &[Ok(1.5), Err("alpha"), Ok(0.0), Ok(3600.0), Ok(2.5)]),
        row(cols, &[Ok(-2.0), Err("b"), Ok(366.0), Ok(43_200.0), Ok(0.75)]),
        row(cols, &[Ok(3.25), Err("c"), Ok(-1.0), Ok(0.0), Ok(-8.0)]),
    ]
    .concat()
}

#[test]
fn a_64_bit_file_with_a_meta_page_and_a_data_page() {
    let cols = cols();
    let subs = subheaders(true, &cols, 3, 0);
    let f = file(true, &[page(true, 0, &subs, 0, &[]), page(true, 256, &[], 3, &data_rows(&cols))]);
    let r = read_sas(&f, "C:/data/trial.sas7bdat").unwrap();
    assert_eq!(r.rows, 3);
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert_eq!(r.workbook.long_name, "trial.sas7bdat");
    check(&r);
}

#[test]
fn a_32_bit_file_with_one_mix_page() {
    let cols = cols();
    let subs = subheaders(false, &cols, 3, 3);
    let f = file(false, &[page(false, 512, &subs, 0, &data_rows(&cols))]);
    let r = read_sas(&f, "trial.sas7bdat").unwrap();
    check(&r);
}

#[test]
fn refusals() {
    assert!(!looks_like_sas(b"not a sas file"));
    assert!(read_sas(&[0u8; 300], "x.sas7bdat").is_err());
}

/// The rows of `cols()` packed by `encode` (one packed subheader per row, the third one left plain), with the marker
/// of the compression in the column text.
fn compressed_file(mark: &[u8], encode: fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
    let cols = cols();
    let rows = data_rows(&cols);
    let len = 34; // the widths of cols(): 8 + 6 + 8 + 8 + 4
    let mut subs = subheaders(true, &cols, 3, 0);
    subs[2].extend(mark);
    let mut entries: Vec<(Vec<u8>, u8, u8)> = subs.into_iter().map(|s| (s, 0, 0)).collect();
    // The column list (FE FF FF FF, the names of the columns, not rows) with compression 0 and type 1 (T669).
    let mut list = vec![0xFE, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
    list.extend([0x20, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00]);
    entries.push((list, 0, 1));
    entries.push((encode(&rows[..len]), 4, 1));
    entries.push((encode(&rows[len..2 * len]), 4, 1));
    entries.push((rows[2 * len..].to_vec(), 0, 1));
    file(true, &[page_with(true, 0, &entries, 0, &[])])
}

/// The row as RLE: literal runs of up to 16 bytes, and runs of 2 to 17 spaces.
fn rle_encode(row: &[u8]) -> Vec<u8> {
    fn flush(out: &mut Vec<u8>, lit: &mut Vec<u8>) {
        if !lit.is_empty() {
            out.push(0x80 | (lit.len() - 1) as u8);
            out.append(lit);
        }
    }
    let (mut out, mut lit) = (Vec::new(), Vec::new());
    let mut i = 0;
    while i < row.len() {
        // Runs of 2 to 17 spaces or zeros, so that the rows come out shorter than a row, as SAS writes them.
        let b = row[i];
        let run = row[i..].iter().take(17).take_while(|&&c| c == b).count();
        if run >= 2 && (b == b' ' || b == 0) {
            flush(&mut out, &mut lit);
            out.push(if b == b' ' { 0xE0 } else { 0xF0 } | (run - 2) as u8);
            i += run;
        } else {
            lit.push(row[i]);
            if lit.len() == 16 {
                flush(&mut out, &mut lit);
            }
            i += 1;
        }
    }
    flush(&mut out, &mut lit);
    out
}

/// The row as RDC: a run of 3 to 18 equal bytes (command 0), and literal bytes otherwise; a control word for each 16
/// items, read from the top bit down, with a bit of 1 for a run and 0 for a literal (as SAS writes them, T669).
fn rdc_encode(row: &[u8]) -> Vec<u8> {
    let mut items: Vec<(bool, Vec<u8>)> = Vec::new();
    let mut i = 0;
    while i < row.len() {
        let b = row[i];
        let run = row[i..].iter().take(18).take_while(|&&c| c == b).count();
        if run >= 3 {
            items.push((true, vec![(run - 3) as u8, b]));
            i += run;
        } else {
            items.push((false, vec![b]));
            i += 1;
        }
    }
    let mut out = Vec::new();
    for group in items.chunks(16) {
        let ctrl =
            group.iter().enumerate().fold(0u16, |c, (k, (run, _))| if *run { c | (1u16 << (15 - k)) } else { c });
        out.extend(ctrl.to_be_bytes());
        for (_, payload) in group {
            out.extend(payload);
        }
    }
    out
}

#[test]
fn a_compressed_file_with_rle_rows_reads_its_rows() {
    let r = read_sas(&compressed_file(b"SASYZCRL", rle_encode), "trial.sas7bdat").unwrap();
    assert_eq!(r.rows, 3);
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    check(&r);
}

#[test]
fn a_compressed_file_with_rdc_rows_reads_its_rows() {
    let r = read_sas(&compressed_file(b"SASYZCR2", rdc_encode), "trial.sas7bdat").unwrap();
    assert_eq!(r.rows, 3);
    check(&r);
}

/// Turns a file of `file` into a big-endian one: the numbers of the header, the pages, their pointers and their plain
/// subheaders, and the signatures as big-endian files hold them. Rows are left alone (`big_rows` turns them).
fn to_big(f: &mut [u8], wide: bool) {
    let (a1, w, base, e) = if wide { (4, 8, 32, 24) } else { (0, 4, 16, 12) };
    let mut fields = vec![(196 + a1, 4), (200 + a1, 4), (204 + a1, w)];
    f[37] = 0;
    let word = |f: &[u8], at: usize, n: usize| f[at..at + n].iter().rev().fold(0usize, |a, &c| a << 8 | usize::from(c));
    let mut signatures = Vec::new();
    for page in (1024..f.len()).step_by(PAGE) {
        fields.extend([(page + base, 2), (page + base + 2, 2), (page + base + 4, 2)]);
        for k in 0..word(f, page + base + 4, 2) {
            let at = page + base + 8 + k * e;
            fields.extend([(at, w), (at + w, w)]);
            if f[at + 2 * w] != 0 || f[at + 2 * w + 1] != 0 {
                continue;
            }
            let (s, len) = (page + word(f, at, w), word(f, at + w, w));
            signatures.push(s);
            let first = if wide { 16 } else { 12 };
            let refs = |at: usize| [(at, 2), (at + 2, 2), (at + 4, 2)];
            match f[s..s + 2] {
                [0xF7, _] => fields.extend([(s + 5 * w, w), (s + 6 * w, w), (s + 15 * w, w)]),
                [0xF6, _] => fields.push((s + w, w)),
                [0xFF, _] => (first..len - 8).step_by(8).for_each(|o| fields.extend(refs(s + o))),
                [0xFC, _] => {
                    (first..len - first).step_by(first).for_each(|o| fields.extend([(s + o, w), (s + o + w, 4)]))
                }
                [0xFE, 0xFB] => [2, 8].iter().for_each(|o| fields.extend(refs(s + if wide { 44 } else { 32 } + o))),
                _ => {}
            }
        }
    }
    for (at, n) in fields {
        f[at..at + n].reverse();
    }
    for s in signatures {
        if !matches!(f[s], 0xF7 | 0xF6) {
            f[s..s + w].reverse();
        } else if wide {
            f[s + 4..s + 8].copy_from_slice(&[0xFF, 0xFF, 0xFB, 0xFE]);
        }
    }
}

/// The rows of `cols()` with their numbers big-endian.
fn big_rows(cols: &[C]) -> Vec<u8> {
    let mut rows = data_rows(cols);
    for row in rows.chunks_mut(34) {
        let mut at = 0;
        for c in cols {
            if !c.text {
                row[at..at + c.width].reverse();
            }
            at += c.width;
        }
    }
    rows
}

#[test]
fn big_endian_files_with_plain_and_packed_rows() {
    let cols = cols();
    let rows = big_rows(&cols);
    for wide in [false, true] {
        let mut f = file(wide, &[page(wide, 512, &subheaders(wide, &cols, 3, 3), 0, &rows)]);
        to_big(&mut f, wide);
        check(&read_sas(&f, "trial.sas7bdat").unwrap());
        for (mark, encode) in [(b"SASYZCRL", rle_encode as fn(&[u8]) -> Vec<u8>), (b"SASYZCR2", rdc_encode)] {
            let mut subs = subheaders(wide, &cols, 3, 0);
            subs[2].extend(mark);
            let mut entries: Vec<(Vec<u8>, u8, u8)> = subs.into_iter().map(|s| (s, 0, 0)).collect();
            // The column list, with a pointer as a row has: not a row.
            let mut list = vec![0xFF; if wide { 7 } else { 3 }];
            list.extend([0xFE, 0, 0, 0, 0]);
            entries.push((list, 0, 1));
            entries.extend(rows.chunks(34).take(2).map(|r| (encode(r), 4, 1)));
            entries.push((rows[68..].to_vec(), 0, 1));
            let mut f = file(wide, &[page_with(wide, 0, &entries, 0, &[])]);
            to_big(&mut f, wide);
            let r = read_sas(&f, "trial.sas7bdat").unwrap();
            assert!(r.warnings.is_empty(), "{:?}", r.warnings);
            check(&r);
        }
    }
}

#[test]
fn a_damaged_packed_row_is_an_error_naming_it() {
    let cols = cols();
    let mut subs = subheaders(true, &cols, 1, 0);
    subs[2].extend(b"SASYZCRL");
    let mut entries: Vec<(Vec<u8>, u8, u8)> = subs.into_iter().map(|s| (s, 0, 0)).collect();
    // A literal run of 16 bytes with 3 there: the row cannot unpack.
    entries.push((vec![0x8F, 1, 2, 3], 4, 1));
    let f = file(true, &[page_with(true, 0, &entries, 0, &[])]);
    let e = read_sas(&f, "z.sas7bdat").unwrap_err().to_string();
    assert!(e.contains("row 1") && e.contains("unpack"), "{e}");
}

#[test]
fn a_packed_row_longer_than_the_row_is_an_error() {
    let cols = cols();
    let mut subs = subheaders(true, &cols, 1, 0);
    subs[2].extend(b"SASYZCR2");
    let mut entries: Vec<(Vec<u8>, u8, u8)> = subs.into_iter().map(|s| (s, 0, 0)).collect();
    entries.push((vec![0u8; 40], 4, 1));
    let f = file(true, &[page_with(true, 0, &entries, 0, &[])]);
    let e = read_sas(&f, "z.sas7bdat").unwrap_err().to_string();
    assert!(e.contains("longer"), "{e}");
}

#[test]
fn rle_commands() {
    // Literal bytes: 0x80 | n - 1 copies n bytes.
    assert_eq!(rle(&[0x81, b'a', b'b'], 2), Some(b"ab".to_vec()));
    // 0x00: next + 64 + low * 256 literal bytes (64 here).
    let mut input = vec![0x00, 0x00];
    input.extend(0..64u8);
    assert_eq!(rle(&input, 64), Some((0..64u8).collect()));
    // 0x10: next + 64 + 4096 + low * 256 literal bytes (4160 here).
    let big: Vec<u8> = (0..4160).map(|k| k as u8).collect();
    let mut input = vec![0x10, 0x00];
    input.extend(&big);
    assert_eq!(rle(&input, 4160), Some(big));
    // 0x20: low + 96 literal bytes.
    let mut input = vec![0x21];
    input.extend(0..97u8);
    assert_eq!(rle(&input, 97), Some((0..97u8).collect()));
    // 0x40: next + 18 + low * 256 copies of the byte after the count: low 1 and next 0 give 274.
    assert_eq!(rle(&[0x41, 0x00, b'x'], 274), Some(vec![b'x'; 274]));
    // 0x50, 0x60, 0x70: 17 '@', spaces or zeros.
    assert_eq!(rle(&[0x50, 0x00], 17), Some(vec![b'@'; 17]));
    assert_eq!(rle(&[0x60, 0x00], 17), Some(vec![b' '; 17]));
    assert_eq!(rle(&[0x70, 0x00], 17), Some(vec![0u8; 17]));
    // 0x91: low + 17 literal bytes (18 here); 0xA0: low + 33 (33 here); 0xB0: low + 49 (49 here).
    let mut input = vec![0x91];
    input.extend(0..18u8);
    assert_eq!(rle(&input, 18), Some((0..18u8).collect()));
    let mut input = vec![0xA0];
    input.extend(0..33u8);
    assert_eq!(rle(&input, 33), Some((0..33u8).collect()));
    let mut input = vec![0xB0];
    input.extend(0..49u8);
    assert_eq!(rle(&input, 49), Some((0..49u8).collect()));
    // 0xC1: the byte after it, low + 3 times (4 here); 0xD0, 0xE0, 0xF0: '@', spaces or zeros, low + 2 times.
    assert_eq!(rle(&[0xC1, b'z'], 4), Some(vec![b'z'; 4]));
    assert_eq!(rle(&[0xD0], 2), Some(vec![b'@'; 2]));
    assert_eq!(rle(&[0xE0], 2), Some(vec![b' '; 2]));
    assert_eq!(rle(&[0xF0], 2), Some(vec![0u8; 2]));
    // Damage: command 3 is not one, a run past the row, a short row, a count or byte cut off.
    assert_eq!(rle(&[0x30], 1), None);
    assert_eq!(rle(&[0x81, b'a', b'b'], 1), None);
    assert_eq!(rle(&[0x81, b'a', b'b'], 3), None);
    assert_eq!(rle(&[0x81, b'a'], 2), None);
    assert_eq!(rle(&[0x40], 1), None);
    assert_eq!(rle(&[0x41, 0x00], 274), None);
    assert_eq!(rle(&[0xC1, b'z'], 3), None);
}

#[test]
fn rdc_commands() {
    // A control bit of 0 is a literal byte: [0x00, 0x00] takes the next byte as it is.
    assert_eq!(rdc(&[0x00, 0x00, b'a'], 1), Some(b"a".to_vec()));
    assert_eq!(rdc(&[0x00, 0x00, b'a', b'b', b'c'], 3), Some(b"abc".to_vec()));
    // A control bit of 1 (top bit 0x80) is a command: command 0 with low 5 repeats the byte after it 5 + 3 times.
    assert_eq!(rdc(&[0x80, 0x00, 0x05, b'q'], 8), Some(vec![b'q'; 8]));
    // Command 1 with low 2 and high 0: low + high * 16 + 19 copies (21), of the byte after the high byte.
    assert_eq!(rdc(&[0x80, 0x00, 0x12, 0x00, b'k'], 21), Some(vec![b'k'; 21]));
    // The same with high 1: 2 + 16 + 19 = 37.
    assert_eq!(rdc(&[0x80, 0x00, 0x12, 0x01, b'k'], 37), Some(vec![b'k'; 37]));
    // Command 2: three literals (bits 0 0 0), then a copy 3 bytes back (low 0, high 0) of 0 + 16 bytes, which overlaps
    // itself.
    assert_eq!(rdc(&[0x10, 0x00, b'a', b'b', b'c', 0x20, 0x00, 0x00], 19), Some(b"abc".repeat(7)[..19].to_vec()));
    // Commands 3 to 15: the command is the length: 5 bytes copied 3 back.
    assert_eq!(rdc(&[0x10, 0x00, b'a', b'b', b'c', 0x50, 0x00], 8), Some(b"abcabcab".to_vec()));
    // A new control word after 16 bits: sixteen literals, then a literal from the next word.
    let mut input = vec![0x00, 0x00];
    input.extend(0..16u8);
    input.extend([0x00, 0x00, 99]);
    let mut want: Vec<u8> = (0..16).collect();
    want.push(99);
    assert_eq!(rdc(&input, 17), Some(want));
    // Damage: a copy before the start, a run past the row, a control word or byte cut off.
    assert_eq!(rdc(&[0x80, 0x00, 0x20, 0x00, 0x00], 3), None);
    assert_eq!(rdc(&[0x80, 0x00], 1), None);
    assert_eq!(rdc(&[0x10, 0x00, b'a', b'b', b'c', 0x50, 0x00], 5), None);
    assert_eq!(rdc(&[0x00, 0x00, b'a'], 2), None);
    // Input left over once the row is full: a stream of more than one row is damaged, not cut short (T669).
    assert_eq!(rdc(&[0x00, 0x00, b'a', b'b'], 1), None);
    assert_eq!(rdc(&[0x80, 0x00, 0x05, b'q', b'z'], 8), None);
}

/// A file of one meta page whose `n` packed rows all point at the same packed bytes.
fn aliased_file(mut subs: Vec<Vec<u8>>, packed: Vec<u8>, n: usize) -> Vec<u8> {
    subs[2].extend(b"SASYZCRL");
    let mut entries: Vec<(Vec<u8>, u8, u8)> = subs.into_iter().map(|s| (s, 0, 0)).collect();
    let first = 40 + 24 * entries.len();
    entries.push((packed, 4, 1));
    entries.extend((1..n).map(|_| (vec![0], 4, 1)));
    let mut p = page_with(true, 0, &entries, 0, &[]);
    for k in 1..n {
        p.copy_within(first..first + 24, first + 24 * k);
    }
    file(true, &[p])
}

/// The row length of the hostile files.
const MIB: usize = 1 << 20;

/// `MIB` letters A as RLE (command 4: 18 to 4113 copies).
fn letters() -> Vec<u8> {
    let mut b = [0x4F, 0xFF, b'A'].repeat(MIB / 4113);
    let rest = MIB % 4113 - 18;
    b.extend([0x40 | (rest / 256) as u8, (rest % 256) as u8, b'A']);
    assert_eq!(rle(&b, MIB), Some(vec![b'A'; MIB]));
    b
}

#[test]
fn a_hostile_file_of_text_is_refused() {
    // Ten rows of 1 MiB of text from the same packed bytes: far more than 1024 times the file of 5 KB.
    let cols = vec![c("t", "", "", true, MIB)];
    let read = |n: usize| read_sas(&aliased_file(subheaders(true, &cols, n, 0), letters(), n), "z.sas7bdat");
    let e = read(10).unwrap_err().to_string();
    assert!(e.contains("cells") && e.contains("too many"), "{e}");
    // Two such rows are within the limit.
    assert_eq!(read(2).unwrap().rows, 2);
}

#[test]
fn a_hostile_file_of_short_texts_is_refused() {
    // 1000 text columns of one character, and 640 rows from the same 3 packed bytes on each page: a file of 42 KB. The
    // characters and numbers alone are 6 MB, within the limit of 43 MB, but as cells they take about 60 MB.
    let names = |n: usize| (0..n).map(|_| c("", "", "", true, 1)).collect::<Vec<_>>();
    let mut subs = subheaders(true, &names(1), 640, 0);
    subs.truncate(3);
    subs[0][40..48].copy_from_slice(&le(1000, 8));
    subs[1][8..16].copy_from_slice(&le(1000, 8));
    subs[2].extend(b"SASYZCRL");
    let mut pages = vec![page(true, 0, &subs, 0, &[])];
    for k in 0..5u64 {
        let mut attrs = subheaders(true, &names(200), 1, 0).swap_remove(4);
        for j in 0..200u64 {
            let at = 16 * (j as usize + 1);
            attrs[at..at + 8].copy_from_slice(&le(200 * k + j, 8));
        }
        pages.push(page(true, 0, &[attrs], 0, &[]));
    }
    let row = [0x43, 0xD6, b'A'];
    assert_eq!(rle(&row, 1000), Some(vec![b'A'; 1000]));
    let read = |data_pages: usize| {
        let mut entries = vec![(row.to_vec(), 4, 1)];
        entries.extend((1..160).map(|_| (Vec::new(), 4, 1)));
        let mut p = page_with(true, 0, &entries, 0, &[]);
        for k in 1..160 {
            p.copy_within(40..64, 40 + 24 * k);
        }
        let all: Vec<_> = pages.iter().cloned().chain(std::iter::repeat_n(p, data_pages)).collect();
        read_sas(&file(true, &all), "z.sas7bdat")
    };
    let e = read(4).map(|r| r.rows).unwrap_err().to_string();
    assert!(e.contains("cells") && e.contains("too many"), "{e}");
    // One such page is within the limit.
    assert_eq!(read(1).unwrap().rows, 160);
}

#[test]
fn a_hostile_file_of_blanks_is_refused() {
    // Blank rows leave nothing in memory, but 20 of them from the same 512 bytes are more than any packing gives.
    let cols = vec![c("t", "", "", true, MIB)];
    let mut blank = [0x6F, 0xFF].repeat(MIB / 4112);
    blank.push(0xE0 | (MIB % 4112 - 2) as u8);
    assert_eq!(rle(&blank, MIB), Some(vec![b' '; MIB]));
    let e = read_sas(&aliased_file(subheaders(true, &cols, 20, 0), blank, 20), "z.sas7bdat").unwrap_err().to_string();
    assert!(e.contains("unpack to more than"), "{e}");
}

#[test]
fn overlapping_columns_of_a_compressed_file_are_refused() {
    // Two text columns that both take the whole row would keep each unpacked byte twice.
    let cols = vec![c("a", "", "", true, MIB), c("b", "", "", true, MIB)];
    let mut subs = subheaders(true, &cols, 1, 0);
    subs[0][40..48].copy_from_slice(&le(MIB as u64, 8));
    subs[4][32..40].copy_from_slice(&le(0, 8));
    let e = read_sas(&aliased_file(subs, letters(), 1), "z.sas7bdat").unwrap_err().to_string();
    assert!(e.contains("wide together"), "{e}");
}

#[test]
fn wide_blank_rows_far_larger_than_the_file_are_read() {
    // A number and ten empty text columns of 32767 bytes: 100 rows of 327,678 bytes in a file of 25 KB.
    let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];
    let mut cols = vec![c("x", "", "", false, 8)];
    cols.extend(names.map(|n| c(n, "", "", true, 32_767)));
    let mut subs = subheaders(true, &cols, 100, 0);
    subs[2].extend(b"SASYZCRL");
    let mut pages = vec![page(true, 0, &subs, 0, &[])];
    for p in 0..5 {
        let rows: Vec<(Vec<u8>, u8, u8)> = (0..20)
            .map(|r| {
                let mut b = vec![0x87];
                b.extend(f64::from(20 * p + r).to_le_bytes());
                b.extend([0x6F, 0xFF].repeat(327_670 / 4112));
                let rest = 327_670 % 4112 - 17;
                b.extend([0x60 | (rest / 256) as u8, (rest % 256) as u8]);
                (b, 4, 1)
            })
            .collect();
        pages.push(page_with(true, 0, &rows, 0, &[]));
    }
    let f = file(true, &pages);
    assert!(100 * 327_678 > 1024 * f.len());
    let r = read_sas(&f, "wide.sas7bdat").unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    let s = &r.workbook.sheets[0];
    assert_eq!(s.columns[0].numeric().unwrap(), (0..100).map(f64::from).collect::<Vec<_>>());
    // A blank text is an empty cell, shown as a missing value.
    assert_eq!(s.columns[10].cell_text(99), "--");
}

#[test]
fn a_plain_row_that_starts_like_a_signature_is_a_row() {
    // 0.9999999999999999 is FF FF FF FF FF FF EF 3F: its first 4 bytes are those of the column names signature.
    let cols = cols();
    let x = 0.999_999_999_999_999_9;
    let plain = row(&cols, &[Ok(x), Err("alpha"), Ok(0.0), Ok(3600.0), Ok(2.5)]);
    assert_eq!(plain[..4], [0xFF; 4]);
    let mut subs = subheaders(true, &cols, 2, 0);
    subs[2].extend(b"SASYZCR2");
    let mut entries: Vec<(Vec<u8>, u8, u8)> = subs.into_iter().map(|s| (s, 0, 0)).collect();
    entries.push((plain, 0, 1));
    entries.push((rdc_encode(&data_rows(&cols)[..34]), 4, 1));
    let r = read_sas(&file(true, &[page_with(true, 0, &entries, 0, &[])]), "trial.sas7bdat").unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert_eq!(r.workbook.sheets[0].columns[0].numeric().unwrap(), [x, 1.5]);
}

#[test]
fn a_data_page_with_packed_rows_gives_no_raw_rows() {
    // The data page's pointer table is read as the packed row, not as 3 raw rows of pointer bytes; a mix page's free
    // space is not read as the 3 raw rows a mix page may hold (T669).
    let cols = cols();
    let rows = data_rows(&cols);
    for (kind, mix_rows) in [(256, 0), (512, 3), (640, 3)] {
        let mut subs = subheaders(true, &cols, 3, mix_rows);
        subs[2].extend(b"SASYZCRL");
        let meta: Vec<(Vec<u8>, u8, u8)> = subs.into_iter().map(|s| (s, 0, 0)).collect();
        let read = |packed: usize| {
            let data: Vec<_> = rows.chunks(34).take(packed).map(|r| (rle_encode(r), 4, 1)).collect();
            let f = file(true, &[page_with(true, 0, &meta, 0, &[]), page_with(true, kind, &data, 3, &[])]);
            read_sas(&f, "trial.sas7bdat").unwrap()
        };
        let r = read(1);
        assert_eq!(r.rows, 1, "kind {kind}");
        assert_eq!(r.workbook.sheets[0].columns[0].numeric().unwrap(), [1.5]);
        assert_eq!(r.warnings.len(), 1, "{:?}", r.warnings);
        // All the rows packed: they are all there, and nothing is missing.
        let r = read(3);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        check(&r);
    }
}

#[test]
fn damaged_packed_rows_never_panic() {
    // A fixed pseudo-random stream of bytes: every input unpacks or gives None, and the loops end.
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    for round in 0..3000usize {
        let input: Vec<u8> = (0..round % 80)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                seed as u8
            })
            .collect();
        for n in [0usize, 1, 7, 34, 300] {
            if let Some(v) = rle(&input, n) {
                assert_eq!(v.len(), n);
            }
            if let Some(v) = rdc(&input, n) {
                assert_eq!(v.len(), n);
            }
        }
    }
}
