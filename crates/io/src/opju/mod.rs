//! Reader for Origin Unicode projects (`.opju`, Origin 2018 and later). The format is described in
//! `docs/spec/opju-format.md`.
//!
//! An `.opju` file holds the same records as an `.opj` file, packed and in another framing. This module
//! only unpacks them; what the records mean is read by the `.opj` reader ([`crate::opj`]), so a project
//! gives the same workbooks, graphs, matrices, notes and folders whichever of the two formats it was
//! saved in.

mod coding;
pub(crate) use coding::{unpack_lz4, unpack_runs};
mod data;
mod tail;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) mod testutil;
mod windows;

use crate::error::IoError;
use crate::opj::{self, OpjImport, Parts};
use coding::Cursor;
use std::path::Path;

/// What stands in front of the size of the preview pictures.
const PREVIEWS: &[u8] = b"PrvwOPJU";

/// True when the bytes start with the signature of a Unicode project.
pub fn has_signature(bytes: &[u8]) -> bool {
    bytes.starts_with(b"CPYUA")
}

/// Reads an `.opju` file.
pub fn read_opju(path: &Path) -> Result<OpjImport, IoError> {
    let bytes = std::fs::read(path).map_err(|e| IoError::io(path, e))?;
    read_opju_bytes(&bytes, path)
}

/// Reads an `.opju` project that is already in memory; `path` is used in messages.
pub fn read_opju_bytes(bytes: &[u8], path: &Path) -> Result<OpjImport, IoError> {
    let bad = |reason: String| IoError::OpjuFormat { path: path.to_path_buf(), reason };
    if !has_signature(bytes) {
        return Err(bad("it does not start with the Origin signature 'CPYUA'".into()));
    }
    let line_end = bytes
        .iter()
        .take(200)
        .position(|&c| c == b'\n')
        .ok_or_else(|| bad("the signature line is not finished".into()))?;
    let signature = String::from_utf8_lossy(&bytes[..line_end]).trim().to_string();

    let mut c = Cursor::new(bytes, line_end + 1);
    let (version, previews) = header(&mut c).map_err(|e| bad(e.to_string()))?;
    let (sets, values, data_damage) = data::scan(bytes, &mut c);
    let (windows, window_damage) = if data_damage.is_none() { windows::scan(&mut c) } else { (Vec::new(), None) };
    let whole = data_damage.is_none() && window_damage.is_none();
    let tail = if whole { tail::scan(&mut c, windows.len(), previews) } else { opj::tree::Tail::default() };
    let parts = Parts { signature, version, sets, data_damage, windows, window_damage, tail, format: "opju" };
    opj::build(values, parts, &bad, path)
}

/// The blocks in front of the data sets: gives the Origin version and whether the file has preview pictures.
fn header(c: &mut Cursor<'_>) -> opj::frame::FrameResult<(String, bool)> {
    c.name()?;
    if c.take(PREVIEWS.len())? != PREVIEWS {
        return Err(c.damaged());
    }
    let previews = c.take(8)? != [0; 8];
    let version = opj::origin_version(c.classic()?);
    c.empty()?;
    Ok((version, previews))
}
