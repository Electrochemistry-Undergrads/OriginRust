//! File > Import > Image (T204, matrices spec 7h, measured by T301): a picture file read into a matrix
//! book. Origin keeps a colour picture as one RGB image (its values as data are round((2R + 5G + B) / 8));
//! Argos keeps the Red, Green and Blue channels as sheets (T218), and a gray picture as its levels
//! (0 black to 255 white), the first matrix row being the picture's top row, as Origin's.

use argos_core::layout_page::LayoutPicture;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

/// A decoded picture: `rows` x `cols` gray levels, row by row from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct GrayImage {
    pub rows: usize,
    pub cols: usize,
    pub values: Vec<f64>,
}

/// The picture formats the importer reads (lowercase extensions).
pub const EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "bmp", "dib"];

/// Decodes `bytes` (PNG, JPEG, GIF or BMP, found from the content) into gray levels.
pub fn decode_gray(bytes: &[u8]) -> Result<GrayImage, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("not a picture Argos can read: {e}"))?;
    let gray = img.to_luma8();
    let (cols, rows) = (gray.width() as usize, gray.height() as usize);
    if rows == 0 || cols == 0 {
        return Err("the picture is empty".into());
    }
    Ok(GrayImage { rows, cols, values: gray.into_raw().into_iter().map(f64::from).collect() })
}

/// A decoded picture as it should go into a matrix book (T218): one Gray sheet when the picture
/// has no colour, else Red, Green and Blue sheets (0 to 255 each).
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub rows: usize,
    pub cols: usize,
    /// (sheet name, values row by row from the top).
    pub channels: Vec<(String, Vec<f64>)>,
}

/// Decodes `bytes` into a [`Picture`]: colour channels when any pixel has colour.
pub fn decode_picture(bytes: &[u8]) -> Result<Picture, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("not a picture Argos can read: {e}"))?;
    let rgb = img.to_rgb8();
    let (cols, rows) = (rgb.width() as usize, rgb.height() as usize);
    if rows == 0 || cols == 0 {
        return Err("the picture is empty".into());
    }
    let colour = rgb.pixels().any(|p| p[0] != p[1] || p[1] != p[2]);
    let channels = if colour {
        (0..3)
            .map(|k| {
                let name = ["Red", "Green", "Blue"][k].to_string();
                (name, rgb.pixels().map(|p| f64::from(p[k])).collect())
            })
            .collect()
    } else {
        vec![("Gray".to_string(), rgb.pixels().map(|p| f64::from(p[0])).collect())]
    };
    Ok(Picture { rows, cols, channels })
}

/// The most pixels a picture on a layout page can have: 100 megapixels are 400 MB while it is drawn.
const MAX_PAGE_PIXELS: u64 = 100_000_000;

/// The most bytes such a picture can take once decoded: 100 megapixels of 8-bit RGBA. The drawing decodes
/// with the `image` crate's default limit of 512 MiB, so what is taken here can be drawn.
const MAX_PAGE_BYTES: u64 = 400_000_000;

/// The components of the JPEG file `bytes` (1 gray, 3 colour, 4 CMYK); `None` when it ends before its end
/// marker. The decoder fills the rest of such a cut file with grey and says nothing. What follows the end
/// marker (some cameras put more pictures there) is not looked at.
fn whole_jpeg_components(bytes: &[u8]) -> Option<u8> {
    let (mut at, mut components) = (2, 0);
    loop {
        // The next marker: 0xff and a code. In compressed data 0xff 0x00 stands for a byte of 0xff.
        while *bytes.get(at)? != 0xff || matches!(bytes.get(at + 1)?, 0x00 | 0xff) {
            at += 1;
        }
        let code = bytes[at + 1];
        at += 2;
        match code {
            0xd9 => return Some(components),
            0x01 | 0xd0..=0xd8 => {}
            _ => {
                let length = usize::from(u16::from_be_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]));
                if matches!(code, 0xc0..=0xcf) && !matches!(code, 0xc4 | 0xc8 | 0xcc) {
                    components = *bytes.get(at + 7)?;
                }
                at += length;
            }
        }
    }
}

/// A picture file for a layout page (T823): PNG and JPEG keep the bytes of the file; a GIF (its first
/// frame) and a BMP, which SVG and PDF viewers may not show, are stored as PNG without loss. A photo whose
/// EXIF data says that it was taken with the camera turned is stored upright, as a JPEG of high quality:
/// viewers disagree on whether they turn it. A CMYK JPEG is stored the same way, in RGB: the PDF writer
/// takes its four channels for three. The whole picture is read, and a JPEG must have its end marker, so
/// that a damaged or cut off file is refused here and not when the page is drawn.
pub fn page_picture(bytes: Vec<u8>) -> Result<LayoutPicture, String> {
    use image::metadata::Orientation;
    use image::{DynamicImage, ImageDecoder as _, ImageFormat, ImageReader};
    let unreadable = |e: image::ImageError| format!("not a picture Argos can read: {e}");
    let reader = ImageReader::new(Cursor::new(&bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let format = reader.format().ok_or("not a picture Argos can read: no PNG, JPEG, GIF or BMP header")?;
    let mut decoder = reader.into_decoder().map_err(unreadable)?;
    let (w, h) = decoder.dimensions();
    if w == 0 || h == 0 {
        return Err("the picture is empty".into());
    }
    if u64::from(w) * u64::from(h) > MAX_PAGE_PIXELS {
        return Err(format!("the picture has {w} x {h} pixels; Argos takes up to 100 megapixels"));
    }
    if decoder.total_bytes() > MAX_PAGE_BYTES {
        return Err(format!(
            "the picture has {w} x {h} pixels of more than 8 bits; Argos takes up to 100 megapixels of 8 bits, \
             fewer of 16"
        ));
    }
    let components = match format {
        ImageFormat::Jpeg => whole_jpeg_components(&bytes).ok_or("the JPEG file is cut off")?,
        _ => 0,
    };
    let turn = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).map_err(unreadable)?;
    img.apply_orientation(turn);
    let (width_px, height_px) = (img.width(), img.height());
    let file = match (format, turn) {
        (ImageFormat::Png, Orientation::NoTransforms) => bytes,
        (ImageFormat::Jpeg, Orientation::NoTransforms) if matches!(components, 1 | 3) => bytes,
        (ImageFormat::Jpeg, _) => {
            let mut out = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95).encode_image(&img).map_err(unreadable)?;
            out
        }
        _ => encoded_png(&img)?,
    };
    Ok(LayoutPicture { file: Arc::new(file), width_px, height_px })
}

/// A picture for a layout page from the pixels of the clipboard (straight RGBA, 8 bits), stored as PNG (T823).
pub fn page_picture_of_pixels(width: u32, height: u32, rgba: Vec<u8>) -> Result<LayoutPicture, String> {
    let img = image::RgbaImage::from_raw(width, height, rgba)
        .filter(|_| width > 0 && height > 0)
        .ok_or("the picture is empty or cut off")?;
    let opaque = img.pixels().all(|p| p[3] == 255);
    let img = image::DynamicImage::from(img);
    // A picture without transparency takes less room without the alpha channel.
    let img = if opaque { image::DynamicImage::from(img.to_rgb8()) } else { img };
    Ok(LayoutPicture { file: Arc::new(encoded_png(&img)?), width_px: width, height_px: height })
}

/// A picture for a graph page or a data cell (T202, T216): the bytes of a PNG file kept as they are; a JPEG,
/// GIF or BMP is stored as PNG, the one format those pictures are kept and drawn in. Otherwise as [`page_picture`].
pub fn png_picture(bytes: Vec<u8>) -> Result<LayoutPicture, String> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let picture = page_picture(bytes)?;
    if picture.file.starts_with(&SIGNATURE) {
        return Ok(picture);
    }
    let img = image::load_from_memory(&picture.file).map_err(|e| format!("not a picture Argos can read: {e}"))?;
    Ok(LayoutPicture { file: Arc::new(encoded_png(&img)?), width_px: picture.width_px, height_px: picture.height_px })
}

/// Reads the chosen picture files, each through `convert` ([`page_picture`] or [`png_picture`]). The pictures
/// come in the order chosen. A file that cannot be read or is no picture is named, with the reason, in the one
/// message returned for all of them; the others still come.
pub fn read_files(
    paths: &[std::path::PathBuf],
    convert: impl Fn(Vec<u8>) -> Result<LayoutPicture, String>,
) -> (Vec<LayoutPicture>, Option<String>) {
    let (mut pictures, mut failed) = (Vec::new(), Vec::new());
    for path in paths {
        match std::fs::read(path).map_err(|e| e.to_string()).and_then(&convert) {
            Ok(picture) => pictures.push(picture),
            Err(e) => failed.push(format!("{}: {e}", path.display())),
        }
    }
    (pictures, (!failed.is_empty()).then(|| failed.join("; ")))
}

fn encoded_png(img: &image::DynamicImage) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
        .map_err(|e| format!("could not store the picture: {e}"))?;
    Ok(out)
}

/// Reads and decodes a picture file as a [`Picture`].
pub fn read_picture(path: &Path) -> Result<Picture, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    decode_picture(&bytes)
}

/// Reads and decodes a picture file.
pub fn read_gray(path: &Path) -> Result<GrayImage, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    decode_gray(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let enc = image::codecs::png::PngEncoder::new(&mut out);
        image::ImageEncoder::write_image(enc, rgb, width, height, image::ExtendedColorType::Rgb8).unwrap();
        out
    }

    #[test]
    fn a_png_becomes_gray_levels_top_row_first() {
        // 2 x 2: white, black / red, gray 128.
        let bytes = png(2, 2, &[255, 255, 255, 0, 0, 0, 255, 0, 0, 128, 128, 128]);
        let g = decode_gray(&bytes).unwrap();
        assert_eq!((g.rows, g.cols), (2, 2));
        assert_eq!(g.values[0], 255.0);
        assert_eq!(g.values[1], 0.0);
        assert!((g.values[2] - 54.0).abs() <= 1.0, "red's luminance: {}", g.values[2]);
        assert_eq!(g.values[3], 128.0);
        assert!(decode_gray(b"not a picture").is_err());
    }

    #[test]
    fn a_colour_picture_keeps_three_channels_and_a_gray_one_keeps_one() {
        let colour = decode_picture(&png(2, 1, &[255, 0, 0, 0, 0, 255])).unwrap();
        let names: Vec<&str> = colour.channels.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(names, ["Red", "Green", "Blue"]);
        assert_eq!(colour.channels[0].1, [255.0, 0.0]);
        assert_eq!(colour.channels[2].1, [0.0, 255.0]);
        let gray = decode_picture(&png(2, 1, &[7, 7, 7, 9, 9, 9])).unwrap();
        assert_eq!(gray.channels, vec![("Gray".to_string(), vec![7.0, 9.0])]);
    }

    fn file(img: &image::DynamicImage, format: image::ImageFormat) -> Vec<u8> {
        let mut out = Vec::new();
        img.write_to(&mut Cursor::new(&mut out), format).unwrap();
        out
    }

    /// T823: a JPEG with an EXIF block that says the camera was turned (`orientation` 1 to 8).
    fn turned_jpeg(img: &image::DynamicImage, orientation: u8) -> Vec<u8> {
        let plain = file(img, image::ImageFormat::Jpeg);
        let tiff = [b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0, 0, 0, orientation, 0, 0, 0, 0, 0, 0, 0];
        let mut out = plain[..2].to_vec();
        out.extend([0xff, 0xe1, 0, (2 + 6 + tiff.len()) as u8]);
        out.extend(b"Exif\0\0");
        out.extend(tiff);
        out.extend(&plain[2..]);
        out
    }

    #[test]
    fn a_page_picture_keeps_the_files_bytes_or_becomes_a_png() {
        use image::ImageFormat as F;
        // The left half red, the right half blue.
        let img = image::RgbImage::from_fn(40, 20, |x, _| image::Rgb(if x < 20 { [255, 0, 0] } else { [0, 0, 255] }));
        let img = image::DynamicImage::from(img);
        for format in [F::Png, F::Jpeg] {
            let bytes = file(&img, format);
            let p = page_picture(bytes.clone()).unwrap();
            assert_eq!((p.width_px, p.height_px), (40, 20));
            assert_eq!(*p.file, bytes, "{format:?} is kept as it is");
        }
        for format in [F::Gif, F::Bmp] {
            let p = page_picture(file(&img, format)).unwrap();
            assert_eq!((p.media_type(), p.width_px, p.height_px), ("image/png", 40, 20));
            assert_eq!(image::load_from_memory(&p.file).unwrap().to_rgb8(), img.to_rgb8(), "{format:?} without loss");
        }
        // Orientation 6: the camera was turned, the top of the picture is the file's left side.
        let p = page_picture(turned_jpeg(&img, 6)).unwrap();
        assert_eq!((p.media_type(), p.width_px, p.height_px), ("image/jpeg", 20, 40));
        let upright = image::load_from_memory(&p.file).unwrap().to_rgb8();
        assert!(upright.get_pixel(10, 5)[0] > 200 && upright.get_pixel(10, 35)[2] > 200, "red above blue");
        let plain = turned_jpeg(&img, 1);
        assert_eq!(*page_picture(plain.clone()).unwrap().file, plain, "an upright photo is kept as it is");
    }

    /// A 16 x 16 CMYK JPEG of one colour: every block is "no difference, no other coefficient".
    fn cmyk_jpeg() -> Vec<u8> {
        let mut out = vec![0xff, 0xd8, 0xff, 0xdb, 0, 67, 0];
        out.extend([1; 64]);
        out.extend([0xff, 0xc0, 0, 20, 8, 0, 16, 0, 16, 4]);
        out.extend([1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0, 4, 0x11, 0]);
        // One Huffman table for the DC and one for the AC coefficients, each with the one symbol 0.
        for class in [0x00, 0x10] {
            out.extend([0xff, 0xc4, 0, 20, class, 1]);
            out.extend([0; 16]);
        }
        out.extend([0xff, 0xda, 0, 14, 4, 1, 0, 2, 0, 3, 0, 4, 0, 0, 63, 0]);
        // Four blocks of 8 x 8 for each of the four components, 2 bits each.
        out.extend([0; 4]);
        out.extend([0xff, 0xd9]);
        out
    }

    #[test]
    fn a_cmyk_jpeg_is_stored_in_rgb() {
        let file = cmyk_jpeg();
        assert_eq!(whole_jpeg_components(&file), Some(4));
        let p = page_picture(file).unwrap();
        assert_eq!((p.media_type(), p.width_px, p.height_px), ("image/jpeg", 16, 16));
        assert_eq!(whole_jpeg_components(&p.file), Some(3));
        let gray = image::DynamicImage::from(image::GrayImage::from_pixel(8, 8, image::Luma([7])));
        let bytes = self::file(&gray, image::ImageFormat::Jpeg);
        assert_eq!(*page_picture(bytes.clone()).unwrap().file, bytes, "a gray JPEG is kept");
    }

    #[test]
    fn a_cut_off_jpeg_is_refused() {
        let img = image::RgbImage::from_fn(80, 60, |x, y| image::Rgb([(x * y) as u8, (x + 3 * y) as u8, y as u8]));
        let img = image::DynamicImage::from(img);
        let whole = file(&img, image::ImageFormat::Jpeg);
        for length in [whole.len() / 2, whole.len() * 9 / 10, whole.len() - 1] {
            let e = page_picture(whole[..length].to_vec()).unwrap_err();
            assert!(e.contains("cut off"), "{length}: {e}");
        }
        // What a camera or a program put after the end does not matter.
        let mut longer = whole.clone();
        longer.extend([0; 100]);
        assert_eq!(*page_picture(longer.clone()).unwrap().file, longer);
    }

    #[test]
    fn a_picture_too_large_to_draw_is_refused() {
        // The header of a 16-bit RGBA PNG of 7100 x 7100 pixels, 403 MB once decoded; there is no more of it.
        let img = image::DynamicImage::from(image::ImageBuffer::from_pixel(1, 1, image::Rgba([1u16; 4])));
        let mut bytes = file(&img, image::ImageFormat::Png);
        bytes[16..20].copy_from_slice(&7100u32.to_be_bytes());
        bytes[20..24].copy_from_slice(&7100u32.to_be_bytes());
        let crc = !bytes[12..29].iter().fold(!0u32, |c, &b| {
            (0..8).fold(c ^ u32::from(b), |c, _| (c >> 1) ^ (0xedb8_8320 & (c & 1).wrapping_neg()))
        });
        bytes[29..33].copy_from_slice(&crc.to_be_bytes());
        let e = page_picture(bytes).unwrap_err();
        assert!(e.contains("100 megapixels"), "{e}");
    }

    #[test]
    fn a_damaged_or_empty_picture_file_is_refused() {
        let img = image::DynamicImage::from(image::RgbImage::from_pixel(64, 64, image::Rgb([9, 99, 199])));
        for format in [image::ImageFormat::Png, image::ImageFormat::Bmp] {
            let bytes = file(&img, format);
            assert!(page_picture(bytes[..bytes.len() / 2].to_vec()).is_err(), "half of a {format:?}");
        }
        assert!(page_picture(Vec::new()).is_err());
        assert!(page_picture(b"some text, not a picture".to_vec()).is_err());
        let p = page_picture_of_pixels(2, 1, vec![1, 2, 3, 255, 4, 5, 6, 255]).unwrap();
        assert_eq!(image::load_from_memory(&p.file).unwrap().to_rgb8().into_raw(), [1, 2, 3, 4, 5, 6]);
        let p = page_picture_of_pixels(1, 1, vec![1, 2, 3, 0]).unwrap();
        assert_eq!(image::load_from_memory(&p.file).unwrap().to_rgba8().into_raw(), [1, 2, 3, 0]);
        assert!(page_picture_of_pixels(2, 2, vec![0; 4]).is_err() && page_picture_of_pixels(0, 0, vec![]).is_err());
    }

    #[test]
    fn a_jpeg_or_bmp_becomes_a_png_for_a_graph_or_a_cell_and_a_png_stays() {
        let img =
            image::DynamicImage::from(image::RgbImage::from_fn(40, 20, |x, _| image::Rgb([x as u8 * 6, 90, 200])));
        let png_bytes = file(&img, image::ImageFormat::Png);
        for (bytes, format) in [
            (file(&img, image::ImageFormat::Jpeg), "JPEG"),
            (file(&img, image::ImageFormat::Bmp), "BMP"),
            (png_bytes.clone(), "PNG"),
        ] {
            let p = png_picture(bytes).unwrap();
            assert!(p.file.starts_with(&[0x89, b'P', b'N', b'G']), "{format} is kept as PNG");
            assert_eq!((p.width_px, p.height_px), (40, 20), "{format}");
            let back = image::load_from_memory_with_format(&p.file, image::ImageFormat::Png).unwrap();
            assert_eq!((back.width(), back.height()), (40, 20), "{format} drawn as PNG");
        }
        assert_eq!(*png_picture(png_bytes.clone()).unwrap().file, png_bytes, "a PNG keeps its bytes");
        assert!(png_picture(b"not a picture".to_vec()).is_err());
    }

    #[test]
    fn several_chosen_files_give_their_pictures_and_one_message_for_the_broken_ones() {
        let dir = std::env::temp_dir().join(format!("argos-io-read-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let img = image::DynamicImage::from(image::RgbImage::from_pixel(8, 4, image::Rgb([1, 2, 3])));
        let good = |name: &str, format| {
            let path = dir.join(name);
            std::fs::write(&path, file(&img, format)).unwrap();
            path
        };
        let broken = dir.join("broken.jpg");
        std::fs::write(&broken, b"not a picture").unwrap();
        let paths =
            vec![good("a.bmp", image::ImageFormat::Bmp), broken.clone(), good("c.png", image::ImageFormat::Png)];
        let (pictures, failed) = read_files(&paths, png_picture);
        assert_eq!(pictures.len(), 2, "the good files still come");
        assert_eq!(pictures[0].width_px, 8);
        let failed = failed.expect("the broken file is named");
        assert!(
            failed.contains(&broken.display().to_string()) && failed.contains("not a picture Argos can read"),
            "{failed}"
        );
        assert!(!failed.contains("a.bmp") && !failed.contains("c.png"));
        let missing = dir.join("missing.png");
        let (none, failed) = read_files(std::slice::from_ref(&missing), page_picture);
        assert!(none.is_empty() && failed.unwrap().starts_with(&missing.display().to_string()));
        let (none, failed) = read_files(&[], png_picture);
        assert!(none.is_empty() && failed.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
