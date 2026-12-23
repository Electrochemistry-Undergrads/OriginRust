//! Plot > Statistics > 2D Kernel Density... (T782, graphing spec 38).

use super::*;
use argos_calc::kde2d::{Kde2dDensity, Kde2dMethod};
use argos_core::graph::{FieldKind, PlotKind};
use argos_core::kde2d::{Kde2dPoints, Kde2dStyle};

/// Selects column B and opens the window from the menu.
fn open(tag: &str) -> Harness<'static, ArgosApp> {
    let path = data_file(tag);
    let mut text = String::from("t,up\n");
    for i in 0..30 {
        text.push_str(&format!("{},{}\n", (i * 7 % 30) as f64 / 4.0, (i * 11 % 29) as f64 / 3.0));
    }
    std::fs::write(&path, text).unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Plot"]);
    not_toolbar(&h, "Statistics").into_iter().last().expect("the Statistics submenu").click();
    settle(&mut h);
    menu_path(&mut h, &["2D Kernel Density..."]);
    assert!(h.state().kde2d.is_some());
    h
}

/// The number box named `label`.
fn type_number(h: &mut Harness<'static, ArgosApp>, label: &str, text: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::SpinButton, label).click();
    settle(h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.to_string()));
    h.key_press(egui::Key::Tab);
    settle(h);
}

fn style(h: &Harness<'static, ArgosApp>) -> Kde2dStyle {
    let g = project(h).graphs().last().unwrap();
    assert_eq!(g.layers[0].plots[0].kind, PlotKind::Kde2d);
    g.layers[0].plots[0].decor.kde2d.unwrap()
}

#[test]
fn the_window_starts_with_origins_defaults_and_ok_makes_the_graph_in_one_undo_step() {
    let mut h = open("kde2d-defaults");
    let graphs = project(&h).graphs().count();
    assert!(h.query_by_label_contains("(N <= 30) lowest density points").is_some());
    // No points: there is nothing to rank, and the range is automatic.
    assert!(is_disabled(&h, "X Minimum") && is_disabled(&h, "Interpolate Density Points"));
    click(&mut h, "OK");
    assert!(h.state().kde2d.is_none());
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    assert_eq!(style(&h), Kde2dStyle::default());
    assert_eq!(project(&h).matrix_books().count(), 0);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graphs);
}

#[test]
fn every_setting_of_the_window_reaches_the_plot() {
    let mut h = open("kde2d-settings");
    h.get_by_value("Bivariate Kernel Density Estimator").click();
    settle(&mut h);
    click(&mut h, "Rule of Thumb");
    h.get_by_value("Exact Estimation").click();
    settle(&mut h);
    click(&mut h, "Binned Approximate Estimation");
    type_number(&mut h, "Number of Grid Points in X/Y", "50");
    type_number(&mut h, "Number of Points to Display", "7");
    click(&mut h, "Interpolate Density Points");
    h.get_by_role_and_label(egui::accesskit::Role::RadioButton, "Image").click();
    settle(&mut h);
    // The four Auto boxes are X Minimum, X Maximum, Y Minimum and Y Maximum.
    h.get_all_by_label("Auto").next().unwrap().click();
    settle(&mut h);
    type_number(&mut h, "X Minimum", "900");
    assert!(has_label(&h, "X Minimum must be below X Maximum."));
    assert!(is_disabled(&h, "OK"));
    type_number(&mut h, "X Minimum", "-3");
    click(&mut h, "Density Estimation Data in a new matrix book");
    click(&mut h, "OK");
    let s = style(&h);
    let wanted = Kde2dStyle {
        method: Kde2dMethod::RuleOfThumb,
        density: Kde2dDensity::Binned,
        grid: 50,
        x_min: Some(-3.0),
        points: Kde2dPoints::Lowest(7),
        interpolate: true,
        kind: FieldKind::Cells,
        fourth_root: true,
        ..Kde2dStyle::default()
    };
    assert_eq!(s, wanted);
    let book = project(&h).matrix_books().next().unwrap();
    assert_eq!((book.sheets[0].rows, book.sheets[0].cols, book.sheets[0].x_from), (50, 50, -3.0));
}

#[test]
fn all_shows_every_point_and_cancel_makes_nothing() {
    let mut h = open("kde2d-all");
    let graphs = project(&h).graphs().count();
    click(&mut h, "All");
    assert_eq!(h.state().kde2d.as_ref().unwrap().style.points, Kde2dPoints::All);
    assert!(is_disabled(&h, "Number of Points to Display"));
    click(&mut h, "All");
    assert_eq!(h.state().kde2d.as_ref().unwrap().style.points, Kde2dPoints::Lowest(0));
    click(&mut h, "Cancel");
    assert!(h.state().kde2d.is_none());
    assert_eq!(project(&h).graphs().count(), graphs);
}

#[test]
fn plot_details_changes_the_settings_and_the_look_of_the_points() {
    let mut h = open("kde2d-details");
    click(&mut h, "OK");
    let graph = project(&h).graphs().last().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::GraphProperties { graph, layer: 0, tab: PropsTab::Plots, plot: Some(0) }, &ctx);
    settle(&mut h);
    click(&mut h, "Symbol");
    assert!(has_label(&h, "Edge Thickness"));
    click(&mut h, "Density");
    type_number(&mut h, "Number of Points to Display", "4");
    click(&mut h, "Color by the 4th root of the density");
    click(&mut h, "Color Scale");
    click(&mut h, "OK");
    let wanted =
        Kde2dStyle { points: Kde2dPoints::Lowest(4), fourth_root: true, scale: false, ..Kde2dStyle::default() };
    assert_eq!(style(&h), wanted);
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert_eq!(style(&h), Kde2dStyle::default());
}

#[test]
fn columns_without_a_density_are_refused_with_the_reason() {
    let path = data_file("kde2d-flat");
    std::fs::write(&path, "t,flat,up\n1,2,1\n2,2,3\n3,2,2\n").unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let cols: Vec<_> = project(&h).workbook(book).unwrap().sheet().columns.iter().map(|c| c.id).collect();
    let ctx = h.ctx.clone();
    let plot = |columns| Action::PlotColumns { book, columns, template: argos_core::template::Template::Kde2d };
    h.state_mut().apply(plot(vec![cols[1], cols[2]]), &ctx);
    settle(&mut h);
    assert!(h.state().kde2d.is_none(), "two Y columns");
    h.state_mut().apply(plot(vec![cols[1]]), &ctx);
    settle(&mut h);
    assert!(h.state().kde2d.is_none());
    assert!(h.query_by_label_contains("Y values that differ").is_some());
}
