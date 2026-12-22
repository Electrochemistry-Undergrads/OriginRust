//! Gadgets > Intersect (T139, graphing "Intersect gadget").

use super::*;
use crate::gadget::GadgetKind;

#[test]
fn the_intersect_gadget_finds_where_the_plots_cross_inside_its_range() {
    // The sample's "up" (2.5, 4.5, 6.5, 8.5) and "down" (30.5, 20.5, 10.5, 0.5) cross once between t = 3 and 4.
    let mut h = start(vec![data_file("intersect-gadget")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    h.state_mut().apply(Action::StartIntersect { graph }, &ctx);
    settle(&mut h);
    let mut g = h.state().graphs[&graph].gadget.expect("the gadget is open");
    assert_eq!(g.kind, GadgetKind::Intersect);
    (g.x0, g.x1, g.y0, g.y1) = (1.0, 4.0, 0.0, 40.0);
    let points = g.crossings(project(&h), graph);
    assert_eq!(points.len(), 1, "{points:?}");
    // up = 2t + 0.5, down = -10t + 40.5: they meet at t = 10/3.
    assert!((points[0].x - 10.0 / 3.0).abs() < 1e-9 && (points[0].y - (2.0 * 10.0 / 3.0 + 0.5)).abs() < 1e-9);
    (g.x0, g.x1) = (1.0, 2.0);
    assert!(g.crossings(project(&h), graph).is_empty(), "outside the range");
    // Origin's ROI box is a rectangle: a crossing above or below it is not reported.
    (g.x0, g.x1, g.y0, g.y1) = (1.0, 4.0, 8.0, 40.0);
    assert!(g.crossings(project(&h), graph).is_empty(), "above the rectangle");
}

#[test]
fn the_intersect_gadget_opens_as_a_rectangle_over_the_middle_60_percent_of_both_axes() {
    // Measured in Origin: the ROI box of Gadgets > Intersect opens with X1/X2 at 5 and 95 % of the data span and
    // Y1/Y2 centred on the Y axis (axis from -2.5 to 12.5: X1 = 0.5, X2 = 9.5).
    let mut h = start(vec![data_file("intersect-gadget")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    h.state_mut().apply(Action::StartIntersect { graph }, &ctx);
    settle(&mut h);
    let g = h.state().graphs[&graph].gadget.expect("the gadget is open");
    let geom = argos_plot::layout_geometry(project(&h), graph).unwrap().remove(0);
    let place = argos_plot::stack_places(project(&h), graph, 0).unwrap();
    let place = place[g.plot];
    for (v, u) in [(g.x0, 0.2), (g.x1, 0.8)] {
        assert!((place.x(v) - geom.x.from_unit(u)).abs() < 1e-9 * geom.x.from_unit(u).abs().max(1.0), "{v} at {u}");
    }
    for (v, u) in [(g.y0, 0.2), (g.y1, 0.8)] {
        assert!((place.y(v) - geom.y.from_unit(u)).abs() < 1e-9 * geom.y.from_unit(u).abs().max(1.0), "{v} at {u}");
    }
}
