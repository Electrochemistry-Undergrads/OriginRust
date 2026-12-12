//! JASC-PAL files use the public text format described by
//! <https://developer.gimp.org/core/standards/>. No Origin palette files are embedded.

use sheaf_core::color::Color;
use sheaf_core::graph::{Palette, PaletteMode};
use std::io::Read;
use std::path::Path;

#[path = "palette_act.rs"]
mod act;
#[path = "palette_riff.rs"]
mod riff;

const MAX_FILE_BYTES: u64 = 64 * 1024;

/// Read the colors into the rule; reopening the workbook never needs the original file.
pub(crate) fn load(path: &Path) -> Result<Palette, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|error| format!("Could not read palette: {error}"))?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err("Palette files must be no larger than 64 KiB.".into());
    }
    let colors = if path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("act")) {
        act::parse(&bytes)?
    } else if bytes.starts_with(b"RIFF") {
        riff::parse(&bytes)?
    } else {
        let text = std::str::from_utf8(&bytes).map_err(|error| format!("Could not read palette: {error}"))?;
        parse(text)?
    };
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned());
    Ok(Palette { colors, mode: PaletteMode::Spread, list: name })
}

fn parse(text: &str) -> Result<Vec<Color>, String> {
    let mut lines = text.trim_start_matches('\u{feff}').lines().map(str::trim);
    if lines.next() != Some("JASC-PAL") {
        return Err("This file does not have a JASC-PAL palette header.".into());
    }
    if lines.next() != Some("0100") {
        return Err("The palette must use JASC-PAL version 0100.".into());
    }
    let count = lines.next().and_then(|line| line.parse::<usize>().ok()).filter(|n| (1..=256).contains(n));
    let count = count.ok_or("The palette must declare between 1 and 256 colors.")?;
    let mut colors = Vec::with_capacity(count);
    for row in 1..=count {
        let line = lines.next().ok_or_else(|| format!("Palette color {row} is missing."))?;
        let channels: Vec<_> = line.split_whitespace().map(str::parse::<u8>).collect();
        if let [Ok(r), Ok(g), Ok(b)] = channels.as_slice() {
            colors.push(Color::rgb(*r, *g, *b));
        } else {
            return Err(format!("Palette color {row} must contain three RGB integers from 0 to 255."));
        }
    }
    if lines.any(|line| !line.is_empty()) {
        return Err("The palette contains more colors than its declared count.".into());
    }
    Ok(colors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogs::cond_format::{ColorGeneration, HeatEdit, heatmap_palette};
    use sheaf_core::condformat::heatmap::Mixing;

    fn file(tag: &str) -> std::path::PathBuf {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        std::env::temp_dir().join(format!("sheaf-heatmap-{tag}-{}-{stamp}.pal", std::process::id()))
    }

    #[test]
    fn jasc_palette_preserves_color_order_for_crlf_lf_and_utf8_bom() {
        let expected = [Color::rgb(3, 7, 11), Color::rgb(73, 127, 193), Color::rgb(250, 240, 230)];
        let text = "JASC-PAL\n0100\n3\n3 7 11\n73 127 193\n250 240 230\n";
        assert_eq!(parse(text).unwrap(), expected);
        assert_eq!(parse(&text.replace('\n', "\r\n")).unwrap(), expected);
        assert_eq!(parse(&format!("\u{feff}{text}")).unwrap(), expected);
    }

    #[test]
    fn bad_palette_headers_counts_and_colors_are_rejected() {
        for text in [
            "GIMP Palette\n",
            "JASC-PAL\n0200\n1\n0 0 0",
            "JASC-PAL\n0100\n0\n",
            "JASC-PAL\n0100\n257\n",
            "JASC-PAL\n0100\n-1\n",
            "JASC-PAL\n0100\n2\n0 0 0\n",
            "JASC-PAL\n0100\n1\n256 0 0\n",
            "JASC-PAL\n0100\n1\n-1 0 0\n",
            "JASC-PAL\n0100\n1\n0 0\n",
            "JASC-PAL\n0100\n1\n0 0 0 0\n",
            "JASC-PAL\n0100\n1\n0 0 0\n1 2 3\n",
        ] {
            assert!(parse(text).is_err(), "accepted {text:?}");
        }
    }

    #[test]
    fn an_invalid_palette_keeps_the_draft_and_a_valid_file_clears_the_error() {
        let path = file("generated");
        let mut edit = HeatEdit::new(Some((0.0, 10.0)));
        edit.generation = ColorGeneration::Palette;
        edit.flip = true;
        let previous = heatmap_palette("Default").unwrap();
        std::fs::write(&path, "JASC-PAL\n0100\n1\n999 0 0\n").unwrap();
        edit.load_palette(&path);
        assert!(edit.palette_error.is_some());
        assert_eq!(edit.palette, previous);
        std::fs::write(&path, "JASC-PAL\n0100\n2\n3 7 11\n250 240 230\n").unwrap();
        edit.load_palette(&path);
        assert!(edit.palette_error.is_none());
        assert_eq!(edit.palette.list.as_deref(), path.file_name().unwrap().to_str());
        assert_eq!(edit.palette.colors, [Color::rgb(3, 7, 11), Color::rgb(250, 240, 230)]);
        assert_eq!(edit.rule().mixing, Mixing::Palette(edit.palette.clone()));
        assert!(edit.rule().flip);
        let restored = HeatEdit::of(&edit.rule(), None);
        assert_eq!(restored.palette, edit.palette);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn missing_and_oversized_palette_files_report_an_error() {
        let path = file("missing");
        assert!(load(&path).unwrap_err().starts_with("Could not read palette:"));
        std::fs::write(&path, vec![b' '; MAX_FILE_BYTES as usize + 1]).unwrap();
        assert!(load(&path).unwrap_err().contains("64 KiB"));
        std::fs::remove_file(path).unwrap();
    }
}

#[cfg(test)]
#[path = "palette_act_tests.rs"]
mod act_tests;

#[cfg(test)]
#[path = "palette_riff_tests.rs"]
mod riff_tests;
