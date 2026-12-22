//! CLI plot arguments converted to shared operation specifications.
use crate as argos_ops;
use crate::args::{AxisColors, PanelLinkArg, PanelOrderArg, PlotArgs, StyleArgs};
use crate::plot::{PanelsSpec, PlotSpec, Style};

pub fn style_spec(s: &StyleArgs) -> Style {
    Style {
        x_title: s.x_title.clone(),
        y_title: s.y_title.clone(),
        x_min: s.x_min,
        x_max: s.x_max,
        y_min: s.y_min,
        y_max: s.y_max,
        x_step: s.x_step,
        y_step: s.y_step,
        y2_title: s.y2_title.clone(),
        y2_min: s.y2_min,
        y2_max: s.y2_max,
        y2_step: s.y2_step,
        axis_colors: s.axis_colors.map(|m| match m {
            AxisColors::Plot => argos_ops::plot::AxisColors::Plot,
            AxisColors::Fixed => argos_ops::plot::AxisColors::Fixed,
        }),
        width: s.width,
        height: s.height,
        line_width: s.line_width,
        sort_x: s.sort_x,
        trendline: s.trendline.clone(),
        no_trendline_label: s.no_trendline_label,
        colors: s.colors.clone(),
        color_list: s.color_list.clone(),
        labels: s.labels.clone(),
        no_legend: s.no_legend,
        stack: s.stack.clone(),
        offsets: s.offsets.clone(),
        waterfall: s.waterfall.clone(),
        no_y_tick_labels: s.no_y_tick_labels,
        no_y_ticks: s.no_y_ticks,
        x_labels: s.x_labels.clone(),
        x_label_angle: s.x_label_angle,
        bar_gap: s.bar_gap,
        bar_overlap: s.bar_overlap,
        hex_bins: s.hex_bins,
        treemap_layout: s.treemap_layout.clone(),
        treemap_order: s.treemap_order.clone(),
        treemap_depth: s.treemap_depth,
        treemap_gap: s.treemap_gap,
        group_error: s.group_error.clone(),
        interval_error: s.interval_error.clone(),
        interval_level: s.interval_level,
        matrix_display: s.matrix_display.clone(),
        matrix_diagonal: s.matrix_diagonal.clone(),
        matrix_gap: s.matrix_gap,
        matrix_names: s.matrix_no_names.then_some(false),
        sunburst_start: s.sunburst_start,
        sunburst_hole: s.sunburst_hole,
        sunburst_gap: s.sunburst_gap,
        sunburst_labels: s.sunburst_labels.clone(),
        sunburst_order: s.sunburst_order.clone(),
        label: s.label.clone(),
        draw: s.draw.clone(),
        slope: s.slope.clone(),
        vline: s.vline.clone(),
        hline: s.hline.clone(),
    }
}

pub fn plot_spec(a: &PlotArgs) -> PlotSpec {
    PlotSpec {
        template: a.template.clone(),
        color_scale: a.color_scale,
        y: a.y.clone(),
        y2: a.y2.clone(),
        book: a.book.clone(),
        sheet: a.sheet.clone(),
        graph: a.graph.clone(),
        panels: a.panels.as_ref().map(|shape| PanelsSpec {
            shape: shape.clone(),
            panel_y: a.panel_y.clone(),
            per_panel: a.per_panel.clone(),
            gap: a.panel_gap.clone(),
            margins: a.panel_margins.clone(),
            order: a.panel_order.map(|o| match o {
                PanelOrderArg::BottomUp => argos_ops::plot::PanelOrderSetting::BottomUp,
                PanelOrderArg::TopDown => argos_ops::plot::PanelOrderSetting::TopDown,
            }),
            link: a.panel_link.map(|l| match l {
                PanelLinkArg::X => argos_ops::plot::PanelLinkSetting::X,
                PanelLinkArg::Y => argos_ops::plot::PanelLinkSetting::Y,
                PanelLinkArg::Xy => argos_ops::plot::PanelLinkSetting::Xy,
                PanelLinkArg::None => argos_ops::plot::PanelLinkSetting::None,
            }),
        }),
        overlay: a.inputs.len() > 1,
        overlay_books: Vec::new(),
        group: a.group.clone(),
        matrix: a.matrix,
        upset_sort: match a.upset_sort.as_str() {
            "degree" => argos_core::graph::UpSetSort::Degree,
            "sets" => argos_core::graph::UpSetSort::Sets,
            _ => argos_core::graph::UpSetSort::Size,
        },
        upset_limit: a.upset_limit,
        directed: a.directed,
        upset_by_degree: a.upset_color_degree,
        upset_by_set: a.upset_color_sets,
        chord_no_ticks: a.chord_no_ticks,
        chord_radial_names: a.chord_radial_names,
        effect: a.effect.clone(),
        style: style_spec(&a.style),
        templates_dir: user_templates_dir(a),
    }
}

/// The user template folder of a command-line request (never of an MCP one: see `PlotSpec::templates_dir`).
fn user_templates_dir(a: &PlotArgs) -> Option<std::path::PathBuf> {
    crate::plot::templates_dir(a.templates_dir.as_deref())
}
