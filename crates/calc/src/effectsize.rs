//! Effect sizes of the terms of an ANOVA table (Origin's "Effect Size" table; `docs/spec/statistics.md`, section 2.2).

/// The share of the variation a term explains, in the usual measures. With `SS` and `df` of the term and the error mean
/// square `MSE`: `eta^2 = SS / SS total`, `omega^2 = (SS - df MSE) / (SS total + MSE)`, their partial forms
/// `SS / (SS + SS error)` and `(SS - df MSE) / (SS + (N - df) MSE)`, and Cohen's `f = sqrt(SS / SS error)`. In a one-way
/// table the partial forms are the plain ones. Omega-squared is negative where F is below 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectSize {
    pub eta_squared: f64,
    pub partial_eta_squared: f64,
    pub omega_squared: f64,
    pub partial_omega_squared: f64,
    pub cohen_f: f64,
}

/// The effect sizes of a term with the sum of squares and degrees of freedom `term`, from the `error` row and the total
/// sum of squares of a table of `n` numbers. NaN where a quotient does not exist (constant data, no error degrees of
/// freedom for the omegas).
pub fn effect_size(term: (f64, f64), error: (f64, f64), total: f64, n: f64) -> EffectSize {
    let ((ss, df), (sse, dfe)) = (term, error);
    let mse = if dfe > 0.0 { sse / dfe } else { f64::NAN };
    EffectSize {
        eta_squared: ss / total,
        partial_eta_squared: ss / (ss + sse),
        omega_squared: (ss - df * mse) / (total + mse),
        partial_omega_squared: (ss - df * mse) / (ss + (n - df) * mse),
        cohen_f: (ss / sse).sqrt(),
    }
}
