//! Gadgets > Rise Time (T138, T788; graphing.md "Rise Time gadget").

use super::*;
use crate::gadget::{GadgetKind, Integrator};
use argos_calc::risetime::{LevelMethod, StepDirection};

type App = Harness<'static, ArgosApp>;

/// A graph of two curves over t = 0, 0.1 ... 12: "v" rises from 0 to 10 between t = 2 and 4 and falls back between 8 and
/// 9, "w" rises from 1 to 5 between 3 and 5 and stays. Opened from the menu; the settings window is still there.
fn open_steps(tag: &str) -> (App, WindowId) {
    let mut text = String::from("t,v,w\n");
    for i in 0..=120 {
        let t = f64::from(i) / 10.0;
        let v = (10.0 * (t - 2.0) / 2.0).clamp(0.0, 10.0) - (10.0 * (t - 8.0)).clamp(0.0, 10.0);
        let w = 1.0 + (2.0 * (t - 3.0)).clamp(0.0, 4.0);
        text.push_str(&format!("{t},{v},{w}\n"));
    }
    open_text(tag, &text)
}

/// A graph of the CSV `text` with the gadget opened from the menu; the settings window is still there.
fn open_text(tag: &str, text: &str) -> (App, WindowId) {
    let mut h = start(vec![csv_file(&format!("rise-{tag}"), tag, text)]);
    show_window(&mut h, &format!("Graph1 - {tag}"));
    menu(&mut h, "Gadgets", "Rise Time...");
    let graph = graph(&h).id;
    (h, graph)
}

fn gadget(h: &App, graph: WindowId) -> Integrator {
    h.state().graphs[&graph].gadget.expect("the gadget is open")
}

fn set_range(h: &mut App, graph: WindowId, x0: f64, x1: f64) {
    let g = h.state_mut().graphs.get_mut(&graph).unwrap().gadget.as_mut().unwrap();
    (g.x0, g.x1) = (x0, x1);
    settle(h);
}

fn gadget_menu(h: &mut App, graph: WindowId, entry: &str) {
    // A new report workbook may lie over the graph.
    h.state_mut().focus(graph);
    settle(h);
    pause(h);
    let range = h.state().graphs[&graph].gadget_rect.expect("the gadget is drawn");
    right_click_at(h, range.center());
    click(h, entry);
}

fn result(h: &App, graph: WindowId) -> argos_calc::risetime::RiseTime {
    let g = gadget(h, graph);
    let (x, y) = crate::gadget::gadget_xy(project(h), graph, g.layer, g.plot).unwrap();
    g.rise(&x, &y).unwrap()
}

#[test]
fn the_rise_time_gadget_measures_the_step_inside_its_range() {
    let (mut h, graph) = open_steps("open");
    // Origin shows the settings first; OK leaves the gadget.
    assert!(has_label(&h, "ROI Box") && has_label(&h, "Advanced"), "the settings window");
    click(&mut h, "OK");
    assert!(!has_label(&h, "ROI Box"));
    let g = gadget(&h, graph);
    assert_eq!(g.kind, GadgetKind::RiseTime);
    assert_eq!(g.rise, crate::gadget_rise::RiseSettings::default());
    // 10 % at t = 2.2, 90 % at 3.8.
    set_range(&mut h, graph, 0.0, 6.0);
    let r = result(&h, graph);
    assert!(r.rising && (r.time - 1.6).abs() < 1e-9 && (r.x_low - 2.2).abs() < 1e-9, "{r:?}");
    // The other side of the pulse is a fall without any setting.
    set_range(&mut h, graph, 6.0, 12.0);
    let r = result(&h, graph);
    assert!(!r.rising && (r.time - 0.8).abs() < 1e-9 && (r.x_low - 8.9).abs() < 1e-9, "{r:?}");
    // Cancel of the first window leaves no gadget.
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    menu(&mut h, "Gadgets", "Rise Time...");
    click(&mut h, "Cancel");
    assert!(h.state().graphs[&graph].gadget.is_none());
}

#[test]
fn the_preferences_set_the_tool_the_method_and_the_levels() {
    let (mut h, graph) = open_steps("prefs");
    click(&mut h, "OK");
    set_range(&mut h, graph, 0.0, 6.0);
    gadget_menu(&mut h, graph, "Preferences...");
    h.get_by_value("Linear Search").click();
    settle(&mut h);
    click(&mut h, "Histogram");
    h.get_by_value("Auto (Rise or Fall)").click();
    settle(&mut h);
    click(&mut h, "Fall Time");
    assert!(has_label(&h, "Fall Range"), "the tab follows the tool");
    // Quantities: the noise level is off by default, the velocity too.
    click(&mut h, "Quantities");
    click(&mut h, "Fall Velocity(Velocity)");
    // The levels: Auto off gives a number to type, from the one found.
    click(&mut h, "Fall Range");
    h.get_all_by_label("Auto").next().unwrap().click();
    settle(&mut h);
    click(&mut h, "Display on Graph");
    click(&mut h, "Fall Time");
    click(&mut h, "Advanced");
    assert!(is_disabled(&h, "Smooth Points") && !is_disabled(&h, "Number of Bins"), "Histogram has bins");
    click(&mut h, "OK");
    let g = gadget(&h, graph);
    assert_eq!((g.rise.options.method, g.rise.options.direction), (LevelMethod::Histogram, StepDirection::Fall));
    assert!(g.rise.options.high.is_some() && g.rise.options.low.is_none());
    assert!(g.rise.time_lines && g.rise.quantities.iter().filter(|q| **q).count() == 9);
    // No fall in 0 .. 6; in 6 .. 12 there is one.
    let (x, y) = crate::gadget::gadget_xy(project(&h), graph, 0, 0).unwrap();
    assert!(g.rise(&x, &y).is_err());
    // A window with a mistake stays open; Cancel changes nothing.
    gadget_menu(&mut h, graph, "Preferences...");
    h.state_mut().rise_prefs.as_mut().unwrap().settings.options.from = 95.0;
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().rise_prefs.is_some() && h.state().status.contains("From (%)"), "{}", h.state().status);
    click(&mut h, "Cancel");
    assert_eq!(gadget(&h, graph), g);
}

#[test]
fn new_output_appends_the_chosen_quantities_to_the_sheet_and_the_results_log() {
    let (mut h, graph) = open_steps("output");
    click(&mut h, "OK");
    set_range(&mut h, graph, 0.0, 6.0);
    gadget_menu(&mut h, graph, "New Output");
    set_range(&mut h, graph, 6.0, 12.0);
    // "w" is flat from 6 on: one row more, and a message for the other curve.
    gadget_menu(&mut h, graph, "New Output for All Curves (N)");
    assert!(h.state().status.contains("no output for w: no step"), "{}", h.state().status);
    let name = format!("{}-QkRiseTime", project(&h).graph(graph).unwrap().name);
    let sheet = |h: &App| {
        let book = project(h).workbooks().find(|b| b.long_name == name).expect("the report workbook");
        assert_eq!(book.sheets[0].name, "Result");
        book.sheets[0].clone()
    };
    let s = sheet(&h);
    let names: Vec<&str> = s.columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Dataset Identifier",
            "Low State Level(VMin)",
            "High State Level(VMax)",
            "Low Reference Level(VrefMin)",
            "High Reference Level(VrefMax)",
            "Time at Low Reference Level(T1)",
            "Time at High Reference Level(T2)",
            "Rise Time(dT)",
            "Fall Time(dT)",
        ]
    );
    assert_eq!(s.columns[0].text().unwrap(), ["v", "v"]);
    let number = |c: usize, r: usize| s.columns[c].numeric().unwrap()[r];
    assert!((number(5, 0) - 2.2).abs() < 1e-9 && (number(5, 1) - 8.9).abs() < 1e-9);
    assert!((number(7, 0) - 1.6).abs() < 1e-9 && number(7, 1).is_nan(), "a fall has no rise time");
    assert!(number(8, 0).is_nan() && (number(8, 1) - 0.8).abs() < 1e-9);
    // The Results Log has the layout Origin prints.
    let log = &h.state().logs.results;
    assert_eq!(
        (log.len(), log[0].title.as_str(), log[1].title.as_str()),
        (2, "Results of Rise Time", "Results of Fall Time")
    );
    assert!(log[0].lines[0].starts_with("  Dataset Identifier ") && log[0].lines[0].ends_with(" v"));
    assert!(log[0].lines.last().unwrap().starts_with("  Rise Time(dT) ") && log[0].lines[7].ends_with(" 1.6"));
    // Both curves over the whole width; undo takes the rows away.
    set_range(&mut h, graph, 0.0, 6.0);
    gadget_menu(&mut h, graph, "New Output for All Layers (L)");
    assert_eq!(sheet(&h).columns[0].text().unwrap(), ["v", "v", "v", "w"]);
    assert!((sheet(&h).columns[7].numeric().unwrap()[3] - 1.6).abs() < 1e-9, "1 to 5 over t = 3 to 5");
    assert_eq!(h.state().doc.undo_label(), Some("Rise Time"));
    h.state_mut().doc.undo();
    settle(&mut h);
    assert_eq!(sheet(&h).columns[0].text().unwrap().len(), 2);
}

#[test]
fn the_menu_changes_the_data_fixes_the_range_and_goes_to_the_report() {
    let (mut h, graph) = open_steps("menu");
    click(&mut h, "OK");
    set_range(&mut h, graph, 1.0, 6.0);
    let range = h.state().graphs[&graph].gadget_rect.unwrap();
    right_click_at(&mut h, range.center());
    assert!(is_disabled(&h, "Go to Report Worksheet"), "no report yet");
    click(&mut h, "Change Data \u{23f5}");
    click(&mut h, "Plot(2): w");
    assert_eq!(gadget(&h, graph).plot, 1);
    assert!((result(&h, graph).high - 5.0).abs() < 1e-9);
    gadget_menu(&mut h, graph, "Fix ROI Position");
    let before = gadget(&h, graph);
    drag(&mut h, range.center(), range.center() + egui::vec2(30.0, 0.0));
    assert_eq!(gadget(&h, graph), before, "a fixed range does not move");
    gadget_menu(&mut h, graph, "\u{2713} Fix ROI Position");
    drag(&mut h, range.center(), range.center() + egui::vec2(30.0, 0.0));
    assert!(gadget(&h, graph).x0 > before.x0);
    gadget_menu(&mut h, graph, "Expand to Full Plot(s) Range");
    let g = gadget(&h, graph);
    assert!(g.x0 < 0.0 && g.x1 > 12.0);
    gadget_menu(&mut h, graph, "New Output");
    let book = crate::gadget_rise::report_book(project(&h), graph).unwrap();
    gadget_menu(&mut h, graph, "Go to Report Worksheet");
    assert_eq!(h.state().workspace.active(), Some(book));
}

#[test]
fn times_on_a_date_axis_are_written_as_dates() {
    // Every hour from 2024-01-01; from 0 at 05:00 to 10 at 15:00, so 10 % at 06:00 and 90 % at 14:00.
    let mut text = String::from("t,v\n");
    for i in 0..48 {
        let v = (f64::from(i) - 5.0).clamp(0.0, 10.0);
        text.push_str(&format!("2024-01-{:02} {:02}:00:00,{v}\n", 1 + i / 24, i % 24));
    }
    let (mut h, graph) = open_text("dates", &text);
    click(&mut h, "OK");
    gadget_menu(&mut h, graph, "Expand to Full Plot(s) Range");
    gadget_menu(&mut h, graph, "New Output");
    let lines = &h.state().logs.results[0].lines;
    let shown = |start: &str| lines.iter().find(|l| l.contains(start)).unwrap().clone();
    assert!(shown("(T1)").ends_with(" 2024-01-01 06:00:00.000"), "{lines:?}");
    assert!(shown("(T2)").ends_with(" 2024-01-01 14:00:00.000"), "{lines:?}");
    assert!(shown("(dT)").ends_with(" 0.33333"), "the distance stays a number of days: {lines:?}");
    let book = crate::gadget_rise::report_book(project(&h), graph).unwrap();
    let sheet = &project(&h).workbook(book).unwrap().sheets[0];
    assert_eq!(sheet.columns[5].shown_text(0), "2024-01-01 06:00:00.000");
    assert_eq!(sheet.columns[6].shown_text(0), "2024-01-01 14:00:00.000");
    assert!(!sheet.columns[7].format.is_date_time());
}

#[test]
fn the_window_follows_the_range_on_the_graph() {
    let (mut h, graph) = open_steps("follow");
    let before = gadget(&h, graph);
    let range = h.state().graphs[&graph].gadget_rect.unwrap();
    // The window lies over the right part of the range.
    let grab = egui::pos2(range.left() + 20.0, range.bottom() - 20.0);
    drag(&mut h, grab, grab + egui::vec2(40.0, 0.0));
    let moved = gadget(&h, graph);
    assert!(moved.x0 > before.x0 && moved.x1 > before.x1, "{before:?} {moved:?}");
    let p = h.state().rise_prefs.unwrap();
    assert_eq!((p.from, p.to), (moved.x0, moved.x1), "the window shows the new range");
    // A number typed in the window stays until the range moves again.
    h.state_mut().rise_prefs.as_mut().unwrap().to = 6.5;
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!((gadget(&h, graph).x0, gadget(&h, graph).x1), (moved.x0, 6.5));
    // Fix ROI Position chosen while the window is open.
    gadget_menu(&mut h, graph, "Preferences...");
    h.state_mut().graphs.get_mut(&graph).unwrap().gadget.as_mut().unwrap().rise.fixed = true;
    settle(&mut h);
    click(&mut h, "OK");
    assert!(gadget(&h, graph).rise.fixed);
}

#[test]
fn new_output_finds_the_sheet_result_by_its_name() {
    let (mut h, graph) = open_steps("sheets");
    click(&mut h, "OK");
    set_range(&mut h, graph, 0.0, 6.0);
    gadget_menu(&mut h, graph, "New Output");
    let book = crate::gadget_rise::report_book(project(&h), graph).unwrap();
    h.state_mut().doc.apply("test", |p| {
        let b = p.workbook_mut(book).unwrap();
        b.sheets.insert(0, argos_core::Worksheet::new("Mine"));
        b.active_sheet = 0;
    });
    settle(&mut h);
    gadget_menu(&mut h, graph, "New Output");
    let sheets = |h: &App| -> Vec<(String, usize, usize)> {
        let b = project(h).workbook(book).unwrap();
        b.sheets
            .iter()
            .map(|s| (s.name.clone(), s.columns.len(), s.columns.first().map_or(0, |c| c.data.len())))
            .collect()
    };
    assert_eq!(sheets(&h), [("Mine".to_string(), 0, 0), ("Result".to_string(), 8, 2)]);
    gadget_menu(&mut h, graph, "Go to Report Worksheet");
    let shown = project(&h).workbook(book).unwrap().active_sheet;
    assert_eq!((h.state().workspace.active(), shown), (Some(book), 1), "the report itself, not the sheet before it");
    // A renamed sheet is the user's: the next output makes a new one.
    h.state_mut().doc.apply("test", |p| p.workbook_mut(book).unwrap().sheets[1].name = "Kept".to_string());
    settle(&mut h);
    gadget_menu(&mut h, graph, "New Output");
    assert_eq!(sheets(&h), [("Mine".to_string(), 0, 0), ("Kept".to_string(), 8, 2), ("Result".to_string(), 8, 1)]);
}
