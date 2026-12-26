//! The option controls of Analysis > Mathematics > Average/Merge Multiple Curves and Intersect. (Polygon
//! Area has no options.) The window frame is the shared one of `analysis.rs`.

use argos_core::analysis::{
    AVERAGE_TOLERANCE, AverageMethod, AverageSpec, CommonX, IntersectSpec, MergeSort, Tool, XRange,
};
use eframe::egui::{self, DragValue};

/// Origin's Averaged X choices, and Argos's "X values of one curve".
const X_MODES: [&str; 6] =
    ["Same as Source X", "Common X Range", "Full X Range", "Custom", "Follow Curve Trace", "X values of one curve"];
const SAME: usize = 0;
const COMMON: usize = 1;
const FULL: usize = 2;
const CUSTOM: usize = 3;
const TRACE: usize = 4;
const ONE_CURVE: usize = 5;

const SORTS: [(&str, MergeSort); 3] =
    [("None", MergeSort::None), ("Ascending", MergeSort::Ascending), ("Descending", MergeSort::Descending)];

/// What the three tools keep between frames.
pub struct CurveOptions {
    pub average: AverageSpec,
    /// Origin's Method: Merge instead of Average.
    merge: bool,
    sort: MergeSort,
    /// An index into [`X_MODES`]; Origin's default is Full X Range.
    x_mode: usize,
    /// Origin's Auto number of points (five times the mean number of points per curve, at most 1000).
    auto_points: bool,
    points: usize,
    /// 1-based number of the reference curve among the input columns.
    reference: usize,
    /// Custom: X Minimum and X Maximum, each with Origin's Auto box.
    auto_min: bool,
    auto_max: bool,
    x_min: f64,
    x_max: f64,
    /// Tolerance for Common X Values, as typed.
    tolerance: String,
    pub intersect: IntersectSpec,
}

impl Default for CurveOptions {
    fn default() -> Self {
        CurveOptions {
            average: AverageSpec::default(),
            merge: false,
            sort: MergeSort::default(),
            x_mode: FULL,
            auto_points: true,
            points: 100,
            reference: 1,
            auto_min: true,
            auto_max: true,
            x_min: 0.0,
            x_max: 1.0,
            tolerance: format!("{AVERAGE_TOLERANCE:e}"),
            intersect: IntersectSpec::default(),
        }
    }
}

impl CurveOptions {
    pub fn average_tool(&self) -> Result<Tool, String> {
        let mut spec = self.average;
        if self.merge {
            spec.merge = Some(self.sort);
            return Ok(Tool::AverageCurves(spec));
        }
        let evenly = if self.auto_points { CommonX::Auto } else { CommonX::Evenly(self.points) };
        let (x, range) = match self.x_mode {
            SAME => (CommonX::Points, XRange::Intersection),
            COMMON => (evenly, XRange::Intersection),
            CUSTOM => (evenly, XRange::Custom),
            TRACE => (CommonX::Trace((!self.auto_points).then_some(self.points)), XRange::Full),
            ONE_CURVE => (CommonX::Reference(self.reference.saturating_sub(1)), XRange::Intersection),
            _ => (evenly, XRange::Full),
        };
        spec.options.x = x;
        spec.options.range = range;
        if self.x_mode == CUSTOM {
            spec.options.x_min = (!self.auto_min).then_some(self.x_min);
            spec.options.x_max = (!self.auto_max).then_some(self.x_max);
        }
        if self.x_mode == SAME {
            spec.options.tolerance = self
                .tolerance
                .trim()
                .parse()
                .map_err(|_| format!("\"{}\" is not a number for the tolerance", self.tolerance.trim()))?;
        }
        Ok(Tool::AverageCurves(spec))
    }

    /// What the window says it writes.
    pub fn output_text(&self) -> &'static str {
        if self.merge {
            "The X and Y of the merged curve in a new sheet"
        } else {
            "X, the mean and the ticked columns in a new sheet"
        }
    }

    pub fn intersect_tool(&self) -> Tool {
        Tool::Intersect(self.intersect)
    }

    pub fn average_ui(&mut self, ui: &mut egui::Ui, curves: usize) {
        egui::Grid::new("avecurves").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
            ui.label("Method");
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.merge, false, "Average");
                ui.radio_value(&mut self.merge, true, "Merge");
            });
            ui.end_row();
            if self.merge {
                ui.label("Sort X");
                egui::ComboBox::from_id_salt("avecurves_sort")
                    .selected_text(SORTS.iter().find(|s| s.1 == self.sort).map_or("", |s| s.0))
                    .show_ui(ui, |ui| {
                        for (name, sort) in SORTS {
                            ui.selectable_value(&mut self.sort, sort, name);
                        }
                    });
                ui.end_row();
            } else {
                self.average_rows(ui, curves);
            }
        });
        ui.weak(match self.x_mode {
            _ if self.merge => "The points of all curves are joined into one curve.",
            SAME => "Curves that share their X values are averaged row by row.",
            FULL => "Evenly spaced X from the smallest to the largest X of all curves; each curve is continued past its ends.",
            CUSTOM => "Evenly spaced X between your limits; each curve is continued past its ends.",
            TRACE => "Each curve is resampled along its own path; X and Y are averaged point by point. For loops, \
                      start all curves at the same place and in the same direction. Neighbouring points with \
                      the same X or the same Y are first replaced by their mean, so a flat start or end is shortened.",
            _ => "Each curve's X must rise or fall all the way: choose the rows of one sweep.",
        });
    }

    /// The rows of the Method Average.
    fn average_rows(&mut self, ui: &mut egui::Ui, curves: usize) {
        ui.label("Averaged X");
        egui::ComboBox::from_id_salt("avecurves_x").selected_text(X_MODES[self.x_mode]).show_ui(ui, |ui| {
            for (i, name) in X_MODES.iter().enumerate() {
                ui.selectable_value(&mut self.x_mode, i, *name);
            }
        });
        ui.end_row();
        match self.x_mode {
            SAME => {
                let label = ui.label("Tolerance for Common X Values").id;
                ui.add(egui::TextEdit::singleline(&mut self.tolerance).desired_width(80.0)).labelled_by(label);
                ui.end_row();
            }
            ONE_CURVE => {
                ui.label("Reference curve");
                ui.add(DragValue::new(&mut self.reference).range(1..=curves.max(1)));
                ui.end_row();
            }
            _ => {
                ui.label("Number of Points");
                ui.horizontal(|ui| {
                    ui.add_enabled(!self.auto_points, DragValue::new(&mut self.points).range(2..=10_000_000));
                    ui.checkbox(&mut self.auto_points, "Auto");
                });
                ui.end_row();
            }
        }
        if self.x_mode == CUSTOM {
            for (label, auto, value) in
                [("X Minimum", &mut self.auto_min, &mut self.x_min), ("X Maximum", &mut self.auto_max, &mut self.x_max)]
            {
                let id = ui.label(label).id;
                ui.horizontal(|ui| {
                    ui.add_enabled(!*auto, DragValue::new(value).speed(0.01)).labelled_by(id);
                    ui.checkbox(auto, format!("Auto {label}"));
                });
                ui.end_row();
            }
        }
        // Follow Curve Trace has no Akima spline.
        if self.x_mode == TRACE && self.average.options.method == AverageMethod::Akima {
            self.average.options.method = AverageMethod::Linear;
        }
        ui.label("Interpolate");
        let methods = [
            (AverageMethod::Linear, "Linear"),
            (AverageMethod::CubicSpline, "Spline"),
            (AverageMethod::BSpline, "B-Spline"),
            (AverageMethod::Akima, "Akima Spline"),
        ];
        let offered = if self.x_mode == TRACE { 3 } else { methods.len() };
        egui::ComboBox::from_id_salt("avecurves_interp")
            .selected_text(methods.iter().find(|m| m.0 == self.average.options.method).map_or("", |m| m.1))
            .show_ui(ui, |ui| {
                for (method, name) in &methods[..offered] {
                    ui.selectable_value(&mut self.average.options.method, *method, *name);
                }
            });
        ui.end_row();
        ui.label("Output");
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.average.sd, "Std Dev");
            ui.checkbox(&mut self.average.se, "Std Err");
            ui.checkbox(&mut self.average.count, "N");
            ui.checkbox(&mut self.average.min, "Minimum");
            ui.checkbox(&mut self.average.max, "Maximum");
            ui.checkbox(&mut self.average.sd2, "SD times 2");
            ui.checkbox(&mut self.average.sd3, "SD times 3");
        });
        ui.end_row();
    }

    pub fn intersect_ui(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(
            &mut self.intersect.include_touching,
            "Also list the points where the curves touch without crossing",
        );
        ui.weak("Choose exactly two columns. Each curve is a line through its points in row order.");
    }
}
