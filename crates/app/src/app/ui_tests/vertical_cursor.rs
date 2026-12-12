//! Gadgets > Vertical Cursor (T144, graphing "Vertical Cursor gadget").

use super::*;
use crate::gadget::GadgetKind;

#[test]
fn the_vertical_cursor_reads_every_plot_at_its_x() {
    // The sample: up = 2t + 0.5 and down = -10t + 40.5 at t = 1..4.
    let mut h = start(vec![data_file("vertical-cursor")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    h.state_mut().apply(Action::StartVerticalCursor { graph }, &ctx);
    settle(&mut h);
    let mut g = h.state().graphs[&graph].gadget.expect("the gadget is open");
    assert_eq!(g.kind, GadgetKind::VerticalCursor);
    assert_eq!(g.x0, g.x1, "a line, not a band");
    assert!(g.snap, "Snap Cursor to Nearest X is on");
    let on_data = [1.0, 2.0, 3.0, 4.0].contains(&g.x0);
    assert!(on_data, "it opens on a data X: {}", g.x0);
    // Between two points, without snapping, the Y values are interpolated.
    g.snap = false;
    (g.x0, g.x1) = (2.5, 2.5);
    let rows = g.cursor_rows(project(&h), graph);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!((rows[0].y - 5.5).abs() < 1e-9 && (rows[1].y - 15.5).abs() < 1e-9, "{rows:?}");
    assert!(rows.iter().all(|r| r.layer == 0 && r.x == 2.5) && !rows[0].name.is_empty());
    // Snapping takes the nearest X of the data (a tie goes to the first), and typing outside is refused.
    assert_eq!(g.snapped(project(&h), graph, 2.4), 2.0);
    assert_eq!(g.snapped(project(&h), graph, 2.6), 3.0);
    assert_eq!(g.x_extent(project(&h), graph), Some((1.0, 4.0)));
    (g.x0, g.x1) = (9.0, 9.0);
    assert!(g.cursor_rows(project(&h), graph).is_empty(), "beyond the data");
    assert_eq!(crate::gadget::y_at(&[0.0, 2.0], &[0.0, 4.0], 0.5), Some(1.0));
}
