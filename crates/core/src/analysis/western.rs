//! Statistics > Western Blot Quantification as a tool of `Project::analyze` (T584; Origin 2027's assay apps, not in
//! Origin 2016, so the layout is Argos's own). The numerics are in `argos_calc::western`; `docs/spec/statistics.md`
//! section 54 says what is computed and written.

use super::dist::{GraphPlot, Look, Output, XyGraph};
use super::statistics::num;
use super::survival::group_cell;
use super::*;
use crate::graph::{PlotKind, ScaleKind};
use calc::western::{quantify, quantify_log2};

/// What [`Tool::Western`] does: the chosen columns are the group, the target band and the loading-control band.
#[derive(Debug, Clone, PartialEq)]
pub struct WesternSpec {
    /// The control group (empty: the first group).
    pub control: String,
    /// Subtracted from both bands before the ratio.
    pub background: f64,
    pub confidence: f64,
    pub graph: bool,
    /// The statistics run on log2 fold changes (T621): geometric means, intervals shown on the fold scale.
    pub log2: bool,
}

impl Default for WesternSpec {
    fn default() -> Self {
        WesternSpec { control: String::new(), background: 0.0, confidence: 0.95, graph: true, log2: false }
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

fn label_column(name: &str, labels: Vec<String>) -> SheetColumn {
    SheetColumn {
        designation: Designation::Label,
        long_name: name.to_string(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(labels),
    }
}

pub(super) fn run(
    spec: &WesternSpec,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<Output, AnalysisError> {
    let [g_id, t_id, l_id] = columns else {
        return Err(AnalysisError::BadOption(
            "Western blot quantification takes three columns: the group, the target band and the loading-control band"
                .into(),
        ));
    };
    let column = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id));
    let read = |c: &Column| -> Result<Vec<f64>, AnalysisError> {
        sheet.values_of(c).map(|v| v.into_owned()).ok_or_else(|| AnalysisError::NotNumeric(c.short_name.clone()))
    };
    let (gc, tc, lc) = (column(*g_id)?, column(*t_id)?, column(*l_id)?);
    let (ts, ls) = (read(tc)?, read(lc)?);
    let n = gc.data.len().max(ts.len()).max(ls.len());
    if n == 0 {
        return Err(AnalysisError::Empty(tc.short_name.clone()));
    }
    let (first, last) = resolve_rows(rows, &tc.short_name, &[], n)?;
    let (mut groups, mut t, mut l) = (Vec::new(), Vec::new(), Vec::new());
    for row in first..=last {
        let Some(g) = group_cell(gc, row) else { continue };
        groups.push(g);
        t.push(ts.get(row).copied().unwrap_or(f64::NAN));
        l.push(ls.get(row).copied().unwrap_or(f64::NAN));
    }
    let control = if spec.control.trim().is_empty() {
        groups.first().cloned().ok_or_else(|| AnalysisError::Empty(gc.short_name.clone()))?
    } else {
        spec.control.trim().to_string()
    };
    let w =
        if spec.log2 { quantify_log2 } else { quantify }(&groups, &t, &l, spec.background, &control, spec.confidence)
            .map_err(|e| AnalysisError::BadOption(e.to_string()))?;
    // T621: on the log2 scale the means are geometric and the SD/SEM are in log2 units.
    let (mean_h, sd_h, sem_h) = if w.log2 {
        ("Geometric mean fold change", "SD log2 fold change", "SEM log2 fold change")
    } else {
        ("Mean fold change", "SD fold change", "SEM fold change")
    };
    let pct = num(100.0 * spec.confidence);
    let low = format!("Fold lower {pct}%");
    let high = format!("Fold upper {pct}%");
    let mut table = ResultTable::new(&[
        "N",
        "Mean ratio",
        "SD ratio",
        mean_h,
        sd_h,
        sem_h,
        &low,
        &high,
        "Prob (Welch)",
        "Prob (Dunnett)",
    ]);
    for (name, g) in &w.groups {
        table.push_row(
            name.clone(),
            vec![
                g.n as f64,
                g.mean_ratio,
                g.sd_ratio,
                g.mean_fold,
                g.sd_fold,
                g.sem_fold,
                g.fold_low,
                g.fold_high,
                g.p,
                g.p_dunnett,
            ],
            vec![String::new(); 10],
        );
    }
    let mut notes = vec![format!(
        "{} lanes in {} groups against the control {control}: ratio = (target - {b}) / (loading control - {b}), fold \
         change = ratio / the control's {}.",
        w.lanes.len(),
        w.groups.len(),
        if w.log2 {
            "geometric-mean ratio; the statistics run on log2 fold changes, means and intervals shown as fold changes"
        } else {
            "mean ratio"
        },
        b = num(spec.background),
    )];
    // T593: across the groups.
    notes.push(format!(
        "One-way ANOVA of the {}fold changes: F({}, {}) = {}, Prob {}; Dunnett's test against {control} uses the \
         pooled variance.",
        if w.log2 { "log2 " } else { "" },
        num(w.anova.df_between),
        num(w.anova.df_within),
        num(w.anova.f),
        num(w.anova.p)
    ));
    if w.anova.df_between > 0.0 && !w.anova.f.is_finite() {
        notes.push(
            "The lanes of a group do not differ, so there is no error: groups that differ have a probability of 0, and \
             F is not defined if none do."
                .to_string(),
        );
    }
    // T620: Tukey-Kramer comparisons of every pair.
    for pair in &w.pairs {
        notes.push(format!(
            "Tukey: {} {} {} = {} ({pct}% {} to {}), Prob {}.",
            w.groups[pair.a].0,
            if w.log2 { "/" } else { "-" },
            w.groups[pair.b].0,
            num(pair.diff),
            num(pair.low),
            num(pair.high),
            num(pair.p)
        ));
    }
    for (name, g) in w.groups.iter().filter(|(n, _)| *n != control) {
        notes.push(format!(
            "{name}: fold change {} ({pct}% {} to {}), Prob {} (Welch), {} (Dunnett).",
            num(g.mean_fold),
            num(g.fold_low),
            num(g.fold_high),
            num(g.p),
            num(g.p_dunnett)
        ));
    }
    let names: Vec<String> = w.groups.iter().map(|(n, _)| n.clone()).collect();
    let mut sheet_cols = vec![label_column("Group", names.clone())];
    for (i, h) in table.headers.iter().enumerate() {
        sheet_cols.push(column_of(h, Designation::Y, table.rows.iter().map(|(_, v)| v[i]).collect()));
    }
    let shift = sheet_cols.len();
    let index_of = |g: &str| names.iter().position(|n| n == g).map_or(f64::NAN, |k| (k + 1) as f64);
    let mut on_sheet = vec![
        column_of("Group index", Designation::X, (1..=names.len()).map(|i| i as f64).collect()),
        column_of("Fold change (plot)", Designation::Y, w.groups.iter().map(|(_, g)| g.mean_fold).collect()),
    ];
    // T621: on the log2 scale the SEM is in log2 units, so the graph shows the interval's ends instead of bars.
    if w.log2 {
        on_sheet.push(column_of("Lower (plot)", Designation::Y, w.groups.iter().map(|(_, g)| g.fold_low).collect()));
        on_sheet.push(column_of("Upper (plot)", Designation::Y, w.groups.iter().map(|(_, g)| g.fold_high).collect()));
    } else {
        on_sheet.push(column_of("SEM (plot)", Designation::YError, w.groups.iter().map(|(_, g)| g.sem_fold).collect()));
    }
    let lanes_at = on_sheet.len();
    on_sheet.extend([
        label_column("Lane group", w.lanes.iter().map(|l| l.group.clone()).collect()),
        column_of("Lane index", Designation::X, w.lanes.iter().map(|l| index_of(&l.group)).collect()),
        column_of("Lane ratio", Designation::Y, w.lanes.iter().map(|l| l.ratio).collect()),
        column_of("Lane fold change", Designation::Y, w.lanes.iter().map(|l| l.fold).collect()),
        // T620: every pair of groups (Tukey-Kramer).
        label_column(
            "Pair",
            w.pairs
                .iter()
                .map(|p| format!("{} {} {}", w.groups[p.a].0, if w.log2 { "/" } else { "-" }, w.groups[p.b].0))
                .collect(),
        ),
        column_of(
            if w.log2 { "Ratio" } else { "Difference" },
            Designation::Y,
            w.pairs.iter().map(|p| p.diff).collect(),
        ),
        column_of(&format!("Tukey lower {pct}%"), Designation::Y, w.pairs.iter().map(|p| p.low).collect()),
        column_of(&format!("Tukey upper {pct}%"), Designation::Y, w.pairs.iter().map(|p| p.high).collect()),
        column_of("Prob (Tukey)", Designation::Y, w.pairs.iter().map(|p| p.p).collect()),
    ]);
    let graph = spec.graph.then(|| {
        let mut plots = vec![GraphPlot { x: 0, y: 1, kind: PlotKind::Column, label: mean_h.into(), line_of: None }];
        if w.log2 {
            plots.push(GraphPlot {
                x: 0,
                y: 2,
                kind: PlotKind::Scatter,
                label: format!("Lower {pct}%"),
                line_of: Some(0),
            });
            plots.push(GraphPlot {
                x: 0,
                y: 3,
                kind: PlotKind::Scatter,
                label: format!("Upper {pct}%"),
                line_of: Some(0),
            });
        }
        plots.push(GraphPlot {
            x: lanes_at + 1,
            y: lanes_at + 3,
            kind: PlotKind::Scatter,
            label: "Lanes".into(),
            line_of: None,
        });
        XyGraph {
            plots,
            x_scale: ScaleKind::Linear,
            y_scale: ScaleKind::Linear,
            x_title: "Group (row order of the table)".into(),
            y_title: "Fold change (normalized to the loading control)".into(),
            look: Look { y_errors: if w.log2 { Vec::new() } else { vec![(0, 2)] }, ..Default::default() },
        }
    });
    sheet_cols.extend(on_sheet);
    Ok(Output { table: Some(table), on_sheet: sheet_cols, notes, graph, more_graphs: Vec::new() }.shift_graphs(shift))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lanes_are_normalized_and_compared_with_the_control() {
        let mut p = Project::new();
        let book = p.add_workbook("blot");
        let g = p
            .add_column(
                book,
                0,
                Designation::Y,
                ColumnData::text(["c", "c", "c", "t", "t", "t"].iter().map(|s| s.to_string()).collect()),
            )
            .unwrap();
        let t = p
            .add_column(book, 0, Designation::Y, ColumnData::numeric(vec![110.0, 120.0, 130.0, 210.0, 230.0, 250.0]))
            .unwrap();
        let l = p
            .add_column(book, 0, Designation::Y, ColumnData::numeric(vec![210.0, 210.0, 210.0, 210.0, 210.0, 210.0]))
            .unwrap();
        let spec = WesternSpec { background: 10.0, ..Default::default() };
        let out =
            p.analyze(&Request { columns: vec![g, t, l], rows: RowRange::All, tool: Tool::Western(spec) }).unwrap();
        let tab = out.table.as_ref().unwrap();
        assert_eq!(tab.rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["c", "t"]);
        // Ratios 0.5, 0.55, 0.6 and 1, 1.1, 1.2: twice the control.
        assert!((tab.rows[0].1[1] - 0.55).abs() < 1e-12 && (tab.rows[1].1[3] - 2.0).abs() < 1e-12, "{:?}", tab.rows);
        assert!(tab.rows[1].1[8] < 0.01);
        // T593: with two groups Dunnett's test is the pooled two-sample t test, and the ANOVA's F is its square.
        assert!(tab.rows[0].1[9].is_nan() && tab.rows[1].1[9] < 0.01, "{:?}", tab.rows[1]);
        assert!(
            out.notes.iter().any(|n| n.starts_with("One-way ANOVA of the fold changes: F(1, 4)")),
            "{:?}",
            out.notes
        );
        // T620: one pair, c - t = 1 - 2.
        assert!(out.notes.iter().any(|n| n.starts_with("Tukey: c - t = -1 (")), "{:?}", out.notes);
        let graph = out.new_graph.unwrap();
        let cols = super::super::dist::plot_columns(&p, graph);
        assert_eq!(cols[0].1, "Fold change (plot)");
        assert_eq!(cols[1], ("Lane index".to_string(), "Lane fold change".to_string()));
        let bars = &p.graph(graph).unwrap().layers[0].plots[0];
        let err = p.column(bars.y_error.expect("SEM error bars")).unwrap();
        assert_eq!(err.long_name, "SEM (plot)");
        // T621: on log2 fold changes the two groups' folds are 0.5/0.55/0.6 over their geometric mean, and the
        // treated group's geometric mean is twice the control's.
        let spec = WesternSpec { background: 10.0, log2: true, ..Default::default() };
        let out =
            p.analyze(&Request { columns: vec![g, t, l], rows: RowRange::All, tool: Tool::Western(spec) }).unwrap();
        let tab = out.table.as_ref().unwrap();
        assert_eq!(tab.headers[3], "Geometric mean fold change");
        assert!((tab.rows[0].1[3] - 1.0).abs() < 1e-12 && (tab.rows[1].1[3] - 2.0).abs() < 1e-12, "{:?}", tab.rows);
        assert!(out.notes.iter().any(|n| n.starts_with("Tukey: c / t = 0.5 (")), "{:?}", out.notes);
        let cols = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        assert_eq!(cols.len(), 4, "the bars, the interval ends and the lanes: {cols:?}");
        assert_eq!(cols[3], ("Lane index".to_string(), "Lane fold change".to_string()));
        let bad = WesternSpec { control: "x".into(), ..Default::default() };
        assert!(p.analyze(&Request { columns: vec![g, t, l], rows: RowRange::All, tool: Tool::Western(bad) }).is_err());
    }
    /// T762: lanes whose ratios agree within each group leave no error, and the sheet and the notes say so.
    #[test]
    fn lanes_that_agree_within_their_groups() {
        let mut p = Project::new("t");
        let book = p.add_workbook("blot");
        let groups = ["c", "a", "h"].map(|g| [g.to_string(), g.to_string(), g.to_string()]).concat();
        let loading: Vec<f64> = (0..9).map(|i| 1.3 + 0.7 * f64::from(i)).collect();
        let bands = |ratio: [f64; 3]| loading.iter().enumerate().map(|(i, l)| ratio[i / 3] * l).collect::<Vec<f64>>();
        let mut column = |data| p.add_column(book, 0, Designation::Y, data).unwrap();
        let g = column(ColumnData::text(groups));
        let (t, same) =
            (column(ColumnData::numeric(bands([0.6, 0.9, 0.6]))), column(ColumnData::numeric(bands([0.3; 3]))));
        let l = column(ColumnData::numeric(loading.clone()));
        let mut run = |target| {
            let tool = Tool::Western(WesternSpec::default());
            p.analyze(&Request { columns: vec![g, target, l], rows: RowRange::All, tool }).unwrap()
        };
        let out = run(t);
        let rows = &out.table.as_ref().unwrap().rows;
        // Welch and Dunnett of a and h against c.
        assert_eq!((rows[1].1[8], rows[1].1[9], rows[2].1[9]), (0.0, 0.0, 1.0));
        assert!(rows[2].1[8].is_nan() && rows.iter().all(|r| r.1[2] == 0.0), "{rows:?}");
        assert!(out.notes.iter().any(|n| n.contains("F(2, 6) = inf, Prob 0;")), "{:?}", out.notes);
        assert!(out.notes.iter().any(|n| n.starts_with("The lanes of a group do not differ")), "{:?}", out.notes);
        let out = run(same);
        assert!(out.notes.iter().any(|n| n.contains("F(2, 6) = --, Prob --;")), "{:?}", out.notes);
        assert!(out.notes.iter().any(|n| n.starts_with("The lanes of a group do not differ")), "{:?}", out.notes);
    }
}
