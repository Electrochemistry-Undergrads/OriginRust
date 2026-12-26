//! Cell formats of an `.xlsx` sheet (Import Cell Formats, T826): fonts, fills, alignment, wrap text,
//! simple number formats, column widths and row heights. The values come from `calamine`, which gives no
//! styles, so `styles.xml`, the theme and the sheet's own XML are read here (ECMA-376, the `.xlsx`
//! format). Formats are an addition: anything that cannot be read leaves the values as they are, with a
//! warning. What is mapped to what is in `docs/spec/import-excel.md` 7b.

use argos_core::cellformat::{CellFormat, FormatRange, FormatTarget, HAlign, LabelKind, VAlign};
use argos_core::color::Color;
use argos_core::format::NumberFormat;
use argos_core::worksheet_row_sizes::RowSizes;
use argos_core::{ColumnId, Worksheet};
use quick_xml::XmlVersion;
use quick_xml::events::{BytesStart, Event};
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::num::NonZeroU16;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

/// More format ranges than this on one sheet are not kept (a sheet formatted cell by cell).
const MAX_RANGES: usize = 200_000;
/// More stretches of equally styled cells than this are not collected.
const MAX_RUNS: usize = 4_000_000;
/// The most fonts, fills and cell styles that are read.
const MAX_STYLES: usize = 100_000;
/// A longer font name is not taken (Excel's own limit is 31 characters). Every style and record that has the
/// font copies its name.
const MAX_FONT_NAME: usize = 255;

/// Where the cells of an imported worksheet were in the Excel sheet. Rows and columns count from 0.
pub(super) struct Places {
    /// The Excel row of each data row.
    pub rows: Vec<usize>,
    /// The Excel column of each worksheet column.
    pub columns: Vec<usize>,
    /// The Excel rows that became label rows.
    pub labels: Vec<(usize, LabelKind)>,
}

/// The styles of one file, ready to give the format of its sheets.
pub(super) struct StyleBook {
    zip: zip::ZipArchive<std::fs::File>,
    /// Part name of each sheet, by lower-case sheet name.
    sheets: HashMap<String, String>,
    /// The formats that differ, the first one empty.
    formats: Vec<CellFormat>,
    /// The format of each cell style (`s="n"`), an index into `formats`.
    of_style: Vec<u32>,
    /// What could not be read while the rest was, as warnings.
    pub(super) notes: Vec<String>,
}

type Result_<T> = Result<T, String>;

/// One XML part, read event by event; a part that ends before its root element does is an error.
fn walk<R: BufRead>(input: R, mut see: impl FnMut(&Event) -> Result_<()>) -> Result_<()> {
    let mut reader = quick_xml::Reader::from_reader(input);
    let mut buf = Vec::new();
    let mut depth = 0usize;
    let mut roots = 0usize;
    loop {
        let event = reader.read_event_into(&mut buf).map_err(|e| e.to_string())?;
        match &event {
            Event::Start(_) => {
                roots += usize::from(depth == 0);
                depth += 1;
            }
            Event::Empty(_) => roots += usize::from(depth == 0),
            Event::End(_) => depth = depth.checked_sub(1).ok_or("an element is closed twice")?,
            Event::Eof if depth == 0 && roots == 1 => return Ok(()),
            Event::Eof => return Err("the XML ends too early".to_string()),
            _ => {}
        }
        see(&event)?;
        buf.clear();
    }
}

fn attr(e: &BytesStart, name: &str) -> Option<String> {
    let a = e.try_get_attribute(name).ok().flatten()?;
    a.normalized_value(XmlVersion::Implicit1_0).ok().map(|v| v.into_owned())
}

fn number<T: std::str::FromStr>(e: &BytesStart, name: &str) -> Option<T> {
    attr(e, name)?.trim().parse().ok()
}

/// A yes-or-no attribute; `absent` when it is not there.
fn flag(e: &BytesStart, name: &str, absent: bool) -> bool {
    attr(e, name).map_or(absent, |v| !matches!(v.as_str(), "0" | "false" | "off" | "none"))
}

#[derive(Clone, Copy, Default, PartialEq)]
struct ColorRef {
    rgb: Option<Color>,
    theme: Option<usize>,
    indexed: Option<usize>,
    tint: f64,
}

fn color_ref(e: &BytesStart) -> ColorRef {
    ColorRef {
        rgb: attr(e, "rgb").and_then(|v| hex(&v)),
        theme: number(e, "theme"),
        indexed: number(e, "indexed"),
        tint: number::<f64>(e, "tint").filter(|t| t.is_finite()).unwrap_or(0.0).clamp(-1.0, 1.0),
    }
}

/// `RRGGBB` or `AARRGGBB`; Excel ignores the alpha.
fn hex(text: &str) -> Option<Color> {
    let t = text.get(text.len().checked_sub(6)?..)?;
    let n = u32::from_str_radix(t, 16).ok()?;
    Some(Color::rgb((n >> 16) as u8, (n >> 8) as u8, n as u8))
}

#[derive(Clone, Default)]
struct Font {
    name: Option<String>,
    size: Option<f32>,
    bold: bool,
    italic: bool,
    underline: bool,
    strikeout: bool,
    color: Option<ColorRef>,
}

#[derive(Clone, Copy, Default)]
struct Fill {
    solid: bool,
    color: Option<ColorRef>,
}

#[derive(Clone, Copy, Default)]
struct Style {
    font: usize,
    fill: usize,
    number: usize,
    h_align: Option<HAlign>,
    v_align: Option<VAlign>,
    wrap: bool,
}

#[derive(Default)]
struct Palette {
    /// The theme's colours in the order `theme="n"` counts them.
    theme: Vec<Option<Color>>,
    /// The file's own indexed colours; empty for the standard ones.
    indexed: Vec<Color>,
}

/// The standard indexed colours 0 to 63 (ECMA-376 part 1, 18.8.27); 64 and 65 are the system's colours.
const INDEXED: [u32; 64] = [
    0x000000, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0xFF00FF, 0x00FFFF, 0x000000, 0xFFFFFF, 0xFF0000,
    0x00FF00, 0x0000FF, 0xFFFF00, 0xFF00FF, 0x00FFFF, 0x800000, 0x008000, 0x000080, 0x808000, 0x800080, 0x008080,
    0xC0C0C0, 0x808080, 0x9999FF, 0x993366, 0xFFFFCC, 0xCCFFFF, 0x660066, 0xFF8080, 0x0066CC, 0xCCCCFF, 0x000080,
    0xFF00FF, 0xFFFF00, 0x00FFFF, 0x800080, 0x800000, 0x008080, 0x0000FF, 0x00CCFF, 0xCCFFFF, 0xCCFFCC, 0xFFFF99,
    0x99CCFF, 0xFF99CC, 0xCC99FF, 0xFFCC99, 0x3366FF, 0x33CCCC, 0x99CC00, 0xFFCC00, 0xFF9900, 0xFF6600, 0x666699,
    0x969696, 0x003366, 0x339966, 0x003300, 0x333300, 0x993300, 0x993366, 0x333399, 0x333333,
];

impl Palette {
    /// The colour a reference stands for; `None` for the automatic and system colours.
    fn color(&self, r: ColorRef) -> Option<Color> {
        let base = r.rgb.or_else(|| r.theme.and_then(|i| self.theme.get(i).copied().flatten())).or_else(|| {
            let i = r.indexed?;
            self.indexed
                .get(i)
                .copied()
                .or_else(|| INDEXED.get(i).map(|n| Color::rgb((n >> 16) as u8, (n >> 8) as u8, *n as u8)))
        })?;
        Some(tinted(base, r.tint))
    }
}

/// A tint lightens (above 0) or darkens (below 0) the colour's lightness in the HSL model (ECMA-376
/// part 1, 18.8.19).
fn tinted(c: Color, tint: f64) -> Color {
    if tint == 0.0 {
        return c;
    }
    let [r, g, b] = [c.r, c.g, c.b].map(|v| f64::from(v) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (d, l) = (max - min, (max + min) / 2.0);
    let s = if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()) };
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    let l = if tint < 0.0 { l * (1.0 + tint) } else { l * (1.0 - tint) + tint };
    let chroma = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = chroma * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = l - chroma / 2.0;
    let byte = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Color::rgb(byte(r), byte(g), byte(b))
}

/// The theme colours, in the order cells refer to them: light 1, dark 1, light 2, dark 2, the accents
/// and the two link colours (Excel counts the first two pairs the other way round than the theme part
/// lists them).
fn theme_colors(input: impl BufRead) -> Result_<Vec<Option<Color>>> {
    const NAMES: [&str; 12] = [
        "lt1", "dk1", "lt2", "dk2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6", "hlink",
        "folHlink",
    ];
    let mut colors = vec![None; NAMES.len()];
    let mut scheme = false;
    let mut slot = None;
    walk(input, |event| {
        match event {
            Event::Start(e) | Event::Empty(e) => {
                let name = e.local_name();
                let name: &str = name.as_ref();
                if name == "clrScheme" {
                    scheme = true;
                } else if scheme {
                    if let Some(i) = NAMES.iter().position(|n| *n == name) {
                        slot = Some(i);
                    } else if let Some(i) = slot {
                        let value = match name {
                            "srgbClr" => attr(e, "val"),
                            "sysClr" => attr(e, "lastClr"),
                            _ => None,
                        };
                        if let Some(c) = value.and_then(|v| hex(&v)) {
                            colors[i] = Some(c);
                        }
                    }
                }
            }
            Event::End(e) => {
                let name = e.local_name();
                if AsRef::<str>::as_ref(&name) == "clrScheme" {
                    scheme = false;
                }
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok(colors)
}

struct Parsed {
    fonts: Vec<Font>,
    fills: Vec<Fill>,
    styles: Vec<Style>,
    codes: HashMap<usize, String>,
    indexed: Vec<Color>,
}

fn style_sheet(input: impl BufRead) -> Result_<Parsed> {
    let mut p =
        Parsed { fonts: Vec::new(), fills: Vec::new(), styles: Vec::new(), codes: HashMap::new(), indexed: Vec::new() };
    // The list an element stands in: fonts, fills, cellXfs or indexedColors. Differential formats (`dxfs`)
    // hold fonts and fills too, which are not cells' own.
    let mut list = String::new();
    let mut open = false;
    walk(input, |event| {
        let (e, empty) = match event {
            Event::Start(e) => (e, false),
            Event::Empty(e) => (e, true),
            Event::End(e) => {
                let name = e.local_name();
                let name: &str = name.as_ref();
                if name == list {
                    list.clear();
                } else if matches!(name, "font" | "fill" | "xf") {
                    open = false;
                }
                return Ok(());
            }
            _ => return Ok(()),
        };
        let name = e.local_name();
        let name: &str = name.as_ref();
        if p.fonts.len().max(p.fills.len()).max(p.styles.len()).max(p.codes.len()) > MAX_STYLES {
            return Err("it holds too many styles".to_string());
        }
        match (list.as_str(), name) {
            ("", "fonts" | "fills" | "cellXfs" | "indexedColors" | "dxfs" | "cellStyleXfs" | "mruColors") => {
                if !empty {
                    list = name.to_string();
                }
            }
            ("", "numFmt") => {
                if let (Some(id), Some(code)) = (number(e, "numFmtId"), attr(e, "formatCode")) {
                    p.codes.insert(id, code);
                }
            }
            ("indexedColors", "rgbColor") => {
                p.indexed.push(attr(e, "rgb").and_then(|v| hex(&v)).unwrap_or(Color::BLACK));
            }
            ("fonts", "font") => {
                p.fonts.push(Font::default());
                open = !empty;
            }
            ("fills", "fill") => {
                p.fills.push(Fill::default());
                open = !empty;
            }
            ("cellXfs", "xf") => {
                p.styles.push(Style {
                    font: number(e, "fontId").unwrap_or(0),
                    fill: number(e, "fillId").unwrap_or(0),
                    number: number(e, "numFmtId").unwrap_or(0),
                    ..Style::default()
                });
                open = !empty;
            }
            ("fonts", _) if open => {
                let Some(font) = p.fonts.last_mut() else { return Ok(()) };
                match name {
                    "name" => {
                        font.name = attr(e, "val").filter(|n| !n.is_empty() && n.chars().nth(MAX_FONT_NAME).is_none());
                    }
                    "sz" => font.size = number::<f32>(e, "val").filter(|s| s.is_finite() && *s > 0.0),
                    "b" => font.bold = flag(e, "val", true),
                    "i" => font.italic = flag(e, "val", true),
                    "u" => font.underline = flag(e, "val", true),
                    "strike" => font.strikeout = flag(e, "val", true),
                    "color" => font.color = Some(color_ref(e)),
                    _ => {}
                }
            }
            ("fills", _) if open => {
                let Some(fill) = p.fills.last_mut() else { return Ok(()) };
                match name {
                    "patternFill" => fill.solid = attr(e, "patternType").as_deref() == Some("solid"),
                    "fgColor" => fill.color = Some(color_ref(e)),
                    _ => {}
                }
            }
            ("cellXfs", "alignment") if open => {
                let Some(style) = p.styles.last_mut() else { return Ok(()) };
                style.h_align = match attr(e, "horizontal").as_deref() {
                    Some("left") => Some(HAlign::Left),
                    Some("center" | "centerContinuous") => Some(HAlign::Center),
                    Some("right") => Some(HAlign::Right),
                    _ => None,
                };
                // "bottom" is what a cell without a choice does in Excel, and some programs write it
                // on every cell, so it stays the worksheet's own alignment.
                style.v_align = match attr(e, "vertical").as_deref() {
                    Some("top") => Some(VAlign::Top),
                    Some("center") => Some(VAlign::Middle),
                    _ => None,
                };
                style.wrap = flag(e, "wrapText", false);
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok(p)
}

/// The number formats that have a like display in the worksheet: a fixed number of decimals, with or
/// without thousands separators, and scientific notation. Every other code is left alone.
fn number_format(id: usize, codes: &HashMap<usize, String>) -> Option<NumberFormat> {
    let code = match (codes.get(&id), id) {
        (Some(code), _) => code.as_str(),
        (None, 1) => "0",
        (None, 2) => "0.00",
        (None, 3) => "#,##0",
        (None, 4) => "#,##0.00",
        (None, 11) => "0.00E+00",
        _ => return None,
    };
    if code == "0.#####E+00" {
        return Some(NumberFormat::ScientificAuto);
    }
    let decimals = |text: &str| match text.strip_prefix('0')? {
        "" => Some(0),
        rest => {
            let zeros = rest.strip_prefix('.')?;
            (!zeros.is_empty() && zeros.len() <= 15 && zeros.bytes().all(|b| b == b'0')).then_some(zeros.len() as u8)
        }
    };
    if let Some(mantissa) = code.strip_suffix("E+00") {
        return decimals(mantissa).map(NumberFormat::Scientific);
    }
    if let Some(rest) = code.strip_prefix("#,##") {
        return decimals(rest).map(NumberFormat::DecimalGrouped);
    }
    decimals(code).map(NumberFormat::Decimal)
}

/// The format of every cell style. The workbook's default font (that of style 0) is the worksheet's
/// own, so its family and size are not set. Black text stays automatic on a cell without fill, and on a
/// filled one where it is the default font's colour (a black set on a filled cell by itself is kept).
/// The formats that differ, the format of each cell style, and how many cell styles name a font or a
/// fill that is not there; such a style is read with an empty one in its place.
fn cell_formats(p: &Parsed, palette: &Palette) -> (Vec<CellFormat>, Vec<u32>, usize) {
    let default = p.styles.first().and_then(|s| p.fonts.get(s.font)).or_else(|| p.fonts.first());
    let mut formats = vec![CellFormat::default()];
    let mut known: HashMap<String, u32> = HashMap::from([(format!("{:?}", formats[0]), 0)]);
    let mut of_style = Vec::with_capacity(p.styles.len());
    let (no_font, no_fill) = (Font::default(), Fill::default());
    let mut incomplete = 0;
    for style in &p.styles {
        let (font, fill) = (p.fonts.get(style.font), p.fills.get(style.fill));
        incomplete += usize::from(font.is_none() || fill.is_none());
        let (font, fill) = (font.unwrap_or(&no_font), fill.unwrap_or(&no_fill));
        let fill = fill.color.filter(|_| fill.solid).and_then(|c| palette.color(c));
        let automatic = fill.is_none() || default.is_some_and(|d| d.color == font.color);
        let text = font.color.and_then(|c| palette.color(c)).filter(|c| !(*c == Color::BLACK && automatic));
        let format = CellFormat {
            bold: font.bold.then_some(true),
            italic: font.italic.then_some(true),
            underline: font.underline.then_some(true),
            strikeout: font.strikeout.then_some(true),
            font: font.name.clone().filter(|n| default.is_none_or(|d| d.name.as_ref() != Some(n))),
            size_pt: font.size.filter(|s| default.is_none_or(|d| d.size != Some(*s))),
            text_color: text,
            fill,
            h_align: style.h_align,
            v_align: style.v_align,
            wrap: style.wrap.then_some(true),
            number: number_format(style.number, &p.codes),
            ..CellFormat::default()
        };
        let next = formats.len() as u32;
        let id = *known.entry(format!("{format:?}")).or_insert(next);
        if id == next {
            formats.push(format);
        }
        of_style.push(id);
    }
    (formats, of_style, incomplete)
}

const STYLES_PART: &str = "xl/styles.xml";

/// A copy of a workbook whose styles part is damaged, without that part, so that the value reader, which
/// reads it too, can still give the values. `None` when the styles part is not what is wrong. The copy is
/// a temporary file that has no name any more when it is returned.
pub(super) fn without_damaged_styles(path: &Path) -> Option<std::fs::File> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
    let styles = find_part(&zip, STYLES_PART)?;
    if walk(BufReader::new(zip.by_name(&styles).ok()?), |_| Ok(())).is_ok() {
        return None;
    }
    let name = format!("argos-xlsx-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
    let copy = std::env::temp_dir().join(name);
    let file = std::fs::File::options().read(true).write(true).create_new(true).open(&copy).ok()?;
    let written = (|| {
        let mut out = zip::ZipWriter::new(file);
        for i in 0..zip.len() {
            let part = zip.by_index_raw(i).ok()?;
            if part.name().ok()? != styles {
                out.raw_copy_file(part).ok()?;
            }
        }
        let mut file = out.finish().ok()?;
        file.seek(SeekFrom::Start(0)).ok()?;
        Some(file)
    })();
    let _ = std::fs::remove_file(&copy);
    written
}

type Zip = zip::ZipArchive<std::fs::File>;

/// The part a relationship target names, seen from the folder of the part that has the relationship (`dir`,
/// empty or ending in "/").
fn part_name(dir: &str, target: &str) -> String {
    let (dir, target) = target.strip_prefix('/').map_or((dir, target), |absolute| ("", absolute));
    let mut parts: Vec<&str> = Vec::new();
    for step in dir.split('/').chain(target.split('/')) {
        match step {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(step),
        }
    }
    parts.join("/")
}

/// The name the zip has the part `name` under, whatever its letter case, and with a backslash in it
/// read as a slash.
fn find_part(zip: &Zip, name: &str) -> Option<String> {
    let names = || zip.file_names().filter_map(Result::ok);
    if names().any(|n| n == name) {
        return Some(name.to_string());
    }
    let is_it = |n: &str| n.replace('\\', "/").eq_ignore_ascii_case(name);
    names().find(|n| is_it(n)).map(|n| n.into_owned())
}

fn part<'a>(zip: &'a mut Zip, name: &str) -> Result_<impl BufRead + 'a> {
    let stored = find_part(zip, name).unwrap_or_else(|| name.to_string());
    Ok(BufReader::new(zip.by_name(&stored).map_err(|e| format!("{name}: {e}"))?))
}

/// Relationship id to target part and type.
fn relations(zip: &mut Zip, name: &str, dir: &str) -> Result_<HashMap<String, (String, String)>> {
    let mut out = HashMap::new();
    walk(part(zip, name)?, |event| {
        if let Event::Start(e) | Event::Empty(e) = event
            && let (Some(id), Some(target)) = (attr(e, "Id"), attr(e, "Target"))
        {
            out.insert(id, (part_name(dir, &target), attr(e, "Type").unwrap_or_default()));
        }
        Ok(())
    })?;
    Ok(out)
}

impl StyleBook {
    /// Reads the styles of an `.xlsx` or `.xlsm` file. A workbook without a styles part has no formats;
    /// a styles or theme part that cannot be read is noted and the rest is read.
    pub(super) fn open(path: &Path) -> Result_<StyleBook> {
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        // The workbook part is the one the package's own relationships name.
        let main = relations(&mut zip, "_rels/.rels", "")
            .ok()
            .and_then(|r| r.into_values().find(|(_, t)| t.ends_with("/officeDocument")))
            .map_or_else(|| "xl/workbook.xml".to_string(), |(target, _)| target);
        let (dir, file_name) = main.split_at(main.rfind('/').map_or(0, |at| at + 1));
        let relations = relations(&mut zip, &format!("{dir}_rels/{file_name}.rels"), dir)?;
        let mut sheets = HashMap::new();
        walk(part(&mut zip, &main)?, |event| {
            if let Event::Start(e) | Event::Empty(e) = event
                && AsRef::<str>::as_ref(&e.local_name()) == "sheet"
                && let Some(name) = attr(e, "name")
            {
                // The relationship id is the attribute "id" under whatever prefix the file gives it.
                let target = e.attributes().flatten().find_map(|a| {
                    if a.key.prefix().is_none() || AsRef::<str>::as_ref(&a.key.local_name()) != "id" {
                        return None;
                    }
                    relations.get(&*a.normalized_value(XmlVersion::Implicit1_0).ok()?)
                });
                if let Some((target, _)) = target {
                    sheets.insert(name.to_lowercase(), target.clone());
                }
            }
            Ok(())
        })?;
        let part_of =
            |kind: &str| relations.values().find(|(_, t)| t.ends_with(kind)).map(|(target, _)| target.clone());
        let mut notes = Vec::new();
        let mut palette = Palette::default();
        if let Some(name) = part_of("/theme") {
            match part(&mut zip, &name).and_then(theme_colors) {
                Ok(colors) => palette.theme = colors,
                Err(e) => notes.push(format!("the theme colours were not read ({name}: {e})")),
            }
        }
        let name = part_of("/styles").unwrap_or_else(|| format!("{dir}styles.xml"));
        let mut formats = vec![CellFormat::default()];
        let mut of_style = Vec::new();
        // The part is optional.
        if find_part(&zip, &name).is_some() {
            let read = part(&mut zip, &name).and_then(style_sheet).map(|parsed| {
                palette.indexed.clone_from(&parsed.indexed);
                cell_formats(&parsed, &palette)
            });
            match read {
                Ok(done) => {
                    let incomplete;
                    (formats, of_style, incomplete) = done;
                    if incomplete > 0 {
                        notes.push(format!(
                            "cell styles that name a font or fill that is not there were read without it ({incomplete})"
                        ));
                    }
                }
                Err(e) => notes.push(format!("the cell styles were not read ({name}: {e})")),
            }
        }
        Ok(StyleBook { zip, sheets, formats, of_style, notes })
    }

    /// Puts the formats, column widths and row heights of the Excel sheet `name` on `sheet`, whose cells
    /// came from `places`. The sheet is changed only when all of it could be read.
    pub(super) fn apply(&mut self, sheet: &mut Worksheet, name: &str, places: &Places) -> Result_<()> {
        let part_name = self.sheets.get(&name.to_lowercase()).ok_or("the sheet's part is not there")?.clone();
        let wanted: Vec<usize> = places.rows.iter().copied().chain(places.labels.iter().map(|l| l.0)).collect();
        let last_row = wanted.iter().copied().max().unwrap_or(0);
        let last_column = places.columns.iter().copied().max().unwrap_or(0);
        let look = part(&mut self.zip, &part_name)
            .and_then(|part| read_sheet(part, last_row, last_column))
            .map_err(|e| format!("{part_name}: {e}"))?;
        let ids: Vec<ColumnId> = sheet.columns.iter().map(|c| c.id).collect();
        if ids.len() != places.columns.len() {
            return Err("the columns do not match".to_string());
        }
        let ranges = self.ranges(&look, &ids, places)?;
        for (column, &at) in sheet.columns.iter_mut().zip(&places.columns) {
            if let Some(chars) = look.width(at) {
                column.width = Some(chars);
            }
        }
        sheet.row_sizes = look.row_sizes(&places.rows);
        sheet.cell_formats = std::sync::Arc::new(ranges);
        Ok(())
    }

    fn id(&self, style: u32) -> u32 {
        self.of_style.get(style as usize).copied().unwrap_or(0)
    }

    /// One record for each stretch of rows of one format, shared by the columns that have it, so that a
    /// whole column in one style is one record however long it is.
    fn ranges(&self, look: &SheetLook, ids: &[ColumnId], places: &Places) -> Result_<Vec<FormatRange>> {
        let too_many = || format!("its formats make more than {MAX_RANGES} ranges");
        let rows = places.rows.len();
        // (first data row, last or `usize::MAX` for the rest of the column, format) to its columns.
        let mut cells: BTreeMap<(usize, usize, u32), Vec<ColumnId>> = BTreeMap::new();
        let mut labels: BTreeMap<(u32, usize), Vec<ColumnId>> = BTreeMap::new();
        for (&column, &at) in ids.iter().zip(&places.columns) {
            let whole = look.column_style(at);
            let runs = look.runs.get(at).map(Vec::as_slice).unwrap_or_default();
            let style_at = |row: usize, run: Option<&Run>| {
                run.filter(|r| r.first <= row).map(|r| r.style).or_else(|| look.row_style(row)).unwrap_or(whole)
            };
            let mut next = 0;
            let mut current: Option<(usize, usize, u32)> = None;
            for (i, &row) in places.rows.iter().enumerate() {
                while runs.get(next).is_some_and(|r| r.last < row) {
                    next += 1;
                }
                let id = self.id(style_at(row, runs.get(next)));
                match &mut current {
                    Some((_, last, same)) if *same == id => *last = i,
                    _ => {
                        if let Some(done) = current.replace((i, i, id)).filter(|c| c.2 != 0) {
                            cells.entry(done).or_default().push(column);
                            if cells.len() > MAX_RANGES {
                                return Err(too_many());
                            }
                        }
                    }
                }
            }
            if let Some((first, mut last, id)) = current.filter(|c| c.2 != 0) {
                // A column's own style covers the rows added to it later, as in Excel.
                if last + 1 == rows && id == self.id(whole) {
                    last = usize::MAX;
                }
                cells.entry((first, last, id)).or_default().push(column);
            }
            for (k, (row, _)) in places.labels.iter().enumerate() {
                let run = runs.get(runs.partition_point(|r| r.last < *row));
                let id = self.id(style_at(*row, run));
                if id != 0 {
                    labels.entry((id, k)).or_default().push(column);
                }
            }
        }
        if cells.len() + labels.len() > MAX_RANGES {
            return Err(too_many());
        }
        let range = |target, id: u32| FormatRange { target, style: self.formats[id as usize].clone(), imported: true };
        let mut out: Vec<FormatRange> = cells
            .into_iter()
            .map(|((first, last, id), columns)| {
                range(FormatTarget::cells(columns, first, (last != usize::MAX).then_some(last)), id)
            })
            .collect();
        out.extend(
            labels.into_iter().map(|((id, k), columns)| {
                range(FormatTarget::label_rows(columns, vec![places.labels[k].1.clone()]), id)
            }),
        );
        Ok(out)
    }
}

/// Cells of one column in one style: Excel rows `first..=last`.
struct Run {
    first: usize,
    last: usize,
    style: u32,
}

/// One `<col>` element.
struct Columns {
    first: usize,
    last: usize,
    style: u32,
    width: Option<u16>,
}

struct SheetLook {
    columns: Vec<Columns>,
    /// By Excel column: the styled cells in row order.
    runs: Vec<Vec<Run>>,
    /// Rows with a style of their own, in order.
    row_styles: Vec<(usize, u32)>,
    /// Rows with a height of their own, in grid pixels, in order.
    row_heights: Vec<(usize, NonZeroU16)>,
}

impl SheetLook {
    fn of_column(&self, at: usize) -> Option<&Columns> {
        self.columns.iter().find(|c| c.first <= at && at <= c.last)
    }

    fn column_style(&self, at: usize) -> u32 {
        self.of_column(at).map_or(0, |c| c.style)
    }

    fn width(&self, at: usize) -> Option<u16> {
        self.of_column(at)?.width
    }

    fn row_style(&self, row: usize) -> Option<u32> {
        self.row_styles.binary_search_by_key(&row, |r| r.0).ok().map(|i| self.row_styles[i].1)
    }

    /// The heights of the data rows `rows` (their Excel rows).
    fn row_sizes(&self, rows: &[usize]) -> RowSizes {
        let mut runs: Vec<(std::ops::Range<usize>, Option<NonZeroU16>)> = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            let Ok(k) = self.row_heights.binary_search_by_key(row, |r| r.0) else { continue };
            let pixels = Some(self.row_heights[k].1);
            match runs.last_mut() {
                Some((range, p)) if range.end == i && *p == pixels => range.end = i + 1,
                _ => runs.push((i..i + 1, pixels)),
            }
        }
        let mut sizes = RowSizes::default();
        sizes.set_runs(&runs);
        sizes
    }
}

/// "B7" to (6, 1).
fn cell_address(text: &str) -> Option<(usize, usize)> {
    let letters = text.bytes().take_while(u8::is_ascii_alphabetic).count();
    if letters == 0 || letters > 3 {
        return None;
    }
    let column =
        text.bytes().take(letters).fold(0usize, |n, b| n * 26 + usize::from(b.to_ascii_uppercase() - b'A') + 1);
    let row: usize = text[letters..].parse().ok()?;
    Some((row.checked_sub(1)?, column - 1))
}

/// Grid pixels (96 to the inch) of a height in points.
fn pixels(points: f64) -> Option<NonZeroU16> {
    NonZeroU16::new((points * 4.0 / 3.0).round().clamp(0.0, 4000.0) as u16)
}

fn read_sheet(input: impl BufRead, last_row: usize, last_column: usize) -> Result_<SheetLook> {
    let mut look = SheetLook {
        columns: Vec::new(),
        runs: std::iter::repeat_with(Vec::new).take(last_column + 1).collect(),
        row_styles: Vec::new(),
        row_heights: Vec::new(),
    };
    let mut default_height = 15.0;
    let (mut row, mut column) = (0usize, 0usize);
    let mut next_row = 0usize;
    let mut run_count = 0usize;
    walk(input, |event| {
        let (Event::Start(e) | Event::Empty(e)) = event else { return Ok(()) };
        let name = e.local_name();
        match AsRef::<str>::as_ref(&name) {
            "sheetFormatPr" => {
                default_height = number::<f64>(e, "defaultRowHeight").filter(|h| h.is_finite()).unwrap_or(15.0);
            }
            "col" => {
                let (Some(first), Some(last)) = (number::<usize>(e, "min"), number::<usize>(e, "max")) else {
                    return Ok(());
                };
                // A width that was set or fitted by hand; a hidden column keeps the worksheet's.
                let own = (flag(e, "customWidth", false) || flag(e, "bestFit", false)) && !flag(e, "hidden", false);
                // Excel stores the width in characters with the cell's inner margin added (ECMA-376 part 1,
                // 18.3.1.13); Argos counts characters.
                let width = number::<f64>(e, "width")
                    .filter(|w| own && w.is_finite() && *w > 0.0)
                    .map(|w| (w - 0.75).round().clamp(1.0, 1000.0) as u16);
                if look.columns.len() < 20_000 {
                    look.columns.push(Columns {
                        first: first.saturating_sub(1),
                        last: last.saturating_sub(1),
                        style: number(e, "style").unwrap_or(0),
                        width,
                    });
                }
            }
            "row" => {
                row = number::<usize>(e, "r").and_then(|r| r.checked_sub(1)).unwrap_or(next_row);
                if row < next_row {
                    return Err("its rows are out of order".to_string());
                }
                next_row = row.saturating_add(1);
                column = 0;
                if row > last_row {
                    return Ok(());
                }
                if flag(e, "customFormat", false) {
                    look.row_styles.push((row, number(e, "s").unwrap_or(0)));
                }
                // A height set by hand, or one that differs from the sheet's standard (text that wraps);
                // a hidden row keeps the worksheet's.
                if !flag(e, "hidden", false)
                    && let Some(height) = number::<f64>(e, "ht").filter(|h| h.is_finite() && *h > 0.0)
                    && (flag(e, "customHeight", false) || pixels(height) != pixels(default_height))
                    && let Some(px) = pixels(height)
                {
                    look.row_heights.push((row, px));
                }
            }
            "c" => {
                if let Some((r, c)) = attr(e, "r").and_then(|a| cell_address(&a)) {
                    (row, column) = (r, c);
                }
                let at = column;
                column += 1;
                if row > last_row || at > last_column {
                    return Ok(());
                }
                let style = number(e, "s").unwrap_or(0);
                let runs = &mut look.runs[at];
                match runs.last_mut() {
                    Some(run) if run.last >= row => return Err("its cells are out of order".to_string()),
                    Some(run) if run.last + 1 == row && run.style == style => run.last = row,
                    _ => {
                        run_count += 1;
                        if run_count > MAX_RUNS {
                            return Err("it has too many differently styled cells".to_string());
                        }
                        runs.push(Run { first: row, last: row, style });
                    }
                }
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok(look)
}

#[cfg(test)]
mod tests;
