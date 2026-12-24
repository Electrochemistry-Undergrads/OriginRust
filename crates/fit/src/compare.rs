//! Comparing fitted models of one dataset: the corrected Akaike information criterion, the Bayesian
//! information criterion and the F-test, as Origin's Compare Models report gives them
//! (`docs/spec/fitting.md`, section 11).
//!
//! Each model is summarised by its residual sum of squares, the number of points and the number of
//! free parameters. With `k' = k + 1` (the error variance counts as a parameter):
//!
//! - AIC = `n ln(rss/n) + 2k'`, plus the small-sample term `2k'(k'+1)/(n-k'-1)` only when `n/k' < 40` (the AICc);
//!   Akaike weight `exp(-d/2) / sum exp(-d_i/2)`
//!   with `d` the AIC minus the smaller one;
//! - BIC = `n ln(rss/n) + k' ln n`, and the BIC minus the smaller BIC;
//! - F-test: the model with more degrees of freedom is the null model;
//!   `F = |(rss0 - rss1) / df1| / (rss1 / df2)` with `df1` the difference of the degrees of freedom
//!   and `df2` those of the other model, probability from the upper tail of F(df1, df2).

use crate::dist::f_upper_p;
use crate::report::FitReport;

/// What the comparison needs of a fit.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelSummary {
    pub name: String,
    pub rss: f64,
    pub n: usize,
    /// Free parameters.
    pub params: usize,
}

impl ModelSummary {
    /// The summary of a fit report (weighted residual sum of squares, free parameters = points
    /// minus degrees of freedom).
    pub fn from_report(r: &FitReport) -> Self {
        ModelSummary {
            name: r.model.clone(),
            rss: r.stats.rss,
            n: r.stats.n_points,
            params: r.stats.n_points.saturating_sub(r.stats.dof),
        }
    }

    /// Degrees of freedom `n - k`.
    pub fn dof(&self) -> usize {
        self.n.saturating_sub(self.params)
    }
}

/// The verdict of one comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The first (0) or second (1) model is preferred.
    Model(usize),
    /// BIC: the difference is 2 or less.
    Inconclusive,
    /// F-test with equal degrees of freedom (or no usable numbers).
    NoConclusion,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FTest {
    pub f: f64,
    pub df1: usize,
    pub df2: usize,
    pub prob: f64,
    /// Index (0 or 1) of the model used as the null (simpler) model, if the test could be made.
    pub null_model: Option<usize>,
    pub verdict: Verdict,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    pub models: [ModelSummary; 2],
    pub aic: [f64; 2],
    pub aic_weight: [f64; 2],
    pub aic_verdict: Verdict,
    pub bic: [f64; 2],
    /// BIC minus the smaller BIC.
    pub bic_delta: [f64; 2],
    pub bic_verdict: Verdict,
    pub ftest: FTest,
    pub warnings: Vec<String>,
}

/// F-test significance level (Origin picks the more complex model below it).
pub const F_TEST_ALPHA: f64 = 0.05;
/// BIC differences up to this size are called inconclusive.
pub const BIC_THRESHOLD: f64 = 2.0;

/// Points per parameter (the error variance counted as one) from which the small-sample term is left out.
const SMALL_SAMPLE: f64 = 40.0;

/// Origin's "AIC" of one model: the corrected Akaike criterion while `n/(k+1) < 40`, the plain one from there on
/// (measured for both sides of 40, `docs/spec/fitting.md` section 11). NaN when `n - k' - 1` is not positive, minus
/// infinity for a residual sum of squares of 0.
pub fn aicc(m: &ModelSummary) -> f64 {
    let (n, k) = (m.n as f64, m.params as f64 + 1.0);
    if m.rss >= 0.0 && n - k - 1.0 > 0.0 {
        let small = if n / k < SMALL_SAMPLE { 2.0 * k * (k + 1.0) / (n - k - 1.0) } else { 0.0 };
        n * (m.rss / n).ln() + 2.0 * k + small
    } else {
        f64::NAN
    }
}

/// BIC of one model; minus infinity for a residual sum of squares of 0.
pub fn bic(m: &ModelSummary) -> f64 {
    let (n, k) = (m.n as f64, m.params as f64 + 1.0);
    if m.rss >= 0.0 && m.n > 0 { n * (m.rss / n).ln() + k * n.ln() } else { f64::NAN }
}

/// `v - best`; 0 for the best itself, also when that is minus infinity.
fn above_best(v: f64, best: f64) -> f64 {
    if v == best { 0.0 } else { v - best }
}

/// Compares two models fitted to the same data.
pub fn compare(a: &ModelSummary, b: &ModelSummary) -> Comparison {
    let mut warnings = Vec::new();
    if a.n != b.n {
        warnings.push(format!(
            "the models were fitted to different numbers of points ({} and {}); the criteria are compared as they stand",
            a.n, b.n
        ));
    }
    let aic = [aicc(a), aicc(b)];
    let bic_v = [bic(a), bic(b)];
    if aic.iter().any(|v| v.is_nan()) {
        warnings.push("AIC is undefined for a model with too few points".into());
    }
    if a.rss == 0.0 || b.rss == 0.0 {
        warnings.push(
            "a model without residuals (only rounding) has an AIC and a BIC of minus infinity and is preferred to one with residuals"
                .into(),
        );
    }
    let weights = {
        let m = aic[0].min(aic[1]);
        let e = aic.map(|v| (-above_best(v, m) / 2.0).exp());
        let s = e[0] + e[1];
        [e[0] / s, e[1] / s]
    };
    let neither = a.rss == 0.0 && b.rss == 0.0;
    let aic_verdict = if neither || aic.iter().any(|v| v.is_nan()) {
        Verdict::NoConclusion
    } else {
        Verdict::Model(if aic[0] <= aic[1] { 0 } else { 1 })
    };
    let bm = bic_v[0].min(bic_v[1]);
    let bic_delta = bic_v.map(|v| above_best(v, bm));
    let bic_verdict = if neither || bic_v.iter().any(|v| v.is_nan()) {
        Verdict::NoConclusion
    } else if (bic_v[0] - bic_v[1]).abs() > BIC_THRESHOLD {
        Verdict::Model(if bic_v[0] < bic_v[1] { 0 } else { 1 })
    } else {
        Verdict::Inconclusive
    };

    let (d0, d1) = (a.dof(), b.dof());
    let ftest = if d0 == d1 {
        FTest { f: f64::NAN, df1: 0, df2: d0, prob: f64::NAN, null_model: None, verdict: Verdict::NoConclusion }
    } else {
        let (null, alt) = if d0 > d1 { (0, 1) } else { (1, 0) };
        let (mn, ma) = if null == 0 { (a, b) } else { (b, a) };
        let df1 = mn.dof() - ma.dof();
        let df2 = ma.dof();
        if df2 == 0 || mn.rss == 0.0 {
            // A null model without residuals leaves nothing for the other to explain.
            warnings.push("the F-test needs degrees of freedom left and residuals of the simpler model".into());
            FTest { f: f64::NAN, df1, df2, prob: f64::NAN, null_model: Some(null), verdict: Verdict::NoConclusion }
        } else {
            let f = (((mn.rss - ma.rss) / df1 as f64) / (ma.rss / df2 as f64)).abs();
            let prob = f_upper_p(f, df1, df2);
            let verdict = if prob < F_TEST_ALPHA { Verdict::Model(alt) } else { Verdict::Model(null) };
            FTest { f, df1, df2, prob, null_model: Some(null), verdict }
        }
    };
    Comparison {
        models: [a.clone(), b.clone()],
        aic,
        aic_weight: weights,
        aic_verdict,
        bic: bic_v,
        bic_delta,
        bic_verdict,
        ftest,
        warnings,
    }
}

/// One row of a ranking of many models of one dataset.
#[derive(Debug, Clone, PartialEq)]
pub struct Ranked {
    pub summary: ModelSummary,
    pub aic: f64,
    pub aic_delta: f64,
    pub aic_weight: f64,
    pub bic: f64,
    pub bic_delta: f64,
}

/// Ranks models by BIC (smallest first, as Origin's Rank Models; models whose BIC is undefined go last, in input
/// order) and gives each the AIC, its difference to the best, the Akaike weight and the BIC difference.
pub fn rank(models: &[ModelSummary]) -> Vec<Ranked> {
    let aic: Vec<f64> = models.iter().map(aicc).collect();
    let bics: Vec<f64> = models.iter().map(bic).collect();
    let best_aic = aic.iter().copied().filter(|v| !v.is_nan()).fold(f64::INFINITY, f64::min);
    let best_bic = bics.iter().copied().filter(|v| !v.is_nan()).fold(f64::INFINITY, f64::min);
    let weight = |v: f64| (-above_best(v, best_aic) / 2.0).exp();
    let total: f64 = aic.iter().filter(|v| !v.is_nan()).map(|v| weight(*v)).sum();
    let mut rows: Vec<Ranked> = models
        .iter()
        .enumerate()
        .map(|(i, m)| Ranked {
            summary: m.clone(),
            aic: aic[i],
            aic_delta: above_best(aic[i], best_aic),
            aic_weight: weight(aic[i]) / total,
            bic: bics[i],
            bic_delta: above_best(bics[i], best_bic),
        })
        .collect();
    rows.sort_by(|x, y| match (x.bic.is_nan(), y.bic.is_nan()) {
        // Of the models without residuals the one with the fewest parameters comes first.
        (false, false) if x.bic == y.bic => x.summary.params.cmp(&y.summary.params),
        (false, false) => x.bic.total_cmp(&y.bic),
        (a, b) => a.cmp(&b),
    });
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(name: &str, rss: f64, n: usize, k: usize) -> ModelSummary {
        ModelSummary { name: name.into(), rss, n, params: k }
    }

    #[test]
    fn ranking_orders_by_bic_and_weights_sum_to_one() {
        let r = rank(&[m("a", 0.5, 20, 5), m("b", 0.4, 20, 3), m("c", 0.45, 20, 4)]);
        assert_eq!(r[0].summary.name, "b");
        assert_eq!(r[0].aic_delta, 0.0);
        let s: f64 = r.iter().map(|x| x.aic_weight).sum();
        assert!((s - 1.0).abs() < 1e-12);
    }

    #[test]
    fn too_few_points_leave_aic_undefined() {
        let r = rank(&[m("ok", 0.2, 20, 2), m("tiny", 0.1, 4, 3)]);
        let tiny = r.iter().find(|x| x.summary.name == "tiny").unwrap();
        assert!(tiny.aic.is_nan() && tiny.aic_weight.is_nan() && tiny.bic.is_finite());
    }

    #[test]
    fn the_small_sample_term_stops_at_forty_points_per_parameter() {
        // Two free parameters, so k' = 3: 119 points are below 40 per parameter, 120 are not.
        for (n, corrected) in [(119, true), (120, false)] {
            let plain = n as f64 * (2.0 / n as f64).ln() + 6.0;
            let term = 24.0 / (n as f64 - 4.0);
            let want = if corrected { plain + term } else { plain };
            assert!((aicc(&m("a", 2.0, n, 2)) - want).abs() < 1e-12, "{n}");
        }
    }
}
