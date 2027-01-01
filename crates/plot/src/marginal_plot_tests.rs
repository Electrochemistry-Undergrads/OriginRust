//! Marginal histograms and box charts (T110, graphing spec "Marginal plots").

use super::*;
use argos_core::graph::{HistogramStyle, PlotKind};
use argos_core::marginal::MarginalSide;
use argos_core::template::Template;
use argos_core::{Color, ColumnData, Designation};

/// Origin's probe data: twelve points.
fn project(t: Template) -> (Project, WindowId) {
    let mut p = Project::new();
    let b = p.add_workbook("");
    let xs = vec![1.2, 2.5, 2.9, 3.1, 3.8, 4.4, 4.9, 5.5, 6.1, 7.3, 2.2, 3.5];
    let ys = vec![2.1, 3.9, 3.2, 5.5, 4.1, 6.3, 5.2, 7.7, 6.4, 8.8, 2.9, 4.6];
    p.add_column(b, 0, Designation::X, ColumnData::numeric(xs)).unwrap();
    let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(ys)).unwrap();
    let g = p.plot_columns(t, &[y]).unwrap();
    (p, g)
}

fn geometries(p: &Project, g: WindowId) -> Vec<LayerGeometry> {
    let graph = p.graph(g).unwrap();
    let pds: Vec<data::LayerData> = graph.layers.iter().map(|l| data::collect(p, l)).collect();
    layout::graph_geometry(p, graph, &pds, &FixedMetrics)
}

#[test]
fn the_margins_share_the_scatters_scales_and_hold_the_counts() {
    let (p, g) = project(Template::MarginalHistograms);
    let geoms = geometries(&p, g);
    let (scatter, top, right) = (&geoms[0], &geoms[1], &geoms[2]);
    assert_eq!((top.x.min, top.x.max), (scatter.x.min, scatter.x.max));
    assert_eq!((right.y.min, right.y.max), (scatter.y.min, scatter.y.max));
    // Above and right of the scatter, touching it.
    assert!((top.frame.y + top.frame.h - scatter.frame.y).abs() < 0.01);
    assert!((right.frame.x - (scatter.frame.x + scatter.frame.w)).abs() < 0.01);
    assert!(top.y.min <= 0.0 && top.y.max >= 1.0);
    let s = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    let bars = |l: usize| {
        s.layers[l]
            .plots
            .iter()
            .filter(|it| matches!(it, scene::Item::Path { fill: Some(c), .. } if *c == Color::rgb(192, 192, 192)))
            .count()
    };
    assert!(bars(1) >= 3 && bars(2) >= 3, "{} {}", bars(1), bars(2));
}

#[test]
fn a_marginal_box_lies_on_top_and_stands_on_the_right() {
    let (p, g) = project(Template::MarginalBoxCharts);
    let geoms = geometries(&p, g);
    let s = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    let boxes: Vec<Vec<f64>> = [1, 2]
        .iter()
        .map(|&l| {
            let d = s.layers[l]
                .plots
                .iter()
                .find_map(|it| match it {
                    scene::Item::Path { d, fill: None, stroke: Some(st) }
                        if st.color == Color::RED && d.ends_with('Z') =>
                    {
                        Some(d.clone())
                    }
                    _ => None,
                })
                .unwrap();
            d.split(['M', 'L', ' ', 'Z']).filter_map(|t| t.parse().ok()).collect()
        })
        .collect();
    // Top: wider than tall; right: taller than wide.
    let (w, h) = ((boxes[0][2] - boxes[0][0]).abs(), (boxes[0][5] - boxes[0][1]).abs());
    assert!(w > h, "{:?}", boxes[0]);
    let (w, h) = ((boxes[1][2] - boxes[1][0]).abs(), (boxes[1][5] - boxes[1][1]).abs());
    assert!(h > w, "{:?}", boxes[1]);
    // The top box runs from Q1 to Q3 of the X values on the scatter's X scale.
    let q1 = argos_calc::stats::quantile_origin(&[1.2, 2.2, 2.5, 2.9, 3.1, 3.5, 3.8, 4.4, 4.9, 5.5, 6.1, 7.3], 0.25);
    let (x, _) = geoms[0].data_to_page(q1, 0.0);
    assert!((boxes[0][0] - x).abs() < 0.01, "{} {x}", boxes[0][0]);
}

/// The density curve of a marginal plot of `values` in the top margin, as (value, density) points.
fn curve_of(values: &[f64], kind: PlotKind) -> Option<Vec<(f64, f64)>> {
    let m = marginal_plot::MarginalData::new(values, MarginalSide::Top, &HistogramStyle::default(), kind, 1.0)?;
    match m.shape {
        marginal_plot::MarginalShape::Curve(points) => Some(points),
        _ => None,
    }
}

/// The density at `x` by linear interpolation between the curve's points.
fn density_at_x(points: &[(f64, f64)], x: f64) -> f64 {
    let i = points.windows(2).position(|w| w[0].0 <= x && x <= w[1].0).expect("x inside the curve");
    let ((x0, d0), (x1, d1)) = (points[i], points[i + 1]);
    d0 + (d1 - d0) * (x - x0) / (x1 - x0)
}

#[test]
fn a_density_curve_is_the_kernel_estimate_with_origins_scott_bandwidth() {
    // X = 0, 0, 0, 10, 10, 10: the bandwidth is 0.9 * 5.4772 * 6^(-1/5) = 3.4449, computed apart from Argos.
    let points = curve_of(&[0.0, 0.0, 0.0, 10.0, 10.0, 10.0], PlotKind::MarginalDensity).unwrap();
    assert!((density_at_x(&points, 5.0) - 0.0403907575).abs() < 1e-4, "{}", density_at_x(&points, 5.0));
    assert!((density_at_x(&points, 0.0) - 0.0587606295).abs() < 1e-4, "{}", density_at_x(&points, 0.0));
    // Two bandwidths beyond the data cut small tails: the area is a little under 1.
    let area: f64 = points.windows(2).map(|w| (w[1].0 - w[0].0) * (w[0].1 + w[1].1) / 2.0).sum();
    assert!((0.97..=1.0).contains(&area), "{area}");
}

#[test]
fn a_density_curve_needs_two_values_with_a_spread_and_skips_missing_ones() {
    assert!(curve_of(&[3.0, 3.0, 3.0], PlotKind::MarginalDensity).is_none(), "constant data has no curve");
    assert!(curve_of(&[3.0], PlotKind::MarginalDensity).is_none());
    assert!(curve_of(&[1.0, 2.0], PlotKind::MarginalDensity).is_some(), "two points have one");
    let with_gaps = curve_of(&[1.0, f64::NAN, 2.0, 4.0, f64::INFINITY], PlotKind::MarginalDensity);
    assert_eq!(with_gaps, curve_of(&[1.0, 2.0, 4.0], PlotKind::MarginalDensity));
}

/// The numbers of a path's `d` string, as x, y pairs.
fn pairs(d: &str) -> Vec<(f64, f64)> {
    let nums: Vec<f64> = d.split(['M', 'L', ' ', 'Z']).filter_map(|t| t.parse().ok()).collect();
    nums.chunks(2).map(|c| (c[0], c[1])).collect()
}

/// The filled paths (fill set, no stroke) of layer `l` of a scene.
fn fills(s: &scene::Scene, l: usize) -> Vec<Vec<(f64, f64)>> {
    s.layers[l]
        .plots
        .iter()
        .filter_map(|it| match it {
            scene::Item::Path { d, fill: Some(_), stroke: None } => Some(pairs(d)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_density_margins_fill_down_to_the_base_and_outline_the_curve() {
    let (p, g) = project(Template::MarginalDensityCurves);
    let geoms = geometries(&p, g);
    let s = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    let (top, right) = (fills(&s, 1), fills(&s, 2));
    assert_eq!((top.len(), right.len()), (1, 1));
    // Top margin: wider than tall, and its base touches the lower edge of the frame (density 0).
    let bottom = geoms[1].frame.y + geoms[1].frame.h;
    let xs: Vec<f64> = top[0].iter().map(|p| p.0).collect();
    let ys: Vec<f64> = top[0].iter().map(|p| p.1).collect();
    let span = |v: &[f64]| v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min);
    assert!(span(&xs) > span(&ys), "{xs:?} {ys:?}");
    assert!(ys.iter().any(|y| (y - bottom).abs() < 0.01), "base at {bottom}: {ys:?}");
    // Right margin: the curve lies on its side and its base touches the left edge of the frame.
    let left = geoms[2].frame.x;
    assert!(right[0].iter().any(|p| (p.0 - left).abs() < 0.01), "base at {left}");
}

#[test]
fn a_constant_x_column_has_no_top_curve_but_the_right_margin_has_one() {
    let mut p = Project::new();
    let b = p.add_workbook("");
    p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![5.0; 12])).unwrap();
    let ys = vec![2.1, 3.9, 3.2, 5.5, 4.1, 6.3, 5.2, 7.7, 6.4, 8.8, 2.9, 4.6];
    let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(ys)).unwrap();
    let g = p.plot_columns(Template::MarginalDensityCurves, &[y]).unwrap();
    let s = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    assert!(fills(&s, 1).is_empty(), "no spread, no curve");
    assert_eq!(fills(&s, 2).len(), 1);
}

#[test]
fn on_a_logarithmic_density_axis_the_fill_still_stands_on_the_frame_edge() {
    // The density axis of the top margin is a log axis: density 0 has no place on it, so the base
    // of the fill must be the frame's lower edge, not a point at page coordinate 0.
    let (mut p, g) = project(Template::MarginalDensityCurves);
    p.graph_mut(g).unwrap().layers[1].y_axis.scale = argos_core::graph::ScaleKind::Log10;
    let geoms = geometries(&p, g);
    let s = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    let top = fills(&s, 1);
    assert_eq!(top.len(), 1);
    let bottom = geoms[1].frame.y + geoms[1].frame.h;
    assert!(top[0].iter().all(|p| p.1 > 1.0), "a point at the page's top edge: {:?}", top[0]);
    assert!(top[0].iter().any(|p| (p.1 - bottom).abs() < 0.01), "base at {bottom}: {:?}", top[0]);
}
