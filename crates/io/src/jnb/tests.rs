use super::*;
use crate::cfb::test_writer::write;

fn i32s(v: &[i32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// A cell slot: a float, empty, short text or (with its text after the slot) long text.
enum Cell<'a> {
    Num(f64),
    Empty,
    Short(&'a str),
    Long(&'a str),
}

fn cells(v: &[Cell]) -> Vec<u8> {
    let mut out = Vec::new();
    for c in v {
        let mut slot = vec![0u8; 16];
        let mut after = Vec::new();
        match c {
            Cell::Num(x) => {
                slot[..8].copy_from_slice(&x.to_le_bytes());
                slot[15] = 22;
            }
            Cell::Empty => slot[15] = 18,
            Cell::Short(t) => {
                slot[..t.len()].copy_from_slice(t.as_bytes());
                slot[15] = t.len() as u8;
            }
            Cell::Long(t) => {
                slot[4..8].copy_from_slice(&(t.len() as i32 + 1).to_le_bytes());
                slot[15] = 32;
                after.extend(t.as_bytes());
                after.push(0);
            }
        }
        out.extend(slot);
        out.extend(after);
    }
    out
}

fn record(kind: u8, body: Vec<u8>) -> Vec<u8> {
    let mut r = vec![kind, 0x20, 0x05, 0x00];
    r.extend((body.len() as i32).to_le_bytes());
    r.extend(body);
    r
}

fn data(col: i32, v: &[Cell]) -> Vec<u8> {
    let mut b = i32s(&[83_914_754, 0, 201_662_592, col, 1_253_511, 0, 6, 0, 0, 0, 0, v.len() as i32 - 1, 0, 0]);
    b.extend(vec![0u8; 16]); // the name slot (tag 0)
    b.extend(cells(v));
    record(1, b)
}

fn name(col: i32, n: &str) -> Vec<u8> {
    let mut b = i32s(&[83_914_754, 0, 8322, 256]);
    let mut field = n.as_bytes().to_vec();
    field.resize(256, 0);
    b.extend(field);
    b.extend(i32s(&[336_003, 16, col]));
    record(2, b)
}

/// A worksheet stream: version (8324 or 8334), type size (16 or 12), the highest column, padding before the first
/// record and the records.
fn stream(version: u16, type_size: i32, max_col: i32, pad: usize, records: &[Vec<u8>]) -> Vec<u8> {
    let mut b = i32s(&[360_704, 0, 28_674, 16]);
    b.extend(b"JSDataWorksheet\0");
    b.extend(version.to_le_bytes());
    b.extend([3, 0]);
    b.extend(type_size.to_le_bytes());
    let (at, next) = match (type_size, version) {
        (16, 8334) => (72, 80),
        (12, 8334) => (68, 76),
        _ => (48, 56),
    };
    b.resize(next, 0);
    b[at..at + 4].copy_from_slice(&max_col.to_le_bytes());
    b.extend(vec![0xAA; pad]);
    for r in records {
        b.extend(r);
    }
    b.extend(record(134, Vec::new()));
    let left = (b.len() - 8) as i32;
    b[4..8].copy_from_slice(&left.to_le_bytes());
    b
}

fn summary(name: &str) -> Vec<u8> {
    let mut s = vec![0x05];
    s.extend(name.as_bytes());
    s.extend(b" Worksheet\0");
    s
}

#[test]
fn an_old_worksheet_as_origin_reads_it() {
    // Three columns (highest index 2): A numbers with an empty cell, named Time; B texts (short and long) and a
    // number, named Label; C without data. The summary names the sheet "Data 1".
    let ws = stream(
        8324,
        16,
        2,
        0,
        &[
            name(0, "Time"),
            data(0, &[Cell::Num(1.5), Cell::Empty, Cell::Num(3.0)]),
            data(1, &[Cell::Short("ab"), Cell::Long("a longer label"), Cell::Num(4.5)]),
            name(1, "Label"),
        ],
    );
    let f = write(&[
        ("/Section 1", None),
        ("/Section 1/JNBContents", Some(ws)),
        ("/Section 1/JNBSummaryInformation", Some(summary("Data 1"))),
    ]);
    assert!(looks_like_jnb(&f));
    let r = read_jnb(&f, "C:/data/old.jnb").unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert_eq!(r.workbook.long_name, "old.jnb");
    let s = &r.workbook.sheets[0];
    assert_eq!((s.name.as_str(), s.columns.len()), ("Data 1", 3));
    let a = &s.columns[0];
    assert_eq!((a.short_name.as_str(), a.designation, a.long_name.as_str()), ("A", Designation::X, "Time"));
    let v = a.numeric().unwrap();
    assert_eq!((v[0], v[2]), (1.5, 3.0));
    assert!(v[1].is_nan());
    let b = &s.columns[1];
    assert_eq!((b.designation, b.long_name.as_str()), (Designation::Y, "Label"));
    assert_eq!(b.cell_text(0), "ab");
    assert_eq!(b.cell_text(1), "a longer label");
    assert_eq!(b.numeric().unwrap()[2], 4.5);
    assert_eq!(s.columns[2].len(), 0);
}

#[test]
fn new_worksheets_in_two_sections() {
    // SigmaPlot 11 streams (8334): type 12 with the first record 4 bytes past the header, type 16 at once.
    let one = stream(8334, 12, 0, 4, &[data(0, &[Cell::Num(2.0), Cell::Num(4.0)])]);
    let two = stream(8334, 16, 1, 0, &[data(1, &[Cell::Num(9.0)]), name(1, "Y")]);
    let f = write(&[
        ("/A", None),
        ("/A/JNBContents", Some(one)),
        ("/A/JNBSummaryInformation", Some(summary("First"))),
        ("/B", None),
        ("/B/JNBContents", Some(two)),
        ("/B/JNBSummaryInformation", Some(summary("Second"))),
    ]);
    let r = read_jnb(&f, "new.jnb").unwrap();
    let names: Vec<&str> = r.workbook.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["First", "Second"]);
    assert_eq!(r.workbook.sheets[0].columns[0].numeric().unwrap(), [2.0, 4.0]);
    let y = &r.workbook.sheets[1].columns[1];
    assert_eq!((y.long_name.as_str(), y.numeric().unwrap()), ("Y", &[9.0][..]));
}

#[test]
fn sections_in_the_compound_files_name_order() {
    // As Origin 2016 (measured, T686): "Section 9" before "Section 10" (shorter names first), "b" before "C" (case
    // ignored), whatever their order in the directory.
    let one = |v: f64| stream(8324, 16, 0, 0, &[data(0, &[Cell::Num(v)])]);
    let f = write(&[
        ("/Section 10", None),
        ("/Section 10/JNBContents", Some(one(10.0))),
        ("/Section 10/JNBSummaryInformation", Some(summary("Ten"))),
        ("/C", None),
        ("/C/JNBContents", Some(one(3.0))),
        ("/C/JNBSummaryInformation", Some(summary("Upper C"))),
        ("/Section 9", None),
        ("/Section 9/JNBContents", Some(one(9.0))),
        ("/Section 9/JNBSummaryInformation", Some(summary("Nine"))),
        ("/b", None),
        ("/b/JNBContents", Some(one(2.0))),
        ("/b/JNBSummaryInformation", Some(summary("Lower b"))),
    ]);
    let r = read_jnb(&f, "order.jnb").unwrap();
    let names: Vec<&str> = r.workbook.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Lower b", "Upper C", "Nine", "Ten"]);
    assert_eq!(r.workbook.sheets[2].columns[0].numeric().unwrap(), [9.0]);
}

#[test]
fn refusals() {
    assert!(!looks_like_jnb(b"not a notebook"));
    assert!(read_jnb(b"not a notebook", "x.jnb").is_err());
    // A type 8 worksheet is not read; with no other worksheet the import fails and says why.
    let ws = stream(8324, 8, 0, 0, &[]);
    let f = write(&[("/S", None), ("/S/JNBContents", Some(ws))]);
    let e = read_jnb(&f, "t8.jnb").unwrap_err().to_string();
    assert!(e.contains("type 8"), "{e}");
}

#[test]
fn a_summary_with_a_latin_1_byte_before_worksheet() {
    // The character dropped before "Worksheet" may be a byte over 0x7F (two bytes once read as text): no panic (T690).
    assert_eq!(sheet_name(b"\x05Data\xffWorksheet\0").as_deref(), Some("Data"));
    assert_eq!(sheet_name(b"\x05Data Worksheet\0").as_deref(), Some("Data"));
}
