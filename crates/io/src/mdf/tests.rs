use super::*;

/// A conversion: unit, formula ID and the bytes after the 46-byte CC header.
struct Cc {
    unit: &'static str,
    id: u16,
    n: u16,
    params: Vec<u8>,
}

fn linear(unit: &'static str, p1: f64, p2: f64) -> Cc {
    Cc { unit, id: 0, n: 2, params: [p1, p2].iter().flat_map(|v| v.to_le_bytes()).collect() }
}

fn params(unit: &'static str, id: u16, v: &[f64]) -> Cc {
    Cc { unit, id, n: v.len() as u16, params: v.iter().flat_map(|x| x.to_le_bytes()).collect() }
}

struct Cn {
    master: bool,
    short: &'static str,
    long: &'static str,
    comment: &'static str,
    first_bit: u16,
    bits: u16,
    data_type: u16,
    cc: Option<Cc>,
}

fn cn(short: &'static str, first_bit: u16, bits: u16, data_type: u16, cc: Option<Cc>) -> Cn {
    Cn { master: false, short, long: "", comment: "", first_bit, bits, data_type, cc }
}

fn time(first_bit: u16) -> Cn {
    Cn {
        master: true,
        short: "Time",
        long: "",
        comment: "",
        first_bit,
        bits: 32,
        data_type: 2,
        cc: Some(params("s", 65535, &[])),
    }
}

struct Cg {
    id: u16,
    size: u16,
    records: usize,
    channels: Vec<Cn>,
}

/// One DG: record IDs, channel groups and the raw data block.
struct Dg {
    ids: u16,
    groups: Vec<Cg>,
    data: Vec<u8>,
}

fn put(out: &mut Vec<u8>, b: &[u8]) -> u32 {
    let at = out.len() as u32;
    out.extend(b);
    at
}

fn tx(out: &mut Vec<u8>, s: &str) -> u32 {
    if s.is_empty() {
        return 0;
    }
    let mut b = b"TX".to_vec();
    b.extend(((s.len() + 5) as u16).to_le_bytes());
    b.extend(s.as_bytes());
    b.push(0);
    put(out, &b)
}

fn fixed_bytes(s: &str, n: usize) -> Vec<u8> {
    let mut b = s.as_bytes().to_vec();
    b.resize(n, 0);
    b
}

/// An MDF 3.00 file of the given data groups.
fn mdf(dgs: Vec<Dg>) -> Vec<u8> {
    let mut out = fixed_bytes("MDF     ", 8);
    out.extend(fixed_bytes("3.00    ", 8));
    out.extend(fixed_bytes("Sheaf   ", 8));
    out.extend([0, 0, 0, 0, 0x2C, 0x01, 0, 0]);
    out.resize(64, 0);
    let mut hd = b"HD".to_vec();
    hd.extend(164u16.to_le_bytes());
    hd.resize(164, 0);
    out.extend(hd);
    let mut next_dg = 0u32;
    let count = dgs.len() as u16;
    for dg in dgs.into_iter().rev() {
        let data = put(&mut out, &dg.data);
        let mut next_cg = 0u32;
        let ngroups = dg.groups.len() as u16;
        for g in dg.groups.into_iter().rev() {
            let mut next_cn = 0u32;
            for c in g.channels.into_iter().rev() {
                let cc = match &c.cc {
                    None => 0,
                    Some(cc) => {
                        let mut b = b"CC".to_vec();
                        b.extend(((46 + cc.params.len()) as u16).to_le_bytes());
                        b.extend([0u8; 18]);
                        b.extend(fixed_bytes(cc.unit, 20));
                        b.extend(cc.id.to_le_bytes());
                        b.extend(cc.n.to_le_bytes());
                        b.extend(&cc.params);
                        put(&mut out, &b)
                    }
                };
                let comment = tx(&mut out, c.comment);
                let long = tx(&mut out, c.long);
                let mut b = b"CN".to_vec();
                b.extend(228u16.to_le_bytes());
                for link in [next_cn, cc, 0, 0, comment] {
                    b.extend(link.to_le_bytes());
                }
                b.extend(u16::from(c.master).to_le_bytes());
                b.extend(fixed_bytes(c.short, 32));
                b.extend(fixed_bytes(&format!("{} description", c.short), 128));
                b.extend(c.first_bit.to_le_bytes());
                b.extend(c.bits.to_le_bytes());
                b.extend(c.data_type.to_le_bytes());
                b.extend([0u8; 18]);
                b.extend(0.01f64.to_le_bytes());
                b.extend(long.to_le_bytes());
                b.extend(0u32.to_le_bytes());
                b.extend(0u16.to_le_bytes());
                next_cn = put(&mut out, &b);
            }
            let mut b = b"CG".to_vec();
            b.extend(26u16.to_le_bytes());
            for link in [next_cg, next_cn, 0] {
                b.extend(link.to_le_bytes());
            }
            b.extend(g.id.to_le_bytes());
            b.extend(0u16.to_le_bytes());
            b.extend(g.size.to_le_bytes());
            b.extend((g.records as u32).to_le_bytes());
            next_cg = put(&mut out, &b);
        }
        let mut b = b"DG".to_vec();
        b.extend(28u16.to_le_bytes());
        for link in [next_dg, next_cg, 0, data] {
            b.extend(link.to_le_bytes());
        }
        b.extend(ngroups.to_le_bytes());
        b.extend(dg.ids.to_le_bytes());
        b.extend([0u8; 4]);
        next_dg = put(&mut out, &b);
    }
    out[68..72].copy_from_slice(&next_dg.to_le_bytes());
    out[80..82].copy_from_slice(&count.to_le_bytes());
    out
}

fn records(rows: &[&[u8]]) -> Vec<u8> {
    rows.concat()
}

fn f32s(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn col(r: &MdfImport, c: usize) -> &Column {
    &r.workbook.sheets[0].columns[c]
}

#[test]
fn channels_as_origin_lays_out_its_sample() {
    // As Origin 2016 read its INCA sample: one sheet named after the file, each group's value channel then its Time
    // as X; the long name from the long-name TX ("...Svt_Hold_Crnt_A_BU(s)" where the short name is cut at 31),
    // units from the CC ("km", "s"), no comment; float32 values as stored.
    let rows: Vec<Vec<u8>> =
        [(0.0156f32, 10475.0f32), (0.073, 10475.0), (0.1, 10476.0)].iter().map(|(t, v)| f32s(&[*t, *v])).collect();
    let mut value = cn("Scn_GP_Distan", 32, 32, 2, Some(linear("km", 0.0, 1.0)));
    value.long = "V_D6N32@@_@50_3A10.Scn_GP_Distance";
    let rows2: Vec<Vec<u8>> = [(0.008f32, 21.5f32), (0.07, 22.0)].iter().map(|(t, v)| f32s(&[*t, *v])).collect();
    let f = mdf(vec![
        Dg {
            ids: 0,
            groups: vec![Cg { id: 1, size: 8, records: 3, channels: vec![value, time(0)] }],
            data: records(&rows.iter().map(Vec::as_slice).collect::<Vec<_>>()),
        },
        Dg {
            ids: 0,
            groups: vec![Cg {
                id: 2,
                size: 8,
                records: 2,
                channels: vec![cn("Svt_TrgAng", 32, 32, 2, Some(linear("CA", 0.0, 1.0))), time(0)],
            }],
            data: records(&rows2.iter().map(Vec::as_slice).collect::<Vec<_>>()),
        },
    ]);
    let r = read_mdf(&f, "C:/data/s.dat").unwrap();
    assert_eq!((r.version.as_str(), r.channels), ("3.00", 4));
    assert_eq!(r.workbook.long_name, "s.dat");
    let s = &r.workbook.sheets[0];
    assert_eq!(s.name, "s");
    let shorts: Vec<&str> = s.columns.iter().map(|c| c.short_name.as_str()).collect();
    assert_eq!(shorts, ["A", "B", "C", "D"]);
    assert_eq!(col(&r, 0).long_name, "V_D6N32@@_@50_3A10.Scn_GP_Distance");
    assert_eq!((col(&r, 0).designation, col(&r, 0).units.as_str()), (Designation::Y, "km"));
    assert_eq!(col(&r, 0).numeric().unwrap(), [10475.0, 10475.0, 10476.0]);
    assert_eq!(
        (col(&r, 1).long_name.as_str(), col(&r, 1).designation, col(&r, 1).units.as_str()),
        ("Time", Designation::X, "s")
    );
    assert_eq!(col(&r, 1).numeric().unwrap()[0], f64::from(0.0156f32));
    assert_eq!(col(&r, 2).long_name, "Svt_TrgAng");
    assert_eq!(col(&r, 3).numeric().unwrap().len(), 2);
    assert!(s.columns.iter().all(|c| c.comments.is_empty()));
    assert_eq!(col(&r, 0).params.get("Bits Number").map(String::as_str), Some("32"));
    assert_eq!(col(&r, 0).params.get("Signal Description").map(String::as_str), Some("Scn_GP_Distan description"));
    assert_eq!(col(&r, 0).params.get("Sample Rate").map(String::as_str), Some("0.01"));
}

#[test]
fn bits_text_tables_strings_and_conversions() {
    // A record of 1 flag bit (text table, as Origin's "ON (high)"), a uint8 at bit 8 with a linear conversion, an
    // int16 at bit 16, a 4-byte string and a float time at byte 8.
    let mut table = Vec::new();
    for (v, t) in [(0.0f64, "OFF (low)"), (1.0, "ON (high)")] {
        table.extend(v.to_le_bytes());
        table.extend(fixed_bytes(t, 32));
    }
    let flag = cn("Flag", 0, 1, 0, Some(Cc { unit: "-", id: 11, n: 2, params: table }));
    let rec = |flag: u8, byte: u8, short: i16, s: &str, t: f32| {
        let mut r = vec![flag, byte];
        r.extend(short.to_le_bytes());
        r.extend(fixed_bytes(s, 4));
        r.extend(t.to_le_bytes());
        r
    };
    let f = mdf(vec![Dg {
        ids: 0,
        groups: vec![Cg {
            id: 1,
            size: 12,
            records: 2,
            channels: vec![
                flag,
                cn("Temp", 8, 8, 0, Some(linear("deg.C", -40.0, 0.5))),
                cn("Signed", 16, 16, 1, None),
                cn("Note", 32, 32, 7, None),
                time(64),
            ],
        }],
        data: [rec(1, 100, -5, "ab", 0.5), rec(0, 255, 300, "cdef", 1.0)].concat(),
    }]);
    let r = read_mdf(&f, "bits.dat").unwrap();
    assert_eq!(col(&r, 0).text().unwrap(), ["ON (high)", "OFF (low)"]);
    assert_eq!(col(&r, 1).numeric().unwrap(), [10.0, 87.5]);
    assert_eq!(col(&r, 1).units, "deg.C");
    assert_eq!(col(&r, 2).numeric().unwrap(), [-5.0, 300.0]);
    assert_eq!(col(&r, 3).text().unwrap(), ["ab", "cdef"]);
    assert_eq!(col(&r, 4).numeric().unwrap(), [0.5, 1.0]);
}

#[test]
fn formulas_tables_and_ranges() {
    // Tabular with and without interpolation, polynomial, rational and a text range table, on uint8 raw values.
    // (P2 - P4 (x - P5 - P6)) / (P3 (x - P5 - P6) - P1) with P1 = -1, P2 = 10, P4 = -2: 10 + 2x.
    let poly = params("", 6, &[-1.0, 10.0, 0.0, -2.0, 0.0, 0.0]);
    let rational = params("", 9, &[1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
    let mut ranges = Vec::new();
    for (lo, hi) in [(0.0f64, 0.0f64), (0.0, 1.5), (2.0, 9.0)] {
        ranges.extend(lo.to_le_bytes());
        ranges.extend(hi.to_le_bytes());
        ranges.extend(0u32.to_le_bytes());
    }
    let f = mdf(vec![Dg {
        ids: 0,
        groups: vec![Cg {
            id: 1,
            size: 5,
            records: 3,
            channels: vec![
                cn("Interp", 0, 8, 0, Some(Cc { n: 2, ..params("", 1, &[0.0, 0.0, 4.0, 100.0]) })),
                cn("Step", 0, 8, 0, Some(Cc { n: 2, ..params("", 2, &[0.0, 0.0, 4.0, 100.0]) })),
                cn("Poly", 0, 8, 0, Some(poly)),
                cn("Rational", 0, 8, 0, Some(rational)),
                cn("Range", 0, 8, 0, Some(Cc { unit: "", id: 12, n: 3, params: ranges })),
                Cn { cc: None, ..time(8) },
            ],
        }],
        data: [[1u8, 0, 0, 0, 0], [2, 0, 0, 128, 63], [5, 0, 0, 0, 64]].concat(),
    }]);
    let r = read_mdf(&f, "conv.dat").unwrap();
    assert_eq!(col(&r, 0).numeric().unwrap(), [25.0, 50.0, 100.0]);
    assert_eq!(col(&r, 1).numeric().unwrap(), [0.0, 0.0, 100.0]);
    assert_eq!(col(&r, 2).numeric().unwrap(), [12.0, 14.0, 20.0]);
    // x^2 / 1.
    assert_eq!(col(&r, 3).numeric().unwrap(), [1.0, 4.0, 25.0]);
    // Text links are null here, so every range and the default give empty text.
    assert_eq!(col(&r, 4).text().unwrap().len(), 3);
}

#[test]
fn unsorted_records_with_ids_and_empty_groups() {
    // A DG of two channel groups (record IDs 1 and 2) interleaved; Origin reads only the first group, Sheaf both. An
    // empty DG (no records) is left out, as in Origin.
    let rec = |id: u8, t: f32, v: f32| [vec![id], f32s(&[t, v])].concat();
    let f = mdf(vec![
        Dg {
            ids: 1,
            groups: vec![
                Cg { id: 1, size: 8, records: 2, channels: vec![cn("A1", 32, 32, 2, None), time(0)] },
                Cg { id: 2, size: 8, records: 1, channels: vec![cn("B1", 32, 32, 2, None), time(0)] },
            ],
            data: [rec(1, 0.0, 1.0), rec(2, 0.5, 9.0), rec(1, 1.0, 2.0)].concat(),
        },
        Dg {
            ids: 0,
            groups: vec![Cg { id: 3, size: 8, records: 0, channels: vec![cn("Empty", 32, 32, 2, None), time(0)] }],
            data: Vec::new(),
        },
    ]);
    let r = read_mdf(&f, "u.mdf").unwrap();
    assert_eq!(r.channels, 4);
    assert_eq!(col(&r, 0).numeric().unwrap(), [1.0, 2.0]);
    assert_eq!(col(&r, 1).numeric().unwrap(), [0.0, 1.0]);
    assert_eq!(col(&r, 2).numeric().unwrap(), [9.0]);
    assert_eq!(col(&r, 2).long_name, "B1");
}

#[test]
fn refusals() {
    assert!(!looks_like_mdf(b"not an mdf file"));
    assert!(read_mdf(b"not an mdf file", "x.dat").is_err());
    let mut v4 = fixed_bytes("MDF     ", 8);
    v4.extend(fixed_bytes("4.10    ", 8));
    v4.resize(64, 0);
    v4[28..30].copy_from_slice(&410u16.to_le_bytes());
    let e = read_mdf(&v4, "v4.mf4").unwrap_err().to_string();
    assert!(e.contains("4.10"), "{e}");
    let empty = mdf(Vec::new());
    assert!(read_mdf(&empty, "e.dat").unwrap_err().to_string().contains("no channel"));
}
