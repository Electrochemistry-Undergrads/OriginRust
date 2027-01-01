//! Graph > Add Function Graph... (T119, graphing spec "Add Function Graph").

use super::*;
use argos_core::graph::PlotKind;

#[test]
fn the_function_curve_goes_into_the_active_layer() {
    let mut h = start(vec![data_file("function-graph")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let ctx = h.ctx.clone();
    let cols: Vec<_> = project(&h).workbook(book).unwrap().sheet().columns.iter().map(|c| c.id).collect();
    h.state_mut().apply(
        Action::PlotColumns { book, columns: vec![cols[1]], template: argos_core::template::Template::Line },
        &ctx,
    );
    settle(&mut h);
    let graph = project(&h).graphs().last().unwrap().id;
    h.state_mut().apply(Action::AddFunctionGraph { graph, layer: 0 }, &ctx);
    settle(&mut h);
    assert!(h.query_by_label("y(x) =").is_some());
    // Origin's Auto From/To (T322): the window starts over the range the layer's X axis shows.
    let geom = argos_plot::layout_geometry(project(&h), graph).unwrap()[0].clone();
    let (from, to) = (geom.x.min, geom.x.max);
    {
        let d = h.state_mut().function_graph.as_mut().unwrap();
        assert_eq!((d.from, d.to, d.points), (from, to, 100));
        d.expr = "2*x".into();
        d.kind = PlotKind::LineSymbol;
    }
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().function_graph.is_none());
    let plots = &project(&h).graph(graph).unwrap().layers[0].plots;
    assert_eq!(plots.len(), 2);
    assert_eq!(plots[1].kind, PlotKind::LineSymbol, "the Plot Type chosen");
    let ys = project(&h).numeric(plots[1].y).unwrap().to_vec();
    assert_eq!(ys.len(), 100);
    assert!((ys[ys.len() - 1] - 2.0 * to).abs() < 1e-9);
}

#[test]
fn file_new_function_plot_makes_its_graph_on_ok_in_one_undo_step() {
    let mut h = start(Vec::new());
    menu_path(&mut h, &["File", "New", "Function Plot"]);
    assert!(h.query_by_label("y(x) =").is_some(), "the function window is open");
    assert_eq!(project(&h).graphs().count(), 0, "no graph before OK");
    // Cancel makes nothing.
    h.get_by_label("Cancel").click();
    settle(&mut h);
    assert!(h.state().function_graph.is_none());
    assert_eq!(project(&h).graphs().count(), 0);
    menu_path(&mut h, &["File", "New", "Function Plot"]);
    h.state_mut().function_graph.as_mut().unwrap().expr = "x*x".into();
    h.get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("New function plot"));
    let g = project(&h).graphs().next().expect("a new graph").clone();
    assert_eq!(g.layers[0].plots.len(), 1);
    assert_eq!(g.layers[0].plots[0].kind, PlotKind::Line);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), 0, "one undo step takes the graph and its function away");
}

#[test]
fn graph_slicer_shows_the_ticked_values_in_one_undo_step() {
    // T406: Graph > Graph Slicer... on a line of Y whose sheet has a group column.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut graph = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| {
        let b = p.add_workbook("");
        let groups = ["a", "b", "a", "c"].iter().map(|s| s.to_string()).collect();
        p.add_column(b, 0, argos_core::Designation::Y, argos_core::ColumnData::text(groups)).unwrap();
        let y = p
            .add_column(b, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0]))
            .unwrap();
        graph = p.plot_columns(argos_core::template::Template::Line, &[y]).unwrap();
    });
    settle(&mut h);
    h.state_mut().apply(Action::GraphSlicer { graph }, &ctx);
    settle(&mut h);
    {
        let d = h.state_mut().graph_slicer.as_mut().expect("the slicer window");
        let names: Vec<&str> = d.values.iter().map(|v| v.0.as_str()).collect();
        assert_eq!(names, ["a", "b", "c"], "the text column is chosen first");
        d.values[1].1 = false;
    }
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().graph_slicer.is_none());
    assert_eq!(h.state().doc.undo_label(), Some("Graph Slicer"));
    let s = project(&h).graph(graph).unwrap().slicer.clone().expect("a slicer");
    assert_eq!(s.values, ["a", "c"]);
    // Extract (T444): the shown rows go to a new workbook, which becomes active.
    let books = project(&h).workbooks().count();
    h.state_mut().apply(Action::GraphSlicer { graph }, &ctx);
    settle(&mut h);
    h.get_by_label("Extract").click();
    settle(&mut h);
    assert_eq!(project(&h).workbooks().count(), books + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Extract Slice"));
    let new_book = project(&h).workbooks().last().unwrap();
    assert_eq!(new_book.sheets[0].row_count(), 3, "a, a, c");
    // Remove Slicer clears it.
    h.state_mut().apply(Action::GraphSlicer { graph }, &ctx);
    settle(&mut h);
    h.get_by_label("Remove Slicer").click();
    settle(&mut h);
    assert!(project(&h).graph(graph).unwrap().slicer.is_none());
}

#[test]
fn graph_slicer_takes_a_second_slicer_column() {
    // T487: group a/b and site x/y; Add Slicer Column, untick site x: group a at site y shows
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut graph = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| {
        let b = p.add_workbook("");
        let text = |v: &[&str]| argos_core::ColumnData::text(v.iter().map(|s| s.to_string()).collect());
        p.add_column(b, 0, argos_core::Designation::Y, text(&["a", "a", "b", "a"])).unwrap();
        p.add_column(b, 0, argos_core::Designation::Y, text(&["x", "y", "y", "y"])).unwrap();
        let y = p
            .add_column(b, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0]))
            .unwrap();
        graph = p.plot_columns(argos_core::template::Template::Line, &[y]).unwrap();
    });
    settle(&mut h);
    h.state_mut().apply(Action::GraphSlicer { graph }, &ctx);
    settle(&mut h);
    h.state_mut().graph_slicer.as_mut().unwrap().values[1].1 = false; // group b
    h.get_by_label("Add Slicer Column").click();
    settle(&mut h);
    {
        let d = h.state_mut().graph_slicer.as_mut().unwrap();
        assert_eq!(d.more.len(), 1, "the next column of the sheet");
        let names: Vec<&str> = d.more[0].1.iter().map(|v| v.0.as_str()).collect();
        assert_eq!(names, ["x", "y"]);
        d.more[0].1[0].1 = false; // site x
    }
    h.get_by_label("OK").click();
    settle(&mut h);
    let s = project(&h).graph(graph).unwrap().slicer.clone().expect("a slicer");
    assert_eq!(
        (s.values.clone(), s.more.len(), s.more[0].values.clone()),
        (vec!["a".to_string()], 1, vec!["y".to_string()])
    );
    assert_eq!((0..4).map(|r| s.filter.passes(r)).collect::<Vec<_>>(), [false, true, false, true]);
    // reopening shows the second column with its ticks
    h.state_mut().apply(Action::GraphSlicer { graph }, &ctx);
    settle(&mut h);
    let d = h.state().graph_slicer.as_ref().unwrap();
    assert_eq!(d.more.len(), 1);
    assert_eq!(d.more[0].1.iter().filter(|v| v.1).count(), 1);
}

#[test]
fn browser_graph_steps_through_the_columns_from_the_bar() {
    // T410: Graph > Browser Graph... on a line of the middle of three Y columns, then Next and Previous.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut graph = argos_core::WindowId(0);
    let mut ys = Vec::new();
    h.state_mut().doc.apply("data", |p| {
        let b = p.add_workbook("");
        for k in 0..3 {
            let v = vec![k as f64, k as f64 + 1.0];
            ys.push(p.add_column(b, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(v)).unwrap());
        }
        graph = p.plot_columns(argos_core::template::Template::Line, &[ys[1]]).unwrap();
    });
    settle(&mut h);
    h.state_mut().apply(Action::BrowserGraph { graph, layer: 0 }, &ctx);
    settle(&mut h);
    assert!(h.state().browser_graph.is_some(), "the browser window");
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().browser_graph.is_none());
    assert_eq!(h.state().doc.undo_label(), Some("Browser Graph"));
    assert_eq!(project(&h).graph(graph).unwrap().browser.as_ref().unwrap().items.len(), 3);
    h.get_by_label("Next").click();
    settle(&mut h);
    assert_eq!(project(&h).graph(graph).unwrap().layers[0].plots[0].y, ys[2]);
    h.get_by_label("Previous").click();
    settle(&mut h);
    h.get_by_label("Previous").click();
    settle(&mut h);
    assert_eq!(project(&h).graph(graph).unwrap().layers[0].plots[0].y, ys[0]);
    // The steps make one undo step: one Undo goes back to the dataset the browser started on.
    assert_eq!(h.state().doc.undo_label(), Some("Browse Graph"));
    h.state_mut().doc.undo();
    assert_eq!(project(&h).graph(graph).unwrap().layers[0].plots[0].y, ys[1]);
}

#[test]
fn browser_graph_jumps_to_a_dataset_from_the_list() {
    // T410: the list beside the bar jumps straight from the first of five Y columns to the fifth.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut graph = argos_core::WindowId(0);
    let mut ys = Vec::new();
    h.state_mut().doc.apply("data", |p| {
        let b = p.add_workbook("");
        for k in 0..5 {
            let v = vec![k as f64, k as f64 + 1.0];
            let y = p.add_column(b, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(v)).unwrap();
            p.column_mut(y).unwrap().short_name = format!("C{}", k + 1);
            ys.push(y);
        }
        graph = p.plot_columns(argos_core::template::Template::Line, &[ys[0]]).unwrap();
    });
    settle(&mut h);
    h.state_mut().apply(Action::BrowserGraph { graph, layer: 0 }, &ctx);
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Browser Graph"));
    // The list shows the dataset in use; its items are numbered.
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("C1")).click();
    settle(&mut h);
    h.get_by_label("5: C5").click();
    settle(&mut h);
    let plot = |h: &Harness<'static, ArgosApp>| project(h).graph(graph).unwrap().layers[0].plots[0].y;
    assert_eq!(plot(&h), ys[4]);
    assert_eq!(project(&h).graph(graph).unwrap().browser.as_ref().unwrap().current, 4);
    assert_eq!(h.state().doc.undo_label(), Some("Browse Graph"));
    assert!(is_disabled(&h, "Next"));
    h.get_by_label("Previous").click();
    settle(&mut h);
    assert_eq!(plot(&h), ys[3]);
    // One Undo takes back the jump and the Previous after it: they are one step, and the step below is the browser's
    // creation. The dataset the browser started on is shown again, and the browser is still there.
    h.state_mut().doc.undo();
    settle(&mut h);
    assert_eq!(plot(&h), ys[0]);
    assert_eq!(project(&h).graph(graph).unwrap().browser.as_ref().unwrap().current, 0);
    assert_eq!(h.state().doc.undo_label(), Some("Browser Graph"));
}

#[test]
fn browser_graph_list_follows_a_column_added_to_the_sheet() {
    // T410: a column added after the browser was made joins the list at once, with its number.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut graph = argos_core::WindowId(0);
    let mut book = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| {
        book = p.add_workbook("");
        for k in 0..3 {
            let v = vec![k as f64, k as f64 + 1.0];
            let y = p.add_column(book, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(v)).unwrap();
            p.column_mut(y).unwrap().short_name = format!("C{}", k + 1);
        }
        let first = p.workbook(book).unwrap().sheet().columns[0].id;
        graph = p.plot_columns(argos_core::template::Template::Line, &[first]).unwrap();
    });
    settle(&mut h);
    h.state_mut().apply(Action::BrowserGraph { graph, layer: 0 }, &ctx);
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    h.state_mut().doc.apply("added", |p| {
        let y =
            p.add_column(book, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(vec![9.0, 9.0])).unwrap();
        p.column_mut(y).unwrap().short_name = "C4".into();
    });
    settle(&mut h);
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("C1")).click();
    settle(&mut h);
    assert!(h.query_by_label("4: C4").is_some(), "the list has the added column");
    h.key_press(egui::Key::Escape);
    settle(&mut h);
}

#[test]
fn time_series_explorer_steps_and_plays_from_the_bar() {
    // T416: a Time Series Explorer of 50 points; Next, Previous, then Play and Pause.
    let mut h = start(Vec::new());
    let mut graph = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| {
        let b = p.add_workbook("");
        let v = (0..50).map(|i| f64::from(i).sin()).collect();
        let y = p.add_column(b, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(v)).unwrap();
        graph = p.plot_columns(argos_core::template::Template::TimeSeriesExplorer, &[y]).unwrap();
    });
    settle(&mut h);
    let current = |h: &Harness<'static, ArgosApp>| project(h).graph(graph).unwrap().explorer.unwrap().current;
    h.get_by_label("Next").click();
    settle(&mut h);
    h.get_by_label("Next").click();
    settle(&mut h);
    assert_eq!(current(&h), 2);
    h.get_by_label("Previous").click();
    settle(&mut h);
    assert_eq!(current(&h), 1);
    assert_eq!(h.state().doc.undo_label(), Some("Explore Interval"));
    h.get_by_label("Play").click();
    settle(&mut h);
    h.get_by_label("Pause").click();
    settle(&mut h);
    assert!(h.query_by_label("Play").is_some(), "paused");
    // By length (T453): a tenth of the X extent to start with (49 / 10 over rows 1..50).
    h.get_by_label("By length").click();
    settle(&mut h);
    let e = project(&h).graph(graph).unwrap().explorer.unwrap();
    assert!((e.length.unwrap() - 4.9).abs() < 1e-9 && e.intervals == 10, "{e:?}");
    // Rescale Y (T488): one undo step
    h.get_by_label("Rescale Y").click();
    settle(&mut h);
    assert!(project(&h).graph(graph).unwrap().explorer.unwrap().rescale_y);
    assert_eq!(h.state().doc.undo_label(), Some("Explorer Rescale Y"));
}

/// The 50-point Time Series Explorer of the tests below.
fn explorer_of_50_points(h: &mut Harness<'static, ArgosApp>) -> argos_core::WindowId {
    let mut graph = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| {
        let b = p.add_workbook("");
        let v = (0..50).map(|i| f64::from(i).sin()).collect();
        let y = p.add_column(b, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(v)).unwrap();
        graph = p.plot_columns(argos_core::template::Template::TimeSeriesExplorer, &[y]).unwrap();
    });
    settle(h);
    graph
}

#[test]
fn a_click_in_the_upper_layer_shows_its_interval() {
    // T416: a click in the upper layer shows the interval at its X, in one undo step with the bar's steps.
    let mut h = start(Vec::new());
    let graph = explorer_of_50_points(&mut h);
    let current = |h: &Harness<'static, ArgosApp>| project(h).graph(graph).unwrap().explorer.unwrap().current;
    let frame = argos_plot::layout_geometry(project(&h), graph).unwrap()[0].frame;
    // Near the top of the frame, at a fraction of its width.
    let at = |h: &Harness<'static, ArgosApp>, fx: f64| {
        graph_ui(h).page_point(frame.x + frame.w * fx, frame.y + frame.h * 0.1).unwrap()
    };
    let p75 = at(&h, 0.75);
    click_at(&mut h, p75);
    settle(&mut h);
    assert_eq!(current(&h), 7);
    assert_eq!(h.state().doc.undo_label(), Some("Explore Interval"));
    // A second click in the same layer (already active) shows its interval too.
    let p25 = at(&h, 0.25);
    click_at(&mut h, p25);
    settle(&mut h);
    assert_eq!(current(&h), 2);
    // Both clicks are one undo step.
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(current(&h), 0);
    // With another tool on (the data reader) the click is not an interval's.
    h.state_mut().graphs.values_mut().next().unwrap().reader = true;
    settle(&mut h);
    let p90 = at(&h, 0.9);
    click_at(&mut h, p90);
    settle(&mut h);
    assert_eq!(current(&h), 0, "the undo left interval 0, the click did not move it");
    // The Text tool switches itself off with its click: that click opens the text window and nothing else.
    let g = h.state_mut().graphs.values_mut().next().unwrap();
    (g.reader, g.text_tool) = (false, true);
    settle(&mut h);
    let revision = h.state().doc.revision();
    click_at(&mut h, p75);
    settle(&mut h);
    assert!(h.state().text_dialog.is_some(), "the text window is open");
    assert_eq!(current(&h), 0);
    assert_eq!(h.state().doc.revision(), revision, "no undo step");
}

#[test]
fn explorer_plays_at_the_chosen_speed() {
    // T416: the seconds each interval shows while playing; the default is one second.
    let mut h = start(Vec::new());
    let graph = explorer_of_50_points(&mut h);
    let current = |h: &Harness<'static, ArgosApp>| project(h).graph(graph).unwrap().explorer.unwrap().current;
    let secs = |h: &mut Harness<'static, ArgosApp>, s: Option<f64>| {
        h.state_mut().graphs.values_mut().next().unwrap().explorer_secs = s;
    };
    // Tenth of a second: the next interval comes within 0.4 s of harness time (steps of 0.02 s).
    secs(&mut h, Some(0.1));
    h.get_by_label("Play").click();
    let mut steps = 0;
    while current(&h) == 0 && steps < 20 {
        h.run_steps(1);
        steps += 1;
    }
    assert_eq!(current(&h), 1);
    h.get_by_label("Pause").click();
    settle(&mut h);
    // The default: the same 0.4 s of harness time does not reach the next interval.
    secs(&mut h, None);
    h.get_by_label("Play").click();
    h.run_steps(20);
    assert_eq!(current(&h), 1);
    h.get_by_label("Pause").click();
    settle(&mut h);
}

#[test]
fn playback_stops_when_the_graph_window_is_closed() {
    // T416: a closed graph is not drawn, so its playback stops; opened again it shows its interval, paused.
    let mut h = start(Vec::new());
    let graph = explorer_of_50_points(&mut h);
    let ctx = h.ctx.clone();
    let current = |h: &Harness<'static, ArgosApp>| project(h).graph(graph).unwrap().explorer.unwrap().current;
    h.get_by_label("Play").click();
    settle(&mut h);
    h.state_mut().apply(Action::HideWindow(graph), &ctx);
    settle(&mut h);
    let before = current(&h);
    h.run_steps(60);
    h.state_mut().apply(Action::Focus(graph), &ctx);
    settle(&mut h);
    assert!(h.query_by_label("Play").is_some(), "paused: the window says Play");
    assert_eq!(current(&h), before, "the interval it was on");
}

#[test]
fn a_click_puts_a_band_dragged_by_hand_back_on_its_interval() {
    // T416: the band dragged off its interval; a click on the interval it shows, 0, puts it back.
    let mut h = start(Vec::new());
    let graph = explorer_of_50_points(&mut h);
    let frame = argos_plot::layout_geometry(project(&h), graph).unwrap()[0].frame;
    let zoom = project(&h).graph(graph).unwrap().layers[1].zoom.unwrap();
    h.state_mut().doc.apply("drag", |p| {
        let r = &mut p.graph_mut(graph).unwrap().layers[0].shapes[zoom];
        (r.x1, r.x2) = (0.7, 0.8);
    });
    settle(&mut h);
    let on_zero = |h: &Harness<'static, ArgosApp>| project(h).graph(graph).unwrap().explorer_band_on(0);
    assert!(!on_zero(&h), "the dragged band is off interval 0");
    let at = graph_ui(&h).page_point(frame.x + frame.w * 0.05, frame.y + frame.h * 0.1).unwrap();
    click_at(&mut h, at);
    settle(&mut h);
    assert!(on_zero(&h), "the click put the band back on interval 0");
    assert_eq!(h.state().doc.undo_label(), Some("Explore Interval"));
}

#[test]
fn sticky_notes_pin_to_a_sheet_take_text_and_collapse() {
    // T421: Window > Sticky Note on Sheet, typing, a colour, Collapse and Delete Note.
    use argos_core::sticky::{NoteColor, NoteTarget};
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut book = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| {
        book = p.add_workbook("");
        p.add_column(book, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(vec![1.0])).unwrap();
    });
    settle(&mut h);
    h.state_mut().apply(Action::AddStickyNote { window: book, sheet: true }, &ctx);
    settle(&mut h);
    let target = NoteTarget::Sheet(book, 0);
    assert!(project(&h).sticky_note(target).is_some());
    assert_eq!(h.state().doc.undo_label(), Some("Add Sticky Note"));
    h.get_by_label("Sheet note");
    h.get_by_role(egui::accesskit::Role::MultilineTextInput).focus();
    settle(&mut h);
    h.event(egui::Event::Text("check run 3".into()));
    settle(&mut h);
    assert_eq!(project(&h).sticky_note(target).unwrap().text, "check run 3");
    assert_eq!(h.state().doc.undo_label(), Some("Edit Sticky Note"));
    h.state_mut().doc.undo();
    assert_eq!(project(&h).sticky_note(target).unwrap().text, "", "the typing is one undo step");
    h.state_mut().doc.redo();
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    let at = h.get_by_label("Pink").rect().center();
    click_at(&mut h, at);
    assert_eq!(project(&h).sticky_note(target).unwrap().color, NoteColor::Pink);
    h.get_by_label("Collapse").click();
    settle(&mut h);
    assert!(project(&h).sticky_note(target).unwrap().collapsed);
    h.get_by_label("check run 3");
    h.get_by_label("Expand").click();
    settle(&mut h);
    h.get_by_label("Delete Note").click();
    settle(&mut h);
    assert!(project(&h).sticky_note(target).is_none());
}

#[test]
fn flash_fill_fills_values_or_keeps_the_formula() {
    // T430: Column > Flash Fill... from one typed example.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let (mut out, mut out2) = (argos_core::ColumnId(0), argos_core::ColumnId(0));
    h.state_mut().doc.apply("data", |p| {
        // Two books of names, each with one example beside them.
        for k in 0..2 {
            let b = p.add_workbook("");
            let names = ["John Smith", "Grace Hopper", "Alan Turing"].iter().map(|s| s.to_string()).collect();
            p.add_column(b, 0, argos_core::Designation::Y, argos_core::ColumnData::text(names)).unwrap();
            let ex = argos_core::ColumnData::text(vec!["Smith, J.".into()]);
            let c = p.add_column(b, 0, argos_core::Designation::Y, ex).unwrap();
            if k == 0 { out = c } else { out2 = c }
        }
    });
    settle(&mut h);
    let cell = |h: &Harness<'static, ArgosApp>, c, r| {
        argos_core::indexed::level_text(project(h).column(c).unwrap(), r).unwrap_or_default()
    };
    h.state_mut().apply(Action::FlashFill(out), &ctx);
    settle(&mut h);
    h.get_by_label("Hopper, G.");
    h.get_by_label("Fill Values").click();
    settle(&mut h);
    assert!(h.state().flash_fill.is_none());
    assert_eq!(cell(&h, out, 2), "Turing, A.");
    assert_eq!(h.state().doc.undo_label(), Some("Flash Fill"));
    // Keep Formula: the column follows its source.
    h.state_mut().apply(Action::FlashFill(out2), &ctx);
    settle(&mut h);
    h.get_by_label("Keep Formula").click();
    settle(&mut h);
    assert_eq!(cell(&h, out2, 1), "Hopper, G.");
    assert!(project(&h).column(out2).unwrap().formula.as_deref().is_some_and(|f| f.starts_with("token(")));
}

#[test]
fn flash_fill_reads_only_the_ticked_columns() {
    // T430: a tick for each source column says which of them Flash Fill reads.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut out = argos_core::ColumnId(0);
    h.state_mut().doc.apply("data", |p| {
        let b = p.add_workbook("");
        let text = |v: &[&str]| argos_core::ColumnData::text(v.iter().map(|s| s.to_string()).collect());
        p.add_column(b, 0, argos_core::Designation::Y, text(&["x1", "x2"])).unwrap();
        p.add_column(b, 0, argos_core::Designation::Y, text(&["x1", "y2"])).unwrap();
        out = p.add_column(b, 0, argos_core::Designation::Y, text(&["x1", ""])).unwrap();
    });
    settle(&mut h);
    let cell = |h: &Harness<'static, ArgosApp>, c, r| {
        argos_core::indexed::level_text(project(h).column(c).unwrap(), r).unwrap_or_default()
    };
    let value = |h: &Harness<'static, ArgosApp>| h.state().flash_fill.as_ref().unwrap().fill.values[1].clone();
    h.state_mut().apply(Action::FlashFill(out), &ctx);
    settle(&mut h);
    assert_eq!(value(&h), "x2", "both columns read: the first one gives the rule");
    // Untick A: the rule reads B alone.
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "A").click();
    settle(&mut h);
    assert_eq!(value(&h), "y2");
    // Untick B too: the message appears and Fill Values changes nothing.
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "B").click();
    settle(&mut h);
    let message = argos_core::project::ProjectError::FlashFillNoRule.to_string();
    assert!(h.query_by_label(&message).is_some(), "the window says why");
    h.get_by_label("Fill Values").click();
    settle(&mut h);
    assert!(h.state().flash_fill.is_some(), "the window stays open");
    assert_eq!(cell(&h, out, 1), "");
    // Tick B again: Fill Values writes its values.
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "B").click();
    settle(&mut h);
    h.get_by_label("Fill Values").click();
    settle(&mut h);
    assert_eq!(cell(&h, out, 1), "y2");
}

#[test]
fn flash_fill_keeps_its_buttons_on_screen_with_many_sources() {
    // T430: a tick for every column to the left. On a sheet with very many of them the list scrolls, so the
    // buttons stay on the screen.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut out = argos_core::ColumnId(0);
    h.state_mut().doc.apply("data", |p| {
        let b = p.add_workbook("");
        for k in 0..1500 {
            let cells = vec![format!("v{k}"), format!("w{k}")];
            p.add_column(b, 0, argos_core::Designation::Y, argos_core::ColumnData::text(cells)).unwrap();
        }
        out = p.add_column(b, 0, argos_core::Designation::Y, argos_core::ColumnData::text(vec!["v7".into()])).unwrap();
    });
    settle(&mut h);
    h.state_mut().apply(Action::FlashFill(out), &ctx);
    settle(&mut h);
    let screen = ctx.content_rect();
    assert!(h.get_by_label("Fill Values").rect().max.y <= screen.max.y, "Fill Values is on the screen");
    assert!(h.get_by_label("Keep Formula").rect().max.y <= screen.max.y, "Keep Formula is on the screen");
}

#[test]
fn flash_fill_finds_arithmetic_from_a_number_example() {
    // T521: 2 and 3 typed as 5 is their sum; Keep Formula writes it as a number formula.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut out = argos_core::ColumnId(0);
    h.state_mut().doc.apply("data", |p| {
        let b = p.add_workbook("");
        let num = |v: Vec<f64>| argos_core::ColumnData::numeric(v);
        p.add_column(b, 0, argos_core::Designation::Y, num(vec![2.0, 10.0, 1.5])).unwrap();
        p.add_column(b, 0, argos_core::Designation::Y, num(vec![3.0, 4.0, 0.25])).unwrap();
        out = p.add_column(b, 0, argos_core::Designation::Y, num(vec![5.0])).unwrap();
    });
    settle(&mut h);
    h.state_mut().apply(Action::FlashFill(out), &ctx);
    settle(&mut h);
    h.get_by_label("Rule: col(A) + col(B)");
    h.get_by_label("1.75");
    h.get_by_label("Keep Formula").click();
    settle(&mut h);
    let c = project(&h).column(out).unwrap();
    assert_eq!(c.numeric().unwrap(), [5.0, 14.0, 1.75]);
    assert_eq!(c.formula.as_deref(), Some("col(A) + col(B)"));
}

#[test]
fn project_browser_sets_units_on_ticked_columns_in_one_step() {
    // T433: View > Project Browser, columns only, tick two, set their Units.
    use argos_core::project_browser::{ItemKind, ItemRef, MetaField};
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut ys = Vec::new();
    h.state_mut().doc.apply("data", |p| {
        let b = p.add_workbook("");
        for _ in 0..3 {
            ys.push(
                p.add_column(b, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(vec![1.0])).unwrap(),
            );
        }
    });
    settle(&mut h);
    h.state_mut().apply(Action::ProjectBrowser, &ctx);
    settle(&mut h);
    {
        let d = h.state_mut().project_browser.as_mut().expect("the browser");
        d.kind = Some(ItemKind::Column);
        d.ticked.extend([ItemRef::Column(ys[0]), ItemRef::Column(ys[2])]);
        d.field = MetaField::Units;
        d.value = "mA".into();
    }
    settle(&mut h);
    h.get_by_label("Apply to 2 Ticked").click();
    settle(&mut h);
    let units: Vec<String> = ys.iter().map(|c| project(&h).column(*c).unwrap().units.clone()).collect();
    assert_eq!(units, ["mA", "", "mA"]);
    assert_eq!(h.state().doc.undo_label(), Some("Set Units"));
    assert!(h.state().project_browser.is_some(), "the browser stays open");
}

#[test]
fn page_down_and_page_up_step_a_browser_graph() {
    // T450: Graph > Next Dataset (PageDown) and Previous Dataset (PageUp) on the active graph.
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut graph = argos_core::WindowId(0);
    let mut ys = Vec::new();
    h.state_mut().doc.apply("data", |p| {
        let b = p.add_workbook("");
        for k in 0..3 {
            let v = vec![k as f64, k as f64 + 1.0];
            ys.push(p.add_column(b, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(v)).unwrap());
        }
        graph = p.plot_columns(argos_core::template::Template::Line, &[ys[0]]).unwrap();
        p.set_graph_browser(graph, 0, 0, argos_core::browser::BrowseBy::Columns).unwrap();
    });
    h.state_mut().apply(Action::Focus(graph), &ctx);
    settle(&mut h);
    let y = |h: &Harness<'static, ArgosApp>| project(h).graph(graph).unwrap().layers[0].plots[0].y;
    h.key_press(egui::Key::PageDown);
    settle(&mut h);
    assert_eq!(y(&h), ys[1]);
    h.key_press(egui::Key::PageDown);
    settle(&mut h);
    h.key_press(egui::Key::PageDown);
    settle(&mut h);
    assert_eq!(y(&h), ys[2], "the last dataset stays");
    h.key_press(egui::Key::PageUp);
    settle(&mut h);
    assert_eq!(y(&h), ys[1]);
    // On a Time Series Explorer the same command steps the interval.
    let mut ts = argos_core::WindowId(0);
    h.state_mut().doc.apply("explorer", |p| {
        ts = p.plot_columns(argos_core::template::Template::TimeSeriesExplorer, &[ys[0]]).unwrap();
    });
    h.state_mut().apply(Action::BrowseStep { graph: ts, next: true }, &ctx);
    assert_eq!(project(&h).graph(ts).unwrap().explorer.unwrap().current, 1);
}

#[test]
fn project_browser_edits_units_in_place() {
    // T466: a double click on a column's Units cell edits it; Enter writes it as one undo step.
    use argos_core::project_browser::ItemKind;
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut col = argos_core::ColumnId(0);
    h.state_mut().doc.apply("data", |p| {
        let b = p.add_workbook("");
        col = p.add_column(b, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(vec![1.0])).unwrap();
        p.column_mut(col).unwrap().units = "mV".into();
    });
    h.state_mut().apply(Action::ProjectBrowser, &ctx);
    h.state_mut().project_browser.as_mut().unwrap().kind = Some(ItemKind::Column);
    settle(&mut h);
    // The grid's Units row shows mV too: the browser's cell is the last one.
    let at = h.query_all_by_label("mV").last().expect("the browser's Units cell").rect().center();
    double_click_at(&mut h, at);
    settle(&mut h);
    let editing = h.state().project_browser.as_ref().unwrap().editing.clone();
    assert!(editing.is_some_and(|(_, f, t)| f == argos_core::project_browser::MetaField::Units && t == "mV"));
    // The edit box has the keyboard: type at its end and press Enter.
    h.key_press(egui::Key::End);
    h.event(egui::Event::Text("V".into()));
    settle(&mut h);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(project(&h).column(col).unwrap().units, "mVV");
    assert_eq!(h.state().doc.undo_label(), Some("Set Units"));
}

#[test]
fn project_browser_shows_a_picture_of_the_chosen_graph() {
    // T433: the preview of a graph in View > Project Browser draws it below its text; another item, or a
    // graph that is gone, leaves no picture; the picture is drawn again only when the graph changes.
    use argos_core::project_browser::ItemRef;
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut col = argos_core::ColumnId(0);
    let mut graph = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| {
        let b = p.add_workbook("");
        col = p
            .add_column(b, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(vec![1.0, 2.0, 3.0]))
            .unwrap();
        graph = p.plot_columns(argos_core::template::Template::Line, &[col]).unwrap();
    });
    h.state_mut().apply(Action::ProjectBrowser, &ctx);
    settle(&mut h);
    let name = project(&h).graph(graph).unwrap().name.clone();
    let label = format!("Preview: {name}");
    h.state_mut().project_browser.as_mut().unwrap().focus = Some(ItemRef::Graph(graph));
    settle(&mut h);
    let picture = |h: &Harness<'static, ArgosApp>| h.state().project_browser.as_ref().unwrap().picture_texture(graph);
    let first = picture(&h).expect("the picture of the chosen graph");
    h.get_by_label(&label);
    settle(&mut h);
    assert_eq!(picture(&h), Some(first), "the same picture on the next frame");
    // A plotted value changes: the picture is drawn again.
    h.state_mut().doc.apply("edit", |p| p.column_mut(col).unwrap().numeric_mut().unwrap()[0] = 5.0);
    settle(&mut h);
    assert!(picture(&h).is_some_and(|t| t != first), "a new picture after the change");
    // A column has no picture, and the text of the preview stays as it is.
    h.state_mut().project_browser.as_mut().unwrap().focus = Some(ItemRef::Column(col));
    settle(&mut h);
    assert_eq!(h.query_all_by_label(&label).count(), 0);
    assert_eq!(picture(&h), None);
    // A graph that is gone leaves no picture behind.
    h.state_mut().project_browser.as_mut().unwrap().focus = Some(ItemRef::Graph(graph));
    settle(&mut h);
    assert!(picture(&h).is_some());
    h.state_mut().doc.apply("remove", |p| {
        p.remove_window(graph);
    });
    settle(&mut h);
    assert_eq!(picture(&h), None);
}

#[test]
fn project_browser_picture_of_a_tall_page_fits_a_box() {
    // T433: a page is drawn within 320 by 200 points, so a tall page does not push the rest of the browser off
    // the screen.
    use argos_core::project_browser::ItemRef;
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut graph = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| {
        let b = p.add_workbook("");
        let col = p
            .add_column(b, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(vec![1.0, 2.0, 3.0]))
            .unwrap();
        graph = p.plot_columns(argos_core::template::Template::Line, &[col]).unwrap();
        p.graph_mut(graph).unwrap().page = argos_core::graph::Page::inches(2.0, 20.0);
    });
    h.state_mut().apply(Action::ProjectBrowser, &ctx);
    settle(&mut h);
    let name = project(&h).graph(graph).unwrap().name.clone();
    h.state_mut().project_browser.as_mut().unwrap().focus = Some(ItemRef::Graph(graph));
    settle(&mut h);
    let size = h.get_by_label(&format!("Preview: {name}")).rect().size();
    assert!(size.x <= 320.0 + 0.5 && size.y <= 200.0 + 0.5, "{size:?}");
    assert!(size.y > 150.0, "the picture uses the box: {size:?}");
}

#[test]
fn file_new_parametric_function_plot_draws_a_circle_in_one_undo_step() {
    // T213: the window's Parametric x(t), y(t) form: x = cos(t), y = sin(t) over t 0 to 2 pi.
    let mut h = start(Vec::new());
    menu_path(&mut h, &["File", "New", "Function Plot"]);
    click(&mut h, "Parametric x(t), y(t)");
    assert!(h.query_by_label("x(t) =").is_some() && h.query_by_label("t To").is_some());
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().function_graph.is_none());
    assert_eq!(h.state().doc.undo_label(), Some("New function plot"));
    let g = project(&h).graphs().next().expect("a new graph").clone();
    assert_eq!(g.layers[0].plots.len(), 1);
    let plot = &g.layers[0].plots[0];
    assert_eq!(plot.kind, PlotKind::Line);
    let x = project(&h).numeric(plot.x.unwrap()).unwrap().to_vec();
    let y = project(&h).numeric(plot.y).unwrap().to_vec();
    assert_eq!(x.len(), 100);
    assert!(x.iter().zip(&y).all(|(a, b)| (a * a + b * b - 1.0).abs() < 1e-12));
    // Once round: t takes its own range 0 to 2 pi, not the X axis From and To (0 to 10 would end at (-0.84, -0.54)).
    for i in [0, 99] {
        assert!((x[i] - 1.0).abs() < 1e-12 && y[i].abs() < 1e-12, "row {i}: ({}, {})", x[i], y[i]);
    }
    menu(&mut h, "Edit", "Undo New function plot");
    assert_eq!(project(&h).graphs().count(), 0, "one undo removes the graph");
    assert_eq!(project(&h).workbooks().count(), 0, "and its worksheet");
}
