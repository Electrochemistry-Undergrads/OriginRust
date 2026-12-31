//! The parts of the HDF5 file format (version 1.8 and later writers) that the importer reads: superblocks 0 to 3,
//! object headers 1 and 2 with continuation blocks, groups held in symbol tables (B-tree version 1 and local heap) or
//! in link messages, and datasets: dataspace, datatype (integers, floats, fixed and variable-length strings), data
//! layout 1 to 4 (compact, contiguous, chunked with a version 1 B-tree, a single chunk, implicit or fixed array
//! index), the deflate, shuffle and Fletcher-32 filters, and attributes.

use flate2::read::ZlibDecoder;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::io::Read;

const UNDEF: u64 = u64::MAX;
/// The most values read from one dataset, and the most objects visited.
pub const MAX_VALUES: usize = 100_000_000;
/// The most bytes of `value:name` text the enumerations of one file may give (the values repeat the member names).
const MAX_ENUM_TEXT: usize = 1 << 28;
const MAX_OBJECTS: usize = 100_000;

type Res<T> = Result<T, String>;

/// A dataset's element type.
#[derive(Debug, Clone, PartialEq)]
pub enum Dtype {
    Int {
        size: usize,
        signed: bool,
        big: bool,
    },
    Float {
        size: usize,
        big: bool,
    },
    /// Fixed-size strings of this many bytes.
    Text(usize),
    /// Variable-length strings (in the global heap).
    VarText,
    /// A record of named members at byte offsets (nested records flattened as "parent->member").
    Compound(Vec<(String, usize, Dtype)>),
    /// Object references (file addresses of this many bytes), as MATLAB 7.3 cell arrays hold (T707).
    Ref(usize),
    /// An enumeration over an integer base type: each value with its member name (T665, read as "value:name").
    Enum {
        base: Box<Dtype>,
        names: Vec<(f64, String)>,
    },
    Other(u8),
}

/// The values of a dataset or attribute.
#[derive(Debug, Clone, PartialEq)]
pub enum Values {
    Numbers(Vec<f64>),
    Texts(Vec<String>),
    /// A compound dataset: each member's values, in member order.
    Records(Vec<(String, Values)>),
}

/// One dataset as found by the walk.
#[derive(Debug, Clone)]
pub struct Dataset {
    /// The full path, "/g1/m".
    pub path: String,
    pub dims: Vec<usize>,
    pub dtype: Dtype,
    pub values: Values,
    /// Attributes whose values are text or a single number, as text.
    pub attrs: Vec<(String, String)>,
    /// The object header address (what references point at).
    pub addr: u64,
    /// Attributes holding variable-length lists of object references (DIMENSION_LIST), one list per element.
    pub refs: Vec<(String, Vec<Vec<u64>>)>,
}

/// A link of a group: its name, target and creation order when the group tracks it.
#[derive(Debug, Clone)]
pub struct Link {
    pub name: String,
    pub addr: u64,
    pub order: Option<u64>,
}

pub struct File<'a> {
    b: &'a [u8],
    base: u64,
    os: usize,
    ls: usize,
    /// The bytes of enum text given so far, at most [`MAX_ENUM_TEXT`].
    enum_text: Cell<usize>,
}

struct Msg<'a> {
    kind: u16,
    data: &'a [u8],
}

fn le(b: &[u8]) -> u64 {
    b.iter().rev().fold(0u64, |a, &c| (a << 8) | u64::from(c))
}

impl<'a> File<'a> {
    fn at(&self, addr: u64, n: usize) -> Res<&'a [u8]> {
        let start = addr.checked_add(self.base).ok_or("an address overflows")? as usize;
        self.b
            .get(start..start.saturating_add(n))
            .ok_or_else(|| format!("{n} bytes at {addr} run past the end of the file"))
    }

    fn rest(&self, addr: u64) -> Res<&'a [u8]> {
        let start = addr.checked_add(self.base).ok_or("an address overflows")? as usize;
        self.b.get(start..).ok_or_else(|| format!("address {addr} is past the end of the file"))
    }

    fn addr(&self, b: &[u8], at: &mut usize) -> Res<u64> {
        let v = le(b.get(*at..*at + self.os).ok_or("a message ends early")?);
        *at += self.os;
        Ok(if self.os < 8 && v == (1u64 << (8 * self.os)) - 1 { UNDEF } else { v })
    }

    fn len(&self, b: &[u8], at: &mut usize) -> Res<u64> {
        let v = le(b.get(*at..*at + self.ls).ok_or("a message ends early")?);
        *at += self.ls;
        Ok(v)
    }

    /// Opens a file (with or without a user block before the superblock) and gives the root object header address.
    pub fn open(b: &'a [u8]) -> Res<(Self, u64)> {
        let sig = b"\x89HDF\r\n\x1a\n";
        let mut at = 0usize;
        while b.get(at..at + 8) != Some(sig) {
            at = if at == 0 { 512 } else { at * 2 };
            if at >= b.len() {
                return Err("this is not an HDF5 file (no superblock)".into());
            }
        }
        let s = &b[at..];
        let version = *s.get(8).ok_or("the superblock ends early")?;
        match version {
            0 | 1 => {
                let (os, ls) = (s[13] as usize, s[14] as usize);
                let mut p = 24 + if version == 1 { 4 } else { 0 };
                let mut f = File { b, base: 0, os, ls, enum_text: Cell::new(0) };
                let base = f.addr(s, &mut p)?;
                f.base = if base == 0 { at as u64 } else { base };
                p += 3 * os; // free space, end of file, driver block
                p += os; // the root entry's link name offset
                let root = f.addr(s, &mut p)?;
                Ok((f, root))
            }
            2 | 3 => {
                let (os, ls) = (s[9] as usize, s[10] as usize);
                let mut f = File { b, base: 0, os, ls, enum_text: Cell::new(0) };
                let mut p = 12;
                let base = f.addr(s, &mut p)?;
                f.base = if base == 0 { at as u64 } else { base };
                p += 2 * os; // superblock extension, end of file
                let root = f.addr(s, &mut p)?;
                Ok((f, root))
            }
            v => Err(format!("HDF5 superblock version {v} is not read")),
        }
    }

    /// The messages of an object header (versions 1 and 2), following continuation blocks.
    fn messages(&self, addr: u64) -> Res<Vec<Msg<'a>>> {
        let mut out = Vec::new();
        let head = self.at(addr, 16)?;
        // (block bytes, version 2 layout, creation order stored)
        let mut blocks: Vec<(&'a [u8], bool, bool)> = Vec::new();
        if &head[..4] == b"OHDR" {
            let flags = head[5];
            let mut p = 6;
            if flags & 0x20 != 0 {
                p += 16;
            }
            if flags & 0x10 != 0 {
                p += 4;
            }
            let w = 1usize << (flags & 3);
            // The size of chunk 0 counts its messages only; the checksum follows them (as the HDF5 library writes:
            // NetCDF-4 files of Origin 2016's netcdf.dll, T686).
            let size = le(self.at(addr + p as u64, w)?) as usize;
            p += w;
            blocks.push((self.at(addr + p as u64, size)?, true, flags & 4 != 0));
        } else if head[0] == 1 {
            let size = u32::from_le_bytes([head[8], head[9], head[10], head[11]]) as usize;
            blocks.push((self.at(addr + 16, size)?, false, false));
        } else {
            return Err(format!("object header version {} is not read", head[0]));
        }
        let mut i = 0;
        while i < blocks.len() {
            let (b, v2, order) = blocks[i];
            i += 1;
            let mut p = 0;
            let hdr = if v2 { 4 + if order { 2 } else { 0 } } else { 8 };
            while p + hdr <= b.len() {
                let (kind, size) = if v2 {
                    (u16::from(b[p]), u16::from_le_bytes([b[p + 1], b[p + 2]]) as usize)
                } else {
                    (u16::from_le_bytes([b[p], b[p + 1]]), u16::from_le_bytes([b[p + 2], b[p + 3]]) as usize)
                };
                let data = b.get(p + hdr..p + hdr + size).ok_or("an object header message runs past its block")?;
                p += hdr + size;
                if kind == 0x10 {
                    let mut q = 0;
                    let at = self.addr(data, &mut q)?;
                    let len = self.len(data, &mut q)? as usize;
                    let block = self.at(at, len)?;
                    if v2 {
                        if block.get(..4) != Some(b"OCHK") {
                            return Err("a continuation block has no OCHK signature".into());
                        }
                        // The signature and the checksum take 8 bytes (a shorter block panicked before, T690).
                        let body = block.get(4..len.saturating_sub(4)).ok_or("a continuation block is too short")?;
                        blocks.push((body, true, order));
                    } else {
                        blocks.push((block, false, false));
                    }
                    if blocks.len() > 10_000 {
                        return Err("too many object header continuations".into());
                    }
                } else {
                    out.push(Msg { kind, data });
                }
            }
        }
        Ok(out)
    }

    /// The links of a group (symbol table, link messages or dense storage).
    fn links(&self, msgs: &[Msg<'a>]) -> Res<Vec<Link>> {
        let mut out = Vec::new();
        for m in msgs {
            match m.kind {
                0x11 => {
                    let mut p = 0;
                    let tree = self.addr(m.data, &mut p)?;
                    let heap = self.addr(m.data, &mut p)?;
                    let heap_data = {
                        let h = self.at(heap, 8 + 2 * self.ls + self.os)?;
                        if &h[..4] != b"HEAP" {
                            return Err("a group's local heap has no HEAP signature".into());
                        }
                        let mut q = 8;
                        let size = self.len(h, &mut q)? as usize;
                        q += self.ls;
                        let at = self.addr(h, &mut q)?;
                        self.at(at, size)?
                    };
                    let mut seen = HashSet::new();
                    let mut named = Vec::new();
                    self.group_tree(tree, heap_data, &mut named, &mut seen)?;
                    out.extend(named.into_iter().map(|(name, addr)| Link { name, addr, order: None }));
                }
                0x06 => out.extend(self.link_message(m.data)?),
                0x02 => {
                    let d = m.data;
                    let flags = *d.get(1).ok_or("a link info message ends early")?;
                    let mut p = 2 + if flags & 1 != 0 { 8 } else { 0 };
                    let heap = self.addr(d, &mut p)?;
                    let names = self.addr(d, &mut p)?;
                    if heap != UNDEF && names != UNDEF {
                        out.extend(self.dense_links(heap, names)?);
                    }
                }
                _ => {}
            }
        }
        Ok(out)
    }

    /// A link message: a hard link as a [`Link`], `None` for soft and external links.
    fn link_message(&self, d: &[u8]) -> Res<Option<Link>> {
        let flags = *d.get(1).ok_or("a link message ends early")?;
        let mut p = 2;
        let kind = if flags & 8 != 0 {
            p += 1;
            *d.get(p - 1).ok_or("a link message ends early")?
        } else {
            0
        };
        let order = if flags & 4 != 0 {
            p += 8;
            Some(le(d.get(p - 8..p).ok_or("a link message ends early")?))
        } else {
            None
        };
        if flags & 16 != 0 {
            p += 1;
        }
        let w = 1usize << (flags & 3);
        let n = le(d.get(p..p + w).ok_or("a link message ends early")?) as usize;
        p += w;
        let name = String::from_utf8_lossy(d.get(p..p + n).ok_or("a link name runs past its message")?).into_owned();
        p += n;
        Ok(if kind == 0 { Some(Link { name, addr: self.addr(d, &mut p)?, order }) } else { None })
    }

    /// The links of a group in dense storage: the name index (a version 2 B-tree of type 5 records) gives the
    /// fractal heap IDs of link messages.
    fn dense_links(&self, heap: u64, index: u64) -> Res<Vec<Link>> {
        let fh = FractalHeap::open(self, heap)?;
        let mut records = Vec::new();
        self.btree2_records(index, &mut records)?;
        let mut out = Vec::new();
        for rec in records {
            // Type 5: the name hash (4 bytes), then the heap ID.
            let id = rec.get(4..4 + fh.id_len).ok_or("a link name record is too short")?;
            let object = fh.object(self, id)?;
            out.extend(self.link_message(&object)?);
        }
        Ok(out)
    }

    /// Every record of a version 2 B-tree (depth 0 or 1), in node order.
    fn btree2_records(&self, header: u64, out: &mut Vec<Vec<u8>>) -> Res<()> {
        let h = self.at(header, 16 + self.os + 2 + self.ls)?;
        if &h[..4] != b"BTHD" {
            return Err("a version 2 B-tree header has no BTHD signature".into());
        }
        let node_size = u32::from_le_bytes(h[6..10].try_into().unwrap()) as usize;
        let record = u16::from_le_bytes([h[10], h[11]]) as usize;
        let depth = u16::from_le_bytes([h[12], h[13]]);
        let mut p = 16;
        let root = self.addr(h, &mut p)?;
        let root_count = u16::from_le_bytes([h[p], h[p + 1]]) as usize;
        if root == UNDEF || root_count == 0 {
            return Ok(());
        }
        if depth > 1 {
            return Err(format!("a version 2 B-tree of depth {depth} is not read"));
        }
        let leaf_max = node_size.saturating_sub(10) / record.max(1);
        let width = bytes_for(leaf_max as u64);
        let leaf = |addr: u64, count: usize, out: &mut Vec<Vec<u8>>| -> Res<()> {
            let n = self.at(addr, 6 + count * record)?;
            if &n[..4] != b"BTLF" {
                return Err("a version 2 B-tree leaf has no BTLF signature".into());
            }
            out.extend((0..count).map(|i| n[6 + i * record..6 + (i + 1) * record].to_vec()));
            Ok(())
        };
        if depth == 0 {
            return leaf(root, root_count, out);
        }
        let n = self.at(root, 6 + root_count * record + (root_count + 1) * (self.os + width))?;
        if &n[..4] != b"BTIN" {
            return Err("a version 2 B-tree internal node has no BTIN signature".into());
        }
        let mut q = 6 + root_count * record;
        for i in 0..=root_count {
            let child = self.addr(n, &mut q)?;
            let count = le(&n[q..q + width]) as usize;
            q += width;
            leaf(child, count, out)?;
            if i < root_count {
                out.push(n[6 + i * record..6 + (i + 1) * record].to_vec());
            }
        }
        Ok(())
    }

    /// The attributes (text or one number) of the object at `addr`, such as a group's global attributes.
    pub fn object_attributes(&self, addr: u64) -> Res<Vec<(String, String)>> {
        Ok(self.attributes(&self.messages(addr)?))
    }

    /// The links of the group at `addr` in creation order (name order when the group does not track it).
    pub fn group_links(&self, addr: u64) -> Res<Vec<Link>> {
        let msgs = self.messages(addr)?;
        let mut links = self.links(&msgs)?;
        links.sort_by(|a, b| (a.order, &a.name).cmp(&(b.order, &b.name)));
        Ok(links)
    }

    /// The dataset whose object header is at `addr`, `None` for a group or a type that is not read.
    pub fn dataset_at(&self, addr: u64, path: &str) -> Res<Option<Dataset>> {
        let msgs = self.messages(addr)?;
        if !msgs.iter().any(|m| m.kind == 0x08) {
            return Ok(None);
        }
        let mut d = self.dataset(&msgs, path)?;
        if let Some(d) = d.as_mut() {
            d.addr = addr;
        }
        Ok(d)
    }

    fn group_tree(&self, node: u64, heap: &[u8], out: &mut Vec<(String, u64)>, seen: &mut HashSet<u64>) -> Res<()> {
        if !seen.insert(node) || seen.len() > MAX_OBJECTS {
            return Err("a group's B-tree loops or is too large".into());
        }
        let n = self.at(node, 8)?;
        if &n[..4] == b"SNOD" {
            let count = u16::from_le_bytes([n[6], n[7]]) as usize;
            let entry = 2 * self.os + 24;
            let body = self.at(node + 8, count * entry)?;
            for i in 0..count {
                let mut p = i * entry;
                let name_at = self.len(body, &mut p)? as usize;
                let addr = self.addr(body, &mut p)?;
                let name = heap.get(name_at..).unwrap_or(&[]);
                let end = name.iter().position(|&c| c == 0).unwrap_or(name.len());
                out.push((String::from_utf8_lossy(&name[..end]).into_owned(), addr));
            }
            return Ok(());
        }
        if &n[..4] != b"TREE" || n[4] != 0 {
            return Err("a group's B-tree node is not a group node".into());
        }
        let used = u16::from_le_bytes([n[6], n[7]]) as usize;
        let body = self.rest(node + 8 + 2 * self.os as u64)?;
        let mut p = self.ls;
        for _ in 0..used {
            let child = self.addr(body, &mut p)?;
            p += self.ls;
            self.group_tree(child, heap, out, seen)?;
        }
        Ok(())
    }

    /// Every dataset below the group at `addr`, depth first in link order.
    pub fn walk(&self, root: u64) -> Res<(Vec<Dataset>, Vec<String>)> {
        let mut out = Vec::new();
        let mut warnings = Vec::new();
        let mut seen = HashSet::new();
        self.walk_from(root, "", &mut out, &mut warnings, &mut seen)?;
        Ok((out, warnings))
    }

    fn walk_from(
        &self,
        addr: u64,
        path: &str,
        out: &mut Vec<Dataset>,
        warnings: &mut Vec<String>,
        seen: &mut HashSet<u64>,
    ) -> Res<()> {
        if !seen.insert(addr) || seen.len() > MAX_OBJECTS {
            return Ok(());
        }
        let msgs = self.messages(addr)?;
        if msgs.iter().any(|m| m.kind == 0x08) {
            match self.dataset(&msgs, path) {
                // References are addresses, not data: only the MATLAB 7.3 reader follows them (dataset_at).
                Ok(Some(d)) if matches!(d.dtype, Dtype::Ref(_)) => {
                    warnings.push(format!("{path}: object references are not read"));
                }
                Ok(Some(mut d)) => {
                    d.addr = addr;
                    out.push(d)
                }
                Ok(None) => {}
                Err(e) => warnings.push(format!("{path}: {e}")),
            }
            return Ok(());
        }
        let mut links = self.links(&msgs)?;
        links.sort_by(|a, b| a.name.cmp(&b.name));
        // As Origin: a group's own datasets first, then its subgroups, each in name order.
        let mut groups = Vec::new();
        for Link { name, addr: child, .. } in links {
            let p = format!("{path}/{name}");
            let is_dataset = self.messages(child).map(|m| m.iter().any(|m| m.kind == 0x08)).unwrap_or(false);
            if !is_dataset {
                groups.push((p, child));
            } else if let Err(e) = self.walk_from(child, &p, out, warnings, seen) {
                warnings.push(format!("{p}: {e}"));
            }
        }
        for (p, child) in groups {
            if let Err(e) = self.walk_from(child, &p, out, warnings, seen) {
                warnings.push(format!("{p}: {e}"));
            }
        }
        Ok(())
    }

    fn dtype(d: &[u8]) -> Res<(Dtype, usize)> {
        let (t, size, _) = Self::dtype_at(d, 0)?;
        Ok((t, size))
    }

    /// A datatype message: the type, its size and the bytes the message takes (members of a compound are messages
    /// within it).
    fn dtype_at(d: &[u8], depth: usize) -> Res<(Dtype, usize, usize)> {
        if depth > 8 {
            return Err("compound types nest too deeply".into());
        }
        let head = d.get(..8).ok_or("a datatype message ends early")?;
        let class = head[0] & 0x0F;
        let version = head[0] >> 4;
        let bits = u32::from(head[1]) | (u32::from(head[2]) << 8) | (u32::from(head[3]) << 16);
        let size = u32::from_le_bytes(head[4..8].try_into().unwrap()) as usize;
        let (t, props) = match class {
            0 => (Dtype::Int { size, signed: bits & 8 != 0, big: bits & 1 != 0 }, 4),
            1 => (Dtype::Float { size, big: bits & 1 != 0 }, 12),
            3 => (Dtype::Text(size), 0),
            9 if bits & 0x0F == 1 => (Dtype::VarText, 0),
            7 if bits & 0x0F == 0 && matches!(size, 4 | 8) => (Dtype::Ref(size), 0),
            6 => {
                let count = (bits & 0xFFFF) as usize;
                let mut p = 8;
                let mut members = Vec::with_capacity(count);
                for _ in 0..count {
                    let rest = d.get(p..).ok_or("a compound member runs past its datatype")?;
                    let end = rest.iter().position(|&c| c == 0).ok_or("a compound member name is not ended")?;
                    let name = String::from_utf8_lossy(&rest[..end]).into_owned();
                    p += if version >= 3 { end + 1 } else { (end + 1).div_ceil(8) * 8 };
                    let offset = if version >= 3 {
                        let w = (1..=4).find(|&w| size < 1usize << (8 * w)).unwrap_or(4);
                        let o = le(d.get(p..p + w).ok_or("a compound member ends early")?) as usize;
                        p += w;
                        o
                    } else {
                        let o = le(d.get(p..p + 4).ok_or("a compound member ends early")?) as usize;
                        p += 4;
                        if version == 1 {
                            let rank = *d.get(p).ok_or("a compound member ends early")?;
                            if rank != 0 {
                                return Err(format!("compound member {name} is an array, which is not read"));
                            }
                            p += 28; // rank, reserved, permutation, reserved, four dimension sizes
                        }
                        o
                    };
                    let (mt, _, used) = Self::dtype_at(d.get(p..).ok_or("a compound member ends early")?, depth + 1)?;
                    p += used;
                    match mt {
                        Dtype::Compound(inner) => {
                            members.extend(inner.into_iter().map(|(n, o, t)| (format!("{name}->{n}"), offset + o, t)));
                        }
                        Dtype::Other(c) => {
                            return Err(format!("compound member {name} has type class {c}, which is not read"));
                        }
                        Dtype::Ref(_) => {
                            return Err(format!("compound member {name} holds references, which are not read"));
                        }
                        t => members.push((name, offset, t)),
                    }
                }
                return Ok((Dtype::Compound(members), size, p));
            }
            8 => {
                // Properties: the base type's message, the member names (each ended by a NUL; padded to 8 before
                // version 3), then one base-size value per member, packed.
                let count = (bits & 0xFFFF) as usize;
                let (base, _, used) = Self::dtype_at(d.get(8..).ok_or("an enum datatype ends early")?, depth + 1)?;
                let Dtype::Int { size: isize, .. } = base else {
                    return Err("an enum type whose base type is not an integer is not read".into());
                };
                if !matches!(isize, 1 | 2 | 4 | 8) {
                    return Err("an enum type with this base type is not read".into());
                }
                if size != isize {
                    return Err("an enum type whose size differs from its base type's is not read".into());
                }
                let mut p = 8 + used;
                let mut labels = Vec::with_capacity(count.min(d.len()));
                for _ in 0..count {
                    let rest = d.get(p..).ok_or("an enum member name ends early")?;
                    let end = rest.iter().position(|&c| c == 0).ok_or("an enum member name is not ended")?;
                    labels.push(String::from_utf8_lossy(&rest[..end]).into_owned());
                    p += if version >= 3 { end + 1 } else { (end + 1).div_ceil(8) * 8 };
                }
                let mut names = Vec::with_capacity(labels.len());
                for label in labels {
                    let v = d.get(p..p + isize).ok_or("an enum member value ends early")?;
                    let value = match base {
                        Dtype::Int { signed, big, .. } => ints(v, isize, signed, big, 1)[0],
                        _ => unreachable!("checked above"),
                    };
                    names.push((value, label));
                    p += isize;
                }
                return Ok((Dtype::Enum { base: Box::new(base), names }, size, p));
            }
            c => (Dtype::Other(c), 0),
        };
        Ok((t, size, 8 + props))
    }

    fn dims(&self, d: &[u8]) -> Res<Vec<usize>> {
        let version = *d.first().ok_or("a dataspace message is empty")?;
        let rank = *d.get(1).ok_or("a dataspace message ends early")? as usize;
        let mut p = if version == 1 { 8 } else { 4 };
        if version == 2 && d.get(3) == Some(&2) {
            return Ok(vec![0]);
        }
        (0..rank).map(|_| self.len(d, &mut p).map(|v| v as usize)).collect()
    }

    /// Decodes `raw` bytes of `n` elements.
    fn decode(&self, raw: &[u8], t: &Dtype, n: usize) -> Res<Values> {
        if let Dtype::Compound(members) = t {
            let size = members.iter().map(|(_, o, t)| o + self.element_size(t)).max().unwrap_or(0);
            let stride = raw.len().checked_div(n).unwrap_or(size).max(size);
            let mut out = Vec::with_capacity(members.len());
            let enum_text = self.enum_text.get();
            for (name, offset, mt) in members {
                let w = self.element_size(mt);
                let bytes: Vec<u8> = (0..n)
                    .flat_map(|k| raw.get(k * stride + offset..k * stride + offset + w).unwrap_or(&[]).to_vec())
                    .collect();
                // When a member is refused, so is the whole record: the texts of the others are given back.
                let values = self.decode(&bytes, mt, n).inspect_err(|_| self.enum_text.set(enum_text))?;
                out.push((name.clone(), values));
            }
            return Ok(Values::Records(out));
        }
        Ok(match *t {
            // An object reference is a file address: decoded as a number (addresses fit in 53 bits).
            Dtype::Ref(size) => Values::Numbers(raw.chunks_exact(size).take(n).map(|c| le(c) as f64).collect()),
            Dtype::Int { size, signed, big } if matches!(size, 1 | 2 | 4 | 8) => {
                Values::Numbers(ints(raw, size, signed, big, n))
            }
            // An enumeration: each value with its member's name as "value:name", the bare value when no member has it.
            Dtype::Enum { ref base, ref names } => {
                let Values::Numbers(values) = self.decode(raw, base, n)? else {
                    return Err("an enum type with this base type is not read".into());
                };
                // Each value's text repeats its member's name, so a long name over many values is capped (a small file
                // can hold a name of tens of KB and a hundred thousand values), and so is the sum over the file.
                let longest = names.iter().map(|(_, s)| s.len()).max().unwrap_or(0);
                let total = n.saturating_mul(longest + 24).saturating_add(self.enum_text.get());
                if total > MAX_ENUM_TEXT {
                    return Err("the value:name texts of the file's enumerations would be too large".into());
                }
                self.enum_text.set(total);
                let by_value: HashMap<u64, &str> = names.iter().map(|(v, s)| (v.to_bits(), s.as_str())).collect();
                Values::Texts(
                    values
                        .into_iter()
                        .map(|v| match by_value.get(&v.to_bits()) {
                            Some(name) => format!("{v}:{name}"),
                            None => format!("{v}"),
                        })
                        .collect(),
                )
            }
            Dtype::Float { size: 4, big } => Values::Numbers(
                raw.as_chunks::<4>()
                    .0
                    .iter()
                    .take(n)
                    .map(|&a| f64::from(if big { f32::from_be_bytes(a) } else { f32::from_le_bytes(a) }))
                    .collect(),
            ),
            Dtype::Float { size: 8, big } => Values::Numbers(
                raw.as_chunks::<8>()
                    .0
                    .iter()
                    .take(n)
                    .map(|&a| if big { f64::from_be_bytes(a) } else { f64::from_le_bytes(a) })
                    .collect(),
            ),
            Dtype::Text(size) if size > 0 => Values::Texts(
                raw.chunks_exact(size)
                    .take(n)
                    .map(|c| {
                        let end = c.iter().position(|&x| x == 0).unwrap_or(c.len());
                        String::from_utf8_lossy(&c[..end]).trim_end().to_string()
                    })
                    .collect(),
            ),
            Dtype::VarText => {
                let w = 4 + self.os + 4;
                let mut texts = Vec::new();
                for c in raw.chunks_exact(w).take(n) {
                    let mut p = 4;
                    let coll = self.addr(c, &mut p)?;
                    let index = u32::from_le_bytes(c[p..p + 4].try_into().unwrap());
                    texts.push(self.global_heap(coll, index)?);
                }
                Values::Texts(texts)
            }
            ref t => return Err(format!("the datatype {t:?} is not read")),
        })
    }

    /// An object of a global heap collection, as text.
    fn global_heap(&self, coll: u64, index: u32) -> Res<String> {
        Ok(String::from_utf8_lossy(&self.global_object(coll, index)?).into_owned())
    }

    /// The bytes of an object of a global heap collection (empty for a null reference).
    fn global_object(&self, coll: u64, index: u32) -> Res<Vec<u8>> {
        if coll == UNDEF || coll == 0 {
            return Ok(Vec::new());
        }
        let h = self.at(coll, 8 + self.ls)?;
        if &h[..4] != b"GCOL" {
            return Err("a global heap has no GCOL signature".into());
        }
        let mut q = 8;
        let size = self.len(h, &mut q)? as usize;
        let body = self.at(coll, size)?;
        let mut p = 8 + self.ls;
        while p + 8 + self.ls <= body.len() {
            let i = u16::from_le_bytes([body[p], body[p + 1]]);
            if i == 0 {
                break;
            }
            let mut q = p + 8;
            let n = self.len(body, &mut q)? as usize;
            let data = body.get(q..q + n).ok_or("a global heap object runs past its collection")?;
            if u32::from(i) == index {
                return Ok(data.to_vec());
            }
            p = q + n.div_ceil(8) * 8;
        }
        Ok(Vec::new())
    }

    /// Attributes that are variable-length sequences of object references (as DIMENSION_LIST): the referenced
    /// object header addresses, one list per element.
    fn reference_lists(&self, msgs: &[Msg<'a>]) -> Vec<(String, Vec<Vec<u64>>)> {
        let mut out = Vec::new();
        for m in msgs.iter().filter(|m| m.kind == 0x0C) {
            if let Ok(Some(r)) = self.reference_list(m.data) {
                out.push(r);
            }
        }
        out
    }

    fn reference_list(&self, d: &[u8]) -> Res<Option<(String, Vec<Vec<u64>>)>> {
        if d.len() < 8 {
            return Err("an attribute message is too short".into());
        }
        let version = d[0];
        let ns = u16::from_le_bytes([d[2], d[3]]) as usize;
        let ts = u16::from_le_bytes([d[4], d[5]]) as usize;
        let ss = u16::from_le_bytes([d[6], d[7]]) as usize;
        let mut p = 8 + if version == 3 { 1 } else { 0 };
        let pad = |n: usize| if version == 1 { n.div_ceil(8) * 8 } else { n };
        let name = d.get(p..p + ns).ok_or("an attribute ends early")?;
        let name =
            String::from_utf8_lossy(&name[..name.iter().position(|&c| c == 0).unwrap_or(name.len())]).into_owned();
        p += pad(ns);
        let t = d.get(p..p + ts).ok_or("an attribute ends early")?;
        // A sequence (class 9, type 0) of object references (class 7).
        let class = |i: usize| t.get(i).map(|b| b & 0x0F);
        if class(0) != Some(9) || class(1) != Some(0) || class(8) != Some(7) {
            return Ok(None);
        }
        p += pad(ts);
        let dims = self.dims(d.get(p..p + ss).ok_or("an attribute ends early")?)?;
        p += pad(ss);
        let n: usize =
            dims.iter().try_fold(1usize, |n, &d| n.checked_mul(d)).ok_or("an attribute is too large")?.max(1);
        let w = 4 + self.os + 4;
        // Capacities from the bytes there are, not from sizes a damaged file may give (T690).
        let mut lists = Vec::with_capacity(n.min(d.len() / w));
        for k in 0..n {
            let e = d.get(p + k * w..p + (k + 1) * w).ok_or("an attribute's data ends early")?;
            let count = u32::from_le_bytes(e[..4].try_into().unwrap()) as usize;
            let mut q = 4;
            let coll = self.addr(e, &mut q)?;
            let index = u32::from_le_bytes(e[q..q + 4].try_into().unwrap());
            let bytes = self.global_object(coll, index)?;
            let mut refs = Vec::with_capacity(count.min(bytes.len() / self.os.max(1)));
            let mut r = 0;
            for _ in 0..count {
                refs.push(self.addr(&bytes, &mut r)?);
            }
            lists.push(refs);
        }
        Ok(Some((name, lists)))
    }

    fn attributes(&self, msgs: &[Msg<'a>]) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for m in msgs.iter().filter(|m| m.kind == 0x0C) {
            if let Ok(Some(a)) = self.attribute(m.data) {
                out.push(a);
            }
        }
        out
    }

    fn attribute(&self, d: &[u8]) -> Res<Option<(String, String)>> {
        if d.len() < 8 {
            return Err("an attribute message is too short".into());
        }
        let version = d[0];
        let ns = u16::from_le_bytes([d[2], d[3]]) as usize;
        let ts = u16::from_le_bytes([d[4], d[5]]) as usize;
        let ss = u16::from_le_bytes([d[6], d[7]]) as usize;
        let mut p = 8 + if version == 3 { 1 } else { 0 };
        let pad = |n: usize| if version == 1 { n.div_ceil(8) * 8 } else { n };
        let name = d.get(p..p + ns).ok_or("an attribute ends early")?;
        let name =
            String::from_utf8_lossy(&name[..name.iter().position(|&c| c == 0).unwrap_or(name.len())]).into_owned();
        p += pad(ns);
        let (t, size) = Self::dtype(d.get(p..p + ts).ok_or("an attribute ends early")?)?;
        p += pad(ts);
        let dims = self.dims(d.get(p..p + ss).ok_or("an attribute ends early")?)?;
        p += pad(ss);
        let n: usize =
            dims.iter().try_fold(1usize, |n, &d| n.checked_mul(d)).ok_or("an attribute is too large")?.max(1);
        let raw = d.get(p..).unwrap_or(&[]);
        let raw = &raw[..raw.len().min(n.saturating_mul(if t == Dtype::VarText { 8 + self.os } else { size }))];
        Ok(match self.decode(raw, &t, n)? {
            Values::Texts(v) => Some((name, v.join(", "))),
            Values::Records(_) => None,
            Values::Numbers(v) if v.len() == 1 => Some((name, format!("{}", v[0]))),
            Values::Numbers(_) => None,
        })
    }

    /// The bytes one element of `t` takes in the file.
    fn element_size(&self, t: &Dtype) -> usize {
        match t {
            Dtype::Int { size, .. } | Dtype::Float { size, .. } | Dtype::Text(size) | Dtype::Ref(size) => *size,
            Dtype::VarText => 8 + self.os,
            Dtype::Compound(m) => m.iter().map(|(_, o, t)| o + self.element_size(t)).max().unwrap_or(0),
            Dtype::Enum { base, .. } => self.element_size(base),
            Dtype::Other(_) => 0,
        }
    }

    /// A dataset from its object header messages; `None` for types that are not read.
    fn dataset(&self, msgs: &[Msg<'a>], path: &str) -> Res<Option<Dataset>> {
        let get = |k: u16| msgs.iter().find(|m| m.kind == k).map(|m| m.data);
        let dims = self.dims(get(0x01).ok_or("no dataspace")?)?;
        let (dtype, size) = Self::dtype(get(0x03).ok_or("no datatype")?)?;
        if let Dtype::Other(c) = dtype {
            return Err(format!("datatype class {c} (array, reference ...) is not read"));
        }
        let n = dims.iter().try_fold(1usize, |n, &d| n.checked_mul(d)).filter(|&n| n <= MAX_VALUES);
        let Some(n) = n else {
            return Err(format!("dimensions {dims:?} hold too many values"));
        };
        let element = if dtype == Dtype::VarText { 8 + self.os } else { size };
        let filters = get(0x0B).map(Self::filters).transpose()?.unwrap_or_default();
        let raw = self.layout(get(0x08).ok_or("no data layout")?, &dims, element, &filters)?;
        let values = self.decode(&raw, &dtype, n)?;
        Ok(Some(Dataset {
            path: path.to_string(),
            dims,
            dtype,
            values,
            attrs: self.attributes(msgs),
            addr: 0,
            refs: self.reference_lists(msgs),
        }))
    }

    /// The filter IDs of a pipeline message, in order.
    fn filters(d: &[u8]) -> Res<Vec<u16>> {
        // Every read bounds-checked: a damaged pipeline message is an error, not a panic (T690).
        let u16_at =
            |p: usize| d.get(p..p + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or("a filter pipeline ends early");
        let (version, count) = match d {
            [v, c, ..] => (*v, *c as usize),
            _ => return Err("a filter pipeline ends early".into()),
        };
        let mut p = if version == 1 { 8 } else { 2 };
        let mut out = Vec::new();
        for _ in 0..count {
            let id = u16_at(p)?;
            p += 2;
            let name_len = if version == 1 || id >= 256 {
                let n = u16_at(p)? as usize;
                p += 2;
                n
            } else {
                0
            };
            p += 2; // flags
            let values = u16_at(p)? as usize;
            p += 2;
            p += if version == 1 { name_len.div_ceil(8) * 8 } else { name_len };
            p += 4 * values;
            if version == 1 && values % 2 == 1 {
                p += 4;
            }
            if !matches!(id, 1..=3) {
                return Err(format!("filter {id} (not deflate, shuffle or Fletcher-32) is not read"));
            }
            out.push(id);
        }
        Ok(out)
    }

    fn unfilter(data: &[u8], filters: &[u16], element: usize, mask: u32) -> Res<Vec<u8>> {
        let mut b = data.to_vec();
        for (i, &f) in filters.iter().enumerate().rev() {
            if mask & (1 << i) != 0 {
                continue;
            }
            match f {
                1 => {
                    let mut out = Vec::new();
                    ZlibDecoder::new(&b[..])
                        .take((MAX_VALUES * 8) as u64)
                        .read_to_end(&mut out)
                        .map_err(|e| format!("a chunk could not be inflated ({e})"))?;
                    b = out;
                }
                2 if element > 1 => {
                    let n = b.len() / element;
                    let mut out = vec![0u8; b.len()];
                    for k in 0..element {
                        for j in 0..n {
                            out[j * element + k] = b[k * n + j];
                        }
                    }
                    out[n * element..].copy_from_slice(&b[n * element..]);
                    b = out;
                }
                3 => {
                    b.truncate(b.len().saturating_sub(4));
                }
                _ => {}
            }
        }
        Ok(b)
    }

    /// The raw bytes of a dataset, row-major.
    fn layout(&self, d: &[u8], dims: &[usize], element: usize, filters: &[u16]) -> Res<Vec<u8>> {
        let total = dataset_bytes(dims, element)?;
        if d.len() < 3 {
            return Err("a data layout message is too short".into());
        }
        let version = d[0];
        if version < 3 {
            // Versions 1 and 2: rank, class, then the address and dimensions.
            let rank = d[1] as usize;
            let class = d[2];
            let mut p = 8;
            if class == 0 {
                let size_at = 8 + 4 * rank;
                let n =
                    u32::from_le_bytes(d.get(size_at..size_at + 4).ok_or("a layout ends early")?.try_into().unwrap());
                return Ok(d.get(size_at + 4..size_at + 4 + n as usize).ok_or("a compact layout ends early")?.to_vec());
            }
            let addr = self.addr(d, &mut p)?;
            if class == 1 {
                return Ok(self.at(addr, total)?.to_vec());
            }
            let chunk = u32s(d, p, rank)?;
            return self.chunked_btree(addr, dims, &chunk, element, filters);
        }
        let class = d[1];
        let mut p = 2;
        match (version, class) {
            (_, 0) => {
                let n = u16::from_le_bytes([d[p], d[p + 1]]) as usize;
                Ok(d.get(p + 2..p + 2 + n).ok_or("a compact layout ends early")?.to_vec())
            }
            (_, 1) => {
                let addr = self.addr(d, &mut p)?;
                if addr == UNDEF {
                    return Ok(vec![0; total]);
                }
                Ok(self.at(addr, total)?.to_vec())
            }
            (3, 2) => {
                let rank = *d.get(p).ok_or("a layout ends early")? as usize;
                p += 1;
                let addr = self.addr(d, &mut p)?;
                // The last of the rank dimensions is the element size.
                let chunk = u32s(d, p, rank.checked_sub(1).ok_or("a chunked layout has rank 0")?)?;
                if addr == UNDEF {
                    return Ok(vec![0; total]);
                }
                self.chunked_btree(addr, dims, &chunk, element, filters)
            }
            (4, 2) => {
                let head = d.get(p..p + 3).ok_or("a layout ends early")?;
                let (flags, rank, w) = (head[0], head[1] as usize, head[2] as usize);
                p += 3;
                if rank == 0 || !(1..=8).contains(&w) {
                    return Err("a chunked layout has rank 0 or a bad dimension width".into());
                }
                let chunk: Vec<usize> = (0..rank - 1)
                    .map(|i| d.get(p + w * i..p + w * (i + 1)).map(|b| le(b) as usize).ok_or("a layout ends early"))
                    .collect::<Result<_, _>>()?;
                p += w * rank;
                let index = *d.get(p).ok_or("a layout ends early")?;
                p += 1;
                let chunk_bytes =
                    chunk.iter().try_fold(element, |n, &c| n.checked_mul(c)).ok_or("chunk dimensions are too large")?;
                match index {
                    1 => {
                        let (size, mask) = if flags & 2 != 0 {
                            let s = self.len(d, &mut p)? as usize;
                            let m = u32::from_le_bytes(d[p..p + 4].try_into().unwrap());
                            p += 4;
                            (s, m)
                        } else {
                            (chunk_bytes, 0)
                        };
                        let addr = self.addr(d, &mut p)?;
                        check_chunks(dims, &chunk)?;
                        let raw = Self::unfilter(self.at(addr, size)?, filters, element, mask)?;
                        Ok(place(&[(vec![0; dims.len()], raw)], dims, &chunk, element))
                    }
                    2 => {
                        let addr = self.addr(d, &mut p)?;
                        let origins = chunk_origins(dims, &chunk);
                        let mut chunks = Vec::new();
                        for (i, o) in origins.into_iter().enumerate() {
                            chunks.push((o, self.at(addr + (i * chunk_bytes) as u64, chunk_bytes)?.to_vec()));
                        }
                        Ok(place(&chunks, dims, &chunk, element))
                    }
                    3 => {
                        p += 1; // page bits
                        let addr = self.addr(d, &mut p)?;
                        self.fixed_array(addr, dims, &chunk, element, filters, chunk_bytes)
                    }
                    i => Err(format!("chunk index type {i} (extensible array or B-tree 2) is not read")),
                }
            }
            (v, c) => Err(format!("data layout version {v} class {c} is not read")),
        }
    }

    fn fixed_array(
        &self,
        header: u64,
        dims: &[usize],
        chunk: &[usize],
        element: usize,
        filters: &[u16],
        chunk_bytes: usize,
    ) -> Res<Vec<u8>> {
        let h = self.at(header, 12 + self.ls + self.os)?;
        if &h[..4] != b"FAHD" {
            return Err("a fixed array header has no FAHD signature".into());
        }
        let client = h[5];
        let entry = h[6] as usize;
        let page_bits = h[7];
        let mut p = 8;
        let count = self.len(h, &mut p)? as usize;
        let block = self.addr(h, &mut p)?;
        if count > (1usize << page_bits) {
            return Err("a paged fixed array is not read".into());
        }
        let b = self.at(block, 6 + self.os + count * entry)?;
        if &b[..4] != b"FADB" {
            return Err("a fixed array data block has no FADB signature".into());
        }
        check_chunks(dims, chunk)?;
        let origins = chunk_origins(dims, chunk);
        let mut chunks = Vec::new();
        let mut q = 6 + self.os;
        for o in origins.into_iter().take(count) {
            let mut e = q;
            let addr = self.addr(b, &mut e)?;
            let (size, mask) = if client == 1 {
                let w = entry - self.os - 4;
                let s = le(&b[e..e + w]) as usize;
                (s, u32::from_le_bytes(b[e + w..e + w + 4].try_into().unwrap()))
            } else {
                (chunk_bytes, 0)
            };
            q += entry;
            if addr == UNDEF {
                continue;
            }
            chunks.push((o, Self::unfilter(self.at(addr, size)?, filters, element, mask)?));
        }
        Ok(place(&chunks, dims, chunk, element))
    }

    fn chunked_btree(
        &self,
        root: u64,
        dims: &[usize],
        chunk: &[usize],
        element: usize,
        filters: &[u16],
    ) -> Res<Vec<u8>> {
        check_chunks(dims, chunk)?;
        let mut chunks = Vec::new();
        let mut seen = HashSet::new();
        self.chunk_node(root, dims.len(), element, filters, &mut chunks, &mut seen)?;
        Ok(place(&chunks, dims, chunk, element))
    }

    fn chunk_node(
        &self,
        node: u64,
        rank: usize,
        element: usize,
        filters: &[u16],
        out: &mut Vec<(Vec<usize>, Vec<u8>)>,
        seen: &mut HashSet<u64>,
    ) -> Res<()> {
        if !seen.insert(node) || seen.len() > MAX_OBJECTS {
            return Err("a chunk B-tree loops or is too large".into());
        }
        let n = self.at(node, 8)?;
        if &n[..4] != b"TREE" || n[4] != 1 {
            return Err("a chunk B-tree node is not a chunk node".into());
        }
        let level = n[5];
        let used = u16::from_le_bytes([n[6], n[7]]) as usize;
        let key = 8 + 8 * (rank + 1);
        let body = self.at(node + 8 + 2 * self.os as u64, used * (key + self.os) + key)?;
        let mut p = 0;
        for _ in 0..used {
            let size = u32::from_le_bytes(body[p..p + 4].try_into().unwrap()) as usize;
            let mask = u32::from_le_bytes(body[p + 4..p + 8].try_into().unwrap());
            let origin: Vec<usize> = (0..rank).map(|i| le(&body[p + 8 + 8 * i..p + 16 + 8 * i]) as usize).collect();
            p += key;
            let child = self.addr(body, &mut p)?;
            if level > 0 {
                self.chunk_node(child, rank, element, filters, out, seen)?;
            } else {
                out.push((origin, Self::unfilter(self.at(child, size)?, filters, element, mask)?));
            }
        }
        Ok(())
    }
}

/// The first `n` integers of `size` bytes (1, 2, 4 or 8) in `raw`, as numbers.
fn ints(raw: &[u8], size: usize, signed: bool, big: bool, n: usize) -> Vec<f64> {
    raw.chunks_exact(size)
        .take(n)
        .map(|c| {
            let mut u: u64 = 0;
            for k in 0..size {
                let byte = if big { c[k] } else { c[size - 1 - k] };
                u = (u << 8) | u64::from(byte);
            }
            let bits = 8 * size as u32;
            if signed && bits < 64 && u >> (bits - 1) & 1 == 1 {
                (u as i64 - (1i64 << bits)) as f64
            } else if signed {
                u as i64 as f64
            } else {
                u as f64
            }
        })
        .collect()
}

/// `n` little-endian u32 values from `at`.
fn u32s(d: &[u8], at: usize, n: usize) -> Res<Vec<usize>> {
    (0..n)
        .map(|i| {
            d.get(at + 4 * i..at + 4 * i + 4).map(|b| le(b) as usize).ok_or_else(|| "a layout ends early".to_string())
        })
        .collect()
}

/// The most bytes one dataset may take once read (a damaged size would otherwise ask for gigabytes; T690).
const MAX_DATASET_BYTES: usize = 1 << 30;
/// The most chunks one dataset may have.
const MAX_CHUNKS: usize = 1 << 22;

/// The bytes a dataset of `dims` takes, refused when it overflows or passes [`MAX_DATASET_BYTES`].
fn dataset_bytes(dims: &[usize], element: usize) -> Res<usize> {
    dims.iter()
        .try_fold(element, |n, &d| n.checked_mul(d))
        .filter(|&n| n <= MAX_DATASET_BYTES)
        .ok_or_else(|| format!("a dataset of dimensions {dims:?} is too large to import"))
}

/// Refuses chunk shapes that do not fit `dims` or make too many chunks.
fn check_chunks(dims: &[usize], chunk: &[usize]) -> Res<()> {
    if chunk.len() != dims.len() || chunk.contains(&0) {
        return Err(format!("chunk dimensions {chunk:?} do not fit dataset dimensions {dims:?}"));
    }
    let count = dims.iter().zip(chunk).try_fold(1usize, |n, (d, c)| n.checked_mul(d.div_ceil(*c)));
    let per = chunk.iter().try_fold(1usize, |n, &c| n.checked_mul(c));
    match (count, per) {
        (Some(n), Some(p)) if n <= MAX_CHUNKS && p <= MAX_DATASET_BYTES => Ok(()),
        _ => Err(format!("chunk dimensions {chunk:?} make too many or too large chunks")),
    }
}

/// The origins of the chunks covering `dims`, row-major.
fn chunk_origins(dims: &[usize], chunk: &[usize]) -> Vec<Vec<usize>> {
    let counts: Vec<usize> = dims.iter().zip(chunk).map(|(d, c)| d.div_ceil((*c).max(1))).collect();
    let total: usize = counts.iter().product();
    (0..total)
        .map(|mut k| {
            let mut o = vec![0; dims.len()];
            for i in (0..dims.len()).rev() {
                o[i] = (k % counts[i]) * chunk[i];
                k /= counts[i];
            }
            o
        })
        .collect()
}

/// Copies chunks (origin, row-major bytes of the full chunk) into the dataset's row-major bytes.
fn place(chunks: &[(Vec<usize>, Vec<u8>)], dims: &[usize], chunk: &[usize], element: usize) -> Vec<u8> {
    let total = dims.iter().product::<usize>();
    let mut out = vec![0u8; total * element];
    let rank = dims.len();
    let per: usize = chunk.iter().product();
    for (origin, data) in chunks {
        for k in 0..per {
            // The chunk-local index k as coordinates.
            let mut rem = k;
            let mut flat = 0usize;
            let mut inside = true;
            let mut coords = vec![0; rank];
            for i in (0..rank).rev() {
                coords[i] = rem % chunk[i];
                rem /= chunk[i];
            }
            for i in 0..rank {
                let g = origin[i] + coords[i];
                if g >= dims[i] {
                    inside = false;
                    break;
                }
                flat = flat * dims[i] + g;
            }
            if inside && let Some(src) = data.get(k * element..(k + 1) * element) {
                out[flat * element..(flat + 1) * element].copy_from_slice(src);
            }
        }
    }
    out
}

/// The bytes needed to hold `n` (version 2 B-tree record counts, fractal heap ID lengths).
fn bytes_for(n: u64) -> usize {
    let mut b = 1;
    while b < 8 && n >> (8 * b) != 0 {
        b += 1;
    }
    b
}

/// A fractal heap's managed objects: its direct blocks by heap offset.
struct FractalHeap {
    id_len: usize,
    offset_bytes: usize,
    length_bytes: usize,
    /// (heap offset of the block, file address), sorted by offset.
    blocks: Vec<(u64, u64)>,
}

impl FractalHeap {
    fn open(f: &File, addr: u64) -> Res<Self> {
        let h = f.rest(addr)?;
        if h.get(..4) != Some(b"FRHP") {
            return Err("a fractal heap has no FRHP signature".into());
        }
        let id_len = u16::from_le_bytes([h[5], h[6]]) as usize;
        let filters = u16::from_le_bytes([h[7], h[8]]);
        let max_managed = u64::from(u32::from_le_bytes(h[10..14].try_into().unwrap()));
        if filters != 0 {
            return Err("a filtered fractal heap is not read".into());
        }
        let mut p = 14 + f.ls; // past the next huge object ID
        p += f.os; // huge objects B-tree
        p += f.ls; // free space
        p += f.os; // free space manager
        p += 4 * f.ls; // managed space, allocated space, iterator offset, managed objects
        p += 4 * f.ls; // huge and tiny sizes and counts
        let width = u16::from_le_bytes([h[p], h[p + 1]]) as usize;
        p += 2;
        let start = f.len(h, &mut p)?;
        let max_direct = f.len(h, &mut p)?;
        let max_bits = u16::from_le_bytes([h[p], h[p + 1]]) as usize;
        p += 4; // and the starting rows of the root indirect block
        let root = f.addr(h, &mut p)?;
        let rows = u16::from_le_bytes([h[p], h[p + 1]]) as usize;
        let offset_bytes = max_bits.div_ceil(8);
        let length_bytes = bytes_for(max_direct.min(max_managed));
        let mut heap = FractalHeap { id_len, offset_bytes, length_bytes, blocks: Vec::new() };
        if root != UNDEF {
            if rows == 0 {
                heap.direct(f, root)?;
            } else {
                let max_direct_rows =
                    (max_direct.max(1).ilog2() as usize).saturating_sub(start.max(1).ilog2() as usize) + 2;
                heap.indirect(f, root, rows, width, max_direct_rows, 0)?;
            }
        }
        heap.blocks.sort_unstable();
        Ok(heap)
    }

    fn direct(&mut self, f: &File, addr: u64) -> Res<()> {
        let b = f.at(addr, 5 + f.os + self.offset_bytes)?;
        if &b[..4] != b"FHDB" {
            return Err("a fractal heap direct block has no FHDB signature".into());
        }
        self.blocks.push((le(&b[5 + f.os..5 + f.os + self.offset_bytes]), addr));
        Ok(())
    }

    fn indirect(
        &mut self,
        f: &File,
        addr: u64,
        rows: usize,
        width: usize,
        max_direct_rows: usize,
        depth: usize,
    ) -> Res<()> {
        if depth > 8 || self.blocks.len() > MAX_OBJECTS {
            return Err("a fractal heap is too deep".into());
        }
        let b = f.rest(addr)?;
        if b.get(..4) != Some(b"FHIB") {
            return Err("a fractal heap indirect block has no FHIB signature".into());
        }
        let mut p = 5 + f.os + self.offset_bytes;
        for r in 0..rows {
            for _ in 0..width {
                let child = f.addr(b, &mut p)?;
                if child == UNDEF || child == 0 {
                    continue;
                }
                if r < max_direct_rows {
                    self.direct(f, child)?;
                } else {
                    // A child indirect block in row r spans 2^(r - 1) starting blocks: rows up to r - 1 of its own.
                    self.indirect(f, child, (r - 1).min(64), width, max_direct_rows, depth + 1)?;
                }
            }
        }
        Ok(())
    }

    /// The bytes of a managed object from its heap ID.
    fn object(&self, f: &File, id: &[u8]) -> Res<Vec<u8>> {
        if id.first().map(|b| (b >> 4) & 3) != Some(0) {
            return Err("only managed fractal heap objects are read".into());
        }
        let offset = le(id.get(1..1 + self.offset_bytes).ok_or("a heap ID is too short")?);
        let length = le(id
            .get(1 + self.offset_bytes..1 + self.offset_bytes + self.length_bytes)
            .ok_or("a heap ID is too short")?) as usize;
        let (block_offset, addr) = self
            .blocks
            .iter()
            .rev()
            .find(|(o, _)| *o <= offset)
            .copied()
            .ok_or("a heap ID points before every block")?;
        Ok(f.at(addr + (offset - block_offset), length)?.to_vec())
    }
}
