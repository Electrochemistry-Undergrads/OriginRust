//! Hand-written HDF5 files (see [`super::test_writer`]).

use super::test_writer::*;
use super::*;
use std::io::Write;

fn col<'a>(r: &'a Hdf5Import, sheet: &str, c: usize) -> &'a Column {
    &r.workbook.sheets.iter().find(|s| s.name == sheet).unwrap().columns[c]
}

#[test]
fn an_earliest_format_file_with_groups_and_filters() {
    // Root: x (f64, units "ms"), y (f32), names (strings); g1: m (i32 3×2, chunks 2×2, shuffle + deflate) and c (i16,
    // compact). Order as Origin: the 2-D m first, then the root's datasets, then g1's.
    let mut w = W::new();
    let x = w.contiguous(T::F8, &[5], &[0.0, 0.5, 1.0, 1.5, 2.0], vec![W::attr_text("units", "ms")]);
    let y = w.contiguous(T::F4, &[3], &[1.25, -2.5, 3.0], vec![]);
    let names = w.text(4, &["a", "bc", "defg"]);
    let m = w.chunked(T::I4, [3, 2], [2, 2], &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    let c = w.compact(T::I2, &[7.0, -8.0, 9.0]);
    let g1 = w.group(vec![("m", m), ("c", c)]);
    let root = w.group(vec![("x", x), ("y", y), ("names", names), ("g1", g1.0)]);
    let f = w.finish_v0(root);
    assert!(looks_like_hdf5(&f));
    let r = read_hdf5(&f, "C:/data/a.h5").unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert_eq!(r.workbook.long_name, "a.h5");
    assert_eq!(r.datasets, ["/g1/m", "/names", "/x", "/y", "/g1/c"]);
    let sheets: Vec<&str> = r.workbook.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(sheets, ["m", "names", "x", "y", "c"]);
    let xc = col(&r, "x", 0);
    assert_eq!((xc.long_name.as_str(), xc.comments.as_str(), xc.units.as_str()), ("x", "Member of \"/x\"", "ms"));
    assert_eq!(xc.numeric().unwrap(), [0.0, 0.5, 1.0, 1.5, 2.0]);
    assert_eq!(col(&r, "y", 0).numeric().unwrap(), [1.25, -2.5, 3.0]);
    assert_eq!(col(&r, "names", 0).text().unwrap(), ["a", "bc", "defg"]);
    assert_eq!((col(&r, "m", 0).long_name.as_str(), col(&r, "m", 1).long_name.as_str()), ("m 1", "m 2"));
    assert_eq!(col(&r, "m", 0).numeric().unwrap(), [1.0, 3.0, 5.0]);
    assert_eq!(col(&r, "m", 1).numeric().unwrap(), [2.0, 4.0, 6.0]);
    assert_eq!(col(&r, "m", 0).comments, "Member of \"/g1/m\"");
    assert_eq!(col(&r, "c", 0).numeric().unwrap(), [7.0, -8.0, 9.0]);
}

/// A version 2 object header (checksums left zero; the reader does not check them).
fn ohdr2(w: &mut W, msgs: Vec<(u8, Vec<u8>)>) -> u64 {
    let mut body = Vec::new();
    for (t, data) in msgs {
        body.push(t);
        body.extend((data.len() as u16).to_le_bytes());
        body.push(0);
        body.extend(data);
    }
    let mut h = b"OHDR".to_vec();
    h.extend([2, 2]);
    h.extend((body.len() as u32).to_le_bytes());
    h.extend(body);
    h.extend([0; 4]);
    w.alloc(&h)
}

fn link(name: &str, addr: u64) -> (u8, Vec<u8>) {
    let mut b = vec![1, 0, name.len() as u8];
    b.extend(name.as_bytes());
    b.extend(addr.to_le_bytes());
    (6, b)
}

#[test]
fn a_latest_format_file_with_links_a_single_chunk_and_a_global_heap_string() {
    let mut w = W::new();
    // A global heap holding "V" (index 1).
    let mut gcol = b"GCOL".to_vec();
    gcol.extend([1, 0, 0, 0]);
    gcol.extend(4096u64.to_le_bytes());
    gcol.extend(1u16.to_le_bytes());
    gcol.extend(0u16.to_le_bytes());
    gcol.extend([0; 4]);
    gcol.extend(1u64.to_le_bytes());
    gcol.extend(pad8(b"V".to_vec()));
    gcol.resize(4096, 0);
    let heap = w.alloc(&gcol);
    // units: a variable-length string attribute (version 3 attribute message).
    let vlen = {
        let mut t = vec![0x19, 0x01, 0, 0];
        t.extend(16u32.to_le_bytes());
        t.extend([0x13, 0, 0, 0, 1, 0, 0, 0]);
        let s = vec![2, 0, 0, 0];
        let mut b = vec![3, 0];
        b.extend(6u16.to_le_bytes());
        b.extend((t.len() as u16).to_le_bytes());
        b.extend((s.len() as u16).to_le_bytes());
        b.push(0);
        b.extend(b"units\0");
        b.extend(t);
        b.extend(s);
        b.extend(1u32.to_le_bytes());
        b.extend(heap.to_le_bytes());
        b.extend(1u32.to_le_bytes());
        (12u8, b)
    };
    // v: f64 [4] in a single deflated chunk (layout version 4, index 1, filtered).
    let raw = T::F8.pack(&[1.0, 2.0, 4.0, 8.0]);
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    z.write_all(&raw).unwrap();
    let zipped = z.finish().unwrap();
    let chunk_at = w.alloc(&zipped);
    let mut layout = vec![4, 2, 2, 2, 1, 4, 8, 1];
    layout.extend((zipped.len() as u64).to_le_bytes());
    layout.extend(0u32.to_le_bytes());
    layout.extend(chunk_at.to_le_bytes());
    let pipe = {
        let mut p = vec![2, 1];
        p.extend(1u16.to_le_bytes());
        p.extend(0u16.to_le_bytes());
        p.extend(1u16.to_le_bytes());
        p.extend(6u32.to_le_bytes());
        p
    };
    let mut sp = vec![2, 1, 0, 1];
    sp.extend(4u64.to_le_bytes());
    let v = ohdr2(&mut w, vec![(1, sp), (3, T::F8.message()), (8, layout), (11, pipe), vlen]);
    let mut sp = vec![2, 1, 0, 1];
    sp.extend(2u64.to_le_bytes());
    let mut contig = vec![4, 1];
    let at = w.alloc(&T::I2.pack(&[3.0, -4.0]));
    contig.extend(u64s(&[at, 4]));
    let i = ohdr2(&mut w, vec![(1, sp), (3, T::I2.message()), (8, contig)]);
    let sub = ohdr2(&mut w, vec![link("v", v)]);
    let root = ohdr2(&mut w, vec![link("sub", sub), link("i", i)]);
    let mut sb = b"\x89HDF\r\n\x1a\n".to_vec();
    sb.extend([2, 8, 8, 0]);
    sb.extend(u64s(&[0, UNDEF, w.buf.len() as u64, root]));
    sb.extend([0; 4]);
    w.buf[..sb.len()].copy_from_slice(&sb);
    let r = read_hdf5(&w.buf, "late.h5").unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert_eq!(r.datasets, ["/i", "/sub/v"]);
    assert_eq!(col(&r, "i", 0).numeric().unwrap(), [3.0, -4.0]);
    let v = col(&r, "v", 0);
    assert_eq!(v.numeric().unwrap(), [1.0, 2.0, 4.0, 8.0]);
    assert_eq!(v.units, "V");
}

#[test]
fn a_user_block_duplicate_names_and_refusals() {
    // A 512-byte user block before the superblock (as MATLAB 7.3 files) and two datasets named alike.
    let mut w = W::new();
    let a = w.compact(T::I2, &[1.0]);
    let b = w.compact(T::I2, &[2.0]);
    let g = w.group(vec![("d", b)]);
    let root = w.group(vec![("d", a), ("g", g.0)]);
    let mut f = vec![0u8; 512];
    f.extend(w.finish_v0(root));
    let r = read_hdf5(&f, "u.h5").unwrap();
    let sheets: Vec<&str> = r.workbook.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(sheets, ["d", "d2"]);
    assert!(!looks_like_hdf5(b"not an hdf5 file at all"));
    assert!(read_hdf5(b"not an hdf5 file at all", "x.h5").is_err());
}

/// A compound datatype message: version 1 (names padded to 8, 4-byte offsets and the array fields) or 3 (names as
/// they are, offsets of 1 byte).
fn compound(version: u8, size: u32, members: &[(&str, u32, Vec<u8>)]) -> Vec<u8> {
    let mut b = vec![(version << 4) | 6, members.len() as u8, 0, 0];
    b.extend(size.to_le_bytes());
    for (name, offset, t) in members {
        let mut n = name.as_bytes().to_vec();
        n.push(0);
        if version == 1 {
            n.resize(n.len().div_ceil(8) * 8, 0);
            b.extend(n);
            b.extend(offset.to_le_bytes());
            b.extend([0u8; 28]);
        } else {
            b.extend(n);
            b.push(*offset as u8);
        }
        b.extend(t);
    }
    b
}

#[test]
fn compound_datasets_give_a_column_per_member() {
    // Version 1: {t f64 @0, v i32 @8, name 4-byte string @12} x 3 records. Version 3: {a f32 @0, b {x i16 @0, y i16
    // @2} @4} x 2, the nested members named "b->x" and "b->y" as Origin names them.
    let mut w = W::new();
    let t1 = compound(1, 16, &[("t", 0, T::F8.message()), ("v", 8, T::I4.message()), ("name", 12, T::S(4).message())]);
    let mut raw = Vec::new();
    for (t, v, n) in [(0.5f64, 7i32, "ab"), (1.0, -8, "cdef"), (1.5, 9, "")] {
        raw.extend(t.to_le_bytes());
        raw.extend(v.to_le_bytes());
        let mut s = n.as_bytes().to_vec();
        s.resize(4, 0);
        raw.extend(s);
    }
    let at = w.alloc(&raw);
    let mut layout = vec![3, 1];
    layout.extend(u64s(&[at, raw.len() as u64]));
    let table = w.ohdr(vec![(1, space(&[3])), (3, t1), (8, layout)]);
    let inner = compound(3, 4, &[("x", 0, T::I2.message()), ("y", 2, T::I2.message())]);
    let t3 = compound(3, 8, &[("a", 0, T::F4.message()), ("b", 4, inner)]);
    let mut raw = Vec::new();
    for (a, x, y) in [(1.25f32, 1i16, 2i16), (-2.5, 3, 4)] {
        raw.extend(a.to_le_bytes());
        raw.extend(x.to_le_bytes());
        raw.extend(y.to_le_bytes());
    }
    let mut layout = vec![3, 0];
    layout.extend((raw.len() as u16).to_le_bytes());
    layout.extend(raw);
    let nested = w.ohdr(vec![(1, space(&[2])), (3, t3), (8, layout)]);
    let root = w.group(vec![("table", table), ("nested", nested)]);
    let f = w.finish_v0(root);
    let r = read_hdf5(&f, "records.h5").unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    let names = |s: &str| -> Vec<String> {
        r.workbook.sheets.iter().find(|x| x.name == s).unwrap().columns.iter().map(|c| c.long_name.clone()).collect()
    };
    assert_eq!(names("table"), ["table->t", "table->v", "table->name"]);
    assert_eq!(col(&r, "table", 0).numeric().unwrap(), [0.5, 1.0, 1.5]);
    assert_eq!(col(&r, "table", 1).numeric().unwrap(), [7.0, -8.0, 9.0]);
    assert_eq!(col(&r, "table", 2).text().unwrap(), ["ab", "cdef", ""]);
    assert_eq!(col(&r, "table", 0).comments, "Member of \"/table\"");
    // As Origin 2016 (measured): the first column is X, the others Y.
    assert_eq!(col(&r, "table", 0).designation, Designation::X);
    assert_eq!(col(&r, "table", 1).designation, Designation::Y);
    assert_eq!(names("nested"), ["nested->a", "nested->b->x", "nested->b->y"]);
    assert_eq!(col(&r, "nested", 0).numeric().unwrap(), [1.25, -2.5]);
    assert_eq!(col(&r, "nested", 2).numeric().unwrap(), [2.0, 4.0]);
}

#[test]
fn datasets_of_more_dimensions_come_first() {
    // As Origin 2016 listed its matrices for b.h5 (cube, a2, one): a 3-D dataset before the 2-D ones, then 1-D.
    let mut w = W::new();
    let a2 = w.contiguous(T::F8, &[2, 3], &[11.0, 12.0, 13.0, 21.0, 22.0, 23.0], vec![]);
    let cube = w.contiguous(T::I4, &[2, 2, 3], &(1..=12).map(f64::from).collect::<Vec<_>>(), vec![]);
    let b1 = w.contiguous(T::F8, &[3], &[1.5, 2.5, 3.5], vec![]);
    let root = w.group(vec![("a2", a2), ("cube", cube), ("b1", b1)]);
    let r = read_hdf5(&w.finish_v0(root), "b.h5").unwrap();
    assert_eq!(r.datasets, ["/cube", "/a2", "/b1"]);
    assert_eq!(col(&r, "b1", 0).designation, Designation::X);
}

#[test]
fn corrupt_bytes_give_errors_not_panics() {
    // Every byte of two files the netCDF library wrote, set to 0x00 and to 0xFF in turn: the HDF5 and NetCDF-4 readers
    // must return (data or an error), never panic (T690).
    let files: [&[u8]; 2] = [
        include_bytes!("../../tests/fixtures/netcdf4_lib_a.nc"),
        include_bytes!("../../tests/fixtures/netcdf4_lib_b.nc"),
    ];
    let hook = std::panic::take_hook();
    static WHERE: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    std::panic::set_hook(Box::new(|i| {
        let at = i.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        WHERE
            .lock()
            .unwrap()
            .push(format!("{at} {}", i.payload().downcast_ref::<String>().cloned().unwrap_or_default()));
    }));
    let mut panics = Vec::new();
    for (k, f) in files.iter().enumerate() {
        for at in 0..f.len() {
            for v in [0x00u8, 0xFF] {
                if f[at] == v {
                    continue;
                }
                let mut b = f.to_vec();
                b[at] = v;
                if let Ok(log) = std::env::var("ARGOS_SWEEP_LOG") {
                    let _ = std::fs::write(log, format!("{k} {at} {v}"));
                }
                let ok = std::panic::catch_unwind(|| {
                    let _ = read_hdf5(&b, "x.h5");
                    let _ = crate::netcdf::read_netcdf(&b, "x.nc");
                });
                if ok.is_err() {
                    panics.push((k, at, v));
                }
            }
        }
    }
    std::panic::set_hook(hook);
    let mut sites: Vec<String> = WHERE.lock().unwrap().clone();
    sites.sort();
    sites.dedup_by(|a, b| a.split(' ').next() == b.split(' ').next());
    assert!(panics.is_empty(), "{} panics at {sites:#?}; first {:?}", panics.len(), &panics[..panics.len().min(10)]);
}

#[test]
fn a_continuation_block_too_short_for_its_checksum_is_refused() {
    // An OHDR whose continuation message points at a 6-byte "OCHK" block: an error, not a slice panic (T690).
    let mut w = W::new();
    let ochk = w.alloc(b"OCHK\0\0");
    let mut cont = ochk.to_le_bytes().to_vec();
    cont.extend(6u64.to_le_bytes());
    let root = ohdr2(&mut w, vec![(0x10, cont)]);
    let mut sb = b"\x89HDF\r\n\x1a\n".to_vec();
    sb.extend([2, 8, 8, 0]);
    sb.extend(u64s(&[0, UNDEF, w.buf.len() as u64, root]));
    sb.extend([0; 4]);
    w.buf[..sb.len()].copy_from_slice(&sb);
    let e = read_hdf5(&w.buf, "short.h5").unwrap_err().to_string();
    assert!(e.contains("too short"), "{e}");
}

#[test]
fn object_references_are_left_out_with_a_warning() {
    // A reference dataset (as MATLAB 7.3 cells hold) is addresses, not data: the HDF5 import names it and goes on.
    let mut w = W::new();
    let a = w.contiguous(T::F8, &[2], &[1.0, 2.0], vec![]);
    let r = w.contiguous(T::Ref, &[1], &[a as f64], vec![]);
    let root = w.group(vec![("a", a), ("r", r)]);
    let imp = read_hdf5(&w.finish_v0(root), "refs.h5").unwrap();
    assert_eq!(imp.datasets, ["/a"]);
    assert!(imp.warnings.iter().any(|x| x.contains("/r") && x.contains("references")), "{:?}", imp.warnings);
}

/// An enumeration datatype message over an 8-bit signed integer, with its members as (name, value).
fn enum_type(version: u8, members: &[(&str, i8)]) -> Vec<u8> {
    let mut b = vec![(version << 4) | 8, members.len() as u8, 0, 0];
    b.extend(1u32.to_le_bytes());
    // The base type: a signed 8-bit integer (its own datatype message).
    b.extend([0x10, 0x08, 0, 0]);
    b.extend(1u32.to_le_bytes());
    b.extend([0, 0, 8, 0]);
    for (name, _) in members {
        let mut n = name.as_bytes().to_vec();
        n.push(0);
        if version < 3 {
            n.resize(n.len().div_ceil(8) * 8, 0);
        }
        b.extend(n);
    }
    b.extend(members.iter().map(|(_, v)| *v as u8));
    b
}

#[test]
fn enum_datasets_give_value_and_name_text() {
    // An h5py boolean array (version 1 names, padded to 8): [1, 0, 1, 5] of enum {FALSE 0, TRUE 1}. The value 5 has no
    // member, so it is the bare number.
    let mut w = W::new();
    let flag_raw = vec![1u8, 0, 1, 5];
    let at = w.alloc(&flag_raw);
    let mut layout = vec![3, 1];
    layout.extend(u64s(&[at, flag_raw.len() as u64]));
    let flag = w.ohdr(vec![(1, space(&[4])), (3, enum_type(1, &[("FALSE", 0), ("TRUE", 1)])), (8, layout)]);
    let root = w.group(vec![("flag", flag)]);
    let r = read_hdf5(&w.finish_v0(root), "bools.h5").unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert_eq!(r.datasets, ["/flag"]);
    assert_eq!(col(&r, "flag", 0).text().unwrap(), ["1:TRUE", "0:FALSE", "1:TRUE", "5"]);

    // The same in version 3, where the names are not padded.
    let mut w = W::new();
    let at = w.alloc(&flag_raw);
    let mut layout = vec![3, 1];
    layout.extend(u64s(&[at, flag_raw.len() as u64]));
    let flag = w.ohdr(vec![(1, space(&[4])), (3, enum_type(3, &[("FALSE", 0), ("TRUE", 1)])), (8, layout)]);
    let root = w.group(vec![("flag", flag)]);
    let r = read_hdf5(&w.finish_v0(root), "bools3.h5").unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert_eq!(col(&r, "flag", 0).text().unwrap(), ["1:TRUE", "0:FALSE", "1:TRUE", "5"]);
}

#[test]
fn an_enum_member_between_numbers_keeps_the_members_after_it() {
    // Version 3 record {a i16 @0, flag enum(i8) @2, b i16 @3} of 5 bytes, two records. The enum's bytes must be
    // counted exactly, or b is read from the wrong place.
    let mut w = W::new();
    let i2 = T::I2.message();
    let t =
        compound(3, 5, &[("a", 0, i2.clone()), ("flag", 2, enum_type(3, &[("FALSE", 0), ("TRUE", 1)])), ("b", 3, i2)]);
    let mut raw = Vec::new();
    for (a, flag, b) in [(1i16, 1i8, 2i16), (-3, 0, 4)] {
        raw.extend(a.to_le_bytes());
        raw.push(flag as u8);
        raw.extend(b.to_le_bytes());
    }
    let mut layout = vec![3, 0];
    layout.extend((raw.len() as u16).to_le_bytes());
    layout.extend(raw);
    let rec = w.ohdr(vec![(1, space(&[2])), (3, t), (8, layout)]);
    let root = w.group(vec![("rec", rec)]);
    let r = read_hdf5(&w.finish_v0(root), "enum_members.h5").unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    let names: Vec<String> = r.workbook.sheets[0].columns.iter().map(|c| c.long_name.clone()).collect();
    assert_eq!(names, ["rec->a", "rec->flag", "rec->b"]);
    assert_eq!(col(&r, "rec", 0).numeric().unwrap(), [1.0, -3.0]);
    assert_eq!(col(&r, "rec", 1).text().unwrap(), ["1:TRUE", "0:FALSE"]);
    assert_eq!(col(&r, "rec", 2).numeric().unwrap(), [2.0, 4.0]);
}

#[test]
fn damaged_enum_types_give_warnings_not_panics() {
    // Four damaged enum types, each 8-byte aligned so that the writer's padding does not mend the damage: a member
    // count larger than the names there are; a name without its end mark; values cut short; a base type that is not
    // an integer. Each must be a warning about its dataset, and the file still reads.
    let mut w = W::new();
    let raw = vec![0u8, 1];
    let at = w.alloc(&raw);
    let mut layout = vec![3, 1];
    layout.extend(u64s(&[at, raw.len() as u64]));
    let mut too_many = enum_type(3, &[("A", 0), ("B", 1)]);
    too_many.truncate(too_many.len() - 2);
    too_many[1] = 5;
    let mut unended = enum_type(3, &[("A", 0)]);
    unended.truncate(8 + 12);
    unended.extend(b"AAAAAAAAAAAA");
    let mut short = enum_type(3, &[("A", 0), ("B", 1)]);
    short.truncate(short.len() - 2);
    let mut float_base = enum_type(3, &[("A", 0), ("B", 1)]);
    float_base[8] = 0x11; // the base type's class becomes floating point
    // The enum's own size (bytes 4 to 8) is 2 over an 8-bit base: its values would be cut into the wrong pieces.
    let mut wrong_size = enum_type(3, &[("A", 0), ("B", 1)]);
    wrong_size[4] = 2;
    let mut datasets = Vec::new();
    for t in [too_many, unended, short, float_base, wrong_size] {
        datasets.push(w.ohdr(vec![(1, space(&[2])), (3, t), (8, layout.clone())]));
    }
    let ok = w.contiguous(T::F8, &[2], &[1.0, 2.0], vec![]);
    let root = w.group(vec![
        ("d1", datasets[0]),
        ("d2", datasets[1]),
        ("d3", datasets[2]),
        ("d4", datasets[3]),
        ("d5", datasets[4]),
        ("ok", ok),
    ]);
    let r = read_hdf5(&w.finish_v0(root), "damaged.h5").unwrap();
    assert_eq!(r.datasets, ["/ok"]);
    assert_eq!(r.warnings.len(), 5, "{:?}", r.warnings);
    assert!(r.warnings.iter().all(|x| x.starts_with("/d")), "{:?}", r.warnings);
    // Each damage is named as such (a refusal of the class alone would not say which).
    for what in ["enum member name", "enum member value", "base type is not an integer", "size differs"] {
        assert!(r.warnings.iter().any(|x| x.contains(what)), "{what}: {:?}", r.warnings);
    }
}

#[test]
fn an_enum_name_repeated_over_many_values_is_refused_not_copied() {
    // A member name of 60,000 bytes (a file of about 160 KB) over 100,000 values would be 6 GB of text: a warning,
    // not an allocation of that size.
    let mut w = W::new();
    let raw = vec![0u8; 100_000];
    let at = w.alloc(&raw);
    let mut layout = vec![3, 1];
    layout.extend(u64s(&[at, raw.len() as u64]));
    let long = "N".repeat(60_000);
    let big = w.ohdr(vec![(1, space(&[100_000])), (3, enum_type(3, &[(long.as_str(), 0)])), (8, layout)]);
    let ok = w.contiguous(T::F8, &[2], &[1.0, 2.0], vec![]);
    let root = w.group(vec![("big", big), ("ok", ok)]);
    let r = read_hdf5(&w.finish_v0(root), "long_names.h5").unwrap();
    assert_eq!(r.datasets, ["/ok"]);
    assert!(r.warnings.iter().any(|x| x.starts_with("/big") && x.contains("too large")), "{:?}", r.warnings);
}

#[test]
fn enum_data_sets_do_not_take_the_sheet_names_of_the_others() {
    // /a/flag is an enum (read now) and /b/flag an integer (read before). The integer keeps the name "flag" it had
    // before, so a Re-Import finds its numbers in that sheet; the enum is "flag2".
    let mut w = W::new();
    let raw = vec![1u8, 0];
    let at = w.alloc(&raw);
    let mut layout = vec![3, 1];
    layout.extend(u64s(&[at, raw.len() as u64]));
    let a_flag = w.ohdr(vec![(1, space(&[2])), (3, enum_type(3, &[("FALSE", 0), ("TRUE", 1)])), (8, layout)]);
    let b_flag = w.contiguous(T::I2, &[2], &[5.0, 6.0], vec![]);
    let ga = w.group(vec![("flag", a_flag)]);
    let gb = w.group(vec![("flag", b_flag)]);
    let root = w.group(vec![("a", ga.0), ("b", gb.0)]);
    let r = read_hdf5(&w.finish_v0(root), "same_leaf.h5").unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert_eq!(col(&r, "flag", 0).numeric().unwrap(), [5.0, 6.0]);
    assert_eq!(col(&r, "flag2", 0).text().unwrap(), ["1:TRUE", "0:FALSE"]);
}

#[test]
fn the_enum_texts_of_a_file_are_capped_together() {
    // Each enumeration may give 60 MB of text by its longest member name, under the 256 MB cap; five are over it. No
    // value has the long name, so the test itself needs little memory.
    let raw = |n: usize| vec![1u8; n];
    // Five data sets: the fifth is refused.
    let mut w = W::new();
    let at = w.alloc(&raw(1000));
    let mut layout = vec![3, 1];
    layout.extend(u64s(&[at, 1000]));
    let long = "N".repeat(60_000);
    let mut sets = Vec::new();
    for name in ["d1", "d2", "d3", "d4", "d5"] {
        let t = enum_type(3, &[(long.as_str(), 0)]);
        sets.push((name, w.ohdr(vec![(1, space(&[1000])), (3, t), (8, layout.clone())])));
    }
    let root = w.group(sets);
    let r = read_hdf5(&w.finish_v0(root), "many_sets.h5").unwrap();
    assert_eq!(r.datasets, ["/d1", "/d2", "/d3", "/d4"]);
    assert_eq!(r.warnings.len(), 1, "{:?}", r.warnings);
    assert!(r.warnings[0].starts_with("/d5") && r.warnings[0].contains("too large"), "{:?}", r.warnings);

    // Five members of one record: the record is refused, and what its members took does not count for the next one.
    let mut w = W::new();
    let long = "N".repeat(12_000);
    let names = ["a", "b", "c", "d", "e"];
    let members: Vec<_> = names.iter().zip(0u32..).map(|(n, k)| (*n, k, enum_type(3, &[(long.as_str(), 0)]))).collect();
    let mut layout = vec![3, 1];
    let at = w.alloc(&raw(5 * 5000));
    layout.extend(u64s(&[at, 5 * 5000]));
    let rec = w.ohdr(vec![(1, space(&[5000])), (3, compound(3, 5, &members)), (8, layout.clone())]);
    let small = w.ohdr(vec![(1, space(&[5000])), (3, compound(3, 5, &members[..2])), (8, layout)]);
    let root = w.group(vec![("rec", rec), ("small", small)]);
    let r = read_hdf5(&w.finish_v0(root), "many_members.h5").unwrap();
    assert_eq!(r.datasets, ["/small"], "{:?}", r.warnings);
    assert!(r.warnings.iter().any(|x| x.starts_with("/rec") && x.contains("too large")), "{:?}", r.warnings);
}

#[test]
fn a_re_import_leaves_out_the_columns_of_the_sheet_they_were_unticked_in() {
    // Books of an earlier version, which left out what holds an enumeration: only sheet "m" (t, u, v), with column t or
    // u unticked. The file's enum dataset, which comes first, is a column alone or a record of three.
    use crate::{ImportKind, apply_import_column_selection, import_file, import_file_again};
    let write = |record: bool, with_m: bool, add: f64| {
        let mut w = W::new();
        let t = enum_type(3, &[("FALSE", 0), ("TRUE", 1)]);
        let (t, size) = match record {
            true => (compound(3, 3, &[("p", 0, t.clone()), ("q", 1, t.clone()), ("r", 2, t)]), 3),
            false => (t, 1),
        };
        let at = w.alloc(&vec![1u8; 2 * size]);
        let mut layout = vec![3, 1];
        layout.extend(u64s(&[at, 2 * size as u64]));
        let flag = w.ohdr(vec![(1, space(&[2])), (3, t), (8, layout)]);
        let i2 = T::I2.message();
        let t = compound(3, 6, &[("t", 0, i2.clone()), ("u", 2, i2.clone()), ("v", 4, i2)]);
        let raw = T::I2.pack(&[1.0, 10.0, 100.0, 2.0, 20.0, 200.0].map(|v| v + add));
        let at = w.alloc(&raw);
        let mut layout = vec![3, 1];
        layout.extend(u64s(&[at, raw.len() as u64]));
        let m = w.ohdr(vec![(1, space(&[2])), (3, t), (8, layout)]);
        let mut sets = vec![("flag", flag)];
        if with_m {
            sets.push(("m", m));
        }
        let root = w.group(sets);
        w.finish_v0(root)
    };
    let dir = std::env::temp_dir().join(format!("argos-hdf5-unticked-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("m.h5");
    for (record, unticked) in [(false, 0), (false, 1), (true, 0), (true, 1)] {
        std::fs::write(&path, write(record, true, 0.0)).unwrap();
        let mut first = import_file(&path, ImportKind::Auto, &Default::default(), &Default::default()).unwrap();
        first.workbook.sheets.remove(0);
        apply_import_column_selection(&mut first, &[(0, vec![unticked])].into()).unwrap();
        let mut p = argos_core::Project::new();
        let book = p.adopt_workbook(first.workbook);
        // The second time from what the first saved; the third the file has lost "m"; then it is back.
        for (with_m, add) in [(true, 1.0), (true, 2.0), (false, 3.0), (true, 4.0)] {
            std::fs::write(&path, write(record, with_m, add)).unwrap();
            let source = p.workbook(book).unwrap().source.clone().unwrap();
            assert_eq!(source.excluded_columns, [(0, vec![unticked])].into());
            let again = import_file_again(&path, ImportKind::Auto, &source).unwrap();
            let report = p.replace_book_data(book, &again.workbook).unwrap();
            assert_eq!((report.ignored, report.missing_sheets.is_empty()), (0, with_m));
            assert_eq!(report.ignored_sheets, ["flag"]);
            let b = p.workbook(book).unwrap();
            let got: Vec<Vec<f64>> = b.sheets[0].columns.iter().map(|c| c.numeric().unwrap().to_vec()).collect();
            let mut want: Vec<Vec<f64>> = [1.0, 10.0, 100.0].map(|v| vec![v + add, 2.0 * v + add]).to_vec();
            want.remove(unticked);
            if !with_m {
                want = vec![Vec::new(); 2];
            }
            assert_eq!(got, want, "record {record}, unticked {unticked}, added {add}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
