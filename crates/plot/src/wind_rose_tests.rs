//! Wind roses (T113, graphing spec "Wind rose").

use super::*;
use argos_core::template::Template;
use argos_core::windrose::WindRoseOptions;
use argos_core::{ColumnData, Designation};

#[test]
fn raw_data_piles_the_counts_of_the_bands_in_each_sector() {
    let mut p = Project::new();
    let b = p.add_workbook("");
    // Four rows north (two slow, two fast), two east, two south.
    p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 5.0, 355.0, 10.0, 90.0, 92.0, 180.0, 178.0]))
        .unwrap();
    let s = p
        .add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 1.5, 11.0, 11.5, 3.0, 5.0, 7.0, 9.0]))
        .unwrap();
    let g = p.plot_columns(Template::WindRoseRaw, &[s]).unwrap();
    let graph = p.graph(g).unwrap();
    let ld = data::collect(&p, &graph.layers[0]);
    let roses: Vec<&crate::wind_rose::WindRoseData> = ld.plots.iter().filter_map(|pd| pd.wind_rose.as_ref()).collect();
    assert_eq!(roses.len(), 7, "0-2 ... 10-12 and >= 12 (Origin, T324)");
    assert!(roses.iter().all(|w| w.angles.len() == 16 && w.width == 11.25));
    // North: two rows in the first band (0-2) and two in 10-12, piled; counts as Origin's default.
    assert_eq!(roses[0].values[0], 2.0);
    assert_eq!(roses[5].values[0], 2.0);
    assert_eq!(roses[5].base[0], 2.0);
    let top = roses.iter().map(|w| w.base[0] + w.values[0]).fold(0.0, f64::max);
    assert_eq!(top, 4.0);
    // The radius axis reaches the tallest pile; every non-empty band sector is one wedge.
    let geom = &layout_geometry(&p, g).unwrap()[0];
    assert!(geom.y.max >= 4.0, "{:?}", geom.y);
    let s = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    let wedges = s.layers[0].plots.iter().filter(|it| matches!(it, scene::Item::Path { fill: Some(_), .. })).count();
    assert_eq!(wedges, 2 + 2 + 2, "north 2 bands, east 2, south 2");
}

#[test]
fn binned_data_wedges_are_half_the_spacing_of_the_directions() {
    // T327, measured in Origin 2016: eight directions 45 degrees apart still get 22.5 degree wedges.
    let mut p = Project::new();
    let b = p.add_workbook("");
    let dirs: Vec<f64> = (0..8).map(|k| f64::from(k) * 45.0).collect();
    p.add_column(b, 0, Designation::X, ColumnData::numeric(dirs)).unwrap();
    let f =
        p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![3.0, 1.0, 2.0, 0.0, 4.0, 1.0, 2.0, 1.0])).unwrap();
    let g = p.plot_columns(Template::WindRoseBinned, &[f]).unwrap();
    let ld = data::collect(&p, &p.graph(g).unwrap().layers[0]);
    let rose = ld.plots[0].wind_rose.as_ref().unwrap();
    assert_eq!((rose.angles.len(), rose.width), (8, 22.5));
    // 17 rows 22.5 degrees apart, past a full turn (the layout of OriginLab's tutorial): 11.25 degrees.
    for (dirs, width) in [((1..=17).map(|k| f64::from(k) * 22.5).collect::<Vec<_>>(), 11.25), (vec![90.0], 22.5)] {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let n = dirs.len();
        p.add_column(b, 0, Designation::X, ColumnData::numeric(dirs)).unwrap();
        let f = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0; n])).unwrap();
        let g = p.plot_columns(Template::WindRoseBinned, &[f]).unwrap();
        let ld = data::collect(&p, &p.graph(g).unwrap().layers[0]);
        assert_eq!(ld.plots[0].wind_rose.as_ref().unwrap().width, width);
    }
}

#[test]
fn a_row_without_a_direction_does_not_narrow_the_wedges() {
    // Eight directions 45 degrees apart and a "Total" row: placed at 320, 5 degrees from 315.
    let mut p = Project::new();
    let b = p.add_workbook("");
    let dirs: Vec<f64> = (0..8).map(|k| f64::from(k) * 45.0).chain([f64::NAN]).collect();
    p.add_column(b, 0, Designation::X, ColumnData::numeric(dirs)).unwrap();
    let f = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0; 9])).unwrap();
    let g = p.plot_columns(Template::WindRoseBinned, &[f]).unwrap();
    let ld = data::collect(&p, &p.graph(g).unwrap().layers[0]);
    assert_eq!(ld.plots[0].wind_rose.as_ref().unwrap().width, 22.5);
}

/// The text of every piece of text on the page of a graph.
fn texts(p: &Project, g: argos_core::WindowId) -> Vec<String> {
    let s = layout::build_scene(p, g, &FixedMetrics).unwrap();
    s.layers[0]
        .overlay
        .iter()
        .filter_map(|it| if let scene::Item::Text(t) = it { Some(t.text.clone()) } else { None })
        .collect()
}

fn calm_book() -> (Project, argos_core::ColumnId) {
    let mut p = Project::new();
    let b = p.add_workbook("");
    let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 90.0, 180.0, 270.0, 90.0])).unwrap();
    p.column_mut(x).unwrap().long_name = "Direction".into();
    let s = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![0.0, 3.0, 5.0, 7.0, 3.0])).unwrap();
    (p, s)
}

#[test]
fn raw_data_has_compass_names_and_counts_the_calms_apart() {
    let (mut p, s) = calm_book();
    let g = p.plot_columns(Template::WindRoseRaw, &[s]).unwrap();
    let ld = data::collect(&p, &p.graph(g).unwrap().layers[0]);
    let north: f64 = ld.plots.iter().map(|pd| pd.wind_rose.as_ref().unwrap().values[0]).sum();
    assert_eq!(north, 0.0, "the calm row is in no band");
    let t = texts(&p, g);
    for name in ["N", "NNE", "W", "NNW", "Calms: 1", "Direction"] {
        assert!(t.iter().any(|s| s == name), "{name} in {t:?}");
    }
    assert!(!t.iter().any(|s| s == "45"), "no degrees round the circle: {t:?}");
    // The radius still starts at the centre.
    let geom = &layout_geometry(&p, g).unwrap()[0];
    assert_eq!(geom.data_to_page(0.0, 0.0), (geom.polar.unwrap().cx, geom.polar.unwrap().cy));
}

#[test]
fn the_calm_circle_takes_fifteen_percent_and_the_wedges_start_on_it() {
    let (mut p, s) = calm_book();
    let o = WindRoseOptions { calm_circle: true, percent: true, labels: 4, ..WindRoseOptions::default() };
    let g = p.plot_wind_rose_raw(&[s], &o).unwrap();
    let geom = &layout_geometry(&p, g).unwrap()[0];
    let map = geom.polar.unwrap();
    let r = |v: f64| {
        let (x, y) = geom.data_to_page(0.0, v);
        (x - map.cx).hypot(y - map.cy) / map.radius
    };
    assert!((r(0.0) - 0.15).abs() < 1e-12 && (r(geom.y.max) - 1.0).abs() < 1e-12);
    // The pointer readout inverts it.
    let (x, y) = geom.data_to_page(90.0, geom.y.max / 2.0);
    assert!((geom.page_to_data(x, y).1 - geom.y.max / 2.0).abs() < 1e-9);
    let t = texts(&p, g);
    // The circle has the percent, the note the count, as in the pictures of OriginLab's pages.
    for name in ["N", "E", "Calms:", "20%", "Calms: 1"] {
        assert!(t.iter().any(|s| s == name), "{name} in {t:?}");
    }
    assert!(!t.iter().any(|s| s == "NE"), "{t:?}");
}

#[test]
fn paddles_keep_their_width_and_are_lines_without_a_calm_circle() {
    let (mut p, s) = calm_book();
    let paths = |p: &Project, g| {
        let s = layout::build_scene(p, g, &FixedMetrics).unwrap();
        s.layers[0]
            .plots
            .iter()
            .filter_map(|it| {
                if let scene::Item::Path { d, fill, .. } = it { Some((d.clone(), fill.is_some())) } else { None }
            })
            .collect::<Vec<_>>()
    };
    let paddle = WindRoseOptions { paddle: true, calm_circle: true, ..WindRoseOptions::default() };
    let g = p.plot_wind_rose_raw(&[s], &paddle).unwrap();
    let shapes = paths(&p, g);
    assert_eq!(shapes.len(), 3);
    for (d, filled) in shapes {
        // Four corners, the far side as wide as the near one.
        assert!(filled && d.matches('L').count() == 3, "{d}");
        let n: Vec<f64> =
            d.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).filter_map(|s| s.parse().ok()).collect();
        let near = (n[0] - n[6]).hypot(n[1] - n[7]);
        let far = (n[2] - n[4]).hypot(n[3] - n[5]);
        let map = layout_geometry(&p, g).unwrap()[0].polar.unwrap();
        // The wedge of 16 sectors is 11.25 degrees wide.
        let chord = 2.0 * 0.15 * map.radius * 5.625f64.to_radians().sin();
        assert!((near - chord).abs() < 0.05 && (far - chord).abs() < 0.05, "{near} {far} {chord}");
    }
    let lines = WindRoseOptions { paddle: true, ..WindRoseOptions::default() };
    let g = p.plot_wind_rose_raw(&[s], &lines).unwrap();
    assert!(paths(&p, g).iter().all(|(d, filled)| !filled && d.matches('L').count() == 1));
}

#[test]
fn masked_rows_are_not_records_and_a_graph_saved_before_keeps_its_look() {
    let (mut p, s) = calm_book();
    p.column_mut(s).unwrap().mask.insert(1);
    let g = p.plot_columns(Template::WindRoseRaw, &[s]).unwrap();
    let east = |p: &Project, g| {
        let ld = data::collect(p, &p.graph(g).unwrap().layers[0]);
        ld.plots.iter().map(|pd| pd.wind_rose.as_ref().unwrap().values[4]).sum::<f64>()
    };
    assert_eq!(east(&p, g), 1.0);
    // As saved before T807: no labels, and speed 0 in the first band.
    for plot in &mut p.graph_mut(g).unwrap().layers[0].plots {
        let spec = plot.decor.wind_rose.unwrap();
        let old = serde_json::json!({ "sectors": spec.sectors, "speed": spec.speed });
        plot.decor.wind_rose = Some(serde_json::from_value(old).unwrap());
    }
    let ld = data::collect(&p, &p.graph(g).unwrap().layers[0]);
    assert_eq!(ld.plots[0].wind_rose.as_ref().unwrap().values[0], 1.0);
    assert!(!texts(&p, g).iter().any(|s| s.starts_with("Calms")));
}

#[test]
fn the_sheet_and_the_bands_take_the_rows_that_the_graph_draws() {
    use argos_core::rowfilter::RowFilter;
    let mut p = Project::new();
    let b = p.add_workbook("");
    p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 0.0, 90.0, 90.0, 180.0])).unwrap();
    let s = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![0.0, 3.0, 3.0, 40.0, 5.0])).unwrap();
    p.column_mut(s).unwrap().mask.insert(1);
    p.workbook_mut(b).unwrap().sheet_mut().filter =
        Some(RowFilter { condition: String::new(), enabled: true, keep: vec![true, true, true, false, false] });
    // With and without "Ignore Hidden Rows on Plotting and Analysis".
    for (k, ignore) in [true, false].into_iter().enumerate() {
        p.workbook_mut(b).unwrap().sheet_mut().view.ignore_hidden_rows = ignore;
        let g = p.plot_columns(Template::WindRoseRaw, &[s]).unwrap();
        let ld = data::collect(&p, &p.graph(g).unwrap().layers[0]);
        let drawn: Vec<Vec<f64>> = ld.plots.iter().map(|pd| pd.wind_rose.as_ref().unwrap().values.clone()).collect();
        let sheet = &p.workbook(b).unwrap().sheets[k + 1];
        // Bin Centers, the bands, Calm.
        let written: Vec<Vec<f64>> =
            sheet.columns[1..sheet.columns.len() - 1].iter().map(|c| c.numeric().unwrap().to_vec()).collect();
        assert_eq!(written, drawn, "ignore hidden rows: {ignore}");
        let records = written.iter().flatten().sum::<f64>() + sheet.columns.last().unwrap().numeric().unwrap()[0];
        // The hidden speed of 40 sets the bands only when hidden rows count.
        let top = p.graph(g).unwrap().layers[0].plots.last().unwrap().label.clone().unwrap();
        let expected = if ignore { (2.0, ">= 3.5") } else { (4.0, ">= 50") };
        assert_eq!((records, top.as_str()), expected);
    }
}

#[test]
fn the_sheet_and_the_bands_take_the_rows_inside_the_data_range() {
    use argos_core::data_range::RangeEnd;
    let mut p = Project::new();
    let b = p.add_workbook("");
    let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 0.0, 90.0, 90.0, 180.0])).unwrap();
    let s = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![0.0, 3.0, 3.0, 40.0, 5.0])).unwrap();
    // The range of the direction column does not count, as in the drawing.
    p.set_data_range_end(&[x], RangeEnd::Begin, 1).unwrap();
    p.set_data_range_end(&[s], RangeEnd::End, 1).unwrap();
    let g = p.plot_columns(Template::WindRoseRaw, &[s]).unwrap();
    let ld = data::collect(&p, &p.graph(g).unwrap().layers[0]);
    let drawn: Vec<Vec<f64>> = ld.plots.iter().map(|pd| pd.wind_rose.as_ref().unwrap().values.clone()).collect();
    let sheet = &p.workbook(b).unwrap().sheets[1];
    let written: Vec<Vec<f64>> =
        sheet.columns[1..sheet.columns.len() - 1].iter().map(|c| c.numeric().unwrap().to_vec()).collect();
    assert_eq!(written, drawn);
    let calms: f64 = sheet.columns.last().unwrap().numeric().unwrap().iter().sum();
    assert_eq!((written.iter().flatten().sum::<f64>(), calms), (1.0, 1.0), "two records: a calm and one of speed 3");
    // The speed of 40 outside the range does not set the bands.
    let top = p.graph(g).unwrap().layers[0].plots.last().unwrap().label.clone();
    assert_eq!(top.as_deref(), Some(">= 3.5"));
}

/// The radius-axis labels of a wind rose: the numbers that end at the axis, as (x, y, text).
fn radius_labels(p: &Project, g: argos_core::WindowId) -> Vec<(f64, f64, f64, String)> {
    let s = layout::build_scene(p, g, &FixedMetrics).unwrap();
    s.layers[0]
        .overlay
        .iter()
        .filter_map(|it| match it {
            scene::Item::Text(t) if t.anchor == scene::Anchor::End => {
                t.text.parse::<f64>().ok().map(|v| (t.x, t.y, t.size, format!("{v}")))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_radius_labels_of_a_pile_of_15_to_35_do_not_overlap() {
    // 400 rows with a spread of directions and speeds (no Origin data): the sectors pile up to about 25.
    let mut p = Project::new();
    let b = p.add_workbook("");
    let n = 400;
    let dirs: Vec<f64> = (0..n).map(|k| (f64::from(k) * 137.508) % 360.0).collect();
    let speeds: Vec<f64> = (0..n).map(|k| f64::from((k * 53) % 97) / 3.0).collect();
    p.add_column(b, 0, Designation::X, ColumnData::numeric(dirs)).unwrap();
    let s = p.add_column(b, 0, Designation::Y, ColumnData::numeric(speeds)).unwrap();
    let g = p.plot_columns(Template::WindRoseRaw, &[s]).unwrap();
    let geom = &layout_geometry(&p, g).unwrap()[0];
    let top = geom.y.max;
    assert!((15.0..=35.0).contains(&top), "the pile is {top}, the test needs 15 to 35");
    // The labels of one half of the axis, from the centre outwards, are at least a label's height apart
    // (Argos's choice for wind roses: the step of the axis grows when they would overlap).
    let cy = geom.polar.expect("a polar graph").cy;
    let labels = radius_labels(&p, g);
    let mut upper: Vec<(f64, f64)> = labels.iter().filter(|l| l.1 <= cy + 1e-9).map(|l| (l.1, l.2)).collect();
    upper.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!(upper.len() >= 4, "{upper:?}");
    for w in upper.windows(2) {
        let height = w[0].1 * (text::ASCENT + text::DESCENT);
        assert!(w[1].0 - w[0].0 >= height, "labels overlap: {upper:?}");
    }
}

/// A wind rose of `n` rows that all lie north, so that one sector piles up to `n` (no Origin data).
fn one_sector_pile(n: usize) -> (Project, argos_core::WindowId) {
    let mut p = Project::new();
    let b = p.add_workbook("");
    p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0; n])).unwrap();
    let s = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0; n])).unwrap();
    let g = p.plot_columns(Template::WindRoseRaw, &[s]).unwrap();
    (p, g)
}

/// The pairs of radius labels of the upper half (from the centre out) that stand closer than a label is high.
fn touching_radius_labels(p: &Project, g: argos_core::WindowId) -> Vec<(f64, f64, String)> {
    let cy = layout_geometry(p, g).unwrap()[0].polar.expect("a polar graph").cy;
    let mut upper: Vec<(f64, f64, String)> =
        radius_labels(p, g).into_iter().filter(|l| l.1 <= cy + 1e-9).map(|l| (l.1, l.2, l.3)).collect();
    upper.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut touching = Vec::new();
    for w in upper.windows(2) {
        let height = w[0].1 * (text::ASCENT + text::DESCENT);
        if w[1].0 - w[0].0 < height {
            touching.push(w[1].clone());
        }
    }
    touching
}

#[test]
fn the_radius_labels_with_user_limits_do_not_touch() {
    // Limits 30 to 40: one step on the page is a tenth of the radius's share of 40, not of the span 10.
    let (mut p, g) = one_sector_pile(35);
    p.graph_mut(g).unwrap().layers[0].y_axis.min = Some(30.0);
    p.graph_mut(g).unwrap().layers[0].y_axis.max = Some(40.0);
    let geom = &layout_geometry(&p, g).unwrap()[0];
    assert_eq!((geom.y.min, geom.y.max), (30.0, 40.0));
    assert!(radius_labels(&p, g).len() >= 4, "{:?}", radius_labels(&p, g));
    assert!(touching_radius_labels(&p, g).is_empty(), "{:?}", touching_radius_labels(&p, g));
}

#[test]
fn a_log_radius_axis_keeps_its_labels() {
    // The step rule is for linear radius axes only: a log axis keeps the ticks it has, even where a linear
    // axis would take a larger step (a huge tick font makes every step too close).
    let (mut p, g) = one_sector_pile(25);
    p.graph_mut(g).unwrap().layers[0].y_axis.scale = argos_core::graph::ScaleKind::Log10;
    p.graph_mut(g).unwrap().layers[0].y_axis.tick_font.size_pt = 400.0;
    let geom = &layout_geometry(&p, g).unwrap()[0];
    // The labels stand on both halves of the circle: compare their values with the ticks.
    let mut values: Vec<f64> = radius_labels(&p, g).iter().map(|l| l.3.parse().unwrap()).collect();
    values.sort_by(f64::total_cmp);
    values.dedup();
    assert!(geom.y.major.len() >= 2, "{:?}", geom.y.major);
    assert_eq!(values, geom.y.major, "the labels are the ticks");
}

#[test]
fn the_rounded_radius_range_keeps_its_labels_apart() {
    // Large labels on a pile of 25: a step is chosen for the range that ends at the data's maximum, and that
    // range is then rounded up to whole steps (here to 30). The spacing must hold for the rounded range.
    let (mut p, g) = one_sector_pile(25);
    p.graph_mut(g).unwrap().layers[0].y_axis.tick_font.size_pt = 30.0;
    assert_eq!(layout_geometry(&p, g).unwrap()[0].y.max, 30.0);
    assert!(touching_radius_labels(&p, g).is_empty(), "{:?}", touching_radius_labels(&p, g));
}

#[test]
fn the_radius_step_stops_below_the_pile_when_the_labels_never_fit() {
    // A huge tick font never fits: the step grows, but not to the size of the pile itself (37 here).
    let (mut p, g) = one_sector_pile(37);
    p.graph_mut(g).unwrap().layers[0].y_axis.tick_font.size_pt = 400.0;
    let geom = &layout_geometry(&p, g).unwrap()[0];
    assert!(geom.y.step > 0.0 && geom.y.step < 37.0, "step {}", geom.y.step);
}
