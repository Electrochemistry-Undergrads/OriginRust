//! The windows of an `.opju` file (`docs/spec/opju-format.md`, section 6): the records of an `.opj` file in
//! the same order, with the names, texts and storages taken out of the records into blocks of their
//! own. The result is what `opj::window` gives for an `.opj` file.

use super::coding::Cursor;
use crate::opj::frame::FrameResult;
use crate::opj::strings::{TextCode, c_bytes, field_text};
use crate::opj::window::{
    KEEP_LIMIT, WIN_NAME_AT, WIN_NAME_WIDTH, WinAnnotation, WinColumn, WinLayer, Window, label_parts, parse_column,
};

/// Lists of records behind the columns of a layer: one that only some graphs use, then the X, Y and Z
/// axis blocks.
const AXES: usize = 3;

/// Reads the windows up to the end of their list. A damaged window ends the scan; the windows before it
/// are kept and the reason is returned.
pub(super) fn scan(c: &mut Cursor<'_>) -> (Vec<Window>, Option<String>) {
    let mut windows = Vec::new();
    loop {
        match window(c) {
            Ok(Some(w)) => windows.push(w),
            Ok(None) => return (windows, None),
            Err(e) => {
                let why = format!("window {}: {e}", windows.len() + 1);
                return (windows, Some(why));
            }
        }
    }
}

fn text(bytes: &[u8]) -> String {
    TextCode::Utf8.decode(c_bytes(bytes))
}

fn window(c: &mut Cursor<'_>) -> FrameResult<Option<Window>> {
    c.plain()?; // the preview picture
    let Some(header) = c.listed_record()? else { return Ok(None) };
    let (long_name, comments) = label_parts(&text(c.plain()?));
    c.plain()?; // storage
    c.plain()?; // settings of newer versions
    let mut layers = Vec::new();
    while let Some(header) = c.listed_record()? {
        layers.push(layer(c, header)?);
    }
    let name = field_text(&header, WIN_NAME_AT, WIN_NAME_WIDTH);
    Ok(Some(Window { name, label: long_name, comments, layers, header }))
}

fn layer(c: &mut Cursor<'_>, header: Vec<u8>) -> FrameResult<WinLayer> {
    let name = text(c.name()?);
    c.plain()?;
    let storage = kept(c.plain()?);
    let mut annotations = Vec::new();
    while let Some(header) = c.listed_record()? {
        annotations.push(annotation(c, header)?);
    }
    let mut columns = Vec::new();
    while let Some(record) = c.listed_record()? {
        let storage = kept(c.plain()?);
        let note = c.runs()?;
        c.plain()?;
        columns.push(WinColumn { storage, ..parse_column(&record, note, TextCode::Utf8) });
    }
    while c.listed_record()?.is_some() {}
    let mut axes = Vec::new();
    for _ in 0..AXES {
        let mut group = Vec::new();
        while let Some(block) = c.listed_record()? {
            group.push(block);
        }
        axes.push(group);
    }
    let note = c.plain()?;
    let note = kept(&super::coding::unpack_runs(note).unwrap_or_else(|| note.to_vec()));
    Ok(WinLayer { name, header, storage, note, annotations, columns, axes })
}

/// A storage as far as graphs are read from it: like in an `.opj` file, large blocks are not kept.
fn kept(b: &[u8]) -> Vec<u8> {
    if b.len() > KEEP_LIMIT as usize { Vec::new() } else { b.to_vec() }
}

fn annotation(c: &mut Cursor<'_>, header: Vec<u8>) -> FrameResult<WinAnnotation> {
    // as in an `.opj` file, large blocks (storages) are not kept
    let keep = |b: Vec<u8>| if b.len() > KEEP_LIMIT as usize { Vec::new() } else { b };
    c.plain()?; // storage
    let block1 = keep(c.first_block()?);
    let block2 = keep(c.second_block()?);
    let block3 = c.plain()?;
    let block3 = keep(super::coding::unpack_runs(block3).unwrap_or_else(|| block3.to_vec()));
    c.plain()?; // storage
    c.plain()?;
    Ok(WinAnnotation { header, block1, block2, block3, code: TextCode::Utf8 })
}
