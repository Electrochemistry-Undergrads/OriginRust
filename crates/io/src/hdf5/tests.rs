//! Hand-written HDF5 files: superblock 0 with symbol-table groups (as h5py's default "earliest" files) and superblock 2
//! with version 2 object headers and link messages (as "latest" files).

use super::*;
use std::io::Write;

const UNDEF: u64 = u64::MAX;

fn pad8(mut b: Vec<u8>) -> Vec<u8> {
    b.resize(b.len().div_ceil(8) * 8, 0);
    b
}

fn u64s(v: &[u64]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// Element types: f64, f32, i32, i16, fixed strings of n bytes.
#[derive(Clone, Copy)]
enum T {
    F8,
    F4,
    I4,
    I2,
    S(u32),
}

impl T {
    fn size(self) -> usize {
        match self {
            T::F8 => 8,
            T::F4 | T::I4 => 4,
            T::I2 => 2,
            T::S(n) => n as usize,
        }
    }

    fn message(self) -> Vec<u8> {
        let mut b = match self {
            T::F8 => vec![0x11, 0x20, 0x3f, 0],
            T::F4 => vec![0x11, 0x20, 0x1f, 0],
            T::I4 | T::I2 => vec![0x10, 0x08, 0, 0],
            T::S(_) => vec![0x13, 0, 0, 0],
        };
        b.extend((self.size() as u32).to_le_bytes());
        match self {
            T::F8 => b.extend([0, 0, 64, 0, 52, 11, 0, 52, 0xff, 3, 0, 0]),
            T::F4 => b.extend([0, 0, 32, 0, 23, 8, 0, 23, 127, 0, 0, 0]),
            T::I4 => b.extend([0, 0, 32, 0]),
            T::I2 => b.extend([0, 0, 16, 0]),
            T::S(_) => {}
        }
        b
    }

    fn pack(self, v: &[f64]) -> Vec<u8> {
        v.iter()
            .flat_map(|&x| match self {
                T::F8 => x.to_le_bytes().to_vec(),
                T::F4 => (x as f32).to_le_bytes().to_vec(),
                T::I4 => (x as i32).to_le_bytes().to_vec(),
                T::I2 => (x as i16).to_le_bytes().to_vec(),
                T::S(_) => unreachable!(),
            })
            .collect()
    }
}

fn space(dims: &[u64]) -> Vec<u8> {
    let mut b = vec![1, dims.len() as u8, 0, 0, 0, 0, 0, 0];
    b.extend(u64s(dims));
    b
}

struct W {
    buf: Vec<u8>,
}

impl W {
    fn new() -> Self {
        W { buf: vec![0; 96] }
    }

    fn alloc(&mut self, b: &[u8]) -> u64 {
        let at = self.buf.len() as u64;
        self.buf.extend(b);
        self.buf.resize(self.buf.len().div_ceil(8) * 8, 0);
        at
    }

    /// A version 1 object header.
    fn ohdr(&mut self, msgs: Vec<(u16, Vec<u8>)>) -> u64 {
        let mut body = Vec::new();
        for (t, data) in &msgs {
            let data = pad8(data.clone());
            body.extend(t.to_le_bytes());
            body.extend((data.len() as u16).to_le_bytes());
            body.extend([0, 0, 0, 0]);
            body.extend(data);
        }
        let mut h = vec![1, 0];
        h.extend((msgs.len() as u16).to_le_bytes());
        h.extend(1u32.to_le_bytes());
        h.extend((body.len() as u32).to_le_bytes());
        h.extend([0; 4]);
        h.extend(body);
        self.alloc(&h)
    }

    fn attr_text(name: &str, value: &str) -> (u16, Vec<u8>) {
        let mut nm = name.as_bytes().to_vec();
        nm.push(0);
        let t = T::S(value.len() as u32).message();
        let s = space(&[1]);
        let mut b = vec![1, 0];
        b.extend((nm.len() as u16).to_le_bytes());
        b.extend((t.len() as u16).to_le_bytes());
        b.extend((s.len() as u16).to_le_bytes());
        b.extend(pad8(nm));
        b.extend(pad8(t));
        b.extend(pad8(s));
        b.extend(value.as_bytes());
        (0x0C, b)
    }

    fn contiguous(&mut self, t: T, dims: &[u64], v: &[f64], attrs: Vec<(u16, Vec<u8>)>) -> u64 {
        let raw = t.pack(v);
        let at = self.alloc(&raw);
        let mut layout = vec![3, 1];
        layout.extend(u64s(&[at, raw.len() as u64]));
        let mut msgs = vec![(1, space(dims)), (3, t.message()), (8, layout)];
        msgs.extend(attrs);
        self.ohdr(msgs)
    }

    fn compact(&mut self, t: T, v: &[f64]) -> u64 {
        let raw = t.pack(v);
        let mut layout = vec![3, 0];
        layout.extend((raw.len() as u16).to_le_bytes());
        layout.extend(raw);
        self.ohdr(vec![(1, space(&[v.len() as u64])), (3, t.message()), (8, layout)])
    }

    fn text(&mut self, n: u32, v: &[&str]) -> u64 {
        let raw: Vec<u8> = v
            .iter()
            .flat_map(|s| {
                let mut b = s.as_bytes().to_vec();
                b.resize(n as usize, 0);
                b
            })
            .collect();
        let at = self.alloc(&raw);
        let mut layout = vec![3, 1];
        layout.extend(u64s(&[at, raw.len() as u64]));
        self.ohdr(vec![(1, space(&[v.len() as u64])), (3, T::S(n).message()), (8, layout)])
    }

    /// A 2-D chunked dataset (chunks of `chunk`), shuffled and deflated, indexed by a version 1 B-tree.
    fn chunked(&mut self, t: T, dims: [u64; 2], chunk: [u64; 2], v: &[f64]) -> u64 {
        let size = t.size();
        let mut entries = Vec::new();
        for r0 in (0..dims[0]).step_by(chunk[0] as usize) {
            for c0 in (0..dims[1]).step_by(chunk[1] as usize) {
                let mut vals = Vec::new();
                for r in r0..r0 + chunk[0] {
                    for c in c0..c0 + chunk[1] {
                        vals.push(if r < dims[0] && c < dims[1] { v[(r * dims[1] + c) as usize] } else { 0.0 });
                    }
                }
                let raw = t.pack(&vals);
                let n = raw.len() / size;
                let shuffled: Vec<u8> =
                    (0..size).flat_map(|k| (0..n).map(move |j| (j, k))).map(|(j, k)| raw[j * size + k]).collect();
                let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
                z.write_all(&shuffled).unwrap();
                let data = z.finish().unwrap();
                let at = self.alloc(&data);
                entries.push(([r0, c0], at, data.len()));
            }
        }
        let mut node = b"TREE".to_vec();
        node.extend([1, 0]);
        node.extend((entries.len() as u16).to_le_bytes());
        node.extend(u64s(&[UNDEF, UNDEF]));
        let key = |n: usize, o: [u64; 2]| {
            let mut k = (n as u32).to_le_bytes().to_vec();
            k.extend(0u32.to_le_bytes());
            k.extend(u64s(&[o[0], o[1], 0]));
            k
        };
        for (o, at, n) in &entries {
            node.extend(key(*n, *o));
            node.extend(at.to_le_bytes());
        }
        node.extend(key(0, dims));
        let tree = self.alloc(&node);
        let mut layout = vec![3, 2, 3];
        layout.extend(tree.to_le_bytes());
        for c in chunk {
            layout.extend((c as u32).to_le_bytes());
        }
        layout.extend((size as u32).to_le_bytes());
        let mut pipe = vec![1, 2, 0, 0, 0, 0, 0, 0];
        for (id, value) in [(2u16, size as u32), (1, 6)] {
            pipe.extend(id.to_le_bytes());
            pipe.extend([0, 0, 0, 0]);
            pipe.extend(1u16.to_le_bytes());
            pipe.extend(value.to_le_bytes());
            pipe.extend([0; 4]);
        }
        self.ohdr(vec![(1, space(&dims)), (3, t.message()), (8, layout), (0x0B, pipe)])
    }

    /// A group held in a symbol table (local heap, one B-tree leaf, one SNOD). Returns (header, tree, heap).
    fn group(&mut self, mut children: Vec<(&str, u64)>) -> (u64, u64, u64) {
        children.sort();
        let mut heap = vec![0u8; 8];
        let mut offsets = Vec::new();
        for (n, _) in &children {
            offsets.push(heap.len() as u64);
            let mut s = n.as_bytes().to_vec();
            s.push(0);
            heap.extend(pad8(s));
        }
        let data = self.alloc(&heap);
        let mut h = b"HEAP".to_vec();
        h.extend([0; 4]);
        h.extend(u64s(&[heap.len() as u64, UNDEF, data]));
        let heap_at = self.alloc(&h);
        let mut snod = b"SNOD".to_vec();
        snod.extend([1, 0]);
        snod.extend((children.len() as u16).to_le_bytes());
        for ((_, addr), off) in children.iter().zip(&offsets) {
            snod.extend(u64s(&[*off, *addr]));
            snod.extend([0; 24]);
        }
        let snod_at = self.alloc(&snod);
        let mut tree = b"TREE".to_vec();
        tree.extend([0, 0, 1, 0]);
        tree.extend(u64s(&[UNDEF, UNDEF, 0, snod_at, *offsets.last().unwrap_or(&0)]));
        let tree_at = self.alloc(&tree);
        let mut st = u64s(&[tree_at, heap_at]);
        st.truncate(16);
        (self.ohdr(vec![(0x11, st)]), tree_at, heap_at)
    }

    fn finish_v0(mut self, root: (u64, u64, u64)) -> Vec<u8> {
        let mut sb = b"\x89HDF\r\n\x1a\n".to_vec();
        sb.extend([0, 0, 0, 0, 0, 8, 8, 0, 4, 0, 16, 0, 0, 0, 0, 0]);
        sb.extend(u64s(&[0, UNDEF, self.buf.len() as u64, UNDEF, 0, root.0]));
        sb.extend(1u32.to_le_bytes());
        sb.extend(0u32.to_le_bytes());
        sb.extend(u64s(&[root.1, root.2]));
        assert_eq!(sb.len(), 96);
        self.buf[..96].copy_from_slice(&sb);
        self.buf
    }
}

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
    h.extend(((body.len() + 4) as u32).to_le_bytes());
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
