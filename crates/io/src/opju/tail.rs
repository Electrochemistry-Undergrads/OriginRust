//! What follows the windows of an `.opju` file (`docs/spec/opju-format.md`, section 7): the parameters, the
//! notes, the folder tree and the project attributes with the table of recalculating formulas.
//! The result is what `opj::tree` gives for an `.opj` file.

use super::coding::{Cursor, unpack_lz4, unpack_runs};
use crate::opj::field::{RangeObject, range_objects};
use crate::opj::frame::{FrameError, FrameResult};
use crate::opj::strings::{TextCode, c_bytes};
use crate::opj::tree::{
    Listing, MAX_DEPTH, RANGE_RECORD, RECALC_RECORD, Recalc, TREE_MARKER, Tail, TreeFolder, TreeNote, folder_dates,
    parse_table,
};

/// The note that is Origin's results log.
const RESULTS_LOG: &str = "ResultsLog";
/// The attribute record that holds the table of recalculating formulas.
const ATTRIBUTE_TAG: u32 = 0x1000;
const ATTRIBUTE_HEAD: usize = 28;
/// The size of the times at the start of a folder.
const FOLDER_TIMES: usize = 32;

fn text(bytes: &[u8]) -> String {
    TextCode::Utf8.decode(c_bytes(bytes))
}

/// Reads the tail from where the window list ended. `windows` is the number of windows and `previews`
/// tells whether the file has preview pictures (it then has a table of them behind the folders).
pub(super) fn scan(c: &mut Cursor<'_>, windows: usize, previews: bool) -> Tail {
    let mut tail = Tail::default();
    // Without the marker of the tree this is not a tail we know: say nothing.
    let Ok(notes) = skip_to_tree(c) else { return tail };
    let mut listing = Listing::new(windows, notes.len());
    tail.notes = notes;
    match folder(c, 0, &mut listing) {
        Ok(root) => {
            tail.root = Some(root);
            (tail.recalcs, tail.ranges) = tables(c, previews).unwrap_or_default();
        }
        Err(e) => tail.problem = Some(e.to_string()),
    }
    tail
}

fn skip_to_tree(c: &mut Cursor<'_>) -> FrameResult<Vec<Option<TreeNote>>> {
    c.plain()?;
    loop {
        // a parameter: its name on a line, its value on the next
        let line = c.rest().iter().position(|&b| b == b'\n').ok_or_else(|| c.damaged())?;
        let name = c.take(line + 1)?;
        if name == b"\0\n" {
            break;
        }
        if c.take(9)?[8] != b'\n' {
            return Err(c.damaged());
        }
    }
    c.empty()?;
    let mut notes = Vec::new();
    loop {
        c.plain()?;
        if c.listed_record()?.is_none() {
            break;
        }
        let name = text(c.plain()?);
        let text = note_text(c)?.replace("\r\n", "\n");
        notes.push((name != RESULTS_LOG).then_some(TreeNote { name, text }));
    }
    c.plain()?;
    c.u32()?; // the size of the tree
    if c.byte()? != b'\n' || !c.record()?.starts_with(&TREE_MARKER) {
        return Err(c.damaged());
    }
    Ok(notes)
}

/// The text of a note: a plain block when it is short, otherwise a classic block that holds the size and
/// an LZ4 block.
fn note_text(c: &mut Cursor<'_>) -> FrameResult<String> {
    let mut long = c.clone();
    if let Ok(body) = long.classic()
        && let Some((size, packed)) = body.split_first_chunk::<4>()
        && let Some(all) = unpack_lz4(packed, u32::from_le_bytes(*size) as usize)
    {
        c.at = long.at;
        return Ok(text(&all));
    }
    Ok(text(c.plain()?))
}

/// One folder and everything inside it.
fn folder(c: &mut Cursor<'_>, depth: usize, listing: &mut Listing) -> FrameResult<TreeFolder> {
    if depth > MAX_DEPTH {
        return Err(c.damaged());
    }
    let times = c.record()?;
    if times.len() != FOLDER_TIMES {
        return Err(c.damaged());
    }
    let (created, modified) = folder_dates(&times);
    c.plain()?;
    let mut out = TreeFolder { name: text(c.classic()?), created, modified, ..TreeFolder::default() };
    // properties of the folder: a name and a value each
    for _ in 0..c.count()? {
        c.plain()?;
        c.plain()?;
    }
    for _ in 0..c.count()? {
        let (before, entry, after) = (c.plain()?, c.record()?, c.plain()?);
        if !before.is_empty() || !after.is_empty() || entry.len() != 8 {
            return Err(c.damaged());
        }
        listing.add(&mut out, &entry);
    }
    for _ in 0..c.count()? {
        out.folders.push(folder(c, depth + 1, listing)?);
    }
    Ok(out)
}

/// The tables of recalculating formulas and of the blocks of cells, from the attribute records at the end of the project.
fn tables(c: &mut Cursor<'_>, previews: bool) -> FrameResult<(Vec<Recalc>, Vec<RangeObject>)> {
    c.plain()?;
    c.plain()?;
    if previews {
        // the pictures: how many, a zero, the size of the table, then a position and a size each
        c.take(12)?;
        let size = c.u32()? as usize;
        c.take(size)?;
    }
    let all = unpack_runs(c.plain()?).ok_or(FrameError::Truncated { at: c.at as u64 })?;
    let mut c = Cursor::new(&all, 0);
    let closing = c.u32()? as usize;
    c.take(closing)?;
    let mut out = (Vec::new(), Vec::new());
    while c.rest().len() >= ATTRIBUTE_HEAD {
        let (tag, index, size) = (c.u32()?, c.u32()?, c.u32()? as usize);
        if tag != ATTRIBUTE_TAG {
            break;
        }
        c.take(ATTRIBUTE_HEAD - 12)?;
        let body = c.take(size)?;
        match index {
            RECALC_RECORD => out.0 = parse_table(body),
            RANGE_RECORD => {
                out.1 = range_objects(body);
                break;
            }
            _ => {}
        }
    }
    Ok(out)
}
