//! The choice of the study and its options in Statistics > Statistical Process Control > Gage Study (T795). The
//! columns are the chosen ones: part, operator, measurement (crossed or nested), measurements (Type 1), part,
//! reference, measurement (linearity). The numerics are in `argos_core::analysis::gage` and `docs/spec/statistics.md`,
//! section 60.

use argos_core::analysis::{GageKind, GageSpec};
use eframe::egui;

/// A check box with a number beside it while it is on.
fn optional(ui: &mut egui::Ui, name: &str, value: &mut Option<f64>, start: f64, speed: f64) {
    ui.horizontal(|ui| {
        let mut on = value.is_some();
        if ui.checkbox(&mut on, name).changed() {
            *value = on.then_some(start);
        }
        if let Some(v) = value {
            ui.add(egui::DragValue::new(v).speed(speed));
        }
    });
}

/// The kind of study, and the options that the kind uses.
pub(super) fn options(ui: &mut egui::Ui, s: &mut GageSpec) {
    let kinds = [
        (GageKind::Crossed, "Crossed, by ANOVA"),
        (GageKind::CrossedXbarR, "Crossed, by Xbar and R"),
        (GageKind::Nested, "Nested (each operator measures its own parts)"),
        (GageKind::Type1, "Type 1 (one reference, measurements only)"),
        (GageKind::Linearity, "Linearity and bias (part, reference, measurement)"),
    ];
    let shown = kinds.iter().find(|(k, _)| *k == s.kind).map_or("", |(_, name)| name);
    ui.horizontal(|ui| {
        let label = ui.label("Type");
        egui::ComboBox::from_id_salt("gage_kind")
            .width(300.0)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (kind, name) in kinds {
                    ui.selectable_value(&mut s.kind, kind, name);
                }
            })
            .response
            .labelled_by(label.id);
    });
    ui.label(match s.kind {
        GageKind::Crossed | GageKind::CrossedXbarR => {
            "Columns: part, operator, measurement. Every part is measured by every operator, the same number of times."
        }
        GageKind::Nested => "Columns: part, operator, measurement. Each operator measures different parts.",
        GageKind::Type1 => "Columns: measurements of one reference part.",
        GageKind::Linearity => "Columns: part, reference value, measurement. Each part is measured at its reference.",
    });
    // The options each kind uses: the linearity study takes its process variation instead of a multiplier and a
    // tolerance, and the historical SD is the sigma of the crossed and nested tables only.
    let gage_r_and_r = matches!(s.kind, GageKind::Crossed | GageKind::CrossedXbarR | GageKind::Nested);
    if s.kind != GageKind::Linearity {
        ui.horizontal(|ui| {
            let label = ui.label("Study variation multiplier (K)");
            ui.add(egui::DragValue::new(&mut s.study_k).speed(0.1).range(0.1..=20.0)).labelled_by(label.id);
        });
        optional(ui, "Tolerance", &mut s.tolerance, 1.0, 0.01);
    }
    if gage_r_and_r {
        optional(ui, "Historical standard deviation", &mut s.historical_sd, 1.0, 0.01);
    }
    if s.kind == GageKind::Crossed {
        // Only the crossed ANOVA tests the interaction; Xbar and R and the nested study have none.
        ui.horizontal(|ui| {
            let label = ui.label("Significance level of the interaction");
            ui.add(egui::DragValue::new(&mut s.alpha).speed(0.01).range(0.001..=0.5)).labelled_by(label.id);
        });
    }
    ui.checkbox(&mut s.graph, "Draw the graphs of the study");
    if s.kind == GageKind::Type1 {
        ui.horizontal(|ui| {
            let label = ui.label("Reference value");
            ui.add(egui::DragValue::new(&mut s.reference).speed(0.01)).labelled_by(label.id);
        });
        ui.horizontal(|ui| {
            let label = ui.label("Percent of the tolerance (K%)");
            ui.add(egui::DragValue::new(&mut s.k_percent).speed(0.1).range(1.0..=100.0)).labelled_by(label.id);
        });
        optional(ui, "Resolution", &mut s.resolution, 0.001, 0.0001);
    }
    if s.kind == GageKind::Linearity {
        optional(ui, "Process variation", &mut s.process_variation, 1.0, 0.01);
        ui.checkbox(&mut s.range_method, "Repeatability from the sample ranges (d2*)");
    }
}
