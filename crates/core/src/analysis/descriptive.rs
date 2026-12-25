//! The quantities, weights and variance divisor of Statistics on Columns and Statistics on Rows (T763). The table is
//! built by `statistics_table` in the parent module; `docs/spec/analysis-tools.md` section 8 has the formulas.

use super::statistics::squared;
use super::{AnalysisError, Input, StatisticsSpec, VarianceDivisor};
use crate::ids::ColumnId;
use crate::worksheet::Worksheet;
use argos_calc as calc;

/// A quantity beyond the eleven default columns of Statistics on Columns, in the order of the result columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatQuantity {
    Iqr,
    Variance,
    Skewness,
    Kurtosis,
    Cv,
    UncorrectedSs,
    CorrectedSs,
    MeanAbsDev,
    SdTimes2,
    SdTimes3,
    GeometricMean,
    GeometricSd,
    Mode,
    SumWeights,
    HarmonicMean,
    IndexMin,
    IndexMax,
    Range,
    MedianAbsDev,
    RobustCv,
}

impl StatQuantity {
    pub const ALL: [StatQuantity; 20] = [
        Self::Iqr,
        Self::Variance,
        Self::Skewness,
        Self::Kurtosis,
        Self::Cv,
        Self::UncorrectedSs,
        Self::CorrectedSs,
        Self::MeanAbsDev,
        Self::SdTimes2,
        Self::SdTimes3,
        Self::GeometricMean,
        Self::GeometricSd,
        Self::Mode,
        Self::SumWeights,
        Self::HarmonicMean,
        Self::IndexMin,
        Self::IndexMax,
        Self::Range,
        Self::MedianAbsDev,
        Self::RobustCv,
    ];

    /// The name on the command line and in the MCP server.
    pub fn key(self) -> &'static str {
        self.names().0
    }

    /// The heading of the result column.
    pub fn header(self) -> &'static str {
        self.names().1
    }

    /// The label of its box in the windows.
    pub fn label(self) -> &'static str {
        match self {
            Self::Cv => "Coefficient of variation",
            Self::UncorrectedSs => "Uncorrected sum of squares",
            Self::CorrectedSs => "Corrected sum of squares",
            Self::MeanAbsDev => "Mean absolute deviation",
            Self::GeometricMean => "Geometric mean",
            Self::SumWeights => "Sum of weights",
            Self::HarmonicMean => "Harmonic mean",
            Self::IndexMin => "Index of minimum",
            Self::IndexMax => "Index of maximum",
            Self::MedianAbsDev => "Median absolute deviation",
            Self::RobustCv => "Robust coefficient of variation",
            _ => self.header(),
        }
    }

    fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Iqr => ("iqr", "IQR"),
            Self::Variance => ("variance", "Variance"),
            Self::Skewness => ("skewness", "Skewness"),
            Self::Kurtosis => ("kurtosis", "Kurtosis"),
            Self::Cv => ("cv", "CV"),
            Self::UncorrectedSs => ("uss", "Uncorrected Sum of Squares"),
            Self::CorrectedSs => ("css", "Corrected Sum of Squares"),
            Self::MeanAbsDev => ("meanabsdev", "Mean Absolute Deviation"),
            Self::SdTimes2 => ("sd2", "SD times 2"),
            Self::SdTimes3 => ("sd3", "SD times 3"),
            Self::GeometricMean => ("geomean", "Geometric Mean"),
            Self::GeometricSd => ("geosd", "Geometric SD"),
            Self::Mode => ("mode", "Mode"),
            Self::SumWeights => ("sumweights", "Sum of Weights"),
            Self::HarmonicMean => ("harmonic", "Harmonic Mean"),
            Self::IndexMin => ("indexmin", "Index of Minimum"),
            Self::IndexMax => ("indexmax", "Index of Maximum"),
            Self::Range => ("range", "Range"),
            Self::MedianAbsDev => ("mad", "Median Absolute Deviation"),
            Self::RobustCv => ("robustcv", "Robust CV"),
        }
    }

    /// The quantity with this name (see [`StatQuantity::key`]).
    pub fn parse(name: &str) -> Option<StatQuantity> {
        let name = name.trim().to_ascii_lowercase();
        let name = match name.as_str() {
            "var" => "variance",
            "skew" => "skewness",
            "kurt" => "kurtosis",
            other => other,
        };
        Self::ALL.into_iter().find(|q| q.key() == name)
    }

    /// The names of all quantities, separated by commas, for help and error texts.
    pub fn keys() -> String {
        Self::ALL.map(StatQuantity::key).join(", ")
    }

    /// The value out of the statistics of one column (or row).
    pub(super) fn value(self, s: &calc::Stats, m: &calc::MoreStats) -> f64 {
        match self {
            Self::Iqr => s.iqr,
            Self::Variance => s.variance,
            Self::Skewness => s.skewness,
            Self::Kurtosis => s.kurtosis,
            Self::Cv => s.cv,
            Self::UncorrectedSs => m.uncorrected_ss,
            Self::CorrectedSs => m.corrected_ss,
            Self::MeanAbsDev => m.mean_abs_dev,
            Self::SdTimes2 => 2.0 * s.sd,
            Self::SdTimes3 => 3.0 * s.sd,
            Self::GeometricMean => m.geometric_mean,
            Self::GeometricSd => m.geometric_sd,
            Self::Mode => m.mode,
            Self::SumWeights => m.sum_weights,
            Self::HarmonicMean => m.harmonic_mean,
            Self::IndexMin => m.index_min,
            Self::IndexMax => m.index_max,
            Self::Range => s.max - s.min,
            Self::MedianAbsDev => m.median_abs_dev,
            Self::RobustCv => m.robust_cv,
        }
    }

    /// The unit of the value for data in `unit`. The quantities that carry the size of the weights have the data's unit
    /// only for `plain` weights: none, or numbers without a unit. The variance and the SD have it for any weights when
    /// `spread` is set: with the divisors WS and WVR the unit of the weights cancels.
    pub(super) fn unit(self, unit: &str, plain: bool, spread: bool) -> String {
        match self {
            Self::Iqr
            | Self::MeanAbsDev
            | Self::GeometricMean
            | Self::Mode
            | Self::HarmonicMean
            | Self::Range
            | Self::MedianAbsDev => unit.to_string(),
            Self::SdTimes2 | Self::SdTimes3 if spread => unit.to_string(),
            Self::Variance if spread => squared(unit),
            Self::UncorrectedSs | Self::CorrectedSs if plain => squared(unit),
            _ => String::new(),
        }
    }
}

/// A set of [`StatQuantity`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StatQuantities(u32);

impl StatQuantities {
    pub fn of(quantities: &[StatQuantity]) -> Self {
        let mut set = Self::default();
        for &q in quantities {
            set.set(q, true);
        }
        set
    }

    pub fn contains(self, q: StatQuantity) -> bool {
        self.0 & (1 << q as u32) != 0
    }

    pub fn set(&mut self, q: StatQuantity, on: bool) {
        if on {
            self.0 |= 1 << q as u32;
        } else {
            self.0 &= !(1 << q as u32);
        }
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The quantities of the set in the order of the result columns.
    pub fn iter(self) -> impl Iterator<Item = StatQuantity> {
        StatQuantity::ALL.into_iter().filter(move |q| self.contains(*q))
    }
}

/// The weights of Statistics on Columns (Origin's Weighting Range and Weight Method). The columns are one for every data
/// column, in the same order, or a single one for all of them, on the sheet of the data.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum StatWeights {
    #[default]
    None,
    /// The columns hold the weights.
    Direct(Vec<ColumnId>),
    /// The columns hold standard errors `s`; the weight is `1/s^2`.
    Instrumental(Vec<ColumnId>),
    /// The weight is `1/value`.
    Statistical,
}

impl StatisticsSpec {
    /// Switches on a quantity by its name (command line and MCP server): a [`StatQuantity::key`], `limits`, or `every`
    /// for all of them.
    pub fn add(&mut self, name: &str) -> Result<(), String> {
        match (StatQuantity::parse(name), name.trim().to_ascii_lowercase().as_str()) {
            (Some(q), _) => self.more.set(q, true),
            (None, "limits" | "cl" | "ci") => self.confidence_limits = true,
            (None, "every") => {
                self.confidence_limits = true;
                self.more = StatQuantities::of(&StatQuantity::ALL);
            }
            _ => return Err(format!("unknown quantity {name:?}; use {}, limits or every", StatQuantity::keys())),
        }
        Ok(())
    }
}

/// The weights of one data column.
pub(super) struct Weights {
    pub values: Vec<f64>,
    /// Numbers without a unit, see [`StatQuantity::unit`].
    pub plain: bool,
    /// The unit of their sum.
    pub unit: String,
    /// The data and its weights, for the note.
    pub name: String,
}

impl StatWeights {
    /// The weights of the rows `used` of the `k`-th input, or `None` without weighting.
    pub(super) fn of(
        &self,
        inp: &Input<'_>,
        k: usize,
        used: std::ops::Range<usize>,
        sheet: &Worksheet,
    ) -> Result<Option<Weights>, AnalysisError> {
        let (columns, instrumental) = match self {
            Self::None => return Ok(None),
            Self::Statistical => {
                let values: Vec<f64> = inp.y[used.clone()].iter().map(|v| 1.0 / v).collect();
                if let Some(i) = values.iter().position(|w| *w <= 0.0 || w.is_infinite()) {
                    return Err(AnalysisError::BadOption(format!(
                        "column {}, row {}: statistical weighting (1/value) needs values above 0",
                        inp.short,
                        used.start + i + 1
                    )));
                }
                let name = format!("{} by 1/value", inp.short);
                return Ok(Some(Weights { values, plain: false, unit: String::new(), name }));
            }
            Self::Direct(c) => (c, false),
            Self::Instrumental(c) => (c, true),
        };
        let id = if columns.len() == 1 { columns[0] } else { columns[k] };
        let c = sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id))?;
        let read = sheet.values_of(c).ok_or_else(|| AnalysisError::NotNumeric(c.short_name.clone()))?;
        let mut values = vec![f64::NAN; used.len()];
        for i in used.clone().filter(|&i| !inp.y[i].is_nan()) {
            let v = read.get(i).copied().unwrap_or(f64::NAN);
            let w = if instrumental { 1.0 / (v * v) } else { v };
            if w < 0.0 || w.is_infinite() {
                let why = if instrumental { "an error of 0 has no weight" } else { "a weight must be 0 or larger" };
                return Err(AnalysisError::BadOption(format!("column {}, row {}: {why}", c.short_name, i + 1)));
            }
            values[i - used.start] = w;
        }
        let name = format!("{} by {}{}", inp.short, if instrumental { "1/error^2 of " } else { "" }, c.short_name);
        let unit = if instrumental { String::new() } else { c.units.clone() };
        Ok(Some(Weights { values, plain: !instrumental && c.units.is_empty(), unit, name }))
    }

    /// Checks the number of weight columns for `inputs` data columns.
    pub(super) fn check(&self, inputs: usize) -> Result<(), AnalysisError> {
        match self {
            Self::Direct(c) | Self::Instrumental(c) if c.len() != 1 && c.len() != inputs => {
                Err(AnalysisError::BadOption(format!(
                    "{} weight column(s) for {inputs} data column(s): give one for all of them or one for each",
                    c.len()
                )))
            }
            _ => Ok(()),
        }
    }
}

/// Notes for the quantities of `spec.more` that cannot be computed for the column, or need a word to be read.
pub(super) fn notes(spec: &StatisticsSpec, inp: &Input<'_>, start: usize, data: &[f64], notes: &mut Vec<String>) {
    let on = |q| spec.more.contains(q);
    let any = |q: &[StatQuantity]| q.iter().any(|q| on(*q));
    use StatQuantity::{GeometricMean, GeometricSd, HarmonicMean, IndexMax, IndexMin, Kurtosis, Skewness};
    let low = data.iter().filter(|v| **v <= 0.0).count();
    if low > 0 && any(&[GeometricMean, GeometricSd, HarmonicMean]) {
        notes.push(format!(
            "{}: {low} value(s) at or below 0. The geometric mean is 0 with a value of 0; with negative values it is \
             that of the absolute values if their number is even, missing if odd (a single value is returned as it \
             is). The harmonic mean is missing with a negative value, else 0 with a 0; the geometric SD leaves the \
             zeros out and is missing with a negative value.",
            inp.short
        ));
    }
    if start > 0 && any(&[IndexMin, IndexMax]) {
        notes.push(format!("{}: the index counts from row {}, the first row used.", inp.short, start + 1));
    }
    let no_error = matches!(spec.divisor, VarianceDivisor::N | VarianceDivisor::Wdf | VarianceDivisor::Ws);
    let error = "The SE of the mean and the confidence limits are missing with the variance divisors N, WDF and WS, as in \
                 Origin.";
    if no_error && (spec.sem || spec.confidence_limits) && !notes.iter().any(|n| n == error) {
        notes.push(error.to_string());
    }
    let no_shape = matches!(spec.divisor, VarianceDivisor::Wdf | VarianceDivisor::Ws);
    let shape = "Skewness and kurtosis are missing with the variance divisors WDF and WS, as in Origin.";
    if no_shape && any(&[Skewness, Kurtosis]) && !notes.iter().any(|n| n == shape) {
        notes.push(shape.to_string());
    }
}
