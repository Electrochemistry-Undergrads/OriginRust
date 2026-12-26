//! View > Actively Update Plots of a workbook window (T816): with the tick off, a graph window that is not active
//! may keep its picture, with a note on it; everything else is current.

use argos_core::project::ViewMode;

use super::*;
use crate::plot_hold::{NOTE, TURNED_OFF, WASH};

const BOOK_TITLE: &str = "Title Book1 - sample.csv";

/// The data file opened, the two windows side by side, and the workbook active.
fn setup(tag: &str) -> (Harness<'static, ArgosApp>, WindowId, WindowId) {
    let mut h = start(vec![data_file(tag)]);
    let (book, graph) = window_ids(&h);
    menu(&mut h, "Window", "Tile Vertically");
    click(&mut h, BOOK_TITLE);
    assert_eq!(h.state().active, Some(book));
    (h, book, graph)
}

fn tick_off(h: &mut Harness<'static, ArgosApp>) {
    menu(h, "View", "Actively Update Plots");
    assert!(project(h).plots_wait);
}

fn id_of(h: &Harness<'static, ArgosApp>, short: &str) -> argos_core::ColumnId {
    project(h).workbooks().next().unwrap().sheets[0].column_by_name(short).unwrap().id
}

fn edit(h: &mut Harness<'static, ArgosApp>, change: impl FnOnce(&mut Project)) {
    h.state_mut().doc.apply("Test edit", change);
    settle(h);
}

/// Writes another number into the first row of a column.
fn edit_cell(h: &mut Harness<'static, ArgosApp>, short: &str, value: &str) {
    let id = id_of(h, short);
    let value = value.to_string();
    edit(h, |p| {
        p.column_mut(id).unwrap().set_cell_text(0, &value);
    });
}

/// The texture of the graph window's picture and the revision it was drawn at.
fn picture(h: &Harness<'static, ArgosApp>, graph: WindowId) -> (egui::TextureId, u64) {
    h.state().graphs[&graph].picture().expect("a picture")
}

fn noted(h: &Harness<'static, ArgosApp>) -> bool {
    h.query_by_label(NOTE).is_some()
}

fn current(h: &Harness<'static, ArgosApp>, graph: WindowId) -> bool {
    !noted(h) && picture(h, graph).1 == h.state().doc.revision()
}

fn held(h: &Harness<'static, ArgosApp>, graph: WindowId) -> bool {
    noted(h) && picture(h, graph).1 < h.state().doc.revision()
}

#[test]
fn with_the_tick_on_an_edit_redraws_the_inactive_graph_and_nothing_is_kept() {
    let (mut h, _, graph) = setup("hold-on");
    let before = picture(&h, graph);
    edit_cell(&mut h, "up", "40");
    assert!(current(&h, graph));
    assert_ne!(picture(&h, graph).0, before.0);
    assert!(!h.state().graphs[&graph].wait.keeps_a_copy());
    assert!(!serde_json::to_string(project(&h)).unwrap().contains("plots_wait"));
}

#[test]
fn with_the_tick_off_a_typed_value_leaves_the_graph_with_a_note_and_an_unrelated_edit_does_not() {
    let (mut h, book, graph) = setup("hold-type");
    edit(&mut h, |p| {
        p.add_column(book, 0, argos_core::Designation::Disregard, argos_core::ColumnData::numeric(vec![1.0])).unwrap();
    });
    tick_off(&mut h);
    assert_eq!(h.state().status, TURNED_OFF);
    assert!(current(&h, graph));
    let other = project(&h).workbooks().next().unwrap().sheet().columns[3].id;
    edit(&mut h, |p| {
        p.column_mut(other).unwrap().set_cell_text(0, "7");
    });
    assert!(current(&h, graph), "a column the graph does not read");
    let before = picture(&h, graph);
    click_text(&mut h, "4.5");
    h.event(egui::Event::Text("45".to_string()));
    key(&mut h, egui::Key::Enter);
    assert_eq!(column(&h, "up"), [2.5, 45.0, 6.5, 8.5]);
    assert!(held(&h, graph));
    assert_eq!(picture(&h, graph), before, "the picture is the one drawn before");
    // Undo brings the drawn values back: nothing to note.
    h.state_mut().doc.undo();
    settle(&mut h);
    assert!(current(&h, graph));
    // Undo of the tick itself switches it on again.
    while project(&h).plots_wait {
        h.state_mut().doc.undo().expect("the tick is one step");
    }
    settle(&mut h);
    edit_cell(&mut h, "up", "40");
    assert!(current(&h, graph));
}

#[test]
fn exports_prints_and_copies_of_a_waiting_graph_use_the_current_data() {
    let (mut h, _, graph) = setup("hold-export");
    let old = argos_plot::render_svg(project(&h), graph).unwrap();
    tick_off(&mut h);
    edit_cell(&mut h, "up", "40");
    assert!(held(&h, graph));
    let waiting = project(&h).clone();
    let mut on = waiting.clone();
    on.plots_wait = false;
    let svg = argos_plot::render_svg(&waiting, graph).unwrap();
    assert_ne!(svg, old, "the new value is in it");
    assert_eq!(svg, argos_plot::render_svg(&on, graph).unwrap());
    assert_eq!(
        argos_plot::render_png(&waiting, graph, 150.0).unwrap(),
        argos_plot::render_png(&on, graph, 150.0).unwrap()
    );
    let layout = argos_plot::ExportLayout { margin: argos_plot::Margin::Auto, border_px: None };
    let size = argos_plot::ExportSize { ratio: Some(0.4), ..argos_plot::ExportSize::default() };
    let copy = |p: &Project| argos_plot::export_raster(p, graph, 300.0, size, layout).unwrap().rgba;
    assert!(copy(&waiting) == copy(&on), "Copy Page's picture");
    assert!(
        argos_plot::render_print_pdf(&waiting, graph).unwrap() == argos_plot::render_print_pdf(&on, graph).unwrap(),
        "what printing sends"
    );
    // The app's own Copy Page and Export Graphs while the window waits.
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::CopyPage(graph), &ctx);
    assert!(h.state().copied_page.is_some());
    let dir = data_file("hold-export-out").parent().unwrap().to_path_buf();
    let file = dir.join("app.svg");
    argos_plot::export_file_opts(
        h.state().doc.project(),
        graph,
        &file,
        300.0,
        argos_plot::ExportSize::default(),
        argos_plot::ExportLayout::default(),
        &argos_plot::RasterOptions::default(),
    )
    .unwrap();
    settle(&mut h);
    assert!(held(&h, graph), "none of this updates the window");
}

#[test]
fn a_press_on_a_waiting_graph_updates_it_and_the_drag_that_began_there_moves_its_legend() {
    let (mut h, _, graph) = setup("hold-drag");
    tick_off(&mut h);
    let legend = |h: &Harness<'static, ArgosApp>| project(h).graph(graph).unwrap().layers[0].legend.clone();
    let at = h.state().graphs[&graph].point_on(0, ObjectKind::Legend).expect("a legend");
    edit_cell(&mut h, "up", "40");
    assert!(held(&h, graph));
    let before = legend(&h);
    pause(&mut h);
    h.event(egui::Event::PointerMoved(at));
    h.step();
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.event(button(at, true));
    h.step();
    assert_eq!(h.state().workspace.active(), Some(graph));
    h.step();
    assert!(current(&h, graph), "drawn in the frame after the press");
    let to = at + egui::vec2(-80.0, 60.0);
    for k in 1..=4 {
        h.event(egui::Event::PointerMoved(at.lerp(to, k as f32 / 4.0)));
        h.step();
    }
    h.event(button(to, false));
    h.step();
    settle(&mut h);
    assert_ne!(legend(&h), before, "the drag moved the legend of the new picture");
    assert!(current(&h, graph));
}

/// Whether the last frame painted the wash of a waiting picture over `at`.
fn washed(h: &Harness<'static, ArgosApp>, at: egui::Pos2) -> bool {
    h.output().shapes.iter().any(
        |s| matches!(&s.shape, egui::Shape::Rect(r) if r.fill == WASH && r.rect.intersect(s.clip_rect).contains(at)),
    )
}

#[test]
fn a_waiting_picture_is_marked_all_over_not_only_under_the_note() {
    // Another window can lie over the strip; what shows of the old picture still carries a sign.
    let (mut h, _, graph) = setup("hold-wash");
    tick_off(&mut h);
    let low = h.state().graphs[&graph].point_on(0, ObjectKind::Legend).expect("a legend");
    assert!(!washed(&h, low));
    edit_cell(&mut h, "up", "40");
    assert!(held(&h, graph));
    assert!(!h.get_by_label(NOTE).rect().contains(low), "a place away from the note");
    assert!(washed(&h, low));
    key(&mut h, egui::Key::F5);
    assert!(current(&h, graph));
    assert!(!washed(&h, low));
}

#[test]
fn a_click_on_the_note_updates_the_graph() {
    let (mut h, _, graph) = setup("hold-note");
    tick_off(&mut h);
    edit_cell(&mut h, "up", "40");
    let at = h.get_by_label(NOTE).rect().center();
    click_at(&mut h, at);
    assert_eq!(h.state().active, Some(graph));
    assert!(current(&h, graph));
    // And stays current after another window is activated.
    click(&mut h, BOOK_TITLE);
    assert!(!noted(&h));
}

#[test]
fn f5_the_tick_and_changes_of_the_graph_or_its_window_draw_it_again() {
    let (mut h, _, graph) = setup("hold-again");
    tick_off(&mut h);
    let wait = |h: &mut Harness<'static, ArgosApp>, value: &str| {
        edit_cell(h, "up", value);
        assert!(held(h, graph));
    };
    wait(&mut h, "40");
    key(&mut h, egui::Key::F5);
    assert!(current(&h, graph), "F5");
    wait(&mut h, "41");
    tick_off_again(&mut h);
    assert!(current(&h, graph), "the tick is set again");
    tick_off(&mut h);
    wait(&mut h, "42");
    edit(&mut h, |p| p.graph_mut(graph).unwrap().layers[0].x_axis.title = Some("Time".into()));
    assert!(current(&h, graph), "the graph itself changed");
    wait(&mut h, "45");
    edit(&mut h, |p| p.graph_mut(graph).unwrap().layers[0].legend.text = Some("\\l(1) first".into()));
    assert!(current(&h, graph), "the legend's text changed");
    wait(&mut h, "43");
    menu(&mut h, "Window", "Tile Horizontally");
    assert!(current(&h, graph), "a new window size");
    let before = picture(&h, graph);
    edit(&mut h, |p| p.cycle_mask_color());
    assert!(current(&h, graph), "not data: drawn at once");
    assert_ne!(picture(&h, graph).0, before.0);
    // Held, further changes leave the note until the redraw.
    wait(&mut h, "44");
    edit(&mut h, |p| p.cycle_mask_color());
    assert!(held(&h, graph), "a mask colour change while waiting");
    edit(&mut h, |p| {
        p.add_workbook("Other");
    });
    click(&mut h, BOOK_TITLE);
    assert!(held(&h, graph), "an edit of nothing the graph reads");
}

fn tick_off_again(h: &mut Harness<'static, ArgosApp>) {
    menu(h, "View", "Actively Update Plots");
    assert!(!project(h).plots_wait);
}

#[test]
fn window_and_draft_view_wait_too_and_unchanged_data_is_not_drawn_every_frame() {
    for mode in [ViewMode::Window, ViewMode::Draft] {
        let (mut h, _, graph) = setup("hold-view");
        edit(&mut h, |p| p.set_view_mode(graph, mode));
        tick_off(&mut h);
        let before = picture(&h, graph);
        settle(&mut h);
        assert_eq!(picture(&h, graph), before, "{mode:?}");
        edit_cell(&mut h, "up", "40");
        assert!(held(&h, graph), "{mode:?}");
        settle(&mut h);
        assert_eq!(picture(&h, graph), before, "{mode:?}");
    }
}

#[test]
fn layout_pages_cell_graphs_and_graph_sheets_follow_while_the_window_waits() {
    let (mut h, book, graph) = setup("hold-others");
    let mut layout = None;
    edit(&mut h, |p| {
        let id = p.add_layout();
        p.layout_mut(id).unwrap().items.push(argos_core::layout_page::LayoutItem {
            content: argos_core::layout_page::LayoutContent::Graph { graph },
            x: 0.1,
            y: 0.1,
            w: 0.8,
            h: 0.8,
            holder: false,
        });
        layout = Some(id);
    });
    let layout = layout.unwrap();
    let column = id_of(&h, "t");
    edit(&mut h, |p| p.workbook_mut(book).unwrap().sheet_mut().set_cell_graph(column, 0, Some(graph)));
    menu(&mut h, "Window", "Tile Vertically");
    click(&mut h, BOOK_TITLE);
    tick_off(&mut h);
    edit_cell(&mut h, "up", "40");
    assert!(held(&h, graph));
    let revision = h.state().doc.revision();
    assert_eq!(h.state().books[&book].cell_graph_revision(graph), Some(revision), "the graph in the cell");
    assert_eq!(h.state().layouts[&layout].picture_revisions(), [revision], "the layout page");
    edit(&mut h, |p| {
        let b = p.workbook_mut(book).unwrap();
        b.active_sheet = b.add_graph_sheet(graph, "Graph1");
    });
    edit_cell(&mut h, "down", "3");
    assert!(held(&h, graph));
    let revision = h.state().doc.revision();
    let sheet = project(&h).workbook(book).unwrap().active_sheet;
    assert_eq!(h.state().books[&book].graph_sheet_revision(sheet), Some(revision), "the graph sheet");
}

#[test]
fn a_saved_project_keeps_the_setting_and_opens_with_current_graphs() {
    for name in ["kept.argos", "kept.opj"] {
        let (mut h, _, _) = setup("hold-save");
        tick_off(&mut h);
        edit_cell(&mut h, "up", "40");
        let dir = data_file("hold-save-out").parent().unwrap().to_path_buf();
        let path = dir.join(name);
        assert!(h.state_mut().save_to(path.clone()), "{}", h.state().status);
        let again = start(vec![path]);
        assert!(project(&again).plots_wait, "{name}: the tick is off");
        assert_eq!(column(&again, "up")[0], 40.0, "{name}");
        let graph = project(&again).graphs().next().unwrap().id;
        assert!(current(&again, graph), "{name}");
    }
}
