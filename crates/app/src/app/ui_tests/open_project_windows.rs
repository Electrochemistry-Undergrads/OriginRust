//! What belongs to a project is closed when another one is opened (T824).

use super::*;

/// A project file of its own, to open over the one shown.
fn other_project(h: &Harness<'static, ArgosApp>, tag: &str) -> PathBuf {
    let other = data_file(tag).with_file_name("other.argos");
    argos_io::save::save_project(project(h), &other).unwrap();
    other
}

fn open(h: &mut Harness<'static, ArgosApp>, path: PathBuf) {
    assert!(h.state_mut().load_project(path), "the other project opens");
    settle(h);
}

fn has_window(h: &Harness<'static, ArgosApp>, title: &str) -> bool {
    h.query(By::new().role(egui::accesskit::Role::Window).label_contains(title)).is_some()
}

#[test]
fn define_name_is_closed_when_another_project_is_opened() {
    let mut h = start(vec![data_file("define-name-open")]);
    let other = other_project(&h, "define-name-other");
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "4.5");
    click(&mut h, "Define Name...");
    assert!(h.state().name_cell.is_some() && has_window(&h, "Define Name"), "the window opened");
    assert!(h.state().dialog_open(), "the sheet's keys rest while the window is open");
    h.event(egui::Event::Text("z".into()));
    settle(&mut h);
    assert!(h.state().books.values().all(|b| b.editing.is_none()), "no cell is typed into");
    open(&mut h, other);
    assert!(h.state().name_cell.is_none() && !has_window(&h, "Define Name"), "the window is gone");
}

#[test]
fn the_name_manager_is_closed_when_another_project_is_opened() {
    let mut h = start(vec![data_file("name-manager-open")]);
    let other = other_project(&h, "name-manager-other");
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::NameManager(book), &ctx);
    settle(&mut h);
    assert!(has_window(&h, "Name Manager - ") && h.state().dialog_open(), "the window opened and holds the keys");
    h.event(egui::Event::Text("z".into()));
    settle(&mut h);
    assert!(h.state().books.values().all(|b| b.editing.is_none()), "no cell is typed into");
    open(&mut h, other);
    assert!(h.state().name_manager.is_none() && !has_window(&h, "Name Manager - "), "the window is gone");
}

#[test]
fn a_matrix_cell_being_typed_is_not_written_into_the_next_project() {
    use argos_core::matrix_project::MatrixOp;
    let mut h = start(Vec::new());
    h.state_mut().doc.apply("Matrix", |p| {
        let id = p.add_matrix_book("");
        p.apply_matrix_op(id, 0, &MatrixOp::SetDimensions { rows: 3, cols: 3, ranges: None }).unwrap();
    });
    settle(&mut h);
    let other = other_project(&h, "matrix-other");
    let cell = h.get_all_by_label("--").next().expect("a cell").rect().center();
    double_click_at(&mut h, cell);
    h.event(egui::Event::Text("7".into()));
    settle(&mut h);
    open(&mut h, other);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    let id = project(&h).matrix_books().next().unwrap().id;
    assert!(project(&h).matrix_sheet(id, 0).unwrap().values().iter().all(|v| v.is_nan()));
    assert_eq!(h.state().matrices.get(&id).and_then(|m| m.editing_cell()), None);
}

#[test]
fn repeat_last_analysis_forgets_the_tool_of_the_project_that_was_open() {
    use argos_core::analysis::{SignalCorrelationSpec, Tool};
    let mut h = start(vec![data_file("repeat-open")]);
    let other = other_project(&h, "repeat-other");
    let book = project(&h).workbooks().next().unwrap().id;
    let columns: Vec<_> = project(&h).workbook(book).unwrap().sheet().columns.iter().map(|c| c.id).collect();
    let spec = SignalCorrelationSpec { other: columns[2], circular: false, normalize: false, interval: 1.0 };
    // What the Correlation window leaves behind when it is run.
    h.state_mut().last_analysis = Some((Tool::SignalCorrelation(spec), "Correlation..."));
    open(&mut h, other);
    let book = project(&h).workbooks().next().unwrap().id;
    let second = project(&h).workbook(book).unwrap().sheet().columns[1].id;
    let sheets = project(&h).workbook(book).unwrap().sheets.len();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::RepeatAnalysis { book, columns: vec![second] }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbook(book).unwrap().sheets.len(), sheets, "no result sheet");
    assert_eq!(h.state().doc.undo_label(), None);
}

#[test]
fn the_explorer_of_the_next_project_starts_at_its_root_with_nothing_highlighted() {
    let mut h = start(vec![data_file("explorer-open")]);
    let other = other_project(&h, "explorer-other");
    let id = project(&h).workbooks().next().unwrap().id;
    show_window(&mut h, "Book1 - sample.csv");
    click(&mut h, "Book1 - sample.csv");
    let explorer = &mut h.state_mut().panels.explorer;
    assert!(explorer.focus && explorer.picked == [id], "the row is highlighted and the explorer has the keys");
    explorer.folder = vec![0];
    explorer.search = "Book".to_string();
    open(&mut h, other);
    let explorer = &h.state().panels.explorer;
    assert!(explorer.folder.is_empty() && explorer.picked.is_empty() && explorer.selected.is_none());
    assert_eq!(explorer.search, "", "the search box is empty, so the list shows every window");
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    assert!(project(&h).workbook(id).is_some(), "Delete deletes nothing of the new project");
}

/// T825: Origin saves the Results Log with its project; Argos does not, and drops it with the project.
#[test]
fn the_results_log_of_the_project_that_was_open_is_not_shown_in_the_next_one() {
    let mut h = start(vec![data_file("results-open")]);
    let other = other_project(&h, "results-other");
    h.state_mut().logs.result("Fit of the first project", vec!["slope 2".to_string()]);
    h.state_mut().logs.info("a message of the program");
    // A copy of this project without its data is still this project: its reports stay.
    h.state_mut().doc.dirty = false;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::DuplicateProjectWithoutData, &ctx);
    settle(&mut h);
    assert_eq!(h.state().logs.results.len(), 1);
    h.state_mut().doc.dirty = false;
    open(&mut h, other);
    assert!(h.state().logs.results.is_empty());
    assert!(h.state().logs.messages.iter().any(|m| m.text == "a message of the program"), "the Messages Log stays");
}

#[test]
fn full_screen_ends_when_the_project_is_replaced() {
    let mut h = start(vec![data_file("full-screen-open")]);
    let other = other_project(&h, "full-screen-other");
    let graph = project(&h).graphs().next().expect("the file is plotted").id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::FullScreen(graph), &ctx);
    settle(&mut h);
    assert!(h.state().full_screen.is_some());
    assert!(h.state_mut().load_project(other), "the other project opens");
    h.step();
    assert!(h.state().full_screen.is_none());
    let commands = &h.output().viewport_output[&egui::ViewportId::ROOT].commands;
    assert!(commands.contains(&egui::ViewportCommand::Fullscreen(false)), "{commands:?}");
}

/// The fields of the app that may hold something of the open project: every `Option` and every map
/// kept by window id.
fn fields_that_may_hold_project_things(source: &str) -> Vec<&str> {
    let body = &source[source.find("pub struct ArgosApp {").expect("the app struct")..];
    let body = &body[..body.find("\n}\n").expect("its end")];
    body.lines()
        .filter_map(|line| line.strip_prefix("    ").filter(|l| !l.starts_with([' ', '/'])))
        .filter_map(|line| line.split_once(": "))
        .filter(|(_, ty)| ty.starts_with("Option<") || ty.starts_with("HashMap<WindowId"))
        .map(|(name, _)| name.rsplit(' ').next().expect("a name"))
        .collect()
}

/// The text of one method of the app.
fn method<'a>(source: &'a str, name: &str) -> &'a str {
    let body = &source[source.find(&format!("    fn {name}(")).expect("the method")..];
    &body[..body.find("\n    }\n").expect("its end")]
}

fn names(method: &str, field: &str) -> bool {
    method
        .match_indices(&format!("self.{field}"))
        .any(|(at, found)| !method[at + found.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
}

/// A field added to the app must either be closed with the project and count as an open window, or be
/// listed here with the reason why not.
#[test]
fn every_window_of_the_app_is_closed_with_the_project() {
    // Not of the open project: they stay as they are when another one is opened.
    const STAYS: &[&str] = &[
        // Where the project came from: set by whoever replaces the project.
        "path",
        "foreign_source",
        "recovered_from",
        // What is to be done with the project being opened, or after a question is answered.
        "jump_after_open",
        "jump_now",
        "pending",
        "pending_path",
        "pending_sample",
        // Follows the front window of the workspace in each frame.
        "active",
        // Windows and settings of the program or of files on disk, with nothing of the project in them.
        "find_files",
        "sample_projects",
        "template_manager",
        "fit_builder",
        "fit_organizer",
        "filter_manager",
        "import_menu_dialog",
        "options",
        "autosave_dialog",
        "recovery_offer",
        // Messages (opening a project may set one), the update check and the start-up hooks.
        "message",
        "logged_message",
        "update_check",
        "import_folder",
        "open_menu",
        // The size of the picture on the clipboard.
        "copied_page",
    ];
    // Closed or cleared above, or staying, but no window that holds the keyboard.
    const NO_WINDOW: &[&str] = &[
        "books",
        "graphs",
        "notes",
        "matrices",
        "layouts",
        "formula_bars",
        "refresh_clock",
        "formula_pick",
        "cond_range_pick",
        "anchor_graph",
        // A suggestion shown while the user types in the sheet: the keys stay with the sheet.
        "flash_hint",
        "path",
        "foreign_source",
        "recovered_from",
        "jump_after_open",
        "jump_now",
        "pending_path",
        "pending_sample",
        "active",
        "last_analysis",
        "logged_message",
        "update_check",
        "import_folder",
        "open_menu",
        "copied_page",
        "full_screen",
    ];
    let source = include_str!("../../app.rs");
    let fields = fields_that_may_hold_project_things(source);
    assert!(fields.contains(&"name_cell") && fields.contains(&"matrices") && fields.len() > 100, "{fields:?}");
    let (reset, dialog) = (method(source, "reset_views"), method(source, "dialog_open"));
    let left: Vec<_> = fields.iter().filter(|f| !STAYS.contains(f) && !names(reset, f)).collect();
    assert!(left.is_empty(), "not closed by reset_views: {left:?}");
    let silent: Vec<_> = fields.iter().filter(|f| !NO_WINDOW.contains(f) && !names(dialog, f)).collect();
    assert!(silent.is_empty(), "not counted by dialog_open: {silent:?}");
}
