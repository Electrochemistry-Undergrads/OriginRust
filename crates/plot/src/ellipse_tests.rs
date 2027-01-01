//! Tests of the prediction ellipse drawn over a plot (T114). The reference numbers come from numpy (see
//! `argos_calc::ellipse`): for x = 1..8 and y = 2 1 4 3 6 5 8 7 the half widths are 9.00034623690163 on both axes.

use super::*;
use crate::scene::{Item, Scene};
use argos_core::graph::{Dash, EllipseLine};
use argos_core::template::Template;
use argos_core::{Color, ColumnData, Designation};

const X: [f64; 8] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
const Y: [f64; 8] = [2.0, 1.0, 4.0, 3.0, 6.0, 5.0, 8.0, 7.0];
const HALF: f64 = 9.000_346_236_901_63;

/// One scatter of the example on a plot with fixed axes from -10 to 20, with the ellipse when `level` is given.
fn project(level: Option<f64>) -> (Project, WindowId) {
    let mut p = Project::new();
    let b = p.add_workbook("Data");
    let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(X.to_vec())).unwrap();
    let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(Y.to_vec())).unwrap();
    let g = p.add_graph(Template::Scatter);
    p.add_plot_xy(g, 0, Some(x), y, None).unwrap();
    let l = &mut p.graph_mut(g).unwrap().layers[0];
    l.legend.visible = false;
    (l.x_axis.min, l.x_axis.max) = (Some(-10.0), Some(20.0));
    (l.y_axis.min, l.y_axis.max) = (Some(-10.0), Some(20.0));
    if let Some(level) = level {
        l.plots[0].decor.ellipse =
            Some(EllipseLine { level, color: Color::rgb(0, 0, 0), width_pt: 1.0, dash: Dash::Solid });
    }
    (p, g)
}

fn scene(p: &Project, g: WindowId) -> Scene {
    layout::build_scene(p, g, &FixedMetrics).unwrap()
}

/// The points of the outline drawn: the path that ends with a closing Z and is black.
fn outline(s: &Scene) -> Option<Vec<(f64, f64)>> {
    s.layers[0].plots.iter().find_map(|i| match i {
        Item::Path { d, stroke: Some(_), fill: None } if d.ends_with('Z') => {
            let nums: Vec<f64> = d
                .trim_end_matches('Z')
                .replace(['M', 'L'], " ")
                .split_whitespace()
                .map(|t| t.parse().unwrap())
                .collect();
            Some(nums.chunks(2).map(|c| (c[0], c[1])).collect())
        }
        _ => None,
    })
}

#[test]
fn the_outline_spans_the_half_widths_through_the_layer_transform() {
    let (p, g) = project(Some(0.95));
    let s = scene(&p, g);
    let pts = outline(&s).expect("the ellipse is drawn");
    assert_eq!(pts.len(), 200, "one point per place around the outline");
    let layer = &p.graph(g).unwrap().layers[0];
    let page = &p.graph(g).unwrap().page;
    let (width, height) = (layer.frame.width * page.width_pt, layer.frame.height * page.height_pt);
    // Over the axes of -10 to 20 (30 units) the outline is 2 * HALF wide and high.
    let xs = pts.iter().map(|q| q.0);
    let ys = pts.iter().map(|q| q.1);
    let span_x = xs.clone().fold(f64::MIN, f64::max) - xs.fold(f64::MAX, f64::min);
    let span_y = ys.clone().fold(f64::MIN, f64::max) - ys.fold(f64::MAX, f64::min);
    let expect_x = 2.0 * HALF / 30.0 * width;
    let expect_y = 2.0 * HALF / 30.0 * height;
    assert!((span_x - expect_x).abs() < 1e-3 * expect_x, "{span_x} against {expect_x}");
    assert!((span_y - expect_y).abs() < 1e-3 * expect_y, "{span_y} against {expect_y}");
    // The centre of the outline is the means (4.5, 4.5).
    let cx =
        (pts.iter().map(|q| q.0).fold(f64::MIN, f64::max) + pts.iter().map(|q| q.0).fold(f64::MAX, f64::min)) / 2.0;
    let left = layer.frame.left * page.width_pt;
    assert!((cx - (left + (4.5 + 10.0) / 30.0 * width)).abs() < 1e-3, "{cx}");
}

#[test]
fn without_an_ellipse_nothing_is_drawn_and_a_masked_row_changes_the_outline() {
    let (p, g) = project(None);
    assert!(outline(&scene(&p, g)).is_none());
    let (mut p, g) = project(Some(0.95));
    let before = outline(&scene(&p, g)).unwrap();
    let y = p.graph(g).unwrap().layers[0].plots[0].y;
    p.mask_data_cells(&[argos_core::DataCell { column: y, row: 7 }], true).unwrap();
    let after = outline(&scene(&p, g)).unwrap();
    assert_ne!(before, after, "the masked point leaves the ellipse out");
}

/// The ellipse of (A, B) is that of (B, A) turned over, so a row masked in the X column is left out like one masked in
/// the Y column, whether masked points are hidden or not.
#[test]
fn a_row_masked_in_the_x_column_is_left_out_like_one_masked_in_the_y_column() {
    for hide_masked in [false, true] {
        let drawn_with_mask_on = |x_column: bool| {
            let (mut p, g) = project(Some(0.95));
            p.hide_masked = hide_masked;
            let plot = &p.graph(g).unwrap().layers[0].plots[0];
            let column = if x_column { plot.x.unwrap() } else { plot.y };
            p.mask_data_cells(&[argos_core::DataCell { column, row: 7 }], true).unwrap();
            outline(&scene(&p, g)).unwrap()
        };
        assert!(drawn_with_mask_on(true) == drawn_with_mask_on(false), "hide masked points: {hide_masked}");
    }
}

#[test]
fn the_outline_keeps_its_width() {
    let (mut p, g) = project(Some(0.9));
    p.graph_mut(g).unwrap().layers[0].plots[0].decor.ellipse.as_mut().unwrap().width_pt = 2.0;
    let s = scene(&p, g);
    let stroke_width = s.layers[0].plots.iter().find_map(|i| match i {
        Item::Path { d, stroke: Some(st), .. } if d.ends_with('Z') => Some(st.width),
        _ => None,
    });
    assert_eq!(stroke_width, Some(2.0));
}

/// A column scatter draws its X as the column position with a jitter, and a box, pie or violin has no pairs at all:
/// an ellipse kept on such a plot (after the kind was changed in Plot Details) is not drawn, as for the trendlines.
#[test]
fn a_plot_that_does_not_draw_pairs_gets_no_outline() {
    let (mut p, g) = project(Some(0.95));
    assert!(outline(&scene(&p, g)).is_some(), "a scatter of pairs has the outline");
    p.graph_mut(g).unwrap().layers[0].plots[0].kind = argos_core::graph::PlotKind::ColumnScatter;
    assert!(outline(&scene(&p, g)).is_none(), "a column scatter has no outline");
}
