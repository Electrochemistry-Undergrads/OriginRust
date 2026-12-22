//! Format > Snap Objects to Grid (T750, graphing 22.16).
//!
//! Origin's help: while the switch is on, a graph object that is moved or resized snaps to the grid
//! lines, and the point that snaps is the object's top-left corner unless its Position tab says
//! otherwise. Sheaf has no such setting, so a move always snaps the top-left corner.
//!
//! Sheaf's choices where the help is silent (not measured): the grid does not have to be shown; it is
//! the Object Grid also while the coarser Layer Grid is shown; a resize snaps the dragged corner;
//! several objects moved together keep their places relative to each other, and the corner of the box
//! around them all snaps.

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
        let n = f64::from(grid_intervals(PageGrid::Object));
        let step = (scene.width / n, scene.height / n);
        let usable = |v: f64| v.is_finite() && v > 0.0;
        (graph.page.style.snap_objects && usable(step.0) && usable(step.1)).then_some(Snap { step })
    }

    /// The move that takes `anchor` to the grid point nearest to where `delta` would put it. No
    /// movement stays no movement, so a press without a drag never shifts an object, and an object
    /// already on that point gets exactly zero: the drawn bounds of text and legends are rounded to
    /// 0.001 point, and that must not make an undo step for nothing.
    pub fn shift(self, anchor: (f64, f64), delta: (f64, f64)) -> (f64, f64) {
        if delta == (0.0, 0.0) {
            return delta;
        }
        let on_grid = |at: f64, by: f64, step: f64| {
            let shift = ((at + by) / step).round() * step - at;
            if shift.abs() < 0.01 { 0.0 } else { shift }
        };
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
        // a corner already on a grid point, but for rounding, is not moved by a hair
        assert_eq!(s.shift((10.001, 19.999), (0.4, -0.4)), (0.0, 0.0));
    }
}
