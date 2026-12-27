//! Statistics > Statistical Process Control > Process Capability as a tool of `Project::analyze` (T365). The
//! definitions are those OriginLab publishes for its Statistical Process Control app (T775); Origin 2016 has no such
//! window, so the layout is Argos's own. The numerics are in `argos_calc::capability`; `docs/spec/statistics.md`
//! section 36 says what is computed and written.
//!
//! Every chosen column is a process of its own, in row order with missing values left out.

use super::dist::{GraphPlot, Output, XyGraph};
use super::statistics::num;
use super::*;
use crate::color::Color;
use crate::graph::{PlotKind, ScaleKind};
use calc::capability::{Bench, Capability, capability_grouped, capability_with, fitted_density};
pub use calc::capability::{BetweenSigma, CapModel, CapOptions, NonnormalMethod, WithinSigma};

/// What [`Tool::Capability`] does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CapabilitySpec {
    pub lsl: Option<f64>,
    pub usl: Option<f64>,
    /// 1 for individual values, else the subgroup size.
    pub subgroup: usize,
    pub model: CapModel,
    pub graph: bool,
    /// The last chosen column holds subgroup IDs (T587): consecutive rows with the same ID form a subgroup, of any
    /// size; `subgroup` is then not used.
    pub subgroup_column: bool,
    /// The target, the estimates of the deviations, the intervals and the choices of the models.
    pub options: CapOptions,
}

impl Default for CapabilitySpec {
    fn default() -> Self {
        CapabilitySpec {
            lsl: None,
            usl: None,
            subgroup: 1,
            model: CapModel::Normal,
            graph: true,
            subgroup_column: false,
            options: CapOptions::default(),
        }
    }
}

const HEADERS: [&str; 34] = [
    "N",
    "Mean",
    "StdDev (overall)",
    "StdDev (within)",
    "Cp",
    "CPL",
    "CPU",
    "Cpk",
    "Pp",
    "PPL",
    "PPU",
    "Ppk",
    "PPM < LSL (observed)",
    "PPM > USL (observed)",
    "PPM total (observed)",
    "PPM < LSL (expected overall)",
    "PPM > USL (expected overall)",
    "PPM total (expected overall)",
    "PPM total (expected within)",
    "Fitted parameter 1",
    "Fitted parameter 2",
    "Cpm",
    "Box-Cox lambda",
    "Pp lower",
    "Pp upper",
    "Ppk lower",
    "Ppk upper",
    "Within DF",
    "Cp lower",
    "Cp upper",
    "Cpk lower",
    "Cpk upper",
    "Cpm lower",
    "Cpm upper",
];

/// The numbers of [`HEADERS`].
fn main_values(c: &Capability) -> Vec<f64> {
    vec![
        c.n as f64,
        c.mean,
        c.sd_overall,
        c.sd_within,
        c.cp,
        c.cpl,
        c.cpu,
        c.cpk,
        c.pp,
        c.ppl,
        c.ppu,
        c.ppk,
        c.observed.below,
        c.observed.above,
        c.observed.total,
        c.expected_overall.below,
        c.expected_overall.above,
        c.expected_overall.total,
        c.expected_within.total,
        c.params[0],
        c.params[1],
        c.cpm,
        c.lambda,
        c.pp_ci.0,
        c.pp_ci.1,
        c.ppk_ci.0,
        c.ppk_ci.1,
        c.within_df,
        c.cp_ci.0,
        c.cp_ci.1,
        c.cpk_ci.0,
        c.cpk_ci.1,
        c.cpm_ci.0,
        c.cpm_ci.1,
    ]
}

/// The further numbers (T775) with their headers, and whether they have the unit of the data. A column that is empty for
/// every process is left out of the sheet.
fn more_values(c: &Capability) -> Vec<(String, f64, bool)> {
    let mut out = vec![
        ("StdDev (between)".to_string(), c.sd_between, true),
        ("StdDev (between/within)".into(), if c.sd_between.is_nan() { f64::NAN } else { c.sd_potential }, true),
        ("CCpk".into(), c.ccpk, false),
        ("P value (mean = target)".into(), c.p_target, false),
        ("PPM < LSL (expected within)".into(), c.expected_within.below, false),
        ("PPM > USL (expected within)".into(), c.expected_within.above, false),
    ];
    let mut bench = |name: &str, b: &Bench| {
        for (what, v) in [
            ("Z.LSL", b.z_lsl),
            ("Z.USL", b.z_usl),
            ("Z.Bench", b.z_bench),
            ("Z.Bench lower", b.z_bench_ci.0),
            ("Z.Bench upper", b.z_bench_ci.1),
        ] {
            out.push((format!("{what} ({name})"), v, false));
        }
        for (what, (lower, upper)) in [("PPM < LSL", b.below_ci), ("PPM > USL", b.above_ci), ("PPM total", b.total_ci)]
        {
            out.push((format!("{what} lower (expected {name})"), lower, false));
            out.push((format!("{what} upper (expected {name})"), upper, false));
        }
    };
    bench("within", &c.bench_within);
    bench("overall", &c.bench_overall);
    out
}

/// How the within deviation of `c` was estimated.
fn method_text(spec: &CapabilitySpec, c: &Capability) -> String {
    let o = &spec.options;
    let Some(how) = c.within else { return "given".to_string() };
    let groups = if spec.subgroup_column {
        "the subgroups of the ID column".to_string()
    } else {
        format!("subgroups of {}", spec.subgroup)
    };
    let over = |constant: &str| if o.unbias_within { format!(" over {constant}") } else { String::new() };
    match how {
        WithinSigma::Ranges if c.single => {
            format!("moving range of {} over d2", o.moving_range)
        }
        WithinSigma::MedianRange => format!("median moving range of {} over d4", o.moving_range),
        WithinSigma::Mssd => format!("root of the mean squared successive difference{}", over("c4'")),
        WithinSigma::Ranges => format!("R bar / d2 of {groups}"),
        WithinSigma::Sbar if o.unbias_within => format!("S bar / c4 of {groups}"),
        WithinSigma::Sbar => format!("mean S of {groups}"),
        WithinSigma::Pooled | WithinSigma::Auto => format!("pooled deviation of {groups}{}", over("c4")),
    }
}

/// The deviations, the main indices and the benchmark Z of the note of a process.
fn indices_text(spec: &CapabilitySpec, c: &Capability) -> String {
    let between = if c.sd_between.is_nan() {
        String::new()
    } else {
        format!(", between sigma {}, both together {}", num(c.sd_between), num(c.sd_potential))
    };
    format!(
        "within sigma {} ({}){between}, overall sigma {}; Cpk {}, Ppk {}, Z.Bench {} within and {} overall",
        num(c.sd_within),
        method_text(spec, c),
        num(c.sd_overall),
        num(c.cpk),
        num(c.ppk),
        num(c.bench_within.z_bench),
        num(c.bench_overall.z_bench),
    )
}

fn column_of(name: &str, comments: &str, designation: Designation, values: Vec<f64>) -> SheetColumn {
    SheetColumn {
        designation,
        long_name: name.to_string(),
        units: String::new(),
        comments: comments.to_string(),
        data: ColumnData::numeric(values),
    }
}

/// The values of an input that the analysis uses (rows in range with a number and, with subgroup IDs, an ID) and
/// the sizes of the runs of equal consecutive IDs among them (T587).
fn grouped_values(input: &Input<'_>, ids: &[Option<String>]) -> (Vec<f64>, Vec<usize>) {
    let (mut values, mut sizes) = (Vec::new(), Vec::<usize>::new());
    let mut last: Option<&String> = None;
    for r in input.first..=input.last {
        let v = input.y.get(r).copied().unwrap_or(f64::NAN);
        let Some(id) = ids.get(r).and_then(Option::as_ref) else { continue };
        if !v.is_finite() {
            continue;
        }
        values.push(v);
        match (last, sizes.last_mut()) {
            (Some(l), Some(n)) if l == id => *n += 1,
            _ => sizes.push(1),
        }
        last = Some(id);
    }
    (values, sizes)
}

/// The result table: a row per process, without the further columns that are empty in every row.
fn table_of(results: &[Capability], inputs: &[Input<'_>]) -> ResultTable {
    let more: Vec<Vec<(String, f64, bool)>> = results.iter().map(more_values).collect();
    let kept: Vec<usize> =
        (0..more.first().map_or(0, Vec::len)).filter(|i| more.iter().any(|r| !r[*i].1.is_nan())).collect();
    let mut headers = HEADERS.to_vec();
    headers.extend(kept.iter().map(|i| more[0][*i].0.as_str()));
    let mut table = ResultTable::new(&headers);
    for ((c, input), more) in results.iter().zip(inputs).zip(&more) {
        let mut values = main_values(c);
        let mut units = vec![String::new(); values.len()];
        for u in &mut units[1..4] {
            u.clone_from(&input.units);
        }
        for i in &kept {
            values.push(more[*i].1);
            units.push(if more[*i].2 { input.units.clone() } else { String::new() });
        }
        table.push_row(input.label.clone(), values, units);
    }
    table
}

/// The notes that say what the numbers are. `single`: no process has subgroups.
fn definitions(spec: &CapabilitySpec, single: bool) -> Vec<String> {
    let o = &spec.options;
    let (whole, half) = (num(o.tolerance), num(o.tolerance / 2.0));
    let mut notes = Vec::new();
    match spec.model {
        CapModel::BoxCox => notes.push(
            "Box-Cox: the values and limits are transformed by x^lambda (ln x for lambda 0) and the indices are the normal ones on that scale (a limit at or below 0 without a transform is left out)."
                .to_string(),
        ),
        CapModel::Johnson => notes.push(
            "Johnson: of Slifker and Shapiro's percentile fits (SB, SL, SU) at z = 0.25 to 1.25, the one whose transformed values are most normal by Anderson-Darling; values and limits are transformed and the indices are the normal ones on that scale (a limit outside the family's range is left out).".to_string(),
        ),
        CapModel::Normal => {}
        CapModel::Lognormal | CapModel::Weibull => {
            notes.push(match o.nonnormal {
                NonnormalMethod::ZScore => "Z-score method: PPL and PPU are a third of the normal points of the shares below the limits, Pp = (Z.USL + Z.LSL) / 6; within indices, intervals and Cpm are not defined.",
                NonnormalMethod::Iso => "Percentile method: Pp = (USL - LSL) / (x99.865 - x0.135), PPL = (median - LSL) / (median - x0.135), PPU = (USL - median) / (x99.865 - median); within indices, intervals and Cpm are not defined.",
            }.to_string());
            return notes;
        }
    }
    notes.push(format!(
        "Cp = (USL - LSL) / {whole} s, CPL = (mean - LSL) / {half} s, CPU = (USL - mean) / {half} s with the {} s; Pp, PPL, PPU and Ppk the same with the overall s{}. CCpk is Cpk about {}. Z.Bench is the normal point of the whole share outside.",
        if o.between.is_some() { "between/within" } else { "within" },
        if o.unbias_overall { " over c4" } else { "" },
        match (o.target.is_some(), spec.lsl.is_some() && spec.usl.is_some()) {
            (true, _) => "the target",
            (_, true) => "the middle of the limits",
            _ => "the mean of the values",
        },
    ));
    let freedom = match o.within.resolve(single) {
        _ if o.sigma.is_some() => "none for a given deviation, so no intervals",
        _ if o.between.is_some() => "Satterthwaite's from the mean squares between and within the subgroups",
        WithinSigma::Pooled => "sum (n_i - 1)",
        WithinSigma::Sbar => "f sum (n_i - 1), f from 0.88 to 1 with the mean subgroup size",
        WithinSigma::Mssd => "n - 1",
        WithinSigma::Ranges if !single => "0.9 sum (n_i - 1)",
        _ => "the number of moving ranges",
    };
    notes.push(format!(
        "{} % {}: Cp, Pp{} by the chi-square distribution, Cpk and Ppk by Bissell's approximation, Z.Bench and the parts per million {}; the overall s has n - 1 degrees of freedom, the {} s {freedom}{}.",
        num(100.0 * o.confidence),
        if o.one_sided {
            "bounds (one-sided: the lower ends of the indices and Z.Bench, the upper ends of the parts per million)"
        } else {
            "intervals"
        },
        if o.target.is_some() { " and Cpm" } else { "" },
        if o.one_sided { "by the noncentral t distribution, or the delta method with both limits" } else { "by normal approximations" },
        if o.between.is_some() { "between/within" } else { "within" },
        match spec.model {
            CapModel::BoxCox => ", on the Box-Cox scale",
            CapModel::Johnson => ", on the Johnson scale",
            _ => "",
        }
    ));
    if o.target.is_some() {
        notes.push(format!(
            "Cpm = the distance from the target to the nearer limit / {half} sqrt(sum (x - target)^2 / n). The P value is that of the t test of the mean against the target."
        ));
    }
    notes
}

pub(super) fn run(
    spec: &CapabilitySpec,
    inputs: &[Input<'_>],
    ids: Option<&[Option<String>]>,
) -> Result<Output, AnalysisError> {
    if spec.subgroup_column && ids.is_none() {
        return Err(AnalysisError::BadOption("choose the data column(s), then the subgroup ID column".into()));
    }
    let o = &spec.options;
    let mut results: Vec<Capability> = Vec::new();
    let mut notes = Vec::new();
    let mut on_sheet = Vec::new();
    let mut graphs = Vec::new();
    for input in inputs {
        let c = match ids {
            Some(ids) => {
                let (values, sizes) = grouped_values(input, ids);
                capability_grouped(&values, spec.lsl, spec.usl, &sizes, spec.model, *o)
            }
            None => capability_with(input.ys(), spec.lsl, spec.usl, spec.subgroup, spec.model, *o),
        }
        .map_err(|e| AnalysisError::BadOption(format!("{}: {e}", input.label)))?;
        notes.push(match spec.model {
            CapModel::Normal => format!(
                "{}: {} values, mean {}{}, {}; expected {} PPM outside (overall).",
                input.label,
                c.n,
                num(c.mean),
                if o.mean.is_some() { " (given)" } else { "" },
                indices_text(spec, &c),
                num(c.expected_overall.total)
            ),
            CapModel::BoxCox => format!(
                "{}: {} values, Box-Cox lambda {} ({}); on that scale mean {}, {}; expected {} PPM outside (overall).",
                input.label,
                c.n,
                num(c.lambda),
                match (o.lambda.is_some(), o.round_lambda) {
                    (true, _) => "given",
                    (_, true) => "least deviation, rounded to a multiple of 0.5",
                    _ => "least deviation",
                },
                num(c.mean),
                indices_text(spec, &c),
                num(c.expected_overall.total)
            ),
            CapModel::Johnson => {
                let f = c.johnson.expect("a Johnson fit");
                format!(
                    "{}: {} values, Johnson {} (z {}): gamma {}, eta {}, epsilon {}{}; transformed values' Anderson-Darling p {}; on that scale {}; expected {} PPM outside (overall).",
                    input.label,
                    c.n,
                    f.family.name(),
                    num(f.z),
                    num(f.gamma),
                    num(f.eta),
                    num(f.epsilon),
                    if f.family == calc::capability::JohnsonFamily::Lognormal {
                        String::new()
                    } else {
                        format!(", lambda {}", num(f.lambda))
                    },
                    num(f.ad_p),
                    indices_text(spec, &c),
                    num(c.expected_overall.total)
                )
            }
            model => format!(
                "{}: {} values, {} fit ({}, {}); {} Pp {}, Ppk {}, Z.Bench {}; expected {} PPM outside.",
                input.label,
                c.n,
                model.name(),
                num(c.params[0]),
                num(c.params[1]),
                match o.nonnormal {
                    NonnormalMethod::ZScore => "Z-score method",
                    NonnormalMethod::Iso => "percentile method (ISO)",
                },
                num(c.pp),
                num(c.ppk),
                num(c.bench_overall.z_bench),
                num(c.expected_overall.total)
            ),
        });
        if spec.graph {
            let label = format!("Capability of {}", input.name);
            let x: Vec<f64> = input.ys().iter().copied().filter(|v| v.is_finite()).collect();
            let (lo, hi) = x.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
            // Sturges' bins over the data.
            let bins = ((x.len() as f64).log2().ceil() as usize + 1).max(1);
            let w = if hi > lo { (hi - lo) / bins as f64 } else { 1.0 };
            let mut counts = vec![0.0; bins];
            for v in &x {
                counts[(((v - lo) / w) as usize).min(bins - 1)] += 1.0;
            }
            let centers: Vec<f64> = (0..bins).map(|i| lo + (i as f64 + 0.5) * w).collect();
            // The limit lines reach over the bars, and over the curves of the normal model, which have a finite top.
            let mut top = counts.iter().copied().fold(0.0, f64::max);
            if spec.model == CapModel::Normal {
                let sd = c.sd_overall.min(c.sd_potential);
                top = top.max(x.len() as f64 * w * fitted_density(spec.model, &[c.mean, sd], c.mean));
            }
            let first = on_sheet.len();
            on_sheet.push(column_of("Bin center", &label, Designation::X, centers));
            on_sheet.push(column_of("Count", &label, Designation::Y, counts));
            let mut plots = vec![GraphPlot {
                x: first,
                y: first + 1,
                kind: PlotKind::Column,
                label: input.label.clone(),
                line_of: None,
            }];
            // The fitted density scaled to counts, n w f(x). A point where it is infinite (at 0) stays empty.
            let a = spec.lsl.map_or(lo, |l| l.min(lo)) - w;
            let b = spec.usl.map_or(hi, |u| u.max(hi)) + w;
            let a = if matches!(spec.model, CapModel::Normal | CapModel::Johnson) { a } else { a.max(0.0) };
            let xs: Vec<f64> = (0..=200).map(|i| a + (b - a) * f64::from(i) / 200.0).collect();
            let ys: Vec<f64> = xs
                .iter()
                .map(|t| x.len() as f64 * w * fitted_density(spec.model, &c.params, *t))
                .map(|v| if v.is_finite() { v } else { f64::NAN })
                .collect();
            let x2 = on_sheet.len();
            on_sheet.push(column_of("Curve X", &label, Designation::X, xs.clone()));
            on_sheet.push(column_of(&format!("Fitted {}", spec.model.name()), &label, Designation::Y, ys));
            plots.push(GraphPlot {
                x: x2,
                y: x2 + 1,
                kind: PlotKind::Line,
                label: format!("Fitted {}", spec.model.name()),
                line_of: Some(0),
            });
            // Overall red, within green and dotted, the limits red and the target green, as in the reports of the app.
            let (red, green) = (Color::rgb(214, 39, 40), Color::rgb(44, 140, 60));
            let mut look = super::dist::Look { colors: vec![(1, red)], ..Default::default() };
            // The model has a curve of the within deviation only on the scale of the data.
            let target =
                o.target.filter(|t| t.is_finite() && !matches!(spec.model, CapModel::Lognormal | CapModel::Weibull));
            for (name, limit) in [("LSL", spec.lsl), ("USL", spec.usl), ("Target", target)] {
                let Some(l) = limit else { continue };
                let x3 = on_sheet.len();
                on_sheet.push(column_of(&format!("{name} X"), &label, Designation::X, vec![l, l]));
                on_sheet.push(column_of(name, &label, Designation::Y, vec![0.0, top * 1.1]));
                look.colors.push((plots.len(), if name == "Target" { green } else { red }));
                look.dotted.push(plots.len());
                plots.push(GraphPlot {
                    x: x3,
                    y: x3 + 1,
                    kind: PlotKind::Line,
                    label: format!("{name} = {}", num(l)),
                    line_of: Some(0),
                });
            }
            if spec.model == CapModel::Normal {
                let within = [c.mean, c.sd_potential];
                let name = if o.between.is_some() { "Between/within" } else { "Within" };
                let ys = xs.iter().map(|t| x.len() as f64 * w * fitted_density(spec.model, &within, *t)).collect();
                look.colors.push((plots.len(), green));
                look.dotted.push(plots.len());
                on_sheet.push(column_of(name, &label, Designation::Y, ys));
                plots.push(GraphPlot {
                    x: x2,
                    y: on_sheet.len() - 1,
                    kind: PlotKind::Line,
                    label: name.into(),
                    line_of: Some(0),
                });
            }
            graphs.push(XyGraph {
                plots,
                x_scale: ScaleKind::Linear,
                y_scale: ScaleKind::Linear,
                x_title: input.name.clone(),
                y_title: "Count".into(),
                look,
            });
        }
        results.push(c);
    }
    let table = table_of(&results, inputs);
    notes.extend(definitions(spec, results.iter().all(|c| c.single)));
    let mut sheet = vec![SheetColumn {
        designation: Designation::Label,
        long_name: "Data".into(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(table.rows.iter().map(|(l, _)| l.clone()).collect()),
    }];
    for (i, h) in table.headers.iter().enumerate() {
        sheet.push(column_of(h, "", Designation::Y, table.rows.iter().map(|(_, v)| v[i]).collect()));
    }
    let shift = sheet.len();
    sheet.extend(on_sheet);
    let (graph, more_graphs) = if graphs.is_empty() {
        (None, Vec::new())
    } else {
        let first = graphs.remove(0);
        (Some(first), graphs)
    };
    Ok(Output { table: Some(table), on_sheet: sheet, notes, graph, more_graphs }.shift_graphs(shift))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(columns: Vec<ColumnId>, spec: CapabilitySpec) -> Request {
        Request { columns, rows: RowRange::All, tool: Tool::Capability(spec) }
    }

    #[test]
    fn a_subgroup_id_column_gives_subgroups_of_any_size() {
        // T587: 12 values in subgroups a (3), b (4), c (2), a again (3); a missing value in b leaves 3 of it.
        let mut p = Project::new();
        let book = p.add_workbook("groups");
        let v = vec![10.0, 10.4, 9.8, 10.9, f64::NAN, 10.1, 10.6, 9.5, 9.9, 10.2, 10.7, 10.3];
        let ids: Vec<String> =
            ["a", "a", "a", "b", "b", "b", "b", "c", "c", "a", "a", "a"].iter().map(|s| s.to_string()).collect();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(v.clone())).unwrap();
        let g = p.add_column(book, 0, Designation::Y, ColumnData::text(ids)).unwrap();
        let spec = CapabilitySpec {
            lsl: Some(8.0),
            usl: Some(12.0),
            subgroup_column: true,
            graph: false,
            ..Default::default()
        };
        let out = p.analyze(&request(vec![y, g], spec)).unwrap();
        let r = &out.table.as_ref().unwrap().rows;
        assert_eq!(r.len(), 1, "the ID column is not analysed");
        let values: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
        let want = calc::capability::capability_grouped(
            &values,
            Some(8.0),
            Some(12.0),
            &[3, 3, 2, 3],
            CapModel::Normal,
            CapOptions::default(),
        )
        .unwrap();
        assert!((r[0].1[3] - want.sd_within).abs() < 1e-12, "{:?}", r[0].1);
        assert!(out.notes[0].contains("subgroups of the ID column"), "{:?}", out.notes);
        // Pooled too.
        let pooled = CapabilitySpec { options: CapOptions { within: WithinSigma::Pooled, ..spec.options }, ..spec };
        assert!(p.analyze(&request(vec![y, g], pooled)).is_ok());
        // Only an ID column: refused.
        assert!(p.analyze(&request(vec![g], spec)).is_err());
    }

    #[test]
    fn the_sheet_has_the_benchmark_values_and_the_graph_the_target_and_the_within_curve() {
        // T775: 24 values in subgroups of 4.
        let mut p = Project::new();
        let book = p.add_workbook("bench");
        let v: Vec<f64> = (0..24).map(|i| 10.0 + f64::from(i).sin() + 0.1 * f64::from(i / 4)).collect();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(v.clone())).unwrap();
        let options = CapOptions { target: Some(10.5), between: Some(BetweenSigma::Ranges), ..CapOptions::default() };
        let spec = CapabilitySpec { lsl: Some(6.0), usl: Some(15.0), subgroup: 4, options, ..Default::default() };
        let want = capability_with(&v, spec.lsl, spec.usl, 4, CapModel::Normal, options).unwrap();
        let out = p.analyze(&request(vec![y], spec)).unwrap();
        let t = out.table.as_ref().unwrap();
        let at = |t: &ResultTable, name: &str| t.headers.iter().position(|h| h == name).map(|i| t.rows[0].1[i]);
        for (name, v) in [
            ("StdDev (between)", want.sd_between),
            ("StdDev (between/within)", want.sd_potential),
            ("CCpk", want.ccpk),
            ("P value (mean = target)", want.p_target),
            ("Z.LSL (within)", want.bench_within.z_lsl),
            ("Z.Bench (within)", want.bench_within.z_bench),
            ("Z.Bench upper (overall)", want.bench_overall.z_bench_ci.1),
            ("PPM > USL (expected within)", want.expected_within.above),
            ("PPM total upper (expected overall)", want.bench_overall.total_ci.1),
        ] {
            assert_eq!(at(t, name), Some(v), "{name}");
        }
        assert!(out.notes[0].contains("between sigma") && out.notes[0].contains("pooled deviation of subgroups of 4"));
        let cols = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        let names: Vec<&str> = cols.iter().map(|c| c.1.as_str()).collect();
        assert_eq!(names, ["Count", "Fitted normal", "LSL", "USL", "Target", "Between/within"]);
        // Columns that are empty for every process are left out.
        let out = p.analyze(&request(vec![y], CapabilitySpec { lsl: Some(6.0), ..Default::default() })).unwrap();
        let t = out.table.as_ref().unwrap();
        assert!(at(t, "StdDev (between)").is_none() && at(t, "Z.USL (within)").is_none(), "{:?}", t.headers);
        assert_eq!(at(t, "Z.Bench (within)"), at(t, "Z.LSL (within)"));
        // The lognormal model has the benchmark values of the overall deviation alone.
        let spec = CapabilitySpec { usl: Some(15.0), model: CapModel::Lognormal, ..Default::default() };
        let out = p.analyze(&request(vec![y], spec)).unwrap();
        let t = out.table.as_ref().unwrap();
        assert!(at(t, "Z.Bench (within)").is_none() && at(t, "Z.Bench (overall)").is_some(), "{:?}", t.headers);
        assert!(out.notes[0].contains("Z-score method"), "{:?}", out.notes);
    }

    #[test]
    fn johnson_capability_names_the_family_and_draws_the_curve() {
        let mut p = Project::new();
        let book = p.add_workbook("johnson");
        let mut s: u64 = 5;
        let v: Vec<f64> = (0..120)
            .map(|_| {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let u = ((s >> 11) as f64 + 0.5) / (1u64 << 53) as f64;
                u * u
            })
            .collect();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
        let spec = CapabilitySpec { usl: Some(0.9), model: CapModel::Johnson, ..Default::default() };
        let out = p.analyze(&request(vec![y], spec)).unwrap();
        assert!(out.notes[0].contains("Johnson S"), "{:?}", out.notes);
        let cols = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        assert_eq!(cols[1].1, "Fitted Johnson");
    }

    /// The fitted curve of a capability graph: X and count.
    fn curve(values: Vec<f64>, spec: CapabilitySpec) -> (Vec<f64>, Vec<f64>) {
        let mut p = Project::new();
        let book = p.add_workbook("curve");
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(values)).unwrap();
        let out = p.analyze(&request(vec![y], spec)).unwrap();
        let line = &p.graph(out.new_graph.unwrap()).unwrap().layers[0].plots[1];
        let of = |id| p.column(id).unwrap().numeric().unwrap().to_vec();
        (of(line.x.unwrap()), of(line.y))
    }

    #[test]
    fn the_curve_of_a_box_cox_model_does_not_depend_on_the_unit() {
        // T760: counts have no unit, so the curve of parts near 50000 is that of parts near 1.
        let base = [0.93, 1.02, 0.98, 1.05, 0.96, 1.01, 1.08, 0.99, 1.03, 0.95, 1.0, 1.04, 0.97, 1.06];
        for lambda in [-20.0, -5.0, -3.0, 0.5, 5.0, 20.0] {
            let at = |unit: f64| {
                let spec = CapabilitySpec {
                    lsl: Some(0.85 * unit),
                    usl: Some(1.2 * unit),
                    model: CapModel::BoxCox,
                    options: CapOptions { lambda: Some(lambda), ..Default::default() },
                    ..Default::default()
                };
                curve(base.iter().map(|v| v * unit).collect(), spec)
            };
            let (x, want) = at(1.0);
            // The area over the bin width is the number of values times the share of the model between the ends (13 %
            // lie above for lambda -20).
            let area = want.iter().sum::<f64>() * (x[1] - x[0]) / (0.15 / 5.0);
            let options = CapOptions { lambda: Some(lambda), ..Default::default() };
            let c = capability_with(&base, Some(x[0]), Some(x[200]), 1, CapModel::BoxCox, options).unwrap();
            let inside = 14.0 * (1.0 - c.expected_overall.total / 1e6);
            assert!((area - inside).abs() < 0.05, "lambda {lambda}: area {area} instead of {inside}");
            let top = want.iter().copied().fold(0.0, f64::max);
            for unit in [5e4, 1e-6, 1e12, 1e-12] {
                for (got, want) in at(unit).1.iter().zip(&want) {
                    assert!((got - want).abs() <= 1e-9 * top, "lambda {lambda}, unit {unit}: {got}, {want}");
                }
            }
        }
    }

    #[test]
    fn the_curve_is_empty_where_the_density_is_infinite() {
        // T760: lambda 0.5 has a density without a bound at 0, where this curve starts.
        let spec = CapabilitySpec {
            lsl: Some(0.0),
            usl: Some(12.0),
            model: CapModel::BoxCox,
            options: CapOptions { lambda: Some(0.5), ..Default::default() },
            ..Default::default()
        };
        let (x, y) = curve(vec![4.0, 5.0, 3.0, 6.0, 8.0, 2.0, 5.5], spec);
        assert_eq!(x[0], 0.0);
        assert!(y[0].is_nan() && y[1..].iter().all(|v| v.is_finite() && *v >= 0.0), "{y:?}");
    }

    #[test]
    fn normal_and_weibull_capability_with_a_histogram() {
        let mut p = Project::new();
        let book = p.add_workbook("cap");
        let y = p
            .add_column(
                book,
                0,
                Designation::Y,
                ColumnData::numeric(vec![10.0, 12.0, 11.0, f64::NAN, 13.0, 12.0, 14.0]),
            )
            .unwrap();
        let spec = CapabilitySpec { lsl: Some(5.0), usl: Some(20.0), ..Default::default() };
        let out = p.analyze(&request(vec![y], spec)).unwrap();
        let t = out.table.as_ref().unwrap();
        assert_eq!(t.rows[0].1[0], 6.0, "the missing value is left out");
        let sw = t.rows[0].1[3];
        assert!((sw - 1.6 / 1.128).abs() < 1e-12);
        assert!((t.rows[0].1[7] - 7.0 / (3.0 * sw)).abs() < 1e-12);
        let cols = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        assert_eq!(
            (cols[0].0.as_str(), cols[0].1.as_str()),
            ("Bin center", "Count"),
            "the graph draws its own columns"
        );
        assert_eq!(cols[1].1, "Fitted normal");
        assert_eq!((cols[2].0.as_str(), cols[3].1.as_str()), ("LSL X", "USL"));

        let spec = CapabilitySpec { usl: Some(30.0), model: CapModel::Weibull, graph: false, ..Default::default() };
        let out = p.analyze(&request(vec![y], spec)).unwrap();
        let t = out.table.as_ref().unwrap();
        assert!(t.rows[0].1[7].is_nan() && t.rows[0].1[11] > 1.0, "{:?}", t.rows[0].1);
        assert!(out.new_graph.is_none());
        assert!(p.analyze(&request(vec![y], CapabilitySpec::default())).is_err(), "no limits");

        // T523: the pooled within deviation of subgroups of 2 (10, 12 | 11, 13 | 12, 14): each subgroup's SS is 2,
        // so s_p = sqrt(6 / 3) with 3 degrees of freedom, over c4(4).
        let spec = CapabilitySpec {
            lsl: Some(5.0),
            usl: Some(20.0),
            subgroup: 2,
            options: CapOptions { within: WithinSigma::Pooled, ..Default::default() },
            graph: false,
            ..Default::default()
        };
        let out = p.analyze(&request(vec![y], spec)).unwrap();
        let r = &out.table.as_ref().unwrap().rows[0].1;
        assert!((r[3] - 2f64.sqrt() / calc::capability::c4(4.0)).abs() < 1e-12, "{r:?}");
        assert_eq!(r[27], 3.0, "the within degrees of freedom");
        assert!(out.notes[0].contains("pooled deviation of subgroups of 2"), "{:?}", out.notes);
        let one = CapabilitySpec { subgroup: 1, ..spec };
        assert!(p.analyze(&request(vec![y], one)).is_err(), "pooled needs subgroups");
        // T525: one-sided lower bounds; the upper columns are empty and the bound lies above the two-sided end.
        let lower = CapabilitySpec { options: CapOptions { one_sided: true, ..spec.options }, ..spec };
        let out = p.analyze(&request(vec![y], lower)).unwrap();
        let b = &out.table.as_ref().unwrap().rows[0].1;
        assert!(b[24].is_nan() && b[29].is_nan() && b[31].is_nan(), "{b:?}");
        assert!(b[28] > r[28] && b[28] < b[4], "the bound is tighter than the two-sided end: {b:?}");
        assert!(out.notes.iter().any(|n| n.contains("bounds (one-sided")), "{:?}", out.notes);

        // Box-Cox with lambda 1 and a target: the normal indices, and Cpm.
        let spec = CapabilitySpec {
            lsl: Some(5.0),
            usl: Some(20.0),
            model: CapModel::BoxCox,
            options: CapOptions { lambda: Some(1.0), target: Some(12.0), ..Default::default() },
            ..Default::default()
        };
        let out = p.analyze(&request(vec![y], spec)).unwrap();
        let t = out.table.as_ref().unwrap();
        assert!((t.rows[0].1[7] - 7.0 / (3.0 * sw)).abs() < 1e-9 && t.rows[0].1[22] == 1.0, "{:?}", t.rows[0].1);
        assert!(t.rows[0].1[21] > 0.0 && out.notes[0].contains("Box-Cox lambda 1 (given)"), "{:?}", out.notes);
        let cols = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        assert_eq!(cols[1].1, "Fitted Box-Cox");
        let r = &t.rows[0].1;
        assert!(r[23] < r[8] && r[8] < r[24] && r[25] < r[11] && r[11] < r[26], "the intervals hold Pp and Ppk: {r:?}");
        assert!(out.notes.iter().any(|n| n.starts_with("95 % intervals")), "{:?}", out.notes);
        // T522, T775: the within indices' intervals hold them; 5 moving ranges are 5 degrees of freedom.
        assert!(r[28] < r[4] && r[4] < r[29] && r[30] < r[7] && r[7] < r[31], "the intervals hold Cp and Cpk: {r:?}");
        assert!(r[32] < r[21] && r[21] < r[33], "the interval holds Cpm: {r:?}");
        assert_eq!(r[27], 5.0, "within df");
    }
}
