//! The decompression of compressed SAS rows (T669): RLE (marked `SASYZCRL` in the column text) and RDC (`SASYZCR2`).
//! Each takes the packed bytes of one row and the row length `n`, and gives exactly `n` bytes or `None` for damaged
//! input. Every step reads input or stops, so the loops end; a run that would pass `n` or a back reference before the
//! start is `None`, as is input that ends early.

/// `Some` when `count` more bytes after `len` fit in the row of `n` bytes, else `None`.
fn room(len: usize, count: usize, n: usize) -> Option<()> {
    (len.checked_add(count)? <= n).then_some(())
}

/// The byte at `i` of `b` (the input position moves on by the caller).
fn byte(b: &[u8], i: usize) -> Option<u8> {
    b.get(i).copied()
}

/// Decompresses an RLE row (SAS's "SASYZCRL"): a control byte whose high nibble is the command and low nibble
/// a count or part of one.
pub(super) fn rle(b: &[u8], n: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(n.min(1 << 16));
    let mut i = 0;
    while i < b.len() {
        let (cmd, low) = (b[i] >> 4, usize::from(b[i] & 15));
        i += 1;
        match cmd {
            // Commands with a count byte after the control byte.
            0 | 1 | 4 | 5 | 6 | 7 => {
                let next = usize::from(byte(b, i)?);
                i += 1;
                match cmd {
                    // Literal bytes.
                    0 | 1 => {
                        let count = next + 64 + low * 256 + if cmd == 1 { 4096 } else { 0 };
                        room(out.len(), count, n)?;
                        out.extend_from_slice(b.get(i..i.checked_add(count)?)?);
                        i += count;
                    }
                    // A byte repeated: the byte follows the count.
                    4 => {
                        let v = byte(b, i)?;
                        i += 1;
                        let count = next + 18 + low * 256;
                        room(out.len(), count, n)?;
                        out.resize(out.len() + count, v);
                    }
                    // A run of '@', space or zero.
                    _ => {
                        let count = next + 17 + low * 256;
                        room(out.len(), count, n)?;
                        out.resize(out.len() + count, [b'@', b' ', 0][usize::from(cmd - 5)]);
                    }
                }
            }
            // Literal bytes with the count in the low nibble.
            2 | 8..=11 => {
                let count = if cmd == 2 { low + 96 } else { low + 1 + 16 * usize::from(cmd - 8) };
                room(out.len(), count, n)?;
                out.extend_from_slice(b.get(i..i.checked_add(count)?)?);
                i += count;
            }
            // A byte repeated low + 3 times, the byte after the control byte.
            12 => {
                let v = byte(b, i)?;
                i += 1;
                room(out.len(), low + 3, n)?;
                out.resize(out.len() + low + 3, v);
            }
            // A run of '@', space or zero, low + 2 times.
            13..=15 => {
                room(out.len(), low + 2, n)?;
                out.resize(out.len() + low + 2, [b'@', b' ', 0][usize::from(cmd - 13)]);
            }
            _ => return None,
        }
    }
    (out.len() == n).then_some(out)
}

/// Decompresses an RDC row (SAS's "SASYZCR2"): 16-bit big-endian control words, read from the top bit down, whose
/// bit 0 is a literal byte and 1 a back reference or a run. Input left over after the row is full is an error (T669).
pub(super) fn rdc(b: &[u8], n: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(n.min(1 << 16));
    let mut i = 0;
    let mut ctrl = 0u16;
    // 16 means that the next control word is due.
    let mut used = 16;
    while out.len() < n {
        if used == 16 {
            let w = b.get(i..i + 2)?;
            ctrl = u16::from_be_bytes([w[0], w[1]]);
            i += 2;
            used = 0;
        }
        let bit = (ctrl >> (15 - used)) & 1;
        used += 1;
        if bit == 0 {
            room(out.len(), 1, n)?;
            out.push(byte(b, i)?);
            i += 1;
            continue;
        }
        let c = byte(b, i)?;
        i += 1;
        let (cmd, low) = (usize::from(c >> 4), usize::from(c & 15));
        if cmd == 0 {
            // A byte repeated low + 3 times, the byte after the command.
            let v = byte(b, i)?;
            i += 1;
            room(out.len(), low + 3, n)?;
            out.resize(out.len() + low + 3, v);
            continue;
        }
        // The byte after the command gives the high bits of the count or offset: low + high * 16 + 19 for a run
        // (command 1), low + 3 + high * 16 for a back reference (2 and 3 to 15).
        let high = usize::from(byte(b, i)?);
        i += 1;
        if cmd == 1 {
            // A byte repeated that many times, the byte after the high bits.
            let count = low + high * 16 + 19;
            let v = byte(b, i)?;
            i += 1;
            room(out.len(), count, n)?;
            out.resize(out.len() + count, v);
            continue;
        }
        // A copy from `back` bytes before the end: command 2 gives its length as the byte after the high bits, plus
        // 16; commands 3 to 15 give the length as the command.
        let back = low + 3 + high * 16;
        let len = if cmd == 2 {
            let l = usize::from(byte(b, i)?) + 16;
            i += 1;
            l
        } else {
            cmd
        };
        if back > out.len() {
            return None;
        }
        room(out.len(), len, n)?;
        // Byte by byte: the copy may overlap what it writes.
        for _ in 0..len {
            out.push(out[out.len() - back]);
        }
    }
    // The row is full: the input must be used up too, or the row is damaged (a stream of more than one row).
    (out.len() == n && i == b.len()).then_some(out)
}
