//! A digital filter given by its numbers, as Origin's `dfilterapply` takes it: an SOS matrix or the
//! numerator and denominator coefficients (`docs/spec/analysis-tools.md` 17.1). The filters that
//! [`crate::iir`] designs are applied by their sections there; this module reads and applies filters that
//! come from a sheet, whoever made them.
//!
//! One way a signal is filtered from a zero state. Forward-backward an SOS matrix is run section by
//! section with an odd extension of 6 points (Origin's rule for `dfilter`, [`crate::sosfiltfilt_sections`]);
//! coefficients are run as one filter with the same kind of extension, `3 * (n - 1)` points for `n`
//! coefficients, which is 6 for the three of a section (scipy's `filtfilt` with that padding). For
//! coefficients this is not measured.

use crate::iir::{FilterError, odd_ext, sosfilt, sosfiltfilt_sections};

/// A filter read from numbers, with leading denominator coefficients of 1.
#[derive(Debug, Clone, PartialEq)]
pub enum FilterModel {
    /// Second-order sections `[b0, b1, b2, 1, a1, a2]`.
    Sos(Vec<[f64; 6]>),
    /// Numerator and denominator, the same length, the highest power of `z` first.
    Coefficients { b: Vec<f64>, a: Vec<f64> },
}

fn bad(text: String) -> FilterError {
    FilterError::BadOrder(text)
}

impl FilterModel {
    /// The sections `b0 b1 b2 a0 a1 a2` of an SOS matrix and the gain in front of them.
    pub fn from_sos(rows: &[[f64; 6]], gain: f64) -> Result<Self, FilterError> {
        if rows.is_empty() {
            return Err(bad("the SOS matrix has no rows".into()));
        }
        if !gain.is_finite() {
            return Err(bad(format!("the gain {gain} is not usable")));
        }
        let mut sos = Vec::with_capacity(rows.len());
        for (i, row) in rows.iter().enumerate() {
            if row.iter().any(|v| !v.is_finite()) {
                return Err(bad(format!("row {} of the SOS matrix has a missing or infinite value", i + 1)));
            }
            if row[3] == 0.0 {
                return Err(bad(format!("a0 in row {} of the SOS matrix is 0", i + 1)));
            }
            sos.push(row.map(|v| v / row[3]));
        }
        for v in sos[0].iter_mut().take(3) {
            *v *= gain;
        }
        Ok(FilterModel::Sos(sos))
    }

    /// Numerator `b` and denominator `a`, coefficients of `z^0, z^-1, ...`.
    pub fn from_coefficients(b: &[f64], a: &[f64]) -> Result<Self, FilterError> {
        for (name, v) in [("numerator", b), ("denominator", a)] {
            if v.is_empty() {
                return Err(bad(format!("the {name} has no values")));
            }
            if v.iter().any(|x| !x.is_finite()) {
                return Err(bad(format!("the {name} has a missing or infinite value")));
            }
        }
        if a[0] == 0.0 {
            return Err(bad("the first denominator coefficient is 0".into()));
        }
        let n = b.len().max(a.len());
        let part = |v: &[f64]| (0..n).map(|i| v.get(i).map_or(0.0, |x| x / a[0])).collect();
        Ok(FilterModel::Coefficients { b: part(b), a: part(a) })
    }

    /// The number of poles, those at 0 that only delay left out.
    pub fn order(&self) -> usize {
        let degree = |v: &[f64]| v.iter().rposition(|x| *x != 0.0).unwrap_or(0);
        match self {
            FilterModel::Sos(sos) => sos.iter().map(|s| degree(&s[..3]).max(degree(&s[3..]))).sum(),
            FilterModel::Coefficients { b, a } => degree(b).max(degree(a)),
        }
    }

    /// Whether every pole lies inside the unit circle (the step-down recursion of the denominator). A filter that
    /// is not stable gives a result that grows without end.
    pub fn is_stable(&self) -> bool {
        match self {
            FilterModel::Sos(sos) => sos.iter().all(|s| stable(&s[3..])),
            FilterModel::Coefficients { a, .. } => stable(a),
        }
    }

    /// The filtered signal, one way or forward and backward.
    pub fn apply(&self, x: &[f64], forward_backward: bool) -> Result<Vec<f64>, FilterError> {
        let y = match (self, forward_backward) {
            (FilterModel::Sos(sos), false) => sosfilt(sos, x, None),
            (FilterModel::Sos(sos), true) => sosfiltfilt_sections(sos, x)?,
            (FilterModel::Coefficients { b, a }, false) => lfilter(b, a, x, None),
            (FilterModel::Coefficients { b, a }, true) => filtfilt(b, a, x)?,
        };
        if y.iter().any(|v| !v.is_finite()) {
            let why = if self.is_stable() {
                "its sum over the coefficients is 0"
            } else {
                "it is not stable (a pole on or outside the unit circle)"
            };
            return Err(bad(format!("the filter gives values that are not finite: {why}")));
        }
        Ok(y)
    }
}

/// Schur-Cohn: every reflection coefficient of `1, a1, .., an` is below 1 in size.
fn stable(a: &[f64]) -> bool {
    let mut p = a.to_vec();
    while p.len() > 1 && p.last() == Some(&0.0) {
        p.pop();
    }
    while p.len() > 1 {
        let k = p[p.len() - 1] / p[0];
        if k.is_nan() || k.abs() >= 1.0 {
            return false;
        }
        let n = p.len() - 1;
        p = (0..n).map(|i| p[i] - k * p[n - i]).collect();
    }
    true
}

/// Transposed direct form II (`scipy.signal.lfilter`); `b` and `a` have one length and `a[0]` is 1.
fn lfilter(b: &[f64], a: &[f64], x: &[f64], zi: Option<&[f64]>) -> Vec<f64> {
    let m = b.len() - 1;
    let mut z = zi.map_or_else(|| vec![0.0; m], <[f64]>::to_vec);
    x.iter()
        .map(|&v| {
            let y = b[0] * v + z.first().copied().unwrap_or(0.0);
            for i in 0..m {
                let after = z.get(i + 1).copied().unwrap_or(0.0);
                z[i] = b[i + 1] * v - a[i + 1] * y + after;
            }
            y
        })
        .collect()
}

/// The state of a constant input of 1 (`scipy.signal.lfilter_zi`).
fn steady_state(b: &[f64], a: &[f64]) -> Vec<f64> {
    let m = b.len() - 1;
    let gain = b.iter().sum::<f64>() / a.iter().sum::<f64>();
    // z[i] is what is still to come of the coefficients after i, for the input 1 and the output `gain`.
    let mut z = vec![0.0; m];
    let mut sum = 0.0;
    for i in (0..m).rev() {
        sum += b[i + 1] - a[i + 1] * gain;
        z[i] = sum;
    }
    z
}

fn filtfilt(b: &[f64], a: &[f64], x: &[f64]) -> Result<Vec<f64>, FilterError> {
    let pad = 3 * (b.len() - 1);
    if x.len() <= pad {
        return Err(FilterError::TooShort { need: pad, got: x.len() });
    }
    let zi = steady_state(b, a);
    let run = |v: &[f64]| {
        let start: Vec<f64> = zi.iter().map(|z| z * v[0]).collect();
        lfilter(b, a, v, Some(&start))
    };
    let mut there = run(&odd_ext(x, pad));
    there.reverse();
    let mut back = run(&there);
    back.reverse();
    Ok(back[pad..pad + x.len()].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FilterResponse, IirMethod, iir_filter};

    fn signal() -> Vec<f64> {
        (0..80).map(|i| 3.0 + (0.21 * i as f64).sin() + 0.4 * (2.3 * i as f64).cos()).collect()
    }

    fn near(got: &[f64], want: &[f64], tol: f64) {
        assert_eq!(got.len(), want.len());
        for (i, (g, w)) in got.iter().zip(want).enumerate() {
            assert!((g - w).abs() <= tol, "[{i}] {g} vs {w}");
        }
    }

    #[test]
    fn a_written_filter_applied_from_its_numbers_is_the_direct_run() {
        for (order, wn, response) in [
            (4, vec![0.24], FilterResponse::LowPass),
            (5, vec![0.3], FilterResponse::HighPass),
            (3, vec![0.2, 0.5], FilterResponse::BandPass),
        ] {
            for method in [IirMethod::Butterworth, IirMethod::Chebyshev2, IirMethod::Elliptic] {
                let f = iir_filter(order, &wn, response, method, 1.0, 40.0).unwrap();
                let (rows, gain) = f.sections_and_gain();
                assert!(rows.iter().all(|r| r[0] == 1.0 && r[3] == 1.0), "{rows:?}");
                let sos = FilterModel::from_sos(&rows, gain).unwrap();
                assert_eq!((sos.order(), sos.is_stable()), (f.poles.len(), true));
                let x = signal();
                near(&sos.apply(&x, false).unwrap(), &f.apply(&x, false).unwrap(), 1e-13);
                near(&sos.apply(&x, true).unwrap(), &f.apply(&x, true).unwrap(), 1e-12);
                let (b, a) = f.coefficients();
                let coef = FilterModel::from_coefficients(&b, &a).unwrap();
                near(&coef.apply(&x, false).unwrap(), &f.apply(&x, false).unwrap(), 1e-10);
            }
        }
    }

    #[test]
    fn coefficients_are_scaled_by_the_first_denominator_and_padded_to_one_length() {
        let m = FilterModel::from_coefficients(&[1.0], &[2.0, -1.0]).unwrap();
        assert_eq!(m, FilterModel::Coefficients { b: vec![0.5, 0.0], a: vec![1.0, -0.5] });
        near(&m.apply(&[1.0, 0.0, 0.0], false).unwrap(), &[0.5, 0.25, 0.125], 0.0);
        // a gain alone
        let m = FilterModel::from_coefficients(&[3.0], &[1.0]).unwrap();
        near(&m.apply(&[1.0, 2.0], true).unwrap(), &[9.0, 18.0], 0.0);
        // a constant stays a constant at the gain squared, both ways
        let m = FilterModel::from_coefficients(&[0.25, 0.25], &[1.0, -0.5]).unwrap();
        near(&m.apply(&[7.0; 20], true).unwrap(), &[7.0; 20], 1e-14);
    }

    #[test]
    fn unusable_filters_are_refused() {
        assert!(FilterModel::from_sos(&[], 1.0).is_err());
        assert!(FilterModel::from_sos(&[[1.0, 0.0, 0.0, 0.0, 1.0, 0.0]], 1.0).is_err());
        assert!(FilterModel::from_sos(&[[1.0, 0.0, f64::NAN, 1.0, 0.0, 0.0]], 1.0).is_err());
        assert!(FilterModel::from_coefficients(&[1.0], &[]).is_err());
        assert!(FilterModel::from_coefficients(&[1.0], &[0.0, 1.0]).is_err());
        // an integrator runs one way and is reported as not stable; it has no steady state
        let m = FilterModel::from_coefficients(&[1.0], &[1.0, -1.0]).unwrap();
        assert!(!m.is_stable());
        near(&m.apply(&[1.0; 4], false).unwrap(), &[1.0, 2.0, 3.0, 4.0], 0.0);
        assert!(m.apply(&[1.0; 40], true).unwrap_err().to_string().contains("not stable"));
        let short = FilterModel::from_coefficients(&[1.0, 1.0], &[1.0, -0.5]).unwrap();
        assert!(matches!(short.apply(&[1.0; 3], true), Err(FilterError::TooShort { need: 3, got: 3 })));
    }

    #[test]
    fn stability_is_decided_by_the_poles() {
        for (r1, r2, want) in [(0.5, -0.9, true), (0.999, 0.2, true), (1.0, 0.2, false), (-1.2, 0.1, false)] {
            let a = [1.0, -(r1 + r2), r1 * r2];
            assert_eq!(FilterModel::from_coefficients(&[1.0], &a).unwrap().is_stable(), want, "{r1} {r2}");
        }
    }
}
