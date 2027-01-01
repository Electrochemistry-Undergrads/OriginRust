//! Hand-written NetCDF-4 files: HDF5 with superblock 2, version 2 object headers, creation-ordered links (compact,
//! or dense in a fractal heap with a version 2 B-tree name index), dimension scales and DIMENSION_LIST references.

use crate::netcdf::read_netcdf;

const UNDEF: u64 = u64::MAX;

struct W {
    buf: Vec<u8>,
    /// Global heap objects (index from 1), written at the end.
    heap: Vec<Vec<u8>>,
    heap_at: u64,
}

impl W {
    fn new() -> Self {
        // The global heap collection sits at 48, right after the superblock, with room for 4 KiB.
        W { buf: vec![0; 48 + 4096], heap: Vec::new(), heap_at: 48 }
    }

    fn alloc(&mut self, b: &[u8]) -> u64 {
        let at = self.buf.len() as u64;
        self.buf.extend(b);
        self.buf.resize(self.buf.len().div_ceil(8) * 8, 0);
        at
    }

    fn ohdr(&mut self, msgs: &[(u8, Vec<u8>)]) -> u64 {
        let mut body = Vec::new();
        for (t, d) in msgs {
            body.push(*t);
            body.extend((d.len() as u16).to_le_bytes());
            body.push(0);
            body.extend(d);
        }
        let mut h = b"OHDR".to_vec();
        h.extend([2, 2]);
        h.extend((body.len() as u32).to_le_bytes());
        h.extend(body);
        h.extend([0; 4]);
        self.alloc(&h)
    }

    /// A global heap object holding `addrs`; gives its index.
    fn refs(&mut self, addrs: &[u64]) -> u32 {
        self.heap.push(addrs.iter().flat_map(|a| a.to_le_bytes()).collect());
        self.heap.len() as u32
    }

    fn finish(mut self, root: u64) -> Vec<u8> {
        let mut g = b"GCOL".to_vec();
        g.extend([1, 0, 0, 0]);
        g.extend(4096u64.to_le_bytes());
        for (i, o) in self.heap.iter().enumerate() {
            g.extend((i as u16 + 1).to_le_bytes());
            g.extend([0, 0, 0, 0, 0, 0]);
            g.extend((o.len() as u64).to_le_bytes());
            let mut o = o.clone();
            o.resize(o.len().div_ceil(8) * 8, 0);
            g.extend(o);
        }
        self.buf[48..48 + g.len()].copy_from_slice(&g);
        let mut sb = b"\x89HDF\r\n\x1a\n".to_vec();
        sb.extend([2, 8, 8, 0]);
        for v in [0, UNDEF, self.buf.len() as u64, root] {
            sb.extend(v.to_le_bytes());
        }
        sb.extend([0; 4]);
        self.buf[..48].copy_from_slice(&sb);
        self.buf
    }
}

/// A version 3 attribute message: name, datatype, dataspace and data bytes.
fn attr(name: &str, dtype: Vec<u8>, space: Vec<u8>, data: Vec<u8>) -> (u8, Vec<u8>) {
    let mut nm = name.as_bytes().to_vec();
    nm.push(0);
    let mut b = vec![3, 0];
    b.extend((nm.len() as u16).to_le_bytes());
    b.extend((dtype.len() as u16).to_le_bytes());
    b.extend((space.len() as u16).to_le_bytes());
    b.push(0);
    b.extend(nm);
    b.extend(dtype);
    b.extend(space);
    b.extend(data);
    (12, b)
}

fn scalar() -> Vec<u8> {
    vec![2, 0, 0, 0]
}

fn simple(n: u64) -> Vec<u8> {
    let mut s = vec![2, 1, 0, 1];
    s.extend(n.to_le_bytes());
    s
}

fn text_attr(name: &str, value: &str) -> (u8, Vec<u8>) {
    let mut t = vec![0x13, 0, 0, 0];
    t.extend((value.len() as u32).to_le_bytes());
    attr(name, t, scalar(), value.as_bytes().to_vec())
}

fn int_attr(name: &str, v: i32) -> (u8, Vec<u8>) {
    let mut t = vec![0x10, 0x08, 0, 0];
    t.extend(4u32.to_le_bytes());
    t.extend([0, 0, 32, 0]);
    attr(name, t, scalar(), v.to_le_bytes().to_vec())
}

fn f64_type() -> Vec<u8> {
    let mut t = vec![0x11, 0x20, 0x3f, 0];
    t.extend(8u32.to_le_bytes());
    t.extend([0, 0, 64, 0, 52, 11, 0, 52, 0xff, 3, 0, 0]);
    t
}

fn f64_attr(name: &str, v: f64) -> (u8, Vec<u8>) {
    attr(name, f64_type(), scalar(), v.to_le_bytes().to_vec())
}

/// DIMENSION_LIST: one element (a 1-D variable) referring to `dim` through global heap object `index`.
fn dimension_list(w: &mut W, dim: u64) -> (u8, Vec<u8>) {
    let index = w.refs(&[dim]);
    let mut t = vec![0x19, 0, 0, 0];
    t.extend(16u32.to_le_bytes());
    t.extend([0x17, 0, 0, 0]);
    t.extend(8u32.to_le_bytes());
    let mut data = 1u32.to_le_bytes().to_vec();
    data.extend(w.heap_at.to_le_bytes());
    data.extend(index.to_le_bytes());
    attr("DIMENSION_LIST", t, simple(1), data)
}

/// A 1-D float64 variable with attributes; gives its header address.
fn variable(w: &mut W, v: &[f64], attrs: Vec<(u8, Vec<u8>)>) -> u64 {
    variable_in(w, simple(v.len() as u64), v, attrs)
}

/// A float64 variable of the dataspace `space` (a `simple` one, or a two-dimensional one) with attributes.
fn variable_in(w: &mut W, space: Vec<u8>, v: &[f64], attrs: Vec<(u8, Vec<u8>)>) -> u64 {
    let raw: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    let at = w.alloc(&raw);
    let mut layout = vec![4, 1];
    layout.extend(at.to_le_bytes());
    layout.extend((raw.len() as u64).to_le_bytes());
    let mut msgs = vec![(1, space), (3, f64_type()), (8, layout)];
    msgs.extend(attrs);
    w.ohdr(&msgs)
}

/// A two-dimensional dataspace of `rows` by `cols`.
fn simple2(rows: u64, cols: u64) -> Vec<u8> {
    let mut s = vec![2, 2, 0, 1];
    s.extend(rows.to_le_bytes());
    s.extend(cols.to_le_bytes());
    s
}

/// A link message with a creation order.
fn link(name: &str, addr: u64, order: u64) -> Vec<u8> {
    let mut b = vec![1, 4];
    b.extend(order.to_le_bytes());
    b.push(name.len() as u8);
    b.extend(name.as_bytes());
    b.extend(addr.to_le_bytes());
    b
}

/// The variables of the test file: time (a coordinate), x (a dimension without a variable), then T(time), P(x),
/// Q(time) defined in that order; gives (name, address, creation order).
fn variables(w: &mut W) -> Vec<(&'static str, u64, u64)> {
    let time = variable(
        w,
        &[0.0, 1.0, 2.0],
        vec![
            text_attr("CLASS", "DIMENSION_SCALE"),
            text_attr("NAME", "time"),
            int_attr("_Netcdf4Dimid", 0),
            text_attr("units", "s"),
        ],
    );
    let x = variable(
        w,
        &[0.0, 0.0],
        vec![
            text_attr("CLASS", "DIMENSION_SCALE"),
            text_attr("NAME", "This is a netCDF dimension but not a netCDF variable.         2"),
            int_attr("_Netcdf4Dimid", 1),
        ],
    );
    let dl = dimension_list(w, time);
    let t = variable(
        w,
        &[20.5, -999.0, 22.0],
        vec![text_attr("units", "degC"), text_attr("long_name", "Temperature"), f64_attr("_FillValue", -999.0), dl],
    );
    let dl = dimension_list(w, x);
    let p = variable(w, &[1.5, 2.5], vec![dl]);
    let dl = dimension_list(w, time);
    let q = variable(w, &[7.0, 8.0, 9.0], vec![dl]);
    vec![("time", time, 0), ("x", x, 1), ("T", t, 2), ("P", p, 3), ("Q", q, 4)]
}

fn check(r: &crate::netcdf::NetcdfImport) {
    let s = &r.workbook.sheets[0];
    // The last dimension (x) first: P; then time's variables in definition order: time, T, Q.
    let names: Vec<&str> = s.columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names, ["P", "time", "T", "Q"]);
    assert_eq!(s.name, "Q");
    let c = |i: usize| &s.columns[i];
    assert_eq!(c(1).designation, argos_core::column::Designation::X);
    assert_eq!(c(0).designation, argos_core::column::Designation::Y);
    assert_eq!((c(1).units.as_str(), c(0).units.as_str()), ("s", "None"));
    assert_eq!((c(2).units.as_str(), c(2).comments.as_str()), ("degC", "Temperature"));
    let t = c(2).numeric().unwrap();
    assert_eq!(t[0], 20.5);
    assert!(t[1].is_nan());
    assert_eq!(c(0).numeric().unwrap(), [1.5, 2.5]);
    assert_eq!(c(3).numeric().unwrap(), [7.0, 8.0, 9.0]);
}

#[test]
fn compact_links_in_creation_order() {
    let mut w = W::new();
    let vars = variables(&mut w);
    // Link messages listed out of order: the creation order decides.
    let mut msgs: Vec<(u8, Vec<u8>)> = vars.iter().rev().map(|(n, a, o)| (6, link(n, *a, *o))).collect();
    msgs.push(text_attr("title", "test file"));
    let root = w.ohdr(&msgs);
    let f = w.finish(root);
    let r = read_netcdf(&f, "C:/data/four.nc").unwrap();
    check(&r);
    assert_eq!(r.workbook.long_name, "C:/data/four.nc");
    assert_eq!(r.attributes, [("title".to_string(), "test file".to_string())]);
}

#[test]
fn dense_links_in_a_fractal_heap() {
    let mut w = W::new();
    let vars = variables(&mut w);
    // A fractal heap whose root is one direct block holding the link messages.
    let heap_header_at = w.buf.len() as u64 + 4096;
    let mut block = b"FHDB".to_vec();
    block.push(0);
    block.extend(heap_header_at.to_le_bytes());
    block.extend(0u32.to_le_bytes());
    let mut ids = Vec::new();
    for (n, a, o) in &vars {
        let off = block.len() as u32;
        let m = link(n, *a, *o);
        let mut id = vec![0u8];
        id.extend(off.to_le_bytes());
        id.extend((m.len() as u16).to_le_bytes());
        ids.push(id);
        block.extend(m);
    }
    block.resize(512, 0);
    let block_at = w.alloc(&block);
    w.buf.resize(heap_header_at as usize, 0);
    let mut h = b"FRHP".to_vec();
    h.push(0);
    h.extend(7u16.to_le_bytes());
    h.extend(0u16.to_le_bytes());
    h.push(0);
    h.extend(4096u32.to_le_bytes());
    h.extend(0u64.to_le_bytes());
    h.extend(UNDEF.to_le_bytes());
    h.extend(0u64.to_le_bytes());
    h.extend(UNDEF.to_le_bytes());
    for _ in 0..8 {
        h.extend(0u64.to_le_bytes());
    }
    h.extend(4u16.to_le_bytes());
    h.extend(512u64.to_le_bytes());
    h.extend(65536u64.to_le_bytes());
    h.extend(32u16.to_le_bytes());
    h.extend(0u16.to_le_bytes());
    h.extend(block_at.to_le_bytes());
    h.extend(0u16.to_le_bytes());
    h.extend([0; 4]);
    assert_eq!(w.alloc(&h), heap_header_at);
    // The name index: one leaf of type 5 records (hash, heap ID), the hashes left zero.
    let mut leaf = b"BTLF".to_vec();
    leaf.extend([0, 5]);
    for id in &ids {
        leaf.extend([0; 4]);
        leaf.extend(id);
    }
    leaf.extend([0; 4]);
    let leaf_at = w.alloc(&leaf);
    let mut bt = b"BTHD".to_vec();
    bt.extend([0, 5]);
    bt.extend(512u32.to_le_bytes());
    bt.extend(11u16.to_le_bytes());
    bt.extend(0u16.to_le_bytes());
    bt.extend([100, 40]);
    bt.extend(leaf_at.to_le_bytes());
    bt.extend((ids.len() as u16).to_le_bytes());
    bt.extend((ids.len() as u64).to_le_bytes());
    bt.extend([0; 4]);
    let bt_at = w.alloc(&bt);
    let mut info = vec![0, 1];
    info.extend(5u64.to_le_bytes());
    info.extend(heap_header_at.to_le_bytes());
    info.extend(bt_at.to_le_bytes());
    let root = w.ohdr(&[(2, info)]);
    let f = w.finish(root);
    check(&read_netcdf(&f, "dense.nc").unwrap());
}

#[test]
fn groups_and_two_dimensional_variables_are_left_out() {
    let mut w = W::new();
    let a = variable(&mut w, &[1.0, 2.0], vec![text_attr("CLASS", "DIMENSION_SCALE"), int_attr("_Netcdf4Dimid", 0)]);
    let sub = w.ohdr(&[]);
    let mut m = vec![(1u8, {
        let mut s = vec![2, 2, 0, 1];
        s.extend(2u64.to_le_bytes());
        s.extend(2u64.to_le_bytes());
        s
    })];
    let raw: Vec<u8> = [1.0f64, 2.0, 3.0, 4.0].iter().flat_map(|x| x.to_le_bytes()).collect();
    let at = w.alloc(&raw);
    let mut layout = vec![4, 1];
    layout.extend(at.to_le_bytes());
    layout.extend(32u64.to_le_bytes());
    m.push((3, f64_type()));
    m.push((8, layout));
    let grid = w.ohdr(&m);
    let root = w.ohdr(&[(6, link("a", a, 0)), (6, link("grid", grid, 1)), (6, link("sub", sub, 2))]);
    let f = w.finish(root);
    let r = read_netcdf(&f, "g.nc").unwrap();
    // The coordinate "a" is read; the 2-D grid and the group "sub" are left out.
    assert_eq!(r.workbook.sheets[0].columns.len(), 1);
    assert!(r.skipped.iter().any(|s| s.starts_with("grid")), "{:?}", r.skipped);
    assert!(r.warnings.iter().any(|w| w.contains("groups")), "{:?}", r.warnings);
    let e = read_netcdf(b"\x89HDF\r\n\x1a\n........", "four.nc").unwrap_err().to_string();
    assert!(e.contains("NetCDF-4"), "{e}");
}

#[test]
fn files_the_netcdf_library_wrote() {
    // Written by Origin 2016's own netcdf.dll (4.0.1 over HDF5 1.8.6, T686): version 2 object headers whose chunk size
    // counts the messages only. The same variables as `variables` above.
    let r = read_netcdf(include_bytes!("../../tests/fixtures/netcdf4_lib_a.nc"), "liba.nc").unwrap();
    check(&r);
    // Every numeric type the library writes; the 2-D grid and the scalar z left out.
    let r = read_netcdf(include_bytes!("../../tests/fixtures/netcdf4_lib_b.nc"), "libb.nc").unwrap();
    let s = &r.workbook.sheets[0];
    let names: Vec<&str> = s.columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names, ["c", "g", "n", "b", "u", "s", "f", "l", "us", "ui"]);
    assert_eq!(s.columns[0].cell_text(0), "abc");
    let v = |i: usize| s.columns[i].numeric().unwrap();
    assert_eq!(v(3), [-2.0, 0.0, 5.0]);
    assert_eq!(v(4), [250.0, 1.0, 2.0]);
    assert!(v(5)[1].is_nan(), "the _FillValue 0 is empty");
    assert_eq!((v(8)[0], v(9)[0]), (600.0, 70000.0));
    assert!(r.skipped.iter().any(|s| s.starts_with("grid")), "{:?}", r.skipped);
}

#[test]
fn enum_variables_are_left_out_with_a_warning() {
    // T665: a boolean variable (an enumeration over int8) between two numeric ones on dimension x. It is left out, so
    // the columns of the file stay as they were before enumerations were read (a Re-Import fills by position).
    let mut w = W::new();
    let x = variable(
        &mut w,
        &[0.0, 0.0],
        vec![
            text_attr("CLASS", "DIMENSION_SCALE"),
            text_attr("NAME", "This is a netCDF dimension but not a netCDF variable.         2"),
            int_attr("_Netcdf4Dimid", 0),
        ],
    );
    let dl = dimension_list(&mut w, x);
    let a = variable(&mut w, &[1.0, 2.0], vec![dl]);
    let mut enum_t = vec![(3 << 4) | 8, 2, 0, 0];
    enum_t.extend(1u32.to_le_bytes());
    enum_t.extend([0x10, 0x08, 0, 0]);
    enum_t.extend(1u32.to_le_bytes());
    enum_t.extend([0, 0, 8, 0]);
    enum_t.extend(b"FALSE\0TRUE\0");
    enum_t.extend([0, 1]);
    let raw = vec![1u8, 0];
    let at = w.alloc(&raw);
    let mut layout = vec![3, 1];
    layout.extend(at.to_le_bytes());
    layout.extend((raw.len() as u64).to_le_bytes());
    // A record of one enumeration, `ok`, which was refused with a warning before enumerations were read.
    let mut rec_t = vec![(3 << 4) | 6, 1, 0, 0];
    rec_t.extend(1u32.to_le_bytes());
    rec_t.extend(b"ok\0\0");
    rec_t.extend(&enum_t);
    let dl = dimension_list(&mut w, x);
    let rec = w.ohdr(&[(1, simple(2)), (3, rec_t), (8, layout.clone()), dl]);
    let dl = dimension_list(&mut w, x);
    let flag = w.ohdr(&[(1, simple(2)), (3, enum_t), (8, layout), dl]);
    let dl = dimension_list(&mut w, x);
    let y = variable(&mut w, &[3.0, 4.0], vec![dl]);
    let root = w.ohdr(&[
        (6, link("x", x, 0)),
        (6, link("a", a, 1)),
        (6, link("flag", flag, 2)),
        (6, link("rec", rec, 3)),
        (6, link("y", y, 4)),
    ]);
    let r = read_netcdf(&w.finish(root), "enum.nc").unwrap();
    let names: Vec<&str> = r.workbook.sheets[0].columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names, ["a", "y"]);
    assert_eq!(r.workbook.sheets[0].columns[1].numeric().unwrap(), [3.0, 4.0]);
    assert!(r.warnings.iter().any(|w| w.starts_with("flag:") && w.contains("enumeration")), "{:?}", r.warnings);
    assert!(r.warnings.iter().any(|w| w.starts_with("rec: compound variables")), "{:?}", r.warnings);
}

/// A group object: its links in creation order, and its attributes.
fn group(w: &mut W, links: &[(&str, u64)], attrs: Vec<(u8, Vec<u8>)>) -> u64 {
    let mut msgs: Vec<(u8, Vec<u8>)> = links.iter().enumerate().map(|(i, (n, a))| (6, link(n, *a, i as u64))).collect();
    msgs.extend(attrs);
    w.ohdr(&msgs)
}

/// A coordinate variable (a dimension scale) of `n` values with its dimension id.
fn coordinate(w: &mut W, name: &str, id: i32, values: &[f64]) -> u64 {
    variable(
        w,
        values,
        vec![text_attr("CLASS", "DIMENSION_SCALE"), text_attr("NAME", name), int_attr("_Netcdf4Dimid", id)],
    )
}

/// T(time) = 20.5, 21, 22 in group "a" and P(z) = 1.5, 2.5 in "a/deep", with z its own dimension; `time` is in the root.
fn nested_file() -> Vec<u8> {
    let mut w = W::new();
    let time = coordinate(&mut w, "time", 0, &[0.0, 1.0, 2.0]);
    let dl = dimension_list(&mut w, time);
    let t = variable(&mut w, &[20.5, 21.0, 22.0], vec![dl, text_attr("units", "degC")]);
    let z = coordinate(&mut w, "z", 1, &[10.0, 20.0]);
    let dl = dimension_list(&mut w, z);
    let p = variable(&mut w, &[1.5, 2.5], vec![dl]);
    let deep = group(&mut w, &[("z", z), ("P", p)], vec![]);
    let a = group(&mut w, &[("T", t), ("deep", deep)], vec![text_attr("title", "inner")]);
    let root = group(&mut w, &[("time", time), ("a", a)], vec![text_attr("title", "test file")]);
    w.finish(root)
}

#[test]
fn variables_of_groups_are_sheets_of_their_own() {
    let r = read_netcdf(&nested_file(), "nested.nc").unwrap();
    let names: Vec<&str> = r.workbook.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["time", "a", "a_deep"]);
    // The group "a" holds T and, in front of it, the coordinate time of the root as X.
    let a = &r.workbook.sheets[1];
    let names: Vec<&str> = a.columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names, ["time", "/a/T"]);
    assert_eq!(a.columns[0].designation, argos_core::column::Designation::X);
    assert_eq!(a.columns[0].numeric().unwrap(), [0.0, 1.0, 2.0]);
    assert_eq!(a.columns[1].numeric().unwrap(), [20.5, 21.0, 22.0]);
    assert_eq!(a.columns[1].units, "degC");
    // The group "a/deep" holds its own coordinate z (X) and P.
    let deep = &r.workbook.sheets[2];
    let names: Vec<&str> = deep.columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names, ["/a/deep/z", "/a/deep/P"]);
    assert_eq!(deep.columns[0].designation, argos_core::column::Designation::X);
    assert_eq!(deep.columns[1].numeric().unwrap(), [1.5, 2.5]);
    // The root's sheet is unchanged; the attributes of the groups are facts too.
    assert_eq!(r.workbook.sheets[0].columns.len(), 1);
    assert_eq!(r.attributes[0], ("title".to_string(), "test file".to_string()));
    assert!(r.attributes.contains(&("/a: title".to_string(), "inner".to_string())), "{:?}", r.attributes);
    assert!(r.attributes.contains(&("Sheet a_deep".to_string(), "/a/deep".to_string())), "{:?}", r.attributes);
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
}

#[test]
fn a_file_with_all_its_variables_in_groups_is_imported() {
    let mut w = W::new();
    let own = coordinate(&mut w, "c", 0, &[1.0, 2.0, 3.0]);
    let b = group(&mut w, &[("c", own)], vec![]);
    let root = group(&mut w, &[("b", b)], vec![]);
    let r = read_netcdf(&w.finish(root), "only_groups.nc").unwrap();
    assert_eq!(r.workbook.sheets.len(), 1);
    assert_eq!(r.workbook.sheets[0].name, "b");
    assert_eq!(r.workbook.sheets[0].columns[0].long_name, "/b/c");
    assert_eq!(r.workbook.sheets[0].columns[0].numeric().unwrap(), [1.0, 2.0, 3.0]);
}

#[test]
fn sheet_names_of_groups_are_unique_and_short() {
    // "/x/y" is named x_y; "/x_y" then gets x_y2.
    let mut w = W::new();
    let c1 = coordinate(&mut w, "c", 0, &[1.0, 2.0]);
    let inner = group(&mut w, &[("c", c1)], vec![]);
    let x = group(&mut w, &[("y", inner)], vec![]);
    let c2 = coordinate(&mut w, "d", 1, &[3.0, 4.0]);
    let flat = group(&mut w, &[("d", c2)], vec![]);
    let root = group(&mut w, &[("x", x), ("x_y", flat)], vec![]);
    let r = read_netcdf(&w.finish(root), "names.nc").unwrap();
    let names: Vec<&str> = r.workbook.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["x_y", "x_y2"]);
}

#[test]
fn a_group_linking_back_and_a_very_deep_nesting_give_no_copy_and_no_hang() {
    // A group that links to the root again: read once.
    let mut w = W::new();
    let time = coordinate(&mut w, "time", 0, &[0.0, 1.0]);
    // The group "a" links to itself: the object it will be written at is the next one.
    let me = w.buf.len() as u64;
    let a = group(&mut w, &[("t", time), ("again", me)], vec![]);
    assert_eq!(a, me);
    let root = group(&mut w, &[("time", time), ("a", a)], vec![]);
    let r = read_netcdf(&w.finish(root), "loop.nc").unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert_eq!(r.workbook.sheets.len(), 2, "the root and the group, each once");
    // Forty groups nested in each other: the deep ones are not read, with a warning, and the file is read.
    let mut w = W::new();
    let leaf = coordinate(&mut w, "leaf", 0, &[1.0, 2.0]);
    let mut at = leaf;
    for _ in 0..40 {
        at = group(&mut w, &[("g", at)], vec![]);
    }
    let top = coordinate(&mut w, "top", 1, &[5.0, 6.0]);
    let root = group(&mut w, &[("top", top), ("g", at)], vec![]);
    let r = read_netcdf(&w.finish(root), "deep.nc").unwrap();
    assert_eq!(r.workbook.sheets.len(), 1, "the root's variable only");
    assert!(r.warnings.iter().any(|w| w.contains("nested deeper than 32")), "{:?}", r.warnings);
}

/// Written by the netCDF package (netCDF4 1.7.6, NETCDF4 format, T666): the root's dimension time is used by the
/// variables of the groups a and b, z is the dimension of a/deep. Its values are those the package reads back.
#[test]
fn groups_written_by_the_netcdf_library_are_sheets() {
    let r = read_netcdf(include_bytes!("../../tests/fixtures/netcdf4_groups.nc"), "groups.nc").unwrap();
    let names: Vec<&str> = r.workbook.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["time", "a", "a_deep", "b"]);
    let a = &r.workbook.sheets[1];
    assert_eq!(a.columns[0].designation, argos_core::column::Designation::X);
    assert_eq!(a.columns[0].numeric().unwrap(), [0.0, 1.0, 2.0]);
    assert_eq!(a.columns[1].numeric().unwrap(), [20.5, 21.0, 22.0]);
    assert_eq!(a.columns[1].units, "degC");
    let deep = &r.workbook.sheets[2];
    assert_eq!(deep.columns[0].numeric().unwrap(), [10.0, 20.0]);
    assert_eq!(deep.columns[1].numeric().unwrap(), [1.5, 2.5]);
    let b = &r.workbook.sheets[3];
    assert_eq!(b.columns[1].long_name, "/b/U");
    assert_eq!(b.columns[1].numeric().unwrap(), [7.0, 8.0, 9.0]);
    assert!(r.attributes.contains(&("/a: title".to_string(), "inner".to_string())), "{:?}", r.attributes);
    assert!(r.attributes.contains(&("Sheet a_deep".to_string(), "/a/deep".to_string())), "{:?}", r.attributes);
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
}

#[test]
fn a_two_dimensional_coordinate_of_the_root_is_not_copied_into_a_group() {
    // A CF station name: station(station, strlen) is a two-dimensional dimension scale of the root. The group's T
    // on station takes the station's values as X only when they are one-dimensional: flattened, they are no column.
    let mut w = W::new();
    let station = variable_in(
        &mut w,
        simple2(3, 2),
        &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
        vec![text_attr("CLASS", "DIMENSION_SCALE"), text_attr("NAME", "station"), int_attr("_Netcdf4Dimid", 0)],
    );
    let dl = dimension_list(&mut w, station);
    let t = variable(&mut w, &[20.5, 21.0, 22.0], vec![dl]);
    let a = group(&mut w, &[("T", t)], vec![]);
    let root = group(&mut w, &[("station", station), ("a", a)], vec![]);
    let r = read_netcdf(&w.finish(root), "stations.nc").unwrap();
    assert_eq!(r.workbook.sheets.len(), 1, "the root has no one-dimensional variable");
    let a = &r.workbook.sheets[0];
    assert_eq!(a.name, "a");
    let names: Vec<&str> = a.columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names, ["/a/T"]);
    assert_eq!(a.columns[0].numeric().unwrap(), [20.5, 21.0, 22.0]);
}

#[test]
fn the_root_sheet_is_named_after_its_last_column_not_a_trailing_compound() {
    // The compound variable "rec" comes last in the file and is not imported: the root's sheet is "a", the last
    // column it holds, as before groups were read.
    let mut w = W::new();
    let time = coordinate(&mut w, "time", 0, &[0.0, 1.0]);
    let dl = dimension_list(&mut w, time);
    let a = variable(&mut w, &[1.0, 2.0], vec![dl]);
    let mut rec_t = vec![(3 << 4) | 6, 1, 0, 0];
    rec_t.extend(4u32.to_le_bytes());
    rec_t.extend(b"ok\0\0");
    rec_t.extend([0x10, 0x08, 0, 0]);
    rec_t.extend(4u32.to_le_bytes());
    rec_t.extend([0, 0, 32, 0]);
    let raw = vec![1u8, 0, 0, 0, 2, 0, 0, 0];
    let at = w.alloc(&raw);
    let mut layout = vec![3, 1];
    layout.extend(at.to_le_bytes());
    layout.extend((raw.len() as u64).to_le_bytes());
    let dl = dimension_list(&mut w, time);
    let rec = w.ohdr(&[(1, simple(2)), (3, rec_t), (8, layout), dl]);
    let root = group(&mut w, &[("time", time), ("a", a), ("rec", rec)], vec![]);
    let r = read_netcdf(&w.finish(root), "trailing.nc").unwrap();
    assert_eq!(r.workbook.sheets[0].name, "a");
    let names: Vec<&str> = r.workbook.sheets[0].columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names, ["time", "a"]);
    assert!(r.warnings.iter().any(|w| w.starts_with("rec: compound variables")), "{:?}", r.warnings);
}

#[test]
fn every_link_counts_toward_the_object_limit() {
    // A matrix (not imported) linked from the root again and again: each link is read and counted, so the walk stops
    // at 100,000 links with a warning, and the one-dimensional variable before them is imported.
    let mut w = W::new();
    let time = coordinate(&mut w, "time", 0, &[0.0, 1.0]);
    let matrix = variable_in(&mut w, simple2(2, 3), &[0.0; 6], vec![]);
    let names: Vec<String> = (0..100_000).map(|i| format!("m{i}")).collect();
    let mut links: Vec<(&str, u64)> = vec![("time", time)];
    links.extend(names.iter().map(|n| (n.as_str(), matrix)));
    let root = group(&mut w, &links, vec![]);
    let r = read_netcdf(&w.finish(root), "many.nc").unwrap();
    assert_eq!(r.workbook.sheets.len(), 1);
    assert_eq!(r.workbook.sheets[0].columns.len(), 1);
    assert!(r.warnings.iter().any(|w| w.contains("more than 100000 objects")), "{:?}", r.warnings);
}

#[test]
fn a_dataset_linked_under_two_names_is_two_variables_with_those_names() {
    // The same coordinate linked as "time" and as "again": each link is a variable of its own name.
    let mut w = W::new();
    let time = coordinate(&mut w, "time", 0, &[0.0, 1.0]);
    let root = group(&mut w, &[("time", time), ("again", time)], vec![]);
    let r = read_netcdf(&w.finish(root), "twice.nc").unwrap();
    let names: Vec<&str> = r.workbook.sheets[0].columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names, ["time", "again"]);
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
}

/// A float64 dataset of the dataspace `space` whose values were never written (they read as 0), so that a small file
/// has a large one.
fn unwritten(w: &mut W, space: Vec<u8>, attrs: Vec<(u8, Vec<u8>)>) -> u64 {
    let mut layout = vec![4, 1];
    layout.extend(UNDEF.to_le_bytes());
    layout.extend(0u64.to_le_bytes());
    let mut msgs = vec![(1, space), (3, f64_type()), (8, layout)];
    msgs.extend(attrs);
    w.ohdr(&msgs)
}

/// A compound variable of two records, which is not imported, on the dimension `dim`.
fn compound(w: &mut W, dim: u64) -> u64 {
    let mut t = vec![(3 << 4) | 6, 1, 0, 0];
    t.extend(4u32.to_le_bytes());
    t.extend(b"ok\0\0");
    t.extend([0x10, 0x08, 0, 0]);
    t.extend(4u32.to_le_bytes());
    t.extend([0, 0, 32, 0]);
    let at = w.alloc(&[1u8, 0, 0, 0, 2, 0, 0, 0]);
    let mut layout = vec![3, 1];
    layout.extend(at.to_le_bytes());
    layout.extend(8u64.to_le_bytes());
    let dl = dimension_list(w, dim);
    w.ohdr(&[(1, simple(2)), (3, t), (8, layout), dl])
}

fn long_names(s: &argos_core::Worksheet) -> Vec<&str> {
    s.columns.iter().map(|c| c.long_name.as_str()).collect()
}

fn sheet_names(r: &crate::netcdf::NetcdfImport) -> Vec<&str> {
    r.workbook.sheets.iter().map(|s| s.name.as_str()).collect()
}

#[test]
fn a_large_dataset_linked_from_many_places_stops_at_the_value_budget() {
    // Twenty-three links to a variable of a million values: the first column and twenty copies are imported, the two
    // further copies are not, with one warning.
    let mut w = W::new();
    let time = coordinate(&mut w, "time", 0, &[0.0, 1.0]);
    let dl = dimension_list(&mut w, time);
    let big = unwritten(&mut w, simple(1_000_000), vec![dl]);
    let names: Vec<String> = (0..23).map(|i| format!("big{i}")).collect();
    let mut links: Vec<(&str, u64)> = vec![("time", time)];
    links.extend(names.iter().map(|n| (n.as_str(), big)));
    let root = group(&mut w, &links, vec![]);
    let r = read_netcdf(&w.finish(root), "big.nc").unwrap();
    assert_eq!(r.workbook.sheets[0].columns.len(), 1 + 21);
    assert_eq!(r.warnings.len(), 1, "{:?}", r.warnings);
    assert!(r.warnings[0].starts_with("big21: variables linked from several places hold more than"));
}

#[test]
fn variables_after_a_large_grid_are_kept() {
    // T(time, lat, lon) of 25 million values is not imported, and the variables after it are.
    let mut w = W::new();
    let grid = unwritten(&mut w, simple2(5000, 5000), vec![]);
    let time = coordinate(&mut w, "time", 0, &[0.0, 1.0]);
    let dl = dimension_list(&mut w, time);
    let series = variable(&mut w, &[3.0, 4.0], vec![dl]);
    let root = group(&mut w, &[("T", grid), ("time", time), ("series", series)], vec![]);
    let r = read_netcdf(&w.finish(root), "climate.nc").unwrap();
    assert_eq!(long_names(&r.workbook.sheets[0]), ["time", "series"]);
    assert_eq!(r.skipped, ["T (2 dimensions)"]);
    assert_eq!(r.warnings.len(), 1, "only the grid: {:?}", r.warnings);
}

#[test]
fn distinct_variables_have_no_limit_together() {
    // Three variables of eight million values each: 24 million in the file, all imported.
    let mut w = W::new();
    let scale = vec![text_attr("CLASS", "DIMENSION_SCALE"), int_attr("_Netcdf4Dimid", 0)];
    let time = unwritten(&mut w, simple(8_000_000), scale);
    let dl = dimension_list(&mut w, time);
    let a = unwritten(&mut w, simple(8_000_000), vec![dl]);
    let dl = dimension_list(&mut w, time);
    let b = unwritten(&mut w, simple(8_000_000), vec![dl]);
    let root = group(&mut w, &[("time", time), ("a", a), ("b", b)], vec![]);
    let r = read_netcdf(&w.finish(root), "long.nc").unwrap();
    assert_eq!(long_names(&r.workbook.sheets[0]), ["time", "a", "b"]);
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
}

#[test]
fn copies_over_the_limit_in_several_groups_give_one_warning() {
    // A variable of 11 million values linked from four groups: the first is its own column, one copy fits, the third
    // and the fourth do not. A small variable of the last group is still imported.
    let mut w = W::new();
    let time = coordinate(&mut w, "time", 0, &[0.0, 1.0]);
    let dl = dimension_list(&mut w, time);
    let big = unwritten(&mut w, simple(11_000_000), vec![dl]);
    let dl = dimension_list(&mut w, time);
    let small = variable(&mut w, &[3.0, 4.0], vec![dl]);
    let one = group(&mut w, &[("big", big)], vec![]);
    let two = group(&mut w, &[("big", big)], vec![]);
    let three = group(&mut w, &[("big", big)], vec![]);
    let four = group(&mut w, &[("big", big), ("small", small)], vec![]);
    let links = [("time", time), ("one", one), ("two", two), ("three", three), ("four", four)];
    let root = group(&mut w, &links, vec![]);
    let r = read_netcdf(&w.finish(root), "copies.nc").unwrap();
    assert_eq!(sheet_names(&r), ["time", "one", "two", "four"]);
    assert_eq!(long_names(&r.workbook.sheets[3]), ["time", "/four/small"]);
    assert_eq!(r.warnings.len(), 1, "{:?}", r.warnings);
    assert!(r.warnings[0].starts_with("/three/big:"), "{:?}", r.warnings);
}

#[test]
fn a_long_coordinate_is_not_copied_into_group_after_group() {
    // A damaged file: variables of two values on a dimension of 11 million. One copy of the coordinate fits.
    let mut w = W::new();
    let scale = vec![text_attr("CLASS", "DIMENSION_SCALE"), int_attr("_Netcdf4Dimid", 0)];
    let time = unwritten(&mut w, simple(11_000_000), scale);
    let mut links = vec![("time", time)];
    for name in ["a", "b", "c"] {
        let dl = dimension_list(&mut w, time);
        let t = variable(&mut w, &[1.0, 2.0], vec![dl]);
        links.push((name, group(&mut w, &[("T", t)], vec![])));
    }
    let root = group(&mut w, &links, vec![]);
    let r = read_netcdf(&w.finish(root), "coordinate.nc").unwrap();
    assert_eq!(long_names(&r.workbook.sheets[1]), ["time", "/a/T"]);
    assert_eq!(long_names(&r.workbook.sheets[2]), ["/b/T"]);
    assert_eq!(long_names(&r.workbook.sheets[3]), ["/c/T"]);
    assert_eq!(r.warnings.len(), 1, "{:?}", r.warnings);
}

#[test]
fn the_object_limit_ends_the_walk_at_every_level() {
    // The group "a" has more links than are read: the variable of the root after it is not read either, and there is
    // one warning.
    let mut w = W::new();
    let time = coordinate(&mut w, "time", 0, &[0.0, 1.0]);
    let matrix = variable_in(&mut w, simple2(2, 3), &[0.0; 6], vec![]);
    let names: Vec<String> = (0..100_000).map(|i| format!("m{i}")).collect();
    let many: Vec<(&str, u64)> = names.iter().map(|n| (n.as_str(), matrix)).collect();
    let a = group(&mut w, &many, vec![]);
    let b = group(&mut w, &[("matrix", matrix)], vec![]);
    let root = group(&mut w, &[("time", time), ("a", a), ("b", b), ("late", time)], vec![]);
    let r = read_netcdf(&w.finish(root), "many.nc").unwrap();
    assert_eq!(long_names(&r.workbook.sheets[0]), ["time"]);
    assert_eq!(r.warnings.iter().filter(|w| w.contains("objects")).count(), 1);
}

#[test]
fn a_group_with_a_very_long_path_is_not_read() {
    let mut w = W::new();
    let time = coordinate(&mut w, "time", 0, &[0.0, 1.0]);
    let c = coordinate(&mut w, "c", 1, &[1.0, 2.0]);
    // A link name holds at most 255 bytes here: ten groups in each other.
    let name = "n".repeat(250);
    let mut at = group(&mut w, &[("c", c)], vec![]);
    for _ in 0..10 {
        at = group(&mut w, &[(name.as_str(), at)], vec![]);
    }
    let root = group(&mut w, &[("time", time), ("g", at)], vec![]);
    let r = read_netcdf(&w.finish(root), "path.nc").unwrap();
    assert_eq!(sheet_names(&r), ["time"]);
    assert!(r.warnings.iter().any(|w| w.contains("longer than 2000 characters")), "{:?}", r.warnings);
}

#[test]
fn a_group_of_only_compound_variables_has_no_sheet() {
    // Its only column would be the root's time again.
    let mut w = W::new();
    let time = coordinate(&mut w, "time", 0, &[0.0, 1.0]);
    let lat = coordinate(&mut w, "lat", 1, &[50.0, 60.0]);
    let rec = compound(&mut w, time);
    let g = group(&mut w, &[("rec", rec)], vec![]);
    let root = group(&mut w, &[("time", time), ("lat", lat), ("g", g)], vec![]);
    let r = read_netcdf(&w.finish(root), "compound.nc").unwrap();
    assert_eq!(sheet_names(&r), ["time"]);
    assert_eq!(long_names(&r.workbook.sheets[0]), ["lat", "time"]);
    assert_eq!(r.warnings, ["/g/rec: compound variables are not imported"]);
}

#[test]
fn unticking_the_only_variable_of_a_group_leaves_the_root_alone_on_re_import() {
    use crate::{ImportKind, apply_import_column_selection, import_file, import_file_again};
    // The root has time and T, the group "a" its own T on the root's time; /a/T is unticked, so the sheet "a" holds
    // only the copied time.
    let write = |add: f64| {
        let mut w = W::new();
        let time = coordinate(&mut w, "time", 0, &[0.0 + add, 1.0 + add]);
        let dl = dimension_list(&mut w, time);
        let t = variable(&mut w, &[20.0 + add, 21.0 + add], vec![dl]);
        let dl = dimension_list(&mut w, time);
        let inner = variable(&mut w, &[30.0 + add, 31.0 + add], vec![dl]);
        let a = group(&mut w, &[("T", inner)], vec![]);
        let root = group(&mut w, &[("time", time), ("T", t), ("a", a)], vec![]);
        w.finish(root)
    };
    let dir = std::env::temp_dir().join(format!("argos-netcdf4-unticked-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("groups.nc");
    std::fs::write(&path, write(0.0)).unwrap();
    let mut first = import_file(&path, ImportKind::Auto, &Default::default(), &Default::default()).unwrap();
    let unticked = std::collections::BTreeMap::from([(1, vec![1])]);
    apply_import_column_selection(&mut first, &unticked).unwrap();
    let mut p = argos_core::Project::new();
    let book = p.adopt_workbook(first.workbook);
    for add in [0.0, 1.0, 2.0] {
        std::fs::write(&path, write(add)).unwrap();
        let source = p.workbook(book).unwrap().source.clone().unwrap();
        assert_eq!(source.excluded_columns, unticked, "before {add}");
        let again = import_file_again(&path, ImportKind::Auto, &source).unwrap();
        let report = p.replace_book_data(book, &again.workbook).unwrap();
        assert_eq!((report.emptied, report.missing_sheets.len()), (0, 0));
        let b = p.workbook(book).unwrap();
        assert_eq!(long_names(&b.sheets[0]), ["time", "T"]);
        assert_eq!(b.sheets[0].columns[1].numeric().unwrap(), [20.0 + add, 21.0 + add]);
        assert_eq!(long_names(&b.sheets[1]), ["time"]);
        assert_eq!(b.sheets[1].columns[0].numeric().unwrap(), [add, 1.0 + add]);
    }
    assert_eq!(p.workbook(book).unwrap().source.as_ref().unwrap().excluded_columns, unticked);
    let _ = std::fs::remove_dir_all(&dir);
}
