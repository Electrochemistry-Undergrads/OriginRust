//! Cross tabulation: a table of counts of two categorical variables with its row, column and total
//! percentages, the chi-square tests of independence (Pearson and likelihood ratio) and, for a table of two
//! rows and two columns, Fisher's exact test.
//!
//! The formulas are the textbook ones. Origin 2016 was measured on the numbers (Yates, Pearson, likelihood
//! ratio, linear association, odds ratio and relative risks with their limits, kappa, Bowker; see
//! `docs/spec/statistics.md` section 15 and `crates/calc/tests/it/origin_crosstab.rs`); the scipy references
//! (`chi2_contingency`, `fisher_exact`) are in `tools/scipy_stats_compare.py`.

use statrs::distribution::{ChiSquared, ContinuousCDF, Normal};

/// A table of counts with the quantities derived from it. `counts[i][j]` is the count of row level `i` and
/// column level `j`.
#[derive(Debug, Clone, PartialEq)]
pub struct Crosstab {
    /// Counts of cases, or sums of the (rounded) weights of a frequency column, which may be negative as in
    /// Origin ([`Crosstab::weighted`]).
    pub counts: Vec<Vec<i64>>,
    pub row_totals: Vec<i64>,
    pub col_totals: Vec<i64>,
    pub total: i64,
    /// Counts expected if the two variables were independent: `row total * column total / total`.
    pub expected: Vec<Vec<f64>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrosstabError {
    /// No row or no column (Origin accepts a table with one level: chi-square 0, df 0, p 1).
    TooSmall,
    /// The rows of the table do not all have the same length.
    Ragged,
    /// A row or a column adds up to zero, so its expected counts are zero.
    EmptyMargin,
}

impl std::fmt::Display for CrosstabError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CrosstabError::TooSmall => write!(f, "a cross tabulation needs at least one level in each variable"),
            CrosstabError::Ragged => write!(f, "the rows of the table have different lengths"),
            CrosstabError::EmptyMargin => {
                write!(f, "a row or a column of the table has no counts (or its weights add up to 0)")
            }
        }
    }
}

/// A chi-square test of independence.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChiSquareTest {
    pub statistic: f64,
    pub df: f64,
    pub p: f64,
}

/// The most tables with the same margins that Fisher's exact test adds up.
pub const MAX_FISHER_TABLES: usize = 5_000_000;

/// Fisher's exact test of a 2 x 2 table (the first row against the second, the first column against the
/// second).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fisher {
    /// Sample odds ratio `a d / (b c)`; infinite where `b c = 0` (scipy's convention; the report of the cross
    /// tabulation uses [`Crosstab::odds_ratio`], which follows Origin and is undefined for a zero cell).
    pub odds_ratio: f64,
    /// The textbook two-sided value: every table at most as likely as this one, equally likely ones included.
    /// Origin sometimes leaves an equally likely one of the other tail out (statistics.md 15.2).
    pub p_two_sided: f64,
    /// The first row has a smaller count in the first column (`P(X <= a)`).
    pub p_less: f64,
    /// The first row has a larger count in the first column (`P(X >= a)`).
    pub p_greater: f64,
}

fn chi_square_sf(x: f64, df: f64) -> f64 {
    if df == 0.0 {
        // A table with one level (Origin: chi-square 0, df 0, p 1).
        return 1.0;
    }
    ChiSquared::new(df).map_or(f64::NAN, |d| d.sf(x.max(0.0)))
}

/// A ratio with its confidence limits (odds ratio, relative risk). All three are NaN where it is undefined.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RatioCi {
    pub value: f64,
    pub lcl: f64,
    pub ucl: f64,
}

impl RatioCi {
    const UNDEFINED: RatioCi = RatioCi { value: f64::NAN, lcl: f64::NAN, ucl: f64::NAN };
}

/// Cohen's kappa of a square table with its standard error, limits and test against zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kappa {
    pub value: f64,
    /// The standard error shown with the value (Fleiss, Cohen and Everitt 1969, not assuming kappa is 0).
    pub se: f64,
    pub lcl: f64,
    pub ucl: f64,
    /// `value / SE0` with the standard error under the null hypothesis (not the one shown).
    pub z: f64,
    pub p_one_sided: f64,
    pub p_two_sided: f64,
}

/// Two-sided standard normal quantile for a confidence level `1 - alpha`.
fn z_two_sided(alpha: f64) -> f64 {
    Normal::new(0.0, 1.0).map_or(f64::NAN, |n| n.inverse_cdf(1.0 - alpha / 2.0))
}

impl Crosstab {
    pub fn new(counts: Vec<Vec<usize>>) -> Result<Crosstab, CrosstabError> {
        Crosstab::weighted(
            counts.into_iter().map(|r| r.into_iter().map(|c| i64::try_from(c).unwrap_or(i64::MAX)).collect()).collect(),
        )
    }

    /// A table whose cells are sums of weights (Origin's frequency column, rounded to integers). A negative cell
    /// is kept, as Origin keeps it: the percentages, expected counts and chi-square statistics are computed from
    /// it as from any count (Origin 2016, c15: Pearson -4.57143 with p 1); Fisher's test is not made.
    pub fn weighted(counts: Vec<Vec<i64>>) -> Result<Crosstab, CrosstabError> {
        let (nr, nc) = (counts.len(), counts.first().map_or(0, Vec::len));
        if nr < 1 || nc < 1 {
            return Err(CrosstabError::TooSmall);
        }
        if counts.iter().any(|r| r.len() != nc) {
            return Err(CrosstabError::Ragged);
        }
        let row_totals: Vec<i64> = counts.iter().map(|r| r.iter().fold(0i64, |a, c| a.saturating_add(*c))).collect();
        let col_totals: Vec<i64> = (0..nc).map(|j| counts.iter().fold(0i64, |a, r| a.saturating_add(r[j]))).collect();
        let total: i64 = row_totals.iter().fold(0i64, |a, c| a.saturating_add(*c));
        if row_totals.contains(&0) || col_totals.contains(&0) || total <= 0 {
            return Err(CrosstabError::EmptyMargin);
        }
        let expected = row_totals
            .iter()
            .map(|&r| col_totals.iter().map(|&c| r as f64 * c as f64 / total as f64).collect())
            .collect();
        Ok(Crosstab { counts, row_totals, col_totals, total, expected })
    }

    pub fn rows(&self) -> usize {
        self.counts.len()
    }

    pub fn cols(&self) -> usize {
        self.col_totals.len()
    }

    /// The count as a percentage of its row total.
    pub fn row_percent(&self, i: usize, j: usize) -> f64 {
        100.0 * self.counts[i][j] as f64 / self.row_totals[i] as f64
    }

    pub fn col_percent(&self, i: usize, j: usize) -> f64 {
        100.0 * self.counts[i][j] as f64 / self.col_totals[j] as f64
    }

    pub fn total_percent(&self, i: usize, j: usize) -> f64 {
        100.0 * self.counts[i][j] as f64 / self.total as f64
    }

    /// Cells whose expected count is below 5 (the rule of thumb for trusting the chi-square approximation).
    pub fn cells_expected_below_5(&self) -> usize {
        self.expected.iter().flatten().filter(|e| **e < 5.0).count()
    }

    /// The number Origin writes in its footnote "K cell(s) with expected count(s) less than 5". It is not the
    /// number of such cells: Origin looks at the expected count of the first column only, once for every column
    /// and for the totals, in every row and in the row of totals (statistics.md 15.2).
    pub fn small_expected_footnote_count(&self) -> usize {
        let first = self.col_totals[0] as f64;
        let rows = self.row_totals.iter().copied().chain(std::iter::once(self.total));
        rows.filter(|&r| r as f64 * first / (self.total as f64) < 5.0).count() * (self.cols() + 1)
    }

    fn df(&self) -> f64 {
        ((self.rows() - 1) * (self.cols() - 1)) as f64
    }

    /// Pearson's chi-square: the sum of `(observed - expected)^2 / expected`.
    pub fn pearson(&self) -> ChiSquareTest {
        let mut x = 0.0;
        for (orow, erow) in self.counts.iter().zip(&self.expected) {
            for (o, e) in orow.iter().zip(erow) {
                x += (*o as f64 - e).powi(2) / e;
            }
        }
        ChiSquareTest { statistic: x, df: self.df(), p: chi_square_sf(x, self.df()) }
    }

    /// The likelihood ratio chi-square (G-test): `2 sum observed ln(observed / expected)`, empty cells adding 0.
    pub fn likelihood_ratio(&self) -> ChiSquareTest {
        let mut g = 0.0;
        for (orow, erow) in self.counts.iter().zip(&self.expected) {
            for (o, e) in orow.iter().zip(erow) {
                if *o > 0 {
                    g += *o as f64 * (*o as f64 / e).ln();
                }
            }
        }
        let g = 2.0 * g;
        ChiSquareTest { statistic: g, df: self.df(), p: chi_square_sf(g, self.df()) }
    }

    /// Pearson's chi-square of a 2 x 2 table with Yates' continuity correction (each observed count is moved
    /// by 0.5, or by less where that would pass the expected count, towards it). `None` for larger tables.
    pub fn yates(&self) -> Option<ChiSquareTest> {
        if self.rows() != 2 || self.cols() != 2 {
            return None;
        }
        let mut x = 0.0;
        for (orow, erow) in self.counts.iter().zip(&self.expected) {
            for (o, e) in orow.iter().zip(erow) {
                let diff = e - *o as f64;
                let adjusted = *o as f64 + diff.signum() * diff.abs().min(0.5);
                x += (adjusted - e).powi(2) / e;
            }
        }
        Some(ChiSquareTest { statistic: x, df: 1.0, p: chi_square_sf(x, 1.0) })
    }

    /// Residual `observed - expected` of a cell.
    pub fn residual(&self, i: usize, j: usize) -> f64 {
        self.counts[i][j] as f64 - self.expected[i][j]
    }

    /// Standardised residual `(O - E) / sqrt(E)`.
    pub fn std_residual(&self, i: usize, j: usize) -> f64 {
        self.residual(i, j) / self.expected[i][j].sqrt()
    }

    /// What the cell adds to Pearson's chi-square, `(O - E)^2 / E`.
    pub fn contribution(&self, i: usize, j: usize) -> f64 {
        self.residual(i, j).powi(2) / self.expected[i][j]
    }

    /// Adjusted residual `(O - E) / sqrt(E (1 - row total / N) (1 - column total / N))`; NaN where a margin
    /// holds every row (one level), which Origin shows as `--`.
    pub fn adj_residual(&self, i: usize, j: usize) -> f64 {
        let n = self.total as f64;
        let v = self.expected[i][j] * (1.0 - self.row_totals[i] as f64 / n) * (1.0 - self.col_totals[j] as f64 / n);
        if v > 0.0 { self.residual(i, j) / v.sqrt() } else { f64::NAN }
    }

    /// Linear association `(N - 1) r^2` (df 1) with `r` the Pearson correlation of the numeric level values
    /// (`row_scores[i]`, `col_scores[j]`) over the counted rows. `None` with a constant variable (fewer than
    /// two levels) or fewer than two rows.
    pub fn linear_association(&self, row_scores: &[f64], col_scores: &[f64]) -> Option<ChiSquareTest> {
        if row_scores.len() != self.rows() || col_scores.len() != self.cols() || self.total < 2 {
            return None;
        }
        let n = self.total as f64;
        let mx: f64 = self.row_totals.iter().zip(row_scores).map(|(&c, x)| c as f64 * x).sum::<f64>() / n;
        let my: f64 = self.col_totals.iter().zip(col_scores).map(|(&c, y)| c as f64 * y).sum::<f64>() / n;
        let sxx: f64 = self.row_totals.iter().zip(row_scores).map(|(&c, x)| c as f64 * (x - mx).powi(2)).sum();
        let syy: f64 = self.col_totals.iter().zip(col_scores).map(|(&c, y)| c as f64 * (y - my).powi(2)).sum();
        let mut sxy = 0.0;
        for (i, row) in self.counts.iter().enumerate() {
            for (j, &c) in row.iter().enumerate() {
                sxy += c as f64 * (row_scores[i] - mx) * (col_scores[j] - my);
            }
        }
        if sxx <= 0.0 || syy <= 0.0 {
            return None;
        }
        let x = (n - 1.0) * sxy * sxy / (sxx * syy);
        Some(ChiSquareTest { statistic: x, df: 1.0, p: chi_square_sf(x, 1.0) })
    }

    /// Odds ratio `a d / (b c)` of a 2 x 2 table with the Woolf limits `exp(ln OR +- z sqrt(1/a + 1/b + 1/c +
    /// 1/d))` at confidence `1 - alpha`. As the relative risks, measured in Origin 2016 (T700): an empty `b` or `c`
    /// (denominator) is undefined (all NaN, `--`), otherwise an empty `a` or `d` gives 0 with limits 0 and 0.
    /// `None` for other sizes.
    pub fn odds_ratio(&self, alpha: f64) -> Option<RatioCi> {
        if self.rows() != 2 || self.cols() != 2 {
            return None;
        }
        let c = |i: usize, j: usize| self.counts[i][j] as f64;
        let (a, b, cc, d) = (c(0, 0), c(0, 1), c(1, 0), c(1, 1));
        if b == 0.0 || cc == 0.0 {
            return Some(RatioCi::UNDEFINED);
        }
        if a == 0.0 || d == 0.0 {
            return Some(RatioCi { value: 0.0, lcl: 0.0, ucl: 0.0 });
        }
        let or = a * d / (b * cc);
        let half = z_two_sided(alpha) * (1.0 / a + 1.0 / b + 1.0 / cc + 1.0 / d).sqrt();
        Some(RatioCi { value: or, lcl: (or.ln() - half).exp(), ucl: (or.ln() + half).exp() })
    }

    /// The four relative risks of a 2 x 2 table in Origin's order: `P(c1|r1)/P(c1|r2)`, `P(c1|r2)/P(c1|r1)`,
    /// `P(c2|r1)/P(c2|r2)`, `P(c2|r2)/P(c2|r1)`, each with limits `exp(ln RR +- z sqrt(1/x1 - 1/n1 + 1/x2 -
    /// 1/n2))`. A zero numerator gives 0 with limits 0 and 0; a zero denominator is undefined (NaN).
    pub fn relative_risks(&self, alpha: f64) -> Option<[RatioCi; 4]> {
        if self.rows() != 2 || self.cols() != 2 {
            return None;
        }
        let z = z_two_sided(alpha);
        let c = |i: usize, j: usize| self.counts[i][j] as f64;
        let (n1, n2) = (self.row_totals[0] as f64, self.row_totals[1] as f64);
        let rr = |x1: f64, m1: f64, x2: f64, m2: f64| {
            if x2 == 0.0 {
                RatioCi::UNDEFINED
            } else if x1 == 0.0 {
                RatioCi { value: 0.0, lcl: 0.0, ucl: 0.0 }
            } else {
                let value = (x1 / m1) / (x2 / m2);
                let half = z * (1.0 / x1 - 1.0 / m1 + 1.0 / x2 - 1.0 / m2).sqrt();
                RatioCi { value, lcl: (value.ln() - half).exp(), ucl: (value.ln() + half).exp() }
            }
        };
        Some([
            rr(c(0, 0), n1, c(1, 0), n2),
            rr(c(1, 0), n2, c(0, 0), n1),
            rr(c(0, 1), n1, c(1, 1), n2),
            rr(c(1, 1), n2, c(0, 1), n1),
        ])
    }

    /// Cohen's kappa for a square table whose row and column levels are the same set in the same order
    /// (the caller checks the levels). `None` when the table is not square, has one level or `1 - pe` is 0.
    pub fn kappa(&self, alpha: f64) -> Option<Kappa> {
        let k = self.rows();
        if k != self.cols() || k < 2 {
            return None;
        }
        let n = self.total as f64;
        let p = |i: usize, j: usize| self.counts[i][j] as f64 / n;
        let ri = |i: usize| self.row_totals[i] as f64 / n;
        let ci = |i: usize| self.col_totals[i] as f64 / n;
        let po: f64 = (0..k).map(|i| p(i, i)).sum();
        let pe: f64 = (0..k).map(|i| ri(i) * ci(i)).sum();
        if (1.0 - pe) <= 0.0 {
            return None;
        }
        let kappa = (po - pe) / (1.0 - pe);
        // Fleiss, Cohen and Everitt (1969): the standard error that does not assume kappa = 0.
        let mut a = 0.0;
        let mut b = 0.0;
        for i in 0..k {
            a += p(i, i) * ((1.0 - pe) - (ri(i) + ci(i)) * (1.0 - po)).powi(2);
            for j in 0..k {
                if i != j {
                    b += p(i, j) * (ci(i) + ri(j)).powi(2);
                }
            }
        }
        let c = (po * pe - 2.0 * pe + po).powi(2);
        let se = ((a + (1.0 - po).powi(2) * b - c) / (n * (1.0 - pe).powi(4))).max(0.0).sqrt();
        let sum: f64 = (0..k).map(|i| ri(i) * ci(i) * (ri(i) + ci(i))).sum();
        let se0 = (pe + pe * pe - sum).max(0.0).sqrt() / ((1.0 - pe) * n.sqrt());
        let z = kappa / se0;
        let half = z_two_sided(alpha) * se;
        let normal = Normal::new(0.0, 1.0);
        // Prob>z is the tail beyond |z| and Prob>|z| twice that, for a negative kappa too (measured T700: kappa
        // -0.571, Z -2.160 give 0.01538 and 0.03075).
        let p_one = normal.as_ref().map_or(f64::NAN, |d| d.sf(z.abs()));
        let p_two = 2.0 * p_one;
        Some(Kappa {
            value: kappa,
            se,
            lcl: kappa - half,
            ucl: kappa + half,
            z,
            p_one_sided: p_one,
            p_two_sided: p_two,
        })
    }

    /// Bowker's test of symmetry `sum_{i<j} (n_ij - n_ji)^2 / (n_ij + n_ji)` (McNemar's test for 2 x 2), an empty
    /// pair adding nothing; df = `k (k - 1) / 2`, every pair counted even when empty (measured T700: 3 x 3 tables
    /// with one and two empty pairs have df 3); no continuity correction. `None` unless the table is square.
    pub fn bowker(&self) -> Option<ChiSquareTest> {
        let k = self.rows();
        if k != self.cols() {
            return None;
        }
        let (mut x, mut df) = (0.0, 0usize);
        for i in 0..k {
            for j in i + 1..k {
                let (u, v) = (self.counts[i][j] as f64, self.counts[j][i] as f64);
                if u + v > 0.0 {
                    x += (u - v).powi(2) / (u + v);
                }
                df += 1;
            }
        }
        Some(ChiSquareTest { statistic: x, df: df as f64, p: chi_square_sf(x, df as f64) })
    }

    /// Fisher's exact test; `None` unless the table is 2 x 2, with a negative count, and where more than
    /// [`MAX_FISHER_TABLES`] tables have its margins (the chi-square tests are as good there).
    pub fn fisher(&self) -> Option<Fisher> {
        if self.rows() != 2 || self.cols() != 2 {
            return None;
        }
        let cell = |i: usize, j: usize| usize::try_from(self.counts[i][j]).ok();
        // A negative cell (a negative weight) has no hypergeometric distribution.
        let (a, b, c, d) = (cell(0, 0)?, cell(0, 1)?, cell(1, 0)?, cell(1, 1)?);
        let odds_ratio = if b > 0 && c > 0 { (a as f64 * d as f64) / (b as f64 * c as f64) } else { f64::INFINITY };
        // The counts that the first cell can have with these margins.
        if b.min(c) + a.min(d) >= MAX_FISHER_TABLES {
            return None;
        }
        let (p_less, p_greater, p_two_sided) = fisher_exact(a, b, c, d);
        Some(Fisher { odds_ratio, p_two_sided, p_less, p_greater })
    }
}

/// `(left, right, two-sided)` probabilities of the table `a b / c d`: `P(X <= a)`, `P(X >= a)` and the sum over
/// every count no more probable than `a` (within 1 part in 1e7, so that a mirror table of equal probability is
/// counted), with `X` the count of the first cell, hypergeometric with the table's margins. Origin leaves such a
/// mirror table out of the two-sided value for some tables, which is not reproduced (statistics.md 15.2).
fn fisher_exact(a: usize, b: usize, c: usize, d: usize) -> (f64, f64, f64) {
    let lowest = a - a.min(d);
    let highest = a + b.min(c);
    let (row, col, n) = ((a + b) as f64, (a + c) as f64, (a + b + c + d) as f64);
    // The weights are relative to the most probable count and follow from P(k + 1) / P(k), so that no factorial
    // or logarithm of a large number enters.
    let mode = (((row + 1.0) * (col + 1.0) / (n + 2.0)) as usize).clamp(lowest, highest);
    let up = |k: usize| {
        let k = k as f64;
        (row - k) * (col - k) / ((k + 1.0) * (n - row - col + k + 1.0))
    };
    let mut weights = vec![0.0; highest - lowest + 1];
    weights[mode - lowest] = 1.0;
    for k in mode..highest {
        weights[k + 1 - lowest] = weights[k - lowest] * up(k);
    }
    for k in (lowest..mode).rev() {
        weights[k - lowest] = weights[k + 1 - lowest] / up(k);
    }
    // Added from the smallest, so that the tails do not lose their digits.
    let sum = |part: &[f64]| {
        let mut sorted = part.to_vec();
        sorted.sort_by(f64::total_cmp);
        sorted.iter().sum::<f64>()
    };
    let total = sum(&weights);
    let observed = weights[a - lowest];
    let extreme: Vec<f64> = weights.iter().copied().filter(|w| *w <= observed * (1.0 + 1e-7)).collect();
    let part = |x: &[f64]| (sum(x) / total).min(1.0);
    (part(&weights[..=a - lowest]), part(&weights[a - lowest..]), part(&extreme))
}

/// The Cochran-Mantel-Haenszel analysis of a 2 x 2 table in each of K layers (strata): the test of no
/// association given the layer, the Mantel-Haenszel common odds ratio with Robins-Breslow-Greenland limits, and
/// Breslow-Day's test (with Tarone's correction) that the odds ratio is the same in every layer. Textbook
/// definitions (Agresti, Categorical Data Analysis, 6.3; Robins, Breslow and Greenland 1986; Breslow and Day 1980);
/// checked against R's `mantelhaen.test` example and against Origin's report (statistics.md 15.2, suite
/// `crosstab_cmh`), whose Breslow-Day arithmetic is repeated as it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cmh {
    /// `(|sum a - sum E(a)| - 1/2)^2 / sum Var(a)`, df 1: the one Origin shows. The correction is applied even
    /// where the difference is below 1/2 (R's `mantelhaen.test` leaves it out there).
    pub corrected: ChiSquareTest,
    /// The same without the continuity correction.
    pub uncorrected: ChiSquareTest,
    /// `sum(a d / n) / sum(b c / n)`: 0 where `a d` is 0 in every layer; NaN where `b c` is (Origin shows `--`).
    pub odds_ratio: f64,
    /// Robins-Breslow-Greenland limits at `1 - alpha` (NaN where the estimate is 0 or infinite).
    pub odds_ratio_limits: (f64, f64),
    /// Standard error of `ln` of the common odds ratio (the square root of the Robins-Breslow-Greenland variance;
    /// NaN where the estimate is 0 or infinite).
    pub log_odds_ratio_se: f64,
    /// Breslow-Day's homogeneity test, df = layers - 1, as Origin computes it (see `breslow_day`). The statistic
    /// is NaN where Origin shows `--`; the p beside it is then 0, 1 or NaN (`--`).
    pub breslow_day: ChiSquareTest,
    /// Breslow-Day with Tarone's correction `X - (sum (a - A))^2 / sum Var(A)` (Tarone 1985; the second row of Origin's
    /// pair). The published page of Origin prints the sum of the squares instead of the square of the sum.
    pub tarone: ChiSquareTest,
    /// Breslow-Day's numbers are decided by rounding: a fitted count is 0, or the common odds ratio is 1, to
    /// within rounding error. Origin shows them as they come out; a caller should say so.
    pub breslow_day_unreliable: bool,
}

/// [`Cmh`] of `strata` (`[[a, b], [c, d]]` in each layer). `None` when a count is negative or not finite, when
/// there are fewer than two layers (Origin shows only the plain odds ratio then) or when no layer of at least two
/// cases has a variance (no information about the association; Origin then shows `--` with p 0). A layer of one case
/// is left out of the sums; Origin shows zeros everywhere in that situation (a known difference).
pub fn cmh(strata: &[[[f64; 2]; 2]], alpha: f64) -> Option<Cmh> {
    if strata.len() < 2 || strata.iter().flatten().flatten().any(|c| !c.is_finite() || *c < 0.0) {
        return None;
    }
    let (mut sum_a, mut sum_e, mut sum_v) = (0.0, 0.0, 0.0);
    let (mut r, mut s, mut pr, mut ps_qr, mut qs) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for t in strata {
        let ([a, b], [c, d]) = (t[0], t[1]);
        let n = a + b + c + d;
        if n < 2.0 {
            continue;
        }
        let (n1, n2, m1, m2) = (a + b, c + d, a + c, b + d);
        sum_a += a;
        sum_e += n1 * m1 / n;
        sum_v += n1 * n2 * m1 * m2 / (n * n * (n - 1.0));
        let (rk, sk, p, q) = (a * d / n, b * c / n, (a + d) / n, (b + c) / n);
        r += rk;
        s += sk;
        pr += p * rk;
        ps_qr += p * sk + q * rk;
        qs += q * sk;
    }
    if sum_v <= 0.0 {
        return None;
    }
    let diff = (sum_a - sum_e).abs();
    let x_c = (diff - 0.5).powi(2) / sum_v;
    let x_u = diff * diff / sum_v;
    let odds_ratio = if s > 0.0 { r / s } else { f64::NAN };
    let usable = odds_ratio > 0.0 && odds_ratio.is_finite();
    let se = if usable { (pr / (2.0 * r * r) + ps_qr / (2.0 * r * s) + qs / (2.0 * s * s)).sqrt() } else { f64::NAN };
    let half = z_two_sided(alpha) * se;
    let odds_ratio_limits =
        if usable { (odds_ratio * (-half).exp(), odds_ratio * half.exp()) } else { (f64::NAN, f64::NAN) };
    let df = (strata.len() - 1) as f64;
    let (bd, tarone, unreliable) = breslow_day(strata, odds_ratio);
    // Origin shows `--` for a statistic that is not finite, with p 0 for plus infinity and 1 for minus infinity.
    let homogeneity = |x: f64| ChiSquareTest {
        statistic: if x.is_finite() { x } else { f64::NAN },
        df,
        p: if x.is_nan() {
            f64::NAN
        } else if x == f64::INFINITY {
            0.0
        } else {
            chi_square_sf(x, df)
        },
    };
    Some(Cmh {
        corrected: ChiSquareTest { statistic: x_c, df: 1.0, p: chi_square_sf(x_c, 1.0) },
        uncorrected: ChiSquareTest { statistic: x_u, df: 1.0, p: chi_square_sf(x_u, 1.0) },
        odds_ratio,
        odds_ratio_limits,
        log_odds_ratio_se: se,
        breslow_day: homogeneity(bd),
        tarone: homogeneity(tarone),
        breslow_day_unreliable: unreliable,
    })
}

impl Cmh {
    /// `ln` of the common odds ratio; NaN where that is 0 or undefined, as Origin shows `--`.
    pub fn log_odds_ratio(&self) -> f64 {
        if self.odds_ratio > 0.0 { self.odds_ratio.ln() } else { f64::NAN }
    }
}

/// Breslow-Day statistic `X = sum (a - A)^2 / Var(A)` with `A` the count of the first cell that gives the layer
/// the common odds ratio `psi` (a root of `A (n2 - m1 + A) = psi (n1 - A)(m1 - A)`) and
/// `Var(A) = 1 / (1/A + 1/(n1 - A) + 1/(m1 - A) + 1/(n2 - (m1 - A)))`, Tarone's corrected statistic
/// `X - (sum (a - A))^2 / sum Var(A)`, and whether rounding decides them.
///
/// The arithmetic is measured (statistics.md 15.2) and deliberately unguarded: `A` is `(-B + sqrt(B^2 - 4qC)) / (2q)`
/// with `q = 1 - psi`, not checked against its bounds, and the divisions are IEEE ones. An empty margin or a `psi`
/// of 1 within rounding then gives infinities, NaN, a negative statistic or a statistic made of rounding error, as
/// Origin's report has them. A layer of fewer than two cases is left out, as in the CMH sums.
fn breslow_day(strata: &[[[f64; 2]; 2]], psi: f64) -> (f64, f64, bool) {
    let (mut x, mut dev, mut vars) = (0.0, 0.0, 0.0);
    let mut unreliable = (psi - 1.0).abs() < 1e-7;
    for t in strata {
        let ([a, b], [c, d]) = (t[0], t[1]);
        let n = a + b + c + d;
        if n < 2.0 {
            continue;
        }
        let (n1, n2, m1) = (a + b, c + d, a + c);
        let qa = 1.0 - psi;
        let qb = n2 - m1 + psi * (n1 + m1);
        let qc = -psi * (n1 * m1);
        let e = (-qb + (qb * qb - 4.0 * qa * qc).sqrt()) / (2.0 * qa);
        let fitted = [e, n1 - e, m1 - e, n2 - (m1 - e)];
        unreliable |= fitted.iter().any(|f| f.abs() <= 1e-9 * n);
        let var = 1.0 / (1.0 / fitted[0] + 1.0 / fitted[1] + 1.0 / fitted[2] + 1.0 / fitted[3]);
        x += (a - e) * (a - e) / var;
        dev += a - e;
        vars += var;
    }
    (x, x - dev * dev / vars, unreliable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cmh_matches_r_mantelhaen_test_on_the_penicillin_rabbits() {
        // R's `mantelhaen.test(Rabbits)` (datasets help page): Mantel-Haenszel X-squared 3.9286, p 0.04747,
        // common odds ratio 7, 95 % limits 1.026713 and 47.725133; without the correction 5.6571 (numpy, the
        // same formulas). Two layers have an empty margin, so Origin (and this) leave Breslow-Day empty with df 4.
        let rabbits = [
            [[0.0, 6.0], [0.0, 5.0]],
            [[3.0, 3.0], [0.0, 6.0]],
            [[6.0, 0.0], [2.0, 4.0]],
            [[5.0, 1.0], [6.0, 0.0]],
            [[2.0, 0.0], [5.0, 0.0]],
        ];
        let c = cmh(&rabbits, 0.05).unwrap();
        assert!((c.corrected.statistic - 3.928571428571429).abs() < 1e-12);
        assert!((c.corrected.p - 0.047472255142918154).abs() < 1e-12);
        assert!((c.uncorrected.statistic - 5.6571428571428575).abs() < 1e-12);
        assert!((c.odds_ratio - 7.0).abs() < 1e-12);
        assert!((c.odds_ratio_limits.0 - 1.026713).abs() < 1e-6 && (c.odds_ratio_limits.1 - 47.725133).abs() < 1e-6);
        assert!(c.breslow_day.statistic.is_nan() && c.breslow_day.p.is_nan() && c.breslow_day.df == 4.0);
        assert!(c.tarone.statistic.is_nan() && c.tarone.df == 4.0);
        // Origin's report for three full layers (12,5,7,9), (4,11,9,6), (8,3,2,10): 1.0818681253803502 (p 0.298280019179),
        // Breslow-Day 11.723676008521945 and Tarone 11.699255455886071 (df 2), odds ratio 1.633891153747.
        let full = [[[12.0, 5.0], [7.0, 9.0]], [[4.0, 11.0], [9.0, 6.0]], [[8.0, 3.0], [2.0, 10.0]]];
        let c = cmh(&full, 0.05).unwrap();
        assert!((c.corrected.statistic - 1.0818681253803502).abs() < 1e-12);
        assert!((c.breslow_day.statistic - 11.723676008521945).abs() < 1e-10 && c.breslow_day.df == 2.0);
        assert!((c.tarone.statistic - 11.699255455886071).abs() < 1e-10);
        assert!((c.log_odds_ratio_se - 0.41257173005).abs() < 1e-9);
        // Negative counts or no layer with a variance: nothing to report.
        assert!(cmh(&[[[1.0, -1.0], [2.0, 3.0]]], 0.05).is_none());
        assert!(cmh(&[[[0.0, 6.0], [0.0, 5.0]], [[0.0, 3.0], [0.0, 2.0]]], 0.05).is_none());
        // One layer: Origin shows the plain odds ratio only.
        assert!(cmh(&[[[12.0, 5.0], [7.0, 9.0]]], 0.05).is_none());
    }

    #[test]
    fn two_by_two_textbook_numbers() {
        // The tea-tasting table: 3 of 4 right each way.
        let t = Crosstab::new(vec![vec![3, 1], vec![1, 3]]).unwrap();
        let f = t.fisher().unwrap();
        // The mirror table (16/70, as probable as this one) is counted; Origin leaves it out here (18/70).
        assert!((f.p_two_sided - 34.0 / 70.0).abs() < 1e-12);
        assert!((f.p_greater - 17.0 / 70.0).abs() < 1e-12);
        assert!((f.odds_ratio - 9.0).abs() < 1e-12);
        let p = t.pearson();
        assert!((p.statistic - 2.0).abs() < 1e-12 && p.df == 1.0);
        assert_eq!(t.cells_expected_below_5(), 4);
        assert!((t.row_percent(0, 0) - 75.0).abs() < 1e-12);
        assert!((t.total_percent(1, 1) - 37.5).abs() < 1e-12);
    }

    #[test]
    fn empty_cells_and_margins() {
        let t = Crosstab::new(vec![vec![5, 0], vec![0, 5]]).unwrap();
        // G = 2 * 10 ln 2.
        assert!((t.likelihood_ratio().statistic - 20.0 * std::f64::consts::LN_2).abs() < 1e-12);
        assert!(t.fisher().unwrap().odds_ratio.is_infinite());
        assert_eq!(Crosstab::new(vec![]), Err(CrosstabError::TooSmall));
        // A table with one level is accepted (Origin): chi-square 0, df 0, p 1.
        let one = Crosstab::new(vec![vec![1, 2]]).unwrap();
        assert_eq!((one.pearson().statistic, one.pearson().df, one.pearson().p), (0.0, 0.0, 1.0));
        assert!(one.adj_residual(0, 0).is_nan() && one.std_residual(0, 0) == 0.0);
        assert_eq!(Crosstab::new(vec![vec![1, 2], vec![3]]), Err(CrosstabError::Ragged));
        assert_eq!(Crosstab::new(vec![vec![1, 0], vec![3, 0]]), Err(CrosstabError::EmptyMargin));
        assert!(Crosstab::new(vec![vec![1, 2, 3], vec![3, 2, 1]]).unwrap().fisher().is_none());
    }
}
