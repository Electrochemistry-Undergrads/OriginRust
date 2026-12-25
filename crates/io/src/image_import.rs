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

/// A picture file for a layout page (T823): PNG and JPEG keep the bytes of the file; a GIF (its first
/// frame) and a BMP, which SVG and PDF viewers may not show, are stored as PNG without loss. A photo whose
/// EXIF data says that it was taken with the camera turned is stored upright, as a JPEG of high quality:
/// viewers disagree on whether they turn it. The whole picture is read, so that a damaged file is refused
/// here and not when the page is drawn.
pub fn page_picture(bytes: Vec<u8>) -> Result<LayoutPicture, String> {
    use image::metadata::Orientation;
    use image::{DynamicImage, ImageDecoder as _, ImageFormat, ImageReader};
    let unreadable = |e: image::ImageError| format!("not a picture Argos can read: {e}");
    let reader = ImageReader::new(Cursor::new(&bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let format = reader.format().ok_or("not a PNG, JPEG, GIF or BMP picture")?;
    let mut decoder = reader.into_decoder().map_err(unreadable)?;
    let (w, h) = decoder.dimensions();
    if w == 0 || h == 0 {
        return Err("the picture is empty".into());
    }
    if u64::from(w) * u64::from(h) > MAX_PAGE_PIXELS {
        return Err(format!("the picture has {w} x {h} pixels; Argos takes up to 100 megapixels"));
    }
    let turn = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).map_err(unreadable)?;
    img.apply_orientation(turn);
    let (width_px, height_px) = (img.width(), img.height());
    let file = match (format, turn) {
        (ImageFormat::Png | ImageFormat::Jpeg, Orientation::NoTransforms) => bytes,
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
}
