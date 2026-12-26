//! Import Cell Formats (T826). The files are made here, by `rust_xlsxwriter` or as hand-written XML.

use crate::batch::{ImportMode, PlaceOptions, place_workbook_with};
use crate::excel::{ExcelExportOptions, ExcelImport, ExcelOptions, read_workbook, write_xlsx};
use argos_core::cellformat::{CellFormat, FormatTarget, HAlign, LabelKind, ResolvedStyle, VAlign};
use argos_core::color::Color;
use argos_core::format::NumberFormat;
use argos_core::worksheet_row_sizes::{RowHeight, RowSizes};
use argos_core::{Column, ColumnData, ColumnId, Designation, Project, Worksheet};
use rust_xlsxwriter::{Format, FormatAlign, FormatUnderline, Workbook as XlsxBook};
use std::io::Write;
use std::num::NonZeroU16;
use std::path::{Path, PathBuf};

fn dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-io-styles-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn read(path: &Path) -> ExcelImport {
    read_workbook(path, &ExcelOptions::default()).unwrap()
}

fn without_formats(path: &Path) -> ExcelImport {
    read_workbook(path, &ExcelOptions { cell_formats: false, ..ExcelOptions::default() }).unwrap()
}

fn style<'a>(s: &'a Worksheet, column: usize, row: usize) -> ResolvedStyle<'a> {
    s.cell_format_at(s.columns[column].id, row)
}

fn label<'a>(s: &'a Worksheet, column: usize, kind: LabelKind) -> ResolvedStyle<'a> {
    s.format_index().resolve_label(s, s.columns[column].id, &kind)
}

fn height(sizes: &RowSizes, row: usize) -> Option<u16> {
    sizes.height(row).map(NonZeroU16::get)
}

const YELLOW: Color = Color::rgb(255, 255, 0);
const NAVY: Color = Color::rgb(0, 0, 128);

/// Two label rows and four data rows with formats of every kind that is read.
fn styled_file(path: &Path) {
    let mut book = XlsxBook::new();
    let s = book.add_worksheet();
    let head = Format::new().set_bold().set_background_color(rust_xlsxwriter::Color::RGB(0xFFFF00));
    s.write_string_with_format(0, 0, "Time", &head).unwrap();
    s.write_string_with_format(0, 1, "Signal", &head).unwrap();
    s.write_string(1, 0, "s").unwrap();
    s.write_string_with_format(1, 1, "V", &Format::new().set_italic()).unwrap();
    let fancy = Format::new()
        .set_font_name("Courier New")
        .set_font_size(14)
        .set_italic()
        .set_underline(FormatUnderline::Single)
        .set_font_strikethrough()
        .set_font_color(rust_xlsxwriter::Color::RGB(0x000080))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::Top)
        .set_text_wrap()
        .set_num_format("0.000");
    let grouped = Format::new().set_num_format("#,##0.00").set_align(FormatAlign::Right);
    let black = Format::new().set_font_color(rust_xlsxwriter::Color::RGB(0));
    let black_on_fill = black.clone().set_background_color(rust_xlsxwriter::Color::RGB(0xFFFF00));
    for r in 0..4u32 {
        s.write_number_with_format(2 + r, 0, f64::from(r), &black).unwrap();
    }
    s.write_number_with_format(2, 1, 1.5, &fancy).unwrap();
    s.write_number_with_format(3, 1, 1234.5, &grouped).unwrap();
    s.write_number_with_format(4, 1, 2.5, &black_on_fill).unwrap();
    s.write_number(5, 1, 3.5).unwrap();
    // A styled cell far below the data, and one far to the right, add nothing.
    s.write_blank(500, 0, &head).unwrap();
    s.write_blank(2, 40, &head).unwrap();
    s.set_column_width(1, 20).unwrap();
    s.set_row_height(3, 30).unwrap();
    s.set_row_height(1, 40).unwrap();
    book.save(path).unwrap();
}

#[test]
fn fonts_fills_alignment_numbers_widths_and_heights_come_with_the_values() {
    let dir = dir("all");
    let path = dir.join("styled.xlsx");
    styled_file(&path);
    let got = read(&path);
    assert!(got.warnings.is_empty(), "{:?}", got.warnings);
    let s = &got.workbook.sheets[0];
    assert_eq!((s.columns.len(), s.row_count()), (2, 4));

    let f = style(s, 1, 0);
    assert_eq!((f.font, f.size_pt), (Some("Courier New"), Some(14.0)));
    assert!(f.italic && f.underline && f.strikeout && f.wrap && !f.bold);
    assert_eq!((f.text_color, f.h_align, f.v_align), (Some(NAVY), Some(HAlign::Center), Some(VAlign::Top)));
    assert_eq!(f.number, Some(NumberFormat::Decimal(3)));
    let g = style(s, 1, 1);
    assert_eq!((g.number, g.h_align), (Some(NumberFormat::DecimalGrouped(2)), Some(HAlign::Right)));
    // Black text without a fill stays automatic; on a fill it is the file's.
    assert!(style(s, 0, 0).is_default(), "{:?}", style(s, 0, 0));
    assert_eq!((style(s, 1, 2).text_color, style(s, 1, 2).fill), (Some(Color::BLACK), Some(YELLOW)));
    // A plain cell in the workbook's default font (Calibri 11) has no format at all.
    assert!(style(s, 1, 3).is_default());
    // The label rows took the header rows' formats.
    let l = label(s, 1, LabelKind::LongName);
    assert!(l.bold && l.fill == Some(YELLOW));
    assert!(label(s, 1, LabelKind::Units).italic);
    assert!(label(s, 0, LabelKind::Units).is_default());
    // Widths and heights: the header row's height has no row to go to.
    assert_eq!((s.columns[0].width, s.columns[1].width), (None, Some(20)));
    assert_eq!((0..4).map(|r| height(&s.row_sizes, r)).collect::<Vec<_>>(), [None, Some(40), None, None]);

    // Without the setting, the same values and no format.
    let plain = without_formats(&path);
    let p = &plain.workbook.sheets[0];
    assert!(p.cell_formats.is_empty() && p.row_sizes.is_empty() && p.columns.iter().all(|c| c.width.is_none()));
    assert_eq!(p.columns.len(), s.columns.len());
    for (a, b) in p.columns.iter().zip(&s.columns) {
        assert_eq!((a.numeric(), &a.long_name, &a.units, a.format), (b.numeric(), &b.long_name, &b.units, b.format));
    }
}

#[test]
fn formats_follow_the_cells_through_header_and_row_and_column_choices() {
    let dir = dir("partial");
    let path = dir.join("styled.xlsx");
    styled_file(&path);
    let opts = ExcelOptions {
        rows: crate::ascii::ImportSelection { first: 2, ..Default::default() },
        columns: crate::ascii::ImportSelection { first: 2, ..Default::default() },
        ..ExcelOptions::default()
    };
    let got = read_workbook(&path, &opts).unwrap();
    let s = &got.workbook.sheets[0];
    assert_eq!((s.columns.len(), s.row_count()), (1, 3));
    assert_eq!(style(s, 0, 0).number, Some(NumberFormat::DecimalGrouped(2)));
    assert_eq!(style(s, 0, 1).fill, Some(YELLOW));
    assert_eq!(height(&s.row_sizes, 0), Some(40));
    assert!(label(s, 0, LabelKind::LongName).bold);
    // With no header rows told, the first rows are data and keep their formats as data cells.
    let none = ExcelOptions { header_lines: Some(0), ..ExcelOptions::default() };
    let got = read_workbook(&path, &none).unwrap();
    let s = &got.workbook.sheets[0];
    assert!(style(s, 1, 0).bold && style(s, 1, 0).fill == Some(YELLOW));
    assert!(style(s, 1, 1).italic);
    assert_eq!(style(s, 1, 2).font, Some("Courier New"));
}

#[test]
fn a_large_sheet_in_one_style_is_a_few_records() {
    let dir = dir("large");
    let path = dir.join("large.xlsx");
    let mut book = XlsxBook::new();
    let s = book.add_worksheet();
    let bold = Format::new().set_bold();
    let italic = Format::new().set_italic();
    for r in 0..20_000u32 {
        for c in 0..10u16 {
            s.write_number_with_format(r, c, f64::from(r), &bold).unwrap();
        }
    }
    // A column style and a row style, as Excel writes them for a selected column or row.
    s.set_column_format(12, &italic).unwrap();
    s.write_number(0, 12, 1.0).unwrap();
    s.set_row_format(7, &italic).unwrap();
    s.write_number(7, 11, 1.0).unwrap();
    book.save(&path).unwrap();
    let got = read(&path);
    let s = &got.workbook.sheets[0];
    assert!(s.cell_formats.len() <= 6, "{}", s.cell_formats.len());
    assert!(style(s, 0, 19_999).bold && style(s, 9, 3).bold);
    // The column style holds for rows added later, the cells' own style only for theirs.
    assert!(style(s, 12, 0).italic && style(s, 12, 1_000_000).italic);
    assert!(!style(s, 0, 20_000).bold);
    assert!(style(s, 11, 7).italic && !style(s, 11, 8).italic);
}

#[test]
fn a_thousand_columns_share_their_records() {
    let dir = dir("wide");
    let path = dir.join("wide.xlsx");
    let mut book = XlsxBook::new();
    let s = book.add_worksheet();
    let bold = Format::new().set_bold();
    for r in 0..50u32 {
        for c in 0..1000u16 {
            s.write_number_with_format(r, c, 1.0, &bold).unwrap();
        }
    }
    book.save(&path).unwrap();
    let got = read(&path);
    let s = &got.workbook.sheets[0];
    assert_eq!(s.cell_formats.len(), 1);
    assert!(style(s, 999, 49).bold);
}

/// A workbook written by hand, for what `rust_xlsxwriter` does not write.
fn hand_made(path: &Path, styles: &str, theme: Option<&str>, sheet: &str) {
    const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let mut part = |name: &str, text: String| {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    };
    part(
        "[Content_Types].xml",
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>"#.to_string(),
    );
    part(
        "_rels/.rels",
        format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="{REL}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
        ),
    );
    part(
        "xl/workbook.xml",
        format!(
            r#"<workbook xmlns="{MAIN}" xmlns:r="{REL}"><sheets><sheet name="One" sheetId="1" r:id="rId1"/></sheets></workbook>"#
        ),
    );
    let theme_rel = theme.map_or_else(String::new, |_| {
        format!(r#"<Relationship Id="rId3" Type="{REL}/theme" Target="theme/theme1.xml"/>"#)
    });
    part(
        "xl/_rels/workbook.xml.rels",
        format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/worksheet" Target="/xl/worksheets/sheet1.xml"/><Relationship Id="rId2" Type="{REL}/styles" Target="styles.xml"/>{theme_rel}</Relationships>"#
        ),
    );
    part("xl/styles.xml", styles.to_string());
    if let Some(theme) = theme {
        part("xl/theme/theme1.xml", theme.to_string());
    }
    part("xl/worksheets/sheet1.xml", sheet.to_string());
    zip.finish().unwrap();
}

const THEME: &str = r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:themeElements><a:clrScheme name="x"><a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1><a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="1F497D"/></a:dk2><a:lt2><a:srgbClr val="EEECE1"/></a:lt2><a:accent1><a:srgbClr val="FF0000"/></a:accent1></a:clrScheme></a:themeElements></a:theme>"#;

const STYLES: &str = r#"<x:styleSheet xmlns:x="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<x:numFmts count="1"><x:numFmt numFmtId="164" formatCode="0.0E+00"/></x:numFmts>
<x:fonts><x:font><x:sz val="10"/><x:color theme="1"/><x:name val="Arial"/></x:font>
<x:font><x:b val="0"/><x:strike/><x:u val="none"/><x:sz val="10"/><x:color theme="4" tint="0.5"/><x:name val="Arial"/></x:font>
<x:font><x:sz val="10"/><x:color indexed="12"/><x:name val="Arial"/></x:font>
<x:font><x:sz val="10"/><x:color auto="1"/><x:name val="Arial"/></x:font></x:fonts>
<x:fills><x:fill><x:patternFill patternType="none"/></x:fill><x:fill><x:patternFill patternType="gray125"/></x:fill>
<x:fill><x:patternFill patternType="solid"><x:fgColor theme="0" tint="-0.25"/><x:bgColor indexed="64"/></x:patternFill></x:fill>
<x:fill><x:patternFill patternType="solid"><x:fgColor rgb="FF00FF00"/></x:patternFill></x:fill></x:fills>
<x:cellStyleXfs><x:xf fontId="0"/></x:cellStyleXfs>
<x:cellXfs><x:xf fontId="0" fillId="0" numFmtId="0"/>
<x:xf fontId="1" fillId="2" numFmtId="164"><x:alignment vertical="bottom" horizontal="centerContinuous"/></x:xf>
<x:xf fontId="2" fillId="3" numFmtId="10"><x:alignment vertical="center" horizontal="fill"/></x:xf>
<x:xf fontId="3" fillId="1" numFmtId="0"/></x:cellXfs>
<x:dxfs><x:dxf><x:font><x:b/></x:font></x:dxf></x:dxfs></x:styleSheet>"#;

const SHEET: &str = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<sheetFormatPr defaultRowHeight="12.75"/>
<cols><col min="1" max="1" width="12.7109375" customWidth="1"/><col min="2" max="2" width="30" customWidth="1" hidden="1"/></cols>
<sheetData>
<row r="1" ht="12.75" customHeight="false"><c r="A1" s="1"><v>1</v></c><c r="B1" s="2"><v>2</v></c></row>
<row r="2" ht="25.5"><c r="A2" s="3"><v>3</v></c><c r="B2"><v>4</v></c></row>
<row r="3" ht="60" customHeight="1" hidden="1"><c r="A3"><v>5</v></c><c r="B3"><v>6</v></c></row>
</sheetData></worksheet>"#;

#[test]
fn theme_indexed_tinted_and_automatic_colours_are_read() {
    let dir = dir("theme");
    let path = dir.join("theme.xlsx");
    hand_made(&path, STYLES, Some(THEME), SHEET);
    let got = read(&path);
    assert!(got.warnings.is_empty(), "{:?}", got.warnings);
    let s = &got.workbook.sheets[0];
    assert_eq!(s.row_count(), 3);
    let a = style(s, 0, 0);
    // Accent 1 (red) half way to white, and light 1 (white) a quarter darker.
    assert_eq!(a.text_color, Some(Color::rgb(255, 128, 128)));
    assert_eq!(a.fill, Some(Color::rgb(191, 191, 191)));
    assert!(a.strikeout && !a.bold && !a.underline);
    assert_eq!((a.h_align, a.v_align, a.font, a.size_pt), (Some(HAlign::Center), None, None, None));
    assert_eq!(a.number, Some(NumberFormat::Scientific(1)));
    // Indexed 12 is blue; a percentage has no like display; "fill" is no alignment of Argos's.
    let b = style(s, 1, 0);
    assert_eq!((b.text_color, b.fill), (Some(Color::BLUE), Some(Color::rgb(0, 255, 0))));
    assert_eq!((b.number, b.h_align, b.v_align), (None, None, Some(VAlign::Middle)));
    // Automatic colour and a pattern that is not solid leave the cell alone.
    assert!(style(s, 0, 1).is_default());
    // A width set by hand; the hidden column keeps the worksheet's. A height that differs from the sheet's
    // standard comes even without `customHeight`; a hidden row's does not.
    assert_eq!((s.columns[0].width, s.columns[1].width), (Some(12), None));
    assert_eq!((0..3).map(|r| height(&s.row_sizes, r)).collect::<Vec<_>>(), [None, Some(34), None]);
}

#[test]
fn damaged_styles_give_the_values_and_a_warning() {
    let dir = dir("damaged");
    let good = dir.join("good.xlsx");
    hand_made(&good, STYLES, Some(THEME), SHEET);
    let values = without_formats(&good).workbook.sheets[0].clone();
    let cut = &STYLES[..STYLES.len() / 2];
    let whole = read(&good).workbook.sheets[0].clone();
    for (tag, styles, theme, sheet, said) in [
        ("cut", cut, THEME, SHEET.to_string(), "cell styles were not read"),
        ("theme", STYLES, "<a:theme>", SHEET.to_string(), "theme colours were not read"),
        ("order", STYLES, THEME, SHEET.replace(r#"r="B1""#, r#"r="A1""#), "cell formats were not read"),
    ] {
        let path = dir.join(format!("{tag}.xlsx"));
        hand_made(&path, styles, Some(theme), &sheet);
        let got = match read_workbook(&path, &ExcelOptions::default()) {
            Ok(got) => got,
            Err(e) => panic!("{tag}: {e}"),
        };
        assert!(got.warnings.iter().any(|w| w.contains(said)), "{tag}: {:?}", got.warnings);
        let s = &got.workbook.sheets[0];
        match tag {
            // The sheet itself cannot be read: values only.
            "order" => assert!(s.cell_formats.is_empty() && s.row_sizes.is_empty(), "{tag}"),
            // Only the theme's colours are lost.
            "theme" => {
                let a = style(s, 0, 0);
                assert!(a.strikeout && a.text_color.is_none() && a.fill.is_none(), "{a:?}");
                assert_eq!(style(s, 1, 0).fill, style(&whole, 1, 0).fill);
            }
            _ => assert!(s.cell_formats.is_empty(), "{tag}"),
        }
        if tag != "order" {
            // Widths and heights do not depend on the styles or the theme.
            assert_eq!((s.columns[0].width, height(&s.row_sizes, 1)), (Some(12), Some(34)), "{tag}");
            assert_eq!(s.columns[0].numeric(), values.columns[0].numeric(), "{tag}");
        }
        assert_eq!(s.row_count(), values.row_count(), "{tag}");
        assert_eq!(got.warnings.iter().any(|w| w.contains("date and time cells")), tag == "cut", "{tag}");
    }
}

/// A style that names a font or a fill that is not there loses that part only.
#[test]
fn a_style_that_names_a_missing_font_or_fill_keeps_the_rest() {
    let dir = dir("dangling");
    let good = dir.join("good.xlsx");
    hand_made(&good, STYLES, Some(THEME), SHEET);
    let whole = read(&good).workbook.sheets[0].clone();
    // The first of the other styles is that of A1, the second that of B1.
    let styles = STYLES.replace(r#"fontId="1""#, r#"fontId="99""#).replace(r#"fillId="3""#, r#"fillId="99""#);
    let path = dir.join("dangling.xlsx");
    hand_made(&path, &styles, Some(THEME), SHEET);
    let got = read(&path);
    assert_eq!(got.warnings.len(), 1, "{:?}", got.warnings);
    assert!(got.warnings[0].contains("were read without it (2)"), "{:?}", got.warnings);
    let s = &got.workbook.sheets[0];
    let a = style(s, 0, 0);
    assert!(!a.strikeout && a.text_color.is_none(), "{a:?}");
    assert_eq!(
        (a.fill, a.h_align, a.number),
        (style(&whole, 0, 0).fill, Some(HAlign::Center), style(&whole, 0, 0).number)
    );
    let b = style(s, 1, 0);
    assert_eq!((b.text_color, b.fill, b.v_align), (Some(Color::BLUE), None, Some(VAlign::Middle)));
}

/// An archive whose entry names are written with backslashes gives its formats, and with damaged styles
/// still its values.
#[test]
fn a_workbook_with_backslashes_in_its_entry_names_gives_its_formats() {
    let dir = dir("backslash");
    let good = dir.join("good.xlsx");
    hand_made(&good, STYLES, Some(THEME), SHEET);
    let whole = read(&good).workbook.sheets[0].clone();
    let path = dir.join("backslash.xlsx");
    let backslashed = |name: &str, text| Some((name.replace('/', "\\"), text));
    rewritten(&good, &path, backslashed);
    let got = read(&path);
    assert!(got.warnings.is_empty(), "{:?}", got.warnings);
    let s = &got.workbook.sheets[0];
    assert_eq!(s.cell_formats, whole.cell_formats);
    assert_eq!((s.columns[0].width, height(&s.row_sizes, 1)), (Some(12), Some(34)));
    let cut = dir.join("cut.xlsx");
    hand_made(&cut, &STYLES[..STYLES.len() / 2], Some(THEME), SHEET);
    let path = dir.join("backslashcut.xlsx");
    rewritten(&cut, &path, backslashed);
    let got = read(&path);
    assert!(got.warnings.iter().any(|w| w.contains("cell styles were not read")), "{:?}", got.warnings);
    assert_eq!(got.workbook.sheets[0].columns[0].numeric(), whole.columns[0].numeric());
}

/// `from` written again as `to`, each part renamed and changed by `change`; `None` leaves it out.
fn rewritten(from: &Path, to: &Path, change: impl Fn(&str, String) -> Option<(String, String)>) {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(from).unwrap()).unwrap();
    let mut out = zip::ZipWriter::new(std::fs::File::create(to).unwrap());
    for i in 0..zip.len() {
        let mut part = zip.by_index(i).unwrap();
        let name = part.name().unwrap().to_string();
        let mut text = String::new();
        std::io::Read::read_to_string(&mut part, &mut text).unwrap();
        if let Some((name, text)) = change(&name, text) {
            out.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            out.write_all(text.as_bytes()).unwrap();
        }
    }
    out.finish().unwrap();
}

/// Workbooks that the value reader takes: the formats are read from them too, without a warning.
#[test]
fn a_workbook_laid_out_another_way_gives_its_formats() {
    let dir = dir("layout");
    let good = dir.join("good.xlsx");
    hand_made(&good, STYLES, Some(THEME), SHEET);
    let whole = read(&good).workbook.sheets[0].clone();
    let same = |name: &str, text: String| Some((name.to_string(), text));
    for tag in ["main", "prefix", "case", "nostyles"] {
        let path = dir.join(format!("{tag}.xlsx"));
        rewritten(&good, &path, |name, text| match (tag, name) {
            ("main", "xl/workbook.xml") => Some(("xl/workbook2.xml".into(), text)),
            ("main", "xl/_rels/workbook.xml.rels") => Some(("xl/_rels/workbook2.xml.rels".into(), text)),
            ("main", "_rels/.rels") => same(name, text.replace("xl/workbook.xml", "xl/workbook2.xml")),
            ("prefix", "xl/workbook.xml") => {
                same(name, text.replace("xmlns:r=", "xmlns:d3p1=").replace("r:id=", "d3p1:id="))
            }
            ("case", "xl/styles.xml") => Some(("xl/Styles.xml".into(), text)),
            ("nostyles", "xl/styles.xml") => None,
            ("nostyles", "xl/_rels/workbook.xml.rels") => {
                same(name, text.replace("relationships/styles", "relationships/none"))
            }
            _ => same(name, text),
        });
        let got = read(&path);
        assert!(got.warnings.is_empty(), "{tag}: {:?}", got.warnings);
        let s = &got.workbook.sheets[0];
        assert_eq!((s.columns[0].width, height(&s.row_sizes, 1)), (Some(12), Some(34)), "{tag}");
        if tag == "nostyles" {
            assert!(s.cell_formats.is_empty(), "{tag}");
        } else {
            assert_eq!(style(s, 0, 0), style(&whole, 0, 0), "{tag}");
        }
    }
    // A theme the relationships name and the file does not hold: only its colours are lost.
    let path = dir.join("thememissing.xlsx");
    rewritten(&good, &path, |name, text| (name != "xl/theme/theme1.xml").then(|| (name.to_string(), text)));
    let got = read(&path);
    assert_eq!(got.warnings.len(), 1, "{:?}", got.warnings);
    assert!(got.warnings[0].contains("theme colours were not read"), "{:?}", got.warnings);
    assert!(style(&got.workbook.sheets[0], 0, 0).strikeout);
}

#[test]
fn an_overlong_font_name_is_not_taken() {
    let dir = dir("longfont");
    let path = dir.join("long.xlsx");
    let long = format!(
        r#"<x:name val="{}"/></x:font>
<x:font><x:sz val="10"/><x:color indexed="12"/>"#,
        "n".repeat(200_000)
    );
    // The second font, that of the cell A1.
    let styles = STYLES.replacen(
        r#"<x:name val="Arial"/></x:font>
<x:font><x:sz val="10"/><x:color indexed="12"/>"#,
        &long,
        1,
    );
    assert_ne!(styles, STYLES);
    hand_made(&path, &styles, Some(THEME), SHEET);
    let s = &read(&path).workbook.sheets[0];
    let a = style(s, 0, 0);
    assert!(a.strikeout && a.font.is_none(), "the rest of the font is read");
    assert!(s.cell_formats.iter().all(|r| r.style.font.is_none()));
}

/// New Rows: a column style of the first file runs to the end of its column in that file, not on over the
/// rows of the next one.
#[test]
fn new_rows_do_not_take_the_column_style_of_the_file_above() {
    let dir = dir("colstyle");
    let red = dir.join("red.xlsx");
    let plain = dir.join("plain.xlsx");
    for (path, styled) in [(&red, true), (&plain, false)] {
        let mut book = XlsxBook::new();
        let s = book.add_worksheet();
        let fill = Format::new().set_background_color(rust_xlsxwriter::Color::RGB(0xFF0000));
        if styled {
            s.set_column_format(1, &fill).unwrap();
        }
        for r in 0..5u32 {
            s.write_number(r, 0, f64::from(r)).unwrap();
            if styled {
                s.write_number_with_format(r, 1, f64::from(r), &fill).unwrap();
            } else {
                s.write_number(r, 1, f64::from(r)).unwrap();
            }
        }
        book.save(path).unwrap();
    }
    let mut p = Project::new();
    let options = PlaceOptions::default();
    let first = place_workbook_with(&mut p, read(&red).workbook, ImportMode::NewBook, None, options);
    let target = Some(crate::batch::Target { book: first.book, sheet: 0 });
    let id = p.workbook(first.book).unwrap().sheets[0].columns[1].id;
    assert!(p.workbook(first.book).unwrap().sheets[0].cell_format_at(id, 100).fill.is_some(), "open before");
    place_workbook_with(&mut p, read(&plain).workbook, ImportMode::NewRows, target, options);
    let sheet = &p.workbook(first.book).unwrap().sheets[0];
    assert_eq!(sheet.row_count(), 10);
    assert!((0..5).all(|r| style(sheet, 1, r).fill.is_some()));
    assert!((5..12).all(|r| style(sheet, 1, r).is_default()), "{:?}", sheet.cell_formats);
}

/// An Argos sheet with formats of every kind the file can carry.
fn argos_sheet() -> Worksheet {
    let mut s = Worksheet::new("Data");
    for (i, long) in [(1u64, "Time"), (2, "Signal"), (3, "Noise")] {
        let designation = if i == 1 { Designation::X } else { Designation::Y };
        let mut c =
            Column::new(ColumnId(i), ["A", "B", "C"][i as usize - 1], designation, ColumnData::numeric(vec![1.0; 6]));
        c.long_name = long.to_string();
        c.units = "V".to_string();
        s.columns.push(c);
    }
    s.columns[1].width = Some(15);
    let all = vec![ColumnId(1), ColumnId(2)];
    s.apply_cell_format(
        FormatTarget::whole_columns(vec![ColumnId(2)]),
        CellFormat { fill: Some(YELLOW), bold: Some(true), ..Default::default() },
    );
    s.apply_cell_format(
        FormatTarget::cells(all.clone(), 1, Some(2)),
        CellFormat {
            font: Some("Courier New".into()),
            size_pt: Some(12.0),
            italic: Some(true),
            underline: Some(true),
            strikeout: Some(true),
            text_color: Some(NAVY),
            h_align: Some(HAlign::Center),
            v_align: Some(VAlign::Top),
            wrap: Some(true),
            number: Some(NumberFormat::Scientific(2)),
            ..Default::default()
        },
    );
    s.apply_cell_format(
        FormatTarget::label_rows(vec![ColumnId(1)], vec![LabelKind::Units]),
        CellFormat { v_align: Some(VAlign::Middle), text_color: Some(Color::RED), ..Default::default() },
    );
    s.row_sizes.set_runs(&[(2..4, NonZeroU16::new(37))]);
    s
}

fn same_look(a: &Worksheet, b: &Worksheet) {
    assert_eq!(a.columns.len(), b.columns.len());
    for c in 0..a.columns.len() {
        assert_eq!(a.columns[c].width, b.columns[c].width, "column {c}");
        for r in 0..a.row_count() {
            assert_eq!(style(a, c, r), style(b, c, r), "column {c} row {r}");
        }
        for kind in [LabelKind::LongName, LabelKind::Units] {
            assert_eq!(label(a, c, kind.clone()), label(b, c, kind), "column {c}");
        }
    }
    for r in 0..a.row_count() {
        assert_eq!(height(&a.row_sizes, r), height(&b.row_sizes, r), "row {r}");
    }
}

#[test]
fn an_export_imports_again_with_the_same_look() {
    let dir = dir("round");
    let s = argos_sheet();
    let path = dir.join("round.xlsx");
    write_xlsx(&[&s], &path, &ExcelExportOptions::default()).unwrap();
    let got = read(&path);
    assert!(got.warnings.is_empty(), "{:?}", got.warnings);
    same_look(&s, &got.workbook.sheets[0]);
    // And once more from what was read.
    let again = dir.join("again.xlsx");
    write_xlsx(&[&got.workbook.sheets[0]], &again, &ExcelExportOptions::default()).unwrap();
    same_look(&s, &read(&again).workbook.sheets[0]);
}

#[test]
fn every_import_mode_brings_the_formats_to_their_cells() {
    let dir = dir("modes");
    let path = dir.join("round.xlsx");
    let source = argos_sheet();
    write_xlsx(&[&source], &path, &ExcelExportOptions::default()).unwrap();
    for mode in [ImportMode::NewBook, ImportMode::NewSheet, ImportMode::ReplaceSheet, ImportMode::NewColumns] {
        let mut p = Project::new();
        let first = place_workbook_with(
            &mut p,
            without_formats(&path).workbook,
            ImportMode::NewBook,
            None,
            PlaceOptions::default(),
        );
        let target = Some(crate::batch::Target { book: first.book, sheet: 0 });
        let placed = place_workbook_with(&mut p, read(&path).workbook, mode, target, PlaceOptions::default());
        let sheet = &p.workbook(placed.book).unwrap().sheets[placed.sheet];
        let from = if mode == ImportMode::NewColumns { 3 } else { 0 };
        for c in 0..3 {
            for r in 0..6 {
                assert_eq!(style(sheet, from + c, r), style(&source, c, r), "{mode:?} column {c} row {r}");
            }
            assert_eq!(sheet.columns[from + c].width, source.columns[c].width, "{mode:?}");
        }
    }
    // New rows: the appended cells keep their formats below the rows there.
    let mut p = Project::new();
    let first = place_workbook_with(
        &mut p,
        without_formats(&path).workbook,
        ImportMode::NewBook,
        None,
        PlaceOptions::default(),
    );
    let target = Some(crate::batch::Target { book: first.book, sheet: 0 });
    place_workbook_with(&mut p, read(&path).workbook, ImportMode::NewRows, target, PlaceOptions::default());
    let sheet = &p.workbook(first.book).unwrap().sheets[0];
    assert_eq!(sheet.row_count(), 12);
    assert_eq!((height(&sheet.row_sizes, 2), height(&sheet.row_sizes, 8)), (None, Some(37)));
    for c in 0..3 {
        for r in 0..6 {
            assert!(style(sheet, c, r).is_default());
            assert_eq!(style(sheet, c, 6 + r), style(&source, c, r), "column {c} row {r}");
        }
    }
}

#[test]
fn re_import_replaces_the_files_formats_and_keeps_the_users() {
    let dir = dir("again");
    let path = dir.join("round.xlsx");
    let mut source = argos_sheet();
    write_xlsx(&[&source], &path, &ExcelExportOptions::default()).unwrap();
    let mut p = Project::new();
    let book = p.adopt_workbook(read(&path).workbook);
    let sheet = &mut p.workbook_mut(book).unwrap().sheets[0];
    // The user's own: a fill over the file's, a green cell, a wider column and a higher row.
    let ids: Vec<ColumnId> = sheet.columns.iter().map(|c| c.id).collect();
    let green = Color::rgb(0, 200, 0);
    let user = CellFormat { fill: Some(green), ..Default::default() };
    sheet.apply_cell_format(FormatTarget::cells(vec![ids[1], ids[2]], 0, Some(0)), user);
    sheet.columns[1].width = Some(22);
    sheet.row_sizes.replace(0..1, vec![RowHeight { rows: 0..1, pixels: NonZeroU16::new(50).unwrap() }]);
    // The file changes: the yellow column turns navy.
    source.cell_formats = Default::default();
    source.apply_cell_format(
        FormatTarget::whole_columns(vec![ColumnId(2)]),
        CellFormat { fill: Some(NAVY), ..Default::default() },
    );
    write_xlsx(&[&source], &path, &ExcelExportOptions::default()).unwrap();
    p.replace_book_data(book, &read(&path).workbook).unwrap();
    let sheet = &p.workbook(book).unwrap().sheets[0];
    assert_eq!(style(sheet, 1, 0).fill, Some(green), "the user's stays on top");
    assert_eq!(style(sheet, 2, 0).fill, Some(green));
    assert_eq!(style(sheet, 1, 4).fill, Some(NAVY), "the file's is the file's as it is now");
    assert!(!style(sheet, 1, 4).bold && !style(sheet, 1, 1).italic);
    assert_eq!(sheet.columns[1].width, Some(22));
    assert_eq!(height(&sheet.row_sizes, 0), Some(50));
    // Read again without formats: the file's go, the user's stay.
    p.replace_book_data(book, &without_formats(&path).workbook).unwrap();
    let sheet = &p.workbook(book).unwrap().sheets[0];
    assert_eq!(style(sheet, 1, 0).fill, Some(green));
    assert_eq!(style(sheet, 1, 4).fill, None);
}

#[test]
fn an_xls_file_gives_values_only_and_old_options_read_formats() {
    let xls = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/excel/legacy.xls");
    let got = read(&xls);
    assert!(got.workbook.sheets.iter().all(|s| s.cell_formats.is_empty() && s.row_sizes.is_empty()));
    assert!(!got.warnings.iter().any(|w| w.contains("format")), "{:?}", got.warnings);
    let old: ExcelOptions = serde_json::from_str("{}").unwrap();
    assert!(old.cell_formats);
}

#[test]
fn colours_with_a_tint_follow_the_hsl_lightness() {
    use super::tinted;
    assert_eq!(tinted(Color::rgb(79, 129, 189), 0.0), Color::rgb(79, 129, 189));
    assert_eq!(tinted(Color::BLACK, 0.5), Color::rgb(128, 128, 128));
    assert_eq!(tinted(Color::WHITE, -0.5), Color::rgb(128, 128, 128));
    assert_eq!(tinted(Color::RED, 1.0), Color::WHITE);
    assert_eq!(tinted(Color::RED, -1.0), Color::BLACK);
}
