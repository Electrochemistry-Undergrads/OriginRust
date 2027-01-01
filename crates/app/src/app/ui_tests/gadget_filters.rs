//! Graph gadgets read only the rows the plot shows (T209, workbook-model 13.2a).

use super::*;
use crate::gadget::{GadgetKind, Integrator, gadget_xy, plot_xy};

type Paths = Vec<Vec<(f64, f64)>>;

#[derive(Clone, Copy)]
enum ShadeCase {
    Zero,
    Endpoint,
    Masked,
    Crossing,
}

fn cumulative_shading(case: ShadeCase) -> (Paths, Paths) {
    let baseline = matches!(case, ShadeCase::Endpoint);
    let masked = matches!(case, ShadeCase::Masked);
    let crossing = matches!(case, ShadeCase::Crossing);
    let tag = match case {
        ShadeCase::Zero => "cum-shade-zero",
        ShadeCase::Endpoint => "cum-shade-baseline",
        ShadeCase::Masked => "cum-shade-masked",
        ShadeCase::Crossing => "cum-shade-crossing",
    };
    let mut h = start(vec![data_file(tag)]);
    let id = graph(&h).id;
    let first = graph(&h).layers[0].plots[0].clone();
    let book = project(&h).locate(first.y).unwrap().0.id;
    h.state_mut().doc.apply("Cumulative curves", |p| {
        let x = if masked { vec![0.0, 1.0, 2.0, 3.0] } else { vec![0.0, 1.0, 2.0] };
        let lower = if masked { vec![2.0, 5.0, 1.0, 7.0] } else { vec![2.0, 5.0, 1.0] };
        let upper = if masked {
            vec![1.0, 3.0, 2.0, 4.0]
        } else if crossing {
            vec![1.0, -1.0, 1.0]
        } else {
            vec![1.0, 3.0, 2.0]
        };
        p.column_mut(first.x.unwrap()).unwrap().data = ColumnData::numeric(x);
        p.column_mut(first.y).unwrap().data = ColumnData::numeric(lower);
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(upper)).unwrap();
        if masked {
            p.column_mut(y).unwrap().mask.insert(1);
            p.hide_masked = true;
        }
        let mut second = first.clone();
        second.y = y;
        let layer = &mut p.graph_mut(id).unwrap().layers[0];
        layer.plots = vec![first, second];
        layer.stack = Stack::Cumulative;
    });
    let before = project(&h).clone();
    let mut gadget = Integrator {
        kind: GadgetKind::Integrate,
        layer: 0,
        plot: 1,
        x0: 0.0,
        x1: if masked { 3.0 } else { 2.0 },
        y0: 0.0,
        y1: 0.0,
        end_point_baseline: baseline,
        circle: false,
        absolute: false,
        snap: false,
        keep_graph: false,
        di: Default::default(),
        rise: Default::default(),
        hide_asymptotes: false,
    };
    let (x, y) = gadget_xy(project(&h), id, 0, 1).unwrap();
    let expected_y = if masked {
        [1.0, 2.0, 4.0]
    } else if crossing {
        [1.0, -1.0, 1.0]
    } else {
        [1.0, 3.0, 2.0]
    };
    assert_eq!(y, expected_y, "analysis keeps source values");
    let area = if baseline {
        1.5
    } else if masked {
        6.0
    } else if crossing {
        0.0
    } else {
        4.5
    };
    assert!((gadget.result(&x, &y).unwrap().area - area).abs() < 1e-12);
    let geometry = argos_plot::layout_geometry(project(&h), id).unwrap().remove(0);
    let place = argos_plot::stack_places(project(&h), id, 0).unwrap()[1];
    let ctx = egui::Context::default();
    let output = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            gadget.show(
                ui,
                project(&h),
                id,
                &geometry,
                1.0,
                &|(x, y)| egui::pos2(x as f32, y as f32),
                place,
                &h.state().menu_context(),
                &mut Vec::new(),
            );
        });
    });
    assert_eq!(project(&h), &before, "drawing adds no project mutation");
    let to_data = |p: egui::Pos2| geometry.page_to_data(f64::from(p.x), f64::from(p.y));
    let mut fills = Vec::new();
    let mut lines = Vec::new();
    for clipped in output.shapes {
        match clipped.shape {
            egui::Shape::Path(path) if path.fill == egui::Color32::from_rgba_unmultiplied(120, 120, 255, 90) => {
                fills.push(path.points.into_iter().map(to_data).collect());
            }
            egui::Shape::Path(path)
                if path.stroke.color == egui::epaint::ColorMode::Solid(egui::Color32::from_rgb(60, 60, 200)) =>
            {
                lines.push(path.points.into_iter().map(to_data).collect());
            }
            egui::Shape::LineSegment { points, stroke } if stroke.color == egui::Color32::from_rgb(60, 60, 200) => {
                lines.push(points.into_iter().map(to_data).collect());
            }
            _ => {}
        }
    }
    (fills, lines)
}

fn near_points(actual: &[(f64, f64)], expected: &[(f64, f64)]) {
    assert_eq!(actual.len(), expected.len(), "{actual:?}");
    for (actual, expected) in actual.iter().zip(expected) {
        assert!(
            (actual.0 - expected.0).abs() < 1e-5 && (actual.1 - expected.1).abs() < 1e-5,
            "{actual:?} != {expected:?}"
        );
    }
}

#[test]
fn cumulative_integrate_shading_tracks_the_drawn_curve_and_zero_baseline() {
    let (fills, _) = cumulative_shading(ShadeCase::Zero);
    assert_eq!(fills.len(), 2);
    near_points(&fills[0], &[(0.0, 2.0), (0.0, 3.0), (1.0, 8.0), (1.0, 5.0)]);
    near_points(&fills[1], &[(1.0, 5.0), (1.0, 8.0), (2.0, 3.0), (2.0, 1.0)]);
}

#[test]
fn cumulative_integrate_shading_bends_the_endpoint_baseline_with_the_stack() {
    let (fills, lines) = cumulative_shading(ShadeCase::Endpoint);
    assert_eq!(fills.len(), 2);
    near_points(&fills[0], &[(0.0, 3.0), (0.0, 3.0), (1.0, 8.0), (1.0, 6.5)]);
    near_points(&fills[1], &[(1.0, 6.5), (1.0, 8.0), (2.0, 3.0), (2.0, 3.0)]);
    assert_eq!(lines.len(), 1);
    near_points(&lines[0], &[(0.0, 3.0), (1.0, 6.5), (2.0, 3.0)]);
}

#[test]
fn cumulative_integrate_shading_keeps_the_lift_at_its_original_masked_row_index() {
    let (fills, _) = cumulative_shading(ShadeCase::Masked);
    assert_eq!(fills.len(), 2);
    near_points(&fills[0], &[(0.0, 2.0), (0.0, 3.0), (2.0, 3.0), (2.0, 1.0)]);
    near_points(&fills[1], &[(2.0, 1.0), (2.0, 3.0), (3.0, 11.0), (3.0, 7.0)]);
}

#[test]
fn cumulative_integrate_shading_splits_a_crossing_at_the_interpolated_lift() {
    let (fills, _) = cumulative_shading(ShadeCase::Crossing);
    assert_eq!(fills.len(), 4);
    // The negative row stands on the negative pile, which is empty: it is drawn at -1 (graphing 13.15).
    near_points(&fills[0], &[(0.0, 2.0), (0.0, 3.0), (0.5, 1.0)]);
    near_points(&fills[1], &[(0.5, 1.0), (1.0, -1.0), (1.0, 0.0)]);
    near_points(&fills[2], &[(1.0, 0.0), (1.0, -1.0), (1.5, 0.5)]);
    near_points(&fills[3], &[(1.5, 0.5), (2.0, 2.0), (2.0, 1.0)]);
}

#[test]
fn gadgets_skip_filtered_and_masked_rows_and_the_reader_keeps_its_rows() {
    let mut h = start(vec![data_file("gadget-filters")]);
    let g = graph(&h).id;
    let plot = graph(&h).layers[0].plots[0].clone();
    let (book, _, _) = project(&h).locate(plot.y).unwrap();
    let book = book.id;
    let (all_x, all_y) = plot_xy(project(&h), g, 0, 0).unwrap();
    assert_eq!(gadget_xy(project(&h), g, 0, 0).unwrap(), (all_x.clone(), all_y.clone()), "nothing hidden");
    // Hide the first row with a filter on X and mask the last Y cell.
    let x = plot.x.expect("an X column");
    let x_name = project(&h).column(x).unwrap().short_name.clone();
    h.state_mut().doc.apply("Hide", |p| {
        p.set_row_filter(book, 0, &format!("col({x_name}) > {}", all_x[0])).unwrap();
        p.column_mut(plot.y).unwrap().mask.insert(all_y.len() - 1);
    });
    settle(&mut h);
    let (gx, gy) = gadget_xy(project(&h), g, 0, 0).unwrap();
    assert_eq!(gx, all_x[1..all_x.len() - 1]);
    assert_eq!(gy, all_y[1..all_y.len() - 1]);
    // The Data Reader's rows are the worksheet's.
    assert_eq!(plot_xy(project(&h), g, 0, 0).unwrap().0.len(), all_x.len());
    // The Statistics gadget over the whole X range counts the shown, unmasked points only.
    let stats = Integrator {
        kind: GadgetKind::Statistics,
        layer: 0,
        plot: 0,
        x0: all_x[0] - 1.0,
        x1: all_x[all_x.len() - 1] + 1.0,
        y0: 0.0,
        y1: 0.0,
        end_point_baseline: false,
        circle: false,
        absolute: false,
        snap: false,
        keep_graph: false,
        di: Default::default(),
        rise: Default::default(),
        hide_asymptotes: false,
    };
    assert_eq!(stats.stats(&gx, &gy).unwrap().n, all_x.len() - 2);
}

#[test]
fn a_gadget_leaves_out_the_rows_outside_the_y_data_range() {
    // T87: the gadgets measure the points the plot draws, so the rows outside Set As Begin / Set As End are not read.
    let mut h = start(vec![data_file("gadget-data-range")]);
    let id = graph(&h).id;
    let first = graph(&h).layers[0].plots[0].clone();
    let (x, y) = gadget_xy(project(&h), id, 0, 0).unwrap();
    assert_eq!(x.len(), 4, "the sample sheet has four rows");
    h.state_mut().doc.apply("Set As Begin and End", |p| {
        p.set_data_range_end(&[first.y], argos_core::data_range::RangeEnd::Begin, 1).unwrap();
        p.set_data_range_end(&[first.y], argos_core::data_range::RangeEnd::End, 2).unwrap();
    });
    let (x2, y2) = gadget_xy(project(&h), id, 0, 0).unwrap();
    assert_eq!(x2, x[1..=2]);
    assert_eq!(y2, y[1..=2]);
}

/// The area the Integrate gadget from `x0` to `x1` shows on the plot of `csv` after Set As Begin and End, and the area
/// its New Output writes into the workbook.
fn integrate_areas(tag: &str, csv: &str, range: (usize, usize), (x0, x1): (f64, f64)) -> (f64, f64) {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("range.csv");
    std::fs::write(&path, csv).unwrap();
    let mut h = start(vec![path]);
    let ctx = h.ctx.clone();
    let id = graph(&h).id;
    let y = graph(&h).layers[0].plots[0].y;
    let book = project(&h).locate(y).unwrap().0.id;
    h.state_mut().doc.apply("Set As Begin and End", |p| {
        p.set_data_range_end(&[y], argos_core::data_range::RangeEnd::Begin, range.0).unwrap();
        p.set_data_range_end(&[y], argos_core::data_range::RangeEnd::End, range.1).unwrap();
    });
    let gadget = Integrator {
        kind: GadgetKind::Integrate,
        layer: 0,
        plot: 0,
        x0,
        x1,
        y0: 0.0,
        y1: 0.0,
        end_point_baseline: false,
        circle: false,
        absolute: false,
        snap: false,
        keep_graph: false,
        di: Default::default(),
        rise: Default::default(),
        hide_asymptotes: false,
    };
    let (x, values) = gadget_xy(project(&h), id, 0, 0).unwrap();
    let screen = gadget.result(&x, &values).unwrap().area;
    let sheets = project(&h).workbook(book).unwrap().sheets.len();
    h.state_mut().graphs.get_mut(&id).unwrap().gadget = Some(gadget);
    h.state_mut().apply(Action::Gadget { graph: id, op: crate::gadget::GadgetOp::NewOutput }, &ctx);
    settle(&mut h);
    let book = project(&h).workbook(book).unwrap();
    assert_eq!(book.sheets.len(), sheets + 1, "New Output adds a sheet");
    let columns = &book.sheets[sheets].columns;
    let area = columns.iter().find(|c| c.long_name == "Area").expect("an Area column").numeric().unwrap()[0];
    let _ = std::fs::remove_dir_all(&dir);
    (screen, area)
}

#[test]
fn integrate_new_output_integrates_the_rows_the_gadget_measures() {
    // T87: the gadget measures the rows of the Y column's data range (rows 2 to 5: area 24); New Output
    // integrates the same rows, not the whole X interval (which would give 57).
    let csv = "X,Y\n1,100\n2,5\n3,7\n4,9\n5,11\n6,-50\n";
    let (screen, sheet) = integrate_areas("integrate-range", csv, (1, 4), (0.0, 7.0));
    assert!((screen - 24.0).abs() < 1e-9, "{screen}");
    assert!((sheet - screen).abs() < 1e-9, "sheet {sheet}, screen {screen}");
}

#[test]
fn integrate_new_output_finds_the_x_interval_inside_the_data_range_where_x_repeats() {
    // T87: X passes the interval twice and the data range holds the second pass only (rows 5 and 6: area 6).
    let csv = "X,Y\n1,100\n2,50\n3,70\n10,0\n1,5\n2,7\n3,9\n";
    let (screen, sheet) = integrate_areas("integrate-two-passes", csv, (4, 6), (0.5, 2.5));
    assert!((screen - 6.0).abs() < 1e-9, "{screen}");
    assert!((sheet - screen).abs() < 1e-9, "sheet {sheet}, screen {screen}");
}
