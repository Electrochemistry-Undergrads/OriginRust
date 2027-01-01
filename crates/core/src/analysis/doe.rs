//! Statistics > Design of Experiments: Two-Level Factorial Design and Factorial Effects as tools of
//! `Project::analyze` (T380; the base of Origin 2027's two-level split-plot designs, not in Origin 2016, so the layout
//! is Argos's own). The numerics are in `argos_calc::doe`; `docs/spec/statistics.md` section 45 says what is computed
//! and written.

use super::dist::{GraphPlot, Output, XyGraph};
use super::statistics::num;
use super::*;
use crate::graph::{PlotKind, ScaleKind};
use calc::doe::{Effects, design, effects, half_normal, letter, split_plot_design, split_plot_effects};
use calc::mixture::{MixtureKind, MixtureOptions, mixture_design};

/// What [`Tool::FactorialDesign`] makes (it reads no data; the results go next to the chosen sheet).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FactorialDesignSpec {
    pub factors: usize,
    /// `p` of a `2^(k-p)` fraction (0: full design).
    pub fraction: usize,
    pub replicates: usize,
    pub center_points: usize,
    pub randomize: bool,
    pub seed: u64,
}

impl Default for FactorialDesignSpec {
    fn default() -> Self {
        FactorialDesignSpec { factors: 3, fraction: 0, replicates: 1, center_points: 0, randomize: true, seed: 1 }
    }
}

/// What [`Tool::FactorialEffects`] does: the chosen columns are the factors, then the response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FactorialEffectsSpec {
    pub graph: bool,
    /// Also a half-normal plot of the effects (T380), after the graph of the effects.
    pub half_normal: bool,
}

impl Default for FactorialEffectsSpec {
    fn default() -> Self {
        FactorialEffectsSpec { graph: true, half_normal: false }
    }
}

/// What [`Tool::SplitPlotDesign`] makes (it reads no data; the results go next to the chosen sheet).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitPlotDesignSpec {
    pub whole_plot_factors: usize,
    pub subplot_factors: usize,
    /// Replicates of the whole plots.
    pub replicates: usize,
    pub randomize: bool,
    pub seed: u64,
}

impl Default for SplitPlotDesignSpec {
    fn default() -> Self {
        SplitPlotDesignSpec { whole_plot_factors: 1, subplot_factors: 2, replicates: 2, randomize: true, seed: 1 }
    }
}

/// What [`Tool::SplitPlotEffects`] does: the chosen columns are the whole plot, the factors (whole-plot factors
/// first), then the response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitPlotEffectsSpec {
    pub whole_plot_factors: usize,
    pub graph: bool,
}

impl Default for SplitPlotEffectsSpec {
    fn default() -> Self {
        SplitPlotEffectsSpec { whole_plot_factors: 1, graph: true }
    }
}

fn column_of(name: &str, designation: Designation, values: Vec<f64>) -> SheetColumn {
    SheetColumn {
        designation,
        long_name: name.to_string(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::numeric(values),
    }
}

pub(super) fn run_design(spec: &FactorialDesignSpec) -> Result<Output, AnalysisError> {
    let d = design(spec.factors, spec.fraction, spec.replicates, spec.center_points, spec.randomize, spec.seed)
        .map_err(|e| AnalysisError::BadOption(e.to_string()))?;
    let n = d.runs.len();
    let mut table = ResultTable::new(&["Factors", "Fraction p", "Runs", "Resolution"]);
    let label = if spec.fraction == 0 {
        format!("2^{} full factorial", spec.factors)
    } else {
        format!("2^({}-{}) fractional factorial", spec.factors, spec.fraction)
    };
    table.push_row(
        label.clone(),
        vec![spec.factors as f64, spec.fraction as f64, n as f64, d.resolution.map_or(f64::NAN, |r| r as f64)],
        vec![String::new(); 4],
    );
    let mut notes = vec![format!(
        "{label}: {n} runs ({} replicate(s), {} centre point(s)){}; {}.",
        spec.replicates,
        spec.center_points,
        match d.resolution {
            Some(r) => format!(", resolution {r}, generators {}", d.generator_text.join(", ")),
            None => String::new(),
        },
        if spec.randomize { format!("run order shuffled with seed {}", spec.seed) } else { "standard order".into() }
    )];
    notes.push(
        "Levels are coded -1 (low) and +1 (high), 0 at centre points; replace them with real settings as needed."
            .into(),
    );
    let mut on_sheet = vec![
        column_of("Run order", Designation::X, (1..=n).map(|i| i as f64).collect()),
        column_of("Standard order", Designation::Y, d.standard.iter().map(|s| *s as f64).collect()),
    ];
    for j in 0..spec.factors {
        on_sheet.push(column_of(&letter(j).to_string(), Designation::Y, d.runs.iter().map(|r| r[j]).collect()));
    }
    on_sheet.push(column_of("Response", Designation::Y, vec![f64::NAN; n]));
    Ok(Output { table: Some(table), on_sheet, notes, graph: None, more_graphs: Vec::new() })
}

/// Statistics > Design of Experiments > Mixture Design (T386): the design in a new sheet (run and
/// standard order, total, point type, the amounts of the components A, B, ... and an empty response).
pub(super) fn run_mixture(spec: &MixtureOptions) -> Result<Output, AnalysisError> {
    let d = mixture_design(spec).map_err(|e| AnalysisError::BadOption(e.to_string()))?;
    let n = d.runs.len();
    let q = spec.components;
    let label = match spec.kind {
        MixtureKind::SimplexLattice => format!("{{{q}, {}}} simplex lattice", spec.degree),
        MixtureKind::SimplexCentroid => format!("{q}-component simplex centroid"),
    };
    let mut table = ResultTable::new(&["Components", "Blends", "Totals", "Replicates", "Runs"]);
    table.push_row(
        label.clone(),
        vec![q as f64, d.blend_count as f64, spec.totals.len() as f64, spec.replicates as f64, n as f64],
        vec![String::new(); 5],
    );
    let totals: Vec<String> = spec.totals.iter().map(|t| t.to_string()).collect();
    let extra = match (spec.axial, spec.centroid) {
        (true, true) => " with axial check blends and the overall centroid",
        (true, false) => " with axial check blends",
        (false, true) => " with the overall centroid",
        (false, false) => "",
    };
    let mut notes = vec![format!(
        "{label}{extra}: {} blends, total{} {}, {} replicate(s), {n} runs; {}.",
        d.blend_count,
        if totals.len() == 1 { "" } else { "s" },
        totals.join(", "),
        spec.replicates,
        if spec.randomize { format!("run order shuffled with seed {}", spec.seed) } else { "standard order".into() }
    )];
    if spec.lower.iter().any(|l| *l > 0.0) {
        let bounds: Vec<String> = spec.lower.iter().enumerate().map(|(i, l)| format!("{} >= {l}", letter(i))).collect();
        notes.push(format!("Lower bounds {} (the blends are pseudo-components).", bounds.join(", ")));
    }
    let mut on_sheet = vec![
        column_of("Run order", Designation::X, (1..=n).map(|i| i as f64).collect()),
        column_of("Standard order", Designation::Y, d.standard.iter().map(|s| *s as f64).collect()),
        column_of("Total", Designation::Y, d.total.clone()),
        SheetColumn {
            designation: Designation::Label,
            long_name: "Point type".into(),
            units: String::new(),
            comments: String::new(),
            data: ColumnData::text(d.point_type.clone()),
        },
    ];
    for j in 0..q {
        on_sheet.push(column_of(&letter(j).to_string(), Designation::Y, d.runs.iter().map(|r| r[j]).collect()));
    }
    on_sheet.push(column_of("Response", Designation::Y, vec![f64::NAN; n]));
    Ok(Output { table: Some(table), on_sheet, notes, graph: None, more_graphs: Vec::new() })
}

pub(super) fn run_effects(
    spec: &FactorialEffectsSpec,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<Output, AnalysisError> {
    if columns.len() < 2 {
        return Err(AnalysisError::BadOption(
            "factorial effects need the factor column(s) first and the response column last".into(),
        ));
    }
    let column = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id));
    let read = |c: &Column| -> Result<Vec<f64>, AnalysisError> {
        sheet.values_of(c).map(|v| v.into_owned()).ok_or_else(|| AnalysisError::NotNumeric(c.short_name.clone()))
    };
    let (y_id, x_ids) = columns.split_last().expect("two columns");
    let yc = column(*y_id)?;
    let y_all = read(yc)?;
    let xcs: Vec<&Column> = x_ids.iter().map(|id| column(*id)).collect::<Result<_, _>>()?;
    let x_all: Vec<Vec<f64>> = xcs.iter().map(|c| read(c)).collect::<Result<_, _>>()?;
    let n = x_all.iter().map(Vec::len).chain([y_all.len()]).max().unwrap_or(0);
    if n == 0 {
        return Err(AnalysisError::Empty(yc.short_name.clone()));
    }
    let (first, last) = resolve_rows(rows, &yc.short_name, &[], n)?;
    let mut x = Vec::new();
    let mut y = Vec::new();
    for r in first..=last {
        let row: Vec<f64> = x_all.iter().map(|c| c.get(r).copied().unwrap_or(f64::NAN)).collect();
        let v = y_all.get(r).copied().unwrap_or(f64::NAN);
        if v.is_finite() && row.iter().all(|a| a.is_finite()) {
            x.push(row);
            y.push(v);
        }
    }
    if y.is_empty() {
        return Err(AnalysisError::BadOption("no row has every factor and the response".into()));
    }
    let e = effects(&x, &y).map_err(|e| AnalysisError::BadOption(e.to_string()))?;
    // Term letters are factor positions; name them by the factor columns.
    let names: Vec<String> = xcs.iter().map(|c| column_label(c)).collect();
    let term_name = |t: &str| -> String {
        t.chars().map(|ch| names[(ch as u8 - b'A') as usize].clone()).collect::<Vec<_>>().join(" x ")
    };
    let mut table = ResultTable::new(&["Coefficient", "Effect", "SE of effect", "t", "Prob>|t|", "Active (Lenth)"]);
    table.push_row(
        "Intercept".into(),
        vec![e.intercept, f64::NAN, f64::NAN, f64::NAN, f64::NAN, f64::NAN],
        vec![String::new(); 6],
    );
    for f in &e.effects {
        let active = if f.effect.abs() > e.margin { 1.0 } else { 0.0 };
        table.push_row(
            term_name(&f.term),
            vec![f.coefficient, f.effect, f.se, f.t, f.p, active],
            vec![String::new(); 6],
        );
    }
    let mut notes = vec![format!(
        "{} runs, {} term(s), {} residual df; Lenth PSE {}, margin of error {}{}.",
        y.len(),
        e.effects.len(),
        e.df,
        num(e.pse),
        num(e.margin),
        if e.df > 0 {
            format!(", residual mean square {}", num(e.mse))
        } else {
            " (no error estimate: judge effects by Lenth's margin)".into()
        }
    )];
    if !e.aliased.is_empty() {
        let al: Vec<String> = e.aliased.iter().map(|(a, b)| format!("{} = {}", term_name(a), term_name(b))).collect();
        notes.push(format!("Aliased terms left out: {}.", al.join(", ")));
    }
    let mut sheet_cols = vec![SheetColumn {
        designation: Designation::Label,
        long_name: "Term".into(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(table.rows.iter().map(|(l, _)| l.clone()).collect()),
    }];
    for (i, h) in table.headers.iter().enumerate() {
        sheet_cols.push(column_of(h, Designation::Y, table.rows.iter().map(|(_, v)| v[i]).collect()));
    }
    let shift = sheet_cols.len();
    let m = e.effects.len();
    let mut on_sheet = vec![
        column_of("Term index", Designation::X, (1..=m).map(|i| i as f64).collect()),
        column_of("|Effect|", Designation::Y, e.effects.iter().map(|f| f.effect.abs()).collect()),
        column_of("Margin X", Designation::X, vec![0.5, m as f64 + 0.5]),
        column_of("Lenth margin of error", Designation::Y, vec![e.margin, e.margin]),
    ];
    let mut more_graphs = Vec::new();
    if spec.half_normal {
        if m >= 3 {
            let (columns, graph) = half_normal_plot(&e, &term_name, on_sheet.len());
            on_sheet.extend(columns);
            more_graphs.push(graph);
        } else {
            notes.push("A half-normal plot needs at least 3 effects.".into());
        }
    }
    let graph = spec.graph.then(|| XyGraph {
        plots: vec![
            GraphPlot { x: 0, y: 1, kind: PlotKind::Column, label: "|Effect|".into(), line_of: None },
            GraphPlot {
                x: 2,
                y: 3,
                kind: PlotKind::Line,
                label: format!("Margin of error {}", num(e.margin)),
                line_of: None,
            },
        ],
        x_scale: ScaleKind::Linear,
        y_scale: ScaleKind::Linear,
        x_title: "Term (row order of the table)".into(),
        y_title: "|Effect|".into(),
        look: Default::default(),
    });
    sheet_cols.extend(on_sheet);
    Ok(Output { table: Some(table), on_sheet: sheet_cols, notes, graph, more_graphs }.shift_graphs(shift))
}

/// The half-normal plot of the effects (T380): the absolute effects against their half-normal quantiles, the
/// active ones (beyond Lenth's margin) named, and the line through zero with the slope of Lenth's pseudo standard
/// error. `at` is the position of the first of its columns among the plotted columns of the result sheet.
fn half_normal_plot(e: &Effects, term_name: &dyn Fn(&str) -> String, at: usize) -> (Vec<SheetColumn>, XyGraph) {
    let order = half_normal(&e.effects);
    let z_max = order.last().map_or(0.0, |(_, z)| *z);
    let absolute: Vec<f64> = order.iter().map(|(k, _)| e.effects[*k].effect.abs()).collect();
    let quantiles: Vec<f64> = order.iter().map(|(_, z)| *z).collect();
    let names: Vec<String> = order
        .iter()
        .map(|(k, _)| {
            let f = &e.effects[*k];
            if f.effect.abs() > e.margin { term_name(&f.term) } else { String::new() }
        })
        .collect();
    let mut columns = vec![
        column_of("Absolute effect", Designation::X, absolute),
        column_of("Half-normal quantile", Designation::Y, quantiles),
        SheetColumn {
            designation: Designation::Label,
            long_name: "Effect name".into(),
            units: String::new(),
            comments: String::new(),
            data: ColumnData::text(names),
        },
    ];
    let mut plots =
        vec![GraphPlot { x: at, y: at + 1, kind: PlotKind::Scatter, label: "Effects".into(), line_of: None }];
    let pse = e.pse;
    if pse.is_finite() && pse > 0.0 {
        columns.push(column_of("PSE line X", Designation::X, vec![0.0, pse * z_max]));
        columns.push(column_of("PSE line", Designation::Y, vec![0.0, z_max]));
        plots.push(GraphPlot {
            x: at + 3,
            y: at + 4,
            kind: PlotKind::Line,
            label: format!("Lenth PSE {}", num(pse)),
            line_of: None,
        });
    }
    let look = super::dist::Look {
        labels: vec![(0, at + 2, crate::color::Color::BLACK)],
        y_min: Some(0.0),
        ..Default::default()
    };
    let graph = XyGraph {
        plots,
        x_scale: ScaleKind::Linear,
        y_scale: ScaleKind::Linear,
        x_title: "|Effect|".into(),
        y_title: "Half-normal quantile".into(),
        look,
    };
    (columns, graph)
}

pub(super) fn run_split_design(spec: &SplitPlotDesignSpec) -> Result<Output, AnalysisError> {
    let d =
        split_plot_design(spec.whole_plot_factors, spec.subplot_factors, spec.replicates, spec.randomize, spec.seed)
            .map_err(|e| AnalysisError::BadOption(e.to_string()))?;
    let n = d.runs.len();
    let plots = d.plot.last().copied().unwrap_or(0);
    let k = spec.whole_plot_factors + spec.subplot_factors;
    let mut table = ResultTable::new(&["Whole-plot factors", "Subplot factors", "Whole plots", "Runs"]);
    table.push_row(
        "Split-plot design".into(),
        vec![spec.whole_plot_factors as f64, spec.subplot_factors as f64, plots as f64, n as f64],
        vec![String::new(); 4],
    );
    let wp_names: String = (0..spec.whole_plot_factors).map(letter).collect();
    let notes = vec![
        format!(
            "Split-plot design: hard-to-change factor(s) {wp_names} set once per whole plot ({plots} whole plots, {} replicate(s)), {} subplot runs in each; {n} runs; {}.",
            spec.replicates,
            n / plots.max(1),
            if spec.randomize {
                format!("plots and subplots shuffled with seed {}", spec.seed)
            } else {
                "standard order".into()
            }
        ),
        "Levels are coded -1 and +1; analyse with Split-Plot Effects (whole plot, factors, response).".into(),
    ];
    let mut on_sheet = vec![
        column_of("Run order", Designation::X, (1..=n).map(|i| i as f64).collect()),
        column_of("Whole plot", Designation::Y, d.plot.iter().map(|p| *p as f64).collect()),
    ];
    for j in 0..k {
        on_sheet.push(column_of(&letter(j).to_string(), Designation::Y, d.runs.iter().map(|r| r[j]).collect()));
    }
    on_sheet.push(column_of("Response", Designation::Y, vec![f64::NAN; n]));
    Ok(Output { table: Some(table), on_sheet, notes, graph: None, more_graphs: Vec::new() })
}

pub(super) fn run_split_effects(
    spec: &SplitPlotEffectsSpec,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<Output, AnalysisError> {
    if columns.len() < 4 {
        return Err(AnalysisError::BadOption(
            "split-plot effects need the whole-plot column, the factor columns (whole-plot factors first) and the response".into(),
        ));
    }
    let column = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id));
    let read = |c: &Column| -> Result<Vec<f64>, AnalysisError> {
        sheet.values_of(c).map(|v| v.into_owned()).ok_or_else(|| AnalysisError::NotNumeric(c.short_name.clone()))
    };
    let pc = column(columns[0])?;
    let (y_id, x_ids) = columns[1..].split_last().expect("factors and response");
    let yc = column(*y_id)?;
    let plot_all = read(pc)?;
    let y_all = read(yc)?;
    let xcs: Vec<&Column> = x_ids.iter().map(|id| column(*id)).collect::<Result<_, _>>()?;
    let x_all: Vec<Vec<f64>> = xcs.iter().map(|c| read(c)).collect::<Result<_, _>>()?;
    let n = x_all.iter().map(Vec::len).chain([y_all.len(), plot_all.len()]).max().unwrap_or(0);
    if n == 0 {
        return Err(AnalysisError::Empty(yc.short_name.clone()));
    }
    let (first, last) = resolve_rows(rows, &yc.short_name, &[], n)?;
    let (mut x, mut y, mut plot) = (Vec::new(), Vec::new(), Vec::new());
    for r in first..=last {
        let row: Vec<f64> = x_all.iter().map(|c| c.get(r).copied().unwrap_or(f64::NAN)).collect();
        let v = y_all.get(r).copied().unwrap_or(f64::NAN);
        let w = plot_all.get(r).copied().unwrap_or(f64::NAN);
        if v.is_finite() && w.is_finite() && w >= 0.0 && row.iter().all(|a| a.is_finite()) {
            x.push(row);
            y.push(v);
            plot.push(w as usize);
        }
    }
    if y.is_empty() {
        return Err(AnalysisError::BadOption("no row has the whole plot, every factor and the response".into()));
    }
    let s = split_plot_effects(&x, &y, &plot, spec.whole_plot_factors)
        .map_err(|e| AnalysisError::BadOption(e.to_string()))?;
    let names: Vec<String> = xcs.iter().map(|c| column_label(c)).collect();
    let term_name = |t: &str| -> String {
        t.chars().map(|ch| names[(ch as u8 - b'A') as usize].clone()).collect::<Vec<_>>().join(" x ")
    };
    let mut table = ResultTable::new(&["Whole-plot term", "Effect", "SE of effect", "t", "Prob>|t|", "Active (Lenth)"]);
    for (e, w) in s.fit.effects.iter().zip(&s.whole) {
        let st = if *w { s.whole_plot } else { s.subplot };
        let active = if e.effect.abs() > st.margin { 1.0 } else { 0.0 };
        table.push_row(
            term_name(&e.term),
            vec![if *w { 1.0 } else { 0.0 }, e.effect, e.se, e.t, e.p, active],
            vec![String::new(); 6],
        );
    }
    let stratum = |name: &str, st: calc::doe::Stratum| {
        if st.df > 0 {
            format!("{name} error: SS {}, {} df, mean square {}", num(st.ss), st.df, num(st.ms))
        } else {
            format!("{name} error: no degrees of freedom (Lenth margin {} over its effects)", num(st.margin))
        }
    };
    let notes = vec![
        format!(
            "{} runs in {} whole plots; whole-plot terms are tested against the whole-plot error, the others against the subplot error.",
            y.len(),
            {
                let mut ids = plot.clone();
                ids.sort_unstable();
                ids.dedup();
                ids.len()
            }
        ),
        format!("{}; {}.", stratum("Whole-plot", s.whole_plot), stratum("Subplot", s.subplot)),
    ];
    let mut sheet_cols = vec![SheetColumn {
        designation: Designation::Label,
        long_name: "Term".into(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(table.rows.iter().map(|(l, _)| l.clone()).collect()),
    }];
    for (i, h) in table.headers.iter().enumerate() {
        sheet_cols.push(column_of(h, Designation::Y, table.rows.iter().map(|(_, v)| v[i]).collect()));
    }
    let shift = sheet_cols.len();
    let m = s.fit.effects.len();
    let on_sheet = vec![
        column_of("Term index", Designation::X, (1..=m).map(|i| i as f64).collect()),
        column_of("|Effect|", Designation::Y, s.fit.effects.iter().map(|e| e.effect.abs()).collect()),
    ];
    let graph = spec.graph.then(|| XyGraph {
        plots: vec![GraphPlot { x: 0, y: 1, kind: PlotKind::Column, label: "|Effect|".into(), line_of: None }],
        x_scale: ScaleKind::Linear,
        y_scale: ScaleKind::Linear,
        x_title: "Term (row order of the table)".into(),
        y_title: "|Effect|".into(),
        look: Default::default(),
    });
    sheet_cols.extend(on_sheet);
    Ok(Output { table: Some(table), on_sheet: sheet_cols, notes, graph, more_graphs: Vec::new() }.shift_graphs(shift))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T386: a {3, 2} simplex lattice with the centroid for two totals goes to a new sheet.
    #[test]
    fn a_mixture_design_sheet() {
        let mut p = Project::new();
        let book = p.add_workbook("doe");
        let host = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0])).unwrap();
        let spec = MixtureOptions { centroid: true, totals: vec![1.0, 50.0], randomize: false, ..Default::default() };
        let out =
            p.analyze(&Request { columns: vec![host], rows: RowRange::All, tool: Tool::MixtureDesign(spec) }).unwrap();
        assert!(
            out.notes[0].starts_with("{3, 2} simplex lattice with the overall centroid: 7 blends, totals 1, 50"),
            "{:?}",
            out.notes
        );
        assert_eq!(out.table.as_ref().unwrap().rows[0].1[4], 14.0);
        let ws = &p.workbook(book).unwrap().sheets[out.new_sheet.unwrap()];
        let names: Vec<&str> = ws.columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names, ["Run order", "Standard order", "Total", "Point type", "A", "B", "C", "Response"]);
        assert_eq!(ws.columns[3].cell_text(0), "Vertex");
        assert_eq!(ws.columns[3].cell_text(6), "Overall centroid");
        let row = 7 + 3; // the second total's binary blend after the three vertices
        let amounts: Vec<f64> = (4..7).map(|c| ws.columns[c].numeric().unwrap()[row]).collect();
        assert_eq!(amounts.iter().sum::<f64>(), 50.0);
        let bad = MixtureOptions { components: 1, ..Default::default() };
        assert!(
            p.analyze(&Request { columns: vec![host], rows: RowRange::All, tool: Tool::MixtureDesign(bad) }).is_err()
        );
    }

    #[test]
    fn a_design_sheet_and_its_effects() {
        let mut p = Project::new();
        let book = p.add_workbook("doe");
        let host = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0])).unwrap();
        let spec = FactorialDesignSpec { factors: 4, fraction: 1, randomize: false, ..Default::default() };
        let out = p
            .analyze(&Request { columns: vec![host], rows: RowRange::All, tool: Tool::FactorialDesign(spec) })
            .unwrap();
        assert!(out.notes[0].contains("resolution 4, generators D = ABC"), "{:?}", out.notes);
        assert_eq!(out.table.as_ref().unwrap().rows[0].1[2], 8.0);

        let a = vec![-1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0];
        let b = vec![-1.0, -1.0, 1.0, 1.0, -1.0, -1.0, 1.0, 1.0];
        let c = vec![-1.0, -1.0, -1.0, -1.0, 1.0, 1.0, 1.0, 1.0];
        let y: Vec<f64> = (0..8).map(|i| 10.0 + 3.0 * a[i] + 0.1 * (i as f64 * 1.3).sin()).collect();
        let cols: Vec<ColumnId> = [a, b, c, y]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect();
        let out = p
            .analyze(&Request { columns: cols, rows: RowRange::All, tool: Tool::FactorialEffects(Default::default()) })
            .unwrap();
        let t = out.table.as_ref().unwrap();
        assert_eq!(t.rows[1].0, "B");
        assert!((t.rows[1].1[1] - 6.0).abs() < 0.2, "{:?}", t.rows[1]);
        assert_eq!(t.rows[1].1[5], 1.0, "A is active");
        let gc = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        assert_eq!(gc[0].1, "|Effect|");
    }

    /// A 2^3 design with A 6, B 3, C 2, AB 0.8, AC 0.4 and BC 0.2 as effects (twice the coefficients), and the
    /// response in the last column.
    fn three_factor_effects(p: &mut Project) -> Vec<ColumnId> {
        let book = p.add_workbook("hn");
        let (mut a, mut b, mut c, mut y) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for r in 0..8 {
            let lv = |bit: usize| if r & bit == 0 { -1.0 } else { 1.0 };
            let (x1, x2, x3) = (lv(1), lv(2), lv(4));
            a.push(x1);
            b.push(x2);
            c.push(x3);
            y.push(10.0 + 3.0 * x1 + 1.5 * x2 - x3 + 0.4 * x1 * x2 - 0.2 * x1 * x3 + 0.1 * x2 * x3);
        }
        [a, b, c, y]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect()
    }

    #[test]
    fn a_half_normal_plot_of_the_effects_beside_the_graph() {
        let mut p = Project::new();
        let cols = three_factor_effects(&mut p);
        let spec = FactorialEffectsSpec { graph: true, half_normal: true };
        let out = p
            .analyze(&Request { columns: cols.clone(), rows: RowRange::All, tool: Tool::FactorialEffects(spec) })
            .unwrap();
        assert!(out.new_graph.is_some());
        assert_eq!(out.more_graphs.len(), 1);
        let hn = super::super::dist::plot_columns(&p, out.more_graphs[0]);
        assert_eq!(hn[0], ("Absolute effect".to_string(), "Half-normal quantile".to_string()));
        assert_eq!(hn[1], ("PSE line X".to_string(), "PSE line".to_string()));
        let graph = p.graph(out.more_graphs[0]).unwrap();
        // The absolute effects against the half-normal quantiles (i - 0.5) / m of Daniel's plot, in order.
        let xs = p.numeric(graph.layers[0].plots[0].x.unwrap()).unwrap().to_vec();
        for (got, want) in xs.iter().zip([0.2, 0.4, 0.8, 2.0, 3.0, 6.0]) {
            assert!((got - want).abs() < 1e-6, "{xs:?}");
        }
        // Only A is beyond Lenth's margin: it is the one name, in the last row (the largest effect).
        let names = match graph.layers[0].plots[0].decor.labels.form {
            crate::graph::LabelForm::Column { column } => p.column(column).unwrap(),
            _ => panic!("the names are a column"),
        };
        assert!(graph.layers[0].plots[0].decor.labels.enable);
        assert_eq!(names.cell_text(5), "A");
        assert!((0..5).all(|r| names.cell_text(r).is_empty()), "only the active effect is named");
        // The line through zero ends at (PSE * z_max, z_max): PSE 1.2 with the largest quantile.
        let line = &graph.layers[0].plots[1];
        let (lx, ly) = (p.numeric(line.x.unwrap()).unwrap(), p.numeric(line.y).unwrap());
        assert!((lx[1] - 2.0779972753).abs() < 1e-8 && (ly[1] - 1.7316643961).abs() < 1e-8, "{lx:?} {ly:?}");
        // The columns of the default spec are the same, the half-normal ones come after them.
        let plain = Tool::FactorialEffects(FactorialEffectsSpec::default());
        let plain = p.analyze(&Request { columns: cols.clone(), rows: RowRange::All, tool: plain }).unwrap();
        assert!(plain.more_graphs.is_empty());
        let names_of = |p: &Project, ids: &[ColumnId]| -> Vec<String> {
            ids.iter().map(|id| p.column(*id).unwrap().long_name.clone()).collect()
        };
        let (with, without) = (names_of(&p, &out.new_columns), names_of(&p, &plain.new_columns));
        assert_eq!(with[..without.len()], without[..], "the default columns are unchanged");
        assert_eq!(
            with[without.len()..],
            ["Absolute effect", "Half-normal quantile", "Effect name", "PSE line X", "PSE line"]
        );
    }

    #[test]
    fn a_half_normal_plot_without_the_effects_graph_is_the_new_graph() {
        let mut p = Project::new();
        let cols = three_factor_effects(&mut p);
        let spec = FactorialEffectsSpec { graph: false, half_normal: true };
        let out =
            p.analyze(&Request { columns: cols, rows: RowRange::All, tool: Tool::FactorialEffects(spec) }).unwrap();
        let new = out.new_graph.expect("the half-normal plot is the new graph");
        assert!(out.more_graphs.is_empty());
        let hn = super::super::dist::plot_columns(&p, new);
        assert_eq!(hn[0], ("Absolute effect".to_string(), "Half-normal quantile".to_string()));
        assert!(out.message.ends_with(&format!("graph {}", p.graph(new).unwrap().name)), "{}", out.message);
    }

    #[test]
    fn a_split_plot_design_and_its_two_strata() {
        let mut p = Project::new();
        let book = p.add_workbook("sp");
        let host = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0])).unwrap();
        let spec = SplitPlotDesignSpec { randomize: false, ..Default::default() };
        let out = p
            .analyze(&Request { columns: vec![host], rows: RowRange::All, tool: Tool::SplitPlotDesign(spec) })
            .unwrap();
        assert!(
            out.notes[0].contains("(4 whole plots, 2 replicate(s)), 4 subplot runs in each; 16 runs"),
            "{:?}",
            out.notes
        );
        let d = calc::doe::split_plot_design(1, 2, 2, false, 1).unwrap();
        let bump = [0.3, -0.2, 0.1, -0.2];
        let y: Vec<f64> = d
            .runs
            .iter()
            .zip(&d.plot)
            .enumerate()
            .map(|(i, (r, w))| 5.0 + 2.0 * r[0] + r[1] + bump[w - 1] + 0.05 * (i as f64 * 1.7).sin())
            .collect();
        let mut cols = vec![
            p.add_column(book, 0, Designation::Y, ColumnData::numeric(d.plot.iter().map(|w| *w as f64).collect()))
                .unwrap(),
        ];
        for j in 0..3 {
            cols.push(
                p.add_column(book, 0, Designation::Y, ColumnData::numeric(d.runs.iter().map(|r| r[j]).collect()))
                    .unwrap(),
            );
        }
        cols.push(p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap());
        let out = p
            .analyze(&Request { columns: cols, rows: RowRange::All, tool: Tool::SplitPlotEffects(Default::default()) })
            .unwrap();
        let t = out.table.as_ref().unwrap();
        assert_eq!(t.rows[0].1[0], 1.0, "the first factor is a whole-plot term");
        assert_eq!(t.rows[1].1[0], 0.0);
        assert!(out.notes[1].contains("Whole-plot error: SS") && out.notes[1].contains("2 df"), "{:?}", out.notes);
    }
}
