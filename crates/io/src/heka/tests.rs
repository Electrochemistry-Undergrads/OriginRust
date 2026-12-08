use super::*;

const SIZES: [usize; 5] = [544, 128, 1312, 160, 304];

/// A trace: label, unit, samples as bytes, data format, little-endian, scaler, zero, X interval and start.
struct T {
    label: &'static str,
    unit: &'static str,
    data: Vec<u8>,
    format: u8,
    little: bool,
    scaler: f64,
    zero: f64,
    xi: f64,
    xs: f64,
}

fn int16(label: &'static str, unit: &'static str, v: &[i16], scaler: f64) -> T {
    T {
        label,
        unit,
        data: v.iter().flat_map(|x| x.to_le_bytes()).collect(),
        format: 0,
        little: true,
        scaler,
        zero: 0.0,
        xi: 1e-4,
        xs: 0.0,
    }
}

/// Writes `v` in the tree's byte order.
fn n<const N: usize>(mut a: [u8; N], big: bool) -> [u8; N] {
    if big {
        a.reverse();
    }
    a
}

fn record(size: usize, big: bool, fields: &[(usize, Vec<u8>)], text: &[(usize, &str)]) -> Vec<u8> {
    let mut b = vec![0u8; size];
    for (at, v) in fields {
        let v = if big { v.iter().rev().copied().collect() } else { v.clone() };
        b[*at..*at + v.len()].copy_from_slice(&v);
    }
    for (at, s) in text {
        b[*at..*at + s.len()].copy_from_slice(s.as_bytes());
    }
    b
}

/// A DAT2 bundle: groups of (label, series of (label, sweeps of traces)); the data block starts at 32768.
fn bundle(groups: Vec<(&str, Vec<(&str, Vec<Vec<T>>)>)>, big: bool) -> Vec<u8> {
    let data_start = 32768usize;
    let mut data: Vec<u8> = Vec::new();
    let mut pul = if big { b"Tree".to_vec() } else { b"eerT".to_vec() };
    pul.extend(n(5i32.to_le_bytes(), big));
    for s in SIZES {
        pul.extend(n((s as i32).to_le_bytes(), big));
    }
    let kids = |k: usize| n((k as i32).to_le_bytes(), big);
    pul.extend(record(544, big, &[(0, 9i16.to_le_bytes().to_vec())], &[]));
    pul.extend(kids(groups.len()));
    for (gl, series) in groups {
        pul.extend(record(128, big, &[], &[(4, gl)]));
        pul.extend(kids(series.len()));
        for (sl, sweeps) in series {
            pul.extend(record(1312, big, &[], &[(4, sl)]));
            pul.extend(kids(sweeps.len()));
            for (k, traces) in sweeps.into_iter().enumerate() {
                pul.extend(record(160, big, &[(44, (k as i32 + 1).to_le_bytes().to_vec())], &[]));
                pul.extend(kids(traces.len()));
                for t in traces {
                    let off = (data_start + data.len()) as i32;
                    let points = (t.data.len() / [2, 4, 4, 8][t.format as usize]) as i32;
                    data.extend(&t.data);
                    let fields = vec![
                        (40, off.to_le_bytes().to_vec()),
                        (44, points.to_le_bytes().to_vec()),
                        (64, i16::from(t.little).to_le_bytes().to_vec()),
                        (70, vec![t.format]),
                        (72, t.scaler.to_le_bytes().to_vec()),
                        (88, t.zero.to_le_bytes().to_vec()),
                        (104, t.xi.to_le_bytes().to_vec()),
                        (112, t.xs.to_le_bytes().to_vec()),
                    ];
                    pul.extend(record(304, big, &fields, &[(4, t.label), (96, t.unit), (120, "s")]));
                    pul.extend(kids(0));
                }
            }
        }
    }
    let mut out = vec![0u8; 256];
    out[..4].copy_from_slice(b"DAT2");
    out[52] = u8::from(!big);
    out[64..68].copy_from_slice(&n(256i32.to_le_bytes(), big));
    out[72..77].copy_from_slice(b".pul\0");
    out[80..84].copy_from_slice(&n((data_start as i32).to_le_bytes(), big));
    out[88..93].copy_from_slice(b".dat\0");
    out.extend(pul);
    assert!(out.len() <= data_start);
    out.resize(data_start, 0);
    out.extend(data);
    out
}

fn col(r: &HekaImport, s: usize, c: usize) -> &Column {
    &r.workbook.sheets[s].columns[c]
}

#[test]
fn series_as_origin_lays_out_a_dat() {
    // Origin 2016 read a.dat (group Exp1; series IV of 2 sweeps × Imon, Vmon and Ramp of one trace) as sheets "1_IV" and
    // "2_Ramp"; IV's columns IV, IV_2, IV_3, IV_4 with units A/V, comments Imon/Vmon, 100 × 0.001 = 0.1; Ramp's
    // 5 × 0.5 − 1 = 1.5 with x0 0.01 and step 0.002.
    let ramp = T { zero: 1.0, xi: 0.002, xs: 0.01, ..int16("Imon", "A", &[5, 6, 7, 8], 0.5) };
    let f = bundle(
        vec![(
            "Exp1",
            vec![
                (
                    "IV",
                    vec![
                        vec![int16("Imon", "A", &[100, 200, 300], 0.001), int16("Vmon", "V", &[-1000, 0, 1000], 0.001)],
                        vec![int16("Imon", "A", &[110, 210, 310], 0.001), int16("Vmon", "V", &[-500, 0, 500], 0.001)],
                    ],
                ),
                ("Ramp", vec![vec![ramp]]),
            ],
        )],
        false,
    );
    let r = read_heka(&f, "C:/data/a.dat").unwrap();
    assert_eq!(r.version, 9);
    assert_eq!(r.workbook.long_name, "a.dat");
    let names: Vec<&str> = r.workbook.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["1_IV", "2_Ramp"]);
    let longs: Vec<&str> = r.workbook.sheets[0].columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(longs, ["IV", "IV_2", "IV_3", "IV_4"]);
    let c = col(&r, 0, 0);
    assert_eq!((c.short_name.as_str(), c.units.as_str(), c.comments.as_str()), ("A", "A", "Imon"));
    assert_eq!(c.numeric().unwrap(), [0.1, 0.2, 0.3]);
    assert_eq!((col(&r, 0, 1).units.as_str(), col(&r, 0, 1).comments.as_str()), ("V", "Vmon"));
    assert_eq!(col(&r, 0, 3).numeric().unwrap(), [-0.5, 0.0, 0.5]);
    let ramp = col(&r, 1, 0);
    assert_eq!(ramp.numeric().unwrap(), [1.5, 2.0, 2.5, 3.0]);
    let si = ramp.sampling.as_ref().unwrap();
    assert_eq!((si.x0, si.inc, si.units.as_str()), (0.01, 0.002, "s"));
}

#[test]
fn several_groups_formats_and_byte_orders() {
    // Two groups: sheets named "<group>_<series>_<label>"; a float32 trace and a big-endian int32 trace; the tree
    // itself big-endian ("Tree").
    let float = T {
        data: [1.5f32, -2.0].iter().flat_map(|x| x.to_le_bytes()).collect(),
        format: 2,
        ..int16("F", "V", &[], 2.0)
    };
    let big32 = T {
        data: [70000i32, -3].iter().flat_map(|x| x.to_be_bytes()).collect(),
        format: 1,
        little: false,
        ..int16("B", "A", &[], 1.0)
    };
    for big_tree in [false, true] {
        let f = bundle(
            vec![
                ("G1", vec![("S1", vec![vec![T { data: float.data.clone(), ..int16("F", "V", &[], 2.0) }]])]),
                ("G2", vec![("S2", vec![vec![T { data: big32.data.clone(), ..big32_like() }]])]),
            ],
            big_tree,
        );
        let r = read_heka(&f, "b.dat").unwrap();
        let names: Vec<&str> = r.workbook.sheets.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["1_1_S1", "2_1_S2"]);
        assert_eq!(col(&r, 1, 0).numeric().unwrap(), [70000.0, -3.0]);
    }
    let f = bundle(vec![("G", vec![("S", vec![vec![float]])])], false);
    assert_eq!(col(&read_heka(&f, "f.dat").unwrap(), 0, 0).numeric().unwrap(), [3.0, -4.0]);
}

fn big32_like() -> T {
    T { format: 1, little: false, ..int16("B", "A", &[], 1.0) }
}

#[test]
fn refusals() {
    assert!(!looks_like_heka(b"DAT1 old bundle"));
    let e = read_heka(b"DAT1 old bundle", "old.dat").unwrap_err().to_string();
    assert!(e.contains(".pul"), "{e}");
    let mut f = vec![0u8; 256];
    f[..4].copy_from_slice(b"DAT2");
    f[52] = 1;
    assert!(read_heka(&f, "empty.dat").unwrap_err().to_string().contains("no .pul"));
}
