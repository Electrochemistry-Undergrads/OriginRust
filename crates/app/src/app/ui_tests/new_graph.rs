//! File > New > Graph, the Standard toolbar's New Graph, Save Project without Data... and
//! Duplicate Project without Data (T77).

use super::*;

fn settle(h: &mut Harness<'static, SheafApp>) {
    h.run_steps(30);
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheaf-app-nodata-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn start_with(paths: Vec<PathBuf>, recent_path: PathBuf) -> Harness<'static, SheafApp> {
    let startup = Startup { paths, recent_path: Some(recent_path), ..Default::default() };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_step_dt(0.02)
        .build_eframe(|cc| SheafApp::new(cc, startup));
    settle(&mut h);
    h
}

fn csv_in(dir: &Path) -> PathBuf {
    let path = dir.join("run.csv");
    std::fs::write(&path, "t,up\n1,2.5\n2,4.5\n3,6.5\n").unwrap();
    path
}

fn graphs(h: &Harness<'static, SheafApp>) -> Vec<String> {
    project(h).windows.iter().filter(|w| matches!(w, Window::Graph(_))).map(|w| w.name().to_string()).collect()
}

#[test]
fn the_menu_item_and_the_toolbar_button_make_an_empty_graph_in_one_undo_step() {
    let dir = scratch("new");
    let mut h = start_with(vec![], dir.join("recent.json"));
    menu_path(&mut h, &["File", "New", "Graph"]);
    settle(&mut h);
    assert_eq!(graphs(&h), ["Graph1"]);
    let id = project(&h).windows[0].id();
    assert!(project(&h).graph(id).unwrap().layers.iter().all(|l| l.plots.is_empty()), "no plots");
    assert_eq!(h.state().workspace.active(), Some(id), "the new graph is in front");
    assert_eq!(h.state().doc.undo_label(), Some("New graph"));

    assert!(!h.get_by_label("Standard toolbar: New Graph").accesskit_node().is_disabled());
    h.get_by_label("Standard toolbar: New Graph").click();
    settle(&mut h);
    assert_eq!(graphs(&h), ["Graph1", "Graph2"]);
    h.state_mut().doc.undo();
    assert_eq!(graphs(&h), ["Graph1"]);
    h.state_mut().doc.undo();
    assert!(graphs(&h).is_empty());
}

#[test]
fn the_standard_graph_icon_plots_selected_table_columns_and_undo_restores_the_table() {
    let path = data_file("toolbar-plot-selection");
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = project(&h).workbooks().next().unwrap().id;
    let sheet = project(&h).workbook(book).unwrap().sheet();
    let (x, y, other) = (sheet.columns[0].id, sheet.columns[1].id, sheet.columns[2].id);
    click_text(&mut h, "B(Y1)");
    assert_eq!(h.state().books[&book].selected, [y]);
    let count = project(&h).graphs().count();
    click(&mut h, "Standard toolbar: Plot Selected Columns");
    assert_eq!(project(&h).graphs().count(), count + 1);
    let graph = project(&h).graphs().last().unwrap();
    assert_eq!(graph.layers[0].plots.len(), 1);
    assert_eq!(graph.layers[0].plots[0].x, Some(x));
    assert_eq!(graph.layers[0].plots[0].y, y);
    assert_ne!(graph.layers[0].plots[0].y, other);
    assert_eq!(h.state().workspace.active(), Some(graph.id));
    assert_eq!(h.state().doc.undo_label(), Some("Plot columns"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), count);
    assert_eq!(project(&h).workbook(book).unwrap().sheet().columns[1].numeric().unwrap(), [2.5, 4.5, 6.5, 8.5]);
}

#[test]
fn the_graph_icon_plots_multiple_columns_after_import_compaction_and_keeps_blank_menu_available() {
    let path = csv_file("toolbar-plot-compacted", "table", "x,skip,first,second\n1,9,10,100\n2,9,20,200\n3,9,30,300\n");
    let mut h = start(vec![]);
    h.state_mut().start_import(Some(vec![path]), ImportPick::Single);
    settle(&mut h);
    click(&mut h, "Import B(Y)");
    click(&mut h, "OK");
    let book = project(&h).workbooks().next().unwrap().id;
    let label = project(&h).workbook(book).unwrap().title();
    show_window(&mut h, &label);
    click_text(&mut h, "A(X1)");
    click_text_with(&mut h, "C(Y1)", egui::Modifiers::SHIFT);
    let before = project(&h).graphs().count();
    click(&mut h, "Standard toolbar: Plot Selected Columns");
    let graph = project(&h).graphs().last().unwrap();
    assert_eq!(project(&h).graphs().count(), before + 1);
    let ys = graph.layers[0]
        .plots
        .iter()
        .map(|plot| project(&h).column(plot.y).unwrap().long_name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(ys, ["first", "second"]);
    show_window(&mut h, &label);
    menu_path(&mut h, &["File", "New", "Graph"]);
    assert!(project(&h).graphs().last().unwrap().layers[0].plots.is_empty());
}

#[test]
fn the_two_project_items_are_enabled() {
    let dir = scratch("menu");
    let mut h = start_with(vec![], dir.join("recent.json"));
    menu_entry(&h, "File").click();
    settle(&mut h);
    for label in ["Save Project without Data...", "Duplicate Project without Data"] {
        assert!(entry_enabled(&h, label), "{label}");
    }
}

#[test]
fn saving_without_data_writes_a_copy_and_leaves_the_open_project_alone() {
    let dir = scratch("save");
    let mut h = start_with(vec![csv_in(&dir)], dir.join("recent.json"));
    let before = project(&h).clone();
    let dirty = h.state().doc.dirty;
    for name in ["a.sheaf", "b.opj"] {
        let file = dir.join(name);
        assert!(h.state_mut().save_project_without_data_to(file.clone()));
        let back = sheaf_io::open_project(&file).unwrap().project;
        let book = back.workbooks().next().unwrap();
        assert!(book.sheets[0].columns.len() >= 2, "{name}");
        assert!(book.sheets[0].columns.iter().all(|c| c.is_empty()), "{name}");
    }
    assert!(h.state().path.is_none(), "the project did not become the file");
    assert_eq!(h.state().doc.dirty, dirty);
    assert_eq!(*project(&h), before, "the open project keeps its data");
}

#[test]
fn saving_without_data_refuses_the_open_projects_own_file() {
    let dir = scratch("clash");
    let mut h = start_with(vec![csv_in(&dir)], dir.join("recent.json"));
    let file = dir.join("own.sheaf");
    h.state_mut().path = Some(file.clone());
    std::fs::write(&file, b"keep").unwrap();
    assert!(!h.state_mut().save_project_without_data_to(file.clone()));
    assert_eq!(std::fs::read(&file).unwrap(), b"keep");
    let companion = dir.join("own.opj");
    std::fs::write(&companion, b"keep").unwrap();
    assert!(!h.state_mut().save_project_without_data_to(companion.clone()));
    assert_eq!(std::fs::read(&companion).unwrap(), b"keep");
    assert!(h.state().message.is_some());
}

#[test]
fn duplicating_without_data_opens_an_unsaved_copy_with_the_windows_and_no_values() {
    let dir = scratch("dup");
    let mut h = start_with(vec![csv_in(&dir)], dir.join("recent.json"));
    let names: Vec<String> = project(&h).windows.iter().map(|w| w.name().to_string()).collect();
    let ctx = h.ctx.clone();
    h.state_mut().do_pending(Pending::DuplicateNoData, &ctx);
    settle(&mut h);
    let after: Vec<String> = project(&h).windows.iter().map(|w| w.name().to_string()).collect();
    assert_eq!(after, names);
    let book = project(&h).workbooks().next().unwrap().clone();
    assert!(book.sheets[0].columns.iter().all(|c| c.is_empty()));
    assert!(h.state().path.is_none());
    assert!(h.state().doc.dirty, "it is unsaved");
}

#[test]
fn duplicating_a_changed_project_asks_about_the_changes_first() {
    let dir = scratch("ask");
    let mut h = start_with(vec![csv_in(&dir)], dir.join("recent.json"));
    assert!(h.state().doc.dirty, "an import is a change");
    menu_path(&mut h, &["File", "Duplicate Project without Data"]);
    settle(&mut h);
    assert_eq!(h.state().pending, Some(Pending::DuplicateNoData));
    assert!(!project(&h).workbooks().next().unwrap().sheets[0].columns[0].is_empty(), "nothing happened yet");
}

#[test]
fn saving_and_duplicating_without_data_clear_matrix_cells_and_keep_the_source() {
    use sheaf_core::matrix::MatrixSheet;
    let dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(format!("t77-matrix-nodata-ui-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = start_with(vec![csv_in(&dir)], dir.join("recent.json"));
    let mut matrix = None;
    h.state_mut().doc.apply("Matrix no-data fixture", |p| {
        let mut first =
            MatrixSheet::from_values("MapA", 0, 2, 2, vec![1.0, 2.0, 3.0, 4.0], (-1.0, 1.0), (0.0, 5.0)).unwrap();
        first.z.long_name = "Current".into();
        first.z.units = "mA".into();
        let second =
            MatrixSheet::from_values("MapB", 0, 2, 3, vec![5.0, 6.0, 7.0, 8.0, 9.0, 10.0], (10.0, 20.0), (-5.0, 5.0))
                .unwrap();
        let id = p.adopt_matrix_book("Keep matrix metadata", vec![first, second]);
        p.matrix_book_mut(id).unwrap().active_sheet = 1;
        matrix = Some(id);
    });
    settle(&mut h);
    let matrix = matrix.unwrap();
    let before = project(&h).clone();
    let dirty = h.state().doc.dirty;
    let undo = h.state().doc.undo_label().map(str::to_string);
    let graph = before.graphs().next().unwrap().id;
    let svg = sheaf_plot::render_svg(&before, graph).unwrap();
    let metadata = serde_json::to_value(before.matrix_book(matrix).unwrap()).unwrap();
    for name in ["matrix-empty.sheaf", "matrix-empty.opj"] {
        let path = dir.join(name);
        assert!(h.state_mut().save_project_without_data_to(path.clone()), "{name}");
        let loaded = sheaf_io::open_project(&path).unwrap().project;
        assert_eq!(loaded.matrix_books().count(), 1, "{name}");
        let book = loaded.matrix_books().next().unwrap();
        assert_eq!(book.sheets.len(), 2, "{name}");
        assert_eq!((book.sheets[0].rows, book.sheets[0].cols), (2, 2), "{name}");
        assert_eq!((book.sheets[1].rows, book.sheets[1].cols), (2, 3), "{name}");
        for sheet in &book.sheets {
            assert_eq!(sheet.values().len(), sheet.rows * sheet.cols, "{name}");
            assert!(sheet.values().iter().all(|v| v.is_nan()), "{name}: {} still contains matrix values", sheet.name);
        }
        if name.ends_with(".sheaf") {
            assert_eq!(serde_json::to_value(book).unwrap(), metadata, "Sheaf archive retains all matrix metadata");
        }
        assert!(loaded.workbooks().flat_map(|b| &b.sheets).flat_map(|s| &s.columns).all(|c| c.is_empty()));
        assert_eq!(
            *project(&h),
            before,
            "saving {name} does not alter the source, including its finite matrix buffers"
        );
        assert_eq!(h.state().doc.undo_label().map(str::to_string), undo);
        assert_eq!(h.state().doc.dirty, dirty);
        assert!(h.state().path.is_none());
    }
    assert_eq!(sheaf_plot::render_svg(project(&h), graph).unwrap(), svg);
    let ctx = h.ctx.clone();
    h.state_mut().do_pending(Pending::DuplicateNoData, &ctx);
    settle(&mut h);
    let copy = project(&h);
    assert_eq!(serde_json::to_value(copy.matrix_book(matrix).unwrap()).unwrap(), metadata);
    assert!(copy.matrix_books().flat_map(|b| &b.sheets).flat_map(|s| s.values()).all(|v| v.is_nan()));
    assert!(copy.workbooks().flat_map(|b| &b.sheets).flat_map(|s| &s.columns).all(|c| c.is_empty()));
    assert_eq!(copy.windows.len(), before.windows.len());
    assert!(h.state().doc.dirty && h.state().path.is_none(), "duplicate opens as unsaved UNTITLED");
    assert_eq!(before.matrix_book(matrix).unwrap().sheets[0].values(), &[1.0, 2.0, 3.0, 4.0]);
}
