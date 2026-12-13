//! A writer of small HDF5 files for tests. Hand-written HDF5 files: superblock 0 with symbol-table groups (as h5py's default "earliest" files) and superblock 2
//! with version 2 object headers and link messages (as "latest" files).

use std::io::Write;

pub(crate) const UNDEF: u64 = u64::MAX;

pub(crate) fn pad8(mut b: Vec<u8>) -> Vec<u8> {
    b.resize(b.len().div_ceil(8) * 8, 0);
    b
}

pub(crate) fn u64s(v: &[u64]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// Element types: f64, f32, i32, i16, fixed strings of n bytes.
#[derive(Clone, Copy)]
pub(crate) enum T {
    F8,
    F4,
    I4,
    I2,
    S(u32),
    /// Object references (8-byte addresses).
    Ref,
}

impl T {
    pub(crate) fn size(self) -> usize {
        match self {
            T::F8 | T::Ref => 8,
            T::F4 | T::I4 => 4,
            T::I2 => 2,
            T::S(n) => n as usize,
        }
    }

    pub(crate) fn message(self) -> Vec<u8> {
        let mut b = match self {
            T::F8 => vec![0x11, 0x20, 0x3f, 0],
            T::F4 => vec![0x11, 0x20, 0x1f, 0],
            T::I4 | T::I2 => vec![0x10, 0x08, 0, 0],
            T::S(_) => vec![0x13, 0, 0, 0],
            T::Ref => vec![0x17, 0, 0, 0],
        };
        b.extend((self.size() as u32).to_le_bytes());
        match self {
            T::F8 => b.extend([0, 0, 64, 0, 52, 11, 0, 52, 0xff, 3, 0, 0]),
            T::F4 => b.extend([0, 0, 32, 0, 23, 8, 0, 23, 127, 0, 0, 0]),
            T::I4 => b.extend([0, 0, 32, 0]),
            T::I2 => b.extend([0, 0, 16, 0]),
            T::S(_) | T::Ref => {}
        }
        b
    }

    pub(crate) fn pack(self, v: &[f64]) -> Vec<u8> {
        v.iter()
            .flat_map(|&x| match self {
                T::F8 => x.to_le_bytes().to_vec(),
                T::F4 => (x as f32).to_le_bytes().to_vec(),
                T::I4 => (x as i32).to_le_bytes().to_vec(),
                T::I2 => (x as i16).to_le_bytes().to_vec(),
                T::Ref => (x as u64).to_le_bytes().to_vec(),
                T::S(_) => unreachable!(),
            })
            .collect()
    }
}

pub(crate) fn space(dims: &[u64]) -> Vec<u8> {
    let mut b = vec![1, dims.len() as u8, 0, 0, 0, 0, 0, 0];
    b.extend(u64s(dims));
    b
}

pub(crate) struct W {
    pub(crate) buf: Vec<u8>,
}

impl W {
    pub(crate) fn new() -> Self {
        W { buf: vec![0; 96] }
    }

    pub(crate) fn alloc(&mut self, b: &[u8]) -> u64 {
        let at = self.buf.len() as u64;
        self.buf.extend(b);
        self.buf.resize(self.buf.len().div_ceil(8) * 8, 0);
        at
    }

    /// A version 1 object header.
    pub(crate) fn ohdr(&mut self, msgs: Vec<(u16, Vec<u8>)>) -> u64 {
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

    pub(crate) fn attr_text(name: &str, value: &str) -> (u16, Vec<u8>) {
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

    pub(crate) fn contiguous(&mut self, t: T, dims: &[u64], v: &[f64], attrs: Vec<(u16, Vec<u8>)>) -> u64 {
        let raw = t.pack(v);
        let at = self.alloc(&raw);
        let mut layout = vec![3, 1];
        layout.extend(u64s(&[at, raw.len() as u64]));
        let mut msgs = vec![(1, space(dims)), (3, t.message()), (8, layout)];
        msgs.extend(attrs);
        self.ohdr(msgs)
    }

    pub(crate) fn compact(&mut self, t: T, v: &[f64]) -> u64 {
        let raw = t.pack(v);
        let mut layout = vec![3, 0];
        layout.extend((raw.len() as u16).to_le_bytes());
        layout.extend(raw);
        self.ohdr(vec![(1, space(&[v.len() as u64])), (3, t.message()), (8, layout)])
    }

    pub(crate) fn text(&mut self, n: u32, v: &[&str]) -> u64 {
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
    pub(crate) fn chunked(&mut self, t: T, dims: [u64; 2], chunk: [u64; 2], v: &[f64]) -> u64 {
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
    pub(crate) fn group(&mut self, children: Vec<(&str, u64)>) -> (u64, u64, u64) {
        self.group_with(children, Vec::new())
    }

    /// [`Self::group`] with attribute messages (as [`Self::attr_text`] gives) in its object header.
    pub(crate) fn group_with(&mut self, mut children: Vec<(&str, u64)>, attrs: Vec<(u16, Vec<u8>)>) -> (u64, u64, u64) {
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
        let mut msgs = vec![(0x11, st)];
        msgs.extend(attrs);
        (self.ohdr(msgs), tree_at, heap_at)
    }

    pub(crate) fn finish_v0(mut self, root: (u64, u64, u64)) -> Vec<u8> {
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
