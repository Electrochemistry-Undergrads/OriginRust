use super::*;
use crate::column::{ColumnData, Designation};

fn project(columns: usize) -> (Project, Vec<ColumnId>) {
    let mut p = Project::new();
    let b = p.add_workbook("");
    let ids = (0..columns)
        .map(|k| {
            let values: Vec<f64> = (0..6).map(|i| (i * (k + 1)) as f64 + 0.5 * k as f64).collect();
            let d = if k == 0 { Designation::X } else { Designation::Y };
            p.add_column(b, 0, d, ColumnData::numeric(values)).unwrap()
        })
        .collect();
    (p, ids)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn a_square_matrix_has_a_layer_per_cell_with_column_c_on_x_and_row_r_on_y() {
    let (mut p, cols) = project(3);
    let g = p.plot_scatter_matrix(&cols, &ScatterMatrixOptions::default()).unwrap();
    let graph = p.graph(g).unwrap();
    assert_eq!(graph.layers.len(), 9);
    assert!(graph.page.width_pt > graph.page.height_pt, "Origin's usual landscape page");
    assert_eq!(graph.layers[1].default_symbol.color, crate::Color::rgb(0, 0, 255), "blue squares");
    assert_eq!(graph.layers[1].plots[0].symbol.color, crate::Color::rgb(0, 0, 255), "the points drawn are blue too");
    for r in 0..3 {
        for c in 0..3 {
            let layer = &graph.layers[r * 3 + c];
            assert!(layer.link.is_none());
            assert!(!layer.legend.visible);
            if r == c {
                assert!(layer.plots.is_empty(), "no plot on the diagonal by default");
                assert_eq!(layer.labels.len(), 1);
                assert_eq!(layer.labels[0].text, p.column(cols[r]).unwrap().display_name());
            } else {
                let plot = &layer.plots[0];
                assert_eq!((plot.kind, plot.x, plot.y), (PlotKind::Scatter, Some(cols[c]), cols[r]));
                assert!(layer.labels.is_empty());
            }
            // Origin's "All" (measured): tick labels on every outer side except in the diagonal cells, the
            // top row and the right column on those sides; names as titles along the bottom and the left.
            let off = r != c;
            assert_eq!(layer.x_axis.show_tick_labels, off && (r == 0 || r == 2), "X labels of cell ({r}, {c})");
            assert_eq!(layer.y_axis.show_tick_labels, off && (c == 0 || c == 2), "Y labels of cell ({r}, {c})");
            assert_eq!(layer.x_axis.side == AxisSide::Opposite, r == 0);
            assert_eq!(layer.y_axis.side == AxisSide::Opposite, c == 2);
            assert_eq!((layer.x_axis.show_title, layer.y_axis.show_title), (r == 2, c == 0));
            let name = |k: usize| p.column(cols[k]).unwrap().display_name().to_string();
            assert_eq!(layer.x_axis.title, Some(name(c)));
            assert_eq!(layer.y_axis.title, Some(name(r)));
        }
    }
    // Gap 0: the cells touch, row by row from the top left, inside the margins.
    let (f0, f1, f3) = (graph.layers[0].frame, graph.layers[1].frame, graph.layers[3].frame);
    assert!(close(f0.left, 0.08) && close(f0.top, 0.05) && close(f0.width, 0.29));
    assert!(close(f0.left + f0.width, f1.left) && close(f0.top, f1.top));
    assert!(close(f0.top + f0.height, f3.top) && close(f0.left, f3.left));
    let last = graph.layers[8].frame;
    assert!(close(last.left + last.width, 0.95) && close(last.top + last.height, 0.92));
}

#[test]
fn every_cell_of_a_grid_column_or_row_has_its_variables_limits_and_step() {
    let (mut p, cols) = project(3);
    let g = p.plot_scatter_matrix(&cols, &ScatterMatrixOptions::default()).unwrap();
    let graph = p.graph(g).unwrap();
    let margin = graph.layers[0].x_axis.rescale_margin_pct;
    for (k, &col) in cols.iter().enumerate() {
        let (lo, hi, step) = variable_range(p.numeric(col).unwrap(), margin).unwrap();
        for i in 0..3 {
            let x = &graph.layers[i * 3 + k].x_axis;
            assert_eq!((x.min, x.max, x.major_step), (Some(lo), Some(hi), Some(step)), "X of cell ({i}, {k})");
            let y = &graph.layers[k * 3 + i].y_axis;
            assert_eq!((y.min, y.max, y.major_step), (Some(lo), Some(hi), Some(step)), "Y of cell ({k}, {i})");
        }
    }
}

#[test]
fn a_variables_step_is_a_quarter_of_its_range_to_two_digits() {
    // Origin's steps (measured): ranges 5.25, 21 and 1.61 give 1.3, 5.3 and 0.4.
    assert!(close(two_digit_step(5.25 / STEPS), 1.3) && close(two_digit_step(21.0 / STEPS), 5.3));
    assert!(close(two_digit_step(1.61 / STEPS), 0.4));
    let values: Vec<f64> = (0..40).map(|i| f64::from(i) * 0.5).collect();
    let (lo, hi, _) = crate::autorange::linear_range(0.0, 19.5, 8.0);
    let (from, to, step) = variable_range(&values, 8.0).unwrap();
    assert_eq!((from, to), (lo, hi));
    assert!(close(step, two_digit_step((hi - lo) / 4.0)));
    assert_eq!(variable_range(&[3.0, 3.0], 8.0), Some((2.0, 4.0, 0.5)));
    assert_eq!(variable_range(&[f64::NAN], 8.0), None);
}

#[test]
fn triangular_matrices_leave_out_the_other_half_and_label_their_outer_cells() {
    let (mut p, cols) = project(3);
    let lower = ScatterMatrixOptions { display: MatrixDisplay::Lower, ..Default::default() };
    let g = p.plot_scatter_matrix(&cols, &lower).unwrap();
    let graph = p.graph(g).unwrap();
    assert_eq!(graph.layers.len(), 6);
    // (0,0) (1,0) (1,1) (2,0) (2,1) (2,2): the bottom row labels X, the left column Y.
    let xs: Vec<bool> = graph.layers.iter().map(|l| l.x_axis.show_tick_labels).collect();
    let ys: Vec<bool> = graph.layers.iter().map(|l| l.y_axis.show_tick_labels).collect();
    assert_eq!(xs, [false, false, false, true, true, true]);
    assert_eq!(ys, [true, true, false, true, false, false]);
    assert_eq!(graph.layers[3].plots[0].x, Some(cols[0]));
    assert_eq!(graph.layers[3].plots[0].y, cols[2]);

    let upper = ScatterMatrixOptions { display: MatrixDisplay::Upper, ..Default::default() };
    let g = p.plot_scatter_matrix(&cols, &upper).unwrap();
    let graph = p.graph(g).unwrap();
    assert_eq!(graph.layers.len(), 6);
    // (0,0) (0,1) (0,2) (1,1) (1,2) (2,2): the top row labels X and the right column Y, on those sides.
    let xs: Vec<bool> = graph.layers.iter().map(|l| l.x_axis.show_tick_labels).collect();
    let ys: Vec<bool> = graph.layers.iter().map(|l| l.y_axis.show_tick_labels).collect();
    assert_eq!(xs, [true, true, true, false, false, false]);
    assert_eq!(ys, [false, false, true, false, true, true]);
    assert!(graph.layers.iter().all(|l| l.x_axis.side == AxisSide::Opposite && l.y_axis.side == AxisSide::Opposite));
    assert_eq!(graph.layers[1].plots[0].x, Some(cols[1]));
    assert_eq!(graph.layers[1].plots[0].y, cols[0]);
    assert!(close(graph.layers[5].frame.left, graph.layers[2].frame.left));
}

#[test]
fn histograms_on_the_diagonal_and_gaps_between_cells() {
    let (mut p, cols) = project(2);
    let o =
        ScatterMatrixOptions { diagonal: MatrixDiagonal::Histogram, names: false, gap_pct: 2.0, ..Default::default() };
    let g = p.plot_scatter_matrix(&cols, &o).unwrap();
    let graph = p.graph(g).unwrap();
    for k in [0, 3] {
        let d = &graph.layers[k];
        assert_eq!(d.plots[0].kind, PlotKind::Histogram);
        assert!(d.labels.is_empty());
        assert!(!d.y_axis.show_tick_labels, "the counts get no tick labels");
        assert_eq!(d.y_axis.min, Some(0.0));
        assert!(d.x_axis.min.is_some());
        assert_eq!((d.y_axis.max, d.y_axis.major_step), (None, None), "the counts keep an automatic scale");
    }
    assert_eq!(graph.layers[0].plots[0].y, cols[0]);
    assert_eq!(graph.layers[3].plots[0].y, cols[1]);
    let (f0, f1) = (graph.layers[0].frame, graph.layers[1].frame);
    assert!(close(f1.left - (f0.left + f0.width), 0.02));
}

#[test]
fn wrong_selections_are_refused() {
    let (mut p, cols) = project(9);
    let o = ScatterMatrixOptions::default();
    assert!(matches!(p.plot_scatter_matrix(&cols[..1], &o), Err(ProjectError::ScatterMatrixColumns(1))));
    assert!(matches!(p.plot_scatter_matrix(&cols, &o), Err(ProjectError::ScatterMatrixColumns(9))));
    let wide = ScatterMatrixOptions { gap_pct: 11.0, ..o };
    assert!(matches!(p.plot_scatter_matrix(&cols[..2], &wide), Err(ProjectError::ScatterMatrixGap)));
    let b = p.add_workbook("");
    let text = p.add_column(b, 0, Designation::Y, ColumnData::text(vec!["a".into(), "b".into()])).unwrap();
    assert!(matches!(p.plot_scatter_matrix(&[cols[0], text], &o), Err(ProjectError::ScatterMatrixText(_))));
    let graphs = p.graphs().count();
    assert_eq!(graphs, 0, "nothing is made from a wrong selection");
}

#[test]
fn the_template_route_makes_the_default_matrix() {
    let (mut p, cols) = project(4);
    let g = p.plot_columns(Template::ScatterMatrix, &cols).unwrap();
    let graph = p.graph(g).unwrap();
    assert_eq!(graph.layers.len(), 16);
    // Smaller marks and tick labels for more variables.
    assert_eq!(graph.layers[1].plots[0].symbol.size_pt, 9.0, "Origin's size 9 symbols");
    assert!(graph.layers[12].x_axis.tick_font.size_pt <= 18.0);
    let mut fit = Frame { left: 0.0, top: 0.0, width: 0.0, height: 0.0 };
    for l in &graph.layers {
        fit.width = fit.width.max(l.frame.left + l.frame.width);
    }
    assert!(fit.width <= 1.0);
}

#[test]
fn with_no_selection_every_numeric_y_column_is_a_variable_whatever_its_unit() {
    let mut p = Project::new();
    let b = p.add_workbook("");
    p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
    let a = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 3.0])).unwrap();
    let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![2.0, 5.0])).unwrap();
    p.column_mut(a).unwrap().units = "V".into();
    p.column_mut(c).unwrap().units = "mA".into();
    assert_eq!(p.default_plot_columns(b, 0, Template::ScatterMatrix), vec![a, c]);
}

#[test]
fn an_upper_matrix_mirrors_the_margins_and_names_fit_their_cells() {
    let (mut p, cols) = project(8);
    let upper = ScatterMatrixOptions { display: MatrixDisplay::Upper, ..Default::default() };
    let g = p.plot_scatter_matrix(&cols, &upper).unwrap();
    let graph = p.graph(g).unwrap();
    // The first cell is (0, 0) at the top left, the last (7, 7) at the bottom right.
    let (first, last) = (graph.layers[0].frame, graph.layers.last().unwrap().frame);
    assert!(close(first.left, 0.05) && close(first.top, 0.08));
    assert!(close(last.left + last.width, 0.92) && close(last.top + last.height, 0.95));
    assert_eq!(margins(MatrixDisplay::Lower), (8.0, 5.0, 5.0, 8.0));
    // Eight variables: 9 pt tick labels; a name is 1.25 times that unless it must shrink to fit its cell.
    let page_w = graph.page.width_pt;
    let d = &graph.layers[0];
    assert!(close(d.x_axis.tick_font.size_pt, 9.0));
    let label = name_label(d, "a rather long column name here", page_w, MatrixDiagonal::None);
    let cell_w = d.frame.width * page_w;
    assert!(label.font.size_pt < 1.25 * 9.0);
    assert!(close(30.0 * 0.55 * label.font.size_pt, 0.8 * cell_w));
    assert!(close(label.x, 0.1));
    let short = name_label(d, "A", page_w, MatrixDiagonal::None);
    assert!(close(short.font.size_pt, 1.25 * 9.0));
}

#[test]
fn linear_fit_puts_a_line_with_r_in_every_off_diagonal_cell_and_none_on_the_diagonal() {
    use crate::graph::TrendKind;
    let (mut p, cols) = project(3);
    let options = ScatterMatrixOptions { linear_fit: true, pearson_r: true, ..Default::default() };
    let g = p.plot_scatter_matrix(&cols, &options).unwrap();
    let graph = p.graph(g).unwrap();
    for r in 0..3 {
        for c in 0..3 {
            let layer = &graph.layers[r * 3 + c];
            let lines: Vec<_> = layer.plots.iter().flat_map(|pl| pl.decor.trendlines.iter()).collect();
            if r == c {
                assert!(lines.is_empty(), "diagonal cell {r},{c} has a line");
                continue;
            }
            assert_eq!(lines.len(), 1, "cell {r},{c}");
            let t = lines[0];
            assert_eq!(t.kind, TrendKind::Linear);
            assert!(t.show_r && !t.show_adj_r2, "only Pearson's r is switched on");
            assert!(!t.show_equation && !t.show_r2, "the cell writes no equation and no R-square");
            assert_eq!(layer.legend.font.size_pt, layer.x_axis.tick_font.size_pt, "the label follows the tick labels");
        }
    }
}

#[test]
fn the_adjusted_r_square_switch_is_carried_on_its_own() {
    let (mut p, cols) = project(3);
    let options = ScatterMatrixOptions { linear_fit: true, adj_r2: true, ..Default::default() };
    let g = p.plot_scatter_matrix(&cols, &options).unwrap();
    let t = &p.graph(g).unwrap().layers[1].plots[0].decor.trendlines[0];
    assert!(t.show_adj_r2 && !t.show_r);
}

#[test]
fn the_default_matrix_has_no_fit_line_and_the_r_switches_need_the_fit() {
    let (mut p, cols) = project(3);
    let g = p.plot_scatter_matrix(&cols, &ScatterMatrixOptions::default()).unwrap();
    let graph = p.graph(g).unwrap();
    assert!(graph.layers.iter().all(|l| l.plots.iter().all(|pl| pl.decor.trendlines.is_empty())));
    let o = ScatterMatrixOptions::default();
    assert!(!o.linear_fit && !o.pearson_r && !o.adj_r2);
}

#[test]
fn fitted_labels_make_room_above_the_data_in_their_row_and_leave_the_x_limits_alone() {
    let (mut p, cols) = project(3);
    let plain = p.plot_scatter_matrix(&cols, &ScatterMatrixOptions::default()).unwrap();
    let options = ScatterMatrixOptions { linear_fit: true, pearson_r: true, adj_r2: true, ..Default::default() };
    let fitted = p.plot_scatter_matrix(&cols, &options).unwrap();
    let (a, b) = (p.graph(plain).unwrap(), p.graph(fitted).unwrap());
    // Cell (0, 1) is in the top row: its Y range is the row's, and the label's two lines sit at its top.
    let (Some(lo), Some(hi0)) = (a.layers[1].y_axis.min, a.layers[1].y_axis.max) else { panic!("no Y range") };
    let hi1 = b.layers[1].y_axis.max.expect("a Y range");
    assert_eq!(b.layers[1].y_axis.min, Some(lo));
    assert!(hi1 > hi0 && hi1 - lo < 2.0 * (hi0 - lo), "the top of the range grows: {hi0} to {hi1}");
    // The row's other cells share the range, so they stay level.
    assert_eq!(b.layers[2].y_axis.max, Some(hi1));
    // The X limits are the variable's, as before.
    assert_eq!(b.layers[1].x_axis.max, a.layers[1].x_axis.max);
    // The label font is smaller than or equal to the tick font, so two lines fit a cell.
    assert!(b.layers[1].legend.font.size_pt <= a.layers[1].x_axis.tick_font.size_pt);
}

#[test]
fn the_tick_step_follows_the_range_that_the_fit_labels_extend_also_when_fitted_again() {
    let (mut p, cols) = project(3);
    let plain = p.plot_scatter_matrix(&cols, &ScatterMatrixOptions::default()).unwrap();
    // Low cells: the labels take about half of their height, so the range about doubles.
    let options = ScatterMatrixOptions {
        linear_fit: true,
        pearson_r: true,
        adj_r2: true,
        page_width_pt: Some(360.0),
        page_height_pt: Some(288.0),
        ..Default::default()
    };
    let fitted = p.plot_scatter_matrix(&cols, &options).unwrap();
    let x_axes = |p: &Project, g| -> Vec<_> {
        p.graph(g).unwrap().layers.iter().map(|l| (l.x_axis.min, l.x_axis.max, l.x_axis.major_step)).collect()
    };
    let y_axes = |p: &Project, g| -> Vec<(f64, f64, f64)> {
        let layers = &p.graph(g).unwrap().layers;
        layers.iter().map(|l| (l.y_axis.min.unwrap(), l.y_axis.max.unwrap(), l.y_axis.major_step.unwrap())).collect()
    };
    let before = y_axes(&p, plain);
    let check = |p: &Project, what: &str| {
        let after = y_axes(p, fitted);
        for (k, (&(lo, hi, step), &(_, _, old_step))) in after.iter().zip(&before).enumerate() {
            let quarter = (hi - lo) / 4.0;
            assert!(
                (step - quarter).abs() <= 0.05 * quarter,
                "{what}, cell {k}: step {step} of the range {lo} to {hi}"
            );
            assert!(step > 1.2 * old_step, "{what}, cell {k}: step {step}, {old_step} without the labels");
            assert_eq!((lo, hi, step), after[k / 3 * 3], "{what}, cell {k}: the row shares its Y axis");
        }
        assert_eq!(x_axes(p, fitted), x_axes(p, plain), "{what}: the X axes stay the variables'");
        after
    };
    let first = check(&p, "as made");
    // Again with the same cells: nothing changes; with lower cells the step follows, and back again.
    let graph = p.graph(fitted).unwrap();
    let cells = frames_in_points(&graph.layers, graph.page.width_pt, graph.page.height_pt);
    p.fit_scatter_matrix_labels(fitted, &cells);
    assert_eq!(check(&p, "fitted again"), first);
    let low: Vec<_> = cells.iter().map(|&(w, h)| (w, 0.6 * h)).collect();
    p.fit_scatter_matrix_labels(fitted, &low);
    assert_ne!(check(&p, "lower cells"), first);
    p.fit_scatter_matrix_labels(fitted, &cells);
    assert_eq!(check(&p, "fitted back"), first);
}

/// Two columns with the values of the reference example of `argos_calc::ellipse` (x = 1..8, y = 2 1 4 3 6 5 8 7).
fn example_pair() -> (Project, Vec<ColumnId>) {
    let mut p = Project::new();
    let b = p.add_workbook("");
    let x: Vec<f64> = (1..=8).map(f64::from).collect();
    let y = vec![2.0, 1.0, 4.0, 3.0, 6.0, 5.0, 8.0, 7.0];
    let cx = p.add_column(b, 0, Designation::X, ColumnData::numeric(x)).unwrap();
    let cy = p.add_column(b, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
    (p, vec![cx, cy])
}

#[test]
fn the_ellipse_is_off_by_default_and_on_every_off_diagonal_cell_when_asked() {
    let (mut p, cols) = project(3);
    let plain = p.plot_scatter_matrix(&cols, &ScatterMatrixOptions::default()).unwrap();
    assert!(p.graph(plain).unwrap().layers.iter().flat_map(|l| &l.plots).all(|pl| pl.decor.ellipse.is_none()));
    let options = ScatterMatrixOptions { ellipse: Some(95.0), ..Default::default() };
    let g = p.plot_scatter_matrix(&cols, &options).unwrap();
    let graph = p.graph(g).unwrap();
    for r in 0..3 {
        for c in 0..3 {
            let layer = &graph.layers[r * 3 + c];
            match layer.plots.first() {
                Some(plot) if r != c => {
                    let line = plot.decor.ellipse.expect("an ellipse in every off-diagonal cell");
                    assert!((line.level - 0.95).abs() < 1e-12, "the level is a fraction");
                    assert_eq!(line.color, crate::Color::rgb(0, 0, 0));
                }
                None if r == c => {}
                _ => panic!("cell ({r},{c}): {:?}", layer.plots.first().map(|pl| pl.decor.ellipse)),
            }
        }
    }
}

#[test]
fn the_ranges_take_in_the_ellipses_with_and_without_the_fit_labels() {
    for (linear_fit, pearson_r) in [(false, false), (true, true)] {
        let (mut p, cols) = example_pair();
        let options = ScatterMatrixOptions { ellipse: Some(95.0), linear_fit, pearson_r, ..Default::default() };
        let g = p.plot_scatter_matrix(&cols, &options).unwrap();
        let graph = p.graph(g).unwrap();
        // The outline reaches 4.5 +- 9.00035 on both variables (half widths c s_x and c s_y).
        for layer in graph.layers.iter().filter(|l| !l.plots.is_empty()) {
            let (xlo, xhi) = (layer.x_axis.min.unwrap(), layer.x_axis.max.unwrap());
            let (ylo, yhi) = (layer.y_axis.min.unwrap(), layer.y_axis.max.unwrap());
            assert!(xlo <= -4.5004 && xhi >= 13.5004, "fit {linear_fit}: X {xlo} to {xhi}");
            assert!(ylo <= -4.5004 && yhi >= 13.5004, "fit {linear_fit}: Y {ylo} to {yhi}");
        }
    }
    let (mut p, cols) = example_pair();
    let g = p.plot_scatter_matrix(&cols, &ScatterMatrixOptions::default()).unwrap();
    let layer = &p.graph(g).unwrap().layers[1];
    assert!(layer.x_axis.max.unwrap() < 10.0, "without the ellipse the range ends near the data");
}

#[test]
fn the_ellipse_level_must_be_above_0_and_below_100_percent() {
    let (mut p, cols) = example_pair();
    for bad in [0.0, 100.0, -5.0, 120.0, f64::NAN] {
        let o = ScatterMatrixOptions { ellipse: Some(bad), ..Default::default() };
        assert!(matches!(p.plot_scatter_matrix(&cols, &o), Err(ProjectError::ScatterMatrixEllipse)), "{bad}");
    }
    let ok = ScatterMatrixOptions { ellipse: Some(90.0), ..Default::default() };
    assert!(p.plot_scatter_matrix(&cols, &ok).is_ok());
}

/// X = 1, 2, ..., 20 with Y half above and half below X in turn, in one sheet.
fn twenty_pairs() -> (Project, WindowId, ColumnId, ColumnId) {
    let mut p = Project::new();
    let b = p.add_workbook("");
    let x: Vec<f64> = (1..=20).map(f64::from).collect();
    let y: Vec<f64> = x.iter().enumerate().map(|(i, v)| v + if i % 2 == 0 { 0.5 } else { -0.5 }).collect();
    let cx = p.add_column(b, 0, Designation::X, ColumnData::numeric(x)).unwrap();
    let cy = p.add_column(b, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
    (p, b, cx, cy)
}

/// Plots the matrix of [`twenty_pairs`] and checks that the axes take in the outline of its first three pairs.
fn axes_hold_the_ellipse_of_three_pairs(p: &mut Project, cx: ColumnId, cy: ColumnId, options: &ScatterMatrixOptions) {
    let g = p.plot_scatter_matrix(&[cx, cy], options).unwrap();
    let c = (8.0 / 3.0 * (0.05f64.powi(-2) - 1.0)).sqrt();
    // The reach (low, high) of three values: the mean +- c times the sample standard deviation.
    let reach = |v: [f64; 3]| {
        let m = v.iter().sum::<f64>() / 3.0;
        let sd = (v.iter().map(|a| (a - m).powi(2)).sum::<f64>() / 2.0).sqrt();
        (m - c * sd, m + c * sd)
    };
    let (x_lo, x_hi) = reach([1.0, 2.0, 3.0]);
    let (y_lo, y_hi) = reach([1.5, 1.5, 3.5]);
    let graph = p.graph(g).unwrap();
    let mut cells = 0;
    for layer in graph.layers.iter().filter(|l| !l.plots.is_empty()) {
        cells += 1;
        // The layer's X is its plot's X column: column A (X) or column B (Y).
        let (want_x, want_y) =
            if layer.plots[0].x == Some(cx) { ((x_lo, x_hi), (y_lo, y_hi)) } else { ((y_lo, y_hi), (x_lo, x_hi)) };
        let (xmin, xmax) = (layer.x_axis.min.unwrap(), layer.x_axis.max.unwrap());
        let (ymin, ymax) = (layer.y_axis.min.unwrap(), layer.y_axis.max.unwrap());
        assert!(xmin <= want_x.0 && xmax >= want_x.1, "X {xmin} to {xmax}, outline {want_x:?}");
        assert!(ymin <= want_y.0 && ymax >= want_y.1, "Y {ymin} to {ymax}, outline {want_y:?}");
    }
    assert_eq!(cells, 2);
}

/// The outlines of a filtered sheet are drawn from the rows the filter shows, so the axes must take in their reach
/// (not the reach of all 20 rows, which would cut them). The filter keeps the first three rows: X = 1, 2, 3 and
/// Y = 1.5, 1.5, 3.5. With three pairs and 95 % the boundary is c = sqrt(8/3 (0.05^-2 - 1)) = 32.62 standard
/// deviations from the mean (the sample deviations are 1 and 1.155), so X reaches 2 +- 32.6 and Y 2.17 +- 37.7.
#[test]
fn the_axes_of_a_filtered_matrix_take_in_the_ellipses_of_the_rows_shown() {
    let (mut p, b, cx, cy) = twenty_pairs();
    p.set_row_filter(b, 0, "col(A) <= 3").unwrap();
    let options = ScatterMatrixOptions { ellipse: Some(95.0), ..Default::default() };
    axes_hold_the_ellipse_of_three_pairs(&mut p, cx, cy, &options);
}

/// The same with Set As End at row 3 on both columns in place of the filter: a plot draws the rows of its Y column's
/// data range only, and so does its ellipse. With the fit labels the upper Y limits are set a second time.
#[test]
fn the_axes_of_a_matrix_with_a_data_range_take_in_the_ellipses_of_that_range() {
    for linear_fit in [false, true] {
        let (mut p, _, cx, cy) = twenty_pairs();
        for id in [cx, cy] {
            p.column_mut(id).unwrap().data_range = Some(crate::data_range::DataRange { begin: 0, end: Some(2) });
        }
        let options =
            ScatterMatrixOptions { ellipse: Some(95.0), linear_fit, pearson_r: linear_fit, ..Default::default() };
        axes_hold_the_ellipse_of_three_pairs(&mut p, cx, cy, &options);
    }
}
