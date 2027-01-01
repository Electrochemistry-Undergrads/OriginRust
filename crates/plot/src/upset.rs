//! UpSet plot (T403, Origin 2027's UpSet plot, graphing spec 14.35; Argos's look, not measured): the set
//! columns of the plot ([`SankeyStyle::stages`]) hold a membership flag per row, counted by `argos_calc::upset`.
//!
//! - A cell is in its set when it holds a number other than 0, or text other than empty, `0`, `false` or `no`
//!   (letter case ignored). Masked rows are left out.
//! - The layer's frame is split: the dot matrix takes the lower 38 %, one row per set from the top in set order,
//!   below one column per intersection (largest first); the intersection bars stand above their columns in the
//!   upper part, up to 12 pt below the frame's top, with the count above each bar. Left of the matrix, the set
//!   names (in the X axis tick font at 0.8 of its size) and, left of them, a bar per set growing leftwards from
//!   the names over 20 % of the frame's width (less room for the largest size), its size left of its end.
//! - Bars are dark grey (64, 64, 64), 60 % of a column wide or of a row high; every other set row has a light
//!   grey (240) band; each column has a dot per set, dark grey for member sets and light grey (210) for the
//!   others, the member dots joined by a 2 pt dark grey line. No legend.
//! - With [`SankeyStyle::upset_lists`] (T403) the set columns list their members, one name per cell in any order and
//!   length: every distinct name is one row, in the sets whose columns hold it ([`members_of_lists`]). Each column's
//!   own masked rows are left out; the graph's row mask is not used, as it would hide a row of every set.
//! - With [`SankeyStyle::upset_axes`] (new plots; older files have none), two count axes with whole-number ticks
//!   and titles: "Intersection Size" left of the intersection bars, "Set Size" over the set bars (T403).

use crate::LayerGeometry;
use crate::data::PlotData;
use crate::fonts::TextMeasurer;
use crate::scene::{Anchor, Item, Stroke, line_to, move_to};
use crate::text::{self, ASCENT, DESCENT};
use crate::ticks::nice_step;
use argos_calc::upset::{UpSet, count_with, members_of_lists};
use argos_core::graph::{Font, Layer};
use argos_core::{Color, Project};

const LABEL_SCALE: f64 = 0.8;
const MATRIX_SHARE: f64 = 0.38;
const SET_BAR_SHARE: f64 = 0.20;
const TOP_ROOM_PT: f64 = 12.0;
const BAR_SHARE: f64 = 0.6;
const DARK: Color = Color { r: 64, g: 64, b: 64, a: 255 };
const LIGHT: Color = Color { r: 210, g: 210, b: 210, a: 255 };
const BAND: Color = Color { r: 240, g: 240, b: 240, a: 255 };

/// What an UpSet plot draws, held by its plot.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct UpSetData {
    pub names: Vec<String>,
    pub upset: UpSet,
    pub font: Font,
    /// The colour of each intersection (T511: by degree from the palette; all dark otherwise).
    pub colors: Vec<Color>,
    /// The colour of each set (T512: from the palette; `None` when the sets are not coloured).
    pub set_colors: Option<Vec<Color>>,
    /// T403: count axes with ticks and titles over the set bars and left of the intersection bars.
    pub axes: bool,
}

/// Whether the text of a cell puts its row in the set.
fn text_member(s: &str) -> bool {
    let s = s.trim();
    !(s.is_empty() || s == "0" || s.eq_ignore_ascii_case("false") || s.eq_ignore_ascii_case("no"))
}

impl UpSetData {
    pub fn new(project: &Project, layer: &Layer, pd: &PlotData) -> Option<UpSetData> {
        let columns: Vec<_> = pd.plot.sankey.stages.iter().filter_map(|id| project.column(*id)).collect();
        if columns.is_empty() {
            return None;
        }
        let s = &pd.plot.sankey;
        let members: Vec<Vec<bool>> = if s.upset_lists {
            let lists: Vec<Vec<String>> = columns
                .iter()
                .map(|c| {
                    (0..c.len())
                        .filter(|r| !c.active_mask().is_some_and(|m| m.contains(r)))
                        .filter_map(|r| argos_core::indexed::level_text(c, r))
                        .collect()
                })
                .collect();
            members_of_lists(&lists)
        } else {
            let n = columns.iter().map(|c| c.len()).max().unwrap_or(0);
            (0..n)
                .filter(|r| !pd.mask.is_some_and(|m| m.contains(r)))
                .map(|r| {
                    columns
                        .iter()
                        .map(|c| match c.numeric() {
                            Some(v) => v.get(r).is_some_and(|x| x.is_finite() && *x != 0.0),
                            None => r < c.len() && text_member(&c.cell_text(r)),
                        })
                        .collect()
                })
                .collect()
        };
        let upset = count_with(&members, columns.len(), s.upset_sort, s.upset_limit);
        let names = columns.iter().map(|c| c.display_name().to_string()).collect();
        let mut font = layer.x_axis.tick_font.clone();
        font.size_pt *= LABEL_SCALE;
        // T511: colours by degree, the palette's colour of each number of sets in turn.
        let top = upset.intersections.iter().map(|i| i.sets.len()).max().unwrap_or(1);
        let colors = upset
            .intersections
            .iter()
            .map(|i| if s.upset_by_degree { layer.palette.color(i.sets.len() - 1, top) } else { DARK })
            .collect();
        let k = columns.len();
        let set_colors = s.upset_by_set.then(|| (0..k).map(|i| layer.palette.color(i, k)).collect());
        Some(UpSetData { names, upset, font, colors, set_colors, axes: s.upset_axes })
    }
}

fn rect(out: &mut Vec<Item>, (x, y, w, h): (f64, f64, f64, f64), fill: Color) {
    let mut d = String::new();
    move_to(&mut d, x, y);
    line_to(&mut d, x + w, y);
    line_to(&mut d, x + w, y + h);
    line_to(&mut d, x, y + h);
    d.push('Z');
    out.push(Item::Path { d, fill: Some(fill), stroke: None });
}

fn line(out: &mut Vec<Item>, from: (f64, f64), to: (f64, f64), color: Color) {
    let mut d = String::new();
    move_to(&mut d, from.0, from.1);
    line_to(&mut d, to.0, to.1);
    out.push(Item::Path { d, fill: None, stroke: Some(Stroke::solid(color, 1.0)) });
}

/// The whole-number ticks of a count axis running from 0 to `max`: about four steps, each a 1, 2 or 5 times a
/// power of ten, never less than 1. A `max` of 0 gives the single tick 0.
pub(crate) fn count_ticks(max: usize) -> Vec<usize> {
    if max == 0 {
        return vec![0];
    }
    let step = (nice_step(max as f64 / 4.0).round() as usize).max(1);
    (0..=max).step_by(step).collect()
}

/// Every how many-th label to keep so that the kept labels, of the given lengths, fit in `room` (0.8 of the axis).
/// When not even the first label fits, only the first is kept.
fn label_stride(lengths: &[f64], room: f64) -> usize {
    let n = lengths.len().max(1);
    (1..=n).find(|k| lengths.iter().step_by(*k).sum::<f64>() <= 0.8 * room).unwrap_or(n)
}

/// The `label_stride` of labels centred on ticks `gap` apart, made larger until no two kept neighbours come closer
/// than 2 pt: the last tick can stand well inside the axis, so that the labels fit together but still touch.
fn tick_stride(lengths: &[f64], gap: f64, room: f64) -> usize {
    let n = lengths.len().max(1);
    let clear =
        |k: usize| (k..lengths.len()).step_by(k).all(|i| gap * k as f64 >= (lengths[i - k] + lengths[i]) / 2.0 + 2.0);
    (label_stride(lengths, room)..=n).find(|k| clear(*k)).unwrap_or(n)
}

/// The width of the name column when the count axes are on (T403): the zero of the set axis, centred under the
/// set names, must stay clear of the intersection ticks, which end at the matrix's left edge, and of the turned
/// title left of their numbers, which reaches down to the set axis when the intersection bars are low.
fn axis_name_room(ud: &UpSetData, m: &dyn TextMeasurer) -> f64 {
    let (font, size) = (&ud.font, ud.font.size_pt);
    let max_count = ud.upset.intersections.iter().map(|c| c.count).max().unwrap_or(0);
    let widest = count_ticks(max_count).iter().map(|t| m.width(&t.to_string(), font, size)).fold(0.0, f64::max);
    widest + m.width("0", font, size) / 2.0 + (ASCENT + DESCENT) * size + 12.0
}

fn dot(out: &mut Vec<Item>, (cx, cy): (f64, f64), r: f64, fill: Color) {
    let mut d = String::new();
    for k in 0..=24 {
        let a = std::f64::consts::TAU * f64::from(k) / 24.0;
        let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
        if k == 0 { move_to(&mut d, x, y) } else { line_to(&mut d, x, y) }
    }
    d.push('Z');
    out.push(Item::Path { d, fill: Some(fill), stroke: None });
}

/// Where the parts of an UpSet plot are (see `draw_upset`).
struct Layout {
    x_names: f64,
    x_matrix: f64,
    y_matrix: f64,
    bars_bottom: f64,
    bars_h: f64,
    set_bar_w: f64,
    number_w: f64,
    max_set: usize,
}

/// The count axes of an UpSet plot (T403): the intersection axis left of the intersection bars, and the set axis
/// over the set bars.
fn count_axes(out: &mut Vec<Item>, ud: &UpSetData, m: &dyn TextMeasurer, g: &Layout) {
    let (font, size) = (&ud.font, ud.font.size_pt);
    let (ink, baseline) = (ud.font.color, |y_mid: f64| y_mid + (ASCENT - DESCENT) / 2.0 * size);
    let (x_names, x_matrix, bars_bottom, bars_h) = (g.x_names, g.x_matrix, g.bars_bottom, g.bars_h);
    // The intersection axis: ticks of count, the title turned upwards to the left of their numbers.
    let max_count = ud.upset.intersections.iter().map(|c| c.count).max().unwrap_or(0);
    let scale = max_count.max(1) as f64;
    let ticks = count_ticks(max_count);
    let widths: Vec<f64> = ticks.iter().map(|t| m.width(&t.to_string(), font, size)).collect();
    let widest = widths.iter().copied().fold(0.0, f64::max);
    line(out, (x_matrix, bars_bottom), (x_matrix, bars_bottom - bars_h), ink);
    let heights = vec![size; ticks.len()];
    let gap = |ticks: &[usize], length: f64, scale: f64| length * ticks.get(1).map_or(0.0, |t| *t as f64) / scale;
    let step = tick_stride(&heights, gap(&ticks, bars_h, scale), bars_h);
    for t in ticks.iter().step_by(step) {
        let y = bars_bottom - bars_h * *t as f64 / scale;
        line(out, (x_matrix - 4.0, y), (x_matrix, y), ink);
        text::place(out, m, &t.to_string(), font, size, (x_matrix - 6.0, baseline(y)), Anchor::End, 0.0);
    }
    let title = "Intersection Size";
    if bars_h >= m.width(title, font, size) {
        let x = x_matrix - 6.0 - widest - 4.0 - DESCENT * size;
        text::place(out, m, title, font, size, (x, bars_bottom - bars_h / 2.0), Anchor::Middle, 90.0);
    }
    // The set axis: ticks of size along a line over the set bars, the title above the numbers. Left out, with
    // its numbers and title, when the bars leave no room for the title or the widest number.
    let full = (g.set_bar_w - g.number_w - 2.0).max(0.0);
    let (x0, y_ax) = (x_names - 2.0, g.y_matrix - 2.0);
    let ticks = count_ticks(g.max_set);
    let widths: Vec<f64> = ticks.iter().map(|t| m.width(&t.to_string(), font, size)).collect();
    let title = "Set Size";
    let widest = widths.iter().copied().fold(m.width(title, font, size), f64::max);
    if full < widest {
        return;
    }
    line(out, (x0, y_ax), (x0 - full, y_ax), ink);
    let scale = g.max_set.max(1) as f64;
    let step = tick_stride(&widths, gap(&ticks, full, scale), full);
    for t in ticks.iter().step_by(step) {
        let x = x0 - full * *t as f64 / scale;
        line(out, (x, y_ax), (x, y_ax - 4.0), ink);
        text::place(out, m, &t.to_string(), font, size, (x, y_ax - 6.0), Anchor::Middle, 0.0);
    }
    let y = y_ax - 6.0 - (ASCENT + DESCENT) * size - 2.0;
    text::place(out, m, title, font, size, (x0 - full / 2.0, y), Anchor::Middle, 0.0);
}

/// Draws the bands, the set bars and names, the intersection bars and counts, then the dot matrix.
pub(crate) fn draw_upset(out: &mut Vec<Item>, pd: &PlotData, geom: &LayerGeometry, m: &dyn TextMeasurer) {
    let Some(ud) = pd.upset.as_deref() else { return };
    let f = geom.frame;
    let (font, size) = (&ud.font, ud.font.size_pt);
    let sets = ud.names.len();
    let combos = &ud.upset.intersections;
    if sets == 0 {
        return;
    }
    let name_w = ud.names.iter().map(|n| m.width(n, font, size)).fold(0.0, f64::max) + 6.0;
    let name_w = if ud.axes { name_w.max(axis_name_room(ud, m)) } else { name_w };
    let set_bar_w = SET_BAR_SHARE * f.w;
    let (x_names, x_matrix) = (f.x + set_bar_w, f.x + set_bar_w + name_w);
    let matrix_w = (f.x + f.w - x_matrix).max(1.0);
    let matrix_h = MATRIX_SHARE * f.h;
    let y_matrix = f.y + f.h - matrix_h;
    let row_h = matrix_h / sets as f64;
    let col_w = matrix_w / combos.len().max(1) as f64;
    let baseline = |y_mid: f64| y_mid + (ASCENT - DESCENT) / 2.0 * size;
    // Bands, set bars, sizes and names.
    let max_set = ud.upset.set_sizes.iter().copied().max().unwrap_or(0).max(1) as f64;
    // The longest bar leaves room for its size on its left.
    let number_w = m.width(&(max_set as usize).to_string(), font, size) + 4.0;
    for (s, name) in ud.names.iter().enumerate() {
        let y = y_matrix + s as f64 * row_h;
        let mid = y + row_h / 2.0;
        if s % 2 == 1 {
            rect(out, (x_names, y, f.x + f.w - x_names, row_h), BAND);
        }
        let size_s = ud.upset.set_sizes[s];
        let len = (set_bar_w - number_w - 2.0).max(0.0) * size_s as f64 / max_set;
        let bar_h = BAR_SHARE * row_h;
        let set_color = ud.set_colors.as_ref().map_or(DARK, |c| c[s]);
        rect(out, (x_names - 2.0 - len, mid - bar_h / 2.0, len, bar_h), set_color);
        let at = (x_names - 4.0 - len, baseline(mid));
        text::place(out, m, &size_s.to_string(), font, size, at, Anchor::End, 0.0);
        text::place(out, m, name, font, size, (x_names + 3.0, baseline(mid)), Anchor::Start, 0.0);
    }
    // Intersection bars and counts.
    let max_count = combos.iter().map(|c| c.count).max().unwrap_or(0).max(1) as f64;
    let bars_bottom = y_matrix - 4.0;
    let bars_h = (bars_bottom - f.y - TOP_ROOM_PT).max(0.0);
    for (k, c) in combos.iter().enumerate() {
        let cx = x_matrix + (k as f64 + 0.5) * col_w;
        let h = bars_h * c.count as f64 / max_count;
        let w = BAR_SHARE * col_w;
        rect(out, (cx - w / 2.0, bars_bottom - h, w, h), ud.colors[k]);
        text::place(out, m, &c.count.to_string(), font, size, (cx, bars_bottom - h - 2.0), Anchor::Middle, 0.0);
    }
    if ud.axes {
        let layout = Layout {
            x_names,
            x_matrix,
            y_matrix,
            bars_bottom,
            bars_h,
            set_bar_w,
            number_w,
            max_set: ud.upset.set_sizes.iter().copied().max().unwrap_or(0),
        };
        count_axes(out, ud, m, &layout);
    }
    // The dot matrix.
    let r = (0.3 * col_w.min(row_h)).min(5.0);
    for (k, c) in combos.iter().enumerate() {
        let cx = x_matrix + (k as f64 + 0.5) * col_w;
        let cy = |s: usize| y_matrix + (s as f64 + 0.5) * row_h;
        if let (Some(&first), Some(&last)) = (c.sets.first(), c.sets.last())
            && last > first
        {
            let mut d = String::new();
            move_to(&mut d, cx, cy(first));
            line_to(&mut d, cx, cy(last));
            out.push(Item::Path { d, fill: None, stroke: Some(Stroke::solid(ud.colors[k], 2.0)) });
        }
        for s in 0..sets {
            // T512: a member dot in its set's colour when the sets are coloured.
            let member = ud.set_colors.as_ref().map_or(ud.colors[k], |sc| sc[s]);
            dot(out, (cx, cy(s)), r, if c.sets.contains(&s) { member } else { LIGHT });
        }
    }
}

#[cfg(test)]
mod tests {
    use argos_core::template::Template;
    use argos_core::{ColumnData, Designation, Project};

    #[test]
    fn the_svg_has_the_set_names_the_counts_and_a_dot_per_set_and_intersection() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let a = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 1.0, 0.0, 1.0, 0.0])).unwrap();
        let yes = |v: &[&str]| ColumnData::text(v.iter().map(|s| s.to_string()).collect());
        let c = p.add_column(b, 0, Designation::Y, yes(&["yes", "", "x", "no", "FALSE"])).unwrap();
        p.column_mut(a).unwrap().long_name = "Alpha".into();
        p.column_mut(c).unwrap().long_name = "Gamma".into();
        let g = p.plot_columns(Template::UpSet, &[a, c]).unwrap();
        let svg = crate::render_svg(&p, g).unwrap();
        for name in ["Alpha", "Gamma"] {
            assert!(svg.contains(&format!(">{name}<")), "{name}");
        }
        let graph = p.graph(g).unwrap();
        let data = crate::data::collect(&p, &graph.layers[0]);
        let ud = data.plots[0].upset.as_deref().unwrap();
        // Rows: {A,G}, {A}, {G}, {A}, {}: A only twice, then A and G, G only.
        assert_eq!(ud.upset.set_sizes, [3, 2]);
        let counts: Vec<(Vec<usize>, usize)> =
            ud.upset.intersections.iter().map(|i| (i.sets.clone(), i.count)).collect();
        assert_eq!(counts, [(vec![0], 2), (vec![1], 1), (vec![0, 1], 1)]);
        assert!(svg.contains(">3<") && svg.contains(">2<"), "set sizes and counts are written");
        assert_eq!(svg.matches("fill=\"#404040\"").count(), 2 + 3 + 4, "set bars, intersection bars, member dots");
        assert_eq!(svg.matches("fill=\"#D2D2D2\"").count(), 2, "non-member dots");
        // T511: by degree, the intersections take palette colours; only the set bars stay dark.
        p.graph_mut(g).unwrap().layers[0].plots[0].sankey.upset_by_degree = true;
        let coloured = crate::render_svg(&p, g).unwrap();
        assert_eq!(coloured.matches("fill=\"#404040\"").count(), 2, "the set bars");
        // T512: by set, the set bars and member dots take palette colours; the intersection bars stay dark.
        let plot = &mut p.graph_mut(g).unwrap().layers[0].plots[0];
        plot.sankey.upset_by_degree = false;
        plot.sankey.upset_by_set = true;
        let by_set = crate::render_svg(&p, g).unwrap();
        assert_eq!(by_set.matches("fill=\"#404040\"").count(), 3, "the three intersection bars");
    }

    /// The text elements of an SVG: (text, x, y, font size, anchored at the end).
    fn labels(svg: &str) -> Vec<(String, f64, f64, f64, bool)> {
        let num = |chunk: &str, name: &str| -> f64 {
            let key = format!("{name}=\"");
            let i = chunk.find(&key).unwrap() + key.len();
            chunk[i..].split('"').next().unwrap().parse().unwrap()
        };
        svg.split("<text ")
            .skip(1)
            .map(|chunk| {
                let body = &chunk[chunk.find('>').unwrap() + 1..chunk.find("</text>").unwrap()];
                (
                    body.to_string(),
                    num(chunk, "x"),
                    num(chunk, "y"),
                    num(chunk, "font-size"),
                    chunk.contains("text-anchor=\"end\""),
                )
            })
            .collect()
    }

    /// Two sets, Alpha in 19 rows and Gamma in 10: 12 rows only Alpha, 7 both, 3 only Gamma.
    fn two_sets(p: &mut Project) -> argos_core::WindowId {
        let b = p.add_workbook("");
        let alpha: Vec<f64> = (0..22).map(|r| if r < 19 { 1.0 } else { 0.0 }).collect();
        let gamma: Vec<f64> = (0..22).map(|r| if r >= 12 { 1.0 } else { 0.0 }).collect();
        let a = p.add_column(b, 0, Designation::Y, ColumnData::numeric(alpha)).unwrap();
        let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(gamma)).unwrap();
        p.column_mut(a).unwrap().long_name = "Alpha".into();
        p.column_mut(c).unwrap().long_name = "Gamma".into();
        p.plot_columns(Template::UpSet, &[a, c]).unwrap()
    }

    #[test]
    fn the_bars_have_count_axes_with_round_ticks() {
        let mut p = Project::new();
        let g = two_sets(&mut p);
        let svg = crate::render_svg(&p, g).unwrap();
        assert_eq!(svg.matches(">Intersection Size<").count(), 1);
        assert_eq!(svg.matches(">Set Size<").count(), 1);
        // Intersection ticks 0, 5, 10 (of 12); set ticks 0, 5, 10, 15 (of 19); the size of Gamma is 10.
        for (text, count) in [("0", 2), ("5", 2), ("10", 3), ("15", 1)] {
            assert_eq!(svg.matches(&format!(">{text}<")).count(), count, "{text}");
        }
        // The tick 10 of the intersection axis sits at 10/12 of the height of the bar of 12.
        let l = labels(&svg);
        let size = l.iter().find(|e| e.0 == "12").unwrap().3;
        let c = (crate::text::ASCENT - crate::text::DESCENT) / 2.0 * size;
        // The intersection ticks end at the matrix's left edge, right of the set sizes that also end there.
        let tick = |t: &str| l.iter().filter(|e| e.0 == t && e.4).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().2;
        let y12 = l.iter().find(|e| e.0 == "12").unwrap().2;
        let bars_h = tick("0") - y12 - 2.0 - c;
        assert!(((tick("0") - tick("10")) - 10.0 / 12.0 * bars_h).abs() < 0.01);
    }

    #[test]
    fn without_axes_the_plot_is_as_before() {
        let mut p = Project::new();
        let g = two_sets(&mut p);
        p.graph_mut(g).unwrap().layers[0].plots[0].sankey.upset_axes = false;
        let svg = crate::render_svg(&p, g).unwrap();
        assert!(!svg.contains("Set Size") && !svg.contains("Intersection Size"));
        assert_eq!(svg.matches(">10<").count(), 1, "only the size of Gamma");
    }

    #[test]
    fn an_upset_plot_without_intersections_draws_the_zero_axis() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let a = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0])).unwrap();
        let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0])).unwrap();
        let g = p.plot_columns(Template::UpSet, &[a, c]).unwrap();
        let svg = crate::render_svg(&p, g).unwrap();
        assert!(svg.contains(">Intersection Size<") && svg.contains(">Set Size<"));
    }

    #[test]
    fn count_ticks_are_whole_numbers_about_four_apart() {
        use super::count_ticks;
        assert_eq!(count_ticks(0), vec![0]);
        assert_eq!(count_ticks(1), vec![0, 1]);
        assert_eq!(count_ticks(3), vec![0, 1, 2, 3]);
        assert_eq!(count_ticks(12), vec![0, 5, 10]);
        assert_eq!(count_ticks(19), vec![0, 5, 10, 15]);
        assert_eq!(count_ticks(1000), vec![0, 500, 1000]);
    }

    /// Two sets with the given names, as in `two_sets`.
    fn two_sets_named(p: &mut Project, first: &str, second: &str) -> argos_core::WindowId {
        let b = p.add_workbook("");
        let alpha: Vec<f64> = (0..22).map(|r| if r < 19 { 1.0 } else { 0.0 }).collect();
        let gamma: Vec<f64> = (0..22).map(|r| if r >= 12 { 1.0 } else { 0.0 }).collect();
        let a = p.add_column(b, 0, Designation::Y, ColumnData::numeric(alpha)).unwrap();
        let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(gamma)).unwrap();
        p.column_mut(a).unwrap().long_name = first.into();
        p.column_mut(c).unwrap().long_name = second.into();
        p.plot_columns(Template::UpSet, &[a, c]).unwrap()
    }

    #[test]
    fn narrow_set_names_keep_the_two_zeros_apart() {
        use crate::{FixedMetrics, TextMeasurer};
        let mut p = Project::new();
        let g = two_sets_named(&mut p, "i", "l");
        let svg = crate::render_svg_with(&p, g, &FixedMetrics).unwrap();
        let zeros: Vec<_> = labels(&svg).into_iter().filter(|e| e.0 == "0").collect();
        assert_eq!(zeros.len(), 2, "the zero of the set axis and the zero of the intersection axis");
        let (set, int) = if zeros[0].4 { (&zeros[1], &zeros[0]) } else { (&zeros[0], &zeros[1]) };
        assert!(!set.4 && int.4, "the set zero is centred, the intersection zero ends at the matrix");
        let w = FixedMetrics.width("0", &argos_core::graph::Font::new("Arial", 8.0), set.3);
        let (set_right, int_left) = (set.1 + w / 2.0, int.1 - w);
        assert!(set_right + 2.0 <= int_left, "{set_right} and {int_left} leave no gap");
    }

    #[test]
    fn narrow_set_names_keep_the_intersection_title_off_the_set_axis() {
        use crate::{FixedMetrics, TextMeasurer};
        let mut p = Project::new();
        let g = two_sets_named(&mut p, "i", "l");
        // So low that the turned title reaches down to the numbers of the set axis.
        p.graph_mut(g).unwrap().page = argos_core::graph::Page::inches(10.0, 5.0);
        let svg = crate::render_svg_with(&p, g, &FixedMetrics).unwrap();
        let l = labels(&svg);
        let title = l.iter().find(|e| e.0 == "Intersection Size").unwrap();
        let zero = l.iter().find(|e| e.0 == "0" && !e.4).unwrap();
        let w = FixedMetrics.width("0", &argos_core::graph::Font::new("Arial", 8.0), zero.3);
        let (title_left, zero_right) = (title.1 - crate::text::ASCENT * title.3, zero.1 + w / 2.0);
        assert!(zero_right + 2.0 <= title_left, "{zero_right} and {title_left} leave no gap");
    }

    #[test]
    fn a_plot_too_small_for_the_set_axis_leaves_it_out() {
        use crate::FixedMetrics;
        let mut p = Project::new();
        let b = p.add_workbook("");
        let all = ColumnData::numeric(vec![1.0; 150_000]);
        let half = ColumnData::numeric((0..150_000).map(|r| f64::from(r % 2)).collect());
        let a = p.add_column(b, 0, Designation::Y, all).unwrap();
        let c = p.add_column(b, 0, Designation::Y, half).unwrap();
        let g = p.plot_columns(Template::UpSet, &[a, c]).unwrap();
        p.graph_mut(g).unwrap().page = argos_core::graph::Page::inches(3.0, 2.4);
        let svg = crate::render_svg_with(&p, g, &FixedMetrics).unwrap();
        assert!(!svg.contains(">Set Size<"), "no room for the title over the set bars");
        assert!(!svg.contains(">50000<") && !svg.contains(">100000<"), "no stacked numbers");
    }

    #[test]
    fn labels_that_do_not_fit_keep_only_the_first() {
        use super::label_stride;
        assert_eq!(label_stride(&[5.0, 5.0, 5.0], 100.0), 1, "all fit");
        assert_eq!(label_stride(&[5.0, 5.0, 5.0], 15.0), 2, "every second one fits");
        assert_eq!(label_stride(&[5.0, 5.0, 5.0], 1.0), 3, "only the first is kept");
        assert_eq!(label_stride(&[], 1.0), 1, "nothing to keep");
    }

    /// Numbers 0, 500, 1000, 1500 of the largest set 1999 on an axis 100 long: the ticks are 25 apart, so the numbers
    /// fit by the sum of their widths (78 of 80) and the last two, 26 wide, still touch.
    #[test]
    fn neighbouring_numbers_of_an_axis_keep_their_distance() {
        use super::{label_stride, tick_stride};
        let (widths, gap) = ([6.0, 20.0, 26.0, 26.0], 100.0 * 500.0 / 1999.0);
        assert_eq!(label_stride(&widths, 100.0), 1, "their sum fits");
        assert_eq!(tick_stride(&widths, gap, 100.0), 2, "1000 and 1500 would touch");
        assert_eq!(tick_stride(&widths, 30.0, 100.0), 1, "room between them");
        assert_eq!(tick_stride(&[6.0, 90.0], 20.0, 200.0), 2, "only the first");
        assert_eq!(tick_stride(&[6.0], 0.0, 100.0), 1, "the single tick 0");
    }

    /// The counts an UpSet plot of `g` draws (T403).
    fn counts_of(p: &Project, g: argos_core::WindowId) -> argos_calc::upset::UpSet {
        let layers = crate::data::collect_graph(p, p.graph(g).unwrap());
        layers[0].plots[0].upset.as_ref().expect("an UpSet plot").upset.clone()
    }

    /// Three text columns of lists: A = a, b, c, d; B = b, c, e; C = c, f (blanks at the ends of the columns).
    fn lists_of_members(p: &mut Project) -> Vec<argos_core::ColumnId> {
        let b = p.add_workbook("genes");
        let cells = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<String>>();
        let a = p.add_column(b, 0, Designation::Y, ColumnData::text(cells(&["a", "b", "c", "d"]))).unwrap();
        let bb = p.add_column(b, 0, Designation::Y, ColumnData::text(cells(&["b", "c", "e", ""]))).unwrap();
        let c = p.add_column(b, 0, Designation::Y, ColumnData::text(cells(&["c", "f", "", ""]))).unwrap();
        vec![a, bb, c]
    }

    #[test]
    fn lists_of_members_give_the_counts_of_the_flag_table_without_a_setting() {
        // T403: the three text columns are read as lists (not 0/1 flags): the same counts as the flag table of the
        // same sets (set sizes 4, 3, 2; A 2, B 1, C 1, A and B 1, all three 1), as set arithmetic gives.
        let mut p = Project::new();
        let cols = lists_of_members(&mut p);
        let g = p.plot_columns(Template::UpSet, &cols).unwrap();
        assert!(p.graph(g).unwrap().layers[0].plots[0].sankey.upset_lists, "the columns are lists");
        let u = counts_of(&p, g);
        assert_eq!(u.set_sizes, vec![4, 3, 2]);
        let got: Vec<(Vec<usize>, usize)> = u.intersections.iter().map(|i| (i.sets.clone(), i.count)).collect();
        assert_eq!(got, vec![(vec![0], 2), (vec![1], 1), (vec![2], 1), (vec![0, 1], 1), (vec![0, 1, 2], 1)]);
    }

    #[test]
    fn a_masked_row_of_one_list_leaves_out_only_that_set_member() {
        // T403: the 'b' of B (row 1) is masked: B is 2 names, 'b' stays in A, so only A is 3, and A and B is gone.
        let mut p = Project::new();
        let cols = lists_of_members(&mut p);
        p.column_mut(cols[1]).unwrap().mask.insert(0);
        let g = p.plot_columns(Template::UpSet, &cols).unwrap();
        let u = counts_of(&p, g);
        assert_eq!(u.set_sizes, vec![4, 2, 2]);
        let a_only = u.intersections.iter().find(|i| i.sets == [0]).unwrap().count;
        assert_eq!(a_only, 3, "a, b and d only: A keeps its b");
        assert!(!u.intersections.iter().any(|i| i.sets == [0, 1]), "A and B is gone: {u:?}");
        assert!(u.intersections.iter().any(|i| i.sets == [0, 1, 2] && i.count == 1));
    }

    #[test]
    fn a_set_with_one_member_is_still_a_list() {
        // T403: A lists two genes and B one: B's single name must not make the columns flags, which would put
        // row 1 in A and B. Counts: A only 2, B only 1, nothing in both.
        let mut p = Project::new();
        let b = p.add_workbook("one");
        let cells = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<String>>();
        let a = p.add_column(b, 0, Designation::Y, ColumnData::text(cells(&["TP53", "BRCA1"]))).unwrap();
        let c = p.add_column(b, 0, Designation::Y, ColumnData::text(cells(&["EGFR", ""]))).unwrap();
        let g = p.plot_columns(Template::UpSet, &[a, c]).unwrap();
        assert!(p.graph(g).unwrap().layers[0].plots[0].sankey.upset_lists, "one name in a column is still a list");
        let u = counts_of(&p, g);
        assert_eq!(u.set_sizes, vec![2, 1]);
        let got: Vec<(Vec<usize>, usize)> = u.intersections.iter().map(|i| (i.sets.clone(), i.count)).collect();
        assert_eq!(got, vec![(vec![0], 2), (vec![1], 1)]);
    }

    #[test]
    fn a_member_named_nan_or_inf_is_a_name_not_a_number() {
        // T403: A lists Ann and Nan, B lists Inf and Cy: four people in one set each, nobody in both.
        let mut p = Project::new();
        let b = p.add_workbook("people");
        let cells = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<String>>();
        let a = p.add_column(b, 0, Designation::Y, ColumnData::text(cells(&["Ann", "Nan"]))).unwrap();
        let c = p.add_column(b, 0, Designation::Y, ColumnData::text(cells(&["Inf", "Cy"]))).unwrap();
        let g = p.plot_columns(Template::UpSet, &[a, c]).unwrap();
        let u = counts_of(&p, g);
        let got: Vec<(Vec<usize>, usize)> = u.intersections.iter().map(|i| (i.sets.clone(), i.count)).collect();
        assert_eq!(got, vec![(vec![0], 2), (vec![1], 2)]);
    }

    #[test]
    fn flags_and_numbers_keep_today_s_reading() {
        // T403: yes, no, x and FALSE cells are flags, numbers are not names: upset_lists stays off.
        let mut p = Project::new();
        let b = p.add_workbook("flags");
        let words = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<String>>();
        let a = p.add_column(b, 0, Designation::Y, ColumnData::text(words(&["yes", "", "x", "no", "FALSE"]))).unwrap();
        let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0, 5.0])).unwrap();
        let g = p.plot_columns(Template::UpSet, &[a, c]).unwrap();
        assert!(!p.graph(g).unwrap().layers[0].plots[0].sankey.upset_lists);
    }
}
