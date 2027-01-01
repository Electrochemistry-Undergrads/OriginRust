//! Layout page windows (T237): a page that shows pictures of the project's graphs, as Origin's
//! File > New > Layout makes, for arranging graphs for print. The page size and where added objects
//! land are measured from Origin (`docs/spec/layout-page.md`).

use crate::color::Color;
use crate::graph::Dash;
use crate::ids::WindowId;
use serde::{Deserialize, Serialize};

/// The smallest side of a dragged object, as a fraction of the page.
const MIN_SIDE: f64 = 0.005;

/// A picture file on a layout page (T823): the bytes of a PNG or JPEG file, kept in the project as they
/// are (written as base64 text), and its size in pixels.
#[derive(Clone, Debug, Eq, Serialize, Deserialize)]
pub struct LayoutPicture {
    #[serde(with = "crate::worksheet::base64_bytes")]
    pub file: std::sync::Arc<Vec<u8>>,
    pub width_px: u32,
    pub height_px: u32,
}

impl PartialEq for LayoutPicture {
    /// The copies of one picture share their bytes, which then need no comparing.
    fn eq(&self, other: &Self) -> bool {
        (self.width_px, self.height_px) == (other.width_px, other.height_px)
            && (std::sync::Arc::ptr_eq(&self.file, &other.file) || self.file == other.file)
    }
}

impl std::hash::Hash for LayoutPicture {
    /// Contents are hashed for every frame that is drawn, so a file of some megabytes is not read for it.
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (self.width_px, self.height_px, self.file.len()).hash(state);
    }
}

impl LayoutPicture {
    /// The media type of the file: `image/jpeg` or `image/png`.
    pub fn media_type(&self) -> &'static str {
        if self.file.starts_with(&[0xff, 0xd8]) { "image/jpeg" } else { "image/png" }
    }
}

/// What an item of a layout page shows.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum LayoutContent {
    /// A live picture of a graph window: it changes when the graph does.
    Graph { graph: WindowId },
    /// A live picture of sheet `sheet` (index) of workbook `book` (T237 slice 5).
    Sheet { book: WindowId, sheet: usize },
    /// Text on the page (T237 slice 8): lines in Arial, black, `size` points. A worksheet cell named in it
    /// (`%([Book]Sheet,column,row)`) shows the cell's value, as in a graph's text (T823).
    Text { text: String, size: u16 },
    /// A table (T823) in Arial, black, `size` points: the rows of `text` are its lines, tabs part the cells,
    /// as in a graph's table; its cells can name worksheet cells too.
    Table { text: String, size: u16 },
    /// A picture file (T823).
    Image { picture: LayoutPicture },
    /// A drawn object (T237 slice 11) filling the item's box: its line `color` and `width` in tenths
    /// of a point; a `fill` inside a rectangle or ellipse, an arrowhead at a line's end
    /// (slice 12), a dash style and an arrowhead at its start (T237 layout dashes).
    Shape {
        shape: LayoutShape,
        color: Color,
        width: u16,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fill: Option<Color>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        arrow: bool,
        /// Left out when solid, so a page that does not use it is saved as before.
        #[serde(default, skip_serializing_if = "is_solid")]
        dash: Dash,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        arrow_start: bool,
    },
}

fn is_solid(dash: &Dash) -> bool {
    *dash == Dash::Solid
}

/// The drawn objects of a layout page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutShape {
    Rectangle,
    Ellipse,
    /// From the top left corner of the box to the bottom right.
    Line,
    /// From the bottom left corner of the box to the top right.
    LineUp,
    /// Across the middle of the box, left to right (T237 slice 12).
    HLine,
    /// Down the middle of the box, top to bottom (T237 slice 12).
    VLine,
}

impl LayoutShape {
    pub const ALL: [LayoutShape; 6] = [
        LayoutShape::Rectangle,
        LayoutShape::Ellipse,
        LayoutShape::HLine,
        LayoutShape::VLine,
        LayoutShape::Line,
        LayoutShape::LineUp,
    ];

    /// A rectangle or an ellipse, which can be filled; the others are lines, which can have an
    /// arrowhead.
    pub fn closed(self) -> bool {
        matches!(self, LayoutShape::Rectangle | LayoutShape::Ellipse)
    }

    pub fn label(self) -> &'static str {
        match self {
            LayoutShape::Rectangle => "Rectangle",
            LayoutShape::Ellipse => "Ellipse",
            LayoutShape::Line => "Line (down)",
            LayoutShape::LineUp => "Line (up)",
            LayoutShape::HLine => "Line (horizontal)",
            LayoutShape::VLine => "Line (vertical)",
        }
    }
}

impl LayoutContent {
    /// Whether a picture holder can stand in for it on the screen (T823): a graph, a worksheet or a picture,
    /// not text, a table or a drawn object.
    pub fn is_picture(&self) -> bool {
        matches!(self, LayoutContent::Graph { .. } | LayoutContent::Sheet { .. } | LayoutContent::Image { .. })
    }

    /// The text of a text or a table.
    pub fn text(&self) -> Option<&String> {
        match self {
            LayoutContent::Text { text, .. } | LayoutContent::Table { text, .. } => Some(text),
            _ => None,
        }
    }

    pub(crate) fn text_mut(&mut self) -> Option<&mut String> {
        match self {
            LayoutContent::Text { text, .. } | LayoutContent::Table { text, .. } => Some(text),
            _ => None,
        }
    }

    /// The window the item shows; `None` for text.
    pub fn window(&self) -> Option<WindowId> {
        match *self {
            LayoutContent::Graph { graph } => Some(graph),
            LayoutContent::Sheet { book, .. } => Some(book),
            _ => None,
        }
    }
}

/// One object on the page; the rectangle is in fractions of the page (0,0 the top left).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayoutItem {
    pub content: LayoutContent,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// Layout > Set Picture Holder (T823): the screen shows an empty frame in place of the picture; prints
    /// and exports show the picture.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub holder: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayoutPage {
    pub id: WindowId,
    /// The short name, `Layout1`, `Layout2`, ...
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub long_name: String,
    /// The page size in points.
    pub width_pt: f64,
    pub height_pt: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<LayoutItem>,
    /// The page colour (Format > Layout Page..., T237 slice 6); white by default.
    #[serde(default = "white", skip_serializing_if = "is_white")]
    pub background: Color,
    /// The layout page's sticky note (T460).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sticky: Option<crate::sticky::StickyNote>,
}

fn white() -> Color {
    Color::WHITE
}

fn is_white(c: &Color) -> bool {
    *c == Color::WHITE
}

impl LayoutPage {
    /// The default page, as Origin 2016's new layout page (T274, measured 2026-11-21: `page.width`
    /// 6400 and `page.height` 4800 at `page.resx` 600 dpi), 10.667 x 8 in.
    pub const DEFAULT_SIZE_PT: (f64, f64) = (768.0, 576.0);

    pub fn new(id: WindowId, name: impl Into<String>) -> Self {
        let (width_pt, height_pt) = Self::DEFAULT_SIZE_PT;
        LayoutPage {
            id,
            name: name.into(),
            long_name: String::new(),
            width_pt,
            height_pt,
            items: Vec::new(),
            background: Color::WHITE,
            sticky: None,
        }
    }

    /// The window title: the short name, with the long name after it when there is one.
    pub fn title(&self) -> String {
        if self.long_name.is_empty() { self.name.clone() } else { format!("{} - {}", self.name, self.long_name) }
    }

    /// The width of a graph added by a click, in points: Origin's 1000 page units at 600 dpi (T237).
    pub const CLICK_WIDTH_PT: f64 = 120.0;

    /// Where Origin puts an object added by a click at `at` (fractions of the page), centred on it:
    /// a graph ([`aspect`] = its page's width / height) is 120 pt wide with its page's shape,
    /// whatever the sizes of the layout page and the graph page; a worksheet (`None`) is a 120 pt
    /// square. Returns (x, y, w, h) in fractions of the page; it may reach outside the page.
    pub fn click_rect(&self, at: (f64, f64), aspect: Option<f64>) -> (f64, f64, f64, f64) {
        let side = Self::CLICK_WIDTH_PT;
        let height = aspect.filter(|a| a.is_finite() && *a > 0.0).map_or(side, |a| side / a);
        let (w, h) = (side / self.width_pt, height / self.height_pt);
        (at.0 - w / 2.0, at.1 - h / 2.0, w, h)
    }

    /// Where Origin puts an object added by dragging from `from` to `to` (fractions of the page): a
    /// graph takes the drag's width from its left end and keeps its page's shape, whatever the
    /// drag's height (its top is where the button went down); a worksheet takes the dragged
    /// rectangle.
    pub fn drag_rect(&self, from: (f64, f64), to: (f64, f64), aspect: Option<f64>) -> (f64, f64, f64, f64) {
        let (x, w) = (from.0.min(to.0), (to.0 - from.0).abs().max(MIN_SIDE));
        match aspect.filter(|a| a.is_finite() && *a > 0.0) {
            Some(a) => (x, from.1, w, w * self.width_pt / a / self.height_pt),
            None => (x, from.1.min(to.1), w, (to.1 - from.1).abs().max(MIN_SIDE)),
        }
    }

    /// Where a picture of `w_pt` x `h_pt` points goes with its top left corner at `at` (fractions of the
    /// page; T823): at its size, or made smaller with its shape kept to fit two thirds of the page.
    /// Returns (x, y, w, h) in fractions of the page.
    pub fn picture_rect(&self, at: (f64, f64), (w_pt, h_pt): (f64, f64)) -> (f64, f64, f64, f64) {
        let (w, h) = (w_pt.max(0.75) / self.width_pt, h_pt.max(0.75) / self.height_pt);
        let k = (2.0 / 3.0 / w).min(2.0 / 3.0 / h).min(1.0);
        (at.0, at.1, w * k, h * k)
    }

    /// Puts `content` on the page in the rectangle `rect` (x, y, w, h in fractions of the page),
    /// above what is there.
    pub fn add_at(&mut self, content: LayoutContent, rect: (f64, f64, f64, f64)) -> usize {
        let (x, y, w, h) = rect;
        self.items.push(LayoutItem { content, x, y, w, h, holder: false });
        self.items.len() - 1
    }

    /// Layout > Add Rectangle / Ellipse / Line / Arrow: a black 1 pt `shape` (with an arrowhead when
    /// `arrow`) in the middle of the page, 30 % of its width and 20 % of its height.
    pub fn add_shape(&mut self, shape: LayoutShape, arrow: bool) -> usize {
        let content = LayoutContent::Shape {
            shape,
            color: Color::BLACK,
            width: 10,
            fill: None,
            arrow,
            dash: Dash::Solid,
            arrow_start: false,
        };
        self.items.push(LayoutItem { content, x: 0.35, y: 0.4, w: 0.3, h: 0.2, holder: false });
        self.items.len() - 1
    }

    /// Gives the page a new size, as OK in Format > Layout Page... does (measured): every object's
    /// top left corner keeps its place as fractions of the page; a graph, a worksheet and a text
    /// keep their size in points; a drawn object is stretched with the page. A picture and a table keep
    /// their size too (not measured).
    pub fn resize(&mut self, width_pt: f64, height_pt: f64) {
        let (fw, fh) = (self.width_pt / width_pt, self.height_pt / height_pt);
        for it in &mut self.items {
            if !matches!(it.content, LayoutContent::Shape { .. }) {
                (it.w, it.h) = (it.w * fw, it.h * fh);
            }
        }
        (self.width_pt, self.height_pt) = (width_pt, height_pt);
    }

    /// Rotate Page (measured): width and height change places and every object's top left corner
    /// keeps its place as fractions of the page. A graph keeps its shape and is scaled by the
    /// ratio of the new page width to the old; a worksheet and a drawn object are stretched with
    /// the page (a worksheet then shows other cells); a text keeps its size in points. A picture is
    /// turned as a graph and a table as a text (not measured).
    pub fn rotate(&mut self) {
        let (width, height) = (self.width_pt, self.height_pt);
        for it in &mut self.items {
            match it.content {
                // The width stays the same fraction; the height follows it in points.
                LayoutContent::Graph { .. } | LayoutContent::Image { .. } => {
                    it.h *= (height / width) * (height / width);
                }
                LayoutContent::Text { .. } | LayoutContent::Table { .. } => {
                    (it.w, it.h) = (it.w * width / height, it.h * height / width)
                }
                LayoutContent::Sheet { .. } | LayoutContent::Shape { .. } => {}
            }
        }
        (self.width_pt, self.height_pt) = (height, width);
    }

    /// Item `index` when a picture holder can stand in for it, and whether one does (T823).
    pub fn picture_at_index(&self, index: Option<usize>) -> Option<(usize, bool)> {
        let index = index?;
        self.items.get(index).filter(|i| i.content.is_picture()).map(|i| (index, i.holder))
    }

    /// The graphs the page shows.
    pub fn graphs(&self) -> impl Iterator<Item = WindowId> + '_ {
        self.items.iter().filter_map(|i| match i.content {
            LayoutContent::Graph { graph } => Some(graph),
            _ => None,
        })
    }

    /// Renumbers the windows the page names (when projects are appended).
    pub fn remap_windows(&mut self, map: &dyn Fn(WindowId) -> WindowId) {
        for it in &mut self.items {
            match &mut it.content {
                LayoutContent::Graph { graph } => *graph = map(*graph),
                LayoutContent::Sheet { book, .. } => *book = map(*book),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Project;
    use crate::template::Template;

    /// Objects of Origin's layout page measured 2026-12-23: a click on the page gives a graph 1000
    /// page units (600 dpi) wide, a worksheet 1000 x 1000. Origin's integers differ from the exact
    /// 1000 x 1000 * h / w by at most one unit (the rounding rule was not found), so the tolerance is
    /// 1.01 units.
    #[test]
    fn a_click_places_graphs_as_origin_does() {
        let mut p = Project::new();
        let id = p.add_layout();
        // (graph page width, height, Origin's object width, height) in page units.
        let cases = [
            (6432.0, 4923.0, 999.0, 765.0),
            (1200.0, 900.0, 1000.0, 750.0),
            (3000.0, 8000.0, 1000.0, 2667.0),
            (12000.0, 4000.0, 999.0, 333.0),
            (7000.0, 5000.0, 1001.0, 715.0),
            (5000.0, 7000.0, 1000.0, 1400.0),
            (1000.0, 9000.0, 1000.0, 9000.0),
            (6000.0, 4500.0, 1000.0, 750.0),
            (8888.0, 3333.0, 1000.0, 375.0),
            (7000.0, 3000.0, 1001.0, 429.0),
            (7000.0, 4000.0, 999.0, 571.0),
            (13000.0, 11000.0, 1001.0, 847.0),
            (9000.0, 7000.0, 999.0, 777.0),
            (11000.0, 3000.0, 1001.0, 273.0),
            (3000.0, 7000.0, 1000.0, 2333.0),
            (7000.0, 6000.0, 1000.0, 857.0),
        ];
        // Layout pages of 6400 x 4800 (the default), 12800 x 4800, 4800 x 6400 and 20000 x 15000.
        for (lw, lh) in [(6400.0, 4800.0), (12800.0, 4800.0), (4800.0, 6400.0), (20000.0, 15000.0)] {
            let l = p.layout_mut(id).unwrap();
            (l.width_pt, l.height_pt) = (lw * 0.12, lh * 0.12);
            for (gw, gh, ow, oh) in cases {
                let (x, y, w, h) = l.click_rect((0.5, 0.25), Some(gw / gh));
                let (wu, hu) = (w * lw, h * lh);
                assert!((wu - ow).abs() <= 1.01 && (hu - oh).abs() <= 1.01, "{gw} x {gh}: {wu} x {hu}");
                assert!((x + w / 2.0 - 0.5).abs() < 1e-12 && (y + h / 2.0 - 0.25).abs() < 1e-12, "centred");
            }
            let (_, _, w, h) = l.click_rect((0.5, 0.5), None);
            assert!((w * lw - 1000.0).abs() < 1e-9 && (h * lh - 1000.0).abs() < 1e-9, "a worksheet: {w} {h}");
        }
    }

    /// Origin's Rotate Page and Layout Page... OK on a page of 9000 x 3000 units with two graphs
    /// (the second not in its page's shape), a worksheet, a rectangle and a text (measured
    /// 2026-12-24), in page units: Rotate Page twice, then Width 20 in, Height 8 in, 10 x 10 in.
    /// Origin keeps integers and was up to 2 units from the exact values, so the tolerance is 2.5.
    #[test]
    fn a_new_page_size_and_rotate_page_move_objects_as_origin_does() {
        use super::{LayoutContent, LayoutShape};
        let mut p = Project::new();
        let g = p.add_graph(Template::Line);
        let book = p.add_workbook("Book1");
        let id = p.add_layout();
        let l = p.layout_mut(id).unwrap();
        (l.width_pt, l.height_pt) = (9000.0 * 0.12, 3000.0 * 0.12);
        let graph = LayoutContent::Graph { graph: g };
        let shape = LayoutContent::Shape {
            shape: LayoutShape::Rectangle,
            color: crate::Color::BLACK,
            width: 10,
            fill: None,
            arrow: false,
            dash: crate::graph::Dash::Solid,
            arrow_start: false,
        };
        let before = [
            (graph.clone(), [1000.0, 1500.0, 1200.0, 1200.0]),
            (graph, [2500.0, 100.0, 2000.0, 600.0]),
            (LayoutContent::Sheet { book, sheet: 0 }, [5000.0, 600.0, 2000.0, 1500.0]),
            (shape, [7200.0, 200.0, 1500.0, 1000.0]),
            (LayoutContent::Text { text: "Hello".into(), size: 22 }, [7000.0, 2400.0, 421.0, 207.0]),
        ];
        for (content, _) in before.clone() {
            l.add_at(content, (0.0, 0.0, 0.0, 0.0));
        }
        // Each step starts from Origin's integers of the step before, so its rounding does not
        // add up.
        let mut size = (9000.0, 3000.0);
        let mut units: [[f64; 4]; 5] = before.map(|b| b.1);
        let mut step = |to: Option<(f64, f64)>, want: [[f64; 4]; 5]| {
            (l.width_pt, l.height_pt) = (size.0 * 0.12, size.1 * 0.12);
            for (it, [x, y, w, h]) in l.items.iter_mut().zip(units) {
                (it.x, it.y, it.w, it.h) = (x / size.0, y / size.1, w / size.0, h / size.1);
            }
            match to {
                Some((w, h)) => l.resize(w * 0.12, h * 0.12),
                None => l.rotate(),
            }
            size = to.unwrap_or((size.1, size.0));
            let got_size = (l.width_pt / 0.12, l.height_pt / 0.12);
            assert!((got_size.0 - size.0).abs() < 1e-6 && (got_size.1 - size.1).abs() < 1e-6, "{got_size:?}");
            for (i, (it, o)) in l.items.iter().zip(want).enumerate() {
                let got = [it.x * size.0, it.y * size.1, it.w * size.0, it.h * size.1];
                assert!(got.iter().zip(o).all(|(a, b)| (a - b).abs() <= 2.5), "{size:?} item {i}: {got:?} {o:?}");
            }
            units = want;
        };
        step(
            None,
            [
                [334.0, 4500.0, 400.0, 399.0],
                [834.0, 300.0, 667.0, 198.0],
                [1667.0, 1800.0, 667.0, 4500.0],
                [2400.0, 600.0, 500.0, 3000.0],
                [2333.0, 7202.0, 421.0, 207.0],
            ],
        );
        step(
            None,
            [
                [1002.0, 1500.0, 1200.0, 1197.0],
                [2502.0, 100.0, 2001.0, 594.0],
                [5001.0, 600.0, 2001.0, 1500.0],
                [7201.0, 200.0, 1500.0, 1000.0],
                [7001.0, 2400.0, 421.0, 207.0],
            ],
        );
        step(
            Some((12000.0, 3000.0)),
            [
                [1336.0, 1500.0, 1200.0, 1197.0],
                [3336.0, 100.0, 2001.0, 594.0],
                [6668.0, 600.0, 2001.0, 1500.0],
                [9601.0, 200.0, 2000.0, 1000.0],
                [9335.0, 2400.0, 421.0, 207.0],
            ],
        );
        step(
            Some((12000.0, 4800.0)),
            [
                [1336.0, 2400.0, 1200.0, 1197.0],
                [3336.0, 160.0, 2001.0, 594.0],
                [6668.0, 960.0, 2001.0, 1500.0],
                [9601.0, 320.0, 2000.0, 1600.0],
                [9335.0, 3840.0, 421.0, 207.0],
            ],
        );
        step(
            Some((6000.0, 6000.0)),
            [
                [668.0, 2999.0, 1200.0, 1197.0],
                [1668.0, 200.0, 2001.0, 594.0],
                [3334.0, 1200.0, 2001.0, 1500.0],
                [4801.0, 400.0, 1000.0, 2000.0],
                [4667.0, 4800.0, 421.0, 207.0],
            ],
        );
    }

    /// Origin's drags on a 6400 x 4800 page (measured 2026-12-23), in page units. A graph page of
    /// 6432 x 4923: dragged (596, 545) 2553 x 681 it was (596, 545, 2535 x 1940), and dragged
    /// (1900, 1900) 253 x 2532 it was 248 x 190: the width follows the drag (to a screen pixel,
    /// 17 units in the first, 6 in the second), the height the graph page. A worksheet takes the rectangle.
    #[test]
    fn a_drag_places_graphs_by_width_and_worksheets_by_the_rectangle() {
        let mut p = Project::new();
        let id = p.add_layout();
        let l = p.layout(id).unwrap();
        let units = |r: (f64, f64, f64, f64)| (r.0 * 6400.0, r.1 * 4800.0, r.2 * 6400.0, r.3 * 4800.0);
        let at = |x: f64, y: f64| (x / 6400.0, y / 4800.0);
        let g = Some(6432.0 / 4923.0);
        let (x, y, w, h) = units(l.drag_rect(at(596.0, 545.0), at(596.0 + 2535.0, 545.0 + 681.0), g));
        assert!((x - 596.0).abs() < 1e-9 && (y - 545.0).abs() < 1e-9 && (w - 2535.0).abs() < 1e-9);
        assert!((h - 1940.0).abs() <= 1.0, "{h}");
        let (_, _, w, h) = units(l.drag_rect(at(1169.0, 968.0), at(1417.0, 3500.0), g));
        assert!((w - 248.0).abs() < 1e-9 && (h - 190.0).abs() <= 1.0, "{w} x {h}");
        let sheet = units(l.drag_rect(at(698.0, 477.0), at(698.0 + 5107.0, 477.0 + 1191.0), None));
        assert!((sheet.2 - 5107.0).abs() < 1e-9 && (sheet.3 - 1191.0).abs() < 1e-9, "{sheet:?}");
    }

    #[test]
    fn a_layout_page_keeps_its_objects_and_is_saved_renamed_and_duplicated() {
        let mut p = Project::new();
        let g = p.add_graph(Template::Line);
        let id = p.add_layout();
        assert_eq!(p.layout(id).unwrap().name, "Layout1");
        let l = p.layout(id).unwrap();
        assert_eq!((l.width_pt, l.height_pt), (768.0, 576.0), "Origin 2016's 6400 x 4800 at 600 dpi");
        let l = p.layout_mut(id).unwrap();
        let graph = super::LayoutContent::Graph { graph: g };
        assert_eq!(l.add_at(graph.clone(), l.click_rect((0.3, 0.3), Some(4.0 / 3.0))), 0);
        assert_eq!(l.add_at(graph, l.click_rect((0.7, 0.3), Some(4.0 / 3.0))), 1);
        p.rename_window(id, "Figure").unwrap();
        assert_eq!(p.window(id).unwrap().title(), "Figure");
        let c = p.duplicate_window(id).unwrap();
        assert_eq!(p.layout(c).unwrap().items.len(), 2);
        let json = serde_json::to_string(&p).unwrap();
        let page_json = serde_json::to_string(p.layout(id).unwrap()).unwrap();
        assert!(!page_json.contains("background"), "a white page leaves it out");
        let back: Project = serde_json::from_str(&json).unwrap();
        assert_eq!(back.layout(id), p.layout(id));
        assert_eq!(back.layout(id).unwrap().graphs().collect::<Vec<_>>(), [g, g]);
        // A worksheet item and a text are saved and are not among the graphs.
        let book = p.add_workbook("Book1");
        let l = p.layout_mut(id).unwrap();
        let sheet = super::LayoutContent::Sheet { book, sheet: 0 };
        assert_eq!(l.add_at(sheet.clone(), (0.4, 0.5, 0.15625, 0.25)), 2);
        assert_eq!(l.items[2].content, sheet);
        assert_eq!(l.items[2].content.window(), Some(book));
        let text = super::LayoutContent::Text { text: "Figure 1".into(), size: 22 };
        assert_eq!(l.add_at(text, (0.45, 0.04, 0.1, 0.05)), 3);
        assert_eq!(l.items[3].content.window(), None);
        assert_eq!(l.add_shape(super::LayoutShape::Ellipse, false), 4);
        assert_eq!(
            l.items[4].content,
            super::LayoutContent::Shape {
                shape: super::LayoutShape::Ellipse,
                color: crate::Color::BLACK,
                width: 10,
                fill: None,
                arrow: false,
                dash: crate::graph::Dash::Solid,
                arrow_start: false,
            }
        );
        // A drawn object saved before fills and arrows (slice 11) still loads.
        let old = r##"{"kind":"shape","shape":"line","color":"#000000","width":10}"##;
        let back: super::LayoutContent = serde_json::from_str(old).unwrap();
        assert!(
            matches!(
                back,
                super::LayoutContent::Shape {
                    fill: None,
                    arrow: false,
                    dash: crate::graph::Dash::Solid,
                    arrow_start: false,
                    ..
                }
            ),
            "{back:?}"
        );
        // T237 layout dashes: a dashed double arrow survives saving; a plain shape's text has neither name.
        let dashed = super::LayoutContent::Shape {
            shape: super::LayoutShape::HLine,
            color: crate::Color::BLACK,
            width: 10,
            fill: None,
            arrow: true,
            dash: crate::graph::Dash::DashDot,
            arrow_start: true,
        };
        let text = serde_json::to_string(&dashed).unwrap();
        assert!(text.contains("\"arrow_start\":true") && text.contains("dash_dot"), "{text}");
        let back: super::LayoutContent = serde_json::from_str(&text).unwrap();
        assert_eq!(back, dashed);
        let plain = serde_json::to_string(&l.items[4].content).unwrap();
        assert!(!plain.contains("dash") && !plain.contains("arrow_start"), "{plain}");
        l.background = crate::Color::rgb(255, 255, 200);
        assert_eq!(l.graphs().count(), 2);
        let back: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back.layout(id), p.layout(id));
    }

    /// T823: a picture keeps the bytes of its file, copies share them, and an item without a holder is
    /// written as before.
    #[test]
    fn a_picture_a_table_and_a_holder_are_saved_and_turned_with_the_page() {
        use super::{LayoutContent, LayoutPicture};
        let mut p = Project::new();
        let id = p.add_layout();
        let l = p.layout_mut(id).unwrap();
        let file = std::sync::Arc::new((0..=255u8).cycle().take(1000).collect::<Vec<u8>>());
        let picture = LayoutPicture { file, width_px: 400, height_px: 200 };
        assert_eq!(picture.media_type(), "image/png");
        // 300 x 150 pt at 96 pixels to the inch fits; 3000 x 1500 pt is made two thirds of the page wide.
        let (x, y, w, h) = l.picture_rect((0.1, 0.2), (300.0, 150.0));
        assert_eq!((x, y), (0.1, 0.2));
        assert!((w * 768.0 - 300.0).abs() < 1e-9 && (h * 576.0 - 150.0).abs() < 1e-9);
        let (_, _, w, h) = l.picture_rect((0.1, 0.2), (3000.0, 1500.0));
        assert!((w * 768.0 - 512.0).abs() < 1e-9 && (h * 576.0 - 256.0).abs() < 1e-9);
        l.add_at(LayoutContent::Image { picture }, (0.1, 0.2, 300.0 / 768.0, 150.0 / 576.0));
        l.add_at(LayoutContent::Table { text: "a\tb".into(), size: 12 }, (0.5, 0.5, 0.1, 0.1));
        assert!(!serde_json::to_string(l).unwrap().contains("holder"));
        l.items[0].holder = true;
        let copy = p.duplicate_window(id).unwrap();
        let file = |p: &Project, id| match &p.layout(id).unwrap().items[0].content {
            LayoutContent::Image { picture } => picture.file.clone(),
            other => panic!("{other:?}"),
        };
        assert!(std::sync::Arc::ptr_eq(&file(&p, id), &file(&p, copy)), "the copy does not double the bytes");
        let back: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back.layout(id), p.layout(id));
        assert_eq!(file(&back, id), file(&p, id), "byte for byte");
        // Rotate Page: the picture keeps its shape, scaled by the page widths; the table its size.
        let l = p.layout_mut(id).unwrap();
        l.rotate();
        let size = |i: usize| (l.items[i].w * l.width_pt, l.items[i].h * l.height_pt);
        assert!((size(0).0 - 225.0).abs() < 1e-9 && (size(0).1 - 112.5).abs() < 1e-9, "{:?}", size(0));
        assert!((size(1).0 - 76.8).abs() < 1e-9 && (size(1).1 - 57.6).abs() < 1e-9, "{:?}", size(1));
    }
}
