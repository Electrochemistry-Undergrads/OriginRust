//! Gage studies (T795, Statistics > Statistical Process Control > Gage Study): the gage R&R by ANOVA (crossed, with the
//! part-by-operator interaction left out when its p is at or above the level; nested), the crossed gage R&R by Xbar and
//! R, the Type 1 gage study and the gage linearity and bias. The formulas are those of OriginLab's published "Algorithm for Gage Study" (app/algorithm-gg); the
//! tutorial pages print the numbers that the tests reproduce. `docs/spec/statistics.md` section 60 says what is computed.
//!
//! Layouts: a crossed study is balanced (every part measured by every operator the same number t >= 2 of times); a nested
//! study has every operator measure the same number r >= 2 of its own parts, each t >= 2 times. Anything else is refused
//! with the reason. Measurements that are missing are left out by the caller, before the layout is read.

pub mod range;

use statrs::distribution::{ContinuousCDF, FisherSnedecor, StudentsT};

pub use range::{d2_star, integrated_range_moments, range_df, range_moments};

/// The default level of the interaction test (Origin: 0.05).
pub const DEFAULT_ALPHA: f64 = 0.05;

/// The options shared by the R&R studies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GageOptions {
    /// The number of standard deviations of the study variation (Origin: 6).
    pub study_k: f64,
    /// The tolerance (USL - LSL); `None` leaves the %Tolerance column out.
    pub tolerance: Option<f64>,
    /// The historical standard deviation of the process; used when it is larger than the gage's (see `summarize`).
    pub historical_sd: Option<f64>,
    /// The level of the interaction test: an interaction with p at or above it is left out (Origin: 0.05).
    pub alpha: f64,
}

impl Default for GageOptions {
    fn default() -> Self {
        GageOptions { study_k: 6.0, tolerance: None, historical_sd: None, alpha: DEFAULT_ALPHA }
    }
}

/// Why a gage study could not be computed. The messages say what to change.
#[derive(Debug, Clone, PartialEq)]
pub enum GageError {
    /// An option is out of range (named in the message).
    BadOption(String),
    /// A measurement is missing or infinite (the caller leaves those out).
    Missing,
    /// Every measurement is equal: there is no variation to analyse.
    Flat,
    /// The data have fewer rows than the analysis needs.
    TooFewPoints { need: usize, have: usize },
    /// A crossed study needs two parts or more.
    TooFewParts,
    /// A crossed study needs two operators or more.
    TooFewOperators,
    /// Repeatability is the error term: each part and operator needs two measurements or more.
    NoRepeats,
    /// A part is not measured by an operator (crossed designs need every combination).
    EmptyCell { part: usize, operator: usize },
    /// The cells have different numbers of measurements.
    Unbalanced { least: usize, most: usize },
    /// A nested part belongs to two operators (label the parts within each operator).
    PartInTwoOperators(usize),
    /// A part has two reference values.
    ReferenceNotConstant(usize),
    /// Every reference value is equal, so the bias cannot be regressed on them.
    ReferenceNotSpread,
    /// The sample range method needs the same number of measurements for every part: two parts (their numbers) that differ,
    /// each with its number of measurements.
    RangeNeedsEqualCounts { part: usize, count: usize, other: usize, other_count: usize },
    /// A part has one measurement, so the repeatability of its reference value is not known.
    NoRepeatability(f64),
}

impl std::fmt::Display for GageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GageError::BadOption(m) => write!(f, "{m}"),
            GageError::Missing => write!(f, "a measurement is missing or infinite; leave those rows out"),
            GageError::Flat => write!(f, "all measurements are equal, so there is no variation to analyse"),
            GageError::TooFewPoints { need, have } => {
                write!(f, "the study needs at least {need} measurements, there are {have}")
            }
            GageError::TooFewParts => write!(f, "a crossed gage study needs at least two parts"),
            GageError::TooFewOperators => write!(f, "a crossed gage study needs at least two operators"),
            GageError::NoRepeats => write!(
                f,
                "each part needs at least two measurements by each operator: the repeatability is the error term, \
                 and with one trial it cannot be separated"
            ),
            GageError::EmptyCell { part, operator } => write!(
                f,
                "part {} has no measurement by operator {}; a crossed study needs every part measured by every operator",
                part + 1,
                operator + 1
            ),
            GageError::Unbalanced { least, most } => write!(
                f,
                "the design is not balanced: the cells have from {least} to {most} measurements, and a study needs the \
                 same number in every cell (remove the extra rows or fill the missing ones)"
            ),
            GageError::PartInTwoOperators(p) => write!(
                f,
                "part {} is measured by more than one operator; in a nested study each operator has parts of its own, \
                 so label the parts within each operator",
                p + 1
            ),
            GageError::ReferenceNotConstant(p) => write!(f, "part {} has more than one reference value", p + 1),
            GageError::ReferenceNotSpread => write!(
                f,
                "all reference values are equal, so the bias cannot be regressed on them; use parts of different sizes"
            ),
            GageError::RangeNeedsEqualCounts { part, count, other, other_count } => {
                write!(f, "{}", range_counts_text(&(part + 1), *count, &(other + 1), *other_count))
            }
            GageError::NoRepeatability(r) => write!(
                f,
                "the parts at reference {r} have one measurement each, so their repeatability is not known; measure \
                 each part at least twice"
            ),
        }
    }
}

impl std::error::Error for GageError {}

/// The refusal of the sample range method for parts with unequal numbers of measurements, with the two parts by the names
/// given.
pub fn range_counts_text(
    part: &dyn std::fmt::Display,
    count: usize,
    other: &dyn std::fmt::Display,
    other_count: usize,
) -> String {
    format!(
        "the sample range method needs the same number of measurements for every part, but part {part} has {count} and \
         part {other} has {other_count}; use the sample SD method"
    )
}

/// One row of an ANOVA table. `f` and `p` are NaN where the row has no test.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnovaRow {
    pub df: f64,
    pub ss: f64,
    pub ms: f64,
    pub f: f64,
    pub p: f64,
}

/// A two-way ANOVA table of a crossed study: with the interaction (`interaction` is set) or without it.
#[derive(Debug, Clone, PartialEq)]
pub struct Anova {
    pub interaction: Option<AnovaRow>,
    pub part: AnovaRow,
    pub operator: AnovaRow,
    pub repeatability: AnovaRow,
    pub total: AnovaRow,
}

/// The variance components before the table is made. Negative values are set to 0 by `summarize`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Components {
    pub repeatability: f64,
    /// Operator (reproducibility without the interaction).
    pub operator: f64,
    /// Part*Operator (only with the interaction).
    pub part_operator: Option<f64>,
    pub part: f64,
}

/// A row of the Gage R&R table. `contribution`, `study_var` and `study_pct` are in percent (the first) or in the units of the
/// data; `pct_tolerance` and `pct_process` are None when their option is not given or the total is 0.
#[derive(Debug, Clone, PartialEq)]
pub struct GageRow {
    pub name: &'static str,
    pub varcomp: f64,
    pub contribution: Option<f64>,
    pub stddev: f64,
    pub study_var: f64,
    pub study_pct: Option<f64>,
    pub pct_tolerance: Option<f64>,
    pub pct_process: Option<f64>,
}

/// The Gage R&R table and the number of distinct categories (`None` when the gage has no variation).
#[derive(Debug, Clone, PartialEq)]
pub struct GageTable {
    pub rows: Vec<GageRow>,
    pub distinct_categories: Option<u32>,
    /// What was set to 0 (negative components), what the historical SD changed, and other remarks.
    pub notes: Vec<String>,
}

/// Which method the crossed study used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossedMethod {
    Anova,
    XbarR,
}

/// A crossed gage R&R study: the layout, the tables (ANOVA only), the decision on the interaction and the table.
#[derive(Debug, Clone, PartialEq)]
pub struct Crossed {
    pub method: CrossedMethod,
    pub parts: usize,
    pub operators: usize,
    pub trials: usize,
    /// ANOVA with all terms, and the table used for the gage (without the interaction when it was left out).
    pub all_terms: Option<Anova>,
    pub for_gage: Option<Anova>,
    pub interaction_kept: bool,
    pub table: GageTable,
}

/// The sums of squares of a balanced crossed study (the data's own, or the printed ones of a published table).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossedSums {
    pub parts: usize,
    pub operators: usize,
    pub trials: usize,
    pub ss_part: f64,
    pub ss_operator: f64,
    pub ss_part_operator: f64,
    pub ss_repeatability: f64,
    pub ss_total: f64,
}

/// A nested gage R&R study.
#[derive(Debug, Clone, PartialEq)]
pub struct Nested {
    pub operators: usize,
    pub parts_per_operator: usize,
    pub trials: usize,
    pub anova: Anova,
    pub table: GageTable,
}

// ---------------------------------------------------------------------------------------------------------------------
// Layouts and sums of squares
// ---------------------------------------------------------------------------------------------------------------------

/// The measurements of a balanced crossed study: `cells[part][operator]` lists the measurements of that cell.
struct Cells {
    cells: Vec<Vec<Vec<f64>>>,
    parts: usize,
    operators: usize,
    trials: usize,
}

fn check_options(o: &GageOptions) -> Result<(), GageError> {
    if !(o.study_k.is_finite() && o.study_k > 0.0) {
        return Err(GageError::BadOption("the study variation multiplier must be a positive number".into()));
    }
    if let Some(t) = o.tolerance
        && !(t.is_finite() && t > 0.0)
    {
        return Err(GageError::BadOption("the tolerance must be a positive number".into()));
    }
    if let Some(h) = o.historical_sd
        && !(h.is_finite() && h > 0.0)
    {
        return Err(GageError::BadOption("the historical standard deviation must be a positive number".into()));
    }
    if !(o.alpha.is_finite() && o.alpha > 0.0 && o.alpha < 1.0) {
        return Err(GageError::BadOption("the level must lie between 0 and 1".into()));
    }
    Ok(())
}

fn check_values(y: &[f64]) -> Result<(), GageError> {
    if y.iter().any(|v| !v.is_finite()) {
        return Err(GageError::Missing);
    }
    if crate::util::flat(y) {
        return Err(GageError::Flat);
    }
    Ok(())
}

fn crossed_cells(part: &[usize], op: &[usize], y: &[f64]) -> Result<Cells, GageError> {
    if part.len() != op.len() || part.len() != y.len() {
        return Err(GageError::BadOption("the part, operator and measurement columns differ in length".into()));
    }
    if y.len() < 8 {
        return Err(GageError::TooFewPoints { need: 8, have: y.len() });
    }
    check_values(y)?;
    let parts = part.iter().max().map_or(0, |m| m + 1);
    let operators = op.iter().max().map_or(0, |m| m + 1);
    let mut cells = vec![vec![Vec::new(); operators]; parts];
    for ((p, o), v) in part.iter().zip(op).zip(y) {
        cells[*p][*o].push(*v);
    }
    if parts < 2 {
        return Err(GageError::TooFewParts);
    }
    if operators < 2 {
        return Err(GageError::TooFewOperators);
    }
    let (mut least, mut most) = (usize::MAX, 0usize);
    for (i, row) in cells.iter().enumerate() {
        for (j, c) in row.iter().enumerate() {
            if c.is_empty() {
                return Err(GageError::EmptyCell { part: i, operator: j });
            }
            least = least.min(c.len());
            most = most.max(c.len());
        }
    }
    if least != most {
        return Err(GageError::Unbalanced { least, most });
    }
    if least < 2 {
        return Err(GageError::NoRepeats);
    }
    Ok(Cells { cells, parts, operators, trials: least })
}

/// The sums of squares of a balanced crossed study from the measurements (centred first, so that a large offset costs no
/// digits). Rows must not contain missing values; the layout is checked.
pub fn crossed_sums(part: &[usize], op: &[usize], y: &[f64]) -> Result<CrossedSums, GageError> {
    let c = crossed_cells(part, op, y)?;
    let (r, s, t) = (c.parts, c.operators, c.trials);
    let shift = y.iter().sum::<f64>() / y.len() as f64;
    let z = |v: &f64| v - shift;
    let total_n = (r * s * t) as f64;
    let mut cell_mean = vec![vec![0.0; s]; r];
    let (mut part_mean, mut op_mean) = (vec![0.0; r], vec![0.0; s]);
    let mut grand = 0.0;
    for i in 0..r {
        for j in 0..s {
            let sum: f64 = c.cells[i][j].iter().map(z).sum();
            cell_mean[i][j] = sum / t as f64;
            part_mean[i] += sum;
            op_mean[j] += sum;
            grand += sum;
        }
    }
    grand /= total_n;
    for m in part_mean.iter_mut() {
        *m /= (s * t) as f64;
    }
    for m in op_mean.iter_mut() {
        *m /= (r * t) as f64;
    }
    let ss_rep: f64 = (0..r)
        .flat_map(|i| (0..s).map(move |j| (i, j)))
        .map(|(i, j)| c.cells[i][j].iter().map(|v| (z(v) - cell_mean[i][j]).powi(2)).sum::<f64>())
        .sum();
    let ss_part = (s * t) as f64 * part_mean.iter().map(|m| (m - grand).powi(2)).sum::<f64>();
    let ss_op = (r * t) as f64 * op_mean.iter().map(|m| (m - grand).powi(2)).sum::<f64>();
    let mut ss_pair = 0.0;
    for i in 0..r {
        for j in 0..s {
            ss_pair += (cell_mean[i][j] - part_mean[i] - op_mean[j] + grand).powi(2);
        }
    }
    ss_pair *= t as f64;
    Ok(CrossedSums {
        parts: r,
        operators: s,
        trials: t,
        ss_part,
        ss_operator: ss_op,
        ss_part_operator: ss_pair,
        ss_repeatability: ss_rep,
        ss_total: ss_part + ss_op + ss_pair + ss_rep,
    })
}

/// F = ms_num / (ss_den / df_den) with the two degrees of freedom and its upper tail; NaN when the denominator is 0 up to
/// rounding (`scale` is the size of the data's sum of squares).
fn f_test(ms_num: f64, ss_den: f64, df_num: f64, df_den: f64, scale: f64) -> (f64, f64) {
    if df_den <= 0.0 || df_num <= 0.0 || ss_den.is_nan() || ss_den <= 1e-12 * scale {
        return (f64::NAN, f64::NAN);
    }
    let f = ms_num / (ss_den / df_den);
    let p = FisherSnedecor::new(df_num, df_den).map(|d| d.sf(f)).unwrap_or(f64::NAN);
    (f, p)
}

fn row(ss: f64, df: f64) -> AnovaRow {
    AnovaRow { df, ss, ms: ss / df, f: f64::NAN, p: f64::NAN }
}

/// The crossed ANOVA of sums of squares: both tables, the interaction decision and the components.
fn crossed_from_sums(sums: &CrossedSums, o: &GageOptions) -> Result<(Anova, Anova, bool, Components), GageError> {
    let (r, s, t) = (sums.parts as f64, sums.operators as f64, sums.trials as f64);
    let scale = sums.ss_total.abs().max(f64::MIN_POSITIVE);
    let ss = |v: f64| if v < 1e-12 * scale { 0.0 } else { v };
    let (ss_part, ss_op, ss_pair, ss_rep) =
        (ss(sums.ss_part), ss(sums.ss_operator), ss(sums.ss_part_operator), ss(sums.ss_repeatability));
    let (df_part, df_op, df_pair, df_rep) = (r - 1.0, s - 1.0, (r - 1.0) * (s - 1.0), r * s * (t - 1.0));
    let mut full = Anova {
        interaction: Some(row(ss_pair, df_pair)),
        part: row(ss_part, df_part),
        operator: row(ss_op, df_op),
        repeatability: row(ss_rep, df_rep),
        total: AnovaRow { df: r * s * t - 1.0, ss: sums.ss_total, ms: f64::NAN, f: f64::NAN, p: f64::NAN },
    };
    let ms_pair = full.interaction.map_or(f64::NAN, |x| x.ms);
    let (f_pair, p_pair) = f_test(ms_pair, ss_rep, df_pair, df_rep, scale);
    if let Some(x) = full.interaction.as_mut() {
        x.f = f_pair;
        x.p = p_pair;
    }
    let (f_part, p_part) = f_test(full.part.ms, ss_pair, df_part, df_pair, scale);
    full.part.f = f_part;
    full.part.p = p_part;
    let (f_op, p_op) = f_test(full.operator.ms, ss_pair, df_op, df_pair, scale);
    full.operator.f = f_op;
    full.operator.p = p_op;
    // A p at or above the level leaves the interaction out; a p that cannot be computed (no repeatability) keeps it.
    let keep = p_pair.is_nan() || p_pair < o.alpha;
    let ms_rep_full = full.repeatability.ms;
    let (ms_full_part, ms_full_op) = (full.part.ms, full.operator.ms);
    let (comp, for_gage) = if keep {
        let comp = Components {
            repeatability: ms_rep_full,
            operator: (ms_full_op - ms_pair) / (r * t),
            part_operator: Some((ms_pair - ms_rep_full) / t),
            part: (ms_full_part - ms_pair) / (s * t),
        };
        (comp, full.clone())
    } else {
        let df = df_rep + df_pair;
        let ss_r = ss_rep + ss_pair;
        let ms_r = ss_r / df;
        let mut reduced = Anova {
            interaction: None,
            part: row(ss_part, df_part),
            operator: row(ss_op, df_op),
            repeatability: row(ss_r, df),
            total: full.total,
        };
        let (f1, p1) = f_test(reduced.part.ms, ss_r, df_part, df, scale);
        reduced.part.f = f1;
        reduced.part.p = p1;
        let (f2, p2) = f_test(reduced.operator.ms, ss_r, df_op, df, scale);
        reduced.operator.f = f2;
        reduced.operator.p = p2;
        let comp = Components {
            repeatability: ms_r,
            operator: (ms_full_op - ms_r) / (r * t),
            part_operator: None,
            part: (ms_full_part - ms_r) / (s * t),
        };
        (comp, reduced)
    };
    Ok((full, for_gage, keep, comp))
}

/// The crossed ANOVA of sums of squares: both tables and the Gage R&R table.
pub fn crossed_anova_from_sums(sums: &CrossedSums, o: &GageOptions) -> Result<Crossed, GageError> {
    check_options(o)?;
    if sums.parts < 2 || sums.operators < 2 || sums.trials < 2 {
        return Err(GageError::BadOption("the crossed design needs two parts, two operators and two trials".into()));
    }
    let (all, for_gage, keep, comp) = crossed_from_sums(sums, o)?;
    let mut notes = Vec::new();
    let p_interaction = all.interaction.map_or(f64::NAN, |x| x.p);
    notes.push(if keep && p_interaction.is_nan() {
        "Part*Operator interaction kept: its p cannot be computed (no repeatability), so it stays in the model."
            .to_string()
    } else if keep {
        format!("Part*Operator interaction kept: p = {} is below the level {}.", num(p_interaction), num(o.alpha))
    } else {
        format!(
            "Part*Operator interaction left out: p = {} is at or above the level {}; the reduced model is used.",
            num(all.interaction.map_or(f64::NAN, |x| x.p)),
            num(o.alpha)
        )
    });
    let table = summarize(&comp, o, true, "Part", &mut notes);
    Ok(Crossed {
        method: CrossedMethod::Anova,
        parts: sums.parts,
        operators: sums.operators,
        trials: sums.trials,
        all_terms: Some(all),
        for_gage: Some(for_gage),
        interaction_kept: keep,
        table,
    })
}

/// The crossed gage R&R of measurements by ANOVA.
pub fn crossed_anova(part: &[usize], op: &[usize], y: &[f64], o: &GageOptions) -> Result<Crossed, GageError> {
    check_options(o)?;
    let sums = crossed_sums(part, op, y)?;
    crossed_anova_from_sums(&sums, o)
}

/// The crossed gage R&R by Xbar and R (the ranges of each cell and the averages of the operators and of the parts), with
/// Hartley's d2* for each of them.
pub fn crossed_xbar_r(part: &[usize], op: &[usize], y: &[f64], o: &GageOptions) -> Result<Crossed, GageError> {
    check_options(o)?;
    let c = crossed_cells(part, op, y)?;
    let (r, s, t) = (c.parts, c.operators, c.trials);
    let shift = y.iter().sum::<f64>() / y.len() as f64;
    let mut notes = Vec::new();
    // Repeatability: the average range of the cells over the d2*(t, rs).
    let mut range_sum = 0.0;
    let (mut op_sum, mut part_sum) = (vec![0.0; s], vec![0.0; r]);
    for i in 0..r {
        for j in 0..s {
            let vals: Vec<f64> = c.cells[i][j].iter().map(|v| v - shift).collect();
            let (lo, hi) = vals.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
            range_sum += hi - lo;
            let sum: f64 = vals.iter().sum();
            op_sum[j] += sum;
            part_sum[i] += sum;
        }
    }
    let d2_rep = d2_star(t, r * s).ok_or(GageError::NoRepeats)?;
    let sd_rep = range_sum / (r * s) as f64 / d2_rep;
    // Reproducibility: the spread of the operator averages over d2*(s, 1); the part of the repeatability it contains is removed.
    let op_avg: Vec<f64> = op_sum.iter().map(|v| v / (r * t) as f64).collect();
    let (lo, hi) = op_avg.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
    let d2_op = d2_star(s, 1).ok_or(GageError::TooFewOperators)?;
    let repro_sq_raw = ((hi - lo) / d2_op).powi(2) - sd_rep * sd_rep / (r * t) as f64;
    if repro_sq_raw < 0.0 {
        notes.push("The reproducibility was negative and is set to 0.".to_string());
    }
    let repro_sq = repro_sq_raw.max(0.0);
    // Part-to-part: the range of the part averages over d2*(r, 1).
    let part_avg: Vec<f64> = part_sum.iter().map(|v| v / (s * t) as f64).collect();
    let (plo, phi) = part_avg.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
    let d2_part = d2_star(r, 1).ok_or(GageError::TooFewParts)?;
    let sd_part = (phi - plo) / d2_part;
    notes.push(format!(
        "Xbar and R: d2* = {} for the repeatability ({} trials, {} cells), {} for the reproducibility ({} operators), {} for the part-to-part ({} parts).",
        num(d2_rep),
        t,
        r * s,
        num(d2_op),
        s,
        num(d2_star(r, 1).unwrap_or(f64::NAN)),
        r
    ));
    let comp =
        Components { repeatability: sd_rep * sd_rep, operator: repro_sq, part_operator: None, part: sd_part * sd_part };
    let table = summarize(&comp, o, true, "Part", &mut notes);
    Ok(Crossed {
        method: CrossedMethod::XbarR,
        parts: r,
        operators: s,
        trials: t,
        all_terms: None,
        for_gage: None,
        interaction_kept: false,
        table,
    })
}

/// The nested gage R&R: each operator measures its own parts, `r` of them, each `t` times. `part` holds a part number
/// for each row, unique over the whole study; `op` the operator of each row.
pub fn nested_anova(part: &[usize], op: &[usize], y: &[f64], o: &GageOptions) -> Result<Nested, GageError> {
    check_options(o)?;
    if part.len() != op.len() || part.len() != y.len() {
        return Err(GageError::BadOption("the part, operator and measurement columns differ in length".into()));
    }
    if y.len() < 8 {
        return Err(GageError::TooFewPoints { need: 8, have: y.len() });
    }
    check_values(y)?;
    let nparts = part.iter().max().map_or(0, |m| m + 1);
    let s = op.iter().max().map_or(0, |m| m + 1);
    if s < 2 {
        return Err(GageError::TooFewOperators);
    }
    let mut part_op: Vec<Option<usize>> = vec![None; nparts];
    let mut vals: Vec<Vec<f64>> = vec![Vec::new(); nparts];
    for ((p, j), v) in part.iter().zip(op).zip(y) {
        match part_op[*p] {
            Some(o2) if o2 != *j => return Err(GageError::PartInTwoOperators(*p)),
            _ => part_op[*p] = Some(*j),
        }
        vals[*p].push(*v);
    }
    let mut per_op = vec![0usize; s];
    for j in part_op.iter().flatten() {
        per_op[*j] += 1;
    }
    let (least, most) = (per_op.iter().copied().min().unwrap_or(0), per_op.iter().copied().max().unwrap_or(0));
    if least != most {
        return Err(GageError::Unbalanced { least, most });
    }
    let r = least;
    if r < 2 {
        return Err(GageError::TooFewParts);
    }
    let (tl, tm) = (vals.iter().map(Vec::len).min().unwrap_or(0), vals.iter().map(Vec::len).max().unwrap_or(0));
    if tl != tm {
        return Err(GageError::Unbalanced { least: tl, most: tm });
    }
    let t = tl;
    if t < 2 {
        return Err(GageError::NoRepeats);
    }
    let shift = y.iter().sum::<f64>() / y.len() as f64;
    let total_n = (r * s * t) as f64;
    let mut part_mean = vec![0.0; nparts];
    let mut op_sum = vec![0.0; s];
    let mut grand = 0.0;
    for (p, v) in vals.iter().enumerate() {
        let sum: f64 = v.iter().map(|x| x - shift).sum();
        part_mean[p] = sum / t as f64;
        if let Some(j) = part_op[p] {
            op_sum[j] += sum;
        }
        grand += sum;
    }
    grand /= total_n;
    let op_mean: Vec<f64> = op_sum.iter().map(|v| v / (r * t) as f64).collect();
    let ss_op = (r * t) as f64 * op_mean.iter().map(|m| (m - grand).powi(2)).sum::<f64>();
    let mut ss_part_op = 0.0;
    let mut ss_rep = 0.0;
    for (p, v) in vals.iter().enumerate() {
        let j = part_op[p].unwrap_or(0);
        ss_part_op += (part_mean[p] - op_mean[j]).powi(2);
        ss_rep += v.iter().map(|x| (x - shift - part_mean[p]).powi(2)).sum::<f64>();
    }
    ss_part_op *= t as f64;
    let scale = (ss_op + ss_part_op + ss_rep).abs().max(f64::MIN_POSITIVE);
    let ss = |v: f64| if v < 1e-12 * scale { 0.0 } else { v };
    let (ss_op, ss_part_op, ss_rep) = (ss(ss_op), ss(ss_part_op), ss(ss_rep));
    let (df_op, df_po, df_rep) = ((s - 1) as f64, (r - 1) as f64 * s as f64, (nparts * (t - 1)) as f64);
    let total_ss = ss_op + ss_part_op + ss_rep;
    let (f_op, p_op) = f_test(ss_op / df_op, ss_part_op, df_op, df_po, scale);
    let (f_po, p_po) = f_test(ss_part_op / df_po, ss_rep, df_po, df_rep, scale);
    let anova = Anova {
        interaction: None,
        part: AnovaRow { df: df_po, ss: ss_part_op, ms: ss_part_op / df_po, f: f_po, p: p_po },
        operator: AnovaRow { df: df_op, ss: ss_op, ms: ss_op / df_op, f: f_op, p: p_op },
        repeatability: row(ss_rep, df_rep),
        total: AnovaRow { df: total_n - 1.0, ss: total_ss, ms: f64::NAN, f: f64::NAN, p: f64::NAN },
    };
    let (rr, tt) = (r as f64, t as f64);
    let comp = Components {
        repeatability: anova.repeatability.ms,
        operator: (anova.operator.ms - anova.part.ms) / (rr * tt),
        part_operator: None,
        part: (anova.part.ms - anova.repeatability.ms) / tt,
    };
    let mut notes = Vec::new();
    let table = summarize(&comp, o, true, "Part(Operator)", &mut notes);
    Ok(Nested { operators: s, parts_per_operator: r, trials: t, anova, table })
}

// ---------------------------------------------------------------------------------------------------------------------
// The Gage R&R table
// ---------------------------------------------------------------------------------------------------------------------

fn pct(num: f64, den: f64) -> Option<f64> {
    (den > 0.0 && num.is_finite()).then_some(100.0 * num / den)
}

/// The Gage R&R table from the components (Origin's algorithm): negative components are 0; the reproducibility is the
/// operator with the part-by-operator term; the total gage is the repeatability and the reproducibility, and the total
/// variation adds the part-to-part. A historical standard deviation larger than the gage's gives the total and the part
/// standard deviations from it; the variance components stay those of the data.
fn summarize(
    c: &Components,
    o: &GageOptions,
    show_operator: bool,
    last_part: &'static str,
    notes: &mut Vec<String>,
) -> GageTable {
    let clip = |v: f64, what: &str, notes: &mut Vec<String>| {
        if v < 0.0 {
            notes.push(format!("The {what} component was negative and is set to 0."));
            0.0
        } else {
            v
        }
    };
    let rep = clip(c.repeatability, "repeatability", notes);
    let op = clip(c.operator, "operator", notes);
    let po = c.part_operator.map(|v| clip(v, "part*operator", notes));
    let part = clip(c.part, "part-to-part", notes);
    let repro = op + po.unwrap_or(0.0);
    let gage = rep + repro;
    let total = gage + part;
    let sd = |v: f64| v.max(0.0).sqrt();
    let (sd_gage, mut sd_part, mut sd_total) = (sd(gage), sd(part), sd(total));
    if let Some(h) = o.historical_sd {
        if h > sd_gage {
            sd_total = h;
            sd_part = (h * h - sd_gage * sd_gage).max(0.0).sqrt();
            notes.push(format!(
                "The historical standard deviation {} is used for the total variation; the part standard deviation is \
                 sqrt(historical^2 - gage^2).",
                num(h)
            ));
        } else {
            notes.push(format!(
                "The historical standard deviation {} is not larger than the gage standard deviation {}, so it is not used.",
                num(h),
                num(sd_gage)
            ));
        }
    }
    let study_total = o.study_k * sd_total;
    let row = |name: &'static str, vc: f64, s: f64| GageRow {
        name,
        varcomp: vc,
        contribution: pct(vc, total),
        stddev: s,
        study_var: o.study_k * s,
        study_pct: pct(o.study_k * s, study_total),
        pct_tolerance: o.tolerance.and_then(|t| pct(o.study_k * s, t)),
        pct_process: o.historical_sd.and_then(|h| pct(o.study_k * s, 6.0 * h)),
    };
    let mut rows = vec![
        row("Total Gage R&R", gage, sd_gage),
        row("Repeatability", rep, sd(rep)),
        row("Reproducibility", repro, sd(repro)),
    ];
    if show_operator {
        rows.push(row("Operator", op, sd(op)));
        if let Some(po) = po {
            rows.push(row("Part*Operator", po, sd(po)));
        }
    }
    rows.push(row("Part-To-Part", part, sd_part));
    rows.push(row(last_part, part, sd_part));
    rows.push(row("Total Variation", total, sd_total));
    let distinct = (sd_gage > 0.0).then(|| (1.41 * sd_part / sd_gage).floor().max(0.0) as u32);
    GageTable { rows, distinct_categories: distinct, notes: std::mem::take(notes) }
}

/// The Gage R&R table from its ANOVA components of a published study (the printed mean squares and their degrees of
/// freedom), for the check against OriginLab's printed table.
pub fn crossed_components_from_ms(
    (r, s, t): (usize, usize, usize),
    (ms_part, ms_op, ms_pair, ms_rep): (f64, f64, f64, f64),
    o: &GageOptions,
) -> Crossed {
    let (rf, sf, tf) = (r as f64, s as f64, t as f64);
    let (ss_part, ss_operator) = (ms_part * (rf - 1.0), ms_op * (sf - 1.0));
    let (ss_part_operator, ss_repeatability) = (ms_pair * (rf - 1.0) * (sf - 1.0), ms_rep * rf * sf * (tf - 1.0));
    let sums = CrossedSums {
        parts: r,
        operators: s,
        trials: t,
        ss_part,
        ss_operator,
        ss_part_operator,
        ss_repeatability,
        ss_total: ss_part + ss_operator + ss_part_operator + ss_repeatability,
    };
    crossed_anova_from_sums(&sums, o).expect("the printed design is balanced and has repeats")
}

// ---------------------------------------------------------------------------------------------------------------------
// Type 1 gage study
// ---------------------------------------------------------------------------------------------------------------------

/// The options of the Type 1 study.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Type1Options {
    /// K: the percent of the tolerance used for Cg and Cgk (Origin: 20).
    pub k_percent: f64,
    /// The number of standard deviations of the study variation (Origin: 6).
    pub study_k: f64,
    pub tolerance: Option<f64>,
    /// The gage resolution; compared with 5 % of the tolerance.
    pub resolution: Option<f64>,
    /// The level of the bias test (Origin: 0.05; not used for a decision, only shown).
    pub alpha: f64,
}

impl Default for Type1Options {
    fn default() -> Self {
        Type1Options { k_percent: 20.0, study_k: 6.0, tolerance: None, resolution: None, alpha: DEFAULT_ALPHA }
    }
}

/// The verdict of the resolution rule: below, equal to, or above 5 % of the tolerance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    Good,
    Equal,
    Bad,
}

/// The results of a Type 1 gage study.
#[derive(Debug, Clone, PartialEq)]
pub struct Type1 {
    pub n: usize,
    pub mean: f64,
    pub sd: f64,
    pub reference: f64,
    pub bias: f64,
    /// The study variation, study_k * sd.
    pub study_var: f64,
    /// The t statistic of bias = 0 and its two-sided p (df = n - 1).
    pub t: f64,
    pub p: f64,
    pub cg: Option<f64>,
    pub cgk: Option<f64>,
    /// %Var (Repeatability): SV / Tolerance * 100, which equals K / Cg.
    pub pct_var_repeatability: Option<f64>,
    /// %Var (Repeatability and Bias): K * SV / 2 / (K/200 * Tolerance - |bias|), which equals K / Cgk; None when that
    /// denominator is not positive.
    pub pct_var_bias: Option<f64>,
    pub resolution_pct: Option<f64>,
    pub resolution: Option<Resolution>,
    pub notes: Vec<String>,
}

/// The Type 1 study from measurements and their reference.
pub fn type1(values: &[f64], reference: f64, o: &Type1Options) -> Result<Type1, GageError> {
    if !reference.is_finite() {
        return Err(GageError::Missing);
    }
    if values.len() < 3 {
        return Err(GageError::TooFewPoints { need: 3, have: values.len() });
    }
    check_values(values)?;
    let n = values.len();
    let mean = values.iter().sum::<f64>() / n as f64;
    let ss: f64 = values.iter().map(|v| (v - mean).powi(2)).sum();
    let sd = (ss / (n as f64 - 1.0)).sqrt();
    // The mean of the differences keeps the digits that the rounded mean of large values loses.
    let bias = values.iter().map(|v| v - reference).sum::<f64>() / n as f64;
    type1_of(n, mean, bias, sd, reference, o)
}

/// The Type 1 study from the count, mean and standard deviation of the measurements.
pub fn type1_from_stats(n: usize, mean: f64, sd: f64, reference: f64, o: &Type1Options) -> Result<Type1, GageError> {
    type1_of(n, mean, mean - reference, sd, reference, o)
}

fn type1_of(n: usize, mean: f64, bias: f64, sd: f64, reference: f64, o: &Type1Options) -> Result<Type1, GageError> {
    if !(o.k_percent.is_finite() && o.k_percent > 0.0) {
        return Err(GageError::BadOption("K, the percent of the tolerance, must be a positive number".into()));
    }
    if !(o.study_k.is_finite() && o.study_k > 0.0) {
        return Err(GageError::BadOption("the study variation multiplier must be a positive number".into()));
    }
    if let Some(t) = o.tolerance
        && !(t.is_finite() && t > 0.0)
    {
        return Err(GageError::BadOption("the tolerance must be a positive number".into()));
    }
    if let Some(r) = o.resolution
        && !(r.is_finite() && r >= 0.0)
    {
        return Err(GageError::BadOption("the resolution must be zero or a positive number".into()));
    }
    if !(sd.is_finite() && sd > 0.0) {
        return Err(GageError::Flat);
    }
    // A bias that is only the rounding of the mean and the reference is none.
    let bias = if bias.abs() <= 2.0 * f64::EPSILON * mean.abs().max(reference.abs()) { 0.0 } else { bias };
    let study_var = o.study_k * sd;
    let df = n as f64 - 1.0;
    let t = (n as f64).sqrt() * bias.abs() / sd;
    let p = StudentsT::new(0.0, 1.0, df).map(|d| 2.0 * d.sf(t.abs())).unwrap_or(f64::NAN);
    let mut notes = Vec::new();
    let (mut cg, mut cgk, mut var_rep, mut var_bias) = (None, None, None, None);
    let mut res_pct = None;
    let mut res_verdict = None;
    if let Some(tol) = o.tolerance {
        let k = o.k_percent;
        cg = Some((k / 100.0 * tol) / study_var);
        let denom = k / 200.0 * tol - bias.abs();
        cgk = Some(denom / (study_var / 2.0));
        var_rep = Some(study_var / tol * 100.0);
        var_bias = (denom > 0.0).then_some(k * study_var / 2.0 / denom);
        if var_bias.is_none() {
            notes.push("The bias uses up all of K of the tolerance (Cgk is not positive); %Var (Repeatability and Bias) is not defined.".to_string());
        }
        if let Some(res) = o.resolution {
            let ratio = res / tol * 100.0;
            res_pct = Some(ratio);
            res_verdict = Some(if (ratio - 5.0).abs() <= 1e-9 {
                Resolution::Equal
            } else if ratio < 5.0 {
                Resolution::Good
            } else {
                Resolution::Bad
            });
        }
    }
    Ok(Type1 {
        n,
        mean,
        sd,
        reference,
        bias,
        study_var,
        t,
        p,
        cg,
        cgk,
        pct_var_repeatability: var_rep,
        pct_var_bias: var_bias,
        resolution_pct: res_pct,
        resolution: res_verdict,
        notes,
    })
}

// ---------------------------------------------------------------------------------------------------------------------
// Gage linearity and bias
// ---------------------------------------------------------------------------------------------------------------------

/// How the repeatability standard deviation is estimated for the test of each reference value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatabilityMethod {
    /// From the ranges of the measurements of each part, over d2* (AIAG MSA-4).
    SampleRange,
    /// From the sample standard deviations of the parts, pooled.
    SampleSd,
}

/// The options of the linearity and bias study.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearityOptions {
    /// The process variation (Origin: 6 times the process SD); None leaves the linearity and %Bias columns out.
    pub process_variation: Option<f64>,
    pub method: RepeatabilityMethod,
}

/// The bias of one reference value: the parts with that reference (their count and measurements) and the test of bias = 0.
#[derive(Debug, Clone, PartialEq)]
pub struct BiasRow {
    pub reference: f64,
    pub parts: usize,
    pub count: usize,
    pub bias: f64,
    pub pct_bias: Option<f64>,
    pub t: f64,
    pub p: f64,
}

/// Gage linearity and bias: the regression of the bias on the reference value and the bias per reference value.
#[derive(Debug, Clone, PartialEq)]
pub struct Linearity {
    pub count: usize,
    pub slope: f64,
    pub intercept: f64,
    pub slope_se: f64,
    pub slope_t: f64,
    pub slope_p: f64,
    pub intercept_se: f64,
    pub intercept_t: f64,
    pub intercept_p: f64,
    /// S: the standard deviation of the residuals (sqrt(RSS / (n - 2))).
    pub s: f64,
    pub r_squared: f64,
    pub rows: Vec<BiasRow>,
    pub average: BiasRow,
    /// The repeatability standard deviation of the chosen method.
    pub repeatability_sd: f64,
    pub linearity: Option<f64>,
    pub pct_linearity: Option<f64>,
    pub notes: Vec<String>,
}

/// Linearity = |slope| * PV and %Linearity = Linearity / PV * 100 (= |slope| * 100).
pub fn linearity_terms(slope: f64, pv: f64) -> (f64, f64) {
    let lin = slope.abs() * pv;
    (lin, lin / pv * 100.0)
}

/// The linearity and bias study: `part` a part number for each row, `reference` the reference value of the part of each
/// row, `y` the measurement.
pub fn linearity(part: &[usize], reference: &[f64], y: &[f64], o: &LinearityOptions) -> Result<Linearity, GageError> {
    let n = y.len();
    if part.len() != n || reference.len() != n {
        return Err(GageError::BadOption("the part, reference and measurement columns differ in length".into()));
    }
    if n < 3 {
        return Err(GageError::TooFewPoints { need: 3, have: n });
    }
    if y.iter().chain(reference).any(|v| !v.is_finite()) {
        return Err(GageError::Missing);
    }
    if let Some(pv) = o.process_variation
        && !(pv.is_finite() && pv > 0.0)
    {
        return Err(GageError::BadOption("the process variation must be a positive number".into()));
    }
    let nparts = part.iter().max().map_or(0, |m| m + 1);
    let mut part_ref: Vec<Option<f64>> = vec![None; nparts];
    for (p, r) in part.iter().zip(reference) {
        match part_ref[*p] {
            Some(v) if v != *r => return Err(GageError::ReferenceNotConstant(*p)),
            _ => part_ref[*p] = Some(*r),
        }
    }
    let bias: Vec<f64> = y.iter().zip(reference).map(|(v, r)| v - r).collect();
    if crate::util::flat(reference) {
        return Err(GageError::ReferenceNotSpread);
    }
    // A bias is a small difference of numbers that are rounded at the size of the measurements, so what is only rounding
    // is judged at that size: the spread of the biases, what the regression explains and what it leaves.
    let level = crate::util::largest(y).max(crate::util::largest(reference));
    let xbar = crate::util::mean(reference);
    let ybar = crate::util::mean(&bias);
    let sxx = crate::util::spread(reference);
    let sst = crate::util::spread_at(&bias, level);
    let rounding = crate::util::rounding_at(n, level, sst);
    // An estimate whose standard error is `unit` times the SD of the biases, 0 where it is only their rounding.
    let settled = |v: f64, unit: f64| if v.abs() <= rounding.sqrt() * unit { 0.0 } else { v };
    let intercept_unit = (1.0 / n as f64 + xbar * xbar / sxx).sqrt();
    let sxy: f64 = reference.iter().zip(&bias).map(|(x, b)| (x - xbar) * (b - ybar)).sum();
    let slope = if sst > 0.0 { settled(sxy / sxx, 1.0 / sxx.sqrt()) } else { 0.0 };
    let intercept = settled(ybar - slope * xbar, intercept_unit);
    let ybar = settled(ybar, 1.0 / (n as f64).sqrt());
    let rss: f64 = reference.iter().zip(&bias).map(|(x, b)| (b - ybar - slope * (x - xbar)).powi(2)).sum();
    // Biases on the line up to rounding leave no residual, so S is 0 and the tests are not defined.
    let rss = if rss <= rounding { 0.0 } else { rss };
    let df = n as f64 - 2.0;
    let s = (rss / df).sqrt();
    let r_squared = match (sst > 0.0, slope == 0.0) {
        (false, _) => f64::NAN,
        (true, true) => 0.0,
        (true, false) => 1.0 - rss / sst,
    };
    let slope_se = s / sxx.sqrt();
    let intercept_se = s * intercept_unit;
    // A t value needs a standard error: with none (an exact fit) the test is not defined, and so is its p.
    let t_of = |b: f64, se: f64| if se > 0.0 { b / se } else { f64::NAN };
    let p_of = |t: f64| {
        if t.is_nan() {
            f64::NAN
        } else {
            StudentsT::new(0.0, 1.0, df).map(|d| 2.0 * d.sf(t.abs())).unwrap_or(f64::NAN)
        }
    };
    let slope_t = t_of(slope, slope_se);
    let intercept_t = t_of(intercept, intercept_se);
    // The sample range method is only done for equal numbers of measurements in all parts (an own choice: d2* is a constant
    // of one number of measurements, and OriginLab's page does not say what it does with several).
    let counts_of = |p: usize| part.iter().filter(|q| **q == p).count();
    let all_counts: Vec<usize> = (0..nparts).map(counts_of).collect();
    let common = all_counts.first().copied().unwrap_or(0);
    if o.method == RepeatabilityMethod::SampleRange
        && let Some(p) = (0..nparts).find(|p| all_counts[*p] != common)
    {
        return Err(GageError::RangeNeedsEqualCounts { part: 0, count: common, other: p, other_count: all_counts[p] });
    }
    // Per reference value: the parts with that value.
    let mut refs: Vec<f64> = part_ref.iter().flatten().copied().collect();
    refs.sort_by(|a, b| a.total_cmp(b));
    refs.dedup();
    let mut notes = Vec::new();
    if s == 0.0 {
        notes.push(if slope == 0.0 {
            "The bias is the same at every measurement, so the slope is 0 and its test is not defined.".to_string()
        } else {
            "The biases lie exactly on the line, so the tests of the slope and the intercept are not defined."
                .to_string()
        });
    }
    let mut rows = Vec::new();
    let mut pooled_num = 0.0;
    let mut pooled_df = 0.0;
    let mut total_parts = 0usize;
    let mut total_range = 0.0;
    for rv in &refs {
        let group: Vec<usize> = (0..nparts).filter(|p| part_ref[*p] == Some(*rv)).collect();
        let mut count = 0usize;
        let mut bsum = 0.0;
        let (mut rng_sum, mut dfg, mut ss_g) = (0.0, 0.0, 0.0);
        for p in &group {
            let idx: Vec<usize> = (0..n).filter(|k| part[*k] == *p).collect();
            let m = idx.len();
            let ys: Vec<f64> = idx.iter().map(|k| y[*k]).collect();
            count += m;
            bsum += idx.iter().map(|k| bias[*k]).sum::<f64>();
            if m >= 2 {
                ss_g += crate::util::spread(&ys);
                dfg += (m - 1) as f64;
                if !crate::util::flat(&ys) {
                    let (lo, hi) =
                        ys.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
                    rng_sum += hi - lo;
                }
            }
        }
        let bmean = settled(bsum / count as f64, 1.0 / (count as f64).sqrt());
        let np = group.len();
        // The standard error is the deviation over the square root of the measurements at the reference (not of the
        // parts), and the degrees of freedom are those of the estimate.
        let (se, sd_g, df_g) = match o.method {
            RepeatabilityMethod::SampleSd => {
                if dfg == 0.0 {
                    return Err(GageError::NoRepeatability(*rv));
                }
                let sd_g = (ss_g / dfg).sqrt();
                (sd_g / (count as f64).sqrt(), sd_g, dfg)
            }
            RepeatabilityMethod::SampleRange => {
                let m0 = counts_of(group[0]);
                if m0 < 2 {
                    return Err(GageError::NoRepeatability(*rv));
                }
                let d2 = d2_star(m0, np).ok_or(GageError::NoRepeatability(*rv))?;
                let df_g = range_df(m0, np).ok_or(GageError::NoRepeatability(*rv))?;
                let sd_g = rng_sum / np as f64 / d2;
                total_range += rng_sum;
                (sd_g / (count as f64).sqrt(), sd_g, df_g)
            }
        };
        let t = bmean / se;
        let t = if se > 0.0 { t } else { f64::NAN };
        let p = if t.is_nan() {
            f64::NAN
        } else {
            StudentsT::new(0.0, 1.0, df_g).map(|d| 2.0 * d.sf(t.abs())).unwrap_or(f64::NAN)
        };
        if t.is_nan() {
            notes.push(format!(
                "Reference {}: the repeat measurements have no spread, so its bias test is not defined.",
                num(*rv)
            ));
        }
        pooled_num += dfg * sd_g * sd_g;
        pooled_df += dfg;
        total_parts += np;
        rows.push(BiasRow {
            reference: *rv,
            parts: np,
            count,
            bias: bmean,
            pct_bias: o.process_variation.and_then(|pv| pct(bmean.abs(), pv)),
            t,
            p,
        });
    }
    let repeatability_sd = (pooled_num / pooled_df).sqrt();
    // The average bias over all measurements: its standard error is the repeatability over the square root of all the
    // measurements. The sample range method takes the mean range of all parts over d2* of all of them.
    let n_all = n as f64;
    let (avg_sd, avg_df) = match o.method {
        RepeatabilityMethod::SampleSd => (repeatability_sd, pooled_df),
        RepeatabilityMethod::SampleRange => {
            let m0 = common;
            let d2 = d2_star(m0, total_parts).ok_or(GageError::NoRepeatability(f64::NAN))?;
            let df = range_df(m0, total_parts).ok_or(GageError::NoRepeatability(f64::NAN))?;
            (total_range / total_parts as f64 / d2, df)
        }
    };
    let se_avg = avg_sd / n_all.sqrt();
    let avg_t = if se_avg > 0.0 { ybar / se_avg } else { f64::NAN };
    let avg_p = if avg_t.is_nan() {
        f64::NAN
    } else {
        StudentsT::new(0.0, 1.0, avg_df.max(1.0)).map(|d| 2.0 * d.sf(avg_t.abs())).unwrap_or(f64::NAN)
    };
    let average = BiasRow {
        reference: f64::NAN,
        parts: total_parts,
        count: n,
        bias: ybar,
        pct_bias: o.process_variation.and_then(|pv| pct(ybar.abs(), pv)),
        t: avg_t,
        p: avg_p,
    };
    let (linearity_v, pct_lin) = match o.process_variation {
        Some(pv) => {
            let (l, pl) = linearity_terms(slope, pv);
            (Some(l), Some(pl))
        }
        None => (None, None),
    };
    Ok(Linearity {
        count: n,
        slope,
        intercept,
        slope_se,
        slope_t,
        slope_p: p_of(slope_t),
        intercept_se,
        intercept_t,
        intercept_p: p_of(intercept_t),
        s,
        r_squared,
        rows,
        average,
        repeatability_sd,
        linearity: linearity_v,
        pct_linearity: pct_lin,
        notes,
    })
}

/// A number with 4 significant digits, for the notes.
pub fn num(v: f64) -> String {
    if !v.is_finite() {
        return "n/a".to_string();
    }
    if v != 0.0 && (v.abs() < 1e-3 || v.abs() >= 1e6) {
        format!("{v:.3e}")
    } else {
        let digits = (3 - v.abs().max(1e-300).log10().floor() as i32).clamp(0, 12) as usize;
        format!("{v:.digits$}")
    }
}
