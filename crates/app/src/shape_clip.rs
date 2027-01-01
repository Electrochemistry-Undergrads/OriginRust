//! The graph object clipboard (T125 and T147, graphing 17.8): a drawn line, arrow, rectangle or
//! ellipse's or a text label's right-click Cut and Copy keep a snapshot here, and the graph page's
//! right-click Paste puts a copy at the clicked point. Several selected objects (T125) are kept
//! together with their places relative to each other.
//!
//! A text label is pasted with its anchor (the top-left corner of a table) at the clicked point; its
//! font keeps its size. The rest below is about drawn objects.
//!
//! Argos's rules (Origin 2016's Paste is documented as using the clicked location; the rest is not
//! measured):
//!
//! - The snapshot is the object with its size in page points, so a copy keeps its physical size in
//!   a layer of another size. It is taken when copied: later edits or deleting the source do not
//!   change it, and it stays across projects until the program closes (it is not on the system
//!   clipboard).
//! - Paste puts the top-left corner of the object's bounding box at the clicked point, in the
//!   clicked layer (layer 1 on the bare page), with the endpoints in the same order (an arrow keeps
//!   its direction). The copy goes in front of the layer's other drawn objects.
//! - Several objects: the one whose corner is furthest to the top left is at the clicked point, the
//!   others keep their offsets from it in page points, so they keep their places relative to each
//!   other across layers of different sizes. Shapes are pasted before labels, in their stacking order.

use argos_core::graph::{Graph, TextLabel};
use argos_core::shape::Shape;
use argos_plot::scene::ObjectKind;
use std::cell::RefCell;

/// A copied object.
#[derive(Clone, Debug, PartialEq)]
enum Clip {
    /// A drawn object: its style, and its two points in page points from the top-left corner of
    /// its bounding box.
    Shape {
        shape: Shape,
        ends: [(f64, f64); 2],
    },
    Label(TextLabel),
}

/// What Paste adds to a layer.
#[derive(Clone, Debug, PartialEq)]
pub enum Pasted {
    Shape(Shape),
    Label(TextLabel),
}

/// A copied object and its corner in page points, relative to the top-left corner of the set.
type Entry = (Clip, (f64, f64));

thread_local! {
    static CLIP: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
}

fn store(entries: Vec<Entry>) {
    CLIP.with(|c| *c.borrow_mut() = entries);
}

/// The page-point rectangle (left, top, width, height) of layer `layer`'s frame.
fn frame_pt(graph: &Graph, layer: usize) -> Option<(f64, f64, f64, f64)> {
    let f = graph.absolute_frame(layer)?;
    let (w, h) = (graph.page.width_pt, graph.page.height_pt);
    let r = (f.left * w, f.top * h, f.width * w, f.height * h);
    (r.2 > 0.0 && r.3 > 0.0).then_some(r)
}

/// True when a drawn object or a text label has been copied.
pub fn has() -> bool {
    CLIP.with(|c| !c.borrow().is_empty())
}

/// Drawn object `shape` of `layer` as a copy, with its bounding box's top-left corner in page points.
fn shape_clip(graph: &Graph, layer: usize, shape: usize) -> Option<(Clip, (f64, f64))> {
    let s = graph.layers.get(layer).and_then(|l| l.shapes.get(shape))?;
    let (fx, fy, fw, fh) = frame_pt(graph, layer)?;
    let p1 = (fx + s.x1 * fw, fy + s.y1 * fh);
    let p2 = (fx + s.x2 * fw, fy + s.y2 * fh);
    let (left, top) = (p1.0.min(p2.0), p1.1.min(p2.1));
    let clip = Clip::Shape { shape: s.clone(), ends: [(p1.0 - left, p1.1 - top), (p2.0 - left, p2.1 - top)] };
    Some((clip, (left, top)))
}

/// Text label `label` of `layer` as a copy, with its anchor in page points.
fn label_clip(graph: &Graph, layer: usize, label: usize) -> Option<(Clip, (f64, f64))> {
    let l = graph.layers.get(layer).and_then(|l| l.labels.get(label))?;
    let (fx, fy, fw, fh) = frame_pt(graph, layer)?;
    Some((Clip::Label(l.clone()), (fx + l.x * fw, fy + l.y * fh)))
}

/// Copies drawn object `shape` of `layer`; false when there is no such object.
pub fn copy(graph: &Graph, layer: usize, shape: usize) -> bool {
    let Some((clip, _)) = shape_clip(graph, layer, shape) else { return false };
    store(vec![(clip, (0.0, 0.0))]);
    true
}

/// The selected drawn objects and text labels as `(layer, is_label, index)`: in stacking order,
/// shapes before labels, each once; other selections are left out.
fn parts(selection: &[(usize, ObjectKind)]) -> Vec<(usize, bool, usize)> {
    let mut all: Vec<(usize, bool, usize)> = selection
        .iter()
        .filter_map(|&(layer, kind)| match kind {
            ObjectKind::Shape(i) => Some((layer, false, i)),
            ObjectKind::Label(i) => Some((layer, true, i)),
            _ => None,
        })
        .collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// Copies the selected drawn objects and text labels (T125) together, their places relative to
/// each other kept; false when none of the selection is one of them.
pub fn copy_all(graph: &Graph, selection: &[(usize, ObjectKind)]) -> bool {
    let found: Vec<Entry> = parts(selection)
        .into_iter()
        .filter_map(|(layer, label, i)| if label { label_clip(graph, layer, i) } else { shape_clip(graph, layer, i) })
        .collect();
    if found.is_empty() {
        return false;
    }
    let left = found.iter().map(|e| e.1.0).fold(f64::INFINITY, f64::min);
    let top = found.iter().map(|e| e.1.1).fold(f64::INFINITY, f64::min);
    store(found.into_iter().map(|(clip, (x, y))| (clip, (x - left, y - top))).collect());
    true
}

/// Removes the selected drawn objects and text labels of `graph` (the Cut of T125), from the last
/// index down so that the others keep theirs.
pub fn remove_all(graph: &mut Graph, selection: &[(usize, ObjectKind)]) {
    for (layer, label, i) in parts(selection).into_iter().rev() {
        let Some(l) = graph.layers.get_mut(layer) else { continue };
        if label {
            if i < l.labels.len() {
                l.labels.remove(i);
            }
        } else if i < l.shapes.len() {
            l.shapes.remove(i);
        }
    }
}

/// Copies an axis title as a text label (T148): `text` is the title as shown, with the axis's
/// title font, turned 90 degrees for a vertical axis.
pub fn copy_title(graph: &Graph, layer: usize, vertical: bool, text: String) -> bool {
    let Some(l) = graph.layers.get(layer) else { return false };
    let axis = if vertical { &l.y_axis } else { &l.x_axis };
    let mut label = TextLabel::new(text, 0.0, 0.0, axis.title_font.clone());
    if vertical {
        label.rotation_deg = 90.0;
    }
    store(vec![(Clip::Label(label), (0.0, 0.0))]);
    true
}

/// Copies the legend of `layer` as a text label (T178): `text` is the legend's text as it is
/// drawn (Origin's notation, `\l(n)` and `%(n)` kept, so the pasted label shows the same symbols
/// and names), with the legend's font. False when there is no such layer.
pub fn copy_legend(graph: &Graph, layer: usize, text: String) -> bool {
    let Some(l) = graph.layers.get(layer) else { return false };
    let label = TextLabel::new(text, 0.0, 0.0, l.legend.font.clone());
    store(vec![(Clip::Label(label), (0.0, 0.0))]);
    true
}

/// Copies text label `label` of `layer`; false when there is no such label.
pub fn copy_label(graph: &Graph, layer: usize, label: usize) -> bool {
    let Some(l) = graph.layers.get(layer).and_then(|l| l.labels.get(label)) else { return false };
    store(vec![(Clip::Label(l.clone()), (0.0, 0.0))]);
    true
}

/// The copied objects placed on `layer` of `graph`: the set's top-left corner at the page point
/// `page` and each object at its offset from it (a drawn object with its bounding box's corner
/// there, a label with its anchor); empty when nothing is copied or the layer is missing.
pub fn placed_all(graph: &Graph, layer: usize, page: (f64, f64)) -> Vec<Pasted> {
    let clips = CLIP.with(|c| c.borrow().clone());
    let Some((fx, fy, fw, fh)) = frame_pt(graph, layer) else { return Vec::new() };
    clips
        .into_iter()
        .filter_map(|(clip, (dx, dy))| {
            let at = (page.0 + dx, page.1 + dy);
            match clip {
                Clip::Shape { shape, ends } => {
                    let to = |(ex, ey): (f64, f64)| ((at.0 + ex - fx) / fw, (at.1 + ey - fy) / fh);
                    let ((x1, y1), (x2, y2)) = (to(ends[0]), to(ends[1]));
                    // A pasted copy is not in the source's group (T162).
                    Some(Pasted::Shape(Shape { x1, y1, x2, y2, group: None, ..shape }))
                }
                Clip::Label(label) => label_at(graph, layer, at, label).map(Pasted::Label),
            }
        })
        .collect()
}

/// The first of `placed_all` (tests).
#[cfg(test)]
fn placed(graph: &Graph, layer: usize, page: (f64, f64)) -> Option<Pasted> {
    placed_all(graph, layer, page).into_iter().next()
}

/// `label` with its anchor at the page point `page`, in no group; `None` when the layer is missing.
pub fn label_at(graph: &Graph, layer: usize, page: (f64, f64), label: TextLabel) -> Option<TextLabel> {
    let (fx, fy, fw, fh) = frame_pt(graph, layer)?;
    Some(TextLabel { x: (page.0 - fx) / fw, y: (page.1 - fy) / fh, group: None, ..label })
}

/// A picture object (T216) for a PNG of `width_px` x `height_px` with its top left corner at the page
/// point `page`: 96 pixels to the inch (0.75 point a pixel), made smaller, keeping its proportions,
/// to fit two thirds of the page. `None` when the layer is not there.
pub fn picture_at(graph: &Graph, layer: usize, page: (f64, f64), picture: argos_core::shape::Picture) -> Option<Shape> {
    let (fx, fy, fw, fh) = frame_pt(graph, layer)?;
    let (mut w, mut h) = (f64::from(picture.width_px.max(1)) * 0.75, f64::from(picture.height_px.max(1)) * 0.75);
    let k = (graph.page.width_pt * 2.0 / 3.0 / w).min(graph.page.height_pt * 2.0 / 3.0 / h).min(1.0);
    w *= k;
    h *= k;
    let at = ((page.0 - fx) / fw, (page.1 - fy) / fh);
    Some(Shape::picture(picture, at, (w / fw, h / fh)))
}

/// Forgets the copied object (tests).
#[cfg(test)]
pub fn clear() {
    store(Vec::new());
}

#[cfg(test)]
mod tests {
    use super::*;
    use argos_core::graph::Frame;
    use argos_core::ids::WindowId;
    use argos_core::shape::ShapeKind;
    use argos_core::template::Template;

    #[test]
    fn a_copy_keeps_its_size_in_points_and_its_direction_in_another_frame() {
        clear();
        let mut g = Template::Line.new_graph(WindowId(1), "Graph1");
        g.page.width_pt = 400.0;
        g.page.height_pt = 200.0;
        g.layers[0].frame = Frame { left: 0.0, top: 0.0, width: 1.0, height: 1.0 };
        // An arrow from (300, 150) back to (100, 50) points.
        g.layers[0].shapes.push(Shape::new(ShapeKind::Arrow, (0.75, 0.75), (0.25, 0.25)));
        assert!(!has());
        assert!(copy(&g, 0, 0));
        assert!(!copy(&g, 0, 5), "no such object");
        // Into a frame half as wide, at page point (10, 20): still 200 x 100 points.
        let mut dest = g.clone();
        dest.layers[0].frame = Frame { left: 0.0, top: 0.0, width: 0.5, height: 1.0 };
        let Some(Pasted::Shape(s)) = placed(&dest, 0, (10.0, 20.0)) else { panic!("a shape") };
        let pt = |x: f64, y: f64| (x * 200.0, y * 200.0);
        assert_eq!(pt(s.x1, s.y1), (210.0, 120.0), "the start stays bottom right");
        assert_eq!(pt(s.x2, s.y2), (10.0, 20.0), "the head end at the corner");
        assert_eq!((s.kind, s.head_pt), (ShapeKind::Arrow, Shape::DEFAULT_HEAD_PT));
        // Deleting the source does not change the copy.
        g.layers[0].shapes.clear();
        assert_eq!(placed(&dest, 0, (10.0, 20.0)), Some(Pasted::Shape(s)));
        assert_eq!(placed(&dest, 3, (0.0, 0.0)), None, "no such layer");
    }

    #[test]
    fn a_label_is_pasted_with_its_anchor_at_the_point() {
        clear();
        let mut g = Template::Line.new_graph(WindowId(1), "Graph1");
        g.page.width_pt = 400.0;
        g.page.height_pt = 200.0;
        g.layers[0].frame = Frame { left: 0.0, top: 0.0, width: 1.0, height: 1.0 };
        let font = g.layers[0].legend.font.clone();
        g.layers[0].labels.push(TextLabel::new("hello", 0.1, 0.1, font));
        assert!(!copy_label(&g, 0, 1));
        assert!(copy_label(&g, 0, 0));
        let Some(Pasted::Label(l)) = placed(&g, 0, (100.0, 50.0)) else { panic!("a label") };
        assert_eq!((l.text.as_str(), l.x, l.y), ("hello", 0.25, 0.25));
    }

    #[test]
    fn several_objects_keep_their_places_relative_to_each_other() {
        clear();
        let mut g = Template::Line.new_graph(WindowId(1), "Graph1");
        g.page.width_pt = 400.0;
        g.page.height_pt = 200.0;
        g.layers[0].frame = Frame { left: 0.0, top: 0.0, width: 1.0, height: 1.0 };
        // A rectangle with its corner at (100, 50) points and a label anchored at (40, 120).
        g.layers[0].shapes.push(Shape::new(ShapeKind::Rectangle, (0.25, 0.25), (0.5, 0.5)));
        let font = g.layers[0].legend.font.clone();
        g.layers[0].labels.push(TextLabel::new("note", 0.1, 0.6, font));
        assert!(!copy_all(&g, &[(0, ObjectKind::Shape(5))]), "nothing of the selection exists");
        let selection = [(0, ObjectKind::Label(0)), (0, ObjectKind::Shape(0))];
        assert!(copy_all(&g, &selection));
        assert!(has());
        // Into a frame half as wide, the set's corner at (10, 20): the rectangle's corner at (70, 20),
        // the label's anchor at (10, 90), as before the copy.
        let mut dest = g.clone();
        dest.layers[0].frame = Frame { left: 0.0, top: 0.0, width: 0.5, height: 1.0 };
        let pasted = placed_all(&dest, 0, (10.0, 20.0));
        assert_eq!(pasted.len(), 2, "shape then label, in their stacking order");
        let Pasted::Shape(s) = &pasted[0] else { panic!("the rectangle first") };
        let Pasted::Label(l) = &pasted[1] else { panic!("the label second") };
        assert_eq!((s.x1 * 200.0, s.y1 * 200.0), (70.0, 20.0), "{s:?}");
        assert_eq!((s.x2 * 200.0, s.y2 * 200.0), (170.0, 70.0), "{s:?}");
        assert_eq!((l.x * 200.0, l.y * 200.0), (10.0, 90.0), "{l:?}");
        assert!(s.group.is_none() && l.group.is_none(), "copies are in no group");
        // A second paste puts the same set again, and a missing layer gets nothing.
        assert_eq!(placed_all(&dest, 0, (10.0, 20.0)), pasted);
        assert!(placed_all(&dest, 3, (0.0, 0.0)).is_empty());
        // Cut: the selected objects go, the others keep their indices.
        g.layers[0].shapes.push(Shape::new(ShapeKind::Ellipse, (0.1, 0.1), (0.2, 0.2)));
        remove_all(&mut g, &selection);
        assert_eq!(g.layers[0].shapes.len(), 1);
        assert_eq!(g.layers[0].shapes[0].kind, ShapeKind::Ellipse);
        assert!(g.layers[0].labels.is_empty());
        // One object copied alone keeps the one-object behaviour: its corner is the clicked point.
        // (Its corner is at (40, 20) in the full frame; the ellipse's corner is what Paste places.)
        assert!(copy_all(&g, &[(0, ObjectKind::Shape(0))]));
        let Some(Pasted::Shape(one)) = placed(&dest, 0, (10.0, 20.0)) else { panic!("a shape") };
        assert_eq!((one.x1 * 200.0, one.y1 * 200.0), (10.0, 20.0), "{one:?}");
    }
}
