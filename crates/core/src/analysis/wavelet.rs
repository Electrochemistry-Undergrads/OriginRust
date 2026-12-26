//! The discrete wavelet tools of `Project::analyze` (Analysis > Signal Processing > Wavelet: Decompose,
//! Reconstruction, Denoise, Smooth; T96, analysis-tools.md 19). The numbers come from
//! `argos_calc::wavelet`; this file reads the inputs and names the result columns as Origin does
//! (`DWT_CA1`, `DWT_CD1`, `IDWT_Result1`, `Denoised Y1`, `WT Smooth Y1`, with Origin's comments).
//! The columns go in the result sheet, as for the other signal tools.

use super::*;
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
        // As in Decompose (T676): a missing value is 0.
        let y = signal_values_with(inp.ys(), &inp.short, Missing::Zero)?;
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
) -> Result<(), AnalysisError> {
    let scales = {
        let end = scales.iter().rposition(|x| !x.is_nan()).map_or(0, |i| i + 1);
        signal_values(&scales[..end], scales_short)?
    };
    for inp in inputs {
        let y = inp.signal()?;
        let coefficients = argos_calc::cwt::cwt(&y, &scales, spec.wavelet, spec.param)
            .map_err(|e| AnalysisError::BadOption(format!("column {}: {e}", inp.short)))?;
        for c in coefficients {
            out.push(y_column(String::new(), format!("cwt of {}, {scales_short}", inp.short), c));
        }
    }
    Ok(())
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
        let spec = CwtSpec { scales: sc, wavelet: CwtWavelet::MexHat, param: 5.0 };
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
        let spec = CwtSpec { scales: sc, wavelet: CwtWavelet::Morlet, param: 5.0 };
        let e = p.analyze(&request(&[y], Tool::ContinuousWavelet(spec))).unwrap_err();
        assert!(e.to_string().contains("at least 1"), "{e}");
        let sc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![2.0])).unwrap();
        let spec = CwtSpec { scales: sc, wavelet: CwtWavelet::Morlet, param: 3.0 };
        assert!(p.analyze(&request(&[y], Tool::ContinuousWavelet(spec))).is_err());
    }
}
