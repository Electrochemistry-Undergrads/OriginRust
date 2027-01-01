//! Analysis tools applied to worksheet columns: integrate, differentiate,
//! smooth, normalize, subtract a baseline, interpolate, find peaks and
//! descriptive statistics, plus sorting and filtering of worksheet rows.
//!
//! The numerics are in the `argos-calc` crate (checked against Origin, see
//! `docs/spec/analysis-tools.md`). This module connects them to worksheets:
//! it finds the X column of each chosen Y column, restricts the rows, and
//! puts the results where the user can see and plot them.
//!
//! Where results go:
//!
//! - Tools that give one value per input row (derivative, smoothed curve,
//!   normalized curve, baseline-subtracted curve, running integral) add one
//!   new Y column directly after its source column, so the new column is
//!   plotted against the same X column. Rows outside the chosen row range
//!   are missing values.
//! - Tools that give a few numbers per input column (integration results,
//!   statistics) add a new sheet to the workbook with one row per input
//!   column, and return the same table in the [`Report`].
//! - The statistics tools (t-tests, ANOVA, nonparametric tests, correlation, normality tests, histogram) put their tables on
//!   a new sheet of their own; see the `statistics` submodule and `docs/spec/statistics.md`.
//! - Tools whose result has its own length (interpolated curve, list of
//!   peaks) add a new sheet with an X and a Y column per input column.

use crate::column::{Column, ColumnData, Designation, default_short_name};
use crate::format::NumberFormat;
use crate::ids::{ColumnId, WindowId};
use crate::matrix::MatrixSheet;
use crate::project::Project;
use crate::worksheet::Worksheet;
use argos_calc as calc;
use argos_expr::Expr;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::cmp::Ordering;
use summary::GroupKey;

pub use argos_calc::PAdjust;
pub use argos_calc::QuantileMethod;
pub use argos_calc::VarianceDivisor;
pub use argos_calc::{
    AlsOptions, Apodization, BaselineStat, ChainBaseline, ChainOptions, CrossingIndex, FindMethod, FindOptions,
    FsdOptions, LimitMode,
    xps::{XpsMethod, XpsOptions, XpsRange, XpsStart},
};
pub use argos_calc::{
    AreaType, Boundary, CurveOp, DiffOptions, Extrapolation, InterpMethod, LocalSpan, NormalizeMethod, PeakDirection,
    PeakFilter, PeakOptions, RefStat, SmoothMethod, SmoothOptions, SplineBoundary, StemLeafOptions,
};
pub use argos_calc::{AxisBins, Bin2dOptions, Bin2dStat, BinSize, DiscSort, FreqOptions, MeansComparison, Tail};
pub use argos_calc::{
    CoherenceOptions, CoherenceWindow, DecimateFilter, DecimateOptions, FftFilterOptions, FftFilterType, FftOptions,
    FftWindow, IfftOptions, PowerNorm, TraceMethod, WindowCorrection,
};
pub use argos_calc::{EnvelopeOptions, EnvelopeType, EqualVarianceTest};
pub use argos_calc::{
    FilterError, FilterResponse, FirMethod, FirSpec, FirWindow, FreqUnit, IIR_MAX_ORDER, IirMethod, IirOutputs,
    IirSpec, MAX_FIR_ORDER as FIR_MAX_ORDER, MagnitudeUnit, default_pass_stop, old_pass_stop,
};
pub use argos_calc::{RmTerm, ThreeWayEffect, ThreeWayTerms};
pub use argos_calc::{StftOptions, StftOutput};
pub use argos_fit::multipeak::{FitBaseline, PeakBounds, PeakShape};

pub use acf::AcfSpec;
pub use anova_extras::{AnovaExtras, MAX_COMPARED_LEVELS, MeansError};
pub use argos_calc::CutRule;
pub use argos_calc::DiscreteFamily as DistDiscreteFamily;
pub use argos_calc::Family as DistFamily;
pub use argos_calc::PlotScores;
pub use argos_calc::cox::PhTransform;
pub use argos_calc::estimation_size::{EstimatedParameter, EstimationPlan, IntervalSide};
/// What [`Tool::MixtureDesign`] makes (T386).
pub use argos_calc::mixture::{MixtureKind, MixtureOptions as MixtureDesignSpec};
pub use argos_calc::montecarlo::{
    InputDist, McControl, McGoal, parse_controls as parse_monte_carlo_controls,
    parse_correlations as parse_monte_carlo_correlations, parse_input as parse_monte_carlo_input,
};
pub use argos_calc::quantreg::SeKind as QuantRegSe;
pub use argos_calc::{AVERAGE_TOLERANCE, AverageMethod, AverageOptions, CommonX, MergeSort, XRange};
pub use argos_calc::{CwtWavelet, Wavelet, WaveletExtension};
pub use argos_fit::simulate::Spacing as SimulateSpacing;
pub use arima::ArimaSpec;
pub use arima::{ArimaMethod, ArimaSeasonal};
pub use binscatter::{BinError, BinScatterSpec};
pub use calc::binscatter::BinRule;
pub use calc::changepoint::{ChangeKind, Penalty as ChangePenalty};
pub use capability::{BetweenSigma, CapModel, CapOptions, CapabilitySpec, NonnormalMethod, WithinSigma};
pub use changepoint::ChangePointSpec;
pub use controlchart::{ChartType, ControlChartSpec, ControlOptions, ControlSigma, ControlTests, parse_control_tests};
pub use crosstab_report::CrosstabMeasures;
pub use curves::{AverageSpec, IntersectSpec};
pub use decompose::{DecomposeModel, DecomposeSpec, StlOptions};
pub use descriptive::{StatQuantities, StatQuantity, StatWeights};
pub use discriminant::{DiscrimFunction, DiscrimPriors, DiscriminantSpec};
pub use dist::{DistFitSpec, ProbPlotKind, ProbPlotSpec};
pub use doe::{FactorialDesignSpec, FactorialEffectsSpec, SplitPlotDesignSpec, SplitPlotEffectsSpec};
pub use estimation_size::{EstimationGoal, EstimationSpec};
pub use expsmooth::{Damping, ExpSmoothSpec, SeasonUpdate, SmoothInit, SmoothModel};
pub use fft::{FftGraphKind, FftSpec, IfftSpec};
pub use filters::{FilterStructure, IirApplySpec};
pub use forest::{ForestTask, RandomForestSpec};
pub use gage::{GageKind, GageSpec};
pub use lifedist::{CoxSpec, LifeDist, LifeDistArbitrarySpec, LifeDistSpec, LifeRegressionSpec, TurnbullSpec};
pub use manhattan::ManhattanSpec;
pub use montecarlo::{MONTE_CARLO_MAX, MONTE_CARLO_MAX_CONTROLS, MONTE_CARLO_SEARCH_DRAWS, MonteCarloSpec};
pub use multivariate::{KmeansSpec, ObservationLabels, PcaSpec};
pub use peakresults::{IntegralSpec, PeakProperties};
pub use qpcr::{QpcrCurveSpec, QpcrSpec};
pub use quantreg::QuantRegSpec;
pub use rarechart::{GLimits, RareChartKind, RareChartSpec, TDistribution};
pub use rmanova::level_names as rm_level_names;
pub use roc::RocSpec;
pub use row_ttest::{RowTTestOutputs, RowTTestSpec};
pub use simsurface::SimulateSurfaceSpec;
pub use simulate::{SimulateCurveSpec, SimulateX};
pub use stability::StabilitySpec;
pub use stationarity::{AdfTerms, KpssNull, StationaritySpec};
pub use summary::{GraphArrangement, GraphSummarySpec};
pub use survival::KaplanMeierSpec;
pub use timepivot::{PivotBy, PivotPeriod, PivotStat, TimePivotSpec};
pub use timeseries::{MovingAverageSpec, TrendAnalysisSpec, TrendModel};
pub use wavelet::{
    CwtSpec, MultiScaleSpec, WaveletDecomposeSpec, WaveletDenoiseSpec, WaveletReconstructSpec, WaveletSmoothSpec,
    WaveletThresholdKind,
};
pub use weibullfit::WeibullFitSpec;
pub use western::WesternSpec;
pub use xyzarea::default_columns as xyz_default_columns;

/// The multi-peak fit of [`PeakChainSpec`]: a sum of peaks on `baseline`, one peak for every peak
/// the search found, started at the found centre, width and height. Peak `k` (0-based) has the
/// shape `shapes[k]`; peaks beyond the list have the shape `shape`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PeakFitSpec {
    pub shape: PeakShape,
    pub baseline: FitBaseline,
    /// A function per peak, in the order found (empty: every peak is `shape`).
    pub shapes: Vec<PeakShape>,
    /// Also add a column per fitted peak: the peak on the fitted baseline (Multiple Peak Fit).
    pub peak_curves: bool,
    /// Preset bounds of every peak around its start (T800). Boxed to keep [`Tool`] small.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<Box<PeakBounds>>,
    /// Further properties of the fitted peaks (T800). Boxed to keep [`Tool`] small.
    #[serde(default, skip_serializing_if = "PeakProperties::is_default")]
    pub properties: Box<PeakProperties>,
    /// Also write the sheet of the fitted parameters; peaks other than Gauss, Lorentz and Voigt always do.
    #[serde(default)]
    pub parameters: bool,
}

impl PeakFitSpec {
    /// Every peak of one shape.
    pub fn of(shape: PeakShape, baseline: FitBaseline) -> PeakFitSpec {
        PeakFitSpec {
            shape,
            baseline,
            shapes: Vec::new(),
            peak_curves: false,
            bounds: None,
            properties: Box::default(),
            parameters: false,
        }
    }

    /// The shape of each of `n` peaks.
    pub fn shapes_for(&self, n: usize) -> Vec<PeakShape> {
        (0..n).map(|k| self.shapes.get(k).copied().unwrap_or(self.shape)).collect()
    }
}

/// What [`Tool::PeakBaseline`] does: the Peak Analyzer's goals Create Baseline and Subtract
/// Baseline (analysis-tools.md 11.5). The baseline of each curve is written beside it as Origin's
/// `Baseline_Data Y<n>`; with `subtract`, the data minus the baseline come first as
/// `Subtracted_Data Y<n>`.
#[derive(Debug, Clone, PartialEq)]
pub struct PeakBaselineSpec {
    pub baseline: ChainBaseline,
    pub subtract: bool,
}

/// What [`Tool::PeakChain`] does: baseline, peak search, per-peak integration and (optionally)
/// a multi-peak fit, in one run with one result sheet.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PeakChainSpec {
    pub chain: ChainOptions,
    /// Add the integration columns (area, area percent, FWHM, limits).
    pub integrate: bool,
    /// Fit all found peaks together and add the fit columns.
    pub fit: Option<PeakFitSpec>,
    /// Peak centres (X) given by the user instead of the search (Multiple Peak Fit); empty: search.
    pub centers: Vec<f64>,
    /// Piecewise peak fitting (T352): X intervals, each run as its own chain (baseline, search,
    /// integration, fit) on the first unbroken run of rows inside it; empty: the whole range.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<(f64, f64)>,
    /// The settings of the Integrate Peaks page beside the limits (T800); used with `integrate`.
    #[serde(default, skip_serializing_if = "IntegralSpec::is_default")]
    pub integral: IntegralSpec,
}

/// Which rows of the chosen columns a tool works on.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum RowRange {
    #[default]
    All,
    /// Rows `from..=to`, counted from 1 as the worksheet shows them.
    Rows(usize, usize),
    /// The first unbroken run of rows whose X value lies between the two
    /// limits (in either order). For data whose X rises or falls steadily
    /// this is simply "X from .. to"; for a cyclic sweep that passes the
    /// interval twice it is the first pass.
    XBetween(f64, f64),
}

impl RowRange {
    /// The first and the last of `n` rows with these X values that a tool works on, counted from 0; `None` when there
    /// is none.
    pub fn resolve(self, x: &[f64], n: usize) -> Option<(usize, usize)> {
        if n == 0 { None } else { resolve_rows(self, "", x, n).ok() }
    }
}

/// What [`Tool::Integrate`] does.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct IntegrateSpec {
    pub area_type: AreaType,
    /// Subtract the straight line through the first and the last point of
    /// the row range before integrating (the area of a peak above a sloping
    /// background).
    pub end_point_baseline: bool,
    /// Also add a column with the running integral.
    pub cumulative: bool,
}

impl Default for IntegrateSpec {
    fn default() -> Self {
        IntegrateSpec { area_type: AreaType::Mathematical, end_point_baseline: false, cumulative: true }
    }
}

/// The baseline that [`Tool::SubtractBaseline`] removes.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum BaselineSpec {
    /// A constant level.
    Constant(f64),
    /// The smallest value of the row range.
    Minimum,
    /// The straight line through the first and the last point of the row range.
    EndPoints,
    /// The straight line through two given points `(x, y)`.
    Line((f64, f64), (f64, f64)),
}

/// What [`Tool::Interpolate`] does.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct InterpSpec {
    pub method: InterpMethod,
    pub boundary: SplineBoundary,
    /// Number of equally spaced points of the result.
    pub npts: usize,
    /// X range of the result; `None` is the X range of the data.
    pub range: Option<(f64, f64)>,
    /// Smoothing factor of the B-spline method: the allowed sum of squared residuals (Origin's
    /// `sf`). 0 chooses the factor from the data as Origin does (`argos_calc::automatic_smoothing`).
    pub smoothing: f64,
    /// Interpolate onto the values of this column instead of an even grid (Mathematics >
    /// Interpolate/Extrapolate Y from X, Origin's `interp1` with `ix` given); `npts` and `range` are
    /// then not used.
    pub at: Option<ColumnId>,
    /// Values outside the X range of the data: continue the end segment (Origin's default),
    /// missing, or repeat the end value (Origin's `option` extrap, miss, repeat).
    pub extrapolation: calc::Extrapolation,
}

impl Default for InterpSpec {
    fn default() -> Self {
        InterpSpec {
            method: InterpMethod::Linear,
            boundary: SplineBoundary::NotAKnot,
            npts: 100,
            range: None,
            smoothing: 0.0,
            at: None,
            extrapolation: calc::Extrapolation::Extrapolate,
        }
    }
}

/// What [`Tool::IntegrateRanges`] does: the integral of each of several ranges of every chosen
/// column, in one results table.
#[derive(Debug, Clone, PartialEq)]
pub struct IntegrateRangesSpec {
    /// The ranges to integrate, one table row each per input column. [`RowRange::XBetween`] takes
    /// the first unbroken run of rows inside the X interval, [`RowRange::Rows`] counts worksheet
    /// rows. The request's own row range, if any, is applied first: X intervals are searched
    /// inside it and row ranges are cut to it.
    pub ranges: Vec<RowRange>,
    /// Subtract the straight line through the first and last point of each range first.
    pub end_point_baseline: bool,
}

/// What [`Tool::CvCharge`] does (T296): a cyclic voltammogram (X the potential, Y the current) split
/// into its anodic and cathodic sweeps, and the charge of each, `integral of I |dE| / scan rate`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CvChargeSpec {
    /// Potential units per second (V/s for a potential in V).
    pub scan_rate: f64,
    /// Subtract the line through each sweep's first and last point first.
    pub end_point_baseline: bool,
}

impl Default for CvChargeSpec {
    fn default() -> Self {
        CvChargeSpec { scan_rate: 0.1, end_point_baseline: false }
    }
}

/// The second operand of [`Tool::CurveMath`].
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum CurveOperand {
    Constant(f64),
    /// A reference curve: this Y column, with the X column Argos finds for it (the nearest X
    /// column to its left, row numbers if there is none). It may be in any sheet of the project.
    Reference(ColumnId),
}

/// What [`Tool::CurveMath`] does: `y op operand` for every chosen Y column.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CurveMathSpec {
    pub op: CurveOp,
    pub operand: CurveOperand,
    /// Reference only: restrict the result to the X range both curves cover (the data and the
    /// reference are then evaluated on the merged X values of both and the result is a new sheet
    /// with its own X column). Off: one value per data row, new column beside the data.
    pub common_only: bool,
}

/// What [`Tool::ColumnMath`] does (Origin's Simple Column Math, `vmathtool`): `y op operand` row by
/// row. A [`CurveOperand::Reference`] is used as a plain column here: its row `i` goes with row `i`
/// of the data, with no X values and no interpolation, and rows past its end count as 0.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ColumnMathSpec {
    pub op: CurveOp,
    pub operand: CurveOperand,
}

/// What [`Tool::Convolution`] does (Origin's Signal Processing > Convolution, `conv`, measured;
/// analysis-tools.md 13): each input column convolved with the response column.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConvolutionSpec {
    pub response: ColumnId,
    /// Circular instead of linear (Origin's `circular`).
    pub circular: bool,
    /// Divide the response by its Euclidean norm first (Origin's `norm`).
    pub normalize: bool,
    /// Sampling interval of the result's X; `None` is Origin's `<auto>`, the X step of the input.
    pub interval: Option<f64>,
}

/// What [`Tool::Deconvolution`] does (Origin's Signal Processing > Deconvolution, `deconv`,
/// documented, not measured; analysis-tools.md 20.1): each input column deconvolved by the
/// response column with the FFT, as many values as the input.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeconvolutionSpec {
    pub response: ColumnId,
    /// Divide the response by its Euclidean norm first, as Convolution's `norm` (Origin's default).
    pub normalize: bool,
    /// Circular (the FFT over the input's points) rather than Origin's default Linear (T292).
    pub circular: bool,
    /// Sampling interval of the result's X; `None` is the X step of the input.
    pub interval: Option<f64>,
}

/// What [`Tool::Stft`] does (Origin's Signal Processing > STFT, `stft`, measured in Origin 2016 (T292);
/// analysis-tools.md 20.2): a frequency column and one spectrum column per segment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StftSpec {
    pub options: StftOptions,
    /// Take the sampling interval from the input's X column (its mean step; 1 without X) instead of
    /// `options.interval`.
    pub auto_interval: bool,
    /// Also write each input's spectra as a matrix book (rows the frequencies, columns the segment
    /// centres) with its heat map (spectrogram); T292. Off by default, so the worksheet alone is the result.
    pub matrix: bool,
}

impl Default for StftSpec {
    fn default() -> Self {
        StftSpec { options: StftOptions::default(), auto_interval: true, matrix: false }
    }
}

/// What [`Tool::SignalCorrelation`] does (Origin's Signal Processing > Correlation, `corr1`,
/// measured; analysis-tools.md 13): each input column correlated with the other column.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SignalCorrelationSpec {
    pub other: ColumnId,
    pub circular: bool,
    /// Divide by the square root of the product of the two sums of squares.
    pub normalize: bool,
    /// The lag step of the result's X (Origin: 1 unless given).
    pub interval: f64,
}

/// What [`Tool::LevelCrossing`] does (Origin's `levelcrossing` X-Function, measured;
/// analysis-tools.md 14).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelCrossingSpec {
    pub level: f64,
    /// The row given for a crossing between two rows (Origin's `type`).
    pub index: CrossingIndex,
    /// Drop both crossings of a pair whose rows are closer than this (Origin's `pts`, 1: keep all).
    pub min_gap: usize,
    /// Origin's Deadtime Points: every crossing within this many rows of the last kept one is ignored
    /// (0 or 1: off). Above 1 it replaces the pairs of `min_gap`, which must not be larger.
    pub deadtime: usize,
    /// Also write the direction, the row and the Y of each crossing (Origin's optional outputs);
    /// Origin's default writes only the X values.
    pub details: bool,
}

/// The number of the next `CrossingX<n>` column of a sheet, as Origin numbers them: one more than
/// the largest in use.
fn next_crossing_number(sheet: &Worksheet) -> usize {
    sheet
        .columns
        .iter()
        .filter_map(|c| c.long_name.strip_prefix("CrossingX")?.parse::<usize>().ok())
        .max()
        .map_or(1, |n| n + 1)
}

/// What [`Tool::Decimate`] does (Origin's Signal Processing > Decimation, `decimate`, measured;
/// analysis-tools.md 13.4): every `factor`-th point of each input, with its X, in a new sheet.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DecimateSpec {
    pub options: DecimateOptions,
}

/// What [`Tool::FftFilter`] does (Origin's Signal Processing > FFT Filters, `fft_filters`,
/// measured; analysis-tools.md 15.2).
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct FftFilterSpec {
    pub options: FftFilterOptions,
    /// Sampling interval; `None`: the X step of the input (1 without an X column).
    pub interval: Option<f64>,
}

/// What [`Tool::Envelope`] does (Origin's Signal Processing > Envelope, `envelope`, measured;
/// analysis-tools.md 13.2).
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct EnvelopeSpec {
    pub options: EnvelopeOptions,
}

/// What [`Tool::Coherence`] does (Origin's Signal Processing > Coherence, `cohere`, measured;
/// analysis-tools.md 13.3): the magnitude-squared coherence of each input column with the other
/// column.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoherenceSpec {
    /// The second signal.
    pub other: ColumnId,
    /// Window, segment and FFT lengths, overlap and the sampling interval (Origin: 1 unless given,
    /// not taken from the X column).
    pub options: CoherenceOptions,
}

/// The most points [`Tool::TraceInterp`] makes; more are refused.
pub const MAX_TRACE_POINTS: usize = 10_000_000;

/// What [`Tool::TraceInterp`] does (Origin's Mathematics > Trace Interpolation, `interp1trace`,
/// measured; analysis-tools.md 16): the curve resampled at evenly spaced points along its path.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TraceInterpSpec {
    pub method: TraceMethod,
    /// Number of points of the result (Origin's `npts`, default 100).
    pub points: usize,
}

impl Default for TraceInterpSpec {
    fn default() -> Self {
        Self { method: TraceMethod::Linear, points: 100 }
    }
}

/// Which t-test [`TTestSpec`] runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TTestKind {
    /// Each chosen column is tested on its own against a hypothesized mean.
    OneSample { mean: f64 },
    /// Exactly two chosen columns; the difference of their means (first minus second) against
    /// `difference`. Without `equal_variance` the Welch test is used.
    TwoSample { equal_variance: bool, difference: f64 },
    /// Exactly two chosen columns; the rows where both have a number are paired.
    Paired { difference: f64 },
}

/// What [`Tool::TTest`] does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TTestSpec {
    pub kind: TTestKind,
    pub tail: Tail,
    /// Significance level, 0 to 1 (Origin's default is 0.05).
    pub alpha: f64,
}

impl Default for TTestSpec {
    fn default() -> Self {
        TTestSpec { kind: TTestKind::OneSample { mean: 0.0 }, tail: Tail::Two, alpha: 0.05 }
    }
}

/// Which test of variance [`VarTestSpec`] runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VarTestKind {
    /// Each chosen column is tested on its own against a hypothesized variance (chi-square test).
    OneSample { variance: f64 },
    /// Exactly two chosen columns; the ratio of their variances (first over second) against `ratio` (F test).
    TwoSample { ratio: f64 },
}

/// What [`Tool::VarTest`] does (Origin's One-Sample and Two-Sample Test for Variance).
#[derive(Debug, Clone, PartialEq)]
pub struct VarTestSpec {
    pub kind: VarTestKind,
    pub tail: Tail,
    /// Significance level, 0 to 1 (default 0.05).
    pub alpha: f64,
    /// Report the confidence intervals of `levels` (Origin's "Confidence Interval(s)", off by default).
    pub intervals: bool,
    /// Confidence levels in percent (Origin's default "90 95 99").
    pub levels: Vec<f64>,
}

impl Default for VarTestSpec {
    fn default() -> Self {
        VarTestSpec {
            kind: VarTestKind::OneSample { variance: 1.0 },
            tail: Tail::Two,
            alpha: 0.05,
            intervals: false,
            levels: vec![90.0, 95.0, 99.0],
        }
    }
}

/// Which test of proportions [`PropTestSpec`] runs. The counts are typed in (Origin's "Summarized" input).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PropTestKind {
    /// `successes` of `size` against the proportion `proportion`.
    OneSample { successes: u64, size: u64, proportion: f64 },
    /// `(successes, size)` of each sample; the difference of the proportions (first minus second) against
    /// `difference`.
    TwoSample { first: (u64, u64), second: (u64, u64), difference: f64 },
}

/// Where the counts of [`PropTestSpec`] come from (Origin's "Input Data" form).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum PropInput {
    /// The counts are typed in (the `kind`'s numbers).
    #[default]
    Summarized,
    /// The chosen column(s) hold the outcomes; a cell equal to `success` (ignoring case) is a success. One column
    /// for one sample, two different columns for two samples (T26).
    Raw { success: String },
    /// Two samples as a group column then an outcome column; the two groups are the samples (T26).
    Indexed { success: String },
}

/// What [`Tool::PropTest`] does (Origin's One-Sample and Two-Sample Proportion Test). With the Summarized input
/// it reads no data: the chosen column only says which workbook the result sheet goes to. With Raw or Indexed
/// input the counts are made from the chosen columns (T26).
#[derive(Debug, Clone, PartialEq)]
pub struct PropTestSpec {
    pub kind: PropTestKind,
    pub input: PropInput,
    pub tail: Tail,
    pub alpha: f64,
    /// Report confidence intervals of `levels` percent.
    pub intervals: bool,
    pub levels: Vec<f64>,
    /// Normal approximation (default on).
    pub normal: bool,
    /// Exact (binomial; Fisher for two samples) test (default off).
    pub exact: bool,
    /// Two samples: the standard error of the z statistic from the pooled proportion (when the hypothesized
    /// difference is 0).
    pub pooled: bool,
    /// The "Power Analysis" group of Origin's dialogs.
    pub power: PropPowerSpec,
}

/// The "Power Analysis" group of the proportion dialogs: the power of the test at the observed sample sizes
/// ("Actual Power") and at typed sample sizes ("Hypothetical Power"), each at its own significance level.
#[derive(Debug, Clone, PartialEq)]
pub struct PropPowerSpec {
    pub actual: bool,
    pub hypothetical: bool,
    /// The significance level of the power analysis (Origin keeps it apart from the test's own level).
    pub alpha: f64,
    /// Hypothetical sample sizes (per sample for two samples).
    pub sizes: Vec<u64>,
}

impl Default for PropPowerSpec {
    fn default() -> Self {
        PropPowerSpec { actual: false, hypothetical: false, alpha: 0.05, sizes: vec![50, 100, 200] }
    }
}

impl Default for PropTestSpec {
    fn default() -> Self {
        PropTestSpec {
            kind: PropTestKind::OneSample { successes: 0, size: 0, proportion: 0.5 },
            input: PropInput::Summarized,
            tail: Tail::Two,
            alpha: 0.05,
            intervals: false,
            levels: vec![90.0, 95.0, 99.0],
            normal: true,
            exact: false,
            pooled: true,
            power: PropPowerSpec::default(),
        }
    }
}

/// Which Poisson rate test [`PoissonTestSpec`] runs (T267). The counts are typed in (Origin's
/// "Summarized" input): the total occurrence over `size` observations of `exposure` each.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PoissonTestKind {
    /// The rate `total / (size exposure)` against `rate`.
    OneSample { total: u64, size: u64, exposure: f64, rate: f64 },
    /// `(total occurrence, sample size)` and the exposure of each sample; the difference of the rates
    /// (first minus second) against `difference`.
    TwoSample { first: (u64, u64), second: (u64, u64), exposures: (f64, f64), difference: f64 },
}

/// What [`Tool::PoissonTest`] does (Origin 2026b's One-Sample and Two-Sample Poisson Rate Test, T267; the
/// formulas are the textbook ones, see `argos_calc::poisson`). It reads no data: the chosen column only
/// says which workbook the result sheet goes to.
#[derive(Debug, Clone, PartialEq)]
pub struct PoissonTestSpec {
    pub kind: PoissonTestKind,
    pub tail: Tail,
    pub alpha: f64,
    /// Report confidence intervals of `levels` percent.
    pub intervals: bool,
    pub levels: Vec<f64>,
    /// Normal approximation (Origin: always computed; default on).
    pub normal: bool,
    /// Exact test (default on).
    pub exact: bool,
    /// Two samples: the standard error from the pooled rate when the hypothesized difference is 0.
    pub pooled: bool,
}

impl Default for PoissonTestSpec {
    fn default() -> Self {
        PoissonTestSpec {
            kind: PoissonTestKind::OneSample { total: 0, size: 1, exposure: 1.0, rate: 1.0 },
            tail: Tail::Two,
            alpha: 0.05,
            intervals: false,
            levels: vec![90.0, 95.0, 99.0],
            normal: true,
            exact: true,
            pooled: true,
        }
    }
}

/// What [`Tool::Anova`] does: one-way ANOVA with each chosen column as a group, or of a factor and a data column.
#[derive(Debug, Clone, PartialEq)]
pub struct AnovaSpec {
    /// Origin's "Indexed" input: two chosen columns, the level of each row (text or numbers) and the data. Off: every
    /// chosen column is a group ("Raw").
    pub indexed: bool,
    /// One variance for all groups (Origin's "Equal Variance Assumed"). Off: Welch's test, and any `comparison` is that of
    /// Games and Howell.
    pub equal_variance: bool,
    pub alpha: f64,
    /// Means comparison of all pairs of groups (of every group against the control for Dunnett); `None`
    /// leaves it out.
    pub comparison: Option<MeansComparison>,
    /// Dunnett's control group, counted from 0 in the order of the chosen columns (indexed: of the levels as they first
    /// appear); ignored by the other methods.
    pub control: usize,
    pub extras: AnovaExtras,
}

impl Default for AnovaSpec {
    fn default() -> Self {
        AnovaSpec {
            indexed: false,
            equal_variance: true,
            alpha: 0.05,
            comparison: Some(MeansComparison::Tukey),
            control: 0,
            extras: AnovaExtras::default(),
        }
    }
}

/// What [`Tool::Histogram`] does: frequency counts of each chosen column.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HistogramSpec {
    pub freq: FreqOptions,
    /// Also make a graph with a column plot of the counts.
    pub graph: bool,
}

/// What [`Tool::Crosstab`] does: the first chosen column holds the levels of the row variable, the second
/// those of the column variable (text or numbers).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrosstabSpec {
    /// Add each count's percentage of its row total.
    pub row_percent: bool,
    pub column_percent: bool,
    pub total_percent: bool,
    /// Add the counts expected under independence.
    pub expected: bool,
    /// Level for the sentence about the tests; the confidence limits of the odds ratio and the relative risks
    /// are at `1 - alpha` (kappa's use the same; not measured in Origin).
    pub alpha: f64,
    /// The last chosen column is a layer variable (Origin's `lay`): the tables, tests and measures are made for each
    /// of its levels and for the total, and for a 2 x 2 table a Cochran-Mantel-Haenszel analysis over the levels is
    /// added (textbook, not measured in Origin).
    pub layer: bool,
    /// The measures of association (Origin's `massocial`).
    pub measures: CrosstabMeasures,
    /// Add what each cell adds to Pearson's chi-square.
    pub contribution: bool,
    /// Origin's input layout "Contingency Table": the first column is the row factor and every further one (at least
    /// two, before the layer variable) holds the counts of one level of the column variable.
    pub contingency: bool,
}

impl Default for CrosstabSpec {
    fn default() -> Self {
        CrosstabSpec {
            row_percent: true,
            column_percent: true,
            total_percent: true,
            expected: true,
            alpha: 0.05,
            layer: false,
            measures: CrosstabMeasures::default(),
            contribution: false,
            contingency: false,
        }
    }
}

/// What [`Tool::Normality`] does: all the normality tests on each chosen column.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalitySpec {
    pub alpha: f64,
}

impl Default for NormalitySpec {
    fn default() -> Self {
        NormalitySpec { alpha: 0.05 }
    }
}

/// How [`TwoWayAnovaSpec`] finds the two factors in the chosen columns.
#[derive(Debug, Clone, PartialEq)]
pub enum TwoWayLayout {
    /// Origin's "Indexed Data": three columns, the level of factor A, the level of factor B and the data of
    /// each row, in this order. The factor columns may hold text or numbers; a row with an empty factor
    /// cell or no number is left out.
    Indexed,
    /// Origin's "Raw Data": every chosen column holds the data of one cell of the design; `levels` gives
    /// the level of factor A and of factor B of each column, in the order of the columns.
    Raw { levels: Vec<(String, String)> },
}

/// What [`Tool::DiscreteFrequency`] does (Origin's Discrete Frequency, `discfreqs`): the distinct values of each
/// chosen column, text or numbers, with the quantities ticked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiscreteFreqSpec {
    pub count: bool,
    pub relative: bool,
    pub cumulative: bool,
    /// Relative and cumulative frequency in percent (else as a fraction).
    pub percent: bool,
    pub case_sensitive: bool,
    pub sort: DiscSort,
}

impl Default for DiscreteFreqSpec {
    /// Origin's defaults: Count only, case-insensitive, by descending counts.
    fn default() -> Self {
        DiscreteFreqSpec {
            count: true,
            relative: false,
            cumulative: false,
            percent: false,
            case_sensitive: false,
            sort: DiscSort::CountDesc,
        }
    }
}

/// What [`Tool::TwoWayAnova`] does.
#[derive(Debug, Clone, PartialEq)]
pub struct TwoWayAnovaSpec {
    pub layout: TwoWayLayout,
    /// Fit the interaction of the two factors (Origin's "Interactions" check box).
    pub interaction: bool,
    /// Means comparison of the levels of each factor (and of the cells when there is an interaction).
    pub comparison: Option<MeansComparison>,
    pub alpha: f64,
    pub extras: AnovaExtras,
}

impl Default for TwoWayAnovaSpec {
    fn default() -> Self {
        TwoWayAnovaSpec {
            layout: TwoWayLayout::Indexed,
            interaction: true,
            comparison: Some(MeansComparison::Tukey),
            alpha: 0.05,
            extras: AnovaExtras::default(),
        }
    }
}

/// What [`Tool::PartialCorrelation`] does (Origin's Partial Correlation Coefficient, `pcorrcoef`): the chosen
/// columns are the variables; `controls` are the controlling variables, read from the same sheet. Pearson only.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PartialCorrSpec {
    pub controls: Vec<ColumnId>,
    /// Leave out every row where any variable or control has no number (default: pair by pair).
    pub listwise: bool,
    /// One-tailed instead of the default two-tailed test.
    pub one_tailed: bool,
    /// "Show Significance in Result Table": the p-value and df blocks (default off).
    pub show_significance: bool,
    /// "Flag Significant Correlations": a `*` after the coefficients whose p-value is below 0.05 (default off).
    pub flag_significant: bool,
}

/// What [`Tool::ThreeWayAnova`] does (Origin's Three-Way ANOVA, `ANOVAThreeWay`) on indexed data: four chosen
/// columns, the level of factor A, of factor B, of factor C and the data of each row. The Raw layout and the mean
/// plot of Origin's dialog are not built.
#[derive(Debug, Clone, PartialEq)]
pub struct ThreeWayAnovaSpec {
    /// The interactions in the model (Origin's Model tab; all on by default).
    pub terms: calc::ThreeWayTerms,
    /// Levene's test of equal variances ("Homogeneity Tests").
    pub levene: bool,
    /// Descriptive statistics of the effects ticked here (`calc::ThreeWayEffect`), and of all data.
    pub descriptive: Vec<calc::ThreeWayEffect>,
    pub descriptive_overall: bool,
    /// Means comparison methods (Origin lists the seven without Dunnett; several can be ticked).
    pub comparisons: Vec<MeansComparison>,
    pub comparison_alpha: f64,
    /// Grouping letters tables of the means comparisons (T840): one per method and effect (A, B, C, A*B, ...).
    pub letters: bool,
    /// Means plots, one graph per effect in the model and error kind (T840). Empty: none.
    pub means_plots: Vec<MeansError>,
    /// Power of the F tests for the actual sample size.
    pub power_actual: bool,
    /// Power for these hypothetical sample sizes (Origin's default `50 100 200`; empty: not asked).
    pub power_sizes: Vec<f64>,
    pub power_alpha: f64,
    /// Significance level of the F tests (Input tab).
    pub alpha: f64,
}

impl Default for ThreeWayAnovaSpec {
    /// Argos's own defaults (Origin's were not read from its dialog): all descriptive statistics, Tukey, no
    /// Levene and no power.
    fn default() -> Self {
        ThreeWayAnovaSpec {
            terms: calc::ThreeWayTerms::default(),
            levene: false,
            descriptive: calc::ThreeWayEffect::ALL.to_vec(),
            descriptive_overall: true,
            comparisons: vec![MeansComparison::Tukey],
            comparison_alpha: 0.05,
            letters: false,
            means_plots: Vec::new(),
            power_actual: false,
            power_sizes: Vec::new(),
            power_alpha: 0.05,
            alpha: 0.05,
        }
    }
}

/// Which pairs of cells the two-way means comparisons list (the "Interaction Comparison Type" of Origin's dialog).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RmCellComparison {
    /// The levels of B within each level of A.
    BWithinA,
    /// The levels of A within each level of B.
    AWithinB,
    #[default]
    Both,
}

/// What [`Tool::RmAnova`] does (Origin's One-Way and Two-Way Repeated Measures ANOVA) on indexed data: the chosen
/// columns are the level column(s) (one for the one-way design, factor A and factor B for the two-way design), the
/// data and the subject of each row, in this order. Every subject needs one number in every cell (with a
/// between-subjects factor: in every level of the repeated one). The Raw layout, the plots and the Output tab of
/// Origin's dialogs are not built.
#[derive(Debug, Clone, PartialEq)]
pub struct RmAnovaSpec {
    /// Two repeated factors (columns A, B, data, subject) instead of one (factor, data, subject).
    pub two_way: bool,
    /// The A*B interaction of the two-way design (Origin's "Interactions" box, off by default).
    pub interaction: bool,
    /// The factor of the two-way design that is not repeated (its "Repeat" box unticked): [`RmTerm::A`] or
    /// [`RmTerm::B`]. None: both are repeated.
    pub between: Option<RmTerm>,
    /// Descriptive statistics of the levels of A, of B (two-way) and of the A*B cells (two-way, with the interaction).
    pub descriptive: Vec<RmTerm>,
    /// Means comparison methods (the eight of Origin's dialog; Dunnett not with the mixed design).
    pub comparisons: Vec<MeansComparison>,
    /// The pairs of cells the two-way comparisons list when the interaction is in the model.
    pub cell_comparison: RmCellComparison,
    /// Dunnett's control level, counted from 0 in the order the levels first appear in the data; ignored by the
    /// other methods. In the two-way design it is the control of factor A.
    pub control: usize,
    /// Dunnett's control level of factor B of the two-way design, counted from 0; ignored otherwise.
    pub control_b: usize,
    pub comparison_alpha: f64,
    /// Significance level (Input tab): the confidence limits of the descriptive statistics and the verdicts.
    pub alpha: f64,
    /// Grouping letters tables of the means comparisons (T840); the cells of the two-way design get none.
    pub letters: bool,
    /// Means plot with the standard error as error bar (T840): one-way design only, SD is not offered.
    pub means_plots: Vec<MeansError>,
}

impl RmAnovaSpec {
    /// Origin's defaults as far as measured: the one-way run lists the descriptive statistics and Origin's
    /// two-way dialog starts with Interactions off; the comparison methods start with Tukey (Argos's own).
    pub fn new(two_way: bool) -> Self {
        RmAnovaSpec {
            two_way,
            interaction: false,
            between: None,
            cell_comparison: RmCellComparison::Both,
            descriptive: if two_way { vec![RmTerm::A, RmTerm::B] } else { vec![RmTerm::A] },
            comparisons: if two_way { Vec::new() } else { vec![MeansComparison::Tukey] },
            control: 0,
            control_b: 0,
            comparison_alpha: 0.05,
            alpha: 0.05,
            letters: false,
            means_plots: Vec::new(),
        }
    }
}

/// The pairwise comparisons after a rank test (Origin's "Multiple Comparisons" group).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RankComparisons {
    /// Run Dunn's test.
    pub dunn: bool,
    /// The adjustment of Dunn's p-values for the number of pairs.
    pub adjust: PAdjust,
    /// The significance level of the comparisons.
    pub alpha: f64,
}

impl Default for RankComparisons {
    fn default() -> Self {
        RankComparisons { dunn: false, adjust: PAdjust::Bonferroni, alpha: 0.05 }
    }
}

/// What [`Tool::MannWhitney`] does: two chosen columns, two independent samples.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MannWhitneySpec {
    /// The alternative about the first column: `Upper` is "tends to be larger".
    pub tail: Tail,
    /// Exact p-value (permutation distribution of the rank sum) instead of the normal approximation.
    pub exact: bool,
    pub alpha: f64,
    /// Indexed input: two chosen columns, the group of each row (text or numbers) and the data. The groups are taken
    /// in the order they first appear; there must be two.
    pub indexed: bool,
}

impl Default for MannWhitneySpec {
    fn default() -> Self {
        MannWhitneySpec { tail: Tail::Two, exact: false, alpha: 0.05, indexed: false }
    }
}

/// Which signed rank test [`SignedRankSpec`] runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SignedRankKind {
    /// Each chosen column against a hypothesized median.
    OneSample { median: f64 },
    /// Exactly two chosen columns; the rows where both have a number are paired and the first minus the
    /// second is tested.
    Paired,
}

/// What [`Tool::SignedRank`] does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SignedRankSpec {
    pub kind: SignedRankKind,
    pub tail: Tail,
    /// Decide with the exact p-value where there is one (up to 80 non-zero differences, as Origin reports
    /// it); the asymptotic one is always in the table.
    pub exact: bool,
    pub alpha: f64,
}

impl Default for SignedRankSpec {
    fn default() -> Self {
        SignedRankSpec { kind: SignedRankKind::OneSample { median: 0.0 }, tail: Tail::Two, exact: true, alpha: 0.05 }
    }
}

/// What [`Tool::KruskalWallis`] does: every chosen column is a group.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KruskalWallisSpec {
    pub alpha: f64,
    /// Indexed input: two chosen columns, the group of each row and the data.
    pub indexed: bool,
    /// Dunn's test of all pairs.
    pub comparisons: RankComparisons,
}

impl Default for KruskalWallisSpec {
    fn default() -> Self {
        KruskalWallisSpec { alpha: 0.05, indexed: false, comparisons: RankComparisons::default() }
    }
}

/// What [`Tool::Statistics`] (Origin's Statistics on Columns) writes: one flag per column of the result
/// table. The default is the original eleven columns.
#[derive(Debug, Clone, PartialEq)]
pub struct StatisticsSpec {
    pub n: bool,
    pub missing: bool,
    pub mean: bool,
    pub sd: bool,
    pub sem: bool,
    pub sum: bool,
    pub min: bool,
    pub q1: bool,
    pub median: bool,
    pub q3: bool,
    pub max: bool,
    /// The quantities beyond these, one result column each after them (T763).
    pub more: StatQuantities,
    /// Lower and upper confidence limit of the mean at `level` (the interval of the one-sample t-test).
    pub confidence_limits: bool,
    /// Confidence level of the limits, for example 0.95.
    pub level: f64,
    /// Percentiles in percent (0 to 100), one result column each, `P5`, `P97.5`, ... in the order given,
    /// after the other quantities (T244; Origin's quantile rule, see [`argos_calc::percentile_origin`]).
    pub percentiles: Vec<f64>,
    pub weights: StatWeights,
    /// The divisor of the variance.
    pub divisor: VarianceDivisor,
    /// Group columns: one data set per group (and column), with the group values in the result (T839). Empty for none.
    pub groups: Vec<ColumnId>,
    /// All chosen columns as one data set, in the order chosen (Origin's "Combined as Single Dataset").
    pub combined: bool,
    /// The Extreme Values table: the l lowest and l highest values of each data set, on a sheet of its own.
    pub extremes: bool,
    /// The interpolation rule of the quartiles, the median, the IQR and the percentiles (T839).
    pub quantile: QuantileMethod,
}

impl Default for StatisticsSpec {
    fn default() -> Self {
        StatisticsSpec {
            n: true,
            missing: true,
            mean: true,
            sd: true,
            sem: true,
            sum: true,
            min: true,
            q1: true,
            median: true,
            q3: true,
            max: true,
            more: StatQuantities::default(),
            confidence_limits: false,
            level: 0.95,
            percentiles: Vec::new(),
            weights: StatWeights::None,
            divisor: VarianceDivisor::Df,
            groups: Vec::new(),
            combined: false,
            extremes: false,
            quantile: QuantileMethod::Averaging,
        }
    }
}

impl StatisticsSpec {
    /// The quantities of Origin's `colstats` and the confidence limits; [`StatisticsSpec::add`] with `every` switches
    /// on the others as well.
    pub fn all() -> Self {
        use StatQuantity::{Cv, Iqr, Kurtosis, Skewness, Variance};
        StatisticsSpec {
            more: StatQuantities::of(&[Iqr, Variance, Skewness, Kurtosis, Cv]),
            confidence_limits: true,
            ..Self::default()
        }
    }
}

/// What [`Tool::RowStatistics`] (Origin's Statistics on Rows, `rowstats`) adds: one new column per chosen
/// quantity, behind the last chosen column, with one number per worksheet row computed across the chosen
/// columns.
#[derive(Debug, Clone, PartialEq)]
pub struct RowStatsSpec {
    pub mean: bool,
    pub sd: bool,
    pub sem: bool,
    pub min: bool,
    pub max: bool,
    pub n: bool,
    pub sum: bool,
    /// The quartiles of each row, as Origin's `rowquantiles` (T627, measured 2026-12-02: the quartile rule of
    /// Statistics on Columns, `quantile_origin`, over the row's numbers).
    pub q1: bool,
    pub median: bool,
    pub q3: bool,
    /// The number of missing cells among the chosen columns.
    pub missing: bool,
    /// The other quantities of Statistics on Columns, after these (T763). Without weights there is no sum of weights.
    pub more: StatQuantities,
    /// Lower and upper confidence limit of the mean of each row at `level` (T839), after the others.
    pub confidence_limits: bool,
    /// Confidence level of the limits, for example 0.95.
    pub level: f64,
    /// Percentiles in percent (0 to 100), one column each, after the limits' predecessors (T839).
    pub percentiles: Vec<f64>,
    /// The interpolation rule of the quartiles and the percentiles (T839).
    pub quantile: QuantileMethod,
}

impl Default for RowStatsSpec {
    /// Origin creates the mean and the standard deviation; the others are optional outputs of `rowstats`.
    fn default() -> Self {
        RowStatsSpec {
            mean: true,
            sd: true,
            sem: false,
            min: false,
            max: false,
            n: false,
            sum: false,
            q1: false,
            median: false,
            q3: false,
            missing: false,
            more: StatQuantities::default(),
            confidence_limits: false,
            level: 0.95,
            percentiles: Vec::new(),
            quantile: QuantileMethod::Averaging,
        }
    }
}

impl RowStatsSpec {
    /// Switches on a quantity by its name (command line and MCP server): `sem`, `min`, `max`, `n`, `sum`, `q1`,
    /// `median`, `q3`, `missing`, `limits` (also `cl` and `ci`), or a [`StatQuantity::key`] other than the sum of
    /// weights, which a row has no weights for.
    pub fn add(&mut self, name: &str) -> Result<(), String> {
        match name.trim().to_ascii_lowercase().as_str() {
            "limits" | "cl" | "ci" => self.confidence_limits = true,
            "sem" => self.sem = true,
            "min" => self.min = true,
            "max" => self.max = true,
            "n" => self.n = true,
            "sum" => self.sum = true,
            "q1" => self.q1 = true,
            "median" => self.median = true,
            "q3" => self.q3 = true,
            "missing" => self.missing = true,
            other => match StatQuantity::parse(other) {
                Some(q) if q != StatQuantity::SumWeights => self.more.set(q, true),
                _ => {
                    return Err(format!(
                        "unknown quantity {other:?}; use sem, min, max, n, sum, q1, median, q3, missing, limits, {}",
                        StatQuantity::keys().replace("sumweights, ", "")
                    ));
                }
            },
        }
        Ok(())
    }
}

/// What [`Tool::SignTest`] does: the paired sign test of exactly two columns. `Upper` is Origin's
/// "F(x) > G(y)".
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SignTestSpec {
    pub tail: Tail,
    pub alpha: f64,
}

impl Default for SignTestSpec {
    fn default() -> Self {
        SignTestSpec { tail: Tail::Two, alpha: 0.05 }
    }
}

/// What [`Tool::KsTwoSample`] does: two columns, two independent samples.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KsTwoSampleSpec {
    pub tail: Tail,
    pub alpha: f64,
    /// Indexed input, as [`MannWhitneySpec::indexed`].
    pub indexed: bool,
}

impl Default for KsTwoSampleSpec {
    fn default() -> Self {
        KsTwoSampleSpec { tail: Tail::Two, alpha: 0.05, indexed: false }
    }
}

/// What [`Tool::MedianTest`] does: every chosen column is a group (at least two).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MedianTestSpec {
    pub alpha: f64,
    /// Indexed input: two chosen columns, the group of each row and the data.
    pub indexed: bool,
    /// Dunn's test of all pairs, on the ranks of all numbers together.
    pub comparisons: RankComparisons,
}

impl Default for MedianTestSpec {
    fn default() -> Self {
        MedianTestSpec { alpha: 0.05, indexed: false, comparisons: RankComparisons::default() }
    }
}

/// What [`Tool::Friedman`] does: every chosen column is a treatment, every row a block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FriedmanSpec {
    pub alpha: f64,
    /// Indexed input: three chosen columns, the treatment of each row, the data and the subject (block); the design
    /// must be balanced.
    pub indexed: bool,
    /// Dunn's test of all pairs of treatments.
    pub comparisons: RankComparisons,
    /// The Wilcoxon-Nemenyi-McDonald-Thompson test, at the level of `comparisons`.
    pub nemenyi: bool,
}

impl Default for FriedmanSpec {
    fn default() -> Self {
        FriedmanSpec { alpha: 0.05, indexed: false, comparisons: RankComparisons::default(), nemenyi: false }
    }
}

/// What [`Tool::Grubbs`] and [`Tool::Dixon`] do: one outlier test per chosen column.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutlierSpec {
    /// Significance level. Dixon's table has 0.1, 0.05 and 0.01 only.
    pub alpha: f64,
}

impl Default for OutlierSpec {
    fn default() -> Self {
        OutlierSpec { alpha: 0.05 }
    }
}

/// What [`Tool::Correlation`] does: the coefficients of every pair of the chosen columns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CorrelationSpec {
    pub pearson: bool,
    pub spearman: bool,
    pub kendall: bool,
    /// Leave out every row where any column has no number (default: pair by pair).
    pub listwise: bool,
    /// Level for the sentence that names the significant pairs.
    pub alpha: f64,
}

impl Default for CorrelationSpec {
    fn default() -> Self {
        CorrelationSpec { pearson: true, spearman: false, kendall: false, listwise: false, alpha: 0.05 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Tool {
    Integrate(IntegrateSpec),
    IntegrateRanges(IntegrateRangesSpec),
    /// Charge of each sweep of a cyclic voltammogram (T296).
    CvCharge(CvChargeSpec),
    CurveMath(CurveMathSpec),
    ColumnMath(ColumnMathSpec),
    Convolution(ConvolutionSpec),
    /// Signal Processing > Deconvolution (T57).
    Deconvolution(DeconvolutionSpec),
    SignalCorrelation(SignalCorrelationSpec),
    LevelCrossing(LevelCrossingSpec),
    /// Signal Processing > Hilbert Transform (Origin's `hilbert`, measured; analysis-tools.md 13).
    Hilbert,
    Fft(FftSpec),
    /// Signal Processing > STFT (T57).
    Stft(StftSpec),
    Ifft(IfftSpec),
    FftFilter(FftFilterSpec),
    /// Signal Processing > IIR Filter (Origin's `dfilter`, OriginPro; compared with Origin in part, analysis-tools.md 17).
    IirFilter(IirSpec),
    /// Signal Processing > Apply IIR Filter (Origin's `dfilterapply`, OriginPro; documented, not measured;
    /// analysis-tools.md 17.1).
    IirApply(IirApplySpec),
    /// Signal Processing > FIR Filter (Origin 2027's FIR Filter app; documented, not measured; analysis-tools.md 17).
    FirFilter(FirSpec),
    Envelope(EnvelopeSpec),
    Coherence(CoherenceSpec),
    Decimate(DecimateSpec),
    /// Signal Processing > Wavelet > Decompose (Origin's `dwt`, measured; analysis-tools.md 19.2).
    WaveletDecompose(WaveletDecomposeSpec),
    /// Signal Processing > Wavelet > Multi-Scale DWT (Origin's `mdwt`, 19.9): the decomposition over several levels.
    WaveletMultiScale(MultiScaleSpec),
    /// Signal Processing > Wavelet > Reconstruction (Origin's `idwt`, measured; analysis-tools.md 19.3).
    WaveletReconstruct(WaveletReconstructSpec),
    /// Signal Processing > Wavelet > Denoise (Origin's `wtdenoise`, measured; analysis-tools.md 19.4).
    WaveletDenoise(WaveletDenoiseSpec),
    /// Signal Processing > Wavelet > Smooth (Origin's `wtsmooth`, measured; analysis-tools.md 19.5).
    WaveletSmooth(WaveletSmoothSpec),
    /// Signal Processing > Wavelet > Continuous Wavelet (Origin's `cwt`, measured; analysis-tools.md 19.6).
    ContinuousWavelet(CwtSpec),
    /// Mathematics > Trace Interpolation (Origin's `interp1trace`, measured; analysis-tools.md 16).
    TraceInterp(TraceInterpSpec),
    /// Data Manipulation: subtract the straight line through two points.
    SubtractLine(SubtractLineSpec),
    /// Data Manipulation: reduce duplicate X data.
    ReduceDup(ReduceDupSpec),
    /// Data Manipulation: reduce to evenly spaced X.
    ReduceX(ReduceOptions),
    /// Data Manipulation: reduce by group (Origin's `reducexy`, T801; analysis-tools.md 12.4).
    ReduceByGroup(ReduceByGroupSpec),
    /// Data Manipulation: curve translate X or Y.
    Translate(TranslateSpec),
    /// Mathematics: running median.
    MedianFilter(MedianFilterSpec),
    /// Fourier self-deconvolution: narrower bands beside each curve (T341, Argos's own).
    Fsd(FsdOptions),
    Differentiate(DiffOptions),
    Smooth(SmoothOptions),
    Normalize(NormalizeMethod),
    /// Origin's `normalize` with a reference (T260): `ref` (match a statistic of a column) or `cell`.
    NormalizeRef(NormalizeRef),
    SubtractBaseline(BaselineSpec),
    Interpolate(InterpSpec),
    FindPeaks(PeakOptions),
    PeakChain(PeakChainSpec),
    /// The Peak Analyzer's Create Baseline and Subtract Baseline goals.
    PeakBaseline(PeakBaselineSpec),
    Statistics(StatisticsSpec),
    TTest(TTestSpec),
    VarTest(VarTestSpec),
    PropTest(PropTestSpec),
    /// One- and two-sample Poisson rate tests (T267).
    PoissonTest(PoissonTestSpec),
    Anova(AnovaSpec),
    Histogram(HistogramSpec),
    /// Statistics > Descriptive Statistics > 2D Frequency Counts/Binning (Origin's `twoDBinning`): the
    /// points of a Y column against its X column, or of two chosen columns (X, then Y), counted in a grid
    /// of bins. A third chosen column is ignored, as in Origin.
    Binning2D(Bin2dOptions),
    /// Statistics > Descriptive Statistics > Discrete Frequency.
    DiscreteFrequency(DiscreteFreqSpec),
    Normality(NormalitySpec),
    /// Stem-and-leaf display (Origin 2026's app, T275).
    StemLeaf(calc::StemLeafOptions),
    Crosstab(CrosstabSpec),
    TwoWayAnova(TwoWayAnovaSpec),
    /// Statistics > ANOVA > Three-Way ANOVA.
    ThreeWayAnova(ThreeWayAnovaSpec),
    /// Statistics > ANOVA > One-Way and Two-Way Repeated Measures ANOVA.
    RmAnova(RmAnovaSpec),
    /// Statistics > Descriptive Statistics > Partial Correlation Coefficient.
    PartialCorrelation(PartialCorrSpec),
    MannWhitney(MannWhitneySpec),
    SignedRank(SignedRankSpec),
    KruskalWallis(KruskalWallisSpec),
    Correlation(CorrelationSpec),
    RowStatistics(RowStatsSpec),
    /// Statistics > Hypothesis Testing > Two-Sample and Pair-Sample t-Test on Rows (T790, `docs/spec/statistics.md`
    /// section 21.6): the columns of the first group, then those of the second.
    RowTTest(RowTTestSpec),
    SignTest(SignTestSpec),
    KsTwoSample(KsTwoSampleSpec),
    MedianTest(MedianTestSpec),
    Friedman(FriedmanSpec),
    Grubbs(OutlierSpec),
    Dixon(OutlierSpec),
    /// Statistics > Descriptive Statistics > Distribution Fit (T14, `docs/spec/statistics.md` section 16).
    DistFit(DistFitSpec),
    /// Probability plot and Q-Q plot against a distribution family; makes a graph.
    ProbPlot(ProbPlotSpec),
    /// Statistics > Multivariate Analysis > Principal Component Analysis (T29, `docs/spec/statistics.md` section 17).
    Pca(PcaSpec),
    /// Statistics > Multivariate Analysis > K-Means Cluster Analysis (T29, `docs/spec/statistics.md` section 18).
    Kmeans(KmeansSpec),
    /// Statistics > Multivariate Analysis > Discriminant Analysis (T778, `docs/spec/statistics.md` section 56):
    /// the training variables, then the group column.
    Discriminant(DiscriminantSpec),
    /// Statistics > ROC Curve (T29, `docs/spec/statistics.md` section 19): test variables, then the state column.
    Roc(RocSpec),
    /// Statistics > Regression > Quantile Regression (T342, `docs/spec/statistics.md` section 29): the
    /// independent columns, then the dependent column.
    QuantReg(QuantRegSpec),
    /// Statistics > Change Point Analysis (T346, `docs/spec/statistics.md` section 30): every chosen column is a
    /// series of its own.
    ChangePoint(ChangePointSpec),
    /// Statistics > Descriptive Statistics > Binned Scatter (T356, `docs/spec/statistics.md` section 31): X cut
    /// into bins, the mean Y of each.
    BinScatter(BinScatterSpec),
    /// Worksheet > Time Series Pivot (T358, `docs/spec/statistics.md` section 32): the Y columns summarized per
    /// calendar period of their date-time X.
    TimePivot(TimePivotSpec),
    /// Statistics > Manhattan Plot (T362, `docs/spec/statistics.md` section 33): group, position and p-value columns.
    Manhattan(ManhattanSpec),
    /// Statistics > Time Series Analysis > Autocorrelation (T363, `docs/spec/statistics.md` section 34): ACF, PACF and
    /// Ljung-Box of every chosen column.
    Acf(AcfSpec),
    /// Statistics > Statistical Process Control > Control Chart (T792, `docs/spec/statistics.md` section 59):
    /// variables, attribute and time-weighted control charts with the tests for special causes.
    ControlChart(ControlChartSpec),
    /// Statistics > Statistical Process Control > Rare Event Chart (T364, `docs/spec/statistics.md` section 35): a G
    /// or T chart of every chosen column.
    RareChart(RareChartSpec),
    /// Statistics > Statistical Process Control > Process Capability (T365, `docs/spec/statistics.md` section 36):
    /// normal or nonnormal capability of every chosen column.
    Capability(CapabilitySpec),
    /// Statistics > Statistical Process Control > Gage Study (T795, `docs/spec/statistics.md` section 60): gage R&R,
    /// Type 1 and linearity and bias.
    Gage(gage::GageSpec),
    /// Statistics > Survival Analysis > Distribution Overview Plot (T366, `docs/spec/statistics.md` section 37):
    /// time and censor columns.
    LifeDist(LifeDistSpec),
    /// Statistics > Survival Analysis > Distribution Analysis (Arbitrary Censoring) (T384, `docs/spec/statistics.md`
    /// section 47): start and end columns.
    LifeDistArbitrary(LifeDistArbitrarySpec),
    /// Statistics > Survival Analysis > Nonparametric Analysis (Arbitrary Censoring) (T409, `docs/spec/statistics.md`
    /// section 53): Turnbull's estimate from start and end columns.
    Turnbull(TurnbullSpec),
    /// Statistics > Survival Analysis > Life Data Regression (T391, `docs/spec/statistics.md` section 48): covariates,
    /// then the time and the censor column.
    LifeRegression(LifeRegressionSpec),
    /// Statistics > Survival Analysis > Cox Proportional Hazards (T408, `docs/spec/statistics.md` section 52):
    /// covariates, then the time and the censor column.
    Cox(CoxSpec),
    /// Statistics > Survival Analysis > Weibull Fit (T797, `docs/spec/statistics.md` section 20.5): time and censor.
    WeibullFit(WeibullFitSpec),
    /// Statistics > qPCR > Relative Quantification (T397, `docs/spec/statistics.md` section 50): group, target Ct and
    /// reference Ct columns.
    Qpcr(QpcrSpec),
    /// Statistics > qPCR > Standard Curve (T397): quantity and Ct columns of a dilution series.
    QpcrCurve(QpcrCurveSpec),
    /// Statistics > Western Blot Quantification (T584, `docs/spec/statistics.md` section 54): group, target band and
    /// loading-control band columns.
    Western(WesternSpec),
    /// Statistics > Stability Study (T368, `docs/spec/statistics.md` section 38): time, response and, optionally,
    /// batch columns.
    Stability(StabilitySpec),
    /// Statistics > Time Series Analysis > Seasonal Decomposition (T370, `docs/spec/statistics.md` section 40): trend,
    /// seasonal and residual of every chosen column.
    Decompose(DecomposeSpec),
    /// Statistics > Time Series Analysis > Stationarity Tests (T372, `docs/spec/statistics.md` section 41): ADF and
    /// KPSS of every chosen column, and Phillips-Perron too when its option is on.
    Stationarity(StationaritySpec),
    /// Statistics > Time Series Analysis > Exponential Smoothing Forecast (T374, `docs/spec/statistics.md` section 42):
    /// simple, Holt or Holt-Winters smoothing and forecasts of every chosen column.
    ExpSmooth(ExpSmoothSpec),
    /// Statistics > Time Series Analysis > Trend Analysis (T776, `docs/spec/statistics.md` section 57): a line, a
    /// parabola, exponential growth or a logistic curve through every chosen column over its rows.
    TrendAnalysis(TrendAnalysisSpec),
    /// Statistics > Time Series Analysis > Moving Average Smoothing (T776, `docs/spec/statistics.md` section 58).
    MovingAverage(MovingAverageSpec),
    /// Statistics > Time Series Analysis > ARIMA Forecast (T376, `docs/spec/statistics.md` section 43): ARIMA(p, d, q)
    /// by conditional least squares and forecasts of every chosen column.
    Arima(ArimaSpec),
    /// Statistics > Random Forest (T377, `docs/spec/statistics.md` section 44): predictor columns, then the
    /// response.
    RandomForest(RandomForestSpec),
    /// Statistics > Design of Experiments > Two-Level Factorial Design (T380, `docs/spec/statistics.md` section 45):
    /// reads no data; the design goes to a new sheet.
    FactorialDesign(FactorialDesignSpec),
    /// Mixture design: simplex lattice or centroid for one or more totals (T386).
    MixtureDesign(MixtureDesignSpec),
    /// Monte Carlo simulation: inputs drawn from distributions through a formula (T393).
    MonteCarlo(MonteCarloSpec),
    /// Statistics > Design of Experiments > Factorial Effects (T380): factor columns, then the response.
    FactorialEffects(FactorialEffectsSpec),
    /// Statistics > Two-Level Experiments > Split-Plot Design (T382): reads no data; the design goes to a new sheet.
    SplitPlotDesign(SplitPlotDesignSpec),
    /// Statistics > Two-Level Experiments > Split-Plot Effects (T382): whole plot, factors, response.
    SplitPlotEffects(SplitPlotEffectsSpec),
    /// Statistics > Survival Analysis > Kaplan-Meier Estimator (T29, `docs/spec/statistics.md` section 20): time,
    /// censor and, optionally, group columns.
    KaplanMeier(KaplanMeierSpec),
    /// Statistics > Descriptive Statistics > Graphical Summary (T40; `docs/spec/statistics.md` section 22).
    GraphSummary(GraphSummarySpec),
    AverageCurves(AverageSpec),
    Intersect(IntersectSpec),
    PolygonArea,
    /// Analysis > Fitting > Simulate Curve (T47, `docs/spec/fitting.md` section 13): a built-in fit function at typed
    /// parameters, as an X and a Y column on a new sheet. Reads no data except an optional X column.
    SimulateCurve(SimulateCurveSpec),
    /// Analysis > Mathematics > XYZ > XYZ Surface Area (T91, `docs/spec/analysis-tools.md` section 18): the columns are
    /// X, Y and Z, in this order; one row of results (area, points, triangles).
    XyzArea,
    /// XYZ Trace Interpolation of three columns (X, Y, Z), Origin's `interpxyz`.
    XyzTraceInterp(TraceInterpSpec),
    /// Analysis > Mathematics > XYZ > Interpolate Z from XY (T789, Origin's `interp2`): the Z of the surface through
    /// XYZ points, read at the places of two more columns (X, Y); the method and its settings are the gridding's
    /// (`docs/spec/matrices.md`, section 5b). The result is one column at the end of the sheet, as XYZ Trace Interpolation,
    /// or a new sheet.
    InterpolateZ(crate::matrix_grid::GridOptions),
    /// Analysis > Fitting > Simulate Surface (T91, `docs/spec/fitting.md` section 16): XYZ data of a surface fit function
    /// on a grid, with noise, as X, Y and Z columns on a new sheet. Reads no data.
    SimulateSurface(SimulateSurfaceSpec),
}

impl Tool {
    /// For a nonparametric test that reads indexed data (a factor column and a data column), how to name it.
    fn indexed_rank_test(&self) -> Option<&'static str> {
        match self {
            Tool::MannWhitney(s) if s.indexed => Some("the Mann-Whitney test"),
            Tool::KsTwoSample(s) if s.indexed => Some("the Kolmogorov-Smirnov test"),
            Tool::KruskalWallis(s) if s.indexed => Some("the Kruskal-Wallis ANOVA"),
            Tool::MedianTest(s) if s.indexed => Some("the median test"),
            Tool::Friedman(s) if s.indexed => Some("the Friedman ANOVA"),
            _ => None,
        }
    }

    /// The name used for the undo step and for result sheets.
    pub fn name(&self) -> &'static str {
        match self {
            Tool::Integrate(_) => "Integrate",
            Tool::IntegrateRanges(_) => "Integrate ranges",
            Tool::CvCharge(_) => "CV charge",
            Tool::CurveMath(spec) => match (spec.operand, spec.op) {
                (CurveOperand::Reference(_), CurveOp::Subtract) => "Subtract reference",
                _ => "Curve math",
            },
            Tool::ColumnMath(_) => "Column math",
            Tool::Convolution(_) => "Convolution",
            Tool::Deconvolution(_) => "Deconvolution",
            Tool::Stft(_) => "STFT",
            Tool::SignalCorrelation(_) => "Signal correlation",
            Tool::LevelCrossing(_) => "Level crossing",
            Tool::Hilbert => "Hilbert transform",
            Tool::Fft(_) => "FFT",
            Tool::Ifft(_) => "IFFT",
            Tool::FftFilter(_) => "FFT filter",
            Tool::IirFilter(_) => "IIR filter",
            Tool::IirApply(_) => "Apply IIR filter",
            Tool::FirFilter(_) => "FIR filter",
            Tool::Envelope(_) => "Envelope",
            Tool::Coherence(_) => "Coherence",
            Tool::Decimate(_) => "Decimation",
            Tool::WaveletDecompose(_) => "Wavelet decomposition",
            Tool::WaveletMultiScale(_) => "Multi-scale wavelet decomposition",
            Tool::WaveletReconstruct(_) => "Wavelet reconstruction",
            Tool::WaveletDenoise(_) => "Wavelet denoising",
            Tool::WaveletSmooth(_) => "Wavelet smoothing",
            Tool::ContinuousWavelet(_) => "Continuous wavelet transform",
            Tool::TraceInterp(_) => "Trace interpolation",
            Tool::SubtractLine(_) => "Subtract straight line",
            Tool::ReduceDup(_) => "Reduce duplicate X data",
            Tool::ReduceX(_) => "Reduce to evenly spaced X",
            Tool::ReduceByGroup(_) => "Reduce by group",
            Tool::Translate(spec) => match spec.axis {
                TranslateAxis::X => "Translate X",
                TranslateAxis::Y => "Translate Y",
            },
            Tool::MedianFilter(_) => "Median filter",
            Tool::Fsd(_) => "Fourier self-deconvolution",
            Tool::Differentiate(_) => "Differentiate",
            Tool::Smooth(_) => "Smooth",
            Tool::Normalize(_) | Tool::NormalizeRef(_) => "Normalize",
            Tool::SubtractBaseline(_) => "Subtract baseline",
            Tool::Interpolate(_) => "Interpolate",
            Tool::FindPeaks(_) => "Find peaks",
            Tool::PeakChain(_) => "Analyze peaks",
            Tool::PeakBaseline(s) => {
                if s.subtract {
                    "Subtract baseline"
                } else {
                    "Create baseline"
                }
            }
            Tool::Statistics(_) => "Statistics",
            Tool::TTest(spec) => match spec.kind {
                TTestKind::OneSample { .. } => "One-sample t-test",
                TTestKind::TwoSample { .. } => "Two-sample t-test",
                TTestKind::Paired { .. } => "Paired t-test",
            },
            Tool::Anova(_) => "One-way ANOVA",
            Tool::Histogram(_) => "Histogram",
            Tool::Binning2D(_) => "2D frequency counts",
            Tool::DiscreteFrequency(_) => "Discrete frequency",
            Tool::Normality(_) => "Normality test",
            Tool::StemLeaf(_) => "Stem-and-leaf plot",
            Tool::Crosstab(_) => "Cross tabulation",
            Tool::TwoWayAnova(_) => "Two-way ANOVA",
            Tool::ThreeWayAnova(_) => "Three-way ANOVA",
            Tool::RmAnova(spec) if spec.two_way => "Two-way repeated measures ANOVA",
            Tool::RmAnova(_) => "One-way repeated measures ANOVA",
            Tool::PartialCorrelation(_) => "Partial correlation",
            Tool::MannWhitney(_) => "Mann-Whitney test",
            Tool::SignedRank(spec) => match spec.kind {
                SignedRankKind::OneSample { .. } => "One-sample Wilcoxon signed rank test",
                SignedRankKind::Paired => "Paired Wilcoxon signed rank test",
            },
            Tool::KruskalWallis(_) => "Kruskal-Wallis test",
            Tool::Correlation(_) => "Correlation coefficients",
            Tool::RowStatistics(_) => "Statistics on rows",
            Tool::RowTTest(spec) if spec.paired => "Pair-sample t-test on rows",
            Tool::RowTTest(_) => "Two-sample t-test on rows",
            Tool::SignTest(_) => "Sign test",
            Tool::KsTwoSample(_) => "Two-sample Kolmogorov-Smirnov test",
            Tool::MedianTest(_) => "Median test",
            Tool::Friedman(_) => "Friedman ANOVA",
            Tool::Grubbs(_) => "Grubbs test",
            Tool::Dixon(_) => "Dixon's Q test",
            Tool::VarTest(spec) => match spec.kind {
                VarTestKind::OneSample { .. } => "One-sample test for variance",
                VarTestKind::TwoSample { .. } => "Two-sample test for variance",
            },
            Tool::PropTest(spec) => match spec.kind {
                PropTestKind::OneSample { .. } => "One-sample proportion test",
                PropTestKind::TwoSample { .. } => "Two-sample proportion test",
            },
            Tool::PoissonTest(spec) => match spec.kind {
                PoissonTestKind::OneSample { .. } => "One-sample Poisson rate test",
                PoissonTestKind::TwoSample { .. } => "Two-sample Poisson rate test",
            },
            Tool::DistFit(_) => "Distribution fit",
            Tool::ProbPlot(spec) => match spec.kind {
                ProbPlotKind::Probability => "Probability plot",
                ProbPlotKind::QQ => "Q-Q plot",
            },
            Tool::Pca(_) => "Principal component analysis",
            Tool::Kmeans(_) => "K-means cluster analysis",
            Tool::Discriminant(_) => "Discriminant analysis",
            Tool::Roc(_) => "ROC curve",
            Tool::QuantReg(_) => "Quantile regression",
            Tool::ChangePoint(_) => "Change point analysis",
            Tool::BinScatter(_) => "Binned scatter",
            Tool::TimePivot(_) => "Time series pivot",
            Tool::Manhattan(_) => "Manhattan plot",
            Tool::Acf(_) => "Autocorrelation",
            Tool::ControlChart(_) => "Control chart",
            Tool::RareChart(_) => "Rare event chart",
            Tool::Capability(_) => "Process capability",
            Tool::Gage(s) => gage::tool_name(s),
            Tool::LifeDist(_) => "Distribution overview",
            Tool::LifeDistArbitrary(_) => "Distribution analysis (arbitrary censoring)",
            Tool::Turnbull(_) => "Nonparametric analysis (arbitrary censoring)",
            Tool::LifeRegression(_) => "Life data regression",
            Tool::Cox(_) => "Cox proportional hazards",
            Tool::WeibullFit(_) => "Weibull fit",
            Tool::Qpcr(_) => "qPCR relative quantification",
            Tool::QpcrCurve(_) => "qPCR standard curve",
            Tool::Western(_) => "Western blot quantification",
            Tool::Stability(_) => "Stability study",
            Tool::Decompose(_) => "Seasonal decomposition",
            Tool::Stationarity(_) => "Stationarity tests",
            Tool::ExpSmooth(_) => "Exponential smoothing forecast",
            Tool::TrendAnalysis(_) => "Trend analysis",
            Tool::MovingAverage(_) => "Moving average smoothing",
            Tool::Arima(_) => "ARIMA forecast",
            Tool::RandomForest(_) => "Random forest",
            Tool::FactorialDesign(_) => "Two-level factorial design",
            Tool::MixtureDesign(_) => "Mixture design",
            Tool::MonteCarlo(_) => "Monte Carlo simulation",
            Tool::FactorialEffects(_) => "Factorial effects",
            Tool::SplitPlotDesign(_) => "Split-plot design",
            Tool::SplitPlotEffects(_) => "Split-plot effects",
            Tool::KaplanMeier(_) => "Kaplan-Meier estimator",
            Tool::GraphSummary(_) => "Graphical summary",
            Tool::AverageCurves(_) => "Average/merge multiple curves",
            Tool::Intersect(_) => "Intersect",
            Tool::PolygonArea => "Polygon area",
            Tool::SimulateCurve(_) => "Simulate curve",
            Tool::XyzArea => "XYZ surface area",
            Tool::XyzTraceInterp(_) => "XYZ trace interpolation",
            Tool::InterpolateZ(_) => "Interpolate Z from XY",
            Tool::SimulateSurface(_) => "Simulate surface",
        }
    }

    fn sheet_prefix(&self) -> &'static str {
        match self {
            Tool::Integrate(_) | Tool::IntegrateRanges(_) => "Integrate",
            Tool::CvCharge(_) => "CVCharge",
            Tool::CurveMath(_) | Tool::ColumnMath(_) => "Math",
            Tool::Convolution(_) => "Convolution",
            Tool::Deconvolution(_) => "Deconvolution",
            Tool::Stft(_) => "STFT",
            Tool::SignalCorrelation(_) => "Correlation",
            Tool::LevelCrossing(_) => "LevelCrossing",
            Tool::Hilbert => "Hilbert",
            Tool::Fft(_) => "FFT",
            Tool::Ifft(_) => "IFFT",
            Tool::FftFilter(_) => "FFTFilter",
            Tool::IirFilter(_) | Tool::IirApply(_) => "IIRFilter",
            Tool::FirFilter(_) => "FIRFilter",
            Tool::Envelope(_) => "Envelope",
            Tool::Coherence(_) => "Coherence",
            Tool::Decimate(_) => "Decimate",
            Tool::WaveletDecompose(_) => "DWT",
            Tool::WaveletMultiScale(_) => "MDWT",
            Tool::WaveletReconstruct(_) => "IDWT",
            Tool::WaveletDenoise(_) => "WTDenoise",
            Tool::WaveletSmooth(_) => "WTSmooth",
            Tool::ContinuousWavelet(_) => "CWTResults",
            Tool::TraceInterp(_) => "TraceInterp",
            Tool::ReduceX(_) => "Reduced",
            Tool::ReduceByGroup(_) => "ReducedXY",
            Tool::ReduceDup(_) => "ReduceDup",
            Tool::Translate(_) => "Translate",
            Tool::Interpolate(_) => "Interpolate",
            Tool::FindPeaks(_) => "Peaks",
            Tool::PeakChain(_) | Tool::PeakBaseline(_) => "PeakAnalysis",
            Tool::Statistics(_) => "Statistics",
            Tool::TTest(_) => "TTest",
            Tool::VarTest(_) => "VarTest",
            Tool::PropTest(_) => "PropTest",
            Tool::PoissonTest(_) => "PoissonRate",
            Tool::Anova(_) => "ANOVA",
            Tool::Histogram(_) => "Histogram",
            Tool::Binning2D(_) => "Binning2D",
            Tool::DiscreteFrequency(_) => "DiscretFreq",
            Tool::Normality(_) => "Normality",
            Tool::StemLeaf(_) => "StemLeaf",
            Tool::Crosstab(_) => "Crosstab",
            Tool::TwoWayAnova(_) => "ANOVA2Way",
            Tool::ThreeWayAnova(_) => "ANOVA3Way",
            Tool::RmAnova(spec) if spec.two_way => "ANOVATwoWayRM",
            Tool::RmAnova(_) => "ANOVAOneWayRM",
            Tool::PartialCorrelation(_) => "PartialCorr",
            Tool::MannWhitney(_) => "MannWhitney",
            Tool::SignedRank(_) => "SignedRank",
            Tool::KruskalWallis(_) => "KruskalWallis",
            Tool::Correlation(_) => "Correlation",
            Tool::SignTest(_) => "SignTest",
            Tool::KsTwoSample(_) => "KolmogorovSmirnov",
            Tool::MedianTest(_) => "MedianTest",
            Tool::Friedman(_) => "Friedman",
            Tool::Grubbs(_) => "Grubbs",
            Tool::Dixon(_) => "Dixon",
            Tool::DistFit(_) => "DistFit",
            Tool::ProbPlot(spec) => match spec.kind {
                ProbPlotKind::Probability => "ProbPlot",
                ProbPlotKind::QQ => "QQPlot",
            },
            Tool::Pca(_) => "PCA",
            Tool::Kmeans(_) => "KMeans",
            Tool::Discriminant(_) => "Discrim",
            Tool::Roc(_) => "ROC",
            Tool::QuantReg(_) => "QuantReg",
            Tool::ChangePoint(_) => "ChangePoint",
            Tool::BinScatter(_) => "BinScatter",
            Tool::TimePivot(_) => "TimePivot",
            Tool::Manhattan(_) => "Manhattan",
            Tool::Acf(_) => "ACF",
            Tool::ControlChart(_) => "ControlChart",
            Tool::RareChart(_) => "RareChart",
            Tool::Capability(_) => "Capability",
            Tool::Gage(s) => gage::sheet_prefix(s),
            Tool::LifeDist(_) => "LifeDist",
            Tool::LifeDistArbitrary(_) => "LifeInterval",
            Tool::Turnbull(_) => "Turnbull",
            Tool::LifeRegression(_) => "LifeReg",
            Tool::Cox(_) => "Cox",
            Tool::WeibullFit(_) => "WeibullFit",
            Tool::Qpcr(_) => "qPCR",
            Tool::QpcrCurve(_) => "qPCRCurve",
            Tool::Western(_) => "WesternBlot",
            Tool::Stability(_) => "Stability",
            Tool::Decompose(_) => "Decompose",
            Tool::Stationarity(_) => "Stationarity",
            Tool::ExpSmooth(_) => "Forecast",
            Tool::TrendAnalysis(_) => "TrendAnalysis",
            Tool::MovingAverage(_) => "MASmooth",
            Tool::Arima(_) => "ARIMA",
            Tool::RandomForest(_) => "RandomForest",
            Tool::FactorialDesign(_) => "Design",
            Tool::MixtureDesign(_) => "Mixture",
            Tool::MonteCarlo(_) => "MonteCarlo",
            Tool::FactorialEffects(_) => "Effects",
            Tool::SplitPlotDesign(_) => "SplitPlot",
            Tool::SplitPlotEffects(_) => "SplitEffects",
            Tool::KaplanMeier(_) => "KaplanMeier",
            Tool::GraphSummary(_) => "GraphSummary",
            Tool::AverageCurves(s) if s.merge.is_some() => "MergeResult",
            Tool::AverageCurves(_) => "AverageResult",
            Tool::Intersect(_) => "Intersect",
            Tool::PolygonArea => "PolygonArea",
            Tool::SimulateCurve(_) => "Simulate",
            Tool::XyzArea => "XYZArea",
            Tool::XyzTraceInterp(_) => "XYZTraceInterp",
            Tool::InterpolateZ(_) => "InterpolateZ",
            Tool::SimulateSurface(_) => "SimulateSurface",
            _ => "Result",
        }
    }
}

/// Where the one-value-per-row results of a tool go (the Output node of the analysis windows). Tools
/// that write a table of numbers always use a new sheet.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub enum OutputTarget {
    /// New columns directly after each input column (ADR 0005).
    #[default]
    NextToInput,
    /// A new sheet in the same workbook, with an X and a Y column per input column.
    NewSheet,
    /// Existing columns of the input sheet, one per result column in order; their values and
    /// labels are replaced.
    Existing(Vec<ColumnId>),
}

/// What Origin's `normalize` methods `ref` and `cell` refer to (T260).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum NormalizeRef {
    /// Scale each column so that its statistic equals that of `column` (Origin's `ref` with `type`).
    Column { column: ColumnId, stat: RefStat },
    /// Divide each column by the value of `column` at `row` (0-based; Origin's `cell`).
    Cell { column: ColumnId, row: usize },
}

/// One run of a tool: the Y columns to work on (all in one sheet), the rows
/// and the tool with its options.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub columns: Vec<ColumnId>,
    pub rows: RowRange,
    pub tool: Tool,
}

/// A table of results: one row per input column.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ResultTable {
    /// Header of each numeric column.
    pub headers: Vec<String>,
    /// Unit of each numeric column when every row has the same unit there; empty when the rows
    /// differ (see [`ResultTable::mixed_units`] and `row_units`).
    pub units: Vec<String>,
    /// A label (which input column) and one number per header.
    pub rows: Vec<(String, Vec<f64>)>,
    /// The unit of every number, row by row. Input columns can have different units (the A and
    /// mA columns of a CH Instruments import), so one unit per table column is not enough.
    pub row_units: Vec<Vec<String>>,
    /// The columns whose numbers are dates, with the format to show them in; most tools have none.
    pub date_columns: Vec<(usize, NumberFormat)>,
}

impl ResultTable {
    fn new(headers: &[&str]) -> Self {
        ResultTable { headers: headers.iter().map(|h| h.to_string()).collect(), ..Default::default() }
    }

    /// Adds a row and updates the shared units.
    fn push_row(&mut self, label: String, values: Vec<f64>, units: Vec<String>) {
        self.rows.push((label, values));
        self.row_units.push(units);
        // Kept up to date row by row (a rescan of all rows here made big tables quadratic).
        let last = self.rows.len() - 1;
        if last == 0 {
            self.units = (0..self.headers.len()).map(|i| self.unit(0, i).to_string()).collect();
        } else {
            for i in 0..self.headers.len() {
                if self.unit(last, i) != self.unit(0, i) {
                    self.units[i].clear();
                }
            }
        }
    }

    /// The unit of the number in row `row`, column `col`.
    pub fn unit(&self, row: usize, col: usize) -> &str {
        self.row_units.get(row).and_then(|u| u.get(col)).map_or("", String::as_str)
    }

    /// The text of a number that is a date (see `date_columns`); `None` for other columns and missing values.
    pub fn date_text(&self, col: usize, value: f64) -> Option<String> {
        let (_, format) = self.date_columns.iter().find(|(c, _)| *c == col)?;
        value.is_finite().then(|| format.format(value))
    }

    /// True if the rows of column `col` do not all have the same unit.
    pub fn mixed_units(&self, col: usize) -> bool {
        (1..self.rows.len()).any(|r| self.unit(r, col) != self.unit(0, col))
    }
}

/// Gives the plots of a layer the kinds, labels and colours of a planned graph, and its axes the titles and scales.
fn style_layer(l: &mut crate::graph::Layer, plan: &dist::XyGraph, ids: &[ColumnId]) {
    for (plot, spec) in l.plots.iter_mut().zip(&plan.plots) {
        plot.kind = spec.kind;
        plot.label = Some(spec.label.clone());
    }
    l.apply_palette();
    // A reference line takes the colour of the points it belongs to.
    for (i, spec) in plan.plots.iter().enumerate() {
        if let Some(of) = spec.line_of {
            let colour = l.plots[of].symbol.color;
            l.plots[i].line.color = colour;
            l.plots[i].symbol.color = colour;
            l.plots[i].auto_color = false;
        }
    }
    l.x_axis.scale = plan.x_scale;
    l.y_axis.scale = plan.y_scale;
    l.x_axis.title = Some(plan.x_title.clone());
    l.y_axis.title = Some(plan.y_title.clone());
    apply_look(l, &plan.look, ids);
}

/// Applies the looks of a planned graph (fixed limits, lines through zero, colours, labels) to its first layer.
fn apply_look(l: &mut crate::graph::Layer, look: &dist::Look, ids: &[ColumnId]) {
    if let Some((a, b)) = look.x_range {
        l.x_axis.min = Some(a);
        l.x_axis.max = Some(b);
    }
    if let Some((a, b)) = look.y_range {
        l.y_axis.min = Some(a);
        l.y_axis.max = Some(b);
    }
    if let Some(a) = look.y_min {
        l.y_axis.min = Some(a);
    }
    l.x_axis.major_step = look.x_step.or(l.x_axis.major_step);
    l.y_axis.major_step = look.y_step.or(l.y_axis.major_step);
    if !look.x_ticks.is_empty() {
        l.x_axis.special_ticks.clone_from(&look.x_ticks);
        l.x_axis.special_ticks_only = true;
    }
    if let Some(angle) = look.x_tick_angle {
        l.x_axis.tick_label_angle_deg = angle;
    }
    if look.no_legend {
        l.legend.visible = false;
    }
    if let Some(columns) = look.legend_columns {
        l.legend.position = crate::graph::LegendPosition::TopLeft;
        l.legend.columns = columns;
    }
    if look.legend_top_left {
        l.legend.position = crate::graph::LegendPosition::TopLeft;
    }
    if look.cross_lines {
        l.x_axis.additional_line = Some(0.0);
        l.y_axis.additional_line = Some(0.0);
    }
    if look.box_frame {
        for axis in [&mut l.x_axis, &mut l.y_axis] {
            axis.show_opposite = true;
            axis.opposite_ticks = false;
        }
    }
    for &(i, color) in &look.colors {
        if let Some(p) = l.plots.get_mut(i) {
            p.line.color = color;
            p.symbol.color = color;
            p.auto_color = false;
        }
    }
    for &(i, shape, size, color) in &look.symbols {
        if let Some(p) = l.plots.get_mut(i) {
            p.symbol.shape = shape;
            p.symbol.size_pt = size;
            if let Some(c) = color {
                p.symbol.color = c;
                p.auto_color = false;
            }
        }
    }
    for &i in &look.dotted {
        if let Some(p) = l.plots.get_mut(i) {
            p.line.dash = crate::graph::Dash::Dot;
        }
    }
    if let Some(c) = &look.control {
        c.apply(l, ids);
    }
    for &(i, col) in &look.bases {
        if let Some(p) = l.plots.get_mut(i) {
            p.y_base = Some(ids[col]);
        }
    }
    for &(i, col) in &look.groups {
        if let Some(p) = l.plots.get_mut(i) {
            p.indexed = Some(crate::graph::Indexed { group: ids[col], subset: None, error: Default::default() });
        }
    }
    for &(i, col, color) in &look.labels {
        if let Some(p) = l.plots.get_mut(i) {
            let mut font = crate::graph::Font::new("Arial", look.label_pt.unwrap_or(18.0));
            font.color = color;
            p.decor.labels = crate::graph::DataLabels {
                enable: true,
                form: crate::graph::LabelForm::Column { column: ids[col] },
                position: crate::graph::LabelPosition::Right,
                font,
                ..Default::default()
            };
        }
    }
}

/// What a tool did.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub book: WindowId,
    /// Index of the sheet that holds the input columns.
    pub sheet: usize,
    /// Columns that were added, in the order of the input columns.
    pub new_columns: Vec<ColumnId>,
    /// Index of the sheet that was added for the results, if any (`None` with columns beside the input).
    pub new_sheet: Option<usize>,
    /// Indices of further result sheets after `new_sheet` (the Integrate goal of the Peak Analyzer
    /// writes three per input, as Origin 2016), and the sheets of an IIR filter whose result is beside the input.
    pub more_sheets: Vec<usize>,
    /// The graph that was added (a histogram's column plot), if any.
    pub new_graph: Option<WindowId>,
    /// Further graphs that the tool added (principal component analysis draws up to three), in drawing order.
    pub more_graphs: Vec<WindowId>,
    /// The numbers per input column (integration, statistics, peak counts).
    pub table: Option<ResultTable>,
    /// One sentence for a status line, for example "Integrate: 3 columns, results in sheet Integrate1".
    pub message: String,
    /// Further plain-English lines, for example the goodness of fit of a multi-peak fit.
    pub notes: Vec<String>,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum AnalysisError {
    #[error("no columns were chosen")]
    NoColumns,
    #[error("there is no column with id {0:?}")]
    NoSuchColumn(ColumnId),
    #[error("the chosen columns are not all in the same sheet")]
    DifferentSheets,
    #[error("column {0} holds text; this tool needs numbers")]
    NotNumeric(String),
    #[error("column {0} is empty")]
    Empty(String),
    #[error("rows {0} to {1} are not a valid range for column {2}, which has {3} rows")]
    BadRows(usize, usize, String, usize),
    #[error("column {0} has no row whose X value lies between {1} and {2}")]
    NoRowsInXRange(String, f64, f64),
    #[error("column {0} has fewer than two rows with both an X and a Y value in the chosen range")]
    TooFewPoints(String),
    #[error("{0}")]
    BadOption(String),
    #[error("there is no such sheet")]
    NoSuchSheet,
    #[error(
        "column {column} mirrors {source_column}, so its rows cannot be sorted or filtered here; sort or filter {sheet} instead, or first choose Stop Mirroring in the column's properties"
    )]
    Mirror { column: String, source_column: String, sheet: String },
    #[error(
        "column {column} is calculated from columns whose rows would not move, so it cannot be sorted here; sort the columns its formula reads instead"
    )]
    CalculatedKey { column: String },
    #[error("{0}")]
    Condition(String),
}

fn local_span_text(span: calc::LocalSpan, npts: usize) -> String {
    match span {
        calc::LocalSpan::Proportion(p) => format!("span {p}"),
        calc::LocalSpan::Points => format!("{npts} points"),
    }
}

/// The words Origin 2016 writes for a normalize method in the result's comments (T300, measured with
/// `rnormalize method:=0..10`): "Divided by 1", "Normalize to [0, 1]", "Transfer to N(0, 1)",
/// "Divided by Max", ... The [0, 100] wording is Argos's (that method was not in the probe).
fn normalize_method_text(method: NormalizeMethod) -> String {
    match method {
        NormalizeMethod::Divide(v) => format!("Divided by {v}"),
        NormalizeMethod::ZeroToOne => "Normalize to [0, 1]".into(),
        NormalizeMethod::ZeroToHundred => "Normalize to [0, 100]".into(),
        NormalizeMethod::ZScore => "Transfer to N(0, 1)".into(),
        NormalizeMethod::Max => "Divided by Max".into(),
        NormalizeMethod::Min => "Divided by Min".into(),
        NormalizeMethod::Mean => "Divided by Mean".into(),
        NormalizeMethod::Median => "Divided by Median".into(),
        NormalizeMethod::Sd => "Divided by SD".into(),
        NormalizeMethod::Norm => "Divided by Norm".into(),
        NormalizeMethod::Mode => "Divided by Mode".into(),
        NormalizeMethod::Sum => "Divided by Sum".into(),
        NormalizeMethod::MatchStat { stat, .. } => format!("Matched {} of a reference", stat.label()),
    }
}

/// The number after the highest long name `Normalized<n>` in the sheet, 1 when there is none: Origin
/// went on with Normalized3 after a first run made Normalized1 and Normalized2 (T300).
fn next_normalized_index(sheet: &Worksheet) -> usize {
    next_label_index(sheet, "Normalized")
}

/// The number after the highest long name `<prefix><n>` in the sheet, 1 when there is none.
fn next_label_index(sheet: &Worksheet, prefix: &str) -> usize {
    sheet
        .columns
        .iter()
        .filter_map(|c| c.long_name.strip_prefix(prefix)?.parse::<usize>().ok())
        .max()
        .map_or(1, |n| n + 1)
}

/// Origin 2016's word for an interpolation method in the result's comment (T302, measured with
/// `interp1xy method:=0..3`).
fn interp_method_text(method: InterpMethod) -> &'static str {
    match method {
        InterpMethod::Linear => "Linear",
        InterpMethod::CubicSpline => "Spline",
        InterpMethod::BSpline => "B-Spline",
        InterpMethod::Akima => "Akima spline",
    }
}

/// A column to add next to its source column.
struct NewColumn {
    after: ColumnId,
    long_name: String,
    units: String,
    comments: String,
    data: Vec<f64>,
}

/// Columns for a new result sheet (an X and Y pair per input column).
struct SheetColumn {
    designation: Designation,
    long_name: String,
    units: String,
    comments: String,
    data: ColumnData,
}

/// The data one input column contributes to a tool run.
/// How the missing values inside a signal are taken (trailing ones are always dropped: they are the padding of a
/// shorter column).
#[derive(Clone, Copy, PartialEq)]
enum Missing {
    /// Read as 0 (Origin 2016's `conv`, `deconv` and `hilbert`, T673, and `dwt` and `idwt`, T676; measured
    /// 2026-12-08).
    Zero,
    /// Left out (Origin 2016's `corr1`, T673: 1, --, 3, --, 5 correlates as 1, 3, 5).
    Skip,
}

/// The values of a signal with its missing values taken as `missing` says ([`signal_values`] refuses them).
fn signal_values_with(v: &[f64], name: &str, missing: Missing) -> Result<Vec<f64>, AnalysisError> {
    let end = v.iter().rposition(|x| !x.is_nan()).map_or(0, |i| i + 1);
    let v = &v[..end];
    if v.iter().any(|x| x.is_infinite()) {
        return Err(AnalysisError::BadOption(format!("column {name} has infinite values")));
    }
    let v: Vec<f64> = match missing {
        Missing::Zero => v.iter().map(|x| if x.is_nan() { 0.0 } else { *x }).collect(),
        Missing::Skip => v.iter().copied().filter(|x| !x.is_nan()).collect(),
    };
    if v.is_empty() {
        return Err(AnalysisError::TooFewPoints(name.to_string()));
    }
    Ok(v)
}

/// `values` (one for each of the rows `kept`, in order) at those rows of `len` rows, the others missing.
fn put_back(values: &[f64], kept: &[usize], len: usize) -> Vec<f64> {
    let mut out = vec![f64::NAN; len];
    for (&i, &v) in kept.iter().zip(values) {
        out[i] = v;
    }
    out
}

/// The values of a signal for the other signal processing tools: trailing missing values dropped, a missing value
/// inside refused (Argos's choice where Origin was not measured; Origin's FFT refuses them too, T673).
fn signal_values(v: &[f64], name: &str) -> Result<Vec<f64>, AnalysisError> {
    signal_values_from(v, name, 0)
}

/// [`signal_values`] of the rows of a worksheet from `first` (0-based) on: a refusal names the worksheet's row.
fn signal_values_from(v: &[f64], name: &str, first: usize) -> Result<Vec<f64>, AnalysisError> {
    let end = v.iter().rposition(|x| !x.is_nan()).map_or(0, |i| i + 1);
    let v = &v[..end];
    if v.is_empty() {
        return Err(AnalysisError::TooFewPoints(name.to_string()));
    }
    if let Some(at) = v.iter().position(|x| !x.is_finite()) {
        let n = v.iter().filter(|x| !x.is_finite()).count();
        return Err(AnalysisError::BadOption(format!(
            "column {name} has missing values ({n}, the first in row {}); remove or fill them",
            first + at + 1
        )));
    }
    Ok(v.to_vec())
}

/// The STFT of one input as a matrix sheet (T292, Origin's matrix of the spectra): rows the frequencies, columns the
/// segment centres, cells the worksheet's numbers. `None` with fewer than two segments (no matrix is written); an
/// error when the matrix would be larger than a matrix book holds (the worksheet is still written).
fn stft_matrix(
    inp: &Input<'_>,
    x0: f64,
    r: &calc::StftResult,
    output: StftOutput,
) -> Result<Option<MatrixSheet>, String> {
    let (rows, cols) = (r.frequency.len(), r.spectra.len());
    if cols < 2 || rows == 0 {
        return Ok(None);
    }
    crate::matrix::check_cells(rows, cols).map_err(|e| e.to_string())?;
    let mut values = vec![f64::NAN; rows * cols];
    for (col, spectrum) in r.spectra.iter().enumerate() {
        for (row, v) in spectrum.iter().take(rows).enumerate() {
            values[row * cols + col] = *v;
        }
    }
    let (x_from, x_to) = (x0 + r.time[0], x0 + r.time[cols - 1]);
    let (y_from, y_to) = (r.frequency[0], r.frequency[rows - 1]);
    let mut m = MatrixSheet::from_values("MSheet", 0, rows, cols, values, (x_from, x_to), (y_from, y_to))
        .map_err(|e| e.to_string())?;
    m.x.long_name = inp.x_name.clone();
    m.x.units = inp.x_units.clone();
    m.y.long_name = "Frequency".into();
    // The heat map's colour scale is headed "long name (units)": "Amplitude (dB)".
    m.z.long_name = "Amplitude".into();
    m.z.units = if output == StftOutput::Db { "dB".into() } else { inp.units.clone() };
    m.z.comments = format!(
        "STFT {} of {}{}",
        if output == StftOutput::Db { "dB" } else { "amplitude" },
        inp.short,
        inp.range_note()
    );
    Ok(Some(m))
}

/// A segment time for an STFT column name, without float noise (`0.30000000000000004` is `0.3`).
fn calc_time(t: f64) -> String {
    let s = format!("{:.12}", t);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

/// "2nd", "3rd", "12th" for the comment of a decimated column.
fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix} point")
}

/// Origin's `<auto>` sampling interval: the mean X step of the input, 1 without a usable X.
fn auto_interval(x: &[f64]) -> f64 {
    x_step(x).unwrap_or(1.0)
}

/// The mean X step, when the X values have one: two of them, increasing.
fn x_step(x: &[f64]) -> Option<f64> {
    let a = x.iter().position(|v| v.is_finite())?;
    let b = x.iter().rposition(|v| v.is_finite())?;
    let d = (x[b] - x[a]) / (b - a) as f64;
    (b > a && d.is_finite() && d > 0.0).then_some(d)
}

/// The observation labels of a PCA (T29), one text for each row the analysis uses: the row numbers of the sheet
/// (counted from 1), or the texts of a column as the worksheet shows them (a short column gives empty texts).
fn observation_texts(
    sheet: &Worksheet,
    labels: ObservationLabels,
    inputs: &[Input<'_>],
) -> Result<Option<Vec<String>>, AnalysisError> {
    let Some(first) = inputs.first() else { return Ok(None) };
    let rows = first.first..=first.last;
    match labels {
        ObservationLabels::None => Ok(None),
        ObservationLabels::Rows => Ok(Some(rows.map(|r| (r + 1).to_string()).collect())),
        ObservationLabels::Column(id) => {
            let index = sheet.column_index(id).ok_or(AnalysisError::NoSuchColumn(id))?;
            let column = &sheet.columns[index];
            // The text the worksheet shows (0.841470985 in General is shown as 0.84147).
            Ok(Some(rows.map(|r| column.shown_text(r)).collect()))
        }
    }
}

struct Input<'a> {
    id: ColumnId,
    /// Short name, for error messages.
    short: String,
    /// "B: Current, Scan 2" style label for result tables.
    label: String,
    /// Long name or short name, for the long names of result columns.
    name: String,
    units: String,
    x_name: String,
    /// Short name of the X column ("Row" without one).
    x_short: String,
    x_units: String,
    /// X values, as long as `y` (row numbers when the sheet has no X column).
    x: Vec<f64>,
    y: Cow<'a, [f64]>,
    /// First and last row of the range, 0-based inclusive.
    first: usize,
    last: usize,
}

impl Input<'_> {
    fn xs(&self) -> &[f64] {
        &self.x[self.first..=self.last]
    }

    fn ys(&self) -> &[f64] {
        &self.y[self.first..=self.last]
    }

    /// The values of the rows as a signal ([`signal_values`]).
    fn signal(&self) -> Result<Vec<f64>, AnalysisError> {
        signal_values_from(self.ys(), &self.short, self.first)
    }

    /// Puts values computed for the row range back at their rows; other rows are missing.
    fn aligned(&self, values: &[f64]) -> Vec<f64> {
        let mut out = vec![f64::NAN; self.y.len()];
        let n = values.len().min(self.last + 1 - self.first);
        out[self.first..self.first + n].copy_from_slice(&values[..n]);
        out
    }

    /// "rows 11 to 61" when a part of the column was used, otherwise empty.
    fn range_note(&self) -> String {
        if self.first == 0 && self.last + 1 == self.y.len() {
            String::new()
        } else {
            format!(", rows {} to {}", self.first + 1, self.last + 1)
        }
    }
}

pub(crate) fn column_label(c: &Column) -> String {
    let detail = match (c.long_name.is_empty(), c.comments.lines().next().unwrap_or_default()) {
        (true, "") => String::new(),
        (true, comment) => comment.to_string(),
        (false, "") => c.long_name.clone(),
        (false, comment) => format!("{}, {}", c.long_name, comment),
    };
    if detail.is_empty() { c.short_name.clone() } else { format!("{}: {}", c.short_name, detail) }
}

/// Unit of `y` times `x`. Current times time is written as charge.
fn unit_product(y: &str, x: &str) -> String {
    match (y, x) {
        ("", _) => x.to_string(),
        (_, "") => y.to_string(),
        ("A", "s") => "C".to_string(),
        ("mA", "s") => "mC".to_string(),
        ("uA" | "\u{b5}A" | "\u{3bc}A", "s") => "\u{b5}C".to_string(),
        ("nA", "s") => "nC".to_string(),
        _ => format!("{y}\u{b7}{x}"),
    }
}

/// Unit of the `order`-th derivative of `y` with respect to `x`.
fn unit_ratio(y: &str, x: &str, order: usize) -> String {
    let below = match (x, order) {
        ("", _) => String::new(),
        (_, 1) => x.to_string(),
        _ => format!("{x}^{order}"),
    };
    match (y, below.as_str()) {
        (_, "") => y.to_string(),
        ("", b) => format!("1/{b}"),
        (y, b) => format!("{y}/{b}"),
    }
}

/// The first and last 0-based rows a [`RowRange`] takes of a column of `n` rows whose X values are `x`.
pub fn resolve_rows(rows: RowRange, short: &str, x: &[f64], n: usize) -> Result<(usize, usize), AnalysisError> {
    match rows {
        RowRange::All => Ok((0, n - 1)),
        RowRange::Rows(from, to) => {
            if from < 1 || to < from || from > n {
                return Err(AnalysisError::BadRows(from, to, short.to_string(), n));
            }
            Ok((from - 1, to.min(n) - 1))
        }
        RowRange::XBetween(a, b) => {
            let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
            let inside = |v: f64| v >= lo && v <= hi;
            let first = x
                .iter()
                .position(|v| inside(*v))
                .ok_or_else(|| AnalysisError::NoRowsInXRange(short.to_string(), lo, hi))?;
            // The run continues over missing X values and ends at the first X outside the interval.
            let mut last = first;
            for (i, v) in x.iter().enumerate().skip(first + 1) {
                if inside(*v) {
                    last = i;
                } else if !v.is_nan() {
                    break;
                }
            }
            Ok((first, last))
        }
    }
}

/// The groups behind the report of a one-way ANOVA with a means comparison and of a two-sample t-test, kept on the
/// report sheet for the Multiple Comparisons Plot (T64).
fn comparison_source(
    tool: &Tool,
    inputs: &[Input<'_>],
    pairs: Vec<(usize, usize)>,
) -> Option<crate::compplot::ComparisonSource> {
    use crate::compplot::{ComparisonGroup, ComparisonKind, ComparisonSource, StepDown};
    let (kind, alpha, step_down) = match tool {
        // The comparisons of the rank tests are plotted as the one-way ANOVA's are: the report names its pairs alike.
        Tool::KruskalWallis(KruskalWallisSpec { comparisons, .. })
        | Tool::MedianTest(MedianTestSpec { comparisons, .. })
            if comparisons.dunn =>
        {
            (ComparisonKind::OneWayAnova, comparisons.alpha, None)
        }
        Tool::Friedman(spec) if spec.comparisons.dunn || spec.nemenyi => {
            (ComparisonKind::OneWayAnova, spec.comparisons.alpha, None)
        }
        Tool::Anova(spec) if spec.comparison.is_some() => {
            let step_down = match spec.comparison.filter(|_| spec.equal_variance) {
                Some(MeansComparison::HolmBonferroni) => Some(StepDown::Bonferroni),
                Some(MeansComparison::HolmSidak) => Some(StepDown::Sidak),
                _ => None,
            };
            (ComparisonKind::OneWayAnova, spec.alpha, step_down)
        }
        Tool::TTest(TTestSpec { kind: TTestKind::TwoSample { .. }, alpha, .. }) => {
            (ComparisonKind::TwoSampleTTest, *alpha, None)
        }
        Tool::TTest(TTestSpec { kind: TTestKind::Paired { .. }, alpha, .. }) => {
            (ComparisonKind::PairedTTest, *alpha, None)
        }
        Tool::TTest(TTestSpec { kind: TTestKind::OneSample { .. }, alpha, .. }) => {
            (ComparisonKind::OneSampleTTest, *alpha, None)
        }
        _ => return None,
    };
    let test_mean = match tool {
        Tool::TTest(TTestSpec { kind: TTestKind::OneSample { mean }, .. }) => Some(*mean),
        _ => None,
    };
    let units = match inputs.first() {
        Some(f) if inputs.iter().all(|i| i.units == f.units) => f.units.clone(),
        _ => String::new(),
    };
    let groups = if kind == ComparisonKind::PairedTTest && inputs.len() == 2 {
        // The pairs the test used: the rows where both columns have a number, kept in step.
        let (a, b): (Vec<f64>, Vec<f64>) = inputs[0]
            .ys()
            .iter()
            .zip(inputs[1].ys())
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|(x, y)| (*x, *y))
            .unzip();
        vec![
            ComparisonGroup { name: inputs[0].name.clone(), values: a },
            ComparisonGroup { name: inputs[1].name.clone(), values: b },
        ]
    } else {
        inputs
            .iter()
            .map(|i| ComparisonGroup {
                name: i.name.clone(),
                values: i.ys().iter().copied().filter(|v| v.is_finite()).collect(),
            })
            .collect()
    };
    Some(ComparisonSource { kind, groups, units, pairs, alpha, step_down, test_mean, sets: Vec::new() })
}

/// A sheet name that the workbook does not use yet: `prefix` followed by the smallest free number.
pub(crate) fn free_sheet_name(sheets: &[Worksheet], prefix: &str) -> String {
    (1..)
        .map(|n| format!("{prefix}{n}"))
        .find(|name| !sheets.iter().any(|s| s.name.eq_ignore_ascii_case(name)))
        .expect("the name sequence is unbounded")
}

/// A column's part of Statistics on Columns: its values in the range and their weights.
struct StatPiece {
    short: String,
    label: String,
    units: String,
    /// The first row of the range (0-based): the row of its first value.
    start: usize,
    values: Vec<f64>,
    weights: Option<descriptive::Weights>,
    /// The rows (0-based) whose weight cannot be used, with the message for a run that uses them.
    refused: Vec<(usize, String)>,
}

/// One data set of Statistics on Columns: a column, or all of them (Combined), and in it one group.
struct StatSet {
    /// The label of the data set: the column's label, or the short names of the combined columns.
    label: String,
    /// The short name of the column, or of the combined columns: the name used in notes.
    short: String,
    /// The label of its result row: `label`, with the group values in brackets, as `A [g=a]` (T839).
    row_label: String,
    /// The name of the row in notes: `short`, with the same brackets.
    note_label: String,
    units: String,
    /// The group values, one per group column; empty without groups.
    keys: Vec<GroupKey>,
    values: Vec<f64>,
    /// The index of each value in the whole list of the data set (its position, 0-based). Origin's index of the
    /// minimum and maximum is the position in the input column, or in the appended list when combined.
    positions: Vec<usize>,
    /// 0-based first row of the data set, for the note on the index; 0 for a combined data set.
    first_row: usize,
    weights: Option<descriptive::Weights>,
}

/// The text of a value that all of `texts` share, or "" when they differ or there are none.
fn common_text<'a>(mut texts: impl Iterator<Item = &'a str>) -> String {
    let Some(first) = texts.next() else { return String::new() };
    if texts.all(|t| t == first) { first.to_string() } else { String::new() }
}

/// The group columns chosen for Statistics on Columns, refused when one of them is also a data column or is chosen
/// twice.
fn stat_group_columns<'a>(
    ids: &[ColumnId],
    inputs: &[Input<'_>],
    sheet: &'a Worksheet,
) -> Result<Vec<&'a Column>, AnalysisError> {
    let mut found: Vec<&Column> = Vec::new();
    for id in ids {
        let c = sheet.column(*id).ok_or(AnalysisError::NoSuchColumn(*id))?;
        if inputs.iter().any(|i| i.id == *id) {
            return Err(AnalysisError::BadOption(format!(
                "column {} is a data column and a group column: choose it in one of them",
                c.short_name
            )));
        }
        if found.iter().any(|g| g.id == *id) {
            return Err(AnalysisError::BadOption(format!("the group column {} is chosen twice", c.short_name)));
        }
        found.push(c);
    }
    Ok(found)
}

/// The group values of a worksheet row, or `None` when a group cell is empty, NaN, masked or filtered: the row is then
/// left out. Without group columns every row has the (empty) key.
fn stat_group_key(groups: &[&Column], sheet: &Worksheet, row: usize) -> Option<Vec<GroupKey>> {
    groups.iter().map(|g| if statistics::cell_left_out(sheet, g, row) { None } else { GroupKey::of(g, row) }).collect()
}

/// The data sets of Statistics on Columns: one per column, or one of all of them when `combined`; with group columns,
/// one per group of each of them, in the order of the group keys.
fn stat_sets(
    combined: bool,
    groups: &[&Column],
    pieces: &[StatPiece],
    sheet: &Worksheet,
) -> Result<Vec<StatSet>, AnalysisError> {
    if pieces.is_empty() {
        return Ok(Vec::new());
    }
    let members: Vec<Vec<usize>> =
        if combined { vec![(0..pieces.len()).collect()] } else { (0..pieces.len()).map(|k| vec![k]).collect() };
    let mut sets = Vec::new();
    for members in members {
        // The values of the data set in order, each with its row and weight: the position is the index here.
        let mut flat: Vec<(usize, f64, Option<f64>)> = Vec::new();
        for &m in &members {
            let p = &pieces[m];
            for (off, v) in p.values.iter().enumerate() {
                flat.push((p.start + off, *v, p.weights.as_ref().map(|w| w.values[off])));
            }
        }
        // The refused weights of the values, at the same positions; they refuse the run only in a data set.
        let mut refused: Vec<Option<&str>> = Vec::with_capacity(flat.len());
        for &m in &members {
            let p = &pieces[m];
            let mut at = vec![None; p.values.len()];
            for (row, message) in &p.refused {
                at[row - p.start] = Some(message.as_str());
            }
            refused.extend(at);
        }
        let weight_parts: Option<Vec<&descriptive::Weights>> =
            members.iter().map(|&m| pieces[m].weights.as_ref()).collect();
        // (group values, positions of the values in the data set).
        let mut buckets: Vec<(Vec<GroupKey>, Vec<usize>)> = Vec::new();
        if groups.is_empty() {
            buckets.push((Vec::new(), (0..flat.len()).collect()));
        } else {
            let mut index: std::collections::HashMap<Vec<GroupKey>, usize> = std::collections::HashMap::new();
            for (i, (row, _, _)) in flat.iter().enumerate() {
                let Some(key) = stat_group_key(groups, sheet, *row) else { continue };
                match index.get(&key) {
                    Some(&b) => buckets[b].1.push(i),
                    None => {
                        if buckets.len() >= summary::MAX_GROUPS {
                            return Err(AnalysisError::BadOption(format!(
                                "the group columns have more than {} different groups; choose columns with fewer groups",
                                summary::MAX_GROUPS
                            )));
                        }
                        index.insert(key.clone(), buckets.len());
                        buckets.push((key, vec![i]));
                    }
                }
            }
            buckets.sort_by(|a, b| summary::compare_keys(&a.0, &b.0));
        }
        let first = &pieces[members[0]];
        let short = members.iter().map(|&m| pieces[m].short.as_str()).collect::<Vec<_>>().join(", ");
        let label = if combined { short.clone() } else { first.label.clone() };
        let units = common_text(members.iter().map(|&m| pieces[m].units.as_str()));
        for (keys, positions) in buckets {
            if let Some(message) = positions.iter().find_map(|&i| refused[i]) {
                return Err(AnalysisError::BadOption(message.to_string()));
            }
            let tag: Vec<String> =
                groups.iter().zip(&keys).map(|(g, k)| format!("{}={}", g.display_name(), k.label())).collect();
            let tag = if tag.is_empty() { String::new() } else { format!(" [{}]", tag.join(", ")) };
            let values = positions.iter().map(|&i| flat[i].1).collect();
            let weights = weight_parts.as_ref().map(|parts| descriptive::Weights {
                values: positions.iter().map(|&i| flat[i].2.unwrap_or(f64::NAN)).collect(),
                plain: parts.iter().all(|w| w.plain),
                unit: common_text(parts.iter().map(|w| w.unit.as_str())),
                name: parts.iter().map(|w| w.name.as_str()).collect::<Vec<_>>().join(", "),
            });
            sets.push(StatSet {
                label: label.clone(),
                short: short.clone(),
                row_label: format!("{label}{tag}"),
                note_label: format!("{short}{tag}"),
                units: units.clone(),
                keys,
                values,
                positions,
                first_row: if combined { 0 } else { first.start },
                weights,
            });
        }
    }
    Ok(sets)
}

/// The columns that hold the group values of result rows: text, or numbers when every value of the column is a number.
fn stat_group_columns_of_rows(groups: &[&Column], keys: &[Vec<GroupKey>]) -> Vec<SheetColumn> {
    groups
        .iter()
        .enumerate()
        .map(|(j, g)| {
            let cells: Vec<&GroupKey> = keys.iter().map(|k| &k[j]).collect();
            let data = if cells.iter().all(|c| matches!(c, GroupKey::Num(_))) {
                ColumnData::numeric(
                    cells
                        .iter()
                        .map(|c| match c {
                            GroupKey::Num(bits) => f64::from_bits(*bits),
                            GroupKey::Text(_) => f64::NAN,
                        })
                        .collect(),
                )
            } else {
                ColumnData::text(cells.iter().map(|c| c.label()).collect())
            };
            SheetColumn {
                designation: Designation::Label,
                long_name: g.display_name().to_string(),
                units: String::new(),
                comments: String::new(),
                data,
            }
        })
        .collect()
}

/// What Statistics on Columns writes: the table, the group columns of its sheet (after the `Data` column) and the
/// Extreme Values sheet's columns, when asked.
struct StatisticsOutput {
    table: ResultTable,
    /// The plain labels of the data sets, for the `Data` column (the table's rows also name the groups).
    labels: Vec<String>,
    groups: Vec<SheetColumn>,
    extremes: Option<Vec<SheetColumn>>,
}

/// The table of Statistics on Columns: one row per data set (column, group), the columns chosen in `spec`.
fn statistics_table(
    spec: &StatisticsSpec,
    inputs: &[Input<'_>],
    sheet: &Worksheet,
    notes: &mut Vec<String>,
) -> Result<StatisticsOutput, AnalysisError> {
    check_level_and_percentiles(spec.confidence_limits, spec.level, &spec.percentiles)?;
    spec.weights.check(inputs.len())?;
    let groups = stat_group_columns(&spec.groups, inputs, sheet)?;
    let percent = format!("{}", (spec.level * 100.0 * 1e6).round() / 1e6);
    // How a number carries the unit of the data: not at all (the counts), always, only when the weights have none, or as
    // the SD does (see `StatQuantity::unit`).
    #[derive(Clone, Copy, PartialEq)]
    enum Carries {
        Nothing,
        Unit,
        Weights,
        Spread,
    }
    type Pick = fn(&calc::Stats) -> f64;
    let mut picks: Vec<(String, Carries, Pick)> = Vec::new();
    let mut add = |on: bool, header: &str, carries: Carries, f: Pick| {
        if on {
            picks.push((header.to_string(), carries, f));
        }
    };
    add(spec.n, "N", Carries::Nothing, |s| s.n as f64);
    add(spec.missing, "Missing", Carries::Nothing, |s| s.missing as f64);
    add(spec.mean, "Mean", Carries::Unit, |s| s.mean);
    add(spec.sd, "SD", Carries::Spread, |s| s.sd);
    add(spec.sem, "SEM", Carries::Weights, |s| s.sem);
    add(spec.sum, "Sum", Carries::Weights, |s| s.sum);
    add(spec.min, "Minimum", Carries::Unit, |s| s.min);
    add(spec.q1, "Q1", Carries::Unit, |s| s.q1);
    add(spec.median, "Median", Carries::Unit, |s| s.median);
    add(spec.q3, "Q3", Carries::Unit, |s| s.q3);
    add(spec.max, "Maximum", Carries::Unit, |s| s.max);
    let headers: Vec<String> = picks
        .iter()
        .map(|p| p.0.clone())
        .chain(spec.more.iter().map(|q| q.header().to_string()))
        .chain(spec.percentiles.iter().map(|p| format!("P{}", (p * 1e6).round() / 1e6)))
        .chain(
            spec.confidence_limits
                .then(|| [format!("Lower {percent}% CL of Mean"), format!("Upper {percent}% CL of Mean")])
                .into_iter()
                .flatten(),
        )
        .collect();
    let mut pieces = Vec::with_capacity(inputs.len());
    for (k, inp) in inputs.iter().enumerate() {
        let (start, end) = match sheet.column(inp.id).and_then(|c| c.data_range) {
            Some(range) => {
                let end = range.end.map_or(inp.last + 1, |r| r.saturating_add(1).min(inp.last + 1)).max(inp.first);
                (inp.first.max(range.begin).min(end), end)
            }
            None => (inp.first, inp.last + 1),
        };
        let (weights, refused) = spec.weights.of(inp, k, start..end, sheet)?;
        pieces.push(StatPiece {
            short: inp.short.clone(),
            label: inp.label.clone(),
            units: inp.units.clone(),
            start,
            values: inp.y[start..end].to_vec(),
            weights,
            refused,
        });
    }
    let all_units = common_text(inputs.iter().map(|i| i.units.as_str()));
    let sets = stat_sets(spec.combined, &groups, &pieces, sheet)?;
    let mut t = ResultTable { headers, ..Default::default() };
    let mut weighted = Vec::new();
    let mut row_keys: Vec<Vec<GroupKey>> = Vec::with_capacity(sets.len());
    for set in &sets {
        let data = set.values.as_slice();
        let w = set.weights.as_ref().map(|w| w.values.as_slice());
        let s = calc::stats_with_method(data, w, spec.divisor, spec.quantile);
        let mut values: Vec<f64> = picks.iter().map(|p| (p.2)(&s)).collect();
        let plain = set.weights.as_ref().is_none_or(|w| w.plain);
        let spread = plain || matches!(spec.divisor, VarianceDivisor::Ws | VarianceDivisor::Wvr);
        let mut units: Vec<String> = picks
            .iter()
            .map(|p| match p.1 {
                Carries::Unit => set.units.clone(),
                Carries::Weights if plain => set.units.clone(),
                Carries::Spread if spread => set.units.clone(),
                _ => String::new(),
            })
            .collect();
        if !spec.more.is_empty() {
            let mut m = calc::more_stats(data, w, spec.divisor);
            // The index counts in the data set; map it to the position in the input column (or appended list).
            let at = |index: f64| {
                if index.is_nan() { index } else { (set.positions[index as usize - 1] + 1) as f64 }
            };
            m.index_min = at(m.index_min);
            m.index_max = at(m.index_max);
            for q in spec.more.iter() {
                values.push(q.value(&s, &m));
                units.push(match (&set.weights, q) {
                    (Some(w), StatQuantity::SumWeights) => w.unit.clone(),
                    _ => q.unit(&set.units, plain, spread),
                });
            }
            descriptive::notes(spec, &set.note_label, &set.short, set.first_row, data, notes);
        }
        if !spec.percentiles.is_empty() {
            let finite: Vec<f64> = data.iter().map(|v| if v.is_finite() { *v } else { f64::NAN }).collect();
            values.extend(calc::percentiles_with_method(&finite, w, &spec.percentiles, spec.quantile));
            units.extend(spec.percentiles.iter().map(|_| set.units.clone()));
        }
        if spec.confidence_limits {
            let (lcl, ucl) = calc::mean_confidence_limits(&s, spec.level);
            values.extend([lcl, ucl]);
            let unit = if spread { set.units.clone() } else { String::new() };
            units.extend([unit.clone(), unit]);
        }
        if let Some(w) = set.weights.as_ref().map(|w| w.name.clone()) {
            descriptive::push_once(&mut weighted, w);
        }
        t.push_row(set.row_label.clone(), values, units);
        row_keys.push(set.keys.clone());
    }
    if spec.combined && (spec.more.contains(StatQuantity::IndexMin) || spec.more.contains(StatQuantity::IndexMax)) {
        notes.push(
            "Combined: the index counts the values of all chosen columns, in the order they were chosen.".to_string(),
        );
    }
    if !groups.is_empty() {
        let names: Vec<&str> = groups.iter().map(|g| g.display_name()).collect();
        notes.push(format!(
            "Groups: {}. A row with an empty, missing, hidden or filtered group cell is left out.",
            names.join(", ")
        ));
    }
    if !weighted.is_empty() {
        notes.push(format!("Weights: {}.", weighted.join(", ")));
    }
    if spec.divisor != VarianceDivisor::Df {
        notes.push(format!("Variance divisor {}: {}.", spec.divisor.name(), spec.divisor.text()));
    }
    quantile_notes(spec.quantile, &spec.percentiles, sets.iter().any(|s| s.weights.is_some()), notes);
    let extremes = spec.extremes.then(|| {
        if sets.iter().any(|s| s.weights.is_some()) {
            notes.push("Extreme Values: the weights are not used; the values are listed as they are.".to_string());
        }
        extreme_values_sheet(&sets, &groups, &all_units, notes)
    });
    let groups = stat_group_columns_of_rows(&groups, &row_keys);
    let labels = sets.iter().map(|s| s.label.clone()).collect();
    Ok(StatisticsOutput { table: t, labels, groups, extremes })
}

/// The notes on the interpolation rule: when it is not Origin's default, and what it does with weights and with
/// Tukey's hinges, which define only the quartiles.
fn quantile_notes(method: QuantileMethod, percentiles: &[f64], weighted: bool, notes: &mut Vec<String>) {
    if method == QuantileMethod::Averaging {
        return;
    }
    notes.push(format!("Interpolation of quantiles: {}.", method.name()));
    if weighted {
        notes.push(
            "With weights the quartiles and percentiles use the weighted empirical distribution with averaging; \
             the interpolation rule is not used."
                .to_string(),
        );
    }
    if method == QuantileMethod::Tukey && percentiles.iter().any(|p| ![25.0, 50.0, 75.0].contains(p)) {
        notes.push(
            "Tukey Hinges define only the quartiles: the other percentiles use the empirical distribution with averaging."
                .to_string(),
        );
    }
}

/// The Extreme Values sheet: for each data set the l lowest and the l highest values, with l = 5 for ten or more
/// numbers and n / 2 (rounded down) for fewer. Rank 1 is the smallest value in `Lowest`; `Highest` also rises with
/// the rank, so its last row is the maximum.
fn extreme_values_sheet(
    sets: &[StatSet],
    groups: &[&Column],
    units: &str,
    notes: &mut Vec<String>,
) -> Vec<SheetColumn> {
    let mut labels = Vec::new();
    let mut keys = Vec::new();
    let (mut rank, mut lowest, mut highest) = (Vec::new(), Vec::new(), Vec::new());
    for set in sets {
        let mut sorted: Vec<f64> = set.values.iter().copied().filter(|v| !v.is_nan()).collect();
        sorted.sort_by(f64::total_cmp);
        let n = sorted.len();
        if n < 2 {
            descriptive::push_once(notes, format!("{}: fewer than two numbers, so no extreme values.", set.note_label));
            continue;
        }
        let l = if n >= 10 { 5 } else { n / 2 };
        for i in 0..l {
            labels.push(set.label.clone());
            keys.push(set.keys.clone());
            rank.push((i + 1) as f64);
            lowest.push(sorted[i]);
            highest.push(sorted[n - l + i]);
        }
    }
    let mut columns = vec![SheetColumn {
        designation: Designation::Label,
        long_name: "Data".to_string(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(labels),
    }];
    columns.extend(stat_group_columns_of_rows(groups, &keys));
    for (name, unit, data) in [("Rank", "", rank), ("Lowest", units, lowest), ("Highest", units, highest)] {
        columns.push(SheetColumn {
            designation: Designation::Y,
            long_name: name.to_string(),
            units: unit.to_string(),
            comments: String::new(),
            data: ColumnData::numeric(data),
        });
    }
    columns
}

/// The checks of the confidence level and the percentiles, the same for both statistics.
fn check_level_and_percentiles(confidence: bool, level: f64, percentiles: &[f64]) -> Result<(), AnalysisError> {
    if confidence && !(level > 0.0 && level < 1.0) {
        return Err(AnalysisError::BadOption(format!("the confidence level must be between 0 and 1, not {level}")));
    }
    if let Some(p) = percentiles.iter().find(|p| !(0.0..=100.0).contains(*p)) {
        return Err(AnalysisError::BadOption(format!("a percentile must be between 0 and 100, not {p}")));
    }
    Ok(())
}

/// Statistics on Rows: new columns behind the last input column, one number per worksheet row.
fn row_statistics(
    spec: &RowStatsSpec,
    inputs: &[Input<'_>],
    sheet: &Worksheet,
    beside: &mut Vec<NewColumn>,
    notes: &mut Vec<String>,
) -> Result<(), AnalysisError> {
    // The row's statistics, its quartiles (Q1, median, Q3; T627) and the number of missing cells.
    type Pick = fn(&(calc::RowStats, [f64; 3], f64)) -> f64;
    let wanted: [(bool, &str, bool, Pick); 11] = [
        (spec.mean, "Mean", false, |r| r.0.mean),
        (spec.sd, "Standard Deviation", false, |r| r.0.sd),
        (spec.sem, "SE of Mean", false, |r| r.0.sem),
        (spec.min, "Minimum", false, |r| r.0.min),
        (spec.q1, "Q1", false, |r| r.1[0]),
        (spec.median, "Median", false, |r| r.1[1]),
        (spec.q3, "Q3", false, |r| r.1[2]),
        (spec.max, "Maximum", false, |r| r.0.max),
        (spec.n, "Number of Points", true, |r| r.0.n),
        (spec.sum, "Sum", false, |r| r.0.sum),
        (spec.missing, "Number of Missing Values", true, |r| r.2),
    ];
    let more: Vec<StatQuantity> = spec.more.iter().filter(|q| *q != StatQuantity::SumWeights).collect();
    check_level_and_percentiles(spec.confidence_limits, spec.level, &spec.percentiles)?;
    if !wanted.iter().any(|w| w.0) && more.is_empty() && !spec.confidence_limits && spec.percentiles.is_empty() {
        return Err(AnalysisError::BadOption("choose at least one quantity for Statistics on Rows".to_string()));
    }
    if inputs.len() < 2 {
        notes.push("Only one column was chosen: every row has one number, so there is no spread.".to_string());
    }
    let rows = inputs.iter().map(|i| i.y.len()).max().unwrap_or(0);
    let mut cells = vec![Vec::with_capacity(inputs.len()); rows];
    let mut missing = vec![0.0; rows];
    for inp in inputs {
        let range = sheet.column(inp.id).and_then(|c| c.data_range);
        for (r, row) in cells.iter_mut().enumerate() {
            let inside = r >= inp.first && r <= inp.last && range.is_none_or(|range| range.contains(r));
            let value = if inside { inp.y.get(r).copied().unwrap_or(f64::NAN) } else { f64::NAN };
            // The rows below a shorter column are missing cells of it.
            let below = r >= inp.y.len() && inp.last + 1 == inp.y.len() && range.is_none_or(|range| range.contains(r));
            if value.is_nan() && (inside || below) {
                missing[r] += 1.0;
            }
            row.push(value);
        }
    }
    let stats: Vec<(calc::RowStats, [f64; 3], f64)> = cells
        .iter()
        .zip(missing)
        .map(|(row, missing)| {
            let mut sorted: Vec<f64> = row.iter().copied().filter(|v| v.is_finite()).collect();
            sorted.sort_by(f64::total_cmp);
            // Origin's default rule is `quantile_origin`; the others are by the chosen method (T839).
            let q = |p: f64| {
                if spec.quantile == calc::QuantileMethod::Averaging {
                    calc::quantile_origin(&sorted, p)
                } else {
                    calc::quantile_by(&sorted, p * 100.0, spec.quantile)
                }
            };
            // As the count, the number of missing cells is missing in a row without a number.
            let missing = if sorted.is_empty() { f64::NAN } else { missing };
            (calc::row_stats(row), [q(0.25), q(0.5), q(0.75)], missing)
        })
        .collect();
    let units = match inputs.first() {
        Some(f) if inputs.iter().all(|i| i.units == f.units) => f.units.clone(),
        _ => String::new(),
    };
    let last = inputs.last().expect("at least one input").id;
    // The percentiles of each row (its finite numbers, as the quartiles) and the limits of its mean.
    let extra: Vec<(Vec<f64>, [f64; 2])> = cells
        .iter()
        .map(|row| {
            let mut sorted: Vec<f64> = row.iter().copied().filter(|v| v.is_finite()).collect();
            sorted.sort_by(f64::total_cmp);
            let percentiles = spec.percentiles.iter().map(|p| calc::quantile_by(&sorted, *p, spec.quantile)).collect();
            let limits = if spec.confidence_limits {
                let (lower, upper) = calc::mean_confidence_limits(&calc::stats(row), spec.level);
                [lower, upper]
            } else {
                [f64::NAN, f64::NAN]
            };
            (percentiles, limits)
        })
        .collect();
    for (on, name, count, pick) in wanted {
        if on {
            beside.push(NewColumn {
                after: last,
                long_name: name.to_string(),
                units: if count { String::new() } else { units.clone() },
                comments: format!("across {} columns", inputs.len()),
                data: stats.iter().map(pick).collect(),
            });
        }
    }
    if !more.is_empty() {
        let mut columns = vec![Vec::with_capacity(rows); more.len()];
        for row in &cells {
            let s = calc::stats_with_method(row, None, VarianceDivisor::Df, spec.quantile);
            let m = calc::more_stats(row, None, VarianceDivisor::Df);
            for (column, q) in columns.iter_mut().zip(&more) {
                column.push(if s.n == 0 { f64::NAN } else { q.value(&s, &m) });
            }
        }
        for (q, data) in more.into_iter().zip(columns) {
            beside.push(NewColumn {
                after: last,
                long_name: q.header().to_string(),
                units: q.unit(&units, true, true),
                comments: format!("across {} columns", inputs.len()),
                data,
            });
        }
    }
    quantile_notes(spec.quantile, &spec.percentiles, false, notes);
    for (k, p) in spec.percentiles.iter().enumerate() {
        beside.push(NewColumn {
            after: last,
            long_name: format!("P{}", (p * 1e6).round() / 1e6),
            units: units.clone(),
            comments: format!("across {} columns", inputs.len()),
            data: extra.iter().map(|e| e.0[k]).collect(),
        });
    }
    if spec.confidence_limits {
        let percent = format!("{}", (spec.level * 100.0 * 1e6).round() / 1e6);
        for (side, name) in [(0, "Lower"), (1, "Upper")] {
            beside.push(NewColumn {
                after: last,
                long_name: format!("{name} {percent}% CL of Mean"),
                units: units.clone(),
                comments: format!("across {} columns", inputs.len()),
                data: extra.iter().map(|e| e.1[side]).collect(),
            });
        }
    }
    Ok(())
}

/// The peak chain for every input column: one table row per peak, a baseline column beside each
/// source and, with a fit, the fitted curve.
/// The number Origin gives the next column named `<prefix><n>` in a sheet: one more than the
/// largest in use.
fn next_numbered(sheet: &Worksheet, prefix: &str) -> usize {
    sheet
        .columns
        .iter()
        .filter_map(|c| c.long_name.strip_prefix(prefix)?.parse::<usize>().ok())
        .max()
        .map_or(1, |n| n + 1)
}

/// Min&Max is a mode of the goals Find Peaks and Integrate Peaks (analysis-tools 11.9, T781).
const MIN_MAX_GOALS: &str =
    "the Min&Max baseline is only for finding and integrating peaks, not for fitting them or for making a baseline";

/// The chain's settings with the XPS baseline's Row 1 and Row 2 (rows of the sheet) counted from the
/// input's first row.
fn sheet_rows<'a>(chain: &'a ChainOptions, inp: &Input<'_>) -> Cow<'a, ChainOptions> {
    match &chain.baseline {
        ChainBaseline::Xps(o) if inp.first > 0 => {
            let baseline = ChainBaseline::Xps(XpsOptions { range: o.range.cut_before(inp.first), ..*o });
            Cow::Owned(ChainOptions { baseline, ..chain.clone() })
        }
        _ => Cow::Borrowed(chain),
    }
}

/// What a Straight Line or XPS baseline came out as, for the notes (T781).
fn baseline_note(baseline: &ChainBaseline, inp: &Input<'_>, r: &calc::ChainResult) -> Option<String> {
    let g = |v: f64| crate::format::format_general(v, 6);
    match (baseline, &r.xps) {
        (ChainBaseline::Line { intercept, slope }, _) => {
            let (a, b) = calc::straight_line(inp.xs(), inp.ys(), *intercept, *slope)?;
            Some(format!("A (Intercept) = {}, B (Slope) = {}", g(a), g(b)))
        }
        (ChainBaseline::Xps(o), Some(x)) => {
            let how = match o.method {
                XpsMethod::Shirley { .. } => format!("Shirley, k = {}, {} passes", g(x.factor), x.passes),
                _ => format!("Tougaard, k = {}", g(x.factor)),
            };
            Some(format!("{how}, Final Height {} at X = {}", g(x.final_height), g(x.start_x)))
        }
        _ => None,
    }
}

/// The Create Baseline and Subtract Baseline goals: Origin's column names and comments (measured,
/// analysis-tools.md 11.5). Origin also writes a copy of X before each Y column; Argos's columns use
/// the input's X.
fn run_peak_baseline(
    spec: &PeakBaselineSpec,
    inputs: &[Input<'_>],
    sheet: &Worksheet,
    beside: &mut Vec<NewColumn>,
    notes: &mut Vec<String>,
) -> Result<(), AnalysisError> {
    if spec.baseline == ChainBaseline::MinMax {
        return Err(AnalysisError::BadOption(MIN_MAX_GOALS.into()));
    }
    let opts = ChainOptions { baseline: spec.baseline.clone(), ..ChainOptions::default() };
    let (first_b, first_s) = (next_numbered(sheet, "Baseline_Data Y"), next_numbered(sheet, "Subtracted_Data Y"));
    for (k, inp) in inputs.iter().enumerate() {
        let r = calc::analyze_peaks(inp.xs(), inp.ys(), &sheet_rows(&opts, inp)).map_err(|e| match e {
            calc::ChainError::NoBaseline => AnalysisError::BadOption(format!(
                "column {}: the baseline could not be made (it needs at least two points)",
                inp.short
            )),
            calc::ChainError::UnsortedX => {
                AnalysisError::BadOption(format!("column {}: X is not sorted; sort the rows along X first", inp.short))
            }
            calc::ChainError::Fsd(why) | calc::ChainError::Limits(why) | calc::ChainError::Xps(why) => {
                AnalysisError::BadOption(format!("column {}: {why}", inp.short))
            }
        })?;
        if spec.subtract {
            beside.push(NewColumn {
                after: inp.id,
                long_name: format!("Subtracted_Data Y{}", first_s + k),
                units: inp.units.clone(),
                comments: format!("Subtracted from {}{}", inp.short, inp.range_note()),
                data: inp.aligned(&r.corrected),
            });
        }
        let comments = if spec.subtract {
            format!("Baseline to Subtract for {}{}", inp.short, inp.range_note())
        } else {
            format!("Baseline of {}{}", inp.short, inp.range_note())
        };
        beside.push(NewColumn {
            after: inp.id,
            long_name: format!("Baseline_Data Y{}", first_b + k),
            units: inp.units.clone(),
            comments,
            data: inp.aligned(&r.baseline),
        });
        let anchors = match &spec.baseline {
            ChainBaseline::SecondDerivative { points, .. } => {
                let n = calc::second_derivative_anchors(inp.xs(), inp.ys(), *points).len();
                format!(" through {n} anchor points")
            }
            ChainBaseline::EndPointsWeighted { end_percent } => {
                // On the rows the chain uses: those with a finite X and Y.
                let ys: Vec<f64> = inp
                    .xs()
                    .iter()
                    .zip(inp.ys())
                    .filter(|(x, y)| x.is_finite() && y.is_finite())
                    .map(|(_, y)| *y)
                    .collect();
                let n = calc::end_points_weighted_anchors(&ys, end_percent / 100.0).len();
                format!(" through {n} anchor points of the end stretches")
            }
            b => baseline_note(b, inp, &r).map_or(String::new(), |t| format!(": {t}")),
        };
        notes.push(format!("baseline of {}{anchors}", inp.short));
    }
    Ok(())
}

/// The inputs cut to the regions of a piecewise peak analysis (T352): for each input and region, the
/// first unbroken run of its rows whose X lies in the region, labelled "region k".
fn region_inputs<'b>(inputs: &'b [Input<'_>], regions: &[(f64, f64)]) -> Result<Vec<Input<'b>>, AnalysisError> {
    let mut out = Vec::new();
    for inp in inputs {
        for (k, &(a, b)) in regions.iter().enumerate() {
            let (lo, hi) = (a.min(b), a.max(b));
            if !(lo.is_finite() && hi.is_finite()) || lo == hi {
                return Err(AnalysisError::BadOption(format!("region {} needs two different X limits", k + 1)));
            }
            let inside = |i: usize| inp.x[i] >= lo && inp.x[i] <= hi;
            let Some(first) = (inp.first..=inp.last).find(|&i| inside(i)) else {
                return Err(AnalysisError::BadOption(format!(
                    "region {} ({lo} to {hi}) holds no rows of column {}",
                    k + 1,
                    inp.short
                )));
            };
            let last = (first..=inp.last).take_while(|&i| inside(i)).last().expect("first is inside");
            if last < first + 2 {
                return Err(AnalysisError::BadOption(format!(
                    "region {} ({lo} to {hi}) holds fewer than 3 rows of column {}",
                    k + 1,
                    inp.short
                )));
            }
            out.push(Input {
                id: inp.id,
                short: inp.short.clone(),
                label: format!("{}, region {}", inp.label, k + 1),
                name: format!("{} (region {})", inp.name, k + 1),
                units: inp.units.clone(),
                x_name: inp.x_name.clone(),
                x_short: inp.x_short.clone(),
                x_units: inp.x_units.clone(),
                x: inp.x.clone(),
                y: Cow::Borrowed(inp.y.as_ref()),
                first,
                last,
            });
        }
    }
    Ok(out)
}

/// The three sheets Origin 2016's Peak Analyzer writes for its Integrate goal (analysis-tools 11.8,
/// T333), for one input: `Integration_Result` (a row per peak), `Integrated_Curve_Data` (the running
/// area over each peak's stretch, an X and a Y column per peak) and `Plot_Data` (the baseline, the
/// peak centres and the limits on the data).
fn integrate_goal_sheets(
    inp: &Input<'_>,
    result: &calc::ChainResult,
    spec: &IntegralSpec,
) -> Vec<(&'static str, Vec<SheetColumn>)> {
    let (xs, ys) = (inp.xs(), inp.ys());
    let of = format!("{}{}", inp.short, inp.range_note());
    let num = |designation: Designation, long_name: &str, units: &str, comments: &str, data: Vec<f64>| SheetColumn {
        designation,
        long_name: long_name.to_string(),
        units: units.to_string(),
        comments: comments.to_string(),
        data: ColumnData::numeric(data),
    };
    let peaks = &result.peaks;
    let xu = inp.x_units.as_str();
    let comment = format!("Integral Result of {of}");
    let col = |f: &dyn Fn(usize, &calc::PeakInfo) -> f64| peaks.iter().enumerate().map(|(k, p)| f(k, p)).collect();
    let mut results = vec![
        num(Designation::Y, "Index", "", &comment, col(&|k, _| (k + 1) as f64)),
        num(Designation::Y, "Area", &unit_product(&inp.units, xu), &comment, col(&|_, p| p.area)),
        num(Designation::Y, "AreaIntgP(%)", "", &comment, col(&|_, p| p.area_percent)),
        num(Designation::Y, "Row Index", "", &comment, col(&|_, p| (p.index + inp.first + 1) as f64)),
        num(Designation::Y, "Beginning X", xu, &comment, col(&|_, p| p.left_x)),
        num(Designation::Y, "Ending X", xu, &comment, col(&|_, p| p.right_x)),
        num(Designation::Y, "FWHM", xu, &comment, col(&|_, p| p.fwhm)),
        // Origin leaves the long name of the centre column empty.
        num(Designation::Y, "", xu, &comment, col(&|_, p| p.center)),
        num(Designation::Y, "Height", &inp.units, &comment, col(&|_, p| p.height)),
    ];
    for (i, (name, unit)) in spec.columns(xu, &unit_product(&inp.units, xu)).into_iter().enumerate() {
        results.push(num(Designation::Y, name, &unit, &comment, col(&|_, p| spec.values(result, p)[i])));
    }
    // The running trapezoid area of the corrected curve (or, from Y = 0, of the data) from the left limit to the right one,
    // through the rows between them; it ends at the peak's area.
    // `v` at `x`, which lies between rows `i` and `i + 1` (a limit can fall between rows).
    let at = |v: &[f64], x: f64, i: usize| match xs.get(i + 1) {
        Some(&x1) if xs[i] != x && x1 != xs[i] => v[i] + (x - xs[i]) * (v[i + 1] - v[i]) / (x1 - xs[i]),
        _ => v[i],
    };
    // The limits in row order (Beginning X is the smaller one, which is the last row of falling data).
    let ends = |p: &calc::PeakInfo| {
        if xs[p.right_index] < xs[p.left_index] { (p.right_x, p.left_x) } else { (p.left_x, p.right_x) }
    };
    // The row before a first limit that falls between rows.
    let before = |p: &calc::PeakInfo| {
        if p.left_index > 0 && xs[p.left_index] != ends(p).0 { p.left_index - 1 } else { p.left_index }
    };
    let mut curves = Vec::with_capacity(2 * peaks.len());
    for (k, p) in peaks.iter().enumerate() {
        let c = if spec.from_zero { ys } else { result.corrected_for(p) };
        let (first, last) = ends(p);
        let mut pts: Vec<(f64, f64)> = vec![(first, at(c, first, before(p)))];
        for i in p.left_index..=p.right_index {
            if pts.last().is_none_or(|&(x, _)| x != xs[i]) {
                pts.push((xs[i], c[i]));
            }
        }
        if pts.last().is_none_or(|&(x, _)| x != last) {
            pts.push((last, at(c, last, p.right_index)));
        }
        let mut area = 0.0;
        let mut running = Vec::with_capacity(pts.len());
        for (i, &(x, y)) in pts.iter().enumerate() {
            if i > 0 {
                let (px, py) = pts[i - 1];
                area += (x - px) * (py + y) / 2.0;
            }
            running.push(area);
        }
        let name = format!("Peak{} of {of}", k + 1);
        curves.push(num(Designation::X, "X", xu, &name, pts.iter().map(|q| q.0).collect()));
        curves.push(num(Designation::Y, "Y", &unit_product(&inp.units, xu), &name, running));
    }
    // The baseline: two points at the ends of the data when it is constant (as Origin), else every row.
    let line = |b: &[f64]| -> (Vec<f64>, Vec<f64>) {
        let rows: Vec<usize> = (0..xs.len()).filter(|&i| xs[i].is_finite() && b[i].is_finite()).collect();
        match (rows.first(), rows.last()) {
            (Some(&f), Some(&l)) if rows.iter().all(|&i| b[i] == b[f]) => (vec![xs[f], xs[l]], vec![b[f], b[l]]),
            _ => rows.iter().map(|&i| (xs[i], b[i])).unzip(),
        }
    };
    let (bx, by) = line(&result.baseline);
    let (mx, my): (Vec<f64>, Vec<f64>) = peaks
        .iter()
        .flat_map(|p| {
            let (first, last) = ends(p);
            [(first, at(ys, first, before(p))), (last, at(ys, last, p.right_index))]
        })
        .unzip();
    let (baseline, centers, markers) =
        (format!("Baseline of {of}"), format!("Peak Centers of {of}"), format!("Base Markers of {of}"));
    let units = inp.units.as_str();
    let mut plot = vec![
        num(Designation::X, "X", xu, &baseline, bx),
        num(Designation::Y, "Y", units, &baseline, by),
        num(Designation::X, "X", xu, &centers, peaks.iter().map(|p| p.center).collect()),
        num(Designation::Y, "Y", units, &centers, peaks.iter().map(|p| ys[p.index]).collect()),
        num(Designation::X, "X", xu, &markers, mx),
        num(Designation::Y, "Y", units, &markers, my),
    ];
    // Min&Max in both directions has a second level (T781).
    if let Some(b) = &result.negative_baseline {
        let (bx, by) = line(b);
        let name = format!("Baseline of the negative peaks of {of}");
        plot.insert(2, num(Designation::X, "X", xu, &name, bx));
        plot.insert(3, num(Designation::Y, "Y", units, &name, by));
    }
    vec![("Integration_Result", results), ("Integrated_Curve_Data", curves), ("Plot_Data", plot)]
}

fn run_peak_chain(
    spec: &PeakChainSpec,
    inputs: &[Input<'_>],
    beside: &mut Vec<NewColumn>,
    sheets: &mut Vec<(&'static str, Vec<SheetColumn>)>,
    notes: &mut Vec<String>,
) -> Result<ResultTable, AnalysisError> {
    // Origin's Integrate goal (integrate, no fit) writes its own three sheets per input and no
    // baseline column beside the data (T333).
    let integrate_goal = spec.integrate && spec.fit.is_none();
    if spec.chain.baseline == ChainBaseline::MinMax && spec.fit.is_some() {
        return Err(AnalysisError::BadOption(MIN_MAX_GOALS.into()));
    }
    let split;
    let inputs: &[Input<'_>] = if spec.regions.is_empty() {
        inputs
    } else {
        split = region_inputs(inputs, &spec.regions)?;
        notes.push(format!("{} regions, each with its own baseline and peaks", spec.regions.len()));
        &split
    };
    if spec.integral.first == Some(0) {
        return Err(AnalysisError::BadOption("the number of peaks to integrate must be 1 or more".into()));
    }
    if spec.integral.first.is_some() && spec.fit.is_some() {
        return Err(AnalysisError::BadOption(
            "a fit takes all found peaks; the first peaks only is for integration".into(),
        ));
    }
    let from_zero = spec.integrate && spec.integral.from_zero;
    let properties = spec.fit.as_ref().map(|f| *f.properties).unwrap_or_default();
    properties.check().map_err(AnalysisError::BadOption)?;
    let more_integral = if spec.integrate { spec.integral.columns("", "") } else { Vec::new() };
    let more_fit = properties.columns("", "");
    let mut parameters = peakresults::ParameterRows::default();
    let mut headers: Vec<&str> = vec!["Row", "Center", "Height"];
    if spec.integrate {
        headers.extend(["Area", "Area %", "FWHM", "Left limit", "Right limit"]);
        headers.extend(more_integral.iter().map(|q| q.0));
    }
    if spec.fit.is_some() {
        headers.extend(["Fit center", "Fit height", "Fit FWHM", "Fit area", "Fit area %"]);
        headers.extend(more_fit.iter().map(|q| q.0.as_str()));
    }
    let mut t = ResultTable::new(&headers);
    for inp in inputs {
        let (xs, ys) = (inp.xs(), inp.ys());
        let chain = sheet_rows(&spec.chain, inp);
        let centers = (!spec.centers.is_empty()).then_some(&spec.centers[..]);
        let mut result = if from_zero {
            calc::analyze_peaks_from_zero(xs, ys, &chain, centers)
        } else if centers.is_none() {
            calc::analyze_peaks(xs, ys, &chain)
        } else {
            calc::analyze_peaks_at(xs, ys, &chain, &spec.centers)
        }
        .map_err(|e| match e {
            calc::ChainError::NoBaseline => AnalysisError::BadOption(format!(
                "column {}: the baseline could not be made (anchor points need at least two different X values, and the data at least two points)",
                inp.short
            )),
            calc::ChainError::UnsortedX => AnalysisError::BadOption(format!(
                "column {}: X is not sorted; sort the rows along X before analysing peaks",
                inp.short
            )),
            calc::ChainError::Fsd(why) | calc::ChainError::Limits(why) | calc::ChainError::Xps(why) => {
                AnalysisError::BadOption(format!("column {}: {why}", inp.short))
            }
        })?;
        if result.peaks.is_empty() {
            return Err(AnalysisError::BadOption(format!(
                "no peaks were found in column {}; lower the height filter or change the search method",
                inp.short
            )));
        }
        if integrate_goal {
            if let Some(n) = spec.integral.first {
                result.peaks.truncate(n);
            }
            sheets.extend(integrate_goal_sheets(inp, &result, &spec.integral));
        } else if !matches!(spec.chain.baseline, ChainBaseline::None) {
            beside.push(NewColumn {
                after: inp.id,
                long_name: format!("Baseline of {}", inp.name),
                units: inp.units.clone(),
                comments: format!("Baseline of {}{}", inp.short, inp.range_note()),
                data: inp.aligned(&result.baseline),
            });
        }
        if let Some(b) = result.negative_baseline.as_ref().filter(|_| !integrate_goal) {
            beside.push(NewColumn {
                after: inp.id,
                long_name: format!("Baseline of {} (negative peaks)", inp.name),
                units: inp.units.clone(),
                comments: format!("Baseline of the negative peaks of {}{}", inp.short, inp.range_note()),
                data: inp.aligned(b),
            });
        }
        if let Some(note) = baseline_note(&spec.chain.baseline, inp, &result) {
            notes.push(format!("baseline of {}: {note}", inp.short));
        }
        // The multi-peak fit, started at the found peaks.
        let mut fitted_peaks: Vec<[f64; 5]> = Vec::new();
        let mut fitted_more: Vec<Vec<f64>> = Vec::new();
        if let Some(fs) = &spec.fit {
            let n = xs.len();
            // An XPS baseline is no function of the fit: the peaks are fitted to the data less the
            // baseline, and the curves written are put back on it (T781).
            let under = result.xps.is_some().then_some(&result.baseline);
            let ys: &[f64] = if under.is_some() { &result.corrected } else { ys };
            let on_baseline = |curve: Vec<f64>| match under {
                Some(b) => curve.iter().zip(b).map(|(v, b)| v + b).collect(),
                None => curve,
            };
            let (y0, m) = match (fs.baseline, &spec.chain.baseline) {
                (_, ChainBaseline::Xps(o)) => match &result.xps {
                    Some(x) if !o.snap => (x.final_height, 0.0),
                    _ => (0.0, 0.0),
                },
                (_, ChainBaseline::None) => {
                    // Below upward peaks, above downward ones; peaks of both kinds stand on Y = 0.
                    let down = result.peaks.iter().filter(|p| p.height < 0.0).count();
                    let values = ys.iter().copied().filter(|v| v.is_finite());
                    let y0 = if down == 0 {
                        values.fold(f64::INFINITY, f64::min)
                    } else if down == result.peaks.len() {
                        values.fold(f64::NEG_INFINITY, f64::max)
                    } else {
                        0.0
                    };
                    (y0, 0.0)
                }
                (FitBaseline::Constant, _) => {
                    let v: Vec<f64> = result.baseline.iter().copied().filter(|b| b.is_finite()).collect();
                    (v.iter().sum::<f64>() / v.len().max(1) as f64, 0.0)
                }
                (FitBaseline::Linear, _) => {
                    let ok: Vec<usize> =
                        (0..n).filter(|&i| result.baseline[i].is_finite() && xs[i].is_finite()).collect();
                    let (f, l) = (ok[0], ok[ok.len() - 1]);
                    let (b0, b1) = (result.baseline[f], result.baseline[l]);
                    let m = if xs[l] == xs[f] { 0.0 } else { (b1 - b0) / (xs[l] - xs[f]) };
                    (b0 - m * xs[f], m)
                }
            };
            let finite_x = xs.iter().copied().filter(|v| v.is_finite());
            let span = finite_x.clone().fold(f64::NEG_INFINITY, f64::max) - finite_x.fold(f64::INFINITY, f64::min);
            let starts: Vec<argos_fit::multipeak::PeakStart> = result
                .peaks
                .iter()
                .map(|p| argos_fit::multipeak::PeakStart {
                    center: p.center,
                    // (Not Origin's FWHM, which on flat data can be no width: analysis-tools 11.8.)
                    fwhm: if p.width > 0.0 { p.width } else { span / 20.0 },
                    height: ys[p.index] - (y0 + m * p.center),
                })
                .collect();
            let shapes = fs.shapes_for(starts.len());
            let halves: Vec<(f64, f64)> = result.peaks.iter().map(|p| (p.left_half, p.right_half)).collect();
            let model =
                argos_fit::multipeak::MultiPeak::new(&shapes, fs.baseline, &starts, &halves, fs.bounds.as_deref())
                    .map_err(|e| AnalysisError::BadOption(format!("column {}: {e}", inp.short)))?;
            let mut func = model.func.clone().with_initial("y0", y0);
            if fs.baseline == FitBaseline::Linear {
                func = func.with_initial("m", m);
            }
            let report = argos_fit::nlsf::fit(&func, xs, ys, &argos_fit::nlsf::FitOptions::default()).map_err(|e| {
                AnalysisError::BadOption(format!("column {}: the multi-peak fit failed: {e}", inp.short))
            })?;
            let get = |name: String| report.param(&name).map_or(f64::NAN, |p| p.value);
            let values: Vec<f64> = report.params.iter().map(|p| p.value).collect();
            let mut total = 0.0;
            for (k, shape) in shapes.iter().enumerate() {
                let peak = shape.summary(&model.params_of(k, &values));
                total += peak.area;
                fitted_peaks.push([peak.center, peak.height, peak.fwhm, peak.area, 0.0]);
            }
            for p in fitted_peaks.iter_mut() {
                p[4] = if total != 0.0 { 100.0 * p[3] / total } else { f64::NAN };
            }
            fitted_more = properties.values(&model, &values, xs);
            let old = |s: &PeakShape| matches!(s, PeakShape::Gauss | PeakShape::Lorentz | PeakShape::Voigt);
            if fs.parameters || !shapes.iter().all(old) {
                parameters.add(&inp.label, &model, &report);
            }
            notes.push(format!(
                "{}: {} fit of {} peaks, R^2 = {:.6}, reduced chi-square = {:.6e}, {} iterations{}",
                inp.label,
                argos_fit::multipeak::shapes_name(&shapes, "+"),
                starts.len(),
                report.stats.r_squared,
                report.stats.reduced_chi_sqr,
                report.stats.iterations.unwrap_or(0),
                if report.warnings.is_empty() { String::new() } else { format!(" ({})", report.warnings.join("; ")) }
            ));
            beside.push(NewColumn {
                after: inp.id,
                long_name: format!("Peak fit of {}", inp.name),
                units: inp.units.clone(),
                comments: format!(
                    "{} multi-peak fit of {}{}",
                    argos_fit::multipeak::shapes_name(&shapes, "+"),
                    inp.short,
                    inp.range_note()
                ),
                data: inp.aligned(&on_baseline(report.fitted.clone())),
            });
            if fs.peak_curves {
                let (y0f, mf) =
                    (get("y0".into()), if fs.baseline == FitBaseline::Linear { get("m".into()) } else { 0.0 });
                for (k, shape) in shapes.iter().enumerate() {
                    let p = model.params_of(k, &values);
                    let curve: Vec<f64> = xs
                        .iter()
                        .map(|&x| if x.is_finite() { y0f + mf * x + shape.eval(&p, x) } else { f64::NAN })
                        .collect();
                    beside.push(NewColumn {
                        after: inp.id,
                        long_name: format!("Peak {} of {}", k + 1, inp.name),
                        units: inp.units.clone(),
                        comments: format!(
                            "{} peak {} of the multi-peak fit of {}{}",
                            shape.name(),
                            k + 1,
                            inp.short,
                            inp.range_note()
                        ),
                        data: inp.aligned(&on_baseline(curve)),
                    });
                }
            }
        }
        let xu = &inp.x_units;
        let area_unit = unit_product(&inp.units, xu);
        for (i, p) in result.peaks.iter().enumerate() {
            let mut v = vec![(p.index + inp.first + 1) as f64, p.center, p.height];
            let mut u = vec![String::new(), xu.clone(), inp.units.clone()];
            if spec.integrate {
                v.extend([p.area, p.area_percent, p.fwhm, p.left_x, p.right_x]);
                u.extend([area_unit.clone(), "%".to_string(), xu.clone(), xu.clone(), xu.clone()]);
                v.extend(spec.integral.values(&result, p));
                u.extend(spec.integral.columns(xu, &area_unit).into_iter().map(|q| q.1));
            }
            if spec.fit.is_some() {
                v.extend(fitted_peaks[i]);
                u.extend([xu.clone(), inp.units.clone(), xu.clone(), area_unit.clone(), "%".to_string()]);
                v.extend(&fitted_more[i]);
                u.extend(properties.columns(xu, &area_unit).into_iter().map(|q| q.1));
            }
            t.push_row(format!("Peak {} of {}", i + 1, inp.label), v, u);
        }
    }
    if more_fit.iter().any(|q| q.0 != "Resolution")
        && t.rows.iter().any(|(_, v)| {
            let from = headers.len() - more_fit.len();
            v[from..].iter().zip(&more_fit).any(|(v, q)| v.is_nan() && q.0 != "Resolution")
        })
    {
        notes.push("an empty property does not exist for that peak function (its integral has no finite value)".into());
    }
    sheets.extend(parameters.sheet());
    Ok(t)
}

mod acceptance;
mod acf;
mod anova3;
mod anova_extras;
mod arima;
mod binscatter;
mod capability;
mod categorical;
mod changepoint;
mod controlchart;
mod crosstab_report;
mod curves;
mod decompose;
mod descriptive;
mod discriminant;
mod dist;
mod doe;
mod estimation_size;
mod expsmooth;
mod fft;
mod filters;
mod forest;
mod gage;
mod interp_z;
mod lifedist;
mod manhattan;
mod manip;
mod means_plot;
mod montecarlo;
mod multivariate;
mod partcorr;
mod peakresults;
mod power;
mod power_curve;
mod qpcr;
mod quantreg;
mod rank_extras;
mod rarechart;
mod reducegroup;
mod rmanova;
mod rmmixed;
mod roc;
mod row_ttest;
mod simsurface;
mod simulate;
mod stability;
mod stationarity;
mod statistics;
mod summary;
mod survival;
mod timepivot;
mod timeseries;
mod wavelet;
mod weibullfit;
mod western;
mod xyz_trace;
mod xyzarea;
pub use acceptance::{AcceptanceOutput, AcceptanceSpec, acceptance_sampling};
pub use argos_calc::{
    DUP_TOL, DupMethod, EvenGrid, GroupDivide, GroupMethod, GroupReduceOptions, LinePoint, MedianEdge, MergedX,
    MergedY, REDUCE_AUTO_FACTOR, ReduceGroup, ReduceMethod, ReduceOptions,
};
pub use manip::{
    MedianFilterSpec, ReduceDupSpec, Shift, SubtractLineSpec, TranslateAxis, TranslateSpec, dup_method_name,
};
pub use power::{PowerGoal, PowerKind, PowerOutput, PowerSide, PowerSpec, power_analysis};
pub use power_curve::PowerCurve;
pub use reducegroup::{ReduceByGroupSpec, parse_x_length, parse_x_value};

impl Project {
    /// A new graph with a column plot of each (bin centre, count) pair of columns.
    fn histogram_graph(&mut self, ids: &[ColumnId], plots: &[(usize, usize)]) -> WindowId {
        let long_name = ids.first().and_then(|c| self.locate(*c)).map(|(b, _, _)| b.title_for_graph());
        let graph = self.add_graph(crate::template::Template::Scatter);
        for &(x, y) in plots {
            self.add_plot_xy(graph, 0, Some(ids[x]), ids[y], None).expect("the graph and the new columns exist");
        }
        let count_title = plots.first().and_then(|&(_, y)| self.column(ids[y])).map(|c| c.display_name().to_string());
        if let Some(g) = self.graph_mut(graph) {
            if let Some(l) = g.layers.first_mut() {
                for p in &mut l.plots {
                    p.kind = crate::graph::PlotKind::Column;
                }
                l.apply_palette();
                l.y_axis.title = count_title;
                // The bars start at zero.
                l.y_axis.min = Some(0.0);
            }
            if let Some(name) = long_name {
                g.long_name = name;
            }
        }
        graph
    }

    /// A new graph with the scatter and line plots of a probability plot; the plan names columns of the
    /// new result sheet by position.
    fn xy_graph(&mut self, ids: &[ColumnId], plan: &dist::XyGraph) -> WindowId {
        if !plan.look.panels.is_empty() {
            return self.panel_graph(ids, plan);
        }
        let long_name = ids.first().and_then(|c| self.locate(*c)).map(|(b, _, _)| b.title_for_graph());
        let graph = self.add_graph(crate::template::Template::Scatter);
        for (k, p) in plan.plots.iter().enumerate() {
            // T501: a plot's Y error bars from a column of the sheet.
            let err = plan.look.y_errors.iter().find(|(i, _)| *i == k).map(|(_, c)| ids[*c]);
            self.push_plot_xy(graph, 0, Some(ids[p.x]), ids[p.y], err).expect("the graph and the new columns exist");
        }
        if let Some(g) = self.graph_mut(graph) {
            if let Some(l) = g.layers.first_mut() {
                // The colours once for all the plots, while they are still of the template's kind.
                l.recolor_automatic();
                style_layer(l, plan, ids);
            }
            if let Some(name) = long_name {
                g.long_name = name;
            }
            if let Some(title) = &plan.look.title {
                g.long_name = title.clone();
            }
        }
        if let Some(ov) = &plan.look.overlay {
            self.overlay_layer(graph, ids, ov);
        }
        graph
    }

    /// One graph with a panel for each graph of `plan.look.panels`, two in a row (T776).
    fn panel_graph(&mut self, ids: &[ColumnId], plan: &dist::XyGraph) -> WindowId {
        use crate::panels::PanelLayout;
        let panels = &plan.look.panels;
        let template = crate::template::Template::Scatter;
        let frame = template.new_graph(WindowId(0), "").layers[0].frame;
        let groups: Vec<Vec<ColumnId>> = panels.iter().map(|g| g.plots.iter().map(|p| ids[p.y]).collect()).collect();
        let layout = if plan.look.stacked {
            let mut one = PanelLayout::grid(panels.len(), 1, &frame);
            one.order = crate::panels::PanelOrder::TopDown;
            // The plots share the page as it is, with room for the title above them.
            one.page = crate::panels::PanelPage::Keep;
            (one.margin_top, one.margin_bottom, one.v_gap) = (12.0, 13.0, 6.0);
            (one.margin_left, one.margin_right) = (14.0, 3.0);
            one
        } else {
            PanelLayout::grid(panels.len().div_ceil(2), 2, &frame)
        };
        let graph = self.plot_panels(template, &groups, &layout).expect("a few panels of new columns");
        if let Some(g) = self.graph_mut(graph) {
            for (l, sub) in g.layers.iter_mut().zip(panels) {
                for (plot, spec) in l.plots.iter_mut().zip(&sub.plots) {
                    (plot.x, plot.y_error) = (Some(ids[spec.x]), None);
                }
                style_layer(l, sub, ids);
            }
            if let Some(title) = &plan.look.title {
                g.long_name = title.clone();
            }
        }
        graph
    }

    /// The second layer of a graph that has plots of its own against axes on the top and right edges (the
    /// loading vectors of a biplot).
    fn overlay_layer(&mut self, graph: WindowId, ids: &[ColumnId], ov: &dist::Overlay) {
        use crate::graph::{AxisSide, LayerLink, ScaleLink};
        let Some(parent) = self.graph(graph).and_then(|g| g.layers.first()).cloned() else { return };
        let mut layer = crate::template::right_y_layer(&parent, 0);
        layer.link = Some(LayerLink { parent: 0, x: ScaleLink::None, y: ScaleLink::None });
        layer.x_axis.side = AxisSide::Opposite;
        layer.x_axis.min = Some(ov.x_range.0);
        layer.x_axis.max = Some(ov.x_range.1);
        layer.y_axis.min = Some(ov.y_range.0);
        layer.y_axis.max = Some(ov.y_range.1);
        layer.x_axis.major_step = None;
        layer.y_axis.major_step = None;
        layer.x_axis.title = Some(String::new());
        layer.y_axis.title = Some(String::new());
        layer.x_axis.show_title = false;
        layer.y_axis.show_title = false;
        for axis in [&mut layer.x_axis, &mut layer.y_axis] {
            axis.color = ov.color;
            axis.tick_font.color = ov.color;
            axis.additional_line = None;
        }
        if let Some(g) = self.graph_mut(graph) {
            g.layers.push(layer);
        }
        for p in &ov.plots {
            self.add_plot_xy(graph, 1, Some(ids[p.x]), ids[p.y], None).expect("the graph and the new columns exist");
        }
        if let Some(l) = self.graph_mut(graph).and_then(|g| g.layers.get_mut(1)) {
            for (plot, spec) in l.plots.iter_mut().zip(&ov.plots) {
                plot.kind = spec.kind;
                plot.label = Some(spec.label.clone());
                plot.line.color = ov.color;
                plot.line.width_pt = 0.5;
                plot.symbol.color = ov.color;
                plot.auto_color = false;
            }
            for &(i, col) in &ov.labels {
                if let Some(plot) = l.plots.get_mut(i) {
                    plot.decor.labels = crate::graph::DataLabels {
                        enable: true,
                        form: crate::graph::LabelForm::Column { column: ids[col] },
                        position: crate::graph::LabelPosition::Right,
                        font: {
                            let mut f = crate::graph::Font::new("Arial", 18.0);
                            f.color = ov.color;
                            f
                        },
                        ..Default::default()
                    };
                }
            }
        }
    }

    /// Runs an analysis tool on worksheet columns. See the module text for
    /// where the results go. On error nothing is changed.
    pub fn analyze(&mut self, request: &Request) -> Result<Report, AnalysisError> {
        self.analyze_to(request, &OutputTarget::NextToInput)
    }

    /// Like [`Project::analyze`], with a choice of where the one-value-per-row results go.
    pub fn analyze_to(&mut self, request: &Request, output: &OutputTarget) -> Result<Report, AnalysisError> {
        let first = *request.columns.first().ok_or(AnalysisError::NoColumns)?;
        let (book, _, _) = self.locate(first).ok_or(AnalysisError::NoSuchColumn(first))?;
        let book_id = book.id;
        let sheet_index = book
            .sheets
            .iter()
            .position(|s| s.column(first).is_some())
            .expect("the column was located in this workbook");
        let sheet = &book.sheets[sheet_index];

        let mut inputs = Vec::with_capacity(request.columns.len());
        // The two-way ANOVA reads its columns itself: the factor columns may hold text (the gage study too).
        let own_columns = matches!(
            request.tool,
            Tool::Gage(_)
                | Tool::TwoWayAnova(_)
                | Tool::ThreeWayAnova(_)
                | Tool::RmAnova(_)
                | Tool::PartialCorrelation(_)
                | Tool::Crosstab(_)
                | Tool::DiscreteFrequency(_)
                | Tool::PropTest(_)
                | Tool::PoissonTest(_)
                | Tool::Roc(_)
                | Tool::QuantReg(_)
                | Tool::Manhattan(_)
                | Tool::KaplanMeier(_)
                | Tool::LifeDist(_)
                | Tool::LifeDistArbitrary(_)
                | Tool::Turnbull(_)
                | Tool::LifeRegression(_)
                | Tool::Cox(_)
                | Tool::Discriminant(_)
                | Tool::WeibullFit(_)
                | Tool::Qpcr(_)
                | Tool::QpcrCurve(_)
                | Tool::Western(_)
                | Tool::Stability(_)
                | Tool::RandomForest(_)
                | Tool::FactorialDesign(_)
                | Tool::MixtureDesign(_)
                | Tool::MonteCarlo(_)
                | Tool::FactorialEffects(_)
                | Tool::SplitPlotDesign(_)
                | Tool::SplitPlotEffects(_)
                | Tool::GraphSummary(_)
                | Tool::SimulateCurve(_)
                | Tool::XyzArea
                | Tool::XyzTraceInterp(_)
                | Tool::InterpolateZ(_)
                | Tool::SimulateSurface(_)
        );
        // T587: Process Capability's subgroup ID column (the last chosen) is read on its own, as text or numbers.
        let id_column = match &request.tool {
            Tool::Capability(s) if s.subgroup_column && request.columns.len() >= 2 => request.columns.last().copied(),
            Tool::ControlChart(s) if s.last_column && request.columns.len() >= 2 => request.columns.last().copied(),
            _ => None,
        };
        // A column that is its own subgroup column would be left without any data.
        if let Some(id) = id_column
            && request.columns[..request.columns.len() - 1].contains(&id)
        {
            return Err(AnalysisError::BadOption(
                "the subgroup column is also a data column: choose the data column(s), then another column".into(),
            ));
        }
        let capability_ids: Option<Vec<Option<String>>> = id_column.map(|id| {
            sheet.column(id).map_or_else(Vec::new, |c| (0..c.len()).map(|r| survival::group_cell(c, r)).collect())
        });
        // T773: the indexed one-way ANOVA reads its groups from a factor column, which may hold text.
        let mut rows_left_out = 0;
        let own_columns = match &request.tool {
            Tool::Anova(spec) if spec.indexed => {
                (inputs, rows_left_out) =
                    anova_extras::indexed_groups(sheet, &request.columns, request.rows, "the one-way ANOVA")?;
                true
            }
            tool if tool.indexed_rank_test().is_some() => {
                let what = tool.indexed_rank_test().unwrap_or_default();
                if matches!(tool, Tool::Friedman(_)) {
                    inputs = rank_extras::indexed_blocks(sheet, &request.columns, request.rows)?;
                } else {
                    (inputs, rows_left_out) =
                        anova_extras::indexed_groups(sheet, &request.columns, request.rows, what)?;
                    if matches!(tool, Tool::MannWhitney(_) | Tool::KsTwoSample(_)) && inputs.len() != 2 {
                        return Err(AnalysisError::BadOption(format!(
                            "{what} needs exactly two groups, the factor column has {}",
                            inputs.len()
                        )));
                    }
                }
                true
            }
            _ => own_columns,
        };
        for id in request.columns.iter().filter(|_| !own_columns).filter(|id| Some(**id) != id_column) {
            let index = sheet.column_index(*id).ok_or_else(|| {
                if self.column(*id).is_some() {
                    AnalysisError::DifferentSheets
                } else {
                    AnalysisError::NoSuchColumn(*id)
                }
            })?;
            let c = &sheet.columns[index];
            let y = sheet.values_of(c).ok_or_else(|| AnalysisError::NotNumeric(c.short_name.clone()))?;
            if y.is_empty() {
                return Err(AnalysisError::Empty(c.short_name.clone()));
            }
            // T304: a column with a sampling interval is analysed at its interval, not at the sheet's X
            // column (Origin writes it as belonging to no X column, T303).
            let x_col = sheet.x_for(index).filter(|x| x.id != c.id && x.data.is_numeric() && c.sampling.is_none());
            let x: Vec<f64> = match (&c.sampling, x_col.and_then(Column::numeric)) {
                (Some(s), _) => s.values(y.len()),
                (None, Some(v)) => (0..y.len()).map(|i| v.get(i).copied().unwrap_or(f64::NAN)).collect(),
                (None, None) => (1..=y.len()).map(|i| i as f64).collect(),
            };
            let sampled_name =
                c.sampling.as_ref().map(|s| if s.long_name.is_empty() { "X".to_string() } else { s.long_name.clone() });
            let (first, last) = resolve_rows(request.rows, &c.short_name, &x, y.len())?;
            inputs.push(Input {
                id: c.id,
                short: c.short_name.clone(),
                label: column_label(c),
                name: c.display_name().to_string(),
                units: c.units.clone(),
                x_name: sampled_name
                    .clone()
                    .unwrap_or_else(|| x_col.map_or_else(|| "Row".to_string(), |x| x.display_name().to_string())),
                x_short: sampled_name
                    .unwrap_or_else(|| x_col.map_or_else(|| "Row".to_string(), |x| x.short_name.clone())),
                x_units: match &c.sampling {
                    Some(s) => s.units.clone(),
                    None => x_col.map_or_else(String::new, |x| x.units.clone()),
                },
                x,
                y,
                first,
                last,
            });
        }

        let mut beside: Vec<NewColumn> = Vec::new();
        // T300: Normalize Columns puts its columns at the end of the sheet, each with the designation of
        // its source, as Origin 2016's rnormalize and normalize do; empty for the other tools.
        // T302: Interpolate too, with the even grid kept as the column's sampling interval.
        let mut at_end: Vec<(Designation, Option<crate::sampling::SamplingInterval>)> = Vec::new();
        // T801: columns of `beside` (by position) that hold text or show their numbers as dates.
        let mut own_cells: std::collections::HashMap<usize, (ColumnData, NumberFormat)> = Default::default();
        let mut on_sheet: Vec<SheetColumn> = Vec::new();
        // Statistics on Columns: the group columns, after the `Data` column of its table.
        let mut group_columns: Vec<SheetColumn> = Vec::new();
        // The plain labels of Statistics on Columns' data sets, for its `Data` column (T839).
        let mut data_labels: Option<Vec<String>> = None;
        // Number formats of columns of the result sheet (by position) that are not General: dates.
        let mut sheet_formats: Vec<(usize, NumberFormat)> = Vec::new();
        // Further result sheets, each with its name prefix (the Integrate goal's three sheets, T333).
        let mut more_sheets: Vec<(&'static str, Vec<SheetColumn>)> = Vec::new();
        let mut table: Option<ResultTable> = None;
        let mut notes: Vec<String> = Vec::new();
        // Plots of a new graph: indices into `on_sheet` of the X and the Y column.
        let mut graph_plots: Vec<(usize, usize)> = Vec::new();
        let mut comparison_pairs: Vec<(usize, usize)> = Vec::new();
        // The two-way ANOVA builds its own source of the Multiple Comparisons Plot (T520).
        let mut two_way_source: Option<crate::compplot::ComparisonSource> = None;
        // A graph of scatter and line plots (probability plots).
        let mut xy_graph: Option<dist::XyGraph> = None;
        // Further graphs of the same tool (loading plot, biplot).
        let mut more_xy_graphs: Vec<dist::XyGraph> = Vec::new();
        // The graphs of a graphical summary (three layers each).
        let mut summary_graphs: Vec<summary::SummaryGraph> = Vec::new();
        // The result graphs of an FFT or IFFT.
        let mut fft_graphs: Vec<fft::FftGraph> = Vec::new();
        // Continuous Wavelet's scales and the rows of each signal it used (T803: its pseudo-frequency and matrix).
        let mut cwt_runs: Option<wavelet::CwtRuns> = None;
        // STFT's matrix sheets, one per input (T292), and their heat maps once the book exists.
        // Each with its input's short name, for the book's and the heat maps' long names.
        let mut stft_sheets: Vec<(String, MatrixSheet)> = Vec::new();

        match &request.tool {
            Tool::TwoWayAnova(spec) => {
                let (out, source) = statistics::two_way_anova(spec, sheet, &request.columns, request.rows)?;
                two_way_source = source;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                (xy_graph, more_xy_graphs) = split_graphs(out.graphs);
            }
            Tool::ThreeWayAnova(spec) => {
                let out = anova3::three_way_anova(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                (xy_graph, more_xy_graphs) = split_graphs(out.graphs);
            }
            Tool::RmAnova(spec) => {
                let out = rmanova::rm_anova(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                (xy_graph, more_xy_graphs) = split_graphs(out.graphs);
            }
            Tool::PartialCorrelation(spec) => {
                let out = partcorr::partial_correlation(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
            }
            Tool::Crosstab(spec) => {
                let out = categorical::crosstab(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
            }
            Tool::DiscreteFrequency(spec) => {
                let out = statistics::discrete_frequency(spec, sheet, &request.columns, request.rows)?;
                on_sheet = out.on_sheet;
                notes = out.notes;
            }
            Tool::PropTest(spec) => {
                let (counted, counts_notes) =
                    statistics::counted_proportions(spec, sheet, &request.columns, request.rows)?;
                let out = statistics::prop_test(&counted)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = counts_notes;
                notes.extend(out.notes);
            }
            Tool::PoissonTest(spec) => {
                let out = statistics::poisson_test(spec)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
            }
            Tool::SimulateCurve(spec) => {
                let out = simulate::run(spec, self)?;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
            }
            Tool::SimulateSurface(spec) => {
                let out = simsurface::run(spec)?;
                on_sheet = out.on_sheet;
                notes = out.notes;
            }
            Tool::XyzArea => {
                let out = xyzarea::xyz_area(sheet, &request.columns, request.rows)?;
                table = out.table;
                notes = out.notes;
            }
            Tool::InterpolateZ(options) => {
                let made = interp_z::run(options, sheet, &request.columns, request.rows)?;
                let long_name = format!("InterpolatedZ{}", next_label_index(sheet, "InterpolatedZ"));
                if *output == OutputTarget::NextToInput {
                    // At the end of the sheet, as XYZ Trace Interpolation: one row per place of the request.
                    beside.push(NewColumn {
                        after: request.columns[4],
                        long_name,
                        units: made.units,
                        comments: made.comments,
                        data: made.data,
                    });
                    at_end.push((Designation::Z, None));
                } else {
                    on_sheet.push(SheetColumn {
                        designation: Designation::Z,
                        long_name,
                        units: made.units,
                        comments: made.comments,
                        data: ColumnData::numeric(made.data),
                    });
                }
            }
            Tool::XyzTraceInterp(spec) => {
                let made = xyz_trace::run(spec, sheet, &request.columns, request.rows)?;
                // At the end of the input sheet, as the trace interpolation of a curve; "New sheet" makes one.
                if *output == OutputTarget::NextToInput {
                    for (designation, sc) in made {
                        beside.push(NewColumn {
                            after: request.columns[2],
                            long_name: sc.long_name,
                            units: sc.units,
                            comments: sc.comments,
                            data: match sc.data {
                                ColumnData::Numeric(v) => std::sync::Arc::unwrap_or_clone(v),
                                _ => Vec::new(),
                            },
                        });
                        at_end.push((designation, None));
                    }
                } else {
                    on_sheet.extend(made.into_iter().map(|(_, sc)| sc));
                }
            }
            Tool::TTest(_)
            | Tool::VarTest(_)
            | Tool::Anova(_)
            | Tool::Histogram(_)
            | Tool::Binning2D(_)
            | Tool::Normality(_)
            | Tool::StemLeaf(_)
            | Tool::MannWhitney(_)
            | Tool::SignedRank(_)
            | Tool::KruskalWallis(_)
            | Tool::Correlation(_)
            | Tool::SignTest(_)
            | Tool::KsTwoSample(_)
            | Tool::MedianTest(_)
            | Tool::Friedman(_)
            | Tool::Grubbs(_)
            | Tool::Dixon(_) => {
                let out = statistics::run(&request.tool, &inputs)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                graph_plots = out.plots;
                comparison_pairs = out.comparison_pairs;
                (xy_graph, more_xy_graphs) = split_graphs(out.graphs);
                if rows_left_out > 0 {
                    notes.push(format!("{rows_left_out} rows with a missing factor level or no number were left out."));
                }
            }
            Tool::DistFit(_) | Tool::ProbPlot(_) => {
                let out = dist::run(&request.tool, &inputs)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
            }
            Tool::Manhattan(spec) => {
                let out = manhattan::run(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
            }
            Tool::QuantReg(spec) => {
                let out = quantreg::run(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
            }
            Tool::Roc(spec) => {
                let out = roc::run(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
            }
            Tool::SplitPlotDesign(spec) => {
                let out = doe::run_split_design(spec)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
            }
            Tool::SplitPlotEffects(spec) => {
                let out = doe::run_split_effects(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
            }
            Tool::MonteCarlo(spec) => {
                let out = montecarlo::run(spec)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
            }
            Tool::MixtureDesign(spec) => {
                let out = doe::run_mixture(spec)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
            }
            Tool::FactorialDesign(spec) => {
                let out = doe::run_design(spec)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
            }
            Tool::FactorialEffects(spec) => {
                let out = doe::run_effects(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                // Without the effects graph, the half-normal plot is the new graph (T380).
                (xy_graph, more_xy_graphs) = split_graphs(out.graph.into_iter().chain(out.more_graphs).collect());
            }
            Tool::RandomForest(spec) => {
                let out = forest::run(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
            }
            Tool::Stability(spec) => {
                let (out, formats) = stability::run(spec, sheet, &request.columns, request.rows)?;
                sheet_formats = formats;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
            }
            Tool::Qpcr(spec) => {
                let out = qpcr::run(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
            }
            Tool::QpcrCurve(spec) => {
                let out = qpcr::run_curve(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
            }
            Tool::Western(spec) => {
                let out = western::run(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
            }
            Tool::Discriminant(spec) => {
                let out = discriminant::run(spec, sheet, &request.columns, request.rows)?;
                table = Some(out.table);
                on_sheet = out.on_sheet;
                more_sheets = out.more_sheets;
                notes = out.notes;
                xy_graph = out.graph;
                more_xy_graphs = out.more_graphs;
            }
            Tool::Cox(spec) => {
                let out = lifedist::run_cox(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
                more_xy_graphs = out.more_graphs;
            }
            Tool::WeibullFit(spec) => {
                let out = weibullfit::run(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
                more_xy_graphs = out.more_graphs;
            }
            Tool::LifeRegression(spec) => {
                let out = lifedist::run_regression(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
                more_xy_graphs = out.more_graphs;
            }
            Tool::Turnbull(spec) => {
                let out = lifedist::run_turnbull(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
            }
            Tool::LifeDistArbitrary(spec) => {
                let out = lifedist::run_arbitrary(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
                more_xy_graphs = out.more_graphs;
            }
            Tool::LifeDist(spec) => {
                let out = lifedist::run(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
                more_xy_graphs = out.more_graphs;
            }
            Tool::KaplanMeier(spec) => {
                let out = survival::run(spec, sheet, &request.columns, request.rows)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
                more_xy_graphs = out.more_graphs;
            }
            Tool::GraphSummary(spec) => {
                let out = summary::run(spec, sheet, &request.columns, request.rows)?;
                table = Some(out.table);
                on_sheet = out.on_sheet;
                notes = out.notes;
                summary_graphs = out.graphs;
            }
            Tool::TimePivot(spec) => {
                let out = timepivot::run(spec, &inputs)?;
                table = Some(out.table);
                on_sheet = out.on_sheet;
                notes = out.notes;
                // Column 0 is the Period label; column 1 holds the period start as date numbers (T358).
                sheet_formats.push((1, spec.period.format()));
            }
            Tool::BinScatter(spec) => {
                let out = binscatter::run(spec, &inputs)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
            }
            Tool::ChangePoint(spec) => {
                let out = changepoint::run(spec, &inputs)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
            }
            Tool::Capability(spec) => {
                let out = capability::run(spec, &inputs, capability_ids.as_deref())?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
                more_xy_graphs = out.more_graphs;
            }
            Tool::Gage(spec) => {
                let out = gage::run(spec, sheet, &request.columns, request.rows)?;
                on_sheet = out.main;
                more_sheets = out.more;
                notes = out.notes;
                xy_graph = out.graph;
                more_xy_graphs = out.more_graphs;
            }
            Tool::ControlChart(spec) => {
                let out = controlchart::run(spec, &inputs, capability_ids.as_deref())?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
                more_xy_graphs = out.more_graphs;
            }
            Tool::RareChart(spec) => {
                let out = rarechart::run(spec, &inputs)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
                more_xy_graphs = out.more_graphs;
            }
            Tool::Arima(spec) => {
                let out = arima::run(spec, &inputs)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
                more_xy_graphs = out.more_graphs;
            }
            Tool::ExpSmooth(spec) => {
                let out = expsmooth::run(spec, &inputs)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
                more_xy_graphs = out.more_graphs;
            }
            Tool::TrendAnalysis(_) | Tool::MovingAverage(_) => {
                let out = match &request.tool {
                    Tool::TrendAnalysis(spec) => timeseries::run_trend(spec, &inputs)?,
                    Tool::MovingAverage(spec) => timeseries::run_moving(spec, &inputs)?,
                    _ => unreachable!("only these two come here"),
                };
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
                more_xy_graphs = out.more_graphs;
            }
            Tool::Stationarity(spec) => {
                let out = stationarity::run(spec, &inputs)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
            }
            Tool::Decompose(spec) => {
                let out = decompose::run(spec, &inputs)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
                more_xy_graphs = out.more_graphs;
            }
            Tool::Acf(spec) => {
                let out = acf::run(spec, &inputs)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
                more_xy_graphs = out.more_graphs;
            }
            Tool::Pca(_) | Tool::Kmeans(_) => {
                let texts = match &request.tool {
                    Tool::Pca(spec) => observation_texts(sheet, spec.labels, &inputs)?,
                    _ => None,
                };
                let out = multivariate::run(&request.tool, &inputs, texts)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
                xy_graph = out.graph;
                more_xy_graphs = out.more_graphs;
            }
            Tool::Intersect(spec) if !spec.include_touching && *output == OutputTarget::NextToInput => {
                // T322, measured in Origin 2016: intersect adds "Intersection X1" (X) and "Intersection
                // Y1" (Y) at the end of the input sheet, without comments; a second run adds X2 and Y2.
                let out = curves::run(&request.tool, &inputs)?;
                notes = out.notes;
                let n = next_label_index(sheet, "Intersection X");
                let first = inputs.first().map(|i| i.id).expect("two input columns");
                for sc in out.on_sheet {
                    let axis = if sc.designation == Designation::X { "X" } else { "Y" };
                    beside.push(NewColumn {
                        after: first,
                        long_name: format!("Intersection {axis}{n}"),
                        units: sc.units,
                        comments: String::new(),
                        data: match sc.data {
                            ColumnData::Numeric(v) => std::sync::Arc::unwrap_or_clone(v),
                            _ => Vec::new(),
                        },
                    });
                    at_end.push((sc.designation, None));
                }
            }
            Tool::AverageCurves(_) | Tool::Intersect(_) | Tool::PolygonArea => {
                let out = curves::run(&request.tool, &inputs)?;
                table = out.table;
                on_sheet = out.on_sheet;
                notes = out.notes;
            }
            Tool::ReduceDup(_) => {
                // T321: Origin's reducedup adds its columns at the end of the input sheet (measured,
                // analysis-tools 12.1), numbered on after the columns of earlier runs.
                let mut columns = Vec::new();
                manip::run(&request.tool, &inputs, &mut beside, &mut columns)?;
                let shift = next_label_index(sheet, "ReduceDupX") - 1;
                let first = inputs.first().map(|i| i.id);
                for sc in columns {
                    let long_name = ["ReduceDupX", "ReduceDupY", "DupXCount", "DupX"]
                        .iter()
                        .find_map(|prefix| {
                            let n: usize = sc.long_name.strip_prefix(prefix)?.parse().ok()?;
                            Some(format!("{prefix}{}", n + shift))
                        })
                        .unwrap_or(sc.long_name);
                    beside.push(NewColumn {
                        after: first.expect("an input column"),
                        long_name,
                        units: sc.units,
                        comments: sc.comments,
                        data: match sc.data {
                            ColumnData::Numeric(v) => std::sync::Arc::unwrap_or_clone(v),
                            _ => Vec::new(),
                        },
                    });
                    at_end.push((sc.designation, None));
                }
            }
            Tool::ReduceByGroup(spec) => {
                let first = inputs.first().map(|i| i.id).ok_or(AnalysisError::NoColumns)?;
                let (columns, said) = reducegroup::run(spec, sheet, &inputs, next_label_index(sheet, "ReducedX"))?;
                notes = said;
                for (sc, format) in columns {
                    // At the end of the input sheet, as the pictures of Origin's help show it.
                    if *output == OutputTarget::NewSheet {
                        sheet_formats.push((on_sheet.len(), format));
                        on_sheet.push(sc);
                        continue;
                    }
                    at_end.push((sc.designation, None));
                    own_cells.insert(beside.len(), (sc.data, format));
                    beside.push(NewColumn {
                        after: first,
                        long_name: sc.long_name,
                        units: sc.units,
                        comments: sc.comments,
                        data: Vec::new(),
                    });
                }
            }
            Tool::SubtractLine(_) | Tool::ReduceX(_) | Tool::Translate(_) | Tool::MedianFilter(_) | Tool::Fsd(_) => {
                manip::run(&request.tool, &inputs, &mut beside, &mut on_sheet)?;
            }
            Tool::PeakChain(spec) => {
                table = Some(run_peak_chain(spec, &inputs, &mut beside, &mut more_sheets, &mut notes)?);
            }
            Tool::PeakBaseline(spec) => run_peak_baseline(spec, &inputs, sheet, &mut beside, &mut notes)?,
            Tool::Integrate(spec) => {
                let mut t =
                    ResultTable::new(&["Area", "X start", "X end", "Peak X", "Peak height", "Width at half height"]);
                for inp in &inputs {
                    let options = calc::IntegrateOptions {
                        area_type: spec.area_type,
                        end_point_baseline: spec.end_point_baseline,
                        rows: None,
                    };
                    let r = calc::integrate(inp.xs(), inp.ys(), &options)
                        .ok_or_else(|| AnalysisError::TooFewPoints(inp.short.clone()))?;
                    let area_unit = unit_product(&inp.units, &inp.x_units);
                    let xu = &inp.x_units;
                    t.push_row(
                        inp.label.clone(),
                        vec![r.area, r.x1, r.x2, r.peak_x, r.peak_height, r.width],
                        vec![area_unit.clone(), xu.clone(), xu.clone(), xu.clone(), inp.units.clone(), xu.clone()],
                    );
                    if spec.cumulative {
                        let baseline = if spec.end_point_baseline { ", end-point baseline subtracted" } else { "" };
                        let kind = if spec.area_type == AreaType::Absolute { "Absolute integral" } else { "Integral" };
                        beside.push(NewColumn {
                            after: inp.id,
                            long_name: format!("Integral of {}", inp.name),
                            units: area_unit,
                            comments: format!("{kind} of {}{}{baseline}", inp.short, inp.range_note()),
                            data: inp.aligned(&r.cumulative),
                        });
                    }
                }
                table = Some(t);
            }
            Tool::IntegrateRanges(spec) => {
                if spec.ranges.is_empty() {
                    return Err(AnalysisError::BadOption("give at least one range to integrate".into()));
                }
                let mut t = ResultTable::new(&[
                    "First row",
                    "Last row",
                    "X start",
                    "X end",
                    "Area",
                    "Absolute area",
                    "Peak X",
                    "Peak height",
                    "Width at half height",
                ]);
                for inp in &inputs {
                    for (k, range) in spec.ranges.iter().enumerate() {
                        let (f, l) = match *range {
                            RowRange::All => (inp.first, inp.last),
                            RowRange::Rows(from, to) => {
                                let (f, l) = resolve_rows(*range, &inp.short, &inp.x, inp.y.len())?;
                                let (f, l) = (f.max(inp.first), l.min(inp.last));
                                if f > l {
                                    return Err(AnalysisError::BadRows(from, to, inp.short.clone(), inp.y.len()));
                                }
                                (f, l)
                            }
                            RowRange::XBetween(..) => {
                                let (f, l) = resolve_rows(*range, &inp.short, inp.xs(), inp.last + 1 - inp.first)?;
                                (f + inp.first, l + inp.first)
                            }
                        };
                        let (xs, ys) = (&inp.x[f..=l], &inp.y[f..=l]);
                        let options = |area_type| calc::IntegrateOptions {
                            area_type,
                            end_point_baseline: spec.end_point_baseline,
                            rows: None,
                        };
                        // Worksheet rows (1-based) of the first and last point that is actually used:
                        // points with a missing X or Y are skipped by the integration.
                        let usable = |i: &usize| xs[*i].is_finite() && ys[*i].is_finite();
                        let first_used = (0..xs.len()).find(usable).map_or(f + 1, |i| f + i + 1);
                        let last_used = (0..xs.len()).rev().find(usable).map_or(f + 1, |i| f + i + 1);
                        let math = calc::integrate(xs, ys, &options(AreaType::Mathematical))
                            .ok_or_else(|| AnalysisError::TooFewPoints(inp.short.clone()))?;
                        let abs = calc::integrate(xs, ys, &options(AreaType::Absolute))
                            .ok_or_else(|| AnalysisError::TooFewPoints(inp.short.clone()))?;
                        let area_unit = unit_product(&inp.units, &inp.x_units);
                        let xu = &inp.x_units;
                        t.push_row(
                            format!("{}, range {}", inp.label, k + 1),
                            vec![
                                first_used as f64,
                                last_used as f64,
                                math.x1,
                                math.x2,
                                math.area,
                                abs.area,
                                math.peak_x,
                                math.peak_height,
                                math.width,
                            ],
                            vec![
                                String::new(),
                                String::new(),
                                xu.clone(),
                                xu.clone(),
                                area_unit.clone(),
                                area_unit,
                                xu.clone(),
                                inp.units.clone(),
                                xu.clone(),
                            ],
                        );
                    }
                }
                table = Some(t);
            }
            Tool::CvCharge(spec) => {
                let mut t = ResultTable::new(&["First row", "Last row", "E start", "E end", "Charge"]);
                for inp in &inputs {
                    let segments = calc::cv_charge(inp.xs(), inp.ys(), spec.scan_rate, spec.end_point_baseline)
                        .ok_or_else(|| {
                            if spec.scan_rate.is_finite() && spec.scan_rate > 0.0 {
                                AnalysisError::TooFewPoints(inp.short.clone())
                            } else {
                                AnalysisError::BadOption("the scan rate must be a number above 0".into())
                            }
                        })?;
                    let q_unit = unit_product(&inp.units, "s");
                    let xu = &inp.x_units;
                    let units = || vec![String::new(), String::new(), xu.clone(), xu.clone(), q_unit.clone()];
                    let (mut anodic, mut cathodic) = (0.0, 0.0);
                    for (k, s) in segments.iter().enumerate() {
                        if s.anodic {
                            anodic += s.charge;
                        } else {
                            cathodic += s.charge;
                        }
                        let dir = if s.anodic { "anodic" } else { "cathodic" };
                        t.push_row(
                            format!("{}, sweep {} ({dir})", inp.label, k + 1),
                            vec![
                                (inp.first + s.first + 1) as f64,
                                (inp.first + s.last + 1) as f64,
                                s.e_start,
                                s.e_end,
                                s.charge,
                            ],
                            units(),
                        );
                    }
                    for (what, q) in [("anodic", anodic), ("cathodic", cathodic)] {
                        t.push_row(
                            format!("{}, all {what} sweeps", inp.label),
                            vec![f64::NAN, f64::NAN, f64::NAN, f64::NAN, q],
                            units(),
                        );
                    }
                }
                notes.push(format!(
                    "Charge = integral of I dE / scan rate, scan rate {}{}",
                    statistics::num(spec.scan_rate),
                    if spec.end_point_baseline { "; the line through each sweep's ends subtracted" } else { "" }
                ));
                table = Some(t);
            }
            Tool::CurveMath(spec) => {
                let reference = match spec.operand {
                    CurveOperand::Constant(c) => {
                        if !c.is_finite() {
                            return Err(AnalysisError::BadOption(format!("{c} is not a usable operand")));
                        }
                        if spec.op == CurveOp::Divide && c == 0.0 {
                            return Err(AnalysisError::BadOption("cannot divide by 0".into()));
                        }
                        None
                    }
                    CurveOperand::Reference(id) => {
                        let (_, rsheet, rcol) = self.locate(id).ok_or(AnalysisError::NoSuchColumn(id))?;
                        // A masked or filter-hidden reference point is left out of the reference (T258).
                        let ry =
                            rsheet.values_of(rcol).ok_or_else(|| AnalysisError::NotNumeric(rcol.short_name.clone()))?;
                        let at = rsheet.column_index(id).expect("the column was located in this sheet");
                        let x_col = rsheet.x_for(at).filter(|x| x.id != id && x.data.is_numeric());
                        let rx: Vec<f64> = match x_col.and_then(Column::numeric) {
                            Some(v) => (0..ry.len()).map(|i| v.get(i).copied().unwrap_or(f64::NAN)).collect(),
                            None => (1..=ry.len()).map(|i| i as f64).collect(),
                        };
                        Some((rcol.short_name.clone(), rcol.display_name().to_string(), rx, ry))
                    }
                };
                let word = match spec.op {
                    CurveOp::Add => "plus",
                    CurveOp::Subtract => "minus",
                    CurveOp::Multiply => "times",
                    CurveOp::Divide => "divided by",
                    CurveOp::Power => "to the power of",
                };
                for inp in &inputs {
                    let units = match (spec.op, reference.is_some()) {
                        (CurveOp::Add | CurveOp::Subtract, _) => inp.units.clone(),
                        (CurveOp::Multiply | CurveOp::Divide, false) => inp.units.clone(),
                        _ => String::new(),
                    };
                    match (&reference, spec.operand) {
                        (None, CurveOperand::Constant(c)) => {
                            beside.push(NewColumn {
                                after: inp.id,
                                long_name: format!("{} {word} {c}", inp.name),
                                units,
                                comments: format!("{} {word} {c}{}", inp.short, inp.range_note()),
                                data: inp.aligned(&calc::curve_math_const(inp.ys(), spec.op, c)),
                            });
                        }
                        (Some((rshort, rname, rx, ry)), _) => {
                            let valid =
                                rx.iter().zip(ry.iter()).filter(|(a, b)| a.is_finite() && b.is_finite()).count();
                            if valid < 2 {
                                return Err(AnalysisError::TooFewPoints(rshort.clone()));
                            }
                            let r = calc::curve_math_ref(inp.xs(), inp.ys(), rx, ry, spec.op, spec.common_only)
                                .ok_or_else(|| {
                                    AnalysisError::BadOption(format!(
                                        "column {} and the reference column {rshort} share no X range",
                                        inp.short
                                    ))
                                })?;
                            let long_name = format!("{} {word} {rname}", inp.name);
                            let comments = format!("{} {word} reference {rshort}{}", inp.short, inp.range_note());
                            if spec.common_only {
                                on_sheet.push(SheetColumn {
                                    designation: Designation::X,
                                    long_name: inp.x_name.clone(),
                                    units: inp.x_units.clone(),
                                    comments: String::new(),
                                    data: ColumnData::numeric(r.x),
                                });
                                on_sheet.push(SheetColumn {
                                    designation: Designation::Y,
                                    long_name,
                                    units,
                                    comments: format!("{comments}, common X range only"),
                                    data: ColumnData::numeric(r.y),
                                });
                            } else {
                                beside.push(NewColumn {
                                    after: inp.id,
                                    long_name,
                                    units,
                                    comments,
                                    data: inp.aligned(&r.y),
                                });
                            }
                        }
                        (None, CurveOperand::Reference(_)) => unreachable!("the reference was read above"),
                    }
                }
            }
            Tool::Convolution(ConvolutionSpec { response: other, circular, normalize, interval: _ })
            | Tool::SignalCorrelation(SignalCorrelationSpec { other, circular, normalize, interval: _ }) => {
                let conv = matches!(request.tool, Tool::Convolution(_));
                // Origin 2016 (T673): conv reads a missing value as 0, corr1 leaves it out.
                let missing = if conv { Missing::Zero } else { Missing::Skip };
                let (_, _, ocol) = self.locate(*other).ok_or(AnalysisError::NoSuchColumn(*other))?;
                let oshort = ocol.short_name.clone();
                let ovalues = signal_values_with(
                    ocol.numeric().ok_or_else(|| AnalysisError::NotNumeric(oshort.clone()))?,
                    &oshort,
                    missing,
                )?;
                for inp in &inputs {
                    let y = signal_values_with(inp.ys(), &inp.short, missing)?;
                    let (x, v, x_name, what) = if conv {
                        let Tool::Convolution(spec) = &request.tool else { unreachable!() };
                        let step = match spec.interval {
                            Some(d) if d.is_finite() && d > 0.0 => d,
                            Some(d) => return Err(AnalysisError::BadOption(format!("{d} is not a usable interval"))),
                            None => auto_interval(inp.xs()),
                        };
                        let v = calc::convolve(&y, &ovalues, *circular, *normalize);
                        let x = (0..v.len()).map(|k| k as f64 * step).collect();
                        (x, v, inp.x_name.clone(), "convolved with")
                    } else {
                        let Tool::SignalCorrelation(spec) = &request.tool else { unreachable!() };
                        if !(spec.interval.is_finite() && spec.interval > 0.0) {
                            return Err(AnalysisError::BadOption(format!(
                                "{} is not a usable interval",
                                spec.interval
                            )));
                        }
                        let (lags, v) = calc::correlate(&y, &ovalues, *circular, *normalize);
                        (lags.iter().map(|l| l * spec.interval).collect(), v, "Lag".to_string(), "correlated with")
                    };
                    let x_units = if conv { inp.x_units.clone() } else { String::new() };
                    on_sheet.push(SheetColumn {
                        designation: Designation::X,
                        long_name: x_name,
                        units: x_units,
                        comments: String::new(),
                        data: ColumnData::numeric(x),
                    });
                    on_sheet.push(SheetColumn {
                        designation: Designation::Y,
                        long_name: format!("{} {what} {}", inp.name, ocol.display_name()),
                        units: String::new(),
                        comments: format!(
                            "{} {what} {oshort}{}{}",
                            inp.short,
                            if *circular { ", circular" } else { "" },
                            if *normalize { ", normalized" } else { "" }
                        ),
                        data: ColumnData::numeric(v),
                    });
                }
            }
            Tool::Deconvolution(spec) => {
                let (_, _, rcol) = self.locate(spec.response).ok_or(AnalysisError::NoSuchColumn(spec.response))?;
                let rshort = rcol.short_name.clone();
                // Origin 2016 (T673): a missing value in the signal or response is 0.
                let response = signal_values_with(
                    rcol.numeric().ok_or_else(|| AnalysisError::NotNumeric(rshort.clone()))?,
                    &rshort,
                    Missing::Zero,
                )?;
                for inp in &inputs {
                    let y = signal_values_with(inp.ys(), &inp.short, Missing::Zero)?;
                    let step = match spec.interval {
                        Some(d) if d.is_finite() && d > 0.0 => d,
                        Some(d) => return Err(AnalysisError::BadOption(format!("{d} is not a usable interval"))),
                        None => auto_interval(inp.xs()),
                    };
                    let v = calc::deconvolve(&y, &response, spec.normalize, spec.circular)
                        .map_err(|e| AnalysisError::BadOption(format!("{}: {e}", inp.short)))?;
                    on_sheet.push(SheetColumn {
                        designation: Designation::X,
                        long_name: inp.x_name.clone(),
                        units: inp.x_units.clone(),
                        comments: String::new(),
                        data: ColumnData::numeric((0..v.len()).map(|k| k as f64 * step).collect()),
                    });
                    // Origin 2016 (T292): no Long Name, Comments "deconvolution of B, C".
                    on_sheet.push(SheetColumn {
                        designation: Designation::Y,
                        long_name: String::new(),
                        units: String::new(),
                        comments: format!("deconvolution of {}, {rshort}", inp.short),
                        data: ColumnData::numeric(v),
                    });
                }
            }
            Tool::Stft(spec) => {
                for inp in &inputs {
                    let y = inp.signal()?;
                    let mut o = spec.options;
                    if spec.auto_interval {
                        o.interval = auto_interval(inp.xs());
                    }
                    let r = calc::stft(&y, &o).map_err(|e| AnalysisError::BadOption(format!("{}: {e}", inp.short)))?;
                    if r.spectra.len() > 2000 {
                        return Err(AnalysisError::BadOption(format!(
                            "{}: {} segments are too many columns; use a longer window or less overlap",
                            inp.short,
                            r.spectra.len()
                        )));
                    }
                    let what = match o.output {
                        StftOutput::Amplitude => "amplitude",
                        StftOutput::Db => "dB",
                    };
                    let x0 =
                        inp.xs().iter().copied().find(|v| v.is_finite()).filter(|_| spec.auto_interval).unwrap_or(0.0);
                    if spec.matrix {
                        match stft_matrix(inp, x0, &r, o.output) {
                            Ok(Some(m)) => stft_sheets.push((inp.short.clone(), m)),
                            Ok(None) => notes.push(format!("{}: one segment only, so there is no matrix", inp.short)),
                            Err(e) => notes.push(format!("{}: no matrix ({e})", inp.short)),
                        }
                    }
                    let note = format!("STFT {what} of {}{}", inp.short, inp.range_note());
                    on_sheet.push(SheetColumn {
                        designation: Designation::X,
                        long_name: "Frequency".into(),
                        units: String::new(),
                        comments: note.clone(),
                        data: ColumnData::numeric(r.frequency),
                    });
                    for (t, s) in r.time.iter().zip(r.spectra) {
                        let t = calc_time(x0 + t);
                        on_sheet.push(SheetColumn {
                            designation: Designation::Y,
                            long_name: format!("{} at {} = {t}", inp.name, inp.x_name),
                            units: if o.output == StftOutput::Db { "dB".into() } else { inp.units.clone() },
                            comments: note.clone(),
                            data: ColumnData::numeric(s),
                        });
                    }
                }
            }
            Tool::Fft(spec) => {
                let out = fft::run_fft(spec, self, request.rows, &inputs)?;
                on_sheet = out.on_sheet;
                notes = out.notes;
                fft_graphs = out.graphs;
            }
            Tool::FftFilter(spec) => {
                let o = spec.options;
                if [o.cutoff, o.freq1, o.freq2, o.threshold, o.pass, o.stop].iter().flatten().any(|v| !v.is_finite()) {
                    return Err(AnalysisError::BadOption(
                        "the filter frequencies and threshold must be numbers".into(),
                    ));
                }
                for inp in &inputs {
                    // Origin 2016 (T674): rows with a missing X or Y are left out, the others filtered (the interval
                    // from their X values), and the left-out rows stay missing in the result.
                    let (ys, xs) = (inp.ys(), inp.xs());
                    let end = ys.iter().rposition(|v| !v.is_nan()).map_or(0, |i| i + 1);
                    let kept: Vec<usize> =
                        (0..end).filter(|&i| !ys[i].is_nan() && !xs.get(i).is_some_and(|x| x.is_nan())).collect();
                    let y: Vec<f64> = kept.iter().map(|&i| ys[i]).collect();
                    let x: Vec<f64> = kept.iter().filter_map(|&i| xs.get(i).copied()).collect();
                    if y.is_empty() {
                        return Err(AnalysisError::TooFewPoints(inp.short.clone()));
                    }
                    if y.iter().chain(&x).any(|v| v.is_infinite()) {
                        return Err(AnalysisError::BadOption(format!("column {} has infinite values", inp.short)));
                    }
                    let dt = spec.interval.unwrap_or_else(|| auto_interval(&x));
                    if !(dt.is_finite() && dt > 0.0) {
                        return Err(AnalysisError::BadOption(format!("{dt} is not a usable interval")));
                    }
                    let word = match spec.options.kind {
                        FftFilterType::LowPass => "low pass",
                        FftFilterType::HighPass => "high pass",
                        FftFilterType::BandPass => "band pass",
                        FftFilterType::BandBlock => "band block",
                        FftFilterType::Threshold => "threshold",
                        FftFilterType::LowPassParabolic => "parabolic low pass",
                    };
                    beside.push(NewColumn {
                        after: inp.id,
                        long_name: format!("{} FFT filtered", inp.name),
                        units: inp.units.clone(),
                        comments: format!("FFT {word} filter of {}{}", inp.short, inp.range_note()),
                        data: inp.aligned(&put_back(&calc::fft_filter(&y, dt, &spec.options), &kept, end)),
                    });
                }
            }
            Tool::IirFilter(spec) => filters::run_iir(spec, &inputs, &mut beside, &mut more_sheets, &mut notes)?,
            Tool::IirApply(spec) => filters::run_apply(spec, self, &inputs, &mut beside, &mut notes)?,
            Tool::FirFilter(spec) => filters::run_fir(spec, &inputs, &mut beside)?,
            Tool::Envelope(spec) => {
                if !spec.options.npts.is_finite() {
                    return Err(AnalysisError::BadOption("the points on each side must be a number".into()));
                }
                for inp in &inputs {
                    // Rows without an X or a Y value drop out before the extremes are searched.
                    let (x, y): (Vec<f64>, Vec<f64>) =
                        inp.xs().iter().zip(inp.ys()).filter(|(x, y)| x.is_finite() && y.is_finite()).unzip();
                    let env = calc::envelope(&x, &y, &spec.options).map_err(|e| {
                        AnalysisError::BadOption(match e {
                            calc::EnvelopeError::BadNpts => "Points on each side cannot be negative".to_string(),
                            calc::EnvelopeError::TooFewExtremes => format!(
                                "column {} has fewer than two upper or two lower extreme points for {} points on each side",
                                inp.short, spec.options.npts
                            ),
                            calc::EnvelopeError::RepeatedX => {
                                format!("column {} has extreme points with the same X", inp.short)
                            }
                        })
                    })?;
                    let quoted = if inp.name == inp.short { inp.short.clone() } else { format!("\"{}\"", inp.name) };
                    for (k, (word, values)) in [("Upper", env.upper), ("Lower", env.lower)].into_iter().enumerate() {
                        let Some(values) = values else { continue };
                        let comments = format!("{word} Envelope of {quoted}{}", inp.range_note());
                        on_sheet.push(SheetColumn {
                            designation: Designation::X,
                            long_name: format!("Envelope X {}", k + 1),
                            units: String::new(),
                            comments: comments.clone(),
                            data: ColumnData::numeric(x.clone()),
                        });
                        on_sheet.push(SheetColumn {
                            designation: Designation::Y,
                            long_name: format!("Envelope Y {}", k + 1),
                            units: String::new(),
                            comments,
                            data: ColumnData::numeric(values),
                        });
                    }
                }
            }
            Tool::Coherence(spec) => {
                let (_, _, ocol) = self.locate(spec.other).ok_or(AnalysisError::NoSuchColumn(spec.other))?;
                let oshort = ocol.short_name.clone();
                let ovalues = ocol.numeric().ok_or_else(|| AnalysisError::NotNumeric(oshort.clone()))?;
                for inp in &inputs {
                    // Origin: the shorter signal is padded with zeros and a missing value is 0.
                    let trim = |v: &[f64]| {
                        let end = v.iter().rposition(|a| !a.is_nan()).map_or(0, |i| i + 1);
                        v[..end].to_vec()
                    };
                    let x = trim(inp.ys());
                    let y_end = (inp.last + 1).min(ovalues.len());
                    let y = trim(ovalues.get(inp.first.min(y_end)..y_end).unwrap_or(&[]));
                    if x.is_empty() {
                        return Err(AnalysisError::TooFewPoints(inp.short.clone()));
                    }
                    if y.is_empty() {
                        return Err(AnalysisError::TooFewPoints(oshort.clone()));
                    }
                    let r = calc::coherence(&x, &y, &spec.options).map_err(AnalysisError::BadOption)?;
                    on_sheet.push(SheetColumn {
                        designation: Designation::X,
                        long_name: "Frequency".into(),
                        units: String::new(),
                        comments: String::new(),
                        data: ColumnData::numeric(r.frequency),
                    });
                    on_sheet.push(SheetColumn {
                        designation: Designation::Y,
                        long_name: format!("{} coherence with {}", inp.name, ocol.display_name()),
                        units: String::new(),
                        comments: format!("Coherence of {} and {oshort}{}", inp.short, inp.range_note()),
                        data: ColumnData::numeric(r.coherence),
                    });
                }
            }
            Tool::Decimate(spec) => {
                for inp in &inputs {
                    // Origin 2016 (T673): rows with a missing X or Y are left out and put back as missing rows.
                    let ys = inp.ys();
                    let end = ys.iter().rposition(|v| !v.is_nan()).map_or(0, |i| i + 1);
                    let y = &ys[..end];
                    let x = &inp.xs()[..end];
                    if y.iter().chain(x).any(|v| v.is_infinite()) {
                        return Err(AnalysisError::BadOption(format!("column {} has infinite values", inp.short)));
                    }
                    if y.iter().zip(x).all(|(a, b)| a.is_nan() || b.is_nan()) {
                        return Err(AnalysisError::TooFewPoints(inp.short.clone()));
                    }
                    let (dx, dy) = calc::decimate_skipping_missing(x, y, &spec.options)
                        .map_err(|e| AnalysisError::BadOption(format!("column {}: {e}", inp.short)))?;
                    let o = &spec.options;
                    let how = match o.filter {
                        DecimateFilter::None => String::new(),
                        DecimateFilter::MovingAverage => ", moving average filter".to_string(),
                        DecimateFilter::Fir => format!(", FIR filter of order {}", o.order),
                    };
                    on_sheet.push(SheetColumn {
                        designation: Designation::X,
                        long_name: format!("Decimated {}", inp.x_name),
                        units: inp.x_units.clone(),
                        comments: String::new(),
                        data: ColumnData::numeric(dx),
                    });
                    on_sheet.push(SheetColumn {
                        designation: Designation::Y,
                        long_name: format!("Decimated {}", inp.name),
                        units: inp.units.clone(),
                        comments: format!("Every {} of {}{}{how}", ordinal(o.factor), inp.short, inp.range_note()),
                        data: ColumnData::numeric(dy),
                    });
                }
            }
            Tool::WaveletDecompose(spec) => wavelet::run_decompose(spec, &inputs, &mut on_sheet)?,
            Tool::WaveletMultiScale(spec) => wavelet::run_multiscale(spec, &inputs, &mut on_sheet)?,
            Tool::WaveletReconstruct(spec) => {
                let (_, _, dcol) = self.locate(spec.detail).ok_or(AnalysisError::NoSuchColumn(spec.detail))?;
                let dshort = dcol.short_name.clone();
                let detail = dcol.numeric().ok_or_else(|| AnalysisError::NotNumeric(dshort.clone()))?;
                wavelet::run_reconstruct(spec, &inputs, detail, &dshort, &mut on_sheet)?
            }
            Tool::WaveletDenoise(spec) => wavelet::run_denoise(spec, &inputs, &mut on_sheet)?,
            Tool::WaveletSmooth(spec) => wavelet::run_smooth(spec, &inputs, &mut on_sheet)?,
            Tool::ContinuousWavelet(spec) => {
                let (_, _, scol) = self.locate(spec.scales).ok_or(AnalysisError::NoSuchColumn(spec.scales))?;
                let sshort = scol.short_name.clone();
                let scales = scol.numeric().ok_or_else(|| AnalysisError::NotNumeric(sshort.clone()))?;
                cwt_runs = Some(wavelet::run_cwt(spec, &inputs, scales, &sshort, &mut on_sheet)?);
            }
            Tool::TraceInterp(spec) => {
                xyz_trace::check_points(spec.points)?;
                // Origin 2016's words in the comment (T326, measured with interp1trace method 0 to 2).
                let word = xyz_trace::method_word(spec.method);
                // T326: as Origin, InterpolatedX1 (X) and InterpolatedY1 (Y) at the end of the input sheet,
                // numbered on across inputs and runs; "New sheet" in the window still makes a sheet.
                let in_sheet = *output == OutputTarget::NextToInput;
                let mut n = next_label_index(sheet, "InterpolatedX");
                for inp in &inputs {
                    let (x, y) = calc::trace_interp(inp.xs(), inp.ys(), spec.method, spec.points).ok_or_else(|| {
                        let need = if spec.method == TraceMethod::CubicBSpline { 4 } else { 2 };
                        AnalysisError::BadOption(format!(
                            "{} needs at least {need} points that differ in X and in Y next to each other",
                            inp.short
                        ))
                    })?;
                    let comment = format!("{word} trace interp of {}{}", inp.short, inp.range_note());
                    if in_sheet {
                        beside.push(NewColumn {
                            after: inp.id,
                            long_name: format!("InterpolatedX{n}"),
                            units: inp.x_units.clone(),
                            comments: String::new(),
                            data: x,
                        });
                        at_end.push((Designation::X, None));
                        beside.push(NewColumn {
                            after: inp.id,
                            long_name: format!("InterpolatedY{n}"),
                            units: inp.units.clone(),
                            comments: comment,
                            data: y,
                        });
                        at_end.push((Designation::Y, None));
                        n += 1;
                        continue;
                    }
                    on_sheet.push(SheetColumn {
                        designation: Designation::X,
                        long_name: format!("InterpolatedX{n}"),
                        units: inp.x_units.clone(),
                        comments: String::new(),
                        data: ColumnData::numeric(x),
                    });
                    on_sheet.push(SheetColumn {
                        designation: Designation::Y,
                        long_name: format!("InterpolatedY{n}"),
                        units: inp.units.clone(),
                        comments: comment,
                        data: ColumnData::numeric(y),
                    });
                    n += 1;
                }
            }
            Tool::Ifft(spec) => {
                let out = fft::run_ifft(spec, self, request.rows, &inputs)?;
                on_sheet = out.on_sheet;
                notes = out.notes;
                fft_graphs = out.graphs;
            }
            Tool::Hilbert => {
                for inp in &inputs {
                    // Origin 2016 (T673): a missing value is 0.
                    let y = signal_values_with(inp.ys(), &inp.short, Missing::Zero)?;
                    beside.push(NewColumn {
                        after: inp.id,
                        long_name: format!("Hilbert transform of {}", inp.name),
                        units: inp.units.clone(),
                        comments: format!("Hilbert transform of {}{}", inp.short, inp.range_note()),
                        data: inp.aligned(&calc::hilbert(&y)),
                    });
                }
            }
            Tool::LevelCrossing(spec) => {
                if !spec.level.is_finite() {
                    return Err(AnalysisError::BadOption(format!("{} is not a usable level", spec.level)));
                }
                // Origin's default output (measured, analysis-tools.md 14): a column CrossingX<n> of
                // the crossing X values, without units, written even when there is no crossing.
                let level = spec.level;
                let first_number = next_crossing_number(sheet);
                if spec.deadtime > 1 && spec.min_gap > spec.deadtime {
                    return Err(AnalysisError::BadOption(format!(
                        "the duration ({}) must not be larger than the deadtime ({})",
                        spec.min_gap, spec.deadtime
                    )));
                }
                // With a deadtime every crossing is read and the deadtime rule replaces the pairs.
                let gap = if spec.deadtime > 1 { 1 } else { spec.min_gap };
                for (k, inp) in inputs.iter().enumerate() {
                    let n = first_number + k;
                    let found = calc::level_crossings(inp.xs(), inp.ys(), level, spec.index, gap);
                    let found = calc::after_deadtime(found, spec.deadtime);
                    let column = |long_name: String, units: &str, comments: String, data: Vec<f64>| NewColumn {
                        after: inp.id,
                        long_name,
                        units: units.to_string(),
                        comments,
                        data,
                    };
                    beside.push(column(
                        format!("CrossingX{n}"),
                        "",
                        format!("X values of Y= {level} Level Crossing of {}{}", inp.short, inp.range_note()),
                        found.iter().map(|c| c.x).collect(),
                    ));
                    if spec.details {
                        let about = format!("Level Crossing of {} at Y= {level}", inp.short);
                        beside.push(column(
                            format!("Directions{n}"),
                            "",
                            format!("{about}: 1 up, -1 down, 0 on the level without passing through"),
                            found.iter().map(|c| f64::from(c.direction)).collect(),
                        ));
                        beside.push(column(
                            format!("X Indices{n}"),
                            "",
                            format!("{about}: the row of each crossing"),
                            // Rows counted within the chosen row range, as Origin's xindex (measured T711:
                            // rows 4..9 number their first crossing 1, or 2 with Right).
                            found.iter().map(|c| c.row as f64).collect(),
                        ));
                        beside.push(column(
                            format!("Y Crossing Values{n}"),
                            &inp.units,
                            about,
                            vec![level; found.len()],
                        ));
                    }
                    notes.push(match found.len() {
                        0 => format!("{} does not reach Y = {level}", inp.short),
                        1 => format!("{} reaches Y = {level} once", inp.short),
                        c => format!("{} reaches Y = {level} {c} times", inp.short),
                    });
                }
            }
            Tool::ColumnMath(spec) => {
                let operand: Option<(String, String, Vec<f64>)> = match spec.operand {
                    CurveOperand::Constant(c) => {
                        if !c.is_finite() {
                            return Err(AnalysisError::BadOption(format!("{c} is not a usable operand")));
                        }
                        // Origin refuses to divide a column by the constant 0.
                        if spec.op == CurveOp::Divide && c == 0.0 {
                            return Err(AnalysisError::BadOption("cannot divide by 0".into()));
                        }
                        None
                    }
                    CurveOperand::Reference(id) => {
                        let (_, rsheet, rcol) = self.locate(id).ok_or(AnalysisError::NoSuchColumn(id))?;
                        // A masked or filter-hidden operand cell gives a missing result in its row (T258).
                        let r =
                            rsheet.values_of(rcol).ok_or_else(|| AnalysisError::NotNumeric(rcol.short_name.clone()))?;
                        Some((rcol.short_name.clone(), rcol.display_name().to_string(), r.to_vec()))
                    }
                };
                let word = match spec.op {
                    CurveOp::Add => "plus",
                    CurveOp::Subtract => "minus",
                    CurveOp::Multiply => "times",
                    CurveOp::Divide => "divided by",
                    CurveOp::Power => "to the power of",
                };
                for inp in &inputs {
                    let units = match (spec.op, operand.is_some()) {
                        (CurveOp::Add | CurveOp::Subtract, _) => inp.units.clone(),
                        (CurveOp::Multiply | CurveOp::Divide, false) => inp.units.clone(),
                        _ => String::new(),
                    };
                    let (long_name, comments, values) = match (&operand, spec.operand) {
                        (Some((rshort, rname, r)), _) => {
                            // Row i of the data goes with row i of the operand column.
                            let rows = r.get(inp.first..).unwrap_or(&[]);
                            (
                                format!("{} {word} {rname}", inp.name),
                                format!("{} {word} column {rshort}{}", inp.short, inp.range_note()),
                                calc::column_math(inp.ys(), spec.op, rows),
                            )
                        }
                        (None, CurveOperand::Constant(c)) => (
                            format!("{} {word} {c}", inp.name),
                            format!("{} {word} {c}{}", inp.short, inp.range_note()),
                            calc::curve_math_const(inp.ys(), spec.op, c),
                        ),
                        (None, CurveOperand::Reference(_)) => unreachable!("the operand column was read above"),
                    };
                    beside.push(NewColumn { after: inp.id, long_name, units, comments, data: inp.aligned(&values) });
                }
            }
            Tool::Differentiate(options) => {
                if !(1..=9).contains(&options.order) {
                    return Err(AnalysisError::BadOption("the derivative order must be between 1 and 9".into()));
                }
                if options.smooth {
                    // Otherwise the local polynomial fit is impossible and the column comes out empty.
                    let window = 2 * (options.npts / 2) + 1;
                    if options.poly >= window {
                        return Err(AnalysisError::BadOption(format!(
                            "the polynomial order ({}) of the smoothing derivative must be smaller than its \
                             window of {window} points",
                            options.poly
                        )));
                    }
                    if options.order > options.poly {
                        return Err(AnalysisError::BadOption(format!(
                            "a derivative of order {} needs a smoothing polynomial of at least that order (it is {})",
                            options.order, options.poly
                        )));
                    }
                }
                for inp in &inputs {
                    let d = calc::differentiate(inp.xs(), inp.ys(), options);
                    let which = if options.order == 1 { String::new() } else { format!(" (order {})", options.order) };
                    beside.push(NewColumn {
                        after: inp.id,
                        long_name: format!("Derivative{which} of {}", inp.name),
                        units: unit_ratio(&inp.units, &inp.x_units, options.order),
                        comments: format!("Derivative{which} of {}{}", inp.short, inp.range_note()),
                        data: inp.aligned(&d),
                    });
                }
            }
            Tool::Smooth(options) => {
                if options.npts == 0 {
                    return Err(AnalysisError::BadOption("the smoothing window needs at least one point".into()));
                }
                let how = match options.method {
                    SmoothMethod::AdjacentAveraging { weighted: false } => "adjacent averaging".to_string(),
                    SmoothMethod::AdjacentAveraging { weighted: true } => "weighted adjacent averaging".to_string(),
                    SmoothMethod::SavitzkyGolay { poly_order } => format!("Savitzky-Golay, order {poly_order}"),
                    SmoothMethod::Percentile { percent } => format!("percentile filter, {percent} %"),
                    SmoothMethod::FftFilter => "FFT filter".to_string(),
                    SmoothMethod::Lowess { span } => format!("Lowess, {}", local_span_text(span, options.npts)),
                    SmoothMethod::Loess { span } => format!("Loess, {}", local_span_text(span, options.npts)),
                    SmoothMethod::Binomial { order } => format!("binomial, order {order}"),
                };
                let window = if matches!(
                    options.method,
                    SmoothMethod::Lowess { .. } | SmoothMethod::Loess { .. } | SmoothMethod::Binomial { .. }
                ) {
                    String::new()
                } else {
                    format!(", {} points", options.npts)
                };
                for inp in &inputs {
                    let s = calc::smooth_xy(inp.xs(), inp.ys(), options);
                    beside.push(NewColumn {
                        after: inp.id,
                        long_name: format!("Smoothed {}", inp.name),
                        units: inp.units.clone(),
                        comments: format!("{} smoothed: {how}{window}{}", inp.short, inp.range_note()),
                        data: inp.aligned(&s),
                    });
                }
            }
            Tool::NormalizeRef(reference) => {
                // T260: the reference is read as analysis reads data (masked and filtered cells left out).
                let column = match *reference {
                    NormalizeRef::Column { column, .. } | NormalizeRef::Cell { column, .. } => column,
                };
                let (_, rsheet, rcol) = self.locate(column).ok_or(AnalysisError::NoSuchColumn(column))?;
                let values =
                    rsheet.values_of(rcol).ok_or_else(|| AnalysisError::NotNumeric(rcol.short_name.clone()))?;
                let rshort = rcol.short_name.clone();
                let usable = |v: f64| v.is_finite() && v != 0.0;
                let (method, describe, units) = match *reference {
                    NormalizeRef::Column { stat, .. } => {
                        let target = calc::ref_stat(&values, stat);
                        if !usable(target) {
                            return Err(AnalysisError::BadOption(format!(
                                "the {} of the reference column {rshort} is {target}; it cannot be matched",
                                stat.label()
                            )));
                        }
                        (
                            NormalizeMethod::MatchStat { stat, target },
                            format!("its {} matched to that of {rshort}", stat.label()),
                            Some(rcol.units.clone()),
                        )
                    }
                    NormalizeRef::Cell { row, .. } => {
                        let v = values.get(row).copied().unwrap_or(f64::NAN);
                        if !usable(v) {
                            return Err(AnalysisError::BadOption(format!(
                                "the reference cell {rshort}[{}] holds no number other than 0 (or is masked)",
                                row + 1
                            )));
                        }
                        (NormalizeMethod::Divide(v), format!("divided by {rshort}[{}] = {v}", row + 1), None)
                    }
                };
                for inp in &inputs {
                    if let NormalizeMethod::MatchStat { stat, .. } = method {
                        let own = calc::ref_stat(inp.ys(), stat);
                        if !usable(own) {
                            return Err(AnalysisError::BadOption(format!(
                                "the {} of {} is {own}; it cannot be scaled to the reference",
                                stat.label(),
                                inp.short
                            )));
                        }
                    }
                    let v = calc::normalize(inp.ys(), method);
                    beside.push(NewColumn {
                        after: inp.id,
                        long_name: format!("Normalized {}", inp.name),
                        units: units.clone().unwrap_or_default(),
                        comments: format!("{} normalized, {describe}{}", inp.short, inp.range_note()),
                        data: inp.aligned(&v),
                    });
                }
            }
            Tool::Normalize(method) => {
                if let NormalizeMethod::Divide(d) = method
                    && (*d == 0.0 || !d.is_finite())
                {
                    return Err(AnalysisError::BadOption(format!(
                        "cannot divide by {d}; give a finite value other than 0"
                    )));
                }
                // T300, measured in Origin 2016: long names Normalized1, Normalized2, ... after the highest
                // such name already in the sheet, comments "<method> of <column>".
                for (next, inp) in (next_normalized_index(sheet)..).zip(inputs.iter()) {
                    let v = calc::normalize(inp.ys(), *method);
                    let units =
                        if matches!(method, NormalizeMethod::Divide(_)) { inp.units.clone() } else { String::new() };
                    beside.push(NewColumn {
                        after: inp.id,
                        long_name: format!("Normalized{next}"),
                        units,
                        comments: format!("{} of {}{}", normalize_method_text(*method), inp.short, inp.range_note()),
                        data: inp.aligned(&v),
                    });
                    at_end.push((sheet.column(inp.id).map_or(Designation::Y, |c| c.designation), None));
                }
            }
            Tool::SubtractBaseline(spec) => {
                // A value that is not a number cannot be saved with the project (JSON writes it as null).
                let finite = match *spec {
                    BaselineSpec::Constant(level) => level.is_finite(),
                    BaselineSpec::Line(p1, p2) => [p1.0, p1.1, p2.0, p2.1].iter().all(|v| v.is_finite()),
                    BaselineSpec::Minimum | BaselineSpec::EndPoints => true,
                };
                if !finite {
                    return Err(AnalysisError::BadOption("the baseline needs finite values".into()));
                }
                for inp in &inputs {
                    let (xs, ys) = (inp.xs(), inp.ys());
                    let (v, what) = match *spec {
                        BaselineSpec::Constant(level) => (calc::subtract_constant(ys, level), format!("minus {level}")),
                        BaselineSpec::Minimum => {
                            let min = ys.iter().copied().filter(|v| v.is_finite()).fold(f64::INFINITY, f64::min);
                            if !min.is_finite() {
                                return Err(AnalysisError::TooFewPoints(inp.short.clone()));
                            }
                            (calc::subtract_constant(ys, min), "minus its minimum".to_string())
                        }
                        BaselineSpec::EndPoints => {
                            let valid = |i: &usize| xs[*i].is_finite() && ys[*i].is_finite();
                            let a = (0..ys.len()).find(valid);
                            let b = (0..ys.len()).rev().find(valid);
                            match (a, b) {
                                (Some(a), Some(b)) if a != b && xs[a] != xs[b] => (
                                    calc::subtract_line(xs, ys, (xs[a], ys[a]), (xs[b], ys[b])),
                                    "minus the line through its end points".to_string(),
                                ),
                                _ => return Err(AnalysisError::TooFewPoints(inp.short.clone())),
                            }
                        }
                        BaselineSpec::Line(p1, p2) => {
                            if p1.0 == p2.0 {
                                return Err(AnalysisError::BadOption(
                                    "the two baseline points need different X values".into(),
                                ));
                            }
                            (
                                calc::subtract_line(xs, ys, p1, p2),
                                format!("minus the line through ({}, {}) and ({}, {})", p1.0, p1.1, p2.0, p2.1),
                            )
                        }
                    };
                    beside.push(NewColumn {
                        after: inp.id,
                        long_name: format!("{} minus baseline", inp.name),
                        units: inp.units.clone(),
                        comments: format!("{} {what}{}", inp.short, inp.range_note()),
                        data: inp.aligned(&v),
                    });
                }
            }
            Tool::Interpolate(spec) => {
                let at_values: Option<Vec<f64>> = match spec.at {
                    Some(c) => Some(self.numeric(c).ok_or(AnalysisError::NoSuchColumn(c))?.to_vec()),
                    None => None,
                };
                if at_values.is_none() && spec.npts < 2 {
                    return Err(AnalysisError::BadOption("interpolation needs at least two result points".into()));
                }
                if spec.range.is_some_and(|(a, b)| !(a.is_finite() && b.is_finite())) {
                    return Err(AnalysisError::BadOption("the X range of the result needs finite values".into()));
                }
                if !spec.smoothing.is_finite() {
                    return Err(AnalysisError::BadOption("the smoothing factor must be a number".into()));
                }
                if spec.method == InterpMethod::BSpline && !(spec.smoothing >= 0.0 && spec.smoothing.is_finite()) {
                    return Err(AnalysisError::BadOption(
                        "the B-spline smoothing factor must be a number of at least 0".into(),
                    ));
                }
                let options = calc::InterpOptions {
                    method: spec.method,
                    boundary: spec.boundary,
                    extrapolation: spec.extrapolation,
                    smoothing: spec.smoothing,
                };
                let needed = if spec.method == InterpMethod::BSpline { 4 } else { 2 };
                // T302, measured in Origin 2016: interp1xy and interp1 write one Y column per input at
                // the end of the input's sheet, "Interpolated Y1", "Interpolated Y2", ..., with the comment
                // "Linear interp of B"; the even grid is the column's sampling interval (no X column).
                let first_index = next_label_index(sheet, "Interpolated Y");
                for (n, inp) in (first_index..).zip(inputs.iter()) {
                    let valid = inp.xs().iter().zip(inp.ys()).filter(|(a, b)| a.is_finite() && b.is_finite()).count();
                    if valid < needed {
                        return Err(if needed == 2 {
                            AnalysisError::TooFewPoints(inp.short.clone())
                        } else {
                            AnalysisError::BadOption(format!(
                                "column {} has fewer than four rows with both an X and a Y value; the B-spline needs four",
                                inp.short
                            ))
                        });
                    }
                    let (lo, hi) = match spec.range {
                        Some((a, b)) => (Some(a.min(b)), Some(a.max(b))),
                        None => (None, None),
                    };
                    let (gx, gy) = match &at_values {
                        Some(at) => (at.clone(), calc::interp1(inp.xs(), inp.ys(), at, &options)),
                        None => calc::interp1xy(inp.xs(), inp.ys(), spec.npts, lo, hi, &options),
                    };
                    let sampling = match (&at_values, gx.first(), gx.last()) {
                        (None, Some(&x0), Some(&x1)) if gx.len() > 1 => Some(crate::sampling::SamplingInterval {
                            x0,
                            inc: (x1 - x0) / (gx.len() - 1) as f64,
                            long_name: String::new(),
                            units: inp.x_units.clone(),
                        }),
                        _ => None,
                    };
                    beside.push(NewColumn {
                        after: inp.id,
                        long_name: format!("Interpolated Y{n}"),
                        units: inp.units.clone(),
                        comments: format!(
                            "{} interp of {}{}",
                            interp_method_text(spec.method),
                            inp.short,
                            inp.range_note()
                        ),
                        data: gy,
                    });
                    at_end.push((Designation::Y, sampling));
                }
            }
            Tool::FindPeaks(options) => {
                let mut t = ResultTable::new(&["Peaks found"]);
                for inp in &inputs {
                    let found = calc::find_peaks(inp.xs(), inp.ys(), options);
                    t.push_row(inp.label.clone(), vec![found.x.len() as f64], vec![String::new()]);
                    on_sheet.push(SheetColumn {
                        designation: Designation::X,
                        long_name: format!("Peak position ({})", inp.x_name),
                        units: inp.x_units.clone(),
                        comments: inp.label.clone(),
                        data: ColumnData::numeric(found.x),
                    });
                    on_sheet.push(SheetColumn {
                        designation: Designation::Y,
                        long_name: format!("Peak height ({})", inp.name),
                        units: inp.units.clone(),
                        comments: inp.label.clone(),
                        data: ColumnData::numeric(found.y),
                    });
                    on_sheet.push(SheetColumn {
                        designation: Designation::Disregard,
                        long_name: "Row".to_string(),
                        units: String::new(),
                        comments: inp.label.clone(),
                        data: ColumnData::numeric(found.rows.iter().map(|r| (r + inp.first) as f64).collect()),
                    });
                    for (name, rows) in [("Left foot", &found.left), ("Right foot", &found.right)] {
                        on_sheet.push(SheetColumn {
                            designation: Designation::Disregard,
                            long_name: format!("{name} ({})", inp.x_name),
                            units: inp.x_units.clone(),
                            comments: inp.label.clone(),
                            data: ColumnData::numeric(rows.iter().map(|&r| inp.xs()[r - 1]).collect()),
                        });
                    }
                }
                table = Some(t);
            }
            Tool::Statistics(spec) => {
                let out = statistics_table(spec, &inputs, sheet, &mut notes)?;
                table = Some(out.table);
                data_labels = Some(out.labels);
                group_columns = out.groups;
                if let Some(columns) = out.extremes {
                    more_sheets.push(("ExtremeValues", columns));
                }
            }
            Tool::RowStatistics(spec) => {
                row_statistics(spec, &inputs, sheet, &mut beside, &mut notes)?;
            }
            Tool::RowTTest(spec) => {
                row_ttest::run(spec, &inputs, sheet, &mut beside, &mut notes)?;
                // As an X-Function's <new>, at the end of the sheet.
                at_end = vec![(Designation::Y, None); beside.len()];
            }
        }

        // A table becomes a sheet too: a text column that names the input, then one column per number.
        let fit_goal = matches!(&request.tool, Tool::PeakChain(s) if s.fit.is_some());
        // Statistics writes its table first, then its Extreme Values sheet.
        let statistics = matches!(&request.tool, Tool::Statistics(_));
        if let Some(t) =
            table.as_ref().filter(|_| on_sheet.is_empty() && (more_sheets.is_empty() || fit_goal || statistics))
        {
            on_sheet.push(SheetColumn {
                designation: Designation::Label,
                long_name: "Data".to_string(),
                units: String::new(),
                comments: String::new(),
                data: ColumnData::text(match &data_labels {
                    Some(labels) => labels.clone(),
                    None => t.rows.iter().map(|(label, _)| label.clone()).collect(),
                }),
            });
            on_sheet.append(&mut group_columns);
            for (i, header) in t.headers.iter().enumerate() {
                on_sheet.push(SheetColumn {
                    designation: Designation::Y,
                    long_name: header.clone(),
                    units: t.units.get(i).cloned().unwrap_or_default(),
                    comments: String::new(),
                    data: ColumnData::numeric(t.rows.iter().map(|(_, v)| v[i]).collect()),
                });
                // Rows with different units: the unit of each row goes into a text column beside it.
                if t.mixed_units(i) {
                    on_sheet.push(SheetColumn {
                        designation: Designation::Label,
                        long_name: format!("{header} unit"),
                        units: String::new(),
                        comments: String::new(),
                        data: ColumnData::text((0..t.rows.len()).map(|r| t.unit(r, i).to_string()).collect()),
                    });
                }
            }
        }

        match output {
            OutputTarget::NextToInput => {}
            // The crossings are not one value per input row: on a new sheet they go as they are.
            OutputTarget::NewSheet if matches!(request.tool, Tool::LevelCrossing(_)) => {
                for nc in std::mem::take(&mut beside) {
                    on_sheet.push(SheetColumn {
                        designation: Designation::Y,
                        long_name: nc.long_name,
                        units: nc.units,
                        comments: nc.comments,
                        data: ColumnData::numeric(nc.data),
                    });
                }
            }
            OutputTarget::NewSheet => {
                for nc in std::mem::take(&mut beside) {
                    let inp = inputs.iter().find(|i| i.id == nc.after).expect("every result column has a source");
                    on_sheet.push(SheetColumn {
                        designation: Designation::X,
                        long_name: inp.x_name.clone(),
                        units: inp.x_units.clone(),
                        comments: String::new(),
                        data: ColumnData::numeric(inp.x.clone()),
                    });
                    on_sheet.push(SheetColumn {
                        designation: Designation::Y,
                        long_name: nc.long_name,
                        units: nc.units,
                        comments: nc.comments,
                        data: ColumnData::numeric(nc.data),
                    });
                }
            }
            OutputTarget::Existing(targets) => {
                if beside.is_empty() {
                    return Err(AnalysisError::BadOption(
                        "this tool writes a table of numbers, which always goes to a new sheet".into(),
                    ));
                }
                if targets.len() != beside.len() {
                    return Err(AnalysisError::BadOption(format!(
                        "choose {} existing column(s) for the result, not {}",
                        beside.len(),
                        targets.len()
                    )));
                }
                for t in targets {
                    if sheet.column(*t).is_none() {
                        return Err(AnalysisError::BadOption(
                            "the existing columns for the result must be in the sheet of the input".into(),
                        ));
                    }
                }
            }
        }
        let existing: Option<&Vec<ColumnId>> = if let OutputTarget::Existing(t) = output { Some(t) } else { None };

        // Everything was computed; now change the project.
        let count = request.columns.len();
        let comparison_source = two_way_source.or_else(|| comparison_source(&request.tool, &inputs, comparison_pairs));
        drop(inputs);
        let mut new_columns = Vec::with_capacity(beside.len());
        let mut added_names: Vec<String> = Vec::new();
        for (k, nc) in beside.into_iter().enumerate() {
            let own = own_cells.remove(&k);
            let format = own.as_ref().map(|o| o.1).unwrap_or_default();
            let data = own.map_or_else(|| ColumnData::numeric(nc.data), |o| o.0);
            if let Some(targets) = existing {
                let ws = &mut self.workbook_mut(book_id).expect("workbook exists").sheets[sheet_index];
                let c = ws.column_mut(targets[k]).expect("checked above");
                c.data = data;
                c.long_name = nc.long_name.clone();
                c.units = nc.units;
                c.comments = nc.comments;
                added_names.push(format!("{} \"{}\"", c.short_name, nc.long_name));
                new_columns.push(targets[k]);
                continue;
            }
            let id = self.new_column_id();
            let ws = &mut self.workbook_mut(book_id).expect("workbook exists").sheets[sheet_index];
            if let Some((designation, sampling)) = at_end.get(k).cloned() {
                // T300, T302: at the end of the sheet, with the source's designation.
                let name = ws.next_short_name();
                added_names.push(format!("{name} \"{}\"", nc.long_name));
                let mut column =
                    Column::new(id, name, designation, data).with_labels(&nc.long_name, &nc.units, &nc.comments);
                column.sampling = sampling;
                column.format = format;
                ws.columns.push(column);
                new_columns.push(id);
                continue;
            }
            let source = ws.column_index(nc.after).expect("source column exists");
            // Stay behind the error and label columns that belong to the source column, and behind
            // result columns added for it earlier in this run.
            let mut at = source + 1;
            while at < ws.columns.len()
                && (matches!(
                    ws.columns[at].designation,
                    Designation::YError | Designation::XError | Designation::Label
                ) || new_columns.contains(&ws.columns[at].id))
            {
                at += 1;
            }
            let name = ws.next_short_name();
            added_names.push(format!("{name} \"{}\"", nc.long_name));
            let column =
                Column::new(id, name, Designation::Y, data).with_labels(&nc.long_name, &nc.units, &nc.comments);
            ws.columns.insert(at, column);
            new_columns.push(id);
        }
        // T803: Continuous Wavelet's pseudo-frequency and coefficient matrix are worked out before anything is written.
        let cwt_extra = match (&request.tool, cwt_runs.as_ref()) {
            (Tool::ContinuousWavelet(spec), Some(runs)) if spec.outputs.any() => Some(wavelet::cwt_extras(spec, runs)?),
            _ => None,
        };
        let mut new_sheet = None;
        let mut new_graph = None;
        let mut sheet_name = String::new();
        let mut sheet_column_ids: Vec<ColumnId> = Vec::new();
        if !on_sheet.is_empty() {
            let mut ws = Worksheet::new(free_sheet_name(
                &self.workbook(book_id).expect("workbook exists").sheets,
                request.tool.sheet_prefix(),
            ));
            for sc in on_sheet {
                let id = self.new_column_id();
                // The sheet is new, so the names follow their places; a search per column would cost the square of the
                // columns, and a report can have thousands (T822).
                let name = default_short_name(ws.columns.len());
                ws.columns.push(Column::new(id, name, sc.designation, sc.data).with_labels(
                    &sc.long_name,
                    &sc.units,
                    &sc.comments,
                ));
                new_columns.push(id);
                sheet_column_ids.push(id);
            }
            for (i, format) in sheet_formats {
                ws.columns[i].format = format;
            }
            sheet_name = ws.name.clone();
            ws.comparison_source = comparison_source;
            let b = self.workbook_mut(book_id).expect("workbook exists");
            b.sheets.push(ws);
            new_sheet = Some(b.sheets.len() - 1);
        }
        let mut more_sheet_indices = Vec::new();
        for (prefix, columns) in more_sheets {
            let mut ws =
                Worksheet::new(free_sheet_name(&self.workbook(book_id).expect("workbook exists").sheets, prefix));
            for sc in columns {
                let id = self.new_column_id();
                let name = default_short_name(ws.columns.len());
                ws.columns.push(Column::new(id, name, sc.designation, sc.data).with_labels(
                    &sc.long_name,
                    &sc.units,
                    &sc.comments,
                ));
                new_columns.push(id);
            }
            if sheet_name.is_empty() {
                sheet_name = ws.name.clone();
            } else {
                sheet_name = format!("{sheet_name}, {}", ws.name);
            }
            let b = self.workbook_mut(book_id).expect("workbook exists");
            b.sheets.push(ws);
            // Results beside the input are the main ones (an IIR filter, whose sheets hold the filter).
            if new_sheet.is_none() && added_names.is_empty() {
                new_sheet = Some(b.sheets.len() - 1);
            } else {
                more_sheet_indices.push(b.sheets.len() - 1);
            }
        }
        let mut stft_heat: Vec<WindowId> = Vec::new();
        if !stft_sheets.is_empty() {
            // The book is named after the inputs, as Continuous Wavelet's is. Its sheets are named MSheet1,
            // MSheet2, ... as Origin names them, and each heat map is titled with its own input.
            let names: Vec<String> = stft_sheets.iter().map(|(short, _)| short.clone()).collect();
            let mut sheets: Vec<MatrixSheet> = stft_sheets.into_iter().map(|(_, m)| m).collect();
            for (i, sheet) in sheets.iter_mut().enumerate() {
                sheet.name = format!("MSheet{}", i + 1);
            }
            let label = format!("STFT of {}", names.join(", "));
            let book = self.adopt_matrix_book(&label, sheets);
            let book_name = self.matrix_book(book).map_or(String::new(), |b| b.name.clone());
            notes.push(format!("STFT matrix in book {book_name}"));
            for (sheet, short) in names.iter().enumerate() {
                let id = self
                    .plot_matrix_titled(
                        crate::template::FieldTemplate::HeatMap,
                        book,
                        sheet,
                        &format!("STFT of {short}"),
                    )
                    .map_err(|e| AnalysisError::BadOption(e.to_string()))?;
                stft_heat.push(id);
            }
        }
        let mut cwt_heat = None;
        if let (Tool::ContinuousWavelet(spec), Some(extra)) = (&request.tool, cwt_extra) {
            notes.extend(extra.note);
            let mut labels = extra.uneven_scales.then_some(spec.scales);
            if let Some(values) = extra.pseudo {
                let column = self.add_pseudo_frequency(spec.scales, values)?;
                // T803: the command line and MCP name the column, as the results sheet and the graph are named.
                let short = self.column(column).map_or(String::new(), |c| c.short_name.clone());
                notes.push(format!("Pseudo-Frequency added as column {short} of the scales' sheet"));
                labels = Some(column);
            }
            if let Some(sheets) = extra.matrix {
                let names: Vec<&str> = sheets.iter().map(|s| s.name.as_str()).collect();
                let label = format!("CWT coefficients of {}", names.join(", "));
                let book = self.adopt_matrix_book(&label, sheets);
                let book_name = self.matrix_book(book).map_or(String::new(), |b| b.name.clone());
                notes.push(format!("coefficient matrix in book {book_name}"));
                cwt_heat = Some(self.coefficient_heat_map(book, labels)?);
            }
        }
        if !graph_plots.is_empty() {
            new_graph = Some(self.histogram_graph(&sheet_column_ids, &graph_plots));
        }
        if let Some(plan) = &xy_graph {
            new_graph = Some(self.xy_graph(&sheet_column_ids, plan));
        }
        let mut more_graphs = Vec::new();
        for plan in &more_xy_graphs {
            more_graphs.push(self.xy_graph(&sheet_column_ids, plan));
        }
        let mut made: Vec<WindowId> = summary_graphs.iter().map(|g| self.summary_graph(&sheet_column_ids, g)).collect();
        made.extend(fft_graphs.iter().map(|g| self.fft_graph(&sheet_column_ids, g)).collect::<Vec<_>>());
        made.extend(stft_heat);
        for id in made {
            if new_graph.is_none() {
                new_graph = Some(id);
            } else {
                more_graphs.push(id);
            }
        }
        if new_graph.is_none() {
            new_graph = cwt_heat;
        }
        let columns = if count == 1 { "1 column".to_string() } else { format!("{count} columns") };
        // Name the added columns, so that the result can be found without opening the sheet.
        const SHOWN: usize = 6;
        let mut added = added_names.iter().take(SHOWN).cloned().collect::<Vec<_>>().join(", ");
        if added_names.len() > SHOWN {
            added.push_str(&format!(" and {} more", added_names.len() - SHOWN));
        }
        let sheet_count = more_sheet_indices.len() + usize::from(new_sheet.is_some());
        let sheets_word = if sheet_count < 2 { "sheet" } else { "sheets" };
        let message = match ((sheet_count > 0).then_some(()), added.is_empty()) {
            (Some(_), true) => format!("{}: {columns}, results in {sheets_word} {sheet_name}", request.tool.name()),
            (Some(_), false) => format!(
                "{}: {columns}, results in {sheets_word} {sheet_name} and in new columns {added}",
                request.tool.name()
            ),
            (None, _) if existing.is_some() => {
                format!("{}: {columns}, results in existing columns {added}", request.tool.name())
            }
            (None, _) => format!("{}: {columns}, results in new columns {added}", request.tool.name()),
        };
        let message = match new_graph.and_then(|g| self.graph(g)) {
            Some(g) => {
                let names: Vec<String> = std::iter::once(g.name.clone())
                    .chain(more_graphs.iter().filter_map(|id| self.graph(*id).map(|g| g.name.clone())))
                    .collect();
                format!("{message}; graph{} {}", if names.len() == 1 { "" } else { "s" }, names.join(", "))
            }
            None => message,
        };
        Ok(Report {
            book: book_id,
            sheet: sheet_index,
            new_columns,
            new_sheet,
            more_sheets: more_sheet_indices,
            new_graph,
            more_graphs,
            table,
            message,
            notes,
        })
    }

    /// Sorts all rows of a sheet by the values of one column. Rows keep
    /// together across all columns; rows with a missing key go last; rows
    /// with equal keys keep their order. Text keys sort by character order,
    /// ignoring case.
    pub fn sort_sheet(
        &mut self,
        book: WindowId,
        sheet: usize,
        key: ColumnId,
        descending: bool,
    ) -> Result<(), AnalysisError> {
        self.sort_range(book, sheet, key, &[], descending)
    }

    /// Sorts the rows of the given columns of a sheet (all columns when `columns` is empty) by
    /// the values of `key`, as [`Project::sort_sheet`] does; columns that are not listed keep
    /// their rows (Worksheet > Sort Range on whole columns). `key` must be one of the columns
    /// when `columns` is not empty.
    pub fn sort_range(
        &mut self,
        book: WindowId,
        sheet: usize,
        key: ColumnId,
        columns: &[ColumnId],
        descending: bool,
    ) -> Result<(), AnalysisError> {
        self.sort_range_in_rows(book, sheet, key, columns, descending, 0..usize::MAX)
    }

    /// Sorts only the selected rows, keeping all other rows and unlisted columns in place.
    pub fn sort_range_in_rows(
        &mut self,
        book: WindowId,
        sheet: usize,
        key: ColumnId,
        columns: &[ColumnId],
        descending: bool,
        rows: std::ops::Range<usize>,
    ) -> Result<(), AnalysisError> {
        let ws = self.workbook(book).and_then(|b| b.sheets.get(sheet)).ok_or(AnalysisError::NoSuchSheet)?;
        let key_col = ws.column(key).ok_or(AnalysisError::NoSuchColumn(key))?;
        for c in columns {
            ws.column(*c).ok_or(AnalysisError::NoSuchColumn(*c))?;
        }
        let moving = self.columns_that_move(ws, columns, &[key])?;
        let n = ws.row_count();
        let order = sort_order_in_rows(&key_col.data, n, descending, rows);
        let ws = &mut self.workbook_mut(book).expect("checked above").sheets[sheet];
        for c in ws.columns.iter_mut().filter(|c| moving.contains(&c.id)) {
            c.reorder_rows(&order, n);
        }
        ws.notes_reorder_rows(&|c| moving.contains(&c), &order, n);
        ws.formats_reorder_rows(&|c| moving.contains(&c), &order, n);
        // The rows moved, so a filter is applied again to the new order.
        let _ = self.reapply_row_filter(book, sheet);
        Ok(())
    }

    /// Sorts each of the given columns on its own by its values (Worksheet > Sort Columns);
    /// the other columns and the rows of the other columns do not move.
    pub fn sort_columns(
        &mut self,
        book: WindowId,
        sheet: usize,
        columns: &[ColumnId],
        descending: bool,
    ) -> Result<(), AnalysisError> {
        self.sort_columns_in_rows(book, sheet, columns, descending, 0..usize::MAX)
    }

    /// Sorts each listed column independently, restricted to the selected rows.
    pub fn sort_columns_in_rows(
        &mut self,
        book: WindowId,
        sheet: usize,
        columns: &[ColumnId],
        descending: bool,
        rows: std::ops::Range<usize>,
    ) -> Result<(), AnalysisError> {
        let ws = self.workbook(book).and_then(|b| b.sheets.get(sheet)).ok_or(AnalysisError::NoSuchSheet)?;
        for c in columns {
            ws.column(*c).ok_or(AnalysisError::NoSuchColumn(*c))?;
        }
        if columns.is_empty() {
            return Ok(());
        }
        // A calculated column follows the ones it reads, each of which has an order of its own here.
        let mut moving = self.columns_that_move(ws, columns, columns)?;
        moving.retain(|c| !ws.column(*c).is_some_and(|c| c.is_locked()) || self.formula_sources(*c).is_empty());
        let n = ws.row_count();
        let ws = &mut self.workbook_mut(book).expect("checked above").sheets[sheet];
        let mut orders = Vec::new();
        for c in &mut ws.columns {
            if moving.contains(&c.id) {
                let order = sort_order_in_rows(&c.data, n, descending, rows.clone());
                c.reorder_rows(&order, n);
                orders.push((c.id, order));
            }
        }
        for (id, order) in &orders {
            ws.notes_reorder_rows(&|c| c == *id, order, n);
        }
        ws.formats_reorder_columns(&orders, n);
        // The rows moved, so a filter is applied again to the new order.
        let _ = self.reapply_row_filter(book, sheet);
        Ok(())
    }

    /// Keeps only the rows of a sheet for which a condition holds, for
    /// example `col(B) > 0.5 && col(A) < 10`. The condition is written in
    /// the column-formula language; a row is kept when the value is neither
    /// zero nor missing.
    ///
    /// With `to_new_sheet` the sheet stays as it is and the kept rows are
    /// copied to a new sheet of the same workbook (whose index is returned);
    /// otherwise the other rows are removed from the sheet itself.
    /// Returns the number of rows kept and the index of the sheet that holds them.
    pub fn filter_sheet(
        &mut self,
        book: WindowId,
        sheet: usize,
        condition: &str,
        to_new_sheet: bool,
    ) -> Result<(usize, usize), AnalysisError> {
        let expr = Expr::parse(condition).map_err(|e| AnalysisError::Condition(e.to_string()))?;
        let ws = self.workbook(book).and_then(|b| b.sheets.get(sheet)).ok_or(AnalysisError::NoSuchSheet)?;
        let moving = if to_new_sheet { Default::default() } else { self.columns_that_move(ws, &[], &[])? };
        let n = ws.row_count();
        let values =
            crate::formula::eval_on_sheet(&expr, ws, n).map_err(|e| AnalysisError::Condition(e.to_string()))?;
        let keep: Vec<usize> = (0..n).filter(|i| values[*i] != 0.0 && !values[*i].is_nan()).collect();
        let kept = keep.len();
        if kept == 0 && n > 0 && !to_new_sheet {
            // Filtering in place would empty the whole sheet; that is almost always a mistyped condition.
            return Err(AnalysisError::Condition(format!(
                "no row matches '{condition}', so filtering in place would delete all {n} rows; nothing was changed"
            )));
        }
        if to_new_sheet {
            let mut copy =
                Worksheet::new(free_sheet_name(&self.workbook(book).expect("checked above").sheets, "Filter"));
            let source = self.workbook(book).expect("checked above").sheets[sheet].columns.clone();
            for mut c in source {
                c.id = self.new_column_id();
                c.reorder_rows(&keep, n);
                c.formula = None;
                c.before_formula = None;
                c.recalc = crate::column::RecalcMode::None;
                c.formula_state = crate::column::FormulaState::Current;
                c.formula_rows = None;
                copy.columns.push(c);
            }
            // The new sheet is the user's: Re-Import does not fill it (T98).
            copy.forget_import();
            let b = self.workbook_mut(book).expect("checked above");
            b.sheets.push(copy);
            Ok((kept, b.sheets.len() - 1))
        } else {
            let ws = &mut self.workbook_mut(book).expect("checked above").sheets[sheet];
            for c in ws.columns.iter_mut().filter(|c| moving.contains(&c.id)) {
                c.reorder_rows(&keep, n);
            }
            ws.notes_reorder_rows(&|c| moving.contains(&c), &keep, n);
            ws.formats_reorder_rows(&|c| moving.contains(&c), &keep, n);
            Ok((kept, sheet))
        }
    }
}

/// How two rows compare by one key column: a missing value counts as smaller than every value, as
/// in Origin (measured with `wsort`), so it comes first in an ascending sort and last in a
/// descending one; text compares without regard to case and the empty text is the smallest.
pub(crate) fn row_comparator(
    key: &ColumnData,
    n: usize,
    descending: bool,
) -> Box<dyn Fn(usize, usize) -> Ordering + '_> {
    let direct = move |o: Ordering| if descending { o.reverse() } else { o };
    match key {
        ColumnData::Numeric(v) | ColumnData::Mixed { numbers: v, .. } => {
            let value = move |i: usize| v.get(i).copied().unwrap_or(f64::NAN);
            Box::new(move |a, b| {
                let (x, y) = (value(a), value(b));
                direct(match (x.is_nan(), y.is_nan()) {
                    (true, true) => Ordering::Equal,
                    (true, false) => Ordering::Less,
                    (false, true) => Ordering::Greater,
                    (false, false) => x.partial_cmp(&y).expect("neither is NaN"),
                })
            })
        }
        ColumnData::Text(v) => {
            let keys: Vec<String> = (0..n).map(|i| v.get(i).map(|s| s.to_lowercase()).unwrap_or_default()).collect();
            Box::new(move |a, b| direct(keys[a].cmp(&keys[b])))
        }
    }
}

/// Equal keys keep their order; entries outside the selected interval keep their positions.
fn sort_order_in_rows(key: &ColumnData, n: usize, descending: bool, rows: std::ops::Range<usize>) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    let cmp = row_comparator(key, n, descending);
    let end = rows.end.min(n);
    let start = rows.start.min(end);
    order[start..end].sort_by(|a, b| cmp(*a, *b));
    order
}

/// The rows `order` of a column, in that order. A column shorter than the
/// sheet (`rows` long) counts as padded with missing values; missing values
/// at the end of the result are dropped again so that short columns stay short.
pub(crate) fn take_rows(data: &ColumnData, order: &[usize], rows: usize) -> ColumnData {
    debug_assert!(order.iter().all(|i| *i < rows));
    match data {
        ColumnData::Numeric(v) => {
            let mut out: Vec<f64> = order.iter().map(|i| v.get(*i).copied().unwrap_or(f64::NAN)).collect();
            if v.len() < rows {
                while out.last().is_some_and(|x| x.is_nan()) {
                    out.pop();
                }
            }
            ColumnData::numeric(out)
        }
        ColumnData::Text(v) => {
            let mut out: Vec<String> = order.iter().map(|i| v.get(*i).cloned().unwrap_or_default()).collect();
            if v.len() < rows {
                while out.last().is_some_and(String::is_empty) {
                    out.pop();
                }
            }
            ColumnData::text(out)
        }
        ColumnData::Mixed { numbers, texts } => {
            let mut out: Vec<f64> = order.iter().map(|i| numbers.get(*i).copied().unwrap_or(f64::NAN)).collect();
            let moved: std::collections::BTreeMap<usize, String> =
                order.iter().enumerate().filter_map(|(k, i)| texts.get(i).map(|t| (k, t.clone()))).collect();
            if numbers.len() < rows {
                while out.last().is_some_and(|x| x.is_nan()) && !moved.contains_key(&(out.len() - 1)) {
                    out.pop();
                }
            }
            ColumnData::mixed_with_blanks(out, moved)
        }
    }
}

/// The first graph of a tool's report and the others (the means plots of the ANOVAs, T840).
fn split_graphs(graphs: Vec<dist::XyGraph>) -> (Option<dist::XyGraph>, Vec<dist::XyGraph>) {
    let mut graphs = graphs.into_iter();
    (graphs.next(), graphs.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sheet with X = 0, 1, .., 10 (s) and two Y columns in A: y = 2 and y = x.
    fn sample() -> (Project, WindowId, ColumnId, ColumnId) {
        let mut p = Project::new();
        let book = p.add_workbook("demo");
        let x: Vec<f64> = (0..=10).map(f64::from).collect();
        let xc = p.add_column(book, 0, Designation::X, ColumnData::numeric(x.clone())).unwrap();
        let flat = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![2.0; 11])).unwrap();
        let ramp = p.add_column(book, 0, Designation::Y, ColumnData::numeric(x)).unwrap();
        p.column_mut(xc).unwrap().units = "s".into();
        p.column_mut(xc).unwrap().long_name = "Time".into();
        for (c, comment) in [(flat, "Scan 1"), (ramp, "Scan 2")] {
            let col = p.column_mut(c).unwrap();
            col.units = "A".into();
            col.long_name = "Current".into();
            col.comments = comment.into();
        }
        (p, book, flat, ramp)
    }

    fn request(columns: &[ColumnId], tool: Tool) -> Request {
        Request { columns: columns.to_vec(), rows: RowRange::All, tool }
    }

    /// A CH Instruments import has the current in A and in mA side by side. Integrating both must
    /// label each row with its own unit, not with the first column's (a factor of 1000).
    #[test]
    fn result_tables_keep_each_rows_unit() {
        let (mut p, book, flat, ramp) = sample();
        p.column_mut(ramp).unwrap().units = "mA".into();
        let r = p.analyze(&request(&[flat, ramp], Tool::Integrate(IntegrateSpec::default()))).unwrap();
        let t = r.table.as_ref().unwrap();
        assert_eq!((t.unit(0, 0), t.unit(1, 0)), ("C", "mC"));
        assert!(t.mixed_units(0));
        assert_eq!(t.units[0], "", "no single unit for the Area column");
        assert_eq!(t.units[1], "s", "both rows share the X unit");
        // The result sheet carries the units of the rows in a text column beside the numbers.
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        let names: Vec<&str> = rs.columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(&names[..4], ["Data", "Area", "Area unit", "X start"]);
        assert_eq!(rs.columns[2].text().unwrap(), ["C", "mC"]);
        // Statistics too.
        let s = p.analyze(&request(&[flat, ramp], Tool::Statistics(StatisticsSpec::default()))).unwrap();
        let t = s.table.unwrap();
        assert_eq!((t.unit(0, 2), t.unit(1, 2)), ("A", "mA"));
        assert_eq!(t.units[0], "", "N has no unit");
        assert!(!t.mixed_units(0));
    }

    #[test]
    fn options_that_would_give_an_empty_or_infinite_column_are_refused() {
        let (mut p, _, flat, _) = sample();
        let smooth_diff = |poly, npts, order| Tool::Differentiate(DiffOptions { order, smooth: true, poly, npts });
        for (tool, why) in [
            (smooth_diff(2, 1, 1), "window of 1 point"),
            (smooth_diff(5, 3, 1), "polynomial order not below the window"),
            (smooth_diff(2, 20, 3), "derivative order above the polynomial order"),
            (Tool::Normalize(NormalizeMethod::Divide(0.0)), "divide by zero"),
            (Tool::Normalize(NormalizeMethod::Divide(f64::INFINITY)), "divide by infinity"),
        ] {
            let before = p.clone();
            let err = p.analyze(&request(&[flat], tool)).unwrap_err();
            assert!(matches!(err, AnalysisError::BadOption(_)), "{why}: {err}");
            assert_eq!(p, before, "{why}: nothing may change");
        }
        // A usable smoothing derivative still works and names the column it added.
        let r = p.analyze(&request(&[flat], smooth_diff(2, 5, 1))).unwrap();
        assert!(r.message.contains("\"Derivative of Current\""), "{}", r.message);
    }

    #[test]
    fn filtering_in_place_never_empties_the_sheet() {
        let (mut p, book, _, _) = sample();
        let before = p.clone();
        let err = p.filter_sheet(book, 0, "col(A) > 100", false).unwrap_err();
        assert!(err.to_string().contains("nothing was changed"), "{err}");
        assert_eq!(p, before);
        // Into a new sheet an empty result is fine: the source is untouched.
        let (kept, _) = p.filter_sheet(book, 0, "col(A) > 100", true).unwrap();
        assert_eq!(kept, 0);
    }

    #[test]
    fn a_sampling_interval_is_the_x_of_its_column_even_beside_an_x_column() {
        // T304: y = x on 0..10 is analysed at its interval (0, 0.5, ..., 5) rather than at A = 0..10,
        // as Origin treats a column with an interval as belonging to no X column (T303).
        let (mut p, _, _, ramp) = sample();
        p.column_mut(ramp).unwrap().sampling = Some(crate::sampling::SamplingInterval {
            x0: 0.0,
            inc: 0.5,
            long_name: String::new(),
            units: String::new(),
        });
        let r = p.analyze(&request(&[ramp], Tool::Integrate(IntegrateSpec::default()))).unwrap();
        assert_eq!(r.table.as_ref().unwrap().rows[0].1[0], 25.0, "half of the area over 0..10");
    }

    #[test]
    fn integrate_gives_a_table_a_result_sheet_and_running_integrals_next_to_the_sources() {
        let (mut p, book, flat, ramp) = sample();
        let r = p.analyze(&request(&[flat, ramp], Tool::Integrate(IntegrateSpec::default()))).unwrap();
        let t = r.table.as_ref().unwrap();
        assert_eq!(t.rows[0].0, "B: Current, Scan 1");
        assert_eq!(t.rows[0].1[0], 20.0, "area of y = 2 over 0..10");
        assert_eq!(t.rows[1].1[0], 50.0, "area of y = x over 0..10");
        assert_eq!(t.units[0], "C", "current times time is charge");
        // Sheet order is now A(X), B, its integral, C, its integral.
        let ws = &p.workbook(book).unwrap().sheets[0];
        let names: Vec<&str> = ws.columns.iter().map(|c| c.short_name.as_str()).collect();
        assert_eq!(names, ["A", "B", "D", "C", "E"]);
        assert_eq!(ws.columns[2].id, r.new_columns[0]);
        assert_eq!(ws.columns[2].numeric().unwrap()[10], 20.0);
        assert_eq!(ws.columns[4].numeric().unwrap()[10], 50.0);
        assert_eq!((ws.columns[2].long_name.as_str(), ws.columns[2].units.as_str()), ("Integral of Current", "C"));
        // The result sheet repeats the table.
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(rs.name, "Integrate1");
        assert_eq!(rs.columns[0].text().unwrap(), ["B: Current, Scan 1", "C: Current, Scan 2"]);
        assert_eq!(rs.columns[1].numeric().unwrap(), [20.0, 50.0]);
        assert_eq!(rs.columns[1].long_name, "Area");
        assert!(r.message.contains("Integrate1"));
        // A second run gets the next free sheet name.
        let r2 = p
            .analyze(&request(&[flat], Tool::Integrate(IntegrateSpec { cumulative: false, ..Default::default() })))
            .unwrap();
        assert_eq!(p.workbook(book).unwrap().sheets[r2.new_sheet.unwrap()].name, "Integrate2");
        assert_eq!(r2.new_columns.len(), 7, "only the columns of the result sheet");
    }

    #[test]
    fn a_row_range_limits_the_calculation_and_leaves_other_rows_missing() {
        let (mut p, _, _, ramp) = sample();
        let spec = IntegrateSpec { end_point_baseline: false, ..Default::default() };
        let r = p
            .analyze(&Request { columns: vec![ramp], rows: RowRange::Rows(3, 5), tool: Tool::Integrate(spec) })
            .unwrap();
        // Rows 3 to 5 are x = 2, 3, 4: the area under y = x is 6.
        assert_eq!(r.table.unwrap().rows[0].1[..3], [6.0, 2.0, 4.0]);
        let run = p.numeric(r.new_columns[0]).unwrap();
        assert!(run[1].is_nan() && run[5].is_nan());
        assert_eq!(run[2..5], [0.0, 2.5, 6.0]);
        assert!(p.column(r.new_columns[0]).unwrap().comments.contains("rows 3 to 5"));
        // The same rows chosen by their X values.
        let by_x = Request { columns: vec![ramp], rows: RowRange::XBetween(4.0, 2.0), tool: Tool::Integrate(spec) };
        assert_eq!(p.analyze(&by_x).unwrap().table.unwrap().rows[0].1[0], 6.0);
        // With the end-point baseline the area between a straight line and itself is zero.
        let spec = IntegrateSpec { end_point_baseline: true, ..spec };
        let r = p
            .analyze(&Request { columns: vec![ramp], rows: RowRange::Rows(3, 5), tool: Tool::Integrate(spec) })
            .unwrap();
        assert_eq!(r.table.unwrap().rows[0].1[0], 0.0);
    }

    #[test]
    fn x_range_takes_the_first_pass_of_a_cyclic_sweep() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let x = vec![0.0, 1.0, 2.0, 3.0, 2.0, 1.0, 0.0];
        p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0; 7])).unwrap();
        let r = p
            .analyze(&Request {
                columns: vec![y],
                rows: RowRange::XBetween(1.0, 2.0),
                tool: Tool::Normalize(NormalizeMethod::Max),
            })
            .unwrap();
        let v = p.numeric(r.new_columns[0]).unwrap();
        assert_eq!(v[1..3], [1.0, 1.0]);
        assert!(v[0].is_nan() && v[3].is_nan() && v[4].is_nan());
    }

    #[test]
    fn per_row_tools_add_a_column_with_a_fitting_name_and_unit() {
        let (mut p, book, _, ramp) = sample();
        let d = p.analyze(&request(&[ramp], Tool::Differentiate(DiffOptions::default()))).unwrap();
        let c = p.column(d.new_columns[0]).unwrap();
        assert_eq!((c.long_name.as_str(), c.units.as_str()), ("Derivative of Current", "A/s"));
        assert!(c.numeric().unwrap().iter().all(|v| (v - 1.0).abs() < 1e-12));
        let s = p.analyze(&request(&[ramp], Tool::Smooth(SmoothOptions::default()))).unwrap();
        assert_eq!(p.column(s.new_columns[0]).unwrap().long_name, "Smoothed Current");
        let n = p.analyze(&request(&[ramp], Tool::Normalize(NormalizeMethod::Max))).unwrap();
        assert_eq!(p.numeric(n.new_columns[0]).unwrap()[10], 1.0);
        assert_eq!(p.column(n.new_columns[0]).unwrap().units, "");
        let b = p.analyze(&request(&[ramp], Tool::SubtractBaseline(BaselineSpec::EndPoints))).unwrap();
        assert!(p.numeric(b.new_columns[0]).unwrap().iter().all(|v| v.abs() < 1e-12));
        let m = p.analyze(&request(&[ramp], Tool::SubtractBaseline(BaselineSpec::Constant(1.0)))).unwrap();
        assert_eq!(p.numeric(m.new_columns[0]).unwrap()[0], -1.0);
        // Every result column sits between its source and the next original column, so it shares the X column.
        let ws = &p.workbook(book).unwrap().sheets[0];
        let source = ws.column_index(ramp).unwrap();
        assert_eq!(ws.columns.len(), source + 6);
        assert!(d.new_sheet.is_none());
    }

    #[test]
    fn interpolation_onto_the_values_of_a_column() {
        let (mut p, book, _, ramp) = sample();
        let at = p.add_column(book, 0, Designation::Disregard, ColumnData::numeric(vec![0.5, 2.25, 12.0])).unwrap();
        let spec = InterpSpec { at: Some(at), ..Default::default() };
        let r = p.analyze(&request(&[ramp], Tool::Interpolate(spec))).unwrap();
        // T302: as Origin's interp1, only the Y column, at the end, without a sampling interval.
        let c = p.column(r.new_columns[0]).unwrap();
        assert_eq!(c.numeric().unwrap(), [0.5, 2.25, 12.0], "y = x, extrapolated past 10");
        assert!(c.sampling.is_none());
        assert_eq!(c.long_name, "Interpolated Y1");
        let _ = book;
        let missing = InterpSpec { at: Some(ColumnId(9999)), ..Default::default() };
        assert!(p.analyze(&request(&[ramp], Tool::Interpolate(missing))).is_err());
        // Outside the data (X 0..10): missing, or the end value repeated.
        for (extrapolation, want) in [(Extrapolation::Missing, f64::NAN), (Extrapolation::Repeat, 10.0)] {
            let spec = InterpSpec { at: Some(at), extrapolation, ..Default::default() };
            let r = p.analyze(&request(&[ramp], Tool::Interpolate(spec))).unwrap();
            let y = p.column(r.new_columns[0]).unwrap().numeric().unwrap().to_vec();
            assert_eq!(&y[..2], [0.5, 2.25], "{extrapolation:?}: inside the data as before");
            assert!(y[2] == want || (want.is_nan() && y[2].is_nan()), "{extrapolation:?}: {}", y[2]);
        }
    }

    #[test]
    fn the_fft_filter_and_the_b_spline_are_accepted_and_bad_factors_are_refused() {
        let (mut p, book, _, ramp) = sample();
        let fft = SmoothOptions { method: SmoothMethod::FftFilter, npts: 3, ..SmoothOptions::default() };
        let r = p.analyze(&request(&[ramp], Tool::Smooth(fft))).unwrap();
        let col = p.column(r.new_columns[0]).unwrap();
        assert!(col.comments.contains("FFT filter"), "{}", col.comments);
        assert!(p.numeric(r.new_columns[0]).unwrap().iter().all(|v| v.is_finite()));
        let spec = InterpSpec { method: InterpMethod::BSpline, npts: 21, ..Default::default() };
        let r = p.analyze(&request(&[ramp], Tool::Interpolate(spec))).unwrap();
        assert_eq!(r.new_columns.len(), 1);
        assert_eq!(p.column(r.new_columns[0]).unwrap().comments, "B-Spline interp of C");
        // a positive smoothing factor is accepted; a negative one is refused
        let smoothing = InterpSpec { smoothing: 0.5, ..spec };
        let r = p.analyze(&request(&[ramp], Tool::Interpolate(smoothing))).unwrap();
        assert_eq!(p.column(r.new_columns[0]).unwrap().long_name, "Interpolated Y2", "numbering goes on");
        assert!(p.numeric(r.new_columns[0]).unwrap().iter().all(|v| v.is_finite()));
        let _ = book;
        let negative = InterpSpec { smoothing: -0.5, ..spec };
        let err = p.analyze(&request(&[ramp], Tool::Interpolate(negative))).unwrap_err();
        assert!(err.to_string().contains("smoothing factor"), "{err}");
    }

    #[test]
    fn interpolate_peaks_and_statistics_write_a_new_sheet() {
        let (mut p, book, flat, ramp) = sample();
        // T302: Interpolate writes a Y column at the end of the input's sheet, its even X grid kept as
        // the column's sampling interval, as Origin 2016's interp1xy does.
        let spec = InterpSpec { npts: 21, ..Default::default() };
        let r = p.analyze(&request(&[ramp], Tool::Interpolate(spec))).unwrap();
        assert!(r.new_sheet.is_none());
        let c = p.column(r.new_columns[0]).unwrap();
        assert_eq!(
            (c.long_name.as_str(), c.comments.as_str(), c.units.as_str()),
            ("Interpolated Y1", "Linear interp of C", "A")
        );
        assert_eq!(c.numeric().unwrap()[1], 0.5);
        let s = c.sampling.as_ref().unwrap();
        assert_eq!((s.x0, s.inc), (0.0, 0.5));
        let ws = &p.workbook(book).unwrap().sheets[0];
        assert_eq!(ws.columns.last().unwrap().id, r.new_columns[0], "at the end of the sheet");

        // A triangle has one peak, at x = 3.
        let tri = p
            .add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0., 1., 2., 3., 2., 1., 0., 0., 0., 0., 0.]))
            .unwrap();
        let r = p.analyze(&request(&[tri], Tool::FindPeaks(PeakOptions::default()))).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(ws.name, "Peaks1");
        assert_eq!(ws.columns[0].numeric().unwrap(), [3.0]);
        assert_eq!(ws.columns[1].numeric().unwrap(), [3.0]);
        assert_eq!(ws.columns[2].numeric().unwrap(), [4.0], "the worksheet row of the peak");
        assert_eq!(r.table.unwrap().rows[0].1, [1.0]);

        let r = p.analyze(&request(&[flat, ramp], Tool::Statistics(StatisticsSpec::default()))).unwrap();
        let t = r.table.unwrap();
        assert_eq!(t.headers[2], "Mean");
        assert_eq!((t.rows[0].1[0], t.rows[0].1[2], t.rows[1].1[2], t.rows[1].1[10]), (11.0, 2.0, 5.0, 10.0));
        assert_eq!(p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()].name, "Statistics1");
    }

    #[test]
    fn statistics_on_columns_can_add_the_other_quantities_and_confidence_limits() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let data = vec![2.0, 3.5, 1.0, 6.0, 4.5, 3.0, f64::NAN, 8.0];
        let col = p.add_column(book, 0, Designation::Y, ColumnData::numeric(data.clone())).unwrap();
        // Default: the original eleven columns.
        let d = p.analyze(&request(&[col], Tool::Statistics(StatisticsSpec::default()))).unwrap();
        assert_eq!(d.table.unwrap().headers.len(), 11);
        let r = p.analyze(&request(&[col], Tool::Statistics(StatisticsSpec::all()))).unwrap();
        let t = r.table.unwrap();
        assert_eq!(t.headers.len(), 11 + 5 + 2);
        let at = |name: &str| t.headers.iter().position(|h| h == name).unwrap_or_else(|| panic!("{name}"));
        let row = &t.rows[0].1;
        let s = calc::stats(&data);
        assert_eq!(row[at("Variance")], s.variance);
        assert_eq!(row[at("IQR")], s.q3 - s.q1);
        assert_eq!((row[at("Skewness")], row[at("Kurtosis")], row[at("CV")]), (s.skewness, s.kurtosis, s.cv));
        // The limits are the interval of the one-sample t-test.
        let tt = calc::ttest_one(&data, 0.0, calc::Tail::Two, 0.05).unwrap();
        assert!((row[at("Lower 95% CL of Mean")] - tt.lcl).abs() < 1e-12);
        assert!((row[at("Upper 95% CL of Mean")] - tt.ucl).abs() < 1e-12);
        let spec = StatisticsSpec { confidence_limits: true, level: 0.9, ..StatisticsSpec::default() };
        let r = p.analyze(&request(&[col], Tool::Statistics(spec))).unwrap();
        assert!(r.table.unwrap().headers.iter().any(|h| h == "Lower 90% CL of Mean"));
        let bad = StatisticsSpec { confidence_limits: true, level: 1.5, ..StatisticsSpec::default() };
        let percentiles = StatisticsSpec { percentiles: vec![-1.0], ..StatisticsSpec::default() };
        assert!(p.analyze(&request(&[col], Tool::Statistics(percentiles))).is_err());
        // T244: percentiles by Origin's quartile rule, after the other quantities.
        let spec = StatisticsSpec { percentiles: vec![25.0, 50.0, 5.0, 97.5], ..StatisticsSpec::default() };
        let t = p.analyze(&request(&[col], Tool::Statistics(spec))).unwrap().table.unwrap();
        let at = |name: &str| t.headers.iter().position(|h| h == name).unwrap_or_else(|| panic!("{name}"));
        let row = &t.rows[0].1;
        assert_eq!(&t.headers[11..], ["P25", "P50", "P5", "P97.5"]);
        assert_eq!((row[at("P25")], row[at("P50")]), (row[at("Q1")], row[at("Median")]));
        let mut sorted: Vec<f64> = data.iter().copied().filter(|v| v.is_finite()).collect();
        sorted.sort_by(f64::total_cmp);
        assert_eq!(row[at("P5")], calc::percentile_origin(&sorted, 5.0));
        assert_eq!(row[at("P97.5")], calc::percentile_origin(&sorted, 97.5));
        assert!(p.analyze(&request(&[col], Tool::Statistics(bad))).is_err());
    }

    #[test]
    fn masked_cells_are_left_out_of_the_statistics() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let col = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 100.0])).unwrap();
        let mean = |p: &mut Project| {
            let r = p.analyze(&request(&[col], Tool::Statistics(StatisticsSpec::default()))).unwrap();
            let t = r.table.unwrap();
            let at = t.headers.iter().position(|h| h == "Mean").unwrap();
            (t.rows[0].1[at], t.headers.iter().position(|h| h == "N").map(|i| t.rows[0].1[i]))
        };
        assert_eq!(mean(&mut p).0, 26.5);
        p.column_mut(col).unwrap().mask.insert(3);
        let (m, n) = mean(&mut p);
        assert_eq!(m, 2.0);
        assert!(n.is_none_or(|n| n == 3.0));
    }

    #[test]
    fn masked_rows_and_empty_rows_give_origins_statistics() {
        // T264, measured in Origin 2016 on 2026-11-20 (re-workspace/scratch/origin-diff/
        // worksheet-formulas/mask.out.txt and rowedge*.out.txt).
        // stats of A = 1, 4, ..., 36 with row 3 masked: n 5, sum 82.
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::Y, ColumnData::numeric((1..=6).map(|i| f64::from(i * i)).collect()));
        let a = a.unwrap();
        p.column_mut(a).unwrap().mask.insert(2);
        let spec = StatisticsSpec { n: true, sum: true, ..StatisticsSpec::default() };
        let t = p.analyze(&request(&[a], Tool::Statistics(spec))).unwrap().table.unwrap();
        let at = |name: &str| t.rows[0].1[t.headers.iter().position(|h| h == name).unwrap()];
        assert_eq!((at("N"), at("Sum")), (5.0, 82.0));
        // rowstats over A, B, C with rows (5, 5, 5), (-, 2, 3), (-, -, -), (7, -, -).
        let mut p = Project::new();
        let book = p.add_workbook("");
        let n = f64::NAN;
        let cols: Vec<ColumnId> = [vec![5.0, n, n, 7.0], vec![5.0, 2.0, n, n], vec![5.0, 3.0, n, n]]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect();
        let spec = RowStatsSpec { sem: true, min: true, max: true, n: true, sum: true, ..Default::default() };
        p.analyze(&request(&cols, Tool::RowStatistics(spec))).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[0];
        let col = |name: &str| ws.columns.iter().find(|c| c.long_name == name).unwrap().numeric().unwrap().to_vec();
        let blank = f64::NAN;
        let want: [(&str, [f64; 4]); 7] = [
            ("Mean", [5.0, 2.5, blank, 7.0]),
            ("Standard Deviation", [0.0, std::f64::consts::FRAC_1_SQRT_2, blank, blank]),
            ("SE of Mean", [0.0, 0.5, blank, blank]),
            ("Minimum", [5.0, 2.0, blank, 7.0]),
            ("Maximum", [5.0, 3.0, blank, 7.0]),
            ("Number of Points", [3.0, 2.0, blank, 1.0]),
            ("Sum", [15.0, 5.0, blank, 7.0]),
        ];
        for (name, rows) in want {
            let got = col(name);
            for (r, w) in rows.iter().enumerate() {
                let ok = if w.is_nan() { got.get(r).is_none_or(|g| g.is_nan()) } else { (got[r] - w).abs() < 1e-12 };
                assert!(ok, "{name} row {}: {:?}, Origin {w}", r + 1, got.get(r));
            }
        }
    }

    #[test]
    fn row_quartiles_follow_origins_rowquantiles() {
        // T627, measured in Origin 2016 on 2026-12-02 (re-workspace/scratch/t627/r1): rowquantiles of rows with 6, 6,
        // 5, 5, 2 and 1 numbers (missing cells skipped) gives Q1 2 2 2 3 3 1, median 4 3.5 6 4 5.5 1, Q3 7 5 7 6 8 1.
        let mut p = Project::new();
        let book = p.add_workbook("");
        let n = f64::NAN;
        let data = [
            vec![5.0, 1.0, 7.0, 2.0, 3.0, 1.0],
            vec![3.0, 2.0, n, 9.0, n, n],
            vec![9.0, 3.0, 1.0, 4.0, 8.0, n],
            vec![1.0, 4.0, 6.0, n, n, n],
            vec![7.0, 5.0, 2.0, 6.0, n, n],
            vec![2.0, 6.0, 8.0, 3.0, n, n],
        ];
        let cols: Vec<ColumnId> =
            data.into_iter().map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap()).collect();
        let spec = RowStatsSpec { mean: false, sd: false, q1: true, median: true, q3: true, ..Default::default() };
        p.analyze(&request(&cols, Tool::RowStatistics(spec))).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[0];
        let col = |name: &str| ws.columns.iter().find(|c| c.long_name == name).unwrap().numeric().unwrap().to_vec();
        assert_eq!(col("Q1"), [2.0, 2.0, 2.0, 3.0, 3.0, 1.0]);
        assert_eq!(col("Median"), [4.0, 3.5, 6.0, 4.0, 5.5, 1.0]);
        assert_eq!(col("Q3"), [7.0, 5.0, 7.0, 6.0, 8.0, 1.0]);
        let names: Vec<&str> = ws.columns.iter().skip(6).map(|c| c.long_name.as_str()).collect();
        assert_eq!(names, ["Q1", "Median", "Q3"], "in rowquantiles' order");
    }

    #[test]
    fn statistics_on_rows_add_columns_behind_the_last_chosen_column() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, f64::NAN, f64::NAN])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![3.0, 6.0, 5.0, f64::NAN])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![9.0; 4])).unwrap();
        let spec = RowStatsSpec { sem: true, n: true, sum: true, min: true, max: true, ..Default::default() };
        let r = p.analyze(&request(&[a, b], Tool::RowStatistics(spec))).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[0];
        let names: Vec<&str> = ws.columns.iter().map(|c| c.long_name.as_str()).collect();
        // The new columns sit between the chosen columns and the untouched one.
        assert_eq!(names[..3], ["", "", "Mean"], "{names:?}");
        assert_eq!(names[ws.columns.len() - 1], "", "{names:?}");
        assert_eq!(ws.columns.len(), 3 + 7);
        assert_eq!(r.new_columns.len(), 7);
        let col = |name: &str| ws.columns.iter().find(|c| c.long_name == name).unwrap().numeric().unwrap().to_vec();
        assert_eq!(col("Mean")[..3], [2.0, 4.0, 5.0]);
        assert!(col("Mean")[3].is_nan() && col("Number of Points")[3].is_nan());
        assert!((col("Standard Deviation")[0] - 2.0_f64.sqrt()).abs() < 1e-12);
        assert!(col("Standard Deviation")[2].is_nan(), "one number has no spread");
        assert_eq!(col("Sum")[..3], [4.0, 8.0, 5.0]);
        assert_eq!(col("Number of Points")[..3], [2.0, 2.0, 1.0]);
        assert_eq!((col("Minimum")[1], col("Maximum")[1]), (2.0, 6.0));
        assert_eq!(ws.columns.last().unwrap().id, c);
        // Nothing chosen is an error.
        let none = RowStatsSpec { mean: false, sd: false, ..Default::default() };
        assert!(p.analyze(&request(&[a, b], Tool::RowStatistics(none))).is_err());
    }

    #[test]
    fn a_sheet_without_x_column_uses_row_numbers() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 1.0, 1.0])).unwrap();
        let r = p.analyze(&request(&[y], Tool::Integrate(IntegrateSpec::default()))).unwrap();
        assert_eq!(r.table.unwrap().rows[0].1[..3], [2.0, 1.0, 3.0]);
    }

    #[test]
    fn errors_change_nothing() {
        let (mut p, book, flat, _) = sample();
        let text = p.add_column(book, 0, Designation::Y, ColumnData::text(vec!["a".into()])).unwrap();
        let with_text = p.clone();
        let run = |p: &mut Project, columns: Vec<ColumnId>, rows| {
            p.analyze(&Request { columns, rows, tool: Tool::Integrate(IntegrateSpec::default()) })
        };
        assert_eq!(run(&mut p, vec![], RowRange::All), Err(AnalysisError::NoColumns));
        assert_eq!(run(&mut p, vec![flat, text], RowRange::All), Err(AnalysisError::NotNumeric("D".into())));
        assert_eq!(run(&mut p, vec![flat], RowRange::Rows(5, 2)), Err(AnalysisError::BadRows(5, 2, "B".into(), 11)));
        assert_eq!(run(&mut p, vec![flat], RowRange::Rows(4, 4)), Err(AnalysisError::TooFewPoints("B".into())));
        assert!(matches!(
            run(&mut p, vec![flat], RowRange::XBetween(50.0, 60.0)),
            Err(AnalysisError::NoRowsInXRange(..))
        ));
        assert_eq!(run(&mut p, vec![ColumnId(999)], RowRange::All), Err(AnalysisError::NoSuchColumn(ColumnId(999))));
        let other = p.add_workbook("");
        let far = p.add_column(other, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        assert_eq!(run(&mut p, vec![flat, far], RowRange::All), Err(AnalysisError::DifferentSheets));
        p.remove_window(other);
        assert_eq!(p.windows, with_text.windows);
    }

    #[test]
    fn normalize_columns_writes_what_origins_rnormalize_writes() {
        // T300, measured in Origin 2016 (re-workspace/scratch/t299): A = 1 2 3 4 (X), B = 2 4 6 0,
        // C = 5 1 9 2; rnormalize of A:C appends Normalized1..3 at the end, each with its source's
        // designation and the comment "Normalize to [0, 1] of A"; a second run goes on with 4.
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![2.0, 4.0, 6.0, 0.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![5.0, 1.0, 9.0, 2.0])).unwrap();
        p.analyze(&request(&[a, b, c], Tool::Normalize(NormalizeMethod::ZeroToOne))).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[0];
        let names: Vec<&str> = ws.columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names, ["", "", "", "Normalized1", "Normalized2", "Normalized3"]);
        assert_eq!(ws.columns[3].designation, Designation::X, "the source's designation");
        assert_eq!(ws.columns[3].comments, "Normalize to [0, 1] of A");
        let near = |got: &[f64], want: &[f64]| got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-12);
        assert!(near(ws.columns[3].numeric().unwrap(), &[0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0]));
        assert!(near(ws.columns[4].numeric().unwrap(), &[1.0 / 3.0, 2.0 / 3.0, 1.0, 0.0]));
        assert!(near(ws.columns[5].numeric().unwrap(), &[0.5, 0.0, 1.0, 0.125]));
        p.analyze(&request(&[b], Tool::Normalize(NormalizeMethod::Max))).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[0];
        assert_eq!(ws.columns[6].long_name, "Normalized4");
        assert_eq!(ws.columns[6].comments, "Divided by Max of B");
        assert_eq!(normalize_method_text(NormalizeMethod::ZScore), "Transfer to N(0, 1)");
        assert_eq!(normalize_method_text(NormalizeMethod::Divide(1.0)), "Divided by 1");
    }

    #[test]
    fn result_columns_stay_behind_the_error_column_of_their_source() {
        let (mut p, book, flat, _) = sample();
        // Give B an error column directly after it: A(X) B err C.
        let err = p.new_column_id();
        let ws = &mut p.workbook_mut(book).unwrap().sheets[0];
        ws.columns.insert(2, Column::new(err, "E", Designation::YError, ColumnData::numeric(vec![0.1; 11])));
        // A tool that writes beside its source (Normalize goes to the end of the sheet since T300).
        let cumulative = Tool::Integrate(IntegrateSpec { cumulative: true, ..Default::default() });
        let r = p.analyze(&request(&[flat], cumulative)).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[0];
        assert_eq!(ws.column_index(r.new_columns[0]), Some(3));
        assert_eq!(ws.y_error_for(1).map(|c| c.id), Some(err), "B keeps its error column");
    }

    #[test]
    fn sort_keeps_rows_together_and_treats_a_missing_key_as_the_smallest_value() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let key =
            p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![3.0, f64::NAN, 1.0, 2.0, 1.0])).unwrap();
        let tag = p
            .add_column(
                book,
                0,
                Designation::Y,
                ColumnData::text(["c", "n", "a1", "b", "a2"].map(String::from).to_vec()),
            )
            .unwrap();
        let short = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![30.0, 0.0, 10.0])).unwrap();
        p.sort_sheet(book, 0, key, false).unwrap();
        // Origin (wsort): a missing key is the smallest value, so it comes first when ascending.
        assert_eq!(p.column(tag).unwrap().text().unwrap(), ["n", "a1", "a2", "b", "c"]);
        let k = p.numeric(key).unwrap();
        assert!(k[0].is_nan());
        assert_eq!(k[1..], [1.0, 1.0, 2.0, 3.0]);
        // The short column was padded with missing values for the sort; row "c" keeps its 30.
        let s = p.numeric(short).unwrap();
        assert_eq!((s[0], s[1], s[4]), (0.0, 10.0, 30.0));
        assert!(s[2].is_nan() && s[3].is_nan());
        p.sort_sheet(book, 0, key, true).unwrap();
        assert_eq!(
            p.column(tag).unwrap().text().unwrap(),
            ["c", "b", "a1", "a2", "n"],
            "missing is last when descending"
        );
        // Sorting by a text column ignores case; an empty cell is the smallest.
        p.sort_sheet(book, 0, tag, false).unwrap();
        assert_eq!(p.column(tag).unwrap().text().unwrap(), ["a1", "a2", "b", "c", "n"]);
        assert_eq!(p.sort_sheet(book, 3, key, false), Err(AnalysisError::NoSuchSheet));
    }

    #[test]
    fn sort_range_moves_only_the_listed_columns_and_sort_columns_sorts_each_alone() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![3.0, 1.0, 2.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![30.0, 10.0, 20.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![7.0, 8.0, 9.0])).unwrap();
        p.sort_range(book, 0, a, &[a, b], false).unwrap();
        assert_eq!(p.numeric(a).unwrap(), [1.0, 2.0, 3.0]);
        assert_eq!(p.numeric(b).unwrap(), [10.0, 20.0, 30.0]);
        assert_eq!(p.numeric(c).unwrap(), [7.0, 8.0, 9.0], "column C is not in the range");
        let d = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![5.0, 9.0, 1.0])).unwrap();
        p.sort_columns(book, 0, &[c, d], true).unwrap();
        assert_eq!(p.numeric(c).unwrap(), [9.0, 8.0, 7.0]);
        assert_eq!(p.numeric(d).unwrap(), [9.0, 5.0, 1.0]);
        assert_eq!(p.numeric(a).unwrap(), [1.0, 2.0, 3.0], "column A keeps its order");
        assert_eq!(p.sort_columns(book, 0, &[ColumnId(9999)], false), Err(AnalysisError::NoSuchColumn(ColumnId(9999))));
    }

    #[test]
    fn filter_keeps_matching_rows_in_place_or_in_a_new_sheet() {
        let (mut p, book, flat, ramp) = sample();
        let (kept, sheet) = p.filter_sheet(book, 0, "col(C) >= 3 && col(A) < 6", true).unwrap();
        assert_eq!((kept, sheet), (3, 1));
        let b = p.workbook(book).unwrap();
        assert_eq!(b.sheets[1].name, "Filter1");
        assert_eq!(b.sheets[1].columns[2].numeric().unwrap(), [3.0, 4.0, 5.0]);
        assert_eq!(b.sheets[1].columns[2].long_name, "Current");
        assert_ne!(b.sheets[1].columns[2].id, ramp, "the copy has its own column ids");
        assert_eq!(p.numeric(ramp).unwrap().len(), 11, "the source sheet is untouched");
        let (kept, sheet) = p.filter_sheet(book, 0, "col(C) > 8", false).unwrap();
        assert_eq!((kept, sheet), (2, 0));
        assert_eq!(p.numeric(ramp).unwrap(), [9.0, 10.0]);
        assert_eq!(p.numeric(flat).unwrap(), [2.0, 2.0]);
        assert!(matches!(p.filter_sheet(book, 0, "col(Nope) > 1", false), Err(AnalysisError::Condition(_))));
        assert!(matches!(p.filter_sheet(book, 0, "1 +", false), Err(AnalysisError::Condition(_))));
    }

    /// A second workbook with a reference curve X = 2, 4, 6 and Y = 1, 2, 3 (that is x / 2).
    fn add_reference(p: &mut Project) -> ColumnId {
        let book = p.add_workbook("blank");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![2.0, 4.0, 6.0])).unwrap();
        p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap()
    }

    fn curve_math(op: CurveOp, operand: CurveOperand, common_only: bool) -> Tool {
        Tool::CurveMath(CurveMathSpec { op, operand, common_only })
    }

    #[test]
    fn subtracting_a_reference_from_another_workbook_adds_a_column_beside_the_data() {
        let (mut p, book, _, ramp) = sample();
        let reference = add_reference(&mut p);
        let tool = curve_math(CurveOp::Subtract, CurveOperand::Reference(reference), false);
        let r = p.analyze(&request(&[ramp], tool)).unwrap();
        // y = x minus the reference x / 2, also outside 2..6 where its end segments are continued
        let out = p.numeric(r.new_columns[0]).unwrap();
        for (i, v) in out.iter().enumerate() {
            assert!((v - i as f64 / 2.0).abs() < 1e-12, "row {i}: {v}");
        }
        let ws = &p.workbook(book).unwrap().sheets[0];
        assert_eq!(ws.columns[3].id, r.new_columns[0], "right behind its source column");
        assert_eq!(ws.columns[3].units, "A");
        assert_eq!(ws.columns[3].long_name, "Current minus B");
        assert!(r.message.starts_with("Subtract reference"), "{}", r.message);
        assert!(r.new_sheet.is_none());
    }

    #[test]
    fn common_range_only_puts_the_result_on_a_new_sheet_with_its_own_x() {
        let (mut p, book, _, ramp) = sample();
        let reference = add_reference(&mut p);
        let tool = curve_math(CurveOp::Divide, CurveOperand::Reference(reference), true);
        let r = p.analyze(&request(&[ramp], tool)).unwrap();
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(rs.columns[0].numeric().unwrap(), [2.0, 3.0, 4.0, 5.0, 6.0]);
        assert_eq!(rs.columns[0].units, "s");
        assert_eq!(rs.columns[1].numeric().unwrap(), [2.0; 5], "x divided by x / 2");
        assert_eq!(rs.columns[1].units, "", "a ratio of two curves has no unit");
        // The data sheet is untouched.
        assert_eq!(p.workbook(book).unwrap().sheets[0].columns.len(), 3);
    }

    #[test]
    fn constants_work_and_bad_operands_change_nothing() {
        let (mut p, _, flat, ramp) = sample();
        let r = p
            .analyze(&request(&[flat, ramp], curve_math(CurveOp::Multiply, CurveOperand::Constant(3.0), false)))
            .unwrap();
        assert_eq!(p.numeric(r.new_columns[0]).unwrap(), [6.0; 11]);
        assert_eq!(p.numeric(r.new_columns[1]).unwrap()[10], 30.0);
        assert_eq!(p.column(r.new_columns[1]).unwrap().units, "A", "scaling keeps the unit");
        let before = p.clone();
        for (tool, why) in [
            (curve_math(CurveOp::Divide, CurveOperand::Constant(0.0), false), "divide by 0"),
            (curve_math(CurveOp::Add, CurveOperand::Constant(f64::NAN), false), "NaN operand"),
        ] {
            assert!(matches!(p.analyze(&request(&[ramp], tool)), Err(AnalysisError::BadOption(_))), "{why}");
            assert_eq!(p, before, "{why}");
        }
        // A reference with one point, a column that is gone, and a reference that does not overlap.
        let one = {
            let b = p.add_workbook("one");
            p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap()
        };
        let tool = curve_math(CurveOp::Add, CurveOperand::Reference(one), false);
        assert!(matches!(p.analyze(&request(&[ramp], tool)), Err(AnalysisError::TooFewPoints(_))));
        let far = {
            let b = p.add_workbook("far");
            p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![50.0, 60.0])).unwrap();
            p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap()
        };
        let tool = curve_math(CurveOp::Add, CurveOperand::Reference(far), true);
        assert!(matches!(p.analyze(&request(&[ramp], tool)), Err(AnalysisError::BadOption(_))));
    }

    #[test]
    fn normalize_ref_and_cell_give_origins_numbers() {
        // T269, measured in Origin 2016 on 2026-11-20 (re-workspace/scratch/t269/norm.out.txt):
        // normalize iy:=A method:=ref refcol:=B type:=0..4 and method:=cell cell:=B[2].
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0, 6.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![2.0, 4.0, 6.0, 8.0, 10.0])).unwrap();
        let origin: [(NormalizeRef, [f64; 5]); 6] = [
            (NormalizeRef::Column { column: b, stat: RefStat::Min }, [2.0, 4.0, 6.0, 8.0, 12.0]),
            (
                NormalizeRef::Column { column: b, stat: RefStat::Max },
                [1.6666666666666667, 3.3333333333333335, 5.0, 6.666666666666667, 10.0],
            ),
            (NormalizeRef::Column { column: b, stat: RefStat::Mean }, [1.875, 3.75, 5.625, 7.5, 11.25]),
            (NormalizeRef::Column { column: b, stat: RefStat::Median }, [2.0, 4.0, 6.0, 8.0, 12.0]),
            (NormalizeRef::Column { column: b, stat: RefStat::Sum }, [1.875, 3.75, 5.625, 7.5, 11.25]),
            (NormalizeRef::Cell { column: b, row: 1 }, [0.25, 0.5, 0.75, 1.0, 1.5]),
        ];
        for (reference, want) in origin {
            let r = p.analyze(&request(&[a], Tool::NormalizeRef(reference))).unwrap();
            let got = p.numeric(r.new_columns[0]).unwrap();
            for (g, w) in got.iter().zip(want) {
                assert!((g - w).abs() < 1e-12 * w.abs().max(1.0), "{reference:?}: {got:?} vs Origin {want:?}");
            }
        }
    }

    #[test]
    fn normalize_matches_a_reference_statistic_or_divides_by_a_reference_cell() {
        // T260: Origin's normalize methods ref and cell.
        let (mut p, book, _, ramp) = sample();
        let reference = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![2.0, 4.0, 6.0])).unwrap();
        p.column_mut(reference).unwrap().units = "mA".into();
        // The mean of the ramp 0..10 (5) is made the reference's mean (4): times 0.8.
        let tool = Tool::NormalizeRef(NormalizeRef::Column { column: reference, stat: RefStat::Mean });
        let r = p.analyze(&request(&[ramp], tool)).unwrap();
        let out = p.numeric(r.new_columns[0]).unwrap();
        for (i, v) in out.iter().enumerate() {
            assert!((v - 0.8 * i as f64).abs() < 1e-12, "row {i}: {v}");
        }
        let c = p.column(r.new_columns[0]).unwrap();
        assert_eq!(c.units, "mA", "the values are now in the reference's terms");
        assert!(c.comments.contains("mean matched to that of D"), "{}", c.comments);
        // Divide by the reference cell D[2] = 4.
        let tool = Tool::NormalizeRef(NormalizeRef::Cell { column: reference, row: 1 });
        let r = p.analyze(&request(&[ramp], tool)).unwrap();
        assert_eq!(p.numeric(r.new_columns[0]).unwrap()[8], 2.0);
        // A masked or empty reference cell, and a statistic of 0, are refused.
        p.column_mut(reference).unwrap().mask.insert(1);
        let bad = Tool::NormalizeRef(NormalizeRef::Cell { column: reference, row: 1 });
        assert!(p.analyze(&request(&[ramp], bad)).is_err());
        let past = Tool::NormalizeRef(NormalizeRef::Cell { column: reference, row: 9 });
        assert!(p.analyze(&request(&[ramp], past)).is_err());
        let min = Tool::NormalizeRef(NormalizeRef::Column { column: reference, stat: RefStat::Min });
        assert!(p.analyze(&request(&[ramp], min)).is_err(), "the ramp's minimum is 0");
    }

    #[test]
    fn masked_reference_and_operand_cells_are_left_out() {
        // T258: a masked reference point leaves the reference curve; a masked operand cell gives a
        // missing result in its row.
        let (mut p, _, _, ramp) = sample();
        let reference = add_reference(&mut p);
        // Reference 1, 5, 3 at X 2, 4, 6: with the middle point masked it is the line x / 2 again.
        p.column_mut(reference).unwrap().numeric_mut().unwrap()[1] = 5.0;
        let tool = curve_math(CurveOp::Subtract, CurveOperand::Reference(reference), false);
        let mut q = p.clone();
        let unmasked = q.analyze(&request(&[ramp], tool.clone())).unwrap();
        assert!((q.numeric(unmasked.new_columns[0]).unwrap()[4] - 4.0 + 5.0).abs() < 1e-12, "the bump is used");
        p.column_mut(reference).unwrap().mask.insert(1);
        let r = p.analyze(&request(&[ramp], tool)).unwrap();
        for (i, v) in p.numeric(r.new_columns[0]).unwrap().iter().enumerate() {
            assert!((v - i as f64 / 2.0).abs() < 1e-12, "row {i}: {v}");
        }
        // Column math: row 1 of the operand (2) is masked, so row 1 of the result is missing.
        let tool =
            Tool::ColumnMath(ColumnMathSpec { op: CurveOp::Subtract, operand: CurveOperand::Reference(reference) });
        let r = p.analyze(&request(&[ramp], tool)).unwrap();
        let out = p.numeric(r.new_columns[0]).unwrap();
        assert!(out[1].is_nan(), "{out:?}");
        assert_eq!((out[0], out[2]), (-1.0, -1.0));
    }

    #[test]
    fn column_math_goes_row_by_row_and_can_replace_its_input_as_origin() {
        let (mut p, book, _, ramp) = sample();
        let reference = add_reference(&mut p);
        let tool =
            Tool::ColumnMath(ColumnMathSpec { op: CurveOp::Subtract, operand: CurveOperand::Reference(reference) });
        let r = p.analyze(&request(&[ramp], tool)).unwrap();
        // Rows 1-3 minus 1, 2, 3 (no X, no interpolation); the rows past the operand's end minus 0.
        let mut want: Vec<f64> = (0..11).map(f64::from).collect();
        for (w, d) in want.iter_mut().zip([1.0, 2.0, 3.0]) {
            *w -= d;
        }
        assert_eq!(p.numeric(r.new_columns[0]).unwrap(), want);
        assert_eq!(p.column(r.new_columns[0]).unwrap().comments, "C minus column B");
        assert!(r.message.starts_with("Column math"), "{}", r.message);
        // Origin's default output is the input column itself.
        let tool = Tool::ColumnMath(ColumnMathSpec { op: CurveOp::Add, operand: CurveOperand::Constant(10.0) });
        let before = p.workbook(book).unwrap().sheets[0].columns.len();
        p.analyze_to(&request(&[ramp], tool), &OutputTarget::Existing(vec![ramp])).unwrap();
        assert_eq!(p.numeric(ramp).unwrap()[..3], [10.0, 11.0, 12.0]);
        assert_eq!(p.workbook(book).unwrap().sheets[0].columns.len(), before);
        let zero = Tool::ColumnMath(ColumnMathSpec { op: CurveOp::Divide, operand: CurveOperand::Constant(0.0) });
        assert!(matches!(p.analyze(&request(&[ramp], zero)), Err(AnalysisError::BadOption(_))));
    }

    #[test]
    fn convolution_and_correlation_write_x_and_y_to_a_new_sheet() {
        let (mut p, book, flat, ramp) = sample();
        let response = add_reference(&mut p);
        let spec = ConvolutionSpec { response, circular: false, normalize: false, interval: None };
        let r = p.analyze(&request(&[ramp], Tool::Convolution(spec))).unwrap();
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert!(rs.name.starts_with("Convolution"), "{}", rs.name);
        // 11 + 3 - 1 values at the X step of the input (1 s).
        let x = rs.columns[0].numeric().unwrap();
        assert_eq!(x.len(), 13);
        assert_eq!((x[12], rs.columns[0].units.as_str()), (12.0, "s"));
        assert_eq!(rs.columns[1].numeric().unwrap()[..3], [0.0, 1.0, 4.0]);
        assert_eq!(rs.columns[1].comments, "C convolved with B");
        let spec = SignalCorrelationSpec { other: flat, circular: false, normalize: false, interval: 0.5 };
        let r = p.analyze(&request(&[ramp], Tool::SignalCorrelation(spec))).unwrap();
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        let lags = rs.columns[0].numeric().unwrap();
        assert_eq!((lags.len(), lags[0], lags[20]), (21, -5.0, 5.0));
        // Lag 0: the dot product of 0..10 with 2.
        assert_eq!(rs.columns[1].numeric().unwrap()[10], 110.0);
        assert_eq!(r.message.split(':').next(), Some("Signal correlation"));
    }

    #[test]
    #[allow(clippy::excessive_precision)] // the digits as Origin printed them
    fn missing_values_in_signals_are_taken_as_origin_2016_does() {
        // T673 probe p3: A = 1, --, 3, --, 5 and B = 1, 0.5, 0.25. Convolution reads the gaps as 0, correlation
        // leaves them out (1, 3, 5: lags -2 to 2).
        let (mut p, book, _, _) = sample();
        let n = f64::NAN;
        let a = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, n, 3.0, n, 5.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 0.5, 0.25])).unwrap();
        let run = |p: &mut Project, input: ColumnId, tool: Tool| {
            let r = p.analyze(&request(&[input], tool)).unwrap();
            let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
            (rs.columns[0].numeric().unwrap().to_vec(), rs.columns[1].numeric().unwrap().to_vec())
        };
        let conv = |response, circular| {
            Tool::Convolution(ConvolutionSpec { response, circular, normalize: false, interval: Some(1.0) })
        };
        let corr = |other, circular| {
            Tool::SignalCorrelation(SignalCorrelationSpec { other, circular, normalize: false, interval: 1.0 })
        };
        assert_eq!(run(&mut p, a, conv(b, false)).1, [1.0, 0.5, 3.25, 1.5, 5.75, 2.5, 1.25]);
        assert_eq!(run(&mut p, a, conv(b, true)).1, [3.5, 1.75, 3.25, 1.5, 5.75]);
        let (lags, v) = run(&mut p, a, corr(b, false));
        assert_eq!((lags, v), (vec![-2.0, -1.0, 0.0, 1.0, 2.0], vec![0.25, 1.25, 3.75, 5.5, 5.0]));
        assert_eq!(run(&mut p, a, corr(b, true)).1, [6.25, 5.75, 3.75]);
        // A missing value in the response or second signal: C = 1, --, 0.25 with D = 1..5.
        let d = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0, 5.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, n, 0.25])).unwrap();
        assert_eq!(run(&mut p, d, conv(c, false)).1, [1.0, 2.0, 3.25, 4.5, 5.75, 1.0, 1.25]);
        assert_eq!(run(&mut p, d, corr(c, false)).1, [0.0, 0.0, 0.0, 0.25, 1.5, 2.75, 4.0, 5.25, 5.0]);
        // Only missing values: nothing to work with.
        let empty = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![n, n])).unwrap();
        assert!(p.analyze(&request(&[d], corr(empty, false))).is_err());
        // Hilbert and Deconvolution read a missing value as 0 (probe p4): the same result as with a 0 there.
        let y = |v: f64| vec![3.0, 1.0, 4.0, 1.0, v, 9.0, 2.0, 6.0, 5.0, 3.0, 5.0, 8.0, 9.0, 7.0, 9.0, 3.0];
        let gap = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y(n))).unwrap();
        let zero = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y(0.0))).unwrap();
        let hilbert = |p: &mut Project, c| {
            let r = p.analyze(&request(&[c], Tool::Hilbert)).unwrap();
            p.numeric(r.new_columns[0]).unwrap().to_vec()
        };
        let h = hilbert(&mut p, gap);
        assert_eq!(h, hilbert(&mut p, zero));
        assert!((h[0] - 2.2211747275232945).abs() < 1e-12 && (h[4] + 5.9875821397142364).abs() < 1e-12, "{h:?}");
        let s = vec![1.0, 2.5, n, 6.0, 7.75, 5.5, 3.25, 1.25];
        let sig = p.add_column(book, 0, Designation::Y, ColumnData::numeric(s)).unwrap();
        let spec = DeconvolutionSpec { response: b, normalize: false, circular: false, interval: Some(1.0) };
        let v = run(&mut p, sig, Tool::Deconvolution(spec)).1;
        let want = [1.0024719992675561, 2.0004882961516146, -1.2508621478926967, 6.1253089999084436];
        assert!(v.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-12), "{v:?}");
    }

    #[test]
    fn coherence_writes_frequency_and_coherence_to_a_new_sheet() {
        let (mut p, book, flat, ramp) = sample();
        let options = CoherenceOptions { fft_len: 8, win_len: 8, overlap: 4, interval: 0.5, ..Default::default() };
        let r = p.analyze(&request(&[ramp], Tool::Coherence(CoherenceSpec { other: flat, options }))).unwrap();
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert!(rs.name.starts_with("Coherence"), "{}", rs.name);
        assert_eq!(rs.columns.len(), 2);
        let f = rs.columns[0].numeric().unwrap();
        assert_eq!((f.len(), f[1], f[4]), (5, 0.25, 1.0));
        assert_eq!(rs.columns[1].comments, "Coherence of C and B");
        assert_eq!(r.message.split(':').next(), Some("Coherence"));
        // A window longer than the FFT is refused.
        let options = CoherenceOptions { win_len: 16, ..options };
        assert!(matches!(
            p.analyze(&request(&[ramp], Tool::Coherence(CoherenceSpec { other: flat, options }))),
            Err(AnalysisError::BadOption(_))
        ));
    }

    #[test]
    fn coherence_cuts_both_signals_to_the_row_range() {
        let (mut p, book, _, ramp) = sample();
        let sq: Vec<f64> = (0..11).map(|i| f64::from(i * i % 7)).collect();
        let flat = p.add_column(book, 0, Designation::Y, ColumnData::numeric(sq)).unwrap();
        let options = CoherenceOptions { fft_len: 8, win_len: 4, overlap: 0, ..Default::default() };
        let mut req = request(&[ramp], Tool::Coherence(CoherenceSpec { other: flat, options }));
        req.rows = RowRange::Rows(3, 6);
        let r = p.analyze(&req).unwrap();
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        let got = rs.columns[1].numeric().unwrap().to_vec();
        let x = p.locate(ramp).unwrap().2.numeric().unwrap()[2..=5].to_vec();
        let y = p.locate(flat).unwrap().2.numeric().unwrap()[2..=5].to_vec();
        let want = calc::coherence(&x, &y, &options).unwrap().coherence;
        assert_eq!(got.len(), want.len());
        for (a, b) in got.iter().zip(&want) {
            assert!((a.is_nan() && b.is_nan()) || (a - b).abs() < 1e-12);
        }
    }

    #[test]
    fn the_fft_writes_origins_eight_columns_with_frequencies_from_the_x_step() {
        let (mut p, book, _, ramp) = sample();
        let r = p.analyze(&request(&[ramp], Tool::Fft(FftSpec { auto_interval: true, ..Default::default() }))).unwrap();
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert!(rs.name.starts_with("FFT"), "{}", rs.name);
        let names: Vec<&str> = rs.columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names, ["Frequency", "Real", "Imaginary", "Magnitude", "Amplitude", "Phase", "Power", "dB"]);
        // 11 points one second apart: frequencies k / 11 up to 5 / 11.
        let f = rs.columns[0].numeric().unwrap();
        assert_eq!(f.len(), 6);
        assert!((f[5] - 5.0 / 11.0).abs() < 1e-12);
        // The mean of 0..10 is 5.
        assert!((rs.columns[4].numeric().unwrap()[0] - 5.0).abs() < 1e-12);
        let bad = FftSpec { options: FftOptions { interval: 0.0, ..Default::default() }, ..Default::default() };
        assert!(matches!(p.analyze(&request(&[ramp], Tool::Fft(bad))), Err(AnalysisError::BadOption(_))));
    }

    #[test]
    fn the_inverse_fft_of_an_fft_gives_the_signal_back() {
        let (mut p, book, _, ramp) = sample();
        let two_sided = FftOptions { two_sided: true, ..Default::default() };
        let r = p
            .analyze(&request(
                &[ramp],
                Tool::Fft(FftSpec { options: two_sided, auto_interval: true, ..Default::default() }),
            ))
            .unwrap();
        let sheet = r.new_sheet.unwrap();
        let (real, imag) = {
            let rs = &p.workbook(book).unwrap().sheets[sheet];
            (rs.columns[1].id, rs.columns[2].id)
        };
        let spec = IfftSpec { imaginary: Some(imag), auto_interval: true, ..Default::default() };
        let r = p.analyze(&request(&[real], Tool::Ifft(spec))).unwrap();
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        let names: Vec<&str> = rs.columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names, ["Time", "Real", "Imaginary", "Amplitude", "Phase"]);
        // The frequency step 1/11 Hz gives back the time step of 1 s and the ramp.
        for (i, (t, v)) in rs.columns[0].numeric().unwrap().iter().zip(rs.columns[1].numeric().unwrap()).enumerate() {
            assert!((t - i as f64).abs() < 1e-9 && (v - i as f64).abs() < 1e-9, "row {i}: {t} {v}");
        }
        assert!(r.message.starts_with("IFFT"), "{}", r.message);
    }

    #[test]
    fn decimation_writes_every_dth_point_with_its_x_to_a_new_sheet() {
        let (mut p, book, _, ramp) = sample();
        let options = DecimateOptions { factor: 2, ..Default::default() };
        let r = p.analyze(&request(&[ramp], Tool::Decimate(DecimateSpec { options }))).unwrap();
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert!(rs.name.starts_with("Decimate"), "{}", rs.name);
        assert_eq!(rs.columns[0].numeric().unwrap(), [0.0, 2.0, 4.0, 6.0, 8.0, 10.0]);
        assert_eq!((rs.columns[0].units.as_str(), rs.columns[0].long_name.as_str()), ("s", "Decimated Time"));
        assert_eq!(rs.columns[1].numeric().unwrap(), [0.0, 2.0, 4.0, 6.0, 8.0, 10.0]);
        assert_eq!(rs.columns[1].comments, "Every 2nd point of C");
        assert!(r.message.starts_with("Decimation"), "{}", r.message);
        // Origin refuses a factor of 3 on 11 points.
        let big = DecimateOptions { factor: 3, ..Default::default() };
        assert!(matches!(
            p.analyze(&request(&[ramp], Tool::Decimate(DecimateSpec { options: big }))),
            Err(AnalysisError::BadOption(_))
        ));
    }

    #[test]
    fn decimation_leaves_out_a_missing_x_and_puts_it_back_as_origin_2016_does() {
        let mut p = Project::new();
        let book = p.add_workbook("gaps");
        let mut x: Vec<f64> = (0..40).map(f64::from).collect();
        x[4] = f64::NAN;
        p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric((0..40).map(f64::from).collect())).unwrap();
        let run = |p: &mut Project, factor| {
            let options = DecimateOptions { factor, ..Default::default() };
            let r = p.analyze(&request(&[y], Tool::Decimate(DecimateSpec { options }))).unwrap();
            let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
            (rs.columns[0].numeric().unwrap().to_vec(), rs.columns[1].numeric().unwrap().to_vec())
        };
        // T673: row 5 (X missing) is left out of the 40, the 39 others decimated, and a missing row put back at
        // index 4.
        let (dx, dy) = run(&mut p, 2);
        assert_eq!(dy.len(), 21);
        assert_eq!((&dy[..4], &dx[..4]), (&[0.0, 2.0, 5.0, 7.0][..], &[0.0, 2.0, 5.0, 7.0][..]));
        assert!(dx[4].is_nan() && dy[4].is_nan());
        assert_eq!(dy[5], 9.0);
        let (_, dy) = run(&mut p, 3);
        assert_eq!(dy.len(), 14);
        assert_eq!(&dy[..3], [0.0, 3.0, 7.0]);
    }

    #[test]
    #[allow(clippy::excessive_precision)] // the digits as Origin printed them
    fn an_fft_filter_leaves_out_rows_with_a_missing_value_as_origin_2016_does() {
        // T674 probe p1: 32 points at X = 1..32, row 5 missing; low pass at 0.1. The 31 other rows are filtered with
        // the interval 31 / 30 of their X values and row 5 stays missing; a missing X in row 5 gives the same.
        let y = [
            2.636, 5.092, 7.207, 8.86, 9.977, 10.546, 3.615, 3.286, 2.706, 2.047, 1.494, 1.216, 1.355, -4.995, -3.795,
            -2.067, 0.109, 2.603, 5.251, 7.871, 3.285, 5.337, 6.913, 7.947, 8.436, 8.438, 8.061, 0.457, -0.198, -0.72,
            -0.943, -0.732,
        ];
        let want = [
            2.3592824281971034,
            4.5030267740464494,
            6.4208489209154447,
            7.64035749585144,
            f64::NAN,
            7.8815716107797291,
            7.117360835963721,
            5.5592011545924853,
            3.5778256620990985,
            1.5883480354706492,
            -0.061373486158273746,
            -1.1647011527391817,
            -1.6738731531449307,
            -1.6639217628813294,
            -1.2642825187931028,
            -0.58932586202405679,
            0.30343783081526532,
            1.4121440957280795,
            2.7499944684144393,
            4.2861207481582184,
            5.897412295673913,
            7.3576242100747713,
            8.3760048530782711,
            8.6778877585227523,
            8.1016122174359264,
            6.6767419208053855,
            4.65178219502045,
            2.4548556896992428,
            0.5930714747947502,
            -0.48209076930193179,
            -0.50284094984568817,
            0.53389697875093545,
        ];
        for missing_x in [false, true] {
            let mut p = Project::new();
            let book = p.add_workbook("gaps");
            let mut xs: Vec<f64> = (1..=32).map(f64::from).collect();
            let mut ys = y.to_vec();
            if missing_x {
                xs[4] = f64::NAN;
            } else {
                ys[4] = f64::NAN;
            }
            p.add_column(book, 0, Designation::X, ColumnData::numeric(xs)).unwrap();
            let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(ys)).unwrap();
            let options = FftFilterOptions { cutoff: Some(0.1), ..Default::default() };
            let r = p.analyze(&request(&[c], Tool::FftFilter(FftFilterSpec { options, interval: None }))).unwrap();
            let out = p.numeric(r.new_columns[0]).unwrap();
            assert_eq!(out.len(), 32);
            for (g, w) in out.iter().zip(want) {
                assert!(if w.is_nan() { g.is_nan() } else { (g - w).abs() < 1e-9 }, "{out:?}");
            }
        }
    }

    #[test]
    fn an_fft_filter_goes_beside_its_column() {
        let (mut p, book, flat, ramp) = sample();
        // The automatic low pass keeps a constant as it is.
        let r = p.analyze(&request(&[flat, ramp], Tool::FftFilter(FftFilterSpec::default()))).unwrap();
        let out = p.numeric(r.new_columns[0]).unwrap();
        assert!(out.iter().all(|v| (v - 2.0).abs() < 1e-12), "{out:?}");
        let ws = &p.workbook(book).unwrap().sheets[0];
        assert_eq!(ws.columns[2].comments, "FFT low pass filter of B");
        assert_eq!(ws.columns[2].units, "A");
        // A high pass without the offset removes the mean of the constant entirely.
        let options = FftFilterOptions { kind: FftFilterType::HighPass, ..Default::default() };
        let r = p.analyze(&request(&[flat], Tool::FftFilter(FftFilterSpec { options, interval: None }))).unwrap();
        assert!(p.numeric(r.new_columns[0]).unwrap().iter().all(|v| v.abs() < 1e-12));
        assert!(r.message.starts_with("FFT filter"), "{}", r.message);
    }

    #[test]
    fn an_iir_filter_goes_beside_its_column() {
        let (mut p, book, flat, ramp) = sample();
        // X runs 0 to 10 in steps of 1: Fs = 1 Hz, Nyquist 0.5 Hz. A forward-backward low pass keeps a constant.
        let spec = IirSpec { order: Some(2), cutoff: Some(0.2), forward_backward: true, ..IirSpec::default() };
        let r = p.analyze(&request(&[flat, ramp], Tool::IirFilter(spec))).unwrap();
        assert_eq!(r.new_columns.len(), 2);
        let out = p.numeric(r.new_columns[0]).unwrap();
        assert!(out.iter().all(|v| (v - 2.0).abs() < 1e-9), "{out:?}");
        let ws = &p.workbook(book).unwrap().sheets[0];
        assert_eq!(
            ws.columns[2].comments,
            "Butterworth low pass IIR filter of B (order 2, Fc 0.2 Hz, forward-backward)"
        );
        assert_eq!(ws.columns[2].units, "A");
        assert!(ws.columns[2].long_name.ends_with("IIR filtered"), "{}", ws.columns[2].long_name);
        assert!(r.message.starts_with("IIR filter"), "{}", r.message);
        // a ramp is a straight line, nearly, for a zero-phase low pass with Origin's short odd extension
        let ramp_out = p.numeric(r.new_columns[1]).unwrap();
        let ramp_in = p.numeric(ramp).unwrap();
        for (a, b) in ramp_out.iter().zip(ramp_in.iter()) {
            assert!((a - b).abs() < 1e-2, "{a} vs {b}");
        }
    }

    #[test]
    fn iir_and_fir_filters_refuse_what_cannot_be_designed_or_applied() {
        let (mut p, _, flat, _) = sample();
        // 0.7 Hz is above the Nyquist frequency of 0.5 Hz
        let bad = IirSpec { cutoff: Some(0.7), ..IirSpec::default() };
        let e = p.analyze(&request(&[flat], Tool::IirFilter(bad))).unwrap_err();
        assert!(e.to_string().contains("Nyquist"), "{e}");
        // 6 rows are too few for forward-backward filtering
        let short = IirSpec { forward_backward: true, cutoff: Some(0.1), ..IirSpec::default() };
        let e =
            p.analyze(&Request { rows: RowRange::Rows(1, 6), ..request(&[flat], Tool::IirFilter(short)) }).unwrap_err();
        assert!(e.to_string().contains("more than"), "{e}");
        let odd =
            FirSpec { response: FilterResponse::HighPass, order: Some(5), cutoff: Some(0.2), ..FirSpec::default() };
        let e = p.analyze(&request(&[flat], Tool::FirFilter(odd))).unwrap_err();
        assert!(e.to_string().contains("even order"), "{e}");
    }

    #[test]
    fn a_fir_filter_goes_beside_its_column_and_keeps_a_constant() {
        let (mut p, book, flat, _) = sample();
        let spec = FirSpec { order: Some(4), cutoff: Some(0.2), ..FirSpec::default() };
        let r = p.analyze(&request(&[flat], Tool::FirFilter(spec))).unwrap();
        let out = p.numeric(r.new_columns[0]).unwrap();
        assert!(out.iter().all(|v| (v - 2.0).abs() < 1e-9), "{out:?}");
        let ws = &p.workbook(book).unwrap().sheets[0];
        assert_eq!(ws.columns[2].comments, "Hamming window low pass FIR filter of B (order 4, Fc 0.2 Hz)");
        let ls = FirSpec {
            method: FirMethod::LeastSquares,
            order: Some(4),
            pass: Some(0.1),
            stop: Some(0.3),
            ..FirSpec::default()
        };
        let r = p.analyze(&request(&[flat], Tool::FirFilter(ls))).unwrap();
        let out = p.numeric(r.new_columns[0]).unwrap();
        assert!(out.iter().all(|v| (v - 2.0).abs() < 1e-9), "{out:?}");
        let ws = &p.workbook(book).unwrap().sheets[0];
        assert!(
            ws.columns[2]
                .comments
                .starts_with("least squares low pass FIR filter of B (order 4, pass 0.1 Hz, stop 0.3 Hz"),
            "{}",
            ws.columns[2].comments
        );
    }

    #[test]
    fn an_envelope_goes_to_a_new_sheet_with_its_own_x() {
        let (mut p, book, _, _) = sample();
        let y = [0.0, 2.0, 1.0, 3.0, 0.5, 4.0, 0.2, 2.0, 1.0, 5.0, 4.0, 3.0];
        let x: Vec<f64> = (0..y.len()).map(|i| i as f64).collect();
        let xc = p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
        let yc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y.to_vec())).unwrap();
        let options = EnvelopeOptions { kind: EnvelopeType::Both, npts: 1.0 };
        let r = p.analyze(&request(&[yc], Tool::Envelope(EnvelopeSpec { options }))).unwrap();
        assert!(r.message.starts_with("Envelope"), "{}", r.message);
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        let names: Vec<_> = rs.columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names, ["Envelope X 1", "Envelope Y 1", "Envelope X 2", "Envelope Y 2"]);
        assert_eq!(rs.columns[1].comments, "Upper Envelope of E");
        let upper = rs.columns[1].numeric().unwrap();
        // Origin printed 1.6138392857142858 at the first row and passes through the extremes.
        assert!((upper[0] - 1.6138392857142858).abs() < 1e-12 && (upper[9] - 5.0).abs() < 1e-12, "{upper:?}");
        let _ = xc;
        // A missing value drops its row (Origin: 11 rows, extremes searched without it).
        let mut with_gap = y.to_vec();
        with_gap[5] = f64::NAN;
        let gc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(with_gap)).unwrap();
        let r = p.analyze(&request(&[gc], Tool::Envelope(EnvelopeSpec { options }))).unwrap();
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(rs.columns[1].numeric().unwrap().len(), 11);
        // Too few extremes are refused with a message.
        let tiny = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        assert!(p.analyze(&request(&[tiny], Tool::Envelope(EnvelopeSpec { options }))).is_err());
    }

    #[test]
    fn a_trace_interpolation_goes_to_the_end_of_the_sheet_with_its_own_x() {
        let mut p = Project::new();
        let book = p.add_workbook("loop");
        let x = [0.0, 2.0, 3.0, 2.0, 0.0, -1.0];
        let y = [0.0, 0.0, 1.0, 2.0, 2.0, 1.0];
        let xc = p.add_column(book, 0, Designation::X, ColumnData::numeric(x.to_vec())).unwrap();
        let yc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y.to_vec())).unwrap();
        p.column_mut(xc).unwrap().units = "V".into();
        p.column_mut(yc).unwrap().units = "A".into();
        let spec = TraceInterpSpec { method: TraceMethod::Linear, points: 10 };
        let r = p.analyze(&request(&[yc], Tool::TraceInterp(spec))).unwrap();
        // T326: as Origin's interp1trace, InterpolatedX1 (X) and InterpolatedY1 (Y) at the end of the sheet.
        assert!(r.new_sheet.is_none());
        let all = &p.workbook(book).unwrap().sheets[0];
        let rs = Worksheet { columns: all.columns[2..].to_vec(), ..Worksheet::new("added") };
        assert_eq!(
            (rs.columns[0].long_name.as_str(), rs.columns[1].long_name.as_str()),
            ("InterpolatedX1", "InterpolatedY1")
        );
        assert_eq!(rs.columns[0].designation, Designation::X);
        // Origin's numbers for this loop (analysis-tools.md 16): the diamond (1,0) (3,1) (1,2) (-1,1)
        let (ox, oy) = (rs.columns[0].numeric().unwrap(), rs.columns[1].numeric().unwrap());
        assert_eq!((ox.len(), oy.len()), (10, 10));
        assert_eq!((ox[0], oy[0], ox[3], oy[3], ox[9], oy[9]), (1.0, 0.0, 3.0, 1.0, -1.0, 1.0));
        assert_eq!((rs.columns[0].units.as_str(), rs.columns[1].units.as_str()), ("V", "A"));
        assert_eq!(rs.columns[1].comments, "Linear trace interp of B");
        assert!(r.message.starts_with("Trace interpolation"), "{}", r.message);
        // The B-spline needs four points after merging; the diamond has four.
        let spline = TraceInterpSpec { method: TraceMethod::CubicBSpline, points: 10 };
        assert!(p.analyze(&request(&[yc], Tool::TraceInterp(spline))).is_ok());
        // A trace of fewer than two points, or with too few distinct points, is refused.
        let one = TraceInterpSpec { points: 1, ..spec };
        assert!(matches!(p.analyze(&request(&[yc], Tool::TraceInterp(one))), Err(AnalysisError::BadOption(_))));
        let huge = TraceInterpSpec { points: MAX_TRACE_POINTS + 1, ..spec };
        assert!(matches!(p.analyze(&request(&[yc], Tool::TraceInterp(huge))), Err(AnalysisError::BadOption(_))));
        let flat = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0; 6])).unwrap();
        assert!(matches!(p.analyze(&request(&[flat], Tool::TraceInterp(spec))), Err(AnalysisError::BadOption(_))));
    }

    #[test]
    fn deconvolution_and_stft_write_new_sheets() {
        let (mut p, book, _, ramp) = sample();
        let response = add_reference(&mut p);
        let conv = Tool::Convolution(ConvolutionSpec { response, circular: true, normalize: false, interval: None });
        let r = p.analyze(&request(&[ramp], conv)).unwrap();
        let convolved = p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()].columns[1].id;
        let spec = DeconvolutionSpec { response, normalize: false, circular: true, interval: None };
        let r = p.analyze(&request(&[convolved], Tool::Deconvolution(spec))).unwrap();
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert!(rs.name.starts_with("Deconvolution"), "{}", rs.name);
        let back = rs.columns[1].numeric().unwrap();
        assert_eq!(back.len(), 11);
        assert!(back.iter().zip(0..=10).all(|(g, w)| (g - f64::from(w)).abs() < 1e-9), "the ramp again: {back:?}");
        assert!(rs.columns[1].comments.starts_with("deconvolution of "), "{}", rs.columns[1].comments);
        assert!(r.message.starts_with("Deconvolution"), "{}", r.message);

        let options =
            StftOptions { window_len: 4, fft_len: 8, overlap: 2, output: StftOutput::Amplitude, ..Default::default() };
        let r =
            p.analyze(&request(&[ramp], Tool::Stft(StftSpec { options, auto_interval: true, matrix: false }))).unwrap();
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert!(rs.name.starts_with("STFT"), "{}", rs.name);
        // Segments start at rows 0, 2, 4, 6 (11 points, 4 per window, 2 shared): centres 1.5, 3.5, ...
        assert_eq!(rs.columns.len(), 1 + 4);
        assert_eq!(rs.columns[0].numeric().unwrap().len(), 5);
        assert!(rs.columns[1].long_name.ends_with("= 1.5"), "{}", rs.columns[1].long_name);
        assert_eq!(rs.columns[1].comments, "STFT amplitude of C");
        let bad = StftOptions { window_len: 40, fft_len: 64, ..Default::default() };
        let bad = Tool::Stft(StftSpec { options: bad, auto_interval: true, matrix: false });
        assert!(matches!(p.analyze(&request(&[ramp], bad)), Err(AnalysisError::BadOption(_))));
    }

    /// STFT's matrix option (T292): the matrix book holds the worksheet's numbers (rows the frequencies from the
    /// lowest, columns the segment centres), with the ranges of the segments, and its heat map is the new graph.
    #[test]
    fn stft_matrix_book_holds_the_worksheet_numbers_and_a_heat_map() {
        let (mut p, book, _, ramp) = sample();
        let options =
            StftOptions { window_len: 4, fft_len: 8, overlap: 2, output: StftOutput::Amplitude, ..Default::default() };
        let spec = StftSpec { options, auto_interval: true, matrix: true };
        let r = p.analyze(&request(&[ramp], Tool::Stft(spec))).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(ws.columns.len(), 1 + 4, "the worksheet is written as before");
        let books: Vec<_> = p.matrix_books().collect();
        assert_eq!(books.len(), 1, "one matrix book");
        let m = &books[0].sheets[0];
        assert_eq!((m.rows, m.cols), (5, 4), "frequencies by segments");
        for row in 0..5 {
            for col in 0..4 {
                let want = ws.columns[col + 1].numeric().unwrap()[row];
                assert_eq!(m.value(row, col), want, "row {row}, segment {col}");
            }
        }
        assert!((m.x_from - 1.5).abs() < 1e-9 && (m.x_to - 7.5).abs() < 1e-9, "{} to {}", m.x_from, m.x_to);
        assert!((m.y_from - 0.0).abs() < 1e-9 && (m.y_to - 0.5).abs() < 1e-9, "{} to {}", m.y_from, m.y_to);
        assert_eq!(m.y.long_name, "Frequency");
        assert_eq!(m.z.long_name, "Amplitude");
        assert_eq!(books[0].long_name, "STFT of C", "the book is named after its input, not its sheet");
        let graph = r.new_graph.expect("the heat map is the new graph");
        assert_eq!(p.graph(graph).unwrap().long_name, "STFT of C");
        assert!(r.notes.iter().any(|n| n.starts_with("STFT matrix in book")), "{:?}", r.notes);
    }

    /// A frequency that changes half way (T292): the matrix must show the early segments' peak in the lowest rows and
    /// the late segments' peak higher up, so its rows and columns are not swapped.
    #[test]
    fn stft_matrix_shows_a_frequency_change_in_time() {
        let mut p = Project::new();
        let book = p.add_workbook("chirp");
        let x: Vec<f64> = (0..64).map(f64::from).collect();
        // 0.125 cycles per sample (bin 2 of a 16-point FFT) up to sample 32, then 0.375 (bin 6).
        let y: Vec<f64> = x
            .iter()
            .map(|&i| {
                if i < 32.0 {
                    (std::f64::consts::TAU * 0.125 * i).sin()
                } else {
                    (std::f64::consts::TAU * 0.375 * i).sin()
                }
            })
            .collect();
        let xc = p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
        let yc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
        assert_ne!(xc, yc);
        let options =
            StftOptions { window_len: 8, fft_len: 16, overlap: 4, output: StftOutput::Amplitude, ..Default::default() };
        let spec = StftSpec { options, auto_interval: true, matrix: true };
        let r = p.analyze(&request(&[yc], Tool::Stft(spec))).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        let m = &p.matrix_books().next().expect("a matrix book").sheets[0];
        assert_eq!((m.rows, m.cols), (9, 15));
        for row in 0..9 {
            for col in 0..15 {
                assert_eq!(m.value(row, col), ws.columns[col + 1].numeric().unwrap()[row], "row {row}, segment {col}");
            }
        }
        let peak = |col: usize| (0..m.rows).max_by(|&a, &b| m.value(a, col).total_cmp(&m.value(b, col))).unwrap();
        assert_eq!(peak(0), 2, "the early segments peak at 0.125 (bin 2), in the lowest rows");
        assert_eq!(peak(14), 6, "the late segments peak at 0.375 (bin 6)");
        assert!((m.x_from - 3.5).abs() < 1e-9 && (m.x_to - 59.5).abs() < 1e-9, "{} to {}", m.x_from, m.x_to);
        assert!((m.y_from).abs() < 1e-9 && (m.y_to - 0.5).abs() < 1e-9, "{} to {}", m.y_from, m.y_to);
    }

    /// The default output, dB (T292): the matrix holds the worksheet's dB values, and its Z title, which heads the heat
    /// map's colour scale, names the quantity and the unit once each.
    #[test]
    fn stft_matrix_in_db_is_titled_amplitude_db() {
        let (mut p, book, _, ramp) = sample();
        let options = StftOptions { window_len: 4, fft_len: 8, overlap: 2, ..Default::default() };
        assert_eq!(options.output, StftOutput::Db, "dB is the default");
        let spec = StftSpec { options, auto_interval: true, matrix: true };
        let r = p.analyze(&request(&[ramp], Tool::Stft(spec))).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        let m = &p.matrix_books().next().expect("a matrix book").sheets[0];
        assert_eq!((m.z.long_name.as_str(), m.z.units.as_str()), ("Amplitude", "dB"));
        assert_eq!(m.z.title(), "Amplitude (dB)");
        assert_eq!(m.z.comments, "STFT dB of C");
        assert_eq!((m.rows, m.cols), (5, 4));
        for row in 0..5 {
            for col in 0..4 {
                let want = ws.columns[col + 1].numeric().unwrap()[row];
                assert_eq!(m.value(row, col).to_bits(), want.to_bits(), "row {row}, segment {col}");
            }
        }
        assert!(m.value(0, 3) > 0.0, "the ramp's mean is over 1, so its dB value is positive");
    }

    /// Without the option the result is the worksheet alone; two inputs give one book with two sheets and two heat
    /// maps (T292).
    #[test]
    fn stft_matrix_is_optional_and_per_input() {
        let options =
            StftOptions { window_len: 4, fft_len: 8, overlap: 2, output: StftOutput::Amplitude, ..Default::default() };
        let (mut p, _, _, ramp) = sample();
        let off = StftSpec { options, auto_interval: true, matrix: false };
        let r = p.analyze(&request(&[ramp], Tool::Stft(off))).unwrap();
        assert!(p.matrix_books().next().is_none(), "no matrix book when the option is off");
        assert!(r.new_graph.is_none());

        let (mut p, _, flat, ramp) = sample();
        let on = StftSpec { options, auto_interval: true, matrix: true };
        let r = p.analyze(&request(&[flat, ramp], Tool::Stft(on))).unwrap();
        let books: Vec<_> = p.matrix_books().collect();
        assert_eq!(books.len(), 1);
        assert_eq!(books[0].sheets.len(), 2, "one matrix sheet per input");
        assert_eq!(books[0].long_name, "STFT of B, C", "named after both inputs");
        assert_eq!(books[0].sheets[0].name, "MSheet1");
        assert_eq!(books[0].sheets[1].name, "MSheet2");
        let first = r.new_graph.expect("a heat map");
        assert_eq!(p.graph(first).unwrap().long_name, "STFT of B", "each heat map names its own input");
        assert_eq!(r.more_graphs.len(), 1, "two heat maps");
        let second = r.more_graphs[0];
        assert_eq!(p.graph(second).unwrap().long_name, "STFT of C");
    }

    #[test]
    fn the_hilbert_transform_goes_beside_its_column() {
        let (mut p, book, _, ramp) = sample();
        let r = p.analyze(&request(&[ramp], Tool::Hilbert)).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[0];
        assert_eq!(ws.columns[3].id, r.new_columns[0], "right behind its source column");
        assert_eq!(ws.columns[3].comments, "Hilbert transform of C");
        let h = p.numeric(r.new_columns[0]).unwrap();
        let want = argos_calc::hilbert(&(0..=10).map(f64::from).collect::<Vec<_>>());
        assert_eq!(h, want);
        assert!(r.message.starts_with("Hilbert transform"), "{}", r.message);
    }

    #[test]
    fn peak_baseline_goals_write_origins_columns() {
        // Origin's Create and Subtract Baseline goals on two peaks over a sloped line (analysis-tools 11.5).
        let mut p = Project::new();
        let book = p.add_workbook("");
        let x: Vec<f64> = (0..401).map(|i| i as f64 * 0.05).collect();
        let g = |t: f64, c: f64, w: f64| (-(t - c) * (t - c) / w).exp();
        let y: Vec<f64> = x.iter().map(|&t| 0.2 + 0.01 * t + g(t, 5.0, 0.5) + 0.6 * g(t, 12.0, 0.8)).collect();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y.clone())).unwrap();
        let baseline = ChainBaseline::SecondDerivative { points: 8, method: InterpMethod::Linear };
        let create = Tool::PeakBaseline(PeakBaselineSpec { baseline: baseline.clone(), subtract: false });
        let r = p.analyze(&request(&[b], create)).unwrap();
        let col = p.column(r.new_columns[0]).unwrap();
        assert_eq!((col.long_name.as_str(), col.comments.as_str()), ("Baseline_Data Y1", "Baseline of B"));
        let base = p.numeric(r.new_columns[0]).unwrap().to_vec();
        assert!((base[1] - 0.200_500_000_002_844_2).abs() < 1e-12, "{}", base[1]);
        assert_eq!(r.notes, ["baseline of B through 8 anchor points"]);
        let subtract = Tool::PeakBaseline(PeakBaselineSpec { baseline, subtract: true });
        let r = p.analyze(&request(&[b], subtract)).unwrap();
        let names: Vec<(String, String)> = r
            .new_columns
            .iter()
            .map(|&id| p.column(id).map(|c| (c.long_name.clone(), c.comments.clone())).unwrap())
            .collect();
        assert_eq!(names[0], ("Subtracted_Data Y1".to_string(), "Subtracted from B".to_string()));
        assert_eq!(names[1], ("Baseline_Data Y2".to_string(), "Baseline to Subtract for B".to_string()));
        let sub = p.numeric(r.new_columns[0]).unwrap();
        assert!((sub[100] - (y[100] - base[100])).abs() < 1e-12);
    }

    #[test]
    fn level_crossing_writes_origins_crossing_column_beside_the_input() {
        let (mut p, book, _, ramp) = sample();
        let spec =
            LevelCrossingSpec { level: 4.5, index: CrossingIndex::Nearest, min_gap: 1, deadtime: 1, details: false };
        let r = p.analyze(&request(&[ramp], Tool::LevelCrossing(spec))).unwrap();
        assert!(r.new_sheet.is_none());
        let col = p.column(r.new_columns[0]).unwrap();
        assert_eq!(col.long_name, "CrossingX1");
        assert_eq!(col.comments, "X values of Y= 4.5 Level Crossing of C");
        assert_eq!(col.units, "", "Origin gives the crossings no units");
        assert_eq!(p.numeric(r.new_columns[0]).unwrap(), [4.5]);
        assert_eq!(r.notes, ["C reaches Y = 4.5 once"]);
        // The optional outputs, numbered on: direction, row (counted within rows 7 to 11) and Y.
        let mut req = request(&[ramp], Tool::LevelCrossing(LevelCrossingSpec { level: 8.0, details: true, ..spec }));
        req.rows = RowRange::Rows(7, 11);
        let r = p.analyze(&req).unwrap();
        let names: Vec<&str> = r.new_columns.iter().map(|&id| p.column(id).unwrap().long_name.as_str()).collect();
        assert_eq!(names, ["CrossingX2", "Directions2", "X Indices2", "Y Crossing Values2"]);
        let values: Vec<&[f64]> = r.new_columns.iter().map(|&id| p.numeric(id).unwrap()).collect();
        // 8 is the X of sheet row 9, a point on the level: its own row, the third of the range, direction up.
        assert_eq!(values, [&[8.0][..], &[1.0], &[3.0], &[8.0]]);
        // No crossing: Origin still adds the empty column.
        let r = p.analyze(&request(&[ramp], Tool::LevelCrossing(LevelCrossingSpec { level: -3.0, ..spec }))).unwrap();
        assert_eq!(p.column(r.new_columns[0]).unwrap().long_name, "CrossingX3");
        assert!(p.numeric(r.new_columns[0]).unwrap().is_empty());
        // On a new sheet the crossings go as they are, without the X of the input.
        let r = p.analyze_to(&request(&[ramp], Tool::LevelCrossing(spec)), &OutputTarget::NewSheet).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(ws.columns.len(), 1);
        assert_eq!(ws.columns[0].numeric().unwrap(), [4.5]);
    }

    fn ranges(list: &[(f64, f64)], end_point_baseline: bool) -> Tool {
        Tool::IntegrateRanges(IntegrateRangesSpec {
            ranges: list.iter().map(|&(a, b)| RowRange::XBetween(a, b)).collect(),
            end_point_baseline,
        })
    }

    #[test]
    fn cv_charge_gives_each_sweep_and_the_totals() {
        let mut p = Project::new();
        let book = p.add_workbook("cv");
        let e = vec![0.0, 0.25, 0.5, 0.75, 1.0, 0.75, 0.5, 0.25, 0.0];
        let i = vec![2.0, 2.0, 2.0, 2.0, 2.0, -1.0, -1.0, -1.0, -1.0];
        p.add_column(book, 0, Designation::X, ColumnData::numeric(e)).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(i)).unwrap();
        if let Some(c) = p.column_mut(y) {
            c.units = "A".into();
        }
        let spec = CvChargeSpec { scan_rate: 0.1, end_point_baseline: false };
        let r = p.analyze(&request(&[y], Tool::CvCharge(spec))).unwrap();
        let t = r.table.as_ref().unwrap();
        assert_eq!(t.rows.len(), 4, "two sweeps and two totals");
        assert!(t.rows[0].0.ends_with("sweep 1 (anodic)"), "{}", t.rows[0].0);
        assert!(t.rows[1].0.ends_with("sweep 2 (cathodic)"), "{}", t.rows[1].0);
        let col = |name: &str| t.headers.iter().position(|h| h == name).unwrap();
        assert!((t.rows[0].1[col("Charge")] - 20.0).abs() < 1e-12);
        assert_eq!((t.rows[0].1[col("First row")], t.rows[0].1[col("Last row")]), (1.0, 5.0));
        assert_eq!(t.unit(0, col("Charge")), "C");
        assert!((t.rows[2].1[col("Charge")] - 20.0).abs() < 1e-12, "all anodic sweeps");
        let bad = CvChargeSpec { scan_rate: 0.0, end_point_baseline: false };
        assert!(p.analyze(&request(&[y], Tool::CvCharge(bad))).is_err());
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert!(rs.name.starts_with("CVCharge"), "{}", rs.name);
    }

    #[test]
    fn several_ranges_give_one_table_row_each_per_column() {
        let (mut p, book, flat, ramp) = sample();
        let r = p.analyze(&request(&[flat, ramp], ranges(&[(0.0, 4.0), (4.0, 10.0)], false))).unwrap();
        let t = r.table.as_ref().unwrap();
        assert_eq!(t.rows.len(), 4);
        assert_eq!(t.rows[0].0, "B: Current, Scan 1, range 1");
        assert_eq!(t.rows[3].0, "C: Current, Scan 2, range 2");
        let col = |name: &str| t.headers.iter().position(|h| h == name).unwrap();
        let area: Vec<f64> = t.rows.iter().map(|r| r.1[col("Area")]).collect();
        assert_eq!(area, [8.0, 12.0, 8.0, 42.0]);
        assert_eq!(t.rows[3].1[col("First row")], 5.0);
        assert_eq!(t.rows[3].1[col("Last row")], 11.0);
        assert_eq!(t.rows[3].1[col("Peak X")], 10.0);
        assert_eq!(t.rows[3].1[col("Peak height")], 10.0);
        assert_eq!(t.unit(0, col("Area")), "C");
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(rs.name, "Integrate1");
        assert_eq!(rs.columns[0].text().unwrap().len(), 4);
        assert!(r.new_columns.len() > 4 && p.workbook(book).unwrap().sheets[0].columns.len() == 3);
    }

    /// First row and Last row are worksheet rows, also when a missing value sits inside the range
    /// or at its start.
    #[test]
    fn range_rows_are_worksheet_rows_with_missing_values() {
        let (mut p, _, _, ramp) = sample();
        let col = p.column_mut(ramp).unwrap();
        let mut y: Vec<f64> = (0..=10).map(f64::from).collect();
        y[3] = f64::NAN; // row 4
        y[4] = f64::NAN; // row 5
        col.data = ColumnData::numeric(y);
        let rows = |tool: Tool, p: &mut Project| {
            let t = p.analyze(&request(&[ramp], tool)).unwrap().table.unwrap();
            (t.rows[0].1[0], t.rows[0].1[1])
        };
        let by_rows = |a, b| {
            Tool::IntegrateRanges(IntegrateRangesSpec { ranges: vec![RowRange::Rows(a, b)], end_point_baseline: false })
        };
        assert_eq!(rows(by_rows(1, 5), &mut p), (1.0, 3.0), "the range ends in missing values");
        assert_eq!(rows(by_rows(4, 8), &mut p), (6.0, 8.0), "the range starts in missing values");
        assert_eq!(rows(by_rows(1, 8), &mut p), (1.0, 8.0), "a gap in the middle changes nothing");
        assert_eq!(rows(ranges(&[(0.0, 7.0)], false), &mut p), (1.0, 8.0));
    }

    #[test]
    fn ranges_report_absolute_area_and_honour_the_baseline() {
        let (mut p, _, _, ramp) = sample();
        // y = x - 5 over 0..10 has equal positive and negative parts.
        let col = p.column_mut(ramp).unwrap();
        col.data = ColumnData::numeric((0..=10).map(|i| f64::from(i) - 5.0).collect());
        let r = p.analyze(&request(&[ramp], ranges(&[(0.0, 10.0), (5.0, 10.0)], false))).unwrap();
        let t = r.table.unwrap();
        let (area, abs) =
            (t.headers.iter().position(|h| h == "Area"), t.headers.iter().position(|h| h == "Absolute area"));
        let (area, abs) = (area.unwrap(), abs.unwrap());
        assert_eq!(t.rows[0].1[area], 0.0);
        assert_eq!(t.rows[0].1[abs], 25.0);
        assert_eq!(t.rows[1].1[area], 12.5);
        let r = p.analyze(&request(&[ramp], ranges(&[(0.0, 10.0)], true))).unwrap();
        assert_eq!(r.table.unwrap().rows[0].1[area], 0.0, "a straight line minus itself");
    }

    #[test]
    fn range_lists_respect_the_row_range_and_refuse_bad_input() {
        let (mut p, _, _, ramp) = sample();
        // Row ranges, cut to the request's rows 3..=9 (x = 2..8).
        let tool = Tool::IntegrateRanges(IntegrateRangesSpec {
            ranges: vec![RowRange::Rows(1, 5), RowRange::XBetween(6.0, 20.0)],
            end_point_baseline: false,
        });
        let r = p.analyze(&Request { columns: vec![ramp], rows: RowRange::Rows(3, 9), tool }).unwrap();
        let t = r.table.unwrap();
        assert_eq!(t.rows[0].1[4], 6.0, "rows 3 to 5, x = 2..4");
        assert_eq!(t.rows[1].1[4], 14.0, "x = 6..8, the end of the chosen rows");
        let before = p.clone();
        for (tool, why) in [
            (Tool::IntegrateRanges(IntegrateRangesSpec { ranges: vec![], end_point_baseline: false }), "no ranges"),
            (ranges(&[(20.0, 30.0)], false), "no row inside the interval"),
            (ranges(&[(4.2, 4.4)], false), "one point only"),
        ] {
            assert!(p.analyze(&request(&[ramp], tool)).is_err(), "{why}");
            assert_eq!(p, before, "{why}");
        }
    }

    /// Two Gauss peaks on a slope, in a sheet with X in s and Y in A.
    fn two_peaks() -> (Project, WindowId, ColumnId) {
        let mut p = Project::new();
        let book = p.add_workbook("peaks");
        let x: Vec<f64> = (0..400).map(|i| i as f64 * 0.05).collect();
        let y: Vec<f64> = x
            .iter()
            .map(|&x| {
                0.1 + 0.01 * x
                    + (-(x - 6.0).powi(2) / (2.0 * 0.4 * 0.4)).exp()
                    + 0.6 * (-(x - 13.0).powi(2) / (2.0 * 0.5 * 0.5)).exp()
            })
            .collect();
        let xc = p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
        let yc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
        p.column_mut(xc).unwrap().units = "s".into();
        p.column_mut(yc).unwrap().units = "A".into();
        (p, book, yc)
    }

    fn chain(integrate: bool, fit: Option<PeakFitSpec>) -> Tool {
        Tool::PeakChain(PeakChainSpec {
            integral: IntegralSpec::default(),
            centers: Vec::new(),
            regions: Vec::new(),
            chain: ChainOptions {
                baseline: ChainBaseline::AutoMinima(4),
                find: FindOptions { filter: PeakFilter::Height(0.3), ..FindOptions::default() },
                limits: LimitMode::Baseline,
            },
            integrate,
            fit,
        })
    }

    #[test]
    fn peak_chain_gives_a_row_per_peak_with_area_in_origins_sheets() {
        let (mut p, book, y) = two_peaks();
        let r = p.analyze(&request(&[y], chain(true, None))).unwrap();
        let t = r.table.unwrap();
        assert_eq!(t.rows.len(), 2);
        assert_eq!(t.headers[3], "Area");
        let exact = 0.4 * (2.0 * std::f64::consts::PI).sqrt();
        assert!((t.rows[0].1[3] - exact).abs() < 0.02 * exact, "{}", t.rows[0].1[3]);
        assert!((t.rows[0].1[1] - 6.0).abs() < 1e-9);
        assert_eq!(t.unit(0, 3), "C");
        // Area % is of the whole corrected curve (Origin's AreaIntgP): the two peaks hold nearly all of it.
        assert!((t.rows[0].1[4] + t.rows[1].1[4] - 100.0).abs() < 1.0);
        // Origin's Integrate goal: three sheets, no baseline column beside the data (T333).
        let ws = &p.workbook(book).unwrap().sheets;
        let names: Vec<&str> = ws.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Sheet1", "Integration_Result1", "Integrated_Curve_Data1", "Plot_Data1"]);
        assert_eq!((r.new_sheet, r.more_sheets.as_slice()), (Some(1), &[2, 3][..]));
        assert_eq!(ws[0].columns.len(), 2, "nothing beside the source");
        assert_eq!(r.new_columns.len(), 9 + 4 + 6);
        assert!(r.message.contains("results in sheets Integration_Result1, Integrated_Curve_Data1, Plot_Data1"));
        let area = ws[1].columns[1].numeric().unwrap();
        assert_eq!(area, [t.rows[0].1[3], t.rows[1].1[3]]);
        assert_eq!(ws[1].columns[1].units, "C");
        // The running area of each peak ends at its area.
        for (k, a) in area.iter().enumerate() {
            let running = ws[2].columns[2 * k + 1].numeric().unwrap();
            assert_eq!(running[0], 0.0);
            assert!((running[running.len() - 1] - a).abs() < 1e-12, "{running:?}");
        }
        // Not a constant baseline: every row of it.
        assert_eq!(ws[3].columns[0].numeric().unwrap().len(), 400);
    }

    /// T333: the Integrate goal on the data Origin 2016 was measured on (analysis-tools 11.8,
    /// `re-workspace/scratch/baseline-als/i4.out`): the sheets' names, columns, comments and the
    /// numbers that hold for any placing of the outer limits (the limits themselves are checked against
    /// Origin by suite `peakrules_int`, analysis-tools 11.8).
    #[test]
    fn the_integrate_goal_writes_origins_three_sheets() {
        let mut p = Project::new();
        let book = p.add_workbook("Book1");
        let x: Vec<f64> = (0..=400).map(|i| f64::from(i) * 0.05).collect();
        let g = |v: f64, c: f64, w: f64| (-(v - c) * (v - c) / w).exp();
        let y: Vec<f64> = x.iter().map(|&v| 0.2 + 0.01 * v + g(v, 6.0, 0.5) + 0.6 * g(v, 14.0, 0.8)).collect();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
        let yc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
        let tool = Tool::PeakChain(PeakChainSpec {
            chain: ChainOptions {
                baseline: ChainBaseline::ConstantStat(BaselineStat::Minimum),
                ..ChainOptions::default()
            },
            integrate: true,
            fit: None,
            centers: Vec::new(),
            regions: Vec::new(),
            integral: IntegralSpec::default(),
        });
        p.analyze(&request(&[yc], tool)).unwrap();
        let ws = &p.workbook(book).unwrap().sheets;
        let labels = |s: &Worksheet| -> Vec<(String, String)> {
            s.columns.iter().map(|c| (c.long_name.clone(), c.comments.clone())).collect()
        };
        let r = "Integral Result of B".to_string();
        let want: Vec<(String, String)> =
            ["Index", "Area", "AreaIntgP(%)", "Row Index", "Beginning X", "Ending X", "FWHM", "", "Height"]
                .iter()
                .map(|n| (n.to_string(), r.clone()))
                .collect();
        assert_eq!(labels(&ws[1]), want);
        let col = |s: usize, c: usize| ws[s].columns[c].numeric().unwrap().to_vec();
        assert_eq!(col(1, 0), [1.0, 2.0]);
        assert_eq!(col(1, 3), [121.0, 281.0]);
        assert_eq!(col(1, 7), [6.0, 14.0]);
        assert!((col(1, 6)[0] - 1.2293837269072796).abs() < 1e-9 && (col(1, 6)[1] - 1.7530051641392124).abs() < 1e-9);
        assert!((col(1, 8)[0] - 1.06).abs() < 1e-12 && (col(1, 8)[1] - 0.74).abs() < 1e-12);
        assert_eq!(col(1, 5)[0], col(1, 4)[1], "the valley is the limit between the peaks");
        assert!((col(1, 5)[0] - 7.8).abs() < 1e-12);
        let pair = |a: &str| [("X".to_string(), a.to_string()), ("Y".to_string(), a.to_string())];
        let mut curves = pair("Peak1 of B").to_vec();
        curves.extend(pair("Peak2 of B"));
        assert_eq!(labels(&ws[2]), curves);
        assert_eq!(ws[2].columns[0].designation, Designation::X);
        let mut plot = pair("Baseline of B").to_vec();
        plot.extend(pair("Peak Centers of B"));
        plot.extend(pair("Base Markers of B"));
        assert_eq!(labels(&ws[3]), plot);
        // Origin: the constant baseline as two points at the ends, the centres on the data, the limits on the data.
        assert_eq!((col(3, 0), col(3, 1)), (vec![0.0, 20.0], vec![0.2, 0.2]));
        assert_eq!(col(3, 2), [6.0, 14.0]);
        assert!((col(3, 3)[0] - 1.26).abs() < 1e-12 && (col(3, 3)[1] - 0.94).abs() < 1e-12, "{:?}", col(3, 3));
        let (mx, my) = (col(3, 4), col(3, 5));
        assert_eq!(mx.len(), 4);
        assert!((mx[1] - 7.8).abs() < 1e-12 && (my[1] - 0.279_533_810_679_324_5).abs() < 1e-12, "{mx:?} {my:?}");
        assert_eq!((mx[2], my[2]), (mx[1], my[1]));
    }

    #[test]
    fn peak_chain_fit_reports_each_peak() {
        let (mut p, _, y) = two_peaks();
        let fit = PeakFitSpec::of(PeakShape::Gauss, FitBaseline::Linear);
        let r = p.analyze(&request(&[y], chain(true, Some(fit)))).unwrap();
        let t = r.table.unwrap();
        let h = |n: &str| t.headers.iter().position(|h| h == n).unwrap();
        assert!((t.rows[0].1[h("Fit center")] - 6.0).abs() < 1e-4);
        assert!((t.rows[1].1[h("Fit center")] - 13.0).abs() < 1e-4);
        assert!((t.rows[0].1[h("Fit FWHM")] - 0.4 * 2.354_820).abs() < 1e-3);
        let exact = 0.4 * (2.0 * std::f64::consts::PI).sqrt();
        assert!((t.rows[0].1[h("Fit area")] - exact).abs() < 1e-3);
        assert!((t.rows[0].1[h("Fit area %")] + t.rows[1].1[h("Fit area %")] - 100.0).abs() < 1e-9);
        assert_eq!(r.notes.len(), 1);
        assert!(r.notes[0].contains("R^2"));
    }

    /// T352: piecewise peak fitting. Two peaks on different background levels: each region has its
    /// own constant baseline, so both heights are right; one baseline for the whole curve is not.
    #[test]
    fn piecewise_regions_have_their_own_baseline_and_peaks() {
        let mut p = Project::new();
        let book = p.add_workbook("Book1");
        let x: Vec<f64> = (0..401).map(|i| f64::from(i) * 0.05).collect();
        let g = |v: f64, c: f64| (-(v - c) * (v - c) / 0.5).exp();
        let y: Vec<f64> = x.iter().map(|&v| if v < 10.0 { 0.2 + g(v, 5.0) } else { 1.0 + 0.5 * g(v, 15.0) }).collect();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
        let yc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
        let tool = |regions: Vec<(f64, f64)>| {
            Tool::PeakChain(PeakChainSpec {
                chain: ChainOptions {
                    baseline: ChainBaseline::ConstantStat(BaselineStat::Minimum),
                    ..ChainOptions::default()
                },
                integrate: true,
                fit: None,
                centers: Vec::new(),
                regions,
                integral: IntegralSpec::default(),
            })
        };
        let r = p.analyze(&request(&[yc], tool(vec![(0.0, 9.95), (10.0, 20.0)]))).unwrap();
        let t = r.table.unwrap();
        assert_eq!(t.rows.len(), 2, "{:?}", t.rows);
        let h = |n: &str| t.headers.iter().position(|h| h == n).unwrap();
        assert!(t.rows[0].0.contains("region 1") && t.rows[1].0.contains("region 2"), "{:?}", t.rows);
        assert!((t.rows[0].1[h("Height")] - 1.0).abs() < 1e-6, "{:?}", t.rows[0]);
        assert!((t.rows[1].1[h("Height")] - 0.5).abs() < 1e-6, "{:?}", t.rows[1]);
        assert_eq!(t.rows[1].1[h("Row")], 301.0, "rows are the sheet's");
        assert!(r.notes.iter().any(|n| n.contains("2 regions")), "{:?}", r.notes);
        let bad = p.analyze(&request(&[yc], tool(vec![(30.0, 40.0)]))).unwrap_err().to_string();
        assert!(bad.contains("holds no rows"), "{bad}");
    }

    #[test]
    fn multiple_peak_fit_starts_at_the_given_centres() {
        // Multiple Peak Fit: no baseline, Gauss peaks with a constant y0, the centres picked a
        // little off the true ones. The sloped background is taken up by y0 only, so the fitted
        // centres are close, not exact.
        let (mut p, book, y) = two_peaks();
        let tool = Tool::PeakChain(PeakChainSpec {
            chain: ChainOptions { baseline: ChainBaseline::None, ..ChainOptions::default() },
            integrate: false,
            fit: Some(PeakFitSpec::of(PeakShape::Gauss, FitBaseline::Constant)),
            integral: IntegralSpec::default(),
            centers: vec![12.8, 6.1],
            regions: Vec::new(),
        });
        let r = p.analyze(&request(&[y], tool)).unwrap();
        let t = r.table.unwrap();
        assert_eq!(t.rows.len(), 2, "one row per picked centre, in X order");
        let h = |n: &str| t.headers.iter().position(|h| h == n).unwrap();
        assert!((t.rows[0].1[h("Fit center")] - 6.0).abs() < 0.05, "{}", t.rows[0].1[h("Fit center")]);
        assert!((t.rows[1].1[h("Fit center")] - 13.0).abs() < 0.05);
        // The found centre is the picked point, and only the fit column goes beside the data.
        assert!((t.rows[0].1[1] - 6.1).abs() < 1e-9);
        let ws = &p.workbook(book).unwrap().sheets;
        assert_eq!(ws[0].columns.len(), 3, "the fit curve beside the source, no baseline column");
        assert!(ws[0].columns[2].long_name.starts_with("Peak fit of"));
    }

    #[test]
    fn peak_curves_add_a_column_per_fitted_peak_on_the_baseline() {
        let (mut p, book, y) = two_peaks();
        let fit = PeakFitSpec { peak_curves: true, ..PeakFitSpec::of(PeakShape::Gauss, FitBaseline::Linear) };
        let tool = Tool::PeakChain(PeakChainSpec {
            chain: ChainOptions { baseline: ChainBaseline::None, ..ChainOptions::default() },
            integrate: false,
            fit: Some(fit),
            integral: IntegralSpec::default(),
            centers: vec![6.0, 13.0],
            regions: Vec::new(),
        });
        p.analyze(&request(&[y], tool)).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[0];
        let names: Vec<&str> = ws.columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names[2..], ["Peak fit of B", "Peak 1 of B", "Peak 2 of B"][..], "{names:?}");
        // Peak 1 tops out near x = 6 at its baseline (0.1 + 0.06) plus its height 1.
        let col = |i: usize| ws.columns[i].numeric().unwrap().to_vec();
        let (fit, p1, p2) = (col(2), col(3), col(4));
        let x: Vec<f64> = ws.columns[0].numeric().unwrap().to_vec();
        // Each peak column carries the baseline once, so the two peaks less the fit is the
        // baseline y0 + m x: a straight line.
        let base: Vec<f64> = (0..x.len()).map(|i| p1[i] + p2[i] - fit[i]).collect();
        let slope = (base[300] - base[0]) / (x[300] - x[0]);
        for i in (0..x.len()).step_by(37) {
            assert!((base[i] - (base[0] + slope * (x[i] - x[0]))).abs() < 1e-9);
        }
        let i6 = x.iter().position(|v| (*v - 6.0).abs() < 1e-9).unwrap();
        assert!((p1[i6] - 1.16).abs() < 1e-3, "{}", p1[i6]);
    }

    #[test]
    fn peak_chain_voigt_fit_of_gauss_peaks_gives_their_center_width_and_area() {
        // Gaussian peaks: the Voigt's Lorentzian width goes to its bound 0 and the Voigt FWHM
        // (0.5346 wL + sqrt(0.2166 wL^2 + wG^2)) is the Gaussian one.
        let (mut p, _, y) = two_peaks();
        let fit = PeakFitSpec::of(PeakShape::Voigt, FitBaseline::Linear);
        let r = p.analyze(&request(&[y], chain(true, Some(fit)))).unwrap();
        let t = r.table.unwrap();
        let h = |n: &str| t.headers.iter().position(|h| h == n).unwrap();
        assert!((t.rows[0].1[h("Fit center")] - 6.0).abs() < 1e-4);
        assert!((t.rows[1].1[h("Fit center")] - 13.0).abs() < 1e-4);
        assert!((t.rows[0].1[h("Fit FWHM")] - 0.4 * 2.354_820).abs() < 1e-3, "{}", t.rows[0].1[h("Fit FWHM")]);
        let exact = 0.4 * (2.0 * std::f64::consts::PI).sqrt();
        assert!((t.rows[0].1[h("Fit area")] - exact).abs() < 1e-3);
        assert!((t.rows[0].1[h("Fit height")] - 1.0).abs() < 1e-3, "{}", t.rows[0].1[h("Fit height")]);
        assert!(r.notes[0].contains("Voigt fit of 2 peaks"), "{}", r.notes[0]);
    }

    #[test]
    fn peak_chain_fit_takes_a_function_per_peak() {
        // Peak 1 Gauss, peak 2 (beyond the list) the spec's Voigt: the note and the parameters
        // follow each peak's function, and both Gaussian peaks keep their centre and area.
        let (mut p, _, y) = two_peaks();
        let fit =
            PeakFitSpec { shapes: vec![PeakShape::Gauss], ..PeakFitSpec::of(PeakShape::Voigt, FitBaseline::Linear) };
        assert_eq!(fit.shapes_for(3), [PeakShape::Gauss, PeakShape::Voigt, PeakShape::Voigt]);
        let r = p.analyze(&request(&[y], chain(true, Some(fit)))).unwrap();
        let t = r.table.unwrap();
        let h = |n: &str| t.headers.iter().position(|h| h == n).unwrap();
        assert!(r.notes[0].contains("Gauss+Voigt fit of 2 peaks"), "{}", r.notes[0]);
        assert!((t.rows[0].1[h("Fit center")] - 6.0).abs() < 1e-4);
        assert!((t.rows[1].1[h("Fit center")] - 13.0).abs() < 1e-4);
        let exact = 0.6 * 0.5 * (2.0 * std::f64::consts::PI).sqrt();
        assert!((t.rows[1].1[h("Fit area")] - exact).abs() < 1e-3, "{}", t.rows[1].1[h("Fit area")]);
    }

    /// T328: End Points Weighted through the Create Baseline goal on Origin's smooth test curve: the
    /// baseline passes through the data on rows 5..44 and 355..393 and is straight between them.
    #[test]
    fn end_points_weighted_baseline_goes_through_origins_rows() {
        let mut p = Project::new();
        let book = p.add_workbook("Book1");
        let x: Vec<f64> = (0..=400).map(|i| f64::from(i) * 0.05).collect();
        let y: Vec<f64> =
            x.iter().map(|&v| 0.2 + 0.01 * v + 0.002 * v * v + 0.5 * (-(v - 10.0).powi(2)).exp()).collect();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(x.clone())).unwrap();
        let yc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y.clone())).unwrap();
        let tool = Tool::PeakBaseline(PeakBaselineSpec {
            baseline: ChainBaseline::EndPointsWeighted { end_percent: 12.0 },
            subtract: false,
        });
        let r = p.analyze(&request(&[yc], tool)).unwrap();
        let base = p.numeric(r.new_columns[0]).unwrap().to_vec();
        for i in (5..=44).chain(355..=393) {
            assert!((base[i] - y[i]).abs() < 1e-12, "row {i}");
        }
        let line = |v: f64| y[44] + (y[355] - y[44]) * (v - x[44]) / (x[355] - x[44]);
        assert!((base[200] - line(x[200])).abs() < 1e-12);
        assert!(r.notes.iter().any(|n| n.contains("79 anchor points of the end stretches")), "{:?}", r.notes);
    }

    /// Two Gaussian peaks on their own Shirley background (0.3 of the area below each X) over 2: X is a
    /// binding energy, 401 rows from 280. T781.
    fn xps_spectrum() -> (Project, ColumnId, Vec<f64>) {
        let mut p = Project::new();
        let book = p.add_workbook("Book1");
        let x: Vec<f64> = (0..=400).map(|i| 280.0 + f64::from(i) * 0.05).collect();
        let peaks: Vec<f64> = x
            .iter()
            .map(|&v| 10.0 * (-(v - 288.0).powi(2) / 0.5).exp() + 4.0 * (-(v - 293.0).powi(2) / 0.72).exp())
            .collect();
        let mut background = vec![2.0; 401];
        for i in 1..401 {
            background[i] = background[i - 1] + 0.3 * 0.025 * (peaks[i] + peaks[i - 1]);
        }
        let y = peaks.iter().zip(&background).map(|(a, b)| a + b).collect();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
        (p, y, background)
    }

    #[test]
    fn xps_baselines_are_made_subtracted_and_fitted_over() {
        let shirley = |snap, range| {
            ChainBaseline::Xps(XpsOptions {
                method: XpsMethod::Shirley { final_height: None },
                range,
                start: XpsStart::Auto,
                snap,
            })
        };
        let all = XpsRange::Rows(None, None);
        // Create Baseline as Origin writes it: from 0, without the Final Height.
        let (mut p, y, background) = xps_spectrum();
        let goal = |baseline, subtract| Tool::PeakBaseline(PeakBaselineSpec { baseline, subtract });
        let r = p.analyze(&request(&[y], goal(shirley(false, all), false))).unwrap();
        let base = p.numeric(r.new_columns[0]).unwrap().to_vec();
        assert!((0..401).all(|i| (base[i] - (background[i] - 2.0)).abs() < 1e-8), "{}", base[400]);
        assert!(r.notes[0].contains("Shirley") && r.notes[0].contains("Final Height 2 at X = 280"), "{:?}", r.notes);
        // Rows are the sheet's, also when the analysis starts further down.
        let mut later = request(&[y], goal(shirley(true, XpsRange::Rows(Some(101), None)), false));
        later.rows = RowRange::Rows(51, 401);
        let r = p.analyze(&later).unwrap();
        assert!(r.notes[0].contains("at X = 285"), "{:?}", r.notes);
        // The fit: the peaks on the data less the baseline, the fitted curve back on the data.
        let (mut p, y, _) = xps_spectrum();
        let data = p.numeric(y).unwrap().to_vec();
        for snap in [true, false] {
            let r = p
                .analyze(&request(
                    &[y],
                    Tool::PeakChain(PeakChainSpec {
                        centers: Vec::new(),
                        integral: IntegralSpec::default(),
                        regions: Vec::new(),
                        chain: ChainOptions {
                            baseline: shirley(snap, all),
                            find: FindOptions { filter: PeakFilter::Number(2), ..FindOptions::default() },
                            ..ChainOptions::default()
                        },
                        integrate: false,
                        fit: Some(PeakFitSpec::of(PeakShape::Gauss, FitBaseline::Constant)),
                    }),
                ))
                .unwrap();
            let t = r.table.unwrap();
            let h = |n: &str| t.headers.iter().position(|h| h == n).unwrap();
            assert!((t.rows[0].1[h("Fit height")] - 10.0).abs() < 1e-4, "{}", t.rows[0].1[h("Fit height")]);
            assert!((t.rows[1].1[h("Fit height")] - 4.0).abs() < 1e-4, "{}", t.rows[1].1[h("Fit height")]);
            let fit = r.new_columns.iter().find_map(|&c| {
                let col = p.column(c).unwrap();
                col.long_name.starts_with("Peak fit").then(|| col.numeric().unwrap().to_vec())
            });
            assert!(fit.unwrap().iter().zip(&data).all(|(a, b)| (a - b).abs() < 1e-4));
        }
        // A refusal gives the reason and changes nothing.
        let before = p.clone();
        let few = goal(shirley(false, XpsRange::Rows(Some(401), None)), true);
        assert!(
            matches!(p.analyze(&request(&[y], few)), Err(AnalysisError::BadOption(m)) if m.contains("three points"))
        );
        assert_eq!(p, before);
    }

    #[test]
    fn min_max_is_for_finding_and_integrating_peaks() {
        let (mut p, y, _) = xps_spectrum();
        let find = |integrate, fit| {
            Tool::PeakChain(PeakChainSpec {
                centers: Vec::new(),
                integral: IntegralSpec::default(),
                regions: Vec::new(),
                chain: ChainOptions {
                    baseline: ChainBaseline::MinMax,
                    find: FindOptions {
                        direction: PeakDirection::Both,
                        filter: PeakFilter::Number(1),
                        ..FindOptions::default()
                    },
                    ..ChainOptions::default()
                },
                integrate,
                fit,
            })
        };
        let fit = PeakFitSpec::of(PeakShape::Gauss, FitBaseline::Constant);
        assert!(
            matches!(p.analyze(&request(&[y], find(true, Some(fit)))), Err(AnalysisError::BadOption(m)) if m.contains("Min&Max"))
        );
        let goal = Tool::PeakBaseline(PeakBaselineSpec { baseline: ChainBaseline::MinMax, subtract: false });
        assert!(p.analyze(&request(&[y], goal)).is_err());
        let r = p.analyze(&request(&[y], find(false, None))).unwrap();
        let names: Vec<String> = r.new_columns.iter().map(|&c| p.column(c).unwrap().long_name.clone()).collect();
        assert_eq!(names[..2], ["Baseline of B", "Baseline of B (negative peaks)"][..], "{names:?}");
        let t = r.table.unwrap();
        assert!(t.rows[0].1[2] > 0.0 && t.rows[1].1[2] < 0.0, "{:?}", t.rows);
        // Integrated, each peak's running area ends at its own area, and both levels are in Plot_Data.
        let beside = |p: &Project| p.workbooks().next().unwrap().sheets[0].columns.len();
        let before = beside(&p);
        let r = p.analyze(&request(&[y], find(true, None))).unwrap();
        assert_eq!(beside(&p), before, "no column beside the data");
        let t = r.table.unwrap();
        let sheets = &p.workbooks().next().unwrap().sheets;
        let sheet = |name: &str| &sheets.iter().find(|s| s.name == name).unwrap().columns;
        let curves = sheet("Integrated_Curve_Data1");
        for (k, row) in t.rows.iter().enumerate() {
            let (height, area) = (row.1[2], row.1[3]);
            let end = *curves[2 * k + 1].numeric().unwrap().last().unwrap();
            assert!(area * height > 0.0 && (end - area).abs() < 1e-9 * area.abs(), "{height} {area} {end}");
        }
        let plot = sheet("Plot_Data1");
        let data = p.numeric(y).unwrap();
        let (lo, hi) = data.iter().fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        assert_eq!(plot[1].numeric().unwrap(), [lo, lo]);
        assert_eq!(plot[3].numeric().unwrap(), [hi, hi]);
        assert_eq!(plot[3].comments, "Baseline of the negative peaks of B");
    }

    #[test]
    fn peak_chain_errors_change_nothing() {
        let (mut p, _, y) = two_peaks();
        let before = p.clone();
        let none = Tool::PeakChain(PeakChainSpec {
            integral: IntegralSpec::default(),
            centers: Vec::new(),
            regions: Vec::new(),
            chain: ChainOptions {
                find: FindOptions { filter: PeakFilter::Height(50.0), ..FindOptions::default() },
                ..ChainOptions::default()
            },
            integrate: true,
            fit: None,
        });
        assert!(matches!(p.analyze(&request(&[y], none)), Err(AnalysisError::BadOption(m)) if m.contains("no peaks")));
        let bad = Tool::PeakChain(PeakChainSpec {
            integral: IntegralSpec::default(),
            centers: Vec::new(),
            regions: Vec::new(),
            chain: ChainOptions {
                baseline: ChainBaseline::Anchors(vec![(1.0, 0.0)], InterpMethod::Linear),
                ..ChainOptions::default()
            },
            integrate: false,
            fit: None,
        });
        assert!(p.analyze(&request(&[y], bad)).is_err());
        assert_eq!(p, before);
    }

    #[test]
    fn peak_chain_survives_a_missing_end_point_and_refuses_unsorted_x() {
        let (mut p, book, y) = two_peaks();
        let xcol = p.workbook(book).unwrap().sheets[0].columns[0].id;
        let y0 = p.column_mut(y).unwrap().numeric_mut().unwrap();
        y0[0] = f64::NAN;
        y0[120] = f64::NAN; // inside the first peak
        let end = Tool::PeakChain(PeakChainSpec {
            integral: IntegralSpec::default(),
            centers: Vec::new(),
            regions: Vec::new(),
            chain: ChainOptions {
                baseline: ChainBaseline::EndPoints,
                find: FindOptions { filter: PeakFilter::Height(0.3), ..FindOptions::default() },
                ..ChainOptions::default()
            },
            integrate: true,
            fit: Some(PeakFitSpec::of(PeakShape::Gauss, FitBaseline::Linear)),
        });
        let t = p.analyze(&request(&[y], end.clone())).unwrap().table.unwrap();
        assert_eq!(t.rows.len(), 2);
        for r in &t.rows {
            assert!(r.1.iter().all(|v| v.is_finite()), "{:?}", r.1);
        }
        // Area % is of the whole corrected curve; Origin's limits leave the far tails out.
        let held = t.rows[0].1[4] + t.rows[1].1[4];
        assert!(held > 99.0 && held < 100.01, "{held}");
        // Unsorted X: refused, nothing changes.
        let mut q = p.clone();
        q.column_mut(xcol).unwrap().numeric_mut().unwrap().swap(10, 300);
        let snapshot = q.clone();
        assert!(matches!(q.analyze(&request(&[y], end)), Err(AnalysisError::BadOption(m)) if m.contains("not sorted")));
        assert_eq!(q, snapshot);
    }

    #[test]
    fn a_big_result_table_is_built_in_linear_time() {
        let mut t = ResultTable::new(&["a"]);
        for i in 0..50_000 {
            t.push_row(format!("r{i}"), vec![i as f64], vec![if i == 40_000 { "s".into() } else { "A".into() }]);
        }
        assert_eq!(t.units, vec![String::new()], "mixed units give an empty shared unit");
        let mut u = ResultTable::new(&["a"]);
        u.push_row("r".into(), vec![1.0], vec!["A".into()]);
        u.push_row("r".into(), vec![2.0], vec!["A".into()]);
        assert_eq!(u.units, vec!["A".to_string()]);
    }
}
