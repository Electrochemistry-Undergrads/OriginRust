//! Origin's colour scale of colour-mapped symbols (T80, graphing spec 27a and 27b): the blocks of the
//! colour map with the black block below the levels and the grey one above, a label at each level, and the
//! settings of the Color Scale Control (orientation, levels, labels, background, layout, title, lines).

use crate::fonts::TextMeasurer;
use crate::plots::{ABOVE_LEVELS, BELOW_LEVELS, SYMBOL_LEVELS, map_color};
use crate::scene::{Anchor, Item, Stroke, line_to, move_to};
use crate::text::{self, ASCENT, DESCENT};
use crate::{Rect, hit};
use argos_core::Color;
use argos_core::graph::{Font, Layer, Page};
use argos_core::layer_scale::{
    ColorScaleSettings, ScaleArrangement, ScaleBackground, ScaleTickStyle, ScaleTitlePosition,
};

/// The default object of a new scale as fractions of the page (Origin: 1000 x 2000 page units on the
/// 6432 x 4923 page). The vertical bar is as long as the object is tall, a horizontal one as long as it is wide.
const LENGTH_DOWN: f64 = 2000.0 / 4923.0;
const LENGTH_ACROSS: f64 = 1000.0 / 6432.0;
/// Width of the bar at Color Bar Thickness 200, as a fraction of the page width (50 px of a 1200 px export).
const THICKNESS_PAGE: f64 = 50.0 / 1200.0;
/// Origin's default page width in points: line widths and tick lengths are scaled by the page's share of it.
const ORIGIN_PAGE_W_PT: f64 = 771.84;
/// The inset of the bar inside a background box, as a fraction of the page width (18 px of 1200).
const BACKGROUND_PAD: f64 = 18.0 / 1200.0;
/// The space between a tick's end and its label, as a fraction of the page width (6 px of 1200).
const TICK_GAP: f64 = 6.0 / 1200.0;
/// The labels are 12 pt beside tick labels of 18 pt on Origin's default page.
const LABEL_PER_TICK_FONT: f64 = 12.0 / 18.0;

/// Where the bar goes: its top left corner and its length (the thickness follows the settings).
pub(crate) struct Place {
    pub x: f64,
    pub y: f64,
    pub length: f64,
    /// The thickness at 200 percent.
    pub thickness: f64,
}

impl Place {
    /// The place of a scale at the page's top left corner: Origin's object size.
    pub fn page_corner(page: &Page, settings: &ColorScaleSettings) -> Place {
        let length = if settings.arrangement == ScaleArrangement::Horizontal {
            page.width_pt * LENGTH_ACROSS
        } else {
            page.height_pt * LENGTH_DOWN
        };
        Place { x: 0.0, y: 0.0, length, thickness: page.width_pt * THICKNESS_PAGE }
    }
}

/// A label's text in the dialog's Custom Format: `*N` significant digits (the default `*4`), `.N` decimals.
pub(crate) fn label_text(settings: &ColorScaleSettings, v: f64) -> String {
    let format = settings.label_format.as_deref().unwrap_or("*4");
    let digits = |s: &str| s.parse::<usize>().ok().filter(|n| *n <= 17);
    let number = if let Some(n) = format.strip_prefix('*').and_then(digits) {
        argos_core::format::format_significant(v, n.max(1))
    } else if let Some(n) = format.strip_prefix('.').and_then(digits) {
        format!("{v:.n$}")
    } else {
        argos_core::format::format_significant(v, 4)
    };
    format!("{}{number}{}", settings.label_prefix, settings.label_suffix)
}

fn font(base: &Font, size: Option<f64>, color: Option<Color>, (bold, italic, underline): (bool, bool, bool)) -> Font {
    let mut f = base.clone();
    if let Some(size) = size.filter(|s| s.is_finite() && *s > 0.0) {
        f.size_pt = size;
    }
    if let Some(color) = color {
        f.color = color;
    }
    f.bold |= bold;
    f.italic |= italic;
    f.underline |= underline;
    f
}

/// Which colours a scale's blocks take. `Levels` are the eight symbol levels of a colour-mapped plot (graphing 27a).
/// `Smooth` is the colour map's ramp of a 3D colour map surface (T166): the blocks sample the ramp over the surface's
/// exact Z range, with no black or grey blocks outside it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Ramp {
    Levels,
    Smooth,
}

/// Blocks of the smooth ramp: 64 joined (nine labels, k = 0 to 8, at every eighth), 8 when separated (eight labels,
/// each block's lower bound).
const SMOOTH_JOINED: usize = 64;
const SMOOTH_SEPARATED: usize = 8;
const SMOOTH_LABELS: usize = 8;

/// The blocks from the smallest value up, each with the value its lower edge stands for. A flat smooth range (all Z
/// equal) is one block in the middle colour of the ramp, at the value.
fn blocks(settings: &ColorScaleSettings, (lo, hi): (f64, f64), ramp: Ramp) -> Vec<(Color, Option<f64>)> {
    if ramp == Ramp::Smooth {
        if hi <= lo {
            return vec![(map_color(0.5), Some(lo))];
        }
        let n = if settings.separated { SMOOTH_SEPARATED } else { SMOOTH_JOINED };
        return (0..n)
            .map(|i| (map_color((i as f64 + 0.5) / n as f64), Some(lo + (hi - lo) * i as f64 / n as f64)))
            .collect();
    }
    let n = SYMBOL_LEVELS.len();
    let level = |k: usize| lo + (hi - lo) * k as f64 / n as f64;
    let mut all: Vec<(Color, Option<f64>)> =
        SYMBOL_LEVELS.iter().enumerate().map(|(k, &c)| (c, Some(level(k)))).collect();
    if !settings.hide_head_tail {
        all.insert(0, (BELOW_LEVELS, None));
        all.push((ABOVE_LEVELS, Some(level(n))));
    }
    all
}

/// Draws the scale over the range `lo..hi` with its title (`None` for none). `shift` moves all of it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(
    out: &mut Vec<Item>,
    layer: &Layer,
    page: &Page,
    m: &dyn TextMeasurer,
    settings: &ColorScaleSettings,
    title: Option<&str>,
    range: (f64, f64),
    ramp: Ramp,
    place: &Place,
    shift: (f64, f64),
) {
    let ya = &layer.y_axis;
    let mut tick_font = ya.tick_font.clone();
    tick_font.size_pt *= LABEL_PER_TICK_FONT;
    let label_font = font(
        &tick_font,
        settings.label_size,
        settings.label_color,
        (settings.label_bold, settings.label_italic, settings.label_underline),
    );
    let title_font = font(
        &ya.title_font,
        settings.title_size,
        settings.title_color,
        (settings.title_bold, settings.title_italic, settings.title_underline),
    );
    let size = label_font.size_pt;
    let title_size = title_font.size_pt;
    let title = title.filter(|t| !t.is_empty());
    let title_row = (ASCENT + DESCENT) * title_size + 0.4 * title_size;
    let unit = page.width_pt / ORIGIN_PAGE_W_PT;
    let thick = (place.thickness * settings.thickness_percent / 200.0).max(0.5);
    let horizontal = settings.arrangement == ScaleArrangement::Horizontal;
    let top_title = title.is_some() && settings.title_position == ScaleTitlePosition::Top;
    // The bar; a title above it takes its room from the bar's length when the bar is vertical.
    let (bx, mut by) = (place.x + shift.0, place.y + shift.1);
    let mut length = place.length;
    if top_title {
        by += title_row;
        if !horizontal {
            length = (length - title_row).max(1.0);
        }
    }
    let bar = if horizontal {
        Rect { x: bx, y: by, w: length, h: thick }
    } else {
        Rect { x: bx, y: by, w: thick, h: length }
    };

    let blocks = blocks(settings, range, ramp);
    let count = blocks.len();
    // Separated: the gap between blocks is Gap between Symbols percent of a block's length (measured at 80 and 200).
    let share = if settings.separated { settings.gap_percent.max(0.0) / 100.0 } else { 0.0 };
    let step = (length / (count as f64 + share * (count - 1) as f64)).max(0.1);
    let gap = share * step;
    // The distance of block `i` (from the smallest value) from the bar's top or left end. Reverse Order (ticked for a
    // new scale) puts the smallest at the bottom of a vertical bar and at the right of a horizontal one.
    let offset = |i: usize| {
        let k = if settings.reverse { count - 1 - i } else { i };
        k as f64 * (step + gap)
    };
    let border = Stroke::solid(settings.border_color, settings.border_width_pt.max(0.0) * unit);
    let bordered = settings.show_border && settings.border_width_pt > 0.0;
    for (i, (fill, _)) in blocks.iter().enumerate() {
        let at = offset(i);
        // A hair longer than the step so that no seam shows between joined blocks.
        let long = if settings.separated { step } else { step + 0.3 };
        let rect = if horizontal {
            Rect { x: bar.x + at, y: bar.y, w: long.min(bar.w - at), h: bar.h }
        } else {
            Rect { x: bar.x, y: bar.y + at, w: bar.w, h: long.min(bar.h - at) }
        };
        out.push(Item::Rect { rect, fill: Some(*fill), stroke: None });
        if settings.separated && bordered {
            let exact = if horizontal { Rect { w: step, ..rect } } else { Rect { h: step, ..rect } };
            out.push(Item::Rect { rect: exact, fill: None, stroke: Some(border.clone()) });
        }
    }
    if bordered && !settings.separated {
        out.push(Item::Rect { rect: bar, fill: None, stroke: Some(border.clone()) });
    }

    // The positions along the bar of the labels, with their values. Joined: at the boundaries between the blocks (and
    // at both ends when head and tail are hidden). Separated: at the middle of each block, its lower bound.
    // A flat smooth range is one block, labelled once in its middle.
    let flat = ramp == Ramp::Smooth && range.1 <= range.0;
    let marks: Vec<(f64, Option<f64>)> = if settings.separated || flat {
        (0..count).map(|i| (offset(i) + step / 2.0, blocks[i].1)).collect()
    } else {
        let lowest_edge = |i: usize| {
            let at = offset(i);
            if settings.reverse { at + step } else { at }
        };
        let (lo, hi) = range;
        // Levels: a label at each level, the first block (below the levels) skipped when head and tail are hidden.
        // Smooth: nine labels (k = 0 to 8), at every eighth of the joined blocks, from the smallest to the largest value.
        let (first, stride, n) = match ramp {
            Ramp::Levels => (usize::from(!settings.hide_head_tail), 1, SYMBOL_LEVELS.len()),
            Ramp::Smooth => (0, SMOOTH_JOINED / SMOOTH_LABELS, SMOOTH_LABELS),
        };
        (0..=n)
            .map(|k| {
                let i = first + k * stride;
                let at = if i < count {
                    lowest_edge(i)
                } else if settings.reverse {
                    offset(count - 1)
                } else {
                    offset(count - 1) + step
                };
                (at, Some(lo + (hi - lo) * k as f64 / n as f64))
            })
            .collect()
    };

    let tick = if settings.tick_style == ScaleTickStyle::None { 0.0 } else { settings.tick_length.max(0.0) * unit };
    let (out_len, in_len) = match settings.tick_style {
        ScaleTickStyle::Out => (tick, 0.0),
        ScaleTickStyle::In => (0.0, tick),
        ScaleTickStyle::InOut => (tick, tick),
        ScaleTickStyle::None => (0.0, 0.0),
    };
    let opposite = settings.labels_opposite;
    // "Right" is the side below a horizontal bar. The labels' side mirrors with Show Labels on Opposite Side. The
    // Separated layout draws the stored choices too, although the dialog greys them there (measured, graphing 27b).
    let sides = [
        (true, if opposite { settings.ticks_left } else { settings.ticks_right }),
        (false, if opposite { settings.ticks_right } else { settings.ticks_left }),
    ];
    let mut d = String::new();
    for (far, on) in sides {
        if !on {
            continue;
        }
        let edge = match (horizontal, far) {
            (false, true) => bar.x + bar.w,
            (false, false) => bar.x,
            (true, true) => bar.y + bar.h,
            (true, false) => bar.y,
        };
        let way = if far { 1.0 } else { -1.0 };
        // The line along this side of the bar, over its whole length.
        if horizontal {
            move_to(&mut d, bar.x, edge);
            line_to(&mut d, bar.x + bar.w, edge);
        } else {
            move_to(&mut d, edge, bar.y);
            line_to(&mut d, edge, bar.y + bar.h);
        }
        if tick <= 0.0 {
            continue;
        }
        for &(at, _) in &marks {
            let (a, b) = (edge - way * in_len, edge + way * out_len);
            if horizontal {
                move_to(&mut d, bar.x + at, a);
                line_to(&mut d, bar.x + at, b);
            } else {
                move_to(&mut d, a, bar.y + at);
                line_to(&mut d, b, bar.y + at);
            }
        }
    }
    if !d.is_empty() && settings.line_width_pt > 0.0 {
        let line = Stroke::solid(settings.line_color, settings.line_width_pt * unit);
        out.push(Item::Path { d, fill: None, stroke: Some(line) });
    }

    let away = out_len + TICK_GAP * page.width_pt + size * (settings.label_offset_percent - 30.0) / 100.0;
    let aside = size * settings.label_side_percent / 100.0;
    let rotate = settings.label_rotation.unwrap_or(0.0);
    let middle = (ASCENT - DESCENT) / 2.0 * size;
    let mut widest: f64 = 0.0;
    for &(at, value) in &marks {
        let Some(v) = value else { continue };
        let s = label_text(settings, v);
        widest = widest.max(m.width(&s, &label_font, size));
        let (pos, anchor) = if horizontal {
            let y = if opposite { bar.y - away - DESCENT * size } else { bar.y + bar.h + away + ASCENT * size };
            ((bar.x + at + aside, y), Anchor::Middle)
        } else if opposite {
            ((bar.x - away, bar.y + at + middle + aside), Anchor::End)
        } else {
            ((bar.x + bar.w + away, bar.y + at + middle + aside), Anchor::Start)
        };
        text::place(out, m, &s, &label_font, size, pos, anchor, rotate);
    }

    if let Some(title) = title {
        let beside = out_len + TICK_GAP * page.width_pt + widest;
        let (near, far) = if opposite { (beside, 0.0) } else { (0.0, beside) };
        let (above, below) = if opposite { (size + beside.min(size), 0.0) } else { (0.0, size + out_len) };
        let pad = 0.3 * title_size;
        let (pos, anchor, turn) = match settings.title_position {
            ScaleTitlePosition::Top => {
                let y = bar.y - pad - DESCENT * title_size - if horizontal { above } else { 0.0 };
                ((bar.x + bar.w / 2.0, y), Anchor::Middle, 0.0)
            }
            ScaleTitlePosition::Bottom => {
                let y = bar.y + bar.h + pad + ASCENT * title_size + if horizontal { below } else { 0.0 };
                ((bar.x + bar.w / 2.0, y), Anchor::Middle, 0.0)
            }
            ScaleTitlePosition::Left => {
                let x = bar.x - pad - DESCENT * title_size - if horizontal { 0.0 } else { near };
                ((x, bar.y + bar.h / 2.0), Anchor::Middle, 90.0)
            }
            ScaleTitlePosition::Right => {
                let x = bar.x + bar.w + pad + ASCENT * title_size + if horizontal { 0.0 } else { far };
                ((x, bar.y + bar.h / 2.0), Anchor::Middle, 90.0)
            }
        };
        let turn = settings.title_rotation.unwrap_or(turn);
        text::place(out, m, title, &title_font, title_size, pos, anchor, turn);
    }
}

/// The box of the Background list behind `items`, the scale's own drawing. Returns the items to put first.
pub(crate) fn background(
    items: &[Item],
    page: &Page,
    m: &dyn TextMeasurer,
    settings: &ColorScaleSettings,
) -> Vec<Item> {
    let kind = settings.background;
    if kind == ScaleBackground::None {
        return Vec::new();
    }
    let Some(b) = items.iter().filter_map(|i| hit::item_bounds(i, m)).reduce(hit::union) else { return Vec::new() };
    let pad = BACKGROUND_PAD * page.width_pt;
    let rect = Rect { x: b.x - pad, y: b.y - pad, w: b.w + 2.0 * pad, h: b.h + 2.0 * pad };
    let line = Stroke::solid(Color::BLACK, page.width_pt / ORIGIN_PAGE_W_PT);
    let boxed = |rect, fill, stroke| Item::Rect { rect, fill, stroke };
    match kind {
        ScaleBackground::None => Vec::new(),
        ScaleBackground::BlackLine => vec![boxed(rect, None, Some(line))],
        ScaleBackground::Shadow => {
            let cast = Rect { x: rect.x + pad / 4.0, y: rect.y + pad / 4.0, ..rect };
            vec![boxed(cast, Some(Color::BLACK), None), boxed(rect, Some(Color::WHITE), Some(line))]
        }
        // The dialog greys Dark Marble; a file that names it gets its grey.
        ScaleBackground::DarkMarble => vec![boxed(rect, Some(Color::rgb(0x80, 0x80, 0x80)), Some(line))],
        ScaleBackground::WhiteOut => vec![boxed(rect, Some(Color::WHITE), None)],
        ScaleBackground::BlackOut => vec![boxed(rect, Some(Color::BLACK), None)],
    }
}
