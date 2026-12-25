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
        // A tool and its settings, for Repeat Last Analysis; no window.
        "last_analysis",
        // Messages (opening a project may set one), the update check and the start-up hooks.
        "message",
        "logged_message",
        "update_check",
        "import_folder",
        "open_menu",
        // The size of the picture on the clipboard.
        "copied_page",
        // A view over the whole screen that Esc ends; it cannot open a project.
        "full_screen",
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
