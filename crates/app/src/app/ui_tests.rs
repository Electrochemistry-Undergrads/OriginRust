//! Tests that drive the application like a user: they click menu entries,
//! column headers and dialog buttons and type into fields, without a real
//! window. They guard the wiring between the interface and the project
//! (which click leads to which change), not the look.

use super::*;
use argos_core::graph::{LegendPosition, PlotKind, ScaleKind, ScaleLink, Stack};
use argos_plot::scene::ObjectKind;
use egui_kittest::Harness;
use egui_kittest::kittest::{By, NodeT, Queryable};

mod append_sheets;
mod autosave;
mod average_merge;
mod axis_center;
mod axis_scale_format;
mod axis_style_format;
mod cell_format;
mod cell_format_controls;
mod cell_format_hsl;
mod cell_format_html;
mod cell_format_lifetime;
mod cell_notes;
mod cell_wrap;
mod color_scale;
mod column_functions;
mod column_mask_bars;
mod comparison_plot;
mod cond_format;
mod contour_lines;
mod control_chart;
mod custom_color_palette;
mod custom_color_palette_act;
mod custom_color_palette_export;
mod custom_color_palette_riff;
mod custom_color_wells;
mod custom_formats;
mod data_range_row_statistics;
mod data_range_statistics;
mod descriptive_statistics;
mod distribution_look;
mod duplicate_entries;
mod excel;
mod excel_formats;
mod export_themes;
#[cfg(target_os = "linux")]
mod file_dialog;
mod fill_inclusive;
mod fill_sidelines;
mod fit_datasets;
mod fit_find_xy;
mod fit_library;
mod fit_residuals;
mod format_bar_rest;
mod format_clip;
mod format_clip_apply_window;
mod format_clip_persistence;
mod frozen_panes;
mod graph_classic_colors;
mod graph_data_tools;
mod graph_font_hsl;
mod graph_font_rgb;
mod graph_scale;
mod graph_summary_arrangements;
mod graph_zoom;
mod grouped_indexed;
mod hexbin;
mod import_columns;
mod import_themes;
mod interp_z;
mod kde2d;
mod label_frames;
mod label_whiteout;
mod layer_mouse;
mod layer_visibility;
mod layers;
mod layout_page;
mod layout_paste;
mod legend_position;
mod legend_title;
mod licences;
mod live;
mod lollipop;
mod marginal_groups;
mod matrix_columns;
mod matrix_custom_filter;
mod matrix_expand;
mod matrix_special_filter;
mod matrix_tools;
mod matrix_wavelet2d;
mod matrix_window;
mod menu_arrows;
mod menu_letters;
mod multi_y;
mod multipeak;
mod new_graph;
mod notes_window;
mod obj_align;
mod object_classic_colors;
mod object_hsl;
mod object_rgb;
mod offset_multipliers;
mod open_project_windows;
mod parallel;
mod peak_baselines;
mod peak_results;
mod pie_geometry;
mod piper;
mod plot_hold;
mod power;
mod recent;
mod recent_lists;
mod redraw_only_changed;
mod reduce_by_group;
mod results_log_saved;
mod rm_anova_dialog;
mod row_height_drag;
mod rows_and_cells;
mod rug;
mod safety_nets;
mod save_window;
mod set_multiple;
mod shape_clipboard;
mod shape_ordering;
mod shape_resize;
mod simulate;
mod skip_points;
mod slope;
mod snap_grid;
mod sort_x;
mod straight_line;
mod sunburst;
mod surface_fit;
mod switcher;
mod symbol_line_gaps;
mod symbol_line_order;
mod text_editor;
mod text_editor_classic;
mod text_editor_colors;
mod text_editor_family;
mod text_editor_hsl;
mod text_editor_pairs;
mod text_editor_rgb;
mod text_editor_wells;
mod text_format_toolbar;
mod title_editors;
mod toolbar_print;
mod toolbars_remembered;
mod treemap;
mod view_active_layer_only;
mod view_modes;
mod violin;
mod wind_rose;
mod window_dependents;
mod wks_image_formats;
mod worksheet_classic_colors;
mod worksheet_color_wells;
mod worksheet_controls;
mod worksheet_custom_colors;
mod worksheet_fonts;
mod worksheet_format_toolbar;
mod worksheet_hsl;
mod worksheet_properties_hsl;
mod worksheet_style_menu;

/// Writes a small data file into a fresh temporary folder and returns its path.
fn data_file(tag: &str) -> PathBuf {
    // Tests run side by side: two with the same tag must not delete each other's folder.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("argos-app-ui-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sample.csv");
    std::fs::write(&path, "t,up,down\n1,2.5,30.5\n2,4.5,20.5\n3,6.5,10.5\n4,8.5,0.5\n").unwrap();
    path
}

/// Starts the application with the Project Explorer docked, so that its rows are on screen for
/// the tests that click them (a panel in the auto-hide strip is only on screen while the mouse is
/// on its tab; the tests of that behaviour use `start_auto_hide`).
fn start(paths: Vec<PathBuf>) -> Harness<'static, ArgosApp> {
    let mut h = start_auto_hide(paths);
    h.state_mut().panels.set_pinned(PanelId::Explorer, true);
    settle(&mut h);
    h
}

fn start_auto_hide(paths: Vec<PathBuf>) -> Harness<'static, ArgosApp> {
    let startup = Startup { paths, ..Default::default() };
    // Short frames: a double click needs both clicks within 0.3 s of simulated time, and every
    // pointer event of a click is a frame of its own.
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_step_dt(0.02)
        .build_eframe(|cc| ArgosApp::new(cc, startup));
    settle(&mut h);
    h
}

/// Runs a few frames so that clicks are handled and the result is drawn.
fn settle(h: &mut Harness<'static, ArgosApp>) {
    h.run_steps(6);
}

/// Shows and activates a window by a double click on its row in the project explorer (a single
/// click only selects the row, as in Origin).
fn show_window(h: &mut Harness<'static, ArgosApp>, label: &str) {
    let at = h.get_by_label(label).rect().center();
    double_click_at(h, at);
    // So that the next click is not counted with these two.
    pause(h);
}

/// Chooses a scale type in the axis dialog's list (the list shows the current type, Linear here).
fn pick_scale(h: &mut Harness<'static, ArgosApp>, name: &str) {
    h.get_by_value("Linear").click();
    settle(h);
    click(h, name);
}

fn click(h: &mut Harness<'static, ArgosApp>, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

/// Clicks the text drawn in the grid (a column head such as "C(Y1)" or a cell such as "4.5").
/// Plain labels expose their text as a value, not as a label; the click lands in the middle of
/// the text, where the grid has its click area for the header or cell.
fn click_text(h: &mut Harness<'static, ArgosApp>, text: &str) {
    pause(h);
    grid_text(h, text).click();
    settle(h);
}

fn right_click_text(h: &mut Harness<'static, ArgosApp>, text: &str) {
    grid_text(h, text).click_secondary();
    settle(h);
}

/// The label node that shows this text (the text run inside it has the same value, so the
/// role is part of the query).
fn grid_text<'a>(h: &'a Harness<'static, ArgosApp>, text: &'a str) -> egui_kittest::Node<'a> {
    h.get(By::new().role(egui::accesskit::Role::Label).value(text))
}

/// Clicks the one widget whose label contains the text (menu entries carry
/// their keyboard shortcut in the label, for example "Undo Import data Ctrl+Z").
fn click_containing(h: &mut Harness<'static, ArgosApp>, label: &str) {
    not_toolbar(h, label).into_iter().next().unwrap_or_else(|| panic!("nothing is labelled {label:?}")).click();
    settle(h);
}

/// The widgets whose label contains the text, leaving out toolbar buttons, whose labels
/// ("Standard toolbar: Copy") carry the names of the menu entries they stand for.
fn not_toolbar<'a>(h: &'a Harness<'static, ArgosApp>, text: &'a str) -> Vec<egui_kittest::Node<'a>> {
    h.query_all_by_label_contains(text)
        .filter(|n| !n.accesskit_node().label().unwrap_or_default().contains(" toolbar: "))
        .collect()
}

/// The menu entry with this text: the one whose label is exactly the text, otherwise the one
/// whose label contains it (entries with a shortcut carry it in the label, "Undo Import data
/// Ctrl+Z"). When a submenu and its first entry have the same name, the one further right is the
/// entry.
fn menu_entry<'a>(h: &'a Harness<'static, ArgosApp>, text: &'a str) -> egui_kittest::Node<'a> {
    // The label without the arrow egui draws after a submenu and without a trailing shortcut.
    let name = |n: &egui_kittest::Node<'_>| {
        let label = n.accesskit_node().label().unwrap_or_default().to_string();
        let label = label.trim_end_matches(" \u{23f5}").to_string();
        match label.rsplit_once(' ') {
            Some((head, key)) if key.contains('+') => head.to_string(),
            _ => label,
        }
    };
    let pick =
        |nodes: Vec<egui_kittest::Node<'a>>| nodes.into_iter().max_by(|a, b| a.rect().min.x.total_cmp(&b.rect().min.x));
    // Ordinary Undo has a dynamic history suffix; the separate batch command also starts with
    // "Undo" and must not win that prefix lookup when the ordinary item has no exact label.
    let all: Vec<egui_kittest::Node<'a>> =
        not_toolbar(h, text).into_iter().filter(|n| text != "Undo" || name(n) != "Undo AI Changes").collect();
    let exact: Vec<egui_kittest::Node<'a>> = all
        .iter()
        .filter(|n| name(n) == text || n.accesskit_node().label().as_deref() == Some(text))
        .cloned()
        .collect();
    pick(exact).or_else(|| pick(all)).unwrap_or_else(|| panic!("no menu entry {text:?}"))
}

/// Opens the menus along the path and clicks the last entry:
/// `menu_path(h, &["Plot", "Symbol", "Scatter"])`.
fn menu_path(h: &mut Harness<'static, ArgosApp>, path: &[&str]) {
    for text in path {
        menu_entry(h, text).click();
        settle(h);
    }
}

/// Opens a menu of the menu bar and clicks one of its entries.
fn menu(h: &mut Harness<'static, ArgosApp>, menu: &str, entry: &str) {
    menu_path(h, &[menu, entry]);
}

fn right_click(h: &mut Harness<'static, ArgosApp>, label: &str) {
    h.get_by_label(label).click_secondary();
    settle(h);
}

fn project<'a>(h: &'a Harness<'static, ArgosApp>) -> &'a Project {
    h.state().doc.project()
}

/// The numbers of the column with this short name in the first workbook.
fn column(h: &Harness<'static, ArgosApp>, short: &str) -> Vec<f64> {
    let book = project(h).workbooks().next().unwrap();
    book.sheet().column_by_name(short).unwrap().numeric().unwrap().to_vec()
}

#[test]
fn a_data_file_given_at_start_is_imported_and_plotted() {
    let h = start(vec![data_file("start")]);
    let p = project(&h);
    assert_eq!(p.workbooks().count(), 1);
    let graph = p.graphs().next().expect("a graph of the file");
    assert_eq!(graph.layers[0].plots.len(), 2, "both Y columns are plotted");
    assert!(h.state().doc.dirty);
    // Both windows are listed in the project explorer ...
    assert_eq!(h.query_all_by_label("Book1 - sample.csv").count(), 1);
    assert_eq!(h.query_all_by_label("Graph1 - sample").count(), 1);
    // ... and are open as child windows of the workspace, each with its own title bar.
    assert_eq!(h.state().workspace.shown().len(), 2);
    assert!(h.query_by_label("Title Book1 - sample.csv").is_some());
    assert!(h.query_by_label("Title Graph1 - sample").is_some());
}

#[test]
fn menu_new_workbook_then_undo_and_redo() {
    let mut h = start(Vec::new());
    assert_eq!(project(&h).windows.len(), 0);
    menu_path(&mut h, &["File", "New", "Worksheet..."]);
    assert_eq!(project(&h).workbooks().count(), 1);
    assert_eq!(project(&h).workbooks().next().unwrap().sheet().columns.len(), 2);
    menu(&mut h, "Edit", "Undo New workbook");
    assert_eq!(project(&h).windows.len(), 0);
    // With no window the menu bar has no Edit menu (Origin's bar for this case), but the keys
    // still work: Ctrl+Shift+Z is Redo.
    assert!(h.query_by_label("Edit").is_none());
    h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z);
    settle(&mut h);
    assert_eq!(project(&h).workbooks().count(), 1);
    menu(&mut h, "Edit", "Undo New workbook");
    assert_eq!(project(&h).windows.len(), 0);
}

#[test]
fn undo_and_redo_are_reachable_with_the_mouse_when_no_window_is_open() {
    let mut h = start(Vec::new());
    menu_path(&mut h, &["File", "New", "Worksheet..."]);
    menu(&mut h, "Edit", "Undo New workbook");
    assert_eq!(project(&h).windows.len(), 0);
    assert!(h.query_by_label("Edit").is_none());
    // Redo from the File menu of the short bar.
    menu(&mut h, "File", "Redo");
    assert_eq!(project(&h).workbooks().count(), 1);
    menu(&mut h, "Edit", "Undo New workbook");
    assert_eq!(project(&h).windows.len(), 0);
    // Undo from the File menu: redo, delete the window, then undo the delete with no window.
    menu(&mut h, "File", "Redo");
    h.state_mut().doc.apply("Delete window", |p| p.windows.clear());
    settle(&mut h);
    assert_eq!(project(&h).windows.len(), 0);
    menu(&mut h, "File", "Undo");
    assert_eq!(project(&h).workbooks().count(), 1);
}

#[test]
fn selecting_a_column_header_and_plotting_it_makes_a_graph_of_that_column() {
    let mut h = start(vec![data_file("plot")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    let book = project(&h).workbooks().next().unwrap().id;
    let c = project(&h).workbooks().next().unwrap().sheet().column_by_name("C").unwrap().id;
    assert_eq!(h.state().books[&book].selected, vec![c]);
    menu_path(&mut h, &["Plot", "Symbol", "Scatter"]);
    let graphs: Vec<_> = project(&h).graphs().collect();
    assert_eq!(graphs.len(), 2);
    let plots = &graphs[1].layers[0].plots;
    assert_eq!(plots.len(), 1);
    assert_eq!(plots[0].y, c);
}

#[test]
fn double_click_edits_a_cell_and_enter_stores_the_value() {
    let mut h = start(vec![data_file("edit")]);
    show_window(&mut h, "Book1 - sample.csv");
    let cell = grid_text(&h, "4.5");
    cell.click();
    cell.click();
    settle(&mut h);
    assert!(h.state().books.values().next().unwrap().editing.is_some(), "the cell is being edited");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("7.25".to_string()));
    settle(&mut h);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(column(&h, "B"), [2.5, 7.25, 6.5, 8.5]);
    assert_eq!(h.state().doc.undo_label(), Some("Edit cell"));
}

#[test]
fn enter_then_clicking_elsewhere_leaves_the_next_cell_alone() {
    let mut h = start(vec![data_file("enter")]);
    show_window(&mut h, "Book1 - sample.csv");
    let cell = grid_text(&h, "4.5");
    cell.click();
    cell.click();
    settle(&mut h);
    // Enter without typing: nothing changes, and the cell below becomes the active cell.
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert!(book_ui(&h).editing.is_none());
    assert_eq!(book_ui(&h).sel, Sel::Cells { anchor: (1, 2), end: (1, 2) });
    // Click somewhere else to leave the editor.
    show_window(&mut h, "Book1 - sample.csv");
    h.key_press(egui::Key::Tab);
    settle(&mut h);
    assert_eq!(column(&h, "B"), [2.5, 4.5, 6.5, 8.5]);
    assert_eq!(h.state().doc.undo_label(), Some("Import data"), "no edit step was added");
}

#[test]
fn editing_a_cell_starts_from_the_full_precision_value_and_unchanged_text_stores_nothing() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-precise-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sample.csv");
    std::fs::write(
        &path,
        "t,v
1,0.1234567891234
2,5
",
    )
    .unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - sample.csv");
    let shown = project(&h).workbooks().next().unwrap().sheet().column_by_name("B").unwrap().shown_text(0);
    assert_ne!(shown, "0.1234567891234", "the grid shows a rounded value");
    let cell = grid_text(&h, &shown);
    cell.click();
    cell.click();
    settle(&mut h);
    let editing = h.state().books.values().next().unwrap().editing.clone().unwrap();
    assert_eq!(editing.2, "0.1234567891234", "the editor holds every digit");
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    let cell = grid_text(&h, &shown);
    cell.click();
    cell.click();
    settle(&mut h);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(column(&h, "B")[0], 0.1234567891234);
    assert_ne!(h.state().doc.undo_label(), Some("Edit cell"));
}

#[test]
fn the_column_menu_changes_the_designation() {
    let mut h = start(vec![data_file("designation")]);
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "C(Y1)");
    menu_path(&mut h, &["Set As", "Y Error"]);
    let book = project(&h).workbooks().next().unwrap();
    assert_eq!(book.sheet().column_by_name("C").unwrap().designation, Designation::YError);
}

/// Opens the Recalculate drop-down of the Set Values window (showing `from`) and picks `to`.
fn choose_recalc(h: &mut Harness<'static, ArgosApp>, from: &str, to: &str) {
    h.get_by_value(from).click();
    settle(h);
    h.get_all_by_label(to).last().unwrap().click();
    settle(h);
}

#[test]
fn set_column_values_fills_the_column_from_a_formula() {
    let mut h = start(vec![data_file("formula")]);
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Set Column Values...");
    h.event(egui::Event::Text("col(B)*2 + i".to_string()));
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(column(&h, "C"), [6.0, 11.0, 16.0, 21.0]);
    let book = project(&h).workbooks().next().unwrap();
    assert_eq!(book.sheet().column_by_name("C").unwrap().formula.as_deref(), Some("col(B)*2 + i"));
    assert!(h.state().set_values.is_none(), "OK closes the window");

    // A formula with a mistake keeps the window open, shows the problem and changes nothing.
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Set Column Values...");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("col(Nope)".to_string()));
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().set_values.is_some());
    assert_eq!(column(&h, "C"), [6.0, 11.0, 16.0, 21.0]);
}

#[test]
fn choosing_a_column_or_a_cell_while_setting_values_inserts_its_reference() {
    // T423: with Set Column Values open, a click on B's header inserts col(B); a click on one of its cells col(B)[2].
    let mut h = start(vec![data_file("pick")]);
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Set Column Values...");
    settle(&mut h);
    let book = project(&h).workbooks().next().unwrap().id;
    let sheet = project(&h).workbook(book).unwrap().sheet().clone();
    let b = sheet.column_by_name("B").unwrap().id;
    // What a click on B's header and then on B's second cell leave selected.
    {
        let ui = h.state_mut().books.get_mut(&book).unwrap();
        (ui.sel, ui.selected) = (Sel::Columns, vec![b]);
    }
    settle(&mut h);
    assert_eq!(h.state().set_values.as_ref().unwrap().formula(), "col(B)");
    h.event(egui::Event::Text(" + ".to_string()));
    settle(&mut h);
    h.state_mut().books.get_mut(&book).unwrap().select_cells(&sheet, (1, 1), (1, 1));
    settle(&mut h);
    assert_eq!(h.state().set_values.as_ref().unwrap().formula(), "col(B) + col(B)[2]");
    h.state_mut().books.get_mut(&book).unwrap().select_cells(&sheet, (0, 0), (1, 2));
    settle(&mut h);
    assert_eq!(h.state().set_values.as_ref().unwrap().formula(), "col(B) + col(B)[2]", "two columns: nothing");
    click(&mut h, "OK");
    assert_eq!(column(&h, "C"), [7.0, 9.0, 11.0, 13.0], "B + B[2] = B + 4.5");
}

#[test]
fn a_reference_picked_while_the_scripts_box_is_edited_goes_into_the_scripts() {
    // T423: the box edited last gets the reference, at its cursor; the formula box gets it once it is edited again.
    let mut h = start(vec![data_file("pick")]);
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Set Column Values...");
    settle(&mut h);
    let book = project(&h).workbooks().next().unwrap().id;
    let sheet = project(&h).workbook(book).unwrap().sheet().clone();
    let b = sheet.column_by_name("B").unwrap().id;
    click(&mut h, "Before Formula Scripts box");
    h.event(egui::Event::Text("m = mean(".to_string()));
    settle(&mut h);
    {
        let ui = h.state_mut().books.get_mut(&book).unwrap();
        (ui.sel, ui.selected) = (Sel::Columns, vec![b]);
    }
    settle(&mut h);
    let set = h.state().set_values.as_ref().unwrap();
    assert_eq!(set.scripts(), "m = mean(col(B)", "the column goes into the scripts, at the cursor");
    assert_eq!(set.formula(), "", "the formula is not touched");
    // The formula box is edited again: a cell of B goes there.
    h.get(By::new().role(egui::accesskit::Role::MultilineTextInput).value("")).click();
    settle(&mut h);
    h.state_mut().books.get_mut(&book).unwrap().select_cells(&sheet, (1, 1), (1, 1));
    settle(&mut h);
    let set = h.state().set_values.as_ref().unwrap();
    assert_eq!(set.formula(), "col(B)[2]");
    assert_eq!(set.scripts(), "m = mean(col(B)");
}

#[test]
fn a_function_picked_from_the_search_while_the_scripts_box_is_edited_goes_into_the_scripts() {
    // T423: the search closes, the box edited last keeps the focus, and the column that follows goes there too.
    let mut h = start(vec![data_file("pick_search")]);
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Set Column Values...");
    settle(&mut h);
    let book = project(&h).workbooks().next().unwrap().id;
    let sheet = project(&h).workbook(book).unwrap().sheet().clone();
    let b = sheet.column_by_name("B").unwrap().id;
    click(&mut h, "Before Formula Scripts box");
    h.event(egui::Event::Text("m = ".to_string()));
    settle(&mut h);
    click(&mut h, "Find...");
    h.get_by_label("Search functions").type_text("mean");
    settle(&mut h);
    click(&mut h, "Add Function");
    // The cursor is after the inserted "mean()": step back into its brackets.
    h.key_press(egui::Key::ArrowLeft);
    settle(&mut h);
    {
        let ui = h.state_mut().books.get_mut(&book).unwrap();
        (ui.sel, ui.selected) = (Sel::Columns, vec![b]);
    }
    settle(&mut h);
    let set = h.state().set_values.as_ref().unwrap();
    // The first function the search finds is inserted (its name is not asserted here).
    let name = set.scripts().strip_prefix("m = ").and_then(|t| t.strip_suffix("(col(B))")).unwrap_or_default();
    assert!(!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric()), "{}", set.scripts());
    assert_eq!(set.formula(), "", "the formula box is not touched");
}

#[test]
fn an_auto_column_follows_an_edited_source_cell_and_a_manual_one_waits_to_be_recalculated() {
    let mut h = start(vec![data_file("recalc")]);
    show_window(&mut h, "Book1 - sample.csv");
    // C = col(B)*2, set to recalculate automatically.
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Set Column Values...");
    h.event(egui::Event::Text("col(B)*2".to_string()));
    settle(&mut h);
    choose_recalc(&mut h, "Manual", "Auto");
    click(&mut h, "OK");
    assert_eq!(column(&h, "C"), [5.0, 9.0, 13.0, 17.0]);
    let mark = project(&h).workbooks().next().unwrap().sheet().column_by_name("C").unwrap().recalc;
    assert_eq!(mark, argos_core::RecalcMode::Auto);
    h.get_by_label("Lock of column C: auto, current");

    // Edit a source cell: the Auto column changes in the same undo step. (The double click
    // that opens the cell editor is covered by the tests above; here the finished edit is
    // sent as the action the editor produces.)
    edit_cell(&mut h, "B", 1, "10");
    assert_eq!(column(&h, "B"), [2.5, 10.0, 6.5, 8.5]);
    assert_eq!(column(&h, "C"), [5.0, 20.0, 13.0, 17.0]);
    menu(&mut h, "Edit", "Undo Edit cell");
    assert_eq!(column(&h, "B")[1], 4.5);
    assert_eq!(column(&h, "C")[1], 9.0);

    // Make it Manual: the next source edit only marks the column, Recalculate updates it.
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Set Column Values...");
    choose_recalc(&mut h, "Auto", "Manual");
    click(&mut h, "OK");
    edit_cell(&mut h, "B", 2, "1");
    assert_eq!(column(&h, "C")[2], 13.0, "a Manual column keeps its values");
    h.get_by_label("Lock of column C: manual, pending");
    // The cells of a calculated column cannot be typed over.
    edit_cell(&mut h, "C", 0, "99");
    assert_eq!(column(&h, "C")[0], 5.0);
    right_click_text(&mut h, "C(Y1)");
    click(&mut h, "Recalculate");
    assert_eq!(column(&h, "C")[2], 2.0);
    assert_eq!(h.state().doc.undo_label(), Some("Recalculate"));
}

/// Stores text in a cell the way the cell editor does when it is left.
fn edit_cell(h: &mut Harness<'static, ArgosApp>, short: &str, row: usize, text: &str) {
    let book = project(h).workbooks().next().unwrap();
    let column = book.sheet().column_by_name(short).unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::SetCell { column, row, text: text.to_string() }, &ctx);
    settle(h);
}

#[test]
fn graph_settings_change_the_axis_live_and_undo_as_one_step() {
    let mut h = start(vec![data_file("axis")]);
    show_window(&mut h, "Graph1 - sample");
    menu_path(&mut h, &["Format", "Axes", "Y Axis..."]);
    assert!(h.state().graph_props.is_some());
    let scale = |h: &Harness<'static, ArgosApp>| project(h).graphs().next().unwrap().layers[0].y_axis.scale;
    assert_eq!(scale(&h), ScaleKind::Linear);
    pick_scale(&mut h, "Log10");
    assert_eq!(scale(&h), ScaleKind::Log10, "the change applies while the window is open");
    click(&mut h, "Line and Ticks");
    click(&mut h, "Ticks");
    assert!(project(&h).graphs().next().unwrap().layers[0].y_axis.opposite_ticks);
    assert_eq!(h.state().doc.undo_label(), Some("Change graph settings"));
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert_eq!(scale(&h), ScaleKind::Linear, "one undo reverts everything the window did");
    assert!(!project(&h).graphs().next().unwrap().layers[0].y_axis.opposite_ticks);
    assert_eq!(h.state().doc.undo_label(), Some("Import data"));
}

#[test]
fn the_axis_position_can_be_at_a_value_of_the_other_axis() {
    // T243: Line and Ticks > Axis Position "At Position =".
    let mut h = start(vec![data_file("axis-at")]);
    show_window(&mut h, "Graph1 - sample");
    menu_path(&mut h, &["Format", "Axes", "Y Axis..."]);
    click(&mut h, "Line and Ticks");
    let axis = |h: &Harness<'static, ArgosApp>| project(h).graphs().next().unwrap().layers[0].y_axis.clone();
    h.get_by_value("Left").click();
    settle(&mut h);
    click(&mut h, "At Position =");
    assert_eq!(axis(&h).at_position, Some(0.0));
    assert!(h.query_by_label("X =").is_some(), "the value of the other axis is asked for");
    h.get_by_value("At Position =").click();
    settle(&mut h);
    // "Right" also names other controls of the window: the popup's entry is the last one.
    h.query_all_by_label("Right").last().expect("the Right entry").click();
    settle(&mut h);
    assert_eq!((axis(&h).at_position, axis(&h).side), (None, argos_core::graph::AxisSide::Opposite));
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert_eq!((axis(&h).at_position, axis(&h).side), (None, argos_core::graph::AxisSide::Normal));
}

fn open_props(h: &mut Harness<'static, ArgosApp>, layer: usize, tab: PropsTab, plot: Option<usize>) {
    let (_, graph) = window_ids(h);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::GraphProperties { graph, layer, tab, plot }, &ctx);
    settle(h);
}

#[test]
fn the_axis_dialog_switches_between_the_horizontal_and_the_vertical_axis() {
    let mut h = start(vec![data_file("axis-switch")]);
    open_props(&mut h, 0, PropsTab::XAxis, None);
    assert_eq!(h.state().graph_props.as_ref().unwrap().tab(), PropsTab::XAxis);
    for tab in ["Scale", "Tick Labels", "Title", "Grids", "Line and Ticks", "Special Ticks", "Breaks"] {
        assert!(h.query_by_label(tab).is_some(), "the tab {tab}");
    }
    click(&mut h, "Vertical");
    assert_eq!(h.state().graph_props.as_ref().unwrap().tab(), PropsTab::YAxis);
    pick_scale(&mut h, "Log10");
    assert_eq!(graph(&h).layers[0].y_axis.scale, ScaleKind::Log10);
    assert_eq!(graph(&h).layers[0].x_axis.scale, ScaleKind::Linear, "only the chosen axis changes");
    click(&mut h, "Horizontal");
    assert_eq!(h.state().graph_props.as_ref().unwrap().tab(), PropsTab::XAxis);
    pick_scale(&mut h, "Log10");
    assert_eq!(graph(&h).layers[0].x_axis.scale, ScaleKind::Log10);
    click(&mut h, "OK");
    assert!(h.state().graph_props.is_none());
    assert_eq!(h.state().doc.undo_label(), Some("Change graph settings"));
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert_eq!(graph(&h).layers[0].y_axis.scale, ScaleKind::Linear, "both axes were one undo step");
    assert_eq!(graph(&h).layers[0].x_axis.scale, ScaleKind::Linear);
}

#[test]
fn the_grids_tab_turns_on_the_opposite_line_and_a_line_at_zero_of_the_other_axis() {
    let mut h = start(vec![data_file("axis-additional")]);
    open_props(&mut h, 0, PropsTab::XAxis, None);
    click(&mut h, "Grids");
    // Origin labels the X axis page's line "Y =" (a horizontal line at that Y) and starts it at 0.
    click(&mut h, "Y =");
    click(&mut h, "Opposite");
    assert_eq!(graph(&h).layers[0].x_axis.additional_line, Some(0.0));
    assert!(graph(&h).layers[0].x_axis.show_opposite);
    click(&mut h, "OK");
    open_props(&mut h, 0, PropsTab::YAxis, None);
    click(&mut h, "Grids");
    click(&mut h, "X =");
    assert_eq!(graph(&h).layers[0].y_axis.additional_line, Some(0.0));
    click(&mut h, "OK");
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert_eq!(graph(&h).layers[0].y_axis.additional_line, None, "undo the Y axis change");
    assert_eq!(graph(&h).layers[0].x_axis.additional_line, Some(0.0), "the X axis change was its own step");
}

#[test]
fn a_change_on_the_scale_tab_fixes_the_limit() {
    let mut h = start(vec![data_file("axis-scale")]);
    open_props(&mut h, 0, PropsTab::YAxis, None);
    assert!(graph(&h).layers[0].y_axis.min.is_none());
    // The first "Auto" box is the one of From.
    h.query_all_by_label("Auto").next().expect("From has an Auto box").click();
    settle(&mut h);
    // The automatic lower limit (Origin's 8 % margin below the data) becomes the fixed one.
    assert_eq!(graph(&h).layers[0].y_axis.min, Some(-2.0));
    assert!(graph(&h).layers[0].y_axis.max.is_none());
    click(&mut h, "Tick Labels");
    click(&mut h, "Hide Last Label");
}

#[test]
fn cancel_takes_the_graph_back_and_leaves_no_undo_entry() {
    let mut h = start(vec![data_file("axis-cancel")]);
    let before = graph(&h).clone();
    open_props(&mut h, 0, PropsTab::YAxis, None);
    pick_scale(&mut h, "Log10");
    assert_eq!(graph(&h).layers[0].y_axis.scale, ScaleKind::Log10);
    click(&mut h, "Cancel");
    assert!(h.state().graph_props.is_none());
    assert_eq!(*graph(&h), before);
    assert_eq!(h.state().doc.undo_label(), Some("Import data"), "no undo entry is left");
}

#[test]
fn apply_moves_the_starting_point_of_cancel() {
    let mut h = start(vec![data_file("axis-apply")]);
    open_props(&mut h, 0, PropsTab::YAxis, None);
    pick_scale(&mut h, "Log10");
    click(&mut h, "Apply");
    assert!(h.state().graph_props.is_some(), "Apply keeps the window open");
    h.get_by_value("Log10").click();
    settle(&mut h);
    click(&mut h, "Linear");
    assert_eq!(graph(&h).layers[0].y_axis.scale, ScaleKind::Linear);
    click(&mut h, "Cancel");
    assert_eq!(graph(&h).layers[0].y_axis.scale, ScaleKind::Log10, "Cancel goes back to the Apply");
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert_eq!(graph(&h).layers[0].y_axis.scale, ScaleKind::Linear);
}

#[test]
fn the_layer_size_speed_and_display_tabs_show_origins_controls() {
    let mut h = start(vec![data_file("size-speed")]);
    open_props(&mut h, 0, PropsTab::Plots, None);
    click(&mut h, "Layer 1");
    click(&mut h, "Size/Speed");
    for label in ["Layer Area", "Units", "Left", "Height"] {
        assert!(has_label(&h, label), "{label}");
    }
    click(&mut h, "Display");
    for label in ["Show Elements", "Labels", "Data", "Frame", "Clip Data to Frame", "Grid on Top of Data"] {
        assert!(has_label(&h, label), "{label}");
    }
    click(&mut h, "Grid on Top of Data");
    click(&mut h, "OK");
    assert!(graph(&h).layers[0].display.grid_on_top);
}

#[test]
fn data_on_top_of_axes_can_be_cancelled_applied_and_undone() {
    let mut h = start(vec![data_file("data-on-top")]);
    let open_display = |h: &mut Harness<'static, ArgosApp>| {
        open_props(h, 0, PropsTab::Plots, None);
        click(h, "Layer 1");
        click(h, "Display");
    };
    open_display(&mut h);
    assert!(!graph(&h).layers[0].display.data_on_top);
    click(&mut h, "Data on Top of Axes");
    assert!(graph(&h).layers[0].display.data_on_top);
    click(&mut h, "Cancel");
    assert!(!graph(&h).layers[0].display.data_on_top);

    open_display(&mut h);
    click(&mut h, "Data on Top of Axes");
    click(&mut h, "Apply");
    click(&mut h, "Data on Top of Axes");
    click(&mut h, "Cancel");
    assert!(graph(&h).layers[0].display.data_on_top, "Cancel keeps the applied value");
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert!(!graph(&h).layers[0].display.data_on_top);
    menu(&mut h, "Edit", "Redo Change graph settings");
    assert!(graph(&h).layers[0].display.data_on_top);
}

/// Origin's Link Axes Scales tab: only for a layer after the first; Straight on the Y side links the
/// Y scale too, and Link to None unlinks the layer without moving it.
#[test]
fn the_link_axes_scales_tab_links_and_unlinks_a_layer_as_origin() {
    let mut h = start(vec![data_file("link-tab")]);
    let (_, g) = window_ids(&h);
    h.state_mut().doc.apply("Double Y", |p| {
        p.add_right_y_layer(g, 0).unwrap();
    });
    let before = graph(&h).layers[1].link.as_ref().unwrap();
    assert_eq!((&before.x, &before.y), (&ScaleLink::Straight, &ScaleLink::None));
    open_props(&mut h, 0, PropsTab::Plots, None);
    click(&mut h, "Layer 1");
    assert!(!has_label(&h, "Link Axes Scales"), "the first layer has nothing to link to");
    click(&mut h, "Layer 2");
    click(&mut h, "Link Axes Scales");
    for label in ["Link to", "Link Axes in Child Layer to Parent", "X Axis Link", "Y Axis Link", "Align", "Custom"] {
        assert!(has_label(&h, label), "{label}");
    }
    h.query_all_by_label("Straight (1 to 1)").nth(1).expect("the Y side").click();
    settle(&mut h);
    click(&mut h, "Apply");
    assert_eq!(graph(&h).layers[1].link.as_ref().unwrap().y, ScaleLink::Straight);
    // Link to None: unlinked, at the same place on the page.
    let on_page = graph(&h).layers[1].frame.within(graph(&h).layers[0].frame);
    h.get_by_value("Layer1").click();
    settle(&mut h);
    h.get(By::new().role(egui::accesskit::Role::Button).label("None")).click();
    settle(&mut h);
    click(&mut h, "OK");
    let after = &graph(&h).layers[1];
    assert_eq!(after.link, None);
    assert!((after.frame.left - on_page.left).abs() < 1e-12 && (after.frame.width - on_page.width).abs() < 1e-12);
}

/// Origin's Stack tab: the Offset radio buttons; Auto chosen here starts with Origin's 8 % gap.
#[test]
fn the_stack_tab_has_origins_offset_choices_and_auto_gap() {
    let mut h = start(vec![data_file("stack-tab")]);
    open_props(&mut h, 0, PropsTab::Plots, None);
    click(&mut h, "Layer 1");
    click(&mut h, "Stack");
    for label in
        ["Offset", "Cumulative", "Incremental", "Constant", "Gap (%)", "Individual", "Keep Proportion of Plot Range"]
    {
        assert!(has_label(&h, label), "{label}");
    }
    assert!(!is_disabled(&h, "Cumulative") && is_disabled(&h, "Show Connect Line on Stacked Column/Bar"));
    h.get(By::new().role(egui::accesskit::Role::RadioButton).label("Auto")).click();
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(graph(&h).layers[0].stack, Stack::Auto { gap_percent: 8.0 });
}

/// Origin's ">>" button hides the Plot Details tree and "<<" brings it back.
#[test]
fn plot_details_hides_and_shows_its_tree_as_origin() {
    let mut h = start(vec![data_file("details-more")]);
    open_props(&mut h, 0, PropsTab::Plots, None);
    assert!(has_label(&h, "Layer 1"));
    click(&mut h, ">>");
    assert!(!has_label(&h, "Layer 1"), "the tree is hidden");
    assert!(has_label(&h, "Size/Speed"), "the tabs stay");
    click(&mut h, "<<");
    assert!(has_label(&h, "Layer 1"));
}

#[test]
fn the_page_node_has_origins_tabs() {
    let mut h = start(vec![data_file("page-tabs")]);
    open_props(&mut h, 0, PropsTab::Page, None);
    for tab in ["Print/Dimensions", "Display", "Legends/Titles", "Text"] {
        assert!(has_label(&h, tab), "{tab}");
    }
    assert!(has_label(&h, "Dimensions") && has_label(&h, "Units") && has_label(&h, "Width"));
    click(&mut h, "Legends/Titles");
    click(&mut h, "Include data plots from all Layers when constructing legend");
    // Origin's page Display tab: lines are cut at axis breaks unless this is ticked (off by default).
    click(&mut h, "Display");
    assert!(!graph(&h).page.style.connect_across_breaks);
    click(&mut h, "Connect line across Axis Break");
    assert!(!graph(&h).page.style.connect_across_missing);
    click(&mut h, "Connect line across Missing Data");
    click(&mut h, "OK");
    assert!(graph(&h).page.style.connect_across_missing);
    assert!(graph(&h).layers.iter().all(|l| l.legend.scope == argos_core::graph::LegendScope::Graph));
    assert!(graph(&h).page.style.connect_across_breaks);
}

#[test]
fn the_plot_details_tree_chooses_a_plot_of_the_second_layer() {
    let mut h = start(vec![data_file("details-tree")]);
    let (_, g) = window_ids(&h);
    h.state_mut().doc.apply("Double Y", |p| {
        p.add_right_y_layer(g, 0).unwrap();
        let graph = p.graph_mut(g).unwrap();
        let moved = graph.layers[0].plots.remove(1);
        graph.layers[1].plots.push(moved);
    });
    let name = project(&h).plot_data_name(&graph(&h).layers[1].plots[0]);
    open_props(&mut h, 0, PropsTab::Plots, None);
    assert_eq!(h.state().graph_props.as_ref().unwrap().layer, 0);
    for entry in ["Layer 1", "Layer 2"] {
        assert!(h.query_by_label(entry).is_some(), "{entry} is in the tree");
    }
    h.get(By::new().role(egui::accesskit::Role::Button).label(name.as_str())).click();
    settle(&mut h);
    let d = h.state().graph_props.as_ref().unwrap();
    assert_eq!((d.layer, d.selected_plot()), (1, 0), "the plot of layer 2 is chosen");
    assert_eq!(d.tab(), PropsTab::Plots);
    // Its Group tab removes it from layer 2 only; Cancel brings it back.
    click(&mut h, "Group");
    click(&mut h, "Remove plot");
    assert!(graph(&h).layers[1].plots.is_empty());
    assert_eq!(graph(&h).layers[0].plots.len(), 1);
    click(&mut h, "Cancel");
    assert_eq!(graph(&h).layers[1].plots.len(), 1, "Cancel restored the plot");
}

#[test]
fn plot_details_opened_for_the_page_and_the_legend_show_those_tabs() {
    let mut h = start(vec![data_file("details-page")]);
    open_props(&mut h, 0, PropsTab::Page, None);
    assert_eq!(h.state().graph_props.as_ref().unwrap().tab(), PropsTab::Page);
    click(&mut h, "Text");
    click(&mut h, "+10 %");
    open_props(&mut h, 0, PropsTab::Legend, None);
    assert_eq!(h.state().graph_props.as_ref().unwrap().tab(), PropsTab::Legend);
    let frame = graph(&h).layers[0].legend.frame;
    click(&mut h, "Draw a frame");
    assert_ne!(graph(&h).layers[0].legend.frame, frame);
}

#[test]
fn a_dropped_data_file_goes_through_the_import_window() {
    let mut h = start(Vec::new());
    let file = data_file("drop");
    h.input_mut().dropped_files.push(egui::DroppedFile { path: Some(file), ..Default::default() });
    settle(&mut h);
    assert!(h.state().import.is_some(), "the import window is open");
    assert_eq!(project(&h).windows.len(), 0, "nothing is imported before the user confirms");
    // The preview shows the detected columns.
    assert!(h.query_by_label("Import B(Y)").is_some());
    click(&mut h, "Import Mode");
    click(&mut h, "Make a graph of each file");
    click(&mut h, "OK");
    assert!(h.state().import.is_none());
    assert_eq!(project(&h).workbooks().count(), 1);
    assert_eq!(project(&h).graphs().count(), 0, "the graph option was switched off");
}

#[test]
fn deleting_a_workbook_removes_its_plots_and_can_be_undone() {
    let mut h = start(vec![data_file("delete")]);
    // The context menu of the workbook in the project explorer.
    right_click(&mut h, "Book1 - sample.csv");
    click(&mut h, "Delete");
    assert_eq!(project(&h).workbooks().count(), 0);
    assert_eq!(project(&h).graphs().next().unwrap().layers[0].plots.len(), 0);
    menu(&mut h, "Edit", "Undo Delete window");
    assert_eq!(project(&h).workbooks().count(), 1);
    assert_eq!(project(&h).graphs().next().unwrap().layers[0].plots.len(), 2);
}

#[test]
fn an_analysis_tool_runs_from_its_window_and_shows_the_result_sheet() {
    let mut h = start(vec![data_file("analysis")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Analyze { book, columns: Vec::new(), kind: AnalysisKind::Integrate }, &ctx);
    settle(&mut h);
    assert!(h.state().analysis.is_some(), "the Integrate window is open");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!(b.sheets.len(), 2);
    assert_eq!(b.sheets[1].name, "Integrate1");
    assert_eq!(b.active_sheet, 1, "the result sheet is shown");
    // Area under "up" (2.5, 4.5, 6.5, 8.5 over t = 1..4) and under "down" (30.5 .. 0.5).
    assert_eq!(b.sheets[1].columns[1].numeric().unwrap(), [16.5, 46.5]);
    assert_eq!(b.sheets[0].columns.len(), 5, "two running-integral columns were added");
    assert_eq!(h.state().doc.undo_label(), Some("Integrate"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!((b.sheets.len(), b.sheets[0].columns.len()), (1, 3), "one undo removes everything the tool added");
}

/// The FFT filter is chosen in the Smooth window's method list; OK adds a smoothed column that
/// equals what argos-calc computes for the same options (the window's own default of 5 points).
#[test]
fn the_fft_filter_is_chosen_in_the_smooth_window_and_runs() {
    let mut h = start(vec![data_file("fft")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Analyze { book, columns: Vec::new(), kind: AnalysisKind::Smooth }, &ctx);
    settle(&mut h);
    // A combo box shows its current choice as its value, not as a label.
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Savitzky-Golay")).click();
    settle(&mut h);
    click(&mut h, "FFT filter");
    // The FFT note appears only once the FFT filter is chosen (the query panics if it is missing).
    grid_text(&h, "The FFT filter keeps frequencies below 1 / (2 dx points); larger values smooth more.");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let smoothed = b.sheet().columns.iter().find(|c| c.comments.contains("FFT filter")).expect("an FFT column");
    let t = column(&h, "A");
    let up = column(&h, "B");
    let options =
        argos_calc::SmoothOptions { method: argos_calc::SmoothMethod::FftFilter, npts: 5, ..Default::default() };
    let want = argos_calc::smooth_xy(&t, &up, &options);
    let got = smoothed.numeric().unwrap();
    assert_eq!(got.len(), want.len());
    for (g, w) in got.iter().zip(&want) {
        assert!((g - w).abs() < 1e-12, "{got:?} vs {want:?}");
    }
}

#[test]
fn a_linear_fit_runs_from_its_window_adds_the_curve_to_the_graph_and_undoes_in_one_step() {
    let mut h = start(vec![data_file("fit")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let plots_before = project(&h).graphs().next().unwrap().layers[0].plots.len();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::Linear }, &ctx);
    settle(&mut h);
    assert!(h.state().fit.is_some(), "the Fit window is open");
    click(&mut h, "Done");
    assert!(h.state().fit.is_none(), "Done closes the window");
    let b = project(&h).workbooks().next().unwrap();
    let names: Vec<&str> = b.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["sample", "FitLinear1", "FitLinear1Stats", "FitCurve1"]);
    assert_eq!(b.active_sheet, 1, "the parameter sheet is shown");
    // "up" is exactly 0.5 + 2t.
    let values = b.sheets[1].column_by_name("Value").unwrap().numeric().unwrap();
    assert!((values[0] - 0.5).abs() < 1e-12 && (values[1] - 2.0).abs() < 1e-12, "{values:?}");
    assert_eq!(project(&h).graphs().next().unwrap().layers[0].plots.len(), plots_before + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Fit"));
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!((b.sheets.len(), b.sheets[0].columns.len()), (1, 3), "one undo removes everything the fit added");
    assert_eq!(project(&h).graphs().next().unwrap().layers[0].plots.len(), plots_before);
}

#[test]
fn the_fit_window_offers_bands_and_iteration_controls() {
    let mut h = start(vec![data_file("fitbands")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::Linear }, &ctx);
    settle(&mut h);
    // The controls are on their pages of the left list and have Origin's defaults.
    click(&mut h, "Advanced");
    h.get_by_label("Maximum iterations");
    h.get_by_label("Confidence level");
    click(&mut h, "Fitted Curves");
    h.get_by_label("Band confidence level");
    click(&mut h, "Confidence and prediction");
    click(&mut h, "Done");
    assert!(h.state().fit.is_none(), "Done closes the window");
    let b = project(&h).workbooks().next().unwrap();
    let curve = b.sheets.iter().find(|s| s.name == "FitCurve1").expect("the curve sheet");
    let names: Vec<&str> = curve.columns.iter().map(|c| c.long_name.as_str()).collect();
    assert!(names.iter().any(|n| n.starts_with("LCL")), "{names:?}");
    assert!(names.iter().any(|n| n.starts_with("UPL")), "{names:?}");
    assert_eq!(curve.columns.len(), 2 + 4, "the curve and four band columns");
}

/// A CSV with X, two decaying columns of one time constant and a weight column.
fn decays_file(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("decays.csv");
    let mut csv = String::from("t,a,b,w\n");
    for i in 0..30 {
        let x = i as f64 * 0.3;
        csv += &format!(
            "{x},{},{},{}\n",
            1.0 + 4.0 * (-x / 2.0).exp() + 0.01 * (7.0 * i as f64).sin(),
            0.5 + 2.0 * (-x / 2.0).exp() + 0.01 * (5.0 * i as f64).sin(),
            1.0 + 0.5 * (3.0 * i as f64).sin().abs()
        );
    }
    std::fs::write(&path, csv).unwrap();
    path
}

#[test]
fn the_fit_window_offers_direct_weighting_and_the_scale_errors_switch() {
    let mut h = start(vec![decays_file("fitdirect")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::Linear }, &ctx);
    settle(&mut h);
    use argos_core::fitting::FitWeighting;
    let request = |h: &Harness<'static, ArgosApp>| h.state().fit.as_ref().unwrap().request_for_test().unwrap();
    assert_eq!((request(&h).weighting, request(&h).scale_errors), (FitWeighting::None, true));
    click(&mut h, "Data Selection");
    h.get_by_label("Direct");
    click(&mut h, "Direct");
    h.get_by_label("Weight column");
    let r = request(&h);
    assert_eq!(r.weighting, FitWeighting::Direct);
    assert!(r.y_error.is_some(), "a weight column is preselected");
    click(&mut h, "Advanced");
    click(&mut h, "Scale Error with sqrt(Reduced Chi-Sqr)");
    assert!(!request(&h).scale_errors, "the box was ticked and is now off");
    assert!(!request(&h).covariance_matrix && !request(&h).correlation_matrix, "off as in Origin");
    click(&mut h, "Covariance Matrix");
    click(&mut h, "Correlation Matrix");
    assert!(request(&h).covariance_matrix && request(&h).correlation_matrix);
    // The weight column w is chosen and the fit runs with the weights from it.
    let w = project(&h).workbooks().next().unwrap().sheets[0].column_by_name("w").unwrap().id;
    h.state_mut().fit.as_mut().unwrap().weight_column_for_test(w);
    assert_eq!(request(&h).y_error, Some(w));
    click(&mut h, "Done");
    assert!(h.state().fit.is_none(), "Done closes the window");
    let b = project(&h).workbooks().next().unwrap();
    assert!(b.sheets.iter().any(|s| s.name == "FitLinear1"), "the fit was written");
}

/// Fit with Mark EC50 on the Graph (T398): a DoseResp fit's new graph gets the EC50 crosshair, in one undo step.
#[test]
fn the_fit_window_marks_the_ec50_of_a_dose_response_fit() {
    let mut text = String::from("logdose,response\n");
    for i in 0..21 {
        let x = -3.0 + 0.2 * f64::from(i);
        let y = 5.0 + 90.0 / (1.0 + 10f64.powf((-1.0 - x) * 1.2)) + 0.3 * (f64::from(i) * 1.7).sin();
        text.push_str(&format!("{x},{y}\n"));
    }
    let mut h = start(vec![csv_file("ec50", "dr", &text)]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::BuiltIn }, &ctx);
    settle(&mut h);
    h.state_mut().fit.as_mut().unwrap().choose_for_test("DoseResp");
    h.state_mut().fit.as_mut().unwrap().mark_ec50_for_test(true);
    settle(&mut h);
    click(&mut h, "Fit");
    assert!(h.state().fit.is_none(), "{:?}", h.state().status);
    // The curve goes on the graph that already shows the data; the marks go with it.
    let g =
        project(&h).graphs().find(|g| g.layers.iter().any(|l| !l.straight_lines.is_empty())).expect("a marked graph");
    let lines = &g.layers.iter().find(|l| !l.straight_lines.is_empty()).unwrap().straight_lines;
    assert_eq!(lines.len(), 2, "the vertical and the horizontal mark");
    assert!((lines[0].value + 1.0).abs() < 0.05 && (lines[1].value - 50.0).abs() < 1.0, "{lines:?}");
}

#[test]
fn the_fit_window_marks_the_ec50_of_each_of_several_dose_response_fits() {
    // T398: two response columns fitted independently; each curve on the graph gets its two marks.
    let mut text = String::from("logdose,response,response2\n");
    for i in 0..21 {
        let x = -3.0 + 0.2 * f64::from(i);
        let wobble = 0.3 * (f64::from(i) * 1.7).sin();
        let y = 5.0 + 90.0 / (1.0 + 10f64.powf((-1.0 - x) * 1.2)) + wobble;
        let y2 = 5.0 + 90.0 / (1.0 + 10f64.powf((0.5 - x) * 1.2)) + wobble;
        text.push_str(&format!("{x},{y},{y2}\n"));
    }
    let mut h = start(vec![csv_file("ec50many", "dr", &text)]);
    let book = project(&h).workbooks().next().unwrap().id;
    let b = project(&h).workbooks().next().unwrap().sheets[0].column_by_name("b").unwrap().id;
    let c = project(&h).workbooks().next().unwrap().sheets[0].column_by_name("response2").unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::BuiltIn }, &ctx);
    settle(&mut h);
    h.state_mut().fit.as_mut().unwrap().choose_for_test("DoseResp");
    h.state_mut().fit.as_mut().unwrap().also_fit_for_test(&[c], None);
    h.state_mut().fit.as_mut().unwrap().mark_ec50_for_test(true);
    settle(&mut h);
    click(&mut h, "Fit");
    assert!(h.state().fit.is_none(), "{:?}", h.state().status);
    let g =
        project(&h).graphs().find(|g| g.layers.iter().any(|l| !l.straight_lines.is_empty())).expect("a marked graph");
    let layer = g.layers.iter().find(|l| !l.straight_lines.is_empty()).unwrap();
    let lines: usize = g.layers.iter().map(|l| l.straight_lines.len()).sum();
    assert_eq!(lines, 4, "two marks for each of the two curves");
    // Each curve's pair of marks sits at its own LOGx0 (-1 and 0.5), in the colour of its fitted curve (the plot
    // of "Fit of <column>", not the data).
    let name_of = |column| project(&h).column(column).unwrap().long_name.clone();
    let fitted_colour = |column| {
        let want = format!("Fit of {}", name_of(column));
        layer
            .plots
            .iter()
            .find(|p| project(&h).column(p.y).is_some_and(|c| c.long_name == want))
            .map(|p| p.line.color)
            .expect("the fitted curve")
    };
    let (cb, cc) = (fitted_colour(b), fitted_colour(c));
    assert_ne!(cb, cc, "the two fitted curves have their own colours");
    let verticals: Vec<_> = layer.straight_lines.iter().filter(|l| l.vertical).collect();
    assert_eq!(verticals.len(), 2, "one vertical mark for each curve");
    for (want, curve) in [(-1.0, cb), (0.5, cc)] {
        let mark = verticals.iter().find(|l| (l.value - want).abs() <= 0.05).unwrap_or_else(|| {
            panic!("no vertical mark at {want}: {:?}", verticals.iter().map(|l| l.value).collect::<Vec<_>>())
        });
        assert_eq!(mark.color, curve, "the mark at {want} takes the colour of its fitted curve");
    }
    // The undo of the fit takes its marks with it.
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert!(!project(&h).graphs().any(|g| g.layers.iter().any(|l| !l.straight_lines.is_empty())));
}

#[test]
fn the_fit_window_fits_several_columns_independently_or_as_a_global_fit() {
    let mut h = start(vec![decays_file("fitglobal")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::BuiltIn }, &ctx);
    settle(&mut h);
    h.state_mut().fit.as_mut().unwrap().choose_for_test("ExpDec1");
    let sheet = &project(&h).workbooks().next().unwrap().sheets[0];
    let b = sheet.column_by_name("b").unwrap().id;
    settle(&mut h);
    click(&mut h, "Data Selection");
    h.get_by_label("Also fit");
    h.state_mut().fit.as_mut().unwrap().also_fit_for_test(&[b], None);
    settle(&mut h);
    h.get_by_label("Multiple datasets");
    h.get_by_label("Global Fit");
    // Global fit: the Parameters tab gets a Shared column.
    h.state_mut().fit.as_mut().unwrap().also_fit_for_test(&[b], Some(&["t1"]));
    settle(&mut h);
    click(&mut h, "Parameters");
    h.get_by_label("Shared");
    click(&mut h, "Done");
    // Done with no iterations of its own writes the starting values; the table is the guess.
    assert!(h.state().fit.is_none());
    let names: Vec<String> = project(&h).workbooks().next().unwrap().sheets.iter().map(|s| s.name.clone()).collect();
    assert!(names.contains(&"FitNLGlobal1".to_string()), "{names:?}");
    assert!(names.contains(&"FitNL1".to_string()) && names.contains(&"FitNL2".to_string()), "{names:?}");
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1, "one undo removes all of it");

    // Independent fits: one set of result sheets per column, no combined table.
    h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::BuiltIn }, &ctx);
    settle(&mut h);
    h.state_mut().fit.as_mut().unwrap().choose_for_test("ExpDec1");
    h.state_mut().fit.as_mut().unwrap().also_fit_for_test(&[b], None);
    click(&mut h, "Fit");
    let names: Vec<String> = project(&h).workbooks().next().unwrap().sheets.iter().map(|s| s.name.clone()).collect();
    assert!(!names.iter().any(|n| n.starts_with("FitNLGlobal")), "{names:?}");
    assert!(names.contains(&"FitNL2".to_string()), "{names:?}");
}

fn sheet_names(h: &Harness<'static, ArgosApp>) -> Vec<String> {
    project(h).workbooks().next().unwrap().sheets.iter().map(|s| s.name.clone()).collect()
}

#[test]
fn linear_fit_with_x_error_asks_for_an_x_error_column_then_fits() {
    let mut h = start(vec![decays_file("fitxerr")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::LinearXError }, &ctx);
    settle(&mut h);
    h.get_by_label("NLFit (Straight line with X error)");
    click(&mut h, "Done");
    assert!(h.state().fit.is_some(), "without an X-error column the window stays open");
    assert!(!h.query_all_by_label_contains("X-error").collect::<Vec<_>>().is_empty());
    // An X-error column right after the Y column is what the fit needs.
    h.state_mut().doc.apply("Add X error", |p| {
        let id = p.new_column_id();
        let ws = &mut p.workbook_mut(book).unwrap().sheets[0];
        let at = ws.column_by_name("B").map(|c| ws.column_index(c.id).unwrap()).unwrap() + 1;
        let name = ws.next_short_name();
        ws.columns
            .insert(at, argos_core::Column::new(id, name, Designation::XError, ColumnData::numeric(vec![0.05; 30])));
    });
    click(&mut h, "Done");
    assert!(h.state().fit.is_none(), "{:?}", h.state().fit.as_ref().map(|d| d.problem_for_test()));
    assert!(sheet_names(&h).contains(&"FitLinear1".to_string()), "{:?}", sheet_names(&h));
}

/// Origin's Computation Method of Linear Fit with X Error (T832): the window offers York, FV and Deming. Deming takes no
/// X-error column and no weights, and the correlation box belongs to York only. The help's methods are not measured.
#[test]
fn the_fit_window_offers_the_computation_method_of_the_straight_line_with_x_error() {
    let mut h = start(vec![decays_file("fitxerrmethod")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::LinearXError }, &ctx);
    settle(&mut h);
    click(&mut h, "Advanced");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("York")).click();
    settle(&mut h);
    assert!(h.query_by_label("Correlation Between X and Y Errors").is_some(), "York has the correlation box");
    click(&mut h, "Deming");
    assert!(h.query_by_label("Correlation Between X and Y Errors").is_none(), "Deming has no correlation box");
    assert!(
        h.query_by_label("Standard Deviation of X").is_some() && h.query_by_label("Standard Deviation of Y").is_some()
    );
    let request = h.state().fit.as_ref().unwrap().request_for_test().unwrap();
    assert_eq!(request.xerr.method, argos_fit::xerr::XErrMethod::Deming);
    assert_eq!((request.weighting, request.x_error), (argos_core::fitting::FitWeighting::None, None));
    // The sheet has no X-error column, and Deming's line needs none: the fit is made.
    click(&mut h, "Done");
    assert!(h.state().fit.is_none(), "{:?}", h.state().fit.as_ref().map(|d| d.problem_for_test()));
    assert!(sheet_names(&h).contains(&"FitLinear1".to_string()), "{:?}", sheet_names(&h));
}

/// Orthogonal Distance Regression in the fit window (T764): the error columns of the sheet are taken, another X-error
/// column can be chosen, and what does not go with it is refused with a message.
#[test]
fn the_fit_window_fits_with_errors_in_x_and_y() {
    let combo = |h: &mut Harness<'static, ArgosApp>, value: &str| {
        h.get(By::new().role(egui::accesskit::Role::ComboBox).value(value)).click();
        settle(h);
    };
    let mut h = start(vec![decays_file("fitodr")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let a = project(&h).workbooks().next().unwrap().sheets[0].column_by_name("B").unwrap().id;
    h.state_mut().doc.apply("Add errors", |p| {
        let ids = [p.new_column_id(), p.new_column_id()];
        let ws = &mut p.workbook_mut(book).unwrap().sheets[0];
        let at = ws.column_index(a).unwrap() + 1;
        for (id, (d, v)) in ids.into_iter().zip([(Designation::XError, 0.1), (Designation::YError, 0.02)]) {
            let name = ws.next_short_name();
            ws.columns.insert(at, argos_core::Column::new(id, name, d, ColumnData::numeric(vec![v; 30])));
        }
    });
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: Some(a), kind: FitKind::BuiltIn }, &ctx);
    settle(&mut h);
    h.state_mut().fit.as_mut().unwrap().choose_for_test("ExpDec1");
    settle(&mut h);
    combo(&mut h, "Levenberg Marquardt");
    click(&mut h, "Orthogonal Distance Regression");
    click(&mut h, "Data Selection");
    // The Y errors of the sheet became the weights, and its X errors are named.
    let shown: Vec<String> = h
        .query_all_by_role(egui::accesskit::Role::ComboBox)
        .map(|n| n.accesskit_node().value().unwrap_or_default())
        .collect();
    assert!(shown.iter().any(|v| v.ends_with("(the sheet's X error)")), "{shown:?}");
    let area = h.ctx.content_rect();
    let list = h.get_by_label("X errors").rect();
    assert!(area.contains_rect(list), "{list:?}");
    let request = h.state().fit.as_ref().unwrap().request_for_test().unwrap();
    assert_eq!((request.weighting, request.x_error), (argos_core::fitting::FitWeighting::Instrumental, None));

    // What does not go with it says so and leaves the window open.
    let rout = "Robust fit, leave out outliers (ROUT)";
    click(&mut h, "Parameters");
    click(&mut h, rout);
    click(&mut h, "Fit");
    let problem = h.state().fit.as_ref().map(|d| d.problem_for_test().unwrap_or_default());
    assert!(problem.as_ref().is_some_and(|p| p.contains("ROUT does not work")), "{problem:?}");
    click(&mut h, rout);
    click(&mut h, "Fit");
    assert!(h.state().fit.is_none());
    let sheet = |h: &Harness<'static, ArgosApp>, name: &str| {
        project(h).workbooks().next().unwrap().sheets.iter().find(|s| s.name == name).cloned().unwrap()
    };
    let ws = sheet(&h, "FitNL1");
    let value = |name: &str| {
        let row = (0..10).find(|r| ws.columns[0].cell_text(*r) == name).unwrap();
        ws.columns[1].numeric().unwrap()[row]
    };
    assert!((value("t1") - 2.0).abs() < 0.02 && (value("A1") - 4.0).abs() < 0.02, "{} {}", value("t1"), value("A1"));
    let stats = sheet(&h, "FitNL1Stats");
    let has = |t: &str| stats.columns.iter().any(|c| (0..15).any(|r| c.cell_text(r) == t));
    assert!(has("Orthogonal Distance Regression"));
}

/// T535: "Mask the outliers" under ROUT masks the outlier cells of the Y column in the same Fit step, so one Undo takes
/// the fit sheets and the masks back together. "1 Iteration" makes a trial on a copy and masks nothing.
#[test]
fn the_fit_window_masks_the_rout_outliers_and_one_undo_takes_them_back() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-routmask-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("outlier.csv");
    let mut csv = String::from("x,y\n");
    for i in 0..60 {
        let x = i as f64 * 0.25;
        let off = if i == 20 { 2.0 } else { 0.0 };
        csv += &format!("{x},{}\n", 2.0 + 3.0 * (-x / 6.0).exp() + 0.01 * (5.0 * x).sin() + off);
    }
    std::fs::write(&path, csv).unwrap();
    let mut h = start(vec![path]);
    let book = project(&h).workbooks().next().unwrap().id;
    let sheets_before = project(&h).workbooks().next().unwrap().sheets.len();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::BuiltIn }, &ctx);
    settle(&mut h);
    h.state_mut().fit.as_mut().unwrap().choose_for_test("ExpDec1");
    settle(&mut h);
    click(&mut h, "Parameters");
    click(&mut h, "Robust fit, leave out outliers (ROUT)");
    click(&mut h, "Mask the outliers");
    let y_masked = |h: &Harness<'static, ArgosApp>| {
        let ws = &project(h).workbooks().next().unwrap().sheets[0];
        ws.column_by_name("y").unwrap().mask.iter().copied().collect::<Vec<usize>>()
    };
    // A trial changes the copy only.
    click(&mut h, "1 Iteration");
    assert!(y_masked(&h).is_empty(), "{:?}", y_masked(&h));
    click(&mut h, "Fit");
    assert!(h.state().fit.is_none());
    assert_eq!(y_masked(&h), vec![20]);
    // One step takes back the fit sheets and the mask together.
    menu(&mut h, "Edit", "Undo Fit");
    assert!(y_masked(&h).is_empty());
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), sheets_before);
}

/// T535: a global, concatenated or surface fit runs no ROUT, so "Mask the outliers" is grey there and asks for no mask,
/// also when it was ticked before.
#[test]
fn mask_the_outliers_is_grey_where_no_rout_runs() {
    let mut h = start(vec![decays_file("fitmaskgrey")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let b = project(&h).workbooks().next().unwrap().sheets[0].column_by_name("b").unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::BuiltIn }, &ctx);
    settle(&mut h);
    h.state_mut().fit.as_mut().unwrap().choose_for_test("ExpDec1");
    settle(&mut h);
    click(&mut h, "Parameters");
    let label = "Mask the outliers";
    let asks = |h: &Harness<'static, ArgosApp>| {
        h.state().fit.as_ref().unwrap().request_for_test().expect("a request").mask_outliers
    };
    assert!(is_disabled(&h, label), "without ROUT");
    click(&mut h, "Robust fit, leave out outliers (ROUT)");
    click(&mut h, label);
    assert!(!is_disabled(&h, label) && asks(&h), "one fit");
    h.state_mut().fit.as_mut().unwrap().also_fit_for_test(&[b], Some(&["t1"]));
    settle(&mut h);
    assert!(is_disabled(&h, label) && !asks(&h), "global");
    h.state_mut().fit.as_mut().unwrap().also_concatenate_for_test(&[b]);
    settle(&mut h);
    assert!(is_disabled(&h, label) && !asks(&h), "concatenated");
    // Independent fits run ROUT for each column.
    h.state_mut().fit.as_mut().unwrap().also_fit_for_test(&[b], None);
    settle(&mut h);
    assert!(!is_disabled(&h, label) && asks(&h), "independent");
    h.state_mut().fit.as_mut().unwrap().choose_for_test("Plane");
    settle(&mut h);
    let request = h.state().fit.as_ref().unwrap().request_for_test();
    assert!(is_disabled(&h, label) && !request.is_some_and(|r| r.mask_outliers), "surface");
}

#[test]
fn multiple_regression_compare_models_and_rank_models_are_in_the_fitting_menu() {
    let mut h = start(vec![decays_file("fitmore")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    let sheet = &project(&h).workbooks().next().unwrap().sheets[0];
    let (t, b, w) = (
        sheet.column_by_name("t").unwrap().id,
        sheet.column_by_name("b").unwrap().id,
        sheet.column_by_name("w").unwrap().id,
    );
    // Multiple Linear Regression: pick the variables, OK writes FitMR1 and its statistics.
    h.state_mut().apply(Action::FitMore { book, column: None, kind: FitMoreKind::Multiple }, &ctx);
    settle(&mut h);
    h.get_by_label("Multiple Linear Regression");
    h.get_by_label("Independent variables (X)");
    h.state_mut().fit_more.as_mut().unwrap().choose_x_for_test(&[t, b, w]);
    click(&mut h, "OK");
    assert!(h.state().fit_more.is_none());
    let names = sheet_names(&h);
    assert!(names.contains(&"FitMR1".to_string()) && names.contains(&"FitMR1Stats".to_string()), "{names:?}");
    // Compare Models.
    h.state_mut().apply(Action::FitMore { book, column: None, kind: FitMoreKind::Compare }, &ctx);
    settle(&mut h);
    h.get_by_label("Model 1");
    h.state_mut().fit_more.as_mut().unwrap().choose_models_for_test("ExpDec1", "Linear");
    click(&mut h, "OK");
    assert!(h.state().fit_more.is_none());
    assert!(sheet_names(&h).contains(&"FitCompare1".to_string()), "{:?}", sheet_names(&h));
    // Rank Models; with fewer than two functions the window stays open and says why.
    h.state_mut().apply(Action::FitMore { book, column: None, kind: FitMoreKind::Rank }, &ctx);
    settle(&mut h);
    h.state_mut().fit_more.as_mut().unwrap().choose_functions_for_test(&["ExpDec1"]);
    click(&mut h, "OK");
    assert!(h.state().fit_more.is_some());
    assert!(h.state().fit_more.as_ref().unwrap().problem_for_test().unwrap().contains("at least two"));
    h.state_mut().fit_more.as_mut().unwrap().choose_functions_for_test(&["ExpDec1", "ExpDec2", "Gauss"]);
    click(&mut h, "OK");
    assert!(h.state().fit_more.is_none());
    assert!(sheet_names(&h).contains(&"FitRank1".to_string()), "{:?}", sheet_names(&h));
    // Each step is one undo.
    let n = sheet_names(&h).len();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(sheet_names(&h).len(), n - 1);
}

/// Analysis > Fitting > Best Subset Selection... (T347): "In every model" for one candidate and the largest number of
/// predictors give a sheet whose every subset has that candidate and at most two predictors; one undo step.
#[test]
fn best_subset_selection_forces_a_predictor_and_limits_the_size_from_its_window() {
    let mut text = String::from("a,b,c,y\n");
    for i in 0..30 {
        let (a, b, c) = (f64::from(i) / 3.0, (f64::from(i) * 1.7).sin(), (f64::from(i) * 0.4).cos() * 2.0);
        text.push_str(&format!("{a},{b},{c},{}\n", 3.0 + 1.5 * a + 0.8 * c + 0.02 * (f64::from(i) * 5.1).sin()));
    }
    let data = csv_file("bestsubsets", "bs", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - bs.csv");
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    let (y, a, b, c) = {
        let sheet = &project(&h).workbooks().next().unwrap().sheets[0];
        let id = |name: &str| sheet.column_by_name(name).unwrap().id;
        (id("y"), id("a"), id("b"), id("c"))
    };
    h.state_mut().apply(Action::FitMore { book, column: Some(y), kind: FitMoreKind::BestSubset }, &ctx);
    settle(&mut h);
    assert!(has_label(&h, "Largest number of predictors") && has_label(&h, "In every model"));
    h.state_mut().fit_more.as_mut().unwrap().choose_x_for_test(&[a, b, c]);
    settle(&mut h);
    // The boxes are drawn in the order of the candidates: the second one is b's.
    h.query_all_by_label("In every model").nth(1).expect("the box of b").click();
    settle(&mut h);
    click(&mut h, "Largest number of predictors");
    click(&mut h, "OK");
    assert!(h.state().fit_more.is_none(), "{:?}", h.state().fit_more.as_ref().and_then(|w| w.problem_for_test()));
    let sheet = project(&h)
        .workbooks()
        .next()
        .unwrap()
        .sheets
        .iter()
        .rev()
        .find(|s| s.name.starts_with("BestSubsets"))
        .expect("the best subsets sheet");
    // The subsets with b and at most two predictors: {b}, {a, b} and {b, c}.
    assert_eq!(sheet.row_count(), 3);
    for r in 0..sheet.row_count() {
        assert!(sheet.columns[0].cell_text(r).contains('b'), "row {r}");
    }
    assert!(sheet.columns[1].numeric().unwrap().iter().all(|k| *k <= 2.0));
    assert_eq!(h.state().doc.undo_label(), Some("Best Subset Selection"));
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert!(!project(&h).workbooks().next().unwrap().sheets.iter().any(|s| s.name.starts_with("BestSubsets")));
}

#[test]
fn the_quick_fits_open_nlfit_with_a_preset_function_and_a_locked_category() {
    let mut h = start(vec![decays_file("fitquick")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    for (kind, title, default, offered) in [
        (
            FitKind::Exponential,
            "Fit Exponential (ExpDec1)",
            "ExpDec1",
            vec!["ExpDec1", "ExpDec2", "ExpDec3", "ExpGrow1"],
        ),
        (
            FitKind::Sigmoidal,
            "Fit Sigmoidal (Boltzmann)",
            "Boltzmann",
            vec!["Boltzmann", "Logistic", "Hill", "DoseResp"],
        ),
        (FitKind::SinglePeak, "Single Peak Fit (Gauss)", "Gauss", vec!["Gauss", "Lorentz"]),
    ] {
        h.state_mut().apply(Action::Fit { book, column: None, kind }, &ctx);
        settle(&mut h);
        h.get_by_label(title);
        let (function, list, quick) = h.state().fit.as_ref().unwrap().function_for_test();
        assert!(quick);
        assert_eq!(function, default);
        let mut list = list;
        list.sort();
        let mut want: Vec<String> = offered.iter().map(|s| s.to_string()).collect();
        want.sort();
        assert_eq!(list, want, "{title}");
        click(&mut h, "Cancel");
        assert!(h.state().fit.is_none());
    }
    // The menu items are no longer greyed.
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::Sigmoidal }, &ctx);
    settle(&mut h);
    click(&mut h, "Done");
    let names: Vec<String> = project(&h).workbooks().next().unwrap().sheets.iter().map(|s| s.name.clone()).collect();
    assert!(names.contains(&"FitNL1".to_string()), "{names:?}");
}

#[test]
fn the_fit_window_has_origins_tabs_pages_and_lower_panel() {
    let mut h = start(vec![data_file("fitpages")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::BuiltIn }, &ctx);
    settle(&mut h);
    // The title names the function; the tabs run along the top, the pages stand at the left of
    // Settings, and the lower panel has its own tabs.
    h.get_by_label("NLFit (Gauss)");
    for tab in ["Settings", "Code", "Parameters", "Bounds"] {
        h.get_by_label(tab);
    }
    for page in
        ["Function Selection", "Data Selection", "Fitted Curves", "Residual Plots", "Find X/Y", "Advanced", "Output"]
    {
        h.get_by_label(page);
    }
    for tab in ["Fit Curve", "Residual", "Formula", "Messages"] {
        h.get_by_label(tab);
    }
    // The Function Selection page holds the Category drop-down, which offers the closed-form fits too.
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Peak Functions")).click();
    settle(&mut h);
    click(&mut h, "Polynomial Fit");
    h.get_by_label("NLFit (Polynomial)");
    h.get_by_label("Order");
    // The Parameters tab lists the parameters of the polynomial; Bounds is greyed for it.
    click(&mut h, "Parameters");
    h.get_by_label("Intercept");
    click(&mut h, "Bounds");
    assert!(h.query_by_label_contains("no bounds").is_some());
    // A nonlinear function brings its parameters to the Bounds tab.
    click(&mut h, "Settings");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Polynomial Fit")).click();
    settle(&mut h);
    click(&mut h, "Peak Functions");
    click(&mut h, "Bounds");
    h.get_by_label("Lower Bounds");
    // Data Selection holds the weights, Fitted Curves the curve options; Code shows the formula.
    click(&mut h, "Settings");
    click(&mut h, "Data Selection");
    h.get_by_label("Weights");
    click(&mut h, "Fitted Curves");
    h.get_by_label("Number of Points");
    h.get_by_label("Use Input Data Range");
    h.get_by_label("Update Legend on Source Graph");
    click(&mut h, "Find X/Y");
    click(&mut h, "Output");
    click(&mut h, "Code");
    assert!(h.query_all_by_label_contains("y = ").count() >= 1);
    // (The data has four points: too few for a peak function, so the rest uses the polynomial.)
    click(&mut h, "Settings");
    click(&mut h, "Function Selection");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Peak Functions")).click();
    settle(&mut h);
    click(&mut h, "Polynomial Fit");
    // The lower panel draws the data and the curve; the Formula tab shows the formula; the arrow folds it.
    let (data, curve, error) = h.state().fit.as_ref().unwrap().preview_for_test().expect("a preview");
    assert!(data >= 4 && curve > 100, "{data} {curve} {error:?}");
    click(&mut h, "Residual");
    assert!(h.query_by_label_contains("Residuals at the values").is_some());
    click(&mut h, "Formula");
    assert!(h.query_by_label_contains("Parameters: ").is_some());
    click(&mut h, "Hide lower panel");
    assert!(h.query_by_label("Fit Curve").is_none(), "the lower panel is folded away");
    click(&mut h, "Show lower panel");
    h.get_by_label("Fit Curve");
    // Fit until converged tries the fit and reports; nothing is written until Fit or Done.
    let before = project(&h).workbooks().next().unwrap().sheets.len();
    click(&mut h, "Fit until converged");
    assert!(h.state().fit.is_some(), "the trial leaves the window open");
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), before, "the trial wrote nothing");
    assert!(!h.state().fit.as_ref().unwrap().log_for_test().is_empty(), "the Messages tab has the report");
    click(&mut h, "Cancel");
    assert!(h.state().fit.is_none());
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), before, "Cancel writes nothing");
}

#[test]
fn fit_finishes_the_iterations_and_writes_done_writes_the_table_as_it_is() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-fitbuttons-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("decay.csv");
    let mut csv = String::from(
        "t,y
",
    );
    for i in 0..20 {
        let x = i as f64 * 0.5;
        csv += &format!(
            "{x},{}
",
            1.0 + 4.0 * (-x / 3.0).exp() + 0.02 * (37.0 * (i + 1) as f64).sin()
        );
    }
    std::fs::write(&path, csv).unwrap();
    let open = |h: &mut Harness<'static, ArgosApp>| {
        let book = project(h).workbooks().next().unwrap().id;
        let ctx = h.ctx.clone();
        h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::BuiltIn }, &ctx);
        settle(h);
        h.state_mut().fit.as_mut().unwrap().choose_for_test("ExpDec1");
        settle(h);
    };
    let sheet_count = |h: &Harness<'static, ArgosApp>| project(h).workbooks().next().unwrap().sheets.len();

    // Fit after one iteration finishes the rest, writes the results and closes, in one undo step.
    let mut h = start(vec![path.clone()]);
    open(&mut h);
    let before = sheet_count(&h);
    click(&mut h, "1 Iteration");
    click(&mut h, "Fit");
    assert!(h.state().fit.is_none(), "Fit closes the window");
    assert_eq!(sheet_count(&h), before + 3, "parameters, statistics and curve sheets");
    let b = project(&h).workbooks().next().unwrap();
    let params = b.sheets.iter().find(|s| s.column_by_name("Value").is_some()).unwrap();
    let t = params.column_by_name("Value").unwrap().numeric().unwrap()[2];
    assert!((t - 3.0).abs() < 0.3, "t1 = {t}: the fit went on to convergence");
    assert_eq!(h.state().doc.undo_label(), Some("Fit"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(sheet_count(&h), before);

    // Done after one iteration writes the values of the table without iterating further.
    let mut h = start(vec![path]);
    open(&mut h);
    click(&mut h, "1 Iteration");
    let one = h.state().fit.as_ref().unwrap().rows_for_test();
    click(&mut h, "Done");
    assert!(h.state().fit.is_none(), "Done closes the window");
    let b = project(&h).workbooks().next().unwrap();
    let params = b.sheets.iter().find(|s| s.column_by_name("Value").is_some()).unwrap();
    let values = params.column_by_name("Value").unwrap().numeric().unwrap().to_vec();
    for (v, r) in values.iter().zip(&one) {
        assert!((v - r.2).abs() <= 1e-9 * r.2.abs().max(1.0), "{v} vs {}", r.2);
    }
}

#[test]
fn the_fit_window_steps_one_iteration_runs_to_convergence_and_reverts() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-fitsteps-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("decay.csv");
    let mut csv = String::from(
        "t,y
",
    );
    for i in 0..20 {
        let x = i as f64 * 0.5;
        csv += &format!(
            "{x},{}
",
            1.0 + 4.0 * (-x / 3.0).exp() + 0.02 * (37.0 * (i + 1) as f64).sin()
        );
    }
    std::fs::write(&path, csv).unwrap();
    let mut h = start(vec![path]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::BuiltIn }, &ctx);
    settle(&mut h);
    h.state_mut().fit.as_mut().unwrap().choose_for_test("ExpDec1");
    settle(&mut h);
    let rows = |h: &Harness<'static, ArgosApp>| h.state().fit.as_ref().unwrap().rows_for_test();
    let start_rows = rows(&h);
    assert_eq!(start_rows.len(), 3);
    assert!(start_rows.iter().all(|r| !r.1), "no starting value typed yet");
    let before = project(&h).workbooks().next().unwrap().sheets.len();

    // One iteration moves the parameters by one step and says so.
    click(&mut h, "1 Iteration");
    let one = rows(&h);
    assert!(one.iter().all(|r| r.1), "the table now holds the values of the iteration");
    assert_ne!(one.iter().map(|r| r.2).collect::<Vec<_>>(), start_rows.iter().map(|r| r.2).collect::<Vec<_>>());
    let msg = h.state().fit.as_ref().unwrap().message_for_test();
    assert!(msg.contains("Iteration 1") || msg.contains("converged"), "{msg}");

    // Fit until converged runs from there until it converges, and keeps the window.
    click(&mut h, "Fit until converged");
    let done = rows(&h);
    let msg = h.state().fit.as_ref().unwrap().message_for_test();
    assert!(msg.contains("converged") && !msg.contains("did not"), "{msg}");
    let t = done.iter().find(|r| r.0 == "t1").unwrap().2;
    assert!((t - 3.0).abs() < 0.3, "t1 = {t}");

    // Revert goes back one press at a time.
    click(&mut h, "Revert");
    assert_eq!(rows(&h), one);
    click(&mut h, "Revert");
    assert_eq!(rows(&h), start_rows);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), before, "nothing was written");
    click(&mut h, "Cancel");
}

/// T15: 1 Iteration goes on with the damping of the press before it, as Origin's NLFit window does, and a
/// change to the table restarts it, also a box ticked and unticked. Data and Origin's table values:
/// `crates/fit/tests/data/nlfit_iterations.json`.
#[test]
fn the_fit_window_carries_the_damping_from_press_to_press_as_origin_does() {
    let file: serde_json::Value =
        serde_json::from_str(include_str!("../../../fit/tests/data/nlfit_iterations.json")).unwrap();
    let numbers =
        |v: &serde_json::Value| -> Vec<f64> { v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect() };
    let dir = std::env::temp_dir().join(format!("argos-app-ui-fitlambda-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for c in file["cases"].as_array().unwrap() {
        let name = c["name"].as_str().unwrap();
        let path = dir.join(format!("{name}.csv"));
        let mut csv = String::from("x,y\n");
        for (x, y) in numbers(&c["x"]).iter().zip(numbers(&c["y"])) {
            csv += &format!("{x},{y}\n");
        }
        std::fs::write(&path, csv).unwrap();
        let mut h = start(vec![path]);
        let book = project(&h).workbooks().next().unwrap().id;
        let ctx = h.ctx.clone();
        let open = |h: &mut Harness<'static, ArgosApp>| {
            h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::BuiltIn }, &ctx);
            settle(h);
            let d = h.state_mut().fit.as_mut().unwrap();
            d.choose_for_test(c["function"].as_str().unwrap());
            d.set_initial_for_test(&numbers(&c["start"]));
            settle(h);
        };
        let check = |h: &mut Harness<'static, ArgosApp>, want: &serde_json::Value, what: &str| {
            click(h, "1 Iteration");
            let got = h.state().fit.as_ref().unwrap().rows_for_test();
            for (row, w) in got.iter().zip(numbers(want)) {
                assert!((row.2 - w).abs() <= 1e-9 * w.abs().max(1.0), "{name} {what}: {got:?} against {want}");
            }
        };

        open(&mut h);
        for (k, want) in c["presses"].as_array().unwrap().iter().enumerate() {
            check(&mut h, want, &format!("press {}", k + 1));
        }
        click(&mut h, "Cancel");

        open(&mut h);
        check(&mut h, &c["presses"][0], "press 1");
        check(&mut h, &c["presses"][1], "press 2");
        for _ in 0..2 {
            h.state_mut().fit.as_mut().unwrap().toggle_fixed_for_test();
            settle(&mut h);
        }
        check(&mut h, &c["after_two_then_edit"][0], "press 3 after the box was ticked and unticked");
        check(&mut h, &c["after_two_then_edit"][1], "press 4 after it");
        click(&mut h, "Cancel");
    }
}

/// T15: the Fit window is not modal, so the sheet can change under it. A change of a fitted value restarts
/// the damping (and ends "converged"): the next press does what a new window does from the same table. A
/// script session of Origin keeps a copy of the data, so this has nothing to copy (`docs/spec/fitting.md`
/// section 3).
#[test]
fn an_edit_of_the_fitted_data_restarts_the_damping_of_the_fit_window() {
    let file: serde_json::Value =
        serde_json::from_str(include_str!("../../../fit/tests/data/nlfit_iterations.json")).unwrap();
    let case = &file["cases"][0];
    let numbers =
        |v: &serde_json::Value| -> Vec<f64> { v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect() };
    let dir = std::env::temp_dir().join(format!("argos-app-ui-fitdata-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("gauss.csv");
    let mut csv = String::from("x,y\n");
    for (x, y) in numbers(&case["x"]).iter().zip(numbers(&case["y"])) {
        csv += &format!("{x},{y}\n");
    }
    std::fs::write(&path, csv).unwrap();

    let open = |h: &mut Harness<'static, ArgosApp>, start: &[f64]| {
        let book = project(h).workbooks().next().unwrap().id;
        let ctx = h.ctx.clone();
        h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::BuiltIn }, &ctx);
        settle(h);
        let d = h.state_mut().fit.as_mut().unwrap();
        d.choose_for_test("Gauss");
        d.set_initial_for_test(start);
        settle(h);
    };
    let press = |h: &mut Harness<'static, ArgosApp>| -> Vec<f64> {
        click(h, "1 Iteration");
        h.state().fit.as_ref().unwrap().rows_for_test().iter().map(|r| r.2).collect()
    };
    let y_column = |h: &Harness<'static, ArgosApp>| project(h).workbooks().next().unwrap().sheets[0].columns[1].id;
    let set_cells = |h: &mut Harness<'static, ArgosApp>| {
        let (column, ctx) = (y_column(h), h.ctx.clone());
        for row in 40..50 {
            h.state_mut().apply(Action::SetCell { column, row, text: "9".into() }, &ctx);
        }
        settle(h);
    };
    let mask = |h: &mut Harness<'static, ArgosApp>| {
        let (column, ctx) = (y_column(h), h.ctx.clone());
        let cells = (40..50).map(|row| argos_core::DataCell { column, row }).collect();
        h.state_mut().apply(Action::DataEdit(crate::actions::DataEdit::Mask { cells, masked: true }), &ctx);
        settle(h);
    };
    type Change<'a> = &'a dyn Fn(&mut Harness<'static, ArgosApp>);
    for (what, change) in [("edited cells", &set_cells as Change), ("masked cells", &mask as Change)] {
        let mut h = start(vec![path.clone()]);
        open(&mut h, &numbers(&case["start"]));
        press(&mut h);
        let two = press(&mut h);
        change(&mut h);
        let kept = press(&mut h);
        click(&mut h, "Cancel");
        // A new window on the changed data from the same table: lambda starts at 1e-3.
        open(&mut h, &two);
        let fresh = press(&mut h);
        click(&mut h, "Cancel");
        assert_eq!(kept, fresh, "{what}");
    }

    // Done after a converged trial makes no iterations, also when the data changed since.
    let mut h = start(vec![path.clone()]);
    open(&mut h, &numbers(&case["start"]));
    click(&mut h, "Fit until converged");
    let table: Vec<f64> = h.state().fit.as_ref().unwrap().rows_for_test().iter().map(|r| r.2).collect();
    set_cells(&mut h);
    click(&mut h, "Done");
    let book = project(&h).workbooks().next().unwrap();
    let written = book.sheets.iter().find(|s| s.name == "FitNL1").unwrap().columns[1].numeric().unwrap().to_vec();
    assert_eq!(written, table);
}

#[test]
fn sorting_and_filtering_a_sheet() {
    let mut h = start(vec![data_file("sort")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let down = project(&h).workbooks().next().unwrap().sheet().column_by_name("C").unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::SortSheet { column: down, descending: false }, &ctx);
    settle(&mut h);
    assert_eq!(column(&h, "C"), [0.5, 10.5, 20.5, 30.5]);
    assert_eq!(column(&h, "A"), [4.0, 3.0, 2.0, 1.0], "rows stay together");
    assert_eq!(h.state().doc.undo_label(), Some("Sort sheet"));

    h.state_mut().apply(Action::FilterRows(book), &ctx);
    settle(&mut h);
    assert!(h.state().filter.is_some());
    h.event(egui::Event::Text("col(A) >= 3".to_string()));
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().filter.is_none());
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!(b.sheets[1].name, "Filter1");
    assert_eq!(b.sheets[1].columns[0].numeric().unwrap(), [4.0, 3.0]);
    assert_eq!(b.active_sheet, 1);
}

#[test]
fn ctrl_z_and_ctrl_shift_z_undo_and_redo() {
    let mut h = start(vec![data_file("keys")]);
    assert_eq!(h.state().doc.undo_label(), Some("Import data"));
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    settle(&mut h);
    assert_eq!(project(&h).windows.len(), 0, "Ctrl+Z undid the import");
    assert_eq!(h.state().doc.redo_label(), Some("Import data"));
    // Ctrl+Y is Origin's key for Nonlinear Curve Fit, so redo is Ctrl+Shift+Z.
    h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z);
    settle(&mut h);
    assert_eq!(project(&h).workbooks().count(), 1, "Ctrl+Shift+Z redid it");
}

#[test]
fn file_export_graphs_opens_the_export_window_and_close_closes_it() {
    let mut h = start(vec![data_file("export")]);
    show_window(&mut h, "Graph1 - sample");
    menu_path(&mut h, &["File", "Export Graphs..."]);
    assert!(h.state().export.is_some(), "the export window is open");
    assert!(h.query_by_label("Apply").is_some());
    // T251: the preview's Image and Graph tabs.
    let tab = |h: &Harness<'static, ArgosApp>| h.state().export.as_ref().unwrap().preview_tab;
    assert_eq!(tab(&h), crate::dialogs::export::PreviewTab::Image);
    h.get_by_label("Export Graphs").get_by_label("Graph").click();
    settle(&mut h);
    assert_eq!(tab(&h), crate::dialogs::export::PreviewTab::Graph);
    click(&mut h, "Cancel");
    assert!(h.state().export.is_none());
}

#[test]
fn file_page_setup_changes_the_project_setup_as_an_undo_step() {
    use argos_core::page_setup::Orientation;
    let mut h = start(vec![data_file("page-setup")]);
    show_window(&mut h, "Graph1 - sample");
    menu_path(&mut h, &["File", "Page Setup..."]);
    assert!(h.state().page_setup.is_some(), "Page Setup is open");
    for label in ["Paper", "Size:", "Orientation", "Portrait", "Landscape", "Margins (inches)", "OK", "Cancel"] {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
    assert_eq!(project(&h).page_setup, argos_core::page_setup::PageSetup::default());
    click(&mut h, "Landscape");
    click(&mut h, "OK");
    assert!(h.state().page_setup.is_none());
    assert_eq!(project(&h).page_setup.orientation, Orientation::Landscape);
    assert_eq!(h.state().doc.undo_label(), Some("Page Setup"));
    // Cancel changes nothing.
    menu_path(&mut h, &["File", "Page Setup..."]);
    click(&mut h, "Portrait");
    click(&mut h, "Cancel");
    assert_eq!(project(&h).page_setup.orientation, Orientation::Landscape);
}

#[test]
fn a_workbooks_page_setup_has_origins_print_boxes_and_its_own_margins() {
    use argos_core::page_setup::{Orientation, PageSetup};
    let mut h = start(vec![data_file("page-setup-sheet")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["File", "Page Setup..."]);
    for label in ["Paper", "Source:", "Portrait", "Landscape", "Header", "Page number", "Margins (inches)"] {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
    assert!(h.query_by_label("Automatic").is_none(), "Origin offers Portrait and Landscape");
    click(&mut h, "Landscape");
    click(&mut h, "Page number");
    click(&mut h, "OK");
    let setup = project(&h).page_setup;
    assert!(setup.sheet.landscape && setup.sheet.page_number && !setup.sheet.header);
    // The graph's own settings are as they were.
    assert_eq!((setup.orientation, setup.margins), (Orientation::Auto, PageSetup::default().margins));
}

#[test]
fn print_preview_of_a_workbook_pages_through_the_sheet() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-print-sheet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("long.csv");
    let mut text = String::from(
        "t,up
",
    );
    for i in 1..=120 {
        text.push_str(&format!(
            "{i},{}
",
            f64::from(i) * 0.5
        ));
    }
    std::fs::write(&path, text).unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - long.csv");
    menu_path(&mut h, &["File", "Print Preview"]);
    assert!(h.state().print_preview.is_some(), "Print Preview is open for the workbook");
    // Letter portrait, 0.25 inch margins: 59 rows under four label rows, so 120 rows are 3 pages.
    assert!(h.query_by_value("Page 1 of 3").is_some());
    assert!(h.query_by_label("Print...").is_some());
    click(&mut h, "Next >");
    assert!(h.query_by_value("Page 2 of 3").is_some());
    assert_eq!(h.state().print_preview.as_ref().unwrap().page(), 1);
    click(&mut h, "Next >");
    click(&mut h, "Next >");
    assert!(h.query_by_value("Page 3 of 3").is_some(), "the last page stays the last");
    click(&mut h, "< Prev");
    assert!(h.query_by_value("Page 2 of 3").is_some());
    // The page picture is drawn: the preview has a texture for the table page.
    click(&mut h, "Close");
    assert!(h.state().print_preview.is_none());
    // Ctrl+P on the workbook stops before the system dialog under test.
    ctrl(&mut h, egui::Key::P);
    assert!(h.state().message.is_none(), "no error box");
    assert!(h.state().status.contains("Printing is skipped"), "{}", h.state().status);
}

#[test]
fn file_print_preview_opens_for_the_active_graph_and_ctrl_p_does_not_reach_a_printer() {
    let mut h = start(vec![data_file("print-preview")]);
    show_window(&mut h, "Graph1 - sample");
    menu_path(&mut h, &["File", "Print Preview"]);
    assert!(h.state().print_preview.is_some(), "Print Preview is open");
    for label in ["Print Preview", "Print...", "Page Setup...", "Close"] {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
    // Its Page Setup button opens Page Setup.
    click(&mut h, "Page Setup...");
    assert!(h.state().page_setup.is_some());
    click(&mut h, "Cancel");
    click(&mut h, "Close");
    assert!(h.state().print_preview.is_none());
    // Ctrl+P runs the print command; under test it stops before the system dialog.
    ctrl(&mut h, egui::Key::P);
    assert!(h.state().message.is_none(), "no error box");
    assert!(h.state().status.contains("Printing is skipped"), "{}", h.state().status);
}

#[test]
fn export_graphs_dialog_has_origins_groups_and_buttons() {
    let mut h = start(vec![data_file("export-layout")]);
    show_window(&mut h, "Graph1 - sample");
    ctrl(&mut h, egui::Key::G);
    assert!(h.state().export.is_some());
    for label in [
        "Export Graphs",
        "Image Type",
        "Select Graph(s)",
        "File Name(s)",
        "Enable Substitution",
        "Path",
        "Overwrite Existing",
        "Graph Theme",
        "Export Settings",
        "Image Size",
        "Image Settings",
        "Auto Preview",
        "Preview",
        "OK",
        "Cancel",
        "Apply",
    ] {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
    click(&mut h, "Cancel");
    assert!(h.state().export.is_none());
}

#[test]
fn export_graphs_file_name_substitution_and_apply_enabling() {
    let mut h = start(vec![data_file("export-apply")]);
    show_window(&mut h, "Graph1 - sample");
    menu_path(&mut h, &["File", "Export Graphs..."]);
    let graph_id = graph(&h).id;
    // The default name is the long name of the graph.
    let name = h.state().export.as_ref().unwrap().name_for(&h.state().doc, graph_id);
    assert_eq!(name, "sample");
    assert!(h.query_by_label(&format!("File will be saved as {name}.png")).is_some());
    assert!(!h.get_by_label("Apply").accesskit_node().is_disabled());
    h.state_mut().export.as_mut().unwrap().set_file_name("fig_<short name>");
    settle(&mut h);
    assert!(h.query_by_label("File will be saved as fig_Graph1.png").is_some());
    h.state_mut().export.as_mut().unwrap().set_file_name("");
    settle(&mut h);
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled(), "no file name, no Apply");
    assert!(h.get_by_label("OK").accesskit_node().is_disabled());
}

#[test]
fn export_graphs_apply_writes_the_file_and_asks_before_replacing_it() {
    let mut h = start(vec![data_file("export-write")]);
    show_window(&mut h, "Graph1 - sample");
    menu_path(&mut h, &["File", "Export Graphs..."]);
    let dir = std::env::temp_dir().join(format!("argos-app-ui-export-out-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    h.state_mut().export.as_mut().unwrap().set_path(&dir);
    settle(&mut h);
    click(&mut h, "Apply");
    let file = dir.join("sample.png");
    let bytes = std::fs::read(&file).expect("Apply wrote the picture");
    assert_eq!(&bytes[1..4], b"PNG");
    assert!(h.state().export.is_some(), "Apply keeps the window open");
    std::fs::write(&file, b"old").unwrap();
    click(&mut h, "Apply");
    assert_eq!(std::fs::read(&file).unwrap(), b"old", "the existing file waits for an answer");
    assert!(h.query_by_label("Replace").is_some());
    click(&mut h, "Replace");
    assert_eq!(&std::fs::read(&file).unwrap()[1..4], b"PNG");
    // OK writes and closes.
    std::fs::remove_file(&file).unwrap();
    click(&mut h, "OK");
    assert!(file.exists());
    assert!(h.state().export.is_none(), "OK closes the window");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn export_graphs_multipage_pdf_writes_all_graphs_into_one_file() {
    let mut h = start(vec![data_file("export-multipage-a"), data_file("export-multipage-b")]);
    assert_eq!(project(&h).graphs().count(), 2);
    show_window(&mut h, "Graph1 - sample");
    menu_path(&mut h, &["File", "Export Graphs..."]);
    let label = "Export as multi-page PDF file";
    assert!(h.query_by_label(label).is_none(), "only offered for PDF");
    h.get_by_value("Portable Network Graphics (*.png)").click();
    settle(&mut h);
    // PDF is below the fold of the type list.
    h.get_by_label("Portable Document Format (*.pdf)").scroll_to_me();
    settle(&mut h);
    click(&mut h, "Portable Document Format (*.pdf)");
    // One graph (Active Page): shown but greyed.
    assert!(h.get_by_label(label).accesskit_node().is_disabled(), "Active Page is one graph");
    h.get_by_value("Active Page").click();
    settle(&mut h);
    click(&mut h, "All Graphs in Project");
    assert!(!h.get_by_label(label).accesskit_node().is_disabled());
    click(&mut h, label);
    assert!(h.query_by_label("File will be saved as sample.pdf (2 pages)").is_some());
    let dir = std::env::temp_dir().join(format!("argos-app-ui-export-multipage-out-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    h.state_mut().export.as_mut().unwrap().set_path(&dir);
    settle(&mut h);
    click(&mut h, "Apply");
    let pdfs: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "pdf"))
        .collect();
    assert_eq!(pdfs, vec![dir.join("sample.pdf")], "one PDF for both graphs");
    let bytes = std::fs::read(&pdfs[0]).unwrap();
    assert!(String::from_utf8_lossy(&bytes).contains("/Count 2"), "two pages");
    assert!(h.state().status.contains("Wrote 2 graphs to"), "{}", h.state().status);
    assert!(h.state().export.is_some(), "Apply keeps the window open");
    click(&mut h, "Cancel");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn export_graphs_psd_picker_writes_rgb_grey_and_indexed_images() {
    let mut h = start(vec![data_file("export-psd")]);
    show_window(&mut h, "Graph1 - sample");
    menu_path(&mut h, &["File", "Export Graphs..."]);
    h.get_by_value("Portable Network Graphics (*.png)").click();
    settle(&mut h);
    click(&mut h, "Photoshop Document (*.psd)");
    assert!(h.query_by_label("File will be saved as sample.psd").is_some());
    assert!(h.query_by_label("Resolution").is_some());
    assert!(h.query_by_label("Color Depth").is_some());
    let dir = std::env::temp_dir().join(format!("argos-app-ui-psd-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    h.state_mut().export.as_mut().unwrap().set_path(&dir);
    let mut current = "24-bit Color";
    for (name, depth, mode) in
        [("rgb", "24-bit Color", 3), ("grey", "8-bit Gray Scale", 1), ("indexed", "256 Colors", 2)]
    {
        if depth != current {
            h.get_by_value(current).click();
            settle(&mut h);
            h.get_all_by_label(depth).last().unwrap().click();
            settle(&mut h);
            current = depth;
        }
        h.state_mut().export.as_mut().unwrap().set_file_name(name);
        settle(&mut h);
        click(&mut h, "Apply");
        let bytes = std::fs::read(dir.join(format!("{name}.psd"))).expect("Apply writes the selected PSD mode");
        assert_eq!(&bytes[..4], b"8BPS");
        assert_eq!(u16::from_be_bytes(bytes[24..26].try_into().unwrap()), mode);
        assert!(h.state().export.is_some(), "Apply keeps the window open");
    }
    click(&mut h, "Cancel");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn export_graphs_tiff_palette_and_compression_choices_write_indexed_files() {
    let mut h = start(vec![data_file("export-tiff-palette")]);
    show_window(&mut h, "Graph1 - sample");
    menu_path(&mut h, &["File", "Export Graphs..."]);
    h.get_by_value("Portable Network Graphics (*.png)").click();
    settle(&mut h);
    click(&mut h, "Tagged Image File Format (*.tif)");
    h.get_by_value("24-bit Color").click();
    settle(&mut h);
    click(&mut h, "256 Colors");
    let dir = std::env::temp_dir().join(format!("argos-app-ui-tiff-palette-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    h.state_mut().export.as_mut().unwrap().set_path(&dir);
    let mut current = "LZW";
    for (name, compression, expected) in [("lzw", "LZW", 5), ("raw", "None", 1), ("packbits", "PackBits", 32773)] {
        if compression != current {
            h.get_by_value(current).click();
            settle(&mut h);
            h.get_all_by_label(compression).last().unwrap().click();
            settle(&mut h);
            current = compression;
        }
        h.state_mut().export.as_mut().unwrap().set_file_name(name);
        settle(&mut h);
        click(&mut h, "Apply");
        let bytes = std::fs::read(dir.join(format!("{name}.tif"))).expect("Apply writes the indexed TIFF");
        let ifd = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        let count = u16::from_le_bytes(bytes[ifd..ifd + 2].try_into().unwrap()) as usize;
        let short_tag = |tag| {
            let at = (0..count)
                .map(|i| ifd + 2 + 12 * i)
                .find(|&at| u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap()) == tag)
                .unwrap();
            u16::from_le_bytes(bytes[at + 8..at + 10].try_into().unwrap())
        };
        assert_eq!(short_tag(262), 3, "palette color");
        assert_eq!(short_tag(258), 8, "one 8-bit index per pixel");
        assert_eq!(short_tag(259), expected, "chosen compression");
    }
    click(&mut h, "Cancel");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn integrate_ranges_runs_from_the_analysis_menu_with_two_ranges() {
    let mut h = start(vec![data_file("ranges")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Mathematics", "Integrate Ranges..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "Add range");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
    let b = project(&h).workbooks().next().unwrap();
    let results = b.sheets.last().unwrap();
    assert_eq!(results.name, "Integrate1");
    // two Y columns times two ranges; each range is the whole X range 1..4
    assert_eq!(results.columns[0].text().unwrap().len(), 4);
    let area = results.columns.iter().find(|c| c.long_name == "Area").unwrap().numeric().unwrap();
    assert_eq!(area, [16.5, 16.5, 46.5, 46.5]);
    assert_eq!(h.state().doc.undo_label(), Some("Integrate ranges"));
}

#[test]
fn subtract_reference_data_runs_from_the_analysis_menu_in_one_undo_step() {
    let mut h = start(vec![data_file("subref-a"), data_file("subref-b")]);
    assert_eq!(project(&h).workbooks().count(), 2);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Data Manipulation", "Subtract Reference Data..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
    // The reference is the "up" column of the other workbook (the first column not used as input).
    let added: Vec<&argos_core::Column> = project(&h)
        .workbooks()
        .flat_map(|b| b.sheet().columns.iter())
        .filter(|c| c.comments.contains("minus reference"))
        .collect();
    assert_eq!(added.len(), 2, "one column for each of the two Y columns");
    assert_eq!(added[0].numeric().unwrap(), [0.0; 4], "up minus up");
    assert_eq!(added[1].numeric().unwrap(), [28.0, 16.0, 4.0, -8.0], "down minus up");
    assert_eq!(h.state().doc.undo_label(), Some("Subtract reference"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert!(project(&h).workbooks().all(|b| b.sheet().columns.len() == 3), "one undo removes both columns");
}

#[test]
fn simple_math_with_a_constant_adds_a_column_for_each_y_column() {
    let mut h = start(vec![data_file("math")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Mathematics", "Simple Curve Math..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    // With no other column to use as reference the operand is the constant, 1 for a start.
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let plus: Vec<&argos_core::Column> = b.sheet().columns.iter().filter(|c| c.comments.contains("plus 1")).collect();
    assert_eq!(plus.len(), 2);
    assert_eq!(plus[0].numeric().unwrap(), [3.5, 5.5, 7.5, 9.5]);
    assert_eq!(h.state().doc.undo_label(), Some("Curve math"));
}

#[test]
fn simple_column_math_adds_ten_into_the_input_columns_as_origin() {
    let mut h = start(vec![data_file("colmath")]);
    show_window(&mut h, "Book1 - sample.csv");
    let before: Vec<Vec<f64>> =
        project(&h).workbooks().next().unwrap().sheet().columns.iter().map(|c| c.numeric().unwrap().to_vec()).collect();
    menu_path(&mut h, &["Analysis", "Mathematics", "Simple Column Math..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    // Origin's defaults: Add, the constant 10, the result written back into each input column.
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!(b.sheet().columns.len(), before.len(), "no new columns");
    let changed: Vec<usize> =
        (0..before.len()).filter(|&i| b.sheet().columns[i].numeric().unwrap() != before[i]).collect();
    assert_eq!(changed.len(), 2, "both Y columns");
    for i in changed {
        let want: Vec<f64> = before[i].iter().map(|v| v + 10.0).collect();
        assert_eq!(b.sheet().columns[i].numeric().unwrap(), want);
    }
    assert_eq!(h.state().doc.undo_label(), Some("Column math"));
    // Writing into its own input cannot follow it: no column is marked as a linked result.
    assert!(b.sheet().columns.iter().all(|c| c.analysis.is_none()), "the default run is not linked");
}

#[test]
fn deconvolution_and_stft_open_from_signal_processing_and_write_a_new_sheet() {
    let mut h = start(vec![data_file("deconv")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "Deconvolution..."]);
    assert!(h.state().analysis.is_some(), "the Deconvolution window is open");
    // The response is the first Y column. Origin's defaults (T292): Linear keeps N - m + 1 values (one,
    // the signals being as long as the response) and Normalize scales by the response's norm.
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let sheet = b.sheets.iter().find(|s| s.name.starts_with("Deconvolution")).expect("a result sheet");
    assert_eq!(sheet.columns.len(), 4, "X and Y for each of the two inputs");
    let impulse = sheet.columns[1].numeric().unwrap();
    let norm = (2.5f64 * 2.5 + 4.5 * 4.5 + 6.5 * 6.5 + 8.5 * 8.5).sqrt();
    assert!(impulse.len() == 1 && (impulse[0] - norm).abs() < 1e-9, "{impulse:?}");

    // STFT's default window has 256 points and overlap 128 (Origin's): 600 samples give segments at 0, 128
    // and 256, each with 129 frequencies.
    let dir = std::env::temp_dir().join(format!("argos-app-ui-stft-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("long.csv");
    let text: String = (0..600)
        .map(|i| {
            format!(
                "{i},{}
",
                (0.4 * f64::from(i)).sin()
            )
        })
        .collect();
    std::fs::write(
        &path,
        format!(
            "t,y
{text}"
        ),
    )
    .unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - long.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "STFT..."]);
    assert!(h.state().analysis.is_some(), "the STFT window is open");
    let graphs_before = project(&h).graphs().count();
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let sheet = b.sheets.iter().find(|s| s.name.starts_with("STFT")).expect("a result sheet");
    assert_eq!(sheet.columns.len(), 4, "frequency and three segments");
    assert_eq!(sheet.columns[0].numeric().unwrap().len(), 129);
    assert_eq!(h.state().doc.undo_label(), Some("STFT"));
    // T292: the matrix option is ticked by default, so the window also writes the matrix book (frequencies by
    // segments) and its heat map, all in the one undo step.
    let book = project(&h).matrix_books().next().expect("a matrix book");
    assert_eq!((book.sheets[0].rows, book.sheets[0].cols), (129, 3));
    assert_eq!(project(&h).graphs().count(), graphs_before + 1, "the heat map");
    menu(&mut h, "Edit", "Undo STFT");
    assert_eq!(project(&h).matrix_books().count(), 0, "the matrix book goes with the sheet");
    assert_eq!(project(&h).graphs().count(), graphs_before, "and the heat map");
    assert!(project(&h).workbooks().next().unwrap().sheets.iter().all(|s| !s.name.starts_with("STFT")));
}

/// A 600-sample sine in its own folder, long enough for STFT's default 256-point window (T292).
fn long_sine_file(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("long.csv");
    let mut text = String::from("t,y\n");
    for i in 0..600 {
        text.push_str(&format!("{i},{}\n", (0.4 * f64::from(i)).sin()));
    }
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn auto_apply_is_not_offered_while_stft_makes_a_matrix() {
    // T292: with the matrix and heat map ticked each run adds a matrix book and a graph, so an option change must
    // not run it; unticked, it is offered again.
    let mut h = start(vec![long_sine_file("stft-auto")]);
    show_window(&mut h, "Book1 - long.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "STFT..."]);
    assert!(h.state().analysis.is_some(), "the STFT window is open");
    assert!(is_disabled(&h, "Auto Apply"), "the matrix is ticked by default, so Auto Apply is not offered");
    click(&mut h, "Matrix and heat map (as Origin)");
    settle(&mut h);
    assert!(!is_disabled(&h, "Auto Apply"), "offered again once the matrix is unticked");
    click(&mut h, "Matrix and heat map (as Origin)");
    settle(&mut h);
    assert!(is_disabled(&h, "Auto Apply"), "not offered once it is ticked again");
}

#[test]
fn stft_apply_then_ok_writes_one_matrix_book_and_one_heat_map() {
    // T292: OK straight after Apply with nothing changed reuses the Apply run; it must not write the matrix again.
    let mut h = start(vec![long_sine_file("stft-apply")]);
    show_window(&mut h, "Book1 - long.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "STFT..."]);
    let graphs_before = project(&h).graphs().count();
    click(&mut h, "Apply");
    settle(&mut h);
    assert_eq!(project(&h).matrix_books().count(), 1, "Apply writes the matrix book");
    assert_eq!(project(&h).graphs().count(), graphs_before + 1, "and its heat map");
    click(&mut h, "OK");
    settle(&mut h);
    assert_eq!(project(&h).matrix_books().count(), 1, "OK after Apply adds no second matrix book");
    assert_eq!(project(&h).graphs().count(), graphs_before + 1, "nor a second heat map");
    let sheets = project(&h).workbooks().next().unwrap().sheets.iter().filter(|s| s.name.starts_with("STFT")).count();
    assert_eq!(sheets, 1, "nor a second STFT sheet");
}

#[test]
fn convolution_and_correlation_open_from_signal_processing_and_write_a_new_sheet() {
    for (item, prefix, rows) in [("Convolution...", "Convolution", 7), ("Correlation...", "Correlation", 7)] {
        let mut h = start(vec![data_file("signal")]);
        show_window(&mut h, "Book1 - sample.csv");
        menu_path(&mut h, &["Analysis", "Signal Processing", item]);
        assert!(h.state().analysis.is_some(), "the {item} window is open");
        // The first Y column is the second signal (an input may be used: autocorrelation).
        click(&mut h, "OK");
        let b = project(&h).workbooks().next().unwrap();
        let sheet = b.sheets.iter().find(|s| s.name.starts_with(prefix)).expect("a result sheet");
        assert_eq!(sheet.columns.len(), 4, "X and Y for each of the two inputs");
        assert_eq!(sheet.columns[1].numeric().unwrap().len(), rows, "4 + 4 - 1 values");
    }
}

#[test]
fn fft_opens_from_signal_processing_and_writes_a_spectrum_sheet() {
    let mut h = start(vec![data_file("fft-second")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "FFT", "FFT..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let sheet = b.sheets.iter().find(|s| s.name.starts_with("FFT")).expect("a result sheet");
    assert_eq!(sheet.columns.len(), 16, "eight columns for each of the two inputs");
    assert_eq!(sheet.columns[0].long_name, "Frequency");
    assert_eq!(h.state().doc.undo_label(), Some("FFT"));
}

#[test]
fn ifft_opens_from_signal_processing_and_takes_the_next_column_as_the_imaginary_part() {
    let mut h = start(vec![data_file("ifft")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "FFT", "IFFT..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let sheet = b.sheets.iter().find(|s| s.name.starts_with("IFFT")).expect("a result sheet");
    // T765: the imaginary part is not a signal of its own, as in the FFT window.
    assert_eq!(sheet.columns.len(), 5, "the imaginary part is not a signal of its own");
    // The column right after the first input is the imaginary part.
    assert_eq!(sheet.columns[1].comments, "IFFT of B + i C");
}

/// T765: without the imaginary part from the other column, both columns are signals of their own.
#[test]
fn ifft_without_an_imaginary_part_inverts_both_columns() {
    let mut h = start(vec![data_file("ifft")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "FFT", "IFFT..."]);
    click(&mut h, "The input is the real part; imaginary part from");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let sheet = b.sheets.iter().find(|s| s.name.starts_with("IFFT")).expect("a result sheet");
    assert_eq!(sheet.columns.len(), 10, "five columns for each of the two inputs");
}

/// T765: the imaginary part of the signal, a graph on request, and an inverse that undoes the window of the FFT.
#[test]
fn a_complex_signal_goes_through_fft_and_back() {
    let window = |h: &mut Harness<'static, ArgosApp>, name: &str| {
        h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Rectangle")).click();
        settle(h);
        click(h, name);
    };
    let mut h = start(vec![data_file("fft-complex")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "FFT", "FFT..."]);
    click(&mut h, "The input is the real part; imaginary part from");
    window(&mut h, "Hamming");
    h.get_by_label("Amplitude/Phase").scroll_to_me();
    settle(&mut h);
    click(&mut h, "Amplitude/Phase");
    let graphs = project(&h).graphs().count();
    click(&mut h, "OK");
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    let b = project(&h).workbooks().next().unwrap().clone();
    let at = b.sheets.iter().position(|s| s.name.starts_with("FFT")).expect("a result sheet");
    let sheet = &b.sheets[at];
    assert_eq!(sheet.columns.len(), 8, "the imaginary part is not a signal of its own");
    assert_eq!(sheet.columns[1].comments, "FFT of B + i C");
    let n = b.sheets[0].columns[1].numeric().unwrap().len();
    assert_eq!(sheet.columns[1].numeric().unwrap().len(), n, "two-sided");

    show_window(&mut h, "Book1 - sample.csv");
    click(&mut h, &sheet.name);
    menu_path(&mut h, &["Analysis", "Signal Processing", "FFT", "IFFT..."]);
    let undo = "Undo the window of the FFT";
    assert!(h.get_by_label(undo).accesskit_node().is_disabled(), "there is no window to undo yet");
    window(&mut h, "Hamming");
    h.get_by_label(undo).scroll_to_me();
    settle(&mut h);
    click(&mut h, undo);
    click(&mut h, "OK");
    let p = project(&h);
    let back =
        p.workbooks().next().unwrap().sheets.iter().find(|s| s.name.starts_with("IFFT")).expect("a result sheet");
    assert_eq!(back.columns[1].comments, "IFFT of B + i C, Hamming window undone");
    for i in [1, 2] {
        let (got, want) = (back.columns[i].numeric().unwrap(), b.sheets[0].columns[i].numeric().unwrap());
        assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-12 * b.abs().max(1.0)), "{got:?} vs {want:?}");
    }
}

#[test]
fn decimation_opens_from_signal_processing_and_writes_the_kept_points_to_a_new_sheet() {
    let mut h = start(vec![data_file("decimate")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "Decimation..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let sheet = b.sheets.iter().find(|s| s.name.starts_with("Decimate")).expect("a result sheet");
    assert_eq!(sheet.columns.len(), 4, "X and Y for each of the two inputs");
    assert_eq!(sheet.columns[0].numeric().unwrap(), [1.0, 3.0], "every second row");
    assert_eq!(sheet.columns[1].numeric().unwrap(), [2.5, 6.5]);
    assert_eq!(h.state().doc.undo_label(), Some("Decimation"));
}

/// Opens Analysis > Signal Processing > Wavelet > `item` on a fresh sample sheet (4 rows) and presses OK.
fn run_wavelet_item(item: &str) -> Harness<'static, ArgosApp> {
    let mut h = start(vec![data_file(&format!("wavelet-{}", item.trim_end_matches('.')))]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "Wavelet", item]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{item} ran and closed its window");
    h
}

#[test]
fn wavelet_decompose_and_reconstruct_open_from_signal_processing_and_write_their_sheets() {
    let h = run_wavelet_item("Decompose...");
    let b = project(&h).workbooks().next().unwrap();
    let sheet = b.sheets.iter().find(|s| s.name.starts_with("DWT")).expect("a result sheet");
    let names: Vec<&str> = sheet.columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(
        names,
        ["DWT_CA1", "DWT_CD1", "DWT_CA2", "DWT_CD2"],
        "two coefficient columns for each of the two inputs"
    );
    assert_eq!(sheet.columns[0].numeric().unwrap().len(), 2, "four rows give two coefficients");
    assert_eq!(sheet.columns[0].comments, "Approx Coeff of Haar dwt on B");
    assert_eq!(h.state().doc.undo_label(), Some("Wavelet decomposition"));

    // The first column of the sample sheet, t = 1..4, is the "detail" of the reconstruction of B.
    let h = run_wavelet_item("Reconstruction...");
    let b = project(&h).workbooks().next().unwrap();
    let sheet = b.sheets.iter().find(|s| s.name.starts_with("IDWT")).expect("a result sheet");
    assert_eq!(sheet.columns[0].long_name, "IDWT_Result1");
    assert_eq!(sheet.columns[0].numeric().unwrap().len(), 8, "four coefficients give eight points");
    assert_eq!(h.state().doc.undo_label(), Some("Wavelet reconstruction"));
}

#[test]
fn wavelet_denoise_and_smooth_open_from_signal_processing_and_write_their_sheets() {
    let h = run_wavelet_item("Denoise...");
    let b = project(&h).workbooks().next().unwrap();
    let sheet = b.sheets.iter().find(|s| s.name.starts_with("WTDenoise")).expect("a result sheet");
    assert_eq!(sheet.columns[1].long_name, "Denoised Y1");
    assert_eq!(sheet.columns[1].comments, "1 level(s) 50% threshold Haar denoise of B");
    assert_eq!(sheet.columns[1].numeric().unwrap().len(), 4);
    assert_eq!(h.state().doc.undo_label(), Some("Wavelet denoising"));

    let h = run_wavelet_item("Smooth...");
    let b = project(&h).workbooks().next().unwrap();
    let sheet = b.sheets.iter().find(|s| s.name.starts_with("WTSmooth")).expect("a result sheet");
    assert_eq!(sheet.columns[1].long_name, "WT Smooth Y1");
    assert_eq!(h.state().doc.undo_label(), Some("Wavelet smoothing"));
}

#[test]
fn multi_scale_dwt_opens_from_signal_processing_and_writes_the_approximation_and_details() {
    // Level 1 on the four points of each input: one approximation and one detail column per input (T803).
    let h = run_wavelet_item("Multi-Scale DWT...");
    let b = project(&h).workbooks().next().unwrap();
    let sheet = b.sheets.iter().find(|s| s.name.starts_with("MDWT")).expect("a result sheet");
    assert_eq!(sheet.columns[0].long_name, "CA1");
    assert_eq!(sheet.columns[1].long_name, "CD1");
    assert!(sheet.columns.iter().all(|c| c.numeric().unwrap().len() == 2));
    assert_eq!(h.state().doc.undo_label(), Some("Multi-scale wavelet decomposition"));
}

#[test]
fn continuous_wavelet_opens_from_signal_processing_and_writes_its_coefficient_sheet() {
    // The first Y column of the sample sheet (2.5, 4.5, 6.5, 8.5; scales 2, 4, 6, 8) serves as the scales.
    let h = run_wavelet_item("Continuous Wavelet...");
    let b = project(&h).workbooks().next().unwrap();
    let sheet = b.sheets.iter().find(|s| s.name == "CWTResults1").expect("Origin's result sheet");
    assert_eq!(sheet.columns.len(), 8, "four scales for each of the two inputs");
    assert!(sheet.columns.iter().all(|c| c.numeric().unwrap().len() == 4));
    assert!(sheet.columns[0].comments.starts_with("cwt of "), "{}", sheet.columns[0].comments);
    assert_eq!(h.state().doc.undo_label(), Some("Continuous wavelet transform"));
}

#[test]
fn continuous_wavelet_pseudo_frequency_and_coefficient_matrix_write_their_outputs() {
    // The two check boxes of Continuous Wavelet (T803): a Pseudo-Frequency column in the scale sheet and a
    // matrix book with its heat map, in the same undo step as the coefficient sheet.
    let mut h = start(vec![data_file("wavelet-cwt-outputs")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "Wavelet", "Continuous Wavelet..."]);
    click(&mut h, "Use Pseudo-Frequency");
    click(&mut h, "Coefficient Matrix");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "Continuous Wavelet ran and closed its window");
    let p = project(&h);
    let b = p.workbooks().next().unwrap();
    assert!(
        b.sheets.iter().any(|s| s.columns.iter().any(|c| c.long_name == "Pseudo-Frequency")),
        "the pseudo-frequency column is in the scale sheet"
    );
    assert_eq!(p.matrix_books().count(), 1, "one matrix book");
    assert_eq!(h.state().doc.undo_label(), Some("Continuous wavelet transform"));
}

#[test]
fn continuous_wavelet_apply_then_ok_makes_one_pseudo_column_one_matrix_and_one_graph() {
    // T803: Apply runs the outputs once; OK after it with the same options adds nothing more.
    let mut h = start(vec![data_file("wavelet-cwt-outputs")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "Wavelet", "Continuous Wavelet..."]);
    click(&mut h, "Use Pseudo-Frequency");
    click(&mut h, "Coefficient Matrix");
    click(&mut h, "Apply");
    assert!(h.state().analysis.is_some(), "Apply keeps the window open");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes it");
    let p = project(&h);
    let pseudo = p
        .workbooks()
        .flat_map(|b| b.sheets.iter())
        .flat_map(|s| s.columns.iter())
        .filter(|c| c.long_name == "Pseudo-Frequency")
        .count();
    assert_eq!(pseudo, 1, "one pseudo-frequency column");
    assert_eq!(p.matrix_books().count(), 1, "one matrix book");
    assert_eq!(h.state().doc.undo_label(), Some("Continuous wavelet transform"));
}

#[test]
fn auto_apply_is_not_offered_while_continuous_wavelet_makes_an_output() {
    // T803: each run adds a column, or a matrix and a graph, so an option change must not run it.
    for output in ["Use Pseudo-Frequency", "Coefficient Matrix"] {
        let mut h = start(vec![data_file("wavelet-cwt-auto")]);
        show_window(&mut h, "Book1 - sample.csv");
        menu_path(&mut h, &["Analysis", "Signal Processing", "Wavelet", "Continuous Wavelet..."]);
        assert!(!is_disabled(&h, "Auto Apply"));
        click(&mut h, "Auto Apply");
        settle(&mut h);
        let sheets = |h: &Harness<'static, ArgosApp>| project(h).workbooks().next().unwrap().sheets.len();
        assert_eq!(sheets(&h), 2, "Auto Apply ran it without an output");
        let before = project(&h).clone();
        click(&mut h, output);
        settle(&mut h);
        assert!(is_disabled(&h, "Auto Apply"), "{output}");
        h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Morlet")).click();
        settle(&mut h);
        click(&mut h, "MexHat");
        settle(&mut h);
        assert!(project(&h) == &before, "{output}: ticking it and changing an option run nothing");
        click(&mut h, output);
        settle(&mut h);
        assert!(!is_disabled(&h, "Auto Apply"), "{output}: offered again without it");
    }
}

#[test]
fn fft_filters_open_from_signal_processing_and_add_a_column_per_input() {
    let mut h = start(vec![data_file("fftfilter")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "FFT Filters..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let added = b.sheet().columns.iter().filter(|c| c.comments.starts_with("FFT low pass filter of")).count();
    assert_eq!(added, 2);
    assert_eq!(h.state().doc.undo_label(), Some("FFT filter"));
}

/// A sheet of 60 rows (X 0..59, two signals), enough for the default FIR order.
fn long_data_file(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sample.csv");
    let mut text = String::from("t,up,down\n");
    for i in 0..60 {
        let t = f64::from(i);
        text += &format!("{t},{},{}\n", (t * 0.05).sin() + 2.0, (t * 2.0).sin());
    }
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn iir_filter_opens_from_signal_processing_and_adds_a_column_per_input() {
    let mut h = start(vec![data_file("iirfilter")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "IIR Filter..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let added =
        b.sheet().columns.iter().filter(|c| c.comments.starts_with("Butterworth low pass IIR filter of")).count();
    assert_eq!(added, 2);
    assert_eq!(h.state().doc.undo_label(), Some("IIR filter"));
}

#[test]
fn fir_filter_opens_from_signal_processing_and_adds_a_column_per_input() {
    let mut h = start(vec![long_data_file("firfilter")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "FIR Filter..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let added =
        b.sheet().columns.iter().filter(|c| c.comments.starts_with("Hamming window low pass FIR filter of")).count();
    assert_eq!(added, 2);
    assert_eq!(h.state().doc.undo_label(), Some("FIR filter"));
}

#[test]
fn envelope_opens_from_signal_processing_and_puts_its_curves_in_a_new_sheet() {
    // Two peaks and two troughs with the default two points on each side.
    let dir = std::env::temp_dir().join(format!("argos-app-ui-envelope-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sample.csv");
    let mut text = String::from(
        "t,up,down
",
    );
    for i in 0..30 {
        let t = f64::from(i);
        text += &format!(
            "{t},{},{}
",
            (t * 0.7).sin() + t * 0.05,
            (t * 0.7).cos()
        );
    }
    std::fs::write(&path, text).unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "Envelope..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!(b.sheets.len(), 2, "the envelopes are in a new sheet");
    let names: Vec<_> = b.sheets[1].columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names, ["Envelope X 1", "Envelope Y 1", "Envelope X 1", "Envelope Y 1"]);
    assert_eq!(h.state().doc.undo_label(), Some("Envelope"));
}

#[test]
fn coherence_opens_from_signal_processing_and_writes_a_new_sheet() {
    let mut h = start(vec![data_file("coherence")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "Coherence..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let sheet = b.sheets.iter().find(|s| s.name.starts_with("Coherence")).expect("a result sheet");
    assert_eq!(sheet.columns.len(), 4, "frequency and coherence for each of the two inputs");
    // Origin's defaults: FFT length 256, so 129 frequencies; the 4 points are one segment.
    assert_eq!(sheet.columns[1].numeric().unwrap().len(), 129);
    assert_eq!(h.state().doc.undo_label(), Some("Coherence"));
}

#[test]
fn trace_interpolation_opens_from_mathematics_and_writes_a_sheet_with_its_own_x() {
    let mut h = start(vec![data_file("traceinterp")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Mathematics", "Trace Interpolation..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "OK");
    // T326: as Origin's interp1trace, an X and a Y column for each input at the end of the input sheet.
    let b = project(&h).workbooks().next().unwrap();
    let added: Vec<&argos_core::Column> =
        b.sheets[0].columns.iter().filter(|c| c.long_name.starts_with("Interpolated")).collect();
    assert_eq!(added.len(), 4, "an X and a Y column for each of the two inputs");
    assert_eq!(added[0].long_name, "InterpolatedX1");
    assert_eq!(added[0].numeric().unwrap().len(), 100, "Origin's default number of points");
    assert!(added[1].comments.starts_with("Linear trace interp of"));
    assert_eq!(h.state().doc.undo_label(), Some("Trace interpolation"));
}

#[test]
fn hilbert_transform_opens_from_signal_processing_and_adds_a_column_per_input() {
    let mut h = start(vec![data_file("hilbert")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Signal Processing", "Hilbert Transform..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let added = b.sheet().columns.iter().filter(|c| c.comments.starts_with("Hilbert transform of")).count();
    assert_eq!(added, 2);
    assert_eq!(h.state().doc.undo_label(), Some("Hilbert transform"));
}

#[test]
fn level_crossing_opens_from_mathematics_and_lists_the_crossings() {
    let mut h = start(vec![data_file("levelx")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Mathematics", "Level Crossing..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!(b.sheets.len(), 1, "Origin writes into the input sheet");
    let names: Vec<&str> = b.sheet().columns.iter().map(|c| c.long_name.as_str()).collect();
    assert!(names.contains(&"CrossingX1") && names.contains(&"CrossingX2"), "one per input: {names:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Level crossing"));
}

/// Origin's `levelcrossing` numbers for this curve at Y = 1.5, with the optional direction and row
/// columns beside the crossing X values.
#[test]
fn level_crossing_matches_origins_numbers_and_optional_outputs() {
    let data = csv_file("levelcross", "wave", "x,y\n0,0\n1,2\n2,4\n3,1\n4,-1\n5,-2\n6,1\n7,1\n8,3\n9,0.5\n10,2\n");
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - wave.csv");
    menu_path(&mut h, &["Analysis", "Mathematics", "Level Crossing..."]);
    h.state_mut().analysis.as_mut().unwrap().set_crossing_level(1.5);
    click(&mut h, "Also output directions, X indices and Y crossing values");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let ws = b.sheet();
    let col = |name: &str| ws.columns.iter().find(|c| c.long_name == name).unwrap_or_else(|| panic!("no {name}"));
    assert_eq!(col("CrossingX1").comments, "X values of Y= 1.5 Level Crossing of B");
    let x = col("CrossingX1").numeric().unwrap();
    let want = [0.75, 2.833_333_333_333_333_5, 7.25, 8.6, 9.666_666_666_666_666];
    assert!(x.len() == 5 && x.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-12), "{x:?}");
    assert_eq!(col("Directions1").numeric().unwrap(), [1.0, -1.0, 1.0, -1.0, 1.0]);
    assert_eq!(col("X Indices1").numeric().unwrap(), [2.0, 4.0, 8.0, 10.0, 11.0]);
}

fn date_file(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("icp.csv");
    std::fs::write(&path, "Time,Cu\n2026-11-11 13:45:10,1.5\n2026-11-11 13:50:15,2.5\n2026-11-11 13:55:20,3.5\n")
        .unwrap();
    path
}

#[test]
fn the_import_window_imports_dates_as_numbers_or_keeps_them_as_text() {
    use argos_core::format::NumberFormat;
    // Default: a date column with a date-time format, shown as text in the cells.
    let mut h = start(Vec::new());
    h.input_mut().dropped_files.push(egui::DroppedFile { path: Some(date_file("dates")), ..Default::default() });
    settle(&mut h);
    click(&mut h, "OK");
    let book = project(&h).workbooks().next().unwrap();
    let col = book.sheet().column_by_name("A").unwrap();
    assert!(matches!(col.format, NumberFormat::DateTime(..)));
    assert_eq!(col.cell_text(0), "2026-11-11 13:45:10");
    // Keep as text: the same file arrives as text cells.
    let mut h = start(Vec::new());
    h.input_mut().dropped_files.push(egui::DroppedFile { path: Some(date_file("dates-text")), ..Default::default() });
    settle(&mut h);
    click(&mut h, "Miscellaneous");
    click(&mut h, "Keep as text");
    click(&mut h, "OK");
    let book = project(&h).workbooks().next().unwrap();
    let col = book.sheet().column_by_name("A").unwrap();
    assert!(col.numeric().is_none());
    assert_eq!(col.cell_text(0), "2026-11-11 13:45:10");
}

#[test]
fn column_properties_switch_a_date_time_column_to_a_date_only_format() {
    use argos_core::datetime::DatePattern;
    use argos_core::format::NumberFormat;
    let mut h = start(Vec::new());
    h.input_mut().dropped_files.push(egui::DroppedFile { path: Some(date_file("dates-props")), ..Default::default() });
    settle(&mut h);
    click(&mut h, "OK");
    show_window(&mut h, "Book1 - icp.csv");
    // The long menu of a column head needs a tall window to show all its items.
    h.set_size(egui::vec2(1280.0, 1400.0));
    settle(&mut h);
    right_click_text(&mut h, "A(X1)");
    click(&mut h, "Properties...");
    // The format box starts on "Date and time" for the imported column.
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Date and time")).click();
    settle(&mut h);
    click(&mut h, "Date");
    click(&mut h, "OK");
    let book = project(&h).workbooks().next().unwrap();
    let col = book.sheet().column_by_name("A").unwrap();
    assert!(matches!(col.format, NumberFormat::Date(_)), "{:?}", col.format);
    assert_eq!(col.cell_text(0), NumberFormat::Date(DatePattern::Iso).format(col.numeric().unwrap()[0]));
    assert_eq!(col.cell_text(0), "2026-11-11");
}

#[test]
fn the_import_window_appends_columns_to_the_active_sheet_and_reads_thousands_separators() {
    let mut h = start(vec![data_file("modes")]);
    show_window(&mut h, "Book1 - sample.csv");
    // A second file, tab separated, with thousands separators in the first column.
    let more = data_file("modes").with_file_name("more.txt");
    std::fs::write(&more, "w\tz\n1,000.5\t1\n2,000.5\t2\n3,000.5\t3\n4,000.5\t4\n").unwrap();
    h.input_mut().dropped_files.push(egui::DroppedFile { path: Some(more), ..Default::default() });
    settle(&mut h);
    assert!(h.state().import.is_some());
    // The delimiter (Import Options) and the thousands separator (Miscellaneous) are found by
    // the window itself, which says so.
    assert!(h.query_by_label_contains("found: tab").is_some());
    click(&mut h, "Miscellaneous");
    assert!(h.query_by_label_contains("found: comma").is_some());
    // Put the data into the active sheet as new columns (the Import Mode node of the tree).
    click(&mut h, "Import Mode");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Start New Books")).click();
    settle(&mut h);
    click(&mut h, "Start New Columns");
    click(&mut h, "OK");
    assert!(h.state().import.is_none());
    assert_eq!(project(&h).workbooks().count(), 1, "no new book was made");
    let book = project(&h).workbooks().next().unwrap();
    assert_eq!(book.sheet().columns.len(), 5);
    assert_eq!(column(&h, "D"), [1000.5, 2000.5, 3000.5, 4000.5]);
    assert_eq!(column(&h, "E"), [1.0, 2.0, 3.0, 4.0]);
    assert_eq!(column(&h, "B"), [2.5, 4.5, 6.5, 8.5], "the first file's columns are untouched");
}

#[test]
fn the_import_tree_nodes_reach_the_options_and_ok_applies_them() {
    let mut h = start(Vec::new());
    h.input_mut().dropped_files.push(egui::DroppedFile { path: Some(data_file("tree")), ..Default::default() });
    settle(&mut h);
    // The tree has Origin's groups; the first node holds the delimiter.
    for node in [
        "Import Options",
        "Import Mode",
        "Header Lines",
        "Column Designation",
        "Partial Import",
        "Miscellaneous",
        "File Info and Parameters",
    ] {
        h.get_by_label(node);
    }
    h.get_by_label("Delimiter");
    click(&mut h, "Header Lines");
    h.get_by_label("Lines before the data");
    h.get_by_label("Line with the units");
    click(&mut h, "Partial Import");
    h.get_by_label("Skip data rows");
    click(&mut h, "Miscellaneous");
    h.get_by_label("Thousands separator");
    click(&mut h, "File Info and Parameters");
    click(&mut h, "Column Designation");
    click(&mut h, "The first column is X");
    // Windows order: OK, then Cancel.
    let ok = h.get_by_label("OK").rect().center().x;
    let cancel = h.get_by_label("Cancel").rect().center().x;
    assert!(ok < cancel, "OK is left of Cancel");
    click(&mut h, "OK");
    assert!(h.state().import.is_none());
    let book = project(&h).workbooks().next().unwrap();
    assert_ne!(book.sheet().columns[0].designation, Designation::X, "the option reached the importer");
}

/// Analysis > Peaks and Baseline > Peak Analyzer... runs the chain on a curve with two peaks on a slope: the window
/// opens from the menu, OK adds the baseline column and the result sheet, one undo removes both.
#[test]
fn analyze_peaks_runs_from_the_analysis_menu_and_undoes_in_one_step() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-peakchain-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("peaks.csv");
    let mut text = String::from("t,i\n");
    for k in 0..400 {
        let x = k as f64 * 0.05;
        let g = |c: f64, s: f64, a: f64| a * (-(x - c) * (x - c) / (2.0 * s * s)).exp();
        text.push_str(&format!("{x},{}\n", 0.1 + 0.01 * x + g(6.0, 0.4, 1.0) + g(13.0, 0.5, 0.6)));
    }
    std::fs::write(&path, text).unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - peaks.csv");
    menu_path(&mut h, &["Analysis", "Peaks and Baseline", "Peak Analyzer..."]);
    assert!(h.state().analysis.is_some(), "the Peak Analyzer window is open");
    // Origin's wizard: the pages of the goal Integrate Peaks, Prev and Next.
    for page in ["Baseline Mode", "Baseline Treatment", "Find Peaks", "Integrate Peaks", "Finish"] {
        assert!(label_containing(&h, page), "{page}");
    }
    assert!(label_containing(&h, "Goal - Integrate Peaks"));
    click(&mut h, "Next");
    assert!(has_label(&h, "Y ="), "the Baseline Mode page with Origin's Constant baseline");
    click(&mut h, "Next");
    click(&mut h, "Next");
    assert!(has_label(&h, "Direction"), "the Find Peaks page");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
    let b = project(&h).workbooks().next().unwrap();
    // Origin's three sheets of the Integrate goal (T333), nothing beside the data.
    let names: Vec<&str> = b.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names[1..], ["Integration_Result1", "Integrated_Curve_Data1", "Plot_Data1"][..], "{names:?}");
    assert_eq!(b.sheets[0].columns.len(), 2, "nothing beside the data");
    let center = b.sheets[1].columns[7].numeric().unwrap().to_vec();
    assert_eq!(center.len(), 2);
    assert!((center[0] - 6.0).abs() < 1e-9 && (center[1] - 13.0).abs() < 1e-9, "{center:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Analyze peaks"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!((b.sheets.len(), b.sheets[0].columns.len()), (1, 2));
}

/// The Peak Analyzer's User Defined anchors picked on the graph (T351): the Data Reader of the input's graph adds
/// anchors on Enter, Stop Picking turns it off, and OK uses the line through the picked anchors as the baseline.
#[test]
fn peak_analyzer_anchors_are_picked_on_the_graph() {
    let mut text = String::from("t,i\n");
    for k in 0..200 {
        let x = f64::from(k) * 0.1;
        text.push_str(&format!("{x},{}\n", 0.5 + 0.05 * x + 2.0 * (-(x - 10.0).powi(2) / (2.0 * 0.6 * 0.6)).exp()));
    }
    let data = csv_file("pa-anchors", "slope", &text);
    let mut h = start(vec![data]);
    let gid = project(&h).graphs().next().unwrap().id;
    show_window(&mut h, "Book1 - slope.csv");
    menu_path(&mut h, &["Analysis", "Peaks and Baseline", "Peak Analyzer..."]);
    click(&mut h, "Next");
    h.state_mut().analysis.as_mut().unwrap().choose_picked_anchors();
    settle(&mut h);
    assert!(has_label(&h, "Pick on Graph"), "the button of the picked anchors");
    // The window is taller than the test screen, so the button's effect is set directly.
    h.state_mut().analysis.as_mut().unwrap().anchor_picking = true;
    settle(&mut h);
    assert!(h.state().graphs[&gid].reader, "the input's graph reads data points");
    for row in [20, 180] {
        h.state_mut().graphs.get_mut(&gid).unwrap().reader_point =
            Some(crate::reader::Point { layer: 0, plot: 0, row });
        h.key_press(egui::Key::Enter);
        settle(&mut h);
    }
    assert!(h.state().analysis.is_some(), "Enter picks, it does not press OK");
    let picked = h.state().analysis.as_ref().unwrap().picked_anchors().to_vec();
    assert_eq!(picked.len(), 2, "{picked:?}");
    assert!((picked[0].0 - 2.0).abs() < 1e-9 && (picked[1].0 - 18.0).abs() < 1e-9, "{picked:?}");
    // The anchors are drawn on the graph, and the Line method joins them (T353).
    let marks = h.state().graphs[&gid].pick_marks.clone().expect("the anchors are drawn");
    assert_eq!((marks.points.len(), marks.lines.len()), (2, 1));
    assert!(has_label(&h, "Stop Picking"));
    h.state_mut().analysis.as_mut().unwrap().anchor_picking = false;
    settle(&mut h);
    assert!(h.state().graphs[&gid].pick_marks.is_none(), "Stop Picking takes the marks away");
    assert!(!h.state().graphs[&gid].reader, "the reader goes off when the picking stops");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    // The baseline in Plot_Data1 (Origin's Integrate goal, T333) is the line through the picked anchors.
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!(b.sheets[3].name, "Plot_Data1");
    let base = b.sheets[3].columns[1].numeric().unwrap().to_vec();
    let line = |x: f64| 0.5 + 0.05 * x;
    assert!((base[0] - line(0.0)).abs() < 1e-3 && (base[199] - line(19.9)).abs() < 1e-3, "{} {}", base[0], base[199]);
}

/// T353: the anchors' marks go when the picked plot is removed while the anchors are picked: the
/// graph keeps no mark of a curve it no longer plots.
#[test]
fn the_anchor_marks_go_when_the_picked_plot_is_removed() {
    let mut text = String::from("t,i\n");
    for k in 0..200 {
        let x = f64::from(k) * 0.1;
        text.push_str(&format!("{x},{}\n", 0.5 + 0.05 * x + 2.0 * (-(x - 10.0).powi(2) / (2.0 * 0.6 * 0.6)).exp()));
    }
    let mut h = start(vec![csv_file("pa-anchors-removed", "slope", &text)]);
    let gid = project(&h).graphs().next().unwrap().id;
    show_window(&mut h, "Book1 - slope.csv");
    menu_path(&mut h, &["Analysis", "Peaks and Baseline", "Peak Analyzer..."]);
    click(&mut h, "Next");
    h.state_mut().analysis.as_mut().unwrap().choose_picked_anchors();
    settle(&mut h);
    h.state_mut().analysis.as_mut().unwrap().anchor_picking = true;
    settle(&mut h);
    for row in [20, 180] {
        h.state_mut().graphs.get_mut(&gid).unwrap().reader_point =
            Some(crate::reader::Point { layer: 0, plot: 0, row });
        h.key_press(egui::Key::Enter);
        settle(&mut h);
    }
    assert_eq!(h.state().graphs[&gid].pick_marks.as_ref().map(|m| m.points.len()), Some(2), "the anchors are drawn");
    // The picked curve goes from the graph while the window still picks.
    h.state_mut().doc.apply("Remove plot", |p| {
        p.graph_mut(gid).unwrap().layers[0].plots.clear();
    });
    settle(&mut h);
    assert!(h.state().analysis.as_ref().is_some_and(|d| d.anchor_picking), "the window still picks");
    assert!(h.state().graphs[&gid].pick_marks.is_none(), "no mark is left for a removed curve");
}

/// The Fit Peaks goal of the Peak Analyzer offers Origin's Voigt and a function per peak; OK fits
/// the found peaks with them.
#[test]
fn peak_analyzer_fits_the_found_peaks_with_voigt() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-peakvoigt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("peaks.csv");
    let mut text = String::from(
        "t,i
",
    );
    for k in 0..400 {
        let x = k as f64 * 0.05;
        let g = |c: f64, s: f64, a: f64| a * (-(x - c) * (x - c) / (2.0 * s * s)).exp();
        text.push_str(&format!(
            "{x},{}
",
            0.1 + 0.01 * x + g(6.0, 0.4, 1.0) + g(13.0, 0.5, 0.6)
        ));
    }
    std::fs::write(&path, text).unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - peaks.csv");
    menu_path(&mut h, &["Analysis", "Peaks and Baseline", "Peak Analyzer..."]);
    h.get_by_label("Fit Peaks").scroll_to_me();
    settle(&mut h);
    click(&mut h, "Fit Peaks");
    assert!(label_containing(&h, "Goal - Fit Peaks"));
    for _ in 0..4 {
        click(&mut h, "Next");
    }
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Function").click();
    settle(&mut h);
    click(&mut h, "Voigt");
    // The first peak gets its own function, Gauss; the second keeps Voigt.
    click(&mut h, "Add Peak Function");
    h.query_all_by_role(egui::accesskit::Role::ComboBox).last().expect("the per-peak function list").click();
    settle(&mut h);
    h.get_all_by_label("Gauss").last().unwrap().click();
    settle(&mut h);
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let sheet = &b.sheets[1];
    let center = sheet.column_by_name("Fit center").map(|c| c.numeric().unwrap().to_vec());
    let names: Vec<&str> = sheet.columns.iter().map(|c| c.long_name.as_str()).collect();
    let center = center.unwrap_or_else(|| panic!("no Fit center column in {names:?}"));
    assert!((center[0] - 6.0).abs() < 1e-4 && (center[1] - 13.0).abs() < 1e-4, "{center:?}");
    let logged = h.state().logs.results.iter().flat_map(|r| &r.lines).any(|l| l.contains("Gauss+Voigt fit of 2 peaks"));
    assert!(logged, "the fit note in the Results Log names each peak's function");
}

/// A folder for the project files of one save test.
fn save_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-save-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn ctrl_s(h: &mut Harness<'static, ArgosApp>) {
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::S);
    settle(h);
}

/// Gives the second column of the first sheet a column formula, which the .opj writer cannot
/// store (only the values are written), so saving needs the companion.
/// Gives the first layer a bar overlap, which the .opj writer cannot store (so the save needs the
/// companion).
fn add_lossy(h: &mut Harness<'static, ArgosApp>) {
    set_overlap(h, 40.0);
}

fn set_overlap(h: &mut Harness<'static, ArgosApp>, pct: f64) {
    h.state_mut().doc.apply("Change bar overlap", |p| {
        if let Some(g) = p.windows.iter_mut().find_map(|w| if let Window::Graph(g) = w { Some(g) } else { None }) {
            g.layers[0].bars.overlap_pct = pct;
        }
    });
    settle(h);
}

#[test]
fn ctrl_s_saves_an_opj_with_a_companion_for_what_it_cannot_hold_and_reopening_uses_it() {
    let dir = save_dir("formula");
    let opj = dir.join("lab.opj");
    let mut h = start(vec![data_file("save-formula")]);
    add_lossy(&mut h);
    h.state_mut().path = Some(opj.clone());
    ctrl_s(&mut h);
    let companion = dir.join("lab.opj.argos");
    assert!(opj.exists(), "the .opj is written");
    assert!(companion.exists(), "the companion is written");
    assert!(!dir.join("lab.argos").exists(), "a user's own lab.argos name is not used");
    assert!(!h.state().doc.dirty);
    assert!(h.state().status.contains("lab.opj.argos"), "{}", h.state().status);
    let (title, text) = h.state().message.clone().expect("a message says what only the companion holds");
    assert!(title.contains("companion") && text.contains("overlap"), "{title}: {text}");
    assert_eq!(h.state().path.as_deref(), Some(opj.as_path()));

    let h2 = start(vec![opj.clone()]);
    assert_eq!(graph(&h2).layers[0].bars.overlap_pct, 40.0, "the overlap is back from the companion");
    assert_eq!(project(&h2).graphs().count(), 1, "the graph is back");
    assert_eq!(h2.state().path.as_deref(), Some(opj.as_path()), "it saves to the .opj again");
    assert!(h2.state().status.contains("companion"), "{}", h2.state().status);
}

#[test]
fn a_graph_is_saved_inside_the_opj_without_a_companion() {
    let dir = save_dir("graph");
    let opj = dir.join("lab.opj");
    let mut h = start(vec![data_file("save-graph")]);
    h.state_mut().doc.apply("Fixed legend", |p| {
        let id = p.graphs().next().unwrap().id;
        p.graph_mut(id).unwrap().layers[0].legend.position = LegendPosition::TopRight;
        p.graph_mut(id).unwrap().layers[0].legend.background = None;
    });
    assert_eq!(project(&h).graphs().count(), 1, "the import made a graph");
    h.state_mut().path = Some(opj.clone());
    ctrl_s(&mut h);
    assert!(opj.exists());
    assert!(!dir.join("lab.opj.argos").exists(), "graphs need no companion any more");
    let h2 = start(vec![opj.clone()]);
    assert_eq!(project(&h2).graphs().count(), 1, "the graph is read back from the .opj");
    assert_eq!(project(&h2).workbooks().count(), 1);
}

#[test]
fn a_save_that_loses_nothing_writes_no_companion_and_deletes_an_old_one() {
    let dir = save_dir("clean");
    let opj = dir.join("lab.opj");
    let mut h = start(vec![data_file("save-clean")]);
    add_lossy(&mut h);
    h.state_mut().path = Some(opj.clone());
    ctrl_s(&mut h);
    assert!(dir.join("lab.opj.argos").exists());
    // No overlap: now the .opj holds everything.
    h.state_mut().message = None;
    set_overlap(&mut h, 0.0);
    h.state_mut().doc.apply("Fixed legend", |p| {
        let id = p.graphs().next().unwrap().id;
        p.graph_mut(id).unwrap().layers[0].legend.position = LegendPosition::TopRight;
        p.graph_mut(id).unwrap().layers[0].legend.background = None;
    });
    ctrl_s(&mut h);
    assert!(opj.exists());
    assert!(!dir.join("lab.opj.argos").exists(), "the companion Argos wrote is deleted");
    assert!(h.state().message.is_none(), "nothing to report");
    assert!(h.state().status.starts_with("Saved"), "{}", h.state().status);
}

#[test]
fn a_project_origin_refuses_is_saved_as_the_companion_only_with_an_explanation() {
    let dir = save_dir("refuse");
    let opj = dir.join("lab.opj");
    let mut h = start(vec![data_file("save-refuse")]);
    h.state_mut().doc.apply("Rename sheet", |p| {
        if let Some(Window::Workbook(b)) = p.windows.first_mut() {
            b.sheets[0].name = "a sheet name that is far too long for Origin to store".into();
        }
    });
    settle(&mut h);
    h.state_mut().path = Some(opj.clone());
    ctrl_s(&mut h);
    assert!(!opj.exists(), "no half-written .opj");
    assert!(dir.join("lab.opj.argos").exists());
    let (title, text) = h.state().message.clone().expect("the refusal is explained");
    assert!(title.contains("could not be written") && text.contains("too long"), "{title}: {text}");
    assert!(!h.state().doc.dirty, "the data is safe in the companion");
}

#[test]
fn a_project_opened_from_argos_keeps_saving_to_argos() {
    let dir = save_dir("keep-argos");
    let argos = dir.join("lab.argos");
    let mut h = start(vec![data_file("save-keep")]);
    h.state_mut().save_to(argos.clone());
    assert!(argos.exists());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no .opj and no companion");
    let mut h2 = start(vec![argos.clone()]);
    assert_eq!(h2.state().path.as_deref(), Some(argos.as_path()));
    h2.state_mut().doc.apply("Touch", |_| {});
    ctrl_s(&mut h2);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "Ctrl+S wrote the same .argos");
}

#[test]
fn a_name_without_a_known_extension_is_saved_as_opj() {
    let dir = save_dir("ext");
    let mut h = start(vec![data_file("save-ext")]);
    assert!(h.state_mut().save_to(dir.join("lab")));
    assert!(dir.join("lab.opj").exists());
    assert!(!dir.join("lab").exists());
}

#[test]
fn saving_over_an_imported_origin_file_keeps_a_copy_of_the_original() {
    let dir = save_dir("keep-original");
    let opj = dir.join("lab.opj");
    let mut h = start(vec![data_file("save-orig")]);
    assert!(h.state_mut().save_to(opj.clone()));
    // Pretend Origin wrote this file: its bytes are what the copy must hold.
    let original = std::fs::read(&opj).unwrap();
    let mut h2 = start(vec![]);
    h2.state_mut().foreign_source = Some(opj.clone());
    h2.state_mut().doc.apply("Touch", |_| {});
    assert!(h2.state_mut().save_to(opj.clone()));
    assert_eq!(std::fs::read(dir.join("lab.opj.bak")).unwrap(), original);
    assert!(h2.state().status.contains("lab.opj.bak"));
}

/// A mouse click at a point of the screen.
fn click_at(h: &mut Harness<'static, ArgosApp>, at: egui::Pos2) {
    pause(h);
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
    }
    settle(h);
}

fn window_ids(h: &Harness<'static, ArgosApp>) -> (WindowId, WindowId) {
    let p = project(h);
    (p.workbooks().next().unwrap().id, p.graphs().next().unwrap().id)
}

#[test]
fn clicking_a_window_makes_it_the_active_one_and_brings_it_to_the_front() {
    let mut h = start(vec![data_file("activate")]);
    let (book, graph) = window_ids(&h);
    assert_eq!(h.state().active, Some(graph), "the newest window is active");
    click(&mut h, "Title Book1 - sample.csv");
    assert_eq!(h.state().active, Some(book));
    assert_eq!(h.state().workspace.shown().last(), Some(&book), "and on top of the stack");
    assert_eq!(bar_names(&h).get(4).map(String::as_str), Some("Column"), "the workbook's menu bar");
    // A click into the body of the other window, in the part the first one does not cover.
    let title = h.get_by_label("Title Graph1 - sample").rect().center();
    click_at(&mut h, title + egui::vec2(0.0, 315.0));
    assert_eq!(h.state().active, Some(graph));
    assert_eq!(h.state().workspace.shown().last(), Some(&graph));
    assert_eq!(bar_names(&h).get(4).map(String::as_str), Some("Data"), "the graph's menu bar");
}

#[test]
fn maximise_fills_the_workspace_and_restore_gives_the_old_size_back() {
    let mut h = start(vec![data_file("maximise")]);
    let width = |h: &Harness<'static, ArgosApp>| h.get_by_label("Title Graph1 - sample").rect().width();
    let (_, graph) = window_ids(&h);
    let normal = width(&h);
    assert!(normal < 700.0);
    click(&mut h, "Maximise Graph1 - sample");
    assert_eq!(h.state().workspace.mode(graph), Some(crate::workspace::Mode::Maximised));
    assert!(width(&h) > 850.0, "fills the area right of the docked project explorer: {}", width(&h));
    click(&mut h, "Restore Graph1 - sample");
    assert_eq!(h.state().workspace.mode(graph), Some(crate::workspace::Mode::Normal));
    assert!((width(&h) - normal).abs() < 2.0, "back to {normal}, is {}", width(&h));
}

#[test]
fn minimise_makes_a_bar_and_clicking_the_bar_restores() {
    let mut h = start(vec![data_file("minimise")]);
    let (book, graph) = window_ids(&h);
    click(&mut h, "Minimise Graph1 - sample");
    assert_eq!(h.state().workspace.mode(graph), Some(crate::workspace::Mode::Minimised));
    assert!(h.query_by_label("Title Graph1 - sample").is_none());
    assert_eq!(h.state().active, Some(book), "the next window becomes active");
    click(&mut h, "Restore Graph1 - sample");
    assert_eq!(h.state().workspace.mode(graph), Some(crate::workspace::Mode::Normal));
    assert_eq!(h.state().active, Some(graph));
}

#[test]
fn closing_a_window_hides_it_and_keeps_its_data_until_it_is_shown_again() {
    let mut h = start(vec![data_file("close")]);
    let (book, graph) = window_ids(&h);
    click(&mut h, "Close Graph1 - sample");
    assert!(h.query_by_label("Title Graph1 - sample").is_none(), "no longer in the workspace");
    assert_eq!(project(&h).graphs().count(), 1, "but still in the project");
    assert_eq!(project(&h).graphs().next().unwrap().layers[0].plots.len(), 2);
    assert_eq!(h.state().active, Some(book));
    // The project explorer still lists it, and clicking it shows it again.
    show_window(&mut h, "Graph1 - sample");
    assert_eq!(h.state().active, Some(graph));
    assert!(h.query_by_label("Title Graph1 - sample").is_some());
    // A closed window is not reopened by the next change of the project.
    click(&mut h, "Close Graph1 - sample");
    menu_path(&mut h, &["File", "New", "Worksheet..."]);
    assert!(h.query_by_label("Title Graph1 - sample").is_none());
}

#[test]
fn a_million_row_workbook_scrolls_quickly_inside_a_window() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-big-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("big.csv");
    let mut text = String::from(
        "x,y
",
    );
    for i in 0..1_000_000 {
        text.push_str(&format!(
            "{i},{}
",
            i % 977
        ));
    }
    std::fs::write(&path, text).unwrap();
    let mut h = start(vec![path]);
    assert_eq!(project(&h).workbooks().next().unwrap().sheet().row_count(), 1_000_000);
    // Scroll with the mouse wheel over the cells of the workbook, frame after frame.
    click(&mut h, "Title Book1 - big.csv");
    let at = h.get_by_label("Title Book1 - big.csv").rect().center() + egui::vec2(0.0, 120.0);
    h.event(egui::Event::PointerMoved(at));
    let frames = 30;
    let started = std::time::Instant::now();
    for _ in 0..frames {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, -40.0),
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
    }
    // The view really moved: row numbers far below the first screen are drawn.
    let deepest = h
        .query_all(By::new().role(egui::accesskit::Role::Label))
        .filter_map(|n| n.value().and_then(|v| v.parse::<usize>().ok()))
        .max()
        .unwrap_or(0);
    assert!(deepest > 1000, "the grid did not scroll (deepest row shown: {deepest})");
    let per_frame = started.elapsed().as_secs_f64() * 1000.0 / frames as f64;
    println!("1,000,000 rows in a window: {per_frame:.1} ms per frame while scrolling");
    assert!(per_frame < 150.0, "scrolling is too slow: {per_frame:.1} ms per frame");
}

// ----- menu bars per window type, the Window menu, shortcuts -----------------------------

/// The names of the top-level menus on screen, left to right.
fn bar_names(h: &Harness<'static, ArgosApp>) -> Vec<String> {
    let mut nodes: Vec<_> = h
        .query_all(By::new().role(egui::accesskit::Role::Button))
        .filter(|n| n.rect().min.y < 20.0 && n.rect().min.x < 800.0)
        .map(|n| (n.rect().min.x, n.accesskit_node().label().unwrap_or_default().to_string()))
        .collect();
    nodes.sort_by(|a, b| a.0.total_cmp(&b.0));
    nodes.into_iter().map(|(_, l)| l).collect()
}

const WORKBOOK_BAR: [&str; 13] = [
    "File",
    "Edit",
    "View",
    "Plot",
    "Column",
    "Worksheet",
    "Analysis",
    "Statistics",
    "Image",
    "Tools",
    "Format",
    "Window",
    "Help",
];
const GRAPH_BAR: [&str; 11] =
    ["File", "Edit", "View", "Graph", "Data", "Analysis", "Gadgets", "Tools", "Format", "Window", "Help"];
const NO_WINDOW_BAR: [&str; 5] = ["File", "View", "Tools", "Window", "Help"];

/// True when the entry is drawn and can be clicked.
fn entry_enabled(h: &Harness<'static, ArgosApp>, text: &str) -> bool {
    !menu_entry(h, text).accesskit_node().is_disabled()
}

/// Closes open menus.
fn close_menus(h: &mut Harness<'static, ArgosApp>) {
    for _ in 0..4 {
        h.key_press(egui::Key::Escape);
        settle(h);
    }
}

#[test]
fn activating_a_workbook_and_then_a_graph_swaps_the_menu_bar() {
    let mut h = start(vec![data_file("bars")]);
    // The graph was made last and is active.
    assert_eq!(bar_names(&h), GRAPH_BAR);
    click(&mut h, "Title Book1 - sample.csv");
    assert_eq!(bar_names(&h), WORKBOOK_BAR);
    // The graph's title bar is partly under the workbook: use the Window menu.
    menu_path(&mut h, &["Window", "2 Graph1 - sample"]);
    assert_eq!(bar_names(&h), GRAPH_BAR);
    // Closing every window leaves the short bar.
    click(&mut h, "Close Graph1 - sample");
    click(&mut h, "Close Book1 - sample.csv");
    assert_eq!(bar_names(&h), NO_WINDOW_BAR);
    // An open window brings its own bar back.
    show_window(&mut h, "Book1 - sample.csv");
    assert_eq!(bar_names(&h), WORKBOOK_BAR);
}

/// Opens the menus along the path, checks that the last entry is there and can be used, and
/// closes the menus again.
fn assert_reachable(h: &mut Harness<'static, ArgosApp>, path: &[&str]) {
    let (last, parents) = path.split_last().unwrap();
    for text in parents {
        menu_entry(h, text).click();
        settle(h);
    }
    assert!(entry_enabled(h, last), "{path:?} is greyed");
    close_menus(h);
}

#[test]
fn every_command_of_a_workbook_is_reachable_from_its_origin_menu() {
    let mut h = start(vec![data_file("reach-book")]);
    click(&mut h, "Title Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    let paths: &[&[&str]] = &[
        &["File", "New", "Project"],
        &["File", "New", "Worksheet..."],
        &["File", "New", "Graph"],
        &["File", "Save Project without Data..."],
        &["File", "Duplicate Project without Data"],
        &["File", "Open..."],
        &["File", "Save Project"],
        &["File", "Save Project As..."],
        &["File", "Import", "Single ASCII..."],
        &["File", "Import", "Multiple ASCII..."],
        &["File", "Import", "Comma Delimited (CSV)..."],
        &["File", "Import", "Excel (XLS, XLSX, XLSM)..."],
        &["File", "Export", "Worksheet as ASCII..."],
        &["File", "Export", "Worksheet as Excel..."],
        &["File", "Exit"],
        &["Edit", "Undo"],
        &["Edit", "Delete"],
        &["Plot", "Line", "Line"],
        &["Plot", "Symbol", "Scatter"],
        &["Plot", "Line + Symbol", "Line + Symbol"],
        &["Plot", "User Templates", "Cyclic voltammetry overlay"],
        &["Column", "Set As", "X"],
        &["Column", "Set As", "Y"],
        &["Column", "Set As", "Z"],
        &["Column", "Set As", "Label"],
        &["Column", "Set As", "Disregard"],
        &["Column", "Set As", "Y Error"],
        &["Column", "Set As", "X Error"],
        &["Column", "Set Column Values..."],
        &["Column", "Recalculate"],
        &["Column", "Add New Columns..."],
        &["Worksheet", "Sort Worksheet", "Ascending"],
        &["Worksheet", "Sort Worksheet", "Descending"],
        &["Worksheet", "Worksheet Query..."],
        &["Analysis", "Mathematics", "Simple Curve Math..."],
        &["Analysis", "Mathematics", "Differentiate..."],
        &["Analysis", "Mathematics", "Integrate..."],
        &["Analysis", "Mathematics", "Integrate Ranges..."],
        &["Analysis", "Mathematics", "Interpolate/Extrapolate..."],
        &["Analysis", "Mathematics", "Normalize Columns..."],
        &["Analysis", "Mathematics", "Average/Merge Multiple Curves..."],
        &["Analysis", "Mathematics", "Intersect..."],
        &["Analysis", "Mathematics", "Polygon Area..."],
        &["Analysis", "Data Manipulation", "Subtract Reference Data..."],
        &["Analysis", "Fitting", "Linear Fit..."],
        &["Analysis", "Fitting", "Polynomial Fit..."],
        &["Analysis", "Fitting", "Fit Linear with X Error..."],
        &["Analysis", "Fitting", "Multiple Linear Regression..."],
        &["Analysis", "Fitting", "Compare Models..."],
        &["Analysis", "Fitting", "Rank Models..."],
        &["Analysis", "Fitting", "Nonlinear Curve Fit..."],
        &["Analysis", "Signal Processing", "Smooth..."],
        &["Analysis", "Peaks and Baseline", "Find Peaks..."],
        &["Analysis", "Peaks and Baseline", "Subtract Baseline..."],
        &["Statistics", "Descriptive Statistics", "Statistics on Columns..."],
        &["Format", "Column..."],
        &["Window", "Cascade"],
        &["Window", "Tile Horizontally"],
        &["Window", "Tile Vertically"],
        &["Window", "Properties..."],
        &["Help", "About Argos..."],
    ];
    for path in paths {
        assert_reachable(&mut h, path);
    }
}

#[test]
fn every_command_of_a_graph_is_reachable_from_its_origin_menu() {
    let mut h = start(vec![data_file("reach-graph")]);
    assert_eq!(bar_names(&h), GRAPH_BAR);
    let paths: &[&[&str]] = &[
        &["File", "Export Graphs..."],
        &["File", "Import", "Single ASCII..."],
        &["Edit", "Undo"],
        &["Graph", "Legend", "Legend Properties..."],
        &["Format", "Page Properties..."],
        &["Format", "Plot Properties..."],
        &["Format", "Axes", "X Axis..."],
        &["Format", "Axes", "Y Axis..."],
        &["Window", "Cascade"],
        &["Window", "Properties..."],
        &["Help", "About Argos..."],
    ];
    for path in paths {
        assert_reachable(&mut h, path);
    }
}

#[test]
fn menu_items_argos_lacks_are_greyed_with_origins_name_and_a_tooltip() {
    let mut h = start(vec![data_file("grey")]);
    click(&mut h, "Title Book1 - sample.csv");
    menu_path(&mut h, &["Plot", "Column/Bar/Pie"]);
    assert!(entry_enabled(&h, "Stacked Column"), "stacked columns exist now");
    for live in ["Stacked Bar", "100% Stacked Bar", "Floating Bar"] {
        assert!(entry_enabled(&h, live), "{live} exists now");
    }
    assert!(entry_enabled(&h, "3D Color Pie") && entry_enabled(&h, "2D B&W Pie"), "the pies exist now");
    assert!(h.query_by_label("2D Color Pie").is_none(), "Origin has no 2D Color Pie");
    assert!(entry_enabled(&h, "Column + Label"), "Column + Label exists now");
    assert!(entry_enabled(&h, "Grouped Columns (indexed data)"), "grouped columns exist now (T76)");
    close_menus(&mut h);
    // A greyed item with a shortcut still shows the key.
    click(&mut h, "View");
    assert!(!entry_enabled(&h, "Command Window Alt+3"), "an item Argos lacks is greyed");
    menu_entry(&h, "Command Window Alt+3").hover();
    h.run_steps(30);
    assert!(h.query_by_label_contains("Not available in Argos yet").is_some(), "the tooltip says why");
    close_menus(&mut h);
    // Print is live with a workbook active (it prints the sheet).
    click(&mut h, "File");
    assert!(entry_enabled(&h, "Print... Ctrl+P"));
}

#[test]
fn a_command_that_needs_a_selection_is_greyed_until_a_column_is_selected() {
    let mut h = start(vec![data_file("needs")]);
    click(&mut h, "Title Book1 - sample.csv");
    click(&mut h, "Column");
    assert!(!entry_enabled(&h, "Set Column Values... Ctrl+Q"), "no column is selected");
    close_menus(&mut h);
    click_text(&mut h, "C(Y1)");
    click(&mut h, "Column");
    assert!(entry_enabled(&h, "Set Column Values... Ctrl+Q"));
}

#[test]
fn window_menu_lists_the_windows_in_order_and_choosing_one_activates_it() {
    let mut h = start(vec![data_file("windows")]);
    let (book, graph) = window_ids(&h);
    assert_eq!(h.state().active, Some(graph));
    click(&mut h, "Window");
    // Numbered in project order; the active window (the graph) is the one the tick is drawn at.
    assert!(h.query_by_label("1 Book1 - sample.csv").is_some());
    assert!(h.query_by_label("2 Graph1 - sample").is_some());
    assert_eq!(h.state().menu_context().active, Some(graph));
    h.get_by_label("1 Book1 - sample.csv").click();
    settle(&mut h);
    assert_eq!(h.state().active, Some(book), "choosing a window in the list activates it");
    assert_eq!(bar_names(&h), WORKBOOK_BAR);
}

#[test]
fn cascade_and_tile_arrange_the_windows() {
    let mut h = start(vec![data_file("tile")]);
    let rect = |h: &Harness<'static, ArgosApp>, title: &str| h.get_by_label(&format!("Title {title}")).rect();
    menu_path(&mut h, &["Window", "Tile Vertically"]);
    let (a, b) = (rect(&h, "Book1 - sample.csv"), rect(&h, "Graph1 - sample"));
    assert!((a.min.y - b.min.y).abs() < 1.0, "side by side: same top");
    assert!(a.max.x <= b.min.x + 8.0 || b.max.x <= a.min.x + 8.0, "and not on each other: {a:?} {b:?}");
    menu_path(&mut h, &["Window", "Tile Horizontally"]);
    let (a, b) = (rect(&h, "Book1 - sample.csv"), rect(&h, "Graph1 - sample"));
    assert!((a.min.x - b.min.x).abs() < 1.0, "one above the other: same left edge");
    assert!((a.min.y - b.min.y).abs() > 100.0);
    menu_path(&mut h, &["Window", "Cascade"]);
    let (a, b) = (rect(&h, "Book1 - sample.csv"), rect(&h, "Graph1 - sample"));
    assert!(((b.min - a.min).x - 26.0).abs() < 1.0 && ((b.min - a.min).y - 26.0).abs() < 1.0, "{a:?} {b:?}");
}

#[test]
fn origins_keys_run_the_commands_they_belong_to() {
    let mut h = start(vec![data_file("keys2")]);
    click(&mut h, "Title Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    // Ctrl+Q is Set Column Values ...
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Q);
    settle(&mut h);
    assert!(h.state().set_values.is_some());
    h.get_all_by_label("Cancel").last().unwrap().click();
    settle(&mut h);
    // ... Ctrl+D opens Add New Columns, whose OK adds one column (T305) ...
    let columns = |h: &Harness<'static, ArgosApp>| project(h).workbooks().next().unwrap().sheet().columns.len();
    let before = columns(&h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::D);
    settle(&mut h);
    assert!(h.state().add_columns.is_some(), "the window asks how many");
    click(&mut h, "OK");
    assert_eq!(columns(&h), before + 1);
    // ... and Ctrl+Y is Origin's key for Nonlinear Curve Fit, not redo.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Y);
    settle(&mut h);
    assert!(h.state().fit.is_some(), "the fit window opened");
    assert_eq!(columns(&h), before + 1, "and nothing was redone");
    // Ctrl+I is no longer Import (Origin has Zoom In there): it does nothing in a workbook.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::I);
    settle(&mut h);
    assert!(h.state().import.is_none());
}

#[test]
fn alt_and_the_underlined_letter_opens_a_top_level_menu() {
    let mut h = start(vec![data_file("alt")]);
    click(&mut h, "Title Book1 - sample.csv");
    h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::F);
    settle(&mut h);
    assert!(h.query_by_label("Save Project Ctrl+S").is_some(), "Alt+F opens File");
    h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::C);
    settle(&mut h);
    assert!(h.query_by_label("Save Project Ctrl+S").is_none());
    assert!(!not_toolbar(&h, "Set Column Values").is_empty(), "Alt+C opens Column");
    // Alt+K is the letter of Worksheet.
    h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::K);
    settle(&mut h);
    assert!(!not_toolbar(&h, "Sort Worksheet").is_empty());
}

// ----- the workbook window as in Origin: selection, clipboard, label cells, right-click menus -----

/// The centre of the text drawn in the grid.
fn text_pos(h: &Harness<'static, ArgosApp>, text: &str) -> egui::Pos2 {
    grid_text(h, text).rect().center()
}

/// Press at one point, drag to another and release.
fn drag(h: &mut Harness<'static, ArgosApp>, from: egui::Pos2, to: egui::Pos2) {
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.event(egui::Event::PointerMoved(from));
    h.step();
    h.event(button(from, true));
    h.step();
    h.event(egui::Event::PointerMoved(from.lerp(to, 0.5)));
    h.step();
    h.event(egui::Event::PointerMoved(to));
    h.step();
    h.event(button(to, false));
    h.step();
    settle(h);
}

/// Lets more than a double-click interval of simulated time pass, so that the next click is not
/// counted as the second click of a double click (egui counts clicks by time only).
fn pause(h: &mut Harness<'static, ArgosApp>) {
    h.run_steps(25);
}

/// A click on the text drawn in the grid with Shift, Ctrl or both held.
fn click_text_with(h: &mut Harness<'static, ArgosApp>, text: &str, modifiers: egui::Modifiers) {
    pause(h);
    let at = text_pos(h, text);
    h.event(egui::Event::PointerMoved(at));
    h.step();
    for pressed in [true, false] {
        h.input_mut().modifiers = modifiers;
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers });
        h.step();
    }
    h.input_mut().modifiers = egui::Modifiers::NONE;
    settle(h);
}

/// Two quick clicks at one point (a double click).
fn double_click_at(h: &mut Harness<'static, ArgosApp>, at: egui::Pos2) {
    // Long enough after the last click that this is not counted as part of it.
    h.run_steps(25);
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false, true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
    }
    settle(h);
}

fn book_ui<'a>(h: &'a Harness<'static, ArgosApp>) -> &'a BookUi {
    h.state().books.values().next().expect("a workbook window was drawn")
}

fn sheet<'a>(h: &'a Harness<'static, ArgosApp>) -> &'a argos_core::Worksheet {
    project(h).workbooks().next().unwrap().sheet()
}

/// Exercise the owner's two entry points without selecting cells through internal state.
fn cell_regression_table(imported: bool, tag: &str) -> Harness<'static, ArgosApp> {
    if imported {
        let mut h = start(vec![data_file(tag)]);
        show_window(&mut h, "Book1 - sample.csv");
        h
    } else {
        let mut h = start(Vec::new());
        menu_path(&mut h, &["File", "New", "Worksheet..."]);
        pause(&mut h);
        h
    }
}

/// Coordinates also work for the empty cells in a brand-new workbook.
fn worksheet_cell_pos(h: &Harness<'static, ArgosApp>, column: usize, row: usize) -> egui::Pos2 {
    let x = text_pos(h, &grid::head_name(sheet(h), column)).x;
    let height = text_pos(h, "Comments").y - text_pos(h, "Units").y;
    egui::pos2(x, text_pos(h, "F(x)=").y + height * (row + 1) as f32)
}

#[test]
fn owner_regression_yellow_cell_click_does_not_select_the_column() {
    for imported in [false, true] {
        let mut h = cell_regression_table(imported, "label-selection");
        let at = egui::pos2(text_pos(&h, "B(Y1)").x, text_pos(&h, "Long Name").y);
        click_at(&mut h, at);
        assert_eq!(
            cells(&h),
            Sel::Label { column: column_id(&h, "B"), row: LabelRow::LongName },
            "one yellow cell, imported={imported}"
        );
        assert!(book_ui(&h).target(sheet(&h)).is_none(), "labels must not target worksheet data");
    }
}

#[test]
fn owner_regression_label_typing_navigation_and_clipboard_do_not_edit_data() {
    for imported in [false, true] {
        let mut h = cell_regression_table(imported, "label-keys");
        let before = sheet(&h).columns.iter().map(|c| c.data.clone()).collect::<Vec<_>>();
        click(&mut h, "B Long Name");
        h.event(egui::Event::Text("Signal".into()));
        settle(&mut h);
        assert!(book_ui(&h).editing_label.is_some(), "typing into a label, imported={imported}");
        key(&mut h, egui::Key::Enter);
        assert_eq!(sheet(&h).columns[1].long_name, "Signal");
        assert_eq!(cells(&h), Sel::Label { column: column_id(&h, "B"), row: LabelRow::Units });
        h.event(egui::Event::Text("mA".into()));
        settle(&mut h);
        key_with(&mut h, egui::Modifiers::SHIFT, egui::Key::Tab);
        assert_eq!(sheet(&h).columns[1].units, "mA");
        key(&mut h, egui::Key::Tab);
        key(&mut h, egui::Key::F2);
        assert_eq!(book_ui(&h).editing_label.as_ref().unwrap().2, "mA");
        h.event(egui::Event::Text("discard".into()));
        settle(&mut h);
        key(&mut h, egui::Key::Escape);
        assert_eq!(sheet(&h).columns[1].units, "mA");
        ctrl(&mut h, egui::Key::C);
        assert_eq!(h.state().copied, "mA");
        key(&mut h, egui::Key::ArrowLeft);
        paste(&mut h, "volts");
        assert_eq!(sheet(&h).columns[0].units, "volts");
        ctrl(&mut h, egui::Key::Z);
        assert_ne!(sheet(&h).columns[0].units, "volts");
        key(&mut h, egui::Key::ArrowRight);
        key(&mut h, egui::Key::Delete);
        assert!(sheet(&h).columns[1].units.is_empty());
        ctrl(&mut h, egui::Key::Z);
        assert_eq!(sheet(&h).columns[1].units, "mA");
        ctrl(&mut h, egui::Key::X);
        assert_eq!(h.state().copied, "mA");
        assert!(sheet(&h).columns[1].units.is_empty());
        ctrl(&mut h, egui::Key::Z);
        assert_eq!(sheet(&h).columns[1].units, "mA");
        assert_eq!(sheet(&h).columns.iter().map(|c| c.data.clone()).collect::<Vec<_>>(), before);
    }
}

#[test]
fn owner_regression_label_navigation_reaches_data_and_formula_keeps_its_editor() {
    for imported in [false, true] {
        let mut h = cell_regression_table(imported, "label-to-data");
        click(&mut h, "B Long Name");
        for row in [LabelRow::Units, LabelRow::Comments, LabelRow::Formula] {
            key(&mut h, egui::Key::ArrowDown);
            assert_eq!(cells(&h), Sel::Label { column: column_id(&h, "B"), row });
        }
        key(&mut h, egui::Key::ArrowDown);
        assert_eq!(cells(&h), at(1, 0));
        h.event(egui::Event::Text("12".into()));
        settle(&mut h);
        key(&mut h, egui::Key::Enter);
        assert_eq!(sheet(&h).columns[1].cell_text(0), "12");
        click(&mut h, "B F(x)=");
        key(&mut h, egui::Key::F2);
        assert!(h.state().set_values.is_some(), "formula dialog, imported={imported}");
    }
}

#[test]
fn owner_regression_blank_cells_accept_mouse_typing_navigation_and_clipboard() {
    for imported in [false, true] {
        let mut h = cell_regression_table(imported, "new-table-cells");
        let at = worksheet_cell_pos(&h, 1, 0);
        click_at(&mut h, at);
        assert_eq!(cells(&h), self::at(1, 0), "mouse selection, imported={imported}");
        h.event(egui::Event::Text("42".into()));
        settle(&mut h);
        key(&mut h, egui::Key::Enter);
        assert_eq!(sheet(&h).columns[1].cell_text(0), "42", "typing, imported={imported}");
        assert_eq!(cells(&h), self::at(1, 1));
        paste(&mut h, "7\t8\n9\t10");
        assert_eq!(sheet(&h).columns[1].cell_text(1), "7");
        assert_eq!(sheet(&h).columns[2].cell_text(2), "10");
        ctrl(&mut h, egui::Key::C);
        assert_eq!(h.state().copied, "7\t8\n9\t10\n");
        key(&mut h, egui::Key::Delete);
        assert!(sheet(&h).columns[1].numeric().unwrap().get(1).is_none_or(|v| v.is_nan()));
        ctrl(&mut h, egui::Key::Z);
        assert_eq!(sheet(&h).columns[1].cell_text(1), "7");
    }
}

#[test]
fn owner_regression_tab_commits_and_keeps_typing_focus_in_the_next_data_cell() {
    for imported in [false, true] {
        let mut h = cell_regression_table(imported, "tab-focus");
        let at = worksheet_cell_pos(&h, 0, 0);
        click_at(&mut h, at);
        h.event(egui::Event::Text("8".into()));
        settle(&mut h);
        key(&mut h, egui::Key::Tab);
        assert_eq!(sheet(&h).columns[0].cell_text(0), "8");
        assert_eq!(cells(&h), self::at(1, 0));
        h.event(egui::Event::Text("9".into()));
        settle(&mut h);
        assert_eq!(book_ui(&h).editing.as_ref().map(|e| e.2.as_str()), Some("9"), "imported={imported}");
        key_with(&mut h, egui::Modifiers::SHIFT, egui::Key::Tab);
        assert_eq!(sheet(&h).columns[1].cell_text(0), "9");
        assert_eq!(cells(&h), self::at(0, 0));
        h.event(egui::Event::Text("10".into()));
        settle(&mut h);
        assert_eq!(book_ui(&h).editing.as_ref().map(|e| e.2.as_str()), Some("10"), "Shift+Tab, imported={imported}");
        key(&mut h, egui::Key::Enter);
        assert_eq!(sheet(&h).columns[0].cell_text(0), "10");
        assert_eq!(cells(&h), self::at(0, 1));
        key(&mut h, egui::Key::ArrowDown);
        assert_eq!(cells(&h), self::at(0, 2));
    }
}

#[test]
fn owner_regression_replacing_a_cell_starts_the_cursor_after_the_first_typed_character() {
    for imported in [false, true] {
        let mut h = cell_regression_table(imported, "typing-order");
        let pos = worksheet_cell_pos(&h, 1, 0);
        click_at(&mut h, pos);
        // Leave a cached cursor at the start, then begin a new replacement edit.
        key(&mut h, egui::Key::F2);
        key(&mut h, egui::Key::Home);
        key(&mut h, egui::Key::Escape);
        h.event(egui::Event::Text("a".into()));
        settle(&mut h);
        h.event(egui::Event::Text("b".into()));
        settle(&mut h);
        assert_eq!(book_ui(&h).editing.as_ref().map(|e| e.2.as_str()), Some("ab"), "imported={imported}");
        key(&mut h, egui::Key::Home);
        key(&mut h, egui::Key::Escape);
        h.event(egui::Event::Text("α".into()));
        settle(&mut h);
        h.event(egui::Event::Text("β".into()));
        settle(&mut h);
        assert_eq!(book_ui(&h).editing.as_ref().map(|e| e.2.as_str()), Some("αβ"));
        // Ordinary cursor movement within the same edit must still work.
        key(&mut h, egui::Key::Home);
        h.event(egui::Event::Text("x".into()));
        settle(&mut h);
        assert_eq!(book_ui(&h).editing.as_ref().map(|e| e.2.as_str()), Some("xαβ"));
    }
}

#[test]
fn owner_regression_label_replacement_does_not_reuse_an_old_cursor_position() {
    for imported in [false, true] {
        let mut h = cell_regression_table(imported, "label-typing-order");
        click(&mut h, "B Long Name");
        key(&mut h, egui::Key::F2);
        key(&mut h, egui::Key::Home);
        key(&mut h, egui::Key::Escape);
        h.event(egui::Event::Text("a".into()));
        settle(&mut h);
        h.event(egui::Event::Text("b".into()));
        settle(&mut h);
        assert_eq!(book_ui(&h).editing_label.as_ref().map(|e| e.2.as_str()), Some("ab"));
        key(&mut h, egui::Key::Enter);
        assert_eq!(sheet(&h).columns[1].long_name, "ab");
    }
}

#[test]
fn owner_regression_quick_mouse_drag_keeps_its_start_cell_in_new_and_imported_tables() {
    for imported in [false, true] {
        let mut h = cell_regression_table(imported, "quick-drag");
        let from = worksheet_cell_pos(&h, 0, 0);
        let to = worksheet_cell_pos(&h, 1, 3);
        pause(&mut h);
        h.event(egui::Event::PointerMoved(from));
        h.step();
        h.event(egui::Event::PointerButton {
            pos: from,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        // A real input frame can contain the press and movement together.
        h.event(egui::Event::PointerMoved(to));
        h.step();
        h.event(egui::Event::PointerButton {
            pos: to,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
        settle(&mut h);
        assert_eq!(cells(&h), Sel::Cells { anchor: (0, 0), end: (1, 3) }, "imported={imported}");
    }
}

fn column_id(h: &Harness<'static, ArgosApp>, short: &str) -> ColumnId {
    sheet(h).column_by_name(short).unwrap().id
}

/// Drags over the cells showing these two texts.
fn select_block(h: &mut Harness<'static, ArgosApp>, from: &str, to: &str) {
    let (a, b) = (text_pos(h, from), text_pos(h, to));
    drag(h, a, b);
}

fn paste(h: &mut Harness<'static, ArgosApp>, text: &str) {
    h.event(egui::Event::Paste(text.to_string()));
    settle(h);
}

fn ctrl(h: &mut Harness<'static, ArgosApp>, key: egui::Key) {
    h.key_press_modifiers(egui::Modifiers::COMMAND, key);
    settle(h);
}

#[test]
fn clicking_headers_selects_columns_rows_and_everything_and_dragging_selects_a_block() {
    let mut h = start(vec![data_file("select")]);
    show_window(&mut h, "Book1 - sample.csv");
    let (a, b, c) = (column_id(&h, "A"), column_id(&h, "B"), column_id(&h, "C"));

    // A click on a column name selects the column; Ctrl extends by one, Shift by a range.
    click_text(&mut h, "B(Y1)");
    assert_eq!(book_ui(&h).sel, Sel::Columns);
    assert_eq!(book_ui(&h).selected, vec![b]);
    click_text_with(&mut h, "C(Y1)", egui::Modifiers::COMMAND);
    settle(&mut h);
    assert_eq!(book_ui(&h).selected, vec![b, c]);
    click_text_with(&mut h, "C(Y1)", egui::Modifiers::COMMAND);
    settle(&mut h);
    assert_eq!(book_ui(&h).selected, vec![b], "Ctrl-click on a selected column takes it out again");
    click_text(&mut h, "C(Y1)");
    click_text_with(&mut h, "A(X1)", egui::Modifiers::SHIFT);
    settle(&mut h);
    assert_eq!(book_ui(&h).selected, vec![a, b, c], "Shift-click selects the range");

    // The same selection is what Plot acts on.
    click_text(&mut h, "B(Y1)");
    click_text_with(&mut h, "C(Y1)", egui::Modifiers::SHIFT);
    settle(&mut h);
    menu_path(&mut h, &["Plot", "Symbol", "Scatter"]);
    let plots = &project(&h).graphs().last().unwrap().layers[0].plots;
    assert_eq!(plots.len(), 2, "both selected columns are plotted");

    // A click on a row number selects the row, with the cells themselves not filled.
    let title_x = text_pos(&h, "Long Name").x;
    let row_y = text_pos(&h, "6.5").y;
    click_at(&mut h, egui::pos2(title_x, row_y));
    assert_eq!(book_ui(&h).sel, Sel::Rows { anchor: 2, end: 2 });
    assert!(book_ui(&h).selected.is_empty());
    let target = book_ui(&h).target(sheet(&h)).unwrap();
    assert_eq!((target.columns, target.rows), (vec![0, 1, 2], 2..3));

    // The corner above the row numbers selects everything.
    let corner_y = text_pos(&h, "A(X1)").y;
    click_at(&mut h, egui::pos2(title_x, corner_y));
    assert_eq!(book_ui(&h).sel, Sel::All);
    assert_eq!(book_ui(&h).selected, vec![a, b, c]);

    // Dragging over cells selects a block; the columns it touches are the selected columns.
    select_block(&mut h, "2.5", "20.5");
    assert_eq!(book_ui(&h).sel, Sel::Cells { anchor: (1, 0), end: (2, 1) });
    assert_eq!(book_ui(&h).selected, vec![b, c]);
    let target = book_ui(&h).target(sheet(&h)).unwrap();
    assert_eq!((target.columns, target.rows, target.top_left), (vec![1, 2], 0..2, (1, 0)));
    // Showing another sheet or deleting the columns leaves nothing stale behind.
    menu(&mut h, "Column", "Add New Columns...");
    click(&mut h, "OK");
    menu(&mut h, "Edit", "Undo Add column");
    assert_eq!(book_ui(&h).sel, Sel::Cells { anchor: (1, 0), end: (2, 1) });
}

#[test]
fn copy_gives_tab_separated_text_and_paste_puts_it_back_in_one_undo_step() {
    let mut h = start(vec![data_file("copypaste")]);
    show_window(&mut h, "Book1 - sample.csv");
    select_block(&mut h, "2.5", "20.5");
    ctrl(&mut h, egui::Key::C);
    assert_eq!(h.state().copied, "2.5\t30.5\n4.5\t20.5\n");
    assert_eq!(h.state().doc.undo_label(), Some("Import data"), "copying changes nothing");

    // Paste at the cell two rows down (Ctrl+V reaches the program as an event with the text).
    click_text(&mut h, "6.5");
    let copied = h.state().copied.clone();
    paste(&mut h, &copied);
    assert_eq!(column(&h, "B"), [2.5, 4.5, 2.5, 4.5]);
    assert_eq!(column(&h, "C"), [30.5, 20.5, 30.5, 20.5]);
    assert_eq!(h.state().doc.undo_label(), Some("Paste"));
    assert_eq!(book_ui(&h).sel, Sel::Cells { anchor: (1, 2), end: (2, 3) }, "the pasted block is selected");
    ctrl(&mut h, egui::Key::Z);
    assert_eq!(column(&h, "B"), [2.5, 4.5, 6.5, 8.5]);
    assert_eq!(column(&h, "C"), [30.5, 20.5, 10.5, 0.5]);

    // The Edit menu does the same: Copy including label rows writes the label rows first.
    select_block(&mut h, "2.5", "20.5");
    menu_path(&mut h, &["Edit", "Copy", "Copy including label rows"]);
    assert!(h.state().copied.starts_with("up\tdown\n\t\n\t\n"), "{:?}", h.state().copied);
    assert!(h.state().copied.ends_with("2.5\t30.5\n4.5\t20.5\n"));
}

#[test]
fn owner_regression_clipboard_text_keeps_its_cells_through_copy_cut_paste_and_undo() {
    let values = ["alpha,beta", "x\ty", "line one\nline two", "say \"hi\""];
    for imported in [false, true] {
        let mut h = cell_regression_table(imported, "clipboard-text");
        let a = column_id(&h, "A");
        h.state_mut().doc.apply("Text fixture", |p| {
            p.column_mut(a).unwrap().data = ColumnData::text(values.iter().map(|s| (*s).into()).collect());
        });
        settle(&mut h);
        let before: Vec<_> = (0..4).map(|r| sheet(&h).columns[1].cell_text(r)).collect();
        let column_count = sheet(&h).columns.len();

        click_text(&mut h, "A(X1)");
        ctrl(&mut h, egui::Key::C);
        let copied = h.state().copied.clone();
        assert_eq!(h.state().doc.undo_label(), Some("Text fixture"), "Copy changes no data");
        let at = worksheet_cell_pos(&h, 1, 0);
        click_at(&mut h, at);
        paste(&mut h, &copied);
        let texts =
            |h: &Harness<'static, ArgosApp>| (0..4).map(|r| sheet(h).columns[1].cell_text(r)).collect::<Vec<_>>();
        assert_eq!(texts(&h), values);
        assert_eq!(sheet(&h).columns.len(), column_count, "commas must not grow the sheet");
        assert_eq!(book_ui(&h).sel, Sel::Cells { anchor: (1, 0), end: (1, 3) });
        assert_eq!(h.state().doc.undo_label(), Some("Paste"));

        ctrl(&mut h, egui::Key::X);
        assert_eq!(h.state().copied, copied, "Cut uses the same lossless table text");
        assert!(sheet(&h).columns[1].is_empty());
        assert_eq!(h.state().doc.undo_label(), Some("Cut cells"));
        ctrl(&mut h, egui::Key::Z);
        assert_eq!(texts(&h), values);
        ctrl(&mut h, egui::Key::Z);
        assert_eq!(texts(&h), before, "Undo Paste restores the original destination");
        h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z);
        settle(&mut h);
        assert_eq!(texts(&h), values);
    }
}

#[test]
fn plain_copy_and_copy_full_precision_both_write_every_digit() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-fullprec-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sample.csv");
    std::fs::write(&path, "t,v\n1,0.1234567891234\n2,5\n").unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    ctrl(&mut h, egui::Key::C);
    assert_eq!(
        h.state().copied,
        "0.1234567891234
5
",
        "plain Copy keeps every digit"
    );
    menu_path(&mut h, &["Edit", "Copy", "Copy full precision"]);
    assert_eq!(h.state().copied, "0.1234567891234\n5\n");
}

#[test]
fn paste_that_is_larger_than_the_sheet_adds_rows_and_columns_with_numbers_and_text() {
    let mut h = start(vec![data_file("grow")]);
    show_window(&mut h, "Book1 - sample.csv");
    // The last cell of column B: a 2 x 3 block runs past the last row and the last column.
    click_text(&mut h, "8.5");
    paste(&mut h, "5\t6\t7\n8\t9\t10\n");
    let s = sheet(&h);
    assert_eq!(s.columns.len(), 4, "one column was added");
    assert_eq!(s.row_count(), 5, "and one row");
    assert_eq!(column(&h, "B"), [2.5, 4.5, 6.5, 5.0, 8.0]);
    assert_eq!(column(&h, "C")[3..], [6.0, 9.0]);
    let d = s.column_by_name("D").unwrap().numeric().unwrap();
    assert_eq!(d[3..], [7.0, 10.0]);
    assert!(h.state().status.contains("1 new column"), "{}", h.state().status);
    assert_eq!(h.state().doc.undo_label(), Some("Paste"));
    ctrl(&mut h, egui::Key::Z);
    assert_eq!(sheet(&h).columns.len(), 3);
    assert_eq!(sheet(&h).row_count(), 4);

    // Words stay text, numbers stay numbers; a comma-separated block works as well.
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::NewWorkbook, &ctx);
    settle(&mut h);
    let book = project(&h).workbooks().last().unwrap().id;
    h.state_mut().focus(book);
    settle(&mut h);
    let sheet = project(&h).workbook(book).unwrap().sheet().clone();
    h.state_mut().books.entry(book).or_default().select_cells(&sheet, (0, 0), (0, 0));
    paste(&mut h, "alpha,1.5\nbeta,2\ngamma,x\n");
    let s = project(&h).workbook(book).unwrap().sheet();
    assert_eq!(s.columns.len(), 2);
    // New columns are Text & Numeric (Origin's default), so the words stay as text cells next to numbers.
    let shown = |c: usize| (0..3).map(|r| s.columns[c].cell_text(r)).collect::<Vec<_>>();
    assert_eq!(shown(0), ["alpha", "beta", "gamma"]);
    assert_eq!(shown(1), ["1.5", "2", "x"], "the word stays in a column of numbers");
    assert_eq!(s.columns[1].numeric().unwrap()[..2], [1.5, 2.0]);
    assert!(s.columns[1].numeric().unwrap()[2].is_nan(), "numeric views see the text as missing");
}

#[test]
fn delete_clears_the_selected_cells_and_cut_also_copies_each_in_one_undo_step() {
    let mut h = start(vec![data_file("clear")]);
    show_window(&mut h, "Book1 - sample.csv");
    select_block(&mut h, "2.5", "20.5");
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    assert!(column(&h, "B")[..2].iter().all(|x| x.is_nan()));
    assert_eq!(column(&h, "B")[2..], [6.5, 8.5]);
    assert!(column(&h, "C")[..2].iter().all(|x| x.is_nan()));
    assert_eq!(h.state().doc.undo_label(), Some("Clear cells"));
    ctrl(&mut h, egui::Key::Z);
    assert_eq!(column(&h, "B"), [2.5, 4.5, 6.5, 8.5]);
    assert_eq!(column(&h, "C"), [30.5, 20.5, 10.5, 0.5]);

    // A selected column is emptied completely; the Delete key does not delete the column.
    click_text(&mut h, "C(Y1)");
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    assert!(column(&h, "C").is_empty());
    assert_eq!(sheet(&h).columns.len(), 3);
    ctrl(&mut h, egui::Key::Z);
    assert_eq!(column(&h, "C"), [30.5, 20.5, 10.5, 0.5]);

    // Cut copies first, then clears, as one step.
    select_block(&mut h, "6.5", "10.5");
    ctrl(&mut h, egui::Key::X);
    assert_eq!(h.state().copied, "6.5\t10.5\n");
    assert_eq!(h.state().doc.undo_label(), Some("Cut cells"));
    assert_eq!(column(&h, "B")[2..].iter().filter(|x| x.is_nan()).count(), 1);
    ctrl(&mut h, egui::Key::Z);
    assert_eq!(column(&h, "B"), [2.5, 4.5, 6.5, 8.5]);
}

#[test]
fn a_calculated_column_is_left_alone_by_clear_and_paste() {
    let mut h = start(vec![data_file("locked")]);
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Set Column Values...");
    h.event(egui::Event::Text("col(B)*2".to_string()));
    settle(&mut h);
    click(&mut h, "OK");
    click_text(&mut h, "C(Y1)");
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    assert_eq!(column(&h, "C"), [5.0, 9.0, 13.0, 17.0]);
    assert!(h.state().status.contains("formula"), "{}", h.state().status);
}

#[test]
fn double_clicking_a_label_cell_edits_it_in_place_as_one_undo_step() {
    let mut h = start(vec![data_file("labels")]);
    show_window(&mut h, "Book1 - sample.csv");
    // The cell under the column name in the Long Name row, then Units and Comments.
    let x = text_pos(&h, "B(Y1)").x;
    for (title, text) in [("Long Name", "Signal"), ("Units", "mA"), ("Comments", "Scan 1")] {
        let at = egui::pos2(x, text_pos(&h, title).y);
        double_click_at(&mut h, at);
        assert!(book_ui(&h).editing_label.is_some(), "{title} is being edited");
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.event(egui::Event::Text(text.to_string()));
        settle(&mut h);
        h.key_press(egui::Key::Enter);
        settle(&mut h);
        assert!(book_ui(&h).editing_label.is_none());
        assert_eq!(h.state().doc.undo_label(), Some("Edit label"));
    }
    let b = sheet(&h).column_by_name("B").unwrap();
    assert_eq!((b.long_name.as_str(), b.units.as_str(), b.comments.as_str()), ("Signal", "mA", "Scan 1"));
    // The label is drawn in the band.
    grid_text(&h, "Signal");
    ctrl(&mut h, egui::Key::Z);
    assert_eq!(sheet(&h).column_by_name("B").unwrap().comments, "");
    assert_eq!(sheet(&h).column_by_name("B").unwrap().units, "mA", "one step undoes one label");
    ctrl(&mut h, egui::Key::Z);
    ctrl(&mut h, egui::Key::Z);
    assert_eq!(sheet(&h).column_by_name("B").unwrap().long_name, "up", "all three edits are undone");
    // Escape leaves the label as it was.
    let at = egui::pos2(x, text_pos(&h, "Units").y);
    double_click_at(&mut h, at);
    h.event(egui::Event::Text("zzz".to_string()));
    settle(&mut h);
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert_eq!(sheet(&h).column_by_name("B").unwrap().units, "");
}

#[test]
fn a_user_parameter_gets_a_label_row_with_its_name_and_the_head_shows_designation_and_group() {
    let mut h = start(vec![data_file("params")]);
    show_window(&mut h, "Book1 - sample.csv");
    // Heads: "A(X1)" is the X column, the Y columns after it belong to the same data set.
    for head in ["A(X1)", "B(Y1)", "C(Y1)"] {
        grid_text(&h, head);
    }
    let b = column_id(&h, "B");
    h.state_mut().doc.apply("Set parameter", |p| {
        p.column_mut(b).unwrap().params.insert("Sample".to_string(), "S-7".to_string());
    });
    settle(&mut h);
    grid_text(&h, "Sample");
    grid_text(&h, "S-7");
    // The label rows are in Origin's order above the data.
    let ys: Vec<f32> =
        ["Long Name", "Units", "Comments", "F(x)=", "Sample", "2.5"].iter().map(|t| text_pos(&h, t).y).collect();
    assert!(ys.windows(2).all(|w| w[0] < w[1]), "{ys:?}");
    // A second X column starts the next data set.
    right_click_text(&mut h, "C(Y1)");
    menu_path(&mut h, &["Set As", "X"]);
    grid_text(&h, "C(X2)");
}

#[test]
fn the_lock_mark_shows_the_recalculate_mode_and_the_state_of_a_formula_column() {
    let mut h = start(vec![data_file("lock")]);
    show_window(&mut h, "Book1 - sample.csv");
    assert!(h.query_by_label_contains("Lock of column").is_none(), "no lock without a formula");
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Set Column Values...");
    h.event(egui::Event::Text("col(B)*2".to_string()));
    settle(&mut h);
    choose_recalc(&mut h, "Manual", "Auto");
    click(&mut h, "OK");
    h.get_by_label("Lock of column C: auto, current");
    // The formula text is in the F(x)= row.
    grid_text(&h, "col(B)*2");
}

/// The y positions of these entries of an open menu, which must grow in this order.
fn assert_in_order(h: &Harness<'static, ArgosApp>, names: &[&str]) {
    let ys: Vec<f32> = names.iter().map(|n| menu_entry(h, n).rect().min.y).collect();
    assert!(ys.windows(2).all(|w| w[0] < w[1]), "{names:?} are not in this order on the menu: {ys:?}");
}

#[test]
fn the_column_header_menu_has_origins_items_in_origins_order_and_runs_them() {
    let mut h = start(vec![data_file("headmenu")]);
    h.set_size(egui::vec2(1280.0, 1400.0));
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "C(Y1)");
    assert_eq!(book_ui(&h).selected, vec![column_id(&h, "C")], "right-clicking selects the column first");
    assert_in_order(
        &h,
        &[
            "Plot",
            "Cut",
            "Copy",
            "Copy Columns to...",
            "Paste",
            "Insert",
            "Delete",
            "Clear",
            "Remove Links",
            "Set As",
            "Set As Categorical",
            "Set Column Values...",
            "Set Multiple Columns Values...",
            "Fill Column with",
            "Set Sampling Interval...",
            "Show X Column...",
            "Filter",
            "Mask",
            "Mask Cells by Condition...",
            "Sort Column",
            "Sort Worksheet",
            "Sort Columns by Label...",
            "Reverse Order",
            "Normalize...",
            "Frequency Count...",
            "Statistics on Columns...",
            "Hide/Unhide Columns",
            "Move Columns",
            "Swap Columns...",
            "Column Width...",
            "Slide Show of Dependent Graphs",
            "Add or Update Sparklines...",
            "Format Cells...",
            "Properties...",
        ],
    );
    // What Argos has is enabled, the rest is greyed.
    for have in [
        "Plot",
        "Cut",
        "Copy",
        "Paste",
        "Insert",
        "Delete",
        "Clear",
        "Set As Categorical",
        "Set As",
        "Properties...",
        "Normalize...",
        "Frequency Count...",
    ] {
        assert!(entry_enabled(&h, have), "{have} should be enabled");
    }
    // Clear empties the column and one undo brings it back.
    click_containing(&mut h, "Clear");
    assert!(column(&h, "C").is_empty());
    ctrl(&mut h, egui::Key::Z);
    assert_eq!(column(&h, "C"), [30.5, 20.5, 10.5, 0.5]);
    // Add New Columns asks how many and adds them (T305).
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Add New Columns...");
    click(&mut h, "OK");
    assert_eq!(sheet(&h).columns.len(), 4);
    // Normalize opens its window for the selected column; Statistics on Columns too.
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Normalize...");
    assert!(h.state().analysis.is_some());
    h.state_mut().analysis = None;
    settle(&mut h);
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Statistics on Columns...");
    assert!(h.state().analysis.is_some());
    h.state_mut().analysis = None;
    settle(&mut h);
    // Delete removes the selected column.
    right_click_text(&mut h, "B(Y1)");
    menu_entry(&h, "Delete").click();
    settle(&mut h);
    assert_eq!(sheet(&h).columns.len(), 3, "four columns, one deleted");
    assert!(sheet(&h).column_by_name("B").is_none());
}

#[test]
fn the_cell_and_row_menus_copy_and_clear_and_grey_what_argos_lacks() {
    let mut h = start(vec![data_file("cellmenu")]);
    h.set_size(egui::vec2(1280.0, 1400.0));
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "6.5");
    assert_eq!(book_ui(&h).sel, Sel::Cells { anchor: (1, 2), end: (1, 2) }, "right-clicking selects the cell");
    assert_in_order(
        &h,
        &["Cut", "Copy", "Paste", "Paste Transpose", "Insert", "Clear", "Insert Graph...", "Format Cells..."],
    );
    assert!(entry_enabled(&h, "Copy"));
    assert!(entry_enabled(&h, "Paste Transpose"), "T86");
    assert!(entry_enabled(&h, "Paste Link"), "T211");
    assert!(entry_enabled(&h, "Insert Graph..."), "T194");
    click_containing(&mut h, "Clear");
    assert!(column(&h, "B")[2].is_nan());
    ctrl(&mut h, egui::Key::Z);
    assert_eq!(column(&h, "B")[2], 6.5);

    // The row number's menu is the short list.
    let title_x = text_pos(&h, "Long Name").x;
    let at = egui::pos2(title_x, text_pos(&h, "6.5").y);
    h.event(egui::Event::PointerMoved(at));
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Secondary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.step();
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Secondary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    settle(&mut h);
    assert_eq!(book_ui(&h).sel, Sel::Rows { anchor: 2, end: 2 });
    assert_in_order(&h, &["Cut", "Copy", "Paste", "Insert", "Delete", "Clear", "Insert Graph...", "Format Cells..."]);
    assert!(h.query_by_label("Paste Transpose").is_none(), "the row menu is the short form");
    click_containing(&mut h, "Copy");
    assert_eq!(h.state().copied, "3\t6.5\t10.5\n");
}

/// Right-clicks the tab of a sheet.
fn right_click_tab(h: &mut Harness<'static, ArgosApp>, name: &str) {
    right_click(h, name);
}

#[test]
fn the_sheet_tab_menu_adds_duplicates_renames_and_deletes_sheets() {
    let mut h = start(vec![data_file("tabs")]);
    show_window(&mut h, "Book1 - sample.csv");
    let first = sheet(&h).name.clone();
    right_click_tab(&mut h, &first);
    assert_in_order(
        &h,
        &[
            "Insert",
            "Delete",
            "Add",
            "Add Graph as Sheet...",
            "Add Notes as Sheet",
            "Duplicate Without Data",
            "Duplicate",
            "Sheet Name to Show",
            "Name and Comments...",
            "Navigate...",
        ],
    );
    assert!(entry_enabled(&h, "Add Notes as Sheet"), "Add Notes as Sheet works (T188)");
    menu_entry(&h, "Add").click();
    settle(&mut h);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 2);
    assert_eq!(project(&h).workbooks().next().unwrap().active_sheet, 1, "the new sheet is shown");
    ctrl(&mut h, egui::Key::Z);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1);

    // Duplicate copies the data under new column ids.
    right_click_tab(&mut h, &first);
    menu_entry(&h, "Duplicate").click();
    settle(&mut h);
    let book = project(&h).workbooks().next().unwrap();
    assert_eq!(book.sheets.len(), 2);
    assert_eq!(book.sheets[1].columns.len(), 3);
    assert_ne!(book.sheets[1].columns[0].id, book.sheets[0].columns[0].id);
    assert_eq!(book.sheets[1].columns[1].numeric(), book.sheets[0].columns[1].numeric());
    let copy_name = book.sheets[1].name.clone();

    // Name and Comments asks for a name and renames the sheet.
    right_click_tab(&mut h, &copy_name);
    menu_entry(&h, "Name and Comments...").click();
    settle(&mut h);
    h.state_mut().sheet_name.as_mut().expect("the dialog is open").name = "Run 2".to_string();
    click(&mut h, "OK");
    assert_eq!(project(&h).workbooks().next().unwrap().sheets[1].name, "Run 2");
    assert_eq!(h.state().doc.undo_label(), Some("Rename sheet"));

    // Names are compared without regard to case: "RUN 2" would clash with "Run 2".
    right_click_tab(&mut h, &first);
    menu_entry(&h, "Name and Comments...").click();
    settle(&mut h);
    h.state_mut().sheet_name.as_mut().expect("the dialog is open").name = "RUN 2".to_string();
    click(&mut h, "OK");
    assert_eq!(project(&h).workbooks().next().unwrap().sheets[0].name, first, "the clash was refused");
    assert!(h.state().status.contains("no other sheet"), "{}", h.state().status);

    // Delete removes the sheet; the last sheet cannot be deleted.
    right_click_tab(&mut h, "Run 2");
    menu_entry(&h, "Delete").click();
    settle(&mut h);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1);
    right_click_tab(&mut h, &first);
    menu_entry(&h, "Delete").click();
    settle(&mut h);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1);
    assert!(h.state().status.contains("at least one sheet"));
}

#[test]
fn worksheet_comments_apply_and_undo_from_the_sheet_tab_dialog() {
    let mut h = start(vec![data_file("sheet-tab-comments")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Add second sheet", |p| {
        p.workbook_mut(book).unwrap().sheets.push(argos_core::Worksheet::new("Other"));
    });
    settle(&mut h);
    let before = project(&h).workbook(book).unwrap().clone();
    let tab = before.sheets[0].name.clone();
    let open_info = |h: &mut Harness<'static, ArgosApp>| {
        let at =
            h.query_all_by_label(&tab).map(|node| node.rect().center()).max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
        right_click_at(h, at);
        menu_entry(h, "Name and Comments...").click();
        settle(h);
        assert!(h.state().sheet_name.is_some());
    };
    let write_comments = |h: &mut Harness<'static, ArgosApp>, text: &str| {
        h.get_by_role(egui::accesskit::Role::MultilineTextInput).focus();
        settle(h);
        h.event(egui::Event::Text(text.to_string()));
        settle(h);
    };
    open_info(&mut h);
    write_comments(&mut h, "Discard this note");
    click(&mut h, "Cancel");
    assert_eq!(project(&h).workbook(book), Some(&before));

    open_info(&mut h);
    let comments = "Scan at 25 °C\nSecond sweep.";
    write_comments(&mut h, comments);
    click(&mut h, "OK");
    assert!(h.state().sheet_name.is_none());
    let mut expected = before.clone();
    expected.sheets[0].comments = comments.into();
    assert_eq!(project(&h).workbook(book), Some(&expected));
    assert_eq!(h.state().doc.undo_label(), Some("Edit sheet comments"));

    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbook(book), Some(&before));
    h.state_mut().apply(Action::Redo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbook(book), Some(&expected));
    open_info(&mut h);
    assert_eq!(h.state().sheet_name.as_ref().unwrap().comments, comments);
    click(&mut h, "Cancel");
}

#[test]
fn the_corner_menu_lists_origins_view_switches() {
    let mut h = start(vec![data_file("corner")]);
    show_window(&mut h, "Book1 - sample.csv");
    let title_x = text_pos(&h, "Long Name").x;
    let at = egui::pos2(title_x, text_pos(&h, "A(X1)").y);
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
    }
    settle(&mut h);
    assert_in_order(
        &h,
        &[
            "✓ Long Name",
            "✓ Units",
            "✓ F(x)=",
            "✓ Row Labels for Column Label Rows",
            "✓ Column Header",
            "✓ Row Header",
            "✓ Column Grid",
            "✓ Row Grid",
            "Page Break Preview Lines",
        ],
    );
    // T92: both headers can be switched off. Page Break Preview Lines stays grey.
    assert!(entry_enabled(&h, "✓ Column Grid"));
    assert!(entry_enabled(&h, "✓ Column Header"));
    assert!(entry_enabled(&h, "✓ Row Header"));
}

#[test]
fn the_grid_shows_five_decimals_and_blank_for_missing_values() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-five-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sample.csv");
    std::fs::write(&path, "t,v\n1,0.841470984807897\n2,\n3,-0.7568\n").unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - sample.csv");
    grid_text(&h, "0.84147");
    grid_text(&h, "-0.7568");
    assert!(h.query_all(By::new().role(egui::accesskit::Role::Label).value("--")).next().is_none());
}

// ----- toolbars --------------------------------------------------------------------------------

macro_rules! bar_button {
    ($h:expr, $bar:expr, $tip:expr) => {
        $h.get_by_label(&format!("{} toolbar: {}", $bar, $tip))
    };
}

fn bar_button_shown(h: &Harness<'static, ArgosApp>, bar: &str, tip: &str) -> bool {
    h.query_by_label(&format!("{bar} toolbar: {tip}")).is_some()
}

#[test]
fn clicking_line_in_the_2d_graphs_bar_with_a_column_selected_makes_a_line_graph() {
    let mut h = start(vec![data_file("tb-line")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    let c = project(&h).workbooks().next().unwrap().sheet().column_by_name("C").unwrap().id;
    let before = project(&h).graphs().count();
    bar_button!(h, "2D Graphs", "Line").click();
    settle(&mut h);
    let graphs: Vec<_> = project(&h).graphs().collect();
    assert_eq!(graphs.len(), before + 1);
    let plots = &graphs[before].layers[0].plots;
    assert_eq!(plots.len(), 1);
    assert_eq!(plots[0].y, c);
}

#[test]
fn a_bar_is_hidden_and_shown_again_from_view_toolbars() {
    let mut h = start(Vec::new());
    assert!(bar_button_shown(&h, "Tools", "Pointer"));
    menu(&mut h, "View", "Toolbars...");
    settle(&mut h);
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Tools").click();
    settle(&mut h);
    assert!(!bar_button_shown(&h, "Tools", "Pointer"), "the Tools bar is hidden");
    assert!(bar_button_shown(&h, "Standard", "Open"), "the other bars stay");
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Tools").click();
    settle(&mut h);
    assert!(bar_button_shown(&h, "Tools", "Pointer"), "and shown again");
}

#[test]
fn ctrl_t_opens_the_toolbars_window() {
    let mut h = start(Vec::new());
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::T);
    settle(&mut h);
    assert!(h.state().toolbars.dialog);
}

#[test]
fn new_layout_is_live_and_enabled_toolbar_buttons_follow_the_selection() {
    let mut h = start(vec![data_file("tb-grey")]);
    show_window(&mut h, "Book1 - sample.csv");
    // New Layout (T237), the last greyed toolbar button, now makes a page.
    assert!(!bar_button!(h, "Standard", "New Layout").accesskit_node().is_disabled());
    let windows = project(&h).windows.len();
    bar_button!(h, "Standard", "New Layout").click();
    settle(&mut h);
    assert_eq!(project(&h).windows.len(), windows + 1, "New Layout makes a page");
    // Line needs a selected column.
    click_text(&mut h, "C(Y1)");
    assert!(!bar_button!(h, "2D Graphs", "Line").accesskit_node().is_disabled());
    // Set as X is enabled only with columns selected; Pointer is on.
    assert!(!bar_button!(h, "Column", "Set as X").accesskit_node().is_disabled());
    assert!(!bar_button!(h, "Tools", "Pointer").accesskit_node().is_disabled());
    assert!(bar_button!(h, "Tools", "Scale In").accesskit_node().is_disabled());
}

#[test]
fn toolbar_buttons_follow_the_window_type() {
    let mut h = start(vec![data_file("tb-kind")]);
    click(&mut h, "Title Graph1 - sample");
    // In a graph window the plot buttons have no worksheet to plot from.
    assert!(bar_button!(h, "2D Graphs", "Line").accesskit_node().is_disabled());
    assert!(bar_button!(h, "Standard", "Add New Columns").accesskit_node().is_disabled());
    assert!(!bar_button!(h, "Standard", "Open").accesskit_node().is_disabled());
}

// ----- the side panels (ADR 0007, step 7) -------------------------------------------------

fn move_pointer(h: &mut Harness<'static, ArgosApp>, at: egui::Pos2) {
    h.event(egui::Event::PointerMoved(at));
    settle(h);
}

/// A point in the middle of the grey workspace, away from every panel and window.
fn empty_workspace_point() -> egui::Pos2 {
    egui::pos2(900.0, 650.0)
}

/// True when a plain label (the status bar boxes, the log lines) shows exactly this text.
fn label_text(h: &Harness<'static, ArgosApp>, text: &str) -> bool {
    h.query(By::new().role(egui::accesskit::Role::Label).value(text)).is_some()
}

/// True when some plain label shows text that contains this.
fn label_containing(h: &Harness<'static, ArgosApp>, text: &str) -> bool {
    h.query_all(By::new().role(egui::accesskit::Role::Label))
        .any(|n| n.accesskit_node().value().is_some_and(|v| v.contains(text)))
}

#[test]
fn the_explorer_slides_out_when_the_mouse_is_on_its_tab_and_goes_when_the_mouse_leaves() {
    let mut h = start_auto_hide(vec![data_file("hover")]);
    // At rest only the vertical tab names are on screen, not the rows.
    assert!(h.query_by_label("Project Explorer tab").is_some());
    assert!(h.query_by_label("Book1 - sample.csv").is_none());
    assert_eq!(h.state().panels.flyout(), None);
    h.get_by_label("Project Explorer tab").hover();
    settle(&mut h);
    assert_eq!(h.state().panels.flyout(), Some(PanelId::Explorer));
    assert!(h.query_by_label("Book1 - sample.csv").is_some(), "the window list is shown");
    assert!(h.query_by_label("Graph1 - sample").is_some());
    // Moving into the panel keeps it open; moving to the workspace closes it.
    let row = h.get_by_label("Book1 - sample.csv").rect().center();
    move_pointer(&mut h, row);
    assert_eq!(h.state().panels.flyout(), Some(PanelId::Explorer));
    move_pointer(&mut h, empty_workspace_point());
    assert_eq!(h.state().panels.flyout(), None);
    assert!(h.query_by_label("Book1 - sample.csv").is_none());
}

#[test]
fn a_click_on_the_tab_keeps_the_panel_open_until_a_click_elsewhere() {
    let mut h = start_auto_hide(vec![data_file("sticky")]);
    click(&mut h, "Project Explorer tab");
    move_pointer(&mut h, empty_workspace_point());
    assert_eq!(h.state().panels.flyout(), Some(PanelId::Explorer), "opened by a click, it stays");
    click_at(&mut h, empty_workspace_point());
    assert_eq!(h.state().panels.flyout(), None);
}

#[test]
fn the_pin_docks_the_explorer_and_the_same_button_lets_it_go_back_to_the_strip() {
    let mut h = start_auto_hide(vec![data_file("pin")]);
    h.get_by_label("Project Explorer tab").hover();
    settle(&mut h);
    click(&mut h, "Pin Project Explorer");
    assert!(h.state().panels.is_pinned(PanelId::Explorer));
    assert_eq!(h.state().panels.flyout(), None);
    assert!(h.query_by_label("Project Explorer tab").is_none(), "a docked panel has no tab");
    move_pointer(&mut h, empty_workspace_point());
    assert!(h.query_by_label("Book1 - sample.csv").is_some(), "still on screen with the mouse elsewhere");
    click(&mut h, "Auto Hide Project Explorer");
    assert!(!h.state().panels.is_pinned(PanelId::Explorer));
    assert!(h.query_by_label("Project Explorer tab").is_some());
    click_at(&mut h, empty_workspace_point());
    assert!(h.query_by_label("Book1 - sample.csv").is_none());
}

#[test]
fn alt_1_and_the_view_menu_hide_and_show_the_project_explorer() {
    let mut h = start_auto_hide(vec![data_file("alt1")]);
    assert!(h.state().panels.is_shown(PanelId::Explorer));
    h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::Num1);
    settle(&mut h);
    assert!(!h.state().panels.is_shown(PanelId::Explorer));
    assert!(h.query_by_label("Project Explorer tab").is_none(), "its tab is gone");
    h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::Num1);
    settle(&mut h);
    assert!(h.state().panels.is_shown(PanelId::Explorer));
    assert!(h.query_by_label("Book1 - sample.csv").is_some(), "shown again, slid out");
    // The same through the menu.
    menu(&mut h, "View", "Project Explorer");
    assert!(!h.state().panels.is_shown(PanelId::Explorer));
    // The X button of the panel hides it too.
    menu(&mut h, "View", "Project Explorer");
    assert!(h.state().panels.is_shown(PanelId::Explorer));
    click(&mut h, "Close Project Explorer");
    assert!(!h.state().panels.is_shown(PanelId::Explorer));
}

#[test]
fn a_double_click_shows_and_activates_a_window_and_a_single_click_only_selects_the_row() {
    let mut h = start(vec![data_file("dbl")]);
    let (book, graph) = window_ids(&h);
    click(&mut h, "Close Graph1 - sample");
    assert_eq!(h.state().active, Some(book));
    pause(&mut h);
    click(&mut h, "Graph1 - sample");
    assert_eq!(h.state().panels.explorer.selected, Some(graph), "the row is selected");
    assert_eq!(h.state().active, Some(book), "but nothing is activated");
    assert!(h.query_by_label("Title Graph1 - sample").is_none());
    show_window(&mut h, "Graph1 - sample");
    assert_eq!(h.state().active, Some(graph));
    assert!(h.query_by_label("Title Graph1 - sample").is_some());
}

#[test]
fn the_explorer_lists_name_long_name_short_name_and_type_with_the_active_window_in_bold() {
    let mut h = start(vec![data_file("cols")]);
    let (book, graph) = window_ids(&h);
    for head in ["Name", "Long Name", "Short Name", "Type"] {
        assert!(h.query_by_label(&format!("Sort by {head}")).is_some(), "{head}");
    }
    assert_eq!(h.state().panels.explorer.bold, vec![graph], "the graph was made last and is active");
    show_window(&mut h, "Book1 - sample.csv");
    assert_eq!(h.state().panels.explorer.bold, vec![book]);
    // The folder tree shows the root, named after the project (this one has no file yet).
    assert!(h.query_by_label("UNTITLED").is_some());
}

#[test]
fn the_short_name_of_a_window_follows_origins_rule_and_a_taken_one_is_refused() {
    let mut h = start(vec![data_file("shortname")]);
    let (book, graph) = window_ids(&h);
    right_click(&mut h, "Book1 - sample.csv");
    click(&mut h, "Properties...");
    // spaces and symbols dropped, a leading digit gets an A, 13 characters at most (Origin 2016)
    h.state_mut().rename.as_mut().unwrap().short_name = "2026 raw data, run #3".to_string();
    click(&mut h, "OK");
    assert!(h.state().rename.is_none());
    assert_eq!(project(&h).window(book).unwrap().name(), "A2026rawdatar");
    assert_eq!(h.state().doc.undo_label(), Some("Rename window"));
    // the graph's name is taken: refused with a message, the window stays open
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::RenameWindow(graph), &ctx);
    settle(&mut h);
    h.state_mut().rename.as_mut().unwrap().short_name = "a2026RAWDATAR".to_string();
    click(&mut h, "OK");
    assert!(h.state().rename.as_ref().is_some_and(|r| r.error.is_some()), "refused");
    assert_eq!(project(&h).window(graph).unwrap().name(), "Graph1");
    // A graph keeps _ and -, may start with a digit and takes 24 characters (Origin 2016, 2026-12-02).
    assert!(has_label(&h, "Letters, digits, _ and -, at most 24 characters (as in Origin)."));
    h.state_mut().rename.as_mut().unwrap().short_name = "2026 raw_data-run #3 (final)".to_string();
    click(&mut h, "OK");
    assert_eq!(project(&h).window(graph).unwrap().name(), "2026raw_data-run3final");
}

#[test]
fn the_window_menu_of_the_explorer_has_origins_commands_and_the_live_ones_work() {
    let mut h = start(vec![data_file("ctx")]);
    let (book, graph) = window_ids(&h);
    right_click(&mut h, "Book1 - sample.csv");
    for name in ["Show", "Hide", "Rename...", "Delete", "Duplicate", "Properties..."] {
        assert!(h.query_by_label(name).is_some(), "{name}");
    }
    assert!(!h.get_by_label("Duplicate").accesskit_node().is_disabled(), "the window can be duplicated");
    click(&mut h, "Hide");
    assert!(!h.state().workspace.is_shown(book));
    assert_eq!(project(&h).workbooks().count(), 1, "hiding keeps the data");
    right_click(&mut h, "Graph1 - sample");
    click(&mut h, "Properties...");
    assert!(h.state().rename.as_ref().is_some_and(|r| r.window == graph));
    click(&mut h, "Cancel");
    right_click(&mut h, "Book1 - sample.csv");
    click(&mut h, "Show");
    assert!(h.state().workspace.is_shown(book));
    assert_eq!(h.state().active, Some(book));
}

#[test]
fn windows_move_into_folders_and_the_list_shows_the_selected_folder() {
    let mut h = start(vec![data_file("folders")]);
    let (book, graph) = window_ids(&h);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::NewFolder(Vec::new()), &ctx);
    settle(&mut h);
    assert_eq!(project(&h).root.folders.len(), 1);
    assert_eq!(h.state().panels.explorer.folder, vec![0], "the new folder is selected");
    assert!(h.query_by_label("Folder1").is_some(), "and shown in the tree");
    h.state_mut().apply(Action::MoveWindow { window: book, folder: vec![0] }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).root.folders[0].windows, [book]);
    // Folder1 is selected: its list holds the book only.
    assert!(h.query_by_label("Book1 - sample.csv").is_some());
    assert!(h.query_by_label("Graph1 - sample").is_none());
    click(&mut h, "UNTITLED");
    assert!(h.query_by_label("Book1 - sample.csv").is_none(), "the root lists what no folder holds");
    assert!(h.query_by_label("Graph1 - sample").is_some());
    assert_eq!(h.state().panels.explorer.folder, Vec::<usize>::new());
    // One undo step moves it back, another removes the folder.
    h.state_mut().apply(Action::Undo, &ctx);
    assert!(project(&h).root.folders[0].windows.is_empty());
    h.state_mut().apply(Action::Undo, &ctx);
    assert!(project(&h).root.folders.is_empty());
    assert!(project(&h).window(graph).is_some());
}

#[test]
fn dragging_a_row_onto_a_folder_moves_the_window_into_it() {
    let mut h = start(vec![data_file("drag")]);
    let (book, _) = window_ids(&h);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::NewFolder(Vec::new()), &ctx);
    click(&mut h, "UNTITLED");
    pause(&mut h);
    let from = h.get_by_label("Book1 - sample.csv").rect().center();
    let to = h.get_by_label("Folder1").rect().center();
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.event(egui::Event::PointerMoved(from));
    h.step();
    h.event(button(from, true));
    h.step();
    for k in 1..=6 {
        h.event(egui::Event::PointerMoved(from + (to - from) * (k as f32 / 6.0)));
        h.step();
    }
    h.event(button(to, false));
    h.step();
    settle(&mut h);
    assert_eq!(project(&h).root.folders[0].windows, [book], "dropped on the folder");
    assert_eq!(h.state().doc.undo_label(), Some("Move window"));
}

/// How many pixels of the rendered graph are close to this colour.
fn pixels_like(h: &Harness<'static, ArgosApp>, graph: WindowId, c: argos_core::Color) -> usize {
    let raster = argos_plot::render_raster(project(h), graph, 1.0).expect("the graph renders");
    let near = |a: u8, b: u8| a.abs_diff(b) < 24;
    raster
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| near(p[0], c.r) && near(p[1], c.g) && near(p[2], c.b) && p[3] > 200)
        .count()
}

#[test]
fn the_object_manager_lists_the_plots_and_a_tick_box_hides_one_from_the_graph() {
    let mut h = start_auto_hide(vec![data_file("om")]);
    let (_, graph) = window_ids(&h);
    h.get_by_label("Object Manager tab").hover();
    settle(&mut h);
    assert_eq!(h.state().panels.flyout(), Some(PanelId::Objects));
    assert!(h.query_by_label("Show layer: Layer1").is_some());
    // Origin's lines are 0.5 pt thin; thicken them so that the pixel count is steady.
    h.state_mut().doc.apply("Line width", |p| {
        for plot in &mut p.graph_mut(graph).unwrap().layers[0].plots {
            plot.line.width_pt = 3.0;
        }
    });
    settle(&mut h);
    let plots = project(&h).graph(graph).unwrap().layers[0].plots.clone();
    assert_eq!(plots.len(), 2);
    let second = plots[1].line.color;
    let before = pixels_like(&h, graph, second);
    assert!(before > 20, "the second plot is drawn: {before}");
    let tick = format!("Show plot: {}", project(&h).plot_label(&plots[1]));
    assert!(h.query_by_label(&tick).is_some());
    click(&mut h, &tick);
    assert!(!project(&h).graph(graph).unwrap().layers[0].plots[1].visible);
    assert!(project(&h).graph(graph).unwrap().layers[0].plots[0].visible, "the other plot stays");
    assert_eq!(pixels_like(&h, graph, second), 0, "it is gone from the rendered graph");
    assert_eq!(h.state().doc.undo_label(), Some("Hide plot"));
    // The tick comes back with Undo, and the layer's tick box acts on all of its plots.
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert!(pixels_like(&h, graph, second) > 20);
    click(&mut h, "Show layer: Layer1");
    assert!(project(&h).graph(graph).unwrap().layers[0].plots.iter().all(|p| !p.visible));
    click(&mut h, "Show layer: Layer1");
    assert!(project(&h).graph(graph).unwrap().layers[0].plots.iter().all(|p| p.visible));
}

/// Where the row of the docked Object Manager with this label is (the same name can also be in
/// a dialog, which lies further left).
fn in_right_panel(h: &Harness<'static, ArgosApp>, label: &str) -> egui::Pos2 {
    h.query_all_by_label(label)
        .max_by(|a, b| a.rect().min.x.total_cmp(&b.rect().min.x))
        .unwrap_or_else(|| panic!("no {label:?}"))
        .rect()
        .center()
}

#[test]
fn the_object_manager_selection_is_the_one_of_plot_details() {
    let mut h = start(vec![data_file("om-sel")]);
    let (_, graph) = window_ids(&h);
    h.state_mut().panels.set_pinned(PanelId::Objects, true);
    settle(&mut h);
    let plots = project(&h).graph(graph).unwrap().layers[0].plots.clone();
    let name = project(&h).plot_label(&plots[1]);
    // A double click on the second plot opens Plot Details with that plot selected.
    let at = in_right_panel(&h, &name);
    double_click_at(&mut h, at);
    let dialog = h.state().graph_props.as_ref().expect("Plot Details is open");
    assert_eq!(dialog.selected_plot(), 1);
    // Choosing the first one in the Object Manager moves the selection of the dialog.
    pause(&mut h);
    let first = project(&h).plot_label(&plots[0]);
    let at = in_right_panel(&h, &first);
    click_at(&mut h, at);
    assert_eq!(h.state().graph_props.as_ref().unwrap().selected_plot(), 0);
    assert_eq!(h.state().panels.objects.selected, Some((0, Some(0))));
}

#[test]
fn plot_details_drop_lines_label_and_fill_tabs_change_the_plot() {
    let mut h = start(vec![data_file("pd-decor")]);
    let (_, graph) = window_ids(&h);
    h.state_mut().panels.set_pinned(PanelId::Objects, true);
    settle(&mut h);
    let plots = project(&h).graph(graph).unwrap().layers[0].plots.clone();
    let open = |h: &mut Harness<'static, ArgosApp>| {
        let at = in_right_panel(h, &project(h).plot_label(&plots[0]));
        double_click_at(h, at);
        assert!(h.state().graph_props.is_some(), "Plot Details is open");
    };
    open(&mut h);
    click(&mut h, "Drop Lines");
    click(&mut h, "Vertical");
    click(&mut h, "Label");
    click(&mut h, "Enable");
    click(&mut h, "Line");
    click(&mut h, "Fill Area Under Curve");
    click(&mut h, "OK");
    let decor = &project(&h).graph(graph).unwrap().layers[0].plots[0].decor;
    assert!(decor.drop.vertical.on && !decor.drop.horizontal.on);
    assert!(decor.labels.enable);
    let line = project(&h).graph(graph).unwrap().layers[0].plots[0].line.color;
    assert_eq!(decor.fill_under, Some(line), "the fill starts in the line's colour");
}

#[test]
fn plot_details_symbol_tab_offers_origins_shapes_interiors_and_fill_colour() {
    let mut h = start(vec![data_file("pd-symbol")]);
    let (_, graph) = window_ids(&h);
    h.state_mut().doc.apply("Scatter", |p| {
        let layer = &mut p.graph_mut(graph).unwrap().layers[0];
        layer.group_style.dependent = false;
        layer.plots[0].kind = argos_core::graph::PlotKind::Scatter;
    });
    h.state_mut().panels.set_pinned(PanelId::Objects, true);
    settle(&mut h);
    let plots = project(&h).graph(graph).unwrap().layers[0].plots.clone();
    let at = in_right_panel(&h, &project(&h).plot_label(&plots[0]));
    double_click_at(&mut h, at);
    assert!(h.state().graph_props.is_some(), "Plot Details is open");
    click(&mut h, "Symbol");
    assert!(has_label(&h, "Fill Color"));
    let shape = project(&h).graph(graph).unwrap().layers[0].plots[0].symbol.shape.label();
    choose_recalc(&mut h, shape, "Hexagon");
    let interior = project(&h).graph(graph).unwrap().layers[0].plots[0].symbol.effective_interior().label();
    choose_recalc(&mut h, interior, "Half Up");
    click(&mut h, "OK");
    let sym = &project(&h).graph(graph).unwrap().layers[0].plots[0].symbol;
    assert_eq!(sym.interior, Some(argos_core::graph::SymbolInterior::HalfUp));
    assert_eq!(sym.shape, argos_core::graph::SymbolShape::Hexagon);
}

#[test]
fn the_group_tab_chooses_one_of_origins_named_colour_lists() {
    let mut h = start(vec![data_file("pd-colorlist")]);
    let (_, graph) = window_ids(&h);
    h.state_mut().panels.set_pinned(PanelId::Objects, true);
    settle(&mut h);
    let plots = project(&h).graph(graph).unwrap().layers[0].plots.clone();
    let at = in_right_panel(&h, &project(&h).plot_label(&plots[0]));
    double_click_at(&mut h, at);
    assert!(h.state().graph_props.is_some(), "Plot Details is open");
    click(&mut h, "Group");
    choose_recalc(&mut h, "Default", "Q03 Rainbow7");
    click(&mut h, "OK");
    let layer = &project(&h).graph(graph).unwrap().layers[0];
    assert_eq!(layer.palette.list.as_deref(), Some("Q03 Rainbow7"));
    let colors: Vec<argos_core::Color> = layer.plots.iter().map(|q| q.line.color).collect();
    let want = argos_core::template::color_list("Q03").unwrap().1;
    assert_eq!(colors, want[..colors.len()], "the plots take the list's colours in order");
}

#[test]
fn a_dependent_group_shares_a_change_and_an_independent_one_does_not() {
    let mut h = start(vec![data_file("pd-group")]);
    let (_, graph) = window_ids(&h);
    h.state_mut().panels.set_pinned(PanelId::Objects, true);
    settle(&mut h);
    let plots = project(&h).graph(graph).unwrap().layers[0].plots.clone();
    assert!(plots.len() >= 2);
    let open = |h: &mut Harness<'static, ArgosApp>| {
        let at = in_right_panel(h, &project(h).plot_label(&plots[0]));
        double_click_at(h, at);
        assert!(h.state().graph_props.is_some(), "Plot Details is open");
    };
    // Origin's default is Dependent: a drop line ticked on the first plot is drawn on every plot.
    open(&mut h);
    click(&mut h, "Group");
    assert!(has_label(&h, "Edit Mode") && has_label(&h, "Group Members") && has_label(&h, "Line Style"));
    click(&mut h, "Drop Lines");
    click(&mut h, "Vertical");
    click(&mut h, "OK");
    let layer = &project(&h).graph(graph).unwrap().layers[0];
    assert!(layer.group_style.dependent);
    assert!(layer.plots.iter().all(|q| q.decor.drop.vertical.on), "every member follows");
    // Independent: only the plot that is changed.
    pause(&mut h);
    open(&mut h);
    click(&mut h, "Group");
    click(&mut h, "Independent");
    click(&mut h, "Drop Lines");
    click(&mut h, "Horizontal");
    click(&mut h, "OK");
    let layer = &project(&h).graph(graph).unwrap().layers[0];
    assert!(!layer.group_style.dependent);
    assert!(layer.plots[0].decor.drop.horizontal.on);
    assert!(layer.plots[1..].iter().all(|q| !q.decor.drop.horizontal.on), "the others are left alone");
    // Each member has an Offset tab; it is greyed until the layer stacks Individually.
    pause(&mut h);
    open(&mut h);
    click(&mut h, "Offset");
    assert!(has_label(&h, "X") && has_label(&h, "Y"));
    click(&mut h, "Cancel");
    assert!(project(&h).graph(graph).unwrap().layers[0].plot_offsets.is_empty(), "looking changes nothing");
}

#[test]
fn the_workbook_button_of_plot_details_brings_the_plots_worksheet_forward() {
    let mut h = start(vec![data_file("pd-workbook")]);
    let (book, graph) = window_ids(&h);
    h.state_mut().panels.set_pinned(PanelId::Objects, true);
    settle(&mut h);
    let plots = project(&h).graph(graph).unwrap().layers[0].plots.clone();
    let at = in_right_panel(&h, &project(&h).plot_label(&plots[0]));
    double_click_at(&mut h, at);
    assert_eq!(h.state().active, Some(graph));
    click(&mut h, "Workbook");
    assert_eq!(h.state().active, Some(book), "the worksheet of the plot is in front");
}

#[test]
fn f12_opens_origins_layer_contents_window_that_removes_adds_and_groups_plots() {
    let mut h = start(vec![data_file("layer-contents")]);
    let (_, graph) = window_ids(&h);
    assert_eq!(h.state().active, Some(graph), "the graph is in front");
    let plots_before = project(&h).graph(graph).unwrap().layers[0].plots.len();
    assert!(plots_before >= 2);
    h.key_press(egui::Key::F12);
    settle(&mut h);
    assert!(h.state().layer_contents.is_some(), "F12 opens Layer Contents");
    for label in ["Book Name", "Short Name", "Plot Type", "Rescale on Apply", "Layer Properties...", "Close"] {
        assert!(has_label(&h, label), "{label}");
    }
    // Remove the last plot, then Cancel brings it back.
    let last = project(&h).graph(graph).unwrap().layers[0].plots.last().unwrap().y;
    let short = format!("{}(Y)", project(&h).column(last).unwrap().short_name);
    let right =
        h.query_all_by_label(&short).max_by(|a, b| a.rect().min.x.total_cmp(&b.rect().min.x)).unwrap().rect().center();
    click_at(&mut h, right);
    click(&mut h, "<=");
    assert_eq!(project(&h).graph(graph).unwrap().layers[0].plots.len(), plots_before - 1);
    click(&mut h, "Cancel");
    assert_eq!(project(&h).graph(graph).unwrap().layers[0].plots.len(), plots_before, "Cancel undoes it");
    // Remove it again and add it back from the left list; then group two plots.
    pause(&mut h);
    h.key_press(egui::Key::F12);
    settle(&mut h);
    let right =
        h.query_all_by_label(&short).max_by(|a, b| a.rect().min.x.total_cmp(&b.rect().min.x)).unwrap().rect().center();
    click_at(&mut h, right);
    click(&mut h, "<=");
    click(&mut h, &short);
    click(&mut h, "=>");
    let layer = &project(&h).graph(graph).unwrap().layers[0];
    assert_eq!(layer.plots.len(), plots_before);
    assert_eq!(layer.plots.last().unwrap().y, last, "added at the end");
    click(&mut h, "Close");
    assert!(h.state().layer_contents.is_none(), "Close closes the window");
}

#[test]
fn plot_setup_opens_from_the_graph_menu_and_from_layer_contents() {
    let mut h = start(vec![data_file("plot-setup")]);
    let (_, graph) = window_ids(&h);
    let before = project(&h).graph(graph).unwrap().clone();
    menu_path(&mut h, &["Graph", "Plot Setup..."]);
    assert!(h.state().plot_setup.is_some(), "Graph > Plot Setup... opens Origin's window");
    for label in ["Plot Type:", "Line + Symbol", "Column / Bar", "Rescale", "Range", "Legend"] {
        assert!(has_label(&h, label), "{label}");
    }
    assert!(is_disabled(&h, "Preview"));
    click(&mut h, "Cancel");
    assert!(h.state().plot_setup.is_none());
    assert_eq!(project(&h).graph(graph).unwrap(), &before, "Cancel changes nothing");
    // Layer Contents' Plot Setup... replaces it with Plot Setup, as in Origin.
    h.key_press(egui::Key::F12);
    settle(&mut h);
    click(&mut h, "Plot Setup...");
    assert!(h.state().layer_contents.is_none() && h.state().plot_setup.is_some());
    click(&mut h, "OK");
    assert!(h.state().plot_setup.is_none());
}

#[test]
fn the_status_bar_shows_average_sum_and_count_of_the_selected_cells_and_the_fixed_boxes() {
    let mut h = start(vec![data_file("stats")]);
    show_window(&mut h, "Book1 - sample.csv");
    assert!(label_text(&h, "AU : ON") && label_text(&h, "Radian"), "Origin always shows these two");
    let sheet_name = project(&h).workbooks().next().unwrap().sheet().name.clone();
    assert!(label_text(&h, &format!("1: [Book1]{sheet_name}!")), "the active sheet");
    assert!(!label_containing(&h, "Average="), "nothing selected, no statistics");
    // Column B holds 2.5, 4.5, 6.5, 8.5.
    click_text(&mut h, "B(Y1)");
    assert!(label_text(&h, "Average=5.5 Sum=22 Count=4"));
    // A block of two cells: 4.5 and 6.5.
    let b = column_id(&h, "B");
    let book = project(&h).workbooks().next().unwrap().id;
    let sheet = project(&h).workbook(book).unwrap().sheet().clone();
    let i = sheet.column_index(b).unwrap();
    h.state_mut().books.get_mut(&book).unwrap().select_cells(&sheet, (i, 1), (i, 2));
    settle(&mut h);
    assert!(label_text(&h, "Average=5.5 Sum=11 Count=2"));
    h.state_mut().books.get_mut(&book).unwrap().clear_selection();
    settle(&mut h);
    assert!(!label_containing(&h, "Average="));
}

#[test]
fn the_status_bar_shows_the_hint_of_the_toolbar_button_under_the_mouse() {
    let mut h = start(vec![data_file("hint")]);
    assert!(label_containing(&h, "Imported"));
    let button = h.get_by_label("Standard toolbar: Open").rect().center();
    move_pointer(&mut h, button);
    move_pointer(&mut h, button + egui::vec2(1.0, 0.0));
    assert!(label_text(&h, "Open"), "the hint");
    move_pointer(&mut h, empty_workspace_point());
    move_pointer(&mut h, empty_workspace_point() + egui::vec2(1.0, 0.0));
    assert!(!label_text(&h, "Open"));
    assert!(label_containing(&h, "Imported"), "the last message comes back");
}

#[test]
fn the_messages_log_keeps_what_the_status_bar_said_and_can_be_cleared() {
    let mut h = start(vec![data_file("log")]);
    assert!(h.state().logs.messages.iter().any(|m| m.text.contains("Imported 1 file")));
    // A warning is logged as a warning.
    h.state_mut().warn("Nothing to plot: test");
    assert_eq!(h.state().logs.messages.last().unwrap().level, crate::panels::logs::Level::Warning);
    // Showing the panel lists them, and Clear empties it.
    h.state_mut().panels.open(PanelId::Messages);
    settle(&mut h);
    assert!(label_containing(&h, "Imported 1 file(s)"));
    click(&mut h, "Clear Messages");
    assert!(h.state().logs.messages.is_empty());
    assert!(label_containing(&h, "No messages yet"));
}

#[test]
fn a_message_box_is_logged_once_and_a_tool_report_goes_to_the_results_log() {
    let mut h = start(vec![data_file("results")]);
    h.state_mut().message = Some(("Could not save the project".to_string(), "disk full".to_string()));
    settle(&mut h);
    settle(&mut h);
    let hits = h.state().logs.messages.iter().filter(|m| m.text.contains("disk full")).count();
    assert_eq!(hits, 1, "the box stays on screen for many frames but is logged once");
    h.state_mut().message = None;
    settle(&mut h);
    // Integrate writes a report: the Results Log gets it and its tab appears.
    assert!(!h.state().panels.is_shown(PanelId::Results));
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Analyze { book, columns: Vec::new(), kind: AnalysisKind::Integrate }, &ctx);
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(h.state().logs.results.len(), 1);
    assert!(h.state().logs.results[0].title.contains("Integrate"));
    assert!(h.state().panels.is_shown(PanelId::Results));
    assert!(h.query_by_label("Results Log tab").is_some());
    h.state_mut().panels.open(PanelId::Results);
    settle(&mut h);
    click(&mut h, "Clear Results");
    assert!(h.state().logs.results.is_empty());
}

/// Statistics > Hypothesis Testing > Two-Sample t-Test... opens the window with the two Y columns of the sheet; OK adds a result
/// sheet, and one undo removes it.
#[test]
fn the_statistics_menu_runs_a_t_test_and_undoes_in_one_step() {
    let mut h = start(vec![data_file("ttest")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Statistics", "Hypothesis Testing", "Two-Sample t-Test..."]);
    assert!(h.state().analysis.is_some(), "the t-test window is open");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!(b.sheets.len(), 2);
    assert!(b.sheets[1].name.starts_with("TTest"), "{}", b.sheets[1].name);
    let ws = &b.sheets[1];
    let t_col = ws.columns.iter().find(|c| c.long_name == "t").expect("a t column").numeric().unwrap().to_vec();
    assert_eq!(t_col.len(), 1);
    // up = 2.5 .. 8.5 (mean 5.5), down = 30.5 .. 0.5 (mean 15.5), both with SD 2.582 and 12.91.
    assert!(t_col[0] < -1.0 && t_col[0].is_finite(), "{t_col:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Two-sample t-test"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1);
}

/// The four variance and proportion tests of Statistics > Hypothesis Testing open from the menu, run on OK and
/// add a result sheet; the proportion windows ask for counts and have no Input node.
#[test]
fn the_hypothesis_testing_menu_runs_the_variance_and_proportion_tests() {
    let cases = [
        ("One-Sample Test for Variance...", "VarTest", "Chi-Square", true),
        ("Two-Sample Test for Variance...", "VarTest", "F", true),
        ("One-Sample Proportion Test...", "PropTest", "Z", false),
        ("Two-Sample Proportion Test...", "PropTest", "Z", false),
        ("One-Sample Poisson Rate Test...", "PoissonRate", "Z", false),
        ("Two-Sample Poisson Rate Test...", "PoissonRate", "Z", false),
    ];
    for (item, sheet, column, has_input) in cases {
        let mut h = start(vec![data_file("vartest-menu")]);
        show_window(&mut h, "Book1 - sample.csv");
        menu_path(&mut h, &["Statistics", "Hypothesis Testing", item]);
        assert!(h.state().analysis.is_some(), "{item} opens its window");
        assert_eq!(has_label(&h, "Input"), has_input, "{item}");
        assert!(has_label(&h, "Alternate Hypothesis"), "{item}");
        click(&mut h, "OK");
        assert!(h.state().analysis.is_none(), "OK closes the window of {item}");
        let b = project(&h).workbooks().next().unwrap();
        assert_eq!(b.sheets.len(), 2, "{item}");
        let ws = &b.sheets[1];
        assert!(ws.name.starts_with(sheet), "{}", ws.name);
        let col = ws.columns.iter().find(|c| c.long_name == column).unwrap_or_else(|| panic!("{item}: no {column}"));
        assert!(col.numeric().unwrap().iter().all(|v| v.is_finite()), "{item}");
    }
}

/// T26: the proportion window's Raw input counts the success value of the outcome column (the first column of
/// the sheet here), and its typed counts are not shown any more.
#[test]
fn the_proportion_window_counts_a_raw_outcome_column() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-raw-prop-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sample.csv");
    std::fs::write(&path, "result,n\nunits,\nyes,1\nno,1\nyes,1\nyes,1\nno,1\nyes,1\nyes,1\nyes,1\nno,1\nyes,1\n")
        .unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Statistics", "Hypothesis Testing", "One-Sample Proportion Test..."]);
    assert!(has_label(&h, "Summarized"), "the input form is offered");
    click(&mut h, "Raw");
    assert!(!has_label(&h, "Number of Success"), "the typed counts are left out with Raw");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!(b.sheets.len(), 2);
    let ws = &b.sheets[1];
    let col = |name: &str| ws.columns.iter().find(|c| c.long_name == name).unwrap().numeric().unwrap().to_vec();
    assert_eq!(col("Success"), [7.0]);
    assert_eq!(col("N"), [10.0]);
}

/// Statistics > Histogram... adds the counts sheet and a graph with a column plot.
#[test]
fn the_statistics_menu_makes_a_histogram_graph() {
    let mut h = start(vec![data_file("histogram")]);
    show_window(&mut h, "Book1 - sample.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Frequency Counts..."]);
    click(&mut h, "OK");
    let p = project(&h);
    assert_eq!(p.graphs().count(), graphs_before + 1);
    let g = p.graphs().last().unwrap();
    assert_eq!(g.layers[0].plots[0].kind, argos_core::graph::PlotKind::Column);
    assert!(p.workbooks().next().unwrap().sheets[1].name.starts_with("Histogram"));
}

/// Statistics > Discrete Frequency... counts the distinct values of the chosen columns.
#[test]
fn the_statistics_menu_makes_a_discrete_frequency() {
    let mut h = start(vec![data_file("discfreq")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Discrete Frequency..."]);
    for label in ["Count", "Relative Frequency", "Cumulative Frequency", "Case Sensitive", "Sort Data by"] {
        assert!(h.query_by_label(label).is_some(), "{label} is shown");
    }
    click(&mut h, "OK");
    let p = project(&h);
    let ws = &p.workbooks().next().unwrap().sheets[1];
    assert!(ws.name.starts_with("DiscretFreq"), "{}", ws.name);
    assert_eq!(ws.columns[0].long_name, "Data");
    assert_eq!(ws.columns[1].long_name, "Count");
}

/// Statistics > Stem-and-Leaf Plot... (T275) writes the lines of the display to a new sheet.
#[test]
fn the_statistics_menu_makes_a_stem_and_leaf_plot() {
    let mut h = start(vec![data_file("histogram-second")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Stem-and-Leaf Plot..."]);
    for label in ["Auto Leaf Unit", "Auto Split Stem", "Max Number of Leaves per Stem", "Auto Trim Outliers"] {
        assert!(h.query_by_label(label).is_some(), "{label} is shown");
    }
    click(&mut h, "OK");
    let p = project(&h);
    let ws = &p.workbooks().next().unwrap().sheets[1];
    assert!(ws.name.starts_with("StemLeaf"), "{}", ws.name);
    let names: Vec<&str> = ws.columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names, ["Data", "Count", "Stem", "Leaf"]);
    assert!(!ws.columns[1].is_empty());
    assert_eq!(h.state().doc.undo_label(), Some("Stem-and-leaf plot"));
}

/// Statistics > 2D Frequency Counts/Binning... opens Origin's option groups and writes the grid sheet.
#[test]
fn the_statistics_menu_makes_2d_frequency_counts() {
    let mut h = start(vec![data_file("bin2d")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "2D Frequency Counts/Binning..."]);
    // One group per axis, then the quantity.
    for label in ["Specify Binning Range by", "Minimum Bin Beginning", "Step by"] {
        assert_eq!(h.query_all_by_label(label).count(), 2, "{label} is shown for X and for Y");
    }
    assert!(h.query_by_label("Quantity to Compute").is_some());
    click(&mut h, "OK");
    let p = project(&h);
    let ws = &p.workbooks().next().unwrap().sheets[1];
    assert!(ws.name.starts_with("Binning2D"), "{}", ws.name);
    assert!(ws.columns[0].long_name.starts_with("Bin Ends of"), "{}", ws.columns[0].long_name);
    assert!(ws.columns.len() >= 2 && ws.columns[1].long_name == "Count");
    assert_eq!(h.state().doc.undo_label(), Some("2D frequency counts"));
}

// ----- graph window: picking objects with the mouse (gui-look.md section 4) -----------------------

fn graph_ui<'a>(h: &'a Harness<'static, ArgosApp>) -> &'a crate::graph_view::GraphUi {
    h.state().graphs.values().next().expect("a graph window was drawn")
}

fn on(h: &Harness<'static, ArgosApp>, layer: usize, kind: ObjectKind) -> egui::Pos2 {
    graph_ui(h).point_on(layer, kind).unwrap_or_else(|| panic!("{kind:?} is not drawn"))
}

fn right_click_at(h: &mut Harness<'static, ArgosApp>, at: egui::Pos2) {
    pause(h);
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
    }
    settle(h);
}

fn graph<'a>(h: &'a Harness<'static, ArgosApp>) -> &'a argos_core::Graph {
    project(h).graphs().next().unwrap()
}

#[test]
fn double_clicks_on_the_graph_open_the_settings_of_what_was_clicked() {
    let mut h = start(vec![data_file("gdbl")]);
    for (kind, tab, plot) in [
        (ObjectKind::YAxis, PropsTab::YAxis, None),
        (ObjectKind::XAxis, PropsTab::XAxis, None),
        (ObjectKind::Legend, PropsTab::Legend, None),
        (ObjectKind::Plot(1), PropsTab::Plots, Some(1)),
    ] {
        h.state_mut().graph_props = None;
        let at = on(&h, 0, kind);
        double_click_at(&mut h, at);
        let d = h.state().graph_props.as_ref().unwrap_or_else(|| panic!("{kind:?} opened nothing"));
        assert_eq!((d.tab(), d.layer), (tab, 0), "{kind:?}");
        if let Some(p) = plot {
            assert_eq!(d.selected_plot(), p, "the clicked plot is the chosen one");
        }
    }
}

/// Extract Data in Region (T355): a drawn rectangle's menu copies the data points inside it to a new workbook, one
/// undo step; a line has no such entry.
#[test]
fn a_drawn_rectangle_extracts_the_data_points_inside_it() {
    let mut text = String::from("x,y\n");
    for k in 0..=10 {
        text.push_str(&format!("{k},{k}\n"));
    }
    let data = csv_file("region", "diag", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Graph1 - diag");
    let gid = graph(&h).id;
    h.state_mut().doc.apply("Region", |p| {
        let l = &mut p.graph_mut(gid).unwrap().layers[0];
        (l.x_axis.min, l.x_axis.max, l.y_axis.min, l.y_axis.max) = (Some(0.0), Some(10.0), Some(0.0), Some(10.0));
        l.legend.visible = false;
        // Data 2.5..6.5 by 2..7: the points 3, 4, 5 and 6.
        let mut r = argos_core::shape::Shape::new(argos_core::shape::ShapeKind::Rectangle, (0.25, 0.3), (0.65, 0.8));
        r.fill = Some(argos_core::Color::rgb(200, 220, 255));
        l.shapes.push(r);
        l.shapes.push(argos_core::shape::Shape::new(argos_core::shape::ShapeKind::Line, (0.8, 0.1), (0.95, 0.2)));
    });
    settle(&mut h);
    let books = project(&h).workbooks().count();
    let at = on(&h, 0, ObjectKind::Shape(1));
    right_click_at(&mut h, at);
    assert!(h.query_by_label("Properties...").is_some() && h.query_by_label("Extract Data in Region").is_none());
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    pause(&mut h);
    let at = on(&h, 0, ObjectKind::Shape(0));
    right_click_at(&mut h, at);
    click(&mut h, "Extract Data in Region");
    assert_eq!(project(&h).workbooks().count(), books + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Extract data in region"));
    let book = project(&h).workbooks().last().unwrap();
    let cols = &book.sheet().columns;
    assert_eq!(cols.len(), 3);
    assert_eq!(cols[0].numeric().unwrap(), [3.0, 4.0, 5.0, 6.0]);
    assert_eq!(cols[1].numeric().unwrap(), [3.0, 4.0, 5.0, 6.0]);
    assert_eq!(cols[2].long_name, "Source row");
    assert_eq!(cols[2].numeric().unwrap(), [4.0, 5.0, 6.0, 7.0]);
    assert_eq!(cols[1].long_name, "y");
    // T413: the same region masks the four points' Y cells, then unmasks them.
    show_window(&mut h, "Graph1 - diag");
    let at = on(&h, 0, ObjectKind::Shape(0));
    right_click_at(&mut h, at);
    click(&mut h, "Mask Data in Region");
    assert_eq!(h.state().doc.undo_label(), Some("Mask data in region"));
    let y = graph(&h).layers[0].plots[0].y;
    assert_eq!(project(&h).column(y).unwrap().mask.iter().copied().collect::<Vec<_>>(), [3, 4, 5, 6]);
    let at = on(&h, 0, ObjectKind::Shape(0));
    right_click_at(&mut h, at);
    click(&mut h, "Unmask Data in Region");
    assert!(project(&h).column(y).unwrap().mask.is_empty());
    assert_eq!(h.state().doc.undo_label(), Some("Unmask data in region"));
    // T422: a second region offers the All Regions entries; masking them masks the points of both.
    let at = on(&h, 0, ObjectKind::Shape(0));
    right_click_at(&mut h, at);
    assert!(h.query_by_label("Mask Data in All Regions").is_none(), "one region only");
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    h.state_mut().doc.apply("Second region", |p| {
        let mut e = argos_core::shape::Shape::new(argos_core::shape::ShapeKind::Ellipse, (0.75, 0.05), (0.95, 0.25));
        e.fill = Some(argos_core::Color::rgb(255, 220, 200));
        p.graph_mut(gid).unwrap().layers[0].shapes.push(e);
    });
    settle(&mut h);
    pause(&mut h);
    let at = on(&h, 0, ObjectKind::Shape(0));
    right_click_at(&mut h, at);
    click(&mut h, "Mask Data in All Regions");
    assert_eq!(project(&h).column(y).unwrap().mask.iter().copied().collect::<Vec<_>>(), [3, 4, 5, 6, 8, 9]);
    let books = project(&h).workbooks().count();
    let at = on(&h, 0, ObjectKind::Shape(0));
    right_click_at(&mut h, at);
    click(&mut h, "Extract Data in All Regions");
    assert_eq!(project(&h).workbooks().count(), books + 1);
    assert_eq!(
        project(&h).workbooks().last().unwrap().sheet().columns[0].numeric().unwrap(),
        [3.0, 4.0, 5.0, 6.0, 8.0, 9.0]
    );
}

#[test]
fn a_click_selects_a_plot_and_its_menu_changes_the_plot_type_in_one_undo_step() {
    let mut h = start(vec![data_file("gplot")]);
    let at = on(&h, 0, ObjectKind::Plot(0));
    click_at(&mut h, at);
    assert_eq!(graph_ui(&h).selected, Some((0, ObjectKind::Plot(0))));
    right_click_at(&mut h, at);
    assert!(h.query_by_label("Hide Data Plot").is_some(), "the plot's menu");
    assert!(h.query_by_label("Go to Book1").is_some());
    menu_path(&mut h, &["Change Plot to", "Scatter"]);
    assert_eq!(graph(&h).layers[0].plots[0].kind, PlotKind::Scatter);
    assert_ne!(graph(&h).layers[0].plots[1].kind, PlotKind::Scatter, "only the clicked plot changes");
    assert_eq!(h.state().doc.undo_label(), Some("Change plot type"));
    menu(&mut h, "Edit", "Undo Change plot type");
    assert_ne!(graph(&h).layers[0].plots[0].kind, PlotKind::Scatter);
}

#[test]
fn the_plot_menu_moves_a_plot_to_the_right_y_axis_and_back_as_one_undo_step() {
    let mut h = start(vec![data_file("gright")]);
    let before = graph(&h).clone();
    assert_eq!(before.layers.len(), 1);
    let second = before.layers[0].plots[1].y;
    let at = on(&h, 0, ObjectKind::Plot(1));
    click_at(&mut h, at);
    right_click_at(&mut h, at);
    assert!(h.query_by_label("Move to Left Y Axis").is_none(), "it is on the left now");
    click(&mut h, "Move to Right Y Axis");
    let g = graph(&h);
    assert_eq!(g.layers.len(), 2, "a right Y layer was made");
    assert_eq!(g.right_y_member(0), Some(1));
    assert_eq!(g.layers[0].plots.len(), 1);
    assert_eq!(g.layers[1].plots.len(), 1);
    assert_eq!(g.layers[1].plots[0].y, second);
    assert_eq!(h.state().doc.undo_label(), Some("Move plot to right Y axis"));
    // Now its menu offers the way back; the empty right layer stays.
    let at = on(&h, 1, ObjectKind::Plot(0));
    right_click_at(&mut h, at);
    assert!(h.query_by_label("Move to Right Y Axis").is_none());
    click(&mut h, "Move to Left Y Axis");
    let g = graph(&h);
    assert_eq!(g.layers.len(), 2, "Origin keeps the empty layer");
    assert!(g.layers[1].plots.is_empty());
    assert_eq!(g.layers[0].plots.len(), 2);
    // Undo steps back one move at a time.
    menu(&mut h, "Edit", "Undo Move plot to left Y axis");
    assert_eq!(graph(&h).layers[1].plots.len(), 1);
    menu(&mut h, "Edit", "Undo Move plot to right Y axis");
    assert_eq!(*graph(&h), before);
}

#[test]
fn plot_details_chooses_the_y_axis_of_a_plot() {
    let mut h = start(vec![data_file("gdetail")]);
    let before = graph(&h).clone();
    let second = before.layers[0].plots[1].y;
    let at = on(&h, 0, ObjectKind::Plot(1));
    double_click_at(&mut h, at);
    assert!(h.state().graph_props.is_some(), "Plot Details is open");
    click(&mut h, "Group");
    click(&mut h, "Right");
    let g = graph(&h);
    assert_eq!(g.layers.len(), 2);
    assert_eq!(g.layers[1].plots[0].y, second);
    assert_eq!(g.right_y_member(0), Some(1));
    let d = h.state().graph_props.as_ref().unwrap();
    assert_eq!((d.layer, d.selected_plot()), (1, 0), "the dialog follows the plot");
    // The same choice made again changes nothing; Left brings it back.
    click(&mut h, "Left");
    let g = graph(&h);
    assert_eq!(g.layers[0].plots.len(), 2);
    assert!(g.layers[1].plots.is_empty());
    assert_eq!(g.layers[0].plots[1].y, second);
    // The dialog's edits are one undo step.
    assert_eq!(h.state().doc.undo_label(), Some("Change graph settings"));
    h.state_mut().doc.undo();
    assert_eq!(*graph(&h), before);
}

#[test]
fn the_axis_menu_hides_grids_zooms_and_rescales() {
    let mut h = start(vec![data_file("gaxis")]);
    let at = on(&h, 0, ObjectKind::YAxis);
    right_click_at(&mut h, at);
    click(&mut h, "Axis Zoom In");
    let y = &graph(&h).layers[0].y_axis;
    let (lo, hi) = (y.min.expect("zoom fixes the limits"), y.max.unwrap());
    assert!(hi - lo > 0.0);
    // The other axis is untouched.
    assert!(graph(&h).layers[0].x_axis.min.is_none());
    right_click_at(&mut h, at);
    click(&mut h, "Show Grids");
    assert!(graph(&h).layers[0].y_axis.major_grid.is_some());
    // Ctrl+R (Graph > Rescale to Show All) gives automatic limits back.
    menu(&mut h, "Graph", "Rescale to Show All");
    assert!(graph(&h).layers[0].y_axis.min.is_none());
    assert_eq!(h.state().doc.undo_label(), Some("Rescale to show all"));
}

#[test]
fn delete_removes_the_selected_legend() {
    let mut h = start(vec![data_file("glegend")]);
    let at = on(&h, 0, ObjectKind::Legend);
    click_at(&mut h, at);
    assert_eq!(graph_ui(&h).selected, Some((0, ObjectKind::Legend)));
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    assert!(!graph(&h).layers[0].legend.visible);
    assert_eq!(h.state().doc.undo_label(), Some("Delete legend"));
}

#[test]
fn the_legend_is_dragged_to_a_manual_position_in_one_undo_step() {
    let mut h = start(vec![data_file("dragleg")]);
    let before = graph(&h).layers[0].legend.position;
    assert!(!matches!(before, LegendPosition::Manual { .. }), "a corner to begin with");
    let at = on(&h, 0, ObjectKind::Legend);
    click_at(&mut h, at);
    assert_eq!(graph_ui(&h).selected, Some((0, ObjectKind::Legend)));
    drag(&mut h, at, at + egui::vec2(-80.0, 60.0));
    let LegendPosition::Manual { x, y } = graph(&h).layers[0].legend.position else {
        panic!("the legend is placed by hand now: {:?}", graph(&h).layers[0].legend.position);
    };
    // The centre was in the upper right of the frame and moved left and down.
    assert!(x < 0.95 && y > 0.05 && x > 0.3 && y < 0.6, "{x} {y}");
    assert_eq!(h.state().doc.undo_label(), Some("Move legend"));
    assert!(h.state().graph_props.is_none(), "a drag is not a double click");
    menu(&mut h, "Edit", "Undo Move legend");
    assert_eq!(graph(&h).layers[0].legend.position, before);
}

#[test]
fn an_axis_title_is_dragged_to_a_new_place_in_one_undo_step() {
    let mut h = start(vec![data_file("dragtitle")]);
    for (kind, y) in [(ObjectKind::XTitle, false), (ObjectKind::YTitle, true)] {
        let axis = |h: &Harness<'static, ArgosApp>| {
            let l = &graph(h).layers[0];
            if y { l.y_axis.title_offset_pt } else { l.x_axis.title_offset_pt }
        };
        assert_eq!(axis(&h), (0.0, 0.0));
        let at = on(&h, 0, kind);
        pause(&mut h);
        drag(&mut h, at, at + egui::vec2(40.0, -30.0));
        let (dx, dy) = axis(&h);
        // Moved right and up, in page points (the screen shows the page smaller or larger).
        assert!(dx > 0.0 && dy < 0.0 && (dx / dy + 40.0 / 30.0).abs() < 0.05, "{kind:?}: {dx} {dy}");
        assert_eq!(graph_ui(&h).selected, Some((0, kind)));
        assert_eq!(h.state().doc.undo_label(), Some("Move axis title"));
        assert!(h.state().graph_props.is_none(), "a drag is not a double click");
        // The title is where it was dropped: it can be picked there.
        let moved = on(&h, 0, kind);
        assert!((moved - at - egui::vec2(40.0, -30.0)).length() < 3.0, "{kind:?}: {at:?} -> {moved:?}");
        menu(&mut h, "Edit", "Undo Move axis title");
        assert_eq!(axis(&h), (0.0, 0.0));
    }
}

#[test]
fn reconstruct_legend_goes_back_to_the_automatic_text() {
    let mut h = start(vec![data_file("reconleg")]);
    h.state_mut().doc.apply("Legend text", |p| {
        let g = p.graphs().next().unwrap().id;
        p.graph_mut(g).unwrap().layers[0].legend.text = Some("\\l(1) first".into());
    });
    settle(&mut h);
    // From the legend's right-click menu ...
    let at = on(&h, 0, ObjectKind::Legend);
    right_click_at(&mut h, at);
    menu_path(&mut h, &["Legend", "Reconstruct Legend"]);
    assert_eq!(graph(&h).layers[0].legend.text, None);
    assert_eq!(h.state().doc.undo_label(), Some("Reconstruct legend"));
    // ... and from the Graph menu.
    h.state_mut().doc.apply("Legend text", |p| {
        let g = p.graphs().next().unwrap().id;
        p.graph_mut(g).unwrap().layers[0].legend.text = Some("custom".into());
    });
    settle(&mut h);
    menu(&mut h, "Graph", "Legend");
    menu_path(&mut h, &["Reconstruct Legend"]);
    assert_eq!(graph(&h).layers[0].legend.text, None);
}

#[test]
fn the_legend_tab_edits_text_and_columns_and_reconstructs() {
    let mut h = start(vec![data_file("legtab")]);
    h.state_mut().doc.apply("Legend", |p| {
        let g = p.graphs().next().unwrap().id;
        let legend = &mut p.graph_mut(g).unwrap().layers[0].legend;
        legend.text = Some("\\l(2) only the second".into());
        legend.columns = 2;
    });
    open_props(&mut h, 0, PropsTab::Legend, None);
    assert!(h.query_by_label("Columns").is_some() && h.query_by_label("Text").is_some());
    click(&mut h, "Reconstruct");
    assert_eq!(graph(&h).layers[0].legend.text, None);
    assert_eq!(graph(&h).layers[0].legend.columns, 2);
}

#[test]
fn the_layer_icon_has_origins_menu_and_a_double_click_opens_the_plot_list() {
    let mut h = start(vec![data_file("gicon")]);
    let at = graph_ui(&h).page_point(0.0, 0.0).unwrap() + egui::vec2(9.0, 9.0);
    right_click_at(&mut h, at);
    for entry in ["Hide Layer", "Layer Contents...", "Plot Setup...", "Axis..."] {
        assert!(h.query_by_label_contains(entry).is_some(), "{entry}");
    }
    close_menus(&mut h);
    double_click_at(&mut h, at);
    let d = h.state().graph_props.as_ref().expect("Plot Setup");
    assert_eq!(d.tab(), PropsTab::Plots);
}

#[test]
fn after_a_click_into_a_graph_the_next_click_reaches_the_window_title_under_it() {
    // The bug seen before: a layer stayed over the workspace after a click into the graph.
    let mut h = start(vec![data_file("gpopup")]);
    let (book, graph_id) = window_ids(&h);
    let inside = on(&h, 0, ObjectKind::Plot(0));
    click_at(&mut h, inside);
    right_click_at(&mut h, inside);
    close_menus(&mut h);
    assert_eq!(h.state().active, Some(graph_id));
    click(&mut h, "Title Book1 - sample.csv");
    assert_eq!(h.state().active, Some(book), "the click on the title was not swallowed");
}

#[test]
fn a_saved_project_reopens_with_its_windows_where_they_were() {
    let dir = save_dir("places");
    let file = dir.join("arranged.argos");
    let mut h = start(vec![data_file("places")]);
    let (book, graph_id) = window_ids(&h);
    click(&mut h, "Minimise Book1 - sample.csv");
    click(&mut h, "Maximise Graph1 - sample");
    let before = h.state().workspace.places();
    assert_eq!(before.len(), 2);
    h.state_mut().save_to(file.clone());
    assert!(!h.state().doc.dirty, "recording the places does not count as a change");

    let h2 = start(vec![file]);
    let after = h2.state().workspace.places();
    assert_eq!(after, before, "same places, states and stacking order");
    assert_eq!(h2.state().workspace.mode(book), Some(crate::workspace::Mode::Minimised));
    assert_eq!(h2.state().workspace.mode(graph_id), Some(crate::workspace::Mode::Maximised));
    assert_eq!(h2.state().active, Some(graph_id));
}

#[test]
fn deleting_a_column_drops_the_stack_settings_and_tick_labels_that_name_it() {
    let mut p = Project::new();
    let book = p.add_workbook("w");
    let names = p.add_column(book, 0, Designation::X, ColumnData::text(vec!["a".into(), "b".into()])).unwrap();
    let y1 = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
    let y2 = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![3.0, 4.0])).unwrap();
    let g = p.plot_columns(Template::Line, &[y1, y2]).unwrap();
    {
        let l = &mut p.graph_mut(g).unwrap().layers[0];
        l.x_axis.tick_label_source = TickLabelSource::Column { column: names };
        l.plot_offset_mut(y1).y = 2.0;
        l.plot_offset_mut(y2).follows = Some(y1);
    }
    delete_columns(&mut p, &[names, y1]);
    let l = &p.graph(g).unwrap().layers[0];
    assert_eq!(l.x_axis.tick_label_source, TickLabelSource::Auto);
    assert!(l.plot_offset(y1).is_none());
    assert_eq!(l.plot_offset(y2).and_then(|o| o.follows), None);
}

#[test]
fn the_integrate_gadget_shows_a_range_and_new_output_writes_the_area_to_a_sheet() {
    let mut h = start(vec![data_file("gadget")]);
    menu(&mut h, "Gadgets", "Integrate...");
    let g = graph_ui(&h).gadget.expect("the gadget is open");
    assert_eq!((g.layer, g.plot), (0, 0));
    assert!(g.x0 < g.x1, "over the middle of the X axis");
    let range = graph_ui(&h).gadget_rect.expect("and drawn");
    // Drag the right edge further right: the range grows.
    drag(&mut h, range.right_center(), range.right_center() + egui::vec2(40.0, 0.0));
    assert!(graph_ui(&h).gadget.unwrap().x1 > g.x1);
    let range = graph_ui(&h).gadget_rect.unwrap();
    right_click_at(&mut h, range.center());
    click(&mut h, "Baseline: Line Through End Points");
    assert!(graph_ui(&h).gadget.unwrap().end_point_baseline);
    let sheets = |h: &Harness<'static, ArgosApp>| project(h).workbooks().next().unwrap().sheets.len();
    let before = sheets(&h);
    right_click_at(&mut h, range.center());
    click(&mut h, "New Output");
    assert_eq!(h.state().doc.undo_label(), Some("Integrate"));
    assert!(sheets(&h) > before, "the result sheet");
    // Esc closes the gadget.
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(graph_ui(&h).gadget.is_none());
}

/// The Integrate gadget's Preferences... (T357): typed X From/To, the baseline and the Absolute area type.
#[test]
fn the_integrate_gadget_preferences_set_the_range_baseline_and_area_type() {
    // y = x - 5 on 0..10: the signed area is 0, the absolute area 25.
    let mut text = String::from("x,y\n");
    for k in 0..=20 {
        let x = f64::from(k) * 0.5;
        text.push_str(&format!("{x},{}\n", x - 5.0));
    }
    let data = csv_file("gadgetprefs", "cross", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Graph1 - cross");
    menu(&mut h, "Gadgets", "Integrate...");
    let range = graph_ui(&h).gadget_rect.expect("the gadget is drawn");
    right_click_at(&mut h, range.center());
    click(&mut h, "Preferences...");
    assert!(h.state().gadget_prefs.is_some() && has_label(&h, "Absolute Area"), "the Preferences window");
    {
        let p = h.state_mut().gadget_prefs.as_mut().unwrap();
        (p.from, p.to, p.absolute) = (0.0, 10.0, true);
    }
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().gadget_prefs.is_none());
    let g = graph_ui(&h).gadget.unwrap();
    assert_eq!((g.x0, g.x1, g.absolute, g.end_point_baseline), (0.0, 10.0, true, false));
    let (x, y) = crate::gadget::plot_xy(project(&h), graph(&h).id, 0, 0).unwrap();
    assert!((g.result(&x, &y).unwrap().area - 25.0).abs() < 1e-12);
    // Back to the mathematical area: the halves cancel.
    let mut signed = g;
    signed.absolute = false;
    assert!(signed.result(&x, &y).unwrap().area.abs() < 1e-12);
}

#[test]
fn copy_page_puts_the_graph_on_the_clipboard_at_40_percent_with_a_border() {
    let mut h = start(vec![data_file("copypage")]);
    menu(&mut h, "Edit", "Copy Page");
    // Origin: size factor 40 %, margin auto (border round everything drawn), 300 dpi.
    let layout = argos_plot::ExportLayout { margin: argos_plot::Margin::Auto, border_px: None };
    let area = argos_plot::export_area(h.state().doc.project(), graph(&h).id, layout, Some(300.0)).unwrap();
    let page = &graph(&h).page;
    assert!(area.w < page.width_pt, "a border box is smaller than the page");
    let expected = [(area.w / 72.0 * 300.0 * 0.4).round() as usize, (area.h / 72.0 * 300.0 * 0.4).round() as usize];
    let got = h.state().copied_page.expect("a picture was copied");
    assert!(got[0].abs_diff(expected[0]) <= 1 && got[1].abs_diff(expected[1]) <= 1, "{got:?} vs {expected:?}");
}

#[test]
fn the_data_reader_pins_a_point_and_steps_through_the_rows() {
    let mut h = start(vec![data_file("reader")]);
    let at = on(&h, 0, ObjectKind::Plot(0));
    bar_button!(h, "Tools", "Data Reader").click();
    settle(&mut h);
    assert!(graph_ui(&h).reader, "the tool is on");
    assert!(!bar_button!(h, "Tools", "Pointer").accesskit_node().is_disabled());
    click_at(&mut h, at + egui::vec2(4.0, 4.0));
    let p = graph_ui(&h).reader_point.expect("a click pins the nearest point");
    assert_eq!((p.layer, p.plot), (0, 0));
    h.event(egui::Event::PointerMoved(at));
    h.key_press(egui::Key::ArrowRight);
    settle(&mut h);
    assert_eq!(graph_ui(&h).reader_point.unwrap().row, p.row + 1, "Right steps to the next row");
    assert!(graph(&h).layers[0].plots.iter().all(|pl| pl.visible), "the reader changes nothing");
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(!graph_ui(&h).reader);
}

// ----- Statistics: two-way ANOVA, nonparametric tests, correlation ---------------------------------------

/// Writes `text` as `<name>.csv` in a fresh folder.
fn csv_file(tag: &str, name: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{name}.csv"));
    std::fs::write(&path, text).unwrap();
    path
}

/// The result sheet that the last tool added to the first workbook: its name and the numbers of a column.
fn result_column(h: &Harness<'static, ArgosApp>, column: &str) -> (String, Vec<f64>) {
    // The last sheet that has the column: a result sheet, or the input sheet for tools that write there.
    let b = project(h).workbooks().next().unwrap();
    let (ws, c) = b
        .sheets
        .iter()
        .rev()
        .find_map(|ws| ws.columns.iter().find(|c| c.long_name == column).map(|c| (ws, c)))
        .unwrap_or_else(|| panic!("no column {column}"));
    (ws.name.clone(), c.numeric().unwrap().to_vec())
}

/// Statistics > ANOVA > Two-Way ANOVA...: the factor columns can be text; the window starts with the first
/// three columns as factor A, factor B and data; OK adds the result sheet and one undo removes it.
#[test]
fn the_statistics_menu_runs_a_two_way_anova_with_text_factors() {
    let data = csv_file(
        "anova2",
        "design",
        "dose,batch,response\nlow,1,1\nlow,1,2\nlow,2,4\nlow,2,5\nhigh,1,3\nhigh,1,5\nhigh,2,8\nhigh,2,9\n",
    );
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - design.csv");
    menu_path(&mut h, &["Statistics", "ANOVA", "Two-Way ANOVA..."]);
    assert!(h.state().analysis.is_some(), "the two-way ANOVA window is open");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
    let (sheet, df) = result_column(&h, "DF");
    assert!(sheet.starts_with("ANOVA2Way"), "{sheet}");
    // dose, batch, dose*batch, model, error, total of the balanced 2 x 2 design with two numbers per cell.
    assert_eq!(df, vec![1.0, 1.0, 1.0, 3.0, 4.0, 7.0]);
    let (_, ss) = result_column(&h, "Sum of Squares");
    // Total 53.875; dose (means 3 and 6.25) 21.125 and batch (3 and 7.25... ) 28.125, each with one degree of freedom.
    assert!((ss[5] - 53.875).abs() < 1e-9 && (ss[0] - 21.125).abs() < 1e-9 && (ss[1] - 28.125).abs() < 1e-9, "{ss:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Two-way ANOVA"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1);
}

/// Statistics > Descriptive Statistics > Cross Tabulation...: two text columns, counts and tests in a new sheet.
#[test]
fn the_descriptive_menu_runs_a_cross_tabulation_of_text_columns() {
    let data = csv_file(
        "crosstab",
        "survey",
        "treated,better\ntreated,better\ntreated,same\ncontrol,same\ncontrol,same\ncontrol,better\ncontrol,same\ntreated,better\n",
    );
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - survey.csv");
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Cross Tabulation..."]);
    assert!(h.state().analysis.is_some(), "the cross tabulation window is open");
    assert!(has_label(&h, "Row variable") && has_label(&h, "Column variable"));
    h.query_all_by_label("Statistics").last().expect("the Statistics tab").click();
    settle(&mut h);
    for label in ["Row percent", "Column percent", "Total percent", "Expected counts"] {
        assert!(has_label(&h, label), "{label} is missing");
    }
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
    let (sheet, counts) = result_column(&h, "better");
    assert!(sheet.starts_with("Crosstab"), "{sheet}");
    // Rows control and treated, then the total: 1 and 3 better, 4 in all.
    assert_eq!(counts, vec![1.0, 3.0, 4.0]);
    let (_, value) = result_column(&h, "Value");
    assert!((value[0] - 2.0).abs() < 1e-12, "Pearson chi-square {value:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Cross tabulation"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1);
}

const CROSSTAB_DATA: &str = "x,u,p\ny,v,q\nx,u,r\ny,v,p\nx,v,q\ny,u,r\n";

/// The "..." picker of the Cross Tabulation window sets the row and column variable, so what the Input box
/// shows is what OK runs on; the window offers no "X from" row range (the table has no X column).
#[test]
fn the_cross_tabulation_input_picker_sets_the_variables_and_offers_no_x_range() {
    let mut h = start(vec![csv_file("crosstab-picker", "survey", CROSSTAB_DATA)]);
    show_window(&mut h, "Book1 - survey.csv");
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Cross Tabulation..."]);
    assert!(has_label(&h, "From row") && !has_label(&h, "X from"), "no X range for a table of factors");
    click(&mut h, "...");
    h.get_by_label("Select Input Columns");
    // The columns A and B are ticked: untick B, tick C (the picker is drawn last).
    h.query_all_by_label("B").last().expect("B in the picker").click();
    settle(&mut h);
    h.query_all_by_label("C").last().expect("C in the picker").click();
    settle(&mut h);
    h.query_all_by_label("OK").last().expect("the picker's OK").click();
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
    // Rows x, y by columns p, q, r: the third variable was used, not g2.
    let (_, p) = result_column(&h, "p");
    assert_eq!(p, vec![1.0, 1.0, 2.0], "x and y once each with p, then the total");
    let (_, r) = result_column(&h, "r");
    assert_eq!(r, vec![1.0, 1.0, 2.0]);
}

/// The Frequencies list of the Cross Tabulation window weights each row by a column of numbers, as Origin's
/// frequency column (c14: 12 5 / 3 9).
#[test]
fn the_cross_tabulation_frequencies_list_weights_the_rows() {
    let mut h = start(vec![csv_file("crosstab-freq", "weights", "a,x,12\na,y,5\nb,x,3\nb,y,9\n")]);
    show_window(&mut h, "Book1 - weights.csv");
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Cross Tabulation..."]);
    h.query_all(By::new().role(egui::accesskit::Role::ComboBox).value("(none)")).next().expect("Frequencies").click();
    settle(&mut h);
    h.query_all_by_label("C").last().expect("C in the Frequencies list").click();
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
    let (_, x) = result_column(&h, "x");
    assert_eq!(x, vec![12.0, 3.0, 15.0], "the rows count with their frequencies");
}

/// The Layer list of the Cross Tabulation window adds the Cochran-Mantel-Haenszel analysis over its levels
/// (R's Rabbits example: 3.928571 with the continuity correction).
#[test]
fn the_cross_tabulation_layer_list_adds_the_cochran_mantel_haenszel_test() {
    let mut h = start(vec![csv_file(
        "crosstab-cmh",
        "rabbits",
        "none,cured,0,p1\nnone,died,6,p1\nlater,cured,0,p1\nlater,died,5,p1\nnone,cured,3,p2\nnone,died,3,p2\nlater,cured,0,p2\nlater,died,6,p2\nnone,cured,6,p3\nnone,died,0,p3\nlater,cured,2,p3\nlater,died,4,p3\nnone,cured,5,p4\nnone,died,1,p4\nlater,cured,6,p4\nlater,died,0,p4\nnone,cured,2,p5\nnone,died,0,p5\nlater,cured,5,p5\nlater,died,0,p5\n",
    )]);
    show_window(&mut h, "Book1 - rabbits.csv");
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Cross Tabulation..."]);
    // Frequencies (the first "(none)" list) is C, Layer (the second) is D.
    h.query_all(By::new().role(egui::accesskit::Role::ComboBox).value("(none)")).next().expect("Frequencies").click();
    settle(&mut h);
    h.query_all_by_label("C").last().expect("C in the Frequencies list").click();
    settle(&mut h);
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("(none)")).click();
    settle(&mut h);
    h.query_all_by_label("D").last().expect("D in the Layer list").click();
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
    let b = project(&h).workbooks().next().unwrap();
    let ws = b.sheets.last().unwrap();
    let col = |name: &str| ws.columns.iter().find(|c| c.long_name == name).unwrap_or_else(|| panic!("no {name}"));
    let at = col("Statistic").text().unwrap().iter().position(|n| n == "CMH Chi-Square").expect("a CMH row");
    assert!((col("Value").numeric().unwrap()[at] - 3.928571428571429).abs() < 1e-9);
}

/// Apply again after the row variable changes to one with more levels: the result sheet is replaced, not added
/// to.
#[test]
fn applying_a_cross_tabulation_again_with_more_levels_replaces_its_sheet() {
    let mut h = start(vec![csv_file("crosstab-again", "survey", CROSSTAB_DATA)]);
    show_window(&mut h, "Book1 - survey.csv");
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Cross Tabulation..."]);
    let sheets = |h: &Harness<'static, ArgosApp>| project(h).workbooks().next().unwrap().sheets.len();
    click(&mut h, "Apply");
    assert_eq!(sheets(&h), 2);
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("B")).click();
    settle(&mut h);
    h.query_all_by_label("C").last().expect("C in the list").click();
    settle(&mut h);
    click(&mut h, "Apply");
    assert_eq!(sheets(&h), 2, "the earlier table is gone, the new one stays");
    let (_, q) = result_column(&h, "q");
    assert_eq!(q.len(), 3);
    click(&mut h, "OK");
    assert_eq!(sheets(&h), 2);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(sheets(&h), 1, "one undo removes every run of the window");
}

/// The two-way ANOVA window has no "X from" row range either.
#[test]
fn the_two_way_anova_window_offers_no_x_range() {
    let mut h = start(vec![csv_file("anova2-xrange", "design", "a,b,y\nl,1,1\nl,2,2\nh,1,3\nh,2,5\n")]);
    show_window(&mut h, "Book1 - design.csv");
    menu_path(&mut h, &["Statistics", "ANOVA", "Two-Way ANOVA..."]);
    assert!(has_label(&h, "From row") && !has_label(&h, "X from"));
}

/// Statistics > ANOVA > One-Way ANOVA...: the Holm methods and Dunnett are in the list of means comparisons; Dunnett
/// asks for the control group.
#[test]
fn the_one_way_anova_window_offers_the_holm_methods_and_dunnett() {
    let mut h = start(vec![data_file("anova-dunnett")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Statistics", "ANOVA", "One-Way ANOVA..."]);
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Tukey")).click();
    settle(&mut h);
    assert!(has_label(&h, "Bonferroni-Holm") && has_label(&h, "Sidak-Holm") && has_label(&h, "Dunnett"));
    click(&mut h, "Dunnett");
    assert!(has_label(&h, "Control group"), "Dunnett asks for the control group");
    click(&mut h, "OK");
    let ws = project(&h).workbooks().next().unwrap().sheets.last().unwrap().clone();
    let labels =
        ws.columns.iter().find(|c| c.long_name == "Dunnett comparison").expect("the Dunnett table").text().unwrap();
    assert_eq!(labels, ["down up"], "the first column is the control");
    assert_eq!(h.state().doc.undo_label(), Some("One-way ANOVA"));
}

/// Statistics > Nonparametric Tests > Mann-Whitney Test... with the two Y columns of the sheet.
#[test]
fn the_nonparametric_menu_runs_a_mann_whitney_test() {
    let mut h = start(vec![data_file("mannwhitney")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Statistics", "Nonparametric Tests", "Mann-Whitney Test..."]);
    assert!(h.state().analysis.is_some(), "the Mann-Whitney window is open");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let (sheet, u) = result_column(&h, "U");
    assert!(sheet.starts_with("MannWhitney"), "{sheet}");
    // up = 2.5 .. 8.5 against down = 30.5 .. 0.5: ranks 3 4 5 7 against 8 6 2 1... U of the first sample.
    assert_eq!(u.len(), 1);
    assert!(u[0].is_finite() && (0.0..=16.0).contains(&u[0]), "{u:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Mann-Whitney test"));
}

/// Statistics > Nonparametric Tests > One-Sample Wilcoxon Signed Rank Test...: one row per chosen column.
#[test]
fn the_nonparametric_menu_runs_a_one_sample_signed_rank_test() {
    let mut h = start(vec![data_file("signrank")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Statistics", "Nonparametric Tests", "One-Sample Wilcoxon Signed Rank Test..."]);
    assert!(h.state().analysis.is_some(), "the signed rank window is open");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let (sheet, n) = result_column(&h, "N");
    assert!(sheet.starts_with("SignedRank"), "{sheet}");
    assert_eq!(n, vec![4.0, 4.0], "one row per chosen column");
    assert_eq!(h.state().doc.undo_label(), Some("One-sample Wilcoxon signed rank test"));
}

/// Statistics > Nonparametric Tests > Paired Sample Wilcoxon Signed Rank Test...: the same window, starting with
/// the paired test, which gives a single row for the two columns.
#[test]
fn the_nonparametric_menu_runs_a_paired_signed_rank_test() {
    let mut h = start(vec![data_file("signrank-paired")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Statistics", "Nonparametric Tests", "Paired Sample Wilcoxon Signed Rank Test..."]);
    assert!(h.state().analysis.is_some(), "the paired window is open");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let (_, n) = result_column(&h, "N");
    assert_eq!(n, vec![4.0], "the paired test is one row");
    assert_eq!(h.state().doc.undo_label(), Some("Paired Wilcoxon signed rank test"));
}

/// Statistics > Nonparametric Tests > Kruskal-Wallis ANOVA...
#[test]
fn the_nonparametric_menu_runs_a_kruskal_wallis_test() {
    let mut h = start(vec![data_file("kruskal")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Statistics", "Nonparametric Tests", "Kruskal-Wallis ANOVA..."]);
    click(&mut h, "OK");
    let (sheet, value) = result_column(&h, "Value");
    assert!(sheet.starts_with("KruskalWallis"), "{sheet}");
    // chi-square, DF and p of the two groups.
    assert_eq!(value.len(), 3);
    assert_eq!(value[1], 1.0);
    assert!(value[2] > 0.0 && value[2] <= 1.0, "{value:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Kruskal-Wallis test"));
}

/// The other nonparametric tests of the Statistics menu run on the two columns of the sample file.
#[test]
fn the_nonparametric_menu_runs_sign_ks_median_and_friedman_tests() {
    // up = 2.5 4.5 6.5 8.5 and down = 30.5 20.5 10.5 0.5: the first is smaller in every pair.
    for (label, sheet_prefix, column, undo) in [
        ("Paired Sample Sign Test...", "SignTest", "Prob", "Sign test"),
        ("Two Sample Kolmogorov-Smirnov Test...", "KolmogorovSmirnov", "D", "Two-sample Kolmogorov-Smirnov test"),
        ("Mood's Median Test...", "MedianTest", "Value", "Median test"),
        ("Friedman ANOVA...", "Friedman", "Value", "Friedman ANOVA"),
    ] {
        let mut h = start(vec![data_file("np-more")]);
        show_window(&mut h, "Book1 - sample.csv");
        menu_path(&mut h, &["Statistics", "Nonparametric Tests", label]);
        assert!(h.state().analysis.is_some(), "the window of {label} is open");
        click(&mut h, "OK");
        assert!(h.state().analysis.is_none(), "{label}");
        let (sheet, values) = result_column(&h, column);
        assert!(sheet.starts_with(sheet_prefix), "{label}: {sheet}");
        assert!(!values.is_empty(), "{label}");
        assert_eq!(h.state().doc.undo_label(), Some(undo));
    }
}

/// Statistics > Descriptive Statistics > Grubbs Test... and Dixon's Q-test...: one row per chosen column.
#[test]
fn the_descriptive_menu_runs_the_outlier_tests() {
    for (label, sheet_prefix, column, undo) in
        [("Grubbs Test...", "Grubbs", "G", "Grubbs test"), ("Dixon's Q-test...", "Dixon", "Q", "Dixon's Q test")]
    {
        let mut h = start(vec![data_file("outlier")]);
        show_window(&mut h, "Book1 - sample.csv");
        menu_path(&mut h, &["Statistics", "Descriptive Statistics", label]);
        assert!(h.state().analysis.is_some(), "the window of {label} is open");
        click(&mut h, "OK");
        let (sheet, values) = result_column(&h, column);
        assert!(sheet.starts_with(sheet_prefix), "{label}: {sheet}");
        assert_eq!(values.len(), 2, "{label}: one row per chosen column");
        assert_eq!(h.state().doc.undo_label(), Some(undo));
    }
}

/// Statistics > Descriptive Statistics > Distribution Fit...: five families for each of the chosen columns.
#[test]
fn the_descriptive_menu_fits_distributions() {
    let mut h = start(vec![data_file("distfit")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Distribution Fit..."]);
    assert!(h.state().analysis.is_some(), "the distribution fit window is open");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let (sheet, aic) = result_column(&h, "AIC");
    assert!(sheet.starts_with("DistFit"), "{sheet}");
    assert_eq!(aic.len(), 10, "five families for each of the two columns (t is not chosen)");
    assert!(aic.iter().all(|v| v.is_finite()), "{aic:?}");
    let (_, se) = result_column(&h, "SD of Estimate");
    assert!(se.len() == 18 && se.iter().all(|v| *v > 0.0), "nine parameters for each column: {se:?}");
    // Every test has a p-value (a number or a bound) and a decision: 3 of each family, 2 of the Weibull.
    let b = project(&h).workbooks().next().unwrap();
    let ws = b.sheets.iter().find(|s| s.name == sheet).unwrap();
    for name in ["P-value", "Decision"] {
        let c = ws.columns.iter().find(|c| c.long_name == name).unwrap();
        let cells = c.text().unwrap();
        assert!(cells.len() == 28 && cells.iter().all(|t| !t.is_empty() && t != "--"), "{name}: {cells:?}");
    }
    assert_eq!(h.state().doc.undo_label(), Some("Distribution fit"));
}

/// T838: Distribution Fit with the Discrete type: the window ticks Binomial and Poisson by default; the counts of a
/// column give the parameter table (no goodness-of-fit columns), and every run writes the Descriptive Statistics and
/// Quantiles tables.
#[test]
fn the_descriptive_menu_fits_discrete_distributions() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-discrete-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("counts.csv");
    // Two columns of ten counts out of the sample size 10 (the first column t is the X column). A: Binomial p = 0.4, Poisson lambda = 4; B: p = 0.3,
    // lambda = 3 (the means of the counts).
    std::fs::write(&path, "t,k,j\n1,3,2\n2,5,4\n3,2,3\n4,4,5\n5,6,1\n6,3,0\n7,4,3\n8,5,2\n9,2,6\n10,6,4\n").unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - counts.csv");
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Distribution Fit..."]);
    assert!(h.state().analysis.is_some(), "the distribution fit window is open");
    h.get(By::new().role(egui::accesskit::Role::RadioButton).label("Discrete")).click();
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let (sheet, estimate) = result_column(&h, "Estimate");
    assert!(sheet.starts_with("DistFit"), "{sheet}");
    assert_eq!(estimate.len(), 4, "Binomial and Poisson for each of the two columns: {estimate:?}");
    let want = [0.4, 4.0, 0.3, 3.0];
    assert!(estimate.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-12), "{estimate:?}");
    let (_, mean) = result_column(&h, "Mean");
    assert!((mean[0] - 4.0).abs() < 1e-12 && (mean[1] - 3.0).abs() < 1e-12, "{mean:?}");
    let b = project(&h).workbooks().next().unwrap();
    let ws = b.sheets.iter().find(|s| s.name == sheet).unwrap();
    assert!(ws.columns.iter().all(|c| c.long_name != "Test" && c.long_name != "P-value"), "no goodness-of-fit columns");
    assert_eq!(h.state().doc.undo_label(), Some("Distribution fit"));
}

/// T838: the discrete type of the Distribution Fit window. The window's texts make no promise of the continuous tests
/// for the discrete type, and the tests use its controls: the radio, the ticks and the number box. Each case starts a fresh project, because the input of a window
/// is the selection of the active sheet, which the run before has changed.
fn discrete_window_run(ticks: [bool; 2], sample_size: u32) -> Harness<'static, ArgosApp> {
    let dir =
        std::env::temp_dir().join(format!("argos-app-ui-discrete2-{}-{ticks:?}-{sample_size}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("counts.csv");
    std::fs::write(&path, "t,k,j\n1,3,2\n2,5,4\n3,2,3\n4,4,5\n5,6,1\n6,3,0\n7,4,3\n8,5,2\n9,2,6\n10,6,4\n").unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - counts.csv");
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Distribution Fit..."]);
    assert!(h.state().analysis.is_some(), "the distribution fit window is open");
    let dialog = h.state().analysis.as_ref().unwrap();
    let (description, output) = (dialog.description(), dialog.output_text());
    assert!(description.contains("maximum likelihood") && !description.contains("and test the fit"), "{description}");
    assert!(output.contains("continuous") && output.contains("Descriptive Statistics and Quantiles"), "{output}");
    h.get(By::new().role(egui::accesskit::Role::RadioButton).label("Discrete")).click();
    settle(&mut h);
    // the last number box of the window; the ones before it are the row and X limits
    let boxes = h.query_all_by_role(egui::accesskit::Role::SpinButton).count();
    type_into_number(&mut h, boxes - 1, &sample_size.to_string());
    for (name, on) in ["Binomial", "Poisson"].into_iter().zip(ticks) {
        if !on {
            click(&mut h, name);
        }
    }
    click(&mut h, "OK");
    h
}

#[test]
fn the_discrete_window_sample_size_20_gives_the_proportions_of_each_column() {
    // Sample size 20, both ticked: the pooled proportions are 40 / (10 * 20) = 0.2 (column k) and 30 / 200 = 0.15 (j).
    let h = discrete_window_run([true, true], 20);
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    let (_, est) = result_column(&h, "Estimate");
    let want = [0.2, 4.0, 0.15, 3.0];
    assert!(est.len() == 4 && est.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-12), "{est:?}");
}

#[test]
fn the_discrete_window_unticked_poisson_leaves_the_binomial() {
    let h = discrete_window_run([true, false], 20);
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    let (_, est) = result_column(&h, "Estimate");
    assert!(est.len() == 2 && (est[0] - 0.2).abs() < 1e-12 && (est[1] - 0.15).abs() < 1e-12, "{est:?}");
}

#[test]
fn the_discrete_window_refuses_no_tick_with_the_continuous_message() {
    let h = discrete_window_run([false, false], 20);
    assert!(h.state().analysis.is_some(), "the window stays open");
    assert_eq!(h.state().analysis.as_ref().and_then(|a| a.problem()), Some("choose at least one distribution"));
}

/// Statistics > Multivariate Analysis > Principal Component Analysis...: eigenvalues and loadings in a result
/// sheet; like Origin's pca it draws a scree plot, a loading plot and a biplot as graphs; one undo removes all.
#[test]
fn the_multivariate_menu_runs_a_principal_component_analysis() {
    let mut h = start(vec![data_file("pca")]);
    show_window(&mut h, "Book1 - sample.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Multivariate Analysis", "Principal Component Analysis..."]);
    assert!(h.state().analysis.is_some(), "the PCA window is open");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let (sheet, eigen) = result_column(&h, "Eigenvalue");
    assert!(sheet.starts_with("PCA"), "{sheet}");
    // Two columns that are perfectly anti-correlated: eigenvalues 2 and 0, loadings of equal size.
    assert_eq!(eigen.len(), 2);
    assert!((eigen[0] - 2.0).abs() < 1e-9 && eigen[1].abs() < 1e-9, "{eigen:?}");
    let (_, l1) = result_column(&h, "Coefficients of PC1");
    assert!((l1[0].abs() - 0.5f64.sqrt()).abs() < 1e-9 && (l1[0].abs() - l1[1].abs()).abs() < 1e-9, "{l1:?}");
    let names: Vec<String> = project(&h).graphs().skip(graphs_before).map(|g| g.long_name.clone()).collect();
    assert_eq!(names, ["Scree Plot", "Loading Plot", "Biplot"]);
    assert_eq!(h.state().doc.undo_label(), Some("Principal component analysis"));
    // One undo removes the sheet and the three graphs.
    h.state_mut().doc.undo();
    assert_eq!(project(&h).graphs().count(), graphs_before);
}

/// The window of the principal component analysis has the switches of Origin's dialog for the plots: loading plot,
/// score plot and biplot, and the two components on the axes.
#[test]
fn the_principal_component_window_switches_the_plots() {
    let mut h = start(vec![data_file("pca-plots")]);
    show_window(&mut h, "Book1 - sample.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Multivariate Analysis", "Principal Component Analysis..."]);
    for label in [
        "Scree plot (new graph)",
        "Loading plot (the loadings as vectors from the origin)",
        "Score plot",
        "Biplot (scores as points, loadings as vectors on the top and right axes)",
    ] {
        assert!(has_label(&h, label), "{label}");
    }
    // Scree and loading plot off, score plot on: the biplot (on by default) and the score plot remain.
    click(&mut h, "Scree plot (new graph)");
    click(&mut h, "Loading plot (the loadings as vectors from the origin)");
    click(&mut h, "Score plot");
    click(&mut h, "OK");
    let names: Vec<String> = project(&h).graphs().skip(graphs_before).map(|g| g.long_name.clone()).collect();
    assert_eq!(names, ["Scores Plot", "Biplot"]);
}

/// T29: the window labels the points of the biplot with the row numbers; one undo removes the graphs with them.
#[test]
fn the_principal_component_window_labels_the_biplot_points_by_row_number() {
    let mut h = start(vec![data_file("pca-labels")]);
    show_window(&mut h, "Book1 - sample.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Multivariate Analysis", "Principal Component Analysis..."]);
    // The Row numbers radio sits below the scrolled part of the window.
    h.get_by_label("Row numbers").scroll_to_me();
    settle(&mut h);
    click(&mut h, "Row numbers");
    click(&mut h, "OK");
    let graphs: Vec<_> = project(&h).graphs().skip(graphs_before).cloned().collect();
    let biplot = graphs.last().expect("the biplot");
    assert_eq!(biplot.long_name, "Biplot");
    assert!(biplot.layers[0].plots[0].decor.labels.enable, "the points of the biplot are labelled");
    // The Observation column holds the row numbers of the sheet (the fixture has four rows).
    let b = project(&h).workbooks().next().unwrap();
    let observation = b
        .sheets
        .iter()
        .rev()
        .find_map(|ws| ws.columns.iter().find(|c| c.long_name == "Observation"))
        .expect("an Observation column");
    assert_eq!(observation.text(), Some(&["1", "2", "3", "4"].map(String::from)[..]));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graphs_before, "one undo removes the analysis");
}

/// Statistics > ROC Curve...: the test variable and the state column (last) give the area, the curve and a graph;
/// one undo removes both.
#[test]
fn the_statistics_menu_draws_a_roc_curve() {
    // Positives 3, 4, 5 against negatives 1, 2, 4: the area is 5/6.
    let data = csv_file(
        "roc",
        "marker",
        "id,score,state
1,3,1
2,4,1
3,5,1
4,1,0
5,2,0
6,4,0
",
    );
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - marker.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "ROC Curve..."]);
    assert!(h.state().analysis.is_some(), "the ROC window is open");
    assert!(has_label(&h, "Positive state value"), "the positive state box is missing");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let (sheet, area) = result_column(&h, "Area");
    assert!(sheet.starts_with("ROC"), "{sheet}");
    assert!((area[0] - 5.0 / 6.0).abs() < 1e-9, "{area:?}");
    let (_, sens) = result_column(&h, "Sensitivity");
    assert_eq!(sens.first().copied(), Some(0.0));
    assert!(sens.contains(&1.0), "the curve ends at (1, 1)");
    assert_eq!(project(&h).graphs().count(), graphs_before + 1);
    assert_eq!(h.state().doc.undo_label(), Some("ROC curve"));
}

/// Statistics > Quantile Regression... (T342): the independent column then the dependent one give one row of
/// coefficients per quantile and a graph of the lines; one undo removes both.
#[test]
fn the_statistics_menu_runs_a_quantile_regression() {
    // y = 2x + (x mod 3): the median line has slope 2 and intercept 1.
    let data = csv_file(
        "quantreg",
        "qr",
        "id,x,y
1,1,3
2,2,6
3,3,6
4,4,9
5,5,12
6,6,12
7,7,15
8,8,18
9,9,18
10,10,21
11,11,24
12,12,24
",
    );
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - qr.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Quantile Regression..."]);
    assert!(h.state().analysis.is_some(), "the quantile regression window is open");
    assert!(has_label(&h, "Fit an intercept"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().status);
    let (sheet, slope) = result_column(&h, "B: x");
    assert!(sheet.starts_with("QuantReg"), "{sheet}");
    assert_eq!(slope.len(), 5, "one row per default quantile: {slope:?}");
    assert!((slope[2] - 2.0).abs() < 1e-9, "{slope:?}");
    let (_, intercept) = result_column(&h, "Intercept");
    assert!((intercept[2] - 1.0).abs() < 1e-9, "{intercept:?}");
    assert_eq!(project(&h).graphs().count(), graphs_before + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Quantile regression"));
}

/// File > Find in Project Files... (T361): the projects of a folder are searched and Open opens the chosen one.
#[test]
fn find_in_project_files_lists_the_matching_projects_and_opens_one() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-findfiles-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, long) in [("one.argos", "Cyclic voltammetry run"), ("two.argos", "Impedance run")] {
        let mut p = argos_core::Project::new();
        let b = p.add_workbook(long);
        p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
        argos_io::project_file::save(&p, &dir.join(name)).unwrap();
    }
    // An empty project: nothing to save, so Open does not ask.
    let mut h = start(vec![]);
    menu_path(&mut h, &["File", "Find in Project Files..."]);
    assert!(h.state().find_files.is_some() && has_label(&h, "Include Subfolders"));
    {
        let d = h.state_mut().find_files.as_mut().unwrap();
        d.folder = dir.display().to_string();
        d.spec.text = "voltammetry".into();
    }
    settle(&mut h);
    click(&mut h, "Find All");
    // T441: the search runs on its own thread; frames take its results in.
    let start = std::time::Instant::now();
    while h.state().find_files.as_ref().unwrap().running.is_some() {
        assert!(start.elapsed() < std::time::Duration::from_secs(60), "the search ends");
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    settle(&mut h);
    let found: Vec<String> = h
        .state()
        .find_files
        .as_ref()
        .unwrap()
        .results
        .as_ref()
        .unwrap()
        .iter()
        .map(|f| f.path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(found, ["one.argos"]);
    click(&mut h, "Open");
    assert!(h.state().find_files.is_none());
    let books: Vec<String> = project(&h).workbooks().map(|b| b.long_name.clone()).collect();
    assert_eq!(books, ["Cyclic voltammetry run"], "the found project is open");
    // T449: the first hit is gone to: the book whose long name matched is the active window.
    settle(&mut h);
    let book = project(&h).workbooks().next().unwrap().id;
    assert_eq!(h.state().active, Some(book));
    assert!(h.state().status.contains("hit(s) for \"voltammetry\""), "{}", h.state().status);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Analysis > Repeat Last Analysis (T360): nothing before a tool ran from its window; afterwards the same tool and
/// options run again on the columns now chosen, as one undo step.
#[test]
fn repeat_last_analysis_runs_the_last_tool_on_the_new_selection() {
    let data = csv_file("repeat", "ab", "x,a,b\n0,1,2\n1,1,2\n2,1,2\n");
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - ab.csv");
    let steps = |h: &Harness<'static, ArgosApp>| h.state().doc.undo_label().map(str::to_string);
    let before = steps(&h);
    menu_path(&mut h, &["Analysis", "Repeat Last Analysis"]);
    assert_eq!(steps(&h), before, "nothing to repeat yet");
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Analysis", "Mathematics", "Integrate..."]);
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let areas = |h: &Harness<'static, ArgosApp>| {
        project(h)
            .workbooks()
            .next()
            .unwrap()
            .sheets
            .iter()
            .flat_map(|s| s.columns.iter())
            .filter(|c| c.long_name == "Area")
            .flat_map(|c| c.numeric().unwrap().to_vec())
            .collect::<Vec<f64>>()
    };
    let first = areas(&h);
    assert_eq!(first, [2.0], "the area under a = 1 over 0..2");
    // Repeat on column b (what choosing it and the menu item send): the same Integrate runs on it.
    let book = project(&h).workbooks().next().unwrap().id;
    let b_col = project(&h).workbook(book).unwrap().sheets[0].columns.iter().find(|c| c.long_name == "b").unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::RepeatAnalysis { book, columns: vec![b_col] }, &ctx);
    settle(&mut h);
    assert!(h.state().analysis.is_none(), "no window opens");
    assert_eq!(h.state().doc.undo_label(), Some("Integrate"));
    let after = areas(&h);
    assert_eq!(after.len(), 2, "{after:?}");
    assert!(after.contains(&4.0), "the area under b = 2: {after:?}");
    // T414: on every sheet the book has now: Sheet1 (a and b) and the two result sheets (their Area columns).
    let sheets_before = project(&h).workbook(book).unwrap().sheets.len();
    show_window(&mut h, "Book1 - ab.csv");
    menu_path(&mut h, &["Analysis", "Repeat Last Analysis on All Sheets"]);
    assert_eq!(h.state().doc.undo_label(), Some("Integrate"));
    assert!(h.state().status.contains("repeated on"), "{}", h.state().status);
    let all = areas(&h);
    assert!(all.len() > after.len() + 1, "a and b of Sheet1 at least: {all:?}");
    assert!(project(&h).workbook(book).unwrap().sheets.len() > sheets_before);
    // One undo step takes all of it back.
    h.state_mut().doc.undo();
    assert_eq!(areas(&h), after);
}

/// Column > Add Column to All Sheets... (T359): the column and its formula land in every sheet of the workbook,
/// computed from each sheet's own data, as one undo step.
#[test]
fn add_column_to_all_sheets_reaches_every_sheet_of_the_workbook() {
    let data = csv_file("across", "ab", "x,y\n1,1\n2,2\n3,3\n");
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - ab.csv");
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Second sheet", |p| {
        p.workbook_mut(book).unwrap().sheets.push(argos_core::worksheet::Worksheet::new("Second"));
        p.add_column(book, 1, Designation::X, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        p.add_column(book, 1, Designation::Y, ColumnData::numeric(vec![10.0, 20.0])).unwrap();
    });
    settle(&mut h);
    menu_path(&mut h, &["Column", "Add Column to All Sheets..."]);
    assert!(h.state().column_across.is_some() && has_label(&h, "Every sheet of every workbook"));
    {
        let d = h.state_mut().column_across.as_mut().unwrap();
        d.long_name = "Twice".into();
        d.formula = "col(B)*2".into();
    }
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().column_across.is_none());
    assert_eq!(h.state().doc.undo_label(), Some("Add column to all sheets"));
    let b = project(&h).workbook(book).unwrap();
    let last = |s: usize| b.sheets[s].columns.last().unwrap().clone();
    assert_eq!((last(0).long_name.as_str(), last(0).numeric().unwrap()), ("Twice", &[2.0, 4.0, 6.0][..]));
    assert_eq!(last(1).numeric().unwrap(), [20.0, 40.0]);
    // T412: after a named column, in every book of this one's folder (the root: every book).
    menu_path(&mut h, &["Column", "Add Column to All Sheets..."]);
    assert!(has_label(&h, "Every sheet of every workbook in this folder") && has_label(&h, "After Column"));
    {
        let d = h.state_mut().column_across.as_mut().unwrap();
        d.long_name = "Beside".into();
        d.after = "A".into();
        d.folder = true;
    }
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().column_across.is_none(), "{:?}", h.state().status);
    let b = project(&h).workbook(book).unwrap();
    assert_eq!(b.sheets[0].columns[1].long_name, "Beside");
    assert_eq!(b.sheets[1].columns[1].long_name, "Beside");
    // T418: only the ticked sheets; the second sheet is unticked.
    let counts = |h: &Harness<'static, ArgosApp>| {
        project(h).workbook(book).unwrap().sheets.iter().map(|s| s.columns.len()).collect::<Vec<_>>()
    };
    let before = counts(&h);
    menu_path(&mut h, &["Column", "Add Column to All Sheets..."]);
    click(&mut h, "Only the ticked sheets");
    let second = format!("{} / Second", project(&h).workbook(book).unwrap().name);
    click(&mut h, &second);
    assert_eq!(h.state().column_across.as_ref().unwrap().chosen.as_ref().unwrap().len(), 1);
    click(&mut h, "OK");
    assert!(h.state().column_across.is_none(), "{:?}", h.state().status);
    let after = counts(&h);
    assert_eq!((after[0], after[1]), (before[0] + 1, before[1]));
}

/// Statistics > Manhattan Plot... (T362): group, position and p-value columns give the per-group table and a graph.
#[test]
fn the_statistics_menu_makes_a_manhattan_plot() {
    let data = csv_file("manhattan", "gwas", "chrom,pos,p\n1,10,0.5\n1,100,1e-9\n2,20,0.01\n2,50,2e-8\n");
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - gwas.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Manhattan Plot..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Significance line at p ="));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().status);
    let (sheet, offsets) = result_column(&h, "Offset");
    assert!(sheet.starts_with("Manhattan"), "{sheet}");
    assert_eq!(offsets, [0.0, 100.0], "chromosome 2 starts after the largest position of chromosome 1");
    let (_, above) = result_column(&h, "Above the line");
    assert_eq!(above, [1.0, 1.0]);
    assert_eq!(project(&h).graphs().count(), graphs_before + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Manhattan plot"));
}

/// Statistics > Quantitative Assays > qPCR Relative Quantification... (T397): text groups and two Ct columns give the ratios;
/// one undo step.
#[test]
fn the_statistics_menu_quantifies_qpcr() {
    let data = csv_file(
        "qpcr",
        "q",
        "well,sample,gene,actin\n1,ctrl,25.0,18.0\n2,ctrl,25.2,18.1\n3,ctrl,24.8,17.9\n4,treated,23.0,18.0\n5,treated,23.1,18.0\n6,treated,22.9,18.0\n",
    );
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - q.csv");
    menu_path(&mut h, &["Statistics", "Quantitative Assays", "qPCR Relative Quantification..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Control group (empty: the first)"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    let (sheet, ratio) = result_column(&h, "Expression ratio");
    assert!(sheet.starts_with("qPCR"), "{sheet}");
    assert!((ratio[1] - 4.0).abs() < 1e-12, "{ratio:?}");
    assert_eq!(h.state().doc.undo_label(), Some("qPCR relative quantification"));
}

/// Statistics > Quantitative Assays > Western Blot Quantification... (T584): text groups and two band columns give the fold changes; one
/// undo step.
#[test]
fn the_statistics_menu_quantifies_a_western_blot() {
    let data = csv_file(
        "western",
        "w",
        "lane,group,target,actin\n1,ctrl,100,200\n2,ctrl,110,200\n3,ctrl,120,200\n4,drug,200,200\n5,drug,220,200\n6,drug,240,200\n",
    );
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - w.csv");
    menu_path(&mut h, &["Statistics", "Quantitative Assays", "Western Blot Quantification..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Background (subtracted from both bands)"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    let (sheet, fold) = result_column(&h, "Mean fold change");
    assert!(sheet.starts_with("WesternBlot"), "{sheet}");
    assert!((fold[0] - 1.0).abs() < 1e-12 && (fold[1] - 2.0).abs() < 1e-12, "{fold:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Western blot quantification"));
}

/// Statistics > Survival Analysis > Cox Proportional Hazards... (T408): a group covariate, time and censor columns give
/// the hazard ratio and a survival graph; one undo step.
#[test]
fn the_survival_menu_fits_a_cox_model() {
    let mut text = String::from("id,group,months,cens\n");
    for i in 0..30 {
        let g = i % 2;
        let t = (5.0 + f64::from(i * 7 % 11)) / (1.0 + f64::from(g));
        text.push_str(&format!("{i},{g},{t},{}\n", i32::from(i % 9 == 4)));
    }
    let data = csv_file("cox", "c", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - c.csv");
    menu_path(&mut h, &["Statistics", "Survival Analysis", "Cox Proportional Hazards..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Hazard-ratio confidence") && has_label(&h, "Tied times"));
    assert!(has_label(&h, "Reference levels of text covariates"), "T524");
    assert!(has_label(&h, "Numeric covariates as factors"), "T526");
    assert!(has_label(&h, "Interactions"), "T527");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    let (sheet, hr) = result_column(&h, "Hazard ratio");
    assert!(sheet.starts_with("Cox"), "{sheet}");
    assert!(hr[0] > 1.5, "{hr:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Cox proportional hazards"));
}

/// Statistics > Survival Analysis > Cox Proportional Hazards... (T503): "Graphs of the scaled Schoenfeld residuals" is
/// enabled with the proportional-hazards test and draws one residual graph per covariate beside the survival graph;
/// one undo step takes them back.
#[test]
fn the_cox_window_draws_the_scaled_schoenfeld_residuals() {
    let mut text = String::from("id,group,months,cens\n");
    for i in 0..30 {
        let g = i % 2;
        let t = (5.0 + f64::from(i * 7 % 11)) / (1.0 + f64::from(g));
        text.push_str(&format!("{i},{g},{t},{}\n", i32::from(i % 9 == 4)));
    }
    let data = csv_file("coxph-graphs", "c", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - c.csv");
    menu_path(&mut h, &["Statistics", "Survival Analysis", "Cox Proportional Hazards..."]);
    assert!(is_disabled(&h, "Graphs of the scaled Schoenfeld residuals"), "off until the test is ticked");
    let graphs_before = project(&h).graphs().count();
    click(&mut h, "Test proportional hazards (Grambsch-Therneau) against");
    assert!(!is_disabled(&h, "Graphs of the scaled Schoenfeld residuals"));
    click(&mut h, "Graphs of the scaled Schoenfeld residuals");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    // The survival graph and one residual graph for the one covariate.
    assert_eq!(project(&h).graphs().count(), graphs_before + 2);
    assert_eq!(h.state().doc.undo_label(), Some("Cox proportional hazards"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graphs_before);
}

/// Statistics > Survival Analysis > Life Data Regression... (T391): covariate, time and censor columns give the
/// coefficients; one undo step.
#[test]
fn the_survival_menu_runs_a_life_data_regression() {
    let mut text = String::from("id,dose,hours,cens\n");
    for i in 0..20 {
        let dose = f64::from(i % 2);
        let hours = (2.0 - 0.8 * dose + 0.3 * (f64::from(i) * 1.3).sin()).exp();
        text.push_str(&format!("{i},{dose},{hours},{}\n", i32::from(i % 7 == 3)));
    }
    let data = csv_file("lifereg", "lr", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - lr.csv");
    menu_path(&mut h, &["Statistics", "Survival Analysis", "Life Data Regression..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Censoring value"));
    assert!(has_label(&h, "Reference levels of text covariates"), "T524");
    assert!(has_label(&h, "Numeric covariates as factors"), "T526");
    assert!(has_label(&h, "Interactions"), "T527");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    let (sheet, coef) = result_column(&h, "Coefficient");
    assert!(sheet.starts_with("LifeReg"), "{sheet}");
    assert!((coef[1] + 0.8).abs() < 0.2, "the dose shortens life: {coef:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Life data regression"));
    // The default percentiles at the covariate means (T437).
    let (_, pct) = result_column(&h, "Percent");
    let (_, life) = result_column(&h, "Percentile life");
    assert_eq!(pct, [10.0, 50.0, 90.0]);
    assert!(life[0] < life[1] && life[1] < life[2], "{life:?}");
}

/// Statistics > Survival Analysis > Life Data Regression... (T509): "Graph of the percentile lives against" and the box
/// beside it name the covariate the graph is drawn against; the graph's X title is that covariate.
#[test]
fn the_life_regression_window_graphs_against_the_covariate_named_in_its_box() {
    let mut text = String::from("id,dose,temp,hours,cens\n");
    for i in 0..20 {
        let dose = f64::from(i % 2);
        let temp = 10.0 + f64::from(i % 5) * 10.0;
        let hours = (2.0 - 0.8 * dose + 0.02 * temp + 0.3 * (f64::from(i) * 1.3).sin()).exp();
        text.push_str(&format!("{i},{dose},{temp},{hours},{}\n", i32::from(i % 7 == 3)));
    }
    let data = csv_file("lifereg-graph", "lrg", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - lrg.csv");
    menu_path(&mut h, &["Statistics", "Survival Analysis", "Life Data Regression..."]);
    let graphs_before = project(&h).graphs().count();
    click(&mut h, "Graph of the percentile lives against");
    // The box is the text box drawn in the same row as the checkbox (its hint is the first covariate).
    let row = h.get_by_label("Graph of the percentile lives against").rect().center().y;
    let n = h
        .query_all_by_role(egui::accesskit::Role::TextInput)
        .filter(|node| {
            !node
                .accesskit_node()
                .label()
                .is_some_and(|label| label.contains(" toolbar: ") || label == "Search windows")
        })
        .position(|node| (node.rect().center().y - row).abs() < 12.0)
        .expect("the box beside the checkbox");
    type_into_box(&mut h, n, "temp");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    assert!(project(&h).graphs().count() > graphs_before);
    let graph = project(&h).graphs().last().expect("the percentile graph");
    let title = graph.layers[0].x_axis.title.clone().unwrap_or_default();
    assert!(title.contains("temp"), "{title:?}");
}

/// Statistics > Survival Analysis > Nonparametric Analysis (Arbitrary Censoring)... (T409): start and end columns
/// give the Turnbull intervals and a survival graph; one undo step.
#[test]
fn the_survival_menu_makes_a_turnbull_estimate() {
    let data = csv_file("turnbull", "ic", "id,start,stop\n1,,10\n2,10,20\n3,20,30\n4,5,5\n5,30,\n6,12,18\n7,8,15\n");
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - ic.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Survival Analysis", "Nonparametric Analysis (Arbitrary Censoring)..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Survival graph"));
    assert!(has_label(&h, "Confidence limits on the graph"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    let (sheet, p) = result_column(&h, "Probability");
    assert!(sheet.starts_with("Turnbull"), "{sheet}");
    assert!((p.iter().sum::<f64>() - 1.0).abs() < 1e-9, "{p:?}");
    // Standard errors of the survival (T518).
    let (_, se) = result_column(&h, "Survival SE");
    assert!(se.len() == p.len() && se.iter().all(|v| v.is_finite() && *v >= 0.0), "{se:?}");
    assert_eq!(project(&h).graphs().count(), graphs_before + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Nonparametric analysis (arbitrary censoring)"));
}

/// Statistics > Survival Analysis > Distribution Analysis (Arbitrary Censoring)... (T384): start and end columns give
/// the counts by censoring, the fit and a graph; one undo step.
#[test]
fn the_survival_menu_fits_arbitrarily_censored_data() {
    let data =
        csv_file("lifedist_interval", "ic", "id,start,stop\n1,,10\n2,10,20\n3,20,30\n4,5,5\n5,30,\n6,12,18\n7,8,15\n");
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - ic.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Survival Analysis", "Distribution Analysis (Arbitrary Censoring)..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Fitted CDF and survival graph"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    let (sheet, interval) = result_column(&h, "Interval-censored");
    assert!(sheet.starts_with("LifeInterval"), "{sheet}");
    assert_eq!(interval, [4.0]);
    // The fitted curves and the probability plot with the Turnbull points (T438).
    assert_eq!(project(&h).graphs().count(), graphs_before + 2);
    let (_, pct) = result_column(&h, "Percent failed (Turnbull)");
    assert!(!pct.is_empty() && pct.windows(2).all(|w| w[0] <= w[1]), "{pct:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Distribution analysis (arbitrary censoring)"));
}

/// Statistics > Survival Analysis > Distribution Overview Plot... (T366): time and censor columns give the fit and
/// four graphs; one undo step.
#[test]
fn the_survival_menu_makes_a_distribution_overview() {
    let data = csv_file("lifedist", "life", "id,t,c\n1,2,0\n2,4,0\n3,6,1\n4,8,0\n5,9,1\n");
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - life.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Survival Analysis", "Distribution Overview Plot..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Censoring value"));
    click(&mut h, "Exponential");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().status);
    let (sheet, theta) = result_column(&h, "Parameter 1");
    assert!(sheet.starts_with("LifeDist"), "{sheet}");
    assert!((theta[0] - 29.0 / 3.0).abs() < 1e-12, "{theta:?}");
    let (_, failures) = result_column(&h, "Failures");
    assert_eq!(failures, [3.0]);
    assert_eq!(project(&h).graphs().count(), graphs_before + 4);
    assert_eq!(h.state().doc.undo_label(), Some("Distribution overview"));
}

/// Statistics > Stability Study... (T368): time, response and batch columns give per-batch rows, the shelf life and a
/// graph; one undo step.
#[test]
fn the_statistics_menu_runs_a_stability_study() {
    let mut text = String::from("id,t,assay,batch\n");
    let mut id = 0;
    for b in [1, 2] {
        for (i, t) in [0.0, 3.0, 6.0, 9.0, 12.0].iter().enumerate() {
            id += 1;
            let wobble = if i % 2 == 0 { 0.1 } else { -0.1 } * f64::from(b);
            text.push_str(&format!("{id},{t},{},{b}\n", 100.0 - 0.5 * t + wobble));
        }
    }
    let data = csv_file("stability", "stab", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - stab.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Stability Study..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Poolability significance level"));
    click(&mut h, "Lower specification limit");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().status);
    let (sheet, n) = result_column(&h, "N");
    assert!(sheet.starts_with("Stability"), "{sheet}");
    assert_eq!(n, [5.0, 5.0, 10.0]);
    let (_, life) = result_column(&h, "Shelf life");
    assert!(life[2] > 5.0 && life[2] < 10.0, "the line meets 95 at 10: {life:?}");
    assert_eq!(project(&h).graphs().count(), graphs_before + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Stability study"));
}

/// Statistics > Statistical Process Control > Process Capability... (T365): an upper limit only gives CPU = Cpk and no
/// Cp; one undo step, a graph.
#[test]
fn the_statistics_menu_computes_process_capability() {
    let data = csv_file("capability", "cap", "i,v\n1,10\n2,12\n3,11\n4,13\n5,12\n6,14\n");
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - cap.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Statistical Process Control", "Process Capability..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Histogram with the fitted curve and the limits"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_some(), "no limit: the window stays");
    click(&mut h, "Upper specification limit");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().status);
    let (sheet, cpk) = result_column(&h, "Cpk");
    assert!(sheet.starts_with("Capability"), "{sheet}");
    let (_, cpu) = result_column(&h, "CPU");
    let (_, cp) = result_column(&h, "Cp");
    assert!(cp[0].is_nan() && cpk == cpu && cpk[0] < 0.0, "USL 1 lies below every value: {cpk:?}");
    assert_eq!(project(&h).graphs().count(), graphs_before + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Process capability"));
}

/// Statistics > Statistical Process Control > Process Capability... with the Box-Cox model (T419): the window shows
/// the lambda and Cpm target boxes, and the sheet gets the fitted lambda.
#[test]
fn the_statistics_menu_computes_box_cox_capability() {
    let data = csv_file("capability_boxcox", "cap", "i,v\n1,10\n2,12\n3,11\n4,13\n5,12\n6,14\n");
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - cap.csv");
    menu_path(&mut h, &["Statistics", "Statistical Process Control", "Process Capability..."]);
    click(&mut h, "Box-Cox");
    assert!(has_label(&h, "Lambda (else the best one)") && has_label(&h, "Target (Cpm, CCpk)"));
    click(&mut h, "Upper specification limit");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    let (sheet, lambda) = result_column(&h, "Box-Cox lambda");
    assert!(sheet.starts_with("Capability") && lambda[0].is_finite() && lambda[0].abs() <= 5.0, "{lambda:?}");
    // The Ppk interval (T425) holds Ppk.
    let (_, ppk) = result_column(&h, "Ppk");
    let (_, low) = result_column(&h, "Ppk lower");
    let (_, high) = result_column(&h, "Ppk upper");
    // T522: the within indices have intervals too.
    let (_, cpk_low) = result_column(&h, "Cpk lower");
    assert!(cpk_low.iter().all(|v| v.is_finite()), "{cpk_low:?}");
    assert!(low[0] < ppk[0] && ppk[0] < high[0], "{low:?} {ppk:?} {high:?}");
}

/// Statistics > Statistical Process Control > Process Capability... (T775): the within sigma list, the target, the
/// rounding of lambda and the method of the Weibull model reach the sheet.
#[test]
fn the_process_capability_window_has_the_published_choices() {
    let data = csv_file("capability_options", "cap", "i,v\n1,10\n2,12\n3,11\n4,13\n5,12\n6,14\n");
    let open = || {
        let mut h = start(vec![data.clone()]);
        show_window(&mut h, "Book1 - cap.csv");
        menu_path(&mut h, &["Statistics", "Statistical Process Control", "Process Capability..."]);
        h
    };
    let ok = |h: &mut Harness<'static, ArgosApp>| {
        click(h, "OK");
        assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    };
    let mut h = open();
    click(&mut h, "Lower specification limit");
    click(&mut h, "Target (Cpm, CCpk)");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Automatic (moving range)")).click();
    settle(&mut h);
    click(&mut h, "Mean squared successive difference");
    click(&mut h, "Unbiasing constant within");
    ok(&mut h);
    // Differences 2, -1, 2, -1, 2: sum of squares 14 over 2 x 5.
    let (_, within) = result_column(&h, "StdDev (within)");
    assert!((within[0] - 1.4f64.sqrt()).abs() < 1e-12, "{within:?}");
    // The lower limit and the target are 0.
    assert_eq!(result_column(&h, "Cpm").1, [0.0]);
    assert!((result_column(&h, "Z.Bench (within)").1[0] - 12.0 / within[0]).abs() < 1e-12);
    // Subgroups have the between/within analysis in place of the moving range of the values.
    let mut h = open();
    assert!(!has_label(&h, "Between/within analysis") && has_label(&h, "Moving range length"));
    click(&mut h, "Last column: subgroup IDs (consecutive equal IDs)");
    assert!(!has_label(&h, "Moving range length"));
    click(&mut h, "Between/within analysis");
    assert!(has_label(&h, "Moving range of means") && has_label(&h, "Moving range length"));
    // Both methods of the Weibull model.
    let ppk = ["Z-score", "ISO (percentiles)"].map(|method| {
        let mut h = open();
        click(&mut h, "Weibull");
        assert!(!has_label(&h, "Target (Cpm, CCpk)"));
        click(&mut h, method);
        click(&mut h, "Upper specification limit");
        ok(&mut h);
        result_column(&h, "Ppk").1[0]
    });
    assert!(ppk[0] < 0.0 && ppk[1] < 0.0 && ppk[0] != ppk[1], "USL 1 lies below every value: {ppk:?}");
    // A known mean and deviation do not stay behind with another model, whose window has no boxes for them.
    for model in ["Lognormal", "Weibull", "Box-Cox", "Johnson"] {
        let mut h = open();
        click(&mut h, "Upper specification limit");
        click(&mut h, "Known mean");
        click(&mut h, "Known within sigma");
        click(&mut h, model);
        assert!(!has_label(&h, "Known mean") && !has_label(&h, "Known within sigma"), "{model}");
        if model == "Johnson" {
            // Six values are too few for this model; only the boxes matter here.
            click(&mut h, "Normal");
            assert!(has_label(&h, "Known mean"));
        }
        ok(&mut h);
        assert_ne!(result_column(&h, "Mean").1, [0.0], "{model}: the given mean was 0");
    }
}

/// Statistics > Statistical Process Control > Rare Event Chart (G/T)... (T364): a T chart with the exponential fit,
/// one undo step and a graph.
#[test]
fn the_statistics_menu_makes_a_rare_event_chart() {
    let data = csv_file("rarechart", "rare", "n,t\n1,2\n2,4\n3,6\n4,8\n");
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - rare.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Statistical Process Control", "Rare Event Chart (G/T)..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Control chart per column"));
    click(&mut h, "T chart (time between events)");
    click(&mut h, "Exponential");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().status);
    let (sheet, mean) = result_column(&h, "Parameter 1");
    assert!(sheet.starts_with("RareChart"), "{sheet}");
    assert_eq!(mean, [5.0], "the exponential mean");
    let (_, cl) = result_column(&h, "Center line");
    assert!((cl[0] - 5.0 * 2f64.ln()).abs() < 1e-12, "{cl:?}");
    assert_eq!(project(&h).graphs().count(), graphs_before + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Rare event chart"));
}

/// Statistics > Two-Level Experiments > Split-Plot Effects and Design (T382): the strata of a small experiment, then a
/// design sheet; one undo step each.
#[test]
fn the_statistics_menu_analyzes_and_designs_a_split_plot_experiment() {
    let mut text = String::from("run,plot,a,b,c,y\n");
    let mut run = 0;
    for (w, bump) in [0.3, -0.2, 0.1, -0.2].into_iter().enumerate() {
        let a = if w % 2 == 1 { 1.0 } else { -1.0 };
        for k in 0..4usize {
            let (b, c) = (if k & 1 == 1 { 1.0 } else { -1.0 }, if k & 2 == 2 { 1.0 } else { -1.0 });
            run += 1;
            let y = 5.0 + 2.0 * a + b + bump + 0.05 * (f64::from(run) * 1.7).sin();
            text.push_str(&format!("{run},{},{a},{b},{c},{y}\n", w + 1));
        }
    }
    let data = csv_file("splitplot", "sp", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - sp.csv");
    menu_path(&mut h, &["Statistics", "Two-Level Experiments", "Split-Plot Effects..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Whole-plot factors (the first factor columns)"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    let (sheet, whole) = result_column(&h, "Whole-plot term");
    assert!(sheet.starts_with("SplitEffects"), "{sheet}");
    assert_eq!(whole[..2], [1.0, 0.0], "a is a whole-plot term, b is not");
    assert_eq!(h.state().doc.undo_label(), Some("Split-plot effects"));
    show_window(&mut h, "Book1 - sp.csv");
    menu_path(&mut h, &["Statistics", "Two-Level Experiments", "Split-Plot Design..."]);
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    let (sheet, plots) = result_column(&h, "Whole plot");
    assert!(sheet.starts_with("SplitPlot"), "{sheet}");
    assert_eq!(plots.len(), 16, "1 whole-plot and 2 subplot factors, 2 replicates");
}

/// Statistics > Two-Level Experiments (T380): a design sheet from Factorial Design, then the effects of a small
/// experiment; one undo step each.
#[test]
fn the_statistics_menu_designs_and_analyzes_a_two_level_experiment() {
    let mut text = String::from("id,a,b,c,y\n");
    for i in 0..8 {
        let (a, b, c) =
            (if i & 1 == 1 { 1 } else { -1 }, if i & 2 == 2 { 1 } else { -1 }, if i & 4 == 4 { 1 } else { -1 });
        text.push_str(&format!("{i},{a},{b},{c},{}\n", 10.0 + 3.0 * f64::from(a) + 0.1 * (f64::from(i) * 1.3).sin()));
    }
    let data = csv_file("factorial", "f", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - f.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Two-Level Experiments", "Factorial Effects..."]);
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    let (sheet, effect) = result_column(&h, "Effect");
    assert!(sheet.starts_with("Effects"), "{sheet}");
    assert!((effect[1] - 6.0).abs() < 0.2, "the effect of a: {effect:?}");
    assert_eq!(project(&h).graphs().count(), graphs_before + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Factorial effects"));
    // The design reads no data: it goes to a new sheet of the book whichever sheet is shown.
    show_window(&mut h, "Book1 - f.csv");
    menu_path(&mut h, &["Statistics", "Two-Level Experiments", "Factorial Design..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Centre points"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    let (sheet, std_order) = result_column(&h, "Standard order");
    assert!(sheet.starts_with("Design"), "{sheet}");
    assert_eq!(std_order.len(), 8, "2^3 runs");
    assert_eq!(h.state().doc.undo_label(), Some("Two-level factorial design"));
}

/// Statistics > Random Forest... (T377): two predictors and a text class give the importance, the out-of-bag
/// predictions and a graph; one undo step.
#[test]
fn the_statistics_menu_grows_a_random_forest() {
    let mut text = String::from("id,a,b,kind\n");
    for i in 0..40 {
        let kind = if i % 10 >= 5 { "high" } else { "low" };
        text.push_str(&format!("{i},{},{},{kind}\n", i % 10, (i * 7) % 5));
    }
    let data = csv_file("randomforest", "rf", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - rf.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Random Forest (Machine Learning)..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Predictors per split (0: auto)"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    let (sheet, imp) = result_column(&h, "Importance");
    assert!(sheet.starts_with("RandomForest"), "{sheet}");
    assert!(imp.len() == 2 && imp[0] > imp[1], "a decides the class: {imp:?}");
    assert_eq!(project(&h).graphs().count(), graphs_before + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Random forest"));
}

/// Statistics > Time Series Analysis > ARIMA Forecast... (T376): an AR(1) with mean, forecasts with bands, a graph, one
/// undo step.
#[test]
fn the_statistics_menu_makes_an_arima_forecast() {
    let mut text = String::from("t,v\n");
    let mut y = 0.0f64;
    for i in 0..40 {
        y = 0.6 * y + (f64::from(i) * 1.7).sin();
        text.push_str(&format!("{i},{}\n", 10.0 + y));
    }
    let data = csv_file("arima", "ts", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - ts.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Time Series Analysis", "ARIMA Forecast..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "AR order p") && has_label(&h, "Seasonal P"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().status);
    let (sheet, values) = result_column(&h, "Value");
    assert!(sheet.starts_with("ARIMA"), "{sheet}");
    assert_eq!(values.len(), 6, "mean, AR 1, SS, sigma^2, AIC, log-likelihood (T495)");
    assert!((values[0] - 10.0).abs() < 1.0, "{values:?}");
    let (_, se) = result_column(&h, "Standard error");
    assert!(se[0] > 0.0 && se[1] > 0.0 && se[2].is_nan(), "{se:?}");
    let (_, forecast) = result_column(&h, "Forecast");
    assert_eq!(forecast.len(), 10);
    assert_eq!(project(&h).graphs().count(), graphs_before + 1);
    assert_eq!(h.state().doc.undo_label(), Some("ARIMA forecast"));
}

/// Statistics > Time Series Analysis > Exponential Smoothing Forecast... (T374): fitted Holt smoothing, the forecasts
/// and a graph, one undo step.
#[test]
fn the_statistics_menu_makes_an_exponential_smoothing_forecast() {
    let mut text = String::from("t,v\n");
    for i in 0..20 {
        text.push_str(&format!("{i},{}\n", 5.0 + 0.5 * f64::from(i) + if i % 2 == 0 { 0.1 } else { -0.1 }));
    }
    let data = csv_file("forecast", "ts", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - ts.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Time Series Analysis", "Exponential Smoothing Forecast..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Steps to forecast"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().status);
    let (sheet, forecast) = result_column(&h, "Forecast");
    assert!(sheet.starts_with("Forecast"), "{sheet}");
    assert_eq!(forecast.len(), 10);
    assert!((forecast[9] - (5.0 + 0.5 * 29.0)).abs() < 1.0, "the trend goes on: {forecast:?}");
    let (_, lower) = result_column(&h, "Lower 95%");
    let (_, upper) = result_column(&h, "Upper 95%");
    assert!(lower[9] < forecast[9] && forecast[9] < upper[9], "{lower:?} {upper:?}");
    assert_eq!(project(&h).graphs().count(), graphs_before + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Exponential smoothing forecast"));
}

/// Statistics > Time Series Analysis > Stationarity Tests (ADF, KPSS)... (T372): an ADF and a KPSS row in a new sheet,
/// one undo step.
#[test]
fn the_statistics_menu_runs_stationarity_tests() {
    let mut text = String::from("t,walk\n");
    let (mut st, mut y) = (7u64, 0.0);
    for i in 0..150 {
        st = st.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        y += (st >> 11) as f64 / (1u64 << 53) as f64 - 0.5;
        text.push_str(&format!("{i},{y}\n"));
    }
    let data = csv_file("stationarity", "ts", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - ts.csv");
    menu_path(&mut h, &["Statistics", "Time Series Analysis", "Stationarity Tests (ADF, KPSS)..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "KPSS null hypothesis"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().status);
    let (sheet, crit) = result_column(&h, "Critical 5%");
    assert!(sheet.starts_with("Stationarity"), "{sheet}");
    // T497: MacKinnon's finite-sample 5 % value for the regression's points (a little below the asymptotic -2.86154).
    assert!(crit[0] < -2.86154 && crit[0] > -2.9 && crit[1] == 0.463, "{crit:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Stationarity tests"));
}

/// Statistics > Time Series Analysis > Seasonal Decomposition... (T370): the seasonal indices, three graphs, one undo
/// step.
#[test]
fn the_statistics_menu_decomposes_a_series() {
    let pattern = [1.0, -2.0, 0.5, 0.5];
    let mut text = String::from("t,v\n");
    for i in 0..16 {
        text.push_str(&format!("{i},{}\n", 3.0 + 0.5 * f64::from(i) + pattern[i as usize % 4]));
    }
    let data = csv_file("decompose", "ts", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - ts.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Time Series Analysis", "Seasonal Decomposition..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Period (points per season)"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_some(), "16 points are too few for the default period 12");
    h.state_mut().analysis.as_mut().unwrap().set_decompose_period(4);
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().status);
    let (sheet, idx) = result_column(&h, "Seasonal index");
    assert!(sheet.starts_with("Decompose"), "{sheet}");
    assert!((idx[1] + 2.0).abs() < 1e-12, "{idx:?}");
    assert_eq!(project(&h).graphs().count(), graphs_before + 3);
    assert_eq!(h.state().doc.undo_label(), Some("Seasonal decomposition"));
}

/// Statistics > Time Series Analysis > Autocorrelation... (T363): one row per lag in a new sheet, the ACF and PACF
/// graphs, one undo step.
#[test]
fn the_statistics_menu_computes_the_autocorrelation() {
    let mut text = String::from("t,v\n");
    for i in 0..40 {
        text.push_str(&format!("{i},{}\n", if i % 2 == 0 { 1.0 } else { -1.0 }));
    }
    let data = csv_file("acf", "ts", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - ts.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Time Series Analysis", "Autocorrelation..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "ACF and PACF graphs"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().status);
    let (sheet, lags) = result_column(&h, "Lag");
    assert!(sheet.starts_with("ACF"), "{sheet}");
    assert_eq!(lags.len(), 16, "floor(10 log10 40) lags");
    let (_, acf) = result_column(&h, "ACF");
    assert!((acf[0] + 0.975).abs() < 1e-12, "{acf:?}");
    assert_eq!(project(&h).graphs().count(), graphs_before + 2);
    assert_eq!(h.state().doc.undo_label(), Some("Autocorrelation"));
}

/// Worksheet > Time Series Pivot... (T358): the values per day of their date-time X, one undo step.
#[test]
fn the_worksheet_menu_makes_a_time_series_pivot() {
    let data = csv_file(
        "timepivot",
        "tp",
        "t,v\n2026-01-05 09:00,1\n2026-01-05 17:00,3\n2026-01-06 08:00,10\n2026-02-01 12:00,7\n",
    );
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - tp.csv");
    menu_path(&mut h, &["Worksheet", "Time Series Pivot..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Period"));
    // Custom intervals and fiscal years (T404).
    assert!(has_label(&h, "Every") && has_label(&h, "Fiscal year starts in"));
    assert!(has_label(&h, "Within each period, by"), "T420");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let (sheet, means) = result_column(&h, "Mean of v");
    assert!(sheet.starts_with("TimePivot"), "{sheet}");
    assert_eq!(means, [2.0, 10.0, 7.0], "one row per day");
    assert_eq!(h.state().doc.undo_label(), Some("Time series pivot"));
}

/// Statistics > Descriptive Statistics > Binned Scatter... (T356): the bins of a column, a sheet and a graph.
#[test]
fn the_descriptive_menu_makes_a_binned_scatter() {
    let mut text = String::from("t,v\n");
    for i in 0..40 {
        text.push_str(&format!("{i},{}\n", i % 4));
    }
    let data = csv_file("binscatter", "bs", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - bs.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Binned Scatter..."]);
    assert!(h.state().analysis.is_some() && has_label(&h, "Number of bins"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let (sheet, n) = result_column(&h, "N");
    assert!(sheet.starts_with("BinScatter"), "{sheet}");
    assert_eq!(n, [4.0; 10], "ten bins of four points");
    let (_, means) = result_column(&h, "Y mean");
    assert!(means.iter().all(|m| *m == 1.5), "{means:?}");
    assert_eq!(project(&h).graphs().count(), graphs_before + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Binned scatter"));
}

/// Statistics > Change Point Analysis... (T346): the segments of a series with one mean shift, and a graph;
/// one undo removes both.
#[test]
fn the_statistics_menu_finds_change_points() {
    let mut text = String::from("t,v\n");
    for i in 0..40 {
        let level = if i < 15 { 1.0 } else { 5.0 };
        text.push_str(&format!("{i},{}\n", level + 0.2 * (f64::from(i * i) * 0.77).sin()));
    }
    let data = csv_file("changepoint", "cp", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - cp.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Change Point Analysis..."]);
    assert!(h.state().analysis.is_some(), "the change point window is open");
    assert!(has_label(&h, "Minimum segment length"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let (sheet, starts) = result_column(&h, "Start row");
    assert!(sheet.starts_with("ChangePoint"), "{sheet}");
    assert_eq!(starts, [1.0, 16.0]);
    let (_, means) = result_column(&h, "Mean");
    assert!((means[1] - 5.0).abs() < 0.2, "{means:?}");
    assert_eq!(project(&h).graphs().count(), graphs_before + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Change point analysis"));
}

/// Statistics > Descriptive Statistics > Probability Plot... and Q-Q Plot...: a result sheet and a graph with
/// points and a reference line; one undo removes both.
#[test]
fn the_descriptive_menu_makes_probability_and_qq_plot_graphs() {
    // The windows start with Origin's documented options (T151): the probability plot draws a 95 %
    // band (two more lines per column), the Q-Q plot has the data on X.
    for (label, sheet_prefix, y_scale, undo, plots) in [
        ("Probability Plot...", "ProbPlot", ScaleKind::Probability, "Probability plot", 8),
        ("Q-Q Plot...", "QQPlot", ScaleKind::Linear, "Q-Q plot", 4),
    ] {
        let mut h = start(vec![data_file("probplot")]);
        show_window(&mut h, "Book1 - sample.csv");
        let graphs_before = project(&h).graphs().count();
        menu_path(&mut h, &["Statistics", "Descriptive Statistics", label]);
        assert!(h.state().analysis.is_some(), "the window of {label} is open");
        click(&mut h, "OK");
        let (sheet, _) = result_column(&h, "Data (ordered)");
        assert!(sheet.starts_with(sheet_prefix), "{label}: {sheet}");
        let p = project(&h);
        assert_eq!(p.graphs().count(), graphs_before + 1, "{label}");
        let l = &p.graphs().last().unwrap().layers[0];
        assert_eq!(l.plots.len(), plots, "{label}: points and lines for each of the two columns");
        assert_eq!(l.plots[0].kind, PlotKind::Scatter);
        assert_eq!(l.plots[1].kind, PlotKind::Line);
        assert_eq!(l.y_axis.scale, y_scale, "{label}");
        assert_eq!(h.state().doc.undo_label(), Some(undo));
        let ctx = h.ctx.clone();
        h.state_mut().apply(Action::Undo, &ctx);
        settle(&mut h);
        assert_eq!(project(&h).graphs().count(), graphs_before, "{label}: undo removes the graph");
    }
}

/// Statistics > Descriptive Statistics > Statistics on Rows...: mean and SD columns appear behind the last column.
#[test]
fn the_descriptive_menu_adds_row_statistics_columns() {
    let mut h = start(vec![data_file("rowstats")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Statistics on Rows..."]);
    assert!(h.state().analysis.is_some(), "the row statistics window is open");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    assert_eq!(h.state().doc.undo_label(), Some("Statistics on rows"));
    let sheet = &project(&h).workbooks().next().unwrap().sheets[0];
    let names: Vec<&str> = sheet.columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(&names[names.len() - 2..], ["Mean", "Standard Deviation"], "{names:?}");
    let mean = sheet.columns[names.len() - 2].numeric().unwrap();
    assert_eq!(mean[0], (2.5 + 30.5) / 2.0);
}

/// Statistics > Descriptive Statistics > Correlation Coefficient...: up and down are perfectly anti-correlated.
#[test]
fn the_statistics_menu_computes_correlation_coefficients() {
    let mut h = start(vec![data_file("corr")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Correlation Coefficient..."]);
    assert!(h.state().analysis.is_some(), "the correlation window is open");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let (sheet, up) = result_column(&h, "up");
    assert!(sheet.starts_with("Correlation"), "{sheet}");
    // The Pearson matrix: column "up" holds r(up, up) = 1 and r(down, up) = -1 (the data are straight lines).
    assert!((up[0] - 1.0).abs() < 1e-12 && (up[1] + 1.0).abs() < 1e-12, "{up:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Correlation coefficients"));
}

// ----- free text labels ---------------------------------------------------------------------

fn labels<'a>(h: &'a Harness<'static, ArgosApp>) -> &'a [argos_core::graph::TextLabel] {
    &graph(h).layers[0].labels
}

/// Types into the text box of the Text window (it has the keyboard when the window opens).
fn type_into_text_window(h: &mut Harness<'static, ArgosApp>, text: &str, replace: bool) {
    if replace {
        h.event(egui::Event::Key {
            key: egui::Key::A,
            physical_key: Some(egui::Key::A),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        });
        h.step();
    }
    h.event(egui::Event::Text(text.to_string()));
    settle(h);
}

#[test]
fn add_text_places_a_label_and_double_click_edits_it_each_change_one_undo_step() {
    let mut h = start(vec![data_file("addtext")]);
    assert!(labels(&h).is_empty());
    menu(&mut h, "Graph", "Add Text...");
    assert!(h.state().text_dialog.is_some(), "the Text window opened");
    type_into_text_window(&mut h, r"\b(Zn-LMO)", false);
    click(&mut h, "OK");
    assert!(h.state().text_dialog.is_none());
    assert_eq!(labels(&h).len(), 1);
    assert_eq!(labels(&h)[0].text, r"\b(Zn-LMO)");
    assert_eq!((labels(&h)[0].x, labels(&h)[0].y), (0.5, 0.5), "the middle of the layer");
    assert_eq!(h.state().doc.undo_label(), Some("Add text"));

    // A double click opens it; a changed text, size and rotation are one step.
    let at = on(&h, 0, ObjectKind::Label(0));
    double_click_at(&mut h, at);
    assert!(h.state().text_dialog.is_some(), "double click opens the Text window");
    type_into_text_window(&mut h, "Peak 311", true);
    click(&mut h, "OK");
    assert_eq!(labels(&h).len(), 1);
    assert_eq!(labels(&h)[0].text, "Peak 311");
    assert_eq!(h.state().doc.undo_label(), Some("Edit text"));
    menu(&mut h, "Edit", "Undo Edit text");
    assert_eq!(labels(&h)[0].text, r"\b(Zn-LMO)");
    menu(&mut h, "Edit", "Undo Add text");
    assert!(labels(&h).is_empty());
}

#[test]
fn an_empty_text_or_cancel_adds_no_label() {
    let mut h = start(vec![data_file("emptytext")]);
    menu(&mut h, "Graph", "Add Text...");
    click(&mut h, "OK");
    assert!(h.state().text_dialog.is_none());
    assert!(labels(&h).is_empty());
    menu(&mut h, "Graph", "Add Text...");
    type_into_text_window(&mut h, "x", false);
    click(&mut h, "Cancel");
    assert!(labels(&h).is_empty());
    assert!(!h.state().doc.dirty || h.state().doc.undo_label() != Some("Add text"));
}

#[test]
fn the_text_tool_places_a_label_where_the_page_is_clicked() {
    let mut h = start(vec![data_file("texttool")]);
    bar_button!(h, "Tools", "Text").click();
    settle(&mut h);
    assert!(graph_ui(&h).text_tool, "the tool is on");
    let frame = argos_plot::layout_geometry(project(&h), graph(&h).id).unwrap()[0].frame;
    // A quarter of the way across and down the frame.
    let at = graph_ui(&h).page_point(frame.x + frame.w * 0.25, frame.y + frame.h * 0.75).unwrap();
    click_at(&mut h, at);
    assert!(h.state().text_dialog.is_some(), "the click opened the Text window");
    assert!(!graph_ui(&h).text_tool, "the tool ends after one label");
    type_into_text_window(&mut h, "After Delithiation", false);
    click(&mut h, "OK");
    let l = &labels(&h)[0];
    assert_eq!(l.text, "After Delithiation");
    assert!((l.x - 0.25).abs() < 0.01 && (l.y - 0.75).abs() < 0.01, "{} {}", l.x, l.y);
}

#[test]
fn a_label_is_dragged_to_a_new_place_in_one_undo_step() {
    let mut h = start(vec![data_file("dragtext")]);
    menu(&mut h, "Graph", "Add Text...");
    type_into_text_window(&mut h, "Zn-LMO", false);
    click(&mut h, "OK");
    let before = (labels(&h)[0].x, labels(&h)[0].y);
    let at = on(&h, 0, ObjectKind::Label(0));
    click_at(&mut h, at);
    assert_eq!(graph_ui(&h).selected, Some((0, ObjectKind::Label(0))));
    drag(&mut h, at, at + egui::vec2(60.0, -40.0));
    let after = (labels(&h)[0].x, labels(&h)[0].y);
    assert!(after.0 > before.0 && after.1 < before.1, "{before:?} -> {after:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Move text"));
    assert!(h.state().text_dialog.is_none(), "a drag is not a double click");
    menu(&mut h, "Edit", "Undo Move text");
    assert_eq!((labels(&h)[0].x, labels(&h)[0].y), before);
}

/// With a graph active, the Analysis menu works on its data plot, as Origin's does on the active
/// data plot: the selected plot, or else the active layer's first plot. The results go to the
/// plot's workbook.
#[test]
fn the_analysis_menu_on_a_graph_works_on_its_data_plot() {
    let mut h = start(vec![data_file("graph-analysis")]);
    show_window(&mut h, "Graph1 - sample");
    let (book, gid, ys) = {
        let p = project(&h);
        let g = p.graphs().next().unwrap();
        (p.workbooks().next().unwrap().id, g.id, g.layers[0].plots.iter().map(|pl| pl.y).collect::<Vec<_>>())
    };
    assert_eq!(h.state().menu_context().curve, Some((book, ys[0])), "the first plot of the active layer");
    h.state_mut().graphs.get_mut(&gid).unwrap().selected = Some((0, argos_plot::scene::ObjectKind::Plot(1)));
    assert_eq!(h.state().menu_context().curve, Some((book, ys[1])), "a selected plot wins");
    menu_path(&mut h, &["Analysis", "Mathematics", "Integrate..."]);
    let dialog =
        h.state().analysis.as_ref().expect("the Integrate window is open, not a message to activate a workbook");
    assert_eq!(dialog.columns(), &[ys[1]]);
}

/// The marks of a picking window that the last frame painted (T353): the squares at the picked points, the pieces
/// of the lines, and the bands. The Data Reader's own marker is the same square: unset `reader_point` first.
fn painted_pick_marks(h: &Harness<'static, ArgosApp>) -> (usize, usize, usize) {
    fn count(shape: &egui::Shape, n: &mut (usize, usize, usize)) {
        let blue = egui::Color32::from_rgb(0, 90, 200);
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| count(s, n)),
            egui::Shape::Rect(r) => {
                let square = (r.rect.width() - 7.0).abs() < 1e-3 && (r.rect.height() - 7.0).abs() < 1e-3;
                if square && r.stroke.color == blue && r.fill == egui::Color32::TRANSPARENT {
                    n.0 += 1;
                } else if r.fill == egui::Color32::from_rgba_unmultiplied(0, 90, 200, 40) {
                    n.2 += 1;
                }
            }
            egui::Shape::LineSegment { stroke, .. } if stroke.color == blue => n.1 += 1,
            _ => {}
        }
    }
    let mut n = (0, 0, 0);
    h.output().shapes.iter().for_each(|s| count(&s.shape, &mut n));
    n
}

/// Subtract Straight Line on a graph (T348): the two ends are picked with the Data Reader, the curve minus the
/// line through them is written and drawn, one undo step; Cancel changes nothing.
#[test]
fn subtract_straight_line_on_a_graph_picks_the_two_points() {
    // A sloped baseline 1 + 0.5 x with a bump in the middle.
    let mut text = String::from("x,y\n");
    for i in 0..=20 {
        let x = f64::from(i);
        let bump = if (8..=12).contains(&i) { 3.0 } else { 0.0 };
        text.push_str(&format!("{x},{}\n", 1.0 + 0.5 * x + bump));
    }
    let data = csv_file("subpick", "base", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Graph1 - base");
    let gid = project(&h).graphs().next().unwrap().id;
    menu_path(&mut h, &["Analysis", "Data Manipulation", "Subtract Straight Line..."]);
    assert!(h.state().analysis.is_none(), "no typed window on a graph");
    assert!(h.state().subtract_pick.is_some(), "the picking window is open");
    assert!(h.state().graphs[&gid].reader, "the Data Reader is on while picking");
    assert_eq!(painted_pick_marks(&h), (0, 0, 0), "nothing is picked yet");
    // The picked points are drawn on the graph while picking, and the line through them with two (T353).
    h.state_mut().graphs.get_mut(&gid).unwrap().reader_point = Some(crate::reader::Point { layer: 0, plot: 0, row: 2 });
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    let marks = h.state().graphs[&gid].pick_marks.clone().expect("the first pick is drawn");
    assert_eq!((marks.points.as_slice(), marks.lines.len()), ([(2.0, 2.0)].as_slice(), 0));
    h.state_mut().graphs.get_mut(&gid).unwrap().reader_point =
        Some(crate::reader::Point { layer: 0, plot: 0, row: 18 });
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    let marks = h.state().graphs[&gid].pick_marks.clone().expect("both picks are drawn");
    assert_eq!(marks.points, [(2.0, 2.0), (18.0, 10.0)]);
    assert_eq!(marks.lines, [[(2.0, 2.0), (18.0, 10.0)]]);
    click(&mut h, "Remove Last");
    settle(&mut h);
    let marks = h.state().graphs[&gid].pick_marks.clone().expect("one pick is left");
    assert_eq!((marks.points.len(), marks.lines.len()), (1, 0), "Remove Last takes the mark and the line away");
    h.state_mut().graphs.get_mut(&gid).unwrap().reader_point =
        Some(crate::reader::Point { layer: 0, plot: 0, row: 18 });
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    let points = h.state().subtract_pick.as_ref().unwrap().points.clone();
    assert_eq!(points, [(2.0, 2.0), (18.0, 10.0)]);
    h.state_mut().graphs.get_mut(&gid).unwrap().reader_point = None;
    settle(&mut h);
    assert_eq!(painted_pick_marks(&h), (2, 50, 0), "two squares and the line are painted on the graph");
    // While another graph is the active window the marks are away; they come back with the picked graph.
    menu_path(&mut h, &["File", "New", "Graph"]);
    settle(&mut h);
    let other = h.state().workspace.active().expect("the new graph is active");
    assert!(other != gid && project(&h).graph(other).is_some());
    assert!(h.state().subtract_pick.is_some(), "the picking window stays open");
    assert!(h.state().graphs[&gid].pick_marks.is_none(), "no marks while another graph is active");
    h.state_mut().focus(gid);
    settle(&mut h);
    let marks = h.state().graphs[&gid].pick_marks.clone().expect("the marks are back");
    assert_eq!((marks.points.len(), marks.lines.len()), (2, 1));
    click(&mut h, "Subtract");
    settle(&mut h);
    assert_eq!(painted_pick_marks(&h), (0, 0, 0), "nothing is painted after Subtract");
    assert!(h.state().subtract_pick.is_none() && !h.state().graphs[&gid].reader);
    assert!(h.state().graphs[&gid].pick_marks.is_none(), "the marks go with the window");
    assert_eq!(h.state().doc.undo_label(), Some("Subtract straight line"));
    let g = project(&h).graph(gid).unwrap();
    assert_eq!(g.layers[0].plots.len(), 2, "the result is drawn");
    let result = project(&h).column(g.layers[0].plots[1].y).unwrap().clone();
    assert!(result.long_name.ends_with("minus line"), "{}", result.long_name);
    let v = result.numeric().unwrap();
    assert!(v[0].abs() < 1e-12 && (v[10] - 3.0).abs() < 1e-12 && v[20].abs() < 1e-12, "{v:?}");
    h.state_mut().doc.undo();
    assert_eq!(project(&h).graph(gid).unwrap().layers[0].plots.len(), 1);
    // Cancel leaves everything as it was.
    menu_path(&mut h, &["Analysis", "Data Manipulation", "Subtract Straight Line..."]);
    for row in [2, 18] {
        h.state_mut().graphs.get_mut(&gid).unwrap().reader_point =
            Some(crate::reader::Point { layer: 0, plot: 0, row });
        h.key_press(egui::Key::Enter);
        settle(&mut h);
    }
    h.state_mut().graphs.get_mut(&gid).unwrap().reader_point = None;
    settle(&mut h);
    assert_eq!(painted_pick_marks(&h).0, 2);
    click(&mut h, "Cancel");
    settle(&mut h);
    assert_eq!(painted_pick_marks(&h), (0, 0, 0), "nothing is painted after Cancel");
    assert!(h.state().subtract_pick.is_none() && !h.state().graphs[&gid].reader);
    assert!(h.state().graphs[&gid].pick_marks.is_none());
    assert_eq!(project(&h).graph(gid).unwrap().layers[0].plots.len(), 1);
}

/// CV Charge on a graph (T349): the feet of an anodic peak are picked with the Data Reader; the charge between
/// them above the line through them goes to a results sheet, one undo step.
#[test]
fn cv_charge_on_a_graph_picks_the_feet_of_the_peak() {
    // An anodic sweep 0..1 V: a sloped background 0.2 + 0.5 E with a Gauss peak at 0.5 V.
    let current = |e: f64| 0.2 + 0.5 * e + 2.0 * (-(e - 0.5).powi(2) / (2.0 * 0.05 * 0.05)).exp();
    let mut text = String::from("E,I\n");
    for k in 0..=20 {
        let e = f64::from(k) * 0.05;
        text.push_str(&format!("{e},{}\n", current(e)));
    }
    let data = csv_file("cvfeet", "cv", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Graph1 - cv");
    let gid = project(&h).graphs().next().unwrap().id;
    menu_path(&mut h, &["Analysis", "Mathematics", "CV Charge..."]);
    assert!(h.state().analysis.is_none() && h.state().cv_pick.is_some(), "the feet are picked on the graph");
    assert!(h.state().graphs[&gid].reader);
    h.state_mut().graphs.get_mut(&gid).unwrap().reader_point =
        Some(crate::reader::Point { layer: 0, plot: 0, row: 16 });
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    let marks = h.state().graphs[&gid].pick_marks.clone().expect("the first foot is drawn");
    assert_eq!((marks.points.len(), marks.lines.len()), (1, 0));
    h.state_mut().graphs.get_mut(&gid).unwrap().reader_point = Some(crate::reader::Point { layer: 0, plot: 0, row: 4 });
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    let marks = h.state().graphs[&gid].pick_marks.clone().expect("both feet are drawn");
    let (e_hi, e_lo) = (0.8, 0.2);
    let on_curve = |e: f64| (e, current(e));
    assert_eq!(marks.points.len(), 2);
    assert!(
        marks
            .points
            .iter()
            .zip([on_curve(e_hi), on_curve(e_lo)])
            .all(|(a, b)| (a.0 - b.0).abs() < 1e-12 && (a.1 - b.1).abs() < 1e-12),
        "{:?}",
        marks.points
    );
    assert_eq!(marks.lines.len(), 1, "the line through the feet");
    assert_eq!(h.state().cv_pick.as_ref().unwrap().feet.len(), 2);
    click(&mut h, "Calculate");
    assert!(h.state().cv_pick.is_none() && !h.state().graphs[&gid].reader);
    assert!(h.state().graphs[&gid].pick_marks.is_none(), "the marks go with the window");
    assert_eq!(h.state().doc.undo_label(), Some("CV charge"));
    // The trapezoid sum of the peak above the line through the feet (0.2 V and 0.8 V), over 0.1 V/s.
    let line = |e: f64| current(0.2) + (current(0.8) - current(0.2)) * (e - 0.2) / 0.6;
    let want: f64 = (4..16)
        .map(|k| {
            let (a, b) = (f64::from(k) * 0.05, f64::from(k + 1) * 0.05);
            0.5 * ((current(a) - line(a)) + (current(b) - line(b))) * 0.05
        })
        .sum::<f64>()
        / 0.1;
    let (sheet, charge) = result_column(&h, "Charge");
    assert!(sheet.starts_with("CVCharge"), "{sheet}");
    assert!((charge[0] - want).abs() < 1e-9, "{charge:?} vs {want}");
    let (_, first) = result_column(&h, "First row");
    assert_eq!(first[0], 5.0, "from the foot at row 5");
}

/// Integrate Ranges on a graph (T353): each range's two limits are picked with the Data Reader; the areas of the
/// picked ranges go to the result table, one undo step.
#[test]
fn integrate_ranges_on_a_graph_picks_the_limits() {
    // y = x on 0..10 in steps of 0.5: the area from 1 to 3 is 4, from 5 to 9 is 28.
    let mut text = String::from("x,y\n");
    for k in 0..=20 {
        let x = f64::from(k) * 0.5;
        text.push_str(&format!("{x},{x}\n"));
    }
    let data = csv_file("rangepick", "ramp", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Graph1 - ramp");
    let gid = project(&h).graphs().next().unwrap().id;
    menu_path(&mut h, &["Analysis", "Mathematics", "Integrate Ranges..."]);
    assert!(h.state().analysis.is_none() && h.state().range_pick.is_some(), "the limits are picked on the graph");
    assert!(h.state().graphs[&gid].reader);
    for row in [6, 2, 10, 18] {
        h.state_mut().graphs.get_mut(&gid).unwrap().reader_point =
            Some(crate::reader::Point { layer: 0, plot: 0, row });
        h.key_press(egui::Key::Enter);
        settle(&mut h);
    }
    assert_eq!(h.state().range_pick.as_ref().unwrap().ranges(), [(2, 6), (10, 18)]);
    // Each limit is a vertical line, each finished range a band between its two limits (T353).
    let marks = h.state().graphs[&gid].pick_marks.clone().expect("the limits are drawn");
    assert_eq!(marks.limits.iter().map(|l| l.0).collect::<Vec<_>>(), [3.0, 1.0, 5.0, 9.0]);
    let bands: Vec<(f64, f64)> = marks.bands.iter().map(|b| (b[0].0.min(b[1].0), b[0].0.max(b[1].0))).collect();
    assert_eq!(bands, [(1.0, 3.0), (5.0, 9.0)]);
    assert!(marks.lines.is_empty(), "no line without the end-point baseline");
    h.state_mut().range_pick.as_mut().unwrap().end_point_baseline = true;
    settle(&mut h);
    let marks = h.state().graphs[&gid].pick_marks.clone().expect("the limits are drawn");
    assert_eq!(marks.lines.len(), 2, "a line through the ends of each finished range");
    h.state_mut().range_pick.as_mut().unwrap().end_point_baseline = false;
    settle(&mut h);
    h.state_mut().graphs.get_mut(&gid).unwrap().reader_point = None;
    settle(&mut h);
    assert_eq!(painted_pick_marks(&h), (0, 4, 2), "four limits and two bands are painted on the graph");
    click(&mut h, "Integrate");
    settle(&mut h);
    assert_eq!(painted_pick_marks(&h), (0, 0, 0), "nothing is painted after Integrate");
    assert!(h.state().range_pick.is_none() && !h.state().graphs[&gid].reader);
    assert!(h.state().graphs[&gid].pick_marks.is_none(), "the marks go with the window");
    assert_eq!(h.state().doc.undo_label(), Some("Integrate ranges"));
    let (sheet, areas) = result_column(&h, "Area");
    assert!(sheet.starts_with("Integrate"), "{sheet}");
    assert_eq!(areas.len(), 2, "{areas:?}");
    assert!((areas[0] - 4.0).abs() < 1e-12 && (areas[1] - 28.0).abs() < 1e-12, "{areas:?}");
}

// ----- the dialogs in Origin's layout: Column Properties, the analysis frame, the Import Wizard ----

/// Types into the n-th text box of the window that is open (in the order they are drawn), replacing
/// what it holds.
fn type_into_box(h: &mut Harness<'static, ArgosApp>, n: usize, text: &str) {
    h.query_all_by_role(egui::accesskit::Role::TextInput)
        .filter(|node| {
            // Not the toolbars' boxes, nor the Project Explorer's search box (T288).
            !node
                .accesskit_node()
                .label()
                .is_some_and(|label| label.contains(" toolbar: ") || label == "Search windows")
        })
        .nth(n)
        .expect("the dialog text box exists")
        .focus();
    settle(h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.to_string()));
    settle(h);
}

/// Whether at least one widget carries this label (a label can appear in several places).
fn has_label(h: &Harness<'static, ArgosApp>, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

fn is_disabled(h: &Harness<'static, ArgosApp>, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().is_disabled()
}

/// The x position of a button, to check the order in which buttons are drawn.
fn button_x(h: &Harness<'static, ArgosApp>, label: &str) -> f32 {
    h.get_by_label(label).rect().center().x
}

fn open_column_props(h: &mut Harness<'static, ArgosApp>, short: &str) -> ColumnId {
    let id = column_id(h, short);
    let dialog = ColumnPropsDialog::new(project(h), id);
    h.state_mut().column_props = dialog;
    settle(h);
    id
}

/// Opens an analysis window on the named columns of the first workbook.
fn open_analysis_on(h: &mut Harness<'static, ArgosApp>, kind: AnalysisKind, shorts: &[&str]) {
    let book = project(h).workbooks().next().unwrap().id;
    let columns = shorts.iter().map(|s| column_id(h, s)).collect();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Analyze { book, columns, kind }, &ctx);
    settle(h);
}

fn open_analysis(h: &mut Harness<'static, ArgosApp>, kind: AnalysisKind) {
    let book = project(h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Analyze { book, columns: Vec::new(), kind }, &ctx);
    settle(h);
}

#[test]
fn column_properties_has_origins_fields_and_buttons_in_windows_order() {
    let mut h = start(vec![data_file("colprops-layout")]);
    open_column_props(&mut h, "B");
    for label in [
        "<< Prev",
        "Next >>",
        "Short Name",
        "Long Name",
        "Units",
        "Comments",
        "Options",
        "Plot Designation",
        "Format",
        "Display",
        "Column Width",
        "Apply to all columns to the right",
    ] {
        assert!(has_label(&h, label), "{label} is missing");
    }
    assert!(button_x(&h, "OK") < button_x(&h, "Cancel") && button_x(&h, "Cancel") < button_x(&h, "Apply"));
    assert!(is_disabled(&h, "Apply"), "Apply is grey until something changes");
}

#[test]
fn column_properties_fields_change_the_model_and_apply_keeps_the_window_open() {
    let mut h = start(vec![data_file("colprops-apply")]);
    let b = open_column_props(&mut h, "B");
    // Long name and units.
    type_into_box(&mut h, 1, "Signal");
    type_into_box(&mut h, 2, "mA");
    assert!(!is_disabled(&h, "Apply"), "a change turns Apply on");
    assert_eq!(project(&h).column(b).unwrap().long_name, "up", "nothing reaches the project before Apply");
    click(&mut h, "Apply");
    assert!(h.state().column_props.is_some(), "Apply does not close the window");
    let c = project(&h).column(b).unwrap();
    assert_eq!((c.long_name.as_str(), c.units.as_str()), ("Signal", "mA"));
    assert!(is_disabled(&h, "Apply"), "Apply is grey again once it was applied");
    // The designation, through its drop-down, then OK.
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Y")).click();
    settle(&mut h);
    click(&mut h, "Y error");
    click(&mut h, "OK");
    assert!(h.state().column_props.is_none(), "OK closes the window");
    assert_eq!(project(&h).column(b).unwrap().designation, Designation::YError);
}

#[test]
fn column_properties_cancel_changes_nothing() {
    let mut h = start(vec![data_file("colprops-cancel")]);
    let b = open_column_props(&mut h, "B");
    let before = project(&h).column(b).unwrap().clone();
    let undo = h.state().doc.undo_label().map(str::to_string);
    type_into_box(&mut h, 2, "mA");
    type_into_box(&mut h, 1, "Signal");
    click(&mut h, "Cancel");
    assert!(h.state().column_props.is_none());
    let c = project(&h).column(b).unwrap();
    assert_eq!((c.long_name.as_str(), c.units.as_str(), c.designation), ("up", "", before.designation));
    assert_eq!(h.state().doc.undo_label().map(str::to_string), undo, "no undo step was made");
}

#[test]
fn column_properties_next_and_prev_move_along_the_sheet_and_keep_the_changes() {
    let mut h = start(vec![data_file("colprops-steps")]);
    let a = open_column_props(&mut h, "A");
    assert!(is_disabled(&h, "<< Prev"), "the first column has no previous one");
    type_into_box(&mut h, 1, "Time");
    click(&mut h, "Next >>");
    let b = column_id(&h, "B");
    assert_eq!(h.state().column_props.as_ref().unwrap().column(), b);
    assert_eq!(project(&h).column(a).unwrap().long_name, "Time", "Next applies the changes of the column left");
    click(&mut h, "<< Prev");
    assert_eq!(h.state().column_props.as_ref().unwrap().column(), a);
}

#[test]
fn column_properties_apply_to_all_columns_to_the_right_copies_designation_and_format() {
    use argos_core::format::NumberFormat;
    let mut h = start(vec![data_file("colprops-right")]);
    let b = open_column_props(&mut h, "B");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Automatic")).click();
    settle(&mut h);
    click(&mut h, "Scientific");
    click(&mut h, "Apply to all columns to the right");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Y")).click();
    settle(&mut h);
    click(&mut h, "Z");
    click(&mut h, "OK");
    let c = column_id(&h, "C");
    for id in [b, c] {
        let col = project(&h).column(id).unwrap();
        assert_eq!(col.designation, Designation::Z);
        assert!(matches!(col.format, NumberFormat::Scientific(_)), "{:?}", col.format);
    }
    let a = project(&h).column(column_id(&h, "A")).unwrap();
    assert_eq!(a.designation, Designation::X, "the column to the left is not touched");
}

#[test]
fn the_analysis_window_has_origins_frame_and_apply_runs_without_closing() {
    let mut h = start(vec![data_file("frame-apply")]);
    open_analysis(&mut h, AnalysisKind::Integrate);
    for label in ["Dialog Theme", "Description", "Recalculate", "Input", "Output", "Auto Preview", "Preview"] {
        assert!(has_label(&h, label), "{label} is missing");
    }
    h.get_by_label("Integrate: integ1");
    assert!(button_x(&h, "OK") < button_x(&h, "Cancel") && button_x(&h, "Cancel") < button_x(&h, "Apply"));
    click(&mut h, "Apply");
    assert!(h.state().analysis.is_some(), "Apply leaves the window open");
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!(b.sheets.len(), 2, "the tool ran");
    assert_eq!(b.sheets[1].columns[1].numeric().unwrap(), [16.5, 46.5]);
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
}

#[test]
fn smoothing_offers_lowess_loess_and_binomial_with_their_own_fields() {
    let mut h = start(vec![data_file("smooth-methods")]);
    open_analysis(&mut h, AnalysisKind::Smooth);
    assert!(has_label(&h, "Points of window"));
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Savitzky-Golay")).click();
    settle(&mut h);
    click(&mut h, "Lowess");
    assert!(has_label(&h, "Span") && !has_label(&h, "Points of window"), "Lowess is set by its span");
    assert!(is_disabled(&h, "At the ends"), "the ends do not apply to a local fit");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Lowess")).click();
    settle(&mut h);
    click(&mut h, "Binomial");
    assert!(has_label(&h, "Order") && !has_label(&h, "Span"));
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let new = b.sheets[0].columns.iter().find(|c| c.long_name.starts_with("Smoothed")).expect("the smoothed column");
    assert!(new.comments.contains("binomial, order 1"), "{}", new.comments);
}

#[test]
fn find_peaks_has_smoothing_and_foot_options_and_writes_the_feet() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-pkfeet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("feet.csv");
    let mut text = String::from(
        "x,y
",
    );
    for k in 0..201 {
        let x = k as f64 * 0.1;
        text.push_str(&format!(
            "{x},{}
",
            (-(x - 4.0).powi(2)).exp() + 0.8 * (-(x - 9.0).powi(2)).exp() + 0.2
        ));
    }
    std::fs::write(&path, text).unwrap();
    let mut h = start(vec![path]);
    open_analysis(&mut h, AnalysisKind::Peaks);
    for label in ["Smoothing points before the search", "Foot height", "Limit the distance of the feet from the peak"] {
        assert!(has_label(&h, label), "{label} is missing");
    }
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let peaks = &b.sheets[1];
    assert_eq!(peaks.column_by_name("Peak position (x)").unwrap().numeric().unwrap(), [4.0, 9.0]);
    // Without a limit the feet are the lowest points on each side: the start, the valley, the flat tail.
    let left = peaks.columns.iter().find(|c| c.long_name.starts_with("Left foot")).unwrap().numeric().unwrap();
    let right = peaks.columns.iter().find(|c| c.long_name.starts_with("Right foot")).unwrap().numeric().unwrap();
    assert!(left[0] == 0.0 && right[1] > 14.0, "{left:?} {right:?}");
    assert!((left[1] - right[0]).abs() < 1e-9, "the valley is the shared foot: {left:?} {right:?}");
}

/// The column a Smooth run added next to B.
fn smoothed_column(h: &Harness<'static, ArgosApp>) -> ColumnId {
    let sheet = project(h).workbooks().next().unwrap().sheet();
    sheet.columns.iter().find(|c| c.long_name == "Smoothed up").expect("the smoothed column").id
}

#[test]
fn recalculate_offers_manual_and_auto_for_linkable_tools_and_a_manual_result_waits() {
    let mut h = start(vec![data_file("recalc-manual")]);
    open_analysis_on(&mut h, AnalysisKind::Smooth, &["B"]);
    // Manual is the default, as in Origin.
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Manual")).click();
    settle(&mut h);
    assert!(!is_disabled(&h, "Auto"), "Smooth can follow its input");
    click(&mut h, "Auto");
    click(&mut h, "Cancel");
    // Normalize can follow its input too (T03): Auto is offered.
    open_analysis_on(&mut h, AnalysisKind::Normalize, &["B"]);
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Manual")).click();
    settle(&mut h);
    assert!(!is_disabled(&h, "Auto"), "Normalize can follow its input");
    click(&mut h, "Auto");
    click(&mut h, "Cancel");
    // A tool that cannot be linked shows None and greys the other two.
    open_analysis_on(&mut h, AnalysisKind::Statistics, &["B"]);
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("None")).click();
    settle(&mut h);
    assert!(is_disabled(&h, "Manual") && is_disabled(&h, "Auto"));
    click(&mut h, "Cancel");
    // Manual: the result is marked when the input changes and runs again on Recalculate.
    open_analysis_on(&mut h, AnalysisKind::Smooth, &["B"]);
    click(&mut h, "OK");
    let b = column_id(&h, "B");
    let out = smoothed_column(&h);
    let before = project(&h).numeric(out).unwrap().to_vec();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::SetCell { column: b, row: 0, text: "100".into() }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).numeric(out).unwrap(), before.as_slice(), "a Manual result waits");
    assert_eq!(project(&h).column(out).unwrap().analysis.unwrap().state, argos_core::FormulaState::Pending);
    h.state_mut().apply(Action::Recalculate(vec![out]), &ctx);
    settle(&mut h);
    assert_ne!(project(&h).numeric(out).unwrap(), before.as_slice(), "Recalculate ran the tool again");
    assert_eq!(project(&h).column(out).unwrap().analysis.unwrap().state, argos_core::FormulaState::Current);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets[0].columns.len(), 4, "the column was reused");
}

#[test]
fn an_auto_result_follows_its_input_in_the_same_undo_step() {
    let mut h = start(vec![data_file("recalc-auto")]);
    open_analysis_on(&mut h, AnalysisKind::Smooth, &["B"]);
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Manual")).click();
    settle(&mut h);
    click(&mut h, "Auto");
    click(&mut h, "OK");
    let b = column_id(&h, "B");
    let out = smoothed_column(&h);
    let first = project(&h).numeric(out).unwrap().to_vec();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::SetCell { column: b, row: 0, text: "100".into() }, &ctx);
    settle(&mut h);
    let up = project(&h).numeric(b).unwrap().to_vec();
    let x = project(&h).numeric(column_id(&h, "A")).unwrap().to_vec();
    let want = argos_calc::smooth_xy(&x, &up, &argos_calc::SmoothOptions::default());
    assert_eq!(project(&h).numeric(out).unwrap(), want.as_slice());
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).numeric(b).unwrap()[0], 2.5, "one Undo reverts the edit");
    assert_eq!(project(&h).numeric(out).unwrap(), first.as_slice(), "and the result with it");
}

/// T03: Normalize with Auto follows an edit of its input, and one Undo reverts the edit and the result with it.
#[test]
fn an_auto_normalize_result_follows_its_input_in_the_same_undo_step() {
    let mut h = start(vec![data_file("recalc-auto-normalize")]);
    open_analysis_on(&mut h, AnalysisKind::Normalize, &["B"]);
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Manual")).click();
    settle(&mut h);
    click(&mut h, "Auto");
    click(&mut h, "OK");
    let b = column_id(&h, "B");
    let out = project(&h).workbooks().next().unwrap().sheets[0].columns.last().unwrap().id;
    assert!(project(&h).column(out).unwrap().analysis.is_some(), "the result is linked");
    let first = project(&h).numeric(out).unwrap().to_vec();
    let original = project(&h).numeric(b).unwrap()[0];
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::SetCell { column: b, row: 0, text: "100".into() }, &ctx);
    settle(&mut h);
    assert_ne!(project(&h).numeric(out).unwrap(), first.as_slice(), "the result changed with its input");
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).numeric(b).unwrap()[0], original, "one Undo reverts the edit");
    assert_eq!(project(&h).numeric(out).unwrap(), first.as_slice(), "and the result with it");
}

/// Analysis > Mathematics > Average/Merge Multiple Curves...: the mean of up and down on their shared X, with the SD
/// as the error column and the count; one Undo removes the result.
#[test]
fn the_mathematics_menu_averages_curves() {
    let mut h = start(vec![data_file("avecurves")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Mathematics", "Average/Merge Multiple Curves..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    for label in
        ["Averaged X", "Number of Points", "Auto", "Interpolate", "Std Dev", "Std Err", "N", "Minimum", "Maximum"]
    {
        assert!(has_label(&h, label), "{label}");
    }
    // Origin's Std Dev and N are off by default; tick them here.
    click(&mut h, "Std Dev");
    click(&mut h, "N");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    // Full X Range with Auto points: 5 x 4 = 20 evenly spaced X from 1 to 4 (Origin's defaults).
    let (sheet, mean) = result_column(&h, "Averaged Y");
    assert!(sheet.starts_with("AverageResult"), "{sheet}");
    assert_eq!(mean.len(), 20);
    assert_eq!((mean[0], mean[19]), (16.5, 4.5), "(2.5 + 30.5) / 2 at t = 1 and (8.5 + 0.5) / 2 at t = 4");
    let (_, sd) = result_column(&h, "Standard Deviation");
    // The sample SD of two values is their distance over the square root of two.
    assert!((sd[0] - 28.0 / 2.0_f64.sqrt()).abs() < 1e-9, "{sd:?}");
    let (_, n) = result_column(&h, "Count");
    assert_eq!(n, vec![2.0; 20]);
    assert_eq!(h.state().doc.undo_label(), Some("Average/merge multiple curves"));
}

/// The evenly spaced choice shows its point count and gives that many rows.
#[test]
fn average_curves_can_use_evenly_spaced_x() {
    let mut h = start(vec![data_file("avecurves-even")]);
    open_analysis_on(&mut h, AnalysisKind::AverageCurves, &["B", "C"]);
    assert!(has_label(&h, "Number of Points"));
    // Untick Auto: the number in the box (100) is used.
    click(&mut h, "Auto");
    click(&mut h, "OK");
    let (_, x) = result_column(&h, "Averaged X");
    assert_eq!(x.len(), 100);
    assert_eq!((x[0], x[99]), (1.0, 4.0));
}

/// One column is not enough to average: the window stays open and says why.
#[test]
fn average_curves_with_one_column_is_refused_in_the_window() {
    let mut h = start(vec![data_file("avecurves-one")]);
    open_analysis_on(&mut h, AnalysisKind::AverageCurves, &["B"]);
    click(&mut h, "OK");
    assert!(h.state().analysis.is_some(), "the window stays open");
    assert!(h.state().doc.undo_label().is_none_or(|l| l != "Average/merge multiple curves"));
}

/// Analysis > Mathematics > Intersect...: up and down cross between t = 3 and t = 4, at t = 10 / 3.
#[test]
fn the_mathematics_menu_finds_the_intersection_of_two_curves() {
    let mut h = start(vec![data_file("intersect")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Mathematics", "Intersect..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    assert!(has_label(&h, "Also list the points where the curves touch without crossing"));
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    // T322: at the end of the input sheet, as Origin's intersect writes it.
    let (sheet, x) = result_column(&h, "Intersection X1");
    assert_eq!(sheet, project(&h).workbooks().next().unwrap().sheets[0].name, "the input sheet");
    assert_eq!(x.len(), 1);
    assert!((x[0] - 10.0 / 3.0).abs() < 1e-9, "{x:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Intersect"));
}

/// Analysis > Mathematics > Polygon Area...: up and down are two open polylines; each is closed by its last
/// point back to its first. up and down both run along a line, so their polygons have no area (the loop test below checks real numbers); the table has one row per column.
#[test]
fn the_mathematics_menu_gives_the_polygon_area_of_each_column() {
    let mut h = start(vec![data_file("polyarea")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Mathematics", "Polygon Area..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let (sheet, area) = result_column(&h, "Area");
    assert!(sheet.starts_with("PolygonArea"), "{sheet}");
    assert_eq!(area.len(), 2, "one row per column");
    assert!(area.iter().all(|a| a.abs() < 1e-9), "straight lines enclose nothing: {area:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Polygon area"));
}

/// A closed loop in a data file: the window passes the right X and Y, so the area is the 2 x 3 rectangle's.
#[test]
fn the_polygon_area_window_measures_a_closed_loop() {
    let loop_csv = csv_file("polyloop", "loop", "x,y\n0,0\n2,0\n2,3\n0,3\n");
    let mut h = start(vec![loop_csv]);
    show_window(&mut h, "Book1 - loop.csv");
    menu_path(&mut h, &["Analysis", "Mathematics", "Polygon Area..."]);
    click(&mut h, "OK");
    let (_, area) = result_column(&h, "Area");
    assert_eq!(area, vec![6.0]);
    assert_eq!(result_column(&h, "Signed area").1, vec![6.0], "counterclockwise");
    assert_eq!(result_column(&h, "Centroid X").1, vec![1.0]);
    assert_eq!(result_column(&h, "Centroid Y").1, vec![1.5]);
    assert_eq!(result_column(&h, "Perimeter").1, vec![10.0]);
}

/// Analysis > Mathematics > XYZ > XYZ Surface Area...: three columns X, Y, Z, taken from the sheet when nothing is
/// selected. A tilted plane z = 2x + 3y over a unit square has the area sqrt(14).
#[test]
fn the_xyz_surface_area_window_measures_a_tilted_plane() {
    let plane = csv_file(
        "xyzplane",
        "plane",
        "x,y,z
0,0,0
1,0,2
0,1,3
1,1,5
",
    );
    let mut h = start(vec![plane]);
    show_window(&mut h, "Book1 - plane.csv");
    menu_path(&mut h, &["Analysis", "Mathematics", "XYZ", "XYZ Surface Area..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let (sheet, area) = result_column(&h, "Area");
    assert!(sheet.starts_with("XYZArea"), "{sheet}");
    assert!((area[0] - 14f64.sqrt()).abs() < 1e-12, "{area:?}");
    assert_eq!(result_column(&h, "Points").1, vec![4.0]);
    assert_eq!(result_column(&h, "Triangles").1, vec![2.0]);
    assert_eq!(h.state().doc.undo_label(), Some("XYZ surface area"));
}

/// From a graph, Average/Merge Multiple Curves and Intersect start with the curves of the layer, so OK
/// runs without picking the columns again.
#[test]
fn from_a_graph_the_curve_tools_start_with_the_plots_of_the_layer() {
    let mut h = start(vec![data_file("graph-curves")]);
    assert!(h.state().menu_context().layer_curves.len() >= 2, "the graph plots up and down");
    menu_path(&mut h, &["Analysis", "Mathematics", "Intersect..."]);
    assert!(h.state().analysis.is_some());
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "it ran with the two plots");
    // T322: Intersect writes into the input sheet, as Origin's intersect.
    let (sheet, x) = result_column(&h, "Intersection X1");
    assert_eq!(sheet, project(&h).workbooks().next().unwrap().sheets[0].name);
    assert!((x[0] - 10.0 / 3.0).abs() < 1e-9, "{x:?}");
}

#[test]
fn from_a_graph_average_multiple_curves_starts_with_the_plots_of_the_layer() {
    let mut h = start(vec![data_file("graph-average")]);
    menu_path(&mut h, &["Analysis", "Mathematics", "Average/Merge Multiple Curves..."]);
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "it ran with the two plots");
    let (sheet, mean) = result_column(&h, "Averaged Y");
    assert!(sheet.starts_with("AverageResult"), "{sheet}");
    assert_eq!((mean.len(), mean[0], mean[19]), (20, 16.5, 4.5));
}

/// The new tools can follow their input: Intersect with Auto moves its point when a cell changes, in the same
/// undo step as the edit.
#[test]
fn an_auto_intersect_follows_an_edit_of_its_input() {
    let mut h = start(vec![data_file("intersect-auto")]);
    open_analysis_on(&mut h, AnalysisKind::Intersect, &["B", "C"]);
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Manual")).click();
    settle(&mut h);
    assert!(!is_disabled(&h, "Auto"), "Intersect can follow its input");
    click(&mut h, "Auto");
    let c = column_id(&h, "C");
    click(&mut h, "OK");
    let (_, first) = result_column(&h, "Intersection X1");
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::SetCell { column: c, row: 3, text: "20".into() }, &ctx);
    settle(&mut h);
    let (_, second) = result_column(&h, "Intersection X1");
    assert_ne!(first, second, "the crossing moved");
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    let (_, back) = result_column(&h, "Intersection X1");
    assert_eq!(first, back, "one Undo takes the edit and the result back");
}

#[test]
fn the_output_node_can_send_results_to_a_new_sheet_or_to_existing_columns() {
    let mut h = start(vec![data_file("output-choice")]);
    let b_id = column_id(&h, "B");
    open_analysis_on(&mut h, AnalysisKind::Smooth, &["B"]);
    assert!(has_label(&h, "Output to"));
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("New columns beside the input")).click();
    settle(&mut h);
    click(&mut h, "A new sheet");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!((b.sheets.len(), b.sheets[0].columns.len()), (2, 3), "the input sheet is untouched");
    assert_eq!(b.sheets[1].columns.len(), 2, "an X and a Y column");
    // Existing columns: the result lands in the chosen column (by default the one after the input).
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Analyze { book, columns: vec![b_id], kind: AnalysisKind::Smooth }, &ctx);
    settle(&mut h);
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("New columns beside the input")).click();
    settle(&mut h);
    click(&mut h, "Existing columns");
    assert!(has_label(&h, "Result for B"));
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!(b.sheets[0].columns.len(), 3, "no column was added");
    assert!(b.sheets[0].columns[2].long_name.starts_with("Smoothed"), "{}", b.sheets[0].columns[2].long_name);
}

/// T03: Apply into the input column, then Apply with new columns in the same window: the input keeps what the first
/// run gave it and the second result stands beside it.
#[test]
fn applying_beside_the_input_after_existing_columns_leaves_the_input_alone() {
    let mut h = start(vec![data_file("apply-moved-output")]);
    let b_id = column_id(&h, "B");
    let input = project(&h).numeric(b_id).unwrap().to_vec();
    open_analysis_on(&mut h, AnalysisKind::ColumnMath, &["B"]);
    click(&mut h, "Apply");
    let plus = |n: f64| input.iter().map(|v| v + n).collect::<Vec<f64>>();
    assert_eq!(project(&h).numeric(b_id).unwrap(), plus(10.0));
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Existing columns")).click();
    settle(&mut h);
    click(&mut h, "New columns beside the input");
    click(&mut h, "Apply");
    assert_eq!(project(&h).numeric(b_id).unwrap(), plus(10.0), "the input is not written again");
    let sheet = &project(&h).workbooks().next().unwrap().sheets[0];
    assert_eq!(sheet.columns.len(), 4, "the result has a column of its own");
    assert_eq!(sheet.columns[2].numeric().unwrap(), plus(20.0));
}

#[test]
fn auto_apply_runs_the_tool_again_after_each_change_and_replaces_its_result() {
    let mut h = start(vec![data_file("auto-apply")]);
    open_analysis_on(&mut h, AnalysisKind::Smooth, &["B"]);
    assert!(has_label(&h, "Auto Apply"));
    click(&mut h, "Auto Apply");
    settle(&mut h);
    let cols = |h: &Harness<'static, ArgosApp>| project(h).workbooks().next().unwrap().sheets[0].columns.len();
    assert_eq!(cols(&h), 4, "ticking the box ran the tool once");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Savitzky-Golay")).click();
    settle(&mut h);
    click(&mut h, "Adjacent averaging");
    settle(&mut h);
    assert_eq!(cols(&h), 4, "the new run replaced the old result");
    let c = project(&h).workbooks().next().unwrap().sheets[0].columns[2].comments.clone();
    assert!(c.contains("adjacent averaging"), "{c}");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    assert_eq!(cols(&h), 4);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(cols(&h), 3, "one Undo removes everything the window did");
}

/// The probability and Q-Q plots make a sheet and a graph on each run, so Auto Apply is off for them and an option
/// change adds nothing until Apply or OK.
#[test]
fn auto_apply_is_not_offered_for_the_plots_that_make_a_graph() {
    for kind in [AnalysisKind::ProbPlot, AnalysisKind::QQPlot] {
        let mut h = start(vec![data_file("auto-apply-prob")]);
        open_analysis_on(&mut h, kind, &["B"]);
        let graphs = project(&h).graphs().count();
        assert!(is_disabled(&h, "Auto Apply"), "{kind:?}");
        h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Normal")).click();
        settle(&mut h);
        click(&mut h, "Weibull");
        settle(&mut h);
        assert_eq!(project(&h).graphs().count(), graphs, "{kind:?}: an option change makes no graph");
        assert!(h.state().analysis.is_some());
        click(&mut h, "OK");
        assert_eq!(project(&h).graphs().count(), graphs + 1, "{kind:?}");
    }
}

#[test]
fn the_analysis_window_cancel_changes_nothing() {
    let mut h = start(vec![data_file("frame-cancel")]);
    open_analysis(&mut h, AnalysisKind::Smooth);
    let undo = h.state().doc.undo_label().map(str::to_string);
    click(&mut h, "Cancel");
    assert!(h.state().analysis.is_none());
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!((b.sheets.len(), b.sheets[0].columns.len()), (1, 3));
    assert_eq!(h.state().doc.undo_label().map(str::to_string), undo);
}

#[test]
fn the_analysis_window_options_change_the_result() {
    let mut h = start(vec![data_file("frame-options")]);
    open_analysis(&mut h, AnalysisKind::Normalize);
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Divide by the maximum")).click();
    settle(&mut h);
    click(&mut h, "To the range 0 to 1");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let added: Vec<&argos_core::Column> =
        b.sheet().columns.iter().filter(|c| !["A", "B", "C"].contains(&c.short_name.as_str())).collect();
    assert_eq!(added.len(), 2, "one normalized column for each Y column");
    let v = added[0].numeric().unwrap();
    assert!(v.iter().copied().fold(f64::INFINITY, f64::min).abs() < 1e-12, "{v:?}");
    assert!((v.iter().copied().fold(f64::NEG_INFINITY, f64::max) - 1.0).abs() < 1e-12);
}

#[test]
fn normalize_can_match_a_reference_columns_mean() {
    // T260: Origin's normalize method ref: B scaled so that its mean is C's.
    let mut h = start(vec![data_file("frame-normalize-ref")]);
    open_analysis_on(&mut h, AnalysisKind::Normalize, &["B"]);
    h.state_mut().analysis.as_mut().unwrap().choose_normalize_reference(Some(argos_core::analysis::RefStat::Mean), 1);
    settle(&mut h);
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Match a statistic of a reference column"));
    h.get_by_value("Statistic");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let mean = |v: &[f64]| {
        let ok: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
        ok.iter().sum::<f64>() / ok.len() as f64
    };
    let c = b.sheet().column_by_name("C").unwrap().numeric().unwrap().to_vec();
    let added: Vec<&argos_core::Column> =
        b.sheet().columns.iter().filter(|c| !["A", "B", "C"].contains(&c.short_name.as_str())).collect();
    assert_eq!(added.len(), 1, "one normalized column for B");
    assert!((mean(added[0].numeric().unwrap()) - mean(&c)).abs() < 1e-9);
}

#[test]
fn a_preview_is_computed_on_request_and_writes_nothing() {
    let mut h = start(vec![data_file("frame-preview")]);
    open_analysis(&mut h, AnalysisKind::Smooth);
    assert!(h.state().analysis.as_ref().unwrap().preview_state().is_none(), "no preview before it is asked for");
    click(&mut h, "Preview");
    assert_eq!(h.state().analysis.as_ref().unwrap().preview_state(), Some(Ok(4)));
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!((b.sheets.len(), b.sheets[0].columns.len()), (1, 3), "a preview writes nothing");
    assert_eq!(h.state().doc.undo_label(), Some("Import data"));
    // The arrow hides and shows the pane.
    click(&mut h, "<<");
    click(&mut h, ">>");
    h.get_by_label("Auto Preview");
}

#[test]
fn auto_preview_follows_a_changed_option() {
    let mut h = start(vec![data_file("frame-auto")]);
    open_analysis(&mut h, AnalysisKind::Normalize);
    click(&mut h, "Auto Preview");
    assert_eq!(h.state().analysis.as_ref().unwrap().preview_state(), Some(Ok(4)), "ticking computes it");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Divide by the maximum")).click();
    settle(&mut h);
    click(&mut h, "To the range 0 to 1");
    assert_eq!(h.state().analysis.as_ref().unwrap().preview_state(), Some(Ok(4)));
    assert_eq!(project(&h).workbooks().next().unwrap().sheet().columns.len(), 3, "still nothing written");
}

#[test]
fn a_tool_without_a_preview_greys_the_preview_controls() {
    let mut h = start(vec![data_file("frame-nopreview")]);
    open_analysis(&mut h, AnalysisKind::Peaks);
    assert!(is_disabled(&h, "Preview"));
    assert!(is_disabled(&h, "Auto Preview"));
}

#[test]
fn the_range_picker_of_the_analysis_window_chooses_the_input_columns() {
    let mut h = start(vec![data_file("frame-picker")]);
    open_analysis(&mut h, AnalysisKind::Integrate);
    assert_eq!(h.state().analysis.as_ref().unwrap().columns().len(), 2);
    click(&mut h, "...");
    h.get_by_label("Select Input Columns");
    // Leave only the column "up" (B).
    click(&mut h, "C  down");
    // Two windows have an OK button now: the small picker was opened last, so it is drawn last.
    h.query_all_by_label("OK").last().expect("the picker's OK").click();
    settle(&mut h);
    assert_eq!(h.state().analysis.as_ref().unwrap().columns().len(), 1);
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!(b.sheets[1].columns[1].numeric().unwrap(), [16.5], "only the chosen column was integrated");
}

#[test]
fn the_statistics_windows_share_the_frame() {
    let mut h = start(vec![data_file("frame-stats")]);
    open_analysis(&mut h, AnalysisKind::TTest);
    for label in ["Dialog Theme", "Recalculate", "Input", "Output", "Apply"] {
        assert!(has_label(&h, label), "{label} is missing");
    }
    assert!(is_disabled(&h, "Preview"), "a test has no preview");
    click(&mut h, "Cancel");
    assert!(h.state().analysis.is_none());
}

#[test]
fn the_file_menu_and_ctrl_3_open_the_import_wizard_on_its_source_page() {
    let mut h = start(Vec::new());
    menu_path(&mut h, &["File", "Import", "Import Wizard..."]);
    assert_eq!(h.state().import_wizard.as_ref().map(|w| w.page()), Some(WizardPage::Source));
    for label in ["Data Type", "Data Source", "Import Filter", "Target Window", "ASCII", "Cancel"] {
        assert!(has_label(&h, label), "{label} is missing");
    }
    // No file chosen yet: Back, Next and Finish are grey.
    for label in ["<< Back", "Next >>", "Finish"] {
        assert!(is_disabled(&h, label), "{label} is grey without a file");
    }
    assert!(is_disabled(&h, "Binary") && is_disabled(&h, "User Defined") && is_disabled(&h, "Clipboard"));
    click(&mut h, "Cancel");
    assert!(h.state().import_wizard.is_none());
    assert_eq!(project(&h).workbooks().count(), 0, "Cancel imports nothing");
    ctrl(&mut h, egui::Key::Num3);
    assert!(h.state().import_wizard.is_some(), "Ctrl+3 opens the wizard");
}

#[test]
fn typing_a_path_enables_the_wizard_buttons_and_the_pages_follow_next_and_back() {
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::ImportWizard, &ctx);
    settle(&mut h);
    let file = data_file("wizard-path");
    type_into_box(&mut h, 0, &file.display().to_string());
    assert!(!is_disabled(&h, "Next >>"), "a file that exists enables Next");
    assert!(!is_disabled(&h, "Finish"));
    // Origin's seven pages of the ASCII wizard, in its order.
    for page in [
        WizardPage::HeaderLines,
        WizardPage::VariableExtraction,
        WizardPage::FileNameOptions,
        WizardPage::DataColumns,
        WizardPage::DataSelection,
        WizardPage::SaveFilters,
    ] {
        click(&mut h, "Next >>");
        assert_eq!(h.state().import_wizard.as_ref().unwrap().page(), page);
    }
    assert!(is_disabled(&h, "Next >>"), "the last page has no next one");
    click(&mut h, "<< Back");
    assert_eq!(h.state().import_wizard.as_ref().unwrap().page(), WizardPage::DataSelection);
    // Cancel at the left; Back, Next and Finish at the right.
    assert!(button_x(&h, "Cancel") < button_x(&h, "<< Back"));
    assert!(button_x(&h, "<< Back") < button_x(&h, "Next >>") && button_x(&h, "Next >>") < button_x(&h, "Finish"));
}

#[test]
fn the_wizard_pages_drive_the_import_options_and_finish_imports() {
    let mut h = start(Vec::new());
    let dir = std::env::temp_dir().join(format!("argos-app-ui-wizard-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("scan.csv");
    std::fs::write(&file, "t,i\ns,mA\n1,2.5\n2,4.5\n3,6.5\n").unwrap();
    h.state_mut().import_wizard = Some(ImportWizard::new(vec![file]));
    settle(&mut h);
    // Header Lines page (Origin's): the header line count and the lines of the column labels.
    click(&mut h, "Next >>");
    for label in ["Number of main header lines", "Long Names", "Units", "Comments", "Comments To", "Short Names"] {
        h.get_by_label(label);
    }
    // Variable Extraction: shown grey.
    click(&mut h, "Next >>");
    assert!(is_disabled(&h, "Extract variables from file names and file headers"));
    // File Name Options: the file name becomes the sheet name.
    click(&mut h, "Next >>");
    click(&mut h, "Use the file name as the name of the sheet");
    // Data Columns: the first column is not X.
    click(&mut h, "Next >>");
    assert!(has_label(&h, "Delimiter"));
    click(&mut h, "The first column is X");
    // Data Selection: the partial import.
    click(&mut h, "Next >>");
    assert!(has_label(&h, "Partial Import"));
    // Save Filters: shown grey.
    click(&mut h, "Next >>");
    assert!(is_disabled(&h, "Save the settings as an import filter"));
    click(&mut h, "Finish");
    assert!(h.state().import_wizard.is_none(), "Finish closes the wizard");
    let book = project(&h).workbooks().next().expect("the file was imported");
    assert_eq!(book.sheet().name, "scan", "the File Name Options page named the sheet");
    assert_ne!(book.sheet().columns[0].designation, Designation::X, "the Data Columns option reached the importer");
    assert_eq!(book.sheet().columns[1].units, "mA", "the units line was found");
}

#[test]
fn the_wizard_comments_to_joins_the_comment_lines_into_the_column_comments() {
    let mut h = start(Vec::new());
    let dir = std::env::temp_dir().join(format!("argos-app-ui-wizard-comments-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("notes.csv");
    std::fs::write(&file, "t,i\ns,mA\nnote1,n1\nnote2,n2\n1,2.5\n2,4.5\n").unwrap();
    let mut wizard = ImportWizard::new(vec![file]);
    wizard.edit_options(|kind, ascii, _| {
        *kind = argos_io::ImportKind::Ascii;
        ascii.header_lines = Some(4);
        ascii.long_name_line = Some(1);
        ascii.units_line = Some(2);
        ascii.comments_line = Some(3);
        ascii.comments_to = Some(4);
    });
    h.state_mut().import_wizard = Some(wizard);
    settle(&mut h);
    // Header Lines: the Comments To row is there and the options it holds reach the import.
    h.state_mut().import_wizard.as_mut().unwrap().show_page(WizardPage::HeaderLines);
    settle(&mut h);
    assert!(has_label(&h, "Comments To"));
    // Data Columns: the Miscellaneous options (Text in a numeric column) are still shown there.
    h.state_mut().import_wizard.as_mut().unwrap().show_page(WizardPage::DataColumns);
    settle(&mut h);
    assert!(has_label(&h, "Text in a numeric column"));
    click(&mut h, "Finish");
    let book = project(&h).workbooks().next().expect("the file was imported");
    assert_eq!(book.sheet().columns[0].comments, "note1\nnote2", "the comment lines 3 to 4 are joined");
}

#[test]
fn the_wizard_source_page_chooses_the_filter_and_the_import_mode() {
    let mut h = start(vec![data_file("wizard-mode")]);
    show_window(&mut h, "Book1 - sample.csv");
    let more = data_file("wizard-mode").with_file_name("more.txt");
    std::fs::write(&more, "w\tz\n1\t1\n2\t2\n3\t3\n4\t4\n").unwrap();
    h.state_mut().import_wizard = Some(ImportWizard::new(vec![more]));
    settle(&mut h);
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Start New Books")).click();
    settle(&mut h);
    click(&mut h, "Start New Columns");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("<None>")).click();
    settle(&mut h);
    click(&mut h, "Delimited Text");
    click(&mut h, "Make a graph of each file");
    click(&mut h, "Finish");
    assert_eq!(project(&h).workbooks().count(), 1, "the data went into the active sheet");
    assert_eq!(project(&h).workbooks().next().unwrap().sheet().columns.len(), 5);
    assert_eq!(project(&h).graphs().count(), 1, "no graph was made for the new columns");
}

#[test]
fn a_path_that_is_not_a_file_disables_next_and_finish_until_it_is_valid() {
    let mut h = start(Vec::new());
    let file = data_file("wizard-badpath");
    h.state_mut().import_wizard = Some(ImportWizard::new(vec![file.clone()]));
    settle(&mut h);
    assert!(!is_disabled(&h, "Finish"));
    type_into_box(&mut h, 0, "C:/no/such/file.csv");
    assert!(has_label(&h, "This path is not a file."));
    assert!(is_disabled(&h, "Next >>") && is_disabled(&h, "Finish"), "the old file must not be imported");
    type_into_box(&mut h, 0, &file.display().to_string());
    assert!(!is_disabled(&h, "Next >>") && !is_disabled(&h, "Finish"));
    assert!(!has_label(&h, "This path is not a file."));
}

#[test]
fn the_wizard_lists_the_files_previews_the_chosen_one_and_removes_one() {
    let mut h = start(Vec::new());
    let dir = std::env::temp_dir().join(format!("argos-app-ui-wizard-files-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (a, b) = (dir.join("a.csv"), dir.join("b.csv"));
    std::fs::write(&a, "p,q\n1,2\n3,4\n").unwrap();
    std::fs::write(&b, "r,s\n5,6\n7,8\n").unwrap();
    h.state_mut().import_wizard = Some(ImportWizard::new(vec![a, b]));
    settle(&mut h);
    assert!(has_label(&h, "a.csv") && has_label(&h, "b.csv") && has_label(&h, "Add files..."));
    click(&mut h, "b.csv");
    click(&mut h, "Next >>");
    assert!(h.query_by_label_contains("r,s").is_some(), "the lines of the chosen file are shown");
    assert!(h.query_by_label_contains("p,q").is_none());
    click(&mut h, "<< Back");
    right_click(&mut h, "b.csv");
    click(&mut h, "Remove from the list");
    assert!(!has_label(&h, "b.csv"));
    click(&mut h, "Finish");
    assert_eq!(project(&h).workbooks().count(), 1, "only the file left in the list was imported");
}

#[test]
fn ctrl_3_with_the_wizard_open_keeps_it_and_its_file() {
    let mut h = start(Vec::new());
    let file = data_file("wizard-ctrl3");
    h.state_mut().import_wizard = Some(ImportWizard::new(vec![file]));
    settle(&mut h);
    click(&mut h, "Next >>");
    ctrl(&mut h, egui::Key::Num3);
    assert_eq!(h.state().import_wizard.as_ref().map(|w| w.page()), Some(WizardPage::HeaderLines));
    assert!(!is_disabled(&h, "Finish"), "the file is still chosen");
}

// ----- worksheet keyboard navigation and drag selection -----------------------------------------------

fn key(h: &mut Harness<'static, ArgosApp>, key: egui::Key) {
    h.key_press(key);
    settle(h);
}

fn key_with(h: &mut Harness<'static, ArgosApp>, modifiers: egui::Modifiers, key: egui::Key) {
    h.key_press_modifiers(modifiers, key);
    settle(h);
}

fn cells(h: &Harness<'static, ArgosApp>) -> Sel {
    book_ui(h).sel.clone()
}

fn at(col: usize, row: usize) -> Sel {
    Sel::Cells { anchor: (col, row), end: (col, row) }
}

#[test]
fn arrow_keys_move_the_active_cell_and_shift_extends_the_block() {
    let mut h = start(vec![data_file("arrows")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    assert_eq!(cells(&h), at(1, 1));
    key(&mut h, egui::Key::ArrowDown);
    assert_eq!(cells(&h), at(1, 2));
    key(&mut h, egui::Key::ArrowRight);
    assert_eq!(cells(&h), at(2, 2));
    key(&mut h, egui::Key::ArrowRight);
    assert_eq!(cells(&h), at(2, 2), "clamped at the last column");
    for _ in 0..4 {
        key(&mut h, egui::Key::ArrowUp);
    }
    assert_eq!(cells(&h), at(2, 0), "clamped at row 0");
    key_with(&mut h, egui::Modifiers::SHIFT, egui::Key::ArrowDown);
    key_with(&mut h, egui::Modifiers::SHIFT, egui::Key::ArrowLeft);
    assert_eq!(cells(&h), Sel::Cells { anchor: (2, 0), end: (1, 1) });
    assert_eq!(book_ui(&h).selected.len(), 2);
    // Down goes on into the empty rows below the data.
    click_text(&mut h, "8.5");
    key(&mut h, egui::Key::ArrowDown);
    assert_eq!(cells(&h), at(1, 4));
}

#[test]
fn ctrl_arrows_home_and_end_jump_to_the_edges() {
    let mut h = start(vec![data_file("jumps")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    key_with(&mut h, egui::Modifiers::COMMAND, egui::Key::ArrowDown);
    assert_eq!(cells(&h), at(1, 3), "the last data row");
    key_with(&mut h, egui::Modifiers::COMMAND, egui::Key::ArrowUp);
    assert_eq!(cells(&h), at(1, 0));
    key_with(&mut h, egui::Modifiers::COMMAND, egui::Key::ArrowRight);
    assert_eq!(cells(&h), at(2, 0));
    key(&mut h, egui::Key::Home);
    assert_eq!(cells(&h), at(0, 0));
    key_with(&mut h, egui::Modifiers::COMMAND, egui::Key::End);
    assert_eq!(cells(&h), at(2, 3));
    key_with(&mut h, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Home);
    assert_eq!(cells(&h), Sel::Cells { anchor: (2, 3), end: (0, 0) });
}

#[test]
fn typing_starts_editing_and_enter_stores_the_value_and_moves_down() {
    let mut h = start(vec![data_file("typing")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    h.event(egui::Event::Text("9".to_string()));
    settle(&mut h);
    assert_eq!(book_ui(&h).editing.as_ref().map(|e| (e.1, e.2.clone())), Some((1, "9".to_string())));
    h.event(egui::Event::Text(".5".to_string()));
    settle(&mut h);
    key(&mut h, egui::Key::Enter);
    assert_eq!(column(&h, "B"), [2.5, 9.5, 6.5, 8.5]);
    assert!(book_ui(&h).editing.is_none());
    assert_eq!(cells(&h), at(1, 2));
    assert_eq!(h.state().doc.undo_label(), Some("Edit cell"));
    // Tab stores and moves right; Escape gives up.
    h.event(egui::Event::Text("1".to_string()));
    settle(&mut h);
    key(&mut h, egui::Key::Tab);
    assert_eq!(column(&h, "B"), [2.5, 9.5, 1.0, 8.5]);
    assert_eq!(cells(&h), at(2, 2));
    h.event(egui::Event::Text("5".to_string()));
    settle(&mut h);
    key(&mut h, egui::Key::Escape);
    assert!(book_ui(&h).editing.is_none());
    assert_eq!(column(&h, "C"), [30.5, 20.5, 10.5, 0.5]);
    // F2 edits keeping the content.
    key(&mut h, egui::Key::F2);
    assert_eq!(book_ui(&h).editing.as_ref().map(|e| e.2.clone()), Some("10.5".to_string()));
}

#[test]
fn tab_moves_right_shift_tab_left_and_enter_down() {
    let mut h = start(vec![data_file("tab")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "2.5");
    key(&mut h, egui::Key::Tab);
    assert_eq!(cells(&h), at(2, 0));
    key_with(&mut h, egui::Modifiers::SHIFT, egui::Key::Tab);
    assert_eq!(cells(&h), at(1, 0));
    key(&mut h, egui::Key::Enter);
    assert_eq!(cells(&h), at(1, 1));
}

#[test]
fn dragging_over_column_heads_selects_the_columns_in_between() {
    let mut h = start(vec![data_file("headdrag")]);
    show_window(&mut h, "Book1 - sample.csv");
    let (a, b, c) = (column_id(&h, "A"), column_id(&h, "B"), column_id(&h, "C"));
    let (pa, pc) = (text_pos(&h, "A(X1)"), text_pos(&h, "C(Y1)"));
    drag(&mut h, pa, pc);
    assert_eq!(cells(&h), Sel::Columns);
    assert_eq!(book_ui(&h).selected, vec![a, b, c]);
    // Right to left gives the same columns, in sheet order.
    click_text(&mut h, "A(X1)");
    let pb = text_pos(&h, "B(Y1)");
    drag(&mut h, pc, pb);
    assert_eq!(book_ui(&h).selected, vec![b, c]);
    // A plain click on a head still selects just that column.
    click_text(&mut h, "A(X1)");
    assert_eq!(book_ui(&h).selected, vec![a]);
}

#[test]
fn dragging_over_row_numbers_selects_the_rows_in_between() {
    let mut h = start(vec![data_file("rowdrag")]);
    show_window(&mut h, "Book1 - sample.csv");
    let x = text_pos(&h, "Long Name").x;
    let (y1, y3) = (text_pos(&h, "2.5").y, text_pos(&h, "6.5").y);
    drag(&mut h, egui::pos2(x, y1), egui::pos2(x, y3));
    assert_eq!(cells(&h), Sel::Rows { anchor: 0, end: 2 });
}

// ----- menu items that were greyed although the code existed (brief T01) -----

/// Selects the columns B and C of the first workbook with the mouse and returns their ids.
fn select_b_and_c(h: &mut Harness<'static, ArgosApp>) -> (ColumnId, ColumnId) {
    show_window(h, "Book1 - sample.csv");
    click_text(h, "B(Y1)");
    click_text_with(h, "C(Y1)", egui::Modifiers::COMMAND);
    settle(h);
    let (b, c) = (column_id(h, "B"), column_id(h, "C"));
    assert_eq!(book_ui(h).selected, vec![b, c]);
    (b, c)
}

#[test]
fn multi_panel_items_make_one_panel_per_selected_column() {
    for item in ["Vertical 2 Panel", "Horizontal 2 Panel", "4 Panel", "9 Panel"] {
        let mut h = start(vec![data_file("panels")]);
        let (b, c) = select_b_and_c(&mut h);
        menu_path(&mut h, &["Plot", "Multi-Panel", item]);
        assert_eq!(project(&h).graphs().count(), 2, "{item} makes a graph");
        let g = project(&h).graphs().last().unwrap();
        // Two columns fill two of the cells; each panel holds one plot.
        assert_eq!(g.layers.len(), 2, "{item}");
        assert_eq!(g.layers[0].plots.iter().map(|p| p.y).collect::<Vec<_>>(), vec![b]);
        assert_eq!(g.layers[1].plots.iter().map(|p| p.y).collect::<Vec<_>>(), vec![c]);
    }
    // The layouts follow Origin: 2 x 1 stacks the panels, 1 x 2 puts them side by side.
    let mut h = start(vec![data_file("panels2")]);
    select_b_and_c(&mut h);
    menu_path(&mut h, &["Plot", "Multi-Panel", "Vertical 2 Panel"]);
    let f = |h: &Harness<'static, ArgosApp>, i: usize| project(h).graphs().last().unwrap().layers[i].frame;
    assert!((f(&h, 0).left - f(&h, 1).left).abs() < 1e-9 && f(&h, 0).top != f(&h, 1).top, "stacked");
    select_b_and_c(&mut h);
    menu_path(&mut h, &["Plot", "Multi-Panel", "Horizontal 2 Panel"]);
    assert!((f(&h, 0).top - f(&h, 1).top).abs() < 1e-9 && f(&h, 0).left != f(&h, 1).left, "side by side");
}

#[test]
fn stacked_histograms_item_makes_independent_panels_from_the_bottom() {
    let mut h = start(vec![data_file("stackhist")]);
    let (b, c) = select_b_and_c(&mut h);
    // The bar has a Statistics menu of its own further right; the submenu of Plot is the leftmost.
    menu_entry(&h, "Plot").click();
    settle(&mut h);
    let inner = h
        .query_all_by_label_contains("Statistics")
        .filter(|n| n.accesskit_node().label().unwrap_or_default().trim_end_matches(" \u{23f5}") == "Statistics")
        .min_by(|a, b| a.rect().min.x.total_cmp(&b.rect().min.x))
        .expect("the Statistics submenu of Plot");
    inner.click();
    settle(&mut h);
    menu_entry(&h, "Stacked Histograms").click();
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), 2);
    let g = project(&h).graphs().last().unwrap();
    assert_eq!(g.layers.len(), 2);
    assert_eq!(g.layers[0].plots[0].y, b, "the first column is the bottom panel");
    assert_eq!(g.layers[1].plots[0].y, c);
    assert!(g.layers.iter().all(|layer| layer.link.is_none() && layer.plots[0].hist.bin_size.is_some()));
    assert!(g.layers.iter().all(|layer| layer.x_axis.show_tick_labels));
    assert!(g.page_frame(0).top > g.page_frame(1).top);
}

#[test]
fn waterfall_colour_mapping_items_make_colour_mapped_waterfalls() {
    use argos_core::graph::WaterfallColor;
    for (item, want) in
        [("Waterfall Y:Color Mapping", WaterfallColor::Y), ("Waterfall Z:Color Mapping", WaterfallColor::Z)]
    {
        let mut h = start(vec![data_file("wfmap")]);
        select_b_and_c(&mut h);
        menu_path(&mut h, &["Plot", "Y-offset/Waterfall", item]);
        let g = project(&h).graphs().last().unwrap();
        assert_eq!(g.layers[0].waterfall_color, want, "{item}");
        assert_eq!(g.layers[0].plots.len(), 2);
        assert!(matches!(g.layers[0].stack, Stack::Waterfall { .. }));
    }
}

#[test]
fn y_error_plots_a_scatter_with_the_error_bars_of_the_error_column() {
    let mut h = start(vec![data_file("yerr")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let err = h
        .state_mut()
        .doc
        .edit("Add error column", |p| {
            p.add_column(book, 0, Designation::YError, argos_core::ColumnData::numeric(vec![0.5; 4]))
        })
        .unwrap();
    settle(&mut h);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    menu_path(&mut h, &["Plot", "Symbol", "Y Error"]);
    assert_eq!(project(&h).graphs().count(), 2);
    let g = project(&h).graphs().last().unwrap();
    assert_eq!(g.layers[0].plots.len(), 1);
    assert_eq!(g.layers[0].plots[0].y_error, Some(err), "the error column that follows the Y column");
    assert!(g.layers[0].plots[0].kind.has_symbols() && !g.layers[0].plots[0].kind.has_line());
}

#[test]
fn y_error_without_an_error_column_still_plots_but_says_so() {
    let mut h = start(vec![data_file("yerr2")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Plot", "Symbol", "Y Error"]);
    assert_eq!(project(&h).graphs().count(), 2);
    assert!(h.state().status.contains("without error bars"), "{}", h.state().status);
}

#[test]
fn add_error_bars_chooses_one_plot_and_commits_only_on_ok() {
    let mut h = start(vec![data_file("adderr")]);
    let (book, graph) = window_ids(&h);
    let err = h
        .state_mut()
        .doc
        .edit("Add error column", |p| {
            p.add_column(book, 0, Designation::YError, argos_core::ColumnData::numeric(vec![0.5; 4]))
        })
        .unwrap();
    settle(&mut h);
    // The selected C curve starts with the adjacent error column as a suggestion.
    h.state_mut().graphs.get_mut(&graph).unwrap().selected = Some((0, ObjectKind::Plot(1)));
    assert!(project(&h).graph(graph).unwrap().layers[0].plots.iter().all(|p| p.y_error.is_none()));
    let revision = h.state().doc.revision();
    menu_path(&mut h, &["Graph", "Add Error Bars..."]);
    assert!(h.state().error_bars.is_some());
    assert_eq!(h.state().doc.revision(), revision, "opening does not change the project");
    click(&mut h, "OK");
    let plots = &project(&h).graph(graph).unwrap().layers[0].plots;
    assert_eq!(plots[0].y_error, None, "B has no error column");
    assert_eq!(plots[1].y_error, Some(err));
    assert_eq!(h.state().doc.undo_label(), Some("Add error bars"));
    assert!(h.state().error_bars.is_none());
    let revision = h.state().doc.revision();
    // Confirming the same column is a no-op, rather than another undo step.
    menu_path(&mut h, &["Graph", "Add Error Bars..."]);
    click(&mut h, "OK");
    assert_eq!(h.state().doc.revision(), revision);
    menu(&mut h, "Edit", "Undo Add error bars");
    assert!(project(&h).graph(graph).unwrap().layers[0].plots.iter().all(|p| p.y_error.is_none()));
    menu(&mut h, "Edit", "Redo Add error bars");
    assert_eq!(project(&h).graph(graph).unwrap().layers[0].plots[1].y_error, Some(err));
    assert_eq!(h.state().doc.undo_label(), Some("Add error bars"));
}

#[path = "ui_tests/error_bars.rs"]
mod error_bars;

#[path = "ui_tests/clipboard_origin.rs"]
mod clipboard_origin;

#[path = "ui_tests/clipboard_formats.rs"]
mod clipboard_formats;

mod add_layer_dialog;
mod add_plot_to_layer;
mod analysis_lock;
mod axis3d;
mod change_xy;
mod find_replace;
mod find_selection;
mod fit_page;
mod gadget_filters;
mod go_to;
mod go_to_browser;
mod go_to_picker;
mod graph_paste_link;
mod graph_walkthrough;
mod iir_filter;
mod insert_variable;
mod integrate_2d_gadget;
mod label_panels;
mod layer_management;
#[path = "ui_tests/merge_graphs.rs"]
mod merge_graphs;
mod select_columns;
mod show_elements;
mod sparklines;
mod table_walkthrough;

#[path = "ui_tests/merge_folders.rs"]
mod merge_folders;
mod merge_preview;
mod segments;
#[path = "ui_tests/stack_panels.rs"]
mod stack_panels;

#[test]
fn update_legend_keeps_custom_text_and_adds_the_plots_it_lacks() {
    let mut h = start(vec![data_file("updleg")]);
    h.state_mut().doc.apply("Legend text", |p| {
        let g = p.graphs().next().unwrap().id;
        p.graph_mut(g).unwrap().layers[0].legend.text = Some("\\l(1) first\n\\l(9) %(9)".into());
    });
    settle(&mut h);
    menu(&mut h, "Graph", "Legend");
    menu_path(&mut h, &["Update Legend"]);
    // Plot 1 keeps its text, plot 9 does not exist, plot 2 is added.
    assert_eq!(graph(&h).layers[0].legend.text.as_deref(), Some("\\l(1) first\n\\l(2) %(2)"));
    assert_eq!(h.state().doc.undo_label(), Some("Update legend"));
    // From the legend's right-click menu: text that equals the automatic one is not stored.
    h.state_mut().doc.apply("Legend text", |p| {
        let g = p.graphs().next().unwrap().id;
        p.graph_mut(g).unwrap().layers[0].legend.text = Some("\\l(1) %(1)".into());
    });
    settle(&mut h);
    let at = on(&h, 0, ObjectKind::Legend);
    right_click_at(&mut h, at);
    menu_path(&mut h, &["Legend", "Update Legend"]);
    assert_eq!(graph(&h).layers[0].legend.text, None, "the updated text is the automatic one");
}

#[test]
fn window_refresh_recalculates_the_waiting_columns_of_the_workbook() {
    let mut h = start(vec![data_file("refresh")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let (b, c) = {
        let s = project(&h).workbooks().next().unwrap().sheet();
        (s.column_by_name("B").unwrap().id, s.column_by_name("C").unwrap().id)
    };
    h.state_mut()
        .doc
        .edit("Formula", |p| p.set_column_values_with(c, "col(B) * 2", None, argos_core::RecalcMode::Manual))
        .unwrap();
    h.state_mut().doc.apply("Change B", |p| {
        p.column_mut(b).unwrap().set_cell_text(0, "10");
    });
    settle(&mut h);
    let state = |h: &Harness<'static, ArgosApp>| project(h).column(c).unwrap().formula_state;
    assert_eq!(state(&h), argos_core::FormulaState::Pending, "Manual: waits for the user");
    show_window(&mut h, "Book1 - sample.csv");
    assert_eq!(h.state().active, Some(book));
    // F5 is the key of Window > Refresh.
    h.key_press(egui::Key::F5);
    settle(&mut h);
    assert_eq!(state(&h), argos_core::FormulaState::Current);
    assert_eq!(project(&h).numeric(c).unwrap()[0], 20.0);
    assert_eq!(h.state().doc.undo_label(), Some("Refresh"));
    // From the menu, with nothing waiting: no new undo step.
    menu_path(&mut h, &["Window", "Refresh"]);
    assert_eq!(h.state().doc.undo_label(), Some("Refresh"));
    assert!(h.state().status.contains("Refreshed"));
}

#[test]
fn sort_range_moves_the_selected_columns_together_and_sort_columns_sorts_each_alone() {
    let mut h = start(vec![data_file("sortrange")]);
    let (b, c) = select_b_and_c(&mut h);
    // B rises with t and C falls: sorting the range by B descending reverses both together.
    menu_path(&mut h, &["Worksheet", "Sort Range", "Descending"]);
    assert_eq!(project(&h).numeric(b).unwrap(), [8.5, 6.5, 4.5, 2.5]);
    assert_eq!(project(&h).numeric(c).unwrap(), [0.5, 10.5, 20.5, 30.5]);
    assert_eq!(column(&h, "A"), [1.0, 2.0, 3.0, 4.0], "column A is not in the range");
    assert_eq!(h.state().doc.undo_label(), Some("Sort range"));
    // Each column on its own: B ascending again, C stays as it is.
    menu_path(&mut h, &["Worksheet", "Sort Columns", "Each Column Ascending"]);
    assert_eq!(project(&h).numeric(b).unwrap(), [2.5, 4.5, 6.5, 8.5]);
    assert_eq!(project(&h).numeric(c).unwrap(), [0.5, 10.5, 20.5, 30.5]);
    assert_eq!(h.state().doc.undo_label(), Some("Sort columns"));
    menu_path(&mut h, &["Worksheet", "Sort Columns", "Each Column Descending"]);
    assert_eq!(project(&h).numeric(c).unwrap(), [30.5, 20.5, 10.5, 0.5]);
}

#[test]
fn selected_cell_rows_are_preserved_by_simple_and_custom_sort_menus() {
    for custom in [false, true] {
        let mut h = start(vec![data_file(if custom { "partial-nested-sort" } else { "partial-simple-sort" })]);
        show_window(&mut h, "Book1 - sample.csv");
        select_block(&mut h, "4.5", "10.5");
        if custom {
            menu_path(&mut h, &["Worksheet", "Sort Columns", "Custom..."]);
            assert!(h.state().sort.is_some(), "the existing nested-sort window is enabled");
            click(&mut h, "Descending");
            click(&mut h, "OK");
        } else {
            menu_path(&mut h, &["Worksheet", "Sort Range", "Descending"]);
        }
        assert_eq!(column(&h, "B"), [2.5, 6.5, 4.5, 8.5], "only rows 2 and 3, custom={custom}");
        assert_eq!(column(&h, "C"), [30.5, 10.5, 20.5, 0.5], "selected rows move together");
        assert_eq!(column(&h, "A"), [1.0, 2.0, 3.0, 4.0], "unselected column stays");
        menu(&mut h, "Edit", "Undo");
        assert_eq!(column(&h, "B"), [2.5, 4.5, 6.5, 8.5]);
        menu(&mut h, "Edit", "Redo");
        assert_eq!(column(&h, "B"), [2.5, 6.5, 4.5, 8.5]);
    }
}

#[test]
fn sort_columns_preserves_row_pairs_unless_each_column_is_requested() {
    let mut h = start(vec![data_file("sort-column-modes")]);
    show_window(&mut h, "Book1 - sample.csv");
    select_block(&mut h, "4.5", "10.5");
    menu_path(&mut h, &["Worksheet", "Sort Columns", "Ascending"]);
    assert_eq!(column(&h, "B"), [2.5, 4.5, 6.5, 8.5]);
    assert_eq!(column(&h, "C"), [30.5, 20.5, 10.5, 0.5], "row pairs stay together");
    menu_path(&mut h, &["Worksheet", "Sort Columns", "Each Column Ascending"]);
    assert_eq!(column(&h, "B"), [2.5, 4.5, 6.5, 8.5]);
    assert_eq!(column(&h, "C"), [30.5, 10.5, 20.5, 0.5], "each-column mode sorts independently inside the selection");
}

#[test]
fn row_header_selection_can_sort_a_range_and_labels_cannot_sort_data() {
    let mut h = start(vec![data_file("row-selection-sort")]);
    show_window(&mut h, "Book1 - sample.csv");
    let row_x = text_pos(&h, "Long Name").x;
    let a = egui::pos2(row_x, text_pos(&h, "4.5").y);
    let b = egui::pos2(row_x, text_pos(&h, "6.5").y);
    drag(&mut h, a, b);
    assert!(matches!(cells(&h), Sel::Rows { .. }));
    menu_path(&mut h, &["Worksheet", "Sort Range", "Descending"]);
    assert_eq!(column(&h, "A"), [1.0, 3.0, 2.0, 4.0]);
    assert_eq!(column(&h, "B"), [2.5, 6.5, 4.5, 8.5]);
    click(&mut h, "B Units");
    menu_path(&mut h, &["Worksheet", "Sort Range"]);
    assert!(is_disabled(&h, "Ascending"), "metadata selections do not sort data below them");
    close_menus(&mut h);
}

#[test]
fn column_header_custom_sort_uses_the_selected_column_and_undoes() {
    let mut h = start(vec![data_file("column-context-custom-sort")]);
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Sort Column", "Custom..."]);
    assert!(h.state().sort.is_some());
    click(&mut h, "Descending");
    click(&mut h, "OK");
    assert_eq!(column(&h, "B"), [8.5, 6.5, 4.5, 2.5]);
    assert_eq!(column(&h, "C"), [30.5, 20.5, 10.5, 0.5]);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(column(&h, "B"), [2.5, 4.5, 6.5, 8.5]);
}

#[test]
fn set_values_substitute_picker_and_formula_fill_text_cells() {
    let mut h = start(vec![data_file("substitute")]);
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Set Column Values...");
    click(&mut h, "Function");
    menu_entry(&h, "Text").click();
    settle(&mut h);
    click(&mut h, "substitute");
    let formula = r#"substitute(text(col(B)),",",".")$"#;
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(formula.into()));
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().set_values.is_none(), "a valid substitute formula closes the dialog");
    let book = project(&h).workbooks().next().unwrap();
    let col = book.sheet().column_by_name("C").unwrap();
    assert_eq!(col.formula.as_deref(), Some(formula));
    assert!(col.data.is_mixed());
    for (row, expected) in ["2,5", "4,5", "6,5", "8,5"].iter().enumerate() {
        assert_eq!(col.data.text_cell(row), Some(*expected));
    }
}

#[test]
fn column_label_formula_recalculates_after_a_grid_header_edit() {
    let mut h = start(vec![data_file("header_formula")]);
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Set Column Values...");
    h.event(egui::Event::Text(r#"col(B)[L]$+" ["+col(B)[U]$+"]""#.into()));
    settle(&mut h);
    choose_recalc(&mut h, "Manual", "Auto");
    click(&mut h, "OK");
    assert!(h.state().set_values.is_none(), "a valid header formula closes the dialog");
    let result = |h: &Harness<'static, ArgosApp>| {
        project(h).workbooks().next().unwrap().sheet().column_by_name("C").unwrap().cell_text(0)
    };
    assert_eq!(result(&h), "up []");
    click(&mut h, "B Units");
    h.event(egui::Event::Text("mA".into()));
    settle(&mut h);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(result(&h), "up [mA]");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(result(&h), "up []");
    menu(&mut h, "Edit", "Redo");
    assert_eq!(result(&h), "up [mA]");
}

#[test]
fn char_and_code_functions_are_available_in_set_values() {
    let mut h = start(vec![data_file("char_code")]);
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Set Column Values...");
    menu_path(&mut h, &["Function", "Text", "char"]);
    assert!(h.query_all_by_value("char()").next().is_some(), "the picker inserts the character function");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("char(64+col(A))$".into()));
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().set_values.is_none());
    let col = project(&h).workbooks().next().unwrap().sheet().column_by_name("C").unwrap();
    for (row, expected) in ["A", "B", "C", "D"].iter().enumerate() {
        assert_eq!(col.data.text_cell(row), Some(*expected));
    }
    right_click_text(&mut h, "B(Y1)");
    click_containing(&mut h, "Set Column Values...");
    menu_path(&mut h, &["Function", "Text", "code"]);
    assert!(h.query_all_by_value("code()").next().is_some());
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("code(col(C)$)".into()));
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().set_values.is_none());
    assert_eq!(column(&h, "B"), [65.0, 66.0, 67.0, 68.0]);
}

#[test]
fn format_compatibility_function_fills_formatted_text_in_set_values() {
    let mut h = start(vec![data_file("format_function")]);
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Set Column Values...");
    let formula = r#"format(col(B),".2")$"#;
    h.event(egui::Event::Text(formula.into()));
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().set_values.is_none(), "Format is accepted as a typed compatibility function");
    let col = project(&h).workbooks().next().unwrap().sheet().column_by_name("C").unwrap();
    assert_eq!(col.formula.as_deref(), Some(formula));
    for (row, expected) in ["2.50", "4.50", "6.50", "8.50"].iter().enumerate() {
        assert_eq!(col.data.text_cell(row), Some(*expected));
    }
}

#[test]
fn set_values_apply_waits_for_a_change_and_recalculate_defaults_to_manual() {
    let mut h = start(vec![data_file("setvals")]);
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Set Column Values...");
    // Apply is grey until something changes; the drop-down opens on Manual.
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
    assert!(h.state().set_values.is_some());
    h.get_by_value("Manual").click();
    settle(&mut h);
    h.get_all_by_label("Auto").last().unwrap().click();
    settle(&mut h);
    assert!(!h.get_by_label("Apply").accesskit_node().is_disabled());
    h.get_by_value("Auto").click();
    settle(&mut h);
    h.get_all_by_label("Manual").last().unwrap().click();
    settle(&mut h);
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled());

    // Typing a formula enables Apply; Apply keeps the window open and then goes grey again.
    h.state_mut().set_values.as_mut().unwrap().set_formula("col(B)*2");
    settle(&mut h);
    assert!(!h.get_by_label("Apply").accesskit_node().is_disabled());
    click(&mut h, "Apply");
    assert_eq!(column(&h, "C"), [5.0, 9.0, 13.0, 17.0]);
    assert!(h.state().set_values.is_some());
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
    let book = project(&h).workbooks().next().unwrap();
    assert_eq!(book.sheet().column_by_name("C").unwrap().recalc, argos_core::RecalcMode::Manual);
}

#[test]
fn set_values_row_range_limits_the_rows_that_are_filled() {
    let mut h = start(vec![data_file("setrows")]);
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "C(Y1)");
    click_containing(&mut h, "Set Column Values...");
    h.event(egui::Event::Text("100".to_string()));
    settle(&mut h);
    // Both ends are <auto> until typed into: rows 2 to 3 only.
    h.state_mut().set_values.as_mut().unwrap().set_rows("2", "3");
    settle(&mut h);
    click(&mut h, "OK");
    let c = column(&h, "C");
    assert_eq!(c.len(), 4);
    assert_ne!(c[0], 100.0);
    assert_eq!(&c[1..3], [100.0, 100.0]);
    assert!(c[3] != 100.0);
}

// ----- T02: menu labels, keys and context menus as in Origin -----

#[test]
fn ctrl_g_is_go_to_in_a_workbook_and_export_graphs_in_a_graph() {
    let mut h = start(vec![data_file("ctrl-g")]);
    show_window(&mut h, "Book1 - sample.csv");
    ctrl(&mut h, egui::Key::G);
    assert!(h.state().go_to.is_some(), "Go To opened in the workbook");
    assert!(h.state().export.is_none());
    let book = project(&h).workbooks().next().unwrap().id;
    // The dialog's own parsing is tested in dialogs/go_to.rs; here the outcome moves the cursor.
    h.state_mut().go_to = None;
    let sheet = project(&h).workbook(book).unwrap().sheets[0].clone();
    h.state_mut().books.get_mut(&book).unwrap().go_to(&sheet, 1, 2);
    assert_eq!(book_ui(&h).sel, Sel::Cells { anchor: (1, 2), end: (1, 2) });
    show_window(&mut h, "Graph1 - sample");
    ctrl(&mut h, egui::Key::G);
    assert!(h.state().export.is_some(), "Export Graphs opened in the graph");
    assert!(h.state().go_to.is_none());
}

#[test]
fn go_to_window_moves_the_cursor_to_the_typed_cell() {
    let mut h = start(vec![data_file("go-to")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Edit", "Go to..."]);
    assert!(h.state().go_to.is_some());
    h.get_by_label("Go to Row").focus();
    settle(&mut h);
    h.event(egui::Event::Text("3".to_string()));
    settle(&mut h);
    h.get_by_label("Go to Column").focus();
    settle(&mut h);
    h.event(egui::Event::Text("1".to_string()));
    settle(&mut h);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert!(h.state().go_to.is_none(), "Enter closed the window");
    assert_eq!(book_ui(&h).sel, Sel::Cells { anchor: (0, 2), end: (0, 2) });
}

/// Statistics > Power and Sample Size > the proportion and variance tests (T415): the window hides the standard
/// deviation, names the inputs and OK writes a workbook.
#[test]
fn power_of_a_proportion_test_from_the_menu() {
    let mut h = start(vec![data_file("power_prop")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Statistics", "Power and Sample Size", "Two-Proportion Test..."]);
    assert!(has_label(&h, "2nd Group Proportion(s)") && !has_label(&h, "Standard deviation"));
    let books = project(&h).workbooks().count();
    click(&mut h, "OK");
    assert!(h.state().power.is_none(), "OK runs and closes");
    assert_eq!(project(&h).workbooks().count(), books + 1);
    let b = project(&h).workbooks().last().unwrap();
    let p = b.sheets[0].columns[1].numeric().unwrap();
    // 0.6 and 0.5 with 50, 100 and 200 per group: powers rise.
    assert!(p[0] < p[1] && p[1] < p[2] && p[2] < 1.0, "{p:?}");
    menu_path(&mut h, &["Statistics", "Power and Sample Size", "One-Sample Variance Test..."]);
    assert!(has_label(&h, "Null Variance"));
}

#[test]
fn power_and_sample_size_menu_opens_a_dialog_that_makes_a_workbook() {
    let mut h = start(vec![data_file("power")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Statistics", "Power and Sample Size", "Two-Sample t-Test..."]);
    let d = h.state().power.as_ref().expect("the dialog opened");
    assert_eq!(d.kind(), argos_core::analysis::PowerKind::TwoSampleT);
    let spec = d.spec().unwrap();
    // The defaults: means 0 and 1, sd 1, sizes 50 100 200.
    let books = project(&h).workbooks().count();
    let r = h.state_mut().doc.apply("test", |p| p.power_analysis(&spec)).unwrap();
    assert_eq!(project(&h).workbooks().count(), books + 1);
    assert_eq!(r.new_sheet, Some(0));
}

#[test]
fn acceptance_sampling_designs_a_plan_into_a_new_book_with_its_oc_graph() {
    let mut h = start(vec![data_file("acceptance")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Statistics", "Statistical Process Control", "Acceptance Sampling..."]);
    assert!(h.state().acceptance.is_some(), "the window opened");
    click(&mut h, "Lot size (AOQ, ATI)");
    let (books, graphs) = (project(&h).workbooks().count(), project(&h).graphs().count());
    click(&mut h, "OK");
    assert!(h.state().acceptance.is_none(), "OK runs and closes");
    assert_eq!((project(&h).workbooks().count(), project(&h).graphs().count()), (books + 1, graphs + 1));
    let b = project(&h).workbooks().last().unwrap();
    // AQL 1 %, LTPD 5 %, risks 5 % and 10 %: n 132, c 3 (scipy, tools/acceptance-ref.py).
    assert_eq!(b.sheets[0].columns[1].numeric().unwrap()[..2], [132.0, 3.0]);
    assert_eq!(b.sheets[1].columns.len(), 4);
    assert_eq!(h.state().doc.undo_label(), Some("Acceptance sampling"));
}

#[test]
fn plot_categorical_cause_and_effect_draws_the_selected_columns_as_categories() {
    let mut h = start(vec![data_file("fishbone")]);
    show_window(&mut h, "Book1 - sample.csv");
    let graphs = project(&h).graphs().count();
    menu_path(&mut h, &["Plot", "Categorical", "Cause-and-Effect Diagram"]);
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    let g = project(&h).graphs().last().unwrap();
    // No column selected: every column of the sheet (t, up, down) is a category.
    let texts: Vec<&str> = g.layers[0].labels.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(texts[..2], ["Effect", "t"]);
    assert_eq!(g.layers[0].labels.iter().filter(|l| l.font.bold).count(), 4, "the effect and three category names");
    assert_eq!(h.state().doc.undo_label(), Some("Plot columns"));
}

#[test]
fn plot_categorical_sankey_uses_the_sheets_text_columns_and_the_flow() {
    let mut h = start(vec![data_file("sankey")]);
    show_window(&mut h, "Book1 - sample.csv");
    let down = column_id(&h, "C");
    let book = project(&h).locate(down).unwrap().0.id;
    let text = |v: &[&str]| ColumnData::text(v.iter().map(|s| s.to_string()).collect());
    h.state_mut().doc.apply("text", |p| {
        p.add_column(book, 0, argos_core::Designation::Y, text(&["a", "a", "b", "b"])).unwrap();
        p.add_column(book, 0, argos_core::Designation::Y, text(&["b", "c", "c", "d"])).unwrap();
    });
    // Nothing selected: the sheet's numeric Y columns, the last (C) the flow; its text columns the ends.
    let graphs = project(&h).graphs().count();
    menu_path(&mut h, &["Plot", "Categorical", "Sankey Diagram"]);
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    let plot = &project(&h).graphs().last().unwrap().layers[0].plots[0];
    assert_eq!((plot.kind, plot.y), (argos_core::graph::PlotKind::Sankey, down));
    assert!(plot.sankey.source.is_some() && plot.sankey.target.is_some());
    // T379: Plot Details has a Flow tab that writes each node's total after its name, with Undo.
    let id = project(&h).graphs().last().unwrap().id;
    let flow_on = |h: &Harness<'static, ArgosApp>| project(h).graph(id).unwrap().layers[0].plots[0].sankey.flow_values;
    assert!(!flow_on(&h));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::GraphProperties { graph: id, layer: 0, tab: PropsTab::Plots, plot: Some(0) }, &ctx);
    settle(&mut h);
    h.query_all_by_label("Flow").last().expect("the Flow tab").click();
    settle(&mut h);
    click(&mut h, "Values of the nodes");
    click(&mut h, "OK");
    assert!(flow_on(&h), "T379");
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert!(!flow_on(&h));
}

#[test]
fn plot_categorical_alluvial_takes_the_sheets_text_columns_as_stages() {
    let mut h = start(vec![data_file("alluvial")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = project(&h).workbooks().next().unwrap().id;
    let text = |v: &[&str]| ColumnData::text(v.iter().map(|s| s.to_string()).collect());
    h.state_mut().doc.apply("text", |p| {
        p.add_column(book, 0, argos_core::Designation::Y, text(&["a", "a", "b", "b"])).unwrap();
        p.add_column(book, 0, argos_core::Designation::Y, text(&["b", "c", "c", "d"])).unwrap();
    });
    let graphs = project(&h).graphs().count();
    menu_path(&mut h, &["Plot", "Categorical", "Alluvial Diagram"]);
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    let plot = &project(&h).graphs().last().unwrap().layers[0].plots[0];
    assert_eq!((plot.kind, plot.sankey.stages.len()), (argos_core::graph::PlotKind::Sankey, 2));
}

#[test]
fn plot_categorical_network_joins_the_sheets_first_two_text_columns() {
    let mut h = start(vec![data_file("network")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = project(&h).workbooks().next().unwrap().id;
    let text = |v: &[&str]| ColumnData::text(v.iter().map(|s| s.to_string()).collect());
    h.state_mut().doc.apply("text", |p| {
        p.add_column(book, 0, argos_core::Designation::Y, text(&["a", "a", "b", "c"])).unwrap();
        p.add_column(book, 0, argos_core::Designation::Y, text(&["b", "c", "c", "d"])).unwrap();
    });
    let graphs = project(&h).graphs().count();
    menu_path(&mut h, &["Plot", "Categorical", "Network Plot"]);
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    let plot = &project(&h).graphs().last().unwrap().layers[0].plots[0];
    assert_eq!(plot.kind, argos_core::graph::PlotKind::Network);
    assert!(plot.sankey.source.is_some() && plot.sankey.target.is_some());
}

#[test]
fn network_plot_details_has_a_directed_switch_with_undo() {
    // T510: Plot Details has a Network tab whose "Directed (arrows)" switch sets the plot's arrows, in one undo step.
    let mut h = start(vec![data_file("network-directed")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = project(&h).workbooks().next().unwrap().id;
    let text = |v: &[&str]| ColumnData::text(v.iter().map(|s| s.to_string()).collect());
    h.state_mut().doc.apply("text", |p| {
        p.add_column(book, 0, argos_core::Designation::Y, text(&["a", "a", "b", "c"])).unwrap();
        p.add_column(book, 0, argos_core::Designation::Y, text(&["b", "c", "c", "d"])).unwrap();
    });
    menu_path(&mut h, &["Plot", "Categorical", "Network Plot"]);
    let id = project(&h).graphs().last().unwrap().id;
    let directed = |h: &Harness<'static, ArgosApp>| project(h).graph(id).unwrap().layers[0].plots[0].sankey.directed;
    assert!(!directed(&h));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::GraphProperties { graph: id, layer: 0, tab: PropsTab::Plots, plot: Some(0) }, &ctx);
    settle(&mut h);
    h.query_all_by_label("Network").last().expect("the Network tab").click();
    settle(&mut h);
    click(&mut h, "Directed (arrows)");
    click(&mut h, "OK");
    assert!(directed(&h));
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert!(!directed(&h));
}

#[test]
fn plot_categorical_upset_plot_uses_the_selected_columns_or_the_flag_columns() {
    // T403: with nothing selected, the sheet's columns of only 0 and 1 are the sets.
    let mut h = start(vec![data_file("upset")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = project(&h).workbooks().next().unwrap().id;
    let (a, b) = h.state_mut().doc.apply("flags", |p| {
        let a =
            p.add_column(book, 0, argos_core::Designation::Y, ColumnData::numeric(vec![1.0, 0.0, 1.0, 1.0])).unwrap();
        let b =
            p.add_column(book, 0, argos_core::Designation::Y, ColumnData::numeric(vec![0.0, 1.0, 1.0, 0.0])).unwrap();
        (a, b)
    });
    let graphs = project(&h).graphs().count();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::PlotColumns { book, columns: vec![], template: Template::UpSet }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    let plot = &project(&h).graphs().last().unwrap().layers[0].plots[0];
    assert_eq!(plot.kind, argos_core::graph::PlotKind::UpSet);
    assert_eq!(plot.sankey.stages, [a, b]);
    // The menu entry is there.
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Plot", "Categorical", "UpSet Plot"]);
    assert_eq!(project(&h).graphs().count(), graphs + 2);
}

#[test]
fn plot_categorical_chord_diagram_joins_the_sheets_first_two_text_columns() {
    // T402: the same columns as a network plot, drawn as arcs and ribbons.
    let mut h = start(vec![data_file("chord")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = project(&h).workbooks().next().unwrap().id;
    let text = |v: &[&str]| ColumnData::text(v.iter().map(|s| s.to_string()).collect());
    let (s, t) = h.state_mut().doc.apply("text", |p| {
        let s = p.add_column(book, 0, argos_core::Designation::Y, text(&["a", "a", "b", "c"])).unwrap();
        let t = p.add_column(book, 0, argos_core::Designation::Y, text(&["b", "c", "c", "a"])).unwrap();
        (s, t)
    });
    let graphs = project(&h).graphs().count();
    menu_path(&mut h, &["Plot", "Categorical", "Chord Diagram"]);
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    let plot = &project(&h).graphs().last().unwrap().layers[0].plots[0];
    assert_eq!(plot.kind, argos_core::graph::PlotKind::Chord);
    assert_eq!((plot.sankey.source, plot.sankey.target), (Some(s), Some(t)));
    assert!(h.state().status.contains("Chord Diagram"), "{}", h.state().status);
    // T598, T599: Plot Details has a Ring tab that turns the ring's ticks off and the names along the radius, with
    // Undo.
    let id = project(&h).graphs().last().unwrap().id;
    let ticks_off =
        |h: &Harness<'static, ArgosApp>| project(h).graph(id).unwrap().layers[0].plots[0].sankey.chord_no_ticks;
    assert!(!ticks_off(&h));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::GraphProperties { graph: id, layer: 0, tab: PropsTab::Plots, plot: Some(0) }, &ctx);
    settle(&mut h);
    h.query_all_by_label("Ring").last().expect("the Ring tab").click();
    settle(&mut h);
    click(&mut h, "Ticks and values round the ring");
    click(&mut h, "Names along the radius");
    click(&mut h, "Arrow tips at the targets");
    click(&mut h, "OK");
    assert!(project(&h).graph(id).unwrap().layers[0].plots[0].sankey.directed, "T600");
    let radial =
        |h: &Harness<'static, ArgosApp>| project(h).graph(id).unwrap().layers[0].plots[0].sankey.chord_radial_names;
    assert!(ticks_off(&h) && radial(&h));
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert!(!ticks_off(&h) && !radial(&h));
}

#[test]
fn an_upset_plots_details_have_an_intersections_tab_for_order_limit_and_colours() {
    // T507: the Intersections tab sets the order, the number shown (All: 0) and the two colourings, with Undo.
    let mut h = start(vec![data_file("upset")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = project(&h).workbooks().next().unwrap().id;
    let (a, b) = h.state_mut().doc.apply("flags", |p| {
        let a =
            p.add_column(book, 0, argos_core::Designation::Y, ColumnData::numeric(vec![1.0, 0.0, 1.0, 1.0])).unwrap();
        let b =
            p.add_column(book, 0, argos_core::Designation::Y, ColumnData::numeric(vec![0.0, 1.0, 1.0, 0.0])).unwrap();
        (a, b)
    });
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::PlotColumns { book, columns: vec![], template: Template::UpSet }, &ctx);
    settle(&mut h);
    let id = project(&h).graphs().last().unwrap().id;
    let options = |h: &Harness<'static, ArgosApp>| {
        let s = &project(h).graph(id).unwrap().layers[0].plots[0].sankey;
        (s.upset_sort, s.upset_limit, s.upset_by_degree, s.upset_by_set, s.upset_axes)
    };
    let before = options(&h);
    assert_eq!(before, (argos_core::graph::UpSetSort::Size, 0, false, false, true), "new plots have the axes");
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::GraphProperties { graph: id, layer: 0, tab: PropsTab::Plots, plot: Some(0) }, &ctx);
    settle(&mut h);
    h.query_all_by_label("Intersections").last().expect("the Intersections tab").click();
    settle(&mut h);
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("By Size")).click();
    settle(&mut h);
    click(&mut h, "By Number of Sets");
    click(&mut h, "All (up to 40)");
    click(&mut h, "Colour by Number of Sets");
    click(&mut h, "Colour by Set");
    click(&mut h, "Axes for the Bars");
    // T403: the input is chosen here too: the columns list their members instead of marking rows.
    assert!(!project(&h).graph(id).unwrap().layers[0].plots[0].sankey.upset_lists, "0/1 columns are flags");
    click(&mut h, "A list of members per column");
    click(&mut h, "OK");
    assert_eq!(options(&h), (argos_core::graph::UpSetSort::Degree, 10, true, true, false));
    let s = &project(&h).graph(id).unwrap().layers[0].plots[0].sankey;
    assert!(s.upset_lists, "the input is a list per column");
    assert_eq!(s.stages, [a, b], "the set columns are kept");
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert_eq!(options(&h), before);
    assert!(!project(&h).graph(id).unwrap().layers[0].plots[0].sankey.upset_lists, "Undo restores the input");
}

#[test]
fn a_sunburst_of_selected_text_columns_counts_the_rows() {
    let mut h = start(vec![data_file("nested-freq")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = project(&h).workbooks().next().unwrap().id;
    let text = |v: &[&str]| ColumnData::text(v.iter().map(|s| s.to_string()).collect());
    let (a, b) = h.state_mut().doc.apply("text", |p| {
        let a = p.add_column(book, 0, argos_core::Designation::Y, text(&["x", "x", "y", "y"])).unwrap();
        let b = p.add_column(book, 0, argos_core::Designation::Y, text(&["p", "q", "p", "p"])).unwrap();
        (a, b)
    });
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::PlotColumns { book, columns: vec![a, b], template: Template::Sunburst }, &ctx);
    settle(&mut h);
    let plot = &project(&h).graphs().last().unwrap().layers[0].plots[0];
    assert_eq!((plot.kind, plot.y), (argos_core::graph::PlotKind::Sunburst, a));
}

#[test]
fn define_name_on_a_cell_lets_formulas_read_it() {
    let mut h = start(vec![data_file("named-cell")]);
    show_window(&mut h, "Book1 - sample.csv");
    let (b, c) = (column_id(&h, "B"), column_id(&h, "C"));
    let entries = menus::cell_menu_for((b, 1), Default::default());
    assert!(entries.iter().any(|e| matches!(e, menus::Entry::Item(i)
        if i.label == "Define Name..." && i.cmd == Some(menus::Cmd::DefineName { column: b, row: 1 }))));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::DefineName { column: b, row: 1 }, &ctx);
    settle(&mut h);
    assert!(h.state().name_cell.is_some(), "the window opened");
    // A reserved name is refused and the window says why.
    h.state_mut().apply(Action::SetCellName { column: b, row: 1, last: 1, last_column: None, name: "j".into() }, &ctx);
    assert!(h.state().name_cell.as_ref().unwrap().problem.is_some());
    h.state_mut()
        .apply(Action::SetCellName { column: b, row: 1, last: 1, last_column: None, name: "Rate".into() }, &ctx);
    settle(&mut h);
    assert!(h.state().name_cell.is_none(), "OK closes");
    assert_eq!(project(&h).name_of_cell(b, 1), Some("Rate"));
    assert_eq!(h.state().doc.undo_label(), Some("Define Name Rate"));
    // The sample's B is 2.5, 4.5, 6.5, 8.5: Rate is 4.5.
    h.state_mut().doc.edit("formula", |p| p.set_column_values(c, "Rate*2", Some(0..1))).unwrap();
    assert_eq!(project(&h).numeric(c).unwrap()[0], 9.0);
}

#[test]
fn define_name_on_selected_cells_of_a_column_names_the_range() {
    // T400: rows 2 to 4 of B selected, right-click inside, Define Name...: the window covers the three rows.
    let mut h = start(vec![data_file("named-range")]);
    show_window(&mut h, "Book1 - sample.csv");
    let (b, c) = (column_id(&h, "B"), column_id(&h, "C"));
    let book = project(&h).workbooks().next().unwrap().id;
    let sheet = project(&h).workbook(book).unwrap().sheets[0].clone();
    h.state_mut().books.get_mut(&book).unwrap().select_cells(&sheet, (1, 1), (1, 3));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::DefineName { column: b, row: 2 }, &ctx);
    settle(&mut h);
    let d = h.state().name_cell.as_ref().expect("the window opened");
    assert_eq!((d.row, d.last), (1, 3));
    h.get_by_label("Name").focus();
    h.get_by_label("Name").type_text("Upper");
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().name_cell.is_none(), "OK closes");
    assert_eq!(project(&h).name_of_range(b, 1, 3), Some("Upper"));
    assert_eq!(h.state().doc.undo_label(), Some("Define Name Upper"));
    // The sample's B is 2.5, 4.5, 6.5, 8.5: the mean of rows 2 to 4 is 6.5.
    h.state_mut().doc.edit("formula", |p| p.set_column_values(c, "mean(Upper)", Some(0..1))).unwrap();
    assert_eq!(project(&h).numeric(c).unwrap()[0], 6.5);
    // T432: a selection over two columns names the block (A and B, rows 1 to 2).
    let a = column_id(&h, "A");
    h.state_mut().books.get_mut(&book).unwrap().select_cells(&sheet, (0, 0), (1, 1));
    h.state_mut().apply(Action::DefineName { column: b, row: 1 }, &ctx);
    let d = h.state().name_cell.as_ref().unwrap();
    assert_eq!((d.column, d.last_column, d.row, d.last), (a, Some(b), 0, 1));
    let (column, row, last, last_column) = (d.column, d.row, d.last, d.last_column);
    h.state_mut().apply(Action::SetCellName { column, row, last, last_column, name: "Corner".into() }, &ctx);
    assert_eq!(project(&h).name_of_block(a, b, 0, 1), Some("Corner"));
    // The sample's A is 1, 2, 3, 4 and B 2.5, 4.5, ...: the block's total is 1 + 2 + 2.5 + 4.5.
    h.state_mut().doc.edit("formula", |p| p.set_column_values(c, "total(Corner)", Some(0..1))).unwrap();
    assert_eq!(project(&h).numeric(c).unwrap()[0], 10.0);
    // T434: the Name Manager lists both names and deletes one.
    menu_path(&mut h, &["Worksheet", "Name Manager..."]);
    assert!(h.state().name_manager.is_some());
    let sheet_name = sheet.name.clone();
    assert!(has_label(&h, &format!("{sheet_name}!B2:B4")), "the range");
    assert!(has_label(&h, &format!("{sheet_name}!A1:B2")), "the block");
    // The names are listed in the order they were defined: Upper, then Corner.
    h.query_all_by_label("Delete").next().expect("a Delete button per name").click();
    settle(&mut h);
    assert!(project(&h).name_of_range(b, 1, 3).is_none());
    assert_eq!(h.state().doc.undo_label(), Some("Delete Name Upper"));
    click(&mut h, "Close");
    assert!(h.state().name_manager.is_none());
}

#[test]
fn name_manager_edit_renames_a_name_and_changes_what_it_refers_to() {
    // T434: Edit in the Name Manager renames Upper to Top and moves it to B2; one undo step restores both.
    let mut h = start(vec![data_file("name-edit")]);
    show_window(&mut h, "Book1 - sample.csv");
    let (b, c) = (column_id(&h, "B"), column_id(&h, "C"));
    let book = project(&h).workbooks().next().unwrap().id;
    let sheet_name = project(&h).workbook(book).unwrap().sheets[0].name.clone();
    h.state_mut().doc.edit("define", |p| p.define_range("Upper", b, 1, 3)).unwrap();
    h.state_mut().doc.edit("formula", |p| p.set_column_values(c, "mean(Upper)", Some(0..1))).unwrap();
    menu_path(&mut h, &["Worksheet", "Name Manager..."]);
    // The menu bar has an Edit menu too: the manager's buttons come last.
    h.query_all_by_label("Edit").last().expect("an Edit button per name").click();
    settle(&mut h);
    assert!(h.state().name_manager.as_ref().is_some_and(|m| m.editing.is_some()), "Edit opens the fields");
    // The field of the name comes last: the grid's header has the same words.
    h.query_all_by_label("Name").last().unwrap().focus();
    h.key_press(egui::Key::End);
    for _ in 0..5 {
        h.key_press(egui::Key::Backspace);
    }
    h.query_all_by_label("Name").last().unwrap().type_text("Top");
    h.query_all_by_label("Refers To").last().unwrap().focus();
    h.key_press(egui::Key::End);
    for _ in 0..format!("{sheet_name}!B2:B4").len() {
        h.key_press(egui::Key::Backspace);
    }
    h.query_all_by_label("Refers To").last().unwrap().type_text(&format!("{sheet_name}!B2"));
    settle(&mut h);
    click(&mut h, "OK");
    settle(&mut h);
    assert!(h.state().name_manager.as_ref().is_some_and(|m| m.editing.is_none()), "OK closes the edit");
    let top = project(&h).workbook(book).unwrap().named_cell("Top").cloned().expect("renamed");
    assert_eq!((top.column, top.row, top.last), (b, 1, None), "refers to B2 now");
    assert!(project(&h).workbook(book).unwrap().named_cell("Upper").is_none());
    assert_eq!(project(&h).column(c).unwrap().formula.as_deref(), Some("mean(Top)"));
    assert_eq!(h.state().doc.undo_label(), Some("Change Name Top"));
    h.state_mut().doc.undo();
    let upper = project(&h).workbook(book).unwrap().named_cell("Upper").cloned().expect("back");
    assert_eq!((upper.row, upper.last), (1, Some(3)), "one undo restores the range");
    assert_eq!(project(&h).column(c).unwrap().formula.as_deref(), Some("mean(Upper)"));
}

#[test]
fn ctrl_shift_c_copies_with_the_label_rows() {
    let mut h = start(vec![data_file("copy-labels")]);
    show_window(&mut h, "Book1 - sample.csv");
    select_block(&mut h, "2.5", "20.5");
    h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::C);
    settle(&mut h);
    assert!(h.state().copied.starts_with("up\tdown\n"), "{:?}", h.state().copied);
}

#[test]
fn the_file_menu_has_recent_graphs_and_no_reimport_only_in_a_graph() {
    let mut h = start(vec![data_file("file-menus")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["File"]);
    assert!(h.query_by_label_contains("Recent Books").is_some());
    assert!(h.query_by_label_contains("Recent Graphs").is_none());
    assert!(h.query_by_label_contains("Open Sample Projects").is_some());
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    show_window(&mut h, "Graph1 - sample");
    menu_path(&mut h, &["File"]);
    assert!(h.query_by_label_contains("Recent Graphs").is_some());
    assert!(h.query_by_label_contains("Export Graphs...").is_some());
}

#[test]
fn the_import_items_differ_in_what_the_chooser_takes_and_csv_presets_the_comma() {
    use crate::actions::ImportPick;
    let mut h = start(vec![data_file("import-picks")]);
    let file = data_file("import-picks-file");
    let ctx = h.ctx.clone();
    h.state_mut().start_import(Some(vec![file.clone()]), ImportPick::Csv);
    assert_eq!(h.state().import.as_ref().unwrap().delimiter(), argos_io::ascii::Delimiter::Comma);
    h.state_mut().import = None;
    h.state_mut().start_import(Some(vec![file]), ImportPick::Multiple);
    assert_ne!(h.state().import.as_ref().unwrap().delimiter(), argos_io::ascii::Delimiter::Comma);
    let _ = ctx;
}

#[test]
fn the_explorer_keys_f2_delete_and_ctrl_a_work_on_the_highlighted_window() {
    let mut h = start(vec![data_file("explorer-keys")]);
    h.get_by_label("Book1 - sample.csv").click();
    settle(&mut h);
    assert!(h.state().panels.explorer.focus, "a click in the explorer gives it the keys");
    h.key_press(egui::Key::F2);
    settle(&mut h);
    assert!(h.state().rename.is_some(), "F2 renames the window");
    h.state_mut().rename = None;
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    settle(&mut h);
    assert_eq!(h.state().panels.explorer.picked.len(), 2, "Ctrl+A highlights every window");
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    assert_eq!(project(&h).windows.len(), 0, "Delete removed them all");
    h.state_mut().doc.undo();
    h.state_mut().doc.undo();
    assert_eq!(project(&h).windows.len(), 2, "each deletion can be undone");
}

/// T286: Ctrl+click and Shift+click in the explorer's list highlight several windows; Delete
/// removes them all.
#[test]
fn ctrl_and_shift_clicks_in_the_explorer_pick_several_windows() {
    let mut h = start(vec![data_file("explorer-multi")]);
    h.state_mut().doc.apply("Books", |p| {
        p.add_workbook("second");
        p.add_workbook("third");
    });
    settle(&mut h);
    let at = |h: &Harness<'static, ArgosApp>, t: &str| h.get_by_label(t).rect().center();
    // The rows from the top of the list down.
    let mut rows: Vec<String> = project(&h).windows.iter().map(|w| w.title()).collect();
    rows.sort_by(|a, b| at(&h, a).y.total_cmp(&at(&h, b).y));
    let before = rows.len();
    assert!(before >= 3);
    let modified_click = |h: &mut Harness<'static, ArgosApp>, pos: egui::Pos2, m: egui::Modifiers| {
        pause(h);
        h.event(egui::Event::PointerMoved(pos));
        h.step();
        for pressed in [true, false] {
            h.input_mut().modifiers = m;
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: m });
            h.step();
        }
        h.input_mut().modifiers = egui::Modifiers::NONE;
        settle(h);
    };
    h.get_by_label(&rows[0]).click();
    settle(&mut h);
    let third = at(&h, &rows[2]);
    modified_click(&mut h, third, egui::Modifiers::SHIFT);
    assert_eq!(h.state().panels.explorer.picked.len(), 3, "Shift+click: the run of three rows");
    let second = at(&h, &rows[1]);
    modified_click(&mut h, second, egui::Modifiers::COMMAND);
    assert_eq!(h.state().panels.explorer.picked.len(), 2, "Ctrl+click took the middle row out");
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    let left: Vec<String> = project(&h).windows.iter().map(|w| w.title()).collect();
    assert_eq!(left.len(), before - 2, "Delete removed the two highlighted windows");
    assert!(left.contains(&rows[1]) && !left.contains(&rows[0]) && !left.contains(&rows[2]), "{left:?}");
}

/// T288: the explorer's search box narrows the list; Ctrl+A then takes only what is listed.
#[test]
fn the_explorer_search_box_narrows_the_window_list() {
    let mut h = start(vec![data_file("explorer-search")]);
    h.state_mut().doc.apply("Books", |p| {
        p.add_workbook("spectra");
    });
    settle(&mut h);
    let titles: Vec<String> = project(&h).windows.iter().map(|w| w.title()).collect();
    let spectra = titles.iter().find(|t| t.contains("spectra")).unwrap().clone();
    assert!(h.query_by_label("Search windows").is_some(), "the box is shown");
    h.get_by_label("Search windows").click();
    settle(&mut h);
    h.get_by_label("Search windows").type_text("SPEC");
    settle(&mut h);
    assert_eq!(h.state().panels.explorer.search, "SPEC");
    for t in &titles {
        assert_eq!(h.query_by_label(t).is_some(), *t == spectra, "{t} listed only when it matches");
    }
    h.get_by_label(&spectra).click();
    settle(&mut h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    settle(&mut h);
    assert_eq!(h.state().panels.explorer.picked.len(), 1, "Ctrl+A takes the listed windows");
}

#[test]
fn a_folder_can_be_renamed_and_deleted_with_its_windows() {
    let mut h = start(vec![data_file("folders-second")]);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::NewFolder(Vec::new()), &ctx);
    h.state_mut().apply(Action::RenameFolder(vec![0]), &ctx);
    h.state_mut().rename.as_mut().unwrap().long_name = "Samples".to_string();
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(project(&h).root.folders[0].name, "Samples");
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().apply(Action::MoveWindow { window: book, folder: vec![0] }, &ctx);
    h.state_mut().apply(Action::DeleteFolder(vec![0]), &ctx);
    assert!(project(&h).root.folders.is_empty());
    assert!(project(&h).workbook(book).is_none(), "the window in the folder went with it");
    menu(&mut h, "Edit", "Undo Delete folder");
    assert_eq!(project(&h).root.folders.len(), 1);
}

#[test]
fn the_main_title_and_the_status_reference_follow_origins_pattern() {
    use std::path::Path;
    assert_eq!(main_title(None, false, None, None), "Argos - UNTITLED");
    assert_eq!(main_title(Some(Path::new("C:/a/p.opj")), true, None, None), "Argos - C:/a/p.opj *");
    assert_eq!(main_title(Some(Path::new("p.opj")), true, None, Some("Book1".into())), "Argos - p.opj * - [Book1 *]");
    assert_eq!(
        main_title(Some(Path::new("p.opj")), false, Some("/Runs/June/"), Some("Book1".into())),
        "Argos - p.opj - /Runs/June/ - [Book1]"
    );
    let mut h = start(vec![data_file("status-ref")]);
    show_window(&mut h, "Book1 - sample.csv");
    assert_eq!(h.state().active_reference(), "1: [Book1]sample!");
    select_block(&mut h, "2.5", "20.5");
    assert_eq!(h.state().active_reference(), "1: [Book1]sample!B:C[1:2]");
}

#[test]
fn the_layer_icon_menu_describes_plots_as_origin_does_and_has_the_hint_line() {
    let h = start(vec![data_file("layer-menu")]);
    let graph = project(&h).graphs().next().unwrap();
    let plot = graph.layers[0].plots[0].clone();
    let line = crate::graph_view::plot_source_line(project(&h), &plot);
    assert!(line.starts_with("g1 [Book1]sample! "), "{line}");
    assert!(line.contains("(X), ") && line.contains("(Y) [1*:4*]"), "{line}");
    let entries = menus::layer_icon_menu(0, 1, &[line], None);
    let labels: Vec<String> = entries
        .iter()
        .filter_map(|e| if let menus::Entry::Item(i) = e { Some(i.label.clone()) } else { None })
        .collect();
    assert!(labels.iter().any(|l| l == "Double click to open Plot Setup"));
}

#[test]
fn typing_with_a_block_selected_edits_its_active_cell_and_enter_and_tab_move_inside_the_block() {
    let mut h = start(vec![data_file("blocktype")]);
    show_window(&mut h, "Book1 - sample.csv");
    grid_text(&h, "4.5").click();
    settle(&mut h);
    // The block of the columns "up" and "down" over the first two rows.
    let ws = sheet(&h).clone();
    h.state_mut().books.values_mut().next().unwrap().select_cells(&ws, (1, 0), (2, 1));
    settle(&mut h);
    h.event(egui::Event::Text("9".to_string()));
    settle(&mut h);
    let editing = book_ui(&h).editing.clone().expect("typing starts editing");
    assert_eq!((editing.0, editing.1, editing.2.as_str()), (ws.columns[1].id, 0, "9"));
    assert_eq!(book_ui(&h).sel, Sel::Cells { anchor: (1, 0), end: (2, 1) }, "the block stays selected");
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(column(&h, "B"), [9.0, 4.5, 6.5, 8.5]);
    assert_eq!(book_ui(&h).sel, Sel::Cells { anchor: (1, 0), end: (2, 1) });
    assert_eq!(book_ui(&h).active_cell(), Some((1, 1)));
    h.event(egui::Event::Text("8".to_string()));
    settle(&mut h);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(column(&h, "B"), [9.0, 8.0, 6.5, 8.5]);
    // Past the bottom of the block: the top of the next column of the block.
    assert_eq!(book_ui(&h).active_cell(), Some((2, 0)));
    h.event(egui::Event::Text("7".to_string()));
    settle(&mut h);
    h.key_press(egui::Key::Tab);
    settle(&mut h);
    assert_eq!(column(&h, "C")[0], 7.0);
    // Tab moved right inside the block: past the last column, to the start of the next row.
    assert_eq!(book_ui(&h).sel, Sel::Cells { anchor: (1, 0), end: (2, 1) });
    assert_eq!(book_ui(&h).active_cell(), Some((1, 1)));
}

#[test]
fn exchange_axes_swaps_the_columns_and_the_axis_settings_in_one_undo_step() {
    let mut h = start(vec![data_file("axis-exchange")]);
    let (_, g) = window_ids(&h);
    h.state_mut().doc.apply("Test", |p| {
        let l = &mut p.graph_mut(g).unwrap().layers[0];
        l.x_axis.scale = ScaleKind::Log10;
    });
    let before = graph(&h).layers[0].clone();
    let (x, y) = (before.plots[0].x.unwrap(), before.plots[0].y);
    menu(&mut h, "Graph", "Exchange X-Y Axes");
    let l = &graph(&h).layers[0];
    assert_eq!((l.plots[0].x, l.plots[0].y), (Some(y), x));
    assert_eq!(l.y_axis.scale, ScaleKind::Log10, "the axis settings went with their data");
    assert_eq!(l.x_axis.scale, ScaleKind::Linear);
    assert_eq!(h.state().doc.undo_label(), Some("Exchange X-Y axes"));
    menu(&mut h, "Edit", "Undo Exchange X-Y axes");
    assert_eq!(graph(&h).layers[0], before);
}

const OFFSET_MENU: &str = "Offset Grouped Data in Layer";

#[test]
fn offset_grouped_data_menu_sets_the_stack_mode_through_history_and_ticks_the_current_one() {
    let mut h = start(vec![data_file("offset-menu")]);
    assert_eq!(h.state().menu_context().stack, Some(Stack::None), "None is ticked at the start");
    let undo_before = h.state().doc.undo_label().map(str::to_string);
    for (entry, want) in [
        ("Cumulative", Stack::Cumulative),
        ("Constant", Stack::Constant { step: 1.0 }),
        ("Auto", Stack::Auto { gap_percent: 8.0 }),
        ("Individual", Stack::Individual),
        ("None", Stack::None),
    ] {
        menu_path(&mut h, &["Graph", OFFSET_MENU, entry]);
        assert_eq!(graph(&h).layers[0].stack, want, "{entry}");
        assert_eq!(h.state().menu_context().stack, Some(want), "the tick follows {entry}");
    }
    assert_ne!(h.state().doc.undo_label().map(str::to_string), undo_before);
    // One undo step per change.
    menu_path(&mut h, &["Graph", OFFSET_MENU, "Cumulative"]);
    assert_eq!(h.state().doc.undo_label(), Some("Offset grouped data in layer"));
    menu(&mut h, "Edit", "Undo Offset grouped data in layer");
    assert_eq!(graph(&h).layers[0].stack, Stack::None);
    menu(&mut h, "Edit", "Redo Offset grouped data in layer");
    assert_eq!(graph(&h).layers[0].stack, Stack::Cumulative);
}

#[test]
fn choosing_the_current_offset_mode_is_a_no_op_that_keeps_its_settings() {
    let mut h = start(vec![data_file("offset-noop")]);
    h.state_mut().doc.apply("Test", |p| {
        p.graph_mut(window_ids_of(p)).unwrap().layers[0].stack = Stack::Auto { gap_percent: 25.0 };
    });
    let label = h.state().doc.undo_label().map(str::to_string);
    menu_path(&mut h, &["Graph", OFFSET_MENU, "Auto"]);
    assert_eq!(graph(&h).layers[0].stack, Stack::Auto { gap_percent: 25.0 }, "the stored gap is kept");
    assert_eq!(h.state().doc.undo_label().map(str::to_string), label, "no undo step");
}

#[test]
fn cumulative_is_disabled_on_a_layer_without_a_line_scatter_or_symbol_plot() {
    let mut h = start(vec![data_file("offset-cumulative-column")]);
    assert!(h.state().menu_context().can_cumulate, "a line plot cumulates");
    menu_path(&mut h, &["Graph", OFFSET_MENU]);
    assert!(!menu_entry(&h, "Cumulative").accesskit_node().is_disabled());
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    edit_graph(&mut h, |g| g.layers[0].plots.iter_mut().for_each(|p| p.kind = PlotKind::Column));
    assert!(!h.state().menu_context().can_cumulate);
    let undo = h.state().doc.undo_label().map(str::to_string);
    menu_path(&mut h, &["Graph", OFFSET_MENU]);
    assert!(menu_entry(&h, "Cumulative").accesskit_node().is_disabled());
    assert!(!menu_entry(&h, "Constant").accesskit_node().is_disabled(), "the other modes still work");
    menu_entry(&h, "Cumulative").click();
    settle(&mut h);
    assert_eq!(graph(&h).layers[0].stack, Stack::None);
    assert_eq!(h.state().doc.undo_label().map(str::to_string), undo, "no undo step");
    // The same in Plot Details.
    assert!(!argos_core::stack::layer_cumulates(&graph(&h).layers[0]));
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    open_props(&mut h, 0, PropsTab::Plots, None);
    click(&mut h, "Layer 1");
    click(&mut h, "Stack");
    assert!(is_disabled(&h, "Cumulative"));
    assert!(!is_disabled(&h, "Constant"));
}

fn window_ids_of(p: &Project) -> WindowId {
    p.graphs().next().unwrap().id
}

#[test]
fn the_offset_menu_and_plot_details_stay_in_sync() {
    let mut h = start(vec![data_file("offset-sync")]);
    menu_path(&mut h, &["Graph", OFFSET_MENU, "Cumulative"]);
    open_props(&mut h, 0, PropsTab::Plots, None);
    click(&mut h, "Layer 1");
    click(&mut h, "Stack");
    let radio = |h: &Harness<'static, ArgosApp>, label: &str| {
        h.get(By::new().role(egui::accesskit::Role::RadioButton).label(label)).accesskit_node().toggled()
    };
    assert_eq!(radio(&h, "Cumulative"), Some(egui::accesskit::Toggled::True));
    h.get(By::new().role(egui::accesskit::Role::RadioButton).label("Constant")).click();
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(h.state().menu_context().stack, Some(Stack::Constant { step: 1.0 }));
    // And the other way: Plot Details can switch to Cumulative.
    open_props(&mut h, 0, PropsTab::Plots, None);
    click(&mut h, "Layer 1");
    click(&mut h, "Stack");
    h.get(By::new().role(egui::accesskit::Role::RadioButton).label("Cumulative")).click();
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(graph(&h).layers[0].stack, Stack::Cumulative);
}

#[test]
fn the_axis_dialog_lists_the_edges_and_has_working_breaks_and_special_ticks_tabs() {
    let mut h = start(vec![data_file("axis-pages")]);
    open_props(&mut h, 0, PropsTab::XAxis, None);
    // Scale and Breaks name the axes Horizontal and Vertical; the other tabs name the four edges.
    assert!(h.query_by_label("Horizontal").is_some());
    click(&mut h, "Title");
    for edge in ["Bottom", "Top", "Left", "Right"] {
        assert!(h.query_by_label(edge).is_some(), "{edge}");
    }
    click(&mut h, "Breaks");
    assert!(h.query_by_label("Horizontal").is_some() && h.query_by_label("Bottom").is_none());
    h.get_by_label("Enable").click();
    settle(&mut h);
    let axis = &graph(&h).layers[0].x_axis;
    assert_eq!(axis.axis_breaks.len(), 1);
    // The first break is the middle half of the axis and is placed automatically, as in Origin.
    let b = axis.axis_breaks[0];
    assert!(b.auto_position && b.from < b.to);
    // A second break takes the middle half of what the first left, a third likewise.
    for k in [2, 3] {
        h.get(By::new().role(egui::accesskit::Role::ComboBox).value((k - 1).to_string().as_str())).click();
        settle(&mut h);
        h.get(By::new().role(egui::accesskit::Role::Button).label(k.to_string().as_str())).click();
        settle(&mut h);
        let breaks = &graph(&h).layers[0].x_axis.axis_breaks;
        assert_eq!(breaks.len(), k);
        let (prev, new) = (breaks[k - 2], breaks[k - 1]);
        assert!(new.from > prev.to && new.to > new.from, "{breaks:?}");
    }
    // Deleting a row removes that break.
    h.get_all_by_label("Delete").next().expect("a Delete button per row").click();
    settle(&mut h);
    assert_eq!(graph(&h).layers[0].x_axis.axis_breaks.len(), 2);
    click(&mut h, "Special Ticks");
    click(&mut h, "Add Tick");
    assert_eq!(graph(&h).layers[0].x_axis.special_ticks.len(), 1);
}

#[test]
fn insert_and_delete_rows_and_columns_from_the_selection_and_undo() {
    use crate::actions::CellOp;
    let mut h = start(vec![data_file("insdel")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    let sheet = project(&h).workbooks().next().unwrap().sheet().clone();

    // A block of cells in the second column: only that column moves.
    h.state_mut().books.entry(book).or_default().select_cells(&sheet, (1, 1), (1, 2));
    h.state_mut().apply(Action::Cells { book, op: CellOp::Insert }, &ctx);
    settle(&mut h);
    let up = column(&h, "B");
    assert_eq!(up.len(), 6);
    assert!(up[1].is_nan() && up[2].is_nan());
    assert_eq!(column(&h, "A").len(), 4);
    assert_eq!(h.state().doc.undo_label(), Some("Insert rows"));
    h.state_mut().apply(Action::Cells { book, op: CellOp::Delete }, &ctx);
    settle(&mut h);
    assert_eq!(column(&h, "B"), [2.5, 4.5, 6.5, 8.5]);
    h.state_mut().apply(Action::Undo, &ctx);
    assert_eq!(column(&h, "B").len(), 6);

    // Whole columns: Insert adds a column before the selection, Delete removes it.
    h.state_mut().apply(Action::Undo, &ctx);
    assert_eq!(column(&h, "B"), [2.5, 4.5, 6.5, 8.5]);
    h.state_mut().books.entry(book).or_default().clear_selection();
    h.state_mut().books.entry(book).or_default().sel = crate::grid::Sel::Columns;
    let b = project(&h).workbooks().next().unwrap().sheet().columns[1].id;
    h.state_mut().books.entry(book).or_default().selected = vec![b];
    h.state_mut().apply(Action::Cells { book, op: CellOp::Insert }, &ctx);
    settle(&mut h);
    let names: Vec<String> =
        project(&h).workbooks().next().unwrap().sheet().columns.iter().map(|c| c.short_name.clone()).collect();
    assert_eq!(names, ["A", "D", "B", "C"]);
    assert_eq!(h.state().doc.undo_label(), Some("Insert columns"));
    h.state_mut().apply(Action::Cells { book, op: CellOp::Delete }, &ctx);
    settle(&mut h);
    let names: Vec<String> =
        project(&h).workbooks().next().unwrap().sheet().columns.iter().map(|c| c.short_name.clone()).collect();
    assert_eq!(names, ["A", "B", "C"], "the inserted column was the selection");
}

#[test]
fn columns_move_hide_and_unhide_and_each_step_undoes() {
    use argos_core::sheetops::MoveTo;
    let mut h = start(vec![data_file("movehide")]);
    let ctx = h.ctx.clone();
    let ids: Vec<ColumnId> = project(&h).workbooks().next().unwrap().sheet().columns.iter().map(|c| c.id).collect();
    let names = |h: &Harness<'static, ArgosApp>| -> String {
        project(h).workbooks().next().unwrap().sheet().columns.iter().map(|c| c.short_name.clone()).collect()
    };
    assert_eq!(names(&h), "ABC");
    h.state_mut().apply(Action::MoveColumns { columns: vec![ids[2]], to: MoveTo::First }, &ctx);
    assert_eq!(names(&h), "CAB");
    assert_eq!(h.state().doc.undo_label(), Some("Move columns"));
    h.state_mut().apply(Action::MoveColumns { columns: vec![ids[2]], to: MoveTo::Right }, &ctx);
    assert_eq!(names(&h), "ACB");
    h.state_mut().apply(Action::Undo, &ctx);
    h.state_mut().apply(Action::Undo, &ctx);
    assert_eq!(names(&h), "ABC");

    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().apply(Action::HideColumns(vec![ids[1]]), &ctx);
    settle(&mut h);
    assert!(project(&h).column(ids[1]).unwrap().hidden);
    assert!(h.query_by_label_contains("B(").is_none() && h.query_by_label_contains("C(").is_some(), "B has no head");
    h.state_mut().apply(Action::UnhideColumns(book), &ctx);
    settle(&mut h);
    assert!(!project(&h).column(ids[1]).unwrap().hidden);
    assert!(h.query_by_label_contains("B(").is_some());
    h.state_mut().apply(Action::Undo, &ctx);
    assert!(project(&h).column(ids[1]).unwrap().hidden, "undo brings the hiding back");
}

#[test]
fn reverse_order_and_the_custom_sort_windows_work_and_undo() {
    let mut h = start(vec![data_file("customsort")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    let c = project(&h).workbooks().next().unwrap().sheet().column_by_name("C").unwrap().id;
    h.state_mut().apply(Action::ReverseColumns(vec![c]), &ctx);
    assert_eq!(column(&h, "C"), [0.5, 10.5, 20.5, 30.5]);
    assert_eq!(column(&h, "A"), [1.0, 2.0, 3.0, 4.0], "the other columns stay");
    assert_eq!(h.state().doc.undo_label(), Some("Reverse order"));
    h.state_mut().apply(Action::Undo, &ctx);
    assert_eq!(column(&h, "C"), [30.5, 20.5, 10.5, 0.5]);

    // Sort Worksheet > Custom...: the window opens with the first column as the key; OK sorts.
    h.state_mut().apply(Action::SortCustom { book, columns: Vec::new() }, &ctx);
    settle(&mut h);
    assert!(h.state().sort.is_some());
    click(&mut h, "Descending");
    click(&mut h, "OK");
    assert!(h.state().sort.is_none());
    assert_eq!(column(&h, "A"), [4.0, 3.0, 2.0, 1.0]);
    assert_eq!(column(&h, "C"), [0.5, 10.5, 20.5, 30.5], "rows stay together");
    assert_eq!(h.state().doc.undo_label(), Some("Sort (nested)"));

    // Sort Columns by Label (the long names are t, alpha, down).
    let b = project(&h).workbooks().next().unwrap().sheet().column_by_name("B").unwrap().id;
    h.state_mut().doc.apply("Name", |p| p.column_mut(b).unwrap().long_name = "alpha".into());
    h.state_mut().apply(Action::SortByLabel(book), &ctx);
    settle(&mut h);
    click(&mut h, "OK");
    let names: String =
        project(&h).workbooks().next().unwrap().sheet().columns.iter().map(|c| c.short_name.clone()).collect();
    assert_eq!(names, "BCA", "long names alpha, down, t");
}

#[test]
fn a_label_with_latex_math_shows_its_letters_and_scripts() {
    // T485: Origin 2023b renders LaTeX in column labels; the label row shows the math as styled runs
    let mut h = start(vec![data_file("labelmath")]);
    show_window(&mut h, "Book1 - sample.csv");
    let b = project(&h).workbooks().next().unwrap().sheet().column_by_name("up").unwrap().id;
    h.state_mut().doc.apply("Name", |p| {
        let c = p.column_mut(b).unwrap();
        c.long_name = r"Rate $\alpha_1$".into();
        c.units = r"$\mu$m".into();
    });
    settle(&mut h);
    assert!(h.query_by_label("Rate α1").is_some(), "the math drawn as its characters");
    assert!(h.query_by_label("μm").is_some());
    assert!(h.query_by_label(r"Rate $\alpha_1$").is_none(), "not the raw text");
    assert!(crate::grid::has_math(r"$\frac{a}{b}$") && !crate::grid::has_math("Costs $5 and $10"));
}

#[test]
fn masking_cells_marks_them_for_analysis_and_undoes() {
    use crate::actions::CellOp;
    use argos_core::sheetops::MaskOp;
    let mut h = start(vec![data_file("mask")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    let sheet = project(&h).workbooks().next().unwrap().sheet().clone();
    h.state_mut().books.entry(book).or_default().select_cells(&sheet, (2, 1), (2, 2));
    h.state_mut().apply(Action::Cells { book, op: CellOp::Mask(MaskOp::Apply) }, &ctx);
    settle(&mut h);
    let c = project(&h).workbooks().next().unwrap().sheet().column_by_name("C").unwrap().clone();
    assert_eq!(c.mask.iter().copied().collect::<Vec<_>>(), vec![1, 2]);
    let seen = c.numeric_unmasked().unwrap();
    assert!(seen[1].is_nan() && seen[2].is_nan() && seen[0] == 30.5 && seen[3] == 0.5);
    assert_eq!(column(&h, "C"), [30.5, 20.5, 10.5, 0.5], "the values stay in the sheet");
    h.state_mut().apply(Action::Cells { book, op: CellOp::Mask(MaskOp::Swap) }, &ctx);
    assert!(project(&h).workbooks().next().unwrap().sheet().column_by_name("C").unwrap().mask.is_empty());
    h.state_mut().apply(Action::Undo, &ctx);
    assert_eq!(project(&h).workbooks().next().unwrap().sheet().column_by_name("C").unwrap().mask.len(), 2);
}

fn mask_data_file(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("values.csv");
    std::fs::write(
        &path,
        "v
2
4
9
3
5
-7
1
6
8
0
",
    )
    .unwrap();
    path
}

/// Selects the only column of the first workbook and returns the book.
fn select_only_column(h: &mut Harness<'static, ArgosApp>) -> WindowId {
    let book = project(h).workbooks().next().unwrap().id;
    let id = project(h).workbooks().next().unwrap().sheet().columns[0].id;
    h.state_mut().books.entry(book).or_default().selected = vec![id];
    book
}

fn mask_rows(h: &Harness<'static, ArgosApp>) -> Vec<usize> {
    project(h).workbooks().next().unwrap().sheet().columns[0].mask.iter().copied().collect()
}

#[test]
fn hide_masked_points_is_a_project_switch_with_a_show_label() {
    let mut h = start(vec![mask_data_file("maskhide")]);
    select_only_column(&mut h);
    let ctx = h.ctx.clone();
    show_window(&mut h, "Book1 - values.csv");
    menu_path(&mut h, &["Column", "Mask"]);
    assert!(entry_enabled(&h, "Hide Masked Points"));
    close_menus(&mut h);
    h.state_mut().apply(Action::ToggleHideMasked, &ctx);
    settle(&mut h);
    assert!(project(&h).hide_masked);
    assert_eq!(h.state().doc.undo_label(), Some("Hide or show masked points"));
    menu_path(&mut h, &["Column", "Mask"]);
    assert!(entry_enabled(&h, "Show Masked Points"));
    close_menus(&mut h);
    h.state_mut().apply(Action::Undo, &ctx);
    assert!(!project(&h).hide_masked);
}

#[test]
fn mask_change_color_and_disable_masking_are_project_wide_undoable_steps() {
    let mut h = start(vec![mask_data_file("maskmenu")]);
    let book = select_only_column(&mut h);
    let ctx = h.ctx.clone();
    show_window(&mut h, "Book1 - values.csv");
    assert_eq!(project(&h).mask_color, 1);
    h.state_mut().apply(Action::MaskColor, &ctx);
    assert_eq!(project(&h).mask_color, 2);
    assert_eq!(h.state().doc.undo_label(), Some("Change mask color"));
    // The worksheet draws masked text in the project's colour (Origin 2016: green after one Change Color).
    settle(&mut h);
    assert_eq!(crate::grid::mask_color(&ctx), egui::Color32::from_rgb(0, 255, 0));
    h.state_mut().apply(Action::Undo, &ctx);
    assert_eq!(project(&h).mask_color, 1);
    settle(&mut h);
    assert_eq!(crate::grid::mask_color(&ctx), egui::Color32::from_rgb(255, 0, 0));

    let sheet = project(&h).workbooks().next().unwrap().sheet().clone();
    h.state_mut().books.entry(book).or_default().select_cells(&sheet, (0, 0), (0, 1));
    h.state_mut()
        .apply(Action::Cells { book, op: crate::actions::CellOp::Mask(argos_core::sheetops::MaskOp::Apply) }, &ctx);
    let col = |h: &Harness<'static, ArgosApp>| project(h).workbooks().next().unwrap().sheet().columns[0].clone();
    assert_eq!(col(&h).numeric_unmasked().unwrap().iter().filter(|v| v.is_nan()).count(), 2);
    menu_path(&mut h, &["Column", "Mask"]);
    assert!(entry_enabled(&h, "Disable Masking"));
    close_menus(&mut h);
    h.state_mut().apply(Action::ToggleMasking, &ctx);
    settle(&mut h);
    assert!(project(&h).masking_disabled());
    assert_eq!(col(&h).numeric_unmasked().unwrap().iter().filter(|v| v.is_nan()).count(), 0);
    menu_path(&mut h, &["Column", "Mask"]);
    assert!(entry_enabled(&h, "Enable Masking"));
    assert!(not_toolbar(&h, "Disable Masking").is_empty());
    close_menus(&mut h);
    h.state_mut().apply(Action::ToggleMasking, &ctx);
    assert!(!project(&h).masking_disabled());
    assert_eq!(col(&h).numeric_unmasked().unwrap().iter().filter(|v| v.is_nan()).count(), 2);
}

#[test]
fn mask_cells_by_condition_dialog_masks_in_one_undo_step() {
    let mut h = start(vec![mask_data_file("maskcond")]);
    let book = select_only_column(&mut h);
    let ctx = h.ctx.clone();
    let columns = h.state().books[&book].selected.clone();
    // An existing mask on row 0 is replaced while Keep Existing Mask is off.
    h.state_mut().doc.apply("Seed", |p| {
        p.workbook_mut(book).unwrap().sheet_mut().columns[0].mask.insert(0);
    });
    h.state_mut().apply(Action::MaskByConditionDialog { book, columns: columns.clone() }, &ctx);
    settle(&mut h);
    choose_recalc(&mut h, "Outliers by Std. Deviation", ">");
    h.state_mut().mask_condition.as_mut().unwrap().value = 5.0;
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().mask_condition.is_none());
    assert_eq!(mask_rows(&h), vec![2, 7, 8]);
    assert_eq!(h.state().doc.undo_label(), Some("Mask cells by condition"));
    h.state_mut().apply(Action::Undo, &ctx);
    assert_eq!(mask_rows(&h), vec![0]);

    // Outliers by Std. Deviation, multiple 1 (the defaults), keeping nothing.
    h.state_mut().apply(Action::MaskByConditionDialog { book, columns }, &ctx);
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(mask_rows(&h), vec![2, 5, 8]);
}

#[test]
fn the_worksheet_filter_hides_rows_without_deleting_them_and_undoes() {
    let mut h = start(vec![data_file("rowfilter")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::RowFilterDialog { book, column: None }, &ctx);
    settle(&mut h);
    assert!(h.state().row_filter.is_some());
    h.event(egui::Event::Text("col(A) >= 3".to_string()));
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().row_filter.is_none());
    let sheet = project(&h).workbooks().next().unwrap().sheet();
    assert_eq!(sheet.shown_rows(4), Some(vec![2, 3]));
    assert_eq!(column(&h, "A"), [1.0, 2.0, 3.0, 4.0], "nothing was deleted");
    settle(&mut h);
    assert_eq!(h.query_all_by_label("1").count(), 0, "row 1 is not shown");
    assert_eq!(h.query_all_by_label("3").count(), 2, "row 3 is: its number and its value");
    // Disable shows everything again; undo goes back step by step.
    h.state_mut().apply(Action::ToggleRowFilter(book), &ctx);
    assert!(project(&h).workbooks().next().unwrap().sheet().shown_rows(4).is_none());
    h.state_mut().apply(Action::Undo, &ctx);
    h.state_mut().apply(Action::Undo, &ctx);
    assert!(project(&h).workbooks().next().unwrap().sheet().filter.is_none());
}

#[test]
fn worksheet_filter_dialog_updates_the_graph_and_disable_undo_redo_restore_it() {
    let mut h = start(vec![data_file("filtered-graph")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let g = graph(&h).id;
    let svg =
        |h: &Harness<'static, ArgosApp>| argos_plot::render_svg_with(project(h), g, &argos_plot::FixedMetrics).unwrap();
    let original = svg(&h);
    assert!(argos_plot::layout_geometry(project(&h), g).unwrap()[0].y.max >= 30.5);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::RowFilterDialog { book, column: None }, &ctx);
    settle(&mut h);
    h.event(egui::Event::Text("col(A) >= 3".into()));
    settle(&mut h);
    click(&mut h, "OK");
    settle(&mut h);
    assert!(argos_plot::layout_geometry(project(&h), g).unwrap()[0].y.max < 20.0);
    let filtered = svg(&h);
    assert_ne!(filtered, original);
    assert_eq!(column(&h, "A"), [1.0, 2.0, 3.0, 4.0]);
    h.state_mut().apply(Action::ToggleRowFilter(book), &ctx);
    assert_eq!(svg(&h), original);
    h.state_mut().apply(Action::Undo, &ctx);
    assert_eq!(svg(&h), filtered);
    h.state_mut().apply(Action::Undo, &ctx);
    assert_eq!(svg(&h), original);
    h.state_mut().apply(Action::Redo, &ctx);
    assert_eq!(svg(&h), filtered);
}

#[test]
fn filtered_worksheet_keys_and_edit_commits_visit_only_visible_cells() {
    for imported in [false, true] {
        let mut h = cell_regression_table(imported, "filtered-navigation");
        let book = project(&h).workbooks().next().unwrap().id;
        h.state_mut().doc.apply("Filter fixture", |p| {
            let ws = p.workbook_mut(book).unwrap().sheet_mut();
            ws.columns[0].data = ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0]);
            ws.columns[1].data = ColumnData::numeric(vec![10.125, 20.125, 30.125, 40.125]);
            p.set_row_filter(book, 0, "mod(col(A), 2) == 1").unwrap();
        });
        settle(&mut h);
        click_text(&mut h, "10.125");
        h.key_press(egui::Key::ArrowDown);
        settle(&mut h);
        assert_eq!(book_ui(&h).active_cell(), Some((1, 2)), "Down skips the hidden second row");
        h.key_press(egui::Key::ArrowDown);
        settle(&mut h);
        assert_eq!(book_ui(&h).active_cell(), Some((1, 4)), "spare rows remain reachable");
        h.key_press(egui::Key::ArrowUp);
        settle(&mut h);
        assert_eq!(book_ui(&h).active_cell(), Some((1, 2)));
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Home);
        settle(&mut h);
        assert_eq!(book_ui(&h).active_cell(), Some((0, 0)));
        h.key_press(egui::Key::ArrowRight);
        settle(&mut h);
        h.event(egui::Event::Text("11".into()));
        settle(&mut h);
        h.key_press(egui::Key::Enter);
        settle(&mut h);
        assert_eq!(book_ui(&h).active_cell(), Some((1, 2)), "committing the edit skips hidden rows");
        h.event(egui::Event::Text("33".into()));
        settle(&mut h);
        h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Enter);
        settle(&mut h);
        assert_eq!(book_ui(&h).active_cell(), Some((1, 0)));
        assert_eq!(column(&h, "B"), [11.0, 20.125, 33.0, 40.125], "hidden values were not edited");
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::ArrowDown);
        settle(&mut h);
        assert_eq!(book_ui(&h).active_cell(), Some((1, 2)), "jumping to data end stops on visible data");
        h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::ArrowUp);
        settle(&mut h);
        assert_eq!(book_ui(&h).sel, Sel::Cells { anchor: (1, 2), end: (1, 0) });
        h.key_press(egui::Key::Enter);
        settle(&mut h);
        assert_eq!(book_ui(&h).active_cell(), Some((1, 0)), "Enter wraps through the visible block cells");
        h.key_press(egui::Key::Tab);
        settle(&mut h);
        assert_eq!(book_ui(&h).active_cell(), Some((1, 2)), "Tab also skips filtered cells within a block");
    }
}

#[test]
fn transpose_and_reduce_rows_write_a_new_sheet_and_undo() {
    use crate::dialogs::reshape::ReshapeKind;
    let mut h = start(vec![data_file("reshape")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Reshape { book, columns: Vec::new(), kind: ReshapeKind::Transpose }, &ctx);
    settle(&mut h);
    assert!(h.state().reshape.is_some());
    click(&mut h, "OK");
    assert!(h.state().reshape.is_none());
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!(b.sheets.len(), 2);
    assert_eq!(b.active_sheet, 1, "the new sheet is shown");
    // Three columns of four rows give four columns of three rows; the first is the first data row.
    assert_eq!(b.sheets[1].columns.len(), 4);
    assert_eq!(b.sheets[1].columns[0].numeric().unwrap(), [1.0, 2.5, 30.5]);
    assert_eq!(h.state().doc.undo_label(), Some("Transpose"));
    h.state_mut().apply(Action::Undo, &ctx);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1);

    h.state_mut().apply(Action::SelectSheet { book, sheet: 0 }, &ctx);
    h.state_mut().apply(Action::Reshape { book, columns: Vec::new(), kind: ReshapeKind::Reduce }, &ctx);
    settle(&mut h);
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!(b.sheets[1].columns[0].numeric().unwrap(), [1.5, 3.5], "two rows to one, averaged");
}

#[test]
fn set_as_categorical_toggles_and_group_and_subject_are_designations() {
    use argos_core::Designation;
    let mut h = start(vec![data_file("categorical")]);
    let ctx = h.ctx.clone();
    let b = project(&h).workbooks().next().unwrap().sheet().column_by_name("B").unwrap().id;
    h.state_mut().apply(Action::SetCategorical(vec![b]), &ctx);
    assert!(project(&h).column(b).unwrap().categorical);
    assert_eq!(h.state().doc.undo_label(), Some("Set as categorical"));
    h.state_mut().apply(Action::SetCategorical(vec![b]), &ctx);
    assert!(!project(&h).column(b).unwrap().categorical, "a second use takes the mark off");
    h.state_mut().apply(Action::SetDesignation { columns: vec![b], designation: Designation::Group }, &ctx);
    assert_eq!(project(&h).column(b).unwrap().designation, Designation::Group);
    assert_eq!(Designation::Group.tag(), "G");
    assert_eq!(Designation::Subject.tag(), "S");
}

// ----- spreadsheet keys (Excel's, unbound in Origin's worksheet) ---------------------------------

#[test]
fn ctrl_a_selects_the_sheet_and_ctrl_or_shift_space_the_columns_or_rows_of_the_block() {
    let mut h = start(vec![data_file("excel-select")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    key_with(&mut h, egui::Modifiers::COMMAND, egui::Key::A);
    assert_eq!(cells(&h), Sel::All);
    click_text(&mut h, "4.5");
    key_with(&mut h, egui::Modifiers::SHIFT, egui::Key::ArrowRight);
    key_with(&mut h, egui::Modifiers::SHIFT, egui::Key::ArrowDown);
    // Shift+Space also arrives as a typed space; it must not start editing.
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Space);
    h.event(egui::Event::Text(" ".to_string()));
    settle(&mut h);
    assert_eq!(cells(&h), Sel::Rows { anchor: 1, end: 2 });
    assert!(book_ui(&h).editing.is_none());
    click_text(&mut h, "4.5");
    key_with(&mut h, egui::Modifiers::SHIFT, egui::Key::ArrowRight);
    key_with(&mut h, egui::Modifiers::COMMAND, egui::Key::Space);
    assert_eq!(cells(&h), Sel::Columns);
    assert_eq!(book_ui(&h).selected, vec![column_id(&h, "B"), column_id(&h, "C")]);
}

#[test]
fn backspace_empties_the_cell_and_starts_editing_it() {
    let mut h = start(vec![data_file("excel-backspace")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    key(&mut h, egui::Key::Backspace);
    assert_eq!(book_ui(&h).editing.as_ref().map(|e| (e.1, e.2.clone())), Some((1, String::new())));
    key(&mut h, egui::Key::Enter);
    let b = column(&h, "B");
    assert!(b[1].is_nan(), "the cell was emptied: {b:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Edit cell"));
}

#[test]
fn ctrl_enter_stores_the_typed_value_in_every_cell_of_the_block_in_one_undo_step() {
    let mut h = start(vec![data_file("excel-fill")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "2.5");
    key_with(&mut h, egui::Modifiers::SHIFT, egui::Key::ArrowRight);
    key_with(&mut h, egui::Modifiers::SHIFT, egui::Key::ArrowDown);
    h.event(egui::Event::Text("7".to_string()));
    settle(&mut h);
    assert!(book_ui(&h).editing.is_some());
    key_with(&mut h, egui::Modifiers::COMMAND, egui::Key::Enter);
    assert!(book_ui(&h).editing.is_none());
    assert_eq!(column(&h, "B"), [7.0, 7.0, 6.5, 8.5]);
    assert_eq!(column(&h, "C"), [7.0, 7.0, 10.5, 0.5]);
    assert_eq!(cells(&h), Sel::Cells { anchor: (1, 0), end: (2, 1) }, "the block stays selected");
    assert_eq!(h.state().doc.undo_label(), Some("Fill cells"));
    ctrl(&mut h, egui::Key::Z);
    assert_eq!(column(&h, "B"), [2.5, 4.5, 6.5, 8.5]);
    assert_eq!(column(&h, "C"), [30.5, 20.5, 10.5, 0.5]);
}

#[test]
fn ctrl_plus_inserts_and_ctrl_minus_deletes_at_the_selection() {
    let mut h = start(vec![data_file("excel-insert")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    key_with(&mut h, egui::Modifiers::SHIFT, egui::Key::Space);
    key_with(&mut h, egui::Modifiers::COMMAND, egui::Key::Minus);
    assert_eq!(column(&h, "B"), [2.5, 6.5, 8.5], "row 2 was deleted");
    assert_eq!(column(&h, "A"), [1.0, 3.0, 4.0]);
    // Ctrl++ is Ctrl+Shift+= on most keyboards.
    key_with(&mut h, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Equals);
    assert_eq!(sheet(&h).column_by_name("B").unwrap().len(), 4, "a blank row was inserted");
    assert!(column(&h, "B")[1].is_nan());
    key_with(&mut h, egui::Modifiers::COMMAND, egui::Key::Plus);
    assert_eq!(sheet(&h).column_by_name("B").unwrap().len(), 5);
}

#[test]
fn ctrl_page_down_and_up_step_through_the_sheets() {
    let mut h = start(vec![data_file("excel-sheets")]);
    show_window(&mut h, "Book1 - sample.csv");
    let (book, _) = window_ids(&h);
    h.state_mut()
        .doc
        .apply("Test", |p| p.workbook_mut(book).unwrap().sheets.push(argos_core::Worksheet::new("Sheet2")));
    settle(&mut h);
    click_text(&mut h, "4.5");
    let active = |h: &Harness<'static, ArgosApp>| project(h).workbooks().next().unwrap().active_sheet;
    key_with(&mut h, egui::Modifiers::COMMAND, egui::Key::PageDown);
    assert_eq!(active(&h), 1);
    key_with(&mut h, egui::Modifiers::COMMAND, egui::Key::PageDown);
    assert_eq!(active(&h), 1, "stays on the last sheet");
    // The second sheet is empty; the keys still leave it.
    key_with(&mut h, egui::Modifiers::COMMAND, egui::Key::PageUp);
    assert_eq!(active(&h), 0);
    key_with(&mut h, egui::Modifiers::COMMAND, egui::Key::PageUp);
    assert_eq!(active(&h), 0, "stays on the first sheet");
}

#[test]
fn clear_worksheet_empties_every_column_in_one_undo_step() {
    let mut h = start(vec![data_file("clearsheet")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Worksheet", "Clear Worksheet..."]);
    assert!(column(&h, "A").is_empty() && column(&h, "C").is_empty());
    assert_eq!(project(&h).workbooks().next().unwrap().sheet().columns.len(), 3, "the columns stay");
    assert_eq!(h.state().doc.undo_label(), Some("Clear worksheet"));
    menu(&mut h, "Edit", "Undo Clear worksheet");
    assert_eq!(column(&h, "A"), [1.0, 2.0, 3.0, 4.0]);
}

#[test]
fn plot_specialized_polar_makes_a_polar_graph_of_the_selected_columns() {
    use argos_core::graph::RadiusColumn;
    let mut h = start(vec![data_file("polar-menu")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    let c = project(&h).workbooks().next().unwrap().sheet().column_by_name("C").unwrap().id;
    let before = project(&h).graphs().count();
    menu_path(&mut h, &["Plot", "Specialized", "Polar theta(X) r(Y)"]);
    let graphs: Vec<_> = project(&h).graphs().collect();
    assert_eq!(graphs.len(), before + 1);
    let layer = &graphs[before].layers[0];
    assert_eq!(layer.coords.polar().map(|p| p.radius), Some(RadiusColumn::Y));
    assert_eq!(layer.plots.len(), 1);
    assert_eq!(layer.plots[0].y, c);

    // Back in the worksheet, the other item.
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    menu_path(&mut h, &["Plot", "Specialized", "Polar r(X) theta(Y)"]);
    let graphs: Vec<_> = project(&h).graphs().collect();
    assert_eq!(graphs.len(), before + 2);
    assert_eq!(graphs[before + 1].layers[0].coords.polar().map(|p| p.radius), Some(RadiusColumn::X));
}

#[test]
fn the_polar_button_of_the_2d_graphs_bar_makes_a_polar_graph() {
    let mut h = start(vec![data_file("polar-button")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    let before = project(&h).graphs().count();
    bar_button!(h, "2D Graphs", "Polar theta(X) r(Y)").click();
    settle(&mut h);
    let graphs: Vec<_> = project(&h).graphs().collect();
    assert_eq!(graphs.len(), before + 1);
    assert!(graphs[before].layers[0].coords.polar().is_some());
}

#[test]
fn the_import_window_reads_fixed_width_columns_and_has_ok_and_cancel_only() {
    use crate::actions::ImportPick;
    let dir = std::env::temp_dir().join(format!("argos-app-ui-fixed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("aligned.txt");
    let mut text = format!("{:>10}{:>10}\n", "t", "i");
    for k in 1..=5 {
        text.push_str(&format!("{:>10}{:>10}\n", k, k * 3));
    }
    std::fs::write(&file, text).unwrap();
    let mut h = start_auto_hide(vec![]);
    h.state_mut().start_import(Some(vec![file]), ImportPick::Multiple);
    settle(&mut h);
    // Delimiter: Fixed Width, with the default width of 10 characters.
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Detect")).click();
    settle(&mut h);
    click(&mut h, "Fixed Width");
    h.get_by_label("Widths");
    // Origin's impASC window has OK and Cancel, in that order, and no Apply.
    assert!(button_x(&h, "OK") < button_x(&h, "Cancel"));
    assert!(h.query_by_label("Apply").is_none(), "no Apply button");
    click(&mut h, "OK");
    assert!(h.state().import.is_none());
    assert_eq!(project(&h).workbooks().count(), 1);
    let book = project(&h).workbooks().next().unwrap();
    assert_eq!(book.sheet().columns.len(), 2, "the widths cut the lines into two columns");
    assert_eq!(column(&h, "B"), [3.0, 6.0, 9.0, 12.0, 15.0]);
}

#[test]
fn the_import_window_distinguishes_character_sets_and_whole_strings() {
    use crate::actions::ImportPick;
    let dir = std::env::temp_dir().join(format!("argos-app-ui-delimiter-sets-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("delimiters.txt");
    std::fs::write(&file, "t|;i\n1|;2\n2|;3\n3|;4\n4|;5\n").unwrap();
    let mut h = start_auto_hide(vec![]);
    h.state_mut().start_import(Some(vec![file]), ImportPick::Multiple);
    settle(&mut h);
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Detect")).click();
    settle(&mut h);
    click(&mut h, "Other");
    h.get(By::new().role(egui::accesskit::Role::TextInput).value("|")).click();
    settle(&mut h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("|;".into()));
    settle(&mut h);
    click(&mut h, "Treat Consecutive Delimiters as One");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Other")).click();
    settle(&mut h);
    click(&mut h, "Multiple Characters");
    assert!(h.query_by_label("Treat Consecutive Delimiters as One").is_none());
    h.get(By::new().role(egui::accesskit::Role::TextInput).value("|;"));
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Multiple Characters")).click();
    settle(&mut h);
    click(&mut h, "Other");
    // The characters and combine setting survive a round-trip through whole-string mode.
    click(&mut h, "OK");
    assert!(h.state().import.is_none());
    let book = project(&h).workbooks().next().unwrap();
    assert_eq!(book.sheet().columns.len(), 2);
    assert_eq!(book.sheet().columns[1].long_name, "i");
    assert_eq!(column(&h, "B"), [2.0, 3.0, 4.0, 5.0]);
}

#[test]
fn partial_import_controls_select_rows_columns_and_keep_their_headers() {
    use crate::actions::ImportPick;
    let dir = std::env::temp_dir().join(format!("argos-app-ui-partial-import-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("partial.csv");
    std::fs::write(&file, "t,a,b,c\n1,11,21,31\n2,12,22,32\n3,13,23,33\n4,14,24,34\n5,15,25,35\n").unwrap();
    for wizard in [false, true] {
        let mut h = start_auto_hide(vec![]);
        if wizard {
            h.state_mut().import_wizard = Some(ImportWizard::new(vec![file.clone()]));
            settle(&mut h);
            for _ in 0..5 {
                click(&mut h, "Next >>");
            }
        } else {
            h.state_mut().start_import(Some(vec![file.clone()]), ImportPick::Multiple);
            settle(&mut h);
            click(&mut h, "Partial Import");
        }
        for (label, value) in [
            ("First row", "2"),
            ("Last row (0 = end)", "5"),
            ("Skip rows in pattern", "1"),
            ("First column", "2"),
            ("Skip columns in pattern", "1"),
        ] {
            click(&mut h, label);
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.event(egui::Event::Text(value.into()));
            settle(&mut h);
            key(&mut h, egui::Key::Enter);
        }
        click(&mut h, if wizard { "Finish" } else { "OK" });
        assert!(h.state().import.is_none() && h.state().import_wizard.is_none());
        let book = project(&h).workbooks().next().unwrap();
        assert_eq!(book.sheet().columns.len(), 2);
        assert_eq!(book.sheet().columns[0].long_name, "a");
        assert_eq!(book.sheet().columns[1].long_name, "c");
        assert_eq!(column(&h, "A"), [12.0, 14.0]);
        assert_eq!(column(&h, "B"), [32.0, 34.0]);
    }
}

#[test]
fn except_first_partial_import_is_available_in_the_window_and_wizard() {
    use crate::actions::ImportPick;
    let dir = std::env::temp_dir().join(format!("argos-app-ui-except-first-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let files: Vec<_> = ["first.csv", "second.csv"].iter().map(|n| dir.join(n)).collect();
    for file in &files {
        std::fs::write(file, "t,a,b\n1,11,21\n2,12,22\n3,13,23\n4,14,24\n").unwrap();
    }
    for wizard in [false, true] {
        let mut h = start_auto_hide(vec![]);
        if wizard {
            h.state_mut().import_wizard = Some(ImportWizard::new(files.clone()));
            settle(&mut h);
            for _ in 0..5 {
                click(&mut h, "Next >>");
            }
        } else {
            h.state_mut().start_import(Some(files.clone()), ImportPick::Multiple);
            settle(&mut h);
            click(&mut h, "Partial Import");
        }
        click(&mut h, "All files except first");
        for (label, value) in
            [("First row", "2"), ("Skip rows in pattern", "1"), ("First column", "2"), ("Last column (0 = end)", "2")]
        {
            click(&mut h, label);
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.event(egui::Event::Text(value.into()));
            settle(&mut h);
            key(&mut h, egui::Key::Enter);
        }
        click(&mut h, if wizard { "Finish" } else { "OK" });
        assert!(h.state().import.is_none() && h.state().import_wizard.is_none());
        let books: Vec<_> = project(&h).workbooks().collect();
        assert_eq!(books.len(), 2);
        assert_eq!(books[0].sheet().columns.len(), 3);
        assert_eq!(books[0].sheet().row_count(), 4);
        assert_eq!(books[1].sheet().columns.len(), 1);
        assert_eq!(books[1].sheet().columns[0].numeric().unwrap(), [12.0, 14.0]);
    }
}

#[test]
fn the_naming_page_and_the_short_name_line_control_the_names() {
    use crate::actions::ImportPick;
    let mut h = start_auto_hide(vec![]);
    h.state_mut().start_import(Some(vec![data_file("data-import-options")]), ImportPick::Multiple);
    settle(&mut h);
    // The short-name line is part of the Header Lines page, as in Origin.
    click(&mut h, "Header Lines");
    h.get_by_label("Line with the short names");
    click(&mut h, "(Re)Naming Worksheet and Workbook");
    h.get_by_label("Rename Book with (Partial) Filename");
    assert!(h.query_by_label("Apply the new range to plots").is_none(), "Origin has no such option");
    click(&mut h, "Rename Sheet with (Partial) Filename");
    click(&mut h, "OK");
    let book = project(&h).workbooks().next().expect("imported");
    assert_eq!(book.sheet().name, "Sheet1");
    assert_eq!(book.sheet().columns[1].long_name, "up", "the header line still names the columns");
    assert_eq!(column(&h, "B"), [2.5, 4.5, 6.5, 8.5]);
}

#[test]
fn column_properties_offers_month_day_of_week_and_text_and_converts_the_cells() {
    use argos_core::column::Storage;
    use argos_core::format::{NameStyle, NumberFormat};
    let mut h = start(vec![data_file("colprops-kinds")]);
    let b = open_column_props(&mut h, "B");
    let start_kind = project(&h).column(b).unwrap().storage();
    // The Format list names Origin's kinds.
    fn combo<'a>(h: &'a Harness<'static, ArgosApp>, v: &'a str) -> egui_kittest::Node<'a> {
        h.get(By::new().role(egui::accesskit::Role::ComboBox).value(v))
    }
    let kind_name = if start_kind == Storage::Mixed { "Text & Numeric" } else { "Numeric" };
    combo(&h, kind_name).click();
    settle(&mut h);
    for item in ["Numeric", "Text", "Time", "Date", "Month", "Day of Week"] {
        assert!(has_label(&h, item), "{item} missing from the Format list");
    }
    click(&mut h, "Month");
    click(&mut h, "Apply");
    let c = project(&h).column(b).unwrap();
    assert_eq!(c.format, NumberFormat::Month(NameStyle::Short));
    let first = c.numeric().unwrap()[0];
    assert_eq!(c.cell_text(0), NumberFormat::Month(NameStyle::Short).format(first));
    // The display of a month is its name style, listed as samples like Origin's list.
    combo(&h, "Jan").click();
    settle(&mut h);
    click(&mut h, "January");
    click(&mut h, "Apply");
    assert_eq!(project(&h).column(b).unwrap().format, NumberFormat::Month(NameStyle::Full));
    // Text keeps what the cells showed.
    combo(&h, "Month").click();
    settle(&mut h);
    click(&mut h, "Text");
    click(&mut h, "OK");
    let c = project(&h).column(b).unwrap();
    assert_eq!(c.storage(), Storage::Text);
    assert_eq!(c.format, NumberFormat::General);
    assert_eq!(c.text().unwrap()[0], NumberFormat::Month(NameStyle::Full).format(first));
}

#[test]
fn column_properties_cuts_the_short_name_like_origin() {
    let mut h = start(vec![data_file("colprops-longname")]);
    let b = open_column_props(&mut h, "B");
    // A longer name is cut to 18 characters and characters Origin drops are dropped, no message.
    type_into_box(&mut h, 0, "ABCDEFGHIJKLMNOPQRS_T");
    click(&mut h, "OK");
    assert!(h.state().column_props.is_none(), "the window closes");
    assert_eq!(project(&h).column(b).unwrap().short_name, "ABCDEFGHIJKLMNOPQR");
}

#[test]
fn plot_specialized_radar_and_its_toolbar_button_make_a_radar_graph() {
    let mut h = start(vec![data_file("radar-menu")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    let before = project(&h).graphs().count();
    menu_path(&mut h, &["Plot", "Specialized", "Radar"]);
    let graphs: Vec<_> = project(&h).graphs().collect();
    assert_eq!(graphs.len(), before + 1);
    let layer = &graphs[before].layers[0];
    assert!(layer.coords.polar().is_some_and(|p| p.radar));
    assert_eq!(layer.plots.len(), 1);
    assert_eq!(layer.plots[0].kind, argos_core::graph::PlotKind::LineSymbol);

    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    bar_button!(h, "2D Graphs", "Radar").click();
    settle(&mut h);
    let graphs: Vec<_> = project(&h).graphs().collect();
    assert_eq!(graphs.len(), before + 2);
    assert!(graphs[before + 1].layers[0].coords.polar().is_some_and(|p| p.radar));
}

#[test]
fn plot_specialized_ternary_and_its_button_make_a_ternary_graph_of_the_selected_columns() {
    let mut h = start(vec![data_file("ternary-menu")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    let column = |h: &Harness<'static, ArgosApp>, name: &str| {
        project(h).workbooks().next().unwrap().sheet().column_by_name(name).unwrap().id
    };
    let (b, c) = (column(&h, "B"), column(&h, "C"));
    let before = project(&h).graphs().count();
    menu_path(&mut h, &["Plot", "Specialized", "Ternary"]);
    let graphs: Vec<_> = project(&h).graphs().collect();
    assert_eq!(graphs.len(), before + 1);
    let layer = &graphs[before].layers[0];
    assert!(layer.coords.ternary().is_some());
    assert_eq!(layer.plots.len(), 1);
    assert_eq!((layer.plots[0].y, layer.plots[0].size_from), (b, Some(c)), "Y, and the next column as Z");

    // The 2D Graphs button does the same.
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    bar_button!(h, "2D Graphs", "Ternary").click();
    settle(&mut h);
    let graphs: Vec<_> = project(&h).graphs().collect();
    assert_eq!(graphs.len(), before + 2);
    assert!(graphs[before + 1].layers[0].coords.ternary().is_some());
}

// ----- drawn objects: Line, Arrow, Rectangle, Circle tools ------------------------------------------

fn shapes(h: &Harness<'static, ArgosApp>) -> Vec<argos_core::shape::Shape> {
    graph(h).layers[0].shapes.clone()
}

/// A page point at the given fractions of the first layer's frame, on screen.
fn frame_point(h: &Harness<'static, ArgosApp>, fx: f64, fy: f64) -> egui::Pos2 {
    let f = argos_plot::layout_geometry(project(h), graph(h).id).unwrap()[0].frame;
    graph_ui(h).page_point(f.x + f.w * fx, f.y + f.h * fy).unwrap()
}

fn drag_frame(h: &mut Harness<'static, ArgosApp>, a: (f64, f64), b: (f64, f64)) {
    let (from, to) = (frame_point(h, a.0, a.1), frame_point(h, b.0, b.1));
    drag(h, from, to);
}

#[test]
fn a_drag_with_the_rectangle_tool_draws_one_object_and_the_tool_ends() {
    let mut h = start(vec![data_file("drawrect")]);
    bar_button!(h, "Tools", "Rectangle").click();
    settle(&mut h);
    assert!(graph_ui(&h).shape_tool.is_some(), "the tool is on");
    drag_frame(&mut h, (0.2, 0.2), (0.5, 0.4));
    let s = shapes(&h);
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].kind, argos_core::shape::ShapeKind::Rectangle);
    assert!((s[0].x1 - 0.2).abs() < 0.01 && (s[0].y2 - 0.4).abs() < 0.01, "{:?}", s[0]);
    assert!(graph_ui(&h).shape_tool.is_none(), "the tool returns to the Pointer");
    assert_eq!(graph_ui(&h).selected, Some((0, ObjectKind::Shape(0))));
    assert_eq!(h.state().doc.undo_label(), Some("Add drawn object"));
    menu(&mut h, "Edit", "Undo Add drawn object");
    assert!(shapes(&h).is_empty());
}

#[test]
fn a_drawn_arrow_is_moved_and_deleted_with_undo() {
    let mut h = start(vec![data_file("movearrow")]);
    bar_button!(h, "Tools", "Arrow").click();
    settle(&mut h);
    drag_frame(&mut h, (0.2, 0.2), (0.6, 0.2));
    assert_eq!(shapes(&h)[0].kind, argos_core::shape::ShapeKind::Arrow);
    let before = shapes(&h)[0].clone();
    // Pick it in the middle of the line and drag it down.
    let at = frame_point(&h, 0.4, 0.2);
    pause(&mut h);
    drag(&mut h, at, at + egui::vec2(0.0, 50.0));
    let after = shapes(&h)[0].clone();
    assert!(after.y1 > before.y1 && (after.x1 - before.x1).abs() < 1e-9, "{before:?} -> {after:?}");
    assert!((after.y2 - after.y1 - (before.y2 - before.y1)).abs() < 1e-9, "the length is kept");
    assert_eq!(h.state().doc.undo_label(), Some("Move drawn object"));
    menu(&mut h, "Edit", "Undo Move drawn object");
    assert_eq!(shapes(&h)[0], before);
    // Undo clears a shape selection whose layer changed; select the restored arrow again.
    let at = frame_point(&h, 0.4, 0.2);
    click_at(&mut h, at);
    // Delete removes the selected object; Undo brings it back.
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    assert!(shapes(&h).is_empty());
    assert_eq!(h.state().doc.undo_label(), Some("Delete drawn object"));
    menu(&mut h, "Edit", "Undo Delete drawn object");
    assert_eq!(shapes(&h).len(), 1);
}

#[test]
fn double_clicking_a_drawn_object_opens_its_properties() {
    let mut h = start(vec![data_file("shapeprops")]);
    bar_button!(h, "Tools", "Circle").click();
    settle(&mut h);
    drag_frame(&mut h, (0.3, 0.3), (0.7, 0.7));
    assert_eq!(shapes(&h)[0].kind, argos_core::shape::ShapeKind::Ellipse);
    // The top of the ellipse is on its outline.
    let at = frame_point(&h, 0.5, 0.3);
    double_click_at(&mut h, at);
    assert!(h.state().shape_dialog.is_some(), "the properties window opened");
    click(&mut h, "Filled");
    click(&mut h, "OK");
    assert!(shapes(&h)[0].fill.is_some());
    assert_eq!(h.state().doc.undo_label(), Some("Edit drawn object"));
}

/// Presses at the first point, moves through the others and lets go at the last.
fn drag_through(h: &mut Harness<'static, ArgosApp>, points: &[egui::Pos2]) {
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.event(egui::Event::PointerMoved(points[0]));
    h.step();
    h.event(button(points[0], true));
    h.step();
    for p in &points[1..] {
        h.event(egui::Event::PointerMoved(*p));
        h.step();
    }
    h.event(button(*points.last().unwrap(), false));
    h.step();
    settle(h);
}

#[test]
fn the_region_tool_draws_a_lasso_whose_points_can_be_extracted() {
    // T479: y = x for x = 0..10 on axes 0..10; a lasso around the lower left half of the diagonal
    let mut text = String::from("x,y\n");
    for k in 0..=10 {
        text.push_str(&format!("{k},{k}\n"));
    }
    let data = csv_file("lasso", "diag", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Graph1 - diag");
    let gid = graph(&h).id;
    h.state_mut().doc.apply("Axes", |p| {
        let l = &mut p.graph_mut(gid).unwrap().layers[0];
        (l.x_axis.min, l.x_axis.max, l.y_axis.min, l.y_axis.max) = (Some(0.0), Some(10.0), Some(0.0), Some(10.0));
        l.legend.visible = false;
    });
    settle(&mut h);
    bar_button!(h, "Tools", "Region").click();
    settle(&mut h);
    assert_eq!(graph_ui(&h).shape_tool, Some(argos_core::shape::ShapeKind::Region));
    // a triangle from just left of the top left corner, down the left edge, along the bottom to the right
    let mut path = Vec::new();
    for k in 0..=10 {
        path.push(frame_point(&h, -0.02, -0.02 + 1.04 * f64::from(k) / 10.0));
    }
    for k in 1..=10 {
        path.push(frame_point(&h, -0.02 + 1.04 * f64::from(k) / 10.0, 1.02));
    }
    for k in 1..10 {
        let t = f64::from(k) / 10.0;
        path.push(frame_point(&h, 1.02 - 1.04 * t, 1.02 - 1.04 * t));
    }
    drag_through(&mut h, &path);
    let s = shapes(&h);
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].kind, argos_core::shape::ShapeKind::Region);
    assert!(s[0].outline.len() >= 10, "{}", s[0].outline.len());
    assert!(graph_ui(&h).shape_tool.is_none(), "the tool returns to the Pointer");
    assert_eq!(h.state().doc.undo_label(), Some("Add drawn object"));
    let books = project(&h).workbooks().count();
    pause(&mut h);
    let at = on(&h, 0, ObjectKind::Shape(0));
    right_click_at(&mut h, at);
    click(&mut h, "Extract Data in Region");
    assert_eq!(project(&h).workbooks().count(), books + 1);
    let book = project(&h).workbooks().last().unwrap();
    // the points below the diagonal edge; (5, 5) lies on that edge, so either way
    let got = book.sheet().columns[0].numeric().unwrap().to_vec();
    assert!(got.starts_with(&[0.0, 1.0, 2.0, 3.0, 4.0]) && got.iter().all(|v| *v <= 5.0), "{got:?}");
}

/// An arrow (object 0) and a rectangle (object 1), drawn with the tools.
fn draw_arrow_and_rectangle(h: &mut Harness<'static, ArgosApp>) {
    bar_button!(h, "Tools", "Arrow").click();
    settle(h);
    drag_frame(h, (0.2, 0.2), (0.6, 0.2));
    bar_button!(h, "Tools", "Rectangle").click();
    settle(h);
    drag_frame(h, (0.2, 0.5), (0.6, 0.7));
    assert_eq!(shapes(h).len(), 2);
}

#[test]
fn the_drawn_object_window_closes_when_delete_removes_its_object() {
    use argos_core::shape::ShapeKind;
    let mut h = start(vec![data_file("shapestaledel")]);
    draw_arrow_and_rectangle(&mut h);
    let id = graph(&h).id;
    h.state_mut().doc.apply("Fill", |p| {
        p.graph_mut(id).unwrap().layers[0].shapes[1].fill = Some(argos_core::Color::rgba(1, 2, 3, 255));
    });
    let at = frame_point(&h, 0.4, 0.2);
    double_click_at(&mut h, at);
    assert!(h.state().shape_dialog.is_some(), "the arrow's window opened");
    // Delete removes the arrow; the rectangle now has its index, but the window must not edit it.
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    assert_eq!(shapes(&h).len(), 1);
    assert!(h.state().shape_dialog.is_none(), "the window of a deleted object closes");
    let rect = shapes(&h)[0].clone();
    assert_eq!(rect.kind, ShapeKind::Rectangle);
    assert!(rect.fill.is_some(), "the rectangle keeps its fill");
}

#[test]
fn the_drawn_object_window_closes_on_undo_and_redo_of_its_layer() {
    let mut h = start(vec![data_file("shapestaleundo")]);
    draw_arrow_and_rectangle(&mut h);
    // Double-click the rectangle's top edge, then undo its drawing.
    let at = frame_point(&h, 0.4, 0.5);
    double_click_at(&mut h, at);
    assert!(h.state().shape_dialog.is_some(), "the rectangle's window opened");
    menu(&mut h, "Edit", "Undo Add drawn object");
    assert_eq!(shapes(&h).len(), 1);
    assert!(h.state().shape_dialog.is_none(), "undo closed the window");
    // Redo while a window of the arrow is open closes it as well.
    let at = frame_point(&h, 0.4, 0.2);
    double_click_at(&mut h, at);
    assert!(h.state().shape_dialog.is_some(), "the arrow's window opened");
    menu(&mut h, "Edit", "Redo Add drawn object");
    assert_eq!(shapes(&h).len(), 2);
    assert!(h.state().shape_dialog.is_none(), "redo closed the window");
}

#[test]
fn the_drawn_object_window_closes_when_another_kind_takes_its_index() {
    let mut h = start(vec![data_file("shapestalekind")]);
    draw_arrow_and_rectangle(&mut h);
    let at = frame_point(&h, 0.4, 0.2);
    double_click_at(&mut h, at);
    assert!(h.state().shape_dialog.is_some());
    // A change that does not go through the graph or undo handlers (the object list shifts).
    let id = graph(&h).id;
    h.state_mut().doc.apply("Remove", |p| {
        p.graph_mut(id).unwrap().layers[0].shapes.remove(0);
    });
    settle(&mut h);
    assert!(h.state().shape_dialog.is_none(), "the arrow's window closed: a rectangle is at its index");
}

#[test]
fn a_drag_shorter_than_the_minimum_draws_nothing_and_keeps_the_tool_on() {
    let mut h = start(vec![data_file("drawtiny")]);
    bar_button!(h, "Tools", "Line").click();
    settle(&mut h);
    // A press held long enough to be a drag (egui decides by distance or time), moved about 2
    // page points (a page point is about half a screen pixel here): under the 3 point minimum.
    let from = frame_point(&h, 0.3, 0.3);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.event(egui::Event::PointerMoved(from));
    h.step();
    h.event(button(from, true));
    h.step();
    h.run_steps(100);
    h.event(egui::Event::PointerMoved(from + egui::vec2(1.0, 0.0)));
    h.step();
    h.event(button(from + egui::vec2(1.0, 0.0), false));
    h.step();
    settle(&mut h);
    assert!(shapes(&h).is_empty(), "too short to draw");
    assert!(graph_ui(&h).shape_tool.is_some(), "the tool is still on");
    // Escape ends the tool.
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(graph_ui(&h).shape_tool.is_none(), "Escape ends the tool");
    assert!(shapes(&h).is_empty());
}

/// A drag from `from` to `to` with Shift held (the whole gesture).
fn drag_shifted(h: &mut Harness<'static, ArgosApp>, from: egui::Pos2, to: egui::Pos2) {
    let shift = egui::Modifiers::SHIFT;
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: shift,
    };
    for event in [
        egui::Event::PointerMoved(from),
        button(from, true),
        egui::Event::PointerMoved(from.lerp(to, 0.5)),
        egui::Event::PointerMoved(to),
        button(to, false),
    ] {
        h.event_modifiers(event, shift);
        h.step();
    }
    settle(h);
}

#[test]
fn shift_while_drawing_snaps_a_line_and_squares_a_rectangle() {
    use argos_core::shape::ShapeKind;
    let mut h = start(vec![data_file("drawshift")]);
    let f = argos_plot::layout_geometry(project(&h), graph(&h).id).unwrap()[0].frame;
    // A line that is about 10 degrees off horizontal becomes horizontal; the length is kept.
    bar_button!(h, "Tools", "Line").click();
    settle(&mut h);
    let (a, b) = (frame_point(&h, 0.2, 0.3), frame_point(&h, 0.6, 0.3) + egui::vec2(0.0, 12.0));
    drag_shifted(&mut h, a, b);
    let s = shapes(&h);
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].kind, ShapeKind::Line);
    assert!((s[0].y2 - s[0].y1).abs() < 1e-9, "horizontal: {:?}", s[0]);
    assert!(s[0].x2 > s[0].x1 + 0.1);
    // A rectangle dragged wider than tall is a square in page points.
    bar_button!(h, "Tools", "Rectangle").click();
    settle(&mut h);
    let (a, b) = (frame_point(&h, 0.1, 0.5), frame_point(&h, 0.4, 0.6));
    drag_shifted(&mut h, a, b);
    let r = shapes(&h)[1].clone();
    assert_eq!(r.kind, ShapeKind::Rectangle);
    let (w, hgt) = ((r.x2 - r.x1).abs() * f.w, (r.y2 - r.y1).abs() * f.h);
    assert!((w - hgt).abs() < 1e-6, "square: {w} x {hgt}");
}

#[test]
fn data_manipulation_items_and_median_filter_open_and_run() {
    let mut h = start(vec![data_file("manip")]);
    show_window(&mut h, "Book1 - sample.csv");
    // Both columns are straight lines, so the line through the first and last point removes them.
    menu_path(&mut h, &["Analysis", "Data Manipulation", "Subtract Straight Line..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let added: Vec<Vec<f64>> = project(&h)
        .workbooks()
        .flat_map(|b| b.sheet().columns.iter())
        .filter(|c| c.long_name.ends_with("minus line"))
        .map(|c| c.numeric().unwrap().to_vec())
        .collect();
    assert_eq!(added.len(), 2);
    for v in &added {
        assert!(v.iter().all(|x| x.abs() < 1e-9), "{v:?}");
    }
    assert_eq!(h.state().doc.undo_label(), Some("Subtract straight line"));

    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Analysis", "Mathematics", "Median Filter..."]);
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Median filter"));

    // Translate X writes a new sheet.
    show_window(&mut h, "Book1 - sample.csv");
    let sheets_before = project(&h).workbooks().next().unwrap().sheets.len();
    menu_path(&mut h, &["Analysis", "Data Manipulation", "Curve Translate X..."]);
    click(&mut h, "OK");
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), sheets_before + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Translate X"));
}

#[test]
fn reduce_x_and_translate_y_run_from_the_menu_and_the_menu_lists_translate_y_after_x() {
    let mut h = start(vec![data_file("manip2")]);
    show_window(&mut h, "Book1 - sample.csv");
    // Two of the Data Manipulation items open their windows (they are no longer greyed) and Cancel changes nothing.
    let undo_before = h.state().doc.undo_label().map(str::to_string);
    for path in [
        ["Analysis", "Data Manipulation", "Reduce to Evenly Spaced X..."],
        ["Analysis", "Data Manipulation", "Curve Translate Y..."],
    ] {
        menu_path(&mut h, &path);
        assert!(h.state().analysis.is_some(), "{path:?} opens its window");
        click(&mut h, "Cancel");
        assert!(h.state().analysis.is_none());
        assert_eq!(h.state().doc.undo_label().map(str::to_string), undo_before, "Cancel changes nothing");
    }
    let analysis = menus::bar(WindowKind::Workbook).iter().find(|m| m.name() == "Analysis").expect("the Analysis menu");
    let manip = analysis
        .entries
        .iter()
        .find_map(|e| match e {
            menus::Entry::Submenu(s) if menus::plain(&s.label) == "Data Manipulation" => Some(s),
            _ => None,
        })
        .expect("the Data Manipulation submenu");
    let names: Vec<String> = manip
        .entries
        .iter()
        .filter_map(|e| if let menus::Entry::Item(i) = e { Some(menus::plain(&i.label)) } else { None })
        .collect();
    let x = names.iter().position(|n| n == "Curve Translate X...").unwrap_or_else(|| panic!("{names:?}"));
    assert_eq!(names[x + 1], "Curve Translate Y...");

    // Reduce to Evenly Spaced X with Origin's defaults (every 5 points, Y Mean): the 4 points are one
    // short run, placed where a full run of 5 would be (X = 1 + 2 steps).
    open_analysis_on(&mut h, AnalysisKind::ReduceX, &["B"]);
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Reduce to evenly spaced X"));
    let sheets = &project(&h).workbooks().next().unwrap().sheets;
    let cols = &sheets.last().unwrap().columns;
    assert_eq!(cols.len(), 2);
    assert_eq!(cols[0].numeric().unwrap(), [3.0]);
    assert_eq!(cols[1].numeric().unwrap(), [5.5]);

    // The reduced sheet is now the active one. Translate Y with the shift set to 1.5 writes the Y column
    // plus 1.5 beside it, and Undo removes it.
    let reduced = cols[1].numeric().unwrap().to_vec();
    open_analysis_on(&mut h, AnalysisKind::TranslateY, &["B"]);
    h.state_mut().analysis.as_mut().unwrap().set_translate_by(1.5);
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Translate Y"));
    let shifted = project(&h)
        .workbooks()
        .next()
        .unwrap()
        .sheet()
        .columns
        .iter()
        .find(|c| c.long_name == "ReduceEXY1 shifted")
        .map(|c| c.numeric().unwrap().to_vec())
        .expect("the shifted column");
    let expected: Vec<f64> = reduced.iter().map(|v| v + 1.5).collect();
    assert_eq!(shifted, expected);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert!(
        project(&h).workbooks().next().unwrap().sheet().columns.iter().all(|c| c.long_name != "ReduceEXY1 shifted")
    );
}

#[test]
fn reduce_duplicate_x_data_runs_from_the_menu_into_origins_columns() {
    let mut h = start(vec![data_file("reducedup")]);
    show_window(&mut h, "Book1 - sample.csv");
    let sheets_before = project(&h).workbooks().next().unwrap().sheets.len();
    menu_path(&mut h, &["Analysis", "Data Manipulation", "Reduce Duplicate X Data..."]);
    assert!(h.state().analysis.is_some(), "the item opens its window");
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Reduce duplicate X data"));
    // T321: as Origin's reducedup, the two columns go to the end of the input sheet.
    let sheets = &project(&h).workbooks().next().unwrap().sheets;
    assert_eq!(sheets.len(), sheets_before, "no new sheet");
    // The input columns up and down give two pairs after A, B, C.
    let cols = &sheets[0].columns[3..];
    let names: Vec<&str> = cols.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names, ["ReduceDupX1", "ReduceDupY1", "ReduceDupX2", "ReduceDupY2"]);
    // t = 1..4 has no duplicates, so the curve comes back unchanged.
    assert_eq!(cols[0].numeric().unwrap(), [1.0, 2.0, 3.0, 4.0]);
    assert_eq!(cols[1].numeric().unwrap(), [2.5, 4.5, 6.5, 8.5]);
}

#[test]
fn the_preview_of_a_tool_that_writes_a_new_sheet_shows_the_new_curve() {
    let mut h = start(vec![data_file("manip-preview")]);
    // The input is t = 1..4, up = 2.5, 4.5, 6.5, 8.5. Translate X by 10 keeps Y and moves X.
    open_analysis_on(&mut h, AnalysisKind::TranslateX, &["B"]);
    h.state_mut().analysis.as_mut().unwrap().set_translate_by(10.0);
    click(&mut h, "Preview");
    let (rx, ry) = h.state().analysis.as_ref().unwrap().preview_result().expect("a preview");
    assert_eq!(rx, [11.0, 12.0, 13.0, 14.0]);
    assert_eq!(ry, [2.5, 4.5, 6.5, 8.5]);
    click(&mut h, "Cancel");
    // Reduce to Evenly Spaced X (every 5 points, Y Mean): the 4 points of the line y = 2 x + 0.5 are
    // one run, shown at X = 3 with their mean.
    open_analysis_on(&mut h, AnalysisKind::ReduceX, &["B"]);
    click(&mut h, "Preview");
    let (rx, ry) = h.state().analysis.as_ref().unwrap().preview_result().expect("a preview");
    assert_eq!((rx, ry), (vec![3.0], vec![5.5]));
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1, "a preview writes nothing");
}

#[test]
fn a_median_filter_made_with_recalculate_auto_follows_the_edited_input() {
    let mut h = start(vec![data_file("manip-auto")]);
    open_analysis_on(&mut h, AnalysisKind::MedianFilter, &["B"]);
    // Manual is the default; the median filter can follow its input, so Auto is offered.
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Manual")).click();
    settle(&mut h);
    assert!(!is_disabled(&h, "Auto"));
    click(&mut h, "Auto");
    click(&mut h, "OK");
    let b = column_id(&h, "B");
    let out = project(&h)
        .workbooks()
        .next()
        .unwrap()
        .sheet()
        .columns
        .iter()
        .find(|c| c.long_name == "Median filtered up")
        .expect("the filtered column")
        .id;
    // The window of 5 shrinks at the ends to as many points as fit on both sides, and a straight line
    // is its own median.
    assert_eq!(project(&h).numeric(out).unwrap(), [2.5, 4.5, 6.5, 8.5]);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::SetCell { column: b, row: 0, text: "100".into() }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).numeric(out).unwrap(), [100.0, 6.5, 6.5, 8.5], "the same column was updated");
    assert_eq!(project(&h).column(out).unwrap().analysis.unwrap().state, argos_core::FormulaState::Current);
}

#[test]
fn the_interpolation_items_open_the_interpolate_window_with_their_method() {
    use argos_core::analysis::InterpMethod;
    let mut h = start(vec![data_file("interpitems")]);
    show_window(&mut h, "Book1 - sample.csv");
    for (label, method) in [
        ("Linear Interpolation...", InterpMethod::Linear),
        ("Spline Interpolation...", InterpMethod::CubicSpline),
        ("B-Spline Interpolation...", InterpMethod::BSpline),
    ] {
        menu_path(&mut h, &["Analysis", "Mathematics", label]);
        let d = h.state().analysis.as_ref().unwrap_or_else(|| panic!("{label} opens a window"));
        assert_eq!(d.interp_method(), method, "{label}");
        h.state_mut().analysis = None;
        settle(&mut h);
    }
}

#[test]
fn view_status_bar_hides_and_shows_the_status_bar() {
    let mut h = start(vec![data_file("statusbar")]);
    assert!(h.query_by_label("AU : ON").is_some(), "the status bar is shown at first");
    menu(&mut h, "View", "Status Bar");
    assert!(h.query_by_label("AU : ON").is_none(), "hidden");
    menu(&mut h, "View", "Status Bar");
    assert!(h.query_by_label("AU : ON").is_some(), "shown again");
}

#[test]
fn find_in_sheets_moves_the_cursor_to_the_cell_with_the_text() {
    let mut h = start(vec![data_file("findsheet")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu(&mut h, "Edit", "Find in Sheets...");
    assert!(h.state().find.is_some(), "the window opens");
    click(&mut h, "String");
    h.state_mut().find.as_mut().unwrap().set_text("4.5");
    settle(&mut h);
    click(&mut h, "Find Next");
    assert_eq!(book_ui(&h).active_cell(), Some((1, 1)), "column B, row 2");
    // No cell of B after B2 holds "0.5" (6.5, 8.5); the search goes on from the cursor, column by
    // column, to C1 (30.5).
    h.state_mut().find.as_mut().unwrap().set_text("0.5");
    settle(&mut h);
    click(&mut h, "Find Next");
    assert_eq!(book_ui(&h).active_cell(), Some((2, 0)), "column C, row 1 (30.5)");
    click(&mut h, "Close");
    assert!(h.state().find.is_none());
}

#[test]
fn replace_changes_the_cell_at_the_cursor_and_replace_all_every_cell_in_one_step() {
    let mut h = start(vec![data_file("replacesheet")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu(&mut h, "Edit", "Replace...");
    click(&mut h, "String");
    {
        let d = h.state_mut().find.as_mut().expect("the Replace window opens");
        d.set_text("4.5");
        d.set_replacement("4.75");
    }
    settle(&mut h);
    click(&mut h, "Find Next");
    // "Replace" is also the window's title: click the button.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Replace").click();
    settle(&mut h);
    assert_eq!(column(&h, "B"), [2.5, 4.75, 6.5, 8.5]);
    assert_eq!(h.state().doc.undo_label(), Some("Replace"));
    {
        let d = h.state_mut().find.as_mut().unwrap();
        d.set_text(".5");
        d.set_replacement(".25");
    }
    settle(&mut h);
    click(&mut h, "Replace All");
    assert_eq!(column(&h, "B"), [2.25, 4.75, 6.25, 8.25]);
    assert_eq!(column(&h, "C"), [30.25, 20.25, 10.25, 0.25]);
    assert_eq!(h.state().doc.undo_label(), Some("Replace all"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    assert_eq!(column(&h, "C"), [30.5, 20.5, 10.5, 0.5], "one undo step");
}

#[test]
fn file_close_hides_the_active_window_and_keeps_its_data() {
    let mut h = start(vec![data_file("fileclose")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = project(&h).workbooks().next().unwrap().id;
    assert!(h.state().workspace.is_shown(book));
    menu(&mut h, "File", "Close");
    assert!(!h.state().workspace.is_shown(book), "the window is closed");
    assert!(project(&h).workbook(book).is_some(), "its data stays in the project");
}

#[test]
fn window_duplicate_copies_the_workbook_with_its_own_columns() {
    let mut h = start(vec![data_file("dupwindow")]);
    show_window(&mut h, "Book1 - sample.csv");
    let before = project(&h).workbooks().count();
    menu(&mut h, "Window", "Duplicate");
    let books: Vec<_> = project(&h).workbooks().collect();
    assert_eq!(books.len(), before + 1, "a new workbook");
    let (a, b) = (&books[0].sheets[0], &books[books.len() - 1].sheets[0]);
    assert_eq!(a.columns.len(), b.columns.len());
    assert_ne!(a.columns[0].id, b.columns[0].id, "its own columns");
    assert_eq!(project(&h).numeric(b.columns[1].id).unwrap(), project(&h).numeric(a.columns[1].id).unwrap());
    assert!(h.state().workspace.is_shown(books[books.len() - 1].id), "the copy is shown");
    assert_eq!(h.state().doc.undo_label(), Some("Duplicate window"));
}

#[test]
fn file_append_brings_another_projects_windows_in_one_undo_step() {
    let mut h = start(vec![data_file("appendproj")]);
    let dir = std::env::temp_dir().join(format!("argos-app-ui-append-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let other = dir.join("other.argos");
    argos_io::save::save_project(project(&h), &other).unwrap();
    let before = project(&h).windows.len();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::AppendProject(Some(other)), &ctx);
    settle(&mut h);
    assert_eq!(project(&h).windows.len(), before * 2, "every window comes over");
    assert_eq!(project(&h).root.folders.last().unwrap().name, "other");
    assert_eq!(h.state().doc.undo_label(), Some("Append project"));
    // The File menu item is live (a greyed item would not be clickable).
    menu_path(&mut h, &["File"]);
    assert!(!h.get_by_label("Append...").accesskit_node().is_disabled());
}

#[test]
fn interpolate_y_from_x_takes_the_x_values_of_a_column() {
    let mut h = start(vec![data_file("interpfromx")]);
    show_window(&mut h, "Book1 - sample.csv");
    // B is the curve; C's values (30.5 ... 0.5) are the X values to interpolate at.
    let b = project(&h).workbooks().next().unwrap().sheet().column_by_name("B").unwrap().id;
    let ctx = h.ctx.clone();
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().apply(Action::InterpolateFromColumn { book, columns: vec![b] }, &ctx);
    settle(&mut h);
    assert!(h.state().analysis.is_some(), "the Interpolate window opens");
    click(&mut h, "OK");
    let book = project(&h).workbooks().next().unwrap();
    // B against A: 2.5 4.5 6.5 8.5 at 1 2 3 4, so y = 2x + 0.5, extrapolated outside 1..4; the result
    // is a Y column at the end of the sheet, as Origin's interp1 writes it (T302).
    let result = book.sheets[0].columns.last().unwrap();
    assert_eq!(result.long_name, "Interpolated Y1");
    assert_eq!(result.numeric().unwrap(), [61.5, 41.5, 21.5, 1.5]);
}

/// A drag over cells selects the block however the pointer events fall into frames: one jump to the
/// end cell, the jump and the release in one frame, or the press and the jump in one frame (the
/// owner's walkthrough saw only the last cell selected by an automated drag; not reproduced here).
#[test]
fn a_drag_over_cells_selects_the_block_whatever_the_event_timing() {
    let mut h = start(vec![data_file("tmp-drag")]);
    show_window(&mut h, "Book1 - sample.csv");
    let (from, to) = (text_pos(&h, "2.5"), text_pos(&h, "10.5"));
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    // A: press, one jump to the end, release (a frame between each).
    h.event(egui::Event::PointerMoved(from));
    h.step();
    h.event(button(from, true));
    h.step();
    h.event(egui::Event::PointerMoved(to));
    h.step();
    h.event(button(to, false));
    h.step();
    settle(&mut h);
    assert_eq!(book_ui(&h).sel, Sel::Cells { anchor: (1, 0), end: (2, 2) }, "A");
    // B: press, jump and release in one frame.
    pause(&mut h);
    h.event(egui::Event::PointerMoved(from));
    h.step();
    h.event(button(from, true));
    h.step();
    h.event(egui::Event::PointerMoved(to));
    h.event(button(to, false));
    h.step();
    settle(&mut h);
    assert_eq!(book_ui(&h).sel, Sel::Cells { anchor: (1, 0), end: (2, 2) }, "B");
    // C: move, press and jump in one frame.
    pause(&mut h);
    h.event(egui::Event::PointerMoved(from));
    h.event(button(from, true));
    h.event(egui::Event::PointerMoved(to));
    h.step();
    h.event(button(to, false));
    h.step();
    settle(&mut h);
    assert_eq!(book_ui(&h).sel, Sel::Cells { anchor: (1, 0), end: (2, 2) }, "C");
}

// ----- Plot Details: the look settings ported from the `plot-details` branch (brief T13) ----------

fn edit_graph(h: &mut Harness<'static, ArgosApp>, edit: impl FnOnce(&mut argos_core::Graph) + 'static) {
    let (_, id) = window_ids(h);
    h.state_mut().doc.apply("Test edit", move |p| edit(p.graph_mut(id).unwrap()));
    settle(h);
}

/// Types `text` into the n-th number box of the dialog (a click enters its text edit).
fn type_into_number(h: &mut Harness<'static, ArgosApp>, nth: usize, text: &str) {
    let node = h.query_all_by_role(egui::accesskit::Role::SpinButton).nth(nth).expect("a number box");
    node.click();
    settle(h);
    key_with(h, egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.to_string()));
    settle(h);
    key(h, egui::Key::Enter);
}

/// T305: Add New Columns asks how many columns to add; the toolbar button adds one at once.
#[test]
fn add_new_columns_asks_how_many_and_the_toolbar_adds_one() {
    let mut h = start(vec![data_file("add-columns")]);
    show_window(&mut h, "Book1 - sample.csv");
    let columns = |h: &Harness<'static, ArgosApp>| project(h).workbooks().next().unwrap().sheet().columns.len();
    let before = columns(&h);
    menu_path(&mut h, &["Column", "Add New Columns..."]);
    assert!(h.query_by_label("Number of columns to add").is_some());
    h.state_mut().add_columns.as_mut().unwrap().1 = 3;
    click(&mut h, "OK");
    assert_eq!(columns(&h), before + 3, "three Y columns at the end");
    assert!(h.state().add_columns.is_none(), "the window closes");
    assert_eq!(h.state().doc.undo_label(), Some("Add columns"), "one undo step");
    let sheet = project(&h).workbooks().next().unwrap().sheet().clone();
    assert!(sheet.columns[before..].iter().all(|c| c.designation == argos_core::Designation::Y));
    bar_button!(h, "Standard", "Add New Columns").click();
    settle(&mut h);
    assert_eq!(columns(&h), before + 4, "the toolbar button adds one without asking");
    assert!(h.state().add_columns.is_none());
}

#[test]
fn deleting_a_column_resets_the_data_labels_and_x_error_that_name_it() {
    use argos_core::graph::LabelForm;
    let mut p = Project::new();
    let book = p.add_workbook("w");
    let names = p.add_column(book, 0, Designation::X, ColumnData::text(vec!["a".into(), "b".into()])).unwrap();
    let y1 = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
    let ex = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.1, 0.1])).unwrap();
    let g = p.plot_columns(Template::Line, &[y1]).unwrap();
    {
        let plot = &mut p.graph_mut(g).unwrap().layers[0].plots[0];
        plot.decor.labels.enable = true;
        plot.decor.labels.form = LabelForm::Column { column: names };
        plot.x_error = Some(ex);
        plot.y_base = Some(ex);
    }
    delete_columns(&mut p, &[names, ex]);
    let graph = p.graph(g).unwrap();
    let plot = &graph.layers[0].plots[0];
    assert_eq!(plot.decor.labels.form, LabelForm::Y);
    assert!(plot.decor.labels.enable, "the labels stay on");
    assert_eq!((plot.x_error, plot.y_base), (None, None));
    assert!(!graph.referenced_columns().contains(&names));
}

#[test]
fn the_pattern_tab_of_columns_and_areas_sets_pattern_and_gradient_and_a_line_has_none() {
    use argos_core::graph::FillPattern;
    let mut h = start(vec![data_file("pd-pattern")]);
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    assert!(!has_label(&h, "Pattern"), "a line plot has no Pattern tab");
    click(&mut h, "Cancel");
    edit_graph(&mut h, |g| g.layers[0].plots[0].kind = PlotKind::Column);
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    h.query_all_by_label("Pattern").next().expect("the Pattern tab").click();
    settle(&mut h);
    h.get_by_value("None").click();
    settle(&mut h);
    click(&mut h, "Cross");
    assert_eq!(graph(&h).layers[0].plots[0].decor.fill.pattern, FillPattern::Cross);
    click(&mut h, "Fill with a gradient");
    assert!(graph(&h).layers[0].plots[0].decor.fill.gradient.is_some());
    click(&mut h, "OK");
    // The figure draws the hatch and the bands.
    let (_, id) = window_ids(&h);
    let scene = argos_plot::graph_scene(project(&h), id).unwrap();
    assert!(scene.layers[0].plots.len() > 8, "bands and hatch lines: {}", scene.layers[0].plots.len());
    // An area plot has the tab too.
    edit_graph(&mut h, |g| g.layers[0].plots[0].kind = PlotKind::Area);
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    assert!(has_label(&h, "Pattern"));
    assert!(!has_label(&h, "Spacing"), "areas have no bar spacing");
}

#[test]
fn the_fill_under_the_curve_has_pattern_and_transparency_controls_on_the_line_tab() {
    let mut h = start(vec![data_file("pd-fill")]);
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    click(&mut h, "Line");
    assert!(!has_label(&h, "Pattern Color"), "no fill, no fill controls");
    click(&mut h, "Fill Area Under Curve");
    assert!(has_label(&h, "Pattern Color") && has_label(&h, "Gradient Fill"));
    click(&mut h, "Fill with a gradient");
    assert!(graph(&h).layers[0].plots[0].decor.fill.gradient.is_some());
}

#[test]
fn the_spacing_tab_sets_the_bar_width_in_percent() {
    let mut h = start(vec![data_file("pd-spacing")]);
    edit_graph(&mut h, |g| {
        for p in &mut g.layers[0].plots {
            p.kind = PlotKind::Column;
        }
    });
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    click(&mut h, "Spacing");
    assert_eq!(graph(&h).layers[0].bars.width_pct, None);
    click(&mut h, "Set");
    assert_eq!(graph(&h).layers[0].bars.width_pct, Some(80.0), "starts at the width the gap gives");
    click(&mut h, "OK");
    let (_, id) = window_ids(&h);
    // The bars are narrower than the default width of 80 % once the width is 40 %.
    let widest = |h: &Harness<'static, ArgosApp>| {
        let scene = argos_plot::graph_scene(project(h), id).unwrap();
        scene.layers[0]
            .plots
            .iter()
            .filter_map(|i| match i {
                argos_plot::scene::Item::Rect { rect, .. } => Some(rect.w),
                _ => None,
            })
            .fold(0.0, f64::max)
    };
    let at_80 = widest(&h);
    edit_graph(&mut h, |g| g.layers[0].bars.width_pct = Some(40.0));
    assert!(widest(&h) < at_80 * 0.6, "{} vs {at_80}", widest(&h));
}

#[test]
fn the_label_tab_reads_a_column_and_sets_decimals_rows_and_offsets() {
    use argos_core::graph::LabelForm;
    let mut h = start(vec![data_file("pd-label")]);
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    click(&mut h, "Label");
    click(&mut h, "Enable");
    for label in ["Horizontal Offset", "Vertical Offset", "Decimal Places", "Show at Specified Rows Only"] {
        assert!(has_label(&h, label), "{label}");
    }
    h.get_by_value("Y").click();
    settle(&mut h);
    h.query_all_by_label_contains("Column Book1").next().expect("the columns are in the form list").click();
    settle(&mut h);
    assert!(matches!(graph(&h).layers[0].plots[0].decor.labels.form, LabelForm::Column { .. }));
    click(&mut h, "Set");
    assert_eq!(graph(&h).layers[0].plots[0].decor.labels.decimals, Some(2));
}

#[test]
fn the_group_tab_has_subgrouping_and_use_this_style_copies_the_look_settings() {
    use argos_core::graph::{FillPattern, Subgrouping};
    let mut h = start(vec![data_file("pd-subgroup")]);
    edit_graph(&mut h, |g| {
        let p = &mut g.layers[0].plots[0];
        p.decor.fill.pattern = FillPattern::Cross;
        p.decor.labels.enable = true;
        p.decor.drop.vertical.on = true;
        // The second plot has its own fill colour under the curve.
        g.layers[0].plots[1].decor.fill_under = Some(argos_core::Color::rgb(1, 2, 3));
        g.layers[0].plots[0].decor.fill_under = Some(argos_core::Color::rgb(9, 9, 9));
    });
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    click(&mut h, "Group");
    assert!(has_label(&h, "Subgrouping") && has_label(&h, "Subgroup on Increment"));
    click(&mut h, "By Size");
    assert_eq!(graph(&h).layers[0].group_style.subgrouping, Subgrouping::BySize { size: 2 });
    click(&mut h, "Use this style for all plots");
    let g = graph(&h);
    let second = &g.layers[0].plots[1];
    assert_eq!(second.decor.fill.pattern, FillPattern::Cross, "the pattern goes to the other plots");
    assert!(second.decor.labels.enable && second.decor.drop.vertical.on);
    assert_eq!(second.decor.fill_under, Some(second.line.color), "the fill under the curve keeps its own colour");
}

#[test]
fn the_display_tab_switches_the_x_and_y_axes_and_the_background_has_gradient_and_border() {
    let mut h = start(vec![data_file("pd-display")]);
    let (_, id) = window_ids(&h);
    let texts = |h: &Harness<'static, ArgosApp>| {
        let scene = argos_plot::graph_scene(project(h), id).unwrap();
        scene.layers[0].overlay.iter().filter(|i| matches!(i, argos_plot::scene::Item::Text(_))).count()
    };
    let full = texts(&h);
    open_props(&mut h, 0, PropsTab::Plots, None);
    click(&mut h, "Layer 1");
    click(&mut h, "Display");
    assert!(!is_disabled(&h, "X Axes") && !is_disabled(&h, "Y Axes"));
    click(&mut h, "X Axes");
    assert!(!graph(&h).layers[0].display.show_x_axes && graph(&h).layers[0].display.show_y_axes);
    click(&mut h, "OK");
    assert!(texts(&h) < full, "the X tick labels and title are gone");
    open_props(&mut h, 0, PropsTab::Plots, None);
    click(&mut h, "Layer 1");
    click(&mut h, "Background");
    assert!(is_disabled(&h, "Fill with a gradient"), "a gradient needs a colour");
    edit_graph(&mut h, |g| g.layers[0].background = Some(argos_core::Color::rgb(200, 220, 255)));
    click(&mut h, "Fill with a gradient");
    assert!(graph(&h).layers[0].background_style.gradient.is_some());
    click(&mut h, "Draw a border line");
    assert!(graph(&h).layers[0].background_style.border.is_some());
}

#[test]
fn the_page_tabs_have_miscellaneous_title_and_border_and_the_layer_icons_can_be_hidden() {
    use argos_core::graph::TitleDisplay;
    let mut h = start(vec![data_file("pd-page2")]);
    edit_graph(&mut h, |g| g.long_name = "Scan".into());
    open_props(&mut h, 0, PropsTab::Page, None);
    for tab in ["Print/Dimensions", "Miscellaneous", "Display", "Legends/Titles"] {
        assert!(has_label(&h, tab), "the page tab {tab}");
    }
    click(&mut h, "Legends/Titles");
    h.get_by_value("Short and long name").click();
    settle(&mut h);
    click(&mut h, "Short name");
    assert_eq!(graph(&h).page.style.title_display, TitleDisplay::Name);
    click(&mut h, "Display");
    click(&mut h, "Draw a border line");
    assert!(graph(&h).page.style.border.is_some());
    click(&mut h, "Miscellaneous");
    h.query_all_by_role(egui::accesskit::Role::MultilineTextInput).next().expect("the comments box").click();
    settle(&mut h);
    h.event(egui::Event::Text("a note".to_string()));
    settle(&mut h);
    assert_eq!(graph(&h).page.style.comments, "a note");
    // The icons are there until the tick is taken away; then the layer icon's menu is gone.
    let icon = graph_ui(&h).page_point(0.0, 0.0).unwrap() + egui::vec2(9.0, 9.0);
    click(&mut h, "Show the layer icons");
    assert!(!graph(&h).page.style.layer_icons);
    click(&mut h, "OK");
    right_click_at(&mut h, icon);
    assert!(h.query_by_label_contains("Hide Layer").is_none(), "no layer icon at the corner");
    close_menus(&mut h);
    edit_graph(&mut h, |g| g.page.style.layer_icons = true);
    right_click_at(&mut h, icon);
    assert!(h.query_by_label_contains("Hide Layer").is_some(), "the layer icon is back");
}

#[test]
fn the_comments_of_a_graph_are_the_hover_text_of_its_name_in_the_object_manager() {
    let mut h = start(vec![data_file("pd-comments")]);
    h.state_mut().panels.set_pinned(PanelId::Objects, true);
    settle(&mut h);
    edit_graph(&mut h, |g| g.page.style.comments = "taken on the new cell".into());
    let name = project(&h).graphs().next().unwrap().name.clone();
    let at = in_right_panel(&h, &name);
    move_pointer(&mut h, at);
    h.run_steps(60);
    assert!(h.query_by_label("taken on the new cell").is_some(), "the comments show as a tooltip");
}

#[test]
fn print_dimensions_resizes_the_page_with_or_without_keeping_the_layers_the_same_size() {
    let mut h = start(vec![data_file("pd-resize")]);
    let (before_w, before_h) = (graph(&h).page.width_pt, graph(&h).page.height_pt);
    let frame = graph(&h).layers[0].frame;
    open_props(&mut h, 0, PropsTab::Page, None);
    // The width is the first number box (in inches): double it. The layer grows with the page.
    type_into_number(&mut h, 0, &format!("{}", before_w * 2.0 / 72.0));
    assert!((graph(&h).page.width_pt - before_w * 2.0).abs() < 0.01, "{}", graph(&h).page.width_pt);
    assert_eq!(graph(&h).layers[0].frame, frame, "the layers grow with the page");
    assert_eq!(graph(&h).page.height_pt, before_h);
    // With the tick the layer keeps its width in points.
    click(&mut h, "Keep the size of the layers when the page is resized");
    type_into_number(&mut h, 0, &format!("{}", before_w * 3.0 / 72.0));
    let g = graph(&h);
    assert!((g.page.width_pt - before_w * 3.0).abs() < 0.01, "{}", g.page.width_pt);
    assert!((g.layers[0].frame.width * g.page.width_pt - frame.width * before_w * 2.0).abs() < 0.05);
}

#[test]
fn the_size_tab_edits_the_layer_area_and_a_linked_layer_shows_fractions_of_its_parent() {
    let mut h = start(vec![data_file("pd-size")]);
    let (_, g) = window_ids(&h);
    h.state_mut().doc.apply("Double Y", |p| {
        p.add_right_y_layer(g, 0).unwrap();
    });
    open_props(&mut h, 0, PropsTab::Plots, None);
    click(&mut h, "Layer 1");
    click(&mut h, "Size/Speed");
    // The first number box is Left, in % of the page.
    type_into_number(&mut h, 0, "25");
    assert!((graph(&h).layers[0].frame.left - 0.25).abs() < 1e-9, "{:?}", graph(&h).layers[0].frame);
    // The right Y layer follows layer 1: its values are fractions of that layer's area, in %.
    click(&mut h, "Layer 2");
    click(&mut h, "Size/Speed");
    assert!(has_label_containing(&h, "This layer follows layer 1"));
    let parent = graph(&h).layers[0].frame;
    type_into_number(&mut h, 0, "10");
    let child = graph(&h).layers[1].frame;
    assert!((child.left - 0.10).abs() < 1e-9, "a fraction of the parent's area: {child:?}");
    assert_eq!(graph(&h).layers[0].frame, parent, "the parent did not move");
}

#[test]
fn the_size_tab_shows_a_layer_linked_in_page_units_on_the_page() {
    let mut h = start(vec![data_file("pd-size-units")]);
    let (_, g) = window_ids(&h);
    h.state_mut().doc.apply("Double Y in inches", |p| {
        p.add_right_y_layer(g, 0).unwrap();
        p.graph_mut(g).unwrap().set_link_options(1, argos_core::graph::LinkUnit::Inch, false);
    });
    open_props(&mut h, 0, PropsTab::Plots, None);
    click(&mut h, "Layer 2");
    click(&mut h, "Size/Speed");
    assert!(has_label_containing(&h, "This layer is linked to layer 1 in inch: the values are on the page"));
    assert!(!has_label_containing(&h, "fractions of that layer's plot area"));
    let parent = graph(&h).layers[0].frame;
    // Left is a share of the page now, not of the parent's area.
    type_into_number(&mut h, 0, "10");
    assert!((graph(&h).page_frame(1).left - 0.10).abs() < 1e-9, "{:?}", graph(&h).layers[1].frame);
    assert_eq!(graph(&h).layers[0].frame, parent);
}

#[test]
fn the_size_tab_links_the_axis_lengths_to_the_scale_and_shrinks_the_frame() {
    let mut h = start(vec![data_file("xy-ratio")]);
    let before = graph(&h).layers[0].frame;
    open_props(&mut h, 0, PropsTab::Plots, None);
    click(&mut h, "Layer 1");
    click(&mut h, "Size/Speed");
    click(&mut h, "Link Axis Length to Scale with X:Y Ratio");
    click(&mut h, "OK");
    let layer = &graph(&h).layers[0];
    assert_eq!(layer.xy_ratio, Some(1.0));
    // One side shrank, the other and the corner stayed, as in Origin.
    let f = layer.frame;
    assert!((f.left, f.top) == (before.left, before.top), "{f:?}");
    assert!(
        (f.width < before.width && (f.height - before.height).abs() < 1e-9)
            || (f.height < before.height && (f.width - before.width).abs() < 1e-9),
        "{before:?} -> {f:?}"
    );
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert_eq!(graph(&h).layers[0].xy_ratio, None);
}

fn has_label_containing(h: &Harness<'static, ArgosApp>, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

/// Statistics > Survival Analysis > Kaplan-Meier Estimator...: time, censor and group columns give the survival
/// table and a graph with the curves; one undo removes both.
#[test]
fn the_survival_menu_runs_the_kaplan_meier_estimator() {
    // Two, 3+, 4, 4, 6+ in group 1: S(4) = 4/15 (hand worked in `calc::survival`).
    let data = csv_file(
        "km",
        "survival",
        "id,time,censor,group
1,2,0,1
2,3,1,1
3,4,0,1
4,4,0,1
5,6,1,1
6,1,0,2
7,5,0,2
8,7,1,2
9,8,0,2
10,9,0,2
",
    );
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - survival.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Survival Analysis", "Kaplan-Meier Estimator..."]);
    assert!(h.state().analysis.is_some(), "the Kaplan-Meier window is open");
    assert!(has_label(&h, "Censoring value(s)"), "the censoring value box is missing");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let (sheet, events) = result_column(&h, "Events");
    assert!(sheet.starts_with("KaplanMeier"), "{sheet}");
    assert_eq!(events.first().copied(), Some(3.0), "{events:?}");
    assert_eq!(project(&h).graphs().count(), graphs_before + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Kaplan-Meier estimator"));
}

/// Statistics > Descriptive Statistics > Graphical Summary...: the options window offers Groups, the confidence level
/// and the graph arrangement; OK writes the three tables and one three-layer graph; one undo removes both.
#[test]
fn the_descriptive_menu_runs_a_graphical_summary() {
    let mut text = String::from("n,value\n");
    for i in 0..20 {
        text.push_str(&format!("{i},{}\n", 5.0 + (f64::from(i) * 1.9).sin() * 2.0 + f64::from(i) * 0.2));
    }
    let data = csv_file("gsum", "summary", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - summary.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Descriptive Statistics", "Graphical Summary..."]);
    assert!(h.state().analysis.is_some(), "the Graphical Summary window is open");
    for label in ["Groups", "Confidence Level (%)", "Graph Arrangement"] {
        assert!(has_label(&h, label), "{label} is missing");
    }
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "OK closes the window");
    let (sheet, _) = result_column(&h, "Value");
    assert!(sheet.starts_with("GraphSummary"), "{sheet}");
    let (_, tables) = {
        let p = project(&h);
        let ws = p.workbooks().next().unwrap().sheets.last().unwrap();
        let col = ws.columns.iter().find(|c| c.long_name == "Table").unwrap();
        (sheet.clone(), col.text().unwrap().to_vec())
    };
    for t in ["Description Statistics", "95% Confidence Intervals", "Normality Test"] {
        assert!(tables.iter().any(|x| x == t), "{t} missing");
    }
    assert_eq!(project(&h).graphs().count(), graphs_before + 1);
    let g = project(&h).graphs().last().unwrap();
    assert_eq!(g.layers.len(), 3);
    assert_eq!(h.state().doc.undo_label(), Some("Graphical summary"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graphs_before);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1);
}

/// Statistics > Multivariate Analysis > K-Means Cluster Analysis...: the cluster table and the cluster of every row
/// in a result sheet and a scatter graph; one undo removes both.
#[test]
fn the_multivariate_menu_runs_a_k_means_cluster_analysis() {
    // Two clear groups of three rows.
    let data = csv_file(
        "kmeans",
        "clusters",
        "id,a,b
1,1,1
2,1.5,2
3,2,1.5
4,9,9
5,9.5,8.5
6,10,9.5
",
    );
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - clusters.csv");
    let graphs_before = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Multivariate Analysis", "K-Means Cluster Analysis..."]);
    assert!(h.state().analysis.is_some(), "the k-means window is open");
    assert!(has_label(&h, "Number of clusters"), "the cluster count box is missing");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "the window closed after OK");
    let (sheet, n) = result_column(&h, "Number of Observations");
    assert!(sheet.starts_with("KMeans"), "{sheet}");
    assert_eq!(n.iter().sum::<f64>() as usize, 6, "{n:?}");
    assert_eq!(project(&h).graphs().count(), graphs_before + 1);
    assert_eq!(h.state().doc.undo_label(), Some("K-means cluster analysis"));
}

mod anova_extras;
mod audit_log;
mod batch_peaks;
mod batch_plot;
mod cell_links;
mod cluster_gadget;
mod copy_columns;
mod copy_variants;
mod corner_menu;
mod crosstab_options;
mod data_markers;
mod data_range;
mod diff_interp_gadgets;
mod discriminant;
mod export_folder;
mod export_no_graph;
mod favorites;
mod fft_gadget;
mod fill_pattern;
mod filter_manager;
mod find_project;
mod fit_builder;
mod fit_organizer;
mod function_graph;
mod graph_table;
mod graph_themes;
mod intersect_gadget;
mod label_order;
mod new_from_template;
mod options;
mod qc_chart;
mod quick_peaks;
mod range_gadgets;
mod rank_comparisons;
mod region_delete;
mod reimport;
mod rise_time;
mod sample_projects;
mod sampling;
mod scatter_matrix;
mod send_ppt;
mod sheet_navigate;
mod sheet_tab;
mod sigmoid_gadget;
mod slide_show;
mod stats3;
mod stats_fit_gadgets;
mod stock_plots;
mod survival_roc;
mod swap_transpose;
mod system_templates;
mod time_series;
#[path = "ui_tests/trendline.rs"]
mod trendline;
mod update_app;
mod user_templates;
mod vector_plots;
mod vertical_cursor;
mod view_windows;
mod wks_image;

mod concatenate_fit;
mod multi_y_legend_position;
mod xyz_gridding;

#[test]
fn the_step_and_spline_line_items_and_the_2d_toolbar_types_make_graphs() {
    // T63 groups A and B: Plot > Line > Horizontal Step, Vertical Step, Spline Connected, and the
    // 2D Graphs toolbar's Bar, Stacked Area, Box Chart, Histogram and Bubble buttons.
    use argos_core::graph::Connect;
    let mut h = start(vec![data_file("t63-ab")]);
    show_window(&mut h, "Book1 - sample.csv");
    for (item, connect) in [
        ("Horizontal Step", Connect::StepHorizontal),
        ("Vertical Step", Connect::StepVertical),
        ("Spline Connected", Connect::Spline),
    ] {
        click_text(&mut h, "C(Y1)");
        let before = project(&h).graphs().count();
        menu_path(&mut h, &["Plot", "Line", item]);
        assert_eq!(project(&h).graphs().count(), before + 1, "{item} makes a graph");
        let g = project(&h).graphs().last().unwrap();
        assert_eq!(g.layers[0].plots[0].line.connect, connect, "{item}");
        show_window(&mut h, "Book1 - sample.csv");
    }
    for button in ["Bar", "Stacked Area", "Box Chart", "Histogram", "Bubble"] {
        click_text(&mut h, "C(Y1)");
        assert!(!bar_button!(h, "2D Graphs", button).accesskit_node().is_disabled(), "{button} is live");
    }
    let before = project(&h).graphs().count();
    bar_button!(h, "2D Graphs", "Box Chart").click();
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), before + 1, "Box Chart makes a graph");
}

#[test]
fn axis_tick_labels_open_the_axis_dialog_on_its_tick_labels_tab() {
    // T63 group I: Format > Axis Tick Labels > X/Y Axis Tick Labels...
    use crate::dialogs::graph_axis::AxisTab;
    let mut h = start(vec![data_file("tick-labels-menu")]);
    for (item, tab) in [("X Axis Tick Labels...", PropsTab::XAxis), ("Y Axis Tick Labels...", PropsTab::YAxis)] {
        show_window(&mut h, "Graph1 - sample");
        menu_path(&mut h, &["Format", "Axis Tick Labels", item]);
        let d = h.state().graph_props.as_ref().expect("the axis dialog is open");
        assert_eq!((d.tab(), d.axis_tab()), (tab, Some(AxisTab::TickLabels)), "{item}");
        click(&mut h, "Cancel");
    }
    // T63 group K: the column header's Frequency Count... is Statistics' Frequency Counts.
    let c = menus::column_header_menu();
    assert!(c.iter().any(|e| matches!(e, menus::Entry::Item(i) if menus::plain(&i.label) == "Frequency Count..."
        && i.cmd == Some(menus::Cmd::Analyze(AnalysisKind::Histogram)))));
}

/// Peak Analyzer, goal Subtract Baseline: Origin's pages, User Defined with the 2nd derivative, and
/// Origin's columns Subtracted_Data Y1 and Baseline_Data Y1 beside the data.
#[test]
fn the_peak_analyzer_subtracts_a_baseline_with_origins_anchors() {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-pabase-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("two.csv");
    let mut text = String::from(
        "x,y
",
    );
    for k in 0..401 {
        let x = k as f64 * 0.05;
        let g = |c: f64, w: f64| (-(x - c) * (x - c) / w).exp();
        text.push_str(&format!(
            "{x},{}
",
            0.2 + 0.01 * x + g(5.0, 0.5) + 0.6 * g(12.0, 0.8)
        ));
    }
    std::fs::write(&path, text).unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - two.csv");
    menu_path(&mut h, &["Analysis", "Peaks and Baseline", "Peak Analyzer..."]);
    click(&mut h, "Subtract Baseline");
    assert!(label_containing(&h, "Goal - Subtract Baseline"));
    click(&mut h, "Next");
    assert!(has_label(&h, "2nd Derivative") && has_label(&h, "Number of Points to Find"), "User Defined");
    click(&mut h, "Next");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!(b.sheets.len(), 1, "no result sheet");
    let names: Vec<&str> = b.sheet().columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names[2..], ["Subtracted_Data Y1", "Baseline_Data Y1"]);
    let base = b.sheet().columns[3].numeric().unwrap();
    assert!((base[1] - 0.200_500_000_002_844_2).abs() < 1e-12, "Origin's baseline: {}", base[1]);
    assert_eq!(h.state().doc.undo_label(), Some("Subtract baseline"));
}

#[test]
fn the_text_export_can_write_only_the_selected_cells() {
    // T247: expASC's select.
    let mut h = start(vec![data_file("export-select")]);
    let (book, _) = window_ids(&h);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["File", "Export", "Worksheet as ASCII..."]);
    assert!(
        h.get_by_label("Selected cells only").accesskit_node().is_disabled(),
        "nothing is selected: the choice is off"
    );
    click(&mut h, "Close");
    h.state_mut().books.get_mut(&book).unwrap().sel = Sel::Cells { anchor: (1, 1), end: (2, 2) };
    menu_path(&mut h, &["File", "Export", "Worksheet as ASCII..."]);
    click(&mut h, "Selected cells only");
    let d = h.state().export_sheet.as_ref().unwrap();
    assert!(d.selected_only);
    let sheet = project(&h).workbook(book).unwrap().sheet().clone();
    let mut buf = Vec::new();
    d.write(&sheet, &mut buf).unwrap();
    let text = String::from_utf8(buf).unwrap();
    // The data lines are those whose first field is a number; the label rows above them are not.
    let data: Vec<&str> =
        text.lines().filter(|l| l.split(',').next().is_some_and(|f| f.parse::<f64>().is_ok())).collect();
    assert_eq!(data.len(), 2, "rows 2 and 3 only: {text}");
    let cell = |c: usize, r: usize| sheet.columns[c].cell_text(r);
    for (k, line) in data.iter().enumerate() {
        assert_eq!(line.split(',').count(), 2, "two columns: {text}");
        let first: f64 = line.split(',').next().unwrap().parse().unwrap();
        let want: f64 = cell(1, k + 1).parse().unwrap();
        assert!((first - want).abs() < 1e-9 * want.abs().max(1.0), "{line} vs {want}");
    }
}

#[test]
fn window_properties_keep_comments_with_undo() {
    // T249: Window Properties' Comments.
    let mut h = start(vec![data_file("window-comments")]);
    let (book, _) = window_ids(&h);
    right_click(&mut h, "Book1 - sample.csv");
    click(&mut h, "Properties...");
    h.get_by_label("Rename window").get_by_label("Comments");
    h.state_mut().rename.as_mut().unwrap().comments = "calibrated 3 May".to_string();
    click(&mut h, "OK");
    assert_eq!(project(&h).window_comments(book), "calibrated 3 May");
    assert_eq!(h.state().doc.undo_label(), Some("Rename window"));
    // The window opens again with them.
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::RenameWindow(book), &ctx);
    settle(&mut h);
    assert_eq!(h.state().rename.as_ref().unwrap().comments, "calibrated 3 May");
    click(&mut h, "Cancel");
    menu(&mut h, "Edit", "Undo Rename window");
    assert_eq!(project(&h).window_comments(book), "");
}

/// Plot > Statistics > Run Chart... (T270) opens its window for the selected column; OK makes the
/// RunChart workbook and graph in one undo step.
#[test]
fn plot_statistics_run_chart_makes_its_workbook_and_graph() {
    let mut h = start(vec![data_file("run-chart")]);
    show_window(&mut h, "Book1 - sample.csv");
    let graphs = project(&h).graphs().count();
    let mut listed = false;
    for m in menus::bar(menus::WindowKind::Workbook) {
        menus::walk(&m.entries, &mut |i| listed |= i.cmd == Some(menus::Cmd::RunChart));
    }
    assert!(listed, "Plot > Statistics lists Run Chart...");
    let ctx = h.ctx.clone();
    let action = menus::resolve(&menus::Cmd::RunChart, &h.state().menu_context()).unwrap();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    let d = h.state_mut().run_chart.as_mut().expect("the Run Chart window is open");
    d.size = 2;
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().run_chart.is_none());
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Run Chart"));
    let g = project(&h).graphs().last().unwrap();
    assert_eq!(g.layers[0].straight_lines.len(), 1, "the reference line");
    assert!(project(&h).workbooks().any(|b| b.name.starts_with("RunChart")));
}

#[test]
fn plot_statistics_run_chart_by_a_column_names_the_subgroups() {
    // T270: the subgroups are named by column t (1 to 4); OK needs a column first.
    let mut h = start(vec![data_file("run-chart-group")]);
    show_window(&mut h, "Book1 - sample.csv");
    let graphs = project(&h).graphs().count();
    let t = project(&h).workbooks().next().unwrap().sheet().columns[0].id;
    let ctx = h.ctx.clone();
    let action = menus::resolve(&menus::Cmd::RunChart, &h.state().menu_context()).unwrap();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    let d = h.state_mut().run_chart.as_mut().expect("the Run Chart window is open");
    d.by_column = true;
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().run_chart.is_some(), "OK waits for a column");
    assert_eq!(project(&h).graphs().count(), graphs, "and makes no chart without one");
    h.state_mut().run_chart.as_mut().unwrap().group = Some(t);
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().run_chart.is_none());
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Run Chart"));
    let book = project(&h).workbooks().find(|b| b.name.starts_with("RunChart")).expect("the RunChart workbook");
    let group = book.sheet().columns.last().unwrap();
    assert_eq!(group.short_name, "Group");
    assert_eq!(group.text().unwrap(), ["1", "2", "3", "4"]);
    let g = project(&h).graphs().last().unwrap();
    assert!(matches!(
        g.layers[0].x_axis.tick_label_source,
        argos_core::graph::TickLabelSource::Column { column } if column == group.id
    ));
    // One Undo takes the workbook and the graph away together.
    h.state_mut().doc.undo();
    assert_eq!(project(&h).graphs().count(), graphs);
    assert!(!project(&h).workbooks().any(|b| b.name.starts_with("RunChart")));
}

#[test]
fn histogram_probabilities_reports_the_observations_in_the_graph() {
    let mut h = start(vec![data_file("histogram-probabilities-results")]);
    let b = project(&h).workbooks().next().unwrap();
    let (book, y) = (b.id, b.sheet().columns[1].id);
    h.state_mut().doc.apply("Histogram source fixture", |p| {
        let sheet = p.workbook_mut(book).unwrap().sheet_mut();
        sheet.columns[0].data = ColumnData::numeric((1..=8).map(f64::from).collect());
        let column = &mut sheet.columns[1];
        column.data = ColumnData::numeric(vec![99.0, 2.0, 4.0, 6.0, 300.0, 700.0, f64::NAN, 900.0]);
        column.data_range = Some(argos_core::data_range::DataRange { begin: 1, end: Some(6) });
        column.mask.insert(4);
        p.hide_masked = true;
        p.set_row_filter(book, 0, "col(A) != 6").unwrap();
    });
    show_window(&mut h, "Book1 - sample.csv");
    h.state_mut().books.entry(book).or_default().selected = vec![y];
    settle(&mut h);
    let graph_count = project(&h).graphs().count();
    assert!(h.state().logs.results.is_empty());
    let command = menus::Cmd::Plot(Template::HistogramProbabilities);
    let mut listed = false;
    for m in menus::bar(menus::WindowKind::Workbook) {
        menus::walk(&m.entries, &mut |i| listed |= i.cmd.as_ref() == Some(&command));
    }
    assert!(listed, "Plot > Statistics lists Histogram + Probabilities");
    let action = menus::resolve(&command, &h.state().menu_context()).unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graph_count + 1);
    let graph = project(&h).graphs().last().unwrap();
    assert_eq!(graph.layers.len(), 2);
    assert_eq!(graph.layers[0].plots[0].y, y);
    let [report] = h.state().logs.results.as_slice() else { panic!("expected one histogram report") };
    assert_eq!(report.title, "Histogram and Probabilities for Book1 col(B)");
    assert_eq!(report.lines, ["Mean     4", "SD       2", "Maximum  6", "Minimum  2", "Size     3"]);
    assert!(h.state().panels.is_shown(PanelId::Results));

    menu(&mut h, "Edit", "Undo Plot columns");
    assert_eq!(project(&h).graphs().count(), graph_count);
    menu(&mut h, "Edit", "Redo Plot columns");
    assert_eq!(project(&h).graphs().count(), graph_count + 1);
    assert_eq!(h.state().logs.results.len(), 1);
}

/// Plot > Statistics > Grouped Histogram... (T271) opens its window for the active sheet; OK makes the
/// GroupedHist workbook and a graph with a histogram per group, one undo step.
#[test]
fn plot_statistics_grouped_histogram_makes_one_histogram_per_group() {
    let path = csv_file("grouped-hist", "groups", "value,group\n1,a\n2,b\n3,a\n4,b\n5,a\n6,b\n7,a\n8,b\n");
    let mut h = start(vec![path]);
    let ctx = h.ctx.clone();
    show_window(&mut h, "Book1 - groups.csv");
    let mut listed = false;
    for m in menus::bar(menus::WindowKind::Workbook) {
        menus::walk(&m.entries, &mut |i| listed |= i.cmd == Some(menus::Cmd::GroupedHistogram));
    }
    assert!(listed, "Plot > Statistics lists Grouped Histogram...");
    let action = menus::resolve(&menus::Cmd::GroupedHistogram, &h.state().menu_context()).unwrap();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    let d = h.state().grouped_hist.as_ref().expect("the Grouped Histogram window is open");
    assert_ne!(d.data, d.group);
    click(&mut h, "OK");
    assert!(h.state().grouped_hist.is_none());
    assert_eq!(h.state().doc.undo_label(), Some("Grouped Histogram"));
    let g = project(&h).graphs().last().unwrap();
    assert_eq!(g.layers[0].plots.len(), 2, "a histogram per group");
}

/// Statistics > Hypothesis Testing > t-test on Rows (T790): the two ranges start as the halves of the columns,
/// the ticked outputs become columns at the end of the sheet.
#[test]
fn the_hypothesis_menu_tests_every_row() {
    let file = data_file("rowttest");
    std::fs::write(&file, "a,b,c,d,e\n1,5.1,4.8,4.0,4.4\n2,3.2,3.4,5.0,5.3\n").unwrap();
    let mut h = start(vec![file]);
    show_window(&mut h, "Book1 - sample.csv");
    let added = |h: &Harness<'static, ArgosApp>| -> Vec<String> {
        let sheet = &project(h).workbooks().next().unwrap().sheets[0];
        sheet.columns.iter().skip(5).map(|c| c.long_name.clone()).collect()
    };
    menu_path(&mut h, &["Statistics", "Hypothesis Testing", "Two-Sample t-test on Rows..."]);
    assert!(h.state().analysis.is_some(), "the window is open");
    click(&mut h, "Significant");
    click(&mut h, "Welch t-statistic");
    click(&mut h, "Mean1 - Mean2 > Test Mean");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    assert_eq!(h.state().doc.undo_label(), Some("Two-sample t-test on rows"));
    assert_eq!(added(&h), ["t-statistic", "P-Value", "Significant", "Welch P"]);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert!(added(&h).is_empty(), "one undo step");
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Statistics", "Hypothesis Testing", "Pair-Sample t-test on Rows..."]);
    click(&mut h, "Degrees of Freedom");
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Pair-sample t-test on rows"));
    assert_eq!(added(&h), ["t-statistic", "DF", "P-Value"]);
}

/// Statistics > Statistical Process Control > Gage Study... (T795): the crossed study runs from the window with its
/// report sheets and one undo step; the Type choice brings the boxes of the Type 1 study, which reads one column.
#[test]
fn the_gage_study_window_runs_the_crossed_study_and_the_type_choice() {
    let mut text = String::from("part,operator,value\n");
    for i in 0..4 {
        for j in 0..2 {
            for k in 0..3 {
                let v = 10.0 + 1.5 * i as f64 + 0.3 * j as f64 + 0.2 * ((i + 2 * j + k) % 3) as f64;
                text.push_str(&format!("P{},Op{},{v}\n", i + 1, j + 1));
            }
        }
    }
    let data = csv_file("gage_window", "gage", &text);
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - gage.csv");
    menu_path(&mut h, &["Statistics", "Statistical Process Control", "Gage Study..."]);
    assert!(h.state().analysis.is_some(), "the gage study window is open");
    let graphs_before = project(&h).graphs().count();
    click(&mut h, "Tolerance");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    let (sheet, var) = result_column(&h, "VarComp");
    assert!(sheet.starts_with("GageRR"), "{sheet}");
    assert!(var.iter().all(|v| !v.is_infinite()), "{var:?}");
    // The components of variation, the measurements by part and by operator, and the part-by-operator interaction: four graphs.
    assert_eq!(project(&h).graphs().count() - graphs_before, 4, "the study's graphs");
    assert_eq!(h.state().doc.undo_label(), Some("Gage R&R (ANOVA)"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1);
    assert_eq!(project(&h).graphs().count(), graphs_before, "one undo step removes the study and its graphs");

    // The Type 1 study: one column, a reference value and K are asked for.
    let one = csv_file("gage_type1", "t1", "v\n5.0\n5.1\n4.9\n5.0\n5.2\n4.8\n5.0\n5.1\n");
    let mut h = start(vec![one]);
    show_window(&mut h, "Book1 - t1.csv");
    menu_path(&mut h, &["Statistics", "Statistical Process Control", "Gage Study..."]);
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Crossed, by ANOVA")).click();
    settle(&mut h);
    click(&mut h, "Type 1 (one reference, measurements only)");
    assert!(has_label(&h, "Reference value") && has_label(&h, "Percent of the tolerance (K%)"));
    assert!(has_label(&h, "Study variation multiplier (K)"), "the multiplier is the other K");
    assert!(!has_label(&h, "Significance level of the interaction"));
    assert!(!has_label(&h, "Historical standard deviation"), "the Type 1 study takes no historical SD");
    assert!(has_label(&h, "Draw the graphs of the study"));
    // The linearity study takes its process variation, not a multiplier, a tolerance or a historical SD.
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Type 1 (one reference, measurements only)")).click();
    settle(&mut h);
    click(&mut h, "Linearity and bias (part, reference, measurement)");
    assert!(has_label(&h, "Process variation") && has_label(&h, "Repeatability from the sample ranges (d2*)"));
    assert!(!has_label(&h, "Study variation multiplier (K)") && !has_label(&h, "Tolerance"));
    assert!(!has_label(&h, "Historical standard deviation"));
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Linearity and bias (part, reference, measurement)"))
        .click();
    settle(&mut h);
    click(&mut h, "Type 1 (one reference, measurements only)");
    let graphs_type1_before = project(&h).graphs().count();
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none(), "{:?}", h.state().analysis.as_ref().and_then(|a| a.problem()));
    let (sheet, value) = result_column(&h, "Value");
    assert!(sheet.starts_with("GageType1"), "{sheet}");
    assert_eq!(value[0], 8.0, "{value:?}");
    // The run chart of the measurements with the reference.
    assert_eq!(project(&h).graphs().count(), graphs_type1_before + 1, "the run chart");
}
