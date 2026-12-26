//! Reduce by Group (Analysis > Data Manipulation, Worksheet menu): the points of a curve are divided into groups and
//! every group becomes one point (Origin's `reducexy`).
//!
//! The rules follow OriginLab's published page of the X-Function and reproduce the numbers printed in its pictures;
//! nothing here was run in Origin. The rules, the evidence for each and the list of what is open are in
//! `docs/spec/analysis-tools.md` section 12.4. Missing values are NaN.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::util::{centred, flat, largest, mean};

/// How the points are divided into groups (Origin's "SubGroup Method").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GroupMethod {
    /// Every N points in a row (`GroupReduceOptions::points`).
    #[default]
    EveryN,
    /// This many X ranges of equal width (`GroupReduceOptions::groups`).
    Groups,
    /// X ranges of this width (`GroupReduceOptions::increment`).
    Increment,
    /// Rows with the same values in the reference columns.
    Reference,
}

/// What the X ranges are counted from (Origin's "Divide XY by"; By Number of Groups and By X Increment only).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GroupDivide {
    /// From the smallest X of the data; X Start and X End only place the output X values.
    #[default]
    SourceX,
    /// From X Start to X End; points outside belong to no group.
    BinningX,
}

/// The X of a group's point (Origin's "Merged X by").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MergedX {
    #[default]
    Average,
    Median,
    First,
    Last,
    OfMinY,
    OfMaxY,
    /// The lower end, the middle and the upper end of the X range of the group.
    Begin,
    Center,
    End,
}

impl MergedX {
    pub const ALL: [MergedX; 9] = [
        MergedX::Average,
        MergedX::Median,
        MergedX::First,
        MergedX::Last,
        MergedX::OfMinY,
        MergedX::OfMaxY,
        MergedX::Begin,
        MergedX::Center,
        MergedX::End,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MergedX::Average => "Average",
            MergedX::Median => "Median",
            MergedX::First => "First in Subgroup",
            MergedX::Last => "Last in Subgroup",
            MergedX::OfMinY => "X of Min Y",
            MergedX::OfMaxY => "X of Max Y",
            MergedX::Begin => "Subgroup Beginning",
            MergedX::Center => "Subgroup Center",
            MergedX::End => "Subgroup End",
        }
    }

    /// True for the X values that belong to the X range and not to the points in it; they need X ranges.
    pub fn of_range(self) -> bool {
        matches!(self, MergedX::Begin | MergedX::Center | MergedX::End)
    }
}

/// The Y of a group's point (Origin's "Merged Y by").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MergedY {
    #[default]
    Average,
    Min,
    Max,
    Median,
    First,
    Last,
    Sum,
    /// Standard deviation with the n - 1 divisor; missing for a single point.
    Sd,
    /// Standard error of the mean, SD / sqrt(n).
    Se,
    /// The root mean square.
    Rms,
}

impl MergedY {
    pub const ALL: [MergedY; 10] = [
        MergedY::Average,
        MergedY::Min,
        MergedY::Max,
        MergedY::Median,
        MergedY::First,
        MergedY::Last,
        MergedY::Sum,
        MergedY::Sd,
        MergedY::Se,
        MergedY::Rms,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MergedY::Average => "Average",
            MergedY::Min => "Min",
            MergedY::Max => "Max",
            MergedY::Median => "Median",
            MergedY::First => "First in Subgroup",
            MergedY::Last => "Last in Subgroup",
            MergedY::Sum => "Sum",
            MergedY::Sd => "SD",
            MergedY::Se => "SE",
            MergedY::Rms => "RMS",
        }
    }

    /// The word of the comment "Reduction with <word> of <column>".
    pub fn word(self) -> &'static str {
        match self {
            MergedY::First => "First",
            MergedY::Last => "Last",
            other => other.label(),
        }
    }

    fn of(self, v: &[f64]) -> f64 {
        let n = v.len() as f64;
        let sd = || {
            if v.len() < 2 {
                return f64::NAN;
            }
            if flat(v) {
                return 0.0;
            }
            // Over the largest deviation, so that neither 1e200 nor 1e-200 leaves the range of the squares.
            let about = centred(v);
            let size = largest(&about);
            size * (about.iter().map(|d| (d / size).powi(2)).sum::<f64>() / (n - 1.0)).sqrt()
        };
        match self {
            MergedY::Average => steady_mean(v),
            MergedY::Min => v.iter().copied().fold(f64::INFINITY, f64::min),
            MergedY::Max => v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            MergedY::Median => median(v),
            MergedY::First => v[0],
            MergedY::Last => v[v.len() - 1],
            MergedY::Sum => v.iter().sum(),
            MergedY::Sd => sd(),
            MergedY::Se => sd() / n.sqrt(),
            MergedY::Rms => {
                let size = largest(v);
                if size == 0.0 { 0.0 } else { size * (v.iter().map(|x| (x / size).powi(2)).sum::<f64>() / n).sqrt() }
            }
        }
    }
}

/// The mean with the rounding of its first pass taken off: dates near 2.46e6 keep their seconds.
fn steady_mean(v: &[f64]) -> f64 {
    let m = mean(v);
    m + mean(&v.iter().map(|x| x - m).collect::<Vec<_>>())
}

fn median(v: &[f64]) -> f64 {
    let mut w = v.to_vec();
    w.sort_by(f64::total_cmp);
    let m = w.len();
    if m % 2 == 1 { w[m / 2] } else { w[m / 2 - 1] + (w[m / 2] - w[m / 2 - 1]) / 2.0 }
}

/// Points per group that Auto aims at. The published Auto X increment, (end - start) / n * 5, holds this many points of
/// evenly spaced data; Argos uses the same number for Auto of N and of the number of groups, which the page does not give.
pub const GROUP_AUTO_POINTS: usize = 5;

/// The most rows [`reduce_by_group`] writes when it writes a row for every X range, empty or not.
pub const GROUP_MAX_ROWS: usize = 10_000_000;

/// Options of [`reduce_by_group`]; the default is Origin's: every N points under Auto, averages.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GroupReduceOptions {
    pub method: GroupMethod,
    /// N of Every N Points; `None` is Auto.
    pub points: Option<usize>,
    /// The number of groups; `None` is Auto.
    pub groups: Option<usize>,
    /// The X increment; `None` is Auto.
    pub increment: Option<f64>,
    pub divide: GroupDivide,
    /// X Start and X End; `None` is the smallest and the largest X of the data.
    pub start: Option<f64>,
    pub end: Option<f64>,
    pub merged_x: MergedX,
    pub merged_y: MergedY,
}

impl GroupReduceOptions {
    /// True for the methods that make groups of X ranges.
    pub fn by_range(&self) -> bool {
        matches!(self.method, GroupMethod::Groups | GroupMethod::Increment)
    }

    /// N of Every N Points.
    pub fn points_used(&self) -> usize {
        self.points.unwrap_or(GROUP_AUTO_POINTS)
    }

    /// The number of groups for `n` points.
    pub fn groups_used(&self, n: usize) -> usize {
        self.groups.unwrap_or(n.div_ceil(GROUP_AUTO_POINTS).max(1))
    }

    /// The X increment for `n` points with X from `lo` to `hi`: the published Auto value, (end - start) / n * 5, unless
    /// one is set.
    pub fn increment_used(&self, n: usize, lo: f64, hi: f64) -> f64 {
        let (start, end) = self.span(lo, hi);
        self.increment.unwrap_or_else(|| (end - start) / n.max(1) as f64 * GROUP_AUTO_POINTS as f64)
    }

    /// False when X Start and X End change nothing: without X ranges, and under Source X with an X taken from the points.
    pub fn uses_span(&self) -> bool {
        self.by_range() && (self.divide == GroupDivide::BinningX || self.merged_x.of_range())
    }

    /// X Start and X End for data with X from `lo` to `hi`.
    fn span(&self, lo: f64, hi: f64) -> (f64, f64) {
        if self.uses_span() { (self.start.unwrap_or(lo), self.end.unwrap_or(hi)) } else { (lo, hi) }
    }

    /// How many groups `n` points with X from `lo` to `hi` make, empty ones counted (the "Output Number of Points" of
    /// Origin's window); `None` for groups by reference columns, which the numbers do not tell. An error says what is
    /// wrong with the options.
    pub fn group_count(&self, n: usize, lo: f64, hi: f64) -> Result<Option<usize>, String> {
        Ok(match self.method {
            GroupMethod::EveryN => match self.points_used() {
                0 => return Err("N must be at least 1".into()),
                k => Some(n.div_ceil(k)),
            },
            GroupMethod::Groups | GroupMethod::Increment => Some(self.ranges(n, lo, hi)?.count),
            GroupMethod::Reference => None,
        })
    }

    /// The X ranges for `n` points with X from `lo` to `hi`.
    fn ranges(&self, n: usize, lo: f64, hi: f64) -> Result<Ranges, String> {
        let (start, end) = self.span(lo, hi);
        if !(start.is_finite() && end.is_finite()) {
            return Err("X Start and X End must be numbers".into());
        }
        if start > end {
            return Err(format!("X Start ({start}) lies above X End ({end})"));
        }
        let level = start.abs().max(end.abs()).max(lo.abs()).max(hi.abs());
        // The ranges of the data are as wide as those of the output, except that a number of groups divides the X range
        // of the data under Source X and that from X Start to X End under Binning X and for the output.
        let (count, width, source_width) = if self.method == GroupMethod::Groups {
            let m = self.groups_used(n);
            if m == 0 {
                return Err("the number of groups must be at least 1".into());
            }
            let source = if self.divide == GroupDivide::SourceX { hi - lo } else { end - start };
            (m, (end - start) / m as f64, source / m as f64)
        } else {
            let dx = self.increment_used(n, lo, hi);
            if self.increment.is_none() && dx == 0.0 {
                return Err("all X values are the same, so there is no automatic X increment".into());
            }
            if !(dx.is_finite() && dx > 0.0) {
                return Err(format!("the X increment must be above 0, not {dx}"));
            }
            let count = slot(end, start, dx) + 1.0;
            if count > 9.0e15 {
                return Err(format!("an X increment of {dx} makes too many groups"));
            }
            (count as usize, dx, dx)
        };
        // Points at one X make one group without a width; otherwise the widths must stand out from the rounding of X.
        for (w, divided) in [(width, end > start), (source_width, hi > lo)] {
            if (divided || self.method == GroupMethod::Groups && count > 1) && w < 64.0 * f64::EPSILON * level {
                return Err(if w == 0.0 && hi == lo {
                    "all X values are the same, so they cannot be divided into X ranges".into()
                } else if w == 0.0 {
                    "X Start and X End are the same".into()
                } else {
                    format!("groups {w} wide are too narrow for X values near {level}")
                });
            }
        }
        Ok(Ranges { start, end, width, count, source_width })
    }
}

struct Ranges {
    start: f64,
    end: f64,
    /// Width of the output ranges, which start at `start`.
    width: f64,
    count: usize,
    /// Width of the ranges the points are divided by.
    source_width: f64,
}

/// The rounding of an X value: a few units in the last place.
fn slack(level: f64) -> f64 {
    8.0 * f64::EPSILON * level
}

/// The number of whole widths from `start` to `x`. A quotient that is a whole number but for the rounding of its parts
/// is that number, so 0.3 lies at the third step of 0.1 from 0 and 7:00 of a date-time at the sixth hour from 1:00.
/// Without a width everything from `start` on is at step 0, and what lies below is before it.
fn slot(x: f64, start: f64, width: f64) -> f64 {
    if width == 0.0 {
        return if x < start - slack(x.abs().max(start.abs())) { -1.0 } else { 0.0 };
    }
    let q = (x - start) / width;
    let near = q.round();
    if (q - near).abs() <= slack(x.abs().max(start.abs())) / width + slack(q.abs()) { near } else { q.floor() }
}

/// The result of [`reduce_by_group`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GroupReduced {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    /// The input row (0-based) of the first point of each group; `None` for an empty group.
    pub first_row: Vec<Option<usize>>,
    /// Points in each group.
    pub count: Vec<usize>,
    /// Pairs with both values, the points that were divided.
    pub points: usize,
    /// Empty X ranges that have no row, because an X taken from the points needs a point.
    pub skipped: usize,
    /// Points in no group: outside X Start to X End, or without a reference value.
    pub outside: usize,
}

impl GroupReduced {
    /// Rows of the result that hold no point.
    pub fn empty(&self) -> usize {
        self.count.iter().filter(|&&n| n == 0).count()
    }
}

/// Reduce by Group, as OriginLab's page of `reducexy` describes it. Pairs with a missing X or Y are left out first.
///
/// * Every N points: each run of N points in row order; the last run may be shorter.
/// * X ranges (a number of groups or an increment): half-open ranges `[a + k w, a + (k + 1) w)`. Under Source X they
///   are counted from the smallest X of the data and X Start and X End only place the output X values; under Binning X
///   they are counted from X Start, and points outside X Start to X End are left out. An increment gives one range more
///   than there are whole increments from X Start to X End, so a point at X End is in a range of its own when X End lies
///   on a step; with a number of groups the last range includes its upper end.
/// * Reference columns: `keys` holds a group number per row, counted from 0 (`None`: in no group).
///
/// An empty X range has no row when the X comes from the points. When it comes from the range, its row has Y = 0 under
/// Source X, as Origin's published example shows, and a missing Y under Binning X.
///
/// The direction of X does not matter: X ranges run upwards. First and Last go by row; of equal lowest or highest Y
/// values the first counts.
pub fn reduce_by_group(
    x: &[f64],
    y: &[f64],
    keys: &[Option<usize>],
    opts: &GroupReduceOptions,
) -> Result<GroupReduced, String> {
    let pts: Vec<(usize, f64, f64)> = x
        .iter()
        .zip(y)
        .enumerate()
        .filter(|(_, (a, b))| a.is_finite() && b.is_finite())
        .map(|(i, (&a, &b))| (i, a, b))
        .collect();
    if pts.is_empty() {
        return Err("it has no row with both X and Y".into());
    }
    if opts.merged_x.of_range() && !opts.by_range() {
        return Err(format!(
            "Merged X by {} needs X ranges: By Number of Groups or By X Increment",
            opts.merged_x.label()
        ));
    }
    let n = pts.len();
    let mut out = GroupReduced { points: n, ..GroupReduced::default() };
    // The points of each group that has any, by its number.
    let mut groups: BTreeMap<u64, Vec<(usize, f64, f64)>> = BTreeMap::new();
    let mut ranges = None;
    match opts.method {
        GroupMethod::EveryN => {
            let every = opts.points_used();
            if every == 0 {
                return Err("N must be at least 1".into());
            }
            for (k, run) in pts.chunks(every).enumerate() {
                groups.insert(k as u64, run.to_vec());
            }
        }
        GroupMethod::Reference => {
            for p in pts {
                match keys.get(p.0).copied().flatten() {
                    Some(k) => groups.entry(k as u64).or_default().push(p),
                    None => out.outside += 1,
                }
            }
            if groups.is_empty() {
                return Err("the reference columns have no value in the rows with data".into());
            }
        }
        GroupMethod::Groups | GroupMethod::Increment => {
            let lo = pts.iter().fold(f64::INFINITY, |m, p| m.min(p.1));
            let hi = pts.iter().fold(f64::NEG_INFINITY, |m, p| m.max(p.1));
            let r = opts.ranges(n, lo, hi)?;
            let binning = opts.divide == GroupDivide::BinningX;
            let last = (r.count - 1) as f64;
            for p in pts {
                let from = if binning { r.start } else { lo };
                let mut k = slot(p.1, from, r.source_width);
                // The upper end belongs to the last of a number of groups.
                if opts.method == GroupMethod::Groups && (!binning || p.1 <= r.end + slack(p.1.abs().max(r.end.abs())))
                {
                    k = k.min(last);
                }
                // Under Source X the output ends at X End too, though the points are divided from their own smallest X.
                let above = if binning { p.1 > r.end + slack(p.1.abs().max(r.end.abs())) } else { k > last };
                if k < 0.0 || above {
                    out.outside += 1;
                } else {
                    groups.entry(k as u64).or_default().push(p);
                }
            }
            ranges = Some(r);
        }
    }
    let empty_y = if opts.divide == GroupDivide::SourceX { 0.0 } else { f64::NAN };
    match ranges {
        Some(ref r) if opts.merged_x.of_range() => {
            if r.count > GROUP_MAX_ROWS {
                return Err(format!("these settings make {} groups; the most is {GROUP_MAX_ROWS}", r.count));
            }
            let shift = match opts.merged_x {
                MergedX::Begin => 0.0,
                MergedX::Center => 0.5,
                _ => 1.0,
            };
            for k in 0..r.count {
                out.x.push(r.start + (k as f64 + shift) * r.width);
                let g = groups.get(&(k as u64)).map_or(&[][..], Vec::as_slice);
                let ys: Vec<f64> = g.iter().map(|p| p.2).collect();
                out.y.push(if ys.is_empty() { empty_y } else { opts.merged_y.of(&ys) });
                out.first_row.push(g.first().map(|p| p.0));
                out.count.push(g.len());
            }
        }
        _ => {
            if groups.is_empty() {
                return Err("no point lies between X Start and X End".into());
            }
            out.skipped = ranges.map_or(0, |r| r.count.saturating_sub(groups.len()));
            for g in groups.values() {
                let xs: Vec<f64> = g.iter().map(|p| p.1).collect();
                let ys: Vec<f64> = g.iter().map(|p| p.2).collect();
                // The first of equal extremes.
                let at = |better: fn(f64, f64) -> bool| {
                    let i = (1..ys.len()).fold(0, |best, i| if better(ys[i], ys[best]) { i } else { best });
                    xs[i]
                };
                out.x.push(match opts.merged_x {
                    MergedX::Median => median(&xs),
                    MergedX::First => xs[0],
                    MergedX::Last => xs[xs.len() - 1],
                    MergedX::OfMinY => at(|a, b| a < b),
                    MergedX::OfMaxY => at(|a, b| a > b),
                    _ => steady_mean(&xs),
                });
                out.y.push(opts.merged_y.of(&ys));
                out.first_row.push(Some(g[0].0));
                out.count.push(g.len());
            }
        }
    }
    Ok(out)
}
