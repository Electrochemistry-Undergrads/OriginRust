//! The Distribution tab settings of violins (T805, graphing spec 14.22): Scale, Scale to Maximum, the bandwidth
//! rule, Extend and Inner Split by. The curves are checked against argos-calc's density, which is tested against
//! scipy (tools/kde-ref.py); the widths against the arithmetic of the settings. No number comes from Origin.

use super::*;
use crate::violin::{VIOLIN_WIDTH, ViolinData};
use argos_calc::kde::{Bandwidth, kernel_density};
use argos_core::graph::PlotKind;
use argos_core::graph_style::RidgeBandwidth;
use argos_core::template::Template;
use argos_core::violin_style::{ViolinScale, ViolinStyle};
use argos_core::{ColumnData, ColumnId, Designation};

/// The widest half width of a violin at "Scale to Maximum" 100: half of [`VIOLIN_WIDTH`].
const HALF: f64 = VIOLIN_WIDTH / 2.0;

/// Two samples of different size and spread.
fn sample_a() -> Vec<f64> {
    (0..40).map(|i| 5.0 + ((i * 37 % 23) as f64) * 0.2).collect()
}

fn sample_b() -> Vec<f64> {
    (0..12).map(|i| 3.0 + ((i * 7 % 11) as f64) * 0.9).collect()
}

/// A workbook with one Y column per sample; the layer has one violin per column with `style`.
fn violins_styled(cols: &[Vec<f64>], style: &ViolinStyle) -> (Project, WindowId) {
    let mut p = Project::new();
    let b = p.add_workbook("data");
    let n = cols.iter().map(Vec::len).max().unwrap();
    p.add_column(b, 0, Designation::X, ColumnData::numeric((1..=n).map(|i| i as f64).collect())).unwrap();
    let ys: Vec<ColumnId> = cols
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let id = p.add_column(b, 0, Designation::Y, ColumnData::numeric(c.clone())).unwrap();
            p.column_mut(id).unwrap().long_name = format!("Group {}", i + 1);
            id
        })
        .collect();
    let g = p.plot_columns(Template::Violin, &ys).unwrap();
    for plot in &mut p.graph_mut(g).unwrap().layers[0].plots {
        plot.decor.violin = style.clone();
    }
    (p, g)
}

/// The violins of the layer, in plot order.
fn violins_of(p: &Project, g: WindowId) -> Vec<ViolinData> {
    data::collect(p, &p.graph(g).unwrap().layers[0]).plots.iter().filter_map(|pd| pd.violin.clone()).collect()
}

/// The area of a curve's silhouette over both sides, by the trapezoid rule on its own grid.
fn area(c: &ViolinData) -> f64 {
    let mut a = 0.0;
    for i in 1..c.grid.len() {
        a += (c.grid[i] - c.grid[i - 1]) * (c.half_width[i] + c.half_width[i - 1]);
    }
    a
}

fn max_half(c: &ViolinData) -> f64 {
    c.half_width.iter().copied().fold(0.0, f64::max)
}

fn style(scale: ViolinScale) -> ViolinStyle {
    ViolinStyle { scale, ..ViolinStyle::default() }
}

fn assert_close(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol * b.abs().max(1.0), "{what}: {a} is not {b}");
}

#[test]
fn width_gives_every_violin_the_same_widest_part() {
    let (p, g) = violins_styled(&[sample_a(), sample_b()], &style(ViolinScale::Width));
    let v = violins_of(&p, g);
    assert_eq!(v.len(), 2);
    for c in &v {
        assert_close(max_half(c), HALF, 1e-12, "widest half width");
    }
}

#[test]
fn count_makes_the_widest_part_proportional_to_the_number_of_values() {
    let (p, g) = violins_styled(&[sample_a(), sample_b()], &style(ViolinScale::Count));
    let v = violins_of(&p, g);
    // 40 values against 12: the larger violin keeps the full width, the smaller 12/40 of it.
    assert_close(max_half(&v[0]), HALF, 1e-12, "the largest sample");
    assert_close(max_half(&v[1]), HALF * 12.0 / 40.0, 1e-9, "the smaller sample");
}

#[test]
fn area_gives_every_violin_the_same_area_and_the_widest_one_the_width_mode_width() {
    let (p, g) = violins_styled(&[sample_a(), sample_b()], &style(ViolinScale::Area));
    let v = violins_of(&p, g);
    assert_close(area(&v[0]), area(&v[1]), 1e-9, "areas of the two violins");
    let widest = v.iter().map(max_half).fold(0.0, f64::max);
    assert_close(widest, HALF, 1e-9, "the widest violin");
}

#[test]
fn scale_to_maximum_sets_the_amplitude_of_the_widest_part() {
    let (p, g) =
        violins_styled(&[sample_a(), sample_b()], &ViolinStyle { scale_max_pct: 200.0, ..ViolinStyle::default() });
    for c in violins_of(&p, g) {
        assert_close(max_half(&c), 2.0 * HALF, 1e-12, "the amplitude at 200 %");
    }
}

#[test]
fn extend_moves_the_ends_of_the_curve_by_percent_of_the_bandwidth() {
    let a = sample_a();
    let lo = a.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = a.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    for pct in [0.0, 200.0, 300.0] {
        let style = ViolinStyle { extend_pct: pct, ..ViolinStyle::default() };
        let (p, g) = violins_styled(std::slice::from_ref(&a), &style);
        let c = &violins_of(&p, g)[0];
        let w = c.bandwidth.expect("a bandwidth");
        assert_close(c.grid[0], lo - pct / 100.0 * w, 1e-9, "the lowest end");
        assert_close(*c.grid.last().unwrap(), hi + pct / 100.0 * w, 1e-9, "the highest end");
    }
}

#[test]
fn the_bandwidth_rules_are_the_help_formulas_and_the_custom_width() {
    let a = sample_a();
    let bandwidth_of = |rule: RidgeBandwidth| {
        let style = ViolinStyle { bandwidth: rule, ..ViolinStyle::default() };
        let (p, g) = violins_styled(std::slice::from_ref(&a), &style);
        violins_of(&p, g)[0].bandwidth.expect("a bandwidth")
    };
    let scott = bandwidth_of(RidgeBandwidth::Scott);
    // Origin's help: Scott 0.9 A n^-1/5 and Silverman 1.059 A n^-1/5 with the same A.
    assert_close(bandwidth_of(RidgeBandwidth::Silverman), scott * 1.059 / 0.9, 1e-12, "Silverman over Scott");
    assert_close(bandwidth_of(RidgeBandwidth::Custom(0.5)), 0.5, 1e-12, "a typed bandwidth");
    let sd = {
        let mean = a.iter().sum::<f64>() / a.len() as f64;
        (a.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (a.len() as f64 - 1.0)).sqrt()
    };
    assert_close(bandwidth_of(RidgeBandwidth::KSd(1.5)), 1.5 * sd, 1e-9, "k times the standard deviation");
}

#[test]
fn the_curve_is_the_calc_density_with_the_chosen_bandwidth() {
    let a = sample_a();
    let style = ViolinStyle { bandwidth: RidgeBandwidth::Custom(0.6), extend_pct: 150.0, ..ViolinStyle::default() };
    let (p, g) = violins_styled(std::slice::from_ref(&a), &style);
    let c = &violins_of(&p, g)[0];
    let d = kernel_density(&a, Bandwidth::Fixed(0.6), 150.0).unwrap();
    assert_eq!(c.grid.len(), d.grid.len());
    for (x, y) in c.grid.iter().zip(&d.grid) {
        assert_close(*x, *y, 1e-12, "grid point");
    }
    // The silhouette is the density shaped to the widest part: the ratio of two half widths is the ratio of
    // the densities.
    let i = c.density.iter().enumerate().max_by(|x, y| x.1.total_cmp(y.1)).unwrap().0;
    let j = i.saturating_sub(7);
    assert_close(c.half_width[j] / c.half_width[i], d.density[j] / d.density[i], 1e-9, "shape");
}

#[test]
fn a_split_violin_has_two_halves_each_its_own_density() {
    // One Y column with the rows of two levels in alternation; the split column is the last one.
    let rows = 60;
    let y: Vec<f64> = (0..rows).map(|i| 4.0 + ((i * 13 % 17) as f64) * 0.3).collect();
    let level: Vec<String> =
        (0..rows).map(|i| if i % 3 == 0 { "Left".to_string() } else { "Right".to_string() }).collect();
    let mut p = Project::new();
    let b = p.add_workbook("data");
    p.add_column(b, 0, Designation::X, ColumnData::numeric((1..=rows).map(|i| i as f64).collect())).unwrap();
    let y1 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(y.clone())).unwrap();
    let by = p.add_column(b, 0, Designation::Y, ColumnData::text(level.clone())).unwrap();
    let g = p.plot_columns(Template::SplitViolin, &[y1, by]).unwrap();
    let v = violins_of(&p, g);
    let halves = v[0].split.as_ref().expect("two halves");
    assert_eq!(halves[0].level, "Left");
    assert_eq!(halves[1].level, "Right");
    for (h, want) in halves.iter().zip(["Left", "Right"]) {
        let vals: Vec<f64> = (0..rows).filter(|&i| level[i] == want).map(|i| y[i]).collect();
        let d = kernel_density(&vals, Bandwidth::Scott, 200.0).unwrap();
        assert_eq!(h.data.grid.len(), d.grid.len(), "{want}: grid length");
        for (x, z) in h.data.grid.iter().zip(&d.grid) {
            assert_close(*x, *z, 1e-12, "half grid point");
        }
    }
}

#[test]
fn split_violins_refuse_a_column_without_two_levels() {
    let mut p = Project::new();
    let b = p.add_workbook("data");
    let n = 9;
    p.add_column(b, 0, Designation::X, ColumnData::numeric((1..=n).map(|i| i as f64).collect())).unwrap();
    let y1 = p.add_column(b, 0, Designation::Y, ColumnData::numeric((0..n).map(|i| i as f64).collect())).unwrap();
    let three: Vec<String> = (0..n).map(|i| ["a", "b", "c"][i % 3].to_string()).collect();
    let by = p.add_column(b, 0, Designation::Y, ColumnData::text(three)).unwrap();
    assert!(p.plot_columns(Template::SplitViolin, &[y1, by]).is_err());
}

#[test]
fn scale_within_plot_scales_the_halves_of_each_violin_between_themselves() {
    // Two violins with the same two levels: the first has 20 and 10 values in its halves, the second 40 and 40.
    let rows = 80;
    let level: Vec<String> = (0..rows).map(|i| if i < 40 { "L".to_string() } else { "R".to_string() }).collect();
    let first: Vec<f64> =
        (0..rows).map(|i| if i < 20 || (40..50).contains(&i) { 3.0 + (i % 5) as f64 } else { f64::NAN }).collect();
    let second: Vec<f64> = (0..rows).map(|i| 3.0 + (i % 7) as f64 * 0.8).collect();
    let build = |within: bool| {
        let mut p = Project::new();
        let b = p.add_workbook("data");
        p.add_column(b, 0, Designation::X, ColumnData::numeric((1..=rows).map(|i| i as f64).collect())).unwrap();
        let y1 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(first.clone())).unwrap();
        let y2 = p.add_column(b, 0, Designation::Y, ColumnData::numeric(second.clone())).unwrap();
        let by = p.add_column(b, 0, Designation::Y, ColumnData::text(level.clone())).unwrap();
        let g = p.plot_columns(Template::SplitViolin, &[y1, y2, by]).unwrap();
        for plot in &mut p.graph_mut(g).unwrap().layers[0].plots {
            plot.decor.violin.scale = ViolinScale::Count;
            plot.decor.violin.scale_within_plot = within;
        }
        let v = violins_of(&p, g);
        let widest = |c: &ViolinData| c.split.as_ref().unwrap().iter().map(|h| max_half(&h.data)).fold(0.0, f64::max);
        (widest(&v[0]), widest(&v[1]))
    };
    let (across_first, across_second) = build(false);
    assert_close(across_second, HALF, 1e-9, "the largest half across the layer");
    assert_close(across_first, HALF * 20.0 / 40.0, 1e-9, "the first violin scaled to the layer");
    let (within_first, within_second) = build(true);
    assert_close(within_first, HALF, 1e-9, "the first violin scaled inside itself");
    assert_close(within_second, HALF, 1e-9, "the second violin scaled inside itself");
}

/// The rows of the legend of graph `g`'s layer 0 in drawing order: the outline or symbol colours of the sample in
/// front of a text, the text, and its place.
fn legend_rows(p: &Project, g: WindowId) -> Vec<(Vec<argos_core::Color>, String, (f64, f64))> {
    use crate::scene::{Item, ObjectKind};
    let scene = crate::layout::build_scene(p, g, &crate::FixedMetrics).unwrap();
    let layer = &scene.layers[0];
    let obj = layer.objects.iter().find(|o| o.kind == ObjectKind::Legend).expect("a legend");
    let mut colors = Vec::new();
    let mut rows = Vec::new();
    for item in &layer.overlay[obj.items.clone()] {
        match item {
            Item::Text(t) => rows.push((std::mem::take(&mut colors), t.text.clone(), (t.x, t.y))),
            Item::Rect { stroke: Some(s), .. } => colors.push(s.color),
            Item::Path { fill, stroke, .. } => colors.extend(stroke.as_ref().map(|s| s.color).or(*fill)),
            _ => {}
        }
    }
    rows
}

/// The rows as colours and text.
fn legend_list(p: &Project, g: WindowId) -> Vec<(Vec<argos_core::Color>, String)> {
    legend_rows(p, g).into_iter().map(|(c, t, _)| (c, t)).collect()
}

/// The split colours of the tests: none of them is a colour of the plots (red, green) or a default.
const SPLIT: [argos_core::Color; 2] = [argos_core::Color::rgb(200, 100, 0), argos_core::Color::rgb(0, 120, 130)];

fn level_rows(names: [&str; 2]) -> Vec<(Vec<argos_core::Color>, String)> {
    names.into_iter().zip(SPLIT).map(|(n, c)| (vec![c], n.to_string())).collect()
}

/// A split violin with two data columns named alpha and beta, split by a text column of levels L and R.
fn split_project() -> (Project, WindowId) {
    let mut p = Project::new();
    let b = p.add_workbook("data");
    let rows = 40;
    p.add_column(b, 0, Designation::X, ColumnData::numeric((1..=rows).map(|i| i as f64).collect())).unwrap();
    let alpha =
        p.add_column(b, 0, Designation::Y, ColumnData::numeric((0..rows).map(|i| (i % 9) as f64).collect())).unwrap();
    let beta =
        p.add_column(b, 0, Designation::Y, ColumnData::numeric((0..rows).map(|i| (i % 5) as f64).collect())).unwrap();
    p.column_mut(alpha).unwrap().long_name = "alpha".into();
    p.column_mut(beta).unwrap().long_name = "beta".into();
    let level: Vec<String> = (0..rows).map(|i| if i % 2 == 0 { "L" } else { "R" }.to_string()).collect();
    let by = p.add_column(b, 0, Designation::Y, ColumnData::text(level)).unwrap();
    let g = p.plot_columns(Template::SplitViolin, &[alpha, beta, by]).unwrap();
    let layer = &mut p.graph_mut(g).unwrap().layers[0];
    for plot in &mut layer.plots {
        plot.decor.violin.split_colors = SPLIT;
    }
    // Without its frame the legend draws only samples and texts.
    layer.legend.frame = false;
    (p, g)
}

#[test]
fn a_legend_of_split_violins_lists_the_two_levels_in_the_split_colours() {
    let (p, g) = split_project();
    assert_eq!(legend_list(&p, g), level_rows(["L", "R"]));
    assert_eq!(legend_automatic_text(&p, g, 0).unwrap(), "\\l(1,m1) %(1,m1)\n\\l(1,m2) %(1,m2)");
}

#[test]
fn a_titled_legend_of_split_violins_lists_the_levels_below_the_title() {
    let (mut p, g) = split_project();
    p.graph_mut(g).unwrap().layers[0].legend.title = Some("My title".into());
    let mut want = vec![(vec![], "My title".to_string())];
    want.extend(level_rows(["L", "R"]));
    assert_eq!(legend_list(&p, g), want);
}

#[test]
fn a_legend_of_split_violins_in_two_columns_puts_the_levels_side_by_side() {
    let (mut p, g) = split_project();
    p.graph_mut(g).unwrap().layers[0].legend.columns = 2;
    assert_eq!(legend_list(&p, g), level_rows(["L", "R"]));
    let rows = legend_rows(&p, g);
    let ((x1, y1), (x2, y2)) = (rows[0].2, rows[1].2);
    assert!(x2 > x1 && y1 == y2, "one row of two columns: {x1},{y1} and {x2},{y2}");
}

#[test]
fn a_legend_keeps_the_entry_of_a_scatter_or_an_unsplit_violin_beside_split_violins() {
    use argos_core::Color;
    for kind in [PlotKind::Scatter, PlotKind::Violin] {
        let (mut p, g) = split_project();
        let plots = &mut p.graph_mut(g).unwrap().layers[0].plots;
        plots[1].kind = kind;
        plots[1].symbol.color = Color::rgb(90, 0, 90);
        plots[1].decor.violin = ViolinStyle::default();
        let mut want = level_rows(["L", "R"]);
        want.push((vec![Color::rgb(90, 0, 90)], "beta".to_string()));
        assert_eq!(legend_list(&p, g), want, "{kind:?}");
    }
}

#[test]
fn split_violins_of_other_colours_or_levels_are_a_set_of_their_own_in_the_legend() {
    let (mut p, g) = split_project();
    let other = [argos_core::Color::rgb(1, 2, 3), argos_core::Color::rgb(4, 5, 6)];
    p.graph_mut(g).unwrap().layers[0].plots[1].decor.violin.split_colors = other;
    let mut want = level_rows(["L", "R"]);
    want.extend([(vec![other[0]], "L".to_string()), (vec![other[1]], "R".to_string())]);
    assert_eq!(legend_list(&p, g), want);
}

#[test]
fn a_legend_text_that_names_a_whole_split_violin_shows_its_two_colours() {
    let (mut p, g) = split_project();
    let legend = &mut p.graph_mut(g).unwrap().layers[0].legend;
    legend.text = Some("\\l(2) %(2)\n\\l(1,m2) right half".into());
    let want = [(SPLIT.to_vec(), "beta".to_string()), (vec![SPLIT[1]], "right half".to_string())];
    assert_eq!(legend_list(&p, g), want);
}

#[test]
fn the_lines_of_halves_name_the_plot_once_the_violin_is_no_longer_split() {
    let (mut p, g) = split_project();
    p.graph_mut(g).unwrap().layers[0].legend.text = Some("\\l(1,m1) %(1,m1)\n\\l(1,m2) %(1,m2)".into());
    assert_eq!(legend_list(&p, g), level_rows(["L", "R"]));
    // A third level in the split column, then no split column at all.
    let by = p.graph(g).unwrap().layers[0].plots[0].decor.violin.split_by.unwrap();
    let three = (0..40).map(|i| ["L", "R", "M"][i % 3].to_string()).collect();
    p.column_mut(by).unwrap().data = ColumnData::text(three);
    let names = |p: &Project| legend_list(p, g).into_iter().map(|(_, text)| text).collect::<Vec<_>>();
    assert_eq!(names(&p), ["alpha", "alpha"], "three levels");
    p.graph_mut(g).unwrap().layers[0].plots[0].decor.violin.split_by = None;
    assert_eq!(names(&p), ["alpha", "alpha"], "no split column");
}

#[test]
fn a_level_with_one_row_or_equal_values_shows_a_short_median_tick() {
    for equal in [1, 5] {
        // Rows of the level "R": one, or five equal ones; they have no density curve.
        let mut p = Project::new();
        let b = p.add_workbook("data");
        let rows = 30 + equal;
        let y = (0..rows).map(|i| if i < 30 { (i % 7) as f64 } else { 3.25 }).collect();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
        let level = (0..rows).map(|i| if i < 30 { "L" } else { "R" }.to_string()).collect();
        let by = p.add_column(b, 0, Designation::Y, ColumnData::text(level)).unwrap();
        let g = p.plot_columns(Template::SplitViolin, &[y, by]).unwrap();
        p.graph_mut(g).unwrap().layers[0].plots[0].decor.violin.split_colors = SPLIT;
        let scene = crate::layout::build_scene(&p, g, &crate::FixedMetrics).unwrap();
        // The solid line at the median: "M x,y L x,y" in the colour of the level.
        let widths: Vec<f64> = scene.layers[0]
            .plots
            .iter()
            .filter_map(|i| match i {
                crate::scene::Item::Path { d, stroke: Some(s), .. } if s.color == SPLIT[1] && s.dash.is_empty() => {
                    let xs: Vec<f64> = crate::hit::path_points(d).iter().map(|p| p.0).collect();
                    Some(xs.iter().copied().fold(f64::MIN, f64::max) - xs.iter().copied().fold(f64::MAX, f64::min))
                }
                _ => None,
            })
            .collect();
        assert!(widths.iter().any(|w| *w > 2.0), "{equal} equal value(s): {widths:?}");
    }
}

#[test]
fn a_violin_of_another_sheet_keeps_no_split_column_and_a_foreign_split_column_draws_no_halves() {
    // The split column is one of the sheet of its violin: the rows of another sheet are not its halves (T805).
    let (mut p, g) = split_project();
    let b2 = p.add_workbook("other");
    let rows = 40;
    let y2 = p.add_column(b2, 0, Designation::Y, ColumnData::numeric((0..rows).map(|i| i as f64).collect())).unwrap();
    let level2: Vec<String> = (0..rows).map(|i| if i % 3 == 0 { "P" } else { "Q" }.to_string()).collect();
    let by2 = p.add_column(b2, 0, Designation::Y, ColumnData::text(level2)).unwrap();
    // Added from the other sheet, the new violin keeps none of the first violin's split column.
    p.add_plot_xy(g, 0, None, y2, None).unwrap();
    let plots = &mut p.graph_mut(g).unwrap().layers[0].plots;
    let added = plots.len() - 1;
    plots[added].kind = PlotKind::Violin;
    assert_eq!(plots[added].decor.violin.split_by, None, "no split column of the first sheet");
    // The split column of the first sheet, set by hand on the violin of the other sheet, draws no halves.
    let by1 = plots[0].decor.violin.split_by.expect("the first violin is split");
    plots[added].decor.violin.split_by = Some(by1);
    let v = violins_of(&p, g);
    assert!(v[added].split.is_none(), "the rows of another sheet are not the halves");
    assert!(v[0].split.is_some(), "the first violin keeps its halves");
    // The split column of its own sheet does make halves.
    let plots = &mut p.graph_mut(g).unwrap().layers[0].plots;
    plots[added].decor.violin.split_by = Some(by2);
    assert!(violins_of(&p, g)[added].split.is_some(), "a split column of its own sheet makes the halves");
}
