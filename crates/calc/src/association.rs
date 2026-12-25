//! Measures of association of a table of counts (Origin's cross tabulation, "Measures of Association"): phi, Cramer's
//! V, the contingency coefficient, gamma, Kendall's tau-b and tau-c, Somers' D, lambda and the uncertainty coefficient.
//!
//! The definitions and the standard error `se` follow OriginLab's published algorithm page of the cross tabulation.
//! Where that page disagrees with a number OriginLab prints, or with the mathematics, the number or the mathematics is
//! used: Cramer's V divides by `min(R, C) - 1` (the page leaves the `- 1` out, its own tutorial does not), and the
//! symmetric uncertainty coefficient's error has `N` where the page has `1 / N`.
//!
//! The published standard errors of gamma, tau-b, Somers' D and the uncertainty coefficient are those under
//! independence (`value / se` tests against zero). Confidence limits need the error at the table as it is: `ase`, the
//! delta method over the multinomial covariance (Goodman and Kruskal 1972; Brown and Benedetti 1977). For tau-c and
//! lambda the two are the same.
//!
//! A measure is a function `g` of the counts that does not change when all are multiplied by one number, so its
//! delta-method variance is `sum f (dg/df)^2`.

use crate::crosstab::Crosstab;

/// A measure with its two standard errors; NaN where undefined or not available.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measure {
    pub value: f64,
    /// The standard error of the published formula.
    pub se: f64,
    /// The asymptotic standard error at the observed table, for confidence limits.
    pub ase: f64,
}

impl Measure {
    const UNDEFINED: Measure = Measure { value: f64::NAN, se: f64::NAN, ase: f64::NAN };

    fn value_only(value: f64) -> Measure {
        Measure { value, ..Measure::UNDEFINED }
    }
}

/// One measure in its three forms: the column variable predicted from the row variable (`C|R`), the row variable from
/// the column variable (`R|C`), and symmetric.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Directional {
    pub c_given_r: Measure,
    pub r_given_c: Measure,
    pub symmetric: Measure,
}

impl Directional {
    const UNDEFINED: Directional =
        Directional { c_given_r: Measure::UNDEFINED, r_given_c: Measure::UNDEFINED, symmetric: Measure::UNDEFINED };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Association {
    /// `sqrt(chi-square / N)`; for a 2 x 2 table with the sign of the correlation, `(ad - bc) / sqrt(r1 r2 c1 c2)`.
    pub phi: Measure,
    pub cramer_v: Measure,
    pub contingency: Measure,
    pub gamma: Measure,
    pub tau_b: Measure,
    pub tau_c: Measure,
    pub somers_d: Directional,
    pub lambda: Directional,
    pub uncertainty: Directional,
}

impl Association {
    const UNDEFINED: Association = Association {
        phi: Measure::UNDEFINED,
        cramer_v: Measure::UNDEFINED,
        contingency: Measure::UNDEFINED,
        gamma: Measure::UNDEFINED,
        tau_b: Measure::UNDEFINED,
        tau_c: Measure::UNDEFINED,
        somers_d: Directional::UNDEFINED,
        lambda: Directional::UNDEFINED,
        uncertainty: Directional::UNDEFINED,
    };
}

/// `a - b`, or exactly 0 where the difference is only the rounding of the two.
fn diff(a: f64, b: f64) -> f64 {
    let d = a - b;
    if d.abs() <= 32.0 * f64::EPSILON * (a.abs() + b.abs()) { 0.0 } else { d }
}

/// `num / den`, NaN for an empty denominator.
fn ratio(num: f64, den: f64) -> f64 {
    if den > 0.0 { num / den } else { f64::NAN }
}

/// The position of the largest number; of several equal ones `prefer`, when it is one of them, otherwise the first.
fn largest(v: impl Iterator<Item = i128>, prefer: Option<usize>) -> (usize, i128) {
    let mut best = (0, i128::MIN);
    for (i, x) in v.enumerate() {
        if x > best.1 || (x == best.1 && prefer == Some(i)) {
            best = (i, x);
        }
    }
    best
}

/// The measures of association of `t`. The order of the levels matters for gamma, tau and Somers' D only. Every value is
/// NaN for a table with one row, one column or a negative count.
pub fn association(t: &Crosstab) -> Association {
    let (nr, nc) = (t.rows(), t.cols());
    if nr < 2 || nc < 2 || t.counts.iter().flatten().any(|c| *c < 0) {
        return Association::UNDEFINED;
    }
    // Whole numbers throughout, so that an independent table gives exactly 0 and a perfect one exactly 1.
    let f: Vec<Vec<i128>> = t.counts.iter().map(|r| r.iter().map(|c| i128::from(*c)).collect()).collect();
    let r: Vec<i128> = f.iter().map(|x| x.iter().sum()).collect();
    let c: Vec<i128> = (0..nc).map(|j| f.iter().map(|x| x[j]).sum()).collect();
    let n: i128 = r.iter().sum();
    if n != i128::from(t.total) || n >= i128::from(i64::MAX) {
        return Association::UNDEFINED; // the sums of the table were cut off
    }
    let nf = n as f64;
    let q = nr.min(nc) as f64;
    // Sums over the cells with a count: the others add nothing to a variance.
    let sum = |g: &dyn Fn(usize, usize) -> f64| -> f64 {
        let mut s = 0.0;
        for (i, row) in f.iter().enumerate() {
            for (j, x) in row.iter().enumerate() {
                if *x > 0 {
                    s += *x as f64 * g(i, j);
                }
            }
        }
        s
    };

    // Chi-square based. chi-square / N = sum (N f - r c)^2 / (N^2 r c), with exact numerators.
    let excess = |i: usize, j: usize| (n * f[i][j] - r[i] * c[j]) as f64;
    let mut phi2 = 0.0;
    for (i, ri) in r.iter().enumerate() {
        for (j, cj) in c.iter().enumerate() {
            let e = excess(i, j) / nf;
            phi2 += e * e / (*ri as f64 * *cj as f64);
        }
    }
    let phi2 = phi2.min(q - 1.0);
    let phi = if nr == 2 && nc == 2 {
        let margins = (r[0] as f64 * r[1] as f64).sqrt() * (c[0] as f64 * c[1] as f64).sqrt();
        ((f[0][0] * f[1][1] - f[0][1] * f[1][0]) as f64 / margins).clamp(-1.0, 1.0)
    } else {
        phi2.sqrt()
    };

    // Pairs of cases. `conc` counts the cases below and to the right plus above and to the left of a cell, `disc` the
    // other two corners.
    let mut conc = vec![vec![0i128; nc]; nr];
    let mut disc = vec![vec![0i128; nc]; nr];
    {
        // `above[j]` = the cases in the rows above, columns 0..j.
        let mut above = vec![0i128; nc + 1];
        for i in 0..nr {
            for j in 0..nc {
                conc[i][j] += above[j];
                disc[i][j] += above[nc] - above[j + 1];
            }
            let mut cum = 0i128;
            for j in 0..nc {
                cum += f[i][j];
                above[j + 1] += cum;
            }
        }
        // The same for the rows below.
        let mut below = vec![0i128; nc + 1];
        for i in (0..nr).rev() {
            for j in 0..nc {
                conc[i][j] += below[nc] - below[j + 1];
                disc[i][j] += below[j];
            }
            let mut cum = 0i128;
            for j in 0..nc {
                cum += f[i][j];
                below[j + 1] += cum;
            }
        }
    }
    let pairs = |m: &[Vec<i128>]| -> i128 {
        f.iter().zip(m).map(|(a, b)| a.iter().zip(b).map(|(x, y)| x * y).sum::<i128>()).sum()
    };
    let (p, qq) = (pairs(&conc), pairs(&disc));
    let s = (p - qq) as f64;
    let dr = (n * n - r.iter().map(|x| x * x).sum::<i128>()) as f64;
    let dc = (n * n - c.iter().map(|x| x * x).sum::<i128>()) as f64;
    let net = |i: usize, j: usize| (conc[i][j] - disc[i][j]) as f64;
    // sqrt(sum f (C - D)^2 - (P - Q)^2 / N), as a sum about its mean.
    let spread = sum(&|i, j| diff(net(i, j), s / nf).powi(2)).sqrt();
    let row_rest = |i: usize| (n - r[i]) as f64;
    let col_rest = |j: usize| (n - c[j]) as f64;
    let pq = (p + qq) as f64;
    let gamma = Measure {
        value: ratio(s, pq),
        se: ratio(2.0 * spread, pq),
        ase: if pq > 0.0 {
            let (p, qq) = (p as f64 / pq, qq as f64 / pq);
            4.0 * sum(&|i, j| diff(conc[i][j] as f64 * qq, disc[i][j] as f64 * p).powi(2)).sqrt() / pq
        } else {
            f64::NAN
        },
    };
    let root = dr.sqrt() * dc.sqrt();
    let square = dr == dc;
    let tau_b = Measure {
        value: if square { s / dr } else { s / root },
        se: 2.0 * spread / root,
        ase: sum(&|i, j| diff(2.0 * net(i, j), s / dr * row_rest(i) + s / dc * col_rest(j)).powi(2)).sqrt() / root,
    };
    let c_scale = q / (q - 1.0) / nf / nf;
    let tau_c = Measure { value: s * c_scale, se: 2.0 * spread * c_scale, ase: 2.0 * spread * c_scale };
    let somers = |d: f64, rest: &dyn Fn(usize, usize) -> f64| Measure {
        value: s / d,
        se: 2.0 * spread / d,
        ase: 2.0 * sum(&|i, j| diff(net(i, j), s / d * rest(i, j)).powi(2)).sqrt() / d,
    };
    let somers_d = Directional {
        c_given_r: somers(dr, &|i, _| row_rest(i)),
        r_given_c: somers(dc, &|_, j| col_rest(j)),
        symmetric: somers(0.5 * (dr + dc), &|i, j| 0.5 * (row_rest(i) + col_rest(j))),
    };

    Association {
        phi: Measure::value_only(phi),
        cramer_v: Measure::value_only(if nr == 2 && nc == 2 { phi.abs() } else { (phi2 / (q - 1.0)).sqrt() }),
        contingency: Measure::value_only((phi2 / (phi2 + 1.0)).sqrt()),
        gamma,
        tau_b,
        tau_c,
        somers_d,
        lambda: lambda(&f, &r, &c, n),
        uncertainty: uncertainty(&f, &r, &c, n),
    }
}

/// Goodman and Kruskal's lambda: by how much the knowledge of one variable lowers the number of wrong guesses of the
/// other. Undefined where all cases are in one level of the guessed variable. Where the largest count of a row or
/// column occurs more than once the standard error depends on which is taken: the one in the largest level of the
/// guessed variable, otherwise the first (Argos's choice).
fn lambda(f: &[Vec<i128>], r: &[i128], c: &[i128], n: i128) -> Directional {
    let (l, cm) = largest(c.iter().copied(), None);
    let (k, rm) = largest(r.iter().copied(), None);
    let in_row: Vec<(usize, i128)> = f.iter().map(|row| largest(row.iter().copied(), Some(l))).collect();
    let in_col: Vec<(usize, i128)> = (0..c.len()).map(|j| largest(f.iter().map(|row| row[j]), Some(k))).collect();
    let one = |maxima: &[(usize, i128)], modal: usize, modal_total: i128| {
        let hits: i128 = maxima.iter().map(|m| m.1).sum();
        let same: i128 = maxima.iter().filter(|m| m.0 == modal).map(|m| m.1).sum();
        let rest = (n - modal_total) as f64;
        if rest <= 0.0 {
            return Measure::UNDEFINED;
        }
        let misses = (n - hits) as f64 / rest;
        let se = (misses * ((hits + modal_total - 2 * same) as f64 / rest) / rest).sqrt();
        Measure { value: (hits - modal_total) as f64 / rest, se, ase: se }
    };
    let c_given_r = one(&in_row, l, cm);
    let r_given_c = one(&in_col, k, rm);
    let w = (2 * n - rm - cm) as f64;
    let symmetric = if w > 0.0 {
        let hits: i128 = in_row.iter().chain(&in_col).map(|m| m.1).sum();
        let value = (hits - cm - rm) as f64 / w;
        let mut v = 0.0;
        for (i, row) in f.iter().enumerate() {
            for (j, x) in row.iter().enumerate() {
                if *x > 0 {
                    let on = |b: bool| f64::from(u8::from(b));
                    let modal = on(j == l) + on(i == k);
                    let gain = on(in_row[i].0 == j) + on(in_col[j].0 == i) - modal;
                    v += *x as f64 * diff(gain, value * (2.0 - modal)).powi(2);
                }
            }
        }
        let se = v.sqrt() / w;
        Measure { value, se, ase: se }
    } else {
        Measure::UNDEFINED
    };
    Directional { c_given_r, r_given_c, symmetric }
}

/// Theil's uncertainty coefficient: the share of the entropy of one variable that the other explains.
fn uncertainty(f: &[Vec<i128>], r: &[i128], c: &[i128], n: i128) -> Directional {
    let nf = n as f64;
    let share = |x: i128| if x == n { 0.0 } else { (x as f64 / nf).ln() };
    let entropy = |v: &[i128]| -> f64 { -v.iter().filter(|x| **x > 0).map(|&x| x as f64 / nf * share(x)).sum::<f64>() };
    let (hx, hy) = (entropy(r), entropy(c));
    // ln(f N / (r c)) from the exact difference, so that it is 0 for an independent cell.
    let log_ratio = |i: usize, j: usize| {
        let rc = (r[i] * c[j]) as f64;
        ((n * f[i][j] - r[i] * c[j]) as f64 / rc).ln_1p()
    };
    let cells: Vec<(usize, usize, f64, f64)> = f
        .iter()
        .enumerate()
        .flat_map(|(i, row)| row.iter().enumerate().map(move |(j, x)| (i, j, *x)))
        .filter(|x| x.2 > 0)
        .map(|(i, j, x)| (i, j, x as f64, log_ratio(i, j)))
        .collect();
    let mutual = cells.iter().map(|x| x.2 / nf * x.3).sum::<f64>().max(0.0);
    let null = cells.iter().map(|x| x.2 * diff(x.3, mutual).powi(2)).sum::<f64>().sqrt() / nf;
    // `h` is the entropy the information is compared with, `log_share` its derivative's part of a cell.
    let one = |h: f64, log_share: &dyn Fn(usize, usize) -> f64| {
        if h <= 0.0 {
            return Measure::UNDEFINED;
        }
        let gap = diff(h, mutual);
        let value = if gap <= 0.0 { 1.0 } else { mutual / h };
        let v: f64 = cells.iter().map(|x| x.2 * diff(x.3, -value * log_share(x.0, x.1)).powi(2)).sum();
        Measure { value, se: null / h, ase: v.sqrt() / nf / h }
    };
    Directional {
        c_given_r: one(hy, &|_, j| share(c[j])),
        r_given_c: one(hx, &|i, _| share(r[i])),
        symmetric: one(0.5 * (hx + hy), &|i, j| 0.5 * (share(r[i]) + share(c[j]))),
    }
}
