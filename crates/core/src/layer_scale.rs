//! Colour scales and bubble scales of a layer (T80, graphing spec 27): Origin's Graph > New Color
//! Scale and the legend's Add Color Scale / Add Bubble Scale. A scale is a layer object that describes
//! a plot whose symbols take their colour (colour scale) or size (bubble scale) from a Z column.
//! Argos links a scale to the first visible plot of the layer that is mapped that way.

use crate::color::Color;
use crate::graph::{Layer, Plot, Surface3d};
use crate::ids::ColumnId;
use serde::{Deserialize, Serialize};

/// Which property of the symbols the scale describes.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerScaleKind {
    /// The colour ramp from the smallest to the largest Z.
    Color,
    /// Sample circles from the smallest to the largest Z.
    Bubble,
}

impl LayerScaleKind {
    pub fn name(self) -> &'static str {
        match self {
            LayerScaleKind::Color => "color scale",
            LayerScaleKind::Bubble => "bubble scale",
        }
    }
}

/// The Background list of Origin's Color Scale Control (Layout page), in its order.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScaleBackground {
    #[default]
    None,
    BlackLine,
    Shadow,
    DarkMarble,
    WhiteOut,
    BlackOut,
}

impl ScaleBackground {
    pub const ALL: [ScaleBackground; 6] = [
        ScaleBackground::None,
        ScaleBackground::BlackLine,
        ScaleBackground::Shadow,
        ScaleBackground::DarkMarble,
        ScaleBackground::WhiteOut,
        ScaleBackground::BlackOut,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ScaleBackground::None => "None",
            ScaleBackground::BlackLine => "Black Line",
            ScaleBackground::Shadow => "Shadow",
            ScaleBackground::DarkMarble => "Dark Marble",
            ScaleBackground::WhiteOut => "White Out",
            ScaleBackground::BlackOut => "Black Out",
        }
    }
}

/// The Arrangement radios of the Layout page. Auto is vertical for a scale taller than it is wide.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScaleArrangement {
    #[default]
    Auto,
    Vertical,
    Horizontal,
}

/// The Position list of the Title page.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScaleTitlePosition {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

/// The Style list of the Major Ticks group of the Line and Ticks pages.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScaleTickStyle {
    InOut,
    In,
    #[default]
    Out,
    None,
}

/// The settings of Origin's Color Scale Control dialog that Argos draws. The defaults are the ones the
/// dialog shows for a new colour scale (measured, graphing spec 27b).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorScaleSettings {
    /// Levels: Hide Head and Tail Levels (the blocks below and above the levels).
    pub hide_head_tail: bool,
    /// Layout.
    pub background: ScaleBackground,
    /// Layout: Separated rather than Joined.
    pub separated: bool,
    pub arrangement: ScaleArrangement,
    /// Reverse Order, ticked for a new scale: the smallest level is at the bottom (or the left).
    pub reverse: bool,
    pub labels_opposite: bool,
    /// Gap between Symbols of the Separated layout, in percent of a block's length.
    pub gap_percent: f64,
    /// Color Bar Thickness, in percent of the label font height; 200 is the default width.
    pub thickness_percent: f64,
    /// Label Offset from Bar Edge, in percent of the label font height.
    pub label_offset_percent: f64,
    /// Label Side Offset from Center, in percent of the label font height.
    pub label_side_percent: f64,
    /// Labels: the Custom Format, `*N` significant digits or `.N` decimal places; `None` is `*4`.
    pub label_format: Option<String>,
    pub label_prefix: String,
    pub label_suffix: String,
    pub label_color: Option<Color>,
    /// Rotate (deg.) of the labels; `None` is 0.
    pub label_rotation: Option<f64>,
    /// Font size of the labels; `None` is the layer's Y tick font size.
    pub label_size: Option<f64>,
    pub label_bold: bool,
    pub label_italic: bool,
    pub label_underline: bool,
    /// Title: Show. `None` shows a title only when one is set (`LayerScale::title`).
    pub show_title: Option<bool>,
    pub title_position: ScaleTitlePosition,
    /// Rotate (deg.) of the title; `None` is `<auto>` (upright, or 90 degrees at the left or right).
    pub title_rotation: Option<f64>,
    pub title_color: Option<Color>,
    /// Font size of the title; `None` is the layer's Y title font size.
    pub title_size: Option<f64>,
    pub title_bold: bool,
    pub title_italic: bool,
    pub title_underline: bool,
    /// Line and Ticks.
    pub show_border: bool,
    pub border_color: Color,
    pub border_width_pt: f64,
    /// Show Line and Ticks on Right (bottom for a horizontal bar).
    pub ticks_right: bool,
    /// Show Line and Ticks on Left (top for a horizontal bar).
    pub ticks_left: bool,
    pub line_color: Color,
    pub line_width_pt: f64,
    pub tick_style: ScaleTickStyle,
    pub tick_length: f64,
}

impl Default for ColorScaleSettings {
    fn default() -> Self {
        ColorScaleSettings {
            hide_head_tail: false,
            background: ScaleBackground::None,
            separated: false,
            arrangement: ScaleArrangement::Auto,
            reverse: true,
            labels_opposite: false,
            gap_percent: 80.0,
            thickness_percent: 200.0,
            label_offset_percent: 30.0,
            label_side_percent: 0.0,
            label_format: None,
            label_prefix: String::new(),
            label_suffix: String::new(),
            label_color: None,
            label_rotation: None,
            label_size: None,
            label_bold: false,
            label_italic: false,
            label_underline: false,
            show_title: None,
            title_position: ScaleTitlePosition::Top,
            title_rotation: None,
            title_color: None,
            title_size: None,
            title_bold: false,
            title_italic: false,
            title_underline: false,
            show_border: true,
            border_color: Color::BLACK,
            border_width_pt: 1.0,
            ticks_right: true,
            ticks_left: false,
            line_color: Color::BLACK,
            line_width_pt: 1.0,
            tick_style: ScaleTickStyle::Out,
            tick_length: 8.0,
        }
    }
}

impl ColorScaleSettings {
    pub fn is_default(&self) -> bool {
        *self == ColorScaleSettings::default()
    }
}

/// A colour scale or bubble scale of a layer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerScale {
    pub kind: LayerScaleKind,
    /// The title text; `None` is the name of the Z column of the plot the scale describes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Top-left of the visible scale in fractions of the layer frame. `None` uses the side slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<(f64, f64)>,
    /// Stands at the page's top left corner until it is moved, leaving the layer frame alone, as Origin's
    /// New Color Scale places it. Off, the scale takes a slot right of the frame.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub page_corner: bool,
    /// The Color Scale Control settings; a bubble scale does not use them.
    #[serde(default, skip_serializing_if = "ColorScaleSettings::is_default")]
    pub settings: ColorScaleSettings,
}

impl LayerScale {
    pub fn new(kind: LayerScaleKind) -> Self {
        LayerScale { kind, title: None, position: None, page_corner: false, settings: ColorScaleSettings::default() }
    }

    /// The scale Graph > New Color Scale and the legend's Add items make: a colour scale stands at the
    /// page's top left corner, a bubble scale in the slot right of the frame.
    pub fn added_from_menu(kind: LayerScaleKind) -> Self {
        LayerScale { page_corner: kind == LayerScaleKind::Color, ..LayerScale::new(kind) }
    }

    /// Whether a colour scale draws its title: Title > Show, or, when that was never set, whether a title
    /// text is set. An empty text shows nothing.
    pub fn shows_title(&self) -> bool {
        self.settings.show_title.unwrap_or(self.title.is_some()) && self.title.as_deref() != Some("")
    }

    /// The Z column that colours a 3D colour map surface (T166): `plot.size_from`, or `plot.color_from` for a
    /// 3D Ternary, where that column is the height. `None` for any other plot, and for a matrix surface,
    /// which draws its own scale.
    pub fn surface_z(layer: &Layer, plot: &Plot) -> Option<ColumnId> {
        let c = layer.coords.space3d()?;
        if c.grid.is_some() || !matches!(c.surface, Some(Surface3d::ColorMap | Surface3d::ColorMapProjection)) {
            return None;
        }
        if c.ternary { plot.color_from } else { plot.size_from }
    }

    /// The plot of `layer` this kind of scale describes: the first visible plot with a colour (or size)
    /// column. A colour map surface counts with its Z column (`surface_z`), though it is a line plot.
    pub fn plot_of(layer: &Layer, kind: LayerScaleKind) -> Option<&Plot> {
        layer.plots.iter().find(|p| {
            p.visible
                && match kind {
                    LayerScaleKind::Color => {
                        LayerScale::surface_z(layer, p).is_some() || (p.kind.has_symbols() && p.color_from.is_some())
                    }
                    LayerScaleKind::Bubble => p.kind.has_symbols() && p.size_from.is_some(),
                }
        })
    }

    /// True when `layer` has a plot a scale of this kind can describe.
    pub fn applies(layer: &Layer, kind: LayerScaleKind) -> bool {
        LayerScale::plot_of(layer, kind).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::Template;

    #[test]
    fn round_trips_and_old_layers_load_without_the_field() {
        let mut p = crate::Project::new();
        let g = p.add_graph(Template::Scatter);
        let layer = &mut p.graph_mut(g).unwrap().layers[0];
        let json = serde_json::to_string(layer).unwrap();
        assert!(!json.contains("scales"));
        assert!(serde_json::from_str::<Layer>(&json).unwrap().scales.is_empty());
        let mut s = LayerScale::new(LayerScaleKind::Bubble);
        s.title = Some("Size".into());
        s.position = Some((0.65, 0.15));
        layer.scales.push(s);
        layer.scales.push(LayerScale::new(LayerScaleKind::Color));
        let plain = serde_json::to_string(&layer.scales[1]).unwrap();
        assert!(!plain.contains("settings") && !plain.contains("page_corner"));
        let mut menu = LayerScale::added_from_menu(LayerScaleKind::Color);
        menu.settings.separated = true;
        menu.settings.label_color = Some(Color::rgb(1, 2, 3));
        assert!(menu.page_corner);
        let back: LayerScale = serde_json::from_str(&serde_json::to_string(&menu).unwrap()).unwrap();
        assert_eq!(back, menu);
        let automatic = serde_json::to_string(&layer.scales[1]).unwrap();
        assert!(!automatic.contains("position"));
        assert_eq!(serde_json::from_str::<LayerScale>(&automatic).unwrap().position, None);
        let back: Layer = serde_json::from_str(&serde_json::to_string(layer).unwrap()).unwrap();
        assert_eq!(back.scales, layer.scales);
    }

    #[test]
    fn applies_only_with_a_mapped_visible_symbol_plot() {
        use crate::column::{ColumnData, Designation};
        let mut p = crate::Project::new();
        let book = p.add_workbook("demo");
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 4.0, 9.0])).unwrap();
        let g = p.plot_columns(Template::Scatter, &[y]).unwrap();
        let layer = &mut p.graph_mut(g).unwrap().layers[0];
        assert!(!LayerScale::applies(layer, LayerScaleKind::Color));
        assert!(!LayerScale::applies(layer, LayerScaleKind::Bubble));
        layer.plots[0].color_from = Some(y);
        layer.plots[0].size_from = Some(y);
        layer.plots[0].kind = crate::graph::PlotKind::Scatter;
        assert!(LayerScale::applies(layer, LayerScaleKind::Color));
        assert!(LayerScale::applies(layer, LayerScaleKind::Bubble));
        layer.plots[0].visible = false;
        assert!(!LayerScale::applies(layer, LayerScaleKind::Color));
        layer.plots[0].visible = true;
        layer.plots[0].kind = crate::graph::PlotKind::Column;
        assert!(!LayerScale::applies(layer, LayerScaleKind::Color));
    }

    #[test]
    fn a_colour_map_surface_applies_through_its_z_column() {
        use crate::column::{ColumnData, Designation};
        use crate::template::Template;
        let mut p = crate::Project::new();
        let book = p.add_workbook("grid");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0, 0.0])).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0, 1.0])).unwrap();
        let z = p.add_column(book, 0, Designation::Z, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let mut applies = |t: Template| {
            let g = p.plot_columns(t, &[y]).unwrap();
            let layer = &p.graph(g).unwrap().layers[0];
            (LayerScale::applies(layer, LayerScaleKind::Color), LayerScale::surface_z(layer, &layer.plots[0]))
        };
        assert_eq!(applies(Template::ColorMapSurface3d), (true, Some(z)));
        assert_eq!(applies(Template::ColorMapProjection3d), (true, Some(z)));
        assert_eq!(applies(Template::ColorFillSurface3d), (false, None));
        assert_eq!(applies(Template::WireFrame3d), (false, None));
    }
}
