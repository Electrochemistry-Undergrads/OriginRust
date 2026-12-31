//! Analysis > Mathematics > XYZ > Interpolate Z from XY (T789), clicked through its window: the menu entry opens it
//! with the five columns, OK adds the Z column at the end of the sheet, and one undo step takes it away again.

use super::*;

#[test]
fn interpolate_z_from_xy_runs_from_the_mathematics_menu_and_undoes_once() {
    let data = csv_file("interpz", "places", "x,y,z,px,py\n,,,,\n0,0,1,0.5,0.5\n0,1,4,2,1\n1,0,3,,\n1,1,6,3,0\n");
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - places.csv");
    let columns = |h: &Harness<'static, ArgosApp>| {
        h.state().doc.project().workbooks().next().map_or(0, |b| b.sheets[0].columns.len())
    };
    assert_eq!(columns(&h), 5);
    menu_path(&mut h, &["Analysis", "Mathematics", "XYZ", "Interpolate Z from XY..."]);
    assert!(has_label(&h, "Interpolation Method") && has_label(&h, "Z of the Points"));
    click(&mut h, "OK");
    assert!(h.state().interp_z.is_none());
    let (_, z) = result_column(&h, "InterpolatedZ1");
    assert_eq!(z.len(), 4);
    // The places are at (0.5, 0.5), (2, 1), (3, 0) and one without an X: its cell is empty.
    assert!(z[..2].iter().all(|v| v.is_finite()) && z[2].is_nan(), "{z:?}");
    assert_eq!(columns(&h), 6);
    let last = h
        .state()
        .doc
        .project()
        .workbooks()
        .next()
        .and_then(|b| b.sheets[0].columns.last().map(|c| c.long_name.clone()));
    assert_eq!(last.as_deref(), Some("InterpolatedZ1"));
    assert_eq!(h.state().doc.undo_label(), Some("Interpolate Z from XY"));
    h.state_mut().doc.undo();
    settle(&mut h);
    assert_eq!(columns(&h), 5);
}

#[test]
fn interpolate_z_from_xy_says_that_it_needs_numeric_columns() {
    let data = csv_file("interpz-text", "text", "x,y,z,px,name\n0,0,1,0.5,a\n0,1,4,2,b\n1,0,3,1,c\n1,1,6,3,d\n");
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - text.csv");
    menu_path(&mut h, &["Analysis", "Mathematics", "XYZ", "Interpolate Z from XY..."]);
    assert!(h.state().interp_z.is_none());
    assert!(h.state().status.contains("needs five numeric columns"), "{}", h.state().status);
}
