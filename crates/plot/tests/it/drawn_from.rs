//! T827: a graph kept by [`DrawnFrom`] is the graph as it would be drawn now. A long random series of edits of
//! all kinds runs on a varied project; each graph's kept picture is drawn again only when
//! [`DrawnFrom::still`] says no, and after every edit it must equal a fresh one, pixel for pixel.

use argos_core::graph::{Font, TextLabel};
use argos_core::rowfilter::RowFilter;
use argos_core::template::{FieldTemplate, Template};
use argos_core::{ColumnData, ColumnId, Designation, Document, DrawnFrom, Project, Window, WindowId};

fn raster(project: &Project, graph: WindowId) -> Option<Vec<u8>> {
    let scene = argos_plot::graph_screen_scene(project, graph).ok()?;
    Some(argos_plot::render_scene_raster(&scene, 0.5).ok()?.rgba)
}

fn book(p: &mut Project, name: &str, columns: usize) -> (WindowId, Vec<ColumnId>) {
    let id = p.add_workbook("");
    p.rename_window(id, name).unwrap();
    let ids = (0..columns)
        .map(|c| {
            let d = if c == 0 { Designation::X } else { Designation::Y };
            let values = (0..6).map(|r| (r + 1) as f64 * (c + 1) as f64 + (r % 3) as f64).collect();
            p.add_column(id, 0, d, ColumnData::numeric(values)).unwrap()
        })
        .collect();
    (id, ids)
}

/// Graphs of several kinds: error bars, size and colour columns, a label that reads a third book, a Master page
/// and a heat map of a matrix, beside a book that nothing uses.
fn project() -> Project {
    let mut p = Project::new();
    let (_, a) = book(&mut p, "A", 4);
    let (_, b) = book(&mut p, "B", 5);
    book(&mut p, "Cells", 2);
    book(&mut p, "Unused", 3);

    // Masked points, so that the project's mask switches show.
    p.column_mut(a[1]).unwrap().mask.insert(2);
    p.column_mut(b[1]).unwrap().mask.insert(1);

    let line = p.plot_columns(Template::Line, &[a[1], a[2]]).unwrap();
    p.graph_mut(line).unwrap().layers[0].plots[0].y_error = Some(a[3]);
    let label = TextLabel::new("E = %([Cells]Sheet1,2,2)", 0.3, 0.2, Font::new("Arial", 14.0));
    p.graph_mut(line).unwrap().layers[0].labels = vec![label];

    let scatter = p.plot_columns(Template::Scatter, &[b[1]]).unwrap();
    let plot = &mut p.graph_mut(scatter).unwrap().layers[0].plots[0];
    plot.size_from = Some(b[2]);
    plot.color_from = Some(b[3]);
    p.graph_mut(scatter).unwrap().page.style.use_master_items = true;

    let master = p.add_graph(Template::Line);
    p.rename_window(master, "Master").unwrap();
    let note = TextLabel::new("page of %([Cells]Sheet1,1,1)", 0.6, 0.05, Font::new("Arial", 12.0));
    p.graph_mut(master).unwrap().layers[0].labels = vec![note];

    let m = p.add_matrix_book("");
    p.matrix_sheet_mut(m, 0).unwrap().set_values("i + j").unwrap();
    p.plot_matrix(FieldTemplate::HeatMap, m, 0).unwrap();
    p
}

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (self.0 >> 33) as usize % n.max(1)
    }
}

/// One random edit; `step` makes each new text and number its own.
fn edit(p: &mut Project, r: &mut Random, step: usize) {
    let books: Vec<WindowId> = p.workbooks().map(|b| b.id).collect();
    let book = books[r.below(books.len())];
    let columns: Vec<ColumnId> = p.workbook(book).unwrap().sheets[0].columns.iter().map(|c| c.id).collect();
    let column = columns.get(r.below(columns.len())).copied();
    let graphs: Vec<WindowId> = p.graphs().map(|g| g.id).collect();
    let graph = graphs[r.below(graphs.len())];
    let value = (step % 17) as f64 + 0.5;
    let kind = r.below(22);
    match (kind, column) {
        (0..=2, Some(c)) => {
            p.column_mut(c).unwrap().set_cell_text(r.below(6), &value.to_string());
        }
        (3, Some(c)) => {
            p.column_mut(c).unwrap().set_cell_text(r.below(6), "text");
        }
        (4, Some(c)) => p.column_mut(c).unwrap().long_name = format!("Name {step}"),
        (5, Some(c)) => p.column_mut(c).unwrap().units = format!("u{step}"),
        (6, Some(c)) => p.column_mut(c).unwrap().comments = format!("note {step}"),
        (7, Some(c)) => {
            let mask = &mut p.column_mut(c).unwrap().mask;
            let row = r.below(6);
            if !mask.remove(&row) {
                mask.insert(row);
            }
        }
        (8, _) => match r.below(3) {
            0 => p.hide_masked ^= true,
            1 => p.cycle_mask_color(),
            _ => p.set_masking_disabled(!p.masking_disabled()),
        },
        (9, _) => {
            let sheet = p.workbook_mut(book).unwrap().sheet_mut();
            sheet.filter = match sheet.filter {
                Some(_) => None,
                None => {
                    let keep = (0..6).map(|row| row % 3 != step % 3).collect();
                    Some(RowFilter { condition: "col(A) > 1".into(), enabled: true, keep })
                }
            };
        }
        (10, _) => {
            // A book takes another name, and may take the one a label reads.
            let wanted = ["A", "B", "Cells", "Unused"][r.below(4)];
            let _ = p.rename_window(book, wanted);
        }
        (11, _) => p.workbook_mut(book).unwrap().sheets[0].name = ["Sheet1", "Run"][r.below(2)].into(),
        (12, Some(c)) if columns.len() > 1 && r.below(3) == 0 => {
            p.workbook_mut(book).unwrap().sheet_mut().columns.retain(|x| x.id != c);
        }
        (12, _) => {
            p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![value; 6])).unwrap();
        }
        (13, _) => {
            let g = p.graph_mut(graph).unwrap();
            g.layers[0].x_axis.title = Some(format!("X {step}"));
        }
        (14, _) => p.graph_mut(graph).unwrap().page.width_pt = 500.0 + value,
        (15, _) => {
            let matrix = p.windows.iter().find_map(|w| if let Window::Matrix(m) = w { Some(m.id) } else { None });
            if let Some(m) = matrix {
                p.matrix_sheet_mut(m, 0).unwrap().set_values(&format!("i * j + {step}")).unwrap();
            }
        }
        (16, _) => {
            let _ = p.rename_window(graph, ["Master", "Plain"][r.below(2)]);
        }
        (17, _) => {
            if let Some(c) = column {
                let plot = p.graph_mut(graph).unwrap().layers[0].plots.first_mut();
                if let Some(plot) = plot {
                    plot.y_error = Some(c);
                }
            }
        }
        (18, _) => {
            p.add_workbook("New");
        }
        _ => {
            // Most edits of a real session are elsewhere.
            if let Some(b) = books.last() {
                p.workbook_mut(*b).unwrap().long_name = format!("elsewhere {step}");
            }
        }
    }
}

#[test]
fn a_kept_picture_is_the_picture_drawn_now() {
    let mut doc = Document::new(project());
    let graphs: Vec<WindowId> = doc.project().graphs().map(|g| g.id).collect();
    let mut kept: Vec<(DrawnFrom, Option<Vec<u8>>)> =
        graphs.iter().map(|&g| (DrawnFrom::graph(doc.project(), g), raster(doc.project(), g))).collect();
    let mut r = Random(827);
    let (mut drawn, mut skipped) = (0, 0);
    for step in 0..400 {
        match r.below(12) {
            0 => {
                doc.undo();
            }
            1 => {
                doc.redo();
            }
            // Revert, or another project opened.
            2 if step % 5 == 0 => doc.replace(project()),
            _ => doc.apply("Random edit", |p| edit(p, &mut r, step)),
        }
        for (&g, (from, picture)) in graphs.iter().zip(&mut kept) {
            if from.still(doc.project()) {
                skipped += 1;
            } else {
                drawn += 1;
                *from = DrawnFrom::graph(doc.project(), g);
                *picture = raster(doc.project(), g);
            }
            let fresh = raster(doc.project(), g);
            assert!(*picture == fresh, "step {step}: the kept picture of graph {} is old", g.0);
        }
    }
    // The series did both: it is no test if every edit draws everything, or nothing.
    assert!(drawn > 100 && skipped > 400, "drawn {drawn}, kept {skipped}");
}
