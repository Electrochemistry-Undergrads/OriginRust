//! Drawn objects of a graph layer: lines, arrows, rectangles and ellipses (Origin's Line, Arrow,
//! Rectangle and Circle tools). Their places are fractions of the layer frame, like a text label
//! (graphing spec section 16.2): `(0, 0)` is the top left corner of the frame, `(1, 1)` the
//! bottom right, values outside 0 to 1 are allowed.

use crate::Color;
use crate::graph::Dash;
use serde::{Deserialize, Serialize};

/// What a drawn object is.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ShapeKind {
    /// A straight line from `(x1, y1)` to `(x2, y2)`.
    #[default]
    Line,
    /// A line with an arrow head at its end `(x2, y2)` (and at its start, see `Shape::head_at_start`).
    Arrow,
    /// The rectangle with corners `(x1, y1)` and `(x2, y2)`.
    Rectangle,
    /// The ellipse inscribed in that rectangle.
    Ellipse,
    /// A picture (the graph page's Insert Images From Files..., T216) stretched over that rectangle.
    /// Not one of the drawing tools.
    Image,
    /// A closed freeform outline (Origin's Region tool, T479): the points of `Shape::outline`, which are
    /// placed in the rectangle with corners `(x1, y1)` and `(x2, y2)`.
    Region,
}

impl ShapeKind {
    pub const ALL: [ShapeKind; 5] =
        [ShapeKind::Line, ShapeKind::Arrow, ShapeKind::Rectangle, ShapeKind::Ellipse, ShapeKind::Region];

    /// A line or an arrow (has two end points, not a box).
    pub fn is_linear(self) -> bool {
        matches!(self, ShapeKind::Line | ShapeKind::Arrow)
    }

    /// Origin's name of the tool.
    pub fn name(self) -> &'static str {
        match self {
            ShapeKind::Line => "Line",
            ShapeKind::Arrow => "Arrow",
            ShapeKind::Rectangle => "Rectangle",
            ShapeKind::Ellipse => "Circle",
            ShapeKind::Image => "Picture",
            ShapeKind::Region => "Region",
        }
    }
}

/// One drawn object of a layer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub kind: ShapeKind,
    /// First point (fractions of the layer frame): the start of a line, one corner of a box.
    pub x1: f64,
    pub y1: f64,
    /// Second point: the end of a line, the opposite corner of a box.
    pub x2: f64,
    pub y2: f64,
    pub color: Color,
    pub width_pt: f64,
    #[serde(default)]
    pub dash: Dash,
    /// Fill of a rectangle or ellipse; `None` leaves it empty (the default).
    #[serde(default)]
    pub fill: Option<Color>,
    /// Arrow head length in points, measured along the line (arrows only).
    #[serde(default = "default_head")]
    pub head_pt: f64,
    /// The width of the head in points; without one it is 0.7 of the length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head_width_pt: Option<f64>,
    /// The arrow also has a head at its start.
    #[serde(default)]
    pub head_at_start: bool,
    /// The Object Edit group the object belongs to (T162): drawn objects and labels of one layer
    /// with the same number are selected and moved together. Saved only when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u32>,
    /// The picture of an [`ShapeKind::Image`] object (T216); `None` for every other kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<Picture>,
    /// The points of a [`ShapeKind::Region`] outline (T479), as fractions of the object's rectangle
    /// (`(0, 0)` its corner `(x1, y1)`, `(1, 1)` the corner `(x2, y2)`), so that moving or resizing the
    /// rectangle moves and stretches the outline. Empty for every other kind.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outline: Vec<(f64, f64)>,
    /// The object is drawn before the plots of its layer, so that they cover it (T744).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub behind_data: bool,
}

/// A PNG picture kept in the project (written as base64 text), with its size in pixels.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    #[serde(with = "crate::worksheet::base64_bytes")]
    pub png: std::sync::Arc<Vec<u8>>,
    pub width_px: u32,
    pub height_px: u32,
}

/// Without the bytes: what a drawn graph reads off its `Debug` form (see [`crate::drawn`]) must not write out a
/// picture of some megabytes.
impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Picture { png, width_px, height_px } = self;
        f.debug_struct("Picture")
            .field("png_bytes", &png.len())
            .field("width_px", width_px)
            .field("height_px", height_px)
            .finish()
    }
}

fn default_head() -> f64 {
    Shape::DEFAULT_HEAD_PT
}

impl Shape {
    /// Arrow head length of a new arrow: Origin's Arrow tool gives Length 10 (and Width 5), measured
    /// in its Object Properties (graphing spec 17).
    pub const DEFAULT_HEAD_PT: f64 = 10.0;
    /// Line width of a new object: Origin's Line, Arrow and Rectangle tools give 0.5 (measured).
    pub const DEFAULT_WIDTH_PT: f64 = 0.5;
    /// Fill of a new rectangle: Origin's Rectangle tool fills with "LT Gray" (measured).
    pub const DEFAULT_RECT_FILL: Color = Color::rgb(192, 192, 192);

    /// A new black object of `kind` with the given corners.
    pub fn new(kind: ShapeKind, (x1, y1): (f64, f64), (x2, y2): (f64, f64)) -> Shape {
        Shape {
            kind,
            x1,
            y1,
            x2,
            y2,
            color: Color::BLACK,
            width_pt: Self::DEFAULT_WIDTH_PT,
            dash: Dash::Solid,
            fill: (kind == ShapeKind::Rectangle).then_some(Self::DEFAULT_RECT_FILL),
            head_pt: Self::DEFAULT_HEAD_PT,
            head_width_pt: None,
            behind_data: false,
            head_at_start: false,
            group: None,
            picture: None,
            outline: Vec::new(),
        }
    }

    /// A Region outline (T479) through `points` (fractions of the layer frame), closed from the last point
    /// back to the first; its rectangle is the points' bounding box. `None` for fewer than three points or
    /// points that span no area.
    pub fn region(points: &[(f64, f64)]) -> Option<Shape> {
        if points.len() < 3 || points.iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) {
            return None;
        }
        let (mut lo_x, mut hi_x, mut lo_y, mut hi_y) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for &(x, y) in points {
            (lo_x, hi_x, lo_y, hi_y) = (lo_x.min(x), hi_x.max(x), lo_y.min(y), hi_y.max(y));
        }
        let (w, h) = (hi_x - lo_x, hi_y - lo_y);
        if w <= 0.0 || h <= 0.0 {
            return None;
        }
        let mut s = Shape::new(ShapeKind::Region, (lo_x, lo_y), (hi_x, hi_y));
        s.outline = points.iter().map(|&(x, y)| ((x - lo_x) / w, (y - lo_y) / h)).collect();
        Some(s)
    }

    /// The points of a Region outline as fractions of the layer frame (empty for other kinds).
    pub fn outline_points(&self) -> Vec<(f64, f64)> {
        let (w, h) = (self.x2 - self.x1, self.y2 - self.y1);
        self.outline.iter().map(|&(u, v)| (self.x1 + u * w, self.y1 + v * h)).collect()
    }

    /// Whether the frame fraction `(x, y)` is inside the Region outline (the even-odd rule, so a
    /// self-crossing lasso leaves out the parts it encloses twice). False for other kinds.
    pub fn outline_contains(&self, (x, y): (f64, f64)) -> bool {
        let pts = self.outline_points();
        let mut inside = false;
        let mut j = pts.len().wrapping_sub(1);
        for i in 0..pts.len() {
            let ((xi, yi), (xj, yj)) = (pts[i], pts[j]);
            if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                inside = !inside;
            }
            j = i;
        }
        inside
    }

    /// A picture object (T216) with its top left corner at `at` and `size` fractions of the frame,
    /// without a border.
    pub fn picture(picture: Picture, at: (f64, f64), size: (f64, f64)) -> Shape {
        let mut s = Shape::new(ShapeKind::Image, at, (at.0 + size.0, at.1 + size.1));
        s.width_pt = 0.0;
        s.fill = None;
        s.picture = Some(picture);
        s
    }

    /// Moves the whole object by `(dx, dy)` fractions.
    pub fn translate(&mut self, dx: f64, dy: f64) {
        self.x1 += dx;
        self.x2 += dx;
        self.y1 += dy;
        self.y2 += dy;
    }
}

/// `(x2, y2)` after Shift is held while dragging from `(x1, y1)`, in page points `(w, h)` of the
/// layer frame (fractions are not isotropic): a line or arrow snaps to the nearest of horizontal,
/// vertical and 45 degrees; a rectangle becomes a square and an ellipse a circle (the longer side
/// wins).
pub fn constrain(kind: ShapeKind, from: (f64, f64), to: (f64, f64), frame: (f64, f64)) -> (f64, f64) {
    let (dx, dy) = ((to.0 - from.0) * frame.0, (to.1 - from.1) * frame.1);
    let (nx, ny) = if kind.is_linear() {
        let angle = dy.atan2(dx).to_degrees();
        let snapped = (angle / 45.0).round() * 45.0;
        let len = dx.hypot(dy);
        match snapped.rem_euclid(180.0) as i32 {
            0 => (len * snapped.to_radians().cos().signum(), 0.0),
            90 => (0.0, len * snapped.to_radians().sin().signum()),
            _ => {
                let s = len / std::f64::consts::SQRT_2;
                (s * dx.signum(), s * dy.signum())
            }
        }
    } else {
        let s = dx.abs().max(dy.abs());
        (s * dx.signum(), s * dy.signum())
    };
    (from.0 + nx / frame.0, from.1 + ny / frame.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_snaps_lines_to_axes_and_diagonals() {
        let frame = (400.0, 200.0);
        // Nearly horizontal (about 5 degrees): horizontal, same length.
        let (x, y) = constrain(ShapeKind::Line, (0.1, 0.5), (0.6, 0.55), frame);
        assert!((y - 0.5).abs() < 1e-12);
        let len = (0.5f64 * 400.0).hypot(0.05 * 200.0);
        assert!(((x - 0.1) * 400.0 - len).abs() < 1e-9);
        // Nearly vertical, upwards.
        let (x, y) = constrain(ShapeKind::Arrow, (0.5, 0.5), (0.51, 0.1), frame);
        assert!((x - 0.5).abs() < 1e-12 && y < 0.1 + 1e-3);
        // Diagonal: equal page distances.
        let (x, y) = constrain(ShapeKind::Line, (0.2, 0.2), (0.4, 0.5), frame);
        assert!((((x - 0.2) * 400.0).abs() - ((y - 0.2) * 200.0).abs()).abs() < 1e-9);
        assert!(x > 0.2 && y > 0.2);
    }

    #[test]
    fn shift_makes_boxes_square_in_page_points() {
        let (x, y) = constrain(ShapeKind::Rectangle, (0.1, 0.1), (0.5, 0.2), (400.0, 200.0));
        // dx = 160 pt, dy = 20 pt: the longer side, 160 pt, wins on both axes.
        assert!((x - 0.5).abs() < 1e-12);
        assert!(((y - 0.1) * 200.0 - 160.0).abs() < 1e-9);
        let (x, y) = constrain(ShapeKind::Ellipse, (0.5, 0.5), (0.4, 0.9), (400.0, 200.0));
        // dx = -40 pt, dy = 80 pt: the longer side wins, so the point is (0.3, 0.9).
        assert!((x - 0.3).abs() < 1e-12 && (y - 0.9).abs() < 1e-12, "{x} {y}");
    }

    #[test]
    fn a_shape_round_trips_and_old_json_gets_defaults() {
        let mut s = Shape::new(ShapeKind::Arrow, (0.1, 0.2), (0.7, 0.3));
        s.head_at_start = true;
        s.fill = Some(Color::BLACK);
        s.dash = Dash::Dash;
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Shape>(&json).unwrap(), s);
        let minimal = r##"{"kind":"rectangle","x1":0,"y1":0,"x2":1,"y2":1,
            "color":"#000000","width_pt":2}"##;
        let r: Shape = serde_json::from_str(minimal).unwrap();
        assert_eq!((r.fill, r.dash, r.head_pt, r.head_at_start), (None, Dash::Solid, Shape::DEFAULT_HEAD_PT, false));
    }

    #[test]
    fn a_layer_without_drawn_objects_saves_no_key_and_old_files_load_unchanged() {
        use crate::template::Template;
        let mut project = crate::Project::default();
        let id = project.add_graph(Template::Line);
        let layer = &project.graph(id).unwrap().layers[0];
        let mut value = serde_json::to_value(layer).unwrap();
        assert!(value.get("shapes").is_none(), "an empty list is not written");
        // A file written before drawn objects existed has no "shapes" key.
        let old: crate::graph::Layer = serde_json::from_value(value.clone()).unwrap();
        assert!(old.shapes.is_empty());
        assert_eq!(serde_json::to_value(&old).unwrap(), value);
        // With objects the key appears and round trips.
        let mut with = old.clone();
        with.shapes.push(Shape::new(ShapeKind::Line, (0.0, 0.0), (1.0, 1.0)));
        value = serde_json::to_value(&with).unwrap();
        assert_eq!(value["shapes"].as_array().map(Vec::len), Some(1));
        assert_eq!(serde_json::from_value::<crate::graph::Layer>(value).unwrap().shapes, with.shapes);
    }

    #[test]
    fn a_picture_object_round_trips_with_its_bytes() {
        let pic = Picture { png: std::sync::Arc::new(vec![137, 80, 78, 71, 1, 2, 3]), width_px: 2, height_px: 1 };
        let s = Shape::picture(pic.clone(), (0.1, 0.2), (0.3, 0.15));
        assert_eq!((s.kind, s.x2, s.width_pt), (ShapeKind::Image, 0.4, 0.0));
        let json = serde_json::to_string(&s).unwrap();
        let back: Shape = serde_json::from_str(&json).unwrap();
        assert_eq!(back.picture, Some(pic));
        assert!(!ShapeKind::ALL.contains(&ShapeKind::Image), "not a drawing tool");
    }

    #[test]
    fn a_region_keeps_its_outline_through_moves_and_resizes() {
        // T479: an L-shaped lasso
        let pts = [(0.2, 0.2), (0.6, 0.2), (0.6, 0.4), (0.4, 0.4), (0.4, 0.8), (0.2, 0.8)];
        let mut s = Shape::region(&pts).unwrap();
        assert_eq!((s.kind, s.x1, s.y1, s.x2, s.y2), (ShapeKind::Region, 0.2, 0.2, 0.6, 0.8));
        assert!(s.outline_contains((0.3, 0.7)), "in the stem of the L");
        assert!(s.outline_contains((0.5, 0.3)), "in the foot of the L");
        assert!(!s.outline_contains((0.5, 0.6)), "in the notch");
        s.translate(0.1, 0.0);
        assert!(s.outline_contains((0.4, 0.7)) && !s.outline_contains((0.25, 0.7)));
        // a resize of the rectangle stretches the outline
        s.x2 = 1.1;
        let p = s.outline_points();
        assert!((p[1].0 - 1.1).abs() < 1e-12 && (p[0].0 - 0.3).abs() < 1e-12);
        assert!(Shape::region(&[(0.1, 0.1), (0.2, 0.2)]).is_none(), "two points");
        assert!(Shape::region(&[(0.1, 0.1), (0.2, 0.1), (0.3, 0.1)]).is_none(), "no area");
        let back: Shape = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        let plain = serde_json::to_string(&Shape::new(ShapeKind::Line, (0.0, 0.0), (1.0, 1.0))).unwrap();
        assert!(!plain.contains("picture"));
    }
}
