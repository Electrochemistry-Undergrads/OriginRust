//! Plot > Specialized > Zoom (T112, graphing spec "Zoom graph").

use super::*;
use argos_core::template::Template;
use argos_core::{ColumnData, Designation};

#[test]
fn the_lower_layer_shows_the_region_of_the_rectangle_and_follows_it() {
    let mut p = Project::new();
    let b = p.add_workbook("");
    p.add_column(b, 0, Designation::X, ColumnData::numeric((1..=50).map(f64::from).collect())).unwrap();
    let y = p
        .add_column(
            b,
            0,
            Designation::Y,
            ColumnData::numeric((1..=50).map(|i| (f64::from(i) / 5.0).sin() * 10.0).collect()),
        )
        .unwrap();
    let g = p.plot_columns(Template::Zoom, &[y]).unwrap();
    let geoms = |p: &Project| {
        let graph = p.graph(g).unwrap();
        let pds: Vec<data::LayerData> = graph.layers.iter().map(|l| data::collect(p, l)).collect();
        layout::graph_geometry(p, graph, &pds, &FixedMetrics)
    };
    let check = |p: &Project| {
        let gs = geoms(p);
        let r = &p.graph(g).unwrap().layers[0].shapes[0];
        let (whole, zoomed) = (&gs[0], &gs[1]);
        let left = whole.x.from_unit(r.x1);
        let right = whole.x.from_unit(r.x2);
        let top = whole.y.from_unit(1.0 - r.y1);
        let bottom = whole.y.from_unit(1.0 - r.y2);
        assert!((zoomed.x.min - left).abs() < 1e-9 && (zoomed.x.max - right).abs() < 1e-9, "{:?}", zoomed.x);
        assert!((zoomed.y.min - bottom).abs() < 1e-9 && (zoomed.y.max - top).abs() < 1e-9, "{:?}", zoomed.y);
    };
    check(&p);
    // Placed on the resolved axes, the region is centred on the first point (1, 10 sin 0.2), as Origin's.
    place_zoom_regions(&mut p, g);
    let gs = geoms(&p);
    let r = &p.graph(g).unwrap().layers[0].shapes[0];
    let (cx, cy) = (gs[0].x.from_unit((r.x1 + r.x2) / 2.0), gs[0].y.from_unit(1.0 - (r.y1 + r.y2) / 2.0));
    assert!((cx - 1.0).abs() < 1e-9 && (cy - (0.2f64).sin() * 10.0).abs() < 1e-9, "{cx} {cy}");
    check(&p);
    // Moving the rectangle moves the zoom.
    let r = &mut p.graph_mut(g).unwrap().layers[0].shapes[0];
    r.x1 += 0.4;
    r.x2 += 0.4;
    r.y1 += 0.2;
    r.y2 += 0.2;
    check(&p);
}

/// T112: the curve is drawn over the cyan region, so the region is painted before the curve and is not an
/// overlay; a click inside the region away from the curve picks the region.
#[test]
fn the_region_is_painted_behind_the_curve_and_picked_inside() {
    use argos_core::template::ZOOM_FILL;
    let mut p = Project::new();
    let b = p.add_workbook("");
    p.add_column(b, 0, Designation::X, ColumnData::numeric((1..=50).map(f64::from).collect())).unwrap();
    let y = p
        .add_column(
            b,
            0,
            Designation::Y,
            ColumnData::numeric((1..=50).map(|i| (f64::from(i) / 5.0).sin() * 10.0).collect()),
        )
        .unwrap();
    let g = p.plot_columns(Template::Zoom, &[y]).unwrap();
    let scene = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    let plots = &scene.layers[0].plots;
    let region = plots
        .iter()
        .position(|i| matches!(i, scene::Item::Path { fill: Some(c), .. } if *c == ZOOM_FILL))
        .expect("the region is painted");
    let curve = plots
        .iter()
        .position(|i| matches!(i, scene::Item::Path { fill: None, stroke: Some(_), .. }))
        .expect("the curve is stroked");
    assert!(region < curve, "the region (item {region}) is behind the curve (item {curve})");
    assert!(
        !scene.layers[0]
            .overlay
            .iter()
            .any(|i| matches!(i, scene::Item::Path { fill: Some(c), .. } if *c == ZOOM_FILL)),
        "no region in the overlay"
    );
    // A point in the lower right part of the region, away from the curve (near the top of the frame there).
    let s = &p.graph(g).unwrap().layers[0].shapes[0];
    let f = scene.layers[0].clip;
    let at = (f.x + (s.x2 - 0.01) * f.w, f.y + (s.y2 - 0.01) * f.h);
    assert_eq!(hit::hit_test(&scene, at, 1.0), hit::Hit::Object { layer: 0, kind: scene::ObjectKind::Shape(0) });
    // A vertex of the curve inside the region is on the curve: the curve is picked, not the region.
    let curve_d = match &plots[curve] {
        scene::Item::Path { d, .. } => d.clone(),
        _ => unreachable!("the curve is a path"),
    };
    let (x_lo, x_hi) = (s.x1.min(s.x2), s.x1.max(s.x2));
    let (y_lo, y_hi) = (s.y1.min(s.y2), s.y1.max(s.y2));
    let on_curve = hit::path_points(&curve_d)
        .into_iter()
        .find(|&(x, y)| {
            let (u, v) = ((x - f.x) / f.w, (y - f.y) / f.h);
            u > x_lo && u < x_hi && v > y_lo && v < y_hi
        })
        .expect("the curve runs through the region");
    assert_eq!(hit::hit_test(&scene, on_curve, 1.0), hit::Hit::Object { layer: 0, kind: scene::ObjectKind::Plot(0) });
}

/// T112: among shapes behind the data a click picks what is seen: the one painted last, a straight line over
/// them, a legend pushed to the back only where no shape covers it, and nothing where the frame clips them.
#[test]
fn a_click_on_shapes_behind_the_data_picks_what_is_seen() {
    use argos_core::graph::LegendPosition;
    use argos_core::shape::{Shape, ShapeKind};
    use argos_core::straight_line::StraightLine;
    let mut p = Project::new();
    let b = p.add_workbook("");
    let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 9.0])).unwrap();
    let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 9.0])).unwrap();
    let g = p.add_graph(Template::Scatter);
    p.add_plot_xy(g, 0, Some(x), y, None).unwrap();
    let filled = |from, to| {
        let mut s = Shape::new(ShapeKind::Rectangle, from, to);
        (s.fill, s.behind_data) = (Some(argos_core::template::ZOOM_FILL), true);
        s
    };
    let layer = &mut p.graph_mut(g).unwrap().layers[0];
    for a in [&mut layer.x_axis, &mut layer.y_axis] {
        (a.min, a.max) = (Some(0.0), Some(10.0));
    }
    // The big rectangle starts left of the frame; the small one lies on it.
    layer.shapes = vec![filled((-0.1, 0.3), (0.6, 0.7)), filled((0.3, 0.35), (0.5, 0.65))];
    let pick = |p: &Project, x: f64, y: f64| {
        let scene = layout::build_scene(p, g, &FixedMetrics).unwrap();
        let f = layout_geometry(p, g).unwrap()[0].frame;
        hit::hit_test(&scene, (f.x + x * f.w, f.y + y * f.h), 1.0)
    };
    let object = |kind| hit::Hit::Object { layer: 0, kind };
    let shape = |k| object(scene::ObjectKind::Shape(k));
    assert_eq!(pick(&p, 0.4, 0.55), shape(1), "the rectangle painted last");
    assert_eq!(pick(&p, 0.2, 0.55), shape(0), "beside the small one");

    // Between two tick labels, left of the frame: clipped away like the curves, unless the data may leave the frame.
    assert_eq!(pick(&p, 0.02, 0.55), shape(0), "just inside the frame");
    assert_ne!(pick(&p, -0.02, 0.55), shape(0), "outside the frame nothing of it is drawn");
    p.graph_mut(g).unwrap().layers[0].display.clip_data = false;
    assert_eq!(pick(&p, -0.02, 0.55), shape(0), "drawn there without Clip Data to Frame");
    p.graph_mut(g).unwrap().layers[0].display.clip_data = true;

    // A straight line at Y = 4.5 crosses both rectangles and is painted over them.
    let layer = &mut p.graph_mut(g).unwrap().layers[0];
    layer.straight_lines.push(StraightLine::new(false, 4.5));
    let line = object(scene::ObjectKind::StraightLine(0));
    assert_eq!((pick(&p, 0.4, 0.55), pick(&p, 0.2, 0.55)), (line, line));

    // A legend pushed to the back is painted before the shapes: they are picked over it, it beside them.
    let layer = &mut p.graph_mut(g).unwrap().layers[0];
    (layer.legend.visible, layer.legend.behind_data) = (true, true);
    layer.legend.position = LegendPosition::Manual { x: 0.4, y: 0.4 };
    assert_eq!(pick(&p, 0.4, 0.4), shape(1), "a shape over the legend");
    p.graph_mut(g).unwrap().layers[0].legend.position = LegendPosition::Manual { x: 0.8, y: 0.8 };
    assert_eq!(pick(&p, 0.8, 0.8), object(scene::ObjectKind::Legend));
}

/// Data > Analysis Markers (T135): Hide removes the markers, Show Partial Ranges keeps only markers that
/// leave rows out, and the size sets the length of the bar at the point (T390: Origin's red full-height lines).
#[test]
fn analysis_markers_hide_partial_and_size() {
    use argos_core::data_markers::{MarkerShow, MarkerSize};
    let mut p = Project::new();
    let b = p.add_workbook("");
    p.add_column(b, 0, Designation::X, ColumnData::numeric((0..10).map(f64::from).collect())).unwrap();
    let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric((0..10).map(f64::from).collect())).unwrap();
    let g = p.plot_columns(Template::Line, &[y]).unwrap();
    let count = |p: &Project| layout::build_scene(p, g, &FixedMetrics).unwrap().layers[0].plots.len();
    let plain = count(&p);
    assert!(p.mark_data_range(g, 0, 0));
    let marked = count(&p);
    assert_eq!(marked, plain + 2, "two markers over the whole range");
    p.graph_mut(g).unwrap().set_marker_display(Some(MarkerShow::PartialRanges), None);
    assert_eq!(count(&p), plain, "markers over every row are not a partial range");
    p.graph_mut(g).unwrap().set_data_markers(0, 0, 2, 9);
    assert_eq!(count(&p), plain + 2);
    p.graph_mut(g).unwrap().set_marker_display(Some(MarkerShow::Hide), Some(MarkerSize::Large));
    assert_eq!(count(&p), plain);
    p.graph_mut(g).unwrap().set_marker_display(Some(MarkerShow::All), None);
    let s = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    let beam = s.layers[0].plots.iter().rev().find_map(|it| match it {
        scene::Item::Path { d, fill: None, stroke: Some(st) }
            if st.width == 1.0 && st.color == argos_core::Color::rgb(255, 0, 0) =>
        {
            Some(d.split(['M', 'L', ' ']).filter_map(|t| t.parse::<f64>().ok()).collect::<Vec<_>>())
        }
        _ => None,
    });
    let beam = beam.unwrap();
    // M x top L x bottom M x-h y L x+h y: the line spans the frame, the bar is a third of Large's 36 pt.
    assert!(beam[0] == beam[2] && beam[3] - beam[1] > 300.0, "a vertical line across the layer: {beam:?}");
    assert!(((beam[6] - beam[4]) - 12.0).abs() < 1e-9, "Large's bar is 12 pt: {beam:?}");
}

/// Graph > New Table (T136): a table label is a grid whose rectangle is the clickable object.
#[test]
fn a_table_label_is_drawn_as_a_grid_and_picked_inside() {
    let mut p = Project::new();
    let g = p.add_graph(Template::Line);
    let font = p.graph(g).unwrap().layers[0].new_label_font();
    let cells = vec![vec!["a".to_string(), "bb".to_string()], vec!["1".to_string(), String::new()]];
    p.graph_mut(g).unwrap().layers[0].labels.push(argos_core::graph::TextLabel::table(&cells, 0.2, 0.2, font));
    let s = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    let texts: Vec<String> = s.layers[0]
        .overlay
        .iter()
        .filter_map(|it| match it {
            scene::Item::Text(t) => Some(t.text.clone()),
            _ => None,
        })
        .collect();
    assert!(texts.contains(&"a".to_string()) && texts.contains(&"bb".to_string()) && texts.contains(&"1".to_string()));
    let obj = s.layers[0].objects.iter().find(|o| o.kind == scene::ObjectKind::Label(0)).unwrap();
    assert!(obj.boxes.iter().any(|b| b.w > 0.0 && b.h > 0.0), "the whole grid counts as the table");
}
