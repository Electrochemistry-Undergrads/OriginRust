//! Piper diagrams (T117, graphing spec "Piper diagram"): the two triangles and the diamond of
//! `argos_core::piper`, drawn as Origin 2016 draws them (measured by T389): solid gray grid lines every 20 %
//! and dotted light gray ones between, each side labelled 0 to 100 every 20 toward the corner it ends at,
//! the sides titled with the column names (the diamond's "D+E" and "A+B"), and each sample's three points
//! with the next symbol and colour of Origin's increment list (black square, red circle, green triangle...).

use crate::LayerGeometry;
use crate::Rect;
use crate::data::PlotData;
use crate::fonts::TextMeasurer;
use crate::layout::LabelEdges;
use crate::scene::{self, Anchor, Item, Stroke, TextItem};
use crate::text::{self, ASCENT, DESCENT};
use argos_core::graph::{Font, Layer, LegendPosition};
use argos_core::piper::{PiperSpec, outlines, place};
use argos_core::{Color, Project};

pub(crate) struct PiperData {
    /// Each sample's cation, anion and diamond points.
    pub points: Vec<[(f64, f64); 3]>,
    /// The name of each drawn sample, as `points` (empty without a name column; T389).
    pub samples: Vec<String>,
    /// The names of the six columns: Ca, Mg, Na+K, Cl, SO4, HCO3+CO3.
    pub names: [String; 6],
}

impl PiperData {
    pub(crate) fn new(project: &Project, pd: &PlotData, spec: PiperSpec) -> PiperData {
        let col = |id| project.numeric(id).unwrap_or_default();
        let (mg, na_k, cl, so4, hco3) = (col(spec.mg), col(spec.na_k), col(spec.cl), col(spec.so4), col(spec.hco3));
        let at = |v: &[f64], r: usize| v.get(r).copied().unwrap_or(f64::NAN);
        let name_column = spec.sample_id.and_then(|id| project.column(id));
        let mut points = Vec::new();
        let mut samples = Vec::new();
        for r in pd.rows() {
            let Some(p) = place(at(&pd.y, r), at(mg, r), at(na_k, r), at(cl, r), at(so4, r), at(hco3, r)) else {
                continue;
            };
            points.push(p);
            // Rows left out above do not shift the names: both lists grow together.
            if let Some(c) = name_column {
                let text = c.cell_text(r);
                samples.push(if text.trim().is_empty() { format!("Row {}", r + 1) } else { text });
            }
        }
        let name = |id| project.column(id).map(|c| c.display_name().to_string()).unwrap_or_default();
        let names = [name(pd.plot.y), name(spec.mg), name(spec.na_k), name(spec.cl), name(spec.so4), name(spec.hco3)];
        PiperData { points, samples, names }
    }
}

/// The sample legend's font line height in em, and the row pitch, as the parallel legend's.
const ROW_PITCH: f64 = 1.3;
/// The smallest font the sample legend shrinks to before it lists fewer samples (as pie legends).
const MIN_FONT_PT: f64 = 5.0;

/// How the sample legend fits its frame: the font size, how many samples it lists and whether a last row
/// says how many more there are.
struct Fit {
    fs: f64,
    shown: usize,
    more: bool,
}

fn needed_height(fs: f64, rows: usize) -> f64 {
    0.8 * fs + ROW_PITCH * fs * rows as f64
}

/// Shrinks the font (not below 5 pt) and then cuts the list so that its rows fit `avail` pt high.
fn fit(lg_size: f64, samples: usize, avail: f64) -> Fit {
    let mut fs = lg_size;
    while fs > MIN_FONT_PT && needed_height(fs, samples) > avail {
        fs = (fs - 0.5).max(MIN_FONT_PT);
    }
    if needed_height(fs, samples) <= avail {
        return Fit { fs, shown: samples, more: false };
    }
    // One row goes to "... N more".
    let rows = ((avail - 0.8 * fs) / (ROW_PITCH * fs)).floor().max(0.0) as usize;
    Fit { fs, shown: rows.saturating_sub(1).min(samples), more: true }
}

/// The sample legend's box at the anchor of its position, with the names it lists (cut to fit `room`, the width
/// right of the frame, when it is given).
struct Boxed {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    fit: Fit,
    names: Vec<String>,
}

fn legend_box(
    lg: &argos_core::graph::Legend,
    names: &[String],
    f: Rect,
    m: &dyn TextMeasurer,
    room: Option<f64>,
) -> Boxed {
    let mut fit = fit(lg.font.size_pt, names.len(), f.h);
    let mut shown: Vec<String> = names[..fit.shown].to_vec();
    let more = if fit.more { more_text(names.len() - fit.shown) } else { String::new() };
    // The box's width at font size `fs`: the sample cell, the gap, then the widest text.
    let width = |fs: f64, shown: &[String]| {
        let widest =
            shown.iter().chain(std::iter::once(&more)).map(|n| text::width(m, n, &lg.font, fs)).fold(0.0, f64::max);
        2.0 * 0.4 * fs + SAMPLE_EM * fs + 0.5 * fs + widest
    };
    if let Some(room) = room {
        // Right of a frame on a page, the legend keeps to the page: a smaller font first, then shorter names.
        while fit.fs > MIN_FONT_PT && width(fit.fs, &shown) > room {
            fit.fs = (fit.fs - 0.5).max(MIN_FONT_PT);
        }
        let fs = fit.fs;
        let text_room = room - (2.0 * 0.4 * fs + SAMPLE_EM * fs + 0.5 * fs);
        for n in shown.iter_mut() {
            *n = clip(m, n, &lg.font, fs, text_room);
        }
    }
    let w = width(fit.fs, &shown);
    let rows = fit.shown + usize::from(fit.more);
    let h = 2.0 * 0.4 * fit.fs + ROW_PITCH * fit.fs * rows as f64;
    let edge = 0.8 * fit.fs;
    let (x, y) = match lg.position {
        LegendPosition::Automatic => (f.x + f.w + crate::hexbin::BAR_GAP_PT, f.y),
        LegendPosition::TopLeft => (f.x + edge, f.y + edge),
        LegendPosition::TopRight => (f.x + f.w - edge - w, f.y + edge),
        LegendPosition::BottomLeft => (f.x + edge, f.y + f.h - edge - h),
        LegendPosition::BottomRight => (f.x + f.w - edge - w, f.y + f.h - edge - h),
        LegendPosition::ManualTopLeft { x, y } => (f.x + x * f.w, f.y + y * f.h),
        LegendPosition::Manual { x, y } => (f.x + x * f.w - w / 2.0, f.y + y * f.h - h / 2.0),
    };
    Boxed { x, y, w, h, fit, names: shown }
}

/// `text` cut at its end with "..." so that it is at most `max` pt wide (the whole text when it fits).
fn clip(m: &dyn TextMeasurer, text: &str, font: &Font, fs: f64, max: f64) -> String {
    if text::width(m, text, font, fs) <= max {
        return text.to_string();
    }
    // Found from the front, so that the work does not grow with the square of a very long name.
    let cut = |chars: usize| text.chars().take(chars).chain("...".chars()).collect::<String>();
    let fits = |chars: usize| text::width(m, &cut(chars), font, fs) <= max;
    let total = text.chars().count();
    let (mut short, mut long) = (0, 16.min(total));
    while long < total && fits(long) {
        (short, long) = (long, (2 * long).min(total));
    }
    // `short` characters fit (or are none), `long` do not.
    while long - short > 1 {
        let middle = short + (long - short) / 2;
        if fits(middle) { short = middle } else { long = middle }
    }
    cut(short)
}

/// Width of a sample's line sample cell in em, as the parallel legend's.
const SAMPLE_EM: f64 = 2.2;

fn more_text(n: usize) -> String {
    format!("... {n} more")
}

/// The legend's extent in the label edges of the frame `f`: its width when it is right of the frame. Returns
/// whether the legend is there.
pub(crate) fn label_edges(edges: &mut LabelEdges, layer: &Layer, pd: &PlotData, f: Rect, m: &dyn TextMeasurer) -> bool {
    let Some(p) = &pd.piper else { return false };
    if p.samples.is_empty() || !layer.legend.visible || layer.legend.position != LegendPosition::Automatic {
        return false;
    }
    let b = legend_box(&layer.legend, &p.samples, f, m, None);
    edges.right = edges.right.max(f.x + f.w + crate::hexbin::BAR_GAP_PT + b.w);
    true
}

/// The legend of the samples (T389): a symbol in the sample's colour and shape, then its name. Automatic places
/// it right of the frame, top aligned with it, within the page of width `page_w`. Nothing is drawn without names.
pub(crate) fn draw_legend(
    out: &mut Vec<Item>,
    layer: &Layer,
    pd: &PlotData,
    f: Rect,
    m: &dyn TextMeasurer,
    page_w: f64,
) {
    let lg = &layer.legend;
    let Some(p) = &pd.piper else { return };
    if !lg.visible || p.samples.is_empty() {
        return;
    }
    if let LegendPosition::ManualTopLeft { x, y } = lg.position {
        crate::legend_anchor::place(out, m, f, (x, y), |out, position| {
            let mut layer = layer.clone();
            layer.legend.position = position;
            draw_legend(out, &layer, pd, f, m, page_w);
        });
        return;
    }
    let room = (lg.position == LegendPosition::Automatic)
        .then_some(page_w - crate::layout::PAGE_MARGIN - (f.x + f.w + crate::hexbin::BAR_GAP_PT));
    let Boxed { x: x0, y: y0, w, h, fit, names } = legend_box(lg, &p.samples, f, m, room);
    if lg.background.is_some() || lg.frame {
        let stroke = lg.frame.then(|| Stroke::solid(lg.font.color, 0.75));
        out.push(Item::Rect { rect: Rect { x: x0, y: y0, w, h }, fill: lg.background, stroke });
    }
    let fs = fit.fs;
    let pad = 0.4 * fs;
    let row_h = ROW_PITCH * fs;
    let sample = SAMPLE_EM * fs;
    // The symbol keeps the plot's symbol size, but no bigger than the text it stands by.
    let r = (pd.plot.symbol.size_pt / 2.0).min(0.4 * fs);
    let font = Font { size_pt: fs, ..lg.font.clone() };
    for (k, name) in names.iter().enumerate() {
        let cy = y0 + pad + row_h * (k as f64 + 0.5);
        out.push(Item::Path {
            d: symbol(k, x0 + pad + sample / 2.0, cy, r),
            fill: Some(SAMPLE_COLORS[k % SAMPLE_COLORS.len()]),
            stroke: None,
        });
        let baseline = cy + (ASCENT - DESCENT) / 2.0 * fs;
        text::place(out, m, name, &font, fs, (x0 + pad + sample + 0.5 * fs, baseline), Anchor::Start, 0.0);
    }
    if fit.more {
        let k = p.samples.len() - fit.shown;
        let cy = y0 + pad + row_h * (fit.shown as f64 + 0.5);
        let baseline = cy + (ASCENT - DESCENT) / 2.0 * fs;
        text::place(out, m, &more_text(k), &font, fs, (x0 + pad + sample + 0.5 * fs, baseline), Anchor::Start, 0.0);
    }
}

fn line(out: &mut Vec<Item>, geom: &LayerGeometry, pts: &[(f64, f64)], closed: bool, stroke: &Stroke) {
    let mut d = String::new();
    for (k, &(x, y)) in pts.iter().enumerate() {
        let (px, py) = geom.data_to_page(x, y);
        if k == 0 { scene::move_to(&mut d, px, py) } else { scene::line_to(&mut d, px, py) }
    }
    if closed {
        d.push('Z');
    }
    out.push(Item::Path { d, fill: None, stroke: Some(stroke.clone()) });
}

fn lerp(p: (f64, f64), q: (f64, f64), t: f64) -> (f64, f64) {
    (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t)
}

/// Grid lines at the fractions `ts` parallel to each side of the polygon with corners `a`, `b`, `c` (a
/// triangle) or of the parallelogram `a`, `b`, `c`, `d`.
fn grid(out: &mut Vec<Item>, geom: &LayerGeometry, poly: &[(f64, f64)], ts: &[f64], stroke: &Stroke) {
    for &t in ts {
        if poly.len() == 3 {
            let (a, b, c) = (poly[0], poly[1], poly[2]);
            line(out, geom, &[lerp(a, b, t), lerp(a, c, t)], false, stroke);
            line(out, geom, &[lerp(b, a, t), lerp(b, c, t)], false, stroke);
            line(out, geom, &[lerp(c, a, t), lerp(c, b, t)], false, stroke);
        } else {
            let (a, b, c, d) = (poly[0], poly[1], poly[2], poly[3]);
            line(out, geom, &[lerp(a, b, t), lerp(d, c, t)], false, stroke);
            line(out, geom, &[lerp(a, d, t), lerp(b, c, t)], false, stroke);
        }
    }
}

/// Origin's increment colours of the samples (black, red, green, blue, cyan, magenta).
pub const SAMPLE_COLORS: [Color; 6] = [
    Color::rgb(0, 0, 0),
    Color::rgb(255, 0, 0),
    Color::rgb(0, 255, 0),
    Color::rgb(0, 0, 255),
    Color::rgb(0, 255, 255),
    Color::rgb(255, 0, 255),
];

/// Sample `k`'s symbol outline round `(px, py)` with half-size `r`: Origin's square, circle, up triangle,
/// down triangle and diamond in turn.
fn symbol(k: usize, px: f64, py: f64, r: f64) -> String {
    let mut d = String::new();
    let poly = |d: &mut String, pts: &[(f64, f64)]| {
        for (i, (x, y)) in pts.iter().enumerate() {
            if i == 0 { scene::move_to(d, px + x, py + y) } else { scene::line_to(d, px + x, py + y) }
        }
        d.push('Z');
    };
    match k % 5 {
        0 => poly(&mut d, &[(-r, -r), (r, -r), (r, r), (-r, r)]),
        1 => {
            let pts: Vec<(f64, f64)> = (0..24)
                .map(|i| {
                    let a = i as f64 / 24.0 * std::f64::consts::TAU;
                    (r * a.cos(), r * a.sin())
                })
                .collect();
            poly(&mut d, &pts);
        }
        2 => poly(&mut d, &[(0.0, -1.15 * r), (r, 0.85 * r), (-r, 0.85 * r)]),
        3 => poly(&mut d, &[(0.0, 1.15 * r), (r, -0.85 * r), (-r, -0.85 * r)]),
        _ => poly(&mut d, &[(0.0, -1.2 * r), (1.2 * r, 0.0), (0.0, 1.2 * r), (-1.2 * r, 0.0)]),
    }
    d
}

pub(crate) fn draw(out: &mut Vec<Item>, pd: &PlotData, geom: &LayerGeometry, font: &argos_core::graph::Font) {
    let Some(p) = &pd.piper else { return };
    let major = Stroke::solid(Color::rgb(128, 128, 128), 0.5);
    let minor = Stroke { dash: vec![1.0, 2.0], ..Stroke::solid(Color::rgb(192, 192, 192), 0.5) };
    let edge = Stroke::solid(Color::BLACK, 1.0);
    let polys = outlines();
    for poly in &polys {
        grid(out, geom, poly, &[0.1, 0.3, 0.5, 0.7, 0.9], &minor);
        grid(out, geom, poly, &[0.2, 0.4, 0.6, 0.8], &major);
        line(out, geom, poly, true, &edge);
    }
    // Labels: each labelled side runs from corner `from` to corner `to` and counts 0 to 100 toward `to`;
    // its title is written further out at its middle.
    let text = |out: &mut Vec<Item>, (x, y): (f64, f64), t: String, size: f64| {
        let (px, py) = geom.data_to_page(x, y);
        out.push(Item::Text(TextItem {
            x: px,
            y: py + 0.35 * size,
            text: t,
            family: font.family.clone(),
            size,
            bold: false,
            italic: false,
            color: Color::BLACK,
            anchor: Anchor::Middle,
            rotate_ccw: 0.0,
        }));
    };
    let n = &p.names;
    let (cat, an, dia) = (&polys[0], &polys[1], &polys[2]);
    let sides: [((f64, f64), (f64, f64), (f64, f64), String); 8] = [
        (cat[1], cat[0], centroid(cat), n[0].clone()),
        (cat[0], cat[2], centroid(cat), n[1].clone()),
        (cat[2], cat[1], centroid(cat), n[2].clone()),
        (an[0], an[1], centroid(an), n[3].clone()),
        (an[1], an[2], centroid(an), n[4].clone()),
        (an[2], an[0], centroid(an), n[5].clone()),
        (dia[3], dia[2], centroid(dia), format!("{}+{}", n[3], n[4])),
        (dia[1], dia[2], centroid(dia), format!("{}+{}", n[0], n[1])),
    ];
    for (from, to, centre, title) in sides {
        let mid = lerp(from, to, 0.5);
        let (ox, oy) = (mid.0 - centre.0, mid.1 - centre.1);
        let len = ox.hypot(oy).max(1e-9);
        let (ux, uy) = (ox / len, oy / len);
        for k in 0..=5 {
            let at = lerp(from, to, k as f64 / 5.0);
            text(out, (at.0 + 0.06 * ux, at.1 + 0.06 * uy), (k * 20).to_string(), 0.8 * font.size_pt);
        }
        text(out, (mid.0 + 0.16 * ux, mid.1 + 0.16 * uy), title, font.size_pt);
    }
    let r = pd.plot.symbol.size_pt / 2.0;
    for (k, sample) in p.points.iter().enumerate() {
        for &(x, y) in sample {
            let (px, py) = geom.data_to_page(x, y);
            out.push(Item::Path {
                d: symbol(k, px, py, r),
                fill: Some(SAMPLE_COLORS[k % SAMPLE_COLORS.len()]),
                stroke: None,
            });
        }
    }
}

fn centroid(poly: &[(f64, f64)]) -> (f64, f64) {
    let n = poly.len() as f64;
    (poly.iter().map(|p| p.0).sum::<f64>() / n, poly.iter().map(|p| p.1).sum::<f64>() / n)
}

#[cfg(test)]
mod tests {
    use crate::*;
    use argos_core::template::Template;
    use argos_core::{ColumnData, ColumnId, Designation, Project};

    #[test]
    fn each_sample_is_drawn_three_times_on_equal_x_and_y_units() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let ids: Vec<ColumnId> = [[3.1, 1.0], [1.2, 0.5], [0.8, 4.2], [0.6, 4.0], [0.9, 0.6], [3.5, 1.1]]
            .iter()
            .map(|v| p.add_column(b, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap())
            .collect();
        let g = p.plot_columns(Template::Piper, &ids).unwrap();
        let geom = &layout_geometry(&p, g).unwrap()[0];
        // One X unit is as long on the page as one Y unit, so the triangles are equilateral.
        let (x0, y0) = geom.data_to_page(0.0, 0.0);
        let (x1, _) = geom.data_to_page(1.0, 0.0);
        let (_, y1) = geom.data_to_page(0.0, 1.0);
        assert!(((x1 - x0) - (y0 - y1)).abs() < 0.5, "{} vs {}", x1 - x0, y0 - y1);
        let s = layout::build_scene(&p, g, &FixedMetrics).unwrap();
        // Origin's increment (T389): the first sample black, the second red, three points each.
        let filled = |c: argos_core::Color| {
            s.layers[0]
                .plots
                .iter()
                .filter(|it| matches!(it, scene::Item::Path { fill: Some(f), .. } if *f == c))
                .count()
        };
        assert_eq!((filled(argos_core::Color::BLACK), filled(argos_core::Color::RED)), (3, 3));
        // Each labelled side counts 0 to 100 by 20; the sides are titled with the column names.
        let texts: Vec<&str> = s.layers[0]
            .plots
            .iter()
            .filter_map(|it| if let scene::Item::Text(t) = it { Some(t.text.as_str()) } else { None })
            .collect();
        assert_eq!(texts.iter().filter(|t| **t == "100").count(), 8, "eight labelled sides");
        let name = |k: usize| p.column(ids[k]).unwrap().display_name().to_string();
        assert!(texts.contains(&name(0).as_str()) && texts.contains(&format!("{}+{}", name(3), name(4)).as_str()));
    }

    /// Six numeric columns and a name column for four samples: "Well 1", an empty name (row 2), "Spring" with
    /// no cations (left out of the diagram) and "River".
    fn named_samples(name_col: bool) -> (Project, argos_core::WindowId) {
        named_with(["Well 1", "", "Spring", "River"], name_col)
    }

    fn named_with(names: [&str; 4], name_col: bool) -> (Project, argos_core::WindowId) {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let rows =
            [[3.1, 1.0, 0.5, 2.0, 1.0, 3.0], [1.2, 0.5, 0.2, 1.0, 1.0, 1.0], [0.0; 6], [0.8, 4.2, 0.6, 1.0, 2.0, 1.0]];
        let ids: Vec<ColumnId> = (0..6)
            .map(|k| {
                let v = rows.iter().map(|r| r[k]).collect();
                p.add_column(b, 0, Designation::Y, ColumnData::numeric(v)).unwrap()
            })
            .collect();
        let names = names.map(String::from).to_vec();
        let sample_id = name_col.then(|| p.add_column(b, 0, Designation::Label, ColumnData::text(names)).unwrap());
        let g = p.plot_piper_named(&ids, sample_id).unwrap();
        (p, g)
    }

    fn overlay_texts(s: &scene::Scene) -> Vec<String> {
        s.layers[0]
            .overlay
            .iter()
            .filter_map(|it| if let scene::Item::Text(t) = it { Some(t.text.clone()) } else { None })
            .collect()
    }

    #[test]
    fn the_legend_names_each_drawn_sample_right_of_the_frame() {
        let (p, g) = named_samples(true);
        let geom = &layout_geometry(&p, g).unwrap()[0];
        let s = layout::build_scene(&p, g, &FixedMetrics).unwrap();
        let texts = overlay_texts(&s);
        // The left-out sample is not named; an empty name is the row's number, counted from 1.
        assert!(texts.contains(&"Well 1".to_string()) && texts.contains(&"River".to_string()), "{texts:?}");
        assert!(texts.contains(&"Row 2".to_string()), "{texts:?}");
        assert!(!texts.contains(&"Spring".to_string()), "{texts:?}");
        // Each name has its sample's symbol in its colour: the second sample is red, the third green.
        let right = geom.frame.x + geom.frame.w;
        let red = s.layers[0]
            .overlay
            .iter()
            .filter(|it| matches!(it, scene::Item::Path { fill: Some(f), .. } if *f == argos_core::Color::RED));
        assert_eq!(red.count(), 1, "one red symbol in the legend");
        let left_of_frame = s.layers[0]
            .overlay
            .iter()
            .filter(|it| matches!(it, scene::Item::Text(t) if t.x < right && t.text == "Row 2"));
        assert_eq!(left_of_frame.count(), 0, "the legend is right of the frame");
        assert!(
            s.layers[0].overlay.iter().any(|it| matches!(it, scene::Item::Text(t) if t.text == "River" && t.x > right))
        );
        // Every legend text ends inside the page.
        assert_inside_page(&p, g, &s);
    }

    /// Each text, symbol and box of the legend lies right of the frame and ends inside the page.
    fn assert_inside_page(p: &Project, g: argos_core::WindowId, s: &scene::Scene) {
        let page = p.graph(g).unwrap().page.width_pt;
        let geom = &layout_geometry(p, g).unwrap()[0];
        let right = geom.frame.x + geom.frame.w;
        for it in &s.layers[0].overlay {
            if let scene::Item::Path { d, .. } = it {
                let numbers: Vec<f64> = d
                    .split(|c: char| c.is_ascii_alphabetic() || c == ' ' || c == ',')
                    .filter_map(|n| n.parse().ok())
                    .collect();
                assert!(numbers.len() >= 6, "{d}");
                assert!(numbers.chunks(2).all(|at| at[0] >= right && at[0] <= page), "symbol {d}, page {page}");
            }
            if let scene::Item::Rect { rect, .. } = it {
                assert!(rect.x >= right && rect.x + rect.w <= page, "box {rect:?}, page {page}");
            }
            if let scene::Item::Text(t) = it {
                let end = t.x + t.text.chars().count() as f64 * 0.55 * t.size;
                assert!(
                    t.x >= right && end <= page,
                    "{} from {} to {end}, page {page}, frame {:?} size {}",
                    t.text,
                    t.x,
                    geom.frame,
                    t.size
                );
            }
        }
    }

    #[test]
    fn a_long_sample_name_keeps_the_legend_on_the_page() {
        // The Piper template links X:Y: the frame keeps its height per unit, so it gives up width (T389).
        let (unnamed, u) = named_samples(false);
        let whole = layout_geometry(&unnamed, u).unwrap()[0].frame;
        for name in ["Borehole at the northern boundary 2026", "Well 1"] {
            let (mut p, g) = named_with([name, "", "Spring", "River"], true);
            p.graph_mut(g).unwrap().layers[0].legend.frame = true;
            assert!(p.graph(g).unwrap().layers[0].xy_ratio.is_some(), "the Piper template links X:Y");
            let s = layout::build_scene(&p, g, &FixedMetrics).unwrap();
            assert!(overlay_texts(&s).contains(&name.to_string()), "{name}");
            assert!(s.layers[0].overlay.iter().any(|it| matches!(it, scene::Item::Rect { .. })), "the legend's box");
            assert_inside_page(&p, g, &s);
            // The frame gives up width and height alike: one X unit stays as long as one Y unit.
            let geom = &layout_geometry(&p, g).unwrap()[0];
            assert!(geom.frame.w < whole.w - 1.0, "{name}: {:?} of {whole:?}", geom.frame);
            let ((x0, y0), (x1, y1)) = (geom.data_to_page(0.0, 0.0), geom.data_to_page(1.0, 1.0));
            assert!(((x1 - x0) - (y0 - y1)).abs() < 0.5, "{name}: {} vs {}", x1 - x0, y0 - y1);
        }
    }

    /// [`FixedMetrics`] that counts the characters it measures.
    #[derive(Default)]
    struct Counting(std::sync::atomic::AtomicUsize);

    impl fonts::TextMeasurer for Counting {
        fn width(&self, text: &str, font: &argos_core::graph::Font, size_pt: f64) -> f64 {
            self.0.fetch_add(text.chars().count(), std::sync::atomic::Ordering::Relaxed);
            FixedMetrics.width(text, font, size_pt)
        }
    }

    #[test]
    fn a_very_long_name_is_cut_to_what_fits_without_measuring_it_again_and_again() {
        let font = argos_core::graph::Font::new("Arial", 10.0);
        // Ten points: 5.5 pt for each character, the three dots included.
        for (length, fitting) in [(20_000, 37), (20_000, 2), (20_000, 0), (41, 37), (41, 16)] {
            let m = Counting::default();
            let name = "x".repeat(length);
            let cut = super::clip(&m, &name, &font, 10.0, 5.5 * (fitting as f64 + 3.5));
            assert_eq!(cut, format!("{}...", "x".repeat(fitting)));
            let measured = m.0.into_inner();
            assert!(measured < length + 1000, "{measured} characters measured for {length}");
        }
        assert_eq!(super::clip(&FixedMetrics, "River", &font, 10.0, 27.6), "River");
        assert_eq!(super::clip(&FixedMetrics, "River at the mill", &font, 10.0, 1.0), "...");
    }

    #[test]
    fn without_a_name_column_the_ordinary_legend_still_draws() {
        // An old diagram, or one whose name column was deleted, with its legend switched on keeps the one-plot legend.
        let (mut p, g) = named_samples(false);
        let hidden = layout::build_scene(&p, g, &FixedMetrics).unwrap().layers[0].overlay.len();
        p.graph_mut(g).unwrap().layers[0].legend.visible = true;
        let shown = layout::build_scene(&p, g, &FixedMetrics).unwrap().layers[0].overlay.len();
        assert!(shown > hidden, "{shown} items with the legend, {hidden} without");
    }

    #[test]
    fn without_a_name_column_there_is_no_sample_legend() {
        let (p, g) = named_samples(false);
        let s = layout::build_scene(&p, g, &FixedMetrics).unwrap();
        let texts = overlay_texts(&s);
        assert!(!texts.iter().any(|t| t == "Well 1" || t == "Row 2"), "{texts:?}");
        assert!(!p.graph(g).unwrap().layers[0].legend.visible);
    }
}
