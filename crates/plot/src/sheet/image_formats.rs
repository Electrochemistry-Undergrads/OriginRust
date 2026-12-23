//! Worksheet export uses the same raster and vector writers as graph export.
use crate::{PlotError, RasterOptions, Rect, SizeUnit, SystemFonts, emf, eps, psd, raster, svg};
use argos_core::Worksheet;
use argos_core::sheet_print::SheetImageSelection;

/// The worksheet picture in a lowercase extension (without a dot), at `dpi` for raster formats.
/// EPS and EMF use the worksheet scene at its original size. Additional rasters use
/// the graph encoder defaults.
pub fn sheet_image_bytes(sheet: &Worksheet, ext: &str, dpi: f64) -> Result<Vec<u8>, PlotError> {
    image_bytes(sheet, None, ext, dpi)
}

/// A picture of the selected data cells, using the same encoders as the whole worksheet.
pub fn sheet_selection_image_bytes(
    sheet: &Worksheet,
    selection: &SheetImageSelection,
    ext: &str,
    dpi: f64,
) -> Result<Vec<u8>, PlotError> {
    image_bytes(sheet, Some(selection), ext, dpi)
}

/// Export Worksheet as Image's Image Size group: the unit, which side is given (Rescaling) and its value; `None` is
/// Auto (the picture's own size).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SheetImageSize {
    pub unit: SizeUnit,
    pub by_height: bool,
    pub value: Option<f64>,
}

/// Resolution, size and the raster choices of a worksheet picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetImageSettings {
    pub dpi: f64,
    pub size: SheetImageSize,
    pub raster: RasterOptions,
}

/// The size of a picture that is `natural` points large: its width and height in pixels at `dpi`.
///
/// Origin's rule, reproduced on every `expWks` case measured (workbook-model 13k.5): the side not given follows the
/// proportions and is rounded to two decimals in the unit of the size; page ratio scales both sides unrounded; the
/// pixels are the inches times the DPI cut off to a whole number.
pub fn sheet_picture_size(natural: (f64, f64), size: SheetImageSize, dpi: f64) -> (u32, u32) {
    let (w0, h0) = (natural.0 / 72.0, natural.1 / 72.0);
    let (given, other) = if size.by_height { (h0, w0) } else { (w0, h0) };
    let cut = |inches: f64, unit_is_pixel: bool| {
        let pixels = if unit_is_pixel { inches } else { inches * dpi };
        (pixels + 1e-7).floor().clamp(1.0, f64::from(u32::MAX)) as u32
    };
    let round2 = |v: f64| (v * 100.0).round() / 100.0;
    let (first, second) = match size.value {
        None => (cut(given, false), cut(other, false)),
        Some(v) => match size.unit {
            SizeUnit::PageRatio => (cut(given * v / 100.0, false), cut(other * v / 100.0, false)),
            SizeUnit::Inch => (cut(v, false), cut(round2(v * other / given), false)),
            SizeUnit::Cm => (cut(v / 2.54, false), cut(round2(v * other / given) / 2.54, false)),
            SizeUnit::Pixel => (cut(v, true), cut(round2(v * other / given), true)),
        },
    };
    if size.by_height { (second, first) } else { (first, second) }
}

/// The picture of the sheet (or of `selection`) by the extension `ext`, at the size and with the raster choices of
/// `settings`. A vector format is scaled to the size, text and lines included.
pub fn sheet_image_bytes_with(
    sheet: &Worksheet,
    selection: Option<&SheetImageSelection>,
    ext: &str,
    settings: &SheetImageSettings,
) -> Result<Vec<u8>, PlotError> {
    let dpi = settings.dpi;
    if !(dpi.is_finite() && dpi > 0.0) {
        return Err(PlotError::Size(format!("the resolution must be a positive number, not {dpi}")));
    }
    if settings.size.value.is_some_and(|v| !(v.is_finite() && v > 0.0)) {
        return Err(PlotError::Size("the image size must be a positive number".into()));
    }
    let scene = super::sheet_image_scene(sheet, selection)?;
    let natural = (scene.width, scene.height);
    let (w, h) = sheet_picture_size(natural, settings.size, dpi);
    if raster::is_raster_ext(ext) {
        let image = raster::rasterise_exact(&svg::write_svg(&scene), w, h, SystemFonts::shared(), max_side(ext))?;
        return raster::encode_raster(&image, ext, dpi, &settings.raster);
    }
    let scale = match settings.size.value {
        None => 1.0,
        Some(_) if settings.size.by_height => f64::from(h) / dpi * 72.0 / natural.1,
        Some(_) => f64::from(w) / dpi * 72.0 / natural.0,
    };
    let view = Rect { x: 0.0, y: 0.0, w: natural.0, h: natural.1 };
    let scaled = || svg::write_svg_view(&scene, view, scale);
    match ext {
        "pdf" => raster::to_pdf(&scaled(), SystemFonts::shared()),
        "svg" => Ok(scaled().into_bytes()),
        "eps" => Ok(eps::write_eps(&scene, scale).bytes),
        "emf" => Ok(emf::write_emf(&scene, scale, SystemFonts::shared())),
        _ => Err(unsupported(ext)),
    }
}

/// The longest side a raster format can store, where it is short.
fn max_side(ext: &str) -> Option<u32> {
    match ext {
        "psd" => Some(psd::MAX_DIMENSION),
        "jpg" | "jpeg" | "gif" | "tga" => Some(u32::from(u16::MAX)),
        // PCX stores an even bytes-per-plane row length in u16. Use a common safe side cap.
        "pcx" => Some(u32::from(u16::MAX - 1)),
        _ => None,
    }
}

fn unsupported(ext: &str) -> PlotError {
    PlotError::Image(format!(
        "worksheet pictures support PNG, PDF, SVG, EPS, EMF, JPEG, TIFF, BMP, GIF, TGA, PCX or PSD, not .{ext}"
    ))
}

fn image_bytes(
    sheet: &Worksheet,
    selection: Option<&SheetImageSelection>,
    ext: &str,
    dpi: f64,
) -> Result<Vec<u8>, PlotError> {
    let scene = || super::sheet_image_scene(sheet, selection);
    let svg = || scene().map(|scene| svg::write_svg(&scene));
    match ext {
        "png" => super::sheet_png_from_svg(&svg()?, dpi),
        "pdf" => raster::to_pdf(&svg()?, SystemFonts::shared()),
        "svg" => svg().map(String::into_bytes),
        "eps" => Ok(eps::write_eps(&scene()?, 1.0).bytes),
        "emf" => Ok(emf::write_emf(&scene()?, 1.0, SystemFonts::shared())),
        e if raster::is_raster_ext(e) => {
            let svg = svg()?;
            let image = raster::rasterise_with_limit(&svg, dpi / 72.0, SystemFonts::shared(), max_side(e))?;
            raster::encode_raster(&image, e, dpi, &RasterOptions::default())
        }
        _ => Err(unsupported(ext)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use argos_core::{Column, ColumnData, Designation, ids::ColumnId};
    use std::io::Cursor;

    fn sheet() -> Worksheet {
        let mut sheet = Worksheet::new("Images");
        let mut c = Column::new(ColumnId(1), "A", Designation::Y, ColumnData::numeric(vec![2.5, 4.5]));
        c.long_name = "Current".into();
        c.units = "mA".into();
        sheet.columns.push(c);
        sheet
    }

    #[test]
    fn eps_and_emf_contain_worksheet_text_at_the_original_extent() {
        let sheet = sheet();
        let (width, height) = super::super::sheet_image_size(&sheet).unwrap();
        let eps = String::from_utf8(sheet_image_bytes(&sheet, "eps", 300.0).unwrap()).unwrap();
        assert!(eps.starts_with("%!PS-Adobe-3.0 EPSF-3.0\n"));
        assert!(eps.contains(&format!("%%BoundingBox: 0 0 {} {}", width.ceil(), height.ceil())));
        for text in ["Current", "mA", "2.5", "4.5"] {
            assert!(eps.contains(&format!("({text})")), "{text}");
        }
        assert!(!eps.contains("(A\\(Y\\))"));

        let emf = sheet_image_bytes(&sheet, "emf", 300.0).unwrap();
        let word = |offset| u32::from_le_bytes(emf[offset..offset + 4].try_into().unwrap());
        assert_eq!(word(0), 1, "EMR_HEADER");
        assert_eq!(&emf[40..44], b" EMF");
        assert_eq!(word(48) as usize, emf.len());
        let hundredths_mm = |points: f64| (points * 2540.0 / 72.0).round() as u32;
        assert_eq!((word(32), word(36)), (hundredths_mm(width), hundredths_mm(height)));
        for text in ["Current", "mA", "2.5", "4.5"] {
            let utf16: Vec<_> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
            assert!(emf.windows(utf16.len()).any(|window| window == utf16), "{text}");
        }
        assert_eq!(emf, sheet_image_bytes(&sheet, "emf", 96.0).unwrap(), "vector size is independent of DPI");
    }

    #[test]
    fn worksheet_png_uses_the_saved_cell_measurements() {
        use argos_core::sheet_view::CellMeasurements;

        let mut sheet = sheet();
        let extent = |sheet: &Worksheet| {
            let png = sheet_image_bytes(sheet, "png", 96.0).unwrap();
            let reader = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
            (reader.info().width, reader.info().height)
        };
        let before = extent(&sheet);
        sheet.view.cell_measurements = CellMeasurements { row_height: Some(200), column_width: Some(200) };
        let after = extent(&sheet);
        assert!((i64::from(after.0) - 2 * i64::from(before.0)).abs() <= 2);
        assert!(after.1 > before.1 && after.1 < 2 * before.1, "the label rows retain their height");

        sheet.view.cell_measurements.row_height = Some(10);
        let short = extent(&sheet);
        sheet.columns[0].data = ColumnData::numeric(Vec::new());
        assert!(short.1 > extent(&sheet).1, "rows still occupy space when their text is clipped");
    }

    #[test]
    fn worksheet_rasters_have_the_same_dimensions_as_the_existing_png() {
        let sheet = sheet();
        let png = super::super::sheet_image_png(&sheet, 96.).unwrap();
        let reader = png::Decoder::new(Cursor::new(&png)).read_info().unwrap();
        let expected = (reader.info().width, reader.info().height);
        for ext in ["jpg", "jpeg", "tif", "tiff", "bmp", "gif", "tga", "pcx", "psd"] {
            let bytes = sheet_image_bytes(&sheet, ext, 96.).unwrap();
            let le16 = |i| u32::from(u16::from_le_bytes(bytes[i..i + 2].try_into().unwrap()));
            let le32 = |i| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
            let be32 = |i| u32::from_be_bytes(bytes[i..i + 4].try_into().unwrap());
            let actual = match ext {
                "jpg" | "jpeg" | "gif" => {
                    let image = image::load_from_memory(&bytes).unwrap();
                    (image.width(), image.height())
                }
                "tif" | "tiff" => tiff::decoder::Decoder::new(Cursor::new(&bytes)).unwrap().dimensions().unwrap(),
                "bmp" => {
                    assert!(bytes.starts_with(b"BM"));
                    (le32(18), le32(22))
                }
                "tga" => {
                    assert_eq!(bytes[2], 2, "uncompressed true-colour TGA");
                    (le16(12), le16(14))
                }
                "pcx" => {
                    assert_eq!(&bytes[..3], &[10, 5, 1]);
                    (le16(8) - le16(4) + 1, le16(10) - le16(6) + 1)
                }
                "psd" => {
                    assert!(bytes.starts_with(b"8BPS"));
                    (be32(18), be32(14))
                }
                _ => unreachable!(),
            };
            assert_eq!(actual, expected, "{ext} must keep the worksheet picture's extent");
        }
    }

    #[test]
    fn existing_png_pdf_and_svg_routes_stay_fixed() {
        let sheet = sheet();
        assert_eq!(sheet_image_bytes(&sheet, "png", 96.).unwrap(), super::super::sheet_image_png(&sheet, 96.).unwrap());
        assert_eq!(
            sheet_image_bytes(&sheet, "svg", 0.).unwrap(),
            super::super::sheet_image_svg(&sheet).unwrap().as_bytes()
        );
        assert!(sheet_image_bytes(&sheet, "pdf", 0.).unwrap().starts_with(b"%PDF"));
    }

    #[test]
    fn selected_worksheet_image_uses_visible_styled_cells_at_their_original_positions() {
        use argos_core::Color;
        use argos_core::cellformat::{CellFormat, FormatTarget};
        use argos_core::rowfilter::RowFilter;

        let mut sheet = sheet();
        sheet.columns[0].data = ColumnData::numeric(vec![10.0, 20.0, 30.0]);
        let mut hidden = Column::new(ColumnId(2), "B", Designation::Y, ColumnData::numeric(vec![40.0, 50.0, 60.0]));
        hidden.hidden = true;
        sheet.columns.push(hidden);
        sheet.columns.push(Column::new(ColumnId(3), "C", Designation::Y, ColumnData::numeric(vec![70.0, 80.0, 90.0])));
        sheet.columns.push(Column::new(
            ColumnId(4),
            "D",
            Designation::Y,
            ColumnData::numeric(vec![100.0, 110.0, 120.0]),
        ));
        sheet.apply_cell_format(
            FormatTarget::cells(vec![ColumnId(1)], 2, Some(2)),
            CellFormat { text_color: Some(Color::RED), ..Default::default() },
        );
        sheet.filter = Some(RowFilter { condition: "test".into(), enabled: true, keep: vec![true, false, true] });
        let selection = SheetImageSelection {
            columns: [ColumnId(1), ColumnId(2), ColumnId(4)].into(),
            rows: 1..3,
            only_rows: None,
            label_rows: false,
        };
        let svg = String::from_utf8(sheet_selection_image_bytes(&sheet, &selection, "svg", 96.0).unwrap()).unwrap();
        assert!(
            svg.lines().any(|line| line.to_ascii_lowercase().contains("#ff0000") && line.contains(">30</text>")),
            "{svg}"
        );
        assert!(svg.contains(">120</text>"));
        for omitted in [">20</text>", ">60</text>", ">90</text>", ">Current</text>"] {
            assert!(!svg.contains(omitted), "{omitted}");
        }
        let png = sheet_selection_image_bytes(&sheet, &selection, "png", 96.0).unwrap();
        let whole = sheet_image_bytes(&sheet, "png", 96.0).unwrap();
        let extent = |png| {
            let decoder = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
            (decoder.info().width, decoder.info().height)
        };
        let (width, height) = extent(png);
        let (whole_width, whole_height) = extent(whole);
        assert!(width < whole_width && height < whole_height);
        let filtered = SheetImageSelection { rows: 1..2, ..selection };
        assert!(sheet_selection_image_bytes(&sheet, &filtered, "png", 96.0).is_err());
    }

    #[test]
    fn picture_sizes_follow_the_measured_expwks_cases() {
        // Origin's own picture of the test book: 2.305 x 6.21 inch.
        let natural = (2.305 * 72.0, 6.21 * 72.0);
        let at = |unit, value: Option<f64>, dpi| {
            sheet_picture_size(natural, SheetImageSize { unit, by_height: false, value }, dpi)
        };
        use SizeUnit::{Cm, Inch, PageRatio, Pixel};
        for (got, want) in [
            (at(Inch, None, 300.0), (691, 1863)),
            (at(Inch, None, 100.0), (230, 621)),
            (at(Inch, None, 600.0), (1383, 3726)),
            (at(Inch, Some(4.0), 300.0), (1200, 3234)),
            (at(Inch, Some(4.0), 100.0), (400, 1078)),
            (at(Cm, Some(4.0), 300.0), (472, 1273)),
            (at(Cm, Some(4.0), 600.0), (944, 2546)),
            (at(Pixel, Some(1000.0), 300.0), (1000, 2694)),
            (at(Pixel, Some(1000.0), 100.0), (1000, 2694)),
            (at(Pixel, Some(100.0), 300.0), (100, 269)),
            (at(PageRatio, Some(50.0), 300.0), (345, 931)),
            (at(PageRatio, Some(50.0), 100.0), (115, 310)),
            (at(PageRatio, Some(100.0), 300.0), (691, 1863)),
            (at(PageRatio, Some(200.0), 300.0), (1383, 3726)),
        ] {
            assert_eq!(got, want);
        }
    }

    #[test]
    fn a_sized_picture_has_that_many_pixels_and_vectors_are_scaled() {
        let sheet = sheet();
        let settings = |value| SheetImageSettings {
            dpi: 300.0,
            size: SheetImageSize { unit: SizeUnit::Pixel, by_height: false, value },
            raster: RasterOptions::default(),
        };
        let png = sheet_image_bytes_with(&sheet, None, "png", &settings(Some(200.0))).unwrap();
        let reader = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
        assert_eq!(reader.info().width, 200);
        let (width, _) = super::super::sheet_image_size(&sheet).unwrap();
        let svg = sheet_image_bytes_with(&sheet, None, "svg", &settings(Some(width / 72.0 * 300.0 * 2.0))).unwrap();
        let svg = String::from_utf8(svg).unwrap();
        // The vector is scaled to the whole pixels of that size at the DPI.
        let pt = (width / 72.0 * 300.0 * 2.0 + 1e-7).floor() / 300.0 * 72.0;
        let want = format!("width=\"{}pt\"", (pt * 1000.0).round() / 1000.0);
        assert!(svg.contains(&want), "{want}: {}", &svg[..200]);
        assert!(sheet_image_bytes_with(&sheet, None, "png", &settings(Some(0.0))).is_err());
    }

    #[test]
    fn a_picture_leaves_the_cells_outside_the_columns_begin_and_end_blank() {
        // Origin expWks: B with data range rows 3 to 5 shows 30, 40 and 50 only.
        let mut sheet = sheet();
        sheet.columns[0].data = ColumnData::numeric(vec![10.0, 20.0, 30.0, 40.0, 50.0, 60.0]);
        sheet.columns[0].data_range = Some(argos_core::data_range::DataRange { begin: 2, end: Some(4) });
        let svg = String::from_utf8(sheet_image_bytes(&sheet, "svg", 96.0).unwrap()).unwrap();
        for cell in [">30<", ">40<", ">50<"] {
            assert!(svg.contains(cell), "{cell}");
        }
        for cell in [">10<", ">20<", ">60<"] {
            assert!(!svg.contains(cell), "{cell}");
        }
    }

    #[test]
    fn a_picture_leaves_out_the_label_rows_the_sheet_hides() {
        // Origin expWks, Whole and Visible: with only Long Name shown, the units and comments are not drawn.
        let mut sheet = sheet();
        sheet.columns[0].comments = "note".into();
        sheet.view.units = false;
        sheet.view.comments = false;
        let visible =
            SheetImageSelection { columns: [ColumnId(1)].into(), rows: 0..2, only_rows: None, label_rows: true };
        for selection in [None, Some(&visible)] {
            let svg = String::from_utf8(image_bytes(&sheet, selection, "svg", 96.0).unwrap()).unwrap();
            assert!(svg.contains(">Current<"));
            for hidden in [">mA<", ">note<"] {
                assert!(!svg.contains(hidden), "{hidden}");
            }
        }
    }

    #[test]
    fn unsupported_types_and_bad_or_excessive_raster_sizes_fail_before_encoding() {
        let sheet = sheet();
        for ext in ["wmf", "ai", "dxf", "cgm", "unknown"] {
            assert!(sheet_image_bytes(&sheet, ext, 96.).is_err(), "{ext}");
        }
        for ext in ["png", "jpg", "tif", "bmp", "gif", "tga", "pcx", "psd"] {
            for dpi in [0., -1., f64::NAN, f64::INFINITY, 1e12] {
                assert!(sheet_image_bytes(&sheet, ext, dpi).is_err(), "{ext} at {dpi}");
            }
        }
        for ext in ["jpg", "gif", "tga", "pcx", "psd"] {
            let error = sheet_image_bytes(&sheet, ext, 1e9).unwrap_err().to_string();
            assert!(error.contains("per dimension"), "{ext}: {error}");
        }
    }
}
