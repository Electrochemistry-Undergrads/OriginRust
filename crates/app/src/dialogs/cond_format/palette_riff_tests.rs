//! Hand-built public RIFF PAL files, without proprietary palette fixtures.
use super::*;
use crate::dialogs::cond_format::{ColorGeneration, HeatEdit, heatmap_palette};

fn file(tag: &str) -> std::path::PathBuf {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(format!("t58-riff-{tag}-{}-{stamp}.PAL", std::process::id()))
}

fn data(colors: &[[u8; 4]]) -> Vec<u8> {
    let mut result = vec![0, 3];
    result.extend((colors.len() as u16).to_le_bytes());
    result.extend(colors.iter().flatten());
    result
}

fn riff(chunks: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut result = b"RIFF\0\0\0\0PAL ".to_vec();
    for (id, bytes) in chunks {
        result.extend(id);
        result.extend((bytes.len() as u32).to_le_bytes());
        result.extend(bytes);
        if bytes.len() % 2 != 0 {
            result.push(0);
        }
    }
    let size = (result.len() - 8) as u32;
    result[4..8].copy_from_slice(&size.to_le_bytes());
    result
}

fn rejected(path: &Path, bytes: &[u8]) {
    std::fs::write(path, bytes).unwrap();
    assert!(load(path).is_err(), "accepted {} bytes", bytes.len());
}

#[test]
fn riff_file_preserves_all_256_rgb_entries_and_rgb_usage_flags() {
    let path = file("full");
    let entries: Vec<_> =
        (0..=255u8).map(|r| [r, 255 - r, r.wrapping_add(73), [0, 1, 4, 5][usize::from(r) % 4]]).collect();
    let input = riff(&[(*b"data", data(&entries))]);
    std::fs::write(&path, &input).unwrap();
    let actual = load(&path).unwrap();
    let expected: Vec<_> = (0..=255u8).map(|r| Color::rgb(r, 255 - r, r.wrapping_add(73))).collect();
    assert_eq!(actual.colors, expected);
    assert_eq!(actual.mode, PaletteMode::Spread);
    assert_eq!(actual.list.as_deref(), path.file_name().unwrap().to_str());
    assert_eq!(std::fs::read(&path).unwrap(), input);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn riff_file_skips_padded_metadata_and_validates_chunks_after_the_palette() {
    let path = file("chunks");
    let palette = data(&[[3, 7, 11, 0], [250, 240, 230, 4]]);
    let input = riff(&[(*b"JUNK", vec![1, 2, 3]), (*b"data", palette.clone()), (*b"LIST", b"INFO".to_vec())]);
    std::fs::write(&path, input).unwrap();
    assert_eq!(load(&path).unwrap().colors, [Color::rgb(3, 7, 11), Color::rgb(250, 240, 230)]);
    rejected(&path, &riff(&[(*b"data", palette.clone()), (*b"data", palette.clone())]));
    rejected(&path, &riff(&[(*b"JUNK", vec![])]));
    let mut truncated = riff(&[(*b"data", palette.clone())]);
    truncated.extend(b"JUNK\xFF\xFF\xFF\xFF");
    let size = (truncated.len() - 8) as u32;
    truncated[4..8].copy_from_slice(&size.to_le_bytes());
    rejected(&path, &truncated);
    let mut missing_pad = riff(&[(*b"data", palette), (*b"JUNK", vec![1])]);
    missing_pad.pop();
    let size = (missing_pad.len() - 8) as u32;
    missing_pad[4..8].copy_from_slice(&size.to_le_bytes());
    rejected(&path, &missing_pad);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn riff_file_rejects_bad_headers_counts_system_indices_and_extended_palettes() {
    let path = file("bad");
    let valid = riff(&[(*b"data", data(&[[17, 131, 213, 0]]))]);
    for length in 0..valid.len() {
        rejected(&path, &valid[..length]);
    }
    let mut trailing = valid.clone();
    trailing.push(0);
    rejected(&path, &trailing);
    for (offset, bytes) in [(0, *b"RIFX"), (8, *b"WAVE"), (4, [255; 4])] {
        let mut invalid = valid.clone();
        invalid[offset..offset + 4].copy_from_slice(&bytes);
        rejected(&path, &invalid);
    }
    for version in [[0, 2], [3, 0]] {
        let mut invalid = data(&[[17, 131, 213, 0]]);
        invalid[..2].copy_from_slice(&version);
        rejected(&path, &riff(&[(*b"data", invalid)]));
    }
    for count in [0u16, 2, 257, 65535] {
        let mut invalid = data(&[[17, 131, 213, 0]]);
        invalid[2..4].copy_from_slice(&count.to_le_bytes());
        rejected(&path, &riff(&[(*b"data", invalid)]));
    }
    for flags in [2, 3, 6, 128, 255] {
        rejected(&path, &riff(&[(*b"data", data(&[[17, 131, 213, flags]]))]));
    }
    for id in [*b"plth", *b"yuvp", *b"xyzp"] {
        rejected(&path, &riff(&[(id, vec![0; 4]), (*b"data", data(&[[17, 131, 213, 0]]))]));
    }
    rejected(&path, &vec![0; 65537]);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn riff_file_failure_keeps_heatmap_then_retry_embeds_colors_without_source() {
    let path = file("heatmap");
    let mut edit = HeatEdit::new(Some((0.0, 10.0)));
    edit.generation = ColorGeneration::Palette;
    edit.flip = true;
    let original = heatmap_palette("Default").unwrap();
    let palette = data(&[[3, 7, 11, 1], [250, 240, 230, 4]]);
    std::fs::write(&path, riff(&[(*b"data", palette.clone()), (*b"data", palette.clone())])).unwrap();
    edit.load_palette(&path);
    assert!(edit.palette_error.is_some());
    assert_eq!(edit.palette, original);
    assert!(edit.flip);
    std::fs::write(&path, riff(&[(*b"data", palette)])).unwrap();
    edit.load_palette(&path);
    assert!(edit.palette_error.is_none());
    assert_eq!(edit.palette.colors, [Color::rgb(3, 7, 11), Color::rgb(250, 240, 230)]);
    assert!(edit.flip);
    let rule = edit.rule();
    let encoded = serde_json::to_vec(&rule).unwrap();
    std::fs::remove_file(path).unwrap();
    let restored: sheaf_core::condformat::heatmap::Heatmap = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(restored, rule);
}
