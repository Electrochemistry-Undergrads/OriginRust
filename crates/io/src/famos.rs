//! imc FAMOS files (`.dat`, `.raw`) as workbooks (T660; `docs/spec/import-famos.md`). The workbook is laid out as
//! Origin 2016's Famos filter (`impFamos`, its Origin C source `famosFile.c`) did for hand-made files.
//!
//! A FAMOS file is a run of keys `|XX,version,length,parameters;` where `length` counts the parameter bytes. Numbers
//! are text; a text parameter is its length, a comma and the characters. The keys read here:
//!
//! - `CG` starts a group (number of components, field type: 1 real, 2 and 3 XY with component 2 the X, 4 real and
//!   imaginary, 5 magnitude and phase, 6 magnitude in dB and phase).
//! - `CD` the X step dx, its unit and (version 2) x0 and whether the pretrigger is used; before the first `CC` it is
//!   the group's, after a `CC` that component's.
//! - `CC` starts a component (its index), followed by `CP` (buffer reference, bytes per value, number format, significant
//!   bits, mask, offset, interval bytes), `CR` (transformation, factor, offset, unit) and `CN` (name, comment).
//! - `Cb` lists buffers (reference, `CS` index, offset in the `CS`, length, offset of the first sample, filled bytes,
//!   x0), `CS` holds the raw data (little-endian) right after its index; `CZ` with a segment length marks a matrix.
//!
//! As Origin: one sheet named Sheet1 and the book long name the file name; per group its X component first, then the
//! others, each a column whose long name is the `CN` name (plus " - real part" and the like in complex groups), comment
//! the `CN` comment and units the `CR` unit; with `CR` transformation 1 the values are raw * factor + offset. A group
//! without an X component gives its columns a sampling interval: dx and the unit from `CD`, x0 from `CD` (version 2
//! without pretrigger) or else from the first component's buffer. Origin fails on keys it does not know, reads
//! significant bits without sign extension and leaves its default book's empty column B; Argos skips unknown keys,
//! extends the sign and adds no empty column. Matrices (`CZ` segments) are left out with a warning.

use crate::error::IoError;
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::sampling::SamplingInterval;
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use std::path::Path;

/// The most values read per component, and the most keys.
const MAX_POINTS: usize = 50_000_000;
const MAX_KEYS: usize = 1_000_000;

/// What a FAMOS file gave.
#[derive(Debug, Clone)]
pub struct FamosImport {
    pub workbook: Workbook,
    /// The names of the channels read.
    pub channels: Vec<String>,
    pub warnings: Vec<String>,
}

/// Whether `bytes` start like a FAMOS file (`|CF,`).
pub fn looks_like_famos(bytes: &[u8]) -> bool {
    bytes.starts_with(b"|CF,")
}

/// The parameters of one key, read in order.
struct Params<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Params<'a> {
    /// The next comma-separated field as text.
    fn field(&mut self) -> &'a [u8] {
        let start = self.at.min(self.b.len());
        let end = self.b[start..].iter().position(|&c| c == b',').map_or(self.b.len(), |i| start + i);
        self.at = end + 1;
        &self.b[start..end]
    }

    fn num(&mut self) -> f64 {
        String::from_utf8_lossy(self.field()).trim().parse().unwrap_or(0.0)
    }

    fn int(&mut self) -> i64 {
        self.num() as i64
    }

    /// A text parameter: its length, a comma and the characters.
    fn text(&mut self) -> String {
        let n = self.int().max(0) as usize;
        let start = self.at.min(self.b.len());
        let end = (start + n).min(self.b.len());
        self.at = end + 1;
        String::from_utf8_lossy(&self.b[start..end]).into_owned()
    }
}

#[derive(Clone, Default)]
struct Cd {
    dx: f64,
    unit: String,
    x0: Option<f64>,
}

#[derive(Clone, Copy, Default)]
struct Cp {
    buf_ref: i64,
    bytes: usize,
    format: i64,
    sign_bits: u32,
    offset: usize,
    interval: usize,
}

#[derive(Default)]
struct Component {
    index: i64,
    cd: Option<Cd>,
    cp: Option<Cp>,
    cr: Option<(i64, f64, f64, String)>,
    cn: Option<(String, String)>,
}

#[derive(Default)]
struct Group {
    field: i64,
    cd: Option<Cd>,
    matrix: bool,
    comps: Vec<Component>,
}

struct Buffer {
    buf_ref: i64,
    cs: i64,
    offset: usize,
    length: usize,
    first: usize,
    filled: usize,
    x0: f64,
}

/// The raw bytes of buffer reference `r`: every `Cb` buffer with that reference, a ring buffer read in two pieces.
fn buffer_bytes(r: i64, buffers: &[Buffer], cs: &[(i64, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for b in buffers.iter().filter(|b| b.buf_ref == r) {
        let Some((_, data)) = cs.iter().find(|(i, _)| *i == b.cs) else { continue };
        let piece = |from: usize, len: usize| data.get(from..from.saturating_add(len).min(data.len())).unwrap_or(&[]);
        let room = b.length.saturating_sub(b.first);
        if b.filled > room {
            out.extend(piece(b.offset + b.first, room));
            out.extend(piece(b.offset, b.filled - room));
        } else {
            out.extend(piece(b.offset + b.first, b.filled));
        }
    }
    out
}

/// Decodes the samples of a component.
fn decode(raw: &[u8], cp: &Cp) -> Result<Vec<f64>, String> {
    let (width, signed) = match cp.format {
        1 => (1, false),
        2 => (1, true),
        3 => (2, false),
        4 | 11 => (2, true),
        5 => (4, false),
        6 => (4, true),
        7 => (4, true),
        0 | 8 => (8, true),
        13 => (6, false),
        f => return Err(format!("number format {f} is not read")),
    };
    if cp.bytes != width {
        return Err(format!("number format {} with {} bytes per value is not read", cp.format, cp.bytes));
    }
    let step = width + cp.interval;
    let mut values = Vec::new();
    let mut at = cp.offset;
    while at + width <= raw.len() && values.len() < MAX_POINTS {
        let b = &raw[at..at + width];
        let v = match cp.format {
            7 => f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
            0 | 8 => f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]),
            _ => {
                let mut u: u64 = 0;
                for (k, &c) in b.iter().enumerate() {
                    u |= u64::from(c) << (8 * k);
                }
                let bits = if cp.sign_bits > 0 && (cp.sign_bits as usize) < width * 8 {
                    cp.sign_bits
                } else {
                    width as u32 * 8
                };
                u &= if bits >= 64 { u64::MAX } else { (1u64 << bits) - 1 };
                if signed && bits < 64 && u >> (bits - 1) & 1 == 1 {
                    (u as i64 - (1i64 << bits)) as f64
                } else {
                    u as f64
                }
            }
        };
        values.push(v);
        at += step;
    }
    Ok(values)
}

/// Reads a FAMOS file; `source` is its path (its file name titles the book).
pub fn read_famos(bytes: &[u8], source: &str) -> Result<FamosImport, IoError> {
    let path = Path::new(source);
    let file_name = path.file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    if !looks_like_famos(bytes) {
        return Err(fail("this is not a FAMOS file (it does not start with |CF)".into()));
    }
    let mut groups: Vec<Group> = Vec::new();
    let mut buffers: Vec<Buffer> = Vec::new();
    let mut cs: Vec<(i64, &[u8])> = Vec::new();
    let mut warnings = Vec::new();
    let mut at = 0;
    let mut keys = 0;
    while let Some(bar) = bytes.get(at..).and_then(|r| r.iter().position(|&c| c == b'|')).map(|i| at + i) {
        keys += 1;
        if keys > MAX_KEYS || bar + 3 > bytes.len() {
            break;
        }
        let name = [bytes[bar + 1], bytes[bar + 2]];
        // version and length: two fields after "|XX,".
        let mut p = Params { b: bytes, at: bar + 4 };
        let semi = bytes[bar + 4..].iter().position(|&c| c == b';').map_or(bytes.len(), |i| bar + 4 + i);
        let comma = bytes[bar + 4..].iter().position(|&c| c == b',').map_or(bytes.len(), |i| bar + 4 + i);
        if semi < comma {
            // "|XX,version;": a key without parameters.
            at = semi + 1;
            continue;
        }
        let version = p.int();
        let length = p.int();
        let start = p.at;
        let Some(params) = bytes.get(start..start.saturating_add(length.max(0) as usize)) else {
            return Err(fail(format!("the key {} runs past the end of the file", String::from_utf8_lossy(&name))));
        };
        at = start + params.len() + 1;
        let mut p = Params { b: params, at: 0 };
        match &name {
            b"CF" if version < 2 => return Err(fail(format!("FAMOS format version {version} is not read"))),
            b"CG" => {
                let _count = p.int();
                groups.push(Group { field: p.int(), ..Group::default() });
            }
            b"CD" => {
                let dx = p.num();
                let _calibrated = p.int();
                let unit = p.text();
                let x0 = if version >= 2 {
                    let (_reduction, _events, _sort) = (p.int(), p.int(), p.int());
                    let x0 = p.num();
                    if p.int() == 1 { None } else { Some(x0) }
                } else {
                    None
                };
                let cd = Cd { dx, unit, x0 };
                if let Some(g) = groups.last_mut() {
                    match g.comps.last_mut() {
                        Some(c) => c.cd = Some(cd),
                        None => g.cd = Some(cd),
                    }
                }
            }
            b"CZ" => {
                let _ = (p.num(), p.int(), p.num(), p.int(), p.text());
                if p.int() > 0
                    && let Some(g) = groups.last_mut()
                {
                    g.matrix = true;
                }
            }
            b"CC" => {
                if let Some(g) = groups.last_mut() {
                    g.comps.push(Component { index: p.int(), ..Component::default() });
                }
            }
            b"CP" => {
                let cp = Cp {
                    buf_ref: p.int(),
                    bytes: p.int().max(0) as usize,
                    format: p.int(),
                    sign_bits: p.int().clamp(0, 64) as u32,
                    offset: {
                        let _mask = p.int();
                        p.int().max(0) as usize
                    },
                    interval: {
                        let _direct = p.int();
                        p.int().max(0) as usize
                    },
                };
                if let Some(c) = groups.last_mut().and_then(|g| g.comps.last_mut()) {
                    c.cp = Some(cp);
                }
            }
            b"Cb" => {
                let n = p.int().max(0);
                let user = p.int().max(0) as usize;
                for _ in 0..n.min(MAX_KEYS as i64) {
                    let buf_ref = p.int();
                    let cs = p.int();
                    let offset = p.int().max(0) as usize;
                    let length = p.int().max(0) as usize;
                    let first = p.int().max(0) as usize;
                    let filled = p.int().max(0) as usize;
                    let _reserved = p.int();
                    let x0 = p.num();
                    let _add_time = p.num();
                    p.at += user;
                    let _ = p.field();
                    buffers.push(Buffer { buf_ref, cs, offset, length, first, filled, x0 });
                }
            }
            b"CR" => {
                let cr = (p.int(), p.num(), p.num(), {
                    let _calibrated = p.int();
                    p.text()
                });
                if let Some(c) = groups.last_mut().and_then(|g| g.comps.last_mut()) {
                    c.cr = Some(cr);
                }
            }
            b"CN" => {
                let _ = (p.int(), p.int(), p.int());
                let cn = (p.text(), p.text());
                if let Some(c) = groups.last_mut().and_then(|g| g.comps.last_mut()) {
                    c.cn = Some(cn);
                }
            }
            b"CS" => {
                let index = p.int();
                cs.push((index, params.get(p.at.min(params.len())..).unwrap_or(&[])));
            }
            _ => {}
        }
    }
    let mut columns: Vec<Column> = Vec::new();
    let mut channels = Vec::new();
    for g in &groups {
        if g.matrix {
            warnings.push("a group of segments (Origin's matrix) is left out".to_string());
            continue;
        }
        let is_x = |c: &Component| matches!(g.field, 2 | 3) && c.index == 2;
        let has_x = g.comps.iter().any(is_x);
        let mut order: Vec<&Component> = g.comps.iter().filter(|c| is_x(c)).collect();
        order.extend(g.comps.iter().filter(|c| !is_x(c)));
        // dx and unit: the group's CD, replaced by that of the last non-X component with one.
        let cd = g.comps.iter().rev().filter(|c| !is_x(c)).find_map(|c| c.cd.clone()).or_else(|| g.cd.clone());
        let first_x0 = g
            .comps
            .first()
            .and_then(|c| c.cp)
            .and_then(|cp| buffers.iter().find(|b| b.buf_ref == cp.buf_ref))
            .map(|b| b.x0);
        let mut previous_cn: Option<&(String, String)> = None;
        for c in order {
            let Some(cp) = c.cp else { continue };
            let raw = buffer_bytes(cp.buf_ref, &buffers, &cs);
            let mut values = match decode(&raw, &cp) {
                Ok(v) => v,
                Err(e) => {
                    warnings.push(e);
                    continue;
                }
            };
            if let Some((1, factor, offset, _)) = &c.cr {
                for v in &mut values {
                    *v = *v * factor + offset;
                }
            }
            let cn = c.cn.as_ref().or(if matches!(g.field, 4..=6) { previous_cn } else { None });
            previous_cn = cn;
            let part = match (g.field, c.index) {
                (4, 1) => " - real part",
                (4, 2) => " - imaginary part",
                (5, 1) => " - magnitude",
                (6, 1) => " - magnitude in dB",
                (5 | 6, 2) => " - phase",
                _ => "",
            };
            let n = columns.len();
            let designation = if is_x(c) { Designation::X } else { Designation::Y };
            let mut col =
                Column::new(ColumnId(n as u64 + 1), default_short_name(n), designation, ColumnData::numeric(values));
            if let Some((name, comment)) = cn {
                col.long_name = format!("{name}{part}");
                col.comments = comment.clone();
            }
            col.units = c.cr.as_ref().map(|(_, _, _, u)| u.clone()).unwrap_or_default();
            if !has_x && let Some(cd) = &cd {
                col.sampling = Some(SamplingInterval {
                    x0: cd.x0.or(first_x0).unwrap_or(0.0),
                    inc: cd.dx,
                    long_name: String::new(),
                    units: cd.unit.clone(),
                });
            }
            channels.push(if col.long_name.is_empty() { col.short_name.clone() } else { col.long_name.clone() });
            columns.push(col);
        }
    }
    if columns.is_empty() {
        let why = warnings.first().cloned().unwrap_or_else(|| "the file holds no channel".to_string());
        return Err(fail(why));
    }
    let mut sheet = Worksheet::new("Sheet1");
    sheet.columns = columns;
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.clone();
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "famos"));
    Ok(FamosImport { workbook, channels, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(k: &str, ver: u32, params: &[u8]) -> Vec<u8> {
        let mut out = format!("|{k},{ver},{},", params.len()).into_bytes();
        out.extend(params);
        out.push(b';');
        out
    }

    fn text(t: &str) -> String {
        format!("{},{t}", t.len())
    }

    /// One component: (index, raw bytes, bytes per value, number format, CR (factor, offset, unit), CN (name, comment)).
    type Comp<'a> = (u32, Vec<u8>, u32, u32, Option<(f64, f64, &'a str)>, Option<(&'a str, &'a str)>);

    /// A FAMOS file of groups (CG and CD keys, components); every component gets its own buffer in one CS key.
    fn famos(groups: &[(Vec<u8>, Vec<Comp>)]) -> Vec<u8> {
        let mut head = key("CF", 2, b"1");
        head.extend(key("CK", 1, b"1,1"));
        let mut data = Vec::new();
        let mut r = 0;
        for (g, comps) in groups {
            head.extend(g);
            for (ci, raw, nb, code, cr, cn) in comps {
                r += 1;
                head.extend(key("CC", 1, format!("{ci},1").as_bytes()));
                head.extend(key("CP", 1, format!("{r},{nb},{code},{},0,0,1,0", nb * 8).as_bytes()));
                let cb = format!("1,0,{r},1,{},{},0,{},0,0,0,", data.len(), raw.len(), raw.len());
                head.extend(key("Cb", 1, cb.as_bytes()));
                if let Some((f, o, u)) = cr {
                    head.extend(key("CR", 1, format!("1,{f},{o},1,{}", text(u)).as_bytes()));
                }
                if let Some((n, c)) = cn {
                    head.extend(key("CN", 1, format!("0,0,0,{},{}", text(n), text(c)).as_bytes()));
                }
                data.extend(raw);
            }
        }
        let mut cs = b"1,".to_vec();
        cs.extend(&data);
        head.extend(key("CS", 1, &cs));
        head
    }

    fn group(count: u32, field: u32, cd: Option<&str>) -> Vec<u8> {
        let mut g = key("CG", 1, format!("{count},{field},1").as_bytes());
        if let Some(cd) = cd {
            g.extend(key("CD", 2, cd.as_bytes()));
        }
        g
    }

    fn le<T: Copy, const N: usize>(v: &[T], f: fn(T) -> [u8; N]) -> Vec<u8> {
        v.iter().flat_map(|x| f(*x)).collect()
    }

    /// `f` with the first `from` replaced by `to` (same length), byte for byte.
    fn patch(f: &mut [u8], from: &str, to: &str) {
        let at = f.windows(from.len()).position(|w| w == from.as_bytes()).expect("the pattern is in the file");
        f[at..at + to.len()].copy_from_slice(to.as_bytes());
    }

    fn col(r: &FamosImport, c: usize) -> &Column {
        &r.workbook.sheets[0].columns[c]
    }

    #[test]
    fn a_scaled_int16_channel_as_origin_lays_it_out() {
        // Origin 2016 gave a.dat a sheet "Sheet1" (book long name a.dat), column A "Ch1" in V with the comment
        // "first channel", raw * 0.5 + 1 (6, -9, 151, 3) and the sampling interval x0 0.25, dx 0.001 in s.
        let f = famos(&[(
            group(1, 1, Some("0.001,1,1,s,0,0,0,0.25,0")),
            vec![(
                1,
                le(&[10i16, -20, 300, 4], i16::to_le_bytes),
                2,
                4,
                Some((0.5, 1.0, "V")),
                Some(("Ch1", "first channel")),
            )],
        )]);
        let r = read_famos(&f, "C:/data/a.dat").unwrap();
        assert_eq!(r.workbook.long_name, "a.dat");
        let s = &r.workbook.sheets[0];
        assert_eq!((s.name.as_str(), s.columns.len()), ("Sheet1", 1));
        let c = col(&r, 0);
        assert_eq!((c.short_name.as_str(), c.designation), ("A", Designation::Y));
        assert_eq!((c.long_name.as_str(), c.units.as_str(), c.comments.as_str()), ("Ch1", "V", "first channel"));
        assert_eq!(c.numeric().unwrap(), [6.0, -9.0, 151.0, 3.0]);
        let si = c.sampling.as_ref().unwrap();
        assert_eq!((si.x0, si.inc, si.units.as_str()), (0.25, 0.001, "s"));
        assert_eq!(r.channels, ["Ch1"]);
    }

    #[test]
    fn a_float_channel_then_an_xy_group() {
        // b.raw: "Temp" (float32, dx 0.5 min), then an XY group whose X ("Way", mm) comes before its Y ("Force", N).
        let f = famos(&[
            (
                group(1, 1, Some("0.5,1,3,min,0,0,0,0,0")),
                vec![(1, le(&[1.5f32, 2.5, 3.5], f32::to_le_bytes), 4, 7, None, Some(("Temp", "")))],
            ),
            (
                group(2, 2, None),
                vec![
                    (
                        1,
                        le(&[7.0f64, 8.0, 9.0], f64::to_le_bytes),
                        8,
                        8,
                        Some((1.0, 0.0, "N")),
                        Some(("Force", "xy curve")),
                    ),
                    (2, le(&[0.1f64, 0.2, 0.4], f64::to_le_bytes), 8, 8, Some((1.0, 0.0, "mm")), Some(("Way", ""))),
                ],
            ),
        ]);
        let r = read_famos(&f, "b.raw").unwrap();
        assert_eq!(r.workbook.sheets[0].columns.len(), 3);
        assert_eq!(col(&r, 0).numeric().unwrap(), [1.5, 2.5, 3.5]);
        assert_eq!(col(&r, 0).sampling.as_ref().unwrap().units, "min");
        let x = col(&r, 1);
        assert_eq!(
            (x.short_name.as_str(), x.designation, x.long_name.as_str(), x.units.as_str()),
            ("B", Designation::X, "Way", "mm")
        );
        assert_eq!(x.numeric().unwrap(), [0.1, 0.2, 0.4]);
        assert!(x.sampling.is_none());
        let y = col(&r, 2);
        assert_eq!((y.long_name.as_str(), y.units.as_str(), y.comments.as_str()), ("Force", "N", "xy curve"));
        assert!(y.sampling.is_none());
    }

    #[test]
    fn cd_version_1_takes_x0_from_the_buffer() {
        // c.dat: CD version 1 (dx 2 Hz) and a buffer x0 of 5 gave Origin x0 5; uint8 values 1, 2, 255.
        let mut g = key("CG", 1, b"1,1,1");
        g.extend(key("CD", 1, b"2,1,2,Hz"));
        let mut f = famos(&[(g, vec![(1, vec![1u8, 2, 255], 1, 1, None, None)])]);
        // Set the buffer's x0 (the field after the reserved 0) to 5.
        patch(&mut f, ",0,3,0,0,0,;", ",0,3,0,5,0,;");
        let r = read_famos(&f, "c.dat").unwrap();
        let c = col(&r, 0);
        assert_eq!(c.numeric().unwrap(), [1.0, 2.0, 255.0]);
        let si = c.sampling.as_ref().unwrap();
        assert_eq!((si.x0, si.inc, si.units.as_str()), (5.0, 2.0, "Hz"));
        assert!(c.long_name.is_empty() && c.units.is_empty());
    }

    #[test]
    fn complex_parts_significant_bits_and_unknown_keys() {
        // A complex group: the imaginary part takes the real part's name; 12 significant bits of int16 with the sign
        // extended (Origin does not extend it); an unknown key is skipped.
        let mut g = group(2, 4, Some("1,1,1,s,0,0,0,0,0"));
        g.extend(key("XY", 1, b"1,2,3"));
        let mut f = famos(&[(
            g,
            vec![
                (1, le(&[1i16, 2], i16::to_le_bytes), 2, 4, None, Some(("Z", "complex"))),
                (2, le(&[0x0FFFu16 as i16, 0x7001], i16::to_le_bytes), 2, 4, None, None),
            ],
        )]);
        patch(&mut f, "|CP,1,16,2,2,4,16,", "|CP,1,16,2,2,4,12,");
        let r = read_famos(&f, "z.dat").unwrap();
        assert_eq!(col(&r, 0).long_name, "Z - real part");
        assert_eq!(col(&r, 1).long_name, "Z - imaginary part");
        assert_eq!(col(&r, 1).comments, "complex");
        assert_eq!(col(&r, 1).numeric().unwrap(), [-1.0, 1.0]);
    }

    #[test]
    fn refusals() {
        assert!(!looks_like_famos(b"plain text"));
        assert!(read_famos(b"plain text", "x.dat").is_err());
        let e = read_famos(b"|CF,1,1,1;|CK,1,3,1,1;", "old.dat").unwrap_err().to_string();
        assert!(e.contains("version 1"), "{e}");
        let e = read_famos(b"|CF,2,1,1;|CK,1,3,1,1;", "empty.dat").unwrap_err().to_string();
        assert!(e.contains("no channel"), "{e}");
        // A matrix group is left out.
        let mut g = group(1, 1, Some("1,1,1,s,0,0,0,0,0"));
        g.extend(key("CZ", 1, b"1,1,0,1,1,m,2"));
        let f = famos(&[(g, vec![(1, le(&[1i16, 2, 3, 4], i16::to_le_bytes), 2, 4, None, None)])]);
        assert!(read_famos(&f, "m.dat").is_err());
    }
}
