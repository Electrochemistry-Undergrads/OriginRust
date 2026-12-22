//! The codings of an `.opju` file (`docs/spec/opju-format.md`, sections 2 and 4): the byte cursor with the
//! variable-length numbers and the blocks, the run-length coding of the records, LZ4 blocks, and the
//! predictive coding of runs of doubles. Every length is checked before anything is read or
//! allocated, and nothing here panics on damaged bytes.

use crate::opj::frame::{FrameError, FrameResult};

/// No block of the file (a record, a note, a storage) unpacks to more than this.
const MAX_UNPACKED: usize = 1 << 28;
/// The empty block that ends a list, written as in an `.opj` file: a size of 0 and a newline.
pub(super) const EMPTY: [u8; 5] = [0, 0, 0, 0, b'\n'];
/// Ways of storing a block, given by its first byte.
const RUN_LENGTH: u8 = 0x80;
const LZ4: u8 = 0x81;
/// A block below this size is never LZ4: the byte 0x81 is then the low half of a plain size.
const LZ4_MIN: usize = 16;

/// A position in the bytes of the file.
#[derive(Clone)]
pub(super) struct Cursor<'a> {
    bytes: &'a [u8],
    pub at: usize,
}

impl<'a> Cursor<'a> {
    pub fn new(bytes: &'a [u8], at: usize) -> Self {
        Cursor { bytes, at }
    }

    pub fn damaged(&self) -> FrameError {
        FrameError::BadDelimiter { at: self.at as u64 }
    }

    pub fn rest(&self) -> &'a [u8] {
        self.bytes.get(self.at..).unwrap_or(&[])
    }

    pub fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    pub fn take(&mut self, n: usize) -> FrameResult<&'a [u8]> {
        let part = self
            .at
            .checked_add(n)
            .and_then(|end| self.bytes.get(self.at..end))
            .ok_or(FrameError::Truncated { at: self.at as u64 })?;
        self.at += n;
        Ok(part)
    }

    pub fn byte(&mut self) -> FrameResult<u8> {
        Ok(self.take(1)?[0])
    }

    pub fn u32(&mut self) -> FrameResult<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// A number of variable length: seven bits a byte, the low bits first, the high bit set on every byte
    /// but the last.
    pub fn number(&mut self) -> FrameResult<usize> {
        let mut v = 0u64;
        for shift in (0..=56).step_by(7) {
            let b = self.byte()?;
            v |= u64::from(b & 0x7F) << shift;
            if b & 0x80 == 0 {
                return usize::try_from(v).map_err(|_| self.damaged());
            }
        }
        Err(self.damaged())
    }

    /// A count that is stored doubled.
    pub fn count(&mut self) -> FrameResult<usize> {
        let n = self.number()?;
        if n % 2 == 0 { Ok(n / 2) } else { Err(self.damaged()) }
    }

    fn newline(&mut self) -> FrameResult<()> {
        if self.peek() != Some(b'\n') {
            return Err(self.damaged());
        }
        self.at += 1;
        Ok(())
    }

    /// A block stored as it is: a size, the bytes and a newline; an empty one is only its size.
    pub fn plain(&mut self) -> FrameResult<&'a [u8]> {
        let n = self.number()?;
        if n == 0 {
            return Ok(&[]);
        }
        let body = self.take(n)?;
        self.newline()?;
        Ok(body)
    }

    /// The name of a layer: a plain block whose newline is there even when it is empty.
    pub fn name(&mut self) -> FrameResult<&'a [u8]> {
        let n = self.number()?;
        let body = self.take(n)?;
        self.newline()?;
        Ok(body)
    }

    /// A block framed as in an `.opj` file: a 4-byte size, a newline, the bytes and a newline.
    pub fn classic(&mut self) -> FrameResult<&'a [u8]> {
        let n = self.u32()? as usize;
        self.newline()?;
        if n == 0 {
            return Ok(&[]);
        }
        let body = self.take(n)?;
        self.newline()?;
        Ok(body)
    }

    /// A record: run-length coded, or a single zero byte when it is empty.
    pub fn record(&mut self) -> FrameResult<Vec<u8>> {
        match self.peek() {
            Some(0) => {
                self.at += 1;
                Ok(Vec::new())
            }
            Some(RUN_LENGTH) => {
                self.at += 1;
                let n = self.number()?;
                let body = self.take(n)?;
                unpack_runs(body).ok_or_else(|| self.damaged())
            }
            _ => Err(self.damaged()),
        }
    }

    /// The next record of a list; `None` at the end of the list, which is an empty record and an empty
    /// block.
    pub fn listed_record(&mut self) -> FrameResult<Option<Vec<u8>>> {
        let record = self.record()?;
        if !record.is_empty() {
            return Ok(Some(record));
        }
        self.empty()?;
        Ok(None)
    }

    /// The empty block that ends a list.
    pub fn empty(&mut self) -> FrameResult<()> {
        if !self.rest().starts_with(&EMPTY) {
            return Err(self.damaged());
        }
        self.at += EMPTY.len();
        Ok(())
    }

    /// The first data block of an annotation: a run-length coded record, or a zero byte and a classic
    /// block (texts such as a column formula).
    pub fn first_block(&mut self) -> FrameResult<Vec<u8>> {
        let record = self.record()?;
        if record.is_empty() { Ok(self.classic()?.to_vec()) } else { Ok(record) }
    }

    /// The second data block of an annotation: an empty classic block, an LZ4 block or a plain block.
    pub fn second_block(&mut self) -> FrameResult<Vec<u8>> {
        if self.rest().starts_with(&EMPTY) {
            self.at += EMPTY.len();
            return Ok(Vec::new());
        }
        if self.peek() == Some(LZ4) {
            let mut c = Cursor::new(self.bytes, self.at + 1);
            if let Ok(size) = c.number()
                && size >= LZ4_MIN
                && let Ok(packed) = c.number()
                && let Ok(body) = c.take(packed)
                && let Some(block) = if packed == size { Some(body.to_vec()) } else { unpack_lz4(body, size) }
            {
                self.at = c.at;
                return Ok(block);
            }
        }
        Ok(self.plain()?.to_vec())
    }

    /// A plain block whose bytes are run-length coded.
    pub fn runs(&mut self) -> FrameResult<Vec<u8>> {
        let body = self.plain()?;
        unpack_runs(body).ok_or_else(|| self.damaged())
    }
}

/// Undoes the run-length coding. A byte `b` below 0x80 is followed by `b` bytes that stand for
/// themselves; `0x80 | n` stands for n + 3 zeros and `0xC0 | n` for n + 3 copies of the next byte.
pub(crate) fn unpack_runs(b: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(b.len().min(1 << 16));
    let mut at = 0;
    while let Some(&code) = b.get(at) {
        at += 1;
        if code < 0x80 {
            let n = usize::from(code);
            out.extend_from_slice(b.get(at..at + n)?);
            at += n;
        } else {
            let n = usize::from(code & 0x3F) + 3;
            let value = if code & 0x40 == 0 {
                0
            } else {
                at += 1;
                *b.get(at - 1)?
            };
            out.resize(out.len() + n, value);
        }
        if out.len() > MAX_UNPACKED {
            return None;
        }
    }
    Some(out)
}

/// Unpacks a raw LZ4 block that holds exactly `size` bytes.
pub(crate) fn unpack_lz4(b: &[u8], size: usize) -> Option<Vec<u8>> {
    // one byte of a block stands for at most 255 bytes
    if size > MAX_UNPACKED || size > b.len().saturating_mul(255) {
        return None;
    }
    let mut out: Vec<u8> = Vec::with_capacity(size);
    let mut at = 0;
    let length = |at: &mut usize, low: u8| -> Option<usize> {
        let mut n = usize::from(low);
        if low == 15 {
            loop {
                let more = *b.get(*at)?;
                *at += 1;
                n += usize::from(more);
                if more != 255 {
                    break;
                }
            }
        }
        Some(n)
    };
    while let Some(&token) = b.get(at) {
        at += 1;
        let literals = length(&mut at, token >> 4)?;
        out.extend_from_slice(b.get(at..at.checked_add(literals)?)?);
        at += literals;
        if at == b.len() {
            break;
        }
        let distance = usize::from(u16::from_le_bytes([*b.get(at)?, *b.get(at + 1)?]));
        at += 2;
        let copies = length(&mut at, token & 15)? + 4;
        let from = out.len().checked_sub(distance).filter(|_| distance > 0)?;
        if out.len() + copies > size {
            return None;
        }
        for k in 0..copies {
            out.push(out[from + k]);
        }
    }
    (out.len() == size).then_some(out)
}

/// Bits of a prediction code: the predictor (set: from the differences) and how many bytes of the
/// difference to the prediction follow (0 to 3, then 5 to 8).
const BY_DIFFERENCE: u8 = 8;

fn stored_bytes(code: u8) -> usize {
    let n = usize::from(code & 7);
    n + usize::from(n >= 4)
}

/// Steps over `count` predicted doubles.
pub(super) fn skip_predicted(c: &mut Cursor<'_>, count: usize) -> FrameResult<()> {
    let mut left = count;
    while left > 0 {
        let tag = c.byte()?;
        let mut n = stored_bytes(tag & 15);
        if left > 1 {
            n += stored_bytes(tag >> 4);
        }
        c.take(n)?;
        left = left.saturating_sub(2);
    }
    Ok(())
}

/// Reads `count` doubles, each stored as its difference (exclusive or) to one of two predictions: what
/// followed the last time the values before were the same (`FCM`), or the same for the steps
/// between the values (`DFCM`). Two values share a byte with their codes, the first in its low
/// half. The tables have `1 << table_bits` entries.
pub(super) fn read_predicted(
    c: &mut Cursor<'_>,
    count: usize,
    table_bits: u8,
    each: &mut dyn FnMut(u64),
) -> FrameResult<()> {
    if table_bits > 20 {
        return Err(c.damaged());
    }
    let mask = (1usize << table_bits) - 1;
    let (mut values, mut steps) = (vec![0u64; mask + 1], vec![0u64; mask + 1]);
    let (mut at_value, mut at_step, mut last) = (0usize, 0usize, 0u64);
    let mut left = count;
    while left > 0 {
        let tag = c.byte()?;
        for code in [tag & 15, tag >> 4] {
            if left == 0 {
                break;
            }
            left -= 1;
            let mut difference = [0u8; 8];
            let n = stored_bytes(code);
            difference[..n].copy_from_slice(c.take(n)?);
            let predicted =
                if code & BY_DIFFERENCE != 0 { steps[at_step].wrapping_add(last) } else { values[at_value] };
            let value = predicted ^ u64::from_le_bytes(difference);
            values[at_value] = value;
            at_value = ((at_value << 6) ^ (value >> 48) as usize) & mask;
            let step = value.wrapping_sub(last);
            steps[at_step] = step;
            at_step = ((at_step << 2) ^ (step >> 40) as usize) & mask;
            last = value;
            each(value);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_have_their_low_bits_first() {
        let mut c = Cursor::new(&[0x05, 0x80, 0x01, 0xE2, 0x02, 0x80], 0);
        assert_eq!((c.number().unwrap(), c.number().unwrap(), c.number().unwrap()), (5, 128, 354));
        assert!(matches!(c.number(), Err(FrameError::Truncated { .. })));
        assert!(Cursor::new(&[0xFF; 12], 0).number().is_err());
        assert_eq!(Cursor::new(&[4], 0).count().unwrap(), 2);
        assert!(Cursor::new(&[5], 0).count().is_err());
    }

    #[test]
    fn runs_stand_for_zeros_and_repeated_bytes() {
        assert_eq!(unpack_runs(&[2, 7, 8, 0x81, 0xC0, 0x11, 1, 9]).unwrap(), [7, 8, 0, 0, 0, 0, 0x11, 0x11, 0x11, 9]);
        assert_eq!(unpack_runs(&[]).unwrap(), Vec::<u8>::new());
        assert_eq!(unpack_runs(&[3, 1]), None);
        assert_eq!(unpack_runs(&[0xC0]), None);
    }

    #[test]
    fn lz4_blocks_unpack_to_the_stated_size_or_not_at_all() {
        // "abcd", then 8 more bytes from 4 back, then "xyzzy"
        let b = [0x44, b'a', b'b', b'c', b'd', 4, 0, 0x50, b'x', b'y', b'z', b'z', b'y'];
        assert_eq!(unpack_lz4(&b, 17).unwrap(), b"abcdabcdabcdxyzzy");
        assert_eq!(unpack_lz4(&b, 16), None);
        assert_eq!(unpack_lz4(&b[..6], 12), None);
        assert_eq!(unpack_lz4(&[0x04, 1, 0], 8), None, "a copy from before the start");
        assert_eq!(unpack_lz4(&b, usize::MAX), None);
    }

    #[test]
    fn blocks_are_told_apart_by_their_first_byte() {
        let mut c = Cursor::new(b"\x03abc\n\x00\x80\x03\x02hi\x00\x00\x00\x00\x00\n", 0);
        assert_eq!(c.plain().unwrap(), b"abc");
        assert_eq!(c.plain().unwrap(), b"");
        assert_eq!(c.record().unwrap(), b"hi");
        assert_eq!(c.listed_record().unwrap(), None);
        // the second block of an annotation
        assert_eq!(Cursor::new(b"\x00\x00\x00\x00\nrest", 0).second_block().unwrap(), b"");
        assert_eq!(Cursor::new(b"\x02a\x00\n", 0).second_block().unwrap(), b"a\0");
        let mut stored = vec![0x81, 16, 16];
        stored.extend(1..=16u8);
        assert_eq!(Cursor::new(&stored, 0).second_block().unwrap(), (1..=16u8).collect::<Vec<_>>());
        // a plain text of 129 bytes starts with the byte of an LZ4 block
        let mut plain = vec![0x81, 0x01];
        plain.extend([b'x'; 129]);
        plain.push(b'\n');
        assert_eq!(Cursor::new(&plain, 0).second_block().unwrap(), [b'x'; 129]);
        // damage
        assert!(Cursor::new(b"\x03abcX", 0).plain().is_err());
        assert!(Cursor::new(b"\x07abc", 0).plain().is_err());
        assert!(Cursor::new(b"\x07abc", 0).record().is_err());
    }

    #[test]
    fn predicted_doubles_are_read_and_stepped_over_alike() {
        // 1.0 stored whole (8 bytes), then twice the same value by the difference predictor:
        // the step from 0 to 1.0 is not repeated, so the third needs its bytes again
        let one = 1.0f64.to_bits().to_le_bytes();
        let mut b = vec![0x07];
        b.extend(one);
        b.push(0x00);
        let mut seen = Vec::new();
        let mut c = Cursor::new(&b, 0);
        read_predicted(&mut c, 2, 12, &mut |v| seen.push(v)).unwrap();
        assert_eq!(seen[0], 1.0f64.to_bits());
        assert_eq!(c.at, 9);
        let mut s = Cursor::new(&b, 0);
        skip_predicted(&mut s, 2).unwrap();
        assert_eq!(s.at, 9);
        assert!(read_predicted(&mut Cursor::new(&b[..4], 0), 1, 12, &mut |_| ()).is_err());
        assert!(read_predicted(&mut Cursor::new(&b, 0), 1, 63, &mut |_| ()).is_err());
    }
}
