use super::*;
use crate::scene::{Item, Scene};
use argos_calc::trend::{self, TrendKind};
use argos_core::graph::{Dash, ScaleKind, Trendline};
use argos_core::scatter_matrix::ScatterMatrixOptions;
use argos_core::template::Template;
use argos_core::{Color, ColumnData, Designation};

const CURVE: Color = Color { r: 10, g: 200, b: 30, a: 255 };
const XS: [f64; 6] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
const YS: [f64; 6] = [2.1, 3.9, 6.2, 7.8, 10.1, 12.2];

fn project(xs: &[f64], ys: &[f64], kind: Template) -> (Project, WindowId) {
    let mut p = Project::new();
    let b = p.add_workbook("Data");
    let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(xs.to_vec())).unwrap();
    let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(ys.to_vec())).unwrap();
    let g = p.add_graph(kind);
    p.add_plot_xy(g, 0, Some(x), y, None).unwrap();
    let l = &mut p.graph_mut(g).unwrap().layers[0];
    l.legend.visible = false;
    (p, g)
}

fn add(p: &mut Project, g: WindowId, kind: TrendKind) -> &mut Trendline {
    let plot = &mut p.graph_mut(g).unwrap().layers[0].plots[0];
    let mut t = Trendline::new(kind);
    t.color = Some(CURVE);
    plot.decor.trendlines.push(t);
    plot.decor.trendlines.last_mut().unwrap()
}

fn scene(p: &Project, g: WindowId) -> Scene {
    layout::build_scene(p, g, &FixedMetrics).unwrap()
}

fn curves(s: &Scene) -> Vec<Vec<(f64, f64)>> {
    s.layers[0]
        .plots
        .iter()
        .filter_map(|i| match i {
            Item::Path { d, fill: None, stroke: Some(st) } if st.color == CURVE => Some(hit::path_points(d)),
            _ => None,
        })
        .collect()
}

/// The labels in the curve colour: text without markup, x and y of the first run. A label is a
/// row of runs (superscripts are runs of their own) that advance to the right.
fn texts(s: &Scene) -> Vec<(String, f64, f64)> {
    let mut out: Vec<(String, f64, f64)> = Vec::new();
    let mut last_x = f64::INFINITY;
    for i in s.layers[0].plots.iter().chain(&s.layers[0].overlay) {
        if let Item::Text(t) = i
            && t.color == CURVE
        {
            if t.x > last_x {
                out.last_mut().unwrap().0.push_str(&t.text);
            } else {
                out.push((t.text.clone(), t.x, t.y));
            }
            last_x = t.x;
        }
    }
    out
}

#[test]
fn linear_curve_matches_the_fit_across_the_data_range_with_a_label() {
    let (mut p, g) = project(&XS, &YS, Template::Scatter);
    add(&mut p, g, TrendKind::Linear);
    let s = scene(&p, g);
    let geom = &layout_geometry(&p, g).unwrap()[0];
    let c = curves(&s);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].len(), 200);
    let fit = trend::fit(TrendKind::Linear, &XS, &YS).unwrap();
    for (k, pt) in c[0].iter().enumerate() {
        let x = 1.0 + 5.0 * k as f64 / 199.0;
        let want = geom.data_to_page(x, fit.eval(x));
        assert!((pt.0 - want.0).abs() < 0.02 && (pt.1 - want.1).abs() < 0.02, "{k}: {pt:?} {want:?}");
    }
    let t = texts(&s);
    assert_eq!(t.len(), 1);
    let want = format!("{}, R\\+(2) = {}", fit.equation(4), trend::sig_str(fit.r2.unwrap(), 4));
    assert_eq!(t[0].0, crate::markup::plain(&want));
    assert!(t[0].0.starts_with("y = 2.02x"), "{}", t[0].0);
    // Top left inside the frame.
    assert!(t[0].1 > geom.frame.x && t[0].1 < geom.frame.x + 20.0);
    assert!(t[0].2 > geom.frame.y && t[0].2 < geom.frame.y + 30.0);
}

#[test]
fn label_options_offset_and_one_line_per_trendline() {
    let (mut p, g) = project(&XS, &YS, Template::Scatter);
    add(&mut p, g, TrendKind::Linear).show_r2 = false;
    add(&mut p, g, TrendKind::Exponential).show_equation = false;
    let t = texts(&scene(&p, g));
    assert_eq!(t.len(), 2);
    assert!(t[0].0.starts_with("y = ") && !t[0].0.contains("R"));
    assert!(t[1].0.starts_with("R2 = ") && !t[1].0.contains("y ="));
    assert!(t[1].2 > t[0].2 + 5.0, "second line below the first");
    let before = t[0].clone();
    add(&mut p, g, TrendKind::Power).label_offset_pt = (10.0, 7.0);
    let t = texts(&scene(&p, g));
    assert_eq!(t.len(), 3);
    assert_eq!((t[0].1, t[0].2), (before.1, before.2));
    assert!((t[2].1 - t[0].1 - 10.0).abs() < 1e-9);
}

#[test]
fn moving_average_draws_its_points_and_no_label() {
    let (mut p, g) = project(&XS, &YS, Template::Scatter);
    add(&mut p, g, TrendKind::MovingAverage { window: 3 });
    let s = scene(&p, g);
    let geom = &layout_geometry(&p, g).unwrap()[0];
    let c = curves(&s);
    assert_eq!(c[0].len(), 4);
    let want = trend::moving_average(&XS, &YS, 3);
    for (pt, w) in c[0].iter().zip(want) {
        let q = geom.data_to_page(w.0, w.1);
        assert!((pt.0 - q.0).abs() < 0.02 && (pt.1 - q.1).abs() < 0.02);
    }
    assert!(texts(&s).is_empty());
}

#[test]
fn log_axis_samples_evenly_along_the_axis_and_reversed_axes_work() {
    let xs = [1.0, 10.0, 100.0, 1000.0];
    let ys = [3.0, 5.0, 8.0, 9.5];
    let (mut p, g) = project(&xs, &ys, Template::Scatter);
    p.graph_mut(g).unwrap().layers[0].x_axis.scale = ScaleKind::Log10;
    add(&mut p, g, TrendKind::Logarithmic);
    let s = scene(&p, g);
    let geom = &layout_geometry(&p, g).unwrap()[0];
    let c = &curves(&s)[0];
    assert_eq!(c.len(), 200);
    let step = c[1].0 - c[0].0;
    assert!(step > 0.0);
    assert!(c.windows(2).all(|w| ((w[1].0 - w[0].0) - step).abs() < 0.05), "even page spacing on a log axis");
    let fit = trend::fit(TrendKind::Logarithmic, &xs, &ys).unwrap();
    let want = geom.data_to_page(1000.0, fit.eval(1000.0));
    let last = c[199];
    assert!((last.0 - want.0).abs() < 0.02 && (last.1 - want.1).abs() < 0.02);
    // The logarithmic fit is a straight line on a log X axis.
    let slope = (c[199].1 - c[0].1) / (c[199].0 - c[0].0);
    assert!(c.iter().all(|q| (q.1 - (c[0].1 + slope * (q.0 - c[0].0))).abs() < 0.05));
    // Reversed X: the same curve mirrored.
    p.graph_mut(g).unwrap().layers[0].x_axis.reverse = true;
    let s2 = scene(&p, g);
    let c2 = &curves(&s2)[0];
    assert_eq!(c2.len(), 200);
    assert!(c2[0].0 > c2[199].0);
}

#[test]
fn a_fit_that_cannot_be_made_draws_nothing() {
    let (mut p, g) = project(&XS, &YS, Template::Scatter);
    add(&mut p, g, TrendKind::Linear);
    let clean = scene(&p, g);
    // A power fit of data with non-positive values uses the positive points only; a fit that
    // cannot be made draws nothing.
    let (mut q, h) = project(&[1.0], &[1.0], Template::Scatter);
    add(&mut q, h, TrendKind::Linear);
    let s = scene(&q, h);
    assert!(curves(&s).is_empty() && texts(&s).is_empty());
    assert_eq!(curves(&clean).len(), 1);
}

#[test]
fn style_and_hidden_kinds() {
    let (mut p, g) = project(&XS, &YS, Template::Scatter);
    {
        let t = add(&mut p, g, TrendKind::Polynomial { order: 2 });
        t.width_pt = 3.0;
        t.dash = Dash::Dash;
    }
    let s = scene(&p, g);
    let st = s.layers[0]
        .plots
        .iter()
        .find_map(|i| match i {
            Item::Path { stroke: Some(st), .. } if st.color == CURVE => Some(st.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(st.width, 3.0);
    assert!(!st.dash.is_empty());
    // Auto colour is the plot's colour.
    let plot_color = Color { r: 1, g: 2, b: 3, a: 255 };
    let plot = &mut p.graph_mut(g).unwrap().layers[0].plots[0];
    plot.decor.trendlines[0].color = None;
    plot.symbol.color = plot_color;
    let s = scene(&p, g);
    assert!(
        s.layers[0]
            .overlay
            .iter()
            .any(|i| matches!(i, Item::Text(t) if t.color == plot_color && t.text.starts_with("y")))
    );
}

#[test]
fn graphs_without_trendlines_export_byte_identically() {
    let (mut p, g) = project(&XS, &YS, Template::LineSymbol);
    let before = render_svg(&p, g).unwrap();
    add(&mut p, g, TrendKind::Linear);
    let with = render_svg(&p, g).unwrap();
    assert_ne!(with, before);
    p.graph_mut(g).unwrap().layers[0].plots[0].decor.trendlines.clear();
    assert_eq!(render_svg(&p, g).unwrap(), before);
}

#[test]
fn labels_of_layers_sharing_a_frame_stack_instead_of_overlapping() {
    let (mut p, g) = project(&XS, &YS, Template::DoubleY);
    let r = p.add_right_y_layer(g, 0).unwrap();
    let b = p.add_workbook("Right");
    let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(XS.to_vec())).unwrap();
    let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(YS.map(|v| v * 100.0).to_vec())).unwrap();
    p.add_plot_xy(g, r, Some(x), y, None).unwrap();
    for layer in [0, r] {
        let plot = &mut p.graph_mut(g).unwrap().layers[layer].plots[0];
        let mut t = Trendline::new(TrendKind::Linear);
        t.color = Some(CURVE);
        t.show_r2 = false;
        plot.decor.trendlines.push(t);
    }
    let s = scene(&p, g);
    let label_ys = |layer: usize| -> Vec<f64> {
        let mut out: Vec<f64> = Vec::new();
        for i in &s.layers[layer].overlay {
            if let Item::Text(t) = i
                && t.color == CURVE
                && !out.iter().any(|y| (y - t.y).abs() < 1e-9)
            {
                out.push(t.y);
            }
        }
        out
    };
    let (left, right) = (label_ys(0), label_ys(r));
    assert_eq!((left.len(), right.len()), (1, 1));
    assert!(right[0] > left[0] + 5.0, "right layer label {} below left {}", right[0], left[0]);
}

#[test]
fn label_hits_keep_plot_and_trendline_indices_when_other_curves_have_no_label() {
    use crate::scene::{ItemList, ObjectKind};
    let (mut p, g) = project(&XS, &YS, Template::Scatter);
    add(&mut p, g, TrendKind::MovingAverage { window: 2 });
    add(&mut p, g, TrendKind::Linear);
    let mut second = p.graph(g).unwrap().layers[0].plots[0].clone();
    second.decor.trendlines = vec![Trendline::new(TrendKind::Exponential)];
    p.graph_mut(g).unwrap().layers[0].plots.push(second);
    let s = scene(&p, g);
    let labels: Vec<_> =
        s.layers[0].objects.iter().filter(|o| matches!(o.kind, ObjectKind::TrendlineLabel { .. })).collect();
    assert_eq!(labels.len(), 2);
    for (o, kind) in labels.iter().zip([
        ObjectKind::TrendlineLabel { plot: 0, trendline: 1 },
        ObjectKind::TrendlineLabel { plot: 1, trendline: 0 },
    ]) {
        assert_eq!(o.kind, kind);
        assert_eq!(o.list, ItemList::Overlay);
        assert!(s.layers[0].overlay[o.items.clone()].iter().all(|it| matches!(it, Item::Text(_))));
        let at = (o.bounds.x + o.bounds.w / 2.0, o.bounds.y + o.bounds.h / 2.0);
        assert_eq!(hit::hit_test(&s, at, 0.0), hit::Hit::Object { layer: 0, kind });
    }
    p.graph_mut(g).unwrap().layers[0].display.show_data = false;
    assert!(!scene(&p, g).layers[0].objects.iter().any(|o| matches!(o.kind, ObjectKind::TrendlineLabel { .. })));
}

#[test]
fn moved_label_is_unclipped_above_data_and_leaves_the_fitted_curve_unchanged() {
    use crate::scene::ObjectKind;
    let (mut p, g) = project(&XS, &YS, Template::Scatter);
    add(&mut p, g, TrendKind::Linear);
    let original = scene(&p, g);
    let before = texts(&original)[0].clone();
    {
        let layer = &mut p.graph_mut(g).unwrap().layers[0];
        layer.display.data_on_top = true;
        layer.plots[0].decor.trendlines[0].label_offset_pt = (30.0, -70.0);
    }
    let moved = scene(&p, g);
    assert_eq!(curves(&moved), curves(&original));
    let after = texts(&moved)[0].clone();
    assert_eq!(after.0, before.0);
    assert!((after.1 - before.1 - 30.0).abs() < 1e-9);
    assert!((after.2 - before.2 + 70.0).abs() < 1e-9);
    let label = moved.layers[0].objects.iter().find(|o| matches!(o.kind, ObjectKind::TrendlineLabel { .. })).unwrap();
    assert!(label.items.start >= moved.layers[0].underlay_len);
    assert!(label.bounds.y + label.bounds.h < moved.layers[0].clip.y);
    let at = (label.bounds.x + label.bounds.w / 2.0, label.bounds.y + label.bounds.h / 2.0);
    assert_eq!(hit::hit_test(&moved, at, 0.0), hit::Hit::Object { layer: 0, kind: label.kind });
    let svg = crate::svg::write_svg(&moved);
    assert!(svg.find("class=\"overlay\"").unwrap() < svg.find("y = ").unwrap());
    let bounds = fit_content_bounds(&p, g).unwrap().unwrap();
    assert!(bounds.1 < moved.layers[0].clip.y - 30.0, "Fit Page includes the moved label");
}

#[test]
fn curve_hits_follow_paint_order_above_coincident_data_in_both_layer_orders() {
    use crate::scene::{ItemList, ObjectKind};
    let ys = XS.map(|x| 2.0 * x);
    let (mut p, g) = project(&XS, &ys, Template::Line);
    for _ in 0..2 {
        let t = add(&mut p, g, TrendKind::Linear);
        t.show_equation = false;
        t.show_r2 = false;
    }
    for data_on_top in [false, true] {
        p.graph_mut(g).unwrap().layers[0].display.data_on_top = data_on_top;
        let s = scene(&p, g);
        let objects: Vec<_> =
            s.layers[0].objects.iter().filter(|o| matches!(o.kind, ObjectKind::TrendlineCurve { .. })).collect();
        assert_eq!(objects.len(), 2);
        for (index, object) in objects.iter().enumerate() {
            assert_eq!(object.kind, ObjectKind::TrendlineCurve { plot: 0, trendline: index });
            assert_eq!(object.list, ItemList::Plots);
            assert!(s.layers[0].plots[object.items.clone()].iter().all(|it| matches!(it, Item::Path { .. })));
        }
        let at = curves(&s)[0][100];
        assert_eq!(
            hit::hit_test(&s, at, 2.0),
            hit::Hit::Object { layer: 0, kind: ObjectKind::TrendlineCurve { plot: 0, trendline: 1 } }
        );
    }
}

#[test]
fn curve_hits_include_thick_strokes_and_respect_the_data_clip() {
    use crate::scene::ObjectKind;
    let (mut p, g) = project(&XS, &[4.0; 6], Template::Line);
    let t = add(&mut p, g, TrendKind::Linear);
    t.width_pt = 12.0;
    t.show_equation = false;
    t.show_r2 = false;
    let s = scene(&p, g);
    let at = curves(&s)[0][100];
    assert_eq!(
        hit::hit_test(&s, (at.0, at.1 + 5.0), 0.0),
        hit::Hit::Object { layer: 0, kind: ObjectKind::TrendlineCurve { plot: 0, trendline: 0 } }
    );
    let axis = &mut p.graph_mut(g).unwrap().layers[0].y_axis;
    axis.min = Some(-1.0);
    axis.max = Some(1.0);
    let clipped = scene(&p, g);
    let at = curves(&clipped)[0][100];
    assert!(at.1 < clipped.layers[0].clip.y);
    assert!(!matches!(
        hit::hit_test(&clipped, at, 0.0),
        hit::Hit::Object { kind: ObjectKind::TrendlineCurve { .. }, .. }
    ));
}

#[test]
fn upper_layer_data_keeps_priority_over_a_lower_fitted_curve() {
    use crate::scene::ObjectKind;
    use argos_core::graph::LayerDrawingOrder;
    let ys = XS.map(|x| 2.0 * x);
    let (mut p, g) = project(&XS, &ys, Template::Line);
    let t = add(&mut p, g, TrendKind::Linear);
    t.show_equation = false;
    t.show_r2 = false;
    let graph = p.graph_mut(g).unwrap();
    graph.page.style.layer_drawing_order = LayerDrawingOrder::LayerByLayer;
    let mut upper = graph.layers[0].clone();
    upper.plots[0].decor.trendlines.clear();
    upper.plots[0].line.width_pt = 4.0;
    graph.layers.push(upper);
    let s = scene(&p, g);
    let at = curves(&s)[0][100];
    assert_eq!(hit::hit_test(&s, at, 2.0), hit::Hit::Object { layer: 1, kind: ObjectKind::Plot(0) });
}

#[test]
fn pearson_r_of_a_line_is_negative_for_a_falling_slope() {
    let ys: Vec<f64> = XS.iter().map(|x| 10.0 - 2.0 * x).collect();
    let (mut p, g) = project(&XS, &ys, Template::Scatter);
    let t = add(&mut p, g, TrendKind::Linear);
    (t.show_equation, t.show_r2, t.show_r) = (false, false, true);
    let t = texts(&scene(&p, g));
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].0, crate::markup::plain("Pearson's r = -1"));
}

#[test]
fn adjusted_r_square_and_pearson_r_are_hand_computed_for_a_noisy_line() {
    // x 1..5, y 1 3 2 5 4: Sxy = 8, Sxx = Syy = 10, so r = 0.8, R-square 0.64 and adjusted
    // R-square 1 - 0.36 * 4 / 3 = 0.52 with n = 5.
    let (xs, ys) = ([1.0, 2.0, 3.0, 4.0, 5.0], [1.0, 3.0, 2.0, 5.0, 4.0]);
    let (mut p, g) = project(&xs, &ys, Template::Scatter);
    let t = add(&mut p, g, TrendKind::Linear);
    (t.show_equation, t.show_r2, t.show_r, t.show_adj_r2) = (false, false, true, true);
    // Each value takes a line of its own, one below the other from the top left corner.
    let t = texts(&scene(&p, g));
    assert_eq!(t.len(), 2);
    assert_eq!(t[0].0, crate::markup::plain("Pearson's r = 0.8"));
    assert_eq!(t[1].0, crate::markup::plain("Adj. R\\+(2) = 0.52"));
    assert!(t[1].2 > t[0].2, "the adjusted R-square is written below Pearson's r");
}

#[test]
fn fitted_labels_of_an_eight_variable_matrix_stay_inside_their_cells() {
    // Every off-diagonal cell of an 8 x 8 matrix with Linear Fit, Pearson's r and Adj. R-Square: each label
    // line, measured as the test measurer does, lies inside its layer's frame, not over a neighbour.
    let mut p = Project::new();
    let b = p.add_workbook("Data");
    let cols: Vec<_> = (0..8)
        .map(|k| {
            let v: Vec<f64> =
                (0..30).map(|i| i as f64 * (1.0 + 0.1 * k as f64) + ((i * 7 + k * 3) % 5) as f64).collect();
            p.add_column(b, 0, Designation::Y, ColumnData::numeric(v)).unwrap()
        })
        .collect();
    let options = ScatterMatrixOptions { linear_fit: true, pearson_r: true, adj_r2: true, ..Default::default() };
    let g = p.plot_scatter_matrix(&cols, &options).unwrap();
    let s = scene(&p, g);
    let red = Color::rgb(255, 0, 0);
    let mut labels = 0;
    for (k, layer) in s.layers.iter().enumerate() {
        // The frame is a fraction of the page; the scene is in points.
        let page = &p.graph(g).unwrap().page;
        let f = p.graph(g).unwrap().layers[k].frame;
        let (left, top) = (f.left * page.width_pt, f.top * page.height_pt);
        let (width, height) = (f.width * page.width_pt, f.height * page.height_pt);
        for item in &layer.overlay {
            if let Item::Text(t) = item
                && t.color == red
            {
                labels += 1;
                let text_w = t.text.chars().count() as f64 * 0.55 * t.size;
                assert!(t.x >= left && t.x + text_w <= left + width, "layer {k}: {:?} leaves the cell", t.text);
                assert!(t.y - t.size >= top && t.y <= top + height, "layer {k}: {:?} leaves the cell", t.text);
            }
        }
    }
    assert!(labels >= 56 * 2, "two label lines in each of the 56 off-diagonal cells, got {labels}");
}

#[test]
fn fitted_labels_stay_in_their_cells_above_the_data_on_a_page_of_another_size() {
    // Pages in inches: small, low and wide, narrow and tall; then values whose long tick labels need room.
    for (w, h, from) in [(5.0, 4.0, 0.0), (11.0, 2.0, 0.0), (3.0, 9.0, 0.0), (11.0, 8.5, 1234567.0)] {
        let (page_w, page_h) = (w * 72.0, h * 72.0);
        let mut p = Project::new();
        let b = p.add_workbook("Data");
        let data: Vec<Vec<f64>> = [1.0, -2.0, 0.5]
            .iter()
            .map(|slope| (0..30).map(|i| from + slope * i as f64 + ((i * 7) % 5) as f64).collect())
            .collect();
        let cols: Vec<_> =
            data.iter().map(|v| p.add_column(b, 0, Designation::Y, ColumnData::numeric(v.clone())).unwrap()).collect();
        let options = ScatterMatrixOptions {
            linear_fit: true,
            pearson_r: true,
            adj_r2: true,
            page_width_pt: Some(page_w),
            page_height_pt: Some(page_h),
            ..Default::default()
        };
        let g = p.plot_scatter_matrix(&cols, &options).unwrap();
        crate::fit_scatter_matrix_labels(&mut p, g);
        let s = scene(&p, g);
        let drawn = crate::layout_geometry(&p, g).unwrap();
        let graph = p.graph(g).unwrap();
        assert_eq!((graph.page.width_pt, graph.page.height_pt), (page_w, page_h));
        let mut labels = 0;
        for (k, layer) in s.layers.iter().enumerate() {
            let l = &graph.layers[k];
            // The frame as drawn: smaller than stored where the tick labels need the room.
            let crate::Rect { x: left, y: top, w: width, h: height } = drawn[k].frame;
            let highest = data[k / 3].iter().copied().fold(f64::MIN, f64::max);
            let (lo, hi) = (l.y_axis.min.unwrap(), l.y_axis.max.unwrap());
            // The top edge of the highest symbol.
            let highest =
                top + height * (hi - highest) / (hi - lo) - l.plots.first().map_or(0.0, |p| p.symbol.size_pt / 2.0);
            for item in &layer.overlay {
                if let Item::Text(t) = item
                    && t.color == Color::rgb(255, 0, 0)
                {
                    labels += 1;
                    let text_w = t.text.chars().count() as f64 * 0.55 * t.size;
                    let what = format!("page {w} x {h}, layer {k}: {:?}", t.text);
                    assert!(t.x >= left && t.x + text_w <= left + width, "{what} leaves the cell");
                    assert!(t.y - t.size >= top, "{what} leaves the cell");
                    assert!(t.y <= highest, "{what} lies on the data");
                }
            }
        }
        assert!(labels >= 12, "two lines in each of the 6 off-diagonal cells, got {labels}");
    }
}

#[test]
fn two_points_give_pearson_r_but_no_adjusted_r_square() {
    let (mut p, g) = project(&[1.0, 2.0], &[1.0, 3.0], Template::Scatter);
    let t = add(&mut p, g, TrendKind::Linear);
    (t.show_equation, t.show_r2, t.show_r, t.show_adj_r2) = (false, false, true, true);
    let t = texts(&scene(&p, g));
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].0, crate::markup::plain("Pearson's r = 1"));
}

#[test]
fn a_constant_y_writes_neither_r_nor_adjusted_r_square() {
    let (mut p, g) = project(&XS, &[4.0; 6], Template::Scatter);
    let t = add(&mut p, g, TrendKind::Linear);
    (t.show_equation, t.show_r2, t.show_r, t.show_adj_r2) = (false, false, true, true);
    assert!(texts(&scene(&p, g)).is_empty());
}

#[test]
fn r_switches_are_off_by_default_and_old_trendlines_load_with_them_off() {
    let json = serde_json::to_string(&Trendline::new(TrendKind::Linear)).unwrap();
    assert!(!json.contains("\"show_r\":") && !json.contains("show_adj_r2"), "a default saves as before: {json}");
    let old: Trendline = serde_json::from_str(&json).unwrap();
    assert!(!old.show_r && !old.show_adj_r2);
    let mut on = Trendline::new(TrendKind::Linear);
    on.show_r = true;
    let back: Trendline = serde_json::from_str(&serde_json::to_string(&on).unwrap()).unwrap();
    assert!(back.show_r && !back.show_adj_r2);
}
