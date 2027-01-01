//! The Peak Analyzer's settings of T800: how peaks are integrated and which quantities are written (Integrate Peaks
//! page), the preset bounds of a fit (Find Peaks page), the function and the properties of the fitted peaks (Fit
//! Peaks page). See docs/spec/analysis-tools.md 11.1 and 11.2.

use argos_core::analysis::{IntegralSpec, LimitMode, PeakBounds, PeakChainSpec, PeakProperties, PeakShape};
use eframe::egui::{self, DragValue};

/// Integration Window Width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Window {
    Auto,
    Fixed,
    AnchorPoints,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BoundsBy {
    None,
    Difference,
    Percentage,
}

impl BoundsBy {
    fn name(self) -> &'static str {
        match self {
            BoundsBy::None => "None",
            BoundsBy::Difference => "By Difference",
            BoundsBy::Percentage => "By Percentage",
        }
    }
}

/// A tick with a number beside it.
#[derive(Debug, Clone, Copy)]
struct Ticked {
    on: bool,
    value: f64,
}

impl Ticked {
    fn get(self) -> Option<f64> {
        self.on.then_some(self.value)
    }
}

#[derive(Debug, Clone, Copy)]
struct Bound {
    on: bool,
    lower: f64,
    upper: f64,
}

pub(super) struct PeakResultsForm {
    /// Off: only the first `first` peaks are integrated.
    all_peaks: bool,
    first: usize,
    window: Window,
    left: f64,
    right: f64,
    same: bool,
    /// Origin has no such mode: only the upper half of each peak.
    half_height: bool,
    integral: IntegralSpec,
    /// The ticks; the three with a number are below.
    properties: PeakProperties,
    width_at: Ticked,
    area_above: Ticked,
    area_to: Ticked,
    parameters: bool,
    bounds_by: BoundsBy,
    /// Centre, width, height or area.
    bounds: [Bound; 3],
}

impl Default for PeakResultsForm {
    fn default() -> Self {
        PeakResultsForm {
            all_peaks: true,
            first: 1,
            window: Window::Auto,
            left: 1.0,
            right: 1.0,
            same: true,
            half_height: false,
            integral: IntegralSpec::default(),
            properties: PeakProperties::default(),
            width_at: Ticked { on: false, value: 10.0 },
            area_above: Ticked { on: false, value: 10.0 },
            area_to: Ticked { on: false, value: 0.0 },
            parameters: false,
            bounds_by: BoundsBy::None,
            bounds: [Bound { on: false, lower: 1.0, upper: 1.0 }; 3],
        }
    }
}

/// A number whose drag speed follows its size.
fn number(value: &mut f64, range: std::ops::RangeInclusive<f64>) -> DragValue<'_> {
    let speed = (value.abs() * 0.01).max(0.001);
    DragValue::new(value).speed(speed).range(range)
}

/// A list of the 28 functions of the Peak Analyzer.
pub(super) fn shape_items(ui: &mut egui::Ui, mut item: impl FnMut(&mut egui::Ui, PeakShape)) {
    for s in PeakShape::ALL {
        item(ui, s);
    }
}

impl PeakResultsForm {
    /// The Integrate Peaks page. `baseline`: there is a baseline other than Y = 0; `anchors`: it is made from
    /// anchor points.
    pub(super) fn integrate_page(&mut self, ui: &mut egui::Ui, baseline: bool, anchors: bool) {
        if baseline {
            ui.horizontal(|ui| {
                ui.label("Integrate From");
                ui.radio_value(&mut self.integral.from_zero, false, "Baseline");
                ui.radio_value(&mut self.integral.from_zero, true, "Y=0");
            });
        }
        ui.horizontal(|ui| {
            let name = ui.label("Number of Ranges to Integrate");
            ui.add_enabled(!self.all_peaks, DragValue::new(&mut self.first).range(1..=10_000)).labelled_by(name.id);
            ui.checkbox(&mut self.all_peaks, "All Peaks").on_hover_text("Off: only the first peaks, by row");
        });
        ui.horizontal_top(|ui| {
            ui.label("Integration Window Width");
            ui.vertical(|ui| {
                ui.radio_value(&mut self.window, Window::Auto, "Auto");
                ui.radio_value(&mut self.window, Window::Fixed, "Fix Width For All Peaks");
                if self.window == Window::Fixed {
                    ui.indent("pa_fixed_width", |ui| {
                        ui.horizontal(|ui| {
                            let name = ui.label("Left Half Width");
                            ui.add(number(&mut self.left, 0.0..=f64::MAX)).labelled_by(name.id);
                            ui.checkbox(&mut self.same, "Same");
                        });
                        if self.same {
                            self.right = self.left;
                        }
                        ui.horizontal(|ui| {
                            let name = ui.label("Right Half Width");
                            ui.add_enabled(!self.same, number(&mut self.right, 0.0..=f64::MAX)).labelled_by(name.id);
                        });
                    });
                }
                ui.add_enabled_ui(anchors || self.window == Window::AnchorPoints, |ui| {
                    ui.radio_value(&mut self.window, Window::AnchorPoints, "Width by Anchor Points")
                        .on_disabled_hover_text("Needs the User Defined baseline mode");
                });
                ui.add_enabled(
                    self.window == Window::Auto,
                    egui::Checkbox::new(
                        &mut self.half_height,
                        "Integrate only the upper half of each peak (Argos's own)",
                    ),
                );
            });
        });
        ui.weak(
            "Quantities: Peak Area, Percent Area (of the whole curve's area), Row Index, Beginning X, \
             Ending X, Peak Center, Peak Height, FWHM.",
        );
        ui.horizontal_wrapped(|ui| {
            ui.label("Also");
            ui.checkbox(&mut self.integral.curve_area, "Curve Area");
            ui.checkbox(&mut self.integral.left_half, "Left Half Width");
            ui.checkbox(&mut self.integral.right_half, "Right Half Width");
            ui.checkbox(&mut self.integral.centroid, "Peak Centroid");
        });
    }

    /// The Peak Fitting Bounds group of the Find Peaks page (Goal: Fit Peaks).
    pub(super) fn bounds_group(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.label(egui::RichText::new("Peak Fitting Bounds").strong());
        ui.horizontal(|ui| {
            let name = ui.label("Preset Bounds by");
            let list = egui::ComboBox::from_id_salt("pa_bounds_by").selected_text(self.bounds_by.name());
            let list = list.show_ui(ui, |ui| {
                for by in [BoundsBy::None, BoundsBy::Difference, BoundsBy::Percentage] {
                    ui.selectable_value(&mut self.bounds_by, by, by.name());
                }
            });
            list.response.labelled_by(name.id);
        });
        if self.bounds_by == BoundsBy::None {
            return;
        }
        let unit = if self.bounds_by == BoundsBy::Percentage { "(%)" } else { "" };
        egui::Grid::new("pa_bounds").num_columns(3).spacing([14.0, 6.0]).show(ui, |ui| {
            ui.label("");
            ui.label("Lower");
            ui.label("Upper");
            ui.end_row();
            for (b, name) in self.bounds.iter_mut().zip(["Center", "Width", "Height(Area)"]) {
                let tick = ui.checkbox(&mut b.on, format!("{name}{unit}"));
                ui.add_enabled(b.on, number(&mut b.lower, 0.0..=f64::MAX)).labelled_by(tick.id);
                ui.add_enabled(b.on, number(&mut b.upper, 0.0..=f64::MAX)).labelled_by(tick.id);
                ui.end_row();
            }
        });
        ui.weak("How far each fitted peak may move below and above the values it starts with.");
    }

    /// The properties of the fitted peaks (Fit Peaks page).
    pub(super) fn properties_group(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.label(egui::RichText::new("Properties of the fitted peaks").strong());
        ui.weak("Center, height, FWHM and area are always written.");
        let p = &mut self.properties;
        ui.checkbox(&mut p.area_in_range, "Fitted Peak Area Contained in Fitting Range");
        ui.checkbox(&mut p.area_in_range_percent, "Fitted Peak Area Contained in Fitting Range(%)");
        ui.checkbox(&mut p.area_by_data, "Peak Area by Integrating Data");
        ui.checkbox(&mut p.area_by_data_percent, "Peak Area by Integrating Data(%)");
        ui.checkbox(&mut p.gravity_center, "Peak Gravity Center");
        let mut with_number = |t: &mut Ticked, label: &str, range: std::ops::RangeInclusive<f64>| {
            ui.horizontal(|ui| {
                let tick = ui.checkbox(&mut t.on, label);
                ui.add_enabled(t.on, number(&mut t.value, range)).labelled_by(tick.id);
            });
        };
        with_number(&mut self.width_at, "Width At(% of peak maximum)", 0.01..=99.99);
        with_number(&mut self.area_above, "Area above(% of peak maximum)", 0.0..=99.99);
        with_number(&mut self.area_to, "Cumulative Area to(Relative to center)", f64::MIN..=f64::MAX);
        ui.horizontal(|ui| {
            ui.checkbox(&mut p.variance, "Peak Variance");
            ui.checkbox(&mut p.skew, "Peak Skew");
            ui.checkbox(&mut p.excess, "Peak Excess");
        });
        ui.checkbox(&mut p.resolution, "Resolution with Next Adjacent Peak")
            .on_hover_text("From the base widths between the feet of the tangents at the steepest points");
        ui.horizontal(|ui| {
            ui.checkbox(&mut p.moment3, "3rd Order Moment");
            ui.checkbox(&mut p.moment4, "4th Order Moment");
        });
        ui.checkbox(&mut self.parameters, "Parameters with standard errors in a sheet of their own")
            .on_hover_text("Always written for functions other than Gauss, Lorentz and Voigt");
    }

    pub(super) fn limits(&self) -> LimitMode {
        match self.window {
            Window::Auto if self.half_height => LimitMode::HalfHeight,
            Window::Auto => LimitMode::Baseline,
            Window::Fixed => LimitMode::Fixed { left: self.left, right: self.right },
            Window::AnchorPoints => LimitMode::AnchorPoints,
        }
    }

    pub(super) fn integral(&self, baseline: bool) -> IntegralSpec {
        IntegralSpec {
            first: (!self.all_peaks).then_some(self.first),
            from_zero: baseline && self.integral.from_zero,
            ..self.integral
        }
    }

    pub(super) fn bounds(&self) -> Option<Box<PeakBounds>> {
        let get = |i: usize| self.bounds[i].on.then_some((self.bounds[i].lower, self.bounds[i].upper));
        (self.bounds_by != BoundsBy::None && self.bounds.iter().any(|b| b.on)).then(|| {
            Box::new(PeakBounds {
                percent: self.bounds_by == BoundsBy::Percentage,
                center: get(0),
                width: get(1),
                amplitude: get(2),
            })
        })
    }

    pub(super) fn properties(&self) -> Box<PeakProperties> {
        Box::new(PeakProperties {
            width_at: self.width_at.get(),
            area_above: self.area_above.get(),
            area_to: self.area_to.get(),
            ..self.properties
        })
    }

    pub(super) fn parameters(&self) -> bool {
        self.parameters
    }

    /// The inverse of the getters above (T169): the page settings a loaded theme holds.
    pub(super) fn from_spec(spec: &PeakChainSpec) -> Self {
        let mut form = PeakResultsForm::default();
        match spec.chain.limits {
            LimitMode::Baseline => {}
            LimitMode::HalfHeight => form.half_height = true,
            LimitMode::Fixed { left, right } => {
                form.window = Window::Fixed;
                form.left = left;
                form.right = right;
                form.same = left == right;
            }
            LimitMode::AnchorPoints => form.window = Window::AnchorPoints,
        }
        form.integral = spec.integral;
        form.all_peaks = spec.integral.first.is_none();
        form.first = spec.integral.first.unwrap_or(1);
        if let Some(fit) = &spec.fit {
            let p = *fit.properties;
            let tick = |value: Option<f64>, default: Ticked| Ticked {
                on: value.is_some(),
                value: value.unwrap_or(default.value),
            };
            form.properties = p;
            form.width_at = tick(p.width_at, form.width_at);
            form.area_above = tick(p.area_above, form.area_above);
            form.area_to = tick(p.area_to, form.area_to);
            form.parameters = fit.parameters;
            if let Some(b) = &fit.bounds {
                form.bounds_by = if b.percent { BoundsBy::Percentage } else { BoundsBy::Difference };
                for (slot, range) in form.bounds.iter_mut().zip([b.center, b.width, b.amplitude]) {
                    *slot = Bound {
                        on: range.is_some(),
                        lower: range.map_or(1.0, |r| r.0),
                        upper: range.map_or(1.0, |r| r.1),
                    };
                }
            }
        }
        form
    }
}
