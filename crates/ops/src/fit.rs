//! Fitting a model to worksheet columns.
//!
//! [`prepare`] checks everything that needs no data, [`run`] looks the columns up in a project
//! and fits. The text of the errors names the command-line options; they have the same names
//! as the fields of [`FitSpec`].

use crate::analyze::row_range;
use crate::pick::{named_columns, pick_book, pick_sheet};
use anyhow::{Context, Result, anyhow, bail};
use argos_core::analysis::RowRange;
use argos_core::fitting::XErrSettings;
use argos_core::fitting::{
    Algorithm, BandChoice, CompareOutcome, FindOptions, FitModel, FitOutcome, FitRequest, FitWeighting,
    MultiRegOutcome, MultiRegRequest, ParamSetting, RankOutcome, SurfaceColumns, builtin_functions, surface_functions,
};
use argos_core::{ColumnId, Project, WindowId};
use argos_fit::xerr::XErrMethod;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// How points are weighted.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WeightKind {
    #[default]
    None,
    Instrumental,
    Statistical,
    Direct,
}

/// The iteration algorithm of a nonlinear fit.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AlgorithmKind {
    /// Levenberg Marquardt.
    #[default]
    Lm,
    Simplex,
    /// Orthogonal distance regression.
    Odr,
}

/// Bands around the fitted curve.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BandKind {
    #[default]
    None,
    Confidence,
    Prediction,
    Both,
}

/// What to fit. The defaults are those of the command line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FitSpec {
    /// linear, poly:ORDER or a built-in function name.
    pub model: String,
    /// A formula to fit instead of `model`; its parameters are in `params`.
    pub formula: Option<String>,
    pub params: Vec<String>,
    /// An Origin .FDF file that defines the function.
    pub fdf: Option<PathBuf>,
    /// Starting values, each "NAME=VALUE".
    pub init: Vec<String>,
    /// Parameters held at a value, each "NAME=VALUE".
    pub fix: Vec<String>,
    /// Bounds, each "NAME=LOW:HIGH" (a side may be empty).
    pub bounds: Vec<String>,
    pub weight: WeightKind,
    pub yerr: Vec<String>,
    pub xerr: Option<String>,
    /// For `linearx`: "york" (default), "fv" or "deming" (Origin's Computation Method).
    pub xerr_method: Option<String>,
    /// For York: the correlation between the x and y errors.
    pub xy_correlation: Option<f64>,
    /// For Deming: the standard deviations of x and of y.
    pub sd_x: Option<f64>,
    pub sd_y: Option<f64>,
    /// Multiple linear regression on these columns.
    pub regress: Vec<String>,
    /// With `regress`: best subset selection over those columns (T347).
    pub best_subsets: bool,
    /// With `best_subsets`: predictors that must be in every model.
    pub force: Vec<String>,
    /// With `best_subsets`: the largest number of predictors in a model.
    pub max_predictors: Option<usize>,
    /// Compare `model` with this model.
    pub compare: Option<String>,
    /// Rank these built-in functions.
    pub rank: Vec<String>,
    pub no_scale_errors: bool,
    /// Add Origin's Covariance Matrix to the parameter sheet.
    pub covariance_matrix: bool,
    /// Add Origin's Correlation Matrix to the parameter sheet.
    pub correlation_matrix: bool,
    pub global: bool,
    pub share: Vec<String>,
    /// One fit of all the columns joined together (T836). Refused with --global, --regress, --compare, --rank and --z.
    pub concatenate: bool,
    pub confidence: f64,
    pub bands: BandKind,
    /// Confidence level of the bands in percent.
    pub level: f64,
    pub algorithm: AlgorithmKind,
    /// `None`: 400, and Origin's 100 for `rank`.
    pub max_iterations: Option<usize>,
    pub tolerance: f64,
    /// Auto Parameter Initialization off (T331).
    pub no_auto_init: bool,
    /// ROUT at this Q in percent (T535).
    pub rout: Option<f64>,
    /// Mask the outliers that ROUT leaves out, in the Y column (T535; needs `rout`).
    pub mask_outliers: bool,
    /// Y values to find X for on the fitted curve, and X values to find Y for (T779).
    pub find_x: Option<Vec<f64>>,
    pub find_y: Option<Vec<f64>>,
    /// The number of X columns (solutions) of `find_x`.
    pub find_x_columns: usize,
    /// Add the 95 % confidence limits to both.
    pub find_limits: bool,
    /// Residual analysis and residual plots (T799).
    pub residuals: crate::fit_residuals::ResidualSpec,
    pub y: Vec<String>,
    pub book: Option<String>,
    pub sheet: Option<String>,
    pub rows: Option<String>,
    pub x_range: Option<String>,
    /// A surface fit `z = f(x, y)`: the Z column. `y` then holds the Y column (first entry) and
    /// `x` the X column; either one left out is the sheet's own (fitting.md section 15).
    pub z: Option<String>,
    pub x: Option<String>,
}

impl Default for FitSpec {
    fn default() -> Self {
        Self {
            model: "linear".to_string(),
            formula: None,
            params: Vec::new(),
            fdf: None,
            init: Vec::new(),
            fix: Vec::new(),
            bounds: Vec::new(),
            weight: WeightKind::None,
            yerr: Vec::new(),
            xerr: None,
            xerr_method: None,
            xy_correlation: None,
            sd_x: None,
            sd_y: None,
            regress: Vec::new(),
            best_subsets: false,
            force: Vec::new(),
            max_predictors: None,
            compare: None,
            rank: Vec::new(),
            no_scale_errors: false,
            covariance_matrix: false,
            correlation_matrix: false,
            global: false,
            share: Vec::new(),
            concatenate: false,
            confidence: 0.95,
            bands: BandKind::None,
            level: 95.0,
            algorithm: AlgorithmKind::Lm,
            max_iterations: None,
            tolerance: 1e-9,
            no_auto_init: false,
            rout: None,
            mask_outliers: false,
            find_x: None,
            find_y: None,
            find_x_columns: 1,
            find_limits: false,
            residuals: Default::default(),
            y: Vec::new(),
            book: None,
            sheet: None,
            rows: None,
            x_range: None,
            z: None,
            x: None,
        }
    }
}

/// Reads `--model`: `linear`, `poly:N` or a built-in function name.
pub fn model_from(text: &str) -> Result<FitModel> {
    let t = text.trim();
    if t.eq_ignore_ascii_case("linear") || t.eq_ignore_ascii_case("line") {
        return Ok(FitModel::Linear);
    }
    if t.eq_ignore_ascii_case("linearx") || t.eq_ignore_ascii_case("xerror") {
        return Ok(FitModel::LinearXError);
    }
    let lower = t.to_ascii_lowercase();
    if let Some(order) = lower.strip_prefix("poly:").or_else(|| lower.strip_prefix("polynomial:")) {
        let order: usize = order
            .trim()
            .parse()
            .map_err(|_| anyhow!("'{t}': the polynomial order must be a whole number, as in poly:3"))?;
        if !(1..=9).contains(&order) {
            bail!("the polynomial order must be between 1 and 9, not {order}");
        }
        return Ok(FitModel::Polynomial { order });
    }
    if lower == "poly" || lower == "polynomial" {
        bail!("give the polynomial order, for example --model poly:2");
    }
    Ok(FitModel::BuiltIn(t.to_string()))
}

/// Reads `NAME=VALUE`.
pub fn name_value(text: &str, option: &str) -> Result<(String, f64)> {
    let (name, value) = text
        .split_once('=')
        .ok_or_else(|| anyhow!("{option} '{text}' must be written NAME=VALUE, for example {option} xc=0.45"))?;
    let v: f64 = value.trim().parse().map_err(|_| anyhow!("{option} '{text}': '{}' is not a number", value.trim()))?;
    if !v.is_finite() {
        bail!("{option} '{text}': the value must be a finite number");
    }
    Ok((name.trim().to_string(), v))
}

/// Reads `NAME=LOW:HIGH`, where either side may be empty.
pub fn name_bounds(text: &str) -> Result<(String, Option<f64>, Option<f64>)> {
    let err = || anyhow!("--bounds '{text}' must be written NAME=LOW:HIGH, for example --bounds w=0: or A=0:100");
    let (name, range) = text.split_once('=').ok_or_else(err)?;
    let (lo, hi) = range.split_once(':').ok_or_else(err)?;
    let side = |s: &str| -> Result<Option<f64>> {
        let s = s.trim();
        if s.is_empty() { Ok(None) } else { s.parse().map(Some).map_err(|_| err()) }
    };
    Ok((name.trim().to_string(), side(lo)?, side(hi)?))
}

/// Collects init, fix and bounds into one setting per parameter name.
pub fn settings_from(a: &FitSpec) -> Result<Vec<ParamSetting>> {
    let mut out: Vec<ParamSetting> = Vec::new();
    fn entry<'a>(out: &'a mut Vec<ParamSetting>, name: &str) -> &'a mut ParamSetting {
        if let Some(i) = out.iter().position(|s| s.name == name) {
            return &mut out[i];
        }
        out.push(ParamSetting { name: name.to_string(), ..Default::default() });
        out.last_mut().expect("just pushed")
    }
    for t in &a.init {
        let (n, v) = name_value(t, "--init")?;
        entry(&mut out, &n).initial = Some(v);
    }
    for t in &a.fix {
        let (n, v) = name_value(t, "--fix")?;
        let s = entry(&mut out, &n);
        s.initial = Some(v);
        s.fixed = true;
    }
    for t in &a.bounds {
        let (n, lo, hi) = name_bounds(t)?;
        let s = entry(&mut out, &n);
        s.lower = lo;
        s.upper = hi;
    }
    Ok(out)
}

/// One built-in fit function.
#[derive(Clone, Debug, Serialize)]
pub struct ModelInfo {
    pub name: String,
    pub category: String,
    pub parameters: Vec<String>,
    pub priority: String,
}

/// The built-in fit functions, sorted by priority, category and name.
pub fn list_models() -> Vec<ModelInfo> {
    let mut functions = builtin_functions();
    functions.extend(surface_functions());
    functions.sort_by(|a, b| a.priority.cmp(&b.priority).then(a.category.cmp(&b.category)).then(a.name.cmp(&b.name)));
    functions
        .into_iter()
        .map(|f| ModelInfo { name: f.name, category: f.category, parameters: f.params, priority: f.priority })
        .collect()
}

/// What a spec says without looking at any data.
pub struct Prepared {
    pub model: FitModel,
    pub params: Vec<ParamSetting>,
    pub rows: RowRange,
    pub weighting: FitWeighting,
    pub bands: BandChoice,
    pub algorithm: Algorithm,
    /// The Linear Fit with X Error options (T832); the defaults for other models.
    pub xerr: XErrSettings,
}

/// The Linear Fit with X Error options of a spec: refused for other models, and for an option of another
/// computation method (T832).
fn xerr_settings(a: &FitSpec, model: &FitModel) -> Result<XErrSettings> {
    let given = a.xerr_method.is_some() || a.xy_correlation.is_some() || a.sd_x.is_some() || a.sd_y.is_some();
    if !given {
        return Ok(XErrSettings::default());
    }
    if *model != FitModel::LinearXError {
        bail!("--xerr-method, --xy-corr, --sd-x and --sd-y belong to --model linearx (a straight line with X error)");
    }
    let method = match a.xerr_method.as_deref().map(str::to_ascii_lowercase).as_deref() {
        None | Some("york") => XErrMethod::York,
        Some("fv") => XErrMethod::Fv,
        Some("deming") => XErrMethod::Deming,
        Some(other) => bail!("--xerr-method is york, fv or deming, not '{other}'"),
    };
    if a.xy_correlation.is_some() && method != XErrMethod::York {
        bail!("--xy-corr belongs to --xerr-method york (the correlation of the X and Y errors)");
    }
    if (a.sd_x.is_some() || a.sd_y.is_some()) && method != XErrMethod::Deming {
        bail!("--sd-x and --sd-y belong to --xerr-method deming");
    }
    Ok(XErrSettings {
        method,
        correlation: a.xy_correlation.unwrap_or(0.0),
        sd_x: a.sd_x.unwrap_or(1.0),
        sd_y: a.sd_y.unwrap_or(1.0),
    })
}

/// Checks the numbers of the spec and reads the model, parameter settings and row range.
pub fn prepare(a: &FitSpec) -> Result<Prepared> {
    if !(a.confidence > 0.0 && a.confidence < 1.0) {
        bail!("--confidence must be between 0 and 1, for example 0.95");
    }
    if !(a.level > 0.0 && a.level < 100.0) {
        bail!("--level is a percentage between 0 and 100, for example --level 95");
    }
    if a.max_iterations == Some(0) {
        bail!("--max-iterations must be at least 1");
    }
    if !(a.tolerance > 0.0 && a.tolerance.is_finite()) {
        bail!("--tolerance must be a positive number, for example 1e-9");
    }
    let bands = match a.bands {
        BandKind::None => BandChoice::None,
        BandKind::Confidence => BandChoice::Confidence,
        BandKind::Prediction => BandChoice::Prediction,
        BandKind::Both => BandChoice::Both,
    };
    if a.find_x.is_some() || a.find_y.is_some() {
        let no_curve = [
            (!a.regress.is_empty(), "--regress"),
            (a.compare.is_some(), "--compare"),
            (!a.rank.is_empty(), "--rank"),
            (a.z.is_some(), "a surface fit (--z)"),
        ];
        if let Some((_, name)) = no_curve.iter().find(|(on, _)| *on) {
            bail!("--find-x and --find-y work with a fitted curve, not with {name}");
        }
    } else if a.find_limits || a.find_x_columns != 1 {
        bail!("--find-ci and --find-x-columns belong to --find-x and --find-y; add one of them");
    }
    let no_single_fit = [
        (a.best_subsets, "--best-subsets"),
        (a.compare.is_some(), "--compare"),
        (!a.rank.is_empty(), "--rank"),
        (a.z.is_some(), "a surface fit (--z)"),
    ];
    a.residuals.check(no_single_fit.iter().find(|(on, _)| *on).map(|(_, name)| *name))?;
    // Only one nonlinear fit runs ROUT, so only it leaves outliers out to mask; any other request would be taken
    // and nothing masked, without a word (T535). MCP and the CLI both come here.
    if a.mask_outliers {
        if a.rout.is_none() {
            bail!("--mask-outliers needs --rout: the outliers are those that ROUT leaves out");
        }
        let no_rout = [
            (a.global, "--global"),
            (!a.regress.is_empty(), "--regress"),
            (a.best_subsets, "--best-subsets"),
            (a.compare.is_some(), "--compare"),
            (!a.rank.is_empty(), "--rank"),
            (a.z.is_some(), "a surface fit (--z)"),
        ];
        if let Some((_, name)) = no_rout.iter().find(|(on, _)| *on) {
            bail!("--mask-outliers does not work with {name}; it masks the outliers of one nonlinear fit");
        }
    }
    let model = match (&a.formula, &a.fdf) {
        (Some(f), _) => {
            FitModel::Formula { formula: f.clone(), params: a.params.iter().map(|p| p.trim().to_string()).collect() }
        }
        (None, Some(path)) => {
            let text =
                argos_io::read_text_file(path).with_context(|| format!("could not read '{}'", path.display()))?;
            FitModel::Fdf(text)
        }
        (None, None) => model_from(&a.model)?,
    };
    let params = settings_from(a)?;
    let rows = row_range(a.rows.as_deref(), a.x_range.as_deref())?;
    let weighting = match a.weight {
        WeightKind::None => FitWeighting::None,
        WeightKind::Instrumental => FitWeighting::Instrumental,
        WeightKind::Statistical => FitWeighting::Statistical,
        WeightKind::Direct => FitWeighting::Direct,
    };
    let algorithm = match a.algorithm {
        AlgorithmKind::Lm => Algorithm::LevenbergMarquardt,
        AlgorithmKind::Simplex => Algorithm::Simplex,
        AlgorithmKind::Odr => Algorithm::OrthogonalDistance,
    };
    // --rank brings its own functions.
    let closed_form =
        a.rank.is_empty() && matches!(model, FitModel::Linear | FitModel::Polynomial { .. } | FitModel::LinearXError);
    if algorithm != Algorithm::LevenbergMarquardt && (closed_form || !a.regress.is_empty()) {
        bail!(
            "--algorithm belongs to a nonlinear function; for a straight line with X errors use --model linearx \
             (or the function Line)"
        );
    }
    if a.xerr.is_some() && algorithm != Algorithm::OrthogonalDistance && model != FitModel::LinearXError {
        bail!("--xerr needs --algorithm odr (or --model linearx for a straight line)");
    }
    let xerr = xerr_settings(a, &model)?;
    Ok(Prepared { model, params, rows, weighting, bands, algorithm, xerr })
}

/// What a fit produced.
pub enum FitRun {
    /// One outcome per fitted column. A global fit has a summary line first.
    Fits {
        summary: Option<String>,
        outcomes: Vec<FitOutcome>,
        columns: Vec<ColumnId>,
    },
    Regression(MultiRegOutcome),
    Comparison(CompareOutcome),
    Ranking(RankOutcome),
    BestSubsets(argos_core::fitting::BestSubsetOutcome),
}

/// The result of [`run`].
pub struct FitResult {
    pub book: WindowId,
    pub run: FitRun,
}

impl FitResult {
    /// The sheet of the book that holds the (first) result, for exporting.
    pub fn result_sheet(&self) -> usize {
        match &self.run {
            FitRun::Fits { outcomes, .. } => outcomes[0].param_sheet,
            FitRun::Regression(o) => o.param_sheet,
            FitRun::Comparison(o) => o.sheet,
            FitRun::Ranking(o) => o.sheet,
            FitRun::BestSubsets(o) => o.sheet,
        }
    }
}

/// Fits the columns the spec names.
pub fn run(project: &mut Project, a: &FitSpec, prepared: &Prepared) -> Result<FitResult> {
    // clap's `requires` is skipped when --model is given explicitly (it conflicts with --formula),
    // so the rule that --params belongs to --formula is also checked here.
    if a.formula.is_none() && !a.params.is_empty() {
        bail!("--params names the parameters of --formula; add --formula, or drop --params");
    }
    let weighting = prepared.weighting;
    if a.concatenate {
        // MCP and the CLI both come here, so the refusals are checked here, not only by clap.
        let others = [
            (a.global, "--global"),
            (!a.regress.is_empty(), "--regress"),
            (a.compare.is_some(), "--compare"),
            (!a.rank.is_empty(), "--rank"),
            (a.z.is_some(), "--z"),
        ];
        if let Some((_, name)) = others.iter().find(|(on, _)| *on) {
            bail!("--concatenate does not work with {name}; a concatenated fit is one fit of all the --y columns");
        }
    }
    if a.z.is_some() {
        return run_surface(project, a, prepared);
    }
    if a.x.is_some() {
        bail!("--x names the X column of a surface fit; add --z with the Z column, or drop --x");
    }
    let book = pick_book(project, a.book.as_deref())?;
    let sheet = pick_sheet(project, book, a.sheet.as_deref())?;
    let errors = named_columns(project, book, sheet, &a.yerr)?;
    if !errors.is_empty() && !matches!(weighting, FitWeighting::Instrumental | FitWeighting::Direct) {
        bail!("--yerr names the error or weight columns of --weight instrumental or direct; add one of them");
    }
    let x_error = match &a.xerr {
        Some(n) => named_columns(project, book, sheet, std::slice::from_ref(n))?.first().copied(),
        None => None,
    };
    let columns: Vec<ColumnId> = if a.y.is_empty() {
        // Error columns given with --yerr or --xerr are not fitted themselves.
        project
            .default_fit_columns(book, sheet)
            .into_iter()
            .filter(|c| !errors.contains(c) && x_error != Some(*c))
            .collect()
    } else {
        named_columns(project, book, sheet, &a.y)?
    };
    if columns.is_empty() {
        bail!("there are no numeric Y columns to fit; name them with --y");
    }
    if errors.len() > 1 && errors.len() != columns.len() {
        bail!(
            "--yerr names {} columns for {} fitted columns; give one error column for all, or one per --y column",
            errors.len(),
            columns.len()
        );
    }
    let mut requests = Vec::new();
    for (i, y) in columns.iter().enumerate() {
        let mut request = FitRequest::new(*y, prepared.model.clone());
        request.rows = prepared.rows;
        request.params = prepared.params.clone();
        request.weighting = weighting;
        request.y_error = errors.get(i).or(errors.first()).copied();
        request.confidence_level = a.confidence;
        request.bands = prepared.bands;
        request.band_level = a.level / 100.0;
        request.algorithm = prepared.algorithm;
        request.max_iterations = a.max_iterations.unwrap_or(400);
        request.tolerance = a.tolerance;
        request.auto_init = !a.no_auto_init;
        request.rout = a.rout.map(|q| q / 100.0);
        request.mask_outliers = a.mask_outliers;
        request.scale_errors = !a.no_scale_errors;
        request.covariance_matrix = a.covariance_matrix;
        request.correlation_matrix = a.correlation_matrix;
        request.x_error = x_error;
        request.xerr = prepared.xerr;
        let find = |values: &Option<Vec<f64>>, x_columns: usize| {
            values.clone().map(|values| FindOptions { values, x_columns, limits: a.find_limits })
        };
        request.find_x = find(&a.find_x, a.find_x_columns);
        request.find_y = find(&a.find_y, 1);
        request.residuals = a.residuals.options();
        requests.push(request);
    }
    if !a.regress.is_empty() && a.x_range.is_some() {
        bail!("--x-range does not work with --regress, which has several X columns; choose the rows with --rows");
    }
    if !a.regress.is_empty() && a.best_subsets {
        let x = named_columns(project, book, sheet, &a.regress)?;
        let forced = named_columns(project, book, sheet, &a.force)?;
        for (name, id) in a.force.iter().zip(&forced) {
            if !x.contains(id) {
                bail!("--force {} is not one of the --regress columns", name.trim());
            }
        }
        let request = argos_core::fitting::BestSubsetRequest {
            y: columns[0],
            x,
            forced,
            max_size: a.max_predictors,
            rows: prepared.rows,
        };
        return Ok(FitResult { book, run: FitRun::BestSubsets(project.best_subsets(&request)?) });
    }
    if !a.regress.is_empty() {
        return Ok(FitResult {
            book,
            run: FitRun::Regression(regress(project, a, prepared.rows, book, sheet, columns[0])?),
        });
    }
    if let Some(other) = &a.compare {
        let mut second = requests[0].clone();
        second.model = model_from(other)?;
        second.params = Vec::new();
        let out = project.compare_models(&requests[0], &second)?;
        return Ok(FitResult { book, run: FitRun::Comparison(out) });
    }
    if !a.rank.is_empty() {
        let out = project.rank_models(&requests[0], &a.rank, a.max_iterations)?;
        return Ok(FitResult { book, run: FitRun::Ranking(out) });
    }
    if a.concatenate {
        let out = project.fit_concatenated(&requests)?;
        return Ok(FitResult { book, run: FitRun::Fits { summary: None, outcomes: vec![out], columns } });
    }
    let (summary, outcomes) = if a.global {
        let multi = project.fit_multi(&requests, Some(&a.share))?;
        (Some(multi.message), multi.outcomes)
    } else {
        let mut outcomes = Vec::new();
        for request in &requests {
            outcomes.push(project.fit(request)?);
        }
        (None, outcomes)
    };
    Ok(FitResult { book, run: FitRun::Fits { summary, outcomes, columns } })
}

/// A surface fit `z = f(x, y)`: --z is the Z column, --y (first entry) the Y column and --x the X
/// column; the two left out are the sheet's own (the X column to the left of Z, the nearest Y
/// column to its left).
fn run_surface(project: &mut Project, a: &FitSpec, prepared: &Prepared) -> Result<FitResult> {
    let unsupported = [
        (a.global, "--global"),
        (!a.regress.is_empty(), "--regress"),
        (a.compare.is_some(), "--compare"),
        (!a.rank.is_empty(), "--rank"),
        (a.xerr.is_some(), "--xerr"),
        (
            a.xerr_method.is_some() || a.xy_correlation.is_some() || a.sd_x.is_some() || a.sd_y.is_some(),
            "--xerr-method",
        ),
        (prepared.bands != BandChoice::None, "--bands"),
    ];
    if let Some((_, name)) = unsupported.iter().find(|(on, _)| *on) {
        bail!("{name} does not work with a surface fit (--z)");
    }
    if a.y.len() > 1 {
        bail!("a surface fit takes one --y column, the Y column of the surface");
    }
    let book = pick_book(project, a.book.as_deref())?;
    let sheet = pick_sheet(project, book, a.sheet.as_deref())?;
    let one = |name: &Option<String>| -> Result<Option<ColumnId>> {
        match name {
            Some(n) => Ok(named_columns(project, book, sheet, std::slice::from_ref(n))?.first().copied()),
            None => Ok(None),
        }
    };
    let z = one(&a.z)?.expect("--z is set");
    let (x, y) = (one(&a.x)?, named_columns(project, book, sheet, &a.y)?.first().copied());
    let errors = named_columns(project, book, sheet, &a.yerr)?;
    if !errors.is_empty() && !matches!(prepared.weighting, FitWeighting::Instrumental | FitWeighting::Direct) {
        bail!("--yerr names the error or weight columns of --weight instrumental or direct; add one of them");
    }
    let mut request = FitRequest::new(z, prepared.model.clone());
    request.surface = Some(SurfaceColumns { x, y });
    request.rows = prepared.rows;
    request.params = prepared.params.clone();
    request.weighting = prepared.weighting;
    request.y_error = errors.first().copied();
    request.confidence_level = a.confidence;
    request.algorithm = prepared.algorithm;
    request.max_iterations = a.max_iterations.unwrap_or(400);
    request.tolerance = a.tolerance;
    request.auto_init = !a.no_auto_init;
    request.scale_errors = !a.no_scale_errors;
    request.covariance_matrix = a.covariance_matrix;
    request.correlation_matrix = a.correlation_matrix;
    let outcome = project.fit(&request)?;
    Ok(FitResult { book, run: FitRun::Fits { summary: None, outcomes: vec![outcome], columns: vec![z] } })
}

fn regress(
    project: &mut Project,
    a: &FitSpec,
    rows: RowRange,
    book: WindowId,
    sheet: usize,
    y: ColumnId,
) -> Result<MultiRegOutcome> {
    let xs = named_columns(project, book, sheet, &a.regress)?;
    let mut request = MultiRegRequest::new(y, xs);
    request.rows = rows;
    request.confidence_level = a.confidence;
    request.residuals = a.residuals.options();
    for text in &a.fix {
        let (n, v) = name_value(text, "--fix")?;
        if n != "Intercept" {
            bail!("--fix with --regress holds only the Intercept, as in --fix Intercept=0");
        }
        request.fix_intercept = Some(v);
    }
    Ok(project.fit_multiple_regression(&request)?)
}

/// The sheets of Find X from Y and Find Y from X of a fit: name, column titles and rows, for printing and replies.
pub fn find_tables(project: &Project, outcome: &FitOutcome) -> Vec<FoundTable> {
    let sheets = project.workbook(outcome.book).map(|b| b.sheets.as_slice()).unwrap_or_default();
    [outcome.find_x_sheet, outcome.find_y_sheet]
        .into_iter()
        .flatten()
        .filter_map(|i| sheets.get(i))
        .map(|s| {
            let columns: Vec<&[f64]> = s.columns.iter().filter_map(|c| c.numeric()).collect();
            let rows = columns.first().map_or(0, |c| c.len());
            FoundTable {
                sheet: s.name.clone(),
                columns: s.columns.iter().map(|c| c.long_name.trim_start_matches("Enter ").replace(':', "")).collect(),
                rows: (0..rows)
                    .map(|r| columns.iter().map(|c| c.get(r).copied().unwrap_or(f64::NAN)).collect())
                    .collect(),
            }
        })
        .collect()
}

/// One sheet of [`find_tables`].
#[derive(Clone, Debug, PartialEq)]
pub struct FoundTable {
    pub sheet: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<f64>>,
}

/// The columns that a graph of a fit shows: all of them for a concatenated fit (one outcome for several
/// columns, T836), else the first one.
pub fn plot_sources(columns: &[ColumnId], outcomes: usize) -> &[ColumnId] {
    if outcomes == 1 { columns } else { &columns[..columns.len().min(1)] }
}

/// The graph of a fit: the one it made, or a new one showing the data and the fitted curve.
pub fn fit_graph(project: &mut Project, outcome: &FitOutcome, source: ColumnId) -> Result<WindowId> {
    fit_graph_columns(project, outcome, &[source])
}

/// [`fit_graph`] for one or more data columns: a new graph shows all of them and one curve (T836).
pub fn fit_graph_columns(project: &mut Project, outcome: &FitOutcome, sources: &[ColumnId]) -> Result<WindowId> {
    if outcome.surface {
        bail!(
            "a surface fit has no 2D graph (--plot is for curve fits); the fitted surface is in the FitSurfaceCurve sheet"
        );
    }
    Ok(match outcome.graphs.first() {
        Some(g) => *g,
        None => project.plot_fit_columns(outcome, sources)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_read_from_text() {
        assert_eq!(model_from("linear").unwrap(), FitModel::Linear);
        assert_eq!(model_from("poly:3").unwrap(), FitModel::Polynomial { order: 3 });
        assert_eq!(model_from("Polynomial:2").unwrap(), FitModel::Polynomial { order: 2 });
        assert_eq!(model_from("Gauss").unwrap(), FitModel::BuiltIn("Gauss".into()));
        assert!(model_from("poly").is_err());
        assert!(model_from("poly:0").is_err());
        assert!(model_from("poly:x").is_err());
    }

    #[test]
    fn parameter_options_are_read() {
        assert_eq!(name_value("xc=0.45", "--init").unwrap(), ("xc".into(), 0.45));
        assert_eq!(name_value(" A = -2 ", "--init").unwrap(), ("A".into(), -2.0));
        assert!(name_value("xc", "--init").is_err());
        assert!(name_value("xc=abc", "--init").is_err());
        assert!(name_value("xc=inf", "--init").is_err());
        assert_eq!(name_bounds("w=0:").unwrap(), ("w".into(), Some(0.0), None));
        assert_eq!(name_bounds("A=:5").unwrap(), ("A".into(), None, Some(5.0)));
        assert_eq!(name_bounds("A=-1:5").unwrap(), ("A".into(), Some(-1.0), Some(5.0)));
        assert!(name_bounds("A=1").is_err());
        assert!(name_bounds("A=x:1").is_err());
    }

    #[test]
    fn the_defaults_are_those_of_the_command_line() {
        let a = FitSpec::default();
        assert_eq!((a.model.as_str(), a.max_iterations, a.confidence, a.level), ("linear", None, 0.95, 95.0));
        assert!(prepare(&a).is_ok());
    }

    #[test]
    fn mask_outliers_is_refused_where_no_outlier_is_left_out() {
        // T535: the request is taken only for one nonlinear fit with ROUT; every other kind says so, not silently.
        let refused = |edit: &dyn Fn(&mut FitSpec)| {
            let mut a = FitSpec { mask_outliers: true, rout: Some(1.0), model: "ExpDec1".into(), ..FitSpec::default() };
            edit(&mut a);
            match prepare(&a) {
                Ok(_) => panic!("accepted"),
                Err(e) => format!("{e:#}"),
            }
        };
        assert!(prepare(&FitSpec { mask_outliers: true, rout: Some(1.0), ..FitSpec::default() }).is_ok());
        assert!(refused(&|a| a.rout = None).contains("needs --rout"));
        assert!(refused(&|a| a.global = true).contains("--global"));
        assert!(refused(&|a| a.regress = vec!["a".into()]).contains("--regress"));
        assert!(refused(&|a| a.best_subsets = true).contains("--best-subsets"));
        assert!(refused(&|a| a.compare = Some("ExpDec2".into())).contains("--compare"));
        assert!(refused(&|a| a.rank = vec!["ExpDec2".into()]).contains("--rank"));
        assert!(refused(&|a| a.z = Some("z".into())).contains("surface fit"));
        // Without the flag, the same requests are accepted and nothing is said.
        let plain = FitSpec { rout: Some(1.0), global: true, ..FitSpec::default() };
        assert!(prepare(&plain).is_ok());
    }
}
