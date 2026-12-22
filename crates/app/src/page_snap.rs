//! Format > Snap Objects to Grid (T743, graphing "Snap Objects to Grid").
//!
//! Origin's documentation: while the switch is on, a graph object that is moved or resized snaps to
//! the lines of the page's object grid, and the point that snaps is the object's top-left corner
//! unless its Position tab says otherwise. Sheaf has no such tab, so it is always the top-left corner.
//!
//! Sheaf's choices where the documentation is silent (not measured): the grid does not have to be
//! shown; it is the Object Grid also while the coarser Layer Grid is shown; several objects moved
//! together keep their places relative to each other, and the corner of the box around them all snaps.

use sheaf_core::graph::{Graph, PageGrid};
use sheaf_plot::LayerGeometry;
use sheaf_plot::scene::{ObjectKind, Scene};

use crate::view_modes::grid_intervals;

/// The spacing of the object grid, in page points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snap {
    step: (f64, f64),
}

impl Snap {
    /// The snap of this graph; `None` while the switch is off.
    pub fn of(graph: &Graph, scene: &Scene) -> Option<Snap> {
        graph.page.style.snap_objects.then(|| Snap::on(PageGrid::Object, scene)).flatten()
    }

    /// Format > Snap Layers to Grid (T745): the snap of this graph's layers, to the layer grid; `None`
    /// while that switch is off.
    pub fn of_layers(graph: &Graph, scene: &Scene) -> Option<Snap> {
        graph.page.style.snap_layers.then(|| Snap::on(PageGrid::Layer, scene)).flatten()
    }

    fn on(grid: PageGrid, scene: &Scene) -> Option<Snap> {
        let n = f64::from(grid_intervals(grid));
        let step = (scene.width / n, scene.height / n);
        let usable = |v: f64| v.is_finite() && v > 0.0;
        (usable(step.0) && usable(step.1)).then_some(Snap { step })
    }

    /// The vertical (or horizontal) grid line nearest to `at` within `range`; `None` when there is none.
    pub fn line(self, vertical: bool, at: f64, range: (f64, f64)) -> Option<f64> {
        const EPSILON: f64 = 1e-6;
        let step = if vertical { self.step.0 } else { self.step.1 };
        let (first, last) = (((range.0 - EPSILON) / step).ceil(), ((range.1 + EPSILON) / step).floor());
        (first <= last).then(|| (at / step).round().clamp(first, last) * step)
    }

    /// The move that takes `anchor` to the grid point nearest to where `delta` would put it. No
    /// movement stays no movement, so a press without a drag never shifts an object.
    pub fn shift(self, anchor: (f64, f64), delta: (f64, f64)) -> (f64, f64) {
        if delta == (0.0, 0.0) {
            return delta;
        }
        let on_grid = |at: f64, by: f64, step: f64| ((at + by) / step).round() * step - at;
        (on_grid(anchor.0, delta.0, self.step.0), on_grid(anchor.1, delta.1, self.step.1))
    }
}

/// The top-left corner (page points) of the box around these objects. A drawn object counts from its
/// own points, without its line width or arrow heads; anything else from its drawn bounds.
pub fn anchor(
    graph: &Graph,
    scene: &Scene,
    geometry: &[LayerGeometry],
    objects: &[(usize, ObjectKind)],
) -> Option<(f64, f64)> {
    let corner = |&(layer, kind): &(usize, ObjectKind)| {
        if let ObjectKind::Shape(i) = kind {
            let s = graph.layers.get(layer)?.shapes.get(i)?;
            let f = geometry.get(layer)?.frame;
            return Some((f.x + s.x1.min(s.x2) * f.w, f.y + s.y1.min(s.y2) * f.h));
        }
        scene
            .layers
            .iter()
            .flat_map(|l| &l.objects)
            .filter(|o| o.layer == layer && o.kind == kind)
            .map(|o| (o.bounds.x, o.bounds.y))
            .reduce(least)
    };
    objects.iter().filter_map(corner).reduce(least)
}

fn least(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0.min(b.0), a.1.min(b.1))
}

#[cfg(test)]
mod tests {
    use super::Snap;

    #[test]
    fn the_corner_lands_on_the_nearest_grid_point_and_a_press_moves_nothing() {
        let s = Snap { step: (10.0, 20.0) };
        let shift = s.shift((13.0, 27.0), (4.0, 1.0));
        assert_eq!((13.0 + shift.0, 27.0 + shift.1), (20.0, 20.0));
        let back = s.shift((13.0, 27.0), (-9.0, 24.0));
        assert_eq!((13.0 + back.0, 27.0 + back.1), (0.0, 60.0));
        assert_eq!(s.shift((13.0, 27.0), (0.0, 0.0)), (0.0, 0.0));
    }

    #[test]
    fn a_line_is_the_nearest_one_in_the_range() {
        let s = Snap { step: (10.0, 20.0) };
        assert_eq!(s.line(true, 26.0, (0.0, 100.0)), Some(30.0));
        assert_eq!(s.line(true, 26.0, (0.0, 28.0)), Some(20.0));
        assert_eq!(s.line(false, 26.0, (0.0, 100.0)), Some(20.0));
        assert_eq!(s.line(true, 26.0, (24.0, 28.0)), None);
    }
}
