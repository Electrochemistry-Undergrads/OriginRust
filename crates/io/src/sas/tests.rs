//! Hand-made sas7bdat files: a header, a meta page of subheaders and data pages, or one mix page.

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
    let base = if wide { 32 } else { 16 };
    let w = if wide { 8 } else { 4 };
    let e = if wide { 24 } else { 12 };
    let mut p = vec![0u8; PAGE];
    p[base..base + 2].copy_from_slice(&kind.to_le_bytes());
    p[base + 2..base + 4].copy_from_slice(&data_rows.to_le_bytes());
    p[base + 4..base + 6].copy_from_slice(&(subs.len() as u16).to_le_bytes());
    let mut end = PAGE;
    for (k, s) in subs.iter().enumerate() {
        end -= s.len().div_ceil(8) * 8;
        p[end..end + s.len()].copy_from_slice(s);
        let at = base + 8 + k * e;
        p[at..at + w].copy_from_slice(&le(end as u64, w));
        p[at + w..at + 2 * w].copy_from_slice(&le(s.len() as u64, w));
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
    // A compressed data set (the RLE marker in the column text) is refused with the reason.
    let cols = cols();
    let mut subs = subheaders(true, &cols, 3, 0);
    subs[2].extend(b"SASYZCRL");
    let f = file(true, &[page(true, 0, &subs, 0, &[])]);
    let e = read_sas(&f, "z.sas7bdat").unwrap_err().to_string();
    assert!(e.contains("compressed"), "{e}");
}
