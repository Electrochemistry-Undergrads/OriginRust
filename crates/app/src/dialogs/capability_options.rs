//! The model, the estimates and the definitions in Statistics > Statistical Process Control > Process Capability
//! (T365, T775). The limits and the graph are in `multivariate_options.rs`.

use argos_core::analysis::{BetweenSigma, CapModel, CapabilitySpec, NonnormalMethod, WithinSigma};
use eframe::egui;

/// A check box with a number beside it while it is on.
fn optional(ui: &mut egui::Ui, name: &str, value: &mut Option<f64>, start: impl FnOnce() -> f64, speed: f64) {
    ui.horizontal(|ui| {
        let mut on = value.is_some();
        if ui.checkbox(&mut on, name).changed() {
            *value = on.then(start);
        }
        if let Some(v) = value {
            ui.add(egui::DragValue::new(v).speed(speed));
        }
    });
}

/// The choice of the within deviation: a method that does not go with the subgroups becomes the automatic one.
fn within_sigma(ui: &mut egui::Ui, s: &mut CapabilitySpec) {
    let grouped = s.subgroup >= 2 || s.subgroup_column;
    let o = &mut s.options;
    let all = [
        (WithinSigma::Auto, if grouped { "Automatic (pooled)" } else { "Automatic (moving range)" }, true),
        (WithinSigma::Pooled, "Pooled SD", grouped),
        (WithinSigma::Ranges, if grouped { "R bar / d2" } else { "Mean moving range" }, true),
        (WithinSigma::Sbar, "S bar / c4", grouped),
        (WithinSigma::MedianRange, "Median moving range", !grouped),
        (WithinSigma::Mssd, "Mean squared successive difference", !grouped),
    ];
    if !all.iter().any(|(m, _, fits)| *m == o.within && *fits) {
        o.within = WithinSigma::Auto;
    }
    let shown = all.iter().find(|(m, ..)| *m == o.within).map_or("", |(_, name, _)| name);
    ui.horizontal(|ui| {
        let label = ui.label("Within sigma");
        egui::ComboBox::from_id_salt("capability_within")
            .width(230.0)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (method, name, fits) in all {
                    if fits {
                        ui.selectable_value(&mut o.within, method, name);
                    }
                }
            })
            .response
            .labelled_by(label.id);
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut o.unbias_within, "Unbiasing constant within");
        ui.checkbox(&mut o.unbias_overall, "Unbiasing constant overall");
    });
    if grouped {
        ui.horizontal(|ui| {
            let mut on = o.between.is_some();
            if ui.checkbox(&mut on, "Between/within analysis").changed() {
                o.between = on.then(BetweenSigma::default);
            }
            if let Some(b) = &mut o.between {
                ui.radio_value(b, BetweenSigma::Ranges, "Moving range of means");
                ui.radio_value(b, BetweenSigma::MedianRange, "Median");
                ui.radio_value(b, BetweenSigma::Mssd, "MSSD");
            }
        });
    } else {
        o.between = None;
    }
    if !grouped || o.between.is_some() {
        ui.horizontal(|ui| {
            let label = ui.label("Moving range length");
            ui.add(egui::DragValue::new(&mut o.moving_range).range(2..=25)).labelled_by(label.id);
        });
    }
}

/// The model, and the choices that go with it.
pub(super) fn options(ui: &mut egui::Ui, s: &mut CapabilitySpec) {
    ui.horizontal(|ui| {
        ui.label("Model");
        ui.radio_value(&mut s.model, CapModel::Normal, "Normal");
        ui.radio_value(&mut s.model, CapModel::Lognormal, "Lognormal");
        ui.radio_value(&mut s.model, CapModel::Weibull, "Weibull");
        ui.radio_value(&mut s.model, CapModel::BoxCox, "Box-Cox");
        ui.radio_value(&mut s.model, CapModel::Johnson, "Johnson");
    });
    if s.model != CapModel::Normal {
        // Their boxes go away with the normal model, and the other models refuse them.
        (s.options.mean, s.options.sigma) = (None, None);
    }
    if s.model == CapModel::BoxCox {
        ui.horizontal(|ui| {
            let mut given = s.options.lambda.is_some();
            if ui.checkbox(&mut given, "Lambda (else the best one)").changed() {
                s.options.lambda = given.then_some(0.5);
            }
            if let Some(l) = &mut s.options.lambda {
                ui.add(egui::DragValue::new(l).speed(0.01).range(-5.0..=5.0));
            } else {
                ui.checkbox(&mut s.options.round_lambda, "Round to a multiple of 0.5");
            }
        });
    } else {
        s.options.lambda = None;
    }
    if matches!(s.model, CapModel::Lognormal | CapModel::Weibull) {
        ui.horizontal(|ui| {
            ui.label("Method");
            ui.radio_value(&mut s.options.nonnormal, NonnormalMethod::ZScore, "Z-score");
            ui.radio_value(&mut s.options.nonnormal, NonnormalMethod::Iso, "ISO (percentiles)");
        });
        return;
    }
    let middle = match (s.lsl, s.usl) {
        (Some(l), Some(u)) => l + (u - l) / 2.0,
        _ => 0.0,
    };
    optional(ui, "Target (Cpm, CCpk)", &mut s.options.target, || middle, 0.01);
    ui.horizontal(|ui| {
        ui.add_enabled_ui(!s.subgroup_column, |ui| {
            ui.label("Subgroup size (1: single values)");
            ui.add(egui::DragValue::new(&mut s.subgroup).range(1..=1000));
        });
    });
    // T587: subgroups from an ID column.
    ui.checkbox(&mut s.subgroup_column, "Last column: subgroup IDs (consecutive equal IDs)");
    within_sigma(ui, s);
    if s.model == CapModel::Normal {
        optional(ui, "Known mean", &mut s.options.mean, || middle, 0.01);
        optional(ui, "Known within sigma", &mut s.options.sigma, || 1.0, 0.001);
    }
    ui.horizontal(|ui| {
        let label = ui.label("Tolerance (number of sigmas)");
        ui.add(egui::DragValue::new(&mut s.options.tolerance).speed(0.1).range(0.1..=100.0)).labelled_by(label.id);
    });
    ui.horizontal(|ui| {
        ui.label("Confidence level of the intervals");
        let mut pct = s.options.confidence * 100.0;
        if ui.add(egui::DragValue::new(&mut pct).speed(0.1).range(50.0..=99.99).suffix(" %")).changed() {
            s.options.confidence = pct / 100.0;
        }
        // T525: one-sided bounds.
        ui.checkbox(&mut s.options.one_sided, "One-sided bounds");
    });
}
