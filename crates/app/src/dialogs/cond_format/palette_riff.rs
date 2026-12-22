//! Simple RGB PAL, IBM/Microsoft Multimedia Programming Interface and Data Specifications 1.0:
//! <https://mmsp.ece.mcgill.ca/Documents/AudioFormats/WAVE/Docs/riffmci.pdf>, pages 3-18–3-19.
use argos_core::color::Color;

pub(super) fn parse(bytes: &[u8]) -> Result<Vec<Color>, String> {
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"PAL " {
        return Err("Choose a Microsoft RIFF PAL palette with a PAL form header.".into());
    }
    let declared = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    if declared.checked_add(8) != Some(bytes.len()) {
        return Err("Microsoft PAL file size does not match its RIFF header.".into());
    }
    let mut remaining = &bytes[12..];
    let mut colors = None;
    while !remaining.is_empty() {
        if remaining.len() < 8 {
            return Err("Microsoft PAL has an incomplete chunk header.".into());
        }
        let length = u32::from_le_bytes(remaining[4..8].try_into().unwrap()) as usize;
        let end = length.checked_add(8).ok_or("Microsoft PAL chunk length is invalid.")?;
        let padded = end.checked_add(length % 2).ok_or("Microsoft PAL chunk length is invalid.")?;
        let chunk = remaining.get(8..end).ok_or("Microsoft PAL chunk is truncated.")?;
        match &remaining[..4] {
            b"data" => {
                if colors.is_some() {
                    return Err("Microsoft PAL must contain exactly one RGB data chunk.".into());
                }
                colors = Some(rgb(chunk)?);
            }
            b"plth" | b"yuvp" | b"xyzp" => {
                return Err("Extended Microsoft palettes are not supported; choose a simple RGB PAL.".into());
            }
            _ => {}
        }
        remaining = remaining.get(padded..).ok_or("Microsoft PAL chunk padding is missing.")?;
    }
    colors.ok_or_else(|| "Microsoft PAL must contain exactly one RGB data chunk.".into())
}

fn rgb(bytes: &[u8]) -> Result<Vec<Color>, String> {
    if bytes.len() < 4 || bytes[..2] != [0, 3] {
        return Err("Microsoft PAL data must use LOGPALETTE version 0x0300.".into());
    }
    let count = usize::from(u16::from_le_bytes([bytes[2], bytes[3]]));
    if !(1..=256).contains(&count) || bytes.len() != 4 + count * 4 {
        return Err("Microsoft PAL data must contain its declared 1 to 256 RGB entries.".into());
    }
    // GDI Reserved/NoCollapse flags retain RGB. Explicit instead encodes a device
    // palette index, which cannot be imported as an independent RGB swatch.
    bytes[4..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|entry| {
            if entry[3] & 2 != 0 {
                Err("Microsoft PAL hardware palette indices are not RGB colors.".into())
            } else if entry[3] & !5 != 0 {
                Err("Microsoft PAL has unsupported palette entry flags.".into())
            } else {
                Ok(Color::rgb(entry[0], entry[1], entry[2]))
            }
        })
        .collect()
}
