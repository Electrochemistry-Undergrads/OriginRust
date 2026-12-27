//! Plot Details > Distribution of a violin plot (T805, graphing spec 14.22), with Origin's names.

use super::graph_props::{color_button, grid};
use argos_core::graph::{Layer, PlotKind};
use argos_core::graph_style::RidgeBandwidth;
use argos_core::violin_style::{
    MAX_EXTEND_PCT, MAX_SCALE_PCT, ViolinScale, ViolinStyle, same_sheet, split_in_sheet, split_levels,
};
use argos_core::{ColumnId, Project};
use eframe::egui::{self, DragValue};

fn bandwidth_name(b: RidgeBandwidth) -> &'static str {
    match b {
        RidgeBandwidth::Scott => "Scott",
        RidgeBandwidth::Silverman => "Silverman",
        RidgeBandwidth::KSd(_) => "k*SD",
        RidgeBandwidth::Custom(_) => "Custom",
    }
}

/// The columns that can split the violin of Y column `y`: those of its sheet with exactly two values.
fn split_choices(project: &Project, y: ColumnId) -> Vec<(ColumnId, String)> {
    let Some((_, sheet, _)) = project.locate(y) else { return Vec::new() };
    sheet
        .columns
        .iter()
        .filter(|c| c.id != y && split_levels(c).is_some())
        .map(|c| (c.id, c.display_name().to_string()))
        .collect()
}

/// The tab of plot `p`. The violins of a layer share these settings, as they are scaled together.
pub(super) fn distribution_tab(ui: &mut egui::Ui, layer: &mut Layer, p: usize, project: &Project) {
    let Some(plot) = layer.plots.get(p) else { return };
    let half = plot.kind == PlotKind::HalfViolin;
    let y = plot.y;
    let before = plot.decor.violin.clone();
    let mut s = before.clone();
    grid(ui, "violin_distribution", |ui| {
        ui.label("Curve Type");
        ui.label("Kernel Smooth");
        ui.end_row();
        bandwidth_rows(ui, &mut s);
        let label = ui.label("Extend (%bandwidth)").id;
        ui.add(DragValue::new(&mut s.extend_pct).range(0.0..=MAX_EXTEND_PCT).speed(1.0)).labelled_by(label);
        ui.end_row();
        ui.label("Scale");
        egui::ComboBox::from_id_salt("violin_scale").selected_text(s.scale.label()).show_ui(ui, |ui| {
            for v in ViolinScale::ALL {
                ui.selectable_value(&mut s.scale, v, v.label());
            }
        });
        ui.end_row();
        let label = ui.label("Scale to Maximum(%)").id;
        ui.add(DragValue::new(&mut s.scale_max_pct).range(1.0..=MAX_SCALE_PCT).speed(1.0)).labelled_by(label);
        ui.end_row();
        let label = ui.label("Inner Split by (2 Levels Only)").id;
        ui.add_enabled_ui(!half, |ui| {
            // The name of the chosen column only: the candidates (a scan of every column) are made when the list opens.
            let text = match s.split_by {
                None => "None".to_string(),
                Some(id) => match split_in_sheet(project, y, Some(id)).and_then(|id| project.column(id)) {
                    Some(c) if split_levels(c).is_some() => c.display_name().to_string(),
                    Some(_) => "(not two levels)".to_string(),
                    None => "(not in this sheet)".to_string(),
                },
            };
            let list = egui::ComboBox::from_id_salt("violin_split").selected_text(text).show_ui(ui, |ui| {
                ui.selectable_value(&mut s.split_by, None, "None");
                for (id, name) in split_choices(project, y) {
                    ui.selectable_value(&mut s.split_by, Some(id), name);
                }
            });
            list.response.labelled_by(label);
        });
        ui.end_row();
    });
    let split = !half && s.split_by.is_some();
    ui.add_enabled_ui(split, |ui| {
        ui.checkbox(&mut s.scale_within_plot, "Scale within Plot/Panel");
        grid(ui, "violin_split_colors", |ui| {
            for (name, color) in ["First Level Color", "Second Level Color"].into_iter().zip(&mut s.split_colors) {
                ui.label(name);
                color_button(ui, color);
                ui.end_row();
            }
        });
    });
    if s != before {
        // A changed split column, None included, goes to the violins of this sheet only: those of another sheet have
        // rows of their own and keep their choice.
        let split_changed = s.split_by != before.split_by;
        for q in layer.plots.iter_mut().filter(|q| q.kind.is_violin()) {
            let mut style = s.clone();
            style.split_by =
                if split_changed && same_sheet(project, y, q.y) { s.split_by } else { q.decor.violin.split_by };
            q.decor.violin = style;
        }
    }
}

fn bandwidth_rows(ui: &mut egui::Ui, s: &mut ViolinStyle) {
    ui.label("Bandwidth");
    egui::ComboBox::from_id_salt("violin_bandwidth").selected_text(bandwidth_name(s.bandwidth)).show_ui(ui, |ui| {
        for b in
            [RidgeBandwidth::Scott, RidgeBandwidth::Silverman, RidgeBandwidth::KSd(1.0), RidgeBandwidth::Custom(1.0)]
        {
            let same = std::mem::discriminant(&b) == std::mem::discriminant(&s.bandwidth);
            if ui.selectable_label(same, bandwidth_name(b)).clicked() && !same {
                s.bandwidth = b;
            }
        }
    });
    ui.end_row();
    match &mut s.bandwidth {
        RidgeBandwidth::KSd(k) => {
            ui.label("k");
            ui.add(DragValue::new(k).range(1e-6..=1e6).speed(0.01));
            ui.end_row();
        }
        RidgeBandwidth::Custom(h) => {
            ui.label("Custom Bandwidth");
            ui.add(DragValue::new(h).range(1e-12..=1e12).speed(0.01));
            ui.end_row();
        }
        _ => {}
    }
}
