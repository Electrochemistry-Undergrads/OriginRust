//! Window > Duplicate (Batch Plotting) (T99, graphing.md "Batch plotting").

use super::*;

fn enter_name(h: &mut Harness<'static, ArgosApp>, field: &str, value: &str) {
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
        .apply(Action::PlotColumns { book, columns: vec![b], template: argos_core::template::Template::Line }, &ctx);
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
            p.workbook_mut(book).unwrap().sheets.push(argos_core::worksheet::Worksheet::new(sheet_name));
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

#[test]
fn batch_sheet_copy_uses_target_colour_size_and_labels_with_one_undo_step() {
    use argos_core::graph::LabelForm;
    let input = data_file("batch-auxiliary-columns");
    let mut h = start(vec![input.clone()]);
    let book = project(&h).workbooks().next().unwrap().id;
    let original = project(&h).graphs().next().unwrap().id;
    let source_color = project(&h).workbook(book).unwrap().sheets[0].columns[2].id;
    let mut targets = Vec::new();
    h.state_mut().doc.apply("Batch auxiliary fixture", |p| {
        p.workbook_mut(book).unwrap().sheets[0].columns[2].long_name = "OldIntensity".into();
        let source_labels = p
            .add_column(
                book,
                0,
                Designation::Label,
                ColumnData::text(["OldA", "OldB", "OldC", "OldD"].map(String::from).to_vec()),
            )
            .unwrap();
        p.workbook_mut(book).unwrap().sheets.push(argos_core::worksheet::Worksheet::new("MappedRun"));
        for (designation, values) in [
            (Designation::X, vec![1.0, 2.0, 3.0, 4.0]),
            (Designation::Y, vec![2.5, 4.5, 6.5, 8.5]),
            (Designation::Y, vec![0.5, 10.5, 20.5, 30.5]),
        ] {
            targets.push(p.add_column(book, 1, designation, ColumnData::numeric(values)).unwrap());
        }
        targets.push(
            p.add_column(
                book,
                1,
                Designation::Label,
                ColumnData::text(["NewA", "NewB", "NewC", "NewD"].map(String::from).to_vec()),
            )
            .unwrap(),
        );
        p.workbook_mut(book).unwrap().sheets[1].columns[2].long_name = "NewIntensity".into();
        let layer = &mut p.graph_mut(original).unwrap().layers[0];
        layer.scales = vec![
            argos_core::layer_scale::LayerScale::new(argos_core::layer_scale::LayerScaleKind::Color),
            argos_core::layer_scale::LayerScale::new(argos_core::layer_scale::LayerScaleKind::Bubble),
        ];
        layer.plots.truncate(1);
        let plot = &mut layer.plots[0];
        plot.kind = PlotKind::Scatter;
        plot.color_from = Some(source_color);
        plot.size_from = Some(source_color);
        plot.decor.labels.enable = true;
        plot.decor.labels.font.size_pt = 12.0;
        plot.decor.labels.form = LabelForm::Column { column: source_labels };
    });
    settle(&mut h);
    let before = serde_json::to_value(project(&h)).unwrap();
    let original_svg = argos_plot::render_svg(project(&h), original).unwrap();
    assert!(original_svg.contains("OldA") && original_svg.contains("OldIntensity") && !original_svg.contains("NewA"));
    let source = project(&h).graph(original).unwrap().clone();
    let source_book = project(&h).workbook(book).unwrap().clone();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::BatchPlot { graph: original, columns: false }, &ctx);
    settle(&mut h);
    click(&mut h, "[Book1]MappedRun");
    click(&mut h, "OK");
    let copy = project(&h).graphs().last().unwrap();
    let copy_id = copy.id;
    let plot = &copy.layers[0].plots[0];
    assert_eq!((plot.x, plot.y), (Some(targets[0]), targets[1]));
    assert_eq!(plot.color_from, Some(targets[2]));
    assert_eq!(plot.size_from, Some(targets[2]));
    assert_eq!(plot.decor.labels.form, LabelForm::Column { column: targets[3] });
    assert_eq!(project(&h).graph(original).unwrap(), &source);
    assert_eq!(project(&h).workbook(book).unwrap(), &source_book);
    assert_eq!(h.state().doc.undo_label(), Some("Duplicate (batch plotting)"));
    let svg = argos_plot::render_svg(project(&h), copy_id).unwrap();
    for label in ["NewA", "NewB", "NewC", "NewD"] {
        assert!(svg.contains(label), "target data label {label} reaches the export");
    }
    assert!(!svg.contains("OldA"));
    assert!(svg.contains("NewIntensity") && !svg.contains("OldIntensity"), "scale titles use the mapped data");
    let after = serde_json::to_value(project(&h)).unwrap();
    let out = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| input.parent().unwrap().to_path_buf())
        .join("t99-column-remap-ui");
    std::fs::create_dir_all(&out).unwrap();
    let saved = out.join("batch-mapped.argos");
    argos_io::project_file::save(project(&h), &saved).unwrap();
    let loaded = argos_io::project_file::load(&saved).unwrap();
    assert_eq!(argos_plot::render_svg(&loaded, copy_id).unwrap(), svg);
    let png = argos_plot::render_png(project(&h), copy_id, 120.0).unwrap();
    assert_eq!(argos_plot::render_png(&loaded, copy_id, 120.0).unwrap(), png);
    std::fs::write(out.join("batch-mapped.png"), &png).unwrap();
    std::fs::write(out.join("batch-mapped.svg"), &svg).unwrap();
    std::fs::write(out.join("source.svg"), &original_svg).unwrap();
    std::fs::write(
        out.join("render-input.json"),
        serde_json::to_vec_pretty(&serde_json::json!({"project":saved,"graph":copy.name})).unwrap(),
    )
    .unwrap();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(serde_json::to_value(project(&h)).unwrap(), before, "Undo restores the complete project");
    assert_eq!(argos_plot::render_svg(project(&h), original).unwrap(), original_svg);
    h.state_mut().apply(Action::Redo, &ctx);
    settle(&mut h);
    assert_eq!(serde_json::to_value(project(&h)).unwrap(), after);
    assert_eq!(argos_plot::render_svg(project(&h), copy_id).unwrap(), svg);
}

#[test]
fn a_graph_of_two_sheets_is_copied_with_whole_books() {
    let mut h = start(vec![data_file("batch-books")]);
    let first = project(&h).workbooks().next().unwrap().id;
    let original = project(&h).graphs().next().unwrap().id;
    let mut new = Vec::new();
    h.state_mut().doc.apply("Batch book fixture", |p| {
        let columns = [Designation::X, Designation::Y, Designation::Y];
        p.workbook_mut(first).unwrap().sheets.push(argos_core::worksheet::Worksheet::new("Second"));
        let second = columns.map(|d| p.add_column(first, 1, d, ColumnData::numeric(vec![1.0, 2.0])).unwrap());
        let plots = &mut p.graph_mut(original).unwrap().layers[0].plots;
        let mut plot = plots[0].clone();
        (plot.x, plot.y) = (Some(second[0]), second[1]);
        plots.push(plot);
        for _ in 0..2 {
            let book = p.add_workbook("");
            p.workbook_mut(book).unwrap().sheets.push(argos_core::worksheet::Worksheet::new("Second"));
            for sheet in 0..2 {
                new.push(columns.map(|d| p.add_column(book, sheet, d, ColumnData::numeric(vec![3.0, 4.0])).unwrap()));
            }
        }
    });
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::BatchPlot { graph: original, columns: false }, &ctx);
    settle(&mut h);
    let names: Vec<String> = h.state().batch_plot.as_ref().unwrap().book_items.iter().map(|b| b.1.clone()).collect();
    assert_eq!(names.len(), 2, "the other books: {names:?}");
    // One Sheet offers the sheets as before.
    click(&mut h, "One Sheet");
    assert!(h.query_by_label("[Book1]Second").is_some());
    click(&mut h, "Whole Books");
    for d in &mut h.state_mut().batch_plot.as_mut().unwrap().book_items {
        d.2 = true;
    }
    settle(&mut h);
    click(&mut h, "OK");
    let graphs: Vec<_> = project(&h).graphs().collect();
    assert_eq!(graphs.len(), 3);
    for (graph, sheets) in graphs[1..].iter().zip(new.chunks(2)) {
        let plots = &graph.layers[0].plots;
        let (first, last) = (&plots[0], plots.last().unwrap());
        assert_eq!((first.x, first.y), (Some(sheets[0][0]), sheets[0][1]));
        assert_eq!((last.x, last.y), (Some(sheets[1][0]), sheets[1][1]));
    }
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), 1, "one undo step");
}

#[test]
fn a_graph_of_one_sheet_lists_the_sheets_although_there_is_another_book() {
    let mut h = start(vec![data_file("batch-one-sheet")]);
    let graph = project(&h).graphs().next().unwrap().id;
    h.state_mut().doc.apply("Second book", |p| p.add_workbook(""));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::BatchPlot { graph, columns: false }, &ctx);
    settle(&mut h);
    let d = h.state().batch_plot.as_ref().unwrap();
    assert!(d.book_items.is_empty() && !d.sheet_items.is_empty());
    assert!(h.query_by_label("Whole Books").is_none());
}
