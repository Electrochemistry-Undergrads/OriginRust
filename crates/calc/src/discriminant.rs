//! Linear and quadratic discriminant analysis with canonical analysis, leave-one-out cross-validation and the
//! classification of further rows (T778). Formulas: OriginLab's published algorithm page of Discriminant Analysis,
//! with its three slips replaced by the forms of NAG `g03dc` (constants of the discriminant functions, means and the
//! parameters of the atypicality index); `docs/spec/statistics.md` section 56 says which.

use crate::tails::beta_cdf;
use nalgebra::{DMatrix, DVector};
use statrs::distribution::{ChiSquared, ContinuousCDF};

/// Prior probabilities of the groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Priors {
    /// The same for every group (Origin's default).
    #[default]
    Equal,
    /// In proportion to the group sizes.
    Proportional,
}

/// The discriminant function used to classify.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Discriminant {
    /// The pooled within-group covariance matrix (Origin's default).
    #[default]
    Linear,
    /// One covariance matrix per group.
    Quadratic,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiscrimOptions {
    pub priors: Priors,
    pub function: Discriminant,
    /// Canonical discriminant analysis.
    pub canonical: bool,
    /// Classify every training row from the other rows.
    pub cross_validation: bool,
}

impl Default for DiscrimOptions {
    fn default() -> Self {
        DiscrimOptions {
            priors: Priors::Equal,
            function: Discriminant::Linear,
            canonical: true,
            cross_validation: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DiscrimError {
    /// The number of groups that have rows.
    Groups(usize),
    NoVariables,
    TooFewRows {
        n: usize,
        groups: usize,
        p: usize,
    },
    /// The position of a variable that is constant within every group.
    Constant(usize),
    Singular,
    /// The number (from 1) of a group whose covariance matrix is singular.
    GroupSingular(usize),
}

impl std::fmt::Display for DiscrimError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DiscrimError::Groups(n) => {
                write!(f, "discriminant analysis needs at least two groups (the group column has {n})")
            }
            DiscrimError::NoVariables => f.write_str("discriminant analysis needs at least one training variable"),
            DiscrimError::TooFewRows { n, groups, p } => write!(
                f,
                "there are too few complete rows: {n} rows in {groups} groups cannot give a {p} by {p} covariance matrix"
            ),
            DiscrimError::Constant(j) => write!(
                f,
                "variable {} has the same value in every row of every group, so it cannot tell the groups apart",
                j + 1
            ),
            DiscrimError::Singular => f.write_str(
                "the pooled within-group covariance matrix is singular: the variables are linear combinations of each \
                 other",
            ),
            DiscrimError::GroupSingular(g) => write!(
                f,
                "the covariance matrix of group {g} is singular (a group needs more rows than there are variables, and \
                 no variable that is constant or a combination of the others); use the linear function"
            ),
        }
    }
}

impl std::error::Error for DiscrimError {}

/// Why a row could not be left out. Rows and groups are counted from 0 as they were given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossError {
    /// The group has one row.
    OneRow { group: usize },
    /// Without the row the covariance matrix of the group is singular (quadratic function).
    GroupSingular { row: usize, group: usize },
    /// Without the row the pooled covariance matrix is singular (linear function).
    PooledSingular { row: usize },
}

/// How one row was classified.
#[derive(Debug, Clone, PartialEq)]
pub struct Classified {
    /// Posterior probability of every group.
    pub posterior: Vec<f64>,
    /// Squared Mahalanobis distance from every group.
    pub distance: Vec<f64>,
    /// Atypicality index of every group (NaN where the beta distribution does not exist).
    pub atypicality: Vec<f64>,
    /// The group with the largest posterior probability (the first of equal ones).
    pub allocated: usize,
}

/// One variable's one-way analysis of variance of the group means.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anova {
    pub between: f64,
    pub within: f64,
    pub df_between: f64,
    pub df_within: f64,
    pub f: f64,
    pub p: f64,
}

/// The likelihood-ratio test that the within-group covariance matrices are equal (Box's M).
#[derive(Debug, Clone, PartialEq)]
pub struct Equality {
    pub logdet: Vec<f64>,
    pub logdet_pooled: f64,
    pub chi_square: f64,
    pub df: f64,
    pub p: f64,
}

/// One test that the functions after the first `i` are not needed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wilks {
    pub lambda: f64,
    pub chi_square: f64,
    pub df: f64,
    pub p: f64,
}

/// Canonical discriminant analysis. All matrices are stored by variable (rows) and canonical variable (columns).
#[derive(Debug, Clone, PartialEq)]
pub struct Canonical {
    pub eigenvalues: Vec<f64>,
    pub percent: Vec<f64>,
    pub cumulative: Vec<f64>,
    pub correlation: Vec<f64>,
    pub wilks: Vec<Wilks>,
    /// Unstandardized coefficients, `coefficients[j][k]` for variable j and function k.
    pub coefficients: Vec<Vec<f64>>,
    pub constant: Vec<f64>,
    pub standardized: Vec<Vec<f64>>,
    pub structure: Vec<Vec<f64>>,
    /// `group_means[g][k]`.
    pub group_means: Vec<Vec<f64>>,
    /// Scores of the training rows, `scores[row][k]`.
    pub train_scores: Vec<Vec<f64>>,
    /// Scores of the test rows (empty vector for a test row with a missing value).
    pub test_scores: Vec<Vec<f64>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    pub counts: Vec<usize>,
    pub means: Vec<Vec<f64>>,
    pub sds: Vec<Vec<f64>>,
    pub total_mean: Vec<f64>,
    pub total_sd: Vec<f64>,
    pub total_covariance: Vec<Vec<f64>>,
    pub total_correlation: Vec<Vec<f64>>,
    pub pooled_covariance: Vec<Vec<f64>>,
    pub pooled_correlation: Vec<Vec<f64>>,
    /// `None` for a group of one row.
    pub group_covariances: Vec<Option<Vec<Vec<f64>>>>,
    /// Squared Mahalanobis distance of the mean of group `i` from group `j`: `distances[i][j]`.
    pub distances: Vec<Vec<f64>>,
    pub anova: Vec<Anova>,
    /// `Err` is the group (from 0) whose covariance matrix is singular, so the test is not defined.
    pub equality: Result<Equality, usize>,
    pub canonical: Option<Canonical>,
    /// Linear discriminant function coefficients, one column per group (`[variable][group]`), and the constants;
    /// only with the linear function.
    pub functions: Option<(Vec<Vec<f64>>, Vec<f64>)>,
    pub priors: Vec<f64>,
    pub training: Vec<Classified>,
    /// The leave-one-out classification; `Err` says why it could not be done.
    pub cross: Option<Result<Vec<Classified>, CrossError>>,
    pub test: Vec<Option<Classified>>,
}

/// An upper triangular factor `R` with `R'R` equal to the covariance matrix, from the correlation form so that the
/// scales of the variables do not matter. `None` when the matrix is singular to rounding.
struct Factor {
    r: DMatrix<f64>,
    logdet: f64,
}

fn factor(s: &DMatrix<f64>) -> Option<Factor> {
    let p = s.nrows();
    let d: Vec<f64> = (0..p).map(|i| s[(i, i)].sqrt()).collect();
    if d.iter().any(|v| !v.is_finite() || *v <= 0.0) {
        return None;
    }
    let mut r = DMatrix::<f64>::zeros(p, p);
    let mut logdet = 0.0;
    for j in 0..p {
        let pivot = 1.0 - (0..j).map(|k| r[(k, j)] * r[(k, j)]).sum::<f64>();
        if pivot.is_nan() || pivot <= 1e-11 {
            return None;
        }
        r[(j, j)] = pivot.sqrt();
        for i in j + 1..p {
            let c = s[(j, i)] / (d[j] * d[i]);
            r[(j, i)] = (c - (0..j).map(|k| r[(k, j)] * r[(k, i)]).sum::<f64>()) / r[(j, j)];
        }
    }
    for j in 0..p {
        for i in 0..=j {
            r[(i, j)] *= d[j];
        }
        logdet += 2.0 * r[(j, j)].ln();
    }
    Some(Factor { r, logdet })
}

impl Factor {
    /// Squared Mahalanobis length of `v`: `v' S^-1 v`.
    fn square(&self, v: &DVector<f64>) -> f64 {
        self.r.tr_solve_upper_triangular(v).map_or(f64::NAN, |w| w.norm_squared())
    }

    fn solve(&self, v: &DVector<f64>) -> Option<DVector<f64>> {
        let w = self.r.tr_solve_upper_triangular(v)?;
        self.r.solve_upper_triangular(&w)
    }
}

/// What one classification needs of the training data: the means, the factors and the group sizes.
struct Model {
    means: Vec<DVector<f64>>,
    counts: Vec<usize>,
    /// The pooled factor for the linear function, one per group for the quadratic one.
    factors: Vec<Factor>,
    quadratic: bool,
}

impl Model {
    fn classify(&self, x: &DVector<f64>, priors: &[f64]) -> Classified {
        let g = self.means.len();
        let p = x.len() as f64;
        let n: usize = self.counts.iter().sum();
        let mut distance = vec![0.0; g];
        let mut score = vec![0.0; g];
        let mut atypicality = vec![f64::NAN; g];
        for j in 0..g {
            let f = &self.factors[if self.quadratic { j } else { 0 }];
            let d2 = f.square(&(x - &self.means[j]));
            distance[j] = d2;
            score[j] = -0.5 * d2 + priors[j].ln() - if self.quadratic { 0.5 * f.logdet } else { 0.0 };
            let nj = self.counts[j] as f64;
            let (b, c) = if self.quadratic {
                ((nj - p) / 2.0, (nj * nj - 1.0) / nj)
            } else {
                let v = (n - g) as f64;
                ((v - p + 1.0) / 2.0, v * (nj + 1.0) / nj)
            };
            if b > 0.0 && d2.is_finite() {
                atypicality[j] = beta_cdf(p / 2.0, b, d2 / (d2 + c));
            }
        }
        let top = score.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let weights: Vec<f64> = score.iter().map(|s| (s - top).exp()).collect();
        let total: f64 = weights.iter().sum();
        let posterior: Vec<f64> = weights.iter().map(|w| w / total).collect();
        let mut allocated = 0;
        for (j, s) in score.iter().enumerate() {
            if *s > score[allocated] {
                allocated = j;
            }
        }
        Classified { posterior, distance, atypicality, allocated }
    }
}

/// Mean of the rows with the given group (or all of them), corrected once for rounding.
fn mean_of(rows: &[&DVector<f64>], p: usize) -> DVector<f64> {
    let n = rows.len() as f64;
    let mut m = DVector::<f64>::zeros(p);
    for r in rows {
        m += *r;
    }
    m /= n;
    let mut c = DVector::<f64>::zeros(p);
    for r in rows {
        c += *r - &m;
    }
    m + c / n
}

/// Sum of the outer products of the deviations from `mean`.
fn scatter(rows: &[&DVector<f64>], mean: &DVector<f64>) -> DMatrix<f64> {
    let p = mean.len();
    let mut s = DMatrix::<f64>::zeros(p, p);
    for r in rows {
        let d = *r - mean;
        s.ger(1.0, &d, &d, 1.0);
    }
    s
}

fn as_rows(m: &DMatrix<f64>) -> Vec<Vec<f64>> {
    (0..m.nrows()).map(|i| (0..m.ncols()).map(|j| m[(i, j)]).collect()).collect()
}

fn correlation(s: &DMatrix<f64>) -> Vec<Vec<f64>> {
    let p = s.nrows();
    (0..p)
        .map(|i| {
            (0..p)
                .map(|j| {
                    // Not the root of the product, which overflows or underflows for very large or small data.
                    let d = s[(i, i)].sqrt() * s[(j, j)].sqrt();
                    if d > 0.0 { if i == j { 1.0 } else { (s[(i, j)] / d).clamp(-1.0, 1.0) } } else { f64::NAN }
                })
                .collect()
        })
        .collect()
}

/// `rows` are the complete training rows (all the variables), `group` their group (0-based, fewer than `n_groups`),
/// `test` further rows to classify (`None` for a row with a missing value).
pub fn discriminant(
    rows: &[Vec<f64>],
    group: &[usize],
    n_groups: usize,
    test: &[Option<Vec<f64>>],
    options: &DiscrimOptions,
) -> Result<Analysis, DiscrimError> {
    let p = rows.first().map_or(0, Vec::len);
    let n = rows.len();
    if n_groups < 2 {
        return Err(DiscrimError::Groups(n_groups));
    }
    if p == 0 {
        return Err(DiscrimError::NoVariables);
    }
    if n < n_groups + p {
        return Err(DiscrimError::TooFewRows { n, groups: n_groups, p });
    }
    let x: Vec<DVector<f64>> = rows.iter().map(|r| DVector::from_column_slice(r)).collect();
    let members: Vec<Vec<usize>> = (0..n_groups).map(|g| (0..n).filter(|&i| group[i] == g).collect()).collect();
    let counts: Vec<usize> = members.iter().map(Vec::len).collect();
    if counts.contains(&0) {
        return Err(DiscrimError::Groups(counts.iter().filter(|&&c| c > 0).count()));
    }
    let picked = |g: usize| -> Vec<&DVector<f64>> { members[g].iter().map(|&i| &x[i]).collect() };
    let all: Vec<&DVector<f64>> = x.iter().collect();
    let total_mean = mean_of(&all, p);
    let total_scatter = scatter(&all, &total_mean);
    let means: Vec<DVector<f64>> = (0..n_groups).map(|g| mean_of(&picked(g), p)).collect();
    let group_scatter: Vec<DMatrix<f64>> = (0..n_groups).map(|g| scatter(&picked(g), &means[g])).collect();
    let mut within = DMatrix::<f64>::zeros(p, p);
    for s in &group_scatter {
        within += s;
    }
    let dfw = (n - n_groups) as f64;
    let pooled = &within / dfw;
    for j in 0..p {
        let size = x.iter().map(|r| r[j].abs()).fold(0.0, f64::max);
        if pooled[(j, j)].sqrt() <= 1e-13 * size || pooled[(j, j)] <= 0.0 {
            return Err(DiscrimError::Constant(j));
        }
    }
    let pooled_factor = factor(&pooled).ok_or(DiscrimError::Singular)?;

    let group_cov: Vec<Option<DMatrix<f64>>> =
        (0..n_groups).map(|g| (counts[g] > 1).then(|| &group_scatter[g] / (counts[g] - 1) as f64)).collect();
    let group_factor: Vec<Option<Factor>> = group_cov.iter().map(|s| s.as_ref().and_then(factor)).collect();

    let priors: Vec<f64> = match options.priors {
        Priors::Equal => vec![1.0 / n_groups as f64; n_groups],
        Priors::Proportional => counts.iter().map(|&c| c as f64 / n as f64).collect(),
    };

    // The test of equal covariance matrices.
    let equality = match group_factor.iter().position(Option::is_none) {
        Some(g) => Err(g),
        None => {
            let (pf, ng) = (p as f64, n_groups as f64);
            let logdet: Vec<f64> = group_factor.iter().flatten().map(|f| f.logdet).collect();
            let sum_inv: f64 = counts.iter().map(|&c| 1.0 / (c - 1) as f64).sum();
            let c = 1.0 - (2.0 * pf * pf + 3.0 * pf - 1.0) / (6.0 * (pf + 1.0) * (ng - 1.0)) * (sum_inv - 1.0 / dfw);
            let g: f64 = c
                * (dfw * pooled_factor.logdet
                    - counts.iter().zip(&logdet).map(|(&nj, l)| (nj - 1) as f64 * l).sum::<f64>());
            let df = pf * (pf + 1.0) * (ng - 1.0) / 2.0;
            let chi_square = g.max(0.0);
            let p_value = ChiSquared::new(df).map(|d| d.sf(chi_square)).unwrap_or(f64::NAN);
            Ok(Equality { logdet, logdet_pooled: pooled_factor.logdet, chi_square, df, p: p_value })
        }
    };

    let quadratic = options.function == Discriminant::Quadratic;
    let factors = if quadratic {
        let mut out = Vec::with_capacity(n_groups);
        for (g, f) in group_factor.into_iter().enumerate() {
            out.push(f.ok_or(DiscrimError::GroupSingular(g + 1))?);
        }
        out
    } else {
        vec![Factor { r: pooled_factor.r.clone(), logdet: pooled_factor.logdet }]
    };
    let model = Model { means: means.clone(), counts: counts.clone(), factors, quadratic };

    // Distances between the group means, measured as the classification measures.
    let distances: Vec<Vec<f64>> = (0..n_groups)
        .map(|i| {
            (0..n_groups)
                .map(|j| model.factors[if quadratic { j } else { 0 }].square(&(&means[i] - &means[j])))
                .collect()
        })
        .collect();

    let anova: Vec<Anova> = (0..p)
        .map(|j| {
            // A difference of means within their rounding is none.
            let rounding = 4.0 * f64::EPSILON * x.iter().map(|r| r[j].abs()).fold(0.0, f64::max);
            let between: f64 = (0..n_groups)
                .map(|g| (g, means[g][j] - total_mean[j]))
                .filter(|(_, d)| d.abs() > rounding)
                .map(|(g, d)| counts[g] as f64 * d * d)
                .sum();
            let wj = within[(j, j)];
            let (d1, d2) = ((n_groups - 1) as f64, dfw);
            let f = (between / d1) / (wj / d2);
            let p_value = if f > 0.0 { beta_cdf(d2 / 2.0, d1 / 2.0, d2 / (d2 + d1 * f)) } else { 1.0 };
            Anova { between, within: wj, df_between: d1, df_within: d2, f, p: p_value }
        })
        .collect();

    let test_rows: Vec<Option<DVector<f64>>> =
        test.iter().map(|r| r.as_ref().map(|r| DVector::from_column_slice(r))).collect();

    let canonical = if options.canonical {
        canonical(&x, &test_rows, &means, &counts, &total_mean, &pooled, &pooled_factor, dfw)
    } else {
        None
    };

    let functions = (!quadratic).then(|| {
        let coef: Vec<DVector<f64>> = means
            .iter()
            .map(|m| pooled_factor.solve(m).unwrap_or_else(|| DVector::from_element(p, f64::NAN)))
            .collect();
        let constant: Vec<f64> = means.iter().zip(&coef).map(|(m, b)| -0.5 * m.dot(b)).collect();
        ((0..p).map(|j| coef.iter().map(|b| b[j]).collect()).collect(), constant)
    });

    let training: Vec<Classified> = x.iter().map(|r| model.classify(r, &priors)).collect();
    let test_out: Vec<Option<Classified>> =
        test_rows.iter().map(|r| r.as_ref().map(|r| model.classify(r, &priors))).collect();

    let cross = options
        .cross_validation
        .then(|| leave_one_out(&x, group, &members, &means, &group_scatter, &within, &counts, quadratic, &priors));

    Ok(Analysis {
        sds: (0..n_groups)
            .map(|g| match &group_cov[g] {
                Some(s) => (0..p).map(|j| s[(j, j)].max(0.0).sqrt()).collect(),
                None => vec![f64::NAN; p],
            })
            .collect(),
        total_sd: (0..p).map(|j| (total_scatter[(j, j)] / (n - 1) as f64).max(0.0).sqrt()).collect(),
        total_mean: total_mean.iter().copied().collect(),
        total_covariance: as_rows(&(&total_scatter / (n - 1) as f64)),
        total_correlation: correlation(&total_scatter),
        pooled_covariance: as_rows(&pooled),
        pooled_correlation: correlation(&pooled),
        group_covariances: group_cov.iter().map(|s| s.as_ref().map(as_rows)).collect(),
        means: means.iter().map(|m| m.iter().copied().collect()).collect(),
        counts,
        distances,
        anova,
        equality,
        canonical,
        functions,
        priors,
        training,
        cross,
        test: test_out,
    })
}

#[allow(clippy::too_many_arguments)]
fn canonical(
    x: &[DVector<f64>],
    test: &[Option<DVector<f64>>],
    means: &[DVector<f64>],
    counts: &[usize],
    total_mean: &DVector<f64>,
    pooled: &DMatrix<f64>,
    factor: &Factor,
    dfw: f64,
) -> Option<Canonical> {
    let p = total_mean.len();
    let ng = means.len();
    let n = x.len();
    // Z = R^-T [sqrt(n_j) (mean_j - mean)], so Z Z' has the eigenvalues of S^-1 H.
    let mut z = DMatrix::<f64>::zeros(p, ng);
    for (j, m) in means.iter().enumerate() {
        let w = factor.r.tr_solve_upper_triangular(&(m - total_mean))?;
        z.set_column(j, &(w * (counts[j] as f64).sqrt()));
    }
    // A matrix with at least as many rows as columns for the decomposition, so that all left vectors exist.
    let wide = DMatrix::<f64>::from_fn(p, ng.max(p), |i, j| if j < ng { z[(i, j)] } else { 0.0 });
    let svd = wide.svd(true, false);
    let u = svd.u?;
    let mut order: Vec<usize> = (0..svd.singular_values.len()).collect();
    order.sort_by(|&a, &b| svd.singular_values[b].total_cmp(&svd.singular_values[a]));
    let all: Vec<f64> = order.iter().map(|&k| svd.singular_values[k].powi(2) / dfw).collect();
    let most = p.min(ng - 1);
    let largest = all.first().copied().unwrap_or(0.0);
    // What the rounding of the means alone can give: it grows with the distance of the data from zero.
    let noise: f64 = (0..p)
        .map(|j| {
            let size = x.iter().map(|r| r[j].abs()).fold(0.0, f64::max);
            (16.0 * f64::EPSILON * size).powi(2) / pooled[(j, j)]
        })
        .sum::<f64>()
        * n as f64
        / dfw;
    let floor = (1e-20 * largest.max(1.0)).max(noise);
    // Group means that lie on a line or a plane give fewer functions than groups less one.
    let l = all.iter().take(most).filter(|&&v| v > floor).count();
    if l == 0 {
        return None;
    }
    let eigenvalues: Vec<f64> = all[..l].to_vec();
    let total: f64 = eigenvalues.iter().sum();
    let percent: Vec<f64> = eigenvalues.iter().map(|v| 100.0 * v / total).collect();
    let mut running = 0.0;
    let cumulative: Vec<f64> = percent
        .iter()
        .map(|v| {
            running += v;
            running
        })
        .collect();
    let correlation: Vec<f64> = eigenvalues.iter().map(|v| (v / (1.0 + v)).sqrt()).collect();

    // B = R^-1 V with the columns of V = R B summing to a positive number.
    let mut b = DMatrix::<f64>::zeros(p, l);
    for (k, &at) in order.iter().take(l).enumerate() {
        let mut v: DVector<f64> = u.column(at).into_owned();
        let sum: f64 = v.iter().sum();
        let negative =
            if sum.abs() > 1e-9 { sum < 0.0 } else { v.iter().find(|a| a.abs() > 1e-9).is_some_and(|a| *a < 0.0) };
        if negative {
            v.neg_mut();
        }
        let col = factor.r.solve_upper_triangular(&v)?;
        b.set_column(k, &col);
    }

    let wilks: Vec<Wilks> = (0..l)
        .map(|i| {
            let logs: f64 = eigenvalues[i..].iter().map(|v| v.ln_1p()).sum();
            let factor = (n as f64) - 1.0 - (p + ng) as f64 / 2.0;
            let chi_square = factor * logs;
            let df = ((p - i) * (ng - 1 - i)) as f64;
            let p_value = if chi_square >= 0.0 {
                ChiSquared::new(df).map(|d| d.sf(chi_square)).unwrap_or(f64::NAN)
            } else {
                f64::NAN
            };
            Wilks { lambda: (-logs).exp(), chi_square, df, p: p_value }
        })
        .collect();

    let constant: Vec<f64> = (0..l).map(|k| -total_mean.dot(&b.column(k))).collect();
    let sd: Vec<f64> = (0..p).map(|j| pooled[(j, j)].sqrt()).collect();
    let sb = pooled * &b;
    let score = |row: &DVector<f64>| -> Vec<f64> {
        let d = row - total_mean;
        (0..l).map(|k| d.dot(&b.column(k))).collect()
    };
    Some(Canonical {
        eigenvalues,
        percent,
        cumulative,
        correlation,
        wilks,
        coefficients: as_rows(&b),
        standardized: (0..p).map(|j| (0..l).map(|k| sd[j] * b[(j, k)]).collect()).collect(),
        structure: (0..p).map(|j| (0..l).map(|k| sb[(j, k)] / sd[j]).collect()).collect(),
        constant,
        group_means: means.iter().map(score).collect(),
        train_scores: x.iter().map(score).collect(),
        test_scores: test.iter().map(|r| r.as_ref().map_or_else(Vec::new, score)).collect(),
    })
}

/// Every training row classified by the model of all the other rows; the prior probabilities stay those of the whole
/// data.
#[allow(clippy::too_many_arguments)]
fn leave_one_out(
    x: &[DVector<f64>],
    group: &[usize],
    members: &[Vec<usize>],
    means: &[DVector<f64>],
    group_scatter: &[DMatrix<f64>],
    within: &DMatrix<f64>,
    counts: &[usize],
    quadratic: bool,
    priors: &[f64],
) -> Result<Vec<Classified>, CrossError> {
    let n = x.len();
    let ng = means.len();
    let p = means[0].len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let g = group[i];
        if counts[g] < 2 {
            return Err(CrossError::OneRow { group: g });
        }
        let mut less = counts.to_vec();
        less[g] -= 1;
        let mut left_means = means.to_vec();
        let d = &x[i] - &means[g];
        left_means[g] = &means[g] - &d / (counts[g] - 1) as f64;
        // The scatter without row i; recomputed from the rows when most of it cancels.
        let without = |s: &DMatrix<f64>| {
            let mut s = s.clone();
            s.ger(-(counts[g] as f64) / (counts[g] - 1) as f64, &d, &d, 1.0);
            s
        };
        let cancels = |new: &DMatrix<f64>, old: &DMatrix<f64>| (0..p).any(|j| new[(j, j)] < 1e-6 * old[(j, j)]);
        let direct = |h: usize, m: &DVector<f64>| {
            let rows: Vec<&DVector<f64>> = members[h].iter().filter(|&&k| k != i).map(|&k| &x[k]).collect();
            scatter(&rows, m)
        };
        let factors = if quadratic {
            let mut out = Vec::with_capacity(ng);
            for h in 0..ng {
                let mut s = if h == g { without(&group_scatter[h]) } else { group_scatter[h].clone() };
                if h == g && cancels(&s, &group_scatter[h]) {
                    s = direct(h, &left_means[h]);
                }
                let dfh = less[h] as f64 - 1.0;
                let f = (dfh > 0.0).then(|| s / dfh).as_ref().and_then(factor);
                out.push(f.ok_or(CrossError::GroupSingular { row: i, group: h })?);
            }
            out
        } else {
            let mut s = without(within);
            if cancels(&s, within) {
                s = DMatrix::zeros(p, p);
                for (h, m) in left_means.iter().enumerate() {
                    s += direct(h, m);
                }
            }
            let dfw = (n - 1 - ng) as f64;
            let f = (dfw > 0.0).then(|| s / dfw).as_ref().and_then(factor);
            vec![f.ok_or(CrossError::PooledSingular { row: i })?]
        };
        let model = Model { means: left_means, counts: less, factors, quadratic };
        out.push(model.classify(&x[i], priors));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_groups() -> (Vec<Vec<f64>>, Vec<usize>) {
        let rows = vec![
            vec![1.0, 2.0],
            vec![2.0, 2.5],
            vec![3.0, 4.1],
            vec![2.5, 3.0],
            vec![6.0, 3.0],
            vec![7.0, 4.5],
            vec![8.0, 5.0],
            vec![7.5, 3.5],
        ];
        (rows, vec![0, 0, 0, 0, 1, 1, 1, 1])
    }

    fn run(rows: &[Vec<f64>], group: &[usize], options: DiscrimOptions) -> Analysis {
        discriminant(rows, group, 2, &[], &options).unwrap()
    }

    #[test]
    fn canonical_scores_have_unit_pooled_variance_and_shifts_change_nothing() {
        let (rows, group) = two_groups();
        let a = run(&rows, &group, DiscrimOptions::default());
        let c = a.canonical.as_ref().unwrap();
        let mut ss = 0.0;
        for g in 0..2 {
            let v: Vec<f64> = (0..rows.len()).filter(|&i| group[i] == g).map(|i| c.train_scores[i][0]).collect();
            let m = v.iter().sum::<f64>() / v.len() as f64;
            ss += v.iter().map(|x| (x - m).powi(2)).sum::<f64>();
            assert!((m - c.group_means[g][0]).abs() < 1e-12);
        }
        assert!((ss / 6.0 - 1.0).abs() < 1e-12, "{ss}");
        // The same data far from zero and in other units.
        let moved: Vec<Vec<f64>> = rows.iter().map(|r| vec![1e9 + 1000.0 * r[0], 0.001 * r[1] - 7.0]).collect();
        let b = run(&moved, &group, DiscrimOptions::default());
        for (x, y) in a.training.iter().zip(&b.training) {
            assert!((x.posterior[0] - y.posterior[0]).abs() < 1e-6);
            assert!((x.distance[1] - y.distance[1]).abs() < 1e-4 * (1.0 + x.distance[1]));
        }
        let e = b.canonical.unwrap().eigenvalues[0];
        assert!((e / c.eigenvalues[0] - 1.0).abs() < 1e-6, "{e}");
    }

    #[test]
    fn group_means_on_a_line_far_from_zero_give_one_function() {
        // Three groups whose means differ only along (1, 0.3): a second function would be rounding noise.
        let shape = [[-0.1, 0.0], [0.1, 0.1], [0.0, -0.3], [0.0, 0.2]];
        let mut rows = Vec::new();
        let mut group = Vec::new();
        for g in 0..3 {
            for s in shape {
                rows.push(vec![1e9 + g as f64 + s[0], 0.3 * g as f64 + s[1]]);
                group.push(g);
            }
        }
        let a = discriminant(&rows, &group, 3, &[], &DiscrimOptions::default()).unwrap();
        assert_eq!(a.canonical.unwrap().eigenvalues.len(), 1);
    }

    #[test]
    fn refusals_say_why() {
        let (rows, group) = two_groups();
        let constant: Vec<Vec<f64>> = rows.iter().map(|r| vec![r[0], 0.1]).collect();
        let o = DiscrimOptions::default();
        assert_eq!(discriminant(&constant, &group, 2, &[], &o), Err(DiscrimError::Constant(1)));
        let twice: Vec<Vec<f64>> = rows.iter().map(|r| vec![r[0], 3.0 * r[0] + 1.0]).collect();
        assert_eq!(discriminant(&twice, &group, 2, &[], &o), Err(DiscrimError::Singular));
        assert_eq!(discriminant(&rows, &[0; 8], 1, &[], &o), Err(DiscrimError::Groups(1)));
        assert!(matches!(discriminant(&rows[..3], &[0, 1, 1], 2, &[], &o), Err(DiscrimError::TooFewRows { .. })));
        // A group of two rows with two variables: the quadratic function cannot use it, the linear one can.
        let q = DiscrimOptions { function: Discriminant::Quadratic, ..o };
        let small = [0, 0, 1, 1, 1, 1, 1, 1];
        assert_eq!(discriminant(&rows, &small, 2, &[], &q), Err(DiscrimError::GroupSingular(1)));
        let a = discriminant(&rows, &small, 2, &[], &o).unwrap();
        assert!(a.equality.is_err());
    }

    #[test]
    fn equal_means_give_no_canonical_functions_and_test_rows_with_gaps_are_skipped() {
        let rows = vec![
            vec![1.0, 2.0],
            vec![3.0, 4.0],
            vec![2.0, 5.0],
            vec![2.0, 1.0],
            vec![1.0, 2.0],
            vec![3.0, 4.0],
            vec![2.0, 5.0],
            vec![2.0, 1.0],
        ];
        let group = [0, 0, 0, 0, 1, 1, 1, 1];
        let test = [Some(vec![2.0, 3.0]), None];
        let a = discriminant(&rows, &group, 2, &test, &DiscrimOptions::default()).unwrap();
        assert!(a.canonical.is_none());
        assert!(a.test[1].is_none());
        let t = a.test[0].as_ref().unwrap();
        assert!((t.posterior[0] - 0.5).abs() < 1e-12);
        assert_eq!(t.allocated, 0);
    }
}
