//! Window > Duplicate (Batch Plotting) (T99, graphing.md "Batch plotting").

use super::*;

fn enter_name(h: &mut Harness<'static, SheafApp>, field: &str, value: &str) {
    h.query(By::new().role(egui::accesskit::Role::TextInput).label(field)).expect(field).click();
    settle(h);
    type_into_text_window(h, value, false);
}

#[test]
fn duplicate_with_new_columns_makes_a_copy_per_ticked_column() {
    let mut h = start(vec![data_file("batch-plot")]);
    show_window(&mut h, "Book1 - sample.csv");
    let (b, c) = (column_id(&h, "B"), column_id(&h, "C"));
    let ctx = h.ctx.clone();
    // A graph of B only.
    let book = h.state().books.keys().next().copied().unwrap();
    h.state_mut()
        .apply(Action::PlotColumns { book, columns: vec![b], template: sheaf_core::template::Template::Line }, &ctx);
    settle(&mut h);
    let graph = project(&h)
        .graphs()
        .find(|g| g.layers[0].plots.iter().any(|p| p.y == b) && g.layers[0].plots.len() == 1)
        .unwrap()
        .id;
    let before = project(&h).graphs().count();
    h.state_mut().apply(Action::BatchPlot { graph, columns: true }, &ctx);
    settle(&mut h);
    let d = h.state_mut().batch_plot.as_mut().expect("the window opened");
    assert_eq!(d.column_items.iter().map(|c| c.0).collect::<Vec<_>>(), [c], "the other Y column");
    d.column_items[0].2 = true;
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(project(&h).graphs().count(), before + 1);
    let copy = project(&h).graphs().last().unwrap();
    assert!(copy.long_name.ends_with(" - Copy"), "{}", copy.long_name);
    assert_eq!(copy.layers[0].plots[0].y, c);
    assert_eq!(h.state().doc.undo_label(), Some("Duplicate (batch plotting)"));
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), before);

    h.state_mut().apply(Action::BatchPlot { graph, columns: true }, &ctx);
    settle(&mut h);
    click(&mut h, "C");
    enter_name(&mut h, "Graph Short Name", "Trace-%(1,@LS)");
    enter_name(&mut h, "Graph Long Name", "<auto>");
    click(&mut h, "OK");
    let copy = project(&h).graphs().last().unwrap();
    assert_eq!(copy.name, "Trace-C", "graph names keep -");
    assert!(copy.long_name.ends_with(" - Copy"));
}

#[test]
fn duplicate_with_new_sheets_uses_the_remapped_plot_names_and_keeps_short_names_unique() {
    let mut h = start(vec![data_file("batch-sheet-names")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let original = project(&h).graphs().next().unwrap().id;
    let mut targets = Vec::new();
    h.state_mut().doc.apply("Batch sheet fixture", |p| {
        p.graph_mut(original).unwrap().name = "runcomparison".to_string();
        for (index, sheet_name, column_name) in [(1, "RunTwo", "Second signal"), (2, "RunThree", "Third signal")] {
            p.workbook_mut(book).unwrap().sheets.push(sheaf_core::worksheet::Worksheet::new(sheet_name));
            for designation in [Designation::X, Designation::Y, Designation::Y] {
                p.add_column(book, index, designation, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
            }
            let y = &mut p.workbook_mut(book).unwrap().sheets[index].columns[1];
            y.long_name = column_name.to_string();
            targets.push(y.id);
        }
    });
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::BatchPlot { graph: original, columns: false }, &ctx);
    settle(&mut h);
    click(&mut h, "[Book1]RunTwo");
    click(&mut h, "[Book1]RunThree");
    enter_name(&mut h, "Graph Short Name", "RunComparison");
    enter_name(&mut h, "Graph Long Name", "%(1, @WS) - %(1, @LA) (%(1.2,@LS))");
    click(&mut h, "OK");
    let graphs: Vec<_> = project(&h).graphs().collect();
    assert_eq!(graphs.len(), 3);
    assert_eq!(graphs[0].name, "runcomparison");
    assert_eq!(graphs[1].name, "RunComparison1");
    assert_eq!(graphs[2].name, "RunComparison2");
    assert_eq!(graphs[1].long_name, "RunTwo - Second signal (C)");
    assert_eq!(graphs[2].long_name, "RunThree - Third signal (C)");
    for (g, y) in graphs[1..].iter().zip(targets) {
        assert_eq!(g.layers[0].plots[0].y, y);
    }
    assert_eq!(h.state().doc.undo_label(), Some("Duplicate (batch plotting)"));
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), 1);
    h.state_mut().apply(Action::Redo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().last().unwrap().long_name, "RunThree - Third signal (C)");
}
