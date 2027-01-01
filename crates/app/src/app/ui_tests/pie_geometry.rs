use super::*;
use argos_core::graph::PlotKind;

/// Four slices of a pie: names A to D, values 3, 5, 2, 7 (B, the second slice, is 5 of 17: 29.41 %).
fn pie_file(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sample.csv");
    std::fs::write(&path, "name,v\nA,3\nB,5\nC,2\nD,7\n").unwrap();
    path
}

fn make_pie(h: &mut Harness<'static, ArgosApp>) -> argos_core::WindowId {
    show_window(h, "Book1 - sample.csv");
    let before = project(h).graphs().count();
    menu_path(h, &["Plot"]);
    menu_path(h, &["Column/Bar/Pie"]);
    menu_path(h, &["3D Color Pie"]);
    settle(h);
    project(h).graphs().nth(before).expect("a new graph").id
}

fn open_tab(h: &mut Harness<'static, ArgosApp>, id: argos_core::WindowId, tab: &str) {
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::GraphProperties { graph: id, layer: 0, tab: PropsTab::Plots, plot: Some(0) }, &ctx);
    settle(h);
    h.query_all_by_label(tab).last().unwrap_or_else(|| panic!("the {tab} tab")).click();
    settle(h);
}

#[test]
fn the_pie_geometry_tab_sets_the_direction_with_undo() {
    let mut h = start(vec![pie_file("pie-geometry")]);
    let id = make_pie(&mut h);
    let style = |h: &Harness<'static, ArgosApp>| project(h).graph(id).unwrap().layers[0].plots[0].pie.clone();
    assert_eq!(project(&h).graph(id).unwrap().layers[0].plots[0].kind, PlotKind::Pie3D);
    assert!(style(&h).is_default());
    open_tab(&mut h, id, "Pie Geometry");
    for label in ["Starting Azimuth", "View Angle", "Thickness", "Counter Clockwise"] {
        assert!(has_label(&h, label), "{label}");
    }
    click(&mut h, "Counter Clockwise");
    click(&mut h, "OK");
    assert!(style(&h).counter_clockwise);
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert!(style(&h).is_default());
}

#[test]
fn the_wedges_tab_explodes_a_slice_with_undo() {
    let mut h = start(vec![pie_file("pie-wedges")]);
    let id = make_pie(&mut h);
    let explode = |h: &Harness<'static, ArgosApp>| project(h).graph(id).unwrap().layers[0].plots[0].pie.explode.clone();
    open_tab(&mut h, id, "Wedges");
    assert!(has_label(&h, "Exploded Displacement (% of radius)"));
    assert!(has_label(&h, "29.41 %"), "the share of B: 5 of 17");
    // Six check boxes in all: two of the tree come first, then the rows A to D; B is the one after A.
    h.query_all_by_role(egui::accesskit::Role::CheckBox).nth(3).expect("the check box of B").click();
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(explode(&h), vec![1]);
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert!(explode(&h).is_empty());
}

#[test]
fn the_labels_tab_ticks_what_each_slice_shows_with_undo() {
    // T837: the Labels tab of a pie; the percentage is on at first, and Category is added with OK.
    let mut h = start(vec![pie_file("pie-labels")]);
    let id = make_pie(&mut h);
    let pie = |h: &Harness<'static, ArgosApp>| project(h).graph(id).unwrap().layers[0].plots[0].pie.clone();
    open_tab(&mut h, id, "Labels");
    for label in ["Value", "Percentage", "Category"] {
        assert!(has_label(&h, label), "{label}");
    }
    click(&mut h, "Category");
    click(&mut h, "OK");
    assert!(pie(&h).label_category && pie(&h).label_percent && !pie(&h).label_value);
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert!(pie(&h).is_default());
}

#[test]
fn the_pie_geometry_boxes_take_typed_values_and_undo_them() {
    let mut h = start(vec![pie_file("pie-typed")]);
    let id = make_pie(&mut h);
    let pie = |h: &Harness<'static, ArgosApp>| project(h).graph(id).unwrap().layers[0].plots[0].pie.clone();
    open_tab(&mut h, id, "Pie Geometry");
    // The number boxes in order: Starting Azimuth, View Angle, Thickness.
    type_into_number(&mut h, 0, "75");
    type_into_number(&mut h, 1, "60");
    type_into_number(&mut h, 2, "20");
    click(&mut h, "OK");
    let now = pie(&h);
    assert_eq!((now.start_azimuth_deg, now.view_angle_deg, now.thickness_pct), (Some(75.0), Some(60.0), Some(20.0)));
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert!(pie(&h).is_default());
}

#[test]
fn the_wedges_tab_finds_a_slice_by_its_name_and_types_the_displacement() {
    let mut h = start(vec![pie_file("pie-wedges-typed")]);
    let id = make_pie(&mut h);
    let pie = |h: &Harness<'static, ArgosApp>| project(h).graph(id).unwrap().layers[0].plots[0].pie.clone();
    open_tab(&mut h, id, "Wedges");
    h.get(By::new().role(egui::accesskit::Role::CheckBox).label("B")).click();
    settle(&mut h);
    type_into_number(&mut h, 0, "40");
    click(&mut h, "OK");
    let now = pie(&h);
    assert_eq!((now.explode.clone(), now.displacement_pct), (vec![1], 40.0));
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert!(pie(&h).is_default());
}

#[test]
fn the_wedges_tab_of_a_sliced_pie_lists_the_slices_drawn() {
    let mut h = start(vec![pie_file("pie-wedges-sliced")]);
    let id = make_pie(&mut h);
    h.state_mut().doc.apply("Slicer", |p| {
        use argos_core::column::{ColumnData, Designation};
        let y = p.graph(id).unwrap().layers[0].plots[0].y;
        p.column_mut(y).unwrap().data = ColumnData::numeric(vec![10.0, 20.0, 30.0, 40.0]);
        let book = p.workbooks().next().unwrap().id;
        let groups = ["a", "b", "a", "b"].map(String::from).to_vec();
        let group = p.add_column(book, 0, Designation::Y, ColumnData::text(groups)).unwrap();
        p.set_graph_slicer(id, group, vec!["a".into()]).unwrap();
    });
    settle(&mut h);
    open_tab(&mut h, id, "Wedges");
    assert!(has_label(&h, "25.00 %") && has_label(&h, "75.00 %"));
    assert_eq!(h.query_all_by_label_contains(".00 %").count(), 2, "two wedges only");
    for hidden in ["B", "D"] {
        assert!(h.query(By::new().role(egui::accesskit::Role::CheckBox).label(hidden)).is_none(), "{hidden}");
    }
    // C is the second slice, but the third row of the worksheet.
    h.get(By::new().role(egui::accesskit::Role::CheckBox).label("C")).click();
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(project(&h).graph(id).unwrap().layers[0].plots[0].pie.explode, vec![2]);
}
