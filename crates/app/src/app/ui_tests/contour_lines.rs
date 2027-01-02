//! Extract Contour Lines (T784) from the right-click menu of a contour plot, and the Boundary line of Color
//! Map/Contours in Plot Details.

use super::*;
use argos_core::template::FieldTemplate;

/// A contour of scattered points, the graph's id.
fn scatter_contour(h: &mut Harness<'static, ArgosApp>) -> argos_core::WindowId {
    let ctx = h.ctx.clone();
    h.state_mut().doc.apply("Data", |p| {
        let book = p.add_workbook("points");
        let x = vec![0.0, 4.0, 4.0, 0.0, 2.0, 1.0, 3.0];
        let y = vec![0.0, 0.0, 4.1, 4.0, 2.0, 3.0, 1.0];
        let z = vec![0.0, 1.0, 2.0, 3.0, 9.0, 4.0, 5.0];
        for (d, v) in [(Designation::X, x), (Designation::Y, y), (Designation::Z, z)] {
            p.add_column(book, 0, d, ColumnData::numeric(v)).unwrap();
        }
    });
    settle(h);
    let cols: Vec<argos_core::ColumnId> =
        project(h).workbooks().next().unwrap().sheet().columns.iter().map(|c| c.id).collect();
    h.state_mut().apply(
        Action::PlotField {
            template: FieldTemplate::ContourFill,
            matrix: None,
            xyz: Some((cols[0], cols[1], cols[2])),
        },
        &ctx,
    );
    settle(h);
    project(h).graphs().next().expect("a contour graph").id
}

#[test]
fn extract_contour_lines_writes_the_lines_to_a_new_workbook_as_one_undo_step() {
    let mut h = start(Vec::new());
    let graph = scatter_contour(&mut h);
    let books = |h: &Harness<'static, ArgosApp>| project(h).workbooks().count();
    let before = books(&h);
    // A right click inside the layer, where the contour is, opens the layer's menu.
    let frame = argos_plot::layout_geometry(project(&h), graph).unwrap()[0].frame;
    let at = graph_ui(&h).page_point(frame.x + frame.w / 2.0, frame.y + frame.h / 2.0).expect("the layer is drawn");
    right_click_at(&mut h, at);
    assert!(has_label(&h, "Extract Contour Lines"), "the contour's menu has the item");
    click(&mut h, "Extract Contour Lines");
    assert_eq!(books(&h), before + 1);
    let made = project(&h).workbooks().last().unwrap();
    assert!(made.title().contains("Contour lines"), "{}", made.title());
    let columns = &made.sheet().columns;
    assert!(columns.len() >= 2 && columns.len().is_multiple_of(2), "one X and one Y per level");
    assert_eq!(h.state().doc.undo_label(), Some("Extract contour lines"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(books(&h), before, "one undo step takes the workbook back");
}

#[test]
fn the_boundary_line_is_a_tick_in_plot_details_that_cancel_takes_back() {
    let mut h = start(Vec::new());
    let graph = scatter_contour(&mut h);
    let border = |h: &Harness<'static, ArgosApp>| {
        project(h).graph(graph).unwrap().layers[0].field.as_ref().unwrap().border.clone()
    };
    assert!(border(&h).is_none(), "off by default");
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::GraphProperties { graph, layer: 0, tab: PropsTab::Plots, plot: None }, &ctx);
    settle(&mut h);
    click(&mut h, "Show");
    assert!(border(&h).is_some(), "the tick draws the boundary");
    click(&mut h, "Cancel");
    assert!(border(&h).is_none(), "Cancel takes the change back");
}

#[test]
fn the_boundary_tick_is_in_plot_details_of_a_matrix_contour_too() {
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut matrix = None;
    h.state_mut().doc.apply("Data", |p| {
        let m = p.add_matrix_book("field");
        let s = &mut p.matrix_book_mut(m).unwrap().sheets[0];
        s.set_dimensions(3, 3, Some((0.0, 2.0, 0.0, 2.0))).unwrap();
        for r in 0..3 {
            for c in 0..3 {
                s.set_value(r, c, (r * 3 + c) as f64).unwrap();
            }
        }
        matrix = Some(m);
    });
    settle(&mut h);
    h.state_mut().apply(Action::PlotField { template: FieldTemplate::ContourFill, matrix, xyz: None }, &ctx);
    settle(&mut h);
    let graph = project(&h).graphs().next().expect("a contour graph").id;
    let border = |h: &Harness<'static, ArgosApp>| {
        project(h).graph(graph).unwrap().layers[0].field.as_ref().unwrap().border.clone()
    };
    assert!(border(&h).is_none(), "off by default");
    h.state_mut().apply(Action::GraphProperties { graph, layer: 0, tab: PropsTab::Plots, plot: None }, &ctx);
    settle(&mut h);
    click(&mut h, "Show");
    assert!(border(&h).is_some(), "the tick draws the boundary of a matrix contour");
    click(&mut h, "Cancel");
    assert!(border(&h).is_none(), "Cancel takes the change back");
}
