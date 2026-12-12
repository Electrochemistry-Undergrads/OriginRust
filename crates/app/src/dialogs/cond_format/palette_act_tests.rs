//! Generated public ACT bytes, not an Origin or Adobe palette asset.
use super::*;
use crate::dialogs::cond_format::{ColorGeneration, HeatEdit, heatmap_palette};

fn file(tag: &str) -> std::path::PathBuf {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(format!("t58-act-{tag}-{}-{stamp}.ACT", std::process::id()))
}

fn bytes() -> Vec<u8> {
    (0..=255u8).flat_map(|r| [r, 255 - r, r.wrapping_add(73)]).collect()
}

#[test]
fn act_file_import_preserves_all_256_rgb_entries_and_filename() {
    let path = file("full");
    let input = bytes();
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
fn act_file_counts_are_big_endian_and_rgb_swatches_ignore_transparency_metadata() {
    let path = file("counts");
    for count in [1u16, 2, 255, 256] {
        for transparency in [0u16, 1, 65535] {
            let mut input = bytes();
            input.extend(count.to_be_bytes());
            input.extend(transparency.to_be_bytes());
            std::fs::write(&path, &input).unwrap();
            let actual = load(&path).unwrap();
            let expected: Vec<_> = (0..count)
                .map(|i| {
                    let r = i as u8;
                    Color::rgb(r, 255 - r, r.wrapping_add(73))
                })
                .collect();
            assert_eq!(actual.colors, expected, "count {count}, transparency {transparency}");
        }
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn act_file_bad_lengths_counts_and_renamed_binary_are_rejected_without_changing_heatmap_draft() {
    let path = file("bad");
    let mut edit = HeatEdit::new(Some((0.0, 10.0)));
    edit.generation = ColorGeneration::Palette;
    edit.flip = true;
    let original = heatmap_palette("Default").unwrap();
    for length in [0usize, 1, 767, 769, 770, 771, 773, 65537] {
        std::fs::write(&path, vec![0; length]).unwrap();
        edit.load_palette(&path);
        assert!(edit.palette_error.is_some(), "length {length}");
        assert_eq!(edit.palette, original);
        assert!(edit.flip);
    }
    for count in [0u16, 257, 65535] {
        let mut input = bytes();
        input.extend(count.to_be_bytes());
        input.extend(65535u16.to_be_bytes());
        std::fs::write(&path, input).unwrap();
        edit.load_palette(&path);
        assert!(edit.palette_error.is_some(), "count {count}");
        assert_eq!(edit.palette, original);
    }
    let mut input = bytes();
    input.extend([0, 2, 255, 255]);
    std::fs::write(&path, &input).unwrap();
    edit.load_palette(&path);
    assert!(edit.palette_error.is_none());
    assert_eq!(edit.palette.colors, [Color::rgb(0, 255, 73), Color::rgb(1, 254, 74)]);
    let rule = edit.rule();
    let encoded = serde_json::to_vec(&rule).unwrap();
    std::fs::remove_file(&path).unwrap();
    let restored: sheaf_core::condformat::heatmap::Heatmap = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(restored, rule, "rule owns colors after source removal");
    let renamed = path.with_extension("pal");
    std::fs::write(&renamed, input).unwrap();
    assert!(load(&renamed).is_err(), "binary .pal is not silently treated as headerless ACT");
    std::fs::remove_file(renamed).unwrap();
}
