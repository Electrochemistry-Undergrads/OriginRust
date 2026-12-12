//! A reader of Microsoft compound files (OLE structured storage, `[MS-CFB]`): the container of SigmaPlot notebooks
//! (T668) and other older Windows formats. It lists the storages and streams and reads a stream's bytes, through the
//! FAT (and the mini FAT for streams below the cutoff).

const ENDOFCHAIN: u32 = 0xFFFF_FFFE;
const FREESECT: u32 = 0xFFFF_FFFF;
const NOSTREAM: u32 = 0xFFFF_FFFF;
const MAX_SECTORS: usize = 10_000_000;

type Res<T> = Result<T, String>;

/// A storage or stream of the file.
#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    /// "/" separated path from the root, "/Notebook/Data".
    pub path: String,
    pub is_stream: bool,
    start: u32,
    size: u64,
}

pub struct Cfb<'a> {
    b: &'a [u8],
    sector: usize,
    fat: Vec<u32>,
    mini_fat: Vec<u32>,
    mini_stream: Vec<u8>,
    cutoff: u64,
    /// Every entry, depth first, storages before their children.
    pub entries: Vec<Entry>,
}

fn u32_at(b: &[u8], at: usize) -> Res<u32> {
    b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).ok_or_else(|| "the file ends early".into())
}

/// The compound file's own order of names (`[MS-CFB]` 2.6.4): shorter names first, then by their upper-case forms.
/// Origin 2016 lists a notebook's sections in this order ("Section 9" before "Section 10", "b" before "C"; T686).
fn name_order(a: &str, b: &str) -> std::cmp::Ordering {
    // Upper case one UTF-16 unit at a time with the simple (one-to-one) mapping: "ß" stays "ß", not "SS" (T690).
    let upper = |s: &str| -> Vec<u16> {
        s.encode_utf16()
            .map(|u| {
                let mut up = char::from_u32(u32::from(u)).map(char::to_uppercase).into_iter().flatten();
                match (up.next(), up.next()) {
                    (Some(c), None) => u16::try_from(u32::from(c)).unwrap_or(u),
                    _ => u,
                }
            })
            .collect()
    };
    let (x, y) = (upper(a), upper(b));
    x.len().cmp(&y.len()).then_with(|| x.cmp(&y))
}

/// [`name_order`] storage by storage along two paths.
fn path_order(a: &str, b: &str) -> std::cmp::Ordering {
    let mut x = a.split('/');
    let mut y = b.split('/');
    loop {
        match (x.next(), y.next()) {
            (Some(p), Some(q)) => match name_order(p, q) {
                std::cmp::Ordering::Equal => {}
                o => return o,
            },
            (p, q) => return p.is_some().cmp(&q.is_some()),
        }
    }
}

/// Whether `bytes` start with the compound file signature.
pub fn looks_like_cfb(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1])
}

impl<'a> Cfb<'a> {
    pub fn open(b: &'a [u8]) -> Res<Self> {
        if !looks_like_cfb(b) || b.len() < 512 {
            return Err("this is not a compound file".into());
        }
        let shift = u16::from_le_bytes([b[30], b[31]]);
        if !(7..=16).contains(&shift) {
            return Err(format!("a sector shift of {shift}"));
        }
        let sector = 1usize << shift;
        let fat_sectors = u32_at(b, 44)? as usize;
        let dir_start = u32_at(b, 48)?;
        let cutoff = u64::from(u32_at(b, 56)?);
        let mini_fat_start = u32_at(b, 60)?;
        let mut difat_next = u32_at(b, 68)?;
        // The FAT's sectors: 109 in the header, the rest in DIFAT sectors.
        let mut fat_list: Vec<u32> = (0..109).map(|i| u32_at(b, 76 + 4 * i)).collect::<Res<_>>()?;
        let mut guard = 0;
        while difat_next != ENDOFCHAIN && difat_next != FREESECT && guard < MAX_SECTORS {
            let at = (difat_next as usize + 1) * sector;
            let per = sector / 4 - 1;
            for i in 0..per {
                fat_list.push(u32_at(b, at + 4 * i)?);
            }
            difat_next = u32_at(b, at + 4 * per)?;
            guard += 1;
        }
        let mut fat = Vec::new();
        for &s in fat_list.iter().filter(|&&s| s != FREESECT).take(fat_sectors.max(1)) {
            let at = (s as usize + 1) * sector;
            let block = b.get(at..at + sector).ok_or("a FAT sector is past the end of the file")?;
            fat.extend(block.as_chunks::<4>().0.iter().map(|&c| u32::from_le_bytes(c)));
        }
        let mut f = Cfb { b, sector, fat, mini_fat: Vec::new(), mini_stream: Vec::new(), cutoff, entries: Vec::new() };
        let dir = f.chain(dir_start, None)?;
        let entry = |i: u32| -> Option<&[u8]> { dir.get(i as usize * 128..i as usize * 128 + 128) };
        let root = entry(0).ok_or("the directory is empty")?;
        let root_start = u32_at(root, 116)?;
        let root_size = u64::from(u32_at(root, 120)?);
        if mini_fat_start != ENDOFCHAIN && mini_fat_start != FREESECT {
            let raw = f.chain(mini_fat_start, None)?;
            f.mini_fat = raw.as_chunks::<4>().0.iter().map(|&c| u32::from_le_bytes(c)).collect();
        }
        if root_start != ENDOFCHAIN && root_start != FREESECT {
            f.mini_stream = f.chain(root_start, Some(root_size))?;
        }
        // Walk the red-black trees: a storage's children are the in-order walk from its child.
        let mut entries = Vec::new();
        let mut stack: Vec<(u32, String)> = vec![(u32_at(root, 76)?, String::new())];
        let mut seen = std::collections::HashSet::new();
        while let Some((child, parent)) = stack.pop() {
            let mut order = Vec::new();
            let mut todo = vec![child];
            while let Some(i) = todo.pop() {
                if i == NOSTREAM || !seen.insert(i) || seen.len() > MAX_SECTORS {
                    continue;
                }
                let e = entry(i).ok_or("a directory link points past the directory")?;
                order.push(i);
                todo.push(u32_at(e, 68)?);
                todo.push(u32_at(e, 72)?);
            }
            let mut kids = Vec::new();
            for i in order {
                let e = entry(i).unwrap();
                let len = (u16::from_le_bytes([e[64], e[65]]) as usize).min(64).saturating_sub(2);
                let units: Vec<u16> = e[..len].as_chunks::<2>().0.iter().map(|&c| u16::from_le_bytes(c)).collect();
                let name = String::from_utf16_lossy(&units);
                let path = format!("{parent}/{name}");
                let kind = e[66];
                let start = u32_at(e, 116)?;
                let size = u64::from(u32_at(e, 120)?);
                kids.push((name.clone(), Entry { name, path: path.clone(), is_stream: kind == 2, start, size }));
                if kind == 1 {
                    stack.push((u32_at(e, 76)?, path));
                }
            }
            kids.sort_by(|a, b| name_order(&a.0, &b.0));
            entries.extend(kids.into_iter().map(|k| k.1));
        }
        entries.sort_by(|a, b| path_order(&a.path, &b.path));
        f.entries = entries;
        Ok(f)
    }

    /// The bytes of a sector chain, cut to `size` when given.
    fn chain(&self, start: u32, size: Option<u64>) -> Res<Vec<u8>> {
        let mut out = Vec::new();
        let mut s = start;
        let mut n = 0;
        while s != ENDOFCHAIN && s != FREESECT {
            let at = (s as usize + 1) * self.sector;
            out.extend_from_slice(self.b.get(at..at + self.sector).ok_or("a sector is past the end of the file")?);
            if size.is_some_and(|z| out.len() as u64 >= z) {
                break;
            }
            s = *self.fat.get(s as usize).ok_or("a sector chain leaves the FAT")?;
            n += 1;
            if n > MAX_SECTORS {
                return Err("a sector chain loops".into());
            }
        }
        if let Some(z) = size {
            out.truncate(z as usize);
        }
        Ok(out)
    }

    /// The bytes of a stream.
    pub fn read(&self, e: &Entry) -> Res<Vec<u8>> {
        if e.size == 0 {
            return Ok(Vec::new());
        }
        if e.size >= self.cutoff {
            return self.chain(e.start, Some(e.size));
        }
        let mut out = Vec::new();
        let mut s = e.start;
        let mut n = 0;
        while s != ENDOFCHAIN && s != FREESECT && (out.len() as u64) < e.size {
            let at = s as usize * 64;
            out.extend_from_slice(self.mini_stream.get(at..at + 64).ok_or("a mini sector is past the mini stream")?);
            s = *self.mini_fat.get(s as usize).ok_or("a mini sector chain leaves the mini FAT")?;
            n += 1;
            if n > MAX_SECTORS {
                return Err("a mini sector chain loops".into());
            }
        }
        out.truncate(e.size as usize);
        Ok(out)
    }
}

/// A writer of small compound files for tests: version 3, 512-byte sectors, streams in the mini stream below 4096
/// bytes; every storage's children chained through right siblings.
#[cfg(test)]
pub(crate) mod test_writer {
    /// (path like "/a/b", stream bytes or `None` for a storage), parents before children.
    pub(crate) fn write(items: &[(&str, Option<Vec<u8>>)]) -> Vec<u8> {
        const S: usize = 512;
        // Directory entries: root, then the items.
        struct E {
            name: String,
            kind: u8,
            child: u32,
            right: u32,
            start: u32,
            size: u32,
        }
        let mut ents =
            vec![E { name: "Root Entry".into(), kind: 5, child: u32::MAX, right: u32::MAX, start: 0, size: 0 }];
        let mut paths = vec![String::new()];
        for (path, data) in items {
            let (parent, name) = path.rsplit_once('/').unwrap();
            let p = paths.iter().position(|x| x == parent).unwrap();
            let i = ents.len() as u32;
            ents.push(E {
                name: name.into(),
                kind: if data.is_some() { 2 } else { 1 },
                child: u32::MAX,
                right: u32::MAX,
                start: 0,
                size: data.as_ref().map_or(0, |d| d.len() as u32),
            });
            paths.push(path.to_string());
            // Append to the parent's chain of children.
            if ents[p].child == u32::MAX {
                ents[p].child = i;
            } else {
                let mut k = ents[p].child as usize;
                while ents[k].right != u32::MAX {
                    k = ents[k].right as usize;
                }
                ents[k].right = i;
            }
        }
        // Sectors: [mini stream][mini FAT][big streams][directory][FAT].
        let mut sectors: Vec<Vec<u8>> = Vec::new();
        let mut fat: Vec<u32> = Vec::new();
        let put = |data: &[u8], sectors: &mut Vec<Vec<u8>>, fat: &mut Vec<u32>| -> u32 {
            let first = sectors.len() as u32;
            let n = data.len().div_ceil(S).max(1);
            for k in 0..n {
                let mut s = data.get(k * S..((k + 1) * S).min(data.len())).unwrap_or(&[]).to_vec();
                s.resize(S, 0);
                sectors.push(s);
                fat.push(if k + 1 == n { 0xFFFF_FFFE } else { first + k as u32 + 1 });
            }
            first
        };
        let mut mini = Vec::new();
        let mut mini_fat: Vec<u32> = Vec::new();
        for (i, (_, data)) in items.iter().enumerate() {
            if let Some(d) = data
                && !d.is_empty()
                && d.len() < 4096
            {
                let first = (mini.len() / 64) as u32;
                let n = d.len().div_ceil(64);
                let mut d = d.clone();
                d.resize(n * 64, 0);
                mini.extend(d);
                for k in 0..n {
                    mini_fat.push(if k + 1 == n { 0xFFFF_FFFE } else { first + k as u32 + 1 });
                }
                ents[i + 1].start = first;
            }
        }
        let mini_start = if mini.is_empty() { 0xFFFF_FFFE } else { put(&mini, &mut sectors, &mut fat) };
        ents[0].start = mini_start;
        ents[0].size = mini.len() as u32;
        let mini_fat_bytes: Vec<u8> = mini_fat.iter().flat_map(|v| v.to_le_bytes()).collect();
        let mini_fat_start =
            if mini_fat.is_empty() { 0xFFFF_FFFE } else { put(&mini_fat_bytes, &mut sectors, &mut fat) };
        for (i, (_, data)) in items.iter().enumerate() {
            if let Some(d) = data
                && d.len() >= 4096
            {
                ents[i + 1].start = put(d, &mut sectors, &mut fat);
            }
        }
        let mut dir = Vec::new();
        for e in &ents {
            let mut b = vec![0u8; 128];
            let units: Vec<u16> = e.name.encode_utf16().collect();
            for (k, u) in units.iter().enumerate() {
                b[2 * k..2 * k + 2].copy_from_slice(&u.to_le_bytes());
            }
            b[64..66].copy_from_slice(&((units.len() as u16 + 1) * 2).to_le_bytes());
            b[66] = e.kind;
            b[67] = 1;
            b[68..72].copy_from_slice(&u32::MAX.to_le_bytes());
            b[72..76].copy_from_slice(&e.right.to_le_bytes());
            b[76..80].copy_from_slice(&e.child.to_le_bytes());
            b[116..120].copy_from_slice(&e.start.to_le_bytes());
            b[120..124].copy_from_slice(&e.size.to_le_bytes());
            dir.extend(b);
        }
        let dir_start = put(&dir, &mut sectors, &mut fat);
        // The FAT itself: one sector holds 128 entries.
        let fat_sector = sectors.len() as u32;
        fat.push(0xFFFF_FFFD);
        assert!(fat.len() <= 128, "the test writer holds one FAT sector");
        let mut fat_bytes: Vec<u8> = fat.iter().flat_map(|v| v.to_le_bytes()).collect();
        fat_bytes.resize(S, 0xFF);
        sectors.push(fat_bytes);
        let mut h = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
        h.resize(24, 0);
        h.extend([0x3E, 0, 3, 0, 0xFE, 0xFF, 9, 0, 6, 0]);
        h.resize(44, 0);
        h.extend(1u32.to_le_bytes());
        h.extend(dir_start.to_le_bytes());
        h.extend(0u32.to_le_bytes());
        h.extend(4096u32.to_le_bytes());
        h.extend(mini_fat_start.to_le_bytes());
        h.extend((mini_fat.len().div_ceil(128) as u32).to_le_bytes());
        h.extend(0xFFFF_FFFEu32.to_le_bytes());
        h.extend(0u32.to_le_bytes());
        h.extend(fat_sector.to_le_bytes());
        h.resize(512, 0xFF);
        for s in sectors {
            h.extend(s);
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storages_streams_small_and_large() {
        let big: Vec<u8> = (0..5000u32).map(|i| (i % 251) as u8).collect();
        let f = test_writer::write(&[
            ("/Notebook", None),
            ("/Notebook/Small", Some(b"hello".to_vec())),
            ("/Notebook/Big", Some(big.clone())),
            ("/Top", Some(vec![7; 100])),
        ]);
        let c = Cfb::open(&f).unwrap();
        let paths: Vec<&str> = c.entries.iter().map(|e| e.path.as_str()).collect();
        // The compound file's name order: shorter names first ("Top" before "Notebook", "Big" before "Small").
        assert_eq!(paths, ["/Top", "/Notebook", "/Notebook/Big", "/Notebook/Small"]);
        // One-to-one upper-casing of UTF-16 units: "ß" (no single upper-case form) stays itself, after "Z"; é = É.
        assert_eq!(name_order("\u{df}", "z"), std::cmp::Ordering::Greater);
        assert_eq!(name_order("\u{e9}", "\u{c9}"), std::cmp::Ordering::Equal);
        let get = |p: &str| c.read(c.entries.iter().find(|e| e.path == p).unwrap()).unwrap();
        assert_eq!(get("/Notebook/Small"), b"hello");
        assert_eq!(get("/Notebook/Big"), big);
        assert_eq!(get("/Top"), vec![7; 100]);
        assert!(!looks_like_cfb(b"not a compound file"));
    }
}
