//! Plot > Statistics > Scatter Matrix (T114, graphing spec "Scatter matrix").

use super::*;
use argos_core::graph::PlotKind;
use argos_core::scatter_matrix::{MatrixDiagonal, MatrixDisplay};
use argos_core::template::Template;

#[test]
fn the_scatter_matrix_asks_for_its_options_then_makes_one_graph_in_one_undo_step() {
    let mut h = start(vec![data_file("scatter-matrix")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let ctx = h.ctx.clone();
    let cols: Vec<_> = project(&h).workbook(book).unwrap().sheet().columns.iter().map(|c| c.id).collect();
    let graphs = project(&h).graphs().count();
    // The X column counts as a variable too, as in Origin.
    h.state_mut().apply(Action::PlotColumns { book, columns: cols.clone(), template: Template::ScatterMatrix }, &ctx);
    settle(&mut h);
    assert!(h.query_by_label_contains("Matrix Display").is_some());
    assert_eq!(project(&h).graphs().count(), graphs, "nothing is made before OK");
    let d = h.state_mut().scatter_matrix.as_mut().unwrap();
    assert_eq!(d.columns, cols);
    d.options.display = MatrixDisplay::Lower;
    d.options.diagonal = MatrixDiagonal::Histogram;
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().scatter_matrix.is_none());
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    let g = project(&h).graphs().last().unwrap();
    assert_eq!(g.layers.len(), 6);
    assert_eq!(g.layers[0].plots[0].kind, PlotKind::Histogram);
    assert_eq!(g.layers[1].plots[0].x, Some(cols[0]));
    assert_eq!(g.layers[1].plots[0].y, cols[1]);
    // One undo step removes the graph.
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graphs);
}

#[test]
fn the_scatter_matrix_refuses_a_single_column_and_cancel_makes_nothing() {
    let mut h = start(vec![data_file("scatter-matrix-one")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let ctx = h.ctx.clone();
    let cols: Vec<_> = project(&h).workbook(book).unwrap().sheet().columns.iter().map(|c| c.id).collect();
    let graphs = project(&h).graphs().count();
    h.state_mut().apply(Action::PlotColumns { book, columns: vec![cols[1]], template: Template::ScatterMatrix }, &ctx);
    settle(&mut h);
    assert!(h.state().scatter_matrix.is_none());
    h.state_mut()
        .apply(Action::PlotColumns { book, columns: cols[1..].to_vec(), template: Template::ScatterMatrix }, &ctx);
    settle(&mut h);
    assert!(h.state().scatter_matrix.is_some());
    h.get_by_label("Cancel").click();
    settle(&mut h);
    assert!(h.state().scatter_matrix.is_none());
    assert_eq!(project(&h).graphs().count(), graphs);
}

#[test]
fn the_scatter_matrix_refuses_a_selection_with_a_text_column() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-scatter-matrix-text-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sample.csv");
    std::fs::write(&path, "t,up,name\n1,2.5,a\n2,4.5,b\n3,6.5,c\n").unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let ctx = h.ctx.clone();
    let cols: Vec<_> = project(&h).workbook(book).unwrap().sheet().columns.iter().map(|c| c.id).collect();
    assert!(!project(&h).column(cols[2]).unwrap().data.is_numeric());
    h.state_mut().apply(Action::PlotColumns { book, columns: cols, template: Template::ScatterMatrix }, &ctx);
    settle(&mut h);
    assert!(h.state().scatter_matrix.is_none(), "no options window for a selection with text");
}

#[test]
fn linear_fit_with_r_draws_a_line_in_each_off_diagonal_cell_and_one_undo_removes_the_graph() {
    let mut h = start(vec![data_file("scatter-matrix")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let ctx = h.ctx.clone();
    let cols: Vec<_> = project(&h).workbook(book).unwrap().sheet().columns.iter().map(|c| c.id).collect();
    let graphs = project(&h).graphs().count();
    h.state_mut().apply(Action::PlotColumns { book, columns: cols.clone(), template: Template::ScatterMatrix }, &ctx);
    settle(&mut h);
    assert!(h.query_by_label_contains("Adj. R-Square").is_some(), "the dialog has the new switches");
    // The switches are ticked as a user does: Pearson's r is enabled only once Linear Fit is on.
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Linear Fit").click();
    settle(&mut h);
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Pearson's r").click();
    settle(&mut h);
    let options = h.state().scatter_matrix.as_ref().unwrap().options;
    assert!(options.linear_fit && options.pearson_r && !options.adj_r2);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    let n = cols.len();
    let g = project(&h).graphs().last().unwrap();
    let with_line = g.layers.iter().filter(|l| l.plots.iter().any(|p| !p.decor.trendlines.is_empty())).count();
    assert_eq!(with_line, n * n - n, "one line in every off-diagonal cell");
    let lines = g.layers.iter().flat_map(|l| l.plots.iter()).flat_map(|p| p.decor.trendlines.iter());
    assert!(lines.clone().all(|t| t.show_r && !t.show_adj_r2), "the lines write Pearson's r as ticked");
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graphs);
}

#[test]
fn the_fit_labels_of_a_matrix_with_long_tick_labels_fit_its_cells_as_drawn() {
    // Six variables with values around 1234567: the tick labels need so much room that the left column's cells
    // are drawn narrower than they are stored, and the label font is limited by the cell's width.
    let path = data_file("scatter-matrix-long");
    let mut text = "a,b,c,d,e,f\n".to_string();
    for i in 0..30 {
        let row: Vec<String> = (1..=6).map(|k| (1_234_567 + i * k + (i * 7) % 5).to_string()).collect();
        text += &(row.join(",") + "\n");
    }
    std::fs::write(&path, text).unwrap();
    let mut h = start(vec![path]);
    let book = h.state().books.keys().next().copied().unwrap();
    let ctx = h.ctx.clone();
    let cols: Vec<_> = project(&h).workbook(book).unwrap().sheet().columns.iter().map(|c| c.id).collect();
    assert_eq!(cols.len(), 6);
    h.state_mut().apply(Action::PlotColumns { book, columns: cols, template: Template::ScatterMatrix }, &ctx);
    settle(&mut h);
    let d = h.state_mut().scatter_matrix.as_mut().unwrap();
    (d.options.linear_fit, d.options.pearson_r, d.options.adj_r2) = (true, true, true);
    h.get_by_label("OK").click();
    settle(&mut h);
    let g = project(&h).graphs().last().unwrap();
    assert_eq!(g.layers.len(), 36);
    let drawn = argos_plot::layout_geometry(project(&h), g.id).unwrap();
    // The left column off the diagonal.
    for k in (6..36).step_by(6) {
        let (l, width) = (&g.layers[k], drawn[k].frame.w);
        let stored = l.frame.width * g.page.width_pt;
        assert!(width < stored - 1.0, "cell {k} is drawn narrower than stored: {width} and {stored} pt");
        let size = l.legend.font.size_pt;
        assert!(22.0 * 0.6 * size <= width - 12.0 + 1e-6, "cell {k}: font {size} pt in {width} pt");
    }
}

#[test]
fn the_confidence_ellipse_is_a_tick_with_a_level_and_one_undo_step() {
    // T114: ticked, the dialog's level (95 % by default) draws an ellipse in every off-diagonal cell.
    let mut h = start(vec![data_file("scatter-matrix")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let ctx = h.ctx.clone();
    let cols: Vec<_> = project(&h).workbook(book).unwrap().sheet().columns.iter().map(|c| c.id).collect();
    let graphs = project(&h).graphs().count();
    h.state_mut().apply(Action::PlotColumns { book, columns: cols.clone(), template: Template::ScatterMatrix }, &ctx);
    settle(&mut h);
    assert!(h.query_by_label_contains("Confidence Level (%)").is_some(), "the level is in the dialog");
    assert_eq!(h.state().scatter_matrix.as_ref().unwrap().options.ellipse, None, "off by default");
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Confidence Ellipse").click();
    settle(&mut h);
    assert_eq!(h.state().scatter_matrix.as_ref().unwrap().options.ellipse, Some(95.0));
    h.get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    let n = cols.len();
    let g = project(&h).graphs().last().unwrap();
    let with_ellipse = g.layers.iter().filter(|l| l.plots.iter().any(|p| p.decor.ellipse.is_some())).count();
    assert_eq!(with_ellipse, n * n - n, "one ellipse in every off-diagonal cell");
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graphs, "one undo removes the graph");
}
