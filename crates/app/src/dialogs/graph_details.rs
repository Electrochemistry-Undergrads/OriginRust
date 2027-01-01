//! The body of Plot Details: a tree at the left (the graph, its layers, their plots) with the plot
//! type under it, and at the right the tabs of what is chosen.
//!
//! * graph: Page, Text
//! * layer: Layer Contents (the plots and "Add data to this graph"), Background (the colour behind
//!   the frame), Size, Stack, Legend
//! * contour of XYZ columns: Color Map/Contours, Contouring Info
//! * plot: Group, Line (with Origin's Transparency and Fill Area Under Curve), Symbol, Drop Lines,
//!   Label, Pattern (columns), Spacing (columns), Error Bar (when the plot has error bars); the
//!   tabs, controls and defaults of Origin's are in graphing spec section 18

use crate::buttons::{PushButton as _, push};
use argos_core::graph::*;
use argos_core::vector::{VectorAngleConvention, VectorPosition, VectorSpec};
use argos_core::violin_style::same_sheet;
use argos_core::{Color, Column, ColumnId, Project};
use eframe::egui::{self, DragValue};

use super::details_box::FormPart;
use super::details_contour as contour;
use super::details_look as look;
use super::graph_props::{
    Source, color_button, connect_name, dash_ui, font_ui, grid, group_box, section, symbol_name, tab_row,
};

/// What the tree has chosen.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Graph,
    Layer(usize),
    /// The contour of XYZ columns that fills a layer.
    Contour(usize),
    /// Layer index, plot index.
    Plot(usize, usize),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DetailTab {
    Group,
    Line,
    Symbol,
    Pattern,
    Spacing,
    ErrorBar,
    DropLines,
    Label,
    Offset,
    /// A ridgeline plot's Display and Distribution tabs (Origin's names; graphing spec 14.23).
    RidgeDisplay,
    RidgeDistribution,
    /// A violin plot's Distribution tab (graphing spec 14.22).
    ViolinDistribution,
    /// What the boxes of a box chart draw, and the curve over a histogram (graphing spec, "Imported graphs").
    Box,
    /// The symbols at percentiles, the outliers and the lines from box to box (graphing spec 14.36).
    BoxPercentiles,
    BoxOutliers,
    BoxConnect,
    /// A histogram's Data and Distribution tabs (graphing spec 14.37).
    HistogramData,
    HistogramCurve,
    /// A hexbin plot's Bins tab (graphing spec 14.24).
    HexBins,
    /// A 2D kernel density's Density tab (graphing spec 38).
    KernelDensity,
    /// A contour's Color Map/Contours and Contouring Info tabs (matrices spec 6).
    ColorMap,
    ContouringInfo,
    /// A Parallel Plot or Parallel Index's Parallel tab (graphing spec 14.25).
    Parallel,
    /// A treemap's Layout tab (graphing spec 14.26).
    TreemapLayout,
    /// A sunburst's Pie Geometry tab: start angle, hole, ring gap, labels (graphing spec 14.27).
    SunburstGeometry,
    /// A pie's Pie Geometry tab: starting azimuth, direction, view angle, thickness (T837, graphing spec 14.21).
    PieGeometry,
    /// A pie's Wedges tab: the exploded slices and their displacement (T837). Drawn by `dialog_body`.
    PieWedges,
    /// A pie's Labels tab: whether each slice label shows its value, percentage and category (T837).
    PieLabels,
    /// A chord diagram's Ring tab: ticks (T598) and names (T599), Argos's own (graphing spec 14.34).
    ChordTicks,
    /// A network plot's Network tab: arrows from source to target (T510, Argos's own; graphing spec 14.33).
    NetworkEdges,
    /// A Sankey or alluvial diagram's Flow tab: the node totals after the names (T379, graphing spec 14.32).
    SankeyFlow,
    /// An UpSet plot's Intersections tab: the order, the number shown and the colours (T507, graphing spec 14.35).
    UpSet,
    Vector,
    Display,
    PageDisplay,
    LegendsTitles,
    Misc,
    LayerContents,
    Background,
    Size,
    /// Origin's Link Axes Scales tab, for every layer but the first.
    Link,
    Stack,
    Legend,
    Page,
    Text,
}

/// Whether the layer shows a contour of XYZ columns, which has a node of its own in the tree.
pub(super) fn has_contour(layer: &Layer) -> bool {
    argos_plot::is_contour_layer(layer)
}

fn tabs_for(node: Node, graph: &Graph) -> Vec<(DetailTab, &'static str, bool)> {
    match node {
        // Origin's page tabs (Miscellaneous holds Argos's layer icons and comments) and Argos's Text tab.
        Node::Graph => vec![
            (DetailTab::Page, "Print/Dimensions", true),
            (DetailTab::Misc, "Miscellaneous", true),
            (DetailTab::PageDisplay, "Display", true),
            (DetailTab::LegendsTitles, "Legends/Titles", true),
            (DetailTab::Text, "Text", true),
        ],
        Node::Layer(l) => {
            let mut tabs = vec![
                (DetailTab::LayerContents, "Layer Contents", true),
                (DetailTab::Background, "Background", true),
                (DetailTab::Size, "Size/Speed", true),
                (DetailTab::Display, "Display", true),
            ];
            // Origin has no Link Axes Scales tab for the first layer: it has nothing to link to.
            if l > 0 {
                tabs.push((DetailTab::Link, "Link Axes Scales", true));
            }
            tabs.push((DetailTab::Stack, "Stack", true));
            tabs.push((DetailTab::Legend, "Legend", true));
            tabs
        }
        Node::Contour(l) => {
            let mut tabs = vec![(DetailTab::ColorMap, "Color Map/Contours", true)];
            // The boundary of XYZ columns is set on this tab; a matrix or cells contour has none.
            if graph.layers[l].field.as_ref().is_some_and(FieldPlot::is_xyz_contour) {
                tabs.push((DetailTab::ContouringInfo, "Contouring Info", true));
            }
            tabs
        }
        Node::Plot(l, p) => {
            let plot = &graph.layers[l].plots[p];
            let mut tabs = vec![(DetailTab::Group, "Group", true)];
            if plot.kind.has_line() {
                tabs.push((DetailTab::Line, "Line", true));
            }
            if plot.kind.is_vector() && plot.decor.vector.is_some() {
                tabs.push((DetailTab::Vector, "Vector", true));
            }
            if plot.kind == PlotKind::Kde2d {
                tabs.push((DetailTab::KernelDensity, "Density", true));
            }
            // The symbols of a 2D kernel density are its points of lowest density.
            if plot.kind.has_symbols() || plot.kind == PlotKind::Kde2d {
                tabs.push((DetailTab::Symbol, "Symbol", true));
            }
            if plot.kind.is_ridgeline() {
                tabs.push((DetailTab::RidgeDisplay, "Display", true));
                tabs.push((DetailTab::RidgeDistribution, "Distribution", true));
            }
            if plot.kind.is_violin() {
                tabs.push((DetailTab::ViolinDistribution, "Distribution", true));
            }
            if plot.kind == PlotKind::Box {
                tabs.push((DetailTab::Box, "Box", true));
                tabs.push((DetailTab::BoxPercentiles, "Percentile", true));
                tabs.push((DetailTab::BoxOutliers, "Outliers", true));
                tabs.push((DetailTab::BoxConnect, "Connect Lines", true));
            }
            if plot.kind == PlotKind::Histogram {
                tabs.push((DetailTab::HistogramData, "Data", true));
                tabs.push((DetailTab::HistogramCurve, "Distribution", true));
            }
            if plot.kind.is_hexbin() {
                tabs.push((DetailTab::HexBins, "Bins", true));
            }
            if plot.kind.is_parallel() {
                tabs.push((DetailTab::Parallel, "Parallel", true));
            }
            if plot.kind == PlotKind::Treemap {
                tabs.push((DetailTab::TreemapLayout, "Layout", true));
            }
            if plot.kind == PlotKind::Sunburst {
                tabs.push((DetailTab::SunburstGeometry, "Pie Geometry", true));
            }
            if matches!(plot.kind, PlotKind::Pie | PlotKind::Pie3D | PlotKind::PieBw) {
                tabs.push((DetailTab::PieGeometry, "Pie Geometry", true));
                tabs.push((DetailTab::PieWedges, "Wedges", true));
                tabs.push((DetailTab::PieLabels, "Labels", true));
            }
            if plot.kind == PlotKind::Chord {
                tabs.push((DetailTab::ChordTicks, "Ring", true));
            }
            if plot.kind == PlotKind::Network {
                tabs.push((DetailTab::NetworkEdges, "Network", true));
            }
            if plot.kind == PlotKind::Sankey {
                tabs.push((DetailTab::SankeyFlow, "Flow", true));
            }
            if plot.kind == PlotKind::UpSet {
                tabs.push((DetailTab::UpSet, "Intersections", true));
            }
            let curve = plot.kind.has_line() || plot.kind.has_symbols();
            if curve && !plot.kind.is_bar() && !plot.kind.is_area() {
                tabs.push((DetailTab::DropLines, "Drop Lines", true));
            }
            if curve || plot.kind.is_bar() {
                tabs.push((DetailTab::Label, "Label", true));
            }
            if plot.kind.is_bar() || plot.kind.is_area() {
                tabs.push((DetailTab::Pattern, "Pattern", true));
            }
            if plot.kind.is_bar() {
                tabs.push((DetailTab::Spacing, "Spacing", true));
            }
            let grouped_columns = plot.kind == PlotKind::Column && plot.indexed.is_some();
            if plot.y_error.is_some() || plot.x_error.is_some() || grouped_columns {
                tabs.push((DetailTab::ErrorBar, "Error Bar", true));
            }
            // Origin shows Offset for the members of a group (here: a layer of several plots).
            if graph.layers[l].plots.len() > 1 {
                tabs.push((DetailTab::Offset, "Offset", true));
            }
            tabs
        }
    }
}

/// The tab to show when the one that was shown does not exist for the new node.
fn first_tab(tabs: &[(DetailTab, &str, bool)]) -> DetailTab {
    let preferred = [
        DetailTab::RidgeDisplay,
        DetailTab::HexBins,
        DetailTab::KernelDensity,
        DetailTab::Parallel,
        DetailTab::TreemapLayout,
        DetailTab::SunburstGeometry,
        DetailTab::ChordTicks,
        DetailTab::NetworkEdges,
        DetailTab::SankeyFlow,
        DetailTab::UpSet,
        DetailTab::Vector,
        DetailTab::Line,
        DetailTab::Pattern,
        DetailTab::Symbol,
    ];
    preferred.into_iter().find(|t| tabs.iter().any(|(x, _, on)| x == t && *on)).unwrap_or(tabs[0].0)
}

fn kind_name(k: PlotKind) -> &'static str {
    match k {
        PlotKind::Line => "Line",
        PlotKind::Scatter => "Scatter",
        PlotKind::LineSymbol => "Line + Symbol",
        PlotKind::Column => "Column",
        PlotKind::Area => "Area",
        PlotKind::StackedColumn => "Stacked Column",
        PlotKind::Stacked100Column => "100% Stacked Column",
        PlotKind::Bar => "Bar",
        PlotKind::FloatingColumn => "Floating Column",
        PlotKind::StackedBar => "Stacked Bar",
        PlotKind::Stacked100Bar => "100% Stacked Bar",
        PlotKind::FloatingBar => "Floating Bar",
        PlotKind::StackedArea => "Stacked Area",
        PlotKind::Stacked100Area => "100% Stacked Area",
        PlotKind::Histogram => "Histogram",
        PlotKind::Box => "Box Chart",
        PlotKind::ColumnScatter => "Column Scatter",
        PlotKind::Violin => "Violin Plot",
        PlotKind::ViolinBox => "Violin with Box",
        PlotKind::ViolinPoint => "Violin with Point",
        PlotKind::ViolinQuartile => "Violin with Quartile",
        PlotKind::ViolinStick => "Violin with Stick",
        PlotKind::HalfViolin => "Half Violin",
        PlotKind::Ridgeline => "Ridgeline Chart",
        PlotKind::Hexbin => "Hexbin",
        PlotKind::VectorXyam => "XYAM Vector",
        PlotKind::VectorXyxy => "XYXY Vector",
        PlotKind::HighLowClose => "High-Low-Close",
        PlotKind::Candlestick => "Japanese Candlestick",
        PlotKind::OhlcBar => "OHLC Bar",
        PlotKind::MarginalHistogram => "Marginal Histogram",
        PlotKind::MarginalBox => "Marginal Box",
        PlotKind::MarginalDensity => "Marginal Density",
        PlotKind::QcMeans => "X bar",
        PlotKind::QcRanges => "Range",
        PlotKind::WindRose => "Wind Rose",
        PlotKind::Kde2d => "2D Kernel Density",
        PlotKind::Piper => "Piper",
        PlotKind::Parallel => "Parallel Plot",
        PlotKind::ParallelIndex => "Parallel Index",
        PlotKind::Treemap => "Treemap",
        PlotKind::Sunburst => "Sunburst",
        PlotKind::Sankey => "Sankey",
        PlotKind::Network => "Network",
        PlotKind::Chord => "Chord",
        PlotKind::UpSet => "UpSet",
        PlotKind::Pie => "Pie",
        PlotKind::Pie3D => "3D Color Pie",
        PlotKind::PieBw => "2D B&W Pie",
    }
}

/// Whether Origin's ">>" button has hidden the tree (kept in egui's memory while the app runs).
pub fn tree_hidden_id() -> egui::Id {
    egui::Id::new("plot_details_tree_hidden")
}

#[allow(clippy::too_many_arguments)]
pub fn dialog_body(
    ui: &mut egui::Ui,
    node: &mut Node,
    tab: &mut DetailTab,
    graph: &mut Graph,
    project: &Project,
    labels: &[Vec<String>],
    names: &[Vec<String>],
    sources: &[Source],
    columns: &[(ColumnId, String)],
    numeric: &[ColumnId],
    add_from: &mut usize,
    spans: &[(f64, f64)],
    kde2d_draft: &mut Option<argos_core::kde2d::Kde2dStyle>,
) {
    // The node may have gone (a plot was removed).
    *node = match *node {
        Node::Layer(l) | Node::Contour(l) | Node::Plot(l, _) if l >= graph.layers.len() => {
            Node::Layer(graph.layers.len() - 1)
        }
        Node::Contour(l) if !has_contour(&graph.layers[l]) => Node::Layer(l),
        Node::Plot(l, p) if p >= graph.layers[l].plots.len() => Node::Layer(l),
        n => n,
    };
    let before = *node;
    let tree_hidden = ui.data(|d| d.get_temp::<bool>(tree_hidden_id()).unwrap_or(false));

    ui.horizontal_top(|ui| {
        // Origin's ">>" leaves only the tabs of the chosen node.
        if !tree_hidden {
            ui.vertical(|ui| {
                ui.set_width(300.0);
                let tree_h = (ui.available_height() - 40.0).max(120.0);
                egui::ScrollArea::vertical()
                    .id_salt("details_tree")
                    .max_height(tree_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| tree(ui, node, graph, names, project));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Plot Type");
                    if let Node::Plot(l, p) = *node {
                        let polar = graph.layers[l].coords.polar().is_some();
                        let radar = graph.layers[l].coords.polar().is_some_and(|p| p.radar);
                        let ternary = graph.layers[l].coords.ternary().is_some();
                        let plot = &mut graph.layers[l].plots[p];
                        // A plot of a polar or ternary layer is an ordinary line or symbol plot.
                        let shown = if radar {
                            format!("Radar {}", kind_name(plot.kind))
                        } else if ternary {
                            format!("Ternary {}", kind_name(plot.kind))
                        } else if polar {
                            format!("Polar {}", kind_name(plot.kind))
                        } else {
                            kind_name(plot.kind).to_string()
                        };
                        egui::ComboBox::from_id_salt("plot_type").selected_text(shown).show_ui(ui, |ui| {
                            for k in [
                                PlotKind::Line,
                                PlotKind::Scatter,
                                PlotKind::LineSymbol,
                                PlotKind::Column,
                                PlotKind::StackedColumn,
                                PlotKind::Stacked100Column,
                                PlotKind::Bar,
                                PlotKind::FloatingColumn,
                                PlotKind::StackedBar,
                                PlotKind::Stacked100Bar,
                                PlotKind::FloatingBar,
                                PlotKind::Area,
                                PlotKind::StackedArea,
                                PlotKind::Stacked100Area,
                                PlotKind::Histogram,
                                PlotKind::Box,
                                PlotKind::ColumnScatter,
                                PlotKind::Violin,
                                PlotKind::ViolinBox,
                                PlotKind::ViolinPoint,
                                PlotKind::ViolinQuartile,
                                PlotKind::ViolinStick,
                                PlotKind::HalfViolin,
                                PlotKind::Ridgeline,
                                PlotKind::Hexbin,
                                PlotKind::Parallel,
                                PlotKind::ParallelIndex,
                                PlotKind::Treemap,
                                PlotKind::Sunburst,
                                PlotKind::Pie,
                                PlotKind::Pie3D,
                                PlotKind::PieBw,
                            ] {
                                ui.selectable_value(&mut plot.kind, k, kind_name(k));
                            }
                        });
                    } else {
                        ui.add_enabled(false, push(egui::Button::new("-")));
                    }
                });
            });
            ui.separator();
        }
        ui.vertical(|ui| {
            let tabs = tabs_for(*node, graph);
            if *node != before || !tabs.iter().any(|(t, _, on)| t == tab && *on) {
                *tab = first_tab(&tabs);
            }
            tab_row(ui, tab, &tabs);
            if *node != before || *tab != DetailTab::KernelDensity {
                *kde2d_draft = None;
            }
            ui.separator();
            egui::ScrollArea::vertical().id_salt("details_page").auto_shrink([false, false]).show(
                ui,
                |ui| match *node {
                    Node::Graph => match *tab {
                        DetailTab::Text => text_tab(ui, graph),
                        DetailTab::PageDisplay => {
                            grid(ui, "page_display", |ui| {
                                ui.label("Color");
                                color_button(ui, &mut graph.page.background);
                                ui.end_row();
                            });
                            group_box(ui, "Page border", |ui| {
                                look::border_ui(ui, "page_border", &mut graph.page.style.border)
                            });
                            // Origin's page Display tab (graphing spec 3.6); off by default.
                            ui.checkbox(&mut graph.page.style.connect_across_breaks, "Connect line across Axis Break");
                            ui.checkbox(
                                &mut graph.page.style.connect_across_missing,
                                "Connect line across Missing Data",
                            );
                            ui.checkbox(&mut graph.page.style.use_master_items, "Use Master Items")
                                .on_hover_text("Include annotations from the project's Master graph in output.");
                        }
                        DetailTab::Misc => look::misc_tab(ui, graph),
                        DetailTab::LegendsTitles => {
                            use argos_core::graph::LegendTranslationMode;

                            section(ui, "Auto Legend");
                            let translation = &mut graph.page.style.legend_translation;
                            grid(ui, "legend_translation", |ui| {
                                ui.label("Legend Translation Mode");
                                egui::ComboBox::from_id_salt("legend_translation_mode")
                                    .selected_text(translation.mode.name())
                                    .show_ui(ui, |ui| {
                                        for mode in LegendTranslationMode::ALL {
                                            ui.selectable_value(&mut translation.mode, mode, mode.name());
                                        }
                                    });
                                ui.end_row();
                                if translation.mode == LegendTranslationMode::Custom {
                                    ui.label("Legend Custom Format");
                                    ui.text_edit_singleline(&mut translation.custom_format);
                                    ui.end_row();
                                }
                            });
                            let mut all = graph.layers.iter().all(|l| l.legend.scope == LegendScope::Graph);
                            if ui
                                .checkbox(&mut all, "Include data plots from all Layers when constructing legend")
                                .changed()
                            {
                                for l in &mut graph.layers {
                                    l.legend.scope = if all { LegendScope::Graph } else { LegendScope::Layer };
                                }
                            }
                            section(ui, "Window Title");
                            let t = &mut graph.page.style.title_display;
                            egui::ComboBox::from_id_salt("title_display").selected_text(t.name()).show_ui(ui, |ui| {
                                for d in TitleDisplay::ALL {
                                    ui.selectable_value(t, d, d.name());
                                }
                            });
                        }
                        _ => page_tab(ui, graph),
                    },
                    Node::Contour(l) => {
                        let layer = &mut graph.layers[l];
                        let xyz = layer.field.as_ref().is_some_and(FieldPlot::is_xyz_contour);
                        if *tab == DetailTab::ContouringInfo && xyz {
                            contour::contouring_info_tab(ui, layer, project, columns, numeric);
                        } else if let Some(field) = layer.field.as_mut() {
                            contour::color_map_tab(ui, field);
                        }
                    }
                    Node::Layer(l) => layer_tab(ui, project, *tab, graph, l, sources, add_from, spans),
                    Node::Plot(l, p) if *tab == DetailTab::Vector => {
                        vector_tab(ui, &mut graph.layers[l].plots[p], project);
                    }
                    Node::Plot(l, p) if *tab == DetailTab::PieWedges => pie_wedges_tab(ui, graph, l, p, project),
                    Node::Plot(l, p) if *tab == DetailTab::KernelDensity => {
                        let layer = &mut graph.layers[l];
                        let plot = &layer.plots[p];
                        let data = plot.x.and_then(|x| super::kde2d::Kde2dData::new(project, x, plot.y));
                        super::kde2d::details_tab(ui, layer, p, data, kde2d_draft);
                    }
                    Node::Plot(l, p) if *tab == DetailTab::HistogramData => {
                        super::details_hist::data_tab(ui, graph, l, p, project);
                    }
                    Node::Plot(l, p) if *tab == DetailTab::HistogramCurve => {
                        super::details_hist::distribution_tab(ui, graph, l, p, project);
                    }
                    Node::Plot(l, p) if *tab == DetailTab::ViolinDistribution => {
                        super::details_violin::distribution_tab(ui, &mut graph.layers[l], p, project);
                    }
                    Node::Plot(l, p) => plot_tab(ui, project, *tab, graph, l, p, labels, columns, numeric, node),
                },
            );
        });
    });
}

/// `names` are Origin's tree names of the plots ([`argos_core::Project::plot_data_name`]).
fn tree(ui: &mut egui::Ui, node: &mut Node, graph: &mut Graph, names: &[Vec<String>], project: &Project) {
    if ui.selectable_label(*node == Node::Graph, &graph.name).clicked() {
        *node = Node::Graph;
    }
    ui.indent("tree_layers", |ui| {
        for l in 0..graph.layers.len() {
            let name = format!("Layer {}", l + 1);
            if ui.selectable_label(*node == Node::Layer(l), name).clicked() {
                *node = Node::Layer(l);
            }
            ui.indent(("tree_plots", l), |ui| {
                if let Some(field) = graph.layers[l].field.as_ref().filter(|_| has_contour(&graph.layers[l]))
                    && ui.selectable_label(*node == Node::Contour(l), contour::name(project, field)).clicked()
                {
                    *node = Node::Contour(l);
                }
                for p in 0..graph.layers[l].plots.len() {
                    ui.horizontal(|ui| {
                        let plot = &mut graph.layers[l].plots[p];
                        ui.checkbox(&mut plot.visible, "").on_hover_text("Show this plot");
                        crate::grid::color_swatch(ui, plot.line.color);
                        let text =
                            names.get(l).and_then(|v| v.get(p)).cloned().unwrap_or_else(|| format!("Plot {}", p + 1));
                        if ui.selectable_label(*node == Node::Plot(l, p), text).clicked() {
                            *node = Node::Plot(l, p);
                        }
                    });
                }
            });
        }
    });
}

// ----- plot ---------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn plot_tab(
    ui: &mut egui::Ui,
    project: &Project,
    tab: DetailTab,
    graph: &mut Graph,
    l: usize,
    p: usize,
    labels: &[Vec<String>],
    columns: &[(ColumnId, String)],
    numeric: &[ColumnId],
    node: &mut Node,
) {
    // In Origin's Dependent edit mode a change to one plot's look is made to the whole group.
    let before = graph.layers[l].plots[p].clone();
    plot_tab_body(ui, project, tab, graph, l, p, labels, columns, numeric, node);
    // The ridgeline settings are shared by the ridgeline plots of the layer: one chart, one look
    // (each plot keeps its own colour).
    if matches!(tab, DetailTab::RidgeDisplay | DetailTab::RidgeDistribution)
        && let Some(now) = graph.layers[l].plots.get(p).map(|pl| (pl.ridge.clone(), pl.line.width_pt))
        && now != (before.ridge.clone(), before.line.width_pt)
    {
        for q in graph.layers[l].plots.iter_mut().filter(|q| q.kind.is_ridgeline()) {
            q.ridge = now.0.clone();
            q.line.width_pt = now.1;
        }
    }
    // The parallel settings belong to the layer's one chart: every parallel plot shares them.
    if tab == DetailTab::Parallel
        && let Some(now) = graph.layers[l].plots.get(p).map(|pl| pl.parallel)
        && now != before.parallel
    {
        for q in graph.layers[l].plots.iter_mut().filter(|q| q.kind.is_parallel()) {
            q.parallel = now;
        }
    }
    let follows = matches!(tab, DetailTab::Line | DetailTab::Symbol | DetailTab::DropLines | DetailTab::Label);
    if let Node::Plot(l2, p2) = *node
        && (l2, p2) == (l, p)
        && follows
        && graph.layers[l].group_style.dependent
        && graph.layers[l].plots.get(p).is_some_and(|now| *now != before)
    {
        graph.layers[l].follow_leader(p);
    }
}

#[allow(clippy::too_many_arguments)]
fn plot_tab_body(
    ui: &mut egui::Ui,
    project: &Project,
    tab: DetailTab,
    graph: &mut Graph,
    l: usize,
    p: usize,
    labels: &[Vec<String>],
    columns: &[(ColumnId, String)],
    numeric: &[ColumnId],
    node: &mut Node,
) {
    match tab {
        DetailTab::Line => {
            let plot = &mut graph.layers[l].plots[p];
            grid(ui, "plot_line", |ui| {
                ui.label("Connect");
                egui::ComboBox::from_id_salt("plot_connect").selected_text(connect_name(plot.line.connect)).show_ui(
                    ui,
                    |ui| {
                        for c in [
                            Connect::Straight,
                            Connect::Spline,
                            Connect::BSpline,
                            Connect::Bezier,
                            Connect::StepHorizontal,
                            Connect::StepVertical,
                            Connect::StepHorizontalCenter,
                            Connect::StepVerticalCenter,
                            Connect::Segment2,
                            Connect::Segment3,
                        ] {
                            ui.selectable_value(&mut plot.line.connect, c, connect_name(c));
                        }
                    },
                );
                ui.end_row();
                if matches!(plot.kind, PlotKind::Line | PlotKind::LineSymbol) {
                    // Argos's own place and label; Origin 2023 has only LabTalk line.sortx.
                    ui.label("");
                    ui.checkbox(&mut plot.line.sort_x, "Sort X for line connection");
                    ui.end_row();
                }
                ui.label("Style");
                dash_ui(ui, "plot_dash", &mut plot.line.dash);
                ui.end_row();
                ui.label("Width");
                ui.add(DragValue::new(&mut plot.line.width_pt).range(0.1..=20.0).speed(0.05).suffix(" pt"));
                ui.end_row();
                ui.label("Color");
                let before = plot.line.color;
                color_button(ui, &mut plot.line.color);
                if plot.line.color != before {
                    plot.symbol.color = plot.line.color;
                    // Chosen by hand: later palette changes from added plots leave it alone.
                    plot.auto_color = false;
                }
                ui.end_row();
                ui.label("Transparency");
                let mut pct = (100.0 - f64::from(plot.line.color.a) / 2.55).round();
                if ui.add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix(" %")).changed() {
                    plot.line.color.a = ((100.0 - pct) * 2.55).round() as u8;
                    plot.auto_color = false;
                }
                ui.end_row();
            });
            if plot.kind == PlotKind::LineSymbol {
                group_box(ui, "Symbol/Line interface", |ui| {
                    ui.checkbox(&mut plot.decor.symbol_line.gap_to_symbol, "Gap to Symbol");
                    ui.add_enabled_ui(!plot.decor.symbol_line.gap_to_symbol, |ui| {
                        ui.radio_value(&mut plot.decor.symbol_line.draw_in_front, true, "Draw Line in Front");
                        ui.radio_value(&mut plot.decor.symbol_line.draw_in_front, false, "Draw Line Behind");
                    });
                });
            }
            if !plot.kind.is_area() {
                let mut fill = plot.decor.fill_under.is_some();
                if ui.checkbox(&mut fill, "Fill Area Under Curve").changed() {
                    // Origin starts the fill in the line's colour.
                    plot.decor.fill_under = fill.then_some(plot.line.color);
                }
                ui.add_enabled_ui(fill, |ui| {
                    ui.horizontal(|ui| {
                        let label = ui.label("Fill mode");
                        egui::ComboBox::from_id_salt(("fill_under_mode", plot.y))
                            .selected_text(plot.decor.fill_under_mode.name())
                            .show_ui(ui, |ui| {
                                for mode in FillUnderMode::ALL {
                                    ui.selectable_value(&mut plot.decor.fill_under_mode, mode, mode.name());
                                }
                            })
                            .response
                            .labelled_by(label.id);
                    });
                });
                if !plot.decor.fill_under_mode.is_sidelines()
                    && let Some(color) = plot.decor.fill_under.as_mut()
                {
                    ui.horizontal(|ui| {
                        ui.label("Fill color");
                        color_button(ui, color);
                    });
                    look::fill_controls(ui, "line_fill", &mut plot.decor.fill);
                }
            }
        }
        DetailTab::Offset => {
            let layer = &mut graph.layers[l];
            let individual = layer.stack == Stack::Individual;
            let column = layer.plots[p].y;
            // Read without adding an entry, so that looking at the tab changes nothing.
            let o = layer.plot_offset(column).copied().unwrap_or_else(|| PlotOffset::new(column));
            let (mut x, mut y, mut mx, mut my) = (o.x, o.y, o.x_multiplier, o.y_multiplier);
            let before = (x, y, mx, my);
            ui.add_enabled_ui(individual, |ui| {
                grid(ui, "plot_offset", |ui| {
                    ui.label("");
                    ui.strong("Multiplier");
                    ui.strong("Offset");
                    ui.end_row();
                    let label = ui.label("X");
                    ui.add(DragValue::new(&mut mx).speed(0.01)).labelled_by(label.id);
                    ui.add(DragValue::new(&mut x).speed(0.01));
                    ui.end_row();
                    let label = ui.label("Y");
                    ui.add(DragValue::new(&mut my).speed(0.01)).labelled_by(label.id);
                    ui.add(DragValue::new(&mut y).speed(0.01));
                    ui.end_row();
                });
            });
            if (x, y, mx, my) != before {
                let o = layer.plot_offset_mut(column);
                (o.x, o.y, o.x_multiplier, o.y_multiplier) = (x, y, mx, my);
            }
            if !individual {
                ui.weak("Offsets of single plots are used when the layer's Stack tab is set to Individual.");
            }
        }
        DetailTab::DropLines => {
            let plot = &mut graph.layers[l].plots[p];
            let drop = &mut plot.decor.drop;
            grid(ui, "plot_drop", |ui| {
                ui.label("");
                ui.checkbox(&mut drop.horizontal.on, "Horizontal");
                ui.checkbox(&mut drop.vertical.on, "Vertical");
                ui.end_row();
                ui.label("Style");
                for (id, d) in [("drop_h_dash", &mut drop.horizontal), ("drop_v_dash", &mut drop.vertical)] {
                    ui.add_enabled_ui(d.on, |ui| dash_ui(ui, id, &mut d.dash));
                }
                ui.end_row();
                ui.label("Width");
                for d in [&mut drop.horizontal, &mut drop.vertical] {
                    ui.add_enabled(d.on, DragValue::new(&mut d.width_pt).range(0.1..=20.0).speed(0.05).suffix(" pt"));
                }
                ui.end_row();
                ui.label("Drop To");
                for (id, d) in [("drop_h_target", &mut drop.horizontal), ("drop_v_target", &mut drop.vertical)] {
                    ui.add_enabled_ui(d.on, |ui| {
                        egui::ComboBox::from_id_salt(id).selected_text(d.target.label()).show_ui(ui, |ui| {
                            for t in DropTarget::ALL {
                                ui.selectable_value(&mut d.target, t, t.label());
                            }
                        });
                    });
                }
                ui.end_row();
                ui.label("Color");
                for (id, d) in [("drop_h_mode", &mut drop.horizontal), ("drop_v_mode", &mut drop.vertical)] {
                    ui.add_enabled_ui(d.on, |ui| {
                        auto_color_ui(ui, &mut d.color);
                        // "Y Value: Plus-Minus" is only for lollipop plots: offered when the drop
                        // line goes to the next data plot.
                        if d.color.is_none()
                            && (d.target == DropTarget::NextDataPlot || d.color_mode == DropColorMode::PlusMinus)
                        {
                            egui::ComboBox::from_id_salt(id)
                                .selected_text(match d.color_mode {
                                    DropColorMode::Auto => "Auto",
                                    DropColorMode::PlusMinus => "Y Value: Plus-Minus",
                                })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut d.color_mode, DropColorMode::Auto, "Auto");
                                    ui.selectable_value(
                                        &mut d.color_mode,
                                        DropColorMode::PlusMinus,
                                        "Y Value: Plus-Minus",
                                    );
                                });
                        }
                    });
                }
                ui.end_row();
            });
            ui.group(|ui| {
                ui.label("Data Points Display Control");
                ui.horizontal(|ui| {
                    let mut skipping = plot.symbol.every > 1;
                    if ui.checkbox(&mut skipping, "Skip Points").changed() {
                        plot.symbol.every = if skipping { 2 } else { 1 };
                    }
                    let label = ui.label("Frequency");
                    let mut frequency = plot.symbol.every.max(2);
                    if ui
                        .add_enabled(skipping, DragValue::new(&mut frequency).range(2..=u32::MAX))
                        .labelled_by(label.id)
                        .changed()
                    {
                        plot.symbol.every = frequency;
                    }
                });
                if plot.kind == PlotKind::LineSymbol {
                    ui.add_enabled(
                        plot.decor.symbol_line.gap_to_symbol && plot.symbol.every > 1,
                        egui::Checkbox::new(
                            &mut plot.decor.symbol_line.no_break_skipped,
                            "No Line Break for Skipped Point(s)",
                        ),
                    );
                }
            });
        }
        DetailTab::Label => {
            let labels = &mut graph.layers[l].plots[p].decor.labels;
            ui.checkbox(&mut labels.enable, "Enable");
            ui.add_enabled_ui(labels.enable, |ui| {
                grid(ui, "plot_label", |ui| {
                    ui.label("Font");
                    ui.text_edit_singleline(&mut labels.font.family);
                    ui.end_row();
                    ui.label("Size, style, color");
                    font_ui(ui, &mut labels.font);
                    ui.end_row();
                    ui.label("Background");
                    ui.checkbox(&mut labels.white_out, "White Out");
                    ui.end_row();
                    let label = ui.label("Frame");
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("data_label_frame")
                            .selected_text(match labels.frame {
                                LabelFrame::None => "None",
                                LabelFrame::Box => "Box",
                                LabelFrame::Shadow => "Shadow",
                            })
                            .show_ui(ui, |ui| {
                                for (frame, name) in [
                                    (LabelFrame::None, "None"),
                                    (LabelFrame::Box, "Box"),
                                    (LabelFrame::Shadow, "Shadow"),
                                ] {
                                    ui.selectable_value(&mut labels.frame, frame, name);
                                }
                            })
                            .response
                            .labelled_by(label.id);
                        ui.add_enabled_ui(!labels.frame.is_none(), |ui| {
                            ui.label("Border");
                            color_button(ui, &mut labels.frame_border);
                            ui.label("Fill");
                            color_button(ui, &mut labels.frame_fill);
                        });
                    });
                    ui.end_row();
                    let label = ui.label("Margin (% Font Height)");
                    ui.add(DragValue::new(&mut labels.margin_percent).range(0.0..=500.0).speed(0.5))
                        .labelled_by(label.id);
                    ui.end_row();
                    ui.label("Rotate (deg)");
                    ui.add(DragValue::new(&mut labels.rotate_deg).range(-360.0..=360.0).speed(1.0));
                    ui.end_row();
                    ui.label("Position");
                    egui::ComboBox::from_id_salt("label_position")
                        .selected_text(position_name(labels.position))
                        .show_ui(ui, |ui| {
                            for p in [
                                LabelPosition::Center,
                                LabelPosition::Left,
                                LabelPosition::Right,
                                LabelPosition::Above,
                                LabelPosition::Below,
                            ] {
                                ui.selectable_value(&mut labels.position, p, position_name(p));
                            }
                        });
                    ui.end_row();
                    ui.label("Label Form");
                    look::label_form_ui(ui, labels, columns);
                    ui.end_row();
                });
                look::label_extras(ui, labels);
                look::label_leaders(ui, labels);
            });
        }
        DetailTab::Symbol => {
            let plot = &mut graph.layers[l].plots[p];
            grid(ui, "plot_symbol", |ui| {
                ui.label("Shape");
                egui::ComboBox::from_id_salt("plot_symbol")
                    .height(480.0)
                    .selected_text(symbol_name(plot.symbol.shape))
                    .show_ui(ui, |ui| {
                        for (_, s) in SymbolShape::ORIGIN {
                            ui.selectable_value(&mut plot.symbol.shape, s, symbol_name(s));
                        }
                    });
                ui.end_row();
                ui.label("Size");
                ui.add(DragValue::new(&mut plot.symbol.size_pt).range(0.5..=40.0).speed(0.1).suffix(" pt"));
                ui.end_row();
                ui.label("Interior");
                // Origin's twelve interiors (graphing 5.4). Solid and Hollow keep the plain
                // `filled` switch, so files and increments made before stay as they were.
                let current = plot.symbol.effective_interior();
                let mut chosen = current;
                egui::ComboBox::from_id_salt("plot_symbol_interior").selected_text(current.label()).show_ui(ui, |ui| {
                    for i in SymbolInterior::ALL {
                        ui.selectable_value(&mut chosen, i, i.label());
                    }
                });
                if chosen != current {
                    plot.symbol.filled = chosen == SymbolInterior::Solid;
                    plot.symbol.interior =
                        (!matches!(chosen, SymbolInterior::Solid | SymbolInterior::Hollow)).then_some(chosen);
                }
                ui.end_row();
                ui.label("Fill Color");
                let mut fill = plot.symbol.fill_color.unwrap_or(Color::WHITE);
                ui.add_enabled_ui(!matches!(chosen, SymbolInterior::Solid | SymbolInterior::Hollow), |ui| {
                    color_button(ui, &mut fill);
                });
                if fill != plot.symbol.fill_color.unwrap_or(Color::WHITE) {
                    plot.symbol.fill_color = Some(fill);
                }
                ui.end_row();
                ui.label("Edge Thickness");
                ui.add(DragValue::new(&mut plot.symbol.edge_width_pt).range(0.0..=10.0).speed(0.05).suffix(" pt"));
                ui.end_row();
                ui.label("Color");
                let before = plot.symbol.color;
                color_button(ui, &mut plot.symbol.color);
                if plot.symbol.color != before {
                    plot.line.color = plot.symbol.color;
                    plot.auto_color = false;
                }
                ui.end_row();
            });
        }
        DetailTab::Pattern => {
            let plot = &mut graph.layers[l].plots[p];
            group_box(ui, "Border", |ui| {
                grid(ui, "plot_border", |ui| {
                    ui.label("Color");
                    let before = plot.line.color;
                    color_button(ui, &mut plot.line.color);
                    if plot.line.color != before {
                        plot.auto_color = false;
                    }
                    ui.end_row();
                    ui.label("Style");
                    dash_ui(ui, "plot_border_dash", &mut plot.line.dash);
                    ui.end_row();
                    ui.label("Width");
                    ui.add(DragValue::new(&mut plot.line.width_pt).range(0.0..=20.0).speed(0.05).suffix(" pt"));
                    ui.end_row();
                });
            });
            group_box(ui, "Fill", |ui| {
                grid(ui, "plot_fill", |ui| {
                    ui.label("Color");
                    let before = plot.symbol.color;
                    color_button(ui, &mut plot.symbol.color);
                    if plot.symbol.color != before {
                        plot.auto_color = false;
                    }
                    ui.end_row();
                });
                look::fill_controls(ui, "plot_fill_style", &mut plot.decor.fill);
            });
        }
        DetailTab::RidgeDisplay => ridge_display_tab(ui, &mut graph.layers[l].plots[p]),
        DetailTab::RidgeDistribution => ridge_distribution_tab(ui, &mut graph.layers[l].plots[p].ridge),
        DetailTab::Box => {
            let layer = &mut graph.layers[l];
            ui.columns(2, |cols| {
                super::details_box::form_ui(&mut cols[0], layer, p, FormPart::Box);
                let plot = &mut layer.plots[p];
                look::box_tab(&mut cols[1], &mut plot.decor.boxes, plot.symbol.color);
                super::details_box::form_ui(&mut cols[1], layer, p, FormPart::Width);
            });
        }
        DetailTab::BoxPercentiles => super::details_box::form_ui(ui, &mut graph.layers[l], p, FormPart::Percentiles),
        DetailTab::BoxOutliers => super::details_box::form_ui(ui, &mut graph.layers[l], p, FormPart::Outliers),
        DetailTab::BoxConnect => super::details_box::form_ui(ui, &mut graph.layers[l], p, FormPart::Connect),
        // Drawn by `dialog_body`, which has the project.
        DetailTab::HistogramData | DetailTab::HistogramCurve => {}
        DetailTab::HexBins => hexbin_tab(ui, &mut graph.layers[l].plots[p].hexbin),
        // Drawn by `dialog_body`, which has the project.
        DetailTab::KernelDensity => {}
        DetailTab::Parallel => {
            let kind = graph.layers[l].plots[p].kind;
            parallel_tab(ui, &mut graph.layers[l].plots[p].parallel, kind, columns, numeric)
        }
        DetailTab::TreemapLayout => treemap_tab(ui, &mut graph.layers[l].plots[p].treemap, columns),
        DetailTab::SunburstGeometry => sunburst_tab(ui, &mut graph.layers[l].plots[p].sunburst),
        DetailTab::PieGeometry => {
            let plot = &mut graph.layers[l].plots[p];
            pie_geometry_tab(ui, plot.kind, &mut plot.pie);
        }
        // Drawn by `dialog_body`, which has the project.
        DetailTab::PieWedges => {}
        DetailTab::PieLabels => pie_labels_tab(ui, &mut graph.layers[l].plots[p].pie),
        DetailTab::ChordTicks => chord_tab(ui, &mut graph.layers[l].plots[p].sankey),
        DetailTab::NetworkEdges => network_tab(ui, &mut graph.layers[l].plots[p].sankey),
        DetailTab::SankeyFlow => sankey_flow_tab(ui, &mut graph.layers[l].plots[p].sankey),
        DetailTab::UpSet => upset_tab(ui, &mut graph.layers[l].plots[p].sankey),
        DetailTab::Spacing => {
            let bars = &mut graph.layers[l].bars;
            grid(ui, "plot_spacing", |ui| {
                ui.label("Gap Between Bars (in %)");
                ui.add(DragValue::new(&mut bars.gap_pct).range(0.0..=100.0).speed(0.5));
                ui.end_row();
                ui.label("Overlap (in %)");
                ui.add(DragValue::new(&mut bars.overlap_pct).range(-100.0..=100.0).speed(0.5));
                ui.end_row();
                ui.label("Width (in %)");
                ui.horizontal(|ui| {
                    let mut set = bars.width_pct.is_some();
                    if ui.checkbox(&mut set, "Set").changed() {
                        // Starts at the width the gap gives.
                        bars.width_pct = set.then_some(100.0 - bars.gap_pct);
                    }
                    if let Some(w) = &mut bars.width_pct {
                        ui.add(DragValue::new(w).range(0.0..=100.0).speed(0.5));
                    }
                });
                ui.end_row();
            });
            ui.weak("Gap, overlap and width are shared by all column plots of the layer; a width replaces the gap.");
        }
        DetailTab::ErrorBar if graph.layers[l].plots[p].indexed.is_some() => {
            // Grouped columns of indexed data: the error bar is computed from the rows of each group. It is one
            // choice for every plot of the layer (the subgroups).
            let mut error = graph.layers[l].plots[p].indexed.as_ref().map(|i| i.error).unwrap_or_default();
            let before = error;
            grid(ui, "plot_indexed_error", |ui| {
                ui.label("Error Bar");
                egui::ComboBox::from_id_salt("indexed_error")
                    .selected_text(match error {
                        IndexedError::None => "None",
                        IndexedError::Sd => "Standard Deviation",
                        IndexedError::Se => "Standard Error",
                    })
                    .width(170.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut error, IndexedError::None, "None");
                        ui.selectable_value(&mut error, IndexedError::Sd, "Standard Deviation");
                        ui.selectable_value(&mut error, IndexedError::Se, "Standard Error");
                    });
                ui.end_row();
            });
            if error != before {
                for plot in &mut graph.layers[l].plots {
                    if let Some(i) = plot.indexed.as_mut() {
                        i.error = error;
                    }
                }
            }
            ui.weak("Computed from the rows of each group: the bar is their mean.");
        }
        DetailTab::ErrorBar
            if matches!(graph.layers[l].plots[p].stat, Some(argos_core::graph::StatPlot::Interval { .. })) =>
        {
            // Interval plot (T83): the error bar of the mean, the same for every interval point of the layer.
            use argos_core::graph::{IntervalError, StatPlot};
            let (mut error, mut level) = match graph.layers[l].plots[p].stat {
                Some(StatPlot::Interval { error, level }) => (error, level),
                _ => (IntervalError::Ci, 95.0),
            };
            let before = (error, level);
            grid(ui, "plot_interval_error", |ui| {
                ui.label("Error Bar");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut error, IntervalError::Ci, "Confidence Interval");
                    ui.selectable_value(&mut error, IntervalError::Sd, "Standard Deviation");
                    ui.selectable_value(&mut error, IntervalError::Se, "Standard Error");
                });
                ui.end_row();
                ui.label("Confidence level (%)");
                ui.add_enabled(error == IntervalError::Ci, DragValue::new(&mut level).range(0.1..=99.9).speed(0.1));
                ui.end_row();
            });
            if (error, level) != before {
                for plot in &mut graph.layers[l].plots {
                    if matches!(plot.stat, Some(StatPlot::Interval { .. })) {
                        plot.stat = Some(StatPlot::Interval { error, level });
                    }
                }
            }
            ui.weak("Computed from the numbers of each column: the symbol is their mean.");
        }
        DetailTab::ErrorBar => {
            let plot = &mut graph.layers[l].plots[p];
            let name = plot
                .y_error
                .and_then(|e| columns.iter().find(|(c, _)| *c == e))
                .map(|(_, n)| n.clone())
                .unwrap_or_default();
            let xname = plot
                .x_error
                .and_then(|e| columns.iter().find(|(c, _)| *c == e))
                .map(|(_, n)| n.clone())
                .unwrap_or_default();
            grid(ui, "plot_error", |ui| {
                ui.label("Y error column");
                ui.label(name);
                ui.end_row();
                ui.label("X error column");
                ui.label(xname);
                ui.end_row();
                ui.label("Direction");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut plot.error.direction, ErrorDirection::Both, "Both");
                    ui.selectable_value(&mut plot.error.direction, ErrorDirection::Plus, "Positive");
                    ui.selectable_value(&mut plot.error.direction, ErrorDirection::Minus, "Negative");
                });
                ui.end_row();
                ui.label("Cap width");
                ui.add(DragValue::new(&mut plot.error.cap_width_pt).range(0.0..=100.0).speed(0.1).suffix(" pt"));
                ui.end_row();
            });
            if ui.push_button("Remove error bars").clicked() {
                plot.y_error = None;
                plot.x_error = None;
            }
        }
        _ => group_tab(ui, project, graph, l, p, labels, node),
    }
}

/// The vector's shaft, arrowhead and data bindings, with position and magnitude controls for XYAM.
fn vector_tab(ui: &mut egui::Ui, plot: &mut Plot, project: &Project) {
    let Some(spec) = &mut plot.decor.vector else { return };
    let columns = project.locate(plot.y).map_or(&[][..], |(_, sheet, _)| sheet.columns.as_slice());
    grid(ui, "vector_shaft", |ui| {
        ui.label("Color");
        let before = plot.line.color;
        color_button(ui, &mut plot.line.color);
        if plot.line.color != before {
            plot.auto_color = false;
        }
        ui.end_row();
        let label = ui.label("Width");
        ui.add(
            DragValue::new(&mut plot.line.width_pt)
                .range(0.1..=20.0)
                .clamp_existing_to_range(false)
                .speed(0.05)
                .suffix(" pt"),
        )
        .labelled_by(label.id);
        ui.end_row();
    });
    group_box(ui, "Arrowheads", |ui| {
        grid(ui, "vector_head", |ui| {
            let label = ui.label("Length");
            ui.add(
                DragValue::new(&mut spec.head_pt)
                    .range(0.0..=f64::MAX)
                    .clamp_existing_to_range(false)
                    .speed(0.1)
                    .suffix(" pt"),
            )
            .labelled_by(label.id);
            ui.end_row();
            let label = ui.label("Angle");
            ui.add(
                DragValue::new(&mut spec.head_angle_deg)
                    .range(0.0..=179.0)
                    .clamp_existing_to_range(false)
                    .speed(1.0)
                    .suffix("°"),
            )
            .labelled_by(label.id);
            ui.end_row();
        });
        ui.horizontal(|ui| {
            ui.radio_value(&mut spec.open_head, false, "Closed");
            ui.radio_value(&mut spec.open_head, true, "Open");
        });
    });
    if plot.kind == PlotKind::VectorXyam {
        group_box(ui, "Position", |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(&mut spec.position, VectorPosition::Head, "Head");
                ui.radio_value(&mut spec.position, VectorPosition::Midpoint, "Midpoint");
                ui.radio_value(&mut spec.position, VectorPosition::Tail, "Tail");
            });
        });
        group_box(ui, "Vector Data", |ui| {
            grid(ui, "vector_columns", |ui| {
                vector_column(ui, "Angle", &mut spec.a, columns, project);
                vector_column(ui, "Magnitude", &mut spec.b, columns, project);
            });
        });
        grid(ui, "vector_xyam", |ui| {
            let label = ui.label("Magnitude multiplier");
            ui.horizontal(|ui| {
                ui.add(
                    DragValue::new(&mut spec.multiplier)
                        .range(0.0..=f64::MAX)
                        .clamp_existing_to_range(false)
                        .speed(0.01),
                )
                .labelled_by(label.id);
                ui.checkbox(&mut spec.real_world_space, "Magnitude in real world space");
            });
            ui.end_row();
            ui.label("Angle units");
            ui.horizontal(|ui| {
                ui.radio_value(&mut spec.degrees, false, "Radians");
                ui.radio_value(&mut spec.degrees, true, "Degrees");
            });
            ui.end_row();
        });
        vector_convention(ui, spec);
    } else {
        group_box(ui, "End Point", |ui| {
            grid(ui, "vector_endpoints", |ui| {
                vector_column(ui, "X End", &mut spec.a, columns, project);
                vector_column(ui, "Y End", &mut spec.b, columns, project);
            });
        });
    }
}

fn vector_convention(ui: &mut egui::Ui, spec: &mut VectorSpec) {
    use VectorAngleConvention::{Custom, Meteorological, Polar};

    group_box(ui, "Convention", |ui| {
        ui.horizontal(|ui| {
            ui.radio_value(&mut spec.convention, Polar, "Polar");
            ui.radio_value(&mut spec.convention, Meteorological, "Meteorological");
            let custom = matches!(spec.convention, Custom { .. });
            if ui.radio(custom, "Custom").clicked() {
                let (offset_deg, clockwise) = spec.convention.offset_and_clockwise();
                spec.convention = Custom { offset_deg, clockwise };
            }
        });
        let custom = matches!(spec.convention, Custom { .. });
        let (previous_offset, mut clockwise) = spec.convention.offset_and_clockwise();
        let mut offset_deg = previous_offset;
        grid(ui, "vector_convention", |ui| {
            let label = ui.label("Offset Angle");
            ui.add_enabled(custom, DragValue::new(&mut offset_deg).range(-f64::MAX..=f64::MAX).speed(1.0).suffix("°"))
                .labelled_by(label.id);
            ui.end_row();
            ui.label("Direction");
            ui.horizontal(|ui| {
                ui.add_enabled_ui(custom, |ui| {
                    ui.radio_value(&mut clockwise, true, "CW");
                    ui.radio_value(&mut clockwise, false, "CCW");
                });
            });
            ui.end_row();
        });
        if custom {
            let offset_deg = if offset_deg.is_finite() { offset_deg } else { previous_offset };
            spec.convention = Custom { offset_deg, clockwise };
        }
    });
}

fn vector_column(ui: &mut egui::Ui, label: &str, selected: &mut ColumnId, columns: &[Column], project: &Project) {
    let column_name = |c: &Column| format!("Col({})", c.short_name);
    let current = if let Some(c) = columns.iter().find(|c| c.id == *selected) {
        column_name(c)
    } else if let Some((book, sheet, c)) = project.locate(*selected) {
        format!("[{}]{}!{}", book.name, sheet.name, c.short_name)
    } else {
        "Missing column".into()
    };
    let heading = ui.label(label);
    egui::ComboBox::from_id_salt(label)
        .selected_text(current)
        .show_ui(ui, |ui| {
            for column in columns.iter().filter(|c| c.data.is_numeric()) {
                ui.selectable_value(selected, column.id, column_name(column));
            }
        })
        .response
        .labelled_by(heading.id);
    ui.end_row();
}

/// A colour that can follow the plot's ("Auto", Origin's default for drop lines) or be set.
fn auto_color_ui(ui: &mut egui::Ui, color: &mut Option<Color>) {
    ui.horizontal(|ui| {
        let mut auto = color.is_none();
        if ui.checkbox(&mut auto, "Auto").changed() {
            *color = if auto { None } else { Some(Color::BLACK) };
        }
        if let Some(c) = color.as_mut() {
            color_button(ui, c);
        }
    });
}

/// Origin's names of the label positions.
fn position_name(p: LabelPosition) -> &'static str {
    match p {
        LabelPosition::Center => "Center",
        LabelPosition::Left => "Left",
        LabelPosition::Right => "Right",
        LabelPosition::Above => "Above",
        LabelPosition::Below => "Below",
    }
}

/// The Y axis of a plot, left or right. Choosing the other side moves the plot to the right Y
/// layer of its panel (made when there is none) or back to the panel's own layer, and the tree
/// follows the plot to its new place.
fn y_axis_choice(ui: &mut egui::Ui, graph: &mut Graph, l: usize, p: usize, node: &mut Node) -> bool {
    let on_right = graph.right_y_member(l) == Some(l);
    let mut want = on_right;
    grid(ui, "plot_y_axis", |ui| {
        ui.label("Y axis");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut want, false, "Left");
            ui.selectable_value(&mut want, true, "Right");
        });
        ui.end_row();
    });
    if want != on_right
        && let Ok((layer, plot)) = graph.set_plot_y_axis(l, p, want)
    {
        *node = Node::Plot(layer, plot);
        return true;
    }
    false
}

/// Origin's Group tab for a plot: where it stands in the layer and the colours of the group.
fn group_tab(
    ui: &mut egui::Ui,
    project: &Project,
    graph: &mut Graph,
    l: usize,
    p: usize,
    labels: &[Vec<String>],
    node: &mut Node,
) {
    if y_axis_choice(ui, graph, l, p, node) {
        // The plot is somewhere else now; the tab is drawn for it in the next frame.
        return;
    }
    ui.add_space(6.0);
    let layer = &mut graph.layers[l];
    let count = layer.plots.len();
    grid(ui, "plot_group", |ui| {
        ui.label("Legend text");
        ui.horizontal(|ui| {
            let plot = &mut layer.plots[p];
            let mut auto = plot.label.is_none();
            if ui.checkbox(&mut auto, "From column").changed() {
                plot.label = if auto { None } else { Some(labels[l].get(p).cloned().unwrap_or_default()) };
            }
            if let Some(t) = &mut plot.label {
                ui.add(egui::TextEdit::singleline(t).desired_width(200.0));
            }
        });
        ui.end_row();
    });
    ui.add_space(6.0);
    let mut apply_to_all = None;
    let mut remove = false;
    let mut move_by: i32 = 0;
    ui.horizontal_wrapped(|ui| {
        if count > 1
            && ui.push_button("Use this style for all plots").on_hover_text("Keeps each plot's color").clicked()
        {
            apply_to_all = Some(layer.plots[p].clone());
        }
        if ui.add_enabled(p > 0, push(egui::Button::new("Move up"))).clicked() {
            move_by = -1;
        }
        if ui.add_enabled(p + 1 < count, push(egui::Button::new("Move down"))).clicked() {
            move_by = 1;
        }
        if ui.push_button("Remove plot").clicked() {
            remove = true;
        }
    });
    if let Some(src) = apply_to_all {
        for q in &mut layer.plots {
            let color = q.line.color;
            q.kind = src.kind;
            q.line = LineStyle { color, ..src.line.clone() };
            q.symbol = SymbolStyle { color, ..src.symbol.clone() };
            // The split column belongs to a sheet: a violin of another sheet keeps its own (T805).
            let own_split = q.decor.violin.split_by;
            // The look settings of the other tabs go too; the fill under the curve keeps its own colour.
            q.decor = PlotDecor { fill_under: src.decor.fill_under.map(|_| color), ..src.decor.clone() };
            if !same_sheet(project, src.y, q.y) {
                q.decor.violin.split_by = own_split;
            }
        }
    }
    if move_by != 0 {
        let j = (p as i32 + move_by) as usize;
        layer.plots.swap(p, j);
        *node = Node::Plot(l, j);
    }
    if remove {
        layer.plots.remove(p);
        *node = if layer.plots.is_empty() { Node::Layer(l) } else { Node::Plot(l, p.saturating_sub(1)) };
    }

    // Origin's Group tab: the plots of the layer form one group (graphing spec 18).
    section(ui, "Edit Mode");
    ui.horizontal(|ui| {
        ui.radio_value(&mut layer.group_style.dependent, false, "Independent");
        ui.radio_value(&mut layer.group_style.dependent, true, "Dependent");
    });
    let before = (layer.palette.mode, layer.group_style, layer.palette.list.clone());
    let has_symbols = layer.plots.iter().any(|q| q.kind.has_symbols());
    egui::Grid::new("group_increments").num_columns(3).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
        ui.label("");
        ui.strong("Increment");
        ui.strong("Details");
        ui.end_row();
        ui.label(if has_symbols { "Line Color / Symbol Edge Color" } else { "Line Color" });
        egui::ComboBox::from_id_salt("inc_color")
            .selected_text(match layer.palette.mode {
                PaletteMode::Same => "None",
                PaletteMode::Cycle => "By One",
                PaletteMode::Spread => "Stretch",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut layer.palette.mode, PaletteMode::Same, "None");
                ui.selectable_value(&mut layer.palette.mode, PaletteMode::Cycle, "By One");
                ui.selectable_value(&mut layer.palette.mode, PaletteMode::Spread, "Stretch");
            });
        ui.horizontal(|ui| {
            // Origin's named colour lists (graphing 1.5, T332); editing a colour makes the list
            // the layer's own.
            let shown = layer.palette.list.clone().unwrap_or_else(|| "Default".into());
            egui::ComboBox::from_id_salt("inc_color_list").height(480.0).selected_text(&shown).show_ui(ui, |ui| {
                let names =
                    std::iter::once("Default").chain(argos_core::template::ORIGIN_COLOR_LISTS.iter().map(|(n, _)| *n));
                for name in names {
                    if ui.selectable_label(shown == name, name).clicked()
                        && let Some((n, colors)) = argos_core::template::color_list(name)
                    {
                        layer.palette.colors = colors;
                        layer.palette.list = (n != "Default").then(|| n.to_string());
                    }
                }
            });
            let before = layer.palette.colors.clone();
            for c in &mut layer.palette.colors {
                color_button(ui, c);
            }
            if ui.small_push_button("+").clicked() {
                layer.palette.colors.push(Color::BLACK);
            }
            if layer.palette.colors.len() > 1 && ui.small_push_button("-").clicked() {
                layer.palette.colors.pop();
            }
            if layer.palette.colors != before {
                layer.palette.list = None;
            }
        });
        ui.end_row();
        let row = |ui: &mut egui::Ui, name: &str, id: &str, inc: &mut Increment, details: &str| {
            ui.label(name);
            egui::ComboBox::from_id_salt(id)
                .selected_text(if *inc == Increment::ByOne { "By One" } else { "None" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(inc, Increment::None, "None");
                    ui.selectable_value(inc, Increment::ByOne, "By One");
                });
            ui.weak(details);
            ui.end_row();
        };
        row(ui, "Line Style", "inc_dash", &mut layer.group_style.line_style, "Solid, Dash, Dot, Dash Dot, ...");
        if has_symbols {
            row(ui, "Symbol Type", "inc_shape", &mut layer.group_style.symbol_type, "Square, Circle, Up Triangle, ...");
            row(ui, "Symbol Interior", "inc_fill", &mut layer.group_style.symbol_interior, "Solid, Open, ...");
        }
    });
    look::subgrouping_ui(ui, &mut layer.group_style);
    if (layer.palette.mode, layer.group_style, layer.palette.list.clone()) != before
        || ui.push_button("Recolor plots").clicked()
    {
        layer.apply_palette();
        layer.apply_group_increments();
    }
    section(ui, "Group Members");
    for (i, q) in layer.plots.iter().enumerate() {
        ui.horizontal(|ui| {
            crate::grid::color_swatch(ui, q.line.color);
            let name = labels[l].get(i).cloned().unwrap_or_else(|| format!("Plot {}", i + 1));
            if i == p {
                ui.strong(name)
            } else {
                ui.label(name)
            };
        });
    }
}

// ----- layer --------------------------------------------------------------------------------

/// Origin's "Link Axis Length to Scale with X:Y Ratio" (graphing 18.7a): ticking it or changing the ratio
/// shrinks the frame to fit, as Origin did; afterwards the drawing keeps the width and lets the height follow
/// the axis ranges. Not for a layer that follows another, a polar or ternary layer or an axis with breaks.
fn xy_ratio_ui(ui: &mut egui::Ui, layer: &mut Layer, follows: bool, page: (f64, f64), span: Option<(f64, f64)>) {
    let breaks = !layer.x_axis.axis_breaks.is_empty() || !layer.y_axis.axis_breaks.is_empty();
    let cartesian = layer.coords.polar().is_none() && layer.coords.ternary().is_none();
    let usable = !follows && cartesian && !breaks;
    let mut on = layer.xy_ratio.is_some();
    let mut ratio = layer.xy_ratio.unwrap_or(1.0);
    let fit = |layer: &mut Layer, ratio: f64| match span {
        Some((sx, sy)) => layer.fit_xy_ratio(ratio, page, sx, sy),
        None => layer.xy_ratio = Some(ratio),
    };
    ui.add_enabled_ui(usable, |ui| {
        ui.horizontal(|ui| {
            let tick = ui.checkbox(&mut on, "Link Axis Length to Scale with X:Y Ratio");
            if breaks {
                tick.on_disabled_hover_text("Not available while an axis has breaks");
            } else if tick.changed() {
                if on {
                    fit(layer, ratio);
                } else {
                    layer.xy_ratio = None;
                }
            }
            let value =
                ui.add_enabled(on, DragValue::new(&mut ratio).range(0.001..=1000.0).speed(0.01).max_decimals(4));
            if on && value.changed() {
                // While dragging only the ratio changes; the frame is fitted once the value is set.
                layer.xy_ratio = Some(ratio);
            }
            if on && (value.drag_stopped() || (value.changed() && !value.dragged())) {
                fit(layer, ratio);
            }
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn layer_tab(
    ui: &mut egui::Ui,
    project: &Project,
    tab: DetailTab,
    graph: &mut Graph,
    l: usize,
    sources: &[Source],
    add_from: &mut usize,
    spans: &[(f64, f64)],
) {
    if tab == DetailTab::Link {
        link_tab(ui, graph, l);
        return;
    }
    let link = graph.layers[l].link.as_ref().map(|k| k.parent);
    // Only a link in "% of Linked Layer" keeps the frame in fractions of the parent; in any other unit
    // the linked layer's numbers are on the page.
    let frame_parent = graph.frame_parent(l);
    let link_units = graph.link_parent(l).map(|p| (p, graph.layers[l].link_options.units));
    // The ids that `\l(n)` and `%(n)` in the legend text refer to.
    let stock_multi_y = graph.layers[l].legend.stock_multi_y;
    let legend_ids = if stock_multi_y {
        graph.legend_ids_by_slot(l, |j| {
            graph.layers[j].plots.iter().enumerate().filter(|(_, p)| p.visible).map(|(slot, _)| slot)
        })
    } else {
        graph.legend_ids(l, &|j| graph.layers[j].plots.iter().filter(|p| p.visible).count())
    };
    let page = (graph.page.width_pt, graph.page.height_pt);
    let automatic = automatic_legend(project, graph, l, &legend_ids);
    let layer = &mut graph.layers[l];
    match tab {
        DetailTab::Size => {
            if let Some(parent) = frame_parent {
                ui.weak(format!(
                    "This layer follows layer {}: the values are fractions of that layer's plot area.",
                    parent + 1
                ));
            } else if let Some((parent, units)) = link_units {
                ui.weak(format!(
                    "This layer is linked to layer {} in {}: the values are on the page.",
                    parent + 1,
                    units.name()
                ));
            }
            // Origin's Layer Area units (% of Page by default; pixel is not offered). The choice is
            // only how the numbers are shown: the frame is kept as fractions of the page.
            const UNITS: [(&str, f64); 5] =
                [("% of Page", 0.0), ("inch", 72.0), ("cm", 72.0 / 2.54), ("mm", 72.0 / 25.4), ("point", 1.0)];
            let unit_id = ui.id().with("layer_area_unit");
            let mut unit: usize = ui.data(|d| d.get_temp(unit_id)).unwrap_or(0);
            if frame_parent.is_some() {
                unit = 0;
            }
            section(ui, "Layer Area");
            grid(ui, "frame_props", |ui| {
                ui.label("Units");
                ui.add_enabled_ui(frame_parent.is_none(), |ui| {
                    egui::ComboBox::from_id_salt("layer_area_units").selected_text(UNITS[unit].0).show_ui(ui, |ui| {
                        for (k, (name, _)) in UNITS.iter().enumerate() {
                            ui.selectable_value(&mut unit, k, *name);
                        }
                    });
                });
                ui.end_row();
                let per_unit = UNITS[unit].1;
                let edit = |ui: &mut egui::Ui, label: &str, v: &mut f64, side_pt: f64| {
                    ui.label(label);
                    if per_unit == 0.0 {
                        let mut p = *v * 100.0;
                        ui.add(DragValue::new(&mut p).range(0.0..=100.0).speed(0.2).suffix(" %"));
                        *v = p / 100.0;
                    } else {
                        let mut a = *v * side_pt / per_unit;
                        let max = side_pt / per_unit;
                        if ui.add(DragValue::new(&mut a).range(0.0..=max).speed(max / 500.0).max_decimals(3)).changed()
                        {
                            *v = a * per_unit / side_pt;
                        }
                    }
                    ui.end_row();
                };
                edit(ui, "Left", &mut layer.frame.left, page.0);
                edit(ui, "Top", &mut layer.frame.top, page.1);
                edit(ui, "Width", &mut layer.frame.width, page.0);
                edit(ui, "Height", &mut layer.frame.height, page.1);
            });
            ui.data_mut(|d| d.insert_temp(unit_id, unit));
            xy_ratio_ui(ui, layer, link.is_some(), page, spans.get(l).copied());
        }
        DetailTab::Stack => stack_tab(ui, layer),
        DetailTab::Display => {
            section(ui, "Show Elements");
            ui.horizontal(|ui| {
                ui.checkbox(&mut layer.display.show_x_axes, "X Axes");
                ui.checkbox(&mut layer.display.show_y_axes, "Y Axes");
                // Labels controls the tick labels of both axes.
                let mut labels = layer.x_axis.show_tick_labels && layer.y_axis.show_tick_labels;
                if ui.checkbox(&mut labels, "Labels").changed() {
                    layer.x_axis.show_tick_labels = labels;
                    layer.y_axis.show_tick_labels = labels;
                }
                ui.checkbox(&mut layer.display.show_data, "Data");
                ui.add_enabled(
                    layer.coords.is_cartesian(),
                    egui::Checkbox::new(&mut layer.display.show_frame, "Frame"),
                );
            });
            section(ui, "Data Drawing Options");
            ui.checkbox(&mut layer.display.clip_data, "Clip Data to Frame");
            ui.checkbox(&mut layer.display.data_on_top, "Data on Top of Axes");
            ui.checkbox(&mut layer.display.grid_on_top, "Grid on Top of Data");
        }
        DetailTab::Background => {
            grid(ui, "layer_background", |ui| {
                ui.label("Color");
                ui.horizontal(|ui| {
                    let mut on = layer.background.is_some();
                    if ui.checkbox(&mut on, "").changed() {
                        layer.background = on.then_some(Color::WHITE);
                    }
                    match layer.background.as_mut() {
                        Some(c) => color_button(ui, c),
                        None => {
                            ui.weak("None");
                        }
                    }
                });
                ui.end_row();
                ui.label("Gradient");
                let mut on = layer.background_style.gradient.is_some();
                ui.add_enabled_ui(layer.background.is_some(), |ui| {
                    if ui.checkbox(&mut on, "Fill with a gradient").changed() {
                        layer.background_style.gradient = on.then(|| Gradient::new(Color::WHITE));
                    }
                });
                ui.end_row();
            });
            if let (Some(g), true) = (layer.background_style.gradient.as_mut(), layer.background.is_some()) {
                look::gradient_ui(ui, "bg_gradient", g);
            }
            group_box(ui, "Border", |ui| look::border_ui(ui, "bg_border", &mut layer.background_style.border));
        }
        DetailTab::Legend => legend_ui(ui, &mut layer.legend, automatic),
        _ => {
            ui.label(format!(
                "{} plot(s) in this layer. Select one in the tree to change its look.",
                layer.plots.len()
            ));
            add_plot_ui(ui, project, layer, sources, add_from);
        }
    }
}

/// Lets the user overlay columns of any worksheet of the project on this layer.
fn add_plot_ui(ui: &mut egui::Ui, project: &Project, layer: &mut Layer, sources: &[Source], from: &mut usize) {
    section(ui, "Add data to this graph");
    if sources.is_empty() {
        ui.weak("The project has no numeric Y columns.");
        return;
    }
    *from = (*from).min(sources.len() - 1);
    egui::ComboBox::from_id_salt("add_plot_source").selected_text(&sources[*from].title).width(320.0).show_ui(
        ui,
        |ui| {
            for (i, s) in sources.iter().enumerate() {
                ui.selectable_value(from, i, &s.title);
            }
        },
    );
    let mut add: Vec<&super::graph_props::Addable> = Vec::new();
    ui.horizontal_wrapped(|ui| {
        for a in &sources[*from].columns {
            let already = layer.plots.iter().any(|p| p.y == a.y);
            if ui.add_enabled(!already, push(egui::Button::new(&a.label).small())).clicked() {
                add.push(a);
            }
        }
    });
    if ui.push_button("Add all columns of this sheet").clicked() {
        add = sources[*from].columns.iter().filter(|a| !layer.plots.iter().any(|p| p.y == a.y)).collect();
    }
    if !add.is_empty() {
        for a in add {
            let ridge = layer.inherited_ridge();
            layer.plots.push(Plot {
                x: a.x,
                y: a.y,
                y_error: a.y_error,
                rows: None,
                kind: layer.default_kind,
                line: layer.default_line.clone(),
                symbol: layer.default_symbol.clone(),
                label: None,
                visible: true,
                auto_color: true,
                group: None,
                x_error: None,
                y_base: None,
                error: ErrorStyle::default(),
                hist: Default::default(),
                ridge,
                hexbin: layer.inherited_hexbin(),
                parallel: layer.inherited_parallel(),
                treemap: layer.inherited_treemap(),
                indexed: None,
                stat: None,
                sunburst: layer.inherited_sunburst(),
                pie: Default::default(),
                sankey: Default::default(),
                size_from: None,
                color_from: None,
                decor: argos_core::graph::PlotDecor {
                    violin: layer.inherited_violin(project, a.y),
                    ..Default::default()
                },
            });
        }
        layer.recolor_automatic();
    }
}

/// Origin's Link Axes Scales tab (measured, graphing spec 18.4): Link to (None or an earlier
/// layer), then an X Axis Link and a Y Axis Link group with None, Straight (1 to 1), Align and
/// Custom. Formulas created in New Layer (Axes) are shown here.
fn link_tab(ui: &mut egui::Ui, graph: &mut Graph, l: usize) {
    let current = graph.layers[l].link.as_ref().map(|k| k.parent);
    let name = |p: Option<usize>| p.map_or_else(|| "None".to_string(), |p| format!("Layer{}", p + 1));
    let children = graph.has_children(l);
    ui.horizontal(|ui| {
        ui.label("Link to");
        let mut chosen = current;
        ui.add_enabled_ui(!children, |ui| {
            egui::ComboBox::from_id_salt("link_to").selected_text(name(current)).width(105.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut chosen, None, "None");
                // Argos follows one level of links: the parent must not be linked itself.
                for p in (0..l).filter(|&p| graph.layers[p].link.is_none()) {
                    ui.selectable_value(&mut chosen, Some(p), name(Some(p)));
                }
            });
        });
        if chosen != current {
            graph.set_link(l, chosen);
        }
    });
    if children {
        ui.weak("Other layers are linked to this layer, so it cannot be linked itself.");
    } else if current.is_some() && graph.link_parent(l).is_none() {
        ui.weak("The layer it is linked to is linked itself, so this link is not followed.");
    }
    ui.add_space(6.0);
    ui.label("Link Axes in Child Layer to Parent");
    let linked = graph.layers[l].link.is_some();
    let layer = &mut graph.layers[l];
    ui.columns(2, |cols| {
        for (col, axis) in cols.iter_mut().zip(["X", "Y"]) {
            group_box(col, &format!("{axis} Axis Link"), |ui| {
                ui.add_enabled_ui(linked, |ui| {
                    let mut none = ScaleLink::None;
                    let value =
                        layer.link.as_mut().map_or(&mut none, |k| if axis == "X" { &mut k.x } else { &mut k.y });
                    ui.radio_value(value, ScaleLink::None, "None");
                    ui.radio_value(value, ScaleLink::Straight, "Straight (1 to 1)");
                    let align = matches!(value, ScaleLink::Align { .. });
                    ui.add_enabled(false, egui::RadioButton::new(align, "Align"))
                        .on_disabled_hover_text("Set it in Layer Management > Link.");
                    let boxes = |ui: &mut egui::Ui, labels: &[String]| {
                        for label in labels {
                            ui.horizontal(|ui| {
                                ui.add_space(12.0);
                                ui.add_enabled(false, egui::Label::new(format!("{label} =")));
                                ui.add_enabled(
                                    false,
                                    egui::TextEdit::singleline(&mut String::new()).desired_width(80.0),
                                );
                            });
                        }
                    };
                    if let ScaleLink::Align { at } = value {
                        ui.label(format!("{axis} = {at}"));
                    } else {
                        boxes(ui, &[axis.to_string()]);
                    }
                    let custom = matches!(value, ScaleLink::Custom { .. });
                    ui.add_enabled(false, egui::RadioButton::new(custom, "Custom"))
                        .on_disabled_hover_text("Set endpoint formulas in New Layer (Axes).");
                    if let ScaleLink::Custom { from, to } = value {
                        ui.label(format!("{axis}1 = {from}"));
                        ui.label(format!("{axis}2 = {to}"));
                    } else {
                        boxes(ui, &[format!("{axis}1"), format!("{axis}2")]);
                    }
                });
            });
        }
    });
}

/// Origin's Stack tab (measured, graphing spec 13.12): an Offset group of radio buttons with the
/// Constant step, the Auto gap (8 % when chosen here) and Individual, then the column/bar options.
/// Cumulative, Incremental and the column/bar options are greyed (stacked columns are not in Argos
/// yet); Waterfall is Argos's own.
fn stack_tab(ui: &mut egui::Ui, layer: &mut Layer) {
    let is = |s: &Stack, other: &Stack| std::mem::discriminant(s) == std::mem::discriminant(other);
    let later = "Stacked columns and areas are not in Argos yet";
    group_box(ui, "Offset", |ui| {
        let mut mode = layer.stack;
        let radio = |ui: &mut egui::Ui, mode: &mut Stack, choice: Stack, label: &str| {
            let r = ui.radio(is(mode, &choice), label);
            if r.clicked() && !is(mode, &choice) {
                *mode = choice;
            }
            r
        };
        radio(ui, &mut mode, Stack::None, "None");
        if argos_core::stack::layer_cumulates(layer) || layer.stack == Stack::Cumulative {
            radio(ui, &mut mode, Stack::Cumulative, "Cumulative").on_hover_text(
                "Argos: lines, scatter and line + symbol plots are drawn at their Y plus the Y of the plots before them, row by row",
            );
        } else {
            ui.add_enabled(false, egui::RadioButton::new(false, "Cumulative"))
                .on_disabled_hover_text(crate::menus::NO_CUMULATIVE);
        }
        ui.add_enabled(false, egui::RadioButton::new(false, "Incremental")).on_disabled_hover_text(later);
        ui.horizontal(|ui| {
            radio(ui, &mut mode, Stack::Constant { step: 1.0 }, "Constant");
            if let Stack::Constant { step } = &mut mode {
                ui.add(DragValue::new(step).speed(0.05).max_decimals(8))
                    .on_hover_text("The step between neighbouring curves, in axis units (Origin also takes a list)");
            }
        });
        ui.horizontal(|ui| {
            // Origin's tab starts the gap at 8 % (the stacked template uses 10 %).
            radio(ui, &mut mode, Stack::Auto { gap_percent: 8.0 }, "Auto");
            ui.add_space(24.0);
            ui.label("Gap (%)");
            match &mut mode {
                Stack::Auto { gap_percent } => {
                    ui.add(DragValue::new(gap_percent).range(0.0..=500.0).speed(0.5));
                }
                _ => {
                    ui.add_enabled(false, DragValue::new(&mut 8.0));
                }
            }
            ui.add_enabled(false, egui::Checkbox::new(&mut false, "Keep Proportion of Plot Range"));
        });
        ui.horizontal(|ui| {
            radio(ui, &mut mode, Stack::Individual, "Individual");
            ui.add_space(12.0);
            let tip = "Argos moves each curve by both offsets of its entry";
            ui.add_enabled(false, egui::Checkbox::new(&mut false, "X")).on_disabled_hover_text(tip);
            ui.add_enabled(false, egui::Checkbox::new(&mut true, "Y")).on_disabled_hover_text(tip);
        });
        ui.horizontal(|ui| {
            radio(ui, &mut mode, Stack::Waterfall { dx_percent: 5.0, dy_percent: 5.0 }, "Waterfall")
                .on_hover_text("Argos's own: a flat two-dimensional waterfall");
            if let Stack::Waterfall { dx_percent, dy_percent } = &mut mode {
                ui.label("X shift (%)");
                ui.add(DragValue::new(dx_percent).range(0.0..=100.0).speed(0.2));
                ui.label("Y shift (%)");
                ui.add(DragValue::new(dy_percent).range(0.0..=100.0).speed(0.2));
            }
        });
        layer.stack = mode;
    });
    for label in [
        "Display column/bar plot by sorted order",
        "Use Subgrouping ( in Group tab ) for Cumulative/Incremental",
        "Normalize to Percent for Cumulative/Incremental",
        "Show Connect Line on Stacked Column/Bar",
    ] {
        ui.add_enabled(false, egui::Checkbox::new(&mut false, label)).on_disabled_hover_text(later);
    }
    if layer.stack == Stack::Individual {
        section(ui, "Offset of each plot (axis units)");
        let plots: Vec<(ColumnId, usize)> = layer.plots.iter().enumerate().map(|(i, p)| (p.y, i)).collect();
        grid(ui, "stack_individual", |ui| {
            for (column, i) in plots {
                let found = layer.plot_offsets.iter().position(|o| o.column == column);
                let (mut x, mut y) =
                    found.map(|k| (layer.plot_offsets[k].x, layer.plot_offsets[k].y)).unwrap_or((0.0, 0.0));
                let (x0, y0) = (x, y);
                ui.label(format!("Plot {}", i + 1));
                ui.horizontal(|ui| {
                    ui.add(DragValue::new(&mut x).speed(0.05).max_decimals(8).prefix("X "));
                    ui.add(DragValue::new(&mut y).speed(0.05).max_decimals(8).prefix("Y "));
                });
                ui.end_row();
                if (x, y) != (x0, y0) {
                    match found {
                        Some(k) => {
                            layer.plot_offsets[k].x = x;
                            layer.plot_offsets[k].y = y;
                        }
                        None => layer.plot_offsets.push(PlotOffset { x, y, ..PlotOffset::new(column) }),
                    }
                }
            }
        });
    }
}

/// The automatic text of the legend of layer `l` in the order it is drawn, for the plots with these ids. `None`
/// for a parallel plot: its legend lists the groups and has no text.
fn automatic_legend(project: &Project, graph: &Graph, l: usize, ids: &[String]) -> Option<String> {
    let legend = &graph.layers[l].legend;
    let layers = if legend.scope == LegendScope::Graph { graph.same_frame(l) } else { vec![l] };
    let listed: Vec<&Plot> = layers.iter().flat_map(|&i| &graph.layers[i].plots).filter(|p| p.visible).collect();
    let text = legend.drawn_text(project, l, ids, &listed);
    (!listed.iter().any(|p| p.legend_lists_entries())).then_some(text)
}

fn legend_ui(ui: &mut egui::Ui, legend: &mut Legend, automatic: Option<String>) {
    grid(ui, "legend_props", |ui| {
        ui.label("Show legend");
        ui.checkbox(&mut legend.visible, "");
        ui.end_row();
        ui.label("Position");
        ui.horizontal(|ui| {
            let name = |p: &LegendPosition| match p {
                LegendPosition::Automatic => "Automatic",
                LegendPosition::TopRight => "Top right",
                LegendPosition::TopLeft => "Top left",
                LegendPosition::BottomRight => "Bottom right",
                LegendPosition::BottomLeft => "Bottom left",
                LegendPosition::Manual { .. } | LegendPosition::ManualTopLeft { .. } => "Custom",
            };
            egui::ComboBox::from_id_salt("legend_pos").selected_text(name(&legend.position)).show_ui(ui, |ui| {
                for p in [
                    LegendPosition::Automatic,
                    LegendPosition::TopRight,
                    LegendPosition::TopLeft,
                    LegendPosition::BottomRight,
                    LegendPosition::BottomLeft,
                ] {
                    ui.selectable_value(&mut legend.position, p, name(&p));
                }
                let is_manual =
                    matches!(legend.position, LegendPosition::Manual { .. } | LegendPosition::ManualTopLeft { .. });
                if ui.selectable_label(is_manual, "Custom").clicked() && !is_manual {
                    legend.position = LegendPosition::Manual { x: 0.8, y: 0.5 };
                }
            });
        });
        ui.end_row();
        let top_left = matches!(legend.position, LegendPosition::ManualTopLeft { .. });
        if let LegendPosition::Manual { x, y } | LegendPosition::ManualTopLeft { x, y } = &mut legend.position {
            ui.label(if top_left { "Top left (fraction of plot area)" } else { "Centre (fraction of plot area)" });
            ui.horizontal(|ui| {
                let x = DragValue::new(x).speed(0.005).prefix("x ");
                let y = DragValue::new(y).speed(0.005).prefix("y ");
                ui.add(if top_left { x } else { x.range(0.0..=1.0) });
                ui.add(if top_left { y } else { y.range(0.0..=1.0) });
            });
            ui.end_row();
        }
        ui.label("Lists");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut legend.scope, LegendScope::Layer, "This layer");
            ui.selectable_value(&mut legend.scope, LegendScope::Graph, "Layers in this frame");
        });
        ui.end_row();
        ui.label("Columns");
        ui.add(DragValue::new(&mut legend.columns).range(1..=12).speed(0.1))
            .on_hover_text("The entries stand in this many columns, filled top to bottom");
        ui.end_row();
        let label = ui.label("Title");
        let mut title = legend.title.clone().unwrap_or_default();
        let shown = ui
            .add_enabled(automatic.is_some(), egui::TextEdit::singleline(&mut title).desired_width(260.0))
            .labelled_by(label.id)
            .on_hover_text("Stands above all columns of entries; empty for no title")
            .on_disabled_hover_text("The legend of a parallel plot lists its groups and has no title");
        if shown.changed() {
            legend.set_title(&title);
        }
        ui.end_row();
        ui.label("Text");
        ui.vertical(|ui| {
            let automatic = automatic.unwrap_or_default();
            let mut text = legend.text.clone().unwrap_or_else(|| automatic.clone());
            let shown = ui.add(egui::TextEdit::multiline(&mut text).desired_rows(3).desired_width(260.0));
            if shown.changed() {
                if text == automatic {
                    legend.reconstruct();
                } else {
                    legend.text = Some(text);
                }
            }
            ui.horizontal(|ui| {
                if ui.add_enabled(legend.text.is_some(), push(egui::Button::new("Reconstruct"))).clicked() {
                    legend.reconstruct();
                }
                ui.weak("\\l(n) draws the symbol of plot n, %(n) its name");
            });
        });
        ui.end_row();
        ui.label("Font");
        font_ui(ui, &mut legend.font);
        ui.end_row();
        ui.label("Box");
        ui.checkbox(&mut legend.frame, "Draw a frame");
        ui.end_row();
        ui.label("Background");
        ui.horizontal(|ui| {
            let mut on = legend.background.is_some();
            if ui.checkbox(&mut on, "Fill").changed() {
                legend.background = on.then_some(Color::WHITE);
            }
            if let Some(c) = &mut legend.background {
                color_button(ui, c);
            }
        });
        ui.end_row();
    });
}

// ----- graph --------------------------------------------------------------------------------

/// Origin's Print/Dimensions tab: the page size in a chosen unit (inch by default; pixel is not
/// offered), and Argos's page title.
fn page_tab(ui: &mut egui::Ui, graph: &mut Graph) {
    const UNITS: [(&str, f64); 4] = [("inch", 72.0), ("cm", 72.0 / 2.54), ("mm", 72.0 / 25.4), ("point", 1.0)];
    let unit_id = ui.id().with("page_unit");
    let mut unit: usize = ui.data(|d| d.get_temp(unit_id)).unwrap_or(0);
    let keep_id = ui.id().with("page_keep_layers");
    let mut keep: bool = ui.data(|d| d.get_temp(keep_id)).unwrap_or(false);
    section(ui, "Dimensions");
    grid(ui, "page_props", |ui| {
        ui.label("Units");
        egui::ComboBox::from_id_salt("page_units").selected_text(UNITS[unit].0).show_ui(ui, |ui| {
            for (k, (name, _)) in UNITS.iter().enumerate() {
                ui.selectable_value(&mut unit, k, *name);
            }
        });
        ui.end_row();
        let per = UNITS[unit].1;
        let (mut w, mut h) = (graph.page.width_pt, graph.page.height_pt);
        for (label, v) in [("Width", &mut w), ("Height", &mut h)] {
            let mut a = *v / per;
            ui.label(label);
            if ui
                .add(DragValue::new(&mut a).range(72.0 / per..=2880.0 / per).speed(1.44 / per).max_decimals(3))
                .changed()
            {
                *v = a * per;
            }
            ui.end_row();
        }
        if (w, h) != (graph.page.width_pt, graph.page.height_pt) {
            graph.resize_page(w, h, keep);
        }
        ui.label("Title");
        ui.add(egui::TextEdit::singleline(&mut graph.long_name).desired_width(220.0));
        ui.end_row();
    });
    ui.checkbox(&mut keep, "Keep the size of the layers when the page is resized")
        .on_hover_text("Off: the layers grow and shrink with the page");
    ui.data_mut(|d| {
        d.insert_temp(unit_id, unit);
        d.insert_temp(keep_id, keep);
    });
}

/// The text settings of the whole graph: one font family and one size factor for every text.
fn text_tab(ui: &mut egui::Ui, graph: &mut Graph) {
    fn fonts(layer: &mut Layer) -> [&mut Font; 5] {
        [
            &mut layer.x_axis.title_font,
            &mut layer.x_axis.tick_font,
            &mut layer.y_axis.title_font,
            &mut layer.y_axis.tick_font,
            &mut layer.legend.font,
        ]
    }
    ui.horizontal(|ui| {
        ui.label("Font family");
        let mut family = graph.layers.first().map(|l| l.x_axis.title_font.family.clone()).unwrap_or_default();
        if ui.add(egui::TextEdit::singleline(&mut family).desired_width(160.0)).changed() {
            for layer in &mut graph.layers {
                for f in fonts(layer) {
                    f.family = family.clone();
                }
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label("Scale all sizes");
        for (label, factor) in [("-10 %", 0.9), ("+10 %", 1.1)] {
            if ui.push_button(label).clicked() {
                for layer in &mut graph.layers {
                    for f in fonts(layer) {
                        f.size_pt = (f.size_pt * factor * 4.0).round() / 4.0;
                    }
                }
            }
        }
    });
}

/// Origin's Plot Details Display tab of a ridgeline plot: Type, quantile lines, rug; with Argos's colour,
/// line width, ridge height and fill transparency (graphing spec 14.23). The ridgeline plots of the layer
/// share these settings.
fn ridge_display_tab(ui: &mut egui::Ui, plot: &mut Plot) {
    let r = &mut plot.ridge;
    grid(ui, "ridge_display", |ui| {
        ui.label("Type");
        egui::ComboBox::from_id_salt("ridge_type").selected_text(ridge_display_name(r.display)).show_ui(ui, |ui| {
            for d in RIDGE_DISPLAYS {
                ui.selectable_value(&mut r.display, d, ridge_display_name(d));
            }
        });
        ui.end_row();
        ui.label("Color");
        let before = plot.symbol.color;
        color_button(ui, &mut plot.symbol.color);
        if plot.symbol.color != before {
            plot.auto_color = false;
            plot.line.color = plot.symbol.color;
        }
        ui.end_row();
        ui.label("Line Width");
        ui.add(DragValue::new(&mut plot.line.width_pt).range(0.0..=20.0).speed(0.05).suffix(" pt"));
        ui.end_row();
        ui.label("Ridge Height");
        ui.add(DragValue::new(&mut r.height).range(0.1..=20.0).speed(0.05).suffix(" x spacing"));
        ui.end_row();
        ui.label("Fill Transparency (%)");
        ui.add(DragValue::new(&mut r.fill_transparency_pct).range(0.0..=100.0).speed(0.5));
        ui.end_row();
    });
    ui.checkbox(&mut r.quantile_lines, "Quantile Lines");
    ui.add_enabled_ui(r.quantile_lines, |ui| {
        let mut text = r.quantiles.iter().map(|q| format!("{q}")).collect::<Vec<_>>().join(", ");
        grid(ui, "ridge_quantiles", |ui| {
            ui.label("Percentiles (0-100)");
            if ui.text_edit_singleline(&mut text).changed() {
                r.quantiles = text
                    .split([',', ';', ' '])
                    .filter_map(|t| t.trim().parse::<f64>().ok())
                    .filter(|q| (0.0..=100.0).contains(q))
                    .collect();
            }
            ui.end_row();
        });
    });
    ui.add_enabled_ui(r.display == RidgeDisplay::WithRug, |ui| {
        group_box(ui, "Rug", |ui| {
            grid(ui, "ridge_rug", |ui| {
                ui.label("Color");
                ui.horizontal(|ui| {
                    let mut auto = r.rug.color.is_none();
                    if ui.checkbox(&mut auto, "Auto").changed() {
                        r.rug.color = if auto { None } else { Some(Color::BLACK) };
                    }
                    if let Some(c) = &mut r.rug.color {
                        color_button(ui, c);
                    }
                });
                ui.end_row();
                ui.label("Thickness");
                ui.add(DragValue::new(&mut r.rug.thickness_pt).range(0.0..=20.0).speed(0.05).suffix(" pt"));
                ui.end_row();
                ui.label("Size(%)");
                ui.add(DragValue::new(&mut r.rug.size_pct).range(0.0..=100.0).speed(0.5));
                ui.end_row();
                ui.label("Gap Between Curve(%)");
                ui.add(DragValue::new(&mut r.rug.gap_pct).range(0.0..=100.0).speed(0.5));
                ui.end_row();
            });
        });
    });
}

pub(crate) const RIDGE_DISPLAYS: [RidgeDisplay; 4] = [
    RidgeDisplay::DistributionCurve,
    RidgeDisplay::WithDataPoints,
    RidgeDisplay::WithRug,
    RidgeDisplay::SingleBlockBar,
];

pub(crate) fn ridge_display_name(d: RidgeDisplay) -> &'static str {
    match d {
        RidgeDisplay::DistributionCurve => "Distribution Curve",
        RidgeDisplay::WithDataPoints => "Distribution Curve with Data Points",
        RidgeDisplay::WithRug => "Distribution Curve with Rug",
        RidgeDisplay::SingleBlockBar => "Single Block Bar",
    }
}

fn ridge_bandwidth_name(b: RidgeBandwidth) -> &'static str {
    match b {
        RidgeBandwidth::Scott => "Scott",
        RidgeBandwidth::Silverman => "Silverman",
        RidgeBandwidth::KSd(_) => "k*SD",
        RidgeBandwidth::Custom(_) => "Custom",
    }
}

/// Origin's Distribution tab of a ridgeline plot: the kernel bandwidth (Kernel Smooth is the only curve).
fn ridge_distribution_tab(ui: &mut egui::Ui, r: &mut RidgelineStyle) {
    grid(ui, "ridge_distribution", |ui| {
        ui.label("Bandwidth");
        egui::ComboBox::from_id_salt("ridge_bandwidth").selected_text(ridge_bandwidth_name(r.bandwidth)).show_ui(
            ui,
            |ui| {
                for b in [
                    RidgeBandwidth::Scott,
                    RidgeBandwidth::Silverman,
                    RidgeBandwidth::KSd(1.0),
                    RidgeBandwidth::Custom(1.0),
                ] {
                    let same = std::mem::discriminant(&b) == std::mem::discriminant(&r.bandwidth);
                    if ui.selectable_label(same, ridge_bandwidth_name(b)).clicked() && !same {
                        r.bandwidth = b;
                    }
                }
            },
        );
        ui.end_row();
        match &mut r.bandwidth {
            RidgeBandwidth::KSd(k) => {
                ui.label("k");
                ui.add(DragValue::new(k).range(1e-6..=1e6).speed(0.01));
                ui.end_row();
            }
            RidgeBandwidth::Custom(h) => {
                ui.label("Bandwidth");
                ui.add(DragValue::new(h).range(1e-12..=1e12).speed(0.01));
                ui.end_row();
            }
            _ => {}
        }
    });
    ui.weak("Scott 0.9*A*n^(-1/5), Silverman 1.059*A*n^(-1/5), A = min(SD, IQR/1.349).");
}

/// One value that may be left to the data: a check box "Auto" and, when off, the number.
fn auto_value(ui: &mut egui::Ui, v: &mut Option<f64>, fallback: f64) {
    ui.horizontal(|ui| {
        let mut auto = v.is_none();
        if ui.checkbox(&mut auto, "Auto").changed() {
            *v = if auto { None } else { Some(fallback) };
        }
        if let Some(x) = v {
            ui.add(DragValue::new(x).speed(0.01));
        }
    });
}

/// One axis of the Bins tab: Min Center, Max Center and Bin Spacing or Number of Bins. The spacing controls
/// of the derived axis are disabled (its spacing follows the other axis); its Min and Max Center still apply.
fn hexbin_axis(ui: &mut egui::Ui, name: &str, a: &mut HexbinAxis, derived: bool) {
    ui.strong(name);
    grid(ui, name, |ui| {
        ui.label("Min Center");
        auto_value(ui, &mut a.min_center, 0.0);
        ui.end_row();
        ui.label("Max Center");
        auto_value(ui, &mut a.max_center, 1.0);
        ui.end_row();
        ui.label("Binning");
        let bins = matches!(a.by, HexbinBy::Bins(_));
        ui.add_enabled_ui(!derived, |ui| {
            egui::ComboBox::from_id_salt((name, "by"))
                .selected_text(if bins { "Number of Bins" } else { "Bin Spacing" })
                .show_ui(ui, |ui| {
                    if ui.selectable_label(bins, "Number of Bins").clicked() && !bins {
                        a.by = HexbinBy::Bins(argos_calc::hexbin::DEFAULT_BINS as u32);
                    }
                    if ui.selectable_label(!bins, "Bin Spacing").clicked() && bins {
                        a.by = HexbinBy::Spacing(1.0);
                    }
                });
        });
        ui.end_row();
        ui.label(if bins { "Number of Bins" } else { "Bin Spacing" });
        ui.add_enabled_ui(!derived, |ui| match &mut a.by {
            HexbinBy::Bins(n) => ui.add(DragValue::new(n).range(2..=10_000)),
            HexbinBy::Spacing(s) => ui.add(DragValue::new(s).range(1e-12..=1e12).speed(0.01)),
        });
        ui.end_row();
    });
}

/// Origin's Hexbin bin controls: per axis Min Center, Max Center and Bin Spacing or Number of Bins, "Prefer
/// Regular Hexagons" and Derive Y from X / Derive X from Y (the derived axis' spacing follows the other's).
fn hexbin_tab(ui: &mut egui::Ui, h: &mut HexbinStyle) {
    ui.checkbox(&mut h.prefer_regular, "Prefer Regular Hexagons");
    ui.horizontal(|ui| {
        ui.radio_value(&mut h.derive_y_from_x, true, "Derive Y from X");
        ui.radio_value(&mut h.derive_y_from_x, false, "Derive X from Y");
    });
    let y_from_x = h.derive_y_from_x;
    hexbin_axis(ui, "X", &mut h.x, !y_from_x);
    hexbin_axis(ui, "Y", &mut h.y, y_from_x);
    ui.weak("The other axis' spacing makes the hexagons regular on the page; its Min and Max Center still apply (only its spacing is disabled).");
}

fn order_name(o: TreemapOrder) -> &'static str {
    match o {
        TreemapOrder::Categorical => "Categorical Order",
        TreemapOrder::Alphabetical => "Alphabetical",
        TreemapOrder::BySize => "By Size",
        TreemapOrder::ByColumn => "By Column",
    }
}

/// One Layout and one Order list: the Order is greyed out for the Squarified layouts, which sort by size themselves.
fn layout_order_row(ui: &mut egui::Ui, salt: &str, layout: &mut TreemapLayout, order: &mut TreemapOrder) {
    egui::ComboBox::from_id_salt(format!("{salt}_layout")).selected_text(layout.label()).width(150.0).show_ui(
        ui,
        |ui| {
            for l in TreemapLayout::ALL {
                ui.selectable_value(layout, l, l.label());
            }
        },
    );
    ui.add_enabled_ui(!layout.sorts_by_size(), |ui| {
        egui::ComboBox::from_id_salt(format!("{salt}_order")).selected_text(order_name(*order)).width(150.0).show_ui(
            ui,
            |ui| {
                for o in [
                    TreemapOrder::Categorical,
                    TreemapOrder::Alphabetical,
                    TreemapOrder::BySize,
                    TreemapOrder::ByColumn,
                ] {
                    ui.selectable_value(order, o, order_name(o));
                }
            },
        );
    });
}

/// Origin's Plot Details Layout tab of a treemap (Layout, Order, Depth, Gap, a layout and order per level; graphing
/// spec 14.26). The Order column and the gap unit are Argos's.
fn treemap_tab(ui: &mut egui::Ui, s: &mut TreemapStyle, columns: &[(ColumnId, String)]) {
    let levels = s.categories.len().max(1);
    grid(ui, "treemap_tab", |ui| {
        ui.label("Layout");
        ui.label("Order");
        ui.end_row();
        let (mut layout, mut order) = (s.layout, s.order);
        layout_order_row(ui, "treemap", &mut layout, &mut order);
        (s.layout, s.order) = (layout, order);
        ui.end_row();
        ui.label("Depth");
        let depth_name = |d: Option<u32>| d.map_or("Infinite".to_string(), |d| d.to_string());
        egui::ComboBox::from_id_salt("treemap_depth").selected_text(depth_name(s.depth)).width(150.0).show_ui(
            ui,
            |ui| {
                ui.selectable_value(&mut s.depth, None, "Infinite");
                for d in 1..=levels as u32 {
                    ui.selectable_value(&mut s.depth, Some(d), d.to_string());
                }
            },
        );
        ui.end_row();
        ui.label("Gap");
        ui.add(DragValue::new(&mut s.gap_pt).range(0.0..=20.0).speed(0.05).suffix(" pt"));
        ui.end_row();
    });
    let uses_column = s.order == TreemapOrder::ByColumn
        || (s.per_level_on && s.per_level.iter().any(|l| l.order == TreemapOrder::ByColumn));
    if uses_column {
        let name = |id: Option<ColumnId>| {
            id.and_then(|c| columns.iter().find(|(x, _)| *x == c))
                .map(|(_, n)| n.clone())
                .unwrap_or_else(|| "None (categorical order)".into())
        };
        ui.horizontal(|ui| {
            ui.label("Order Column");
            egui::ComboBox::from_id_salt("treemap_order_column")
                .selected_text(name(s.order_column))
                .width(260.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut s.order_column, None, "None (categorical order)");
                    for (c, n) in columns {
                        ui.selectable_value(&mut s.order_column, Some(*c), n);
                    }
                });
        });
    }
    ui.checkbox(&mut s.per_level_on, "Different Layout and Order for Each Level Below the First");
    if s.per_level_on {
        while s.per_level.len() < levels.saturating_sub(1) {
            let general = TreemapLevel { layout: s.layout, order: s.order };
            s.per_level.push(general);
        }
        if levels < 2 {
            ui.weak("A treemap of one category column has no level below the first.");
        }
        grid(ui, "treemap_levels", |ui| {
            for (i, l) in s.per_level.iter_mut().enumerate().take(levels.saturating_sub(1)) {
                ui.label(format!("Level {}", i + 2));
                layout_order_row(ui, &format!("treemap_level{i}"), &mut l.layout, &mut l.order);
                ui.end_row();
            }
        });
    }
    ui.weak("Squarified layouts sort the rectangles by size and ignore the Order.");
}

/// An UpSet plot's Intersections tab (T507): the order, how many are shown (0: up to 40) and the colours (T511, T512).
fn upset_tab(ui: &mut egui::Ui, s: &mut SankeyStyle) {
    grid(ui, "upset_tab", |ui| {
        // T403: the set columns hold a membership mark per row, or a list of the members of each set.
        ui.label("Input");
        ui.vertical(|ui| {
            ui.radio_value(&mut s.upset_lists, false, "Members marked in each row");
            ui.radio_value(&mut s.upset_lists, true, "A list of members per column");
        });
        ui.end_row();
        ui.label("Order");
        egui::ComboBox::from_id_salt("upset_order").width(200.0).selected_text(upset_order_name(s.upset_sort)).show_ui(
            ui,
            |ui| {
                for sort in [UpSetSort::Size, UpSetSort::Degree, UpSetSort::Sets] {
                    ui.selectable_value(&mut s.upset_sort, sort, upset_order_name(sort));
                }
            },
        );
        ui.end_row();
        ui.label("Intersections Shown");
        ui.horizontal(|ui| {
            let mut all = s.upset_limit == 0;
            if ui.checkbox(&mut all, "All (up to 40)").changed() {
                s.upset_limit = if all { 0 } else { 10 };
            }
            if s.upset_limit != 0 {
                ui.add(DragValue::new(&mut s.upset_limit).range(1..=40).speed(1.0));
            }
        });
        ui.end_row();
    });
    ui.checkbox(&mut s.upset_axes, "Axes for the Bars");
    ui.checkbox(&mut s.upset_by_degree, "Colour by Number of Sets");
    ui.checkbox(&mut s.upset_by_set, "Colour by Set");
    ui.weak("The largest intersections are kept; the order arranges those shown.");
}

/// The name of an UpSet plot's order in the Intersections tab.
fn upset_order_name(sort: UpSetSort) -> &'static str {
    match sort {
        UpSetSort::Size => "By Size",
        UpSetSort::Degree => "By Number of Sets",
        UpSetSort::Sets => "By Set Order",
    }
}

/// A Sankey or alluvial diagram's Flow tab: each node's total after its name (T379), off by default.
fn sankey_flow_tab(ui: &mut egui::Ui, s: &mut SankeyStyle) {
    ui.checkbox(&mut s.flow_values, "Values of the nodes");
    ui.weak("Each name is followed by the node's total, the larger of its inflow and its outflow.");
}

/// A chord diagram's Ring tab: the ticks and values round the ring (T595, T598) on or off, the names along the
/// radius (T599) and arrow tips at the targets (T600).
fn chord_tab(ui: &mut egui::Ui, s: &mut SankeyStyle) {
    let mut on = !s.chord_no_ticks;
    if ui.checkbox(&mut on, "Ticks and values round the ring").changed() {
        s.chord_no_ticks = !on;
    }
    ui.checkbox(&mut s.chord_radial_names, "Names along the radius");
    ui.checkbox(&mut s.directed, "Arrow tips at the targets");
    ui.weak(
        "A tick at every step of flow along each arc, labelled with its value; off, the ring grows into their room.",
    );
}

/// A network plot's Network tab (T510): the arrows of the edges, from source to target. The rows A to B and B to A are
/// drawn apart when both are there (graphing spec 14.33).
fn network_tab(ui: &mut egui::Ui, s: &mut SankeyStyle) {
    ui.checkbox(&mut s.directed, "Directed (arrows)");
    ui.weak("Arrows from source to target; rows from A to B and from B to A are drawn apart.");
}

/// Origin's Plot Details Pie Geometry and Labels tabs of a sunburst plot (Rotation, Doughnut hole, label contents;
/// graphing spec 14.27), in one tab. The ring gap, the border and the order are Argos's.
fn sunburst_tab(ui: &mut egui::Ui, s: &mut SunburstStyle) {
    grid(ui, "sunburst_tab", |ui| {
        ui.label("Start Angle");
        ui.add(DragValue::new(&mut s.start_angle_deg).range(-360.0..=360.0).speed(1.0).suffix(" \u{b0}"));
        ui.end_row();
        ui.label("Hole");
        let mut pct = s.hole * 100.0;
        if ui.add(DragValue::new(&mut pct).range(0.0..=90.0).speed(0.5).suffix(" %")).changed() {
            s.hole = pct / 100.0;
        }
        ui.end_row();
        ui.label("Ring Gap");
        ui.add(DragValue::new(&mut s.ring_gap_pt).range(0.0..=20.0).speed(0.05).suffix(" pt"));
        ui.end_row();
        ui.label("Border Width");
        ui.add(DragValue::new(&mut s.border_pt).range(0.0..=10.0).speed(0.05).suffix(" pt"));
        ui.end_row();
        ui.label("Order");
        egui::ComboBox::from_id_salt("sunburst_order")
            .selected_text(match s.order {
                SunburstOrder::Worksheet => "Worksheet Order",
                SunburstOrder::BySize => "By Size",
            })
            .width(150.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut s.order, SunburstOrder::Worksheet, "Worksheet Order");
                ui.selectable_value(&mut s.order, SunburstOrder::BySize, "By Size");
            });
        ui.end_row();
    });
    ui.separator();
    ui.label("Labels");
    ui.checkbox(&mut s.show_names, "Names");
    ui.checkbox(&mut s.show_values, "Values");
    ui.weak("A label is left out when it does not fit its wedge.");
}

/// The Pie Geometry tab (T837): starting azimuth, view angle and thickness as Origin's tab of that name. Each value
/// shows the one in use; a typed value replaces the kind's own default (the measured slant and band of the 3D colour
/// pie, 270 degrees and 33 % for the others).
fn pie_geometry_tab(ui: &mut egui::Ui, kind: PlotKind, s: &mut PieStyle) {
    let three_d = kind == PlotKind::Pie3D;
    let (start_default, view_default) = if three_d { (32.4, 33.07) } else { (270.0, 90.0) };
    // The 3D pie shows the thickness that draws its measured band (33.2 % at its own slant, 33 once a view angle is set).
    let thickness_default =
        if three_d && s.view_angle_deg.is_none() { argos_plot::PIE_THICKNESS_3D_SHOWN } else { 33.0 };
    grid(ui, "pie_geometry_tab", |ui| {
        ui.label("Starting Azimuth");
        let mut v = s.start_azimuth_deg.unwrap_or(start_default);
        if ui.add(DragValue::new(&mut v).range(-360.0..=360.0).speed(1.0).suffix(" \u{b0}")).changed() {
            s.start_azimuth_deg = Some(v);
        }
        ui.end_row();
        ui.label("View Angle");
        let mut v = s.view_angle_deg.unwrap_or(view_default);
        if ui.add(DragValue::new(&mut v).range(10.0..=90.0).speed(0.5).suffix(" \u{b0}")).changed() {
            s.view_angle_deg = Some(v);
        }
        ui.end_row();
        ui.label("Thickness");
        let mut v = s.thickness_pct.unwrap_or(thickness_default);
        if ui.add(DragValue::new(&mut v).range(0.0..=100.0).speed(0.5).suffix(" %")).changed() {
            s.thickness_pct = Some(v);
        }
        ui.end_row();
    });
    ui.checkbox(&mut s.counter_clockwise, "Counter Clockwise");
    ui.weak("A view angle of 90 degrees draws the pie flat; a thickness of 0 draws no side band.");
}

/// The Labels tab (T837): the ticks of what each slice label shows. The labels are read from the sheet at each
/// drawing, so there is nothing to recalculate; an untouched pie keeps its percentage.
fn pie_labels_tab(ui: &mut egui::Ui, s: &mut PieStyle) {
    ui.checkbox(&mut s.label_value, "Value");
    ui.checkbox(&mut s.label_percent, "Percentage");
    ui.checkbox(&mut s.label_category, "Category");
    ui.weak("The ticked parts are written with commas, in the order category, value, percentage; with none ticked the slices have no labels.");
}

/// The Wedges tab (T837): one row per slice with its Explode check box, name, value and percentage, and the
/// Exploded Displacement below. The slices are the rows a pie draws ([`Project::pie_rows_sliced`]).
fn pie_wedges_tab(ui: &mut egui::Ui, graph: &mut Graph, l: usize, p: usize, project: &Project) {
    let Some(plot) = graph.layers.get(l).and_then(|layer| layer.plots.get(p)) else { return };
    let values = project.numeric(plot.y).unwrap_or(&[]);
    let rows = project.pie_rows_sliced(plot, graph.slicer_filter_in(project, l, p, plot.y));
    let names = plot.x.and_then(|x| project.column(x));
    let total: f64 = rows.iter().map(|&r| values[r]).sum();
    let mut style = plot.pie.clone();
    let before = style.clone();
    if rows.is_empty() {
        ui.weak("The pie has no slices: its Y column needs positive numbers.");
    }
    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
        grid(ui, "pie_wedges_tab", |ui| {
            ui.label("Explode");
            ui.label("Value");
            ui.label("Percentage");
            ui.end_row();
            for &r in &rows {
                let mut out = style.explode.contains(&r);
                // The check box carries the slice's name, so it can be found by it.
                let name = names.map_or_else(|| (r + 1).to_string(), |c| c.cell_text(r));
                if ui.checkbox(&mut out, name).changed() {
                    if out {
                        style.explode.push(r);
                        style.explode.sort_unstable();
                    } else {
                        style.explode.retain(|&x| x != r);
                    }
                }
                ui.label(format!("{}", values[r]));
                let share = if total > 0.0 { values[r] / total * 100.0 } else { 0.0 };
                ui.label(format!("{share:.2} %"));
                ui.end_row();
            }
        });
    });
    ui.separator();
    grid(ui, "pie_displacement_tab", |ui| {
        ui.label("Exploded Displacement (% of radius)");
        ui.add(DragValue::new(&mut style.displacement_pct).range(0.0..=100.0).speed(0.5).suffix(" %"));
        ui.end_row();
    });
    if style != before {
        graph.layers[l].plots[p].pie = style;
    }
}

/// The columns the Parallel tab offers: any column to group a Parallel Index by, only numeric ones to colour a
/// Parallel Plot (a text column would be ignored by the colour ramp).
fn color_choices(kind: PlotKind, columns: &[(ColumnId, String)], numeric: &[ColumnId]) -> Vec<(ColumnId, String)> {
    columns.iter().filter(|(c, _)| kind == PlotKind::ParallelIndex || numeric.contains(c)).cloned().collect()
}

/// Origin's Plot Details Parallel tab (Width, Transparency) with the Axes dialog's "Rescale Each Axis Independently"
/// and Argos's choice of the column that colours the lines (graphing spec 14.25). The parallel plots of the layer
/// share these settings.
fn parallel_tab(
    ui: &mut egui::Ui,
    s: &mut ParallelStyle,
    kind: PlotKind,
    columns: &[(ColumnId, String)],
    numeric: &[ColumnId],
) {
    ui.checkbox(&mut s.rescale_each_axis, "Rescale Each Axis Independently");
    grid(ui, "parallel_tab", |ui| {
        ui.label("Width");
        ui.add(DragValue::new(&mut s.width_pt).range(0.0..=20.0).speed(0.05).suffix(" pt"));
        ui.end_row();
        ui.label("Transparency (%)");
        ui.add(DragValue::new(&mut s.transparency_pct).range(0.0..=100.0).speed(0.5));
        ui.end_row();
        let (label, none) = if kind == PlotKind::ParallelIndex {
            ("Group Column", "None (one colour)")
        } else {
            ("Color Column", "None (plot colour)")
        };
        ui.label(label);
        let name = |id: Option<ColumnId>| {
            id.and_then(|c| columns.iter().find(|(x, _)| *x == c))
                .map(|(_, n)| n.clone())
                .unwrap_or_else(|| none.into())
        };
        egui::ComboBox::from_id_salt("parallel_color").selected_text(name(s.color)).width(260.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut s.color, None, none);
            for (c, n) in color_choices(kind, columns, numeric) {
                ui.selectable_value(&mut s.color, Some(c), n);
            }
        });
        ui.end_row();
    });
    if kind == PlotKind::ParallelIndex {
        ui.weak("Rows with the same text in the group column share a colour and a legend entry.");
    } else {
        ui.weak("A numeric column colours the lines through the colour ramp, with a colour scale beside the graph.");
    }
}

#[cfg(test)]
mod parallel_choice_tests {
    use super::*;

    #[test]
    fn a_parallel_plot_offers_only_numeric_colour_columns_and_a_parallel_index_any() {
        let cols: Vec<(ColumnId, String)> = (0..3u64).map(|i| (ColumnId(i), format!("c{i}"))).collect();
        let numeric = [ColumnId(1), ColumnId(2)];
        let ids = |k| color_choices(k, &cols, &numeric).into_iter().map(|(c, _)| c).collect::<Vec<_>>();
        assert_eq!(ids(PlotKind::Parallel), vec![ColumnId(1), ColumnId(2)]);
        assert_eq!(ids(PlotKind::ParallelIndex), vec![ColumnId(0), ColumnId(1), ColumnId(2)]);
    }
}

#[cfg(test)]
mod upset_tab_tests {
    use super::*;
    use argos_core::{ColumnData, Designation, WindowId};

    /// The tabs of a first plot of the given kind.
    fn plot_tabs(kind: PlotKind) -> Vec<DetailTab> {
        let mut p = Project::new();
        let book = p.add_workbook("b");
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let graph: WindowId = p.add_graph(argos_core::template::Template::Line);
        p.add_plot(graph, 0, y).unwrap();
        let g = p.graph_mut(graph).unwrap();
        g.layers[0].plots[0].kind = kind;
        tabs_for(Node::Plot(0, 0), g).into_iter().map(|t| t.0).collect()
    }

    #[test]
    fn only_an_upset_plot_has_the_intersections_tab() {
        assert!(plot_tabs(PlotKind::UpSet).contains(&DetailTab::UpSet));
        // The Chord and Sankey plots have their own tabs and no Intersections tab (T507).
        assert!(!plot_tabs(PlotKind::Chord).contains(&DetailTab::UpSet));
        assert!(!plot_tabs(PlotKind::Sankey).contains(&DetailTab::UpSet));
        assert!(!plot_tabs(PlotKind::Line).contains(&DetailTab::UpSet));
    }
}
