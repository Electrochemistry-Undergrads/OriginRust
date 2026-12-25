//! T97: what the Worksheet as Image window writes for each Image Type, with its own defaults.
use super::*;
use crate::dialogs::export::Overwrite;
use crate::dialogs::worksheet_image::{TYPES, WorksheetImageDialog};
use argos_core::Project;
use argos_plot::{SheetImageSize, SizeUnit};

fn output_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-wks-formats-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The window as it opens on the first sheet, writing `name` into `dir`.
fn window(project: &Project, dir: &std::path::Path, name: &str, ext: &'static str) -> WorksheetImageDialog {
    let book = project.workbooks().next().unwrap();
    let mut dialog = WorksheetImageDialog::new(book, None, Some(dir.to_path_buf()));
    dialog.file_name = name.into();
    dialog.ext = ext;
    dialog
}

#[test]
fn each_image_type_is_written_with_the_windows_default_depth_and_size() {
    let h = start(vec![data_file("worksheet-formats")]);
    let source = project(&h);
    let dir = output_dir("types");
    let sheet = source.workbooks().next().unwrap().sheet();
    let natural = argos_plot::sheet_image_size(sheet).unwrap();
    // Cut to whole pixels at 300 dpi, as measured in Origin.
    let size = argos_plot::sheet_picture_size(natural, Default::default(), 300.0);
    let supported: Vec<_> = TYPES.iter().filter(|t| t.2.is_some()).map(|t| t.0).collect();
    assert_eq!(supported, ["bmp", "emf", "eps", "gif", "jpg", "pcx", "pdf", "png", "psd", "tga", "tif", "svg"]);
    for ext in supported {
        // A typed extension of the chosen type, in any case, is not doubled.
        let typed = format!("worksheet-Ω.{}", ext.to_ascii_uppercase());
        let written = window(source, &dir, &typed, ext).write_all(source, Overwrite::Replace).unwrap();
        assert_eq!(written, [dir.join(format!("worksheet-Ω.{ext}"))]);
        let b = std::fs::read(&written[0]).unwrap();
        let le16 = |i: usize| u32::from(u16::from_le_bytes([b[i], b[i + 1]]));
        let le32 = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        let be32 = |i: usize| u32::from_be_bytes(b[i..i + 4].try_into().unwrap());
        // The raster types but JPEG default to 256 Colors.
        match ext {
            "png" => {
                assert_eq!(&b[1..4], b"PNG");
                assert_eq!((be32(16), be32(20)), size);
                assert_eq!(b[25], 3, "palette PNG");
            }
            "bmp" => assert_eq!((&b[..2], (le32(18), le32(22)), le16(28)), (&b"BM"[..], size, 8)),
            "gif" => assert_eq!((&b[..3], (le16(6), le16(8))), (&b"GIF"[..], size)),
            "jpg" => {
                let image = image::load_from_memory(&b).unwrap();
                assert_eq!((image.width(), image.height()), size);
                assert_eq!(image.color(), image::ColorType::Rgb8);
            }
            "tif" => {
                // The first directory's tags: width, height and the photometric interpretation (3 = palette).
                assert_eq!(&b[..4], b"II*\0");
                let ifd = le32(4) as usize;
                let tag = |id: u32| {
                    let at = (0..le16(ifd) as usize).map(|i| ifd + 2 + 12 * i).find(|&at| le16(at) == id).unwrap();
                    if le16(at + 2) == 3 { le16(at + 8) } else { le32(at + 8) }
                };
                assert_eq!(((tag(256), tag(257)), tag(262)), (size, 3));
            }
            "tga" => assert_eq!((b[1], b[16], (le16(12), le16(14))), (1, 8, size), "colour-mapped TGA"),
            "pcx" => {
                assert_eq!((&b[..3], b[3], b[65]), (&[10u8, 5, 1][..], 8, 1), "one 8-bit plane");
                assert_eq!((le16(8) + 1, le16(10) + 1), size);
            }
            "psd" => {
                assert_eq!(&b[..4], b"8BPS");
                assert_eq!((be32(18), be32(14)), size);
                assert_eq!(b[25], 2, "indexed colour mode");
            }
            "eps" => assert!(b.starts_with(b"%!PS-Adobe-3.0 EPSF-3.0")),
            "emf" => assert_eq!((le32(0), &b[40..44]), (1, &b" EMF"[..])),
            "pdf" => assert!(b.starts_with(b"%PDF")),
            "svg" => assert!(String::from_utf8(b.clone()).unwrap().contains(">2.5<")),
            other => panic!("no check for {other}"),
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn worksheet_export_rejects_unsupported_types_and_bad_folders_without_replacing_files() {
    let h = start(vec![data_file("worksheet-format-errors")]);
    let source = project(&h);
    let dir = output_dir("errors");
    for ext in ["ai", "cgm", "dxf", "wmf"] {
        let path = dir.join(format!("existing.{ext}"));
        std::fs::write(&path, b"retain previous export").unwrap();
        assert!(window(source, &dir, "existing", ext).write_all(source, Overwrite::Replace).is_err(), "{ext}");
        assert_eq!(std::fs::read(path).unwrap(), b"retain previous export");
    }
    let path = dir.join("parent-file");
    std::fs::write(&path, b"retain parent").unwrap();
    assert!(window(source, &path, "child", "bmp").write_all(source, Overwrite::Replace).is_err());
    assert_eq!(std::fs::read(path).unwrap(), b"retain parent");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_pixel_size_left_from_a_raster_type_does_not_scale_a_vector_picture() {
    let h = start(vec![data_file("worksheet-format-pixels")]);
    let source = project(&h);
    let dir = output_dir("pixels");
    for ext in ["pdf", "eps", "emf", "svg"] {
        let written = window(source, &dir, "plain", ext).write_all(source, Overwrite::Replace).unwrap();
        // Set for PNG with the Image Size group then closed, so nothing resets the unit.
        let mut sized = window(source, &dir, "sized", "png");
        sized.size = SheetImageSize { unit: SizeUnit::Pixel, by_height: false, value: Some(100.0) };
        sized.ext = ext;
        let other = sized.write_all(source, Overwrite::Replace).unwrap();
        let read = |p: &[PathBuf]| std::fs::read(&p[0]).unwrap();
        assert_eq!(read(&written), read(&other), "{ext}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
