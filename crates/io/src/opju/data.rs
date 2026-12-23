//! The data sets of an `.opju` file (`docs/spec/opju-format.md`, section 5): the same header record as in
//! an `.opj` file, then the values in a coded form, then the texts and the mask.

use super::coding::{Cursor, read_predicted, skip_predicted, unpack_lz4, unpack_runs};
use crate::opj::dataset::{DataSetInfo, Decoded, TYPE_MIXED, Values, decode, decode_mask, mixed_column, number};
use crate::opj::frame::{Extent, FrameError, FrameResult};
use crate::opj::strings::TextCode;
use argos_core::column::ColumnData;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Cells the file may ask for beyond what its size can hold: a run of equal cells takes a few bytes
/// however long it is, so the size of the file alone does not limit the rows.
const FREE_CELLS: usize = 50_000_000;
const CELLS_PER_BYTE: usize = 8;

/// Form of the texts in a data block: positions in the text pool of the data set, or the texts.
const POOLED: u8 = 4;
const INLINE: u8 = 5;
/// Kinds of cells in a column of text-or-number cells.
const NUMBER: u8 = 0;
const TEXT: u8 = 1;
const SECTION: u16 = 0xFFFF;
/// What closes the cells of a text-or-number column.
const CLOSE: [u8; 2] = [0xCE, 0xFA];
/// A number that is written whole: how it is written.
const ZERO: u8 = 0x64;
const NO_VALUE: u8 = 0x65;
/// Exponents of the prediction table that the numbers may name; higher bytes start a whole number.
const TABLE_BITS: std::ops::RangeInclusive<u8> = 1..=16;
/// The entry of a data set's storage that holds the texts of its cells.
const POOL_NAME: &[u8] = b"_MSER_STRINGS_PSET";
const POOL_HEAD: usize = 24;
/// The entry of a data set that stands for worksheet cells, and where it names the object with the cells.
const CELLS_NAME: &[u8] = b"_virtual_series";
const CELLS_OBJECT_AT: usize = 16;

/// Stands where the length of the values would be when the file does not state it.
const LENGTH_NOT_KNOWN: u64 = 0x2222_2222_2222_2222;
/// Bytes of an element of a plain numeric data set that this reader knows how to unpack.
const DOUBLE: usize = 8;

/// The coded values of an `.opju` file.
pub(super) struct Coded<'a> {
    bytes: &'a [u8],
    /// Where the text pool of a data set is, by the position of its values.
    pools: HashMap<u64, Extent>,
    /// Cells that may still be unpacked.
    cells: usize,
}

fn extent(outer: &[u8], part: &[u8], at: usize) -> FrameResult<Extent> {
    let len = u32::try_from(part.len()).map_err(|_| FrameError::Truncated { at: at as u64 })?;
    debug_assert!(at + part.len() <= outer.len());
    Ok(Extent { pos: at as u64, len })
}

/// A plain block and where its bytes are.
fn plain_extent(bytes: &[u8], c: &mut Cursor<'_>) -> FrameResult<Extent> {
    let body = c.plain()?;
    let at = if body.is_empty() { c.at } else { c.at - body.len() - 1 };
    extent(bytes, body, at)
}

/// Finds the data sets; the values are stepped over, not unpacked. Stops at the first damaged one and says
/// why in the last result.
pub(super) fn scan<'a>(bytes: &'a [u8], c: &mut Cursor<'a>) -> (Vec<DataSetInfo>, Coded<'a>, Option<String>) {
    let cells = FREE_CELLS.saturating_add(bytes.len().saturating_mul(CELLS_PER_BYTE));
    let mut coded = Coded { bytes, pools: HashMap::new(), cells };
    let mut sets = Vec::new();
    loop {
        match scan_one(bytes, c, &mut coded.pools) {
            Ok(Some(info)) => sets.push(info),
            Ok(None) => return (sets, coded, None),
            Err(e) => {
                let why = format!("data set {}: {e}", sets.len() + 1);
                return (sets, coded, Some(why));
            }
        }
    }
}

fn scan_one(bytes: &[u8], c: &mut Cursor<'_>, pools: &mut HashMap<u64, Extent>) -> FrameResult<Option<DataSetInfo>> {
    let Some(header) = c.listed_record()? else { return Ok(None) };
    // the length of the values, when the file states it
    let about = c.plain()?;
    let stated =
        about.get(8..16).and_then(|b| b.try_into().ok()).map(u64::from_le_bytes).filter(|&n| n != LENGTH_NOT_KNOWN);
    let nothing = Extent { pos: 0, len: 0 };
    let mut info = crate::opj::dataset::parse_header(&header, nothing, nothing);
    let from = c.at;
    match stated {
        Some(n) => {
            c.take(usize::try_from(n).map_err(|_| c.damaged())?)?;
        }
        None => walk(c, &info, &mut Skip)?,
    }
    info.data = extent(bytes, &bytes[from..c.at], from)?;
    let pool = plain_extent(bytes, c)?;
    if pool.len > 0 {
        pools.insert(info.data.pos, pool);
    }
    c.plain()?;
    info.mask = plain_extent(bytes, c)?;
    c.plain()?;
    Ok(Some(info))
}

/// What is done with the cells of a data block while it is read.
trait Sink {
    /// False when the numbers need not be unpacked.
    const NUMBERS: bool;
    fn number(&mut self, bits: u64, times: usize) -> bool;
    /// A text: a position in the pool, or the text itself.
    fn text(&mut self, text: Text<'_>, times: usize) -> bool;
}

#[derive(Clone, Copy)]
enum Text<'a> {
    Pooled(usize),
    Inline(&'a [u8]),
}

struct Skip;

impl Sink for Skip {
    const NUMBERS: bool = false;
    fn number(&mut self, _: u64, _: usize) -> bool {
        true
    }
    fn text(&mut self, _: Text<'_>, _: usize) -> bool {
        true
    }
}

/// Reads a data block to its end.
fn walk<S: Sink>(c: &mut Cursor<'_>, info: &DataSetInfo, sink: &mut S) -> FrameResult<()> {
    let form = c.byte()?;
    if form != POOLED && form != INLINE {
        c.at -= 1;
        return Err(c.damaged());
    }
    let rows = c.number()?;
    if info.type_code & TYPE_MIXED != 0 {
        let mut left = rows;
        while left > 0 {
            let head = c.take(2)?;
            let (kind, count) = match u16::from_le_bytes([head[0], head[1]]) {
                SECTION => {
                    let n = c.number()?;
                    (c.byte()?, n)
                }
                0 => {
                    one_cell(c, NUMBER, form, 1, sink)?;
                    left -= 1;
                    continue;
                }
                1 => {
                    one_cell(c, TEXT, form, 1, sink)?;
                    left -= 1;
                    continue;
                }
                _ => return Err(c.damaged()),
            };
            if kind > TEXT || count == 0 || count > left {
                return Err(c.damaged());
            }
            cells(c, kind, form, count, 1, sink)?;
            left -= count;
        }
        if c.take(2)? != CLOSE {
            return Err(c.damaged());
        }
        return Ok(());
    }
    let low = (info.type_code & 0xFF) as u8;
    if is_fixed_text(low) {
        for _ in 0..rows {
            one_cell(c, TEXT, form, 1, sink)?;
        }
        return Ok(());
    }
    if low >= 0x60 {
        // a built-in function or a virtual matrix: its cells are its description
        c.take(rows.checked_mul(info.cell_size).ok_or_else(|| c.damaged())?)?;
        return Ok(());
    }
    if !info.cell_size.is_multiple_of(DOUBLE) {
        return Err(c.damaged());
    }
    cells(c, NUMBER, form, rows, info.cell_size / DOUBLE, sink)
}

fn is_fixed_text(low: u8) -> bool {
    low & 0xF0 == 0x20
}

/// Reads one cell (of `width` numbers) and gives it to the sink `times` times.
fn one_cell<S: Sink>(c: &mut Cursor<'_>, kind: u8, form: u8, times: usize, sink: &mut S) -> FrameResult<()> {
    let taken = if kind == NUMBER {
        sink.number(whole_number(c)?, times)
    } else if form == POOLED {
        sink.text(Text::Pooled(c.number()?), times)
    } else {
        let n = c.number()?;
        sink.text(Text::Inline(c.take(n)?), times)
    };
    if taken { Ok(()) } else { Err(c.damaged()) }
}

/// Reads `count` cells of one kind, stored as runs of equal cells and runs of different cells. A numeric
/// cell has `width` numbers (2 for a complex number).
fn cells<S: Sink>(c: &mut Cursor<'_>, kind: u8, form: u8, count: usize, width: usize, sink: &mut S) -> FrameResult<()> {
    let mut left = count;
    while left > 0 {
        let code = c.number()?;
        let same = code % 2 == 0;
        let n = code.div_ceil(2);
        if n == 0 || n > left {
            return Err(c.damaged());
        }
        left -= n;
        if kind == TEXT {
            if same {
                one_cell(c, kind, form, n, sink)?;
            } else {
                for _ in 0..n {
                    one_cell(c, kind, form, 1, sink)?;
                }
            }
        } else if same || c.peek().is_none_or(|b| !TABLE_BITS.contains(&b)) {
            if !same && n > 1 {
                return Err(c.damaged());
            }
            if width == 1 {
                one_cell(c, kind, form, n, sink)?;
            } else {
                let parts = (0..width).map(|_| whole_number(c)).collect::<FrameResult<Vec<u64>>>()?;
                for _ in 0..if S::NUMBERS { n } else { 0 } {
                    if !parts.iter().all(|&p| sink.number(p, 1)) {
                        return Err(c.damaged());
                    }
                }
            }
        } else {
            let bits = c.byte()?;
            let n = n.checked_mul(width).ok_or_else(|| c.damaged())?;
            if S::NUMBERS {
                let mut taken = true;
                read_predicted(c, n, bits, &mut |v| taken = taken && sink.number(v, 1))?;
                if !taken {
                    return Err(c.damaged());
                }
            } else {
                skip_predicted(c, n)?;
            }
        }
    }
    Ok(())
}

/// A number written on its own: "no value", zero, or its highest 1 to 8 bytes (the others are zero).
fn whole_number(c: &mut Cursor<'_>) -> FrameResult<u64> {
    match c.byte()? {
        NO_VALUE => Ok(crate::opj::dataset::MISSING.to_bits()),
        ZERO => Ok(0),
        code => {
            let n = usize::from(code) / 9;
            if code % 9 != 8 || !(1..=8).contains(&n) {
                c.at -= 1;
                return Err(c.damaged());
            }
            let mut b = [0u8; 8];
            b[8 - n..].copy_from_slice(c.take(n)?);
            Ok(u64::from_le_bytes(b))
        }
    }
}

/// The cells of a column of text-or-number cells, or of a text column.
struct Column<'p> {
    numbers: Vec<f64>,
    texts: BTreeMap<usize, String>,
    pool: &'p [u8],
    /// A text whose place in the pool is not there.
    lost: usize,
    cells: &'p mut usize,
}

impl Column<'_> {
    /// Takes `times` cells from what the file may still ask for.
    fn room(&mut self, times: usize) -> bool {
        match self.cells.checked_sub(times) {
            Some(left) => {
                *self.cells = left;
                true
            }
            None => false,
        }
    }
}

impl Sink for Column<'_> {
    const NUMBERS: bool = true;

    fn number(&mut self, bits: u64, times: usize) -> bool {
        if !self.room(times) {
            return false;
        }
        self.numbers.resize(self.numbers.len() + times, number(f64::from_bits(bits)));
        true
    }

    fn text(&mut self, text: Text<'_>, times: usize) -> bool {
        if !self.room(times) {
            return false;
        }
        let bytes = match text {
            Text::Inline(b) => b,
            // 0 is the empty text; the others are places in the pool, counted from 1
            Text::Pooled(0) => &[],
            Text::Pooled(at) => match self.pool.get(at - 1..) {
                Some(b) => b,
                None => {
                    self.lost += times;
                    &[]
                }
            },
        };
        let text = TextCode::Utf8.decode(crate::opj::strings::c_bytes(bytes));
        let from = self.numbers.len();
        self.numbers.resize(from + times, f64::NAN);
        self.texts.extend((from..from + times).map(|row| (row, text.clone())));
        true
    }
}

/// The elements of a plain numeric data set as the bytes an `.opj` file holds.
struct Elements<'p> {
    bytes: Vec<u8>,
    cells: &'p mut usize,
}

impl Sink for Elements<'_> {
    const NUMBERS: bool = true;

    fn number(&mut self, bits: u64, times: usize) -> bool {
        let Some(left) = self.cells.checked_sub(times) else { return false };
        *self.cells = left;
        for _ in 0..times {
            self.bytes.extend_from_slice(&bits.to_le_bytes());
        }
        true
    }

    fn text(&mut self, _: Text<'_>, _: usize) -> bool {
        false
    }
}

/// The texts of a data set: NUL-terminated, one after the other.
fn text_pool(storage: &[u8]) -> Option<Vec<u8>> {
    Some(entry(storage, POOL_NAME)?.get(POOL_HEAD..)?.to_vec())
}

/// An entry of the storage behind the values: its name, two type bytes, the size of what follows
/// the next byte: the unpacked size and an LZ4 block.
fn entry(storage: &[u8], name: &[u8]) -> Option<Vec<u8>> {
    let at = storage.windows(name.len()).position(|w| w == name)? + name.len();
    let mut c = Cursor::new(storage, at);
    c.take(2).ok()?;
    let size = c.number().ok()?;
    c.byte().ok()?;
    let mut c = Cursor::new(c.take(size).ok()?, 0);
    let unpacked = c.u32().ok()? as usize;
    let packed = c.rest();
    if packed.len() == unpacked { Some(packed.to_vec()) } else { unpack_lz4(packed, unpacked) }
}

impl Coded<'_> {
    fn part(&self, e: Extent) -> &[u8] {
        let at = e.pos as usize;
        self.bytes.get(at..at + e.len as usize).unwrap_or(&[])
    }
}

impl Values for Coded<'_> {
    fn cells_object(&self, set: &DataSetInfo) -> Option<(u32, [String; 3])> {
        let all = entry(self.part(*self.pools.get(&set.data.pos)?), CELLS_NAME)?;
        let mut c = Cursor::new(&all, CELLS_OBJECT_AT);
        let id = c.u32().ok()?;
        c.u32().ok()?;
        let mut title = || {
            let len = c.u32().ok()? as usize;
            Some(String::from_utf8_lossy(c.take(len).ok()?).trim_end_matches('\0').to_string())
        };
        Some((id, std::array::from_fn(|_| title().unwrap_or_default())))
    }

    fn values(&mut self, set: &DataSetInfo) -> Result<Result<Decoded, String>, FrameError> {
        let low = (set.type_code & 0xFF) as u8;
        let mixed = set.type_code & TYPE_MIXED != 0;
        let mut c = Cursor::new(self.bytes, set.data.pos as usize);
        let end = c.at + set.data.len as usize;
        let damaged = |_| "values that could not be unpacked".to_string();
        if mixed || is_fixed_text(low) {
            let pool = self.pools.get(&set.data.pos).and_then(|e| text_pool(self.part(*e))).unwrap_or_default();
            let mut column =
                Column { numbers: Vec::new(), texts: BTreeMap::new(), pool: &pool, lost: 0, cells: &mut self.cells };
            if let Err(why) = walk(&mut c, set, &mut column).map_err(damaged) {
                return Ok(Err(why));
            }
            if c.at != end || column.lost > 0 {
                return Ok(Err(damaged(c.damaged())));
            }
            let Column { numbers, texts, .. } = column;
            let data = if mixed {
                mixed_column(numbers, texts)
            } else {
                let mut all = vec![String::new(); numbers.len()];
                for (row, t) in texts {
                    all[row] = t;
                }
                ColumnData::text(all)
            };
            return Ok(Ok(Decoded { data, stray_bytes: 0 }));
        }
        if low >= 0x60 || !set.cell_size.is_multiple_of(DOUBLE) {
            // not numbers: the same words as for an `.opj` file
            return Ok(
                decode(set, &[]).and_then(|_| Err(format!("numbers of {} bytes in an .opju file", set.cell_size)))
            );
        }
        let mut elements = Elements { bytes: Vec::new(), cells: &mut self.cells };
        if let Err(why) = walk(&mut c, set, &mut elements).map_err(damaged) {
            return Ok(Err(why));
        }
        if c.at != end {
            return Ok(Err(damaged(c.damaged())));
        }
        Ok(decode(set, &elements.bytes))
    }

    fn masked(&mut self, set: &DataSetInfo) -> Result<BTreeSet<usize>, FrameError> {
        let block = self.part(set.mask);
        Ok(unpack_runs(block).map(|b| decode_mask(&b)).unwrap_or_default())
    }
}
