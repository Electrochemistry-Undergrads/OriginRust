//! The format of one data plot (T72): the plot menu's Copy Format and its Paste Format To list. Origin's
//! lists were read (graphing 26.20); which property each entry takes is Argos's choice, not measured.

use super::{AllKind, FormatClip, paste_font};
use crate::Color;
use crate::graph::{
    DataLabels, DropLines, ErrorStyle, FillStyle, FillUnderMode, Graph, LabelForm, Layer, LineStyle, Plot, PlotKind,
    SymbolLineInterface, SymbolStyle,
};
use serde::{Deserialize, Serialize};

/// The look of a plot, without its data: no column, row range, group, label or single-point style.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlotFormat {
    kind: PlotKind,
    line: LineStyle,
    symbol: SymbolStyle,
    symbol_line: SymbolLineInterface,
    drop: DropLines,
    fill_under: Option<Color>,
    fill_under_mode: FillUnderMode,
    fill: FillStyle,
    labels: DataLabels,
    error: ErrorStyle,
}

/// An entry of a plot format's Paste Format To, in menu order.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PlotPart {
    SymbolSize,
    /// Shape and interior; also whether a line or scatter plot has symbols.
    SymbolShape,
    /// How the points are joined; also whether a line or scatter plot has a line.
    LineConnect,
    LineStyle,
    LineWidth,
    /// Line, symbol, symbol fill and error bar colours, and the colour of a fill both plots have.
    PlotColors,
    /// Of the line, the symbols and the fill.
    Transparency,
    /// The fill under the curve and its pattern, not its transparency.
    FillArea,
    DropLine,
    /// The data labels with their font. A label column and the labelled rows belong to the data and stay.
    DataLabel,
    /// The data labels' font without its colour.
    Fonts,
    All,
}

impl PlotPart {
    /// Every entry in menu order.
    pub const ALL: [PlotPart; 12] = [
        PlotPart::SymbolSize,
        PlotPart::SymbolShape,
        PlotPart::LineConnect,
        PlotPart::LineStyle,
        PlotPart::LineWidth,
        PlotPart::PlotColors,
        PlotPart::Transparency,
        PlotPart::FillArea,
        PlotPart::DropLine,
        PlotPart::DataLabel,
        PlotPart::Fonts,
        PlotPart::All,
    ];

    /// The menu label.
    pub fn label(self) -> &'static str {
        match self {
            PlotPart::SymbolSize => "Symbol Size",
            PlotPart::SymbolShape => "Symbol Shape",
            PlotPart::LineConnect => "Line Connect",
            PlotPart::LineStyle => "Line Style",
            PlotPart::LineWidth => "Line Width",
            PlotPart::PlotColors => "Plot Colors",
            PlotPart::Transparency => "Transparency",
            PlotPart::FillArea => "Fill Area",
            PlotPart::DropLine => "Drop Line",
            PlotPart::DataLabel => "Data Label",
            PlotPart::Fonts => "Fonts",
            PlotPart::All => "All",
        }
    }
}

/// (has a line, has symbols) of the plot kinds that differ only in that; `None` for the others.
fn line_and_symbols(kind: PlotKind) -> Option<(bool, bool)> {
    match kind {
        PlotKind::Line => Some((true, false)),
        PlotKind::Scatter => Some((false, true)),
        PlotKind::LineSymbol => Some((true, true)),
        _ => None,
    }
}

/// Whether the plot is drawn in its line colour; scatter plots and bars show the symbol colour.
fn shows_line_color(kind: PlotKind) -> bool {
    matches!(
        kind,
        PlotKind::Line | PlotKind::LineSymbol | PlotKind::Area | PlotKind::StackedArea | PlotKind::Stacked100Area
    )
}

/// `color` with the transparency of `old`.
fn keep_alpha(old: Color, color: Color) -> Color {
    Color { a: old.a, ..color }
}

/// Copy Format of one plot; `None` when it is not there.
pub fn copy_plot(graph: &Graph, layer: usize, plot: usize) -> Option<FormatClip> {
    let p = graph.layers.get(layer)?.plots.get(plot)?;
    let d = &p.decor;
    let mut labels = d.labels.clone();
    // The clipboard outlives the project, so it names no column.
    if matches!(labels.form, LabelForm::Column { .. }) {
        labels.form = LabelForm::default();
    }
    labels.only_rows = String::new();
    Some(FormatClip::Plot(Box::new(PlotFormat {
        kind: p.kind,
        line: p.line.clone(),
        symbol: p.symbol.clone(),
        symbol_line: d.symbol_line.clone(),
        drop: d.drop.clone(),
        fill_under: d.fill_under,
        fill_under_mode: d.fill_under_mode,
        fill: d.fill.clone(),
        labels,
        error: ErrorStyle { minus_column: None, ..p.error.clone() },
    })))
}

/// Gives the plot the line or the symbols of `from`; a plot that would show neither stays as it is.
fn paste_kind(to: &mut Plot, from: PlotKind, line: bool, symbols: bool) {
    let (Some(old), Some(new)) = (line_and_symbols(to.kind), line_and_symbols(from)) else { return };
    to.kind = match (if line { new.0 } else { old.0 }, if symbols { new.1 } else { old.1 }) {
        (true, true) => PlotKind::LineSymbol,
        (true, false) => PlotKind::Line,
        (false, true) => PlotKind::Scatter,
        (false, false) => to.kind,
    };
}

fn paste(to: &mut Plot, f: &PlotFormat, part: PlotPart) {
    use PlotPart::{
        All, DataLabel, DropLine, FillArea, Fonts, LineConnect, LineStyle, LineWidth, PlotColors, SymbolShape,
        SymbolSize, Transparency,
    };
    let takes = |p: PlotPart| part == p || part == All;
    paste_kind(to, f.kind, takes(LineConnect), takes(SymbolShape));
    if takes(SymbolSize) {
        to.symbol.size_pt = f.symbol.size_pt;
    }
    if takes(SymbolShape) {
        to.symbol.shape = f.symbol.shape;
        to.symbol.filled = f.symbol.filled;
        to.symbol.interior = f.symbol.interior;
    }
    if takes(LineConnect) {
        to.line.connect = f.line.connect;
        to.line.sort_x = f.line.sort_x;
    }
    if takes(LineStyle) {
        to.line.dash = f.line.dash;
    }
    if takes(LineWidth) {
        to.line.width_pt = f.line.width_pt;
    }
    if takes(PlotColors) {
        // The line of a line or symbol plot takes the colour the copied plot shows, not the outline of its bars.
        let shown = line_and_symbols(to.kind).is_none() || shows_line_color(f.kind);
        to.line.color = keep_alpha(to.line.color, if shown { f.line.color } else { f.symbol.color });
        to.symbol.color = keep_alpha(to.symbol.color, f.symbol.color);
        to.symbol.fill_color = f.symbol.fill_color;
        to.error.color = f.error.color;
        if let (Some(to), Some(from)) = (&mut to.decor.fill_under, f.fill_under) {
            *to = from;
        }
        // Chosen by hand, so that a plot added later does not colour it anew.
        to.auto_color = false;
    }
    if takes(Transparency) {
        to.decor.fill.transparency_pct = f.fill.transparency_pct;
        to.line.color.a = f.line.color.a;
        to.symbol.color.a = f.symbol.color.a;
    }
    if takes(FillArea) {
        let transparency_pct = to.decor.fill.transparency_pct;
        to.decor.fill_under = f.fill_under;
        to.decor.fill_under_mode = f.fill_under_mode;
        to.decor.fill = FillStyle { transparency_pct, ..f.fill.clone() };
    }
    if takes(DropLine) {
        to.decor.drop = f.drop.clone();
    }
    if takes(DataLabel) {
        let old = std::mem::replace(&mut to.decor.labels, f.labels.clone());
        if matches!(old.form, LabelForm::Column { .. }) {
            to.decor.labels.form = old.form;
        }
        to.decor.labels.only_rows = old.only_rows;
    }
    if part == Fonts {
        paste_font(&mut to.decor.labels.font, &f.labels.font);
    }
    if part == All {
        to.symbol.edge_width_pt = f.symbol.edge_width_pt;
        to.symbol.every = f.symbol.every;
        to.decor.symbol_line = f.symbol_line.clone();
        to.error = ErrorStyle { minus_column: to.error.minus_column, ..f.error.clone() };
    }
}

/// Paste Format To of a plot format onto one plot. False for another clipboard type or a missing plot.
pub fn paste_plot(graph: &mut Graph, layer: usize, plot: usize, clip: &FormatClip, part: PlotPart) -> bool {
    let FormatClip::Plot(f) = clip else { return false };
    let Some(p) = graph.layers.get_mut(layer).and_then(|l| l.plots.get_mut(plot)) else { return false };
    paste(p, f, part);
    true
}

/// The page's Paste Format To > All Line Symbol Group Plots: every line, scatter and line + symbol plot of
/// every layer.
pub fn paste_line_symbol_plots(graph: &mut Graph, clip: &FormatClip, part: PlotPart) -> bool {
    let FormatClip::Plot(f) = clip else { return false };
    for p in graph.layers.iter_mut().flat_map(|l| &mut l.plots).filter(|p| line_and_symbols(p.kind).is_some()) {
        paste(p, f, part);
    }
    true
}

fn onto_axis(layer: &mut Layer, y: bool, f: &PlotFormat, kind: AllKind) {
    let axis = if y { &mut layer.y_axis } else { &mut layer.x_axis };
    if matches!(kind, AllKind::Color | AllKind::All) {
        let color = if shows_line_color(f.kind) { f.line.color } else { f.symbol.color };
        let color = Color { a: 255, ..color };
        axis.color = color;
        axis.tick_color = None;
        axis.tick_font.color = color;
        axis.title_font.color = color;
        axis.color_follows_plot = false;
        axis.title_color_follows_plot = false;
    }
    if matches!(kind, AllKind::LineWidth | AllKind::All) {
        axis.line_width_pt = f.line.width_pt;
        axis.tick_width_pt = None;
    }
    // A plot without data labels shows no font, so it has none to give.
    if f.labels.enable && matches!(kind, AllKind::Fonts | AllKind::All) {
        paste_font(&mut axis.tick_font, &f.labels.font);
        paste_font(&mut axis.title_font, &f.labels.font);
    }
}

/// Paste Format To of a plot format onto one axis: Color gives the line, ticks, tick labels and title the plot's
/// colour, Line Width the line and ticks its line width, Fonts the tick labels and title the font of the data labels it
/// shows.
/// Argos axes have no line style, so that entry changes nothing. False for another clipboard type or a missing axis.
pub fn paste_plot_onto_axis(graph: &mut Graph, layer: usize, y: bool, clip: &FormatClip, kind: AllKind) -> bool {
    let FormatClip::Plot(f) = clip else { return false };
    let Some(l) = graph.layers.get_mut(layer) else { return false };
    onto_axis(l, y, f, kind);
    true
}

/// The page's Paste Format To > All with a plot format: every line and symbol plot takes the entry, both axes of
/// every layer as [`paste_plot_onto_axis`].
pub fn paste_plot_onto_page(graph: &mut Graph, clip: &FormatClip, kind: AllKind) -> bool {
    let FormatClip::Plot(f) = clip else { return false };
    let part = match kind {
        AllKind::Color => PlotPart::PlotColors,
        AllKind::LineStyle => PlotPart::LineStyle,
        AllKind::LineWidth => PlotPart::LineWidth,
        AllKind::Fonts => PlotPart::Fonts,
        AllKind::All => PlotPart::All,
        AllKind::Border | AllKind::Fill => return true,
    };
    paste_line_symbol_plots(graph, clip, part);
    for l in &mut graph.layers {
        for y in [false, true] {
            onto_axis(l, y, f, kind);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format_clip::{AxisPart, GraphPart, copy_axis, copy_graph};
    use crate::graph::{Connect, Dash, Font, SymbolShape};
    use crate::ids::{ColumnId, WindowId};
    use crate::template::Template;

    fn plot(kind: PlotKind) -> Plot {
        let mut p: Plot = serde_json::from_value(serde_json::json!({
            "x": null, "y": 1, "kind": "line",
            "line": {"color": "#000000", "width_pt": 1.0},
            "symbol": {"shape": "circle", "size_pt": 5.0, "color": "#000000", "filled": true, "edge_width_pt": 1.0},
        }))
        .unwrap();
        p.kind = kind;
        p
    }

    /// A line + symbol plot that differs in everything a format holds, and a graph with a plain line, a scatter
    /// and a column plot.
    fn pair() -> (Graph, Graph) {
        let mut src = Template::Line.new_graph(WindowId(1), "S");
        let mut p = plot(PlotKind::LineSymbol);
        p.line = LineStyle {
            color: Color::RED,
            width_pt: 3.0,
            dash: Dash::Dash,
            connect: Connect::Spline,
            ..p.line.clone()
        };
        p.symbol.shape = SymbolShape::Square;
        p.symbol.size_pt = 12.0;
        p.symbol.color = Color::BLUE;
        p.symbol.every = 4;
        p.decor.drop.vertical.on = true;
        p.decor.fill_under = Some(Color::RED);
        p.decor.fill.transparency_pct = 40;
        p.decor.labels.enable = true;
        p.decor.labels.form = LabelForm::Column { column: ColumnId(7) };
        p.decor.labels.only_rows = "1-3".into();
        p.decor.labels.font = Font { color: Color::BLUE, ..Font::new("Times New Roman", 20.0) };
        p.error.cap_width_pt = 2.0;
        p.error.minus_column = Some(ColumnId(8));
        src.layers[0].plots.push(p);
        let mut dst = Template::Line.new_graph(WindowId(2), "D");
        dst.layers[0].plots.extend([PlotKind::Line, PlotKind::Scatter, PlotKind::Column].map(plot));
        (src, dst)
    }

    /// The first plot of the target after `part` was pasted onto it, and what it was.
    fn pasted(part: PlotPart) -> (Plot, Plot) {
        let (src, mut dst) = pair();
        let before = dst.clone();
        let clip = copy_plot(&src, 0, 0).unwrap();
        let clip = serde_json::from_str(&serde_json::to_string(&clip).unwrap()).unwrap();
        assert!(paste_plot(&mut dst, 0, 0, &clip, part));
        assert_eq!(dst.layers[0].plots[1..], before.layers[0].plots[1..], "{part:?}: the other plots stay");
        (before.layers[0].plots[0].clone(), dst.layers[0].plots[0].clone())
    }

    #[test]
    fn each_entry_takes_only_its_part_of_the_plot() {
        let from = pair().0.layers[0].plots[0].clone();
        for part in PlotPart::ALL.into_iter().filter(|p| *p != PlotPart::All) {
            let (mut want, after) = pasted(part);
            match part {
                PlotPart::SymbolSize => want.symbol.size_pt = 12.0,
                PlotPart::SymbolShape => {
                    want.symbol.shape = SymbolShape::Square;
                    want.kind = PlotKind::LineSymbol;
                }
                PlotPart::LineConnect => want.line.connect = Connect::Spline,
                PlotPart::LineStyle => want.line.dash = Dash::Dash,
                PlotPart::LineWidth => want.line.width_pt = 3.0,
                PlotPart::PlotColors => {
                    want.line.color = Color::RED;
                    want.symbol.color = Color::BLUE;
                    want.auto_color = false;
                }
                PlotPart::Transparency => want.decor.fill.transparency_pct = 40,
                PlotPart::FillArea => want.decor.fill_under = Some(Color::RED),
                PlotPart::DropLine => want.decor.drop = from.decor.drop.clone(),
                PlotPart::DataLabel => {
                    want.decor.labels = from.decor.labels.clone();
                    want.decor.labels.form = LabelForm::Y;
                    want.decor.labels.only_rows = String::new();
                }
                PlotPart::Fonts => {
                    let color = want.decor.labels.font.color;
                    want.decor.labels.font = Font { color, ..from.decor.labels.font.clone() };
                }
                PlotPart::All => unreachable!(),
            }
            assert_eq!(after, want, "{part:?}");
        }
    }

    #[test]
    fn all_takes_the_whole_look_and_no_data() {
        let mut want = pair().0.layers[0].plots[0].clone();
        let (_, after) = pasted(PlotPart::All);
        want.auto_color = false;
        want.decor.labels.form = LabelForm::Y;
        want.decor.labels.only_rows = String::new();
        want.error.minus_column = None;
        assert_eq!(after, want);
    }

    #[test]
    fn a_target_keeps_its_own_label_column_rows_and_error_column() {
        let (src, mut dst) = pair();
        let p = &mut dst.layers[0].plots[0];
        p.decor.labels.form = LabelForm::Column { column: ColumnId(3) };
        p.decor.labels.only_rows = "5".into();
        p.error.minus_column = Some(ColumnId(4));
        paste_plot(&mut dst, 0, 0, &copy_plot(&src, 0, 0).unwrap(), PlotPart::All);
        let p = &dst.layers[0].plots[0];
        assert_eq!(p.decor.labels.form, LabelForm::Column { column: ColumnId(3) });
        assert_eq!((p.decor.labels.only_rows.as_str(), p.error.minus_column), ("5", Some(ColumnId(4))));
        assert_eq!((p.decor.labels.font.size_pt, p.error.cap_width_pt), (20.0, 2.0));
    }

    #[test]
    fn line_and_symbols_come_and_go_with_their_entries() {
        let kind_after = |from: PlotKind, to: PlotKind, part: PlotPart| {
            let (mut src, mut dst) = pair();
            src.layers[0].plots[0].kind = from;
            dst.layers[0].plots[0].kind = to;
            paste_plot(&mut dst, 0, 0, &copy_plot(&src, 0, 0).unwrap(), part);
            dst.layers[0].plots[0].kind
        };
        use PlotKind::{Column, Line, LineSymbol, Scatter};
        use PlotPart::{All, LineConnect, LineWidth, SymbolShape};
        assert_eq!(kind_after(Line, Scatter, LineConnect), LineSymbol);
        assert_eq!(kind_after(Line, LineSymbol, SymbolShape), Line);
        assert_eq!(kind_after(Scatter, Line, All), Scatter);
        assert_eq!(kind_after(Scatter, Line, LineConnect), Line, "never a plot that shows nothing");
        assert_eq!(kind_after(Line, Scatter, LineWidth), Scatter);
        assert_eq!(kind_after(Line, Column, All), Column);
        assert_eq!(kind_after(Column, Line, All), Line);
    }

    #[test]
    fn a_plot_format_gives_an_axis_its_colour_width_and_font() {
        let (src, dst) = pair();
        let clip = copy_plot(&src, 0, 0).unwrap();
        let axis = |kind| {
            let mut t = dst.clone();
            assert!(paste_plot_onto_axis(&mut t, 0, false, &clip, kind));
            assert_eq!(t.layers[0].y_axis, dst.layers[0].y_axis);
            assert_eq!(t.layers[0].plots, dst.layers[0].plots);
            t.layers[0].x_axis.clone()
        };
        let base = &dst.layers[0].x_axis;
        let c = axis(AllKind::Color);
        assert_eq!([c.color, c.tick_font.color, c.title_font.color], [Color::RED; 3]);
        assert_eq!((c.line_width_pt, c.tick_font.size_pt), (base.line_width_pt, base.tick_font.size_pt));
        let w = axis(AllKind::LineWidth);
        assert_eq!((w.line_width_pt, w.tick_width_pt, w.color), (3.0, None, base.color));
        let f = axis(AllKind::Fonts);
        assert_eq!((f.tick_font.size_pt, f.title_font.size_pt, f.tick_font.color), (20.0, 20.0, base.tick_font.color));
        assert_eq!(&axis(AllKind::LineStyle), base);
        let a = axis(AllKind::All);
        assert_eq!((a.color, a.line_width_pt, a.title_font.size_pt), (Color::RED, 3.0, 20.0));
    }

    #[test]
    fn a_column_plot_gives_the_colour_of_its_bars_not_of_their_outline() {
        let (mut src, dst) = pair();
        for kind in [PlotKind::Column, PlotKind::Scatter] {
            let p = &mut src.layers[0].plots[0];
            (p.kind, p.line.color, p.symbol.color) = (kind, Color::BLACK, Color::RED);
            p.decor.labels.enable = false;
            let clip = copy_plot(&src, 0, 0).unwrap();
            let mut t = dst.clone();
            t.layers[0].plots[0].line.color = Color::BLUE;
            t.layers[0].plots[2].line.color = Color::BLUE;
            paste_plot(&mut t, 0, 0, &clip, PlotPart::PlotColors);
            assert_eq!(t.layers[0].plots[0].line.color, Color::RED, "{kind:?} onto a line");
            paste_plot(&mut t, 0, 2, &clip, PlotPart::PlotColors);
            let bars = &t.layers[0].plots[2];
            assert_eq!((bars.line.color, bars.symbol.color), (Color::BLACK, Color::RED), "bars take both");
            paste_plot_onto_axis(&mut t, 0, false, &clip, AllKind::All);
            let axis = &t.layers[0].x_axis;
            assert_eq!([axis.color, axis.tick_font.color, axis.title_font.color], [Color::RED; 3]);
            assert_eq!(axis.tick_font.size_pt, dst.layers[0].x_axis.tick_font.size_pt, "no labels, no font");
        }
    }

    #[test]
    fn transparency_goes_with_its_own_entry_not_with_the_colours() {
        let (mut src, dst) = pair();
        src.layers[0].plots[0].line.color = Color { a: 128, ..Color::RED };
        let clip = copy_plot(&src, 0, 0).unwrap();
        let line = |part| {
            let mut t = dst.clone();
            paste_plot(&mut t, 0, 0, &clip, part);
            t.layers[0].plots[0].line.color
        };
        assert_eq!(line(PlotPart::Transparency), Color { a: 128, ..Color::BLACK });
        assert_eq!(line(PlotPart::PlotColors), Color::RED);
        assert_eq!(line(PlotPart::All), Color { a: 128, ..Color::RED });
    }

    #[test]
    fn the_page_entries_reach_every_line_and_symbol_plot_and_all_also_the_axes() {
        let (src, mut dst) = pair();
        dst.add_layer(crate::layers::NewLayerKind::Inset, 0);
        dst.layers[1].plots.push(plot(PlotKind::Scatter));
        let clip = copy_plot(&src, 0, 0).unwrap();
        let mut t = dst.clone();
        assert!(paste_line_symbol_plots(&mut t, &clip, PlotPart::LineWidth));
        let widths = |g: &Graph| g.layers.iter().flat_map(|l| &l.plots).map(|p| p.line.width_pt).collect::<Vec<_>>();
        assert_eq!(widths(&t), [3.0, 3.0, 1.0, 3.0], "not the column plot");
        assert_eq!(t.layers[0].x_axis, dst.layers[0].x_axis);
        let mut t = dst.clone();
        assert!(paste_plot_onto_page(&mut t, &clip, AllKind::LineWidth));
        assert_eq!(widths(&t), [3.0, 3.0, 1.0, 3.0]);
        assert_eq!([t.layers[0].x_axis.line_width_pt, t.layers[1].y_axis.line_width_pt], [3.0; 2]);
        assert_eq!(t.layers[0].x_axis.color, dst.layers[0].x_axis.color);
    }

    #[test]
    fn a_plot_format_and_the_other_formats_do_not_mix() {
        let (src, mut dst) = pair();
        let before = dst.clone();
        let clip = copy_plot(&src, 0, 0).unwrap();
        assert!(!super::super::paste_graph(&mut dst, &clip, super::super::EVERY_GROUP));
        assert!(!super::super::paste_axis(&mut dst, 0, false, &clip, AxisPart::All));
        assert!(!super::super::paste_legend(&mut dst, 0, &clip, super::super::LegendPart::All));
        let axis = copy_axis(&src, 0, false, AxisPart::All).unwrap();
        for other in [axis, copy_graph(&src, GraphPart::All)] {
            assert!(!paste_plot(&mut dst, 0, 0, &other, PlotPart::All));
            assert!(!paste_plot_onto_page(&mut dst, &other, AllKind::All));
            assert!(!paste_plot_onto_axis(&mut dst, 0, false, &other, AllKind::All));
        }
        assert!(copy_plot(&src, 0, 9).is_none() && !paste_plot(&mut dst, 0, 9, &clip, PlotPart::All));
        assert_eq!(dst, before);
    }
}
