//! Grouped columns and grouped box charts of indexed data (T76): the categories, the mean and error of each bar,
//! unbalanced subgroups, the boxes and where they stand, and the axis range.

use super::*;
use crate::data::{BOX_WIDTH, Dim, box_stats};
use crate::tests::{compare_golden, doc, svg_of, texts};
use argos_core::graph::{IndexedError, PlotKind};
use argos_core::template::Template;
use argos_core::{Color, ColumnData, ColumnId, Designation};

/// Group G (c, a, b ... in sheet order), subgroup S, and the data: a/u {1, 3}, a/v {10}, b/u {2, 4, 6},
/// c/v {20, 30, 25, 100}; one row without a group, one without a value (both left out). Group c has no u,
/// group b has no v.
fn indexed(template: Template, two_groups: bool) -> (Project, WindowId, ColumnId, ColumnId, ColumnId) {
    let rows: [(&str, &str, f64); 12] = [
        ("c", "v", 20.0),
        ("a", "u", 1.0),
        ("b", "u", 2.0),
        ("a", "u", 3.0),
        ("c", "v", 30.0),
        ("b", "u", 4.0),
        ("a", "v", 10.0),
        ("c", "v", 25.0),
        ("b", "u", 6.0),
        ("c", "v", 100.0),
        ("", "u", 50.0),
        ("a", "u", f64::NAN),
    ];
    let mut p = Project::new();
    let b = p.add_workbook("data");
    let text = |p: &mut Project, f: &dyn Fn(&(&str, &str, f64)) -> String| {
        p.add_column(b, 0, Designation::X, ColumnData::text(rows.iter().map(f).collect())).unwrap()
    };
    let g = text(&mut p, &|r| r.0.to_string());
    let s = text(&mut p, &|r| r.1.to_string());
    let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(rows.iter().map(|r| r.2).collect())).unwrap();
    let groups: Vec<ColumnId> = if two_groups { vec![g, s] } else { vec![g] };
    let graph = p.plot_indexed(template, &groups, y).unwrap();
    (p, graph, g, s, y)
}

fn data_of(p: &Project, g: WindowId) -> data::LayerData<'_> {
    data::collect(p, &p.graph(g).unwrap().layers[0])
}

fn set_error(p: &mut Project, g: WindowId, e: IndexedError) {
    for plot in &mut p.graph_mut(g).unwrap().layers[0].plots {
        plot.indexed.as_mut().unwrap().error = e;
    }
}

fn close(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || (a - b).abs() < 1e-9
}

fn assert_vec(got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "{got:?} vs {want:?}");
    assert!(got.iter().zip(want).all(|(a, b)| close(*a, *b)), "{got:?} vs {want:?}");
}

#[test]
fn one_group_column_gives_one_bar_per_level_at_the_mean() {
    let (p, g, ..) = indexed(Template::GroupedColumns, false);
    let l = data_of(&p, g);
    assert_eq!(l.plots.len(), 1);
    let pd = &l.plots[0];
    assert_eq!(pd.categories.as_deref(), Some(&["a".to_string(), "b".to_string(), "c".to_string()][..]));
    assert_vec(pd.x.as_deref().unwrap(), &[1.0, 2.0, 3.0]);
    // a: 1, 3, 10 (the row without a value is out); b: 2, 4, 6; c: 20, 30, 25, 100; the row without a group is out.
    assert_vec(&pd.y, &[14.0 / 3.0, 4.0, 43.75]);
    assert!(pd.err.is_none(), "no error bars by default");
}

#[test]
fn the_error_is_the_sample_sd_or_the_standard_error() {
    let (mut p, g, ..) = indexed(Template::GroupedColumns, true);
    set_error(&mut p, g, IndexedError::Sd);
    let l = data_of(&p, g);
    // Subgroup u: a {1, 3} -> sd sqrt 2; b {2, 4, 6} -> 2; c has none.
    assert_vec(l.plots[0].err.as_deref().unwrap(), &[2f64.sqrt(), 2.0, f64::NAN]);
    // Subgroup v: a {10} has one value (no spread); b none; c {20, 30, 25, 100}.
    let sd_c = {
        let m = 43.75;
        ((23.75f64.powi(2) + 13.75f64.powi(2) + 18.75f64.powi(2) + 56.25f64.powi(2)) / 3.0).sqrt() + 0.0 * m
    };
    assert_vec(l.plots[1].err.as_deref().unwrap(), &[f64::NAN, f64::NAN, sd_c]);
    set_error(&mut p, g, IndexedError::Se);
    let l = data_of(&p, g);
    assert_vec(l.plots[0].err.as_deref().unwrap(), &[1.0, 2.0 / 3f64.sqrt(), f64::NAN]);
    assert_vec(&l.plots[1].err.as_deref().unwrap()[2..], &[sd_c / 2.0]);
}

#[test]
fn a_missing_combination_has_no_bar_and_the_others_keep_their_slots() {
    let (p, g, ..) = indexed(Template::GroupedColumns, true);
    let l = data_of(&p, g);
    assert_eq!(l.plots.len(), 2);
    assert_vec(&l.plots[0].y, &[2.0, 4.0, f64::NAN]);
    assert_vec(&l.plots[1].y, &[10.0, f64::NAN, 43.75]);
    // Side by side in plot order, whichever categories a subgroup lacks: spacing 1, group of 0.8 shared by two.
    for (pd, left) in l.plots.iter().zip([-0.4, 0.0]) {
        let slot = pd.bar.unwrap();
        assert!((slot.spacing - 1.0).abs() < 1e-12 && (slot.width - 0.4).abs() < 1e-12, "{slot:?}");
        assert!((slot.left - left).abs() < 1e-12, "{slot:?}");
    }
    // Four bars are drawn (2 per subgroup), not six.
    let scene = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    let bars = scene.layers[0].plots.iter().filter(|it| matches!(it, scene::Item::Rect { fill: Some(_), .. })).count();
    assert_eq!(bars, 4);
    // The legend names the subgroups.
    let svg = svg_of(&p, g);
    let t = texts(&doc(&svg));
    assert!(t.contains(&"u".to_string()) && t.contains(&"v".to_string()), "{t:?}");
}

#[test]
fn the_x_axis_names_the_levels_in_sorted_order() {
    let (p, g, ..) = indexed(Template::GroupedColumns, true);
    let svg = svg_of(&p, g);
    let t = texts(&doc(&svg));
    let pos = |s: &str| t.iter().position(|x| x == s).unwrap_or_else(|| panic!("{s} in {t:?}"));
    assert!(pos("a") < pos("b") && pos("b") < pos("c"));
    // The title of the X axis is the group column's name.
    assert!(t.contains(&"A".to_string()), "{t:?}");
}

#[test]
fn numeric_levels_sort_numerically_on_the_axis() {
    let mut p = Project::new();
    let b = p.add_workbook("data");
    let g = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![10.0, 2.0, 10.0, 2.0, 1.0])).unwrap();
    let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0, 5.0])).unwrap();
    let gr = p.plot_columns(Template::GroupedColumns, &[g, y]).unwrap();
    let l = data_of(&p, gr);
    assert_eq!(l.plots[0].categories.as_deref(), Some(&["1".to_string(), "2".to_string(), "10".to_string()][..]));
    assert_vec(&l.plots[0].y, &[5.0, 3.0, 2.0]);
}

#[test]
fn box_stats_per_category_equal_box_stats_of_the_filtered_values() {
    let (p, g, ..) = indexed(Template::GroupedBox, false);
    let l = data_of(&p, g);
    assert_eq!(l.plots.len(), 1);
    let pd = &l.plots[0];
    assert!(pd.boxed.is_none());
    let want = [
        box_stats(&[1.0, 3.0, 10.0], 1.0, "a".into()).unwrap(),
        box_stats(&[2.0, 4.0, 6.0], 2.0, "b".into()).unwrap(),
        box_stats(&[20.0, 30.0, 25.0, 100.0], 3.0, "c".into()).unwrap(),
    ];
    assert_eq!(pd.gboxes, want);
    // One subgroup: the existing box width.
    assert!(pd.gboxes.iter().all(|b| b.width == BOX_WIDTH));
    assert_vec(pd.x.as_deref().unwrap(), &[1.0, 2.0, 3.0]);
}

#[test]
fn subgroup_boxes_are_dodged_across_the_box_band() {
    let (p, g, ..) = indexed(Template::GroupedBox, true);
    let l = data_of(&p, g);
    assert_eq!(l.plots.len(), 2);
    // u has a and b; v has a and c: two boxes share the band of 0.8, so each is 0.4 wide.
    let u: Vec<(f64, &str)> = l.plots[0].gboxes.iter().map(|b| (b.pos, b.label.as_str())).collect();
    let v: Vec<(f64, &str)> = l.plots[1].gboxes.iter().map(|b| (b.pos, b.label.as_str())).collect();
    assert_eq!(u.len(), 2);
    assert_eq!(v.len(), 2);
    let eq = |a: f64, b: f64| (a - b).abs() < 1e-12;
    assert!(eq(u[0].0, 0.8) && eq(u[1].0, 1.8), "{u:?}");
    assert!(eq(v[0].0, 1.2) && eq(v[1].0, 3.2), "{v:?}");
    assert!(l.plots.iter().flat_map(|pd| &pd.gboxes).all(|b| eq(b.width, 0.4)));
    // The stats of a box are those of its own rows.
    let c = &l.plots[1].gboxes[1];
    assert_eq!(c.median, box_stats(&[20.0, 30.0, 25.0, 100.0], 0.0, String::new()).unwrap().median);
}

#[test]
fn the_y_range_covers_whiskers_and_outliers() {
    let (p, g, ..) = indexed(Template::GroupedBox, false);
    let l = data_of(&p, g);
    let b = &l.plots[0].gboxes[2];
    assert_eq!(b.whisker_high, 100.0);
    let (lo, hi) = data::axis_range(l.plots.iter(), Dim::Y, argos_core::graph::ScaleKind::Linear).unwrap();
    assert!(lo <= 1.0 && hi >= 100.0, "{lo} {hi}");
    // An outlier beyond the whisker is in the range too.
    let mut q = Project::new();
    let bk = q.add_workbook("data");
    let gc = q.add_column(bk, 0, Designation::X, ColumnData::text(vec!["g".to_string(); 6])).unwrap();
    let yc = q.add_column(bk, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0, 5.0, 100.0])).unwrap();
    let gq = q.plot_indexed(Template::GroupedBox, &[gc], yc).unwrap();
    let lq = data_of(&q, gq);
    assert_eq!(lq.plots[0].gboxes[0].outliers, vec![100.0]);
    let (_, hi) = data::axis_range(lq.plots.iter(), Dim::Y, argos_core::graph::ScaleKind::Linear).unwrap();
    assert!(hi >= 100.0, "{hi}");
    // A grouped column's range holds the error bars.
    let (mut p, g, ..) = indexed(Template::GroupedColumns, false);
    set_error(&mut p, g, IndexedError::Sd);
    let l = data_of(&p, g);
    let (_, hi) = data::axis_range(l.plots.iter(), Dim::Y, argos_core::graph::ScaleKind::Linear).unwrap();
    assert!(hi >= 81.47, "{hi}");
}

#[test]
fn the_plots_draw_and_other_box_and_column_plots_are_untouched() {
    let (p, g, ..) = indexed(Template::GroupedBox, true);
    let svg = svg_of(&p, g);
    assert!(roxmltree::Document::parse(&svg).is_ok());
    assert_eq!(p.graph(g).unwrap().layers[0].plots[0].kind, PlotKind::Box);
    compare_golden("grouped-box", &svg_of(&p, g));
    let (mut p, g, ..) = indexed(Template::GroupedColumns, true);
    set_error(&mut p, g, IndexedError::Se);
    compare_golden("grouped-columns", &svg_of(&p, g));
    // A plain box plot of the same column still has its single `boxed` and no category names.
    let (p2, g2) = crate::tests::project(Template::BoxChart, vec![1.0, 2.0, 3.0], vec![vec![1.0, 2.0, 3.0]]);
    let l = data_of(&p2, g2);
    assert!(l.plots[0].boxed.is_some() && l.plots[0].gboxes.is_empty() && l.plots[0].categories.is_none());
}

// ---- Interval plot and Pareto chart (T83) ----

fn stat_project(template: Template) -> (Project, WindowId) {
    let mut p = Project::new();
    let b = p.add_workbook("data");
    // A: 2, 4, 6, 8 (mean 5, SD sqrt(20/3), SE SD/2); B: 1, 3 and a gap; defects as text.
    let a = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![2.0, 4.0, 6.0, 8.0])).unwrap();
    let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 3.0, f64::NAN, f64::NAN])).unwrap();
    let t = p
        .add_column(
            b,
            0,
            Designation::X,
            ColumnData::text(["scratch", "dent", "scratch", "crack", "scratch", "dent", ""].map(String::from).to_vec()),
        )
        .unwrap();
    let g = if template == Template::Pareto {
        p.plot_columns(template, &[t]).unwrap()
    } else {
        p.plot_columns(template, &[a, c]).unwrap()
    };
    (p, g)
}

#[test]
fn interval_points_are_the_column_means_with_a_t_confidence_interval() {
    use argos_core::graph::{IntervalError, StatPlot};
    let (mut p, g) = stat_project(Template::IntervalPlot);
    let l = data_of(&p, g);
    assert_eq!(l.plots.len(), 2);
    assert_vec(&l.plots[0].y, &[5.0]);
    assert_vec(l.plots[0].x.as_deref().unwrap(), &[1.0]);
    assert_vec(l.plots[1].x.as_deref().unwrap(), &[2.0]);
    assert_vec(&l.plots[1].y, &[2.0]);
    // t(0.975, 3) = 3.182446305; SE = sqrt(20/3) / 2.
    let se = (20.0f64 / 3.0).sqrt() / 2.0;
    assert_vec(l.plots[0].err.as_deref().unwrap(), &[3.182446305284263 * se]);
    // Two numbers: t(0.975, 1) = 12.7062047, SE = sqrt(2) / sqrt(2) = 1.
    assert_vec(l.plots[1].err.as_deref().unwrap(), &[12.706204736174694]);
    assert_eq!(l.plots[0].slot_label.as_deref(), Some("A"));
    for (error, level, want) in [
        (IntervalError::Sd, 95.0, (20.0f64 / 3.0).sqrt()),
        (IntervalError::Se, 95.0, se),
        (IntervalError::Ci, 90.0, 2.353363435555 * se),
    ] {
        for plot in &mut p.graph_mut(g).unwrap().layers[0].plots {
            plot.stat = Some(StatPlot::Interval { error, level });
        }
        assert_vec(data_of(&p, g).plots[0].err.as_deref().unwrap(), &[want]);
    }
}

#[test]
fn an_empty_column_does_not_use_up_an_interval_slot() {
    let mut p = Project::new();
    let b = p.add_workbook("data");
    let a = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 3.0])).unwrap();
    let e = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![f64::NAN, f64::NAN])).unwrap();
    let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![2.0, 6.0])).unwrap();
    let g = p.plot_columns(Template::IntervalPlot, &[a, e, c]).unwrap();
    let l = data_of(&p, g);
    assert_eq!(l.plots.len(), 2);
    assert_vec(l.plots[0].x.as_deref().unwrap(), &[1.0]);
    assert_vec(l.plots[1].x.as_deref().unwrap(), &[2.0]);
}

#[test]
fn interval_plot_draws_symbols_bars_and_column_names() {
    let (p, g) = stat_project(Template::IntervalPlot);
    let svg = svg_of(&p, g);
    let t = texts(&doc(&svg));
    assert!(t.iter().any(|s| s == "A") && t.iter().any(|s| s == "B" || s == "Y"), "{t:?}");
    // The mean is a solid circle (the documented BoxInterval look).
    let sym = p.graph(g).unwrap().layers[0].plots[0].symbol.clone();
    assert!(sym.shape == argos_core::graph::SymbolShape::Circle && sym.filled);
    compare_golden("interval-plot", &svg);
}

#[test]
fn interval_legend_has_one_error_sample_and_one_mean_whatever_the_columns() {
    // T316 (Origin 2016, graphing 14.29): two entries, an error-bar sample and a circle, for three columns too.
    use argos_core::graph::{IntervalError, StatPlot};
    let mut p = Project::new();
    let b = p.add_workbook("data");
    let cols: Vec<_> = [[2.0, 4.0, 6.0], [1.0, 3.0, 5.0], [7.0, 8.0, 9.0]]
        .into_iter()
        .map(|v| p.add_column(b, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap())
        .collect();
    let g = p.plot_columns(Template::IntervalPlot, &cols).unwrap();
    let set = |p: &mut Project, error| {
        for plot in &mut p.graph_mut(g).unwrap().layers[0].plots {
            plot.stat = Some(StatPlot::Interval { error, level: 95.0 });
        }
    };
    set(&mut p, IntervalError::Ci);
    assert_eq!(crate::legend_automatic_text(&p, g, 0).unwrap(), "\\l(1,err) Mean \u{b1} 95% CI\n\\l(1) Mean");
    let svg = svg_of(&p, g);
    let t = texts(&doc(&svg));
    assert_eq!(t.iter().filter(|s| s.as_str() == "Mean").count(), 1, "{t:?}");
    assert!(t.iter().any(|s| s == "Mean \u{b1} 95% CI"), "{t:?}");
    // The column names are only tick labels: no legend entry per column.
    assert!(t.iter().all(|s| !s.starts_with("\\l")), "{t:?}");
    set(&mut p, IntervalError::Sd);
    assert_eq!(crate::legend_automatic_text(&p, g, 0).unwrap(), "\\l(1,err) Mean \u{b1} SD\n\\l(1) Mean");
    // One plot with a legend text of its own: one line per plot, so that the text shows.
    p.graph_mut(g).unwrap().layers[0].plots[1].label = Some("Control".into());
    assert_eq!(crate::legend_automatic_text(&p, g, 0).unwrap().lines().count(), 3);
    let t = texts(&doc(&svg_of(&p, g)));
    assert!(t.iter().any(|s| s == "Control") && t.iter().all(|s| !s.starts_with("Mean")), "{t:?}");
    // A legend text the user typed stays.
    p.graph_mut(g).unwrap().layers[0].legend.text = Some("My legend".into());
    assert_eq!(crate::legend_text(&p, g, 0).unwrap(), "My legend");
}

#[test]
fn pareto_counts_sorts_and_accumulates() {
    let (p, g) = stat_project(Template::Pareto);
    let layers = data::collect_graph(&p, p.graph(g).unwrap());
    let (bars, line) = (&layers[0], &layers[1]);
    assert_eq!(bars.plots[0].categories.as_deref(), Some(&["scratch".to_string(), "dent".into(), "crack".into()][..]));
    assert_vec(&bars.plots[0].y, &[3.0, 2.0, 1.0]);
    // Origin 2016 (measured, T316): the cumulative points sit at the bar centres, without a (0, 0) start.
    assert_vec(line.plots[0].x.as_deref().unwrap(), &[1.0, 2.0, 3.0]);
    assert_vec(&line.plots[0].y, &[50.0, 50.0 * 5.0 / 3.0, 100.0]);
    let svg = svg_of(&p, g);
    let t = texts(&doc(&svg));
    for want in ["scratch", "dent", "crack", "Count", "Cumulative Frequency", "100%"] {
        assert!(t.iter().any(|s| s == want), "{want} in {t:?}");
    }
    compare_golden("pareto", &svg);
}

#[test]
fn histogram_probabilities_steps_through_the_cumulative_percent_of_the_bins() {
    // T85: Plot > Statistics > Histogram + Probabilities.
    let mut p = Project::new();
    let b = p.add_workbook("Book1");
    let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 1.2, 2.1, 2.2, 2.8, 3.5])).unwrap();
    let g = p.plot_columns(Template::HistogramProbabilities, &[y]).unwrap();
    let style = argos_core::graph::HistogramStyle {
        bin_size: Some(1.0),
        begin: Some(1.0),
        end: Some(4.0),
        gap_pct: None,
        ..Default::default()
    };
    {
        let gr = p.graph_mut(g).unwrap();
        assert_eq!(gr.layers.len(), 2, "the histogram and the linked right-Y layer");
        for l in &mut gr.layers {
            l.plots[0].hist = style;
        }
        let right = &gr.layers[1];
        assert_eq!(right.plots[0].stat, Some(argos_core::graph::StatPlot::HistogramCumulative));
        assert_eq!((right.y_axis.min, right.y_axis.max), (Some(0.0), Some(100.0)));
        assert_eq!(right.y_axis.title.as_deref(), Some("Cumulative Percent"));
        assert_eq!(gr.layers[0].y_axis.title.as_deref(), Some("Counts"));
    }
    let layers = data::collect_graph(&p, p.graph(g).unwrap());
    assert_vec(&layers[0].plots[0].y, &[2.0, 3.0, 1.0]);
    let line = &layers[1].plots[0];
    let first_percent = 100.0 / 3.0;
    let second_percent = 250.0 / 3.0;
    assert_vec(line.x.as_deref().unwrap(), &[1.5, 2.5, 3.5]);
    assert_vec(&line.y, &[first_percent, second_percent, 100.0]);

    let scene = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    let path = scene.layers[1]
        .plots
        .iter()
        .find_map(|item| match item {
            scene::Item::Path { d, stroke: Some(s), .. } if s.color == Color::rgb(0, 0, 255) => Some(d),
            _ => None,
        })
        .unwrap();
    let vertices = hit::path_points(path);
    let geometry = layout_geometry(&p, g).unwrap();
    let right = &geometry[1];
    let expected = [(1.5, first_percent), (1.5, second_percent), (2.5, second_percent), (2.5, 100.0), (3.5, 100.0)];
    assert_eq!(vertices.len(), expected.len());
    for ((x, y), (bin, percent)) in vertices.into_iter().zip(expected) {
        let (px, py) = right.data_to_page(bin, percent);
        assert!((x - px).abs() < 0.002 && (y - py).abs() < 0.002, "{x}, {y} vs {px}, {py}");
    }
    let svg = svg_of(&p, g);
    assert!(texts(&doc(&svg)).contains(&"Cumulative Percent".to_owned()));
    // A text column cannot make one.
    let t = p.add_column(b, 0, Designation::Y, ColumnData::text(vec!["a".into()])).unwrap();
    assert!(p.plot_columns(Template::HistogramProbabilities, &[t]).is_err());
}

#[test]
fn a_binned_pareto_sorts_the_counts_into_a_new_sheet_as_origin() {
    // T319, measured in Origin 2016: dent 4, scratch 9, crack 2, chip 4, stain 1 gives scratch, dent, chip (the tie
    // in sheet order), crack, stain with 45, 65, 85, 95, 100 %.
    let mut p = Project::new();
    let b = p.add_workbook("defects");
    let names = ["dent", "scratch", "crack", "chip", "stain"].iter().map(|s| s.to_string()).collect();
    let d = p.add_column(b, 0, Designation::X, ColumnData::text(names)).unwrap();
    let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![4.0, 9.0, 2.0, 4.0, 1.0])).unwrap();
    let g = p.plot_pareto_binned(d, c).unwrap();
    let wb = p.workbook(b).unwrap();
    assert_eq!(wb.sheets[1].name, "ParetoBin1");
    let longs: Vec<&str> = wb.sheets[1].columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(longs, ["Data", "Count", "Cumulative Frequency"]);
    let layers = data::collect_graph(&p, p.graph(g).unwrap());
    assert_vec(&layers[0].plots[0].y, &[9.0, 4.0, 4.0, 2.0, 1.0]);
    assert_vec(&layers[1].plots[0].y, &[45.0, 65.0, 85.0, 95.0, 100.0]);
    let gr = p.graph(g).unwrap();
    assert_eq!((gr.layers[0].y_axis.max, gr.layers[1].y_axis.max), (Some(22.0), Some(110.0)));
    let t = texts(&doc(&svg_of(&p, g)));
    for want in ["scratch", "dent", "chip", "crack", "stain", "Count", "Cumulative Frequency", "100%"] {
        assert!(t.iter().any(|s| s == want), "{want} in {t:?}");
    }
}

/// The data of T319's Pareto example: dent 4, scratch 9, crack 2, chip 4, stain 1 (total 20).
fn defects(names: [&str; 5], counts: [f64; 5]) -> (Project, WindowId) {
    let mut p = Project::new();
    let b = p.add_workbook("defects");
    let names = names.map(String::from).to_vec();
    p.add_column(b, 0, Designation::X, ColumnData::text(names)).unwrap();
    p.add_column(b, 0, Designation::Y, ColumnData::numeric(counts.to_vec())).unwrap();
    (p, b)
}

/// The labels, counts and cumulative percents of the binned chart's sheet, built with `combine`.
fn binned_with(
    names: [&str; 5],
    counts: [f64; 5],
    combine: Option<argos_core::ParetoCombine>,
) -> (Vec<String>, Vec<f64>, Vec<f64>) {
    let (mut p, b) = defects(names, counts);
    let d = p.workbook(b).unwrap().sheets[0].columns[0].id;
    let c = p.workbook(b).unwrap().sheets[0].columns[1].id;
    let g = p.plot_pareto_binned_with(d, c, combine).unwrap();
    let wb = p.workbook(b).unwrap();
    let labels = wb.sheets[1].columns[0].text().unwrap().to_vec();
    let layers = data::collect_graph(&p, p.graph(g).unwrap());
    (labels, layers[0].plots[0].y.to_vec(), layers[1].plots[0].y.to_vec())
}

#[test]
fn a_binned_pareto_combines_the_smaller_percents_into_other_last() {
    // T319: Percent(15) takes crack (10 %) and stain (5 %) into one bar Other (3), placed last.
    use argos_core::ParetoCombine::{Count, Percent};
    let names = ["dent", "scratch", "crack", "chip", "stain"];
    let counts = [4.0, 9.0, 2.0, 4.0, 1.0];
    let (labels, bars, cum) = binned_with(names, counts, Some(Percent(15.0)));
    assert_eq!(labels, ["scratch", "dent", "chip", "Other"]);
    assert_vec(&bars, &[9.0, 4.0, 4.0, 3.0]);
    assert_vec(&cum, &[45.0, 65.0, 85.0, 100.0]);
    // Count(5): every category below 5 is combined, so Other (11) is last although it is the larger bar.
    let (labels, bars, cum) = binned_with(names, counts, Some(Count(5.0)));
    assert_eq!(labels, ["scratch", "Other"]);
    assert_vec(&bars, &[9.0, 11.0]);
    assert_vec(&cum, &[45.0, 100.0]);
    // An equal category stays: 20 % of 20 is 4, and a count of 4 is not below 4.
    for mode in [Percent(20.0), Count(4.0)] {
        let (labels, bars, _) = binned_with(names, counts, Some(mode));
        assert_eq!(labels, ["scratch", "dent", "chip", "Other"], "{mode:?}");
        assert_vec(&bars, &[9.0, 4.0, 4.0, 3.0]);
    }
    // Percent(1) combines nothing: the five bars of today, no Other.
    let (labels, bars, _) = binned_with(names, counts, Some(Percent(1.0)));
    assert_eq!(labels, ["scratch", "dent", "chip", "crack", "stain"]);
    assert_vec(&bars, &[9.0, 4.0, 4.0, 2.0, 1.0]);
}

#[test]
fn a_combined_other_is_named_other_2_when_a_category_is_called_other() {
    // T319: a kept category named Other keeps its name; the combined bar becomes Other 2.
    let (labels, bars, _) = binned_with(
        ["Other", "scratch", "crack", "chip", "stain"],
        [4.0, 9.0, 2.0, 4.0, 1.0],
        Some(argos_core::ParetoCombine::Count(4.0)),
    );
    assert_eq!(labels, ["scratch", "Other", "chip", "Other 2"]);
    assert_vec(&bars, &[9.0, 4.0, 4.0, 3.0]);
}

#[test]
fn a_binned_pareto_combine_counts_negative_values_and_refuses_bad_thresholds() {
    use argos_core::ParetoCombine::{Count, Percent};
    // A negative count is below the threshold like any other: stain -1 and crack 2 make one Other of 1.
    let (labels, bars, _) =
        binned_with(["dent", "scratch", "crack", "chip", "stain"], [4.0, 9.0, 2.0, 4.0, -1.0], Some(Count(3.0)));
    assert_eq!(labels, ["scratch", "dent", "chip", "Other"]);
    assert_vec(&bars, &[9.0, 4.0, 4.0, 1.0]);
    // A threshold that is not a number of 0 or more, and By Percent with counts that add up to 0: refused, and no
    // sheet is made.
    let names = ["dent", "scratch", "crack", "chip", "stain"];
    let (mut p, b) = defects(names, [4.0, 9.0, 2.0, 4.0, 1.0]);
    let (d, c) = (p.workbook(b).unwrap().sheets[0].columns[0].id, p.workbook(b).unwrap().sheets[0].columns[1].id);
    for bad in [Percent(-1.0), Percent(f64::NAN), Count(-2.0), Count(f64::NAN)] {
        assert!(p.plot_pareto_binned_with(d, c, Some(bad)).is_err(), "{bad:?}");
    }
    let (mut z, zb) = defects(names, [0.0, 0.0, 0.0, 0.0, 0.0]);
    let (zd, zc) = (z.workbook(zb).unwrap().sheets[0].columns[0].id, z.workbook(zb).unwrap().sheets[0].columns[1].id);
    let sheets = z.workbook(zb).unwrap().sheets.len();
    assert!(z.plot_pareto_binned_with(zd, zc, Some(Percent(5.0))).is_err());
    assert_eq!(z.workbook(zb).unwrap().sheets.len(), sheets, "a refusal makes no sheet");
    assert_eq!(p.workbook(b).unwrap().sheets.len(), 1, "a refusal makes no sheet");
}

#[test]
fn a_graph_slicer_leaves_out_the_rows_of_unticked_values() {
    // T406: the line plot of Y from the sliced sheet keeps the rows of groups a and c.
    let mut p = Project::new();
    let b = p.add_workbook("sliced");
    let groups = ["a", "b", "a", "c", "b"].iter().map(|s| s.to_string()).collect();
    let g_col = p.add_column(b, 0, Designation::Y, ColumnData::text(groups)).unwrap();
    let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0, 5.0])).unwrap();
    let g = p.plot_columns(Template::Line, &[y]).unwrap();
    let rows = |p: &Project| data::collect_graph(p, p.graph(g).unwrap())[0].plots[0].rows().collect::<Vec<_>>();
    assert_eq!(rows(&p), [0, 1, 2, 3, 4]);
    p.set_graph_slicer(g, g_col, vec!["a".into(), "c".into()]).unwrap();
    assert_eq!(rows(&p), [0, 2, 3]);
    p.clear_graph_slicer(g);
    assert_eq!(rows(&p), [0, 1, 2, 3, 4]);
}

// ---- Graph Slicer on the computed plots (T444) ----

/// Groups a, b, a, c, b with the values 1, 2, 3, 4, 100 in one sheet: the text column is the slicer's column.
fn sliced_groups() -> (Project, ColumnId, ColumnId) {
    let mut p = Project::new();
    let b = p.add_workbook("sliced");
    let groups = ["a", "b", "a", "c", "b"].iter().map(|s| s.to_string()).collect();
    let g_col = p.add_column(b, 0, Designation::Y, ColumnData::text(groups)).unwrap();
    let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0, 100.0])).unwrap();
    (p, g_col, y)
}

fn layers_of(p: &Project, g: WindowId) -> Vec<data::LayerData<'_>> {
    data::collect_graph(p, p.graph(g).unwrap())
}

#[test]
fn the_slicer_reaches_histograms_and_boxes() {
    let (mut p, groups, y) = sliced_groups();
    let boxes = p.plot_columns(Template::BoxChart, &[y]).unwrap();
    let histogram = p.plot_columns(Template::Histogram, &[y]).unwrap();
    let shown = vec!["a".to_string(), "c".to_string()];
    p.set_graph_slicer(boxes, groups, shown.clone()).unwrap();
    p.set_graph_slicer(histogram, groups, shown).unwrap();
    let box_values = |p: &Project| layers_of(p, boxes)[0].plots[0].boxed.as_ref().unwrap().values.clone();
    assert_eq!(box_values(&p), [1.0, 3.0, 4.0]);
    {
        let layers = layers_of(&p, histogram);
        let pd = &layers[0].plots[0];
        assert_eq!(pd.hist_raw.as_deref(), Some(&[1.0, 3.0, 4.0][..]));
        // Every bin stays in the plot; the bins count the three rows shown.
        assert_eq!(pd.rows().count(), pd.y.len());
        assert_eq!(pd.y.iter().sum::<f64>(), 3.0);
    }
    p.clear_graph_slicer(boxes);
    p.clear_graph_slicer(histogram);
    assert_eq!(box_values(&p), [1.0, 2.0, 3.0, 4.0, 100.0]);
    let layers = layers_of(&p, histogram);
    assert_eq!(layers[0].plots[0].hist_raw.as_deref(), Some(&[1.0, 2.0, 3.0, 4.0, 100.0][..]));
}

#[test]
fn the_slicer_reaches_grouped_box_charts_of_indexed_data() {
    let (mut p, groups, y) = sliced_groups();
    let g = p.plot_indexed(Template::GroupedBox, &[groups], y).unwrap();
    let all_values = |p: &Project| {
        let layers = layers_of(p, g);
        let pd = &layers[0].plots[0];
        let mut values: Vec<f64> = pd.boxed.iter().chain(&pd.gboxes).flat_map(|b| b.values.clone()).collect();
        values.sort_by(f64::total_cmp);
        values
    };
    p.set_graph_slicer(g, groups, vec!["a".into(), "c".into()]).unwrap();
    assert_eq!(all_values(&p), [1.0, 3.0, 4.0]);
    p.clear_graph_slicer(g);
    assert_eq!(all_values(&p), [1.0, 2.0, 3.0, 4.0, 100.0]);
}

#[test]
fn a_slicer_on_one_subgroup_plot_keeps_the_positions_of_the_levels() {
    // T467, T444: the slicer leaves only level b in the plot of subgroup u; its box or bar stays at the place of b, where
    // the plot of subgroup v has it.
    let mut p = Project::new();
    let b = p.add_workbook("sliced");
    let text = |s: &str| ColumnData::text(s.chars().map(|c| c.to_string()).collect());
    let level = p.add_column(b, 0, Designation::X, text("aabbaabb")).unwrap();
    let sub = p.add_column(b, 0, Designation::X, text("uvuvuvuv")).unwrap();
    let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric((1..=8).map(f64::from).collect())).unwrap();
    for template in [Template::GroupedBox, Template::GroupedColumns] {
        let g = p.plot_indexed(template, &[level, sub], y).unwrap();
        // The place, value and level names of each plot (a bar without rows has no value).
        type Drawn = (Vec<(f64, f64)>, Vec<String>);
        let drawn = |p: &Project| -> Vec<Drawn> {
            let layers = layers_of(p, g);
            let of = |pd: &data::PlotData| {
                let x = pd.x.as_deref().unwrap();
                let at = pd.rows().map(|r| (x[r], pd.y[r])).filter(|v| v.1.is_finite()).collect();
                (at, pd.categories.clone().unwrap())
            };
            layers[0].plots.iter().map(of).collect()
        };
        let before = drawn(&p);
        assert_eq!((before.len(), before[0].0.len()), (2, 2));
        p.set_graph_slicer(g, level, vec!["b".into()]).unwrap();
        p.set_graph_slicer_layer(g, Some(0)).unwrap();
        p.set_graph_slicer_plot(g, Some(0)).unwrap();
        let after = drawn(&p);
        assert_eq!(after[0].0, before[0].0[1..], "b keeps its place");
        assert_eq!(after[0].1, ["a", "b"]);
        assert_eq!(after[1], before[1], "the other subgroup is whole");
        // A slicer on every plot of the layer leaves the level out of all of them alike.
        p.set_graph_slicer_plot(g, None).unwrap();
        assert!(drawn(&p).iter().all(|d| d.0.len() == 1 && d.1 == ["b"]));
    }
}

#[test]
fn a_layer_scoped_slicer_leaves_the_other_layers_computed_plots_whole() {
    let (mut p, groups, y) = sliced_groups();
    let g = p.plot_columns(Template::BoxChart, &[y]).unwrap();
    let layer = p.graph(g).unwrap().layers[0].clone();
    p.graph_mut(g).unwrap().layers.push(layer);
    p.set_graph_slicer(g, groups, vec!["a".into(), "c".into()]).unwrap();
    p.set_graph_slicer_layer(g, Some(0)).unwrap();
    let layers = layers_of(&p, g);
    assert_eq!(layers[0].plots[0].boxed.as_ref().unwrap().values, [1.0, 3.0, 4.0]);
    assert_eq!(layers[1].plots[0].boxed.as_ref().unwrap().values, [1.0, 2.0, 3.0, 4.0, 100.0]);
}

#[test]
fn the_automatic_legend_lists_only_the_boxes_the_slicer_shows() {
    // T444: a box whose values the slicer leaves out is in neither the drawn plots nor the automatic legend's list.
    let mut p = Project::new();
    let b = p.add_workbook("legend");
    let groups = ["a", "b", "a", "b"].iter().map(|s| s.to_string()).collect();
    let g_col = p.add_column(b, 0, Designation::Y, ColumnData::text(groups)).unwrap();
    let first = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0])).unwrap();
    let second = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![f64::NAN, 5.0, f64::NAN, 6.0])).unwrap();
    let g = p.plot_columns(Template::BoxChart, &[first, second]).unwrap();
    p.set_graph_slicer(g, g_col, vec!["a".into()]).unwrap();
    assert_eq!(layers_of(&p, g)[0].plots.len(), 1, "the box of the column without shown values is not drawn");
    let text = crate::legend_automatic_text(&p, g, 0).unwrap();
    assert_eq!(text.matches("\\l(").count(), 1, "{text}");
}

#[test]
fn the_axis_title_comes_from_a_box_the_slicer_shows() {
    // T444: the first box has no shown value, so the vertical title is that of the second box, which is drawn.
    let mut p = Project::new();
    let b = p.add_workbook("axis");
    let groups = ["a", "b", "a", "b"].iter().map(|s| s.to_string()).collect();
    let g_col = p.add_column(b, 0, Designation::Y, ColumnData::text(groups)).unwrap();
    let first = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![f64::NAN, 2.0, f64::NAN, 4.0])).unwrap();
    let second = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0])).unwrap();
    p.column_mut(first).unwrap().long_name = "Alpha".to_string();
    p.column_mut(second).unwrap().long_name = "Beta".to_string();
    let g = p.plot_columns(Template::BoxChart, &[first, second]).unwrap();
    p.set_graph_slicer(g, g_col, vec!["a".into()]).unwrap();
    let title = crate::axis_title(&p, g, 0, true).unwrap();
    assert!(title.contains("Beta") && !title.contains("Alpha"), "{title}");
}

#[test]
fn pareto_cumulative_labels_have_seven_significant_digits_as_origin() {
    // T316, measured in Origin 2016 (graphing 14.29): 14 cells b x5, a x4, c x2, d, e, f label the cumulative percent
    // 35.71429, 64.28571, 78.57143, 85.71429, 92.85714 and 100.
    let want = ["35.71429", "64.28571", "78.57143", "85.71429", "92.85714", "100"];
    let mut p = Project::new();
    let b = p.add_workbook("data");
    let cells = ["b", "b", "b", "b", "b", "a", "a", "a", "a", "c", "c", "d", "e", "f"].map(String::from).to_vec();
    let y = p.add_column(b, 0, Designation::X, ColumnData::text(cells)).unwrap();
    let raw = p.plot_pareto(y).unwrap();
    let t = texts(&doc(&svg_of(&p, raw)));
    for w in want {
        assert!(t.iter().any(|s| s == w), "{w} in {t:?}");
    }
    assert!(!t.iter().any(|s| s.starts_with("35.7142857")), "the full value is not written: {t:?}");

    // The binned chart (Pareto Chart - Binned Data) labels the same way.
    let mut q = Project::new();
    let b = q.add_workbook("defects");
    let names = ["b", "a", "c", "d", "e", "f"].map(String::from).to_vec();
    let d = q.add_column(b, 0, Designation::X, ColumnData::text(names)).unwrap();
    let c = q.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![5.0, 4.0, 2.0, 1.0, 1.0, 1.0])).unwrap();
    let g = q.plot_pareto_binned(d, c).unwrap();
    let t = texts(&doc(&svg_of(&q, g)));
    for w in want {
        assert!(t.iter().any(|s| s == w), "binned {w} in {t:?}");
    }

    // Decimal Digits wins over the significant digits; a scatter with labels on keeps the 15 digits.
    let gr = p.graph_mut(raw).unwrap();
    gr.layers[1].plots[0].decor.labels.decimals = Some(1);
    let t = texts(&doc(&svg_of(&p, raw)));
    for w in ["35.7", "64.3", "100.0"] {
        assert!(t.iter().any(|s| s == w), "{w} with one decimal in {t:?}");
    }
    let mut s = Project::new();
    let b = s.add_workbook("data");
    let v = s.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![5.0 / 7.0])).unwrap();
    let g = s.plot_columns(Template::Scatter, &[v]).unwrap();
    s.graph_mut(g).unwrap().layers[0].plots[0].decor.labels.enable = true;
    let t = texts(&doc(&svg_of(&s, g)));
    assert!(t.iter().any(|x| x == "0.714285714285714"), "15 digits in {t:?}");
}

#[test]
fn a_formatted_cumulative_column_keeps_its_format_in_the_pareto_labels() {
    // T316: 7 significant digits are Origin's label of a General column. A binned chart's cumulative column
    // with one decimal (its worksheet format) labels 35.7, as the worksheet shows it.
    let mut q = Project::new();
    let b = q.add_workbook("defects");
    let names = ["b", "a", "c", "d", "e", "f"].map(String::from).to_vec();
    let d = q.add_column(b, 0, Designation::X, ColumnData::text(names)).unwrap();
    let c = q.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![5.0, 4.0, 2.0, 1.0, 1.0, 1.0])).unwrap();
    let g = q.plot_pareto_binned(d, c).unwrap();
    let cum = q.graph(g).unwrap().layers[1].plots[0].y;
    q.column_mut(cum).unwrap().format = argos_core::format::NumberFormat::Decimal(1);
    let t = texts(&doc(&svg_of(&q, g)));
    for w in ["35.7", "64.3", "100.0"] {
        assert!(t.iter().any(|s| s == w), "{w} with the column's one decimal in {t:?}");
    }
    assert!(!t.iter().any(|s| s == "35.71429"), "the column's format wins over 7 digits: {t:?}");

    // A raw Pareto's Y is the source column: its format does not describe the cumulative percent, so 7 digits.
    let mut p = Project::new();
    let b = p.add_workbook("data");
    let cells = ["b", "b", "b", "b", "b", "a", "a", "a", "a", "c", "c", "d", "e", "f"].map(String::from).to_vec();
    let y = p.add_column(b, 0, Designation::X, ColumnData::text(cells)).unwrap();
    p.column_mut(y).unwrap().format = argos_core::format::NumberFormat::Decimal(1);
    let raw = p.plot_pareto(y).unwrap();
    let t = texts(&doc(&svg_of(&p, raw)));
    assert!(t.iter().any(|s| s == "35.71429"), "the raw Pareto keeps 7 digits in {t:?}");
}
