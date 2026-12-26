//! Details of a graph window that lie outside the fixed fields of its records (T744): axis breaks in the storage of a
//! layer, colour lists in the note of a curve, and the style objects of single points.

use super::graph::{COLOR_AUTO, color_code, f64_at, u8_at, u16_at, u32_at};
use super::window::{WinAnnotation, WinColumn};
use crate::opju::unpack_runs;
use argos_core::color::Color;
use argos_core::distribution_look::{BoxLook, DistributionCurve, HistogramCurve};
use argos_core::graph::{
    AxisBreak, BREAK_GAP_PCT, Dash, FillPattern, HistogramStyle, ScaleKind, SpecialTick, SymbolInterior, SymbolShape,
};
use argos_core::point_style::PointStyle;

// ----- axis breaks ---------------------------------------------------------------------------

/// The name of the axis settings in the storage of a layer, with the length byte in front of it.
const AXIS_STORAGE: &[u8] = b"\x17_cart_object";
/// Percent of the axis length per unit of a stored break position.
const BREAK_POSITION_PER_PERCENT: f64 = 200.0;

/// A reader over the settings; every step gives `None` past the end.
struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let part = self.b.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(part)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }

    /// A number in 7-bit groups, the lowest first.
    fn number(&mut self) -> Option<usize> {
        let mut out = 0usize;
        for shift in (0..28).step_by(7) {
            let b = self.byte()?;
            out |= usize::from(b & 0x7F) << shift;
            if b < 0x80 {
                return Some(out);
            }
        }
        None
    }

    /// A double: how many of its upper bytes follow (8 + 9 for each), then those bytes. Zero is a zero byte.
    fn real(&mut self) -> Option<f64> {
        let code = usize::from(self.byte()?);
        if code == 0 {
            return Some(0.0);
        }
        let n = code.checked_sub(8).filter(|c| c % 9 == 0).map(|c| c / 9).filter(|n| (1..=8).contains(n))?;
        let mut bytes = [0u8; 8];
        bytes[8 - n..].copy_from_slice(self.take(n)?);
        Some(f64::from_le_bytes(bytes))
    }

    fn item(&mut self) -> Option<&'a [u8]> {
        let n = self.number()?;
        self.take(n)
    }

    fn expect(&mut self, bytes: &[u8]) -> Option<()> {
        (self.take(bytes.len())? == bytes).then_some(())
    }
}

/// The breaks of the X and the Y axis from the storage of a layer. They are empty when there are none and in a file
/// whose storage is written in another way (the `.opj` files at hand have no broken axis to learn it from).
pub(super) fn axis_breaks(storage: &[u8]) -> [Vec<StoredBreak>; 2] {
    axis_items(storage).map_or_else(Default::default, |[x, _, y, _]| [breaks_in(&x), breaks_in(&y)])
}

/// The special ticks of the X and the Y axis: places on the axis with a text of their own.
pub(super) fn special_ticks(storage: &[u8]) -> [Vec<SpecialTick>; 2] {
    let ticks = |item: &[u8]| (0..item.len()).find_map(|at| ticks_at(item, at)).unwrap_or_default();
    axis_items(storage).map_or_else(Default::default, |[_, x, _, y]| [ticks(&x), ticks(&y)])
}

/// The list of special ticks whose version bytes start at `at`. It is told by its list of fields; behind it stand the
/// number of ticks and for each a mark, its place and its text.
fn ticks_at(item: &[u8], at: usize) -> Option<Vec<SpecialTick>> {
    const MARK: u8 = 0x23;
    const MOST: u8 = 100;
    let mut r = Reader { b: item, at };
    if !(0x0A..=0x0D).contains(&r.byte()?) || r.byte()? != 4 {
        return None;
    }
    let n = usize::from(r.byte()?);
    let list = unpack_runs(r.take(n)?)?;
    if list.get(11) != Some(&0x08) || list.get(15) != Some(&0x01) {
        return None;
    }
    let count = r.byte().filter(|n| (1..=MOST).contains(n))?;
    (0..count)
        .map(|_| {
            r.expect(&[MARK])?;
            let value = f64::from_le_bytes(r.take(8)?.try_into().ok()?);
            let n = usize::from(r.byte()?);
            let label = String::from_utf8_lossy(r.take(n)?).into_owned();
            value.is_finite().then_some(SpecialTick { value, label })
        })
        .collect()
}

/// A straight line across the layer at a value of an axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ReferenceLine {
    pub value: f64,
    pub color: Color,
    pub width_pt: f64,
    pub dash: Dash,
}

/// The reference lines at values of the X and of the Y axis.
pub(super) fn reference_lines(storage: &[u8]) -> [Vec<ReferenceLine>; 2] {
    let lines = |item: &[u8]| (0..item.len()).filter_map(|at| reference_line_at(item, at)).collect();
    axis_items(storage).map_or_else(Default::default, |[x, _, y, _]| [lines(&x), lines(&y)])
}

/// The reference line whose version bytes start at `at`: its list of fields, a number that is not known, its colour, its
/// width, its dash and its value.
fn reference_line_at(item: &[u8], at: usize) -> Option<ReferenceLine> {
    const FIELDS: [u8; 6] = [4, 0, 0, 0, 0xC0, 1];
    const WIDTH_PER_POINT: f64 = 500.0;
    let mut r = Reader { b: item, at };
    if !(0x0A..=0x0D).contains(&r.byte()?) || r.byte()? != 4 {
        return None;
    }
    let n = usize::from(r.byte()?);
    if !unpack_runs(r.take(n)?)?.starts_with(&FIELDS) {
        return None;
    }
    r.number()?;
    let color = u32::try_from(r.number()?).ok()?.to_le_bytes();
    let width_pt = r.number()? as f64 / WIDTH_PER_POINT;
    let dash = Dash::ALL.get(usize::from(r.byte()?)).copied()?;
    r.expect(&[0; 4])?;
    let value = r.real()?;
    let color = color_code(&color, 0).unwrap_or(Color::BLACK);
    (value.is_finite() && width_pt <= 50.0).then_some(ReferenceLine { value, color, width_pt, dash })
}

/// The settings of the two axes. The settings are packed with LZ4 and hold a general item, then for each axis one item
/// and one for either of its sides, with counts and end marks between them. The result has for the X and then for the Y
/// axis its item and that of the bottom or left side.
fn axis_items(storage: &[u8]) -> Option<[Vec<u8>; 4]> {
    let at = storage.windows(AXIS_STORAGE.len()).position(|w| w == AXIS_STORAGE)?;
    let mut r = Reader { b: storage, at: at + AXIS_STORAGE.len() + 2 };
    let packed = Reader { b: r.item_with_flag()?, at: 0 }.unpacked()?;
    let mut r = Reader { b: &packed, at: 0 };
    r.item()?;
    r.expect(&[0, 2])?;
    let x = r.item()?.to_vec();
    r.expect(&[0, 2])?;
    let bottom = r.item()?.to_vec();
    r.expect(&[0])?;
    r.item()?;
    r.expect(&[0, 0])?;
    let y = r.item()?.to_vec();
    let left = r.expect(&[0, 2]).and_then(|()| r.item()).map(<[u8]>::to_vec).unwrap_or_default();
    Some([x, bottom, y, left])
}

impl<'a> Reader<'a> {
    fn item_with_flag(&mut self) -> Option<&'a [u8]> {
        let n = self.number()?;
        // 0: packed; nothing else was seen
        self.expect(&[0])?;
        self.take(n)
    }

    fn unpacked(mut self) -> Option<Vec<u8>> {
        let size = self.take(4)?;
        let size = u32::from_le_bytes([size[0], size[1], size[2], size[3]]) as usize;
        crate::opju::unpack_lz4(&self.b[self.at..], size)
    }
}

/// A break as it is stored: with its place on the axis, or without one when it is left to the axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct StoredBreak {
    pub from: f64,
    pub to: f64,
    pub step: Option<f64>,
    pub log_after: bool,
    pub minor: Option<u32>,
    pub position_pct: Option<f64>,
}

/// The breaks in the item of an axis that are switched on.
fn breaks_in(item: &[u8]) -> Vec<StoredBreak> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + 4 < item.len() {
        match break_at(item, at) {
            Some((b, end)) => {
                out.extend(b);
                at = end;
            }
            None => at += 1,
        }
    }
    out
}

/// The break record whose version bytes start at `at`, with its end: the version, the length of the list of fields, the
/// list (run-length coded; its bits say which fields follow) and the fields. The break is `None` when it is off.
fn break_at(item: &[u8], at: usize) -> Option<(Option<StoredBreak>, usize)> {
    let mut r = Reader { b: item, at };
    if !(0x0A..=0x0D).contains(&r.byte()?) || r.byte()? != 4 {
        return None;
    }
    let n = usize::from(r.byte()?);
    let list = unpack_runs(r.take(n)?)?;
    let has = |k: usize, bits: u8| list.get(k).is_some_and(|b| b & bits != 0);
    let is_break = list.get(..2) == Some(&[0, 0][..]) && has(2, 0x08) && has(2, 0x10) && has(15, 0x40) && has(20, 0x20);
    if !is_break {
        return None;
    }
    if has(2, 0x80) {
        r.byte()?;
    }
    let (from, to) = (r.real()?, r.real()?);
    let step = if has(2, 0x20) { Some(r.real()?) } else { None };
    let log_after = has(3, 0x01) && r.byte()? == 1;
    let minor = if has(3, 0x04) { Some(u32::from(r.byte()?)) } else { None };
    if has(21, 0x01) {
        r.number()?;
    }
    if has(14, 0x01) {
        r.byte()?;
    }
    let position_pct = if has(16, 0x40) {
        r.take(2)?;
        Some(r.number()? as f64 / BREAK_POSITION_PER_PERCENT)
    } else {
        None
    };
    // a break that is switched off keeps its values; this rule fits every file at hand
    let on = has(2, 0x80) || (has(14, 0x01) && !has(16, 0x40));
    let stored = StoredBreak { from, to, step, log_after, minor, position_pct };
    Some((Some(stored).filter(|b| on && b.from < b.to), r.at))
}

impl StoredBreak {
    /// The break on an axis from `min` to `max`. Without a place of its own both parts keep the scale of the axis: the
    /// gap stands where the first part ends when the cut values are left out.
    pub fn on_axis(&self, min: f64, max: f64, scale: ScaleKind) -> AxisBreak {
        let along = |v: f64| if scale == ScaleKind::Log10 { v.log10() } else { v };
        let (low, high) = (along(self.from) - along(min.min(max)), along(min.max(max)) - along(self.to));
        let share = 100.0 * low / (low + high);
        // a gap at the very end still leaves a little of the axis in front of it
        let edge = BREAK_GAP_PCT / 2.0 + 0.25;
        let place = self.position_pct.unwrap_or(share).clamp(edge, 100.0 - edge);
        AxisBreak {
            position_pct: if place.is_finite() { place } else { 50.0 },
            auto_position: false,
            step_after: self.step.filter(|s| s.is_finite() && *s > 0.0),
            log_after: self.log_after,
            minor_after: self.minor,
            ..AxisBreak::new(self.from, self.to)
        }
    }
}

// ----- colours of the points of a curve -------------------------------------------------------

/// How the colour field of a curve names its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Tint {
    /// "Automatic" or something not known.
    Auto,
    One(Color),
    /// From the colour list of the curve, point by point.
    ByPoint,
    /// From the colour list, by the value of a column.
    ByColumn,
    /// From the colour map of the curve, by the value of a column.
    Mapped,
}

pub(super) fn tint(r: &[u8], at: usize) -> Tint {
    match (u8_at(r, at + 2), u8_at(r, at + 3)) {
        (_, 0x20) => Tint::ByPoint,
        (_, 0x08) => Tint::Mapped,
        (0x08, 0) => Tint::ByColumn,
        _ => color_code(r, at).map_or(Tint::Auto, Tint::One),
    }
}

/// Marks a list of colour codes in the note of a curve; its size stands in front of it, a version and the number of
/// colours behind it.
const COLOR_LIST: [u8; 4] = [0x63, 0x11, 0x11, 0x11];

/// The first colour list of a curve.
pub(super) fn color_list(note: &[u8]) -> Vec<Color> {
    let Some(at) = note.windows(4).position(|w| w == COLOR_LIST) else { return Vec::new() };
    let count = u32_at(note, at + 8) as usize;
    if count > 4096 || note.len() < at + 12 + 4 * count {
        return Vec::new();
    }
    (0..count).filter_map(|k| color_code(note, at + 12 + 4 * k)).collect()
}

/// What a data set named in the storage of a curve is used for.
pub(super) const COLOR_ROLE: &[u8] = b"18|";
pub(super) const SIZE_ROLE: &[u8] = b"12|";

/// The data set that gives the points their colours or sizes: the storage names it behind its role, `18|Book2_A`, with
/// the length of the whole in front.
pub(super) fn data_set(rec: &WinColumn, role: &[u8]) -> Option<String> {
    let at = rec.storage.windows(role.len()).position(|w| w == role)?;
    let len = usize::from(*rec.storage.get(at.checked_sub(1)?)?);
    let name = rec.storage.get(at + role.len()..at + len)?;
    let name = String::from_utf8_lossy(name).into_owned();
    Some(name).filter(|n| !n.is_empty() && !n.contains(char::is_control))
}

/// The settings of the box charts and histograms of a layer, which every layer has.
const BOX_SETTINGS: &str = "__BCO2";
/// In their second block (T746): the shape and the interior of the mean symbol, what is drawn, the distribution curve
/// over a histogram, the sizes of the mean symbol and of the data points, and the colour of the mean symbol.
const BOX_MEAN_SHAPE_AT: usize = 0x02;
const BOX_MEAN_INTERIOR_AT: usize = 0x07;
const BOX_TYPE_AT: usize = 0x0D;
const BINS_BY_NUMBER_AT: usize = 0x0E;
const BOX_CURVE_AT: usize = 0x42;
const BOX_MEAN_SIZE_AT: usize = 0x6C;
const BOX_POINT_SIZE_AT: usize = 0xC8;
const BOX_MEAN_COLOR_AT: usize = 0x110;
const BOX_TYPE_NONE: u8 = 0;
const BOX_TYPE_BOX: u8 = 2;
const BOX_TYPE_WITH_POINTS: u8 = 6;
const BOX_CURVE_MASK: u8 = 0x3F;
const BOX_CURVE_LOGNORMAL: u8 = 3;

fn box_settings(a: &WinAnnotation, len: usize) -> Option<&[u8]> {
    (a.name(24) == BOX_SETTINGS && a.block2.len() >= len).then_some(&a.block2)
}

/// What the boxes of a layer draw.
pub(super) fn box_look(a: &WinAnnotation, notes: &mut Vec<String>) -> Option<BoxLook> {
    let b = box_settings(a, BOX_MEAN_COLOR_AT + 4)?;
    let kind = u8_at(b, BOX_TYPE_AT);
    if ![BOX_TYPE_NONE, BOX_TYPE_BOX, BOX_TYPE_WITH_POINTS].contains(&kind) {
        notes.push("a box chart has a style that is not supported; its boxes are drawn in the usual one".into());
    }
    let size = |at: usize| {
        let size = f64::from(u16_at(b, at)) / 500.0;
        (0.5..60.0).contains(&size).then_some(size)
    };
    let usual = BoxLook::default();
    Some(BoxLook {
        show_box: kind != BOX_TYPE_NONE,
        show_points: kind == BOX_TYPE_WITH_POINTS,
        point_size_pt: size(BOX_POINT_SIZE_AT).unwrap_or(usual.point_size_pt),
        mean_shape: SymbolShape::from_origin_code(u8_at(b, BOX_MEAN_SHAPE_AT)).unwrap_or(usual.mean_shape),
        mean_filled: u8_at(b, BOX_MEAN_INTERIOR_AT) == 0,
        mean_size_pt: size(BOX_MEAN_SIZE_AT).unwrap_or(usual.mean_size_pt),
        mean_color: color_code(b, BOX_MEAN_COLOR_AT),
        ..usual
    })
}

/// The distribution curve over the histograms of a layer.
pub(super) fn histogram_curve(a: &WinAnnotation, notes: &mut Vec<String>) -> Option<HistogramCurve> {
    let b = box_settings(a, BOX_CURVE_AT + 1)?;
    match u8_at(b, BOX_CURVE_AT) & BOX_CURVE_MASK {
        0 => None,
        BOX_CURVE_LOGNORMAL => Some(HistogramCurve {
            automatic_bin_size: u8_at(b, BINS_BY_NUMBER_AT) == 1,
            ..DistributionCurve::Lognormal.into()
        }),
        _ => {
            notes.push("the distribution curve over a histogram was not imported".into());
            None
        }
    }
}

/// The bins of the histograms of a layer: the first number is their size, or their number when the mode is 1.
pub(super) fn histogram_bins(a: &WinAnnotation) -> Option<HistogramStyle> {
    let b = box_settings(a, 48)?;
    let (first, end, begin) = (f64_at(b, 16), f64_at(b, 32), f64_at(b, 40));
    let size = if u8_at(b, BINS_BY_NUMBER_AT) == 1 { (end - begin) / first } else { first };
    let fits = size > 0.0 && end > begin && (end - begin) / size < 1e5 && end.abs() < 1e300 && begin.abs() < 1e300;
    fits.then_some(HistogramStyle {
        bin_size: Some(size),
        begin: Some(begin),
        end: Some(end),
        gap_pct: None,
        ..Default::default()
    })
}

// ----- single points ---------------------------------------------------------------------------

/// The class of the annotations that hold the style of one point.
const POINT_CLASS: u8 = 0x47;
const POINT_NAME: &str = "Style";
/// In such an annotation: the curve and the row of the point, then fields of a curve record in two pieces.
const POINT_CURVE_AT: usize = 0x00;
const POINT_ROW_AT: usize = 0x04;
const POINT_SHAPE_AT: usize = 0x0E;
const POINT_INTERIOR_AT: usize = 0x0F;
const POINT_SIZE_AT: usize = 0x10;
const POINT_BORDER_AT: usize = 0x8A;
const POINT_FILL_AT: usize = 0x96;
const POINT_PATTERN_COLOR_AT: usize = 0x9E;
const POINT_SYMBOL_CLEAR_AT: usize = 0x10D;
const POINT_SYMBOL_COLOR_AT: usize = 0x106;
const POINT_PATTERN_AT: usize = 0x16A;
const POINT_LEN: usize = 0x16C;
const PATTERN_INHERITED: u8 = 0x40;

/// The style of one point that an annotation holds, with the number of its curve in the layer. `filled` tells for the
/// curve whether it draws bars (their fill counts) or symbols.
pub(super) fn point_style(a: &WinAnnotation, filled: impl Fn(usize) -> bool) -> Option<(usize, PointStyle)> {
    if u8_at(&a.header, 2) != POINT_CLASS || a.block1.len() < POINT_LEN || !a.name(24).starts_with(POINT_NAME) {
        return None;
    }
    let b = &a.block1;
    let curve = usize::from(u16_at(b, POINT_CURVE_AT));
    let color = |at: usize| (b.get(at..at + 4) != Some(&COLOR_AUTO)).then(|| color_code(b, at)).flatten();
    let mut style = PointStyle { row: u32_at(b, POINT_ROW_AT) as usize, ..Default::default() };
    if filled(curve) {
        style.color = color(POINT_FILL_AT);
        style.border = color(POINT_BORDER_AT);
        let pattern = u8_at(b, POINT_PATTERN_AT);
        if pattern != PATTERN_INHERITED {
            style.pattern = Some(fill_pattern(pattern).0);
            style.pattern_color = color(POINT_PATTERN_COLOR_AT);
        }
    } else {
        let clear = |c: Color| Color { a: 255 - u8_at(b, POINT_SYMBOL_CLEAR_AT), ..c };
        style.color = color(POINT_SYMBOL_COLOR_AT).map(clear);
        // Newer files keep the look the curve had when the point was given its colour, but draw the point with the
        // shape, size and interior that the curve has now.
        if u8_at(b, POINT_PATTERN_AT) == PATTERN_INHERITED {
            return Some((curve, style));
        }
        let size = f64::from(u16_at(b, POINT_SIZE_AT)) / 500.0;
        style.size_pt = Some(size).filter(|s| *s > 0.0 && *s < 60.0);
        style.shape = SymbolShape::from_origin_code(u8_at(b, POINT_SHAPE_AT));
        style.interior = match u8_at(b, POINT_INTERIOR_AT) {
            0 => Some(SymbolInterior::Solid),
            code => SymbolInterior::from_origin_code(code),
        };
    }
    Some((curve, style))
}

/// The hatch of a pattern number, with the distance of its lines in points: Origin counts dense, medium and sparse lines
/// of each direction. Only 4, 6 and 11 were seen in pictures; the other directions follow the order of its list.
pub(super) fn fill_pattern(code: u8) -> (FillPattern, f64) {
    let pattern = match code {
        1..=3 => FillPattern::ForwardDiagonal,
        4..=6 => FillPattern::BackwardDiagonal,
        7..=9 => FillPattern::DiagonalCross,
        10..=12 => FillPattern::Horizontal,
        13..=15 => FillPattern::Vertical,
        16..=18 => FillPattern::Cross,
        _ => return (FillPattern::None, 4.0),
    };
    (pattern, [2.5, 4.0, 6.0][usize::from((code - 1) % 3)])
}

#[cfg(test)]
#[path = "details_tests.rs"]
mod tests;
