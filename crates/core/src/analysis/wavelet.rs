//! The discrete wavelet tools of `Project::analyze` (Analysis > Signal Processing > Wavelet: Decompose,
//! Reconstruction, Denoise, Smooth; T96, analysis-tools.md 19). The numbers come from
//! `argos_calc::wavelet`; this file reads the inputs and names the result columns as Origin does
//! (`DWT_CA1`, `DWT_CD1`, `IDWT_Result1`, `Denoised Y1`, `WT Smooth Y1`, with Origin's comments).
//! The columns go in the result sheet, as for the other signal tools.

use super::*;
use crate::cwt_outputs::CwtOutputs;
use crate::matrix::MatrixSheet;
use argos_calc::wavelet as wt;
use argos_calc::{CwtWavelet, Wavelet, WaveletExtension};

/// What [`Tool::WaveletDecompose`] does (Origin's `dwt`, measured; 19.2): one level of the transform
/// of each input, the approximation and the detail coefficients in two new columns.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WaveletDecomposeSpec {
    pub wavelet: Wavelet,
    pub extension: WaveletExtension,
}

/// What [`Tool::WaveletMultiScale`] does (Origin's `mdwt`, 19.9): `level` levels of the transform of each input,
/// the approximation of the last level and the details, in Origin's report order (coarsest first).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultiScaleSpec {
    pub wavelet: Wavelet,
    pub extension: WaveletExtension,
    pub level: usize,
}

impl Default for MultiScaleSpec {
    fn default() -> Self {
        MultiScaleSpec { wavelet: Wavelet::Haar, extension: WaveletExtension::Periodic, level: 1 }
    }
}

/// What [`Tool::WaveletReconstruct`] does (Origin's `idwt`, measured; 19.3): the inputs are the
/// approximation coefficients, `detail` the detail coefficients.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveletReconstructSpec {
    pub detail: ColumnId,
    pub wavelet: Wavelet,
    pub extension: WaveletExtension,
}

/// The threshold rule of [`WaveletDenoiseSpec`] (Origin's `thrt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WaveletThresholdKind {
    /// `custom`: a percentage of the largest detail coefficient.
    #[default]
    Custom,
    /// `sqtwolog`: a threshold from the number of points; the percentage is not used.
    SqtwoLog,
}

/// What [`Tool::WaveletDenoise`] does (Origin's `wtdenoise`, measured; 19.4). The `sqtwolog` threshold
/// is a fit measured for db2, level 1, periodic only.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveletDenoiseSpec {
    pub wavelet: Wavelet,
    pub extension: WaveletExtension,
    pub threshold: WaveletThresholdKind,
    /// Origin's `level`, 1 to 7.
    pub level: usize,
    /// Origin's `thrd`: the threshold of every level, in percent of the largest coefficient.
    pub percent: f64,
}

impl Default for WaveletDenoiseSpec {
    fn default() -> Self {
        WaveletDenoiseSpec {
            wavelet: Wavelet::Haar,
            extension: WaveletExtension::Periodic,
            threshold: WaveletThresholdKind::Custom,
            level: 1,
            percent: 50.0,
        }
    }
}

/// What [`Tool::WaveletSmooth`] does (Origin's `wtsmooth`; 19.5). Exact against Origin for
/// periodic power-of-two lengths only (128 points measured); other lengths are approximate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveletSmoothSpec {
    pub wavelet: Wavelet,
    pub extension: WaveletExtension,
    /// Origin's `cutoff`, percent.
    pub cutoff: f64,
}

impl Default for WaveletSmoothSpec {
    fn default() -> Self {
        WaveletSmoothSpec { wavelet: Wavelet::Haar, extension: WaveletExtension::Periodic, cutoff: 20.0 }
    }
}

/// What [`Tool::ContinuousWavelet`] does (Origin's `cwt`, measured; 19.6). The inputs are the signals,
/// `scales` the column of scales (each cut to its integer part, 1 or more).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CwtSpec {
    pub scales: ColumnId,
    pub wavelet: CwtWavelet,
    /// The wave number (Morlet, 5 to 20) or the order (DGauss, 1 to 8); not used by the Mexican hat.
    pub param: f64,
    /// Use Pseudo-Frequency (a column in the scale sheet) and Coefficient Matrix (a matrix book and its heat map),
    /// made from the run's own rows (T803, `cwt_outputs`).
    pub outputs: CwtOutputs,
}

/// One signal of a Continuous Wavelet run, as the run used it: its coefficients (one row per scale), the X
/// coordinates of its first and last value ([`x_range`]) and the size of the mean X step (`None` without one).
pub(super) struct CwtRun {
    /// The short name of the signal's column.
    pub short: String,
    pub x: XRange,
    pub step: Option<f64>,
    /// X never turns back: from row to row it only rises or only falls. Otherwise the mean step has no meaning.
    pub one_way: bool,
    pub coefficients: Vec<Vec<f64>>,
}

/// The scales of a run (each cut to its integer part) and the runs of its signals.
pub(super) struct CwtRuns {
    pub scales: Vec<f64>,
    pub runs: Vec<CwtRun>,
}

/// What Continuous Wavelet makes beside its coefficient sheet (`cwt_outputs`): the Pseudo-Frequency values per
/// scale, and the coefficient matrix with one sheet per signal.
pub(super) struct CwtExtras {
    pub pseudo: Option<Vec<f64>>,
    pub matrix: Option<Vec<MatrixSheet>>,
    /// The scales are not evenly spaced, so the rows of the matrix stand at their numbers and the heat map takes
    /// its Y tick labels from the scale column (from the pseudo-frequency column when there is one).
    pub uneven_scales: bool,
    /// What the user has to know about the outputs, for the notes of the report.
    pub note: Option<String>,
}

fn error(name: &str, e: wt::WaveletError) -> AnalysisError {
    AnalysisError::BadOption(format!("column {name}: {e}"))
}

/// `50`, `12.5`: the percentage as typed, without trailing zeros.
fn percent(v: f64) -> String {
    let s = format!("{v:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn y_column(long_name: String, comments: String, data: Vec<f64>) -> SheetColumn {
    SheetColumn {
        designation: Designation::Y,
        long_name,
        units: String::new(),
        comments,
        data: ColumnData::numeric(data),
    }
}

/// The values of a signal for Denoise and Smooth, as Origin 2016's `wtdenoise` and `wtsmooth` take them (T676,
/// measured 2026-12-08): the missing values are left out (and put back as missing rows of the result with
/// [`put_back`]). Returns the values, the rows they come from and the number of rows up to the last value.
fn present_values(inp: &Input) -> Result<(Vec<f64>, Vec<usize>, usize), AnalysisError> {
    let ys = inp.ys();
    let end = ys.iter().rposition(|v| !v.is_nan()).map_or(0, |i| i + 1);
    let kept: Vec<usize> = (0..end).filter(|&i| !ys[i].is_nan()).collect();
    let y: Vec<f64> = kept.iter().map(|&i| ys[i]).collect();
    if y.is_empty() {
        return Err(AnalysisError::TooFewPoints(inp.short.clone()));
    }
    if y.iter().any(|v| v.is_infinite()) {
        return Err(AnalysisError::BadOption(format!("column {} has infinite values", inp.short)));
    }
    Ok((y, kept, end))
}

/// The X values of the first `len` rows `kept` at their rows, the others missing.
fn kept_x(inp: &Input, kept: &[usize], len: usize, end: usize) -> Vec<f64> {
    let xs = inp.xs();
    let x: Vec<f64> = kept.iter().take(len).map(|&i| xs.get(i).copied().unwrap_or(f64::NAN)).collect();
    restore(&x, kept, end)
}

/// `values` of the rows `kept` back at those rows of `end` rows, the left-out rows missing; without left-out rows,
/// `values` as they are.
fn restore(values: &[f64], kept: &[usize], end: usize) -> Vec<f64> {
    if kept.len() == end { values.to_vec() } else { put_back(values, kept, end) }
}

pub(super) fn run_decompose(
    spec: &WaveletDecomposeSpec,
    inputs: &[Input],
    out: &mut Vec<SheetColumn>,
) -> Result<(), AnalysisError> {
    for (i, inp) in inputs.iter().enumerate() {
        // Origin 2016 (T676): a missing value is 0.
        let y = signal_values_with(inp.ys(), &inp.short, Missing::Zero)?;
        let (ca, cd) = wt::dwt(&y, spec.wavelet, spec.extension).map_err(|e| error(&inp.short, e))?;
        let w = spec.wavelet.name();
        let n = i + 1;
        out.push(y_column(
            format!("DWT_CA{n}"),
            format!("Approx Coeff of {w} dwt on {}{}", inp.short, inp.range_note()),
            ca,
        ));
        out.push(y_column(
            format!("DWT_CD{n}"),
            format!("Detail Coeff of {w} dwt on {}{}", inp.short, inp.range_note()),
            cd,
        ));
    }
    Ok(())
}

pub(super) fn run_multiscale(
    spec: &MultiScaleSpec,
    inputs: &[Input],
    out: &mut Vec<SheetColumn>,
) -> Result<(), AnalysisError> {
    for inp in inputs {
        // As in Decompose (T676, measured): a missing value is 0; the window and the help say so.
        let y = signal_values_with(inp.ys(), &inp.short, Missing::Zero)?;
        let allowed = wt::decomposition_max_level(y.len(), spec.extension);
        if spec.level > allowed {
            return Err(AnalysisError::BadOption(format!(
                "level {} is too high: {} points allow {allowed} level{}",
                spec.level,
                y.len(),
                if allowed == 1 { "" } else { "s" }
            )));
        }
        let d = wt::decompose(&y, spec.wavelet, spec.extension, spec.level).map_err(|e| error(&inp.short, e))?;
        let w = spec.wavelet.name();
        let last = spec.level;
        out.push(y_column(
            format!("CA{last}"),
            format!("Approx Coeff of {w} mdwt on {}{}", inp.short, inp.range_note()),
            d.approx,
        ));
        for level in (1..=last).rev() {
            let cd = d.details[level - 1].clone();
            out.push(y_column(
                format!("CD{level}"),
                format!("Detail Coeff of {w} mdwt on {}{}", inp.short, inp.range_note()),
                cd,
            ));
        }
    }
    Ok(())
}

pub(super) fn run_reconstruct(
    spec: &WaveletReconstructSpec,
    inputs: &[Input],
    detail: &[f64],
    detail_short: &str,
    out: &mut Vec<SheetColumn>,
) -> Result<(), AnalysisError> {
    // Origin 2016 (T676): a missing coefficient is 0.
    let cd = signal_values_with(detail, detail_short, Missing::Zero)?;
    for (i, inp) in inputs.iter().enumerate() {
        let ca = signal_values_with(inp.ys(), &inp.short, Missing::Zero)?;
        let y = wt::idwt(&ca, &cd, spec.wavelet, spec.extension).map_err(|e| error(&inp.short, e))?;
        out.push(y_column(
            format!("IDWT_Result{}", i + 1),
            format!("{} idwt of {}, {detail_short}", spec.wavelet.name(), inp.short),
            y,
        ));
    }
    Ok(())
}

pub(super) fn run_denoise(
    spec: &WaveletDenoiseSpec,
    inputs: &[Input],
    out: &mut Vec<SheetColumn>,
) -> Result<(), AnalysisError> {
    for (i, inp) in inputs.iter().enumerate() {
        let (y, kept, end) = present_values(inp)?;
        let threshold = match spec.threshold {
            WaveletThresholdKind::Custom => wt::Threshold::Custom(spec.percent),
            WaveletThresholdKind::SqtwoLog => wt::Threshold::SqtwoLog,
        };
        let d =
            wt::denoise(&y, spec.wavelet, spec.extension, spec.level, threshold).map_err(|e| error(&inp.short, e))?;
        let n = i + 1;
        let rule = match spec.threshold {
            WaveletThresholdKind::Custom => format!("{}% threshold", percent(spec.percent)),
            WaveletThresholdKind::SqtwoLog => "sqtwolog threshold".to_string(),
        };
        out.push(SheetColumn {
            designation: Designation::X,
            long_name: format!("Denoised X{n}"),
            units: inp.x_units.clone(),
            comments: String::new(),
            data: ColumnData::numeric(kept_x(inp, &kept, d.len(), end)),
        });
        out.push(SheetColumn {
            designation: Designation::Y,
            long_name: format!("Denoised Y{n}"),
            units: inp.units.clone(),
            comments: format!(
                "{} level(s) {rule} {} denoise of {}{}",
                spec.level,
                spec.wavelet.name(),
                inp.short,
                inp.range_note()
            ),
            data: ColumnData::numeric(restore(&d, &kept, end)),
        });
    }
    Ok(())
}

pub(super) fn run_smooth(
    spec: &WaveletSmoothSpec,
    inputs: &[Input],
    out: &mut Vec<SheetColumn>,
) -> Result<(), AnalysisError> {
    for (i, inp) in inputs.iter().enumerate() {
        let (y, kept, end) = present_values(inp)?;
        let s = wt::smooth(&y, spec.wavelet, spec.extension, spec.cutoff).map_err(|e| error(&inp.short, e))?;
        let n = i + 1;
        out.push(SheetColumn {
            designation: Designation::X,
            long_name: format!("WT Smoothed X{n}"),
            units: inp.x_units.clone(),
            comments: String::new(),
            data: ColumnData::numeric(kept_x(inp, &kept, s.len(), end)),
        });
        out.push(SheetColumn {
            designation: Designation::Y,
            long_name: format!("WT Smooth Y{n}"),
            units: inp.units.clone(),
            comments: format!(
                "{}% cutoff {} smooth of {}{}",
                percent(spec.cutoff),
                spec.wavelet.name(),
                inp.short,
                inp.range_note()
            ),
            data: ColumnData::numeric(restore(&s, &kept, end)),
        });
    }
    Ok(())
}

/// Continuous wavelet: one sheet column per scale and input, rows = samples, no X column, as Origin's
/// `CWTResults1` sheet (comment `cwt of <signal>, <scales>`).
pub(super) fn run_cwt(
    spec: &CwtSpec,
    inputs: &[Input],
    scales: &[f64],
    scales_short: &str,
    out: &mut Vec<SheetColumn>,
) -> Result<CwtRuns, AnalysisError> {
    let scales = {
        let end = scales.iter().rposition(|x| !x.is_nan()).map_or(0, |i| i + 1);
        signal_values(&scales[..end], scales_short)?
    };
    let mut runs = Vec::with_capacity(inputs.len());
    for inp in inputs {
        let y = inp.signal()?;
        let coefficients = argos_calc::cwt::cwt(&y, &scales, spec.wavelet, spec.param)
            .map_err(|e| AnalysisError::BadOption(format!("column {}: {e}", inp.short)))?;
        for c in &coefficients {
            out.push(y_column(String::new(), format!("cwt of {}, {scales_short}", inp.short), c.clone()));
        }
        // The rows the run used: `first` and the values as far as the last one (trailing blanks left out).
        let used = &inp.xs()[..y.len()];
        runs.push(CwtRun {
            short: inp.short.clone(),
            x: x_range(used, inp.first),
            step: signed_x_step(used).map(f64::abs),
            one_way: is_one_way(used),
            coefficients,
        });
    }
    Ok(CwtRuns { scales, runs })
}

/// The mean X step from the first to the last finite value of `x`, negative when X falls, `None` without a step.
fn signed_x_step(x: &[f64]) -> Option<f64> {
    let a = x.iter().position(|v| v.is_finite())?;
    let b = x.iter().rposition(|v| v.is_finite())?;
    let step = (x[b] - x[a]) / (b.checked_sub(a).filter(|n| *n > 0)? as f64);
    (step.is_finite() && step != 0.0).then_some(step)
}

/// Whether the finite values of `x` only rise or only fall from row to row; equal neighbours do not matter.
fn is_one_way(x: &[f64]) -> bool {
    let x: Vec<f64> = x.iter().copied().filter(|v| v.is_finite()).collect();
    x.windows(2).all(|w| w[0] <= w[1]) || x.windows(2).all(|w| w[0] >= w[1])
}

/// The X coordinates of the columns of a coefficient matrix, which are evenly spaced from `from` to `to`. Both are
/// always finite: a project with another matrix range could be saved but not opened.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct XRange {
    pub from: f64,
    pub to: f64,
    /// The coordinates are the worksheet's row numbers, as X is not evenly spaced.
    pub rows: bool,
}

/// The X coordinates for the rows of `x`: its own values when they are evenly spaced, that is when each finite X
/// lies within half a step (with more than 500 rows: 0.1 % of the range, as the jitter of a clock adds up) of its
/// place on the line through the first and the last; a missing X at an end is filled in by the step. Otherwise (also with one X, or all the same) the row numbers of the worksheet: a matrix
/// has evenly spaced columns only, so any other X would stand at wrong places. `first` is the 0-based row of `x[0]`.
fn x_range(x: &[f64], first: usize) -> XRange {
    let by_step = || {
        let step = signed_x_step(x)?;
        let a = x.iter().position(|v| v.is_finite())?;
        let b = x.iter().rposition(|v| v.is_finite())?;
        let limit = f64::max(0.5, 0.001 * (b - a) as f64) * step.abs();
        let even = |(i, v): (usize, &f64)| (v - (x[a] + step * (i - a) as f64)).abs() <= limit;
        if !x.iter().enumerate().filter(|(_, v)| v.is_finite()).all(even) {
            return None;
        }
        // An end that is only the rounding of the step is 0.
        let clean = |v: f64| if v.abs() <= 1e-9 * step.abs() { 0.0 } else { v };
        let from = if a == 0 { x[0] } else { clean(x[a] - step * a as f64) };
        let to = if b + 1 == x.len() { x[b] } else { clean(x[b] + step * (x.len() - 1 - b) as f64) };
        (from.is_finite() && to.is_finite()).then_some(XRange { from, to, rows: false })
    };
    by_step().unwrap_or(XRange { from: (first + 1) as f64, to: (first + x.len()) as f64, rows: true })
}

/// The Pseudo-Frequency values (`Fa = Fc / (floor(s) * Delta)`) and the coefficient matrix of a run. The pseudo-
/// frequency column is one column for all signals, so they must share their X step, the mean one when X is uneven;
/// an X that turns back (the sweeps of a CV, unsorted rows) is refused. The matrix has the scales
/// as rows. Its Y coordinates are the scales themselves when they are evenly spaced and the pseudo-frequency is
/// off, otherwise the row numbers 1 to the number of scales, as the tick labels from a column need them (the tick
/// at k shows row k). Its X coordinates are [`x_range`] of each signal's rows.
pub(super) fn cwt_extras(spec: &CwtSpec, runs: &CwtRuns) -> Result<CwtExtras, AnalysisError> {
    let out = spec.outputs;
    let pseudo = if out.pseudo_frequency {
        let mut dt: Option<f64> = None;
        for run in &runs.runs {
            if !run.one_way {
                return Err(AnalysisError::BadOption(format!(
                    "column {}: X is not sorted, so it has no sample period for the pseudo-frequency; sort the rows along \
                     X first, or run without Use Pseudo-Frequency",
                    run.short
                )));
            }
            let step = run.step.ok_or_else(|| {
                AnalysisError::BadOption("the X values have no step, so there is no sample period".into())
            })?;
            match dt {
                None => dt = Some(step),
                Some(first) if (first - step).abs() > 1e-9 * first.abs() => {
                    return Err(AnalysisError::BadOption(format!(
                        "the signals have different X steps ({first} and {step}): one Pseudo-Frequency column needs one step, \
                         so run Continuous Wavelet on signals with the same step"
                    )));
                }
                Some(_) => {}
            }
        }
        let dt = dt.unwrap_or(1.0);
        Some(
            argos_calc::cwt::pseudo_frequency(spec.wavelet, spec.param, &runs.scales, dt)
                .map_err(|e| AnalysisError::BadOption(e.to_string()))?,
        )
    } else {
        None
    };
    let rows = runs.scales.len();
    let floors: Vec<f64> = runs.scales.iter().map(|a| a.floor()).collect();
    // Whole numbers, so the steps are exact. One scale, or the same scale in every row, has no step.
    let steps: Vec<f64> = floors.windows(2).map(|w| w[1] - w[0]).collect();
    let even = steps.first().is_some_and(|first| *first != 0.0 && steps.iter().all(|d| d == first));
    let matrix = if out.coefficient_matrix {
        let (y_from, y_to) =
            if even && !out.pseudo_frequency { (floors[0], floors[rows - 1]) } else { (1.0, rows as f64) };
        let mut sheets = Vec::with_capacity(runs.runs.len());
        for run in &runs.runs {
            let cols = run.coefficients.first().map_or(0, Vec::len);
            let mut sheet = MatrixSheet::new(run.short.clone(), 0, rows, cols);
            for (r, row) in run.coefficients.iter().enumerate() {
                sheet.values_mut()[r * cols..(r + 1) * cols].copy_from_slice(row);
            }
            sheet.x_from = run.x.from;
            sheet.x_to = run.x.to;
            sheet.y_from = y_from;
            sheet.y_to = y_to;
            sheets.push(sheet);
        }
        Some(sheets)
    } else {
        None
    };
    let by_rows: Vec<&str> = runs.runs.iter().filter(|r| r.x.rows).map(|r| r.short.as_str()).collect();
    let note = (out.coefficient_matrix && !by_rows.is_empty()).then(|| {
        format!(
            "The X axis of the coefficient matrix counts the rows, because X is not evenly spaced (column {}).",
            by_rows.join(", ")
        )
    });
    Ok(CwtExtras { pseudo, matrix, uneven_scales: !even, note })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(columns: &[ColumnId], tool: Tool) -> Request {
        Request { columns: columns.to_vec(), rows: RowRange::All, tool }
    }

    fn project(n: usize) -> (Project, WindowId, ColumnId) {
        let mut p = Project::new();
        let book = p.add_workbook("wt");
        let x: Vec<f64> = (0..n).map(|i| i as f64 * 0.5).collect();
        let y: Vec<f64> = (0..n).map(|i| (i as f64 * 0.7).sin() + 0.1 * i as f64).collect();
        let xc = p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
        p.column_mut(xc).unwrap().units = "s".into();
        let yc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
        p.column_mut(yc).unwrap().short_name = "B".into();
        (p, book, yc)
    }

    #[test]
    #[allow(clippy::excessive_precision)] // the digits as Origin printed them
    fn missing_values_are_taken_as_origin_2016_does() {
        // T676 probes p1 and p2 (re-workspace scratch t678): 16 values, row 6 missing. dwt reads it as 0, wtdenoise
        // and wtsmooth leave it out and keep the row missing.
        let y = [
            0.3, 0.866026, 1.150178, 1.026273, 1.335547, 1.202463, 0.682821, 0.189141, 0.324964, 0.124325, 0.087351,
            0.445712, 1.133373, 1.787242, 1.868224, 2.424732,
        ];
        let mut p = Project::new();
        let book = p.add_workbook("gaps");
        let column = |p: &mut Project, v: Vec<f64>| {
            let x = (0..v.len()).map(|i| i as f64).collect();
            p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
            p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap()
        };
        let mut gap = y.to_vec();
        gap[5] = f64::NAN;
        let gap = column(&mut p, gap);
        let dropped = column(&mut p, y.iter().enumerate().filter(|(i, _)| *i != 5).map(|(_, v)| *v).collect());
        let run = |p: &mut Project, c: ColumnId, tool: Tool| {
            let r = p.analyze(&request(&[c], tool)).unwrap();
            let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
            rs.columns.iter().map(|c| c.numeric().unwrap().to_vec()).collect::<Vec<_>>()
        };
        let spec = WaveletDecomposeSpec { wavelet: Wavelet::Db(2), extension: WaveletExtension::Periodic };
        let cols = run(&mut p, gap, Tool::WaveletDecompose(spec));
        let ca = [
            2.8857819048769429,
            0.99432958932377624,
            1.7133420846325722,
            0.77359316337689088,
            0.54474659856475616,
            0.22284526347127392,
            0.43778512244849521,
            2.1474017407784878,
        ];
        assert!(cols[0].iter().zip(ca).all(|(a, b)| (a - b).abs() < 1e-12), "{:?}", cols[0]);
        // Reconstruct: a missing approximation coefficient is 0 (Origin's idwt gave 0.322697315592724 in row 3).
        let mut coeff = ca.to_vec();
        coeff[2] = f64::NAN;
        let ca_gap = p.add_column(book, 0, Designation::Y, ColumnData::numeric(coeff)).unwrap();
        let cd = p
            .add_column(
                book,
                0,
                Designation::Y,
                ColumnData::numeric(vec![
                    -0.952558334001619,
                    0.23355357720863318,
                    0.73833005419207354,
                    0.30701031106471532,
                    0.081034985007850141,
                    -0.21211195277634642,
                    -0.026294273015149972,
                    -0.15552438909014366,
                ]),
            )
            .unwrap();
        let spec =
            WaveletReconstructSpec { detail: cd, wavelet: Wavelet::Db(2), extension: WaveletExtension::Periodic };
        let cols = run(&mut p, ca_gap, Tool::WaveletReconstruct(spec));
        let want = [0.29999999999999982, 0.866026, 0.322697315592724, -0.40696558767526975, 0.95151187787128877];
        assert!(cols[0].iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9), "{:?}", cols[0]);
        // Denoise and Smooth: the result of the 15 other rows, with row 6 missing (X too).
        let denoise =
            Tool::WaveletDenoise(WaveletDenoiseSpec { wavelet: Wavelet::Db(2), percent: 25.0, ..Default::default() });
        let smooth = Tool::WaveletSmooth(WaveletSmoothSpec { wavelet: Wavelet::Db(2), ..Default::default() });
        let origin_denoise = [0.47017620307541447, 0.83757419293219737, 0.95480662486869172, 1.1390707160240086];
        let origin_smooth = [0.30000000000000016, 0.86602600000000018, 1.1501780000000004, 1.0262730000000002];
        for (tool, origin) in [(denoise, origin_denoise), (smooth, origin_smooth)] {
            let with_gap = run(&mut p, gap, tool.clone());
            let alone = run(&mut p, dropped, tool);
            assert_eq!(with_gap[1].len(), 16);
            assert!(with_gap[1].iter().zip(origin).all(|(a, b)| (a - b).abs() < 1e-12), "{:?}", with_gap[1]);
            assert!(with_gap[0][5].is_nan() && with_gap[1][5].is_nan());
            for (k, i) in (0..16).filter(|&i| i != 5).enumerate() {
                assert_eq!(with_gap[1][i], alone[1][k]);
                assert_eq!(with_gap[0][i], i as f64);
            }
        }
    }

    #[test]
    fn decompose_then_reconstruct_gives_the_signal_back() {
        let (mut p, book, y) = project(16);
        let spec = WaveletDecomposeSpec { wavelet: Wavelet::Db(2), extension: WaveletExtension::Periodic };
        let r = p.analyze(&request(&[y], Tool::WaveletDecompose(spec))).unwrap();
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        let names: Vec<&str> = rs.columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names, ["DWT_CA1", "DWT_CD1"]);
        assert_eq!(rs.columns[0].comments, "Approx Coeff of DB2 dwt on B");
        assert_eq!(rs.columns[1].comments, "Detail Coeff of DB2 dwt on B");
        assert_eq!(rs.columns[0].numeric().unwrap().len(), 8);
        let (ca, cd) = (rs.columns[0].id, rs.columns[1].id);
        let spec =
            WaveletReconstructSpec { detail: cd, wavelet: Wavelet::Db(2), extension: WaveletExtension::Periodic };
        let r = p.analyze(&request(&[ca], Tool::WaveletReconstruct(spec))).unwrap();
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(rs.columns[0].long_name, "IDWT_Result1");
        assert!(rs.columns[0].comments.starts_with("DB2 idwt of "), "{}", rs.columns[0].comments);
        let want = p.column(y).unwrap().numeric().unwrap().to_vec();
        for (a, b) in rs.columns[0].numeric().unwrap().iter().zip(&want) {
            assert!((a - b).abs() < 1e-12);
        }
    }

    #[test]
    fn odd_periodic_length_is_refused_with_the_column_name() {
        let (mut p, _, y) = project(21);
        let e = p.analyze(&request(&[y], Tool::WaveletDecompose(WaveletDecomposeSpec::default()))).unwrap_err();
        assert!(e.to_string().contains("column B") && e.to_string().contains("even"), "{e}");
        let zero = WaveletDecomposeSpec { extension: WaveletExtension::ZeroPadded, ..Default::default() };
        assert!(p.analyze(&request(&[y], Tool::WaveletDecompose(zero))).is_ok());
    }

    #[test]
    fn denoise_and_smooth_name_their_columns_as_origin_does() {
        let (mut p, book, y) = project(64);
        let spec = WaveletDenoiseSpec { wavelet: Wavelet::Db(2), level: 2, ..Default::default() };
        let r = p.analyze(&request(&[y], Tool::WaveletDenoise(spec))).unwrap();
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(
            (rs.columns[0].long_name.as_str(), rs.columns[1].long_name.as_str()),
            ("Denoised X1", "Denoised Y1")
        );
        assert_eq!(rs.columns[0].units, "s");
        assert_eq!(rs.columns[1].comments, "2 level(s) 50% threshold DB2 denoise of B");
        assert_eq!(rs.columns[1].numeric().unwrap().len(), 64);
        let too_deep = WaveletDenoiseSpec { level: 7, ..spec };
        assert!(p.analyze(&request(&[y], Tool::WaveletDenoise(too_deep))).is_err());

        let spec = WaveletSmoothSpec { wavelet: Wavelet::Db(2), cutoff: 20.0, ..Default::default() };
        let r = p.analyze(&request(&[y], Tool::WaveletSmooth(spec))).unwrap();
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(
            (rs.columns[0].long_name.as_str(), rs.columns[1].long_name.as_str()),
            ("WT Smoothed X1", "WT Smooth Y1")
        );
        assert_eq!(rs.columns[1].comments, "20% cutoff DB2 smooth of B");
    }

    #[test]
    fn continuous_wavelet_writes_one_column_per_scale_without_x() {
        let (mut p, book, y) = project(40);
        let sc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 4.0])).unwrap();
        p.column_mut(sc).unwrap().short_name = "S".into();
        let spec = CwtSpec { scales: sc, wavelet: CwtWavelet::MexHat, param: 5.0, outputs: Default::default() };
        let r = p.analyze(&request(&[y], Tool::ContinuousWavelet(spec))).unwrap();
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(rs.name, "CWTResults1");
        assert_eq!(rs.columns.len(), 3);
        assert!(rs.columns.iter().all(|c| c.numeric().unwrap().len() == 40 && c.comments == "cwt of B, S"));
        assert!(rs.columns.iter().all(|c| c.long_name.is_empty() && c.designation == Designation::Y));
        let want =
            argos_calc::cwt::cwt(p.column(y).unwrap().numeric().unwrap(), &[1.0, 2.0, 4.0], CwtWavelet::MexHat, 5.0)
                .unwrap();
        assert_eq!(rs.columns[1].numeric().unwrap(), want[1].as_slice());
    }

    #[test]
    fn continuous_wavelet_refuses_a_scale_below_one_and_a_bad_wave_number() {
        let (mut p, book, y) = project(40);
        let sc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.5, 2.0])).unwrap();
        let spec = CwtSpec { scales: sc, wavelet: CwtWavelet::Morlet, param: 5.0, outputs: Default::default() };
        let e = p.analyze(&request(&[y], Tool::ContinuousWavelet(spec))).unwrap_err();
        assert!(e.to_string().contains("at least 1"), "{e}");
        let sc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![2.0])).unwrap();
        let spec = CwtSpec { scales: sc, wavelet: CwtWavelet::Morlet, param: 3.0, outputs: Default::default() };
        assert!(p.analyze(&request(&[y], Tool::ContinuousWavelet(spec))).is_err());
    }

    /// A sheet with X1 (step 0.5), Y1, scales (blank below them), `n` rows; `x0` is the first X value. Returns
    /// the project, the book, the signal and the scale column.
    fn cwt_sheet(n: usize, x0: f64, scales: &[f64]) -> (Project, WindowId, ColumnId, ColumnId) {
        let mut p = Project::new();
        let book = p.add_workbook("cwt");
        let x: Vec<f64> = (0..n).map(|i| x0 + 0.5 * i as f64).collect();
        let y: Vec<f64> = (0..n).map(|i| (i as f64 * 0.4).sin() + 0.1 * i as f64).collect();
        let mut sc = scales.to_vec();
        sc.resize(n, f64::NAN);
        p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
        let y1 = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
        let s = p.add_column(book, 0, Designation::Y, ColumnData::numeric(sc)).unwrap();
        (p, book, y1, s)
    }

    fn cwt_spec(scales: ColumnId, wavelet: CwtWavelet, param: f64, pseudo: bool, matrix: bool) -> CwtSpec {
        CwtSpec { scales, wavelet, param, outputs: CwtOutputs { pseudo_frequency: pseudo, coefficient_matrix: matrix } }
    }

    fn pseudo_column(p: &Project, book: WindowId, sheet: usize) -> Vec<f64> {
        let b = p.workbook(book).unwrap();
        let c = b.sheets[sheet].columns.iter().find(|c| c.long_name == "Pseudo-Frequency").expect("the column");
        c.numeric().unwrap().to_vec()
    }

    #[test]
    fn pseudo_frequency_and_the_matrix_rows_are_placed_as_origin_places_them() {
        // Uneven scales 1, 2, 4, 8, 16 at X step 0.5. Fc = 0.8125 for Morlet 5 (PyWavelets' 'morl'): Fa = Fc / (s 0.5).
        let (mut p, book, y, s) = cwt_sheet(40, 0.0, &[1.0, 2.0, 4.0, 8.0, 16.0]);
        let spec = cwt_spec(s, CwtWavelet::Morlet, 5.0, true, true);
        let r = p.analyze(&request(&[y], Tool::ContinuousWavelet(spec))).unwrap();
        let v = pseudo_column(&p, book, 0);
        assert_eq!(v.len(), 40);
        for (got, want) in v.iter().zip([1.625, 0.8125, 0.40625, 0.203125, 0.1015625]) {
            assert!((got - want).abs() < 1e-12, "{got} vs {want}");
        }
        assert!(v[5..].iter().all(|x| x.is_nan()));
        // Uneven scales: the rows are evenly spaced at their numbers 1 to 5, so the middle one is row 3.
        let m = &p.matrix_books().next().unwrap().sheets[0];
        assert_eq!((m.rows, m.cols), (5, 40));
        assert_eq!((m.y_from, m.y_to), (1.0, 5.0));
        assert_eq!((m.x_from, m.x_to), (0.0, 19.5));
        // The row of scale 4 (row 3 of 5) holds the coefficients of the results sheet's third column.
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        let want = rs.columns[2].numeric().unwrap();
        for (c, w) in want.iter().enumerate() {
            assert!((m.value(2, c) - w).abs() < 1e-12, "column {c}");
        }
    }

    #[test]
    fn other_wavelets_get_their_pywt_centre() {
        // DGauss order 3 (PyWavelets 'gaus3', 0.4) at X from 100 with step 0.5: Fa = 0.4 / (s 0.5).
        let (mut p, book, y, s) = cwt_sheet(40, 100.0, &[2.0, 4.0, 6.0]);
        let spec = cwt_spec(s, CwtWavelet::DGauss, 3.0, true, false);
        p.analyze(&request(&[y], Tool::ContinuousWavelet(spec))).unwrap();
        let v = pseudo_column(&p, book, 0);
        for (got, want) in v.iter().zip([0.4, 0.2, 0.4 / 3.0]) {
            assert!((got - want).abs() < 1e-12, "{got} vs {want}");
        }
        // The column shows 5 significant digits, as text of cells and tick labels; the cells keep all.
        let b = p.workbook(book).unwrap();
        let c = b.sheets[0].columns.iter().find(|c| c.long_name == "Pseudo-Frequency").unwrap();
        assert_eq!((c.cell_text(1).as_str(), c.cell_text(2).as_str()), ("0.2", "0.13333"));
    }

    #[test]
    fn the_rows_stand_at_the_scales_or_at_their_numbers_with_the_labels_of_a_column() {
        // Scales, Use Pseudo-Frequency, the Y range of the matrix, and the long name of the label column.
        type Case<'a> = (&'a [f64], bool, (f64, f64), Option<&'a str>);
        let cases: [Case; 8] = [
            (&[2.0, 4.0, 6.0], false, (2.0, 6.0), None),
            (&[6.0, 4.0, 2.0], false, (6.0, 2.0), None),
            (&[2.0, 4.0, 6.0], true, (1.0, 3.0), Some("Pseudo-Frequency")),
            (&[1.0, 2.0, 4.0, 8.0, 16.0], false, (1.0, 5.0), Some("Scale")),
            (&[1.0, 2.0, 4.0, 8.0, 16.0], true, (1.0, 5.0), Some("Pseudo-Frequency")),
            // No step: both rows would stand at Y = 3.
            (&[3.0, 3.0], false, (1.0, 2.0), Some("Scale")),
            (&[3.0, 3.0], true, (1.0, 2.0), Some("Pseudo-Frequency")),
            (&[4.0], false, (1.0, 1.0), Some("Scale")),
        ];
        for (scales, pseudo, y_range, label) in cases {
            let (mut p, _, y, s) = cwt_sheet(40, 0.0, scales);
            p.column_mut(s).unwrap().long_name = "Scale".into();
            let spec = cwt_spec(s, CwtWavelet::Morlet, 5.0, pseudo, true);
            let r = p.analyze(&request(&[y], Tool::ContinuousWavelet(spec))).unwrap();
            let m = &p.matrix_books().next().unwrap().sheets[0];
            assert_eq!((m.y_from, m.y_to), y_range, "{scales:?} {pseudo}");
            let axis = &p.graph(r.new_graph.unwrap()).unwrap().layers[0].y_axis;
            let got = match axis.tick_label_source {
                crate::graph::TickLabelSource::Column { column } => Some(p.column(column).unwrap().long_name.as_str()),
                _ => None,
            };
            assert_eq!(got, label, "{scales:?} {pseudo}");
        }
    }

    #[test]
    fn an_even_x_is_the_range_and_a_missing_x_at_an_end_is_filled_in_by_the_step() {
        const NAN: f64 = f64::NAN;
        // Each case: X, the first row, the range, and whether it counts the rows.
        for (x, first, want, rows) in [
            (vec![NAN, 0.5, 1.0, 1.5], 0, (0.0, 1.5), false),
            (vec![2.0, 2.5, 3.0, NAN, NAN], 0, (2.0, 4.0), false),
            (vec![NAN, NAN, 7.0, 6.0, NAN], 0, (9.0, 5.0), false),
            // 0.1 less the step of 0.1 with its rounding is 0.
            (vec![NAN, 0.1, 0.2, 0.30000000000000004], 0, (0.0, 0.30000000000000004), false),
            // Missing inside: the ends are as they stand.
            (vec![1.0, NAN, 3.0], 0, (1.0, 3.0), false),
            // The jitter of a clock, with a step of 1: each X is near its place.
            (vec![0.0, 1.2, 1.9, 3.1, 3.7, 5.0], 0, (0.0, 5.0), false),
            // The third X is 0.6 steps from its place.
            (vec![0.0, 1.0, 2.6, 3.0, 4.0], 9, (10.0, 14.0), true),
            // No step: the row numbers of the worksheet (rows 5 to 7).
            (vec![NAN, 2.0, NAN], 4, (5.0, 7.0), true),
            (vec![NAN, NAN, NAN], 4, (5.0, 7.0), true),
            (vec![2.0, 2.0, 2.0], 0, (1.0, 3.0), true),
            // The step or an end is beyond the largest number.
            (vec![-1.7e308, 1.7e308], 0, (1.0, 2.0), true),
            (vec![1.0e308, 1.7e308, NAN], 0, (1.0, 3.0), true),
        ] {
            let got = x_range(&x, first);
            assert!((got.from - want.0).abs() < 1e-12 && (got.to - want.1).abs() < 1e-12, "{x:?}: {got:?}");
            assert_eq!(got.rows, rows, "{x:?}");
        }
    }

    #[test]
    fn the_jitter_of_a_long_recording_keeps_the_x_axis() {
        // 10 000 rows whose steps are 1 % longer in the first half: the middle is 25 steps from its place, a quarter
        // of a percent; with 0.1 % it is 2.5 steps, which nobody sees on the map.
        let x =
            |longer: f64| -> Vec<f64> { (0..10_000).map(|i| f64::from(i) + longer * f64::from(i.min(5000))).collect() };
        let got = x_range(&x(0.001), 0);
        assert!(!got.rows && got.from == 0.0 && got.to == 10_004.0, "{got:?}");
        assert!(x_range(&x(0.01), 0).rows);
    }

    /// [`cwt_sheet`] of 64 rows with scales 1, 2, 4 and the X `x`, run with the matrix.
    fn run_with_x(x: Vec<f64>, pseudo: bool) -> Result<(Project, Report), AnalysisError> {
        let (mut p, book, y, s) = cwt_sheet(64, 0.0, &[1.0, 2.0, 4.0]);
        let xc = p.workbook(book).unwrap().sheets[0].columns[0].id;
        p.column_mut(xc).unwrap().data = ColumnData::numeric(x);
        let tool = Tool::ContinuousWavelet(cwt_spec(s, CwtWavelet::Morlet, 5.0, pseudo, true));
        let r = p.analyze(&request(&[y], tool))?;
        Ok((p, r))
    }

    #[test]
    fn an_uneven_x_makes_the_matrix_count_the_rows_and_the_report_says_so() {
        let x = |f: fn(f64) -> f64| -> Vec<f64> { (0..64).map(|i| f(f64::from(i))).collect() };
        let logarithmic = x(|i| 1000f64.powf(i / 63.0));
        // Up to 31.5 and back, as the potential of a CV; and rows in no order (37 i modulo 64).
        let sweep = x(|i| if i < 32.0 { i } else { 63.5 - i });
        let unsorted = x(|i| (37.0 * i) % 64.0);
        for x in [&logarithmic, &sweep, &unsorted] {
            let (p, r) = run_with_x(x.clone(), false).unwrap();
            let m = &p.matrix_books().next().unwrap().sheets[0];
            assert_eq!((m.x_from, m.x_to), (1.0, 64.0), "{x:?}");
            let short = &p.workbooks().next().unwrap().sheets[0].columns[1].short_name;
            let note = "The X axis of the coefficient matrix counts the rows, because X is not evenly spaced (column ";
            let book = &p.matrix_books().next().unwrap().name;
            assert_eq!(r.notes, [format!("{note}{short})."), format!("coefficient matrix in book {book}")], "{x:?}");
        }
        // Even: rising, falling, and with a small jitter.
        let jitter = x(|i| i + if i % 2.0 == 1.0 && i < 63.0 { 0.2 } else { 0.0 });
        for (x, range) in [(x(|i| i), (0.0, 63.0)), (x(|i| 63.0 - i), (63.0, 0.0)), (jitter, (0.0, 63.0))] {
            let (p, r) = run_with_x(x, true).unwrap();
            let m = &p.matrix_books().next().unwrap().sheets[0];
            assert_eq!((m.x_from, m.x_to), range);
            // Even X has no X note; the pseudo-frequency column and the matrix book are named, in that order.
            let sheet = &p.workbooks().next().unwrap().sheets[0];
            let pseudo = sheet.columns.iter().find(|c| c.long_name == "Pseudo-Frequency").expect("the column");
            let book = &p.matrix_books().next().unwrap().name;
            let column = format!("Pseudo-Frequency added as column {} of the scales' sheet", pseudo.short_name);
            assert_eq!(r.notes, [column, format!("coefficient matrix in book {book}")], "{:?}", r.notes);
        }
        // Pseudo-frequency: X that turns back is refused and nothing is written; uneven X takes the mean step.
        for x in [sweep, unsorted] {
            let e = run_with_x(x, true).unwrap_err().to_string();
            assert!(e.contains("X is not sorted") && e.contains("Use Pseudo-Frequency"), "{e}");
        }
        let (p, _) = run_with_x(logarithmic, true).unwrap();
        let v = pseudo_column(&p, p.workbooks().next().unwrap().id, 0);
        assert!((v[0] - 0.8125 / (999.0 / 63.0)).abs() < 1e-12, "{}", v[0]);
    }

    #[test]
    fn the_matrix_follows_the_rows_of_the_run_trailing_blanks_and_masked_cells() {
        let (mut p, book, y, s) = cwt_sheet(40, 0.0, &[1.0, 2.0]);
        // The last row is masked: the analysis reads it as missing, so the matrix stops one row earlier.
        p.column_mut(y).unwrap().mask.insert(39);
        let spec = cwt_spec(s, CwtWavelet::Morlet, 5.0, false, true);
        let rows5 = Request { columns: vec![y], rows: RowRange::Rows(5, 20), tool: Tool::ContinuousWavelet(spec) };
        let r = p.analyze(&rows5).unwrap();
        let m = &p.matrix_books().next().unwrap().sheets[0];
        assert_eq!((m.rows, m.cols), (2, 16), "rows 5 to 20");
        assert_eq!((m.x_from, m.x_to), (2.0, 9.5));
        let rs = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(rs.columns.len(), 2);
        for (row, column) in rs.columns.iter().enumerate() {
            let want = column.numeric().unwrap();
            assert_eq!(want.len(), 16);
            for (c, w) in want.iter().enumerate() {
                assert!((m.value(row, c) - w).abs() < 1e-12);
            }
        }
        // All rows: the masked last row is a trailing blank, so 39 columns.
        let all = Request { columns: vec![y], rows: RowRange::All, tool: Tool::ContinuousWavelet(spec) };
        p.analyze(&all).unwrap();
        let widest = p.matrix_books().nth(1).unwrap().sheets[0].cols;
        assert_eq!(widest, 39);
    }

    #[test]
    fn each_signal_keeps_its_own_x_and_one_pseudo_column_needs_one_step() {
        // X1 Y1 X2 Y2 S: Y2 has its own X2 at step 0.001, so its matrix range is X2's.
        let (mut p, book, y1, s) = cwt_sheet(40, 0.0, &[1.0, 2.0]);
        let x2: Vec<f64> = (0..40).map(|i| 0.001 * i as f64).collect();
        let y2d: Vec<f64> = (0..40).map(|i| (i as f64 * 0.3).cos()).collect();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(x2)).unwrap();
        let y2 = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y2d)).unwrap();
        let matrix_only = cwt_spec(s, CwtWavelet::Morlet, 5.0, false, true);
        p.analyze(&request(&[y2], Tool::ContinuousWavelet(matrix_only))).unwrap();
        let m = &p.matrix_books().next().unwrap().sheets[0];
        assert_eq!((m.x_from, m.x_to), (0.0, 0.039), "its own X2, not X1");
        // A pseudo-frequency column for both signals is refused: their steps differ (0.5 and 0.001).
        let both = cwt_spec(s, CwtWavelet::Morlet, 5.0, true, false);
        let e = p.analyze(&request(&[y1, y2], Tool::ContinuousWavelet(both))).unwrap_err();
        assert!(e.to_string().contains("different X steps"), "{e}");
    }
}
