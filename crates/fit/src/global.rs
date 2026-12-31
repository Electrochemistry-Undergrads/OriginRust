//! Global fit: one model fitted to several datasets at once, with some parameters shared
//! between the datasets and the rest fitted separately for each (Origin's "Global Fit" mode of
//! NLFit; the rules are in `docs/spec/fitting.md`, section 10).
//!
//! The datasets are stacked into one problem. A composite [`FitFunction`] has one parameter for
//! every shared parameter and one per dataset for every other one; its independent variable is
//! the position in the stacked data, from which the model looks up the dataset and the real x.
//! The ordinary engine ([`crate::nlsf`]) then does the rest, so bounds, fixed parameters,
//! weights, damping and stopping are exactly those of a single fit, and the statistics are those
//! of the stacked problem (points of all datasets, free parameters counted once).
//!
//! Parameter names of the composite problem follow Origin: the first dataset's copy of a
//! parameter keeps the plain name (`xc`), the copy of dataset k is `xc_k`, a shared parameter is
//! listed once under the plain name.

use std::sync::Arc;

use crate::choose::{best_of, for_all_points};
use crate::dist::f_upper_p;
use crate::nlsf::{Algorithm, FitFunction, FitOptions, Fitter, Model, ParamSpec};
use crate::report::{FitError, FitReport, Parameter, Statistics, Weighting};
use crate::rounding::{above, mean_and_spread, rounding_ss};
use crate::start::{Data, POINTS, WIDE, evenly, square_wave_within};

/// One dataset of a global fit.
#[derive(Debug, Clone, PartialEq)]
pub struct GlobalDataset {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
}

/// How the points of the datasets are weighted. The per-dataset vectors hold one value per point
/// of that dataset: errors for `Instrumental`, weights for `Direct`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum GlobalWeighting {
    #[default]
    None,
    Instrumental(Vec<Vec<f64>>),
    Statistical,
    Direct(Vec<Vec<f64>>),
}

/// A setting of one parameter of one dataset that differs from the function's own (Origin lets
/// each dataset's copy of a parameter have its own start value or be fixed at its own value). For a
/// shared parameter only dataset 0 counts.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamOverride {
    /// 0-based dataset.
    pub dataset: usize,
    /// Index of the parameter in the function.
    pub param: usize,
    /// Start value, or the value a fixed parameter is held at.
    pub initial: Option<f64>,
    pub fixed: Option<bool>,
}

/// Settings of a global fit.
#[derive(Debug, Clone)]
pub struct GlobalOptions {
    /// One flag per parameter of the function: shared between the datasets or not.
    pub shared: Vec<bool>,
    pub weighting: GlobalWeighting,
    pub max_iterations: usize,
    pub tolerance: f64,
    pub confidence_level: f64,
    /// See [`FitOptions::scale_errors`].
    pub scale_errors: Option<bool>,
    /// Settings that differ between the datasets' copies of a parameter.
    pub overrides: Vec<ParamOverride>,
    pub algorithm: Algorithm,
    /// See [`FitOptions::damping`].
    pub damping: Option<f64>,
}

impl GlobalOptions {
    /// Origin's defaults, with the given parameters shared.
    pub fn new(shared: Vec<bool>) -> Self {
        GlobalOptions {
            shared,
            weighting: GlobalWeighting::None,
            max_iterations: 400,
            tolerance: 1e-9,
            confidence_level: 0.95,
            scale_errors: None,
            overrides: Vec::new(),
            algorithm: Algorithm::LevenbergMarquardt,
            damping: None,
        }
    }
}

/// The result of a global fit.
#[derive(Debug, Clone, PartialEq)]
pub struct GlobalFit {
    /// The fit of the stacked problem: parameters of the composite function (see the module
    /// text), statistics and ANOVA of all points together, covariance of the composite
    /// parameters. `fitted` and `residuals` are in stacked order (dataset 1 first). The ANOVA
    /// corrected total uses the mean of each dataset (degrees of freedom: points minus datasets),
    /// as Origin's report does; R-square and adjusted R-square use the mean of all points.
    pub combined: FitReport,
    /// The same fit seen from each dataset, in the parameter order of the function: the values,
    /// errors and limits of the parameters that dataset uses (a shared parameter appears in every
    /// one), its own number of points, residual sum of squares and R-square, and the degrees of
    /// freedom and reduced chi-square of the whole fit. `covariance` is that of the function's
    /// parameters (shared parameters have the same variance in every dataset).
    pub datasets: Vec<FitReport>,
}

/// The parameter name of dataset `d` (0-based): the plain name for the first one, `name_k` for
/// dataset k (1-based) after it.
pub fn dataset_param_name(name: &str, d: usize) -> String {
    if d == 0 { name.to_string() } else { format!("{name}_{}", d + 1) }
}

/// The model of the stacked problem.
pub struct Stacked {
    inner: FitFunction,
    /// X and the dataset of every point of the stack.
    x: Vec<f64>,
    owner: Vec<usize>,
    /// The composite parameter of each parameter of each dataset.
    map: Vec<Vec<usize>>,
}

impl Stacked {
    /// The values at these positions in the stack; NaN beyond its end. The function is prepared once for each dataset.
    pub(crate) fn values(&self, params: &[f64], positions: &[f64]) -> Vec<f64> {
        let owner = |pos: f64| self.owner.get(pos as usize).copied();
        let mut out = Vec::with_capacity(positions.len());
        for part in positions.chunk_by(|a, b| owner(*a) == owner(*b)) {
            let Some(d) = owner(part[0]) else {
                out.extend(part.iter().map(|_| f64::NAN));
                continue;
            };
            let own: Vec<f64> = self.map[d].iter().map(|&c| params[c]).collect();
            self.inner.with_curve(&own, |curve| out.extend(part.iter().map(|&k| curve(self.x[k as usize]))));
        }
        out
    }
}

/// Fits `func` to all `datasets` at once.
pub fn fit_global(func: &FitFunction, datasets: &[GlobalDataset], opts: &GlobalOptions) -> Result<GlobalFit, FitError> {
    let np = func.params.len();
    let nd = datasets.len();
    if nd == 0 {
        return Err(FitError::Failed("a global fit needs at least one dataset".into()));
    }
    if opts.shared.len() != np {
        return Err(FitError::BadFunction(format!(
            "{} sharing flags for {np} parameters of {}",
            opts.shared.len(),
            func.name
        )));
    }
    for ds in datasets {
        if ds.x.len() != ds.y.len() {
            return Err(FitError::LengthMismatch { x: ds.x.len(), y: ds.y.len() });
        }
    }
    let per_set_len = |v: &Vec<Vec<f64>>| -> Result<(), FitError> {
        if v.len() != nd {
            return Err(FitError::Failed(format!("{} weight or error columns for {nd} datasets", v.len())));
        }
        for (d, w) in v.iter().enumerate() {
            if w.len() != datasets[d].x.len() {
                return Err(FitError::LengthMismatch { x: datasets[d].x.len(), y: w.len() });
            }
        }
        Ok(())
    };
    // Weights of every point (NaN: the point is left out), then stacked.
    let mut weights: Vec<Vec<f64>> = Vec::with_capacity(nd);
    match &opts.weighting {
        GlobalWeighting::None => weights.extend(datasets.iter().map(|d| vec![1.0; d.x.len()])),
        GlobalWeighting::Instrumental(e) => {
            per_set_len(e)?;
            // As the single fits (T705): a negative error weighs as its absolute value, an error of 0 stops the fit.
            // Only points that take part count (a 0 error on a masked or empty row leaves that row out).
            let zero = datasets
                .iter()
                .zip(e)
                .any(|(d, e)| e.iter().enumerate().any(|(i, e)| *e == 0.0 && d.x[i].is_finite() && d.y[i].is_finite()));
            if zero {
                return Err(FitError::Failed(
                    "instrumental weighting needs errors other than zero (the weight is 1/err^2); \
                     a point with an error of 0 cannot be weighted"
                        .to_string(),
                ));
            }
            weights.extend(e.iter().map(|e| e.iter().map(|e| 1.0 / (e * e)).collect()));
        }
        GlobalWeighting::Direct(w) => {
            per_set_len(w)?;
            weights.extend(w.iter().map(|w| w.iter().map(|w| if *w > 0.0 { *w } else { f64::NAN }).collect()));
        }
        GlobalWeighting::Statistical => {
            for d in datasets {
                if d.y.contains(&0.0) {
                    return Err(FitError::Failed(
                        "statistical weighting needs y different from zero (the weight is 1/|y|); \
                         a point with y = 0 cannot be weighted"
                            .to_string(),
                    ));
                }
                weights.push(d.y.iter().map(|v| 1.0 / v.abs()).collect());
            }
        }
    }

    let mut stack_x = Vec::new();
    let mut stack_y = Vec::new();
    let mut stack_w = Vec::new();
    let mut start = Vec::with_capacity(nd + 1);
    for (d, ds) in datasets.iter().enumerate() {
        start.push(stack_x.len());
        #[allow(clippy::needless_range_loop)]
        for i in 0..ds.x.len() {
            let ok = ds.x[i].is_finite() && ds.y[i].is_finite() && weights[d][i].is_finite();
            stack_x.push(ds.x[i]);
            stack_y.push(if ok { ds.y[i] } else { f64::NAN });
            stack_w.push(if ok { weights[d][i] } else { f64::NAN });
        }
    }
    start.push(stack_x.len());

    // Composite parameters; a starting value that is not set or typed is found below.
    let mut specs: Vec<ParamSpec> = Vec::new();
    let mut map: Vec<Vec<usize>> = vec![vec![0; np]; nd];
    // What is held or typed for the copy of parameter `j` of dataset `d`.
    let setting = |d: usize, j: usize| -> ParamSpec {
        let mut s = func.params[j].clone();
        if let Some(o) = opts.overrides.iter().rev().find(|o| o.dataset == d && o.param == j) {
            s.initial = o.initial.unwrap_or(s.initial);
            s.fixed = o.fixed.unwrap_or(s.fixed);
        }
        s
    };
    for j in 0..np {
        let base = &func.params[j];
        if opts.shared[j] {
            specs.push(setting(0, j));
            for row in map.iter_mut() {
                row[j] = specs.len() - 1;
            }
        } else {
            for (d, row) in map.iter_mut().enumerate() {
                row[j] = specs.len();
                specs.push(ParamSpec { name: dataset_param_name(&base.name, d), ..setting(d, j) });
            }
        }
    }

    // The composite model: x is the position in the stacked data.
    let stacked = Stacked {
        inner: func.clone(),
        x: stack_x.clone(),
        owner: (0..nd).flat_map(|d| std::iter::repeat_n(d, start[d + 1] - start[d])).collect(),
        map: map.clone(),
    };
    let mut composite = FitFunction {
        name: func.name.clone(),
        equation: func.equation.clone(),
        x_name: "x".to_string(),
        params: specs,
        model: Model::Stacked(Arc::new(stacked)),
        init: None,
        x2_name: None,
        init2: None,
        starts: None,
    };

    let positions: Vec<f64> = (0..stack_x.len()).map(|k| k as f64).collect();
    let fit_opts = FitOptions {
        weighting: Weighting::Direct(stack_w.clone()),
        max_iterations: opts.max_iterations,
        tolerance: opts.tolerance,
        confidence_level: opts.confidence_level,
        scale_errors: opts.scale_errors,
        algorithm: opts.algorithm,
        damping: opts.damping,
    };
    let stack =
        Stack { func, opts, composite: &composite, map: &map, start: &start, x: &stack_x, y: &stack_y, w: &stack_w };
    let from = stack.starting_values(&fit_opts);
    composite.params.iter_mut().zip(from).for_each(|(s, v)| s.initial = v);
    let mut fitter = Fitter::new(&composite, &positions, &stack_y, &fit_opts)?;
    for _ in 0..opts.max_iterations {
        if fitter.step().converged {
            break;
        }
    }
    let mut combined = fitter.finish();
    combined.model = format!("{} (global fit)", func.name);

    // Statistics of each dataset, and the ANOVA corrected total of Origin's report.
    let ncp = combined.params.len();
    let mut tss_sum = 0.0;
    let mut n_sum = 0usize;
    let mut reports = Vec::with_capacity(nd);
    for d in 0..nd {
        let range = start[d]..start[d + 1];
        let idx: Vec<usize> = range.clone().filter(|&k| combined.fitted[k].is_finite()).collect();
        let n_d = idx.len();
        let (y_d, w_d): (Vec<f64>, Vec<f64>) = idx.iter().map(|&k| (stack_y[k], stack_w[k])).unzip();
        let (_, tss) = mean_and_spread(&y_d, &w_d);
        let rss: f64 = idx.iter().map(|&k| stack_w[k] * combined.residuals[k].powi(2)).sum();
        let rss = above(rss, rounding_ss(&w_d, |i| y_d[i], tss));
        tss_sum += tss;
        n_sum += n_d;
        let params: Vec<Parameter> = (0..np)
            .map(|j| {
                let mut q = combined.params[map[d][j]].clone();
                q.name = func.params[j].name.clone();
                q
            })
            .collect();
        let mut cov = vec![0.0; np * np];
        for a in 0..np {
            for b in 0..np {
                cov[a * np + b] = combined.covariance[map[d][a] * ncp + map[d][b]];
            }
        }
        let mut warnings = combined.warnings.clone();
        let shared_names: Vec<&str> =
            (0..np).filter(|&j| opts.shared[j]).map(|j| func.params[j].name.as_str()).collect();
        warnings.push(if shared_names.is_empty() {
            format!("global fit of {nd} datasets with no shared parameter; dataset {} of {nd}", d + 1)
        } else {
            format!("global fit of {nd} datasets, shared: {}; dataset {} of {nd}", shared_names.join(", "), d + 1)
        });
        reports.push(FitReport {
            model: func.name.clone(),
            equation: func.equation.clone(),
            params,
            stats: Statistics {
                n_points: n_d,
                dof: combined.stats.dof,
                rss,
                reduced_chi_sqr: combined.stats.reduced_chi_sqr,
                r_squared: if tss > 0.0 { 1.0 - rss / tss } else { f64::NAN },
                adj_r_squared: f64::NAN,
                pearson_r: None,
                iterations: combined.stats.iterations,
            },
            anova: None,
            covariance: cov,
            confidence_level: combined.confidence_level,
            fitted: combined.fitted[range.clone()].to_vec(),
            residuals: combined.residuals[range].to_vec(),
            status: combined.status.clone(),
            warnings,
            damping: combined.damping,
        });
    }
    if let Some(a) = combined.anova.as_mut() {
        a.total_df = n_sum.saturating_sub(nd);
        a.total_ss = tss_sum;
        a.prob_f = f_upper_p(a.f_value, a.model_df.max(1), a.error_df);
    }
    Ok(GlobalFit { combined, datasets: reports })
}

/// The stacked problem while its starting values are sought.
struct Stack<'a> {
    func: &'a FitFunction,
    opts: &'a GlobalOptions,
    composite: &'a FitFunction,
    /// The composite parameter of each parameter of each dataset.
    map: &'a [Vec<usize>],
    /// Where each dataset begins in the stack, and the length of the stack.
    start: &'a [usize],
    x: &'a [f64],
    y: &'a [f64],
    w: &'a [f64],
}

/// The points of one dataset that take part: X, Y and the square roots of the weights.
type Columns = (Vec<f64>, Vec<f64>, Vec<f64>);

impl Stack<'_> {
    /// Positions in the stack of the points of dataset `d` that take part.
    fn places(&self, d: usize) -> Vec<usize> {
        (self.start[d]..self.start[d + 1]).filter(|&k| self.y[k].is_finite()).collect()
    }

    fn columns(&self, places: &[usize]) -> Columns {
        let take = |v: &[f64]| places.iter().map(|&k| v[k]).collect::<Vec<f64>>();
        (take(self.x), take(self.y), places.iter().map(|&k| self.w[k].sqrt()).collect())
    }

    /// The function with what is held or typed for dataset `d`: known to the search for its other parameters.
    fn own(&self, d: usize) -> FitFunction {
        let mut own = self.func.clone();
        for (p, &c) in own.params.iter_mut().zip(&self.map[d]) {
            (p.initial, p.fixed) = (self.composite.params[c].initial, self.composite.params[c].fixed);
        }
        own
    }

    /// The composite vector of the values of each dataset; a shared parameter has that of dataset `from`.
    fn vector(&self, each: &[Vec<f64>], from: usize) -> Vec<f64> {
        let mut v = vec![f64::NAN; self.composite.params.len()];
        for d in (0..each.len()).filter(|d| *d != from).chain([from]) {
            self.map[d].iter().zip(&each[d]).for_each(|(&c, &value)| v[c] = value);
        }
        self.composite.start_vector(&v)
    }

    /// The starting values of the fit. As in a single fit the usual ones (the hand-written guess of each dataset, else 1)
    /// are always a candidate, and the stacked fits decide. The sets searched one by one can disagree: two equal terms
    /// come out in another order, or a shared parameter fits the first set only. So the others are also searched with the
    /// shared parameters held where the fit of one of the sets ends.
    fn starting_values(&self, fit_opts: &FitOptions) -> Vec<f64> {
        let nd = self.map.len();
        let sets: Vec<Columns> = (0..nd).map(|d| self.columns(&self.places(d))).collect();
        let each = |guess: &dyn Fn(&Columns) -> Vec<f64>| self.vector(&sets.iter().map(guess).collect::<Vec<_>>(), 0);
        let starts = match (&self.func.init, &self.func.starts) {
            (Some(_), Some(starts)) => starts,
            (Some(f), None) => return each(&|(x, y, _)| f(x, y)),
            _ => return self.composite.start_vector(&[]),
        };
        // The guess of each dataset. Only that of a square wave knows the held values itself (see there).
        let near = |d: usize| {
            let (x, y, _) = &sets[d];
            square_wave_within(&self.func.name, &self.own(d), x, y).unwrap_or_else(|| starts.near(x, y))
        };
        let usual = self.vector(&(0..nd).map(near).collect::<Vec<_>>(), 0);
        if self.composite.params.iter().all(|s| s.initial.is_finite()) {
            return usual;
        }
        let search = |own: &mut FitFunction, (x, y, sw): &Columns| {
            if let Some((j, first)) = starts.offset_far_away(x)
                && !self.opts.shared[j]
                && !own.params[j].initial.is_finite()
            {
                own.params[j].initial = first;
            }
            starts.choose(own, x, y, sw, fit_opts)
        };
        let alone: Vec<Vec<f64>> = (0..nd).map(|d| search(&mut self.own(d), &sets[d])).collect();
        let first = self.vector(&alone, 0);
        if first == usual {
            return usual;
        }
        // As for a single fit, large sets are thinned, and all points start where the thinned ones end.
        let many = sets.iter().any(|s| s.0.len() > POINTS);
        let thin = |d: usize| -> Vec<usize> {
            let (places, (x, y, sw)) = (self.places(d), &sets[d]);
            match Data::new(self.func, x, y, sw) {
                Some(data) if x.len() > POINTS => data.places().iter().map(|&i| places[i]).collect(),
                _ => places,
            }
        };
        let places: Vec<Vec<usize>> = (0..nd).map(thin).collect();
        let all = places.concat();
        let (_, y, sw) = self.columns(&all);
        let position: Vec<f64> = all.iter().map(|&k| k as f64).collect();
        let led = |leader: usize| -> Option<Vec<f64>> {
            let own = self.own(leader);
            let (x, y, sw) = self.columns(&places[leader]);
            let end = best_of(&own, (&x, &y, &sw), fit_opts, vec![alone[leader].clone()], Vec::new)?.end;
            let mut led: Vec<Vec<f64>> = Vec::with_capacity(nd);
            for (d, set) in sets.iter().enumerate() {
                let mut own = self.own(d);
                for (j, p) in own.params.iter_mut().enumerate().filter(|(j, _)| self.opts.shared[*j]) {
                    (p.initial, p.fixed) = (end[j], true);
                }
                led.push(if d == leader { end.clone() } else { search(&mut own, set) });
            }
            Some(self.vector(&led, leader))
        };
        let more = || (0..nd.min(LEADERS)).filter_map(led).collect();
        let compared = (&position[..], &y[..], &sw[..]);
        let wide = || {
            let most = (WIDE / nd).max(POINTS);
            let some = |d: usize| {
                let mut places = self.places(d);
                places.sort_by(|&a, &b| self.x[a].total_cmp(&self.x[b]));
                evenly(places.len(), most).into_iter().map(|i| places[i]).collect::<Vec<usize>>()
            };
            let all = (0..nd).map(some).collect::<Vec<_>>().concat();
            let (_, y, sw) = self.columns(&all);
            (all.iter().map(|&k| k as f64).collect(), y, sw)
        };
        match best_of(self.composite, compared, fit_opts, vec![usual.clone(), first], more) {
            None => usual,
            Some(b) if many => for_all_points(self.composite, fit_opts, compared, b, usual, wide),
            Some(b) => b.start,
        }
    }
}

/// Datasets whose own fits give the shared parameters for a search of the others.
const LEADERS: usize = 4;
