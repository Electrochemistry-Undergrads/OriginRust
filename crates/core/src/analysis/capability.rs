//! Statistics > Process Capability as a tool of `Project::analyze` (T365; Origin 2027's Quality improvement apps
//! add nonnormal capability, and Argos has no Origin 2016 capability window to copy, so the layout is Argos's own).
//! The numerics are in `argos_calc::capability`; `docs/spec/statistics.md` section 36 says what is computed and
//! written.
//!
//! Every chosen column is a process of its own, in row order with missing values left out.

use super::dist::{GraphPlot, Output, XyGraph};
use super::statistics::num;
use super::*;
use crate::graph::{PlotKind, ScaleKind};
pub use calc::capability::{CapModel, WithinSigma};
use calc::capability::{CapOptions, capability_grouped, capability_with, fitted_density};

/// What [`Tool::Capability`] does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CapabilitySpec {
    pub lsl: Option<f64>,
    pub usl: Option<f64>,
    /// 1 for individual values (moving ranges), else the subgroup size (2 to 10).
    pub subgroup: usize,
    pub model: CapModel,
    pub graph: bool,
    /// Box-Cox: this lambda instead of the maximum-likelihood one (T419).
    pub lambda: Option<f64>,
    /// The target for Cpm (T419).
    pub target: Option<f64>,
    /// The confidence level of the Pp and Ppk intervals (T425).
    pub confidence: f64,
    /// The within standard deviation: subgroup ranges (moving ranges for 1) or the pooled deviation (T523).
    pub within: WithinSigma,
    /// Lower confidence bounds only (T525): the "lower" columns hold one-sided bounds, the "upper" ones are empty.
    pub one_sided: bool,
    /// The last chosen column holds subgroup IDs (T587): consecutive rows with the same ID form a subgroup, of any
    /// size; `subgroup` is then not used.
    pub subgroup_column: bool,
}

impl Default for CapabilitySpec {
    fn default() -> Self {
        CapabilitySpec {
            lsl: None,
            usl: None,
            subgroup: 1,
            model: CapModel::Normal,
            graph: true,
            lambda: None,
            target: None,
            confidence: 0.95,
            within: WithinSigma::Ranges,
            one_sided: false,
            subgroup_column: false,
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

pub(super) fn run(
    spec: &CapabilitySpec,
    inputs: &[Input<'_>],
    ids: Option<&[Option<String>]>,
) -> Result<Output, AnalysisError> {
    if spec.subgroup_column && ids.is_none() {
        return Err(AnalysisError::BadOption("choose the data column(s), then the subgroup ID column".into()));
    }
    let mut table = ResultTable::new(&HEADERS);
    let mut notes = Vec::new();
    let mut on_sheet = Vec::new();
    let mut graphs = Vec::new();
    for input in inputs {
        let options = CapOptions {
            lambda: spec.lambda,
            target: spec.target,
            confidence: spec.confidence,
            within: spec.within,
            one_sided: spec.one_sided,
        };
        let c = match ids {
            Some(ids) => {
                let (values, sizes) = grouped_values(input, ids);
                capability_grouped(&values, spec.lsl, spec.usl, &sizes, spec.model, options)
            }
            None => capability_with(input.ys(), spec.lsl, spec.usl, spec.subgroup, spec.model, options),
        }
        .map_err(|e| AnalysisError::BadOption(format!("{}: {e}", input.label)))?;
        let values = vec![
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
        ];
        let mut units = vec![String::new(); values.len()];
        for u in &mut units[1..4] {
            u.clone_from(&input.units);
        }
        table.push_row(input.label.clone(), values, units);
        notes.push(match spec.model {
            CapModel::Normal => format!(
                "{}: {} values, mean {}, within sigma {} ({}), overall sigma {}; Cpk {}, Ppk {}; expected {} PPM outside (overall).",
                input.label,
                c.n,
                num(c.mean),
                num(c.sd_within),
                if spec.subgroup_column {
                    format!(
                        "{} of the subgroups of the ID column",
                        match spec.within {
                            WithinSigma::Pooled => "pooled deviation",
                            WithinSigma::Sbar => "weighted S / c4",
                            WithinSigma::Ranges => "weighted R / d2",
                        }
                    )
                } else if spec.within == WithinSigma::Sbar {
                    format!("S bar / c4 of subgroups of {}", spec.subgroup)
                } else if spec.within == WithinSigma::Pooled {
                    format!("pooled deviation of subgroups of {} over c4", spec.subgroup)
                } else if spec.subgroup == 1 {
                    "moving range of 2".to_string()
                } else {
                    format!("R bar / d2 of subgroups of {}", spec.subgroup)
                },
                num(c.sd_overall),
                num(c.cpk),
                num(c.ppk),
                num(c.expected_overall.total)
            ),
            CapModel::BoxCox => format!(
                "{}: {} values, Box-Cox lambda {} ({}); on that scale mean {}, within sigma {} ({}), overall sigma {}; Cpk {}, Ppk {}; expected {} PPM outside (overall).",
                input.label,
                c.n,
                num(c.lambda),
                if spec.lambda.is_some() { "given" } else { "maximum likelihood" },
                num(c.mean),
                num(c.sd_within),
                if spec.subgroup_column {
                    format!(
                        "{} of the subgroups of the ID column",
                        match spec.within {
                            WithinSigma::Pooled => "pooled deviation",
                            WithinSigma::Sbar => "weighted S / c4",
                            WithinSigma::Ranges => "weighted R / d2",
                        }
                    )
                } else if spec.within == WithinSigma::Sbar {
                    format!("S bar / c4 of subgroups of {}", spec.subgroup)
                } else if spec.within == WithinSigma::Pooled {
                    format!("pooled deviation of subgroups of {} over c4", spec.subgroup)
                } else if spec.subgroup == 1 {
                    "moving range of 2".to_string()
                } else {
                    format!("R bar / d2 of subgroups of {}", spec.subgroup)
                },
                num(c.sd_overall),
                num(c.cpk),
                num(c.ppk),
                num(c.expected_overall.total)
            ),
            CapModel::Johnson => {
                let f = c.johnson.expect("a Johnson fit");
                format!(
                    "{}: {} values, Johnson {} (z {}): gamma {}, eta {}, epsilon {}{}; transformed values' Anderson-Darling p {}; on that scale Cpk {}, Ppk {}; expected {} PPM outside (overall).",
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
                    num(c.cpk),
                    num(c.ppk),
                    num(c.expected_overall.total)
                )
            }
            model => format!(
                "{}: {} values, {} fit ({}, {}); percentile method Pp {}, Ppk {}; expected {} PPM outside.",
                input.label,
                c.n,
                model.name(),
                num(c.params[0]),
                num(c.params[1]),
                num(c.pp),
                num(c.ppk),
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
            let top = counts.iter().copied().fold(0.0, f64::max);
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
            on_sheet.push(column_of("Curve X", &label, Designation::X, xs));
            on_sheet.push(column_of(&format!("Fitted {}", spec.model.name()), &label, Designation::Y, ys));
            plots.push(GraphPlot {
                x: x2,
                y: x2 + 1,
                kind: PlotKind::Line,
                label: format!("Fitted {}", spec.model.name()),
                line_of: Some(0),
            });
            for (name, limit) in [("LSL", spec.lsl), ("USL", spec.usl)] {
                let Some(l) = limit else { continue };
                let x3 = on_sheet.len();
                on_sheet.push(column_of(&format!("{name} X"), &label, Designation::X, vec![l, l]));
                on_sheet.push(column_of(name, &label, Designation::Y, vec![0.0, top * 1.1]));
                plots.push(GraphPlot {
                    x: x3,
                    y: x3 + 1,
                    kind: PlotKind::Line,
                    label: format!("{name} = {}", num(l)),
                    line_of: Some(0),
                });
            }
            graphs.push(XyGraph {
                plots,
                x_scale: ScaleKind::Linear,
                y_scale: ScaleKind::Linear,
                x_title: input.name.clone(),
                y_title: "Count".into(),
                look: Default::default(),
            });
        }
    }
    notes.push(match spec.model {
        CapModel::BoxCox => {
            "Box-Cox: the values and limits are transformed by (x^lambda - 1) / lambda (ln x for lambda 0) and Cp, Cpk, Pp and Ppk are the normal ones on that scale (a limit at or below 0 without a transform is left out).".to_string()
        }
        CapModel::Johnson => {
            "Johnson: of Slifker and Shapiro's percentile fits (SB, SL, SU) at z = 0.25 to 1.25, the one whose transformed values are most normal by Anderson-Darling; values and limits are transformed and Cp, Cpk, Pp and Ppk are the normal ones on that scale (a limit outside the family's range is left out).".to_string()
        }
        CapModel::Normal => {
            "Cp = (USL - LSL) / 6 s, CPL = (mean - LSL) / 3 s, CPU = (USL - mean) / 3 s with the within s; Pp, PPL, PPU and Ppk the same with the overall s.".to_string()
        }
        _ => "Percentile method: Pp = (USL - LSL) / (x99.865 - x0.135), PPL = (median - LSL) / (median - x0.135), PPU = (USL - median) / (x99.865 - median); within indices are not defined.".to_string(),
    });
    if matches!(spec.model, CapModel::Normal | CapModel::BoxCox | CapModel::Johnson) {
        notes.push(format!(
            "{} % {}: Pp from the chi-square distribution of the overall s (n - 1 df), Ppk by Bissell's approximation; Cp and Cpk the same with the within s and its degrees of freedom ({}){}{}.",
            num(100.0 * spec.confidence),
            if spec.one_sided { "lower bounds (one-sided; the upper columns are empty)" } else { "intervals" },
            if spec.within == WithinSigma::Pooled {
                "pooled: sum (n_i - 1)"
            } else if spec.within == WithinSigma::Sbar {
                "S bar: sum c4^2 / (2 (1 - c4^2))"
            } else if spec.subgroup_column {
                "subgroups of the ID column: sum d2^2 / (2 d3^2)"
            } else if spec.subgroup == 1 {
                "moving ranges: r^2 d2^2 / (2 d3^2 (r + 2 (r - 1) rho)), r = n - 1 ranges"
            } else {
                "k complete subgroups: k d2^2 / (2 d3^2)"
            },
            if spec.target.is_some() { "; Cpm by Boyles's chi-square" } else { "" },
            match spec.model {
                CapModel::BoxCox => ", on the Box-Cox scale",
                CapModel::Johnson => ", on the Johnson scale",
                _ => "",
            }
        ));
    }
    if spec.target.is_some() {
        notes.push(match spec.model {
            CapModel::Lognormal | CapModel::Weibull => "Cpm is not defined for the percentile method.".to_string(),
            _ => "Cpm = (USL - LSL) / 6 sqrt(s^2 + (mean - target)^2) with the overall s (both limits needed)."
                .to_string(),
        });
    }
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
        let pooled = CapabilitySpec { within: WithinSigma::Pooled, ..spec };
        assert!(p.analyze(&request(vec![y, g], pooled)).is_ok());
        // Only an ID column: refused.
        assert!(p.analyze(&request(vec![g], spec)).is_err());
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
                    lambda: Some(lambda),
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
            lambda: Some(0.5),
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
        assert!((sw - 1.6 / std::f64::consts::FRAC_2_SQRT_PI).abs() < 1e-6);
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
            within: WithinSigma::Pooled,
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
        let lower = CapabilitySpec { one_sided: true, ..spec };
        let out = p.analyze(&request(vec![y], lower)).unwrap();
        let b = &out.table.as_ref().unwrap().rows[0].1;
        assert!(b[24].is_nan() && b[29].is_nan() && b[31].is_nan(), "{b:?}");
        assert!(b[28] > r[28] && b[28] < b[4], "the bound is tighter than the two-sided end: {b:?}");
        assert!(out.notes.iter().any(|n| n.contains("lower bounds (one-sided")), "{:?}", out.notes);

        // Box-Cox with lambda 1 and a target: the normal indices, and Cpm.
        let spec = CapabilitySpec {
            lsl: Some(5.0),
            usl: Some(20.0),
            model: CapModel::BoxCox,
            lambda: Some(1.0),
            target: Some(12.0),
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
        // T522: the within indices' intervals hold them; the within degrees of freedom are about 0.6 (n - 1).
        assert!(r[28] < r[4] && r[4] < r[29] && r[30] < r[7] && r[7] < r[31], "the intervals hold Cp and Cpk: {r:?}");
        assert!(r[32] < r[21] && r[21] < r[33], "the interval holds Cpm: {r:?}");
        assert!(r[27] > 0.5 * (r[0] - 1.0) && r[27] < 0.7 * (r[0] - 1.0), "within df {}", r[27]);
    }
}
