//! What the Peak Analyzer can write beyond its default columns (T800, analysis-tools.md 11.1 and 11.2): the
//! further quantities of the Integrate Peaks page and the properties of the fitted peaks of the Fit Peaks page.
//! Everything is off by default, and the default output is the one measured in Origin 2016.

use super::*;
use argos_fit::multipeak::MultiPeak;
use argos_fit::peak_properties::{FittedPeak, resolutions};

/// The settings of the Integrate Peaks page.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct IntegralSpec {
    /// Integrate from Y = 0 instead of the baseline.
    pub from_zero: bool,
    /// Integrate the first peaks only (of every region); `None`: all.
    pub first: Option<usize>,
    pub curve_area: bool,
    pub left_half: bool,
    pub right_half: bool,
    pub centroid: bool,
}

impl IntegralSpec {
    pub fn is_default(&self) -> bool {
        *self == IntegralSpec::default()
    }

    /// The ticked quantities: name and unit.
    pub(super) fn columns(&self, x_units: &str, area_unit: &str) -> Vec<(&'static str, String)> {
        [
            (self.curve_area, "Curve Area", area_unit),
            (self.left_half, "Left Half Width", x_units),
            (self.right_half, "Right Half Width", x_units),
            (self.centroid, "Centroid", x_units),
        ]
        .into_iter()
        .filter(|q| q.0)
        .map(|(_, name, unit)| (name, unit.to_string()))
        .collect()
    }

    /// The numbers of [`IntegralSpec::columns`] for one peak.
    pub(super) fn values(&self, result: &calc::ChainResult, p: &calc::PeakInfo) -> Vec<f64> {
        [
            (self.curve_area, result.curve_area_for(p)),
            (self.left_half, p.left_half),
            (self.right_half, p.right_half),
            (self.centroid, p.centroid),
        ]
        .into_iter()
        .filter(|q| q.0)
        .map(|q| q.1)
        .collect()
    }
}

/// The ticked properties of the fitted peaks (Fit Peaks page, Configure Report, Peaks), beside the centre,
/// height, FWHM and area that are always written. The names are those of Origin's report columns.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PeakProperties {
    /// The area of the fitted function between the first and the last X of the data.
    pub area_in_range: bool,
    pub area_in_range_percent: bool,
    /// The trapezoid area of the fitted peak at the X of the data.
    pub area_by_data: bool,
    pub area_by_data_percent: bool,
    pub gravity_center: bool,
    /// The width at this percentage of the height.
    pub width_at: Option<f64>,
    /// The area above this percentage of the height.
    pub area_above: Option<f64>,
    /// The area from minus infinity to this distance from the maximum.
    pub area_to: Option<f64>,
    pub variance: bool,
    pub skew: bool,
    pub excess: bool,
    pub resolution: bool,
    pub moment3: bool,
    pub moment4: bool,
}

impl PeakProperties {
    pub fn is_default(&self) -> bool {
        *self == PeakProperties::default()
    }

    /// Why the numbers of the ticks cannot be used.
    pub fn check(&self) -> Result<(), String> {
        let percent = |name: &str, v: Option<f64>, zero: bool| match v {
            Some(p) if !(p < 100.0 && (p > 0.0 || zero && p == 0.0)) => {
                Err(format!("{name} needs a percentage of the peak's height above 0 and below 100, not {p}"))
            }
            _ => Ok(()),
        };
        percent("WidthAtP", self.width_at, false)?;
        percent("AreaAbove", self.area_above, true)?;
        match self.area_to {
            Some(d) if !d.is_finite() => Err("CumArea needs a distance from the peak's centre".into()),
            _ => Ok(()),
        }
    }

    /// Name and unit of each ticked property, in the order of Origin's page.
    pub(super) fn columns(&self, x_units: &str, area_unit: &str) -> Vec<(String, String)> {
        let power = |n: usize| if x_units.is_empty() { String::new() } else { format!("{x_units}^{n}") };
        let area = || area_unit.to_string();
        let x = || x_units.to_string();
        let mut out: Vec<(String, String)> = Vec::new();
        let mut add = |on: bool, name: String, unit: String| {
            if on {
                out.push((name, unit));
            }
        };
        add(self.area_in_range, "Area FitT".into(), area());
        add(self.area_in_range_percent, "Area FitTP".into(), "%".into());
        add(self.area_by_data, "Area Intg".into(), area());
        add(self.area_by_data_percent, "Area IntgP".into(), "%".into());
        add(self.gravity_center, "Center Grvty".into(), x());
        let at = |v: Option<f64>| v.unwrap_or(0.0);
        add(self.width_at.is_some(), format!("WidthAtP ({}%)", at(self.width_at)), x());
        add(self.area_above.is_some(), format!("AreaAbove ({}%)", at(self.area_above)), area());
        add(self.area_to.is_some(), format!("CumArea ({})", at(self.area_to)), area());
        add(self.variance, "Variance".into(), power(2));
        add(self.skew, "Skew".into(), String::new());
        add(self.excess, "Excess".into(), String::new());
        add(self.resolution, "Resolution".into(), String::new());
        add(self.moment3, "Moment3".into(), power(3));
        add(self.moment4, "Moment4".into(), power(4));
        out
    }

    /// The numbers of [`PeakProperties::columns`] for each peak; `xs` is the X of the fitted data, sorted.
    pub(super) fn values(&self, model: &MultiPeak, params: &[f64], xs: &[f64]) -> Vec<Vec<f64>> {
        let own: Vec<Vec<f64>> = (0..model.len()).map(|k| model.params_of(k, params)).collect();
        let peaks: Vec<FittedPeak> = own.iter().enumerate().map(|(k, p)| FittedPeak::new(model.shape(k), p)).collect();
        let x: Vec<f64> = xs.iter().copied().filter(|v| v.is_finite()).collect();
        let (lo, hi) = x.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| (a.min(v), b.max(v)));
        let up = if x.first() > x.last() { -1.0 } else { 1.0 };
        let percent = |areas: &[f64]| -> Vec<f64> {
            let total: f64 = areas.iter().sum();
            areas.iter().map(|a| if total == 0.0 { f64::NAN } else { 100.0 * a / total + 0.0 }).collect()
        };
        let ranged: Vec<f64> = if self.area_in_range || self.area_in_range_percent {
            peaks.iter().map(|p| p.area_between(lo, hi)).collect()
        } else {
            vec![f64::NAN; peaks.len()]
        };
        let by_data: Vec<f64> = if self.area_by_data || self.area_by_data_percent {
            let trapezoid = |k: usize| {
                let y: Vec<f64> = x.iter().map(|&v| model.shape(k).eval(&own[k], v)).collect();
                // Adding 0 makes a -0 a 0.
                up * (1..x.len()).map(|i| (x[i] - x[i - 1]) * (y[i] + y[i - 1]) / 2.0).sum::<f64>() + 0.0
            };
            (0..peaks.len()).map(trapezoid).collect()
        } else {
            vec![f64::NAN; peaks.len()]
        };
        let (ranged_percent, by_data_percent) = (percent(&ranged), percent(&by_data));
        let resolution = if self.resolution {
            resolutions(&peaks.iter().map(|p| (p.center(), p.base_width())).collect::<Vec<_>>())
        } else {
            vec![f64::NAN; peaks.len()]
        };
        let moments = self.gravity_center || self.variance || self.skew || self.excess || self.moment3 || self.moment4;
        (0..peaks.len())
            .map(|k| {
                let (p, m) = (&peaks[k], moments.then(|| peaks[k].moments()));
                let of = |on: bool, f: &dyn Fn(&argos_fit::peak_properties::Moments) -> f64| {
                    on.then(|| m.as_ref().map_or(f64::NAN, f))
                };
                [
                    self.area_in_range.then_some(ranged[k]),
                    self.area_in_range_percent.then_some(ranged_percent[k]),
                    self.area_by_data.then_some(by_data[k]),
                    self.area_by_data_percent.then_some(by_data_percent[k]),
                    of(self.gravity_center, &|m| m.mean),
                    self.width_at.map(|v| p.width_at(v / 100.0)),
                    self.area_above.map(|v| p.area_above(v / 100.0)),
                    self.area_to.map(|v| p.area_to(v)),
                    of(self.variance, &|m| m.m2),
                    of(self.skew, &|m| m.skew()),
                    of(self.excess, &|m| m.excess()),
                    self.resolution.then_some(resolution[k]),
                    of(self.moment3, &|m| m.m3),
                    of(self.moment4, &|m| m.m4),
                ]
                .into_iter()
                .flatten()
                .collect()
            })
            .collect()
    }
}

/// The rows of the sheet `Peak_Parameters`: the parameters of the baseline (no peak number) and of each peak,
/// with their standard errors.
#[derive(Default)]
pub(super) struct ParameterRows {
    data: Vec<String>,
    peak: Vec<f64>,
    function: Vec<String>,
    name: Vec<String>,
    value: Vec<f64>,
    error: Vec<f64>,
}

impl ParameterRows {
    pub(super) fn add(&mut self, label: &str, model: &MultiPeak, report: &argos_fit::report::FitReport) {
        let mut row = |peak: f64, function: &str, name: &str, i: usize| {
            let p = &report.params[i];
            self.data.push(label.to_string());
            self.peak.push(peak);
            self.function.push(function.to_string());
            self.name.push(name.to_string());
            self.value.push(p.value);
            self.error.push(p.std_error);
        };
        let first = if model.is_empty() { report.params.len() } else { model.indices(0)[0] };
        for (i, p) in report.params.iter().enumerate().take(first) {
            row(f64::NAN, "Baseline", &p.name, i);
        }
        for k in 0..model.len() {
            for (&(name, _), &i) in model.shape(k).params().iter().zip(model.indices(k)) {
                row((k + 1) as f64, model.shape(k).name(), name, i);
            }
        }
    }

    pub(super) fn sheet(self) -> Option<(&'static str, Vec<SheetColumn>)> {
        if self.name.is_empty() {
            return None;
        }
        let column = |designation, long_name: &str, data| SheetColumn {
            designation,
            long_name: long_name.to_string(),
            units: String::new(),
            comments: String::new(),
            data,
        };
        Some((
            "Peak_Parameters",
            vec![
                column(Designation::Label, "Data", ColumnData::text(self.data)),
                column(Designation::Y, "Peak", ColumnData::numeric(self.peak)),
                column(Designation::Label, "Function", ColumnData::text(self.function)),
                column(Designation::Label, "Parameter", ColumnData::text(self.name)),
                column(Designation::Y, "Value", ColumnData::numeric(self.value)),
                column(Designation::YError, "Standard Error", ColumnData::numeric(self.error)),
            ],
        ))
    }
}
