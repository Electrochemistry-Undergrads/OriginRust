//! Analysis > Signal Processing > Wavelet > 2D Decompose and 2D Reconstruction on a matrix window (T803, 19.9).

use super::*;
use argos_core::matrix_project::MatrixOp;

#[test]
fn two_d_decompose_and_reconstruction_open_from_the_menu_and_each_is_one_undo_step() {
    let mut h = start(Vec::new());
    menu_path(&mut h, &["File", "New", "Matrix..."]);
    let id = project(&h).matrix_books().next().unwrap().id;
    h.state_mut().doc.apply("Values", |p| {
        p.apply_matrix_op(id, 0, &MatrixOp::SetDimensions { rows: 4, cols: 6, ranges: None }).unwrap();
        p.apply_matrix_op(id, 0, &MatrixOp::SetValues("i*10+j".into())).unwrap();
    });
    settle(&mut h);
    let before = project(&h).clone();

    menu_path(&mut h, &["Analysis", "Signal Processing", "Wavelet", "2D Decompose..."]);
    assert!(h.state().matrix_dialog.is_some(), "the window is open");
    click(&mut h, "OK");
    assert!(h.state().matrix_dialog.is_none(), "OK closes the window");
    assert_eq!(h.state().doc.undo_label(), Some("2D Decompose"));
    let d = project(&h).matrix_books().nth(1).expect("a new matrix book");
    let names: Vec<&str> = d.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["ca", "ch", "cv", "cd"]);
    assert_eq!((d.sheets[0].rows, d.sheets[0].cols), (2, 3));
    // The new book is the active window, so the reconstruction runs on it from the menu.
    assert_eq!(h.state().active, Some(d.id), "the new book is active");

    menu_path(&mut h, &["Analysis", "Signal Processing", "Wavelet", "2D Reconstruction..."]);
    assert!(h.state().matrix_dialog.is_some(), "the window is open");
    click(&mut h, "OK");
    assert!(h.state().matrix_dialog.is_none(), "OK closes the window");
    assert_eq!(h.state().doc.undo_label(), Some("2D Reconstruction"));
    let r = project(&h).matrix_books().nth(2).expect("the reconstruction");
    let got = r.sheets[0].values().to_vec();
    let want: Vec<f64> = (0..4).flat_map(|i| (0..6).map(move |j| (10 * (i + 1) + j + 1) as f64)).collect();
    assert!(got.iter().zip(&want).all(|(a, b)| (a - b).abs() < 1e-9), "{got:?}");

    h.state_mut().doc.undo();
    h.state_mut().doc.undo();
    assert_eq!(project(&h), &before, "two undo steps");
}
