//! Mass spectra in mzXML, mzML and mzData files as workbooks (T655; `docs/spec/import-mzxml.md`). The workbook is
//! laid out as Origin 2016's M&ZXML filter (`impMZXML`, its Origin C source `omzXML.h`) did for hand-made files.
//!
//! All three are XML with base64-encoded binary arrays:
//!
//! - mzXML: an `msRun` of `scan` elements (`num`, `peaksCount`; MS/MS scans may sit inside their parent scan), each
//!   with one `peaks` element of interleaved m/z and intensity pairs (`precision` 32 or 64, `byteOrder` "network" for
//!   big-endian, `compressionType` "zlib" or "none", `contentType` or the older `pairOrder` "m/z-int").
//! - mzML (also inside `indexedmzML`): a `run` with a `spectrumList` of `spectrum` elements (or, without one, a
//!   `chromatogramList`), numbered by `index`; each has `binaryDataArray`s whose `cvParam`s (directly or through a
//!   `referenceableParamGroupRef`) say the kind (MS:1000514 m/z, MS:1000515 intensity, MS:1000595 time), the number
//!   type (MS:1000521 32-bit float, MS:1000523 64-bit float, MS:1000519 32-bit and MS:1000522 64-bit integer) and the
//!   compression (MS:1000574 zlib); little-endian.
//! - mzData: a `spectrumList` of `spectrum` elements numbered by `id`, each with an `mzArrayBinary` and an
//!   `intenArrayBinary` holding a `data` element (`precision`, `endian`, `length`).
//!
//! As Origin: one sheet named after the file and the book long name the file name; for each scan an X column with
//! the long name "m/z array of scan #N" ("time array of scan #N" for a chromatogram) and a Y column "intensity array of
//! scan #N", short names A, B, C ...; no units or comments. Origin only imports the scans an mzXML file lists in its
//! `index` (none when the index is missing) and gives every mzData spectrum the first one's arrays; Argos reads every
//! scan in document order and each spectrum's own arrays. imzML (data in a separate `.ibd` file) and the mzXML
//! "m/z ruler" content are refused with a message.

use crate::error::IoError;
use crate::pzfx::{Element, parse_xml};
use argos_core::ColumnId;
use argos_core::column::{Column, ColumnData, Designation, default_short_name};
use argos_core::worksheet::ImportSource;
use argos_core::{WindowId, Workbook, Worksheet};
use std::io::Read;
use std::path::Path;

/// The most values read per array, and the most scans.
const MAX_POINTS: usize = 50_000_000;
const MAX_SCANS: usize = 100_000;

/// What an mzXML, mzML or mzData file gave.
#[derive(Debug, Clone)]
pub struct MzImport {
    pub workbook: Workbook,
    /// "mzXML", "mzML" or "mzData".
    pub kind: &'static str,
    /// The number of scans read.
    pub scans: usize,
    pub warnings: Vec<String>,
}

/// One scan as read: its number, X values (m/z or time), whether X is time, and intensities.
struct Scan {
    number: String,
    x: Vec<f64>,
    time: bool,
    y: Vec<f64>,
}

/// Whether the start of `bytes` names one of the three formats' root elements.
pub fn looks_like_mzxml(bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
    ["<mzXML", "<mzML", "<indexedmzML", "<mzData", "<imzML"].iter().any(|t| head.contains(t))
}

/// The element name without a namespace prefix.
fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

fn is(e: &Element, name: &str) -> bool {
    local(&e.name) == name
}

fn child<'a>(e: &'a Element, name: &str) -> Option<&'a Element> {
    e.elements().find(|c| is(c, name))
}

/// The first element named `name` at or below `e`, depth first.
fn find<'a>(e: &'a Element, name: &str) -> Option<&'a Element> {
    if is(e, name) {
        return Some(e);
    }
    e.elements().find_map(|c| find(c, name))
}

/// Decodes base64, skipping whitespace; `None` on a character outside the alphabet.
fn base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            c if c.is_ascii_whitespace() => continue,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

fn inflate(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    flate2::read::ZlibDecoder::new(data)
        .take((MAX_POINTS * 8) as u64 + 1)
        .read_to_end(&mut out)
        .map_err(|e| format!("zlib data could not be inflated ({e})"))?;
    Ok(out)
}

/// The number types of a binary array.
#[derive(Clone, Copy, PartialEq)]
enum Num {
    F32,
    F64,
    I32,
    I64,
}

/// Decodes `bytes` as numbers of type `num` in the given byte order.
fn numbers(bytes: &[u8], num: Num, big: bool) -> Vec<f64> {
    let width = match num {
        Num::F32 | Num::I32 => 4,
        Num::F64 | Num::I64 => 8,
    };
    bytes
        .chunks_exact(width)
        .take(MAX_POINTS)
        .map(|c| {
            if width == 4 {
                let b = [c[0], c[1], c[2], c[3]];
                let b = if big { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) };
                if num == Num::F32 { f64::from(f32::from_bits(b)) } else { f64::from(b as i32) }
            } else {
                let b = [c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]];
                let b = if big { u64::from_be_bytes(b) } else { u64::from_le_bytes(b) };
                if num == Num::F64 { f64::from_bits(b) } else { b as i64 as f64 }
            }
        })
        .collect()
}

/// Reads an mzXML `scan`'s `peaks`.
fn mzxml_scan(scan: &Element) -> Result<Scan, String> {
    let number = scan.attr("num").unwrap_or("").to_string();
    let Some(peaks) = child(scan, "peaks") else {
        return Ok(Scan { number, x: Vec::new(), time: false, y: Vec::new() });
    };
    let content = peaks.attr("contentType").or(peaks.attr("pairOrder")).unwrap_or("m/z-int");
    if !content.eq_ignore_ascii_case("m/z-int") {
        return Err(format!("scan {number}: {content} content is not read (only m/z-int pairs)"));
    }
    let num = match peaks.attr("precision").unwrap_or("32") {
        "64" => Num::F64,
        "32" => Num::F32,
        p => return Err(format!("scan {number}: precision {p} is not 32 or 64")),
    };
    let big = peaks.attr("byteOrder").is_none_or(|o| o.eq_ignore_ascii_case("network"));
    let mut bytes = base64(&peaks.text()).ok_or_else(|| format!("scan {number}: the peaks are not valid base64"))?;
    match peaks.attr("compressionType").unwrap_or("none") {
        c if c.eq_ignore_ascii_case("zlib") => bytes = inflate(&bytes).map_err(|e| format!("scan {number}: {e}"))?,
        c if c.eq_ignore_ascii_case("none") => {}
        c => return Err(format!("scan {number}: {c} compression is not read")),
    }
    let mut values = numbers(&bytes, num, big);
    if let Some(n) = scan.attr("peaksCount").and_then(|n| n.trim().parse::<usize>().ok()) {
        values.truncate(n.saturating_mul(2));
    }
    let (x, y) = values.as_chunks::<2>().0.iter().map(|&[m, i]| (m, i)).unzip();
    Ok(Scan { number, x, time: false, y })
}

/// Every mzXML `scan` below `e`, a parent before the scans nested in it.
fn mzxml_scans<'a>(e: &'a Element, out: &mut Vec<&'a Element>) {
    for c in e.elements() {
        if is(c, "scan") {
            out.push(c);
        }
        mzxml_scans(c, out);
    }
}

/// The accessions of the `cvParam`s of an mzML element and of the parameter groups it refers to.
fn accessions<'a>(e: &'a Element, groups: Option<&'a Element>) -> Vec<&'a str> {
    let mut out: Vec<&str> = e.elements().filter(|c| is(c, "cvParam")).filter_map(|c| c.attr("accession")).collect();
    for r in e.elements().filter(|c| is(c, "referenceableParamGroupRef")) {
        let group = groups
            .and_then(|g| g.elements().find(|p| is(p, "referenceableParamGroup") && p.attr("id") == r.attr("ref")));
        if let Some(g) = group {
            out.extend(g.elements().filter(|c| is(c, "cvParam")).filter_map(|c| c.attr("accession")));
        }
    }
    out
}

/// Reads an mzML `spectrum` or `chromatogram`.
fn mzml_scan(spec: &Element, groups: Option<&Element>) -> Result<Scan, String> {
    let number = spec.attr("index").or(spec.attr("scanNumber")).unwrap_or("").to_string();
    let length = spec.attr("defaultArrayLength").and_then(|n| n.trim().parse::<usize>().ok());
    let list = find(spec, "binaryDataArrayList");
    let arrays: Vec<&Element> = match list {
        Some(l) => l.elements().filter(|c| is(c, "binaryDataArray")).collect(),
        None => spec.elements().filter(|c| is(c, "binaryDataArray")).collect(),
    };
    let (mut mz, mut time, mut y) = (None, None, None);
    for a in arrays {
        let acc = accessions(a, groups);
        let has = |id: &str| acc.contains(&id);
        let slot = if has("MS:1000514") {
            &mut mz
        } else if has("MS:1000515") {
            &mut y
        } else if has("MS:1000595") {
            &mut time
        } else {
            continue;
        };
        if acc.iter().any(|a| a.starts_with("MS:100231") || a.starts_with("MS:100274")) {
            return Err(format!("spectrum {number}: MS-Numpress compression is not read"));
        }
        let num = if has("MS:1000523") {
            Num::F64
        } else if has("MS:1000519") {
            Num::I32
        } else if has("MS:1000522") {
            Num::I64
        } else {
            Num::F32
        };
        let text = child(a, "binary").map(|b| b.text()).unwrap_or_default();
        let mut bytes = base64(&text).ok_or_else(|| format!("spectrum {number}: an array is not valid base64"))?;
        if has("MS:1000574") {
            bytes = inflate(&bytes).map_err(|e| format!("spectrum {number}: {e}"))?;
        }
        let mut values = numbers(&bytes, num, false);
        if let Some(n) = length.or_else(|| a.attr("arrayLength").and_then(|n| n.trim().parse().ok())) {
            values.truncate(n);
        }
        *slot = Some(values);
    }
    let is_time = mz.is_none() && time.is_some();
    Ok(Scan { number, x: mz.or(time).unwrap_or_default(), time: is_time, y: y.unwrap_or_default() })
}

/// Reads one mzData `data` element (in an `mzArrayBinary` or `intenArrayBinary`).
fn mzdata_array(parent: Option<&Element>, number: &str) -> Result<Vec<f64>, String> {
    let Some(data) = parent.and_then(|p| child(p, "data")) else { return Ok(Vec::new()) };
    let num = if data.attr("precision") == Some("64") { Num::F64 } else { Num::F32 };
    let big = data.attr("endian").is_some_and(|e| !e.eq_ignore_ascii_case("little"));
    let bytes = base64(&data.text()).ok_or_else(|| format!("spectrum {number}: an array is not valid base64"))?;
    let mut values = numbers(&bytes, num, big);
    if let Some(n) = data.attr("length").and_then(|n| n.trim().parse::<usize>().ok()) {
        values.truncate(n);
    }
    Ok(values)
}

/// Reads an mzXML, mzML or mzData file; `source` is its path (it names the sheet and the book).
pub fn read_mzxml(bytes: &[u8], source: &str) -> Result<MzImport, IoError> {
    let path = Path::new(source);
    let file_name = path.file_name().map_or_else(|| source.to_string(), |s| s.to_string_lossy().into_owned());
    let stem = path.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let fail = |detail: String| IoError::NoData { source_name: file_name.clone(), detail };
    let text = String::from_utf8_lossy(bytes);
    let root = parse_xml(&text).map_err(|e| fail(format!("the XML could not be read: {e}")))?;
    let root = if is(&root, "indexedmzML") { child(&root, "mzML").unwrap_or(&root) } else { &root };
    let mut warnings = Vec::new();
    let mut read = |r: Result<Scan, String>| match r {
        Ok(s) => Some(s),
        Err(e) => {
            warnings.push(e);
            None
        }
    };
    let (kind, scans): (&'static str, Vec<Scan>) = match local(&root.name) {
        "mzXML" => {
            let mut all = Vec::new();
            mzxml_scans(root, &mut all);
            ("mzXML", all.into_iter().take(MAX_SCANS).filter_map(|s| read(mzxml_scan(s))).collect())
        }
        "mzML" => {
            let list = find(root, "spectrumList")
                .filter(|l| l.elements().next().is_some())
                .or_else(|| find(root, "chromatogramList"));
            let binaries: Vec<&Element> = list.map(|l| l.elements().take(1).collect()).unwrap_or_default();
            let external = binaries.iter().any(|s| {
                find(s, "binary").is_none_or(|b| b.text().trim().is_empty()) && s.attr("defaultArrayLength").is_none()
            });
            if external {
                return Err(fail("this is imzML; its data are in a separate .ibd file, which is not read".into()));
            }
            let groups = child(root, "referenceableParamGroupList");
            let items = list.map(|l| l.elements().take(MAX_SCANS).collect::<Vec<_>>()).unwrap_or_default();
            ("mzML", items.into_iter().filter_map(|s| read(mzml_scan(s, groups))).collect())
        }
        "mzData" => {
            let list = find(root, "spectrumList");
            let items = list.map(|l| l.elements().filter(|s| is(s, "spectrum")).take(MAX_SCANS).collect::<Vec<_>>());
            let scans = items
                .unwrap_or_default()
                .into_iter()
                .filter_map(|s| {
                    let number = s.attr("id").unwrap_or("").to_string();
                    let x = mzdata_array(child(s, "mzArrayBinary"), &number);
                    let y = mzdata_array(child(s, "intenArrayBinary"), &number);
                    read(x.and_then(|x| y.map(|y| Scan { number, x, time: false, y })))
                })
                .collect();
            ("mzData", scans)
        }
        "imzML" => return Err(fail("this is imzML; its data are in a separate .ibd file, which is not read".into())),
        other => return Err(fail(format!("<{other}> is not an mzXML, mzML or mzData file"))),
    };
    if scans.is_empty() {
        let why = warnings.first().cloned().unwrap_or_else(|| "the file holds no scans".to_string());
        return Err(fail(why));
    }
    let mut sheet = Worksheet::new({
        let name: String = stem.chars().take(31).collect();
        if name.trim().is_empty() { "Sheet1".to_string() } else { name }
    });
    let count = scans.len();
    for (i, s) in scans.into_iter().enumerate() {
        let what = if s.time { "time" } else { "m/z" };
        let mut x = Column::new(
            ColumnId(2 * i as u64 + 1),
            default_short_name(2 * i),
            Designation::X,
            ColumnData::numeric(s.x),
        );
        x.long_name = format!("{what} array of scan #{}", s.number);
        let mut y = Column::new(
            ColumnId(2 * i as u64 + 2),
            default_short_name(2 * i + 1),
            Designation::Y,
            ColumnData::numeric(s.y),
        );
        y.long_name = format!("intensity array of scan #{}", s.number);
        sheet.columns.push(x);
        sheet.columns.push(y);
    }
    let mut workbook = Workbook::new(WindowId(0), "Book1");
    workbook.long_name = file_name.clone();
    workbook.sheets = vec![sheet];
    workbook.source = Some(ImportSource::new(source, "mzxml"));
    Ok(MzImport { workbook, kind, scans: count, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn b64(bytes: &[u8]) -> String {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for c in bytes.chunks(3) {
            let n = (u32::from(c[0]) << 16)
                | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
                | u32::from(*c.get(2).unwrap_or(&0));
            for k in 0..4 {
                if k <= c.len() {
                    out.push(A[((n >> (18 - 6 * k)) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    fn zlib(bytes: &[u8]) -> Vec<u8> {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(bytes).unwrap();
        z.finish().unwrap()
    }

    /// Interleaved pairs as big-endian floats or doubles.
    fn pairs(p: &[(f64, f64)], wide: bool) -> Vec<u8> {
        let mut out = Vec::new();
        for &(a, b) in p {
            for v in [a, b] {
                if wide { out.extend(v.to_be_bytes()) } else { out.extend((v as f32).to_be_bytes()) }
            }
        }
        out
    }

    fn scan(num: u32, p: &[(f64, f64)], wide: bool, zip: bool, inner: &str) -> String {
        let raw = pairs(p, wide);
        let (data, comp) = if zip { (zlib(&raw), "zlib") } else { (raw, "none") };
        format!(
            "<scan num=\"{num}\" msLevel=\"1\" peaksCount=\"{}\">\n<peaks precision=\"{}\" byteOrder=\"network\" \
             contentType=\"m/z-int\" compressionType=\"{comp}\" compressedLen=\"{}\">{}</peaks>\n{inner}</scan>\n",
            p.len(),
            if wide { 64 } else { 32 },
            data.len(),
            b64(&data)
        )
    }

    fn mzxml(scans: &str) -> Vec<u8> {
        format!(
            "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>\n<mzXML xmlns=\"http://sashimi.sourceforge.net/schema_revision/\
             mzXML_3.2\">\n<msRun scanCount=\"2\">\n{scans}</msRun>\n</mzXML>\n"
        )
        .into_bytes()
    }

    const A: [(f64, f64); 3] = [(100.25, 10.5), (150.5, 20.0), (200.75, 5.25)];
    const B: [(f64, f64); 4] = [(110.0, 1.0), (120.0, 2.0), (130.0, 3.0), (140.0, 4.0)];

    fn col(r: &MzImport, c: usize) -> (&str, Vec<f64>) {
        let c = &r.workbook.sheets[0].columns[c];
        (c.long_name.as_str(), c.numeric().unwrap().to_vec())
    }

    #[test]
    fn mzxml_scans_as_origin_lays_them_out() {
        // Origin 2016 gave bi.mzXML (a zlib-compressed and a plain 64-bit scan) one sheet "bi", book long name
        // "bi.mzXML", and the columns A..D: X "m/z array of scan #1", Y "intensity array of scan #1", X and Y of scan 2.
        let f = mzxml(&(scan(1, &A, true, true, "") + &scan(2, &B, true, false, "")));
        let r = read_mzxml(&f, "C:/data/bi.mzXML").unwrap();
        assert_eq!((r.kind, r.scans), ("mzXML", 2));
        assert_eq!(r.workbook.long_name, "bi.mzXML");
        let s = &r.workbook.sheets[0];
        assert_eq!(s.name, "bi");
        let names: Vec<&str> = s.columns.iter().map(|c| c.short_name.as_str()).collect();
        assert_eq!(names, ["A", "B", "C", "D"]);
        assert_eq!(s.columns[0].designation, Designation::X);
        assert_eq!(s.columns[1].designation, Designation::Y);
        assert_eq!(col(&r, 0), ("m/z array of scan #1", vec![100.25, 150.5, 200.75]));
        assert_eq!(col(&r, 1), ("intensity array of scan #1", vec![10.5, 20.0, 5.25]));
        assert_eq!(col(&r, 2), ("m/z array of scan #2", vec![110.0, 120.0, 130.0, 140.0]));
        assert_eq!(col(&r, 3), ("intensity array of scan #2", vec![1.0, 2.0, 3.0, 4.0]));
        assert!(s.columns.iter().all(|c| c.units.is_empty() && c.comments.is_empty()));
    }

    #[test]
    fn nested_ms2_scans_and_32_bit_peaks() {
        // As Origin read ci.mzXML: scan 2 inside scan 1 comes after it, then scan 3.
        let f = mzxml(
            &(scan(1, &A, false, false, &scan(2, &B, false, false, "")) + &scan(3, &[(500.0, 7.0)], false, false, "")),
        );
        let r = read_mzxml(&f, "ci.mzXML").unwrap();
        assert_eq!(r.scans, 3);
        assert_eq!(col(&r, 2).0, "m/z array of scan #2");
        assert_eq!(col(&r, 4), ("m/z array of scan #3", vec![500.0]));
        assert_eq!(col(&r, 5), ("intensity array of scan #3", vec![7.0]));
    }

    fn bda(values: &[f64], kind: &str, wide: bool, zip: bool) -> String {
        let mut raw = Vec::new();
        for v in values {
            if wide { raw.extend(v.to_le_bytes()) } else { raw.extend((*v as f32).to_le_bytes()) }
        }
        let raw = if zip { zlib(&raw) } else { raw };
        format!(
            "<binaryDataArray encodedLength=\"0\"><cvParam accession=\"{}\"/><cvParam accession=\"{}\"/>\
             <cvParam accession=\"{kind}\"/><binary>{}</binary></binaryDataArray>\n",
            if wide { "MS:1000523" } else { "MS:1000521" },
            if zip { "MS:1000574" } else { "MS:1000576" },
            b64(&raw)
        )
    }

    #[test]
    fn indexed_mzml_spectra_and_chromatograms() {
        // Origin numbers mzML spectra by their 0-based index: "m/z array of scan #0".
        let spec = |i: u32, mz: &[f64], y: &[f64], zip: bool| {
            format!(
                "<spectrum index=\"{i}\" id=\"scan={}\" defaultArrayLength=\"{}\"><binaryDataArrayList count=\"2\">{}{}\
                 </binaryDataArrayList></spectrum>\n",
                i + 1,
                mz.len(),
                bda(mz, "MS:1000514", true, zip),
                bda(y, "MS:1000515", false, zip)
            )
        };
        let f = format!(
            "<?xml version=\"1.0\"?>\n<indexedmzML><mzML version=\"1.1.0\"><run id=\"r\"><spectrumList count=\"2\">{}{}\
             </spectrumList></run></mzML><indexOffset>0</indexOffset></indexedmzML>",
            spec(0, &[100.25, 150.5], &[10.5, 20.0], false),
            spec(1, &[110.0, 120.0, 130.0], &[1.0, 2.0, 3.0], true)
        );
        let r = read_mzxml(f.as_bytes(), "e.mzML").unwrap();
        assert_eq!((r.kind, r.scans), ("mzML", 2));
        assert_eq!(col(&r, 0), ("m/z array of scan #0", vec![100.25, 150.5]));
        assert_eq!(col(&r, 3), ("intensity array of scan #1", vec![1.0, 2.0, 3.0]));
        // A chromatogram: time X ("time array of scan #0" in Origin's f.mzML).
        let f = format!(
            "<mzML><run><chromatogramList count=\"1\"><chromatogram index=\"0\" id=\"TIC\" defaultArrayLength=\"3\">\
             <binaryDataArrayList count=\"2\">{}{}</binaryDataArrayList></chromatogram></chromatogramList></run></mzML>",
            bda(&[0.5, 1.0, 1.5], "MS:1000595", true, false),
            bda(&[7.0, 8.0, 9.0], "MS:1000515", false, false)
        );
        let r = read_mzxml(f.as_bytes(), "f.mzML").unwrap();
        assert_eq!(col(&r, 0), ("time array of scan #0", vec![0.5, 1.0, 1.5]));
        assert_eq!(col(&r, 1), ("intensity array of scan #0", vec![7.0, 8.0, 9.0]));
    }

    #[test]
    fn mzdata_reads_each_spectrums_own_arrays() {
        // Origin gave spectrum 2 of g.mzData spectrum 1's arrays; Argos reads its own.
        let arr = |tag: &str, v: &[f64], wide: bool| {
            let mut raw = Vec::new();
            for x in v {
                if wide { raw.extend(x.to_le_bytes()) } else { raw.extend((*x as f32).to_le_bytes()) }
            }
            format!(
                "<{tag}><data precision=\"{}\" endian=\"little\" length=\"{}\">{}</data></{tag}>",
                if wide { 64 } else { 32 },
                v.len(),
                b64(&raw)
            )
        };
        let spec = |id: u32, mz: &[f64], y: &[f64]| {
            format!(
                "<spectrum id=\"{id}\"><spectrumDesc/>{}{}</spectrum>",
                arr("mzArrayBinary", mz, true),
                arr("intenArrayBinary", y, false)
            )
        };
        let f = format!(
            "<mzData version=\"1.05\"><spectrumList count=\"2\">{}{}</spectrumList></mzData>",
            spec(1, &[100.25, 150.5], &[10.5, 20.0]),
            spec(2, &[110.0], &[1.0])
        );
        let r = read_mzxml(f.as_bytes(), "g.mzData").unwrap();
        assert_eq!((r.kind, r.scans), ("mzData", 2));
        assert_eq!(col(&r, 2), ("m/z array of scan #2", vec![110.0]));
        assert_eq!(col(&r, 3), ("intensity array of scan #2", vec![1.0]));
    }

    #[test]
    fn refusals() {
        let ruler =
            mzxml("<scan num=\"1\" peaksCount=\"1\"><peaks contentType=\"m/z ruler\">AAAAAAAAAAA=</peaks></scan>");
        let e = read_mzxml(&ruler, "r.mzXML").unwrap_err().to_string();
        assert!(e.contains("m/z ruler"), "{e}");
        let e = read_mzxml(b"<imzML/>", "i.imzML").unwrap_err().to_string();
        assert!(e.contains(".ibd"), "{e}");
        assert!(read_mzxml(b"<other/>", "o.xml").is_err());
        assert!(looks_like_mzxml(b"<?xml version=\"1.0\"?>\n<mzXML xmlns=\"x\">"));
        assert!(!looks_like_mzxml(b"<?xml version=\"1.0\"?>\n<GraphPadPrismFile>"));
    }
}
