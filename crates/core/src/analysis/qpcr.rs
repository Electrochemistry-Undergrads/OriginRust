//! Statistics > qPCR > Relative Quantification and Standard Curve as tools of `Project::analyze` (T397; Origin
//! 2027's assay apps, not in Origin 2016, so the layout is Argos's own). The numerics are in `argos_calc::qpcr`;
//! `docs/spec/statistics.md` section 50 says what is computed and written.
//!
//! **Several reference genes** (T585): with two or more reference Ct columns, a well's reference Ct is their mean, so
//! its reference quantity is the geometric mean of the genes' quantities (Vandesompele et al. 2002; one amplification
//! factor for all of them).
//!
//! **One amplification factor per reference gene** (T616): with factors `E_j`, the reference quantity is the
//! geometric mean of `E_j^(dCt_j)` (Pfaffl's ratio with several references, Hellemans et al. 2007). That is one
//! reference with the geometric-mean factor `exp(mean ln E_j)` and the well's Ct weighted by `ln E_j`
//! (`sum ln E_j Ct_j / sum ln E_j`), which is what goes to `argos_calc::qpcr`; equal factors give the plain mean.
//!
//! **Reference-gene stability** (T617): with two or more reference genes, each gene's geNorm M (Vandesompele et al.
//! 2002) is the mean, over the other genes, of the sample SD across the wells of the pairwise log2 quantity ratio
//! `log2(Q_j / Q_k) = Ct_k log2 E_k - Ct_j log2 E_j` (wells with every reference Ct; lower M is steadier).
//!
//! **Stepwise exclusion and pairwise variation** (T619): with three or more genes, geNorm drops the gene with the
//! highest M, recomputes M on the rest and repeats until two remain (the steadiest pair); the genes in that order
//! give the normalization factors `NF_n` (the geometric mean quantity of the `n` steadiest genes), and the pairwise
//! variation `V n/n+1` is the sample SD across the wells of `log2(NF_n / NF_n+1)` (below 0.15: `n` genes suffice).

use super::dist::{GraphPlot, Output, XyGraph};
use super::statistics::num;
use super::survival::group_cell;
use super::*;
use crate::graph::{PlotKind, ScaleKind};
use calc::qpcr::{relative_quantification, standard_curve};

/// What [`Tool::Qpcr`] does: the chosen columns are the group, the target Ct and one or more reference Ct (T585).
#[derive(Debug, Clone, PartialEq)]
pub struct QpcrSpec {
    /// The control group (empty: the first group).
    pub control: String,
    /// Amplification factors (2 = 100 % efficiency).
    pub e_target: f64,
    pub e_reference: f64,
    /// One amplification factor per reference gene, in column order (T616); empty: `e_reference` for each.
    pub e_references: Vec<f64>,
    pub confidence: f64,
    pub graph: bool,
}

impl Default for QpcrSpec {
    fn default() -> Self {
        QpcrSpec {
            control: String::new(),
            e_target: 2.0,
            e_reference: 2.0,
            e_references: Vec::new(),
            confidence: 0.95,
            graph: true,
        }
    }
}

/// What [`Tool::QpcrCurve`] does: the chosen columns are the quantity and the Ct of a dilution series.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QpcrCurveSpec {
    pub graph: bool,
}

impl Default for QpcrCurveSpec {
    fn default() -> Self {
        QpcrCurveSpec { graph: true }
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
    spec: &QpcrSpec,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<Output, AnalysisError> {
    let [g_id, t_id, r_ids @ ..] = columns else {
        return Err(AnalysisError::BadOption(QPCR_COLUMNS.into()));
    };
    if r_ids.is_empty() {
        return Err(AnalysisError::BadOption(QPCR_COLUMNS.into()));
    }
    let column = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id));
    let read = |c: &Column| -> Result<Vec<f64>, AnalysisError> {
        sheet.values_of(c).map(|v| v.into_owned()).ok_or_else(|| AnalysisError::NotNumeric(c.short_name.clone()))
    };
    let (gc, tc) = (column(*g_id)?, column(*t_id)?);
    let ts = read(tc)?;
    // T585: several reference genes, one Ct per well as their mean (missing if any is missing).
    let refs: Vec<Vec<f64>> = r_ids.iter().map(|id| column(*id).and_then(read)).collect::<Result<_, _>>()?;
    let ref_names: Vec<String> = r_ids
        .iter()
        .filter_map(|id| sheet.column(*id))
        .map(|c| if c.long_name.trim().is_empty() { c.short_name.clone() } else { c.long_name.clone() })
        .collect();
    // T616: one amplification factor per gene; the Ct is weighted by ln E_j and the factor is their geometric mean.
    let factors: Vec<f64> = if spec.e_references.is_empty() {
        vec![spec.e_reference; refs.len()]
    } else if spec.e_references.len() == refs.len() {
        spec.e_references.clone()
    } else {
        return Err(AnalysisError::BadOption(format!(
            "give one reference amplification factor per reference gene ({} genes, {} factors)",
            refs.len(),
            spec.e_references.len()
        )));
    };
    if let Some(e) = factors.iter().find(|e| !(1.0..=3.0).contains(*e)) {
        return Err(AnalysisError::BadOption(format!(
            "an amplification factor must lie between 1 and 3 (got {})",
            num(*e)
        )));
    }
    let weights: Vec<f64> = factors.iter().map(|e| e.ln()).collect();
    let total: f64 = weights.iter().sum();
    let e_reference = (total / weights.len() as f64).exp();
    let rows_of = refs.iter().map(Vec::len).max().unwrap_or(0);
    let rs: Vec<f64> = (0..rows_of)
        .map(|row| {
            let v: Vec<f64> = refs.iter().map(|r| r.get(row).copied().unwrap_or(f64::NAN)).collect();
            if !v.iter().all(|x| x.is_finite()) {
                f64::NAN
            } else if total > 0.0 {
                v.iter().zip(&weights).map(|(c, w)| c * w).sum::<f64>() / total
            } else {
                // Every factor is 1 (no amplification): the weights vanish, so take the plain mean.
                v.iter().sum::<f64>() / v.len() as f64
            }
        })
        .collect();
    let n = gc.data.len().max(ts.len()).max(rs.len());
    if n == 0 {
        return Err(AnalysisError::Empty(tc.short_name.clone()));
    }
    let (first, last) = resolve_rows(rows, &tc.short_name, &[], n)?;
    let (mut groups, mut t, mut r) = (Vec::new(), Vec::new(), Vec::new());
    // T617: each used well's reference Ct, for geNorm M.
    let mut ref_wells: Vec<Vec<f64>> = Vec::new();
    for row in first..=last {
        let Some(g) = group_cell(gc, row) else { continue };
        groups.push(g);
        t.push(ts.get(row).copied().unwrap_or(f64::NAN));
        r.push(rs.get(row).copied().unwrap_or(f64::NAN));
        let v: Vec<f64> = refs.iter().map(|c| c.get(row).copied().unwrap_or(f64::NAN)).collect();
        if v.iter().all(|x| x.is_finite()) {
            ref_wells.push(v);
        }
    }
    let genorm = genorm_m(&ref_wells, &factors);
    let steps = genorm_steps(&ref_wells, &factors);
    let control = if spec.control.trim().is_empty() {
        groups.first().cloned().ok_or_else(|| AnalysisError::Empty(gc.short_name.clone()))?
    } else {
        spec.control.trim().to_string()
    };
    let res = relative_quantification(&groups, &t, &r, &control, spec.e_target, e_reference, spec.confidence)
        .map_err(|e| AnalysisError::BadOption(e.to_string()))?;
    let pct = num(100.0 * spec.confidence);
    let low = format!("Ratio lower {pct}%");
    let high = format!("Ratio upper {pct}%");
    let mut table = ResultTable::new(&[
        "N",
        "Mean target Ct",
        "Mean reference Ct",
        "Mean dCt",
        "SD dCt",
        "ddCt",
        "SE ddCt",
        "Expression ratio",
        &low,
        &high,
        "Prob (Welch)",
    ]);
    for (name, g) in &res {
        table.push_row(
            name.clone(),
            vec![
                g.n as f64,
                g.mean_target,
                g.mean_reference,
                g.mean_dct,
                g.sd_dct,
                g.ddct,
                g.se_ddct,
                g.ratio,
                g.ratio_low,
                g.ratio_high,
                g.p,
            ],
            vec![String::new(); 11],
        );
    }
    let livak = spec.e_target == 2.0 && factors.iter().all(|e| *e == 2.0);
    let mut notes = Vec::new();
    let same = factors.iter().all(|e| *e == factors[0]);
    if ref_names.len() > 1 && same {
        notes.push(format!(
            "Reference: the geometric mean of {} genes ({}), as the mean of their Ct in each well.",
            ref_names.len(),
            ref_names.join(", ")
        ));
    } else if ref_names.len() > 1 {
        notes.push(format!(
            "Reference: the geometric mean of {} genes ({}) with amplification factors {} (their Ct weighted by ln E \
             at the geometric-mean factor {}).",
            ref_names.len(),
            ref_names.join(", "),
            factors.iter().map(|e| num(*e)).collect::<Vec<_>>().join(", "),
            num(e_reference)
        ));
    }
    notes.push(format!(
        "{} groups against the control {control}: {} (dCt = target Ct - reference Ct, ddCt against the control's mean dCt).",
        res.len(),
        if livak {
            "Livak ratio 2^-ddCt".to_string()
        } else {
            format!(
                "Pfaffl ratio with amplification factors {} (target) and {} (reference)",
                num(spec.e_target),
                num(spec.e_reference)
            )
        }
    ));
    for (name, g) in res.iter().filter(|(n, _)| *n != control) {
        notes.push(format!(
            "{name}: ratio {} ({pct}% {} to {}), Prob {}.",
            num(g.ratio),
            num(g.ratio_low),
            num(g.ratio_high),
            num(g.p)
        ));
    }
    if let Some(m) = &genorm {
        notes.push(format!(
            "geNorm stability M of the reference genes (lower is steadier): {}.",
            ref_names.iter().zip(m).map(|(n, v)| format!("{n} {}", num(*v))).collect::<Vec<_>>().join(", ")
        ));
    }
    if let Some(s) = &steps {
        notes.push(format!(
            "geNorm stepwise exclusion (steadiest first, M when it was left or dropped): {}.",
            s.order
                .iter()
                .zip(&s.m)
                .map(|(j, m)| format!("{} {}", ref_names[*j], num(*m)))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        notes.push(format!(
            "Pairwise variation: {} (below 0.15, the first n genes suffice).",
            s.v.iter()
                .enumerate()
                .map(|(i, v)| format!("V{}/{} {}", i + 2, i + 3, num(*v)))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let names: Vec<String> = res.iter().map(|(n, _)| n.clone()).collect();
    let mut sheet_cols = vec![label_column("Group", names.clone())];
    for (i, h) in table.headers.iter().enumerate() {
        sheet_cols.push(column_of(h, Designation::Y, table.rows.iter().map(|(_, v)| v[i]).collect()));
    }
    let shift = sheet_cols.len();
    let k = res.len();
    let on_sheet = vec![
        column_of("Group index", Designation::X, (1..=k).map(|i| i as f64).collect()),
        column_of("Ratio (plot)", Designation::Y, res.iter().map(|(_, g)| g.ratio).collect()),
        column_of("Lower (plot)", Designation::Y, res.iter().map(|(_, g)| g.ratio_low).collect()),
        column_of("Upper (plot)", Designation::Y, res.iter().map(|(_, g)| g.ratio_high).collect()),
    ];
    let graph = spec.graph.then(|| XyGraph {
        plots: vec![
            GraphPlot { x: 0, y: 1, kind: PlotKind::Column, label: "Expression ratio".into(), line_of: None },
            GraphPlot { x: 0, y: 2, kind: PlotKind::Scatter, label: format!("Lower {pct}%"), line_of: Some(0) },
            GraphPlot { x: 0, y: 3, kind: PlotKind::Scatter, label: format!("Upper {pct}%"), line_of: Some(0) },
        ],
        x_scale: ScaleKind::Linear,
        y_scale: ScaleKind::Linear,
        x_title: "Group (row order of the table)".into(),
        y_title: "Expression ratio".into(),
        look: Default::default(),
    });
    sheet_cols.extend(on_sheet);
    // T617: the reference genes and their geNorm M, after the plotted columns.
    if let Some(m) = genorm {
        sheet_cols.push(label_column("Reference gene", ref_names.clone()));
        sheet_cols.push(column_of("geNorm M", Designation::Y, m));
    }
    // T619: the stepwise order and the pairwise variations.
    if let Some(s) = steps {
        sheet_cols.push(label_column("Stability order", s.order.iter().map(|j| ref_names[*j].clone()).collect()));
        sheet_cols.push(column_of("M at exclusion", Designation::Y, s.m));
        sheet_cols.push(label_column(
            "Pairwise variation",
            (0..s.v.len()).map(|i| format!("V{}/{}", i + 2, i + 3)).collect(),
        ));
        sheet_cols.push(column_of("V", Designation::Y, s.v));
    }
    Ok(Output { table: Some(table), on_sheet: sheet_cols, notes, graph, more_graphs: Vec::new() }.shift_graphs(shift))
}

/// geNorm M of each reference gene (T617): the mean, over the other genes, of the sample SD across `wells` of
/// `log2(Q_j / Q_k) = Ct_k log2 E_k - Ct_j log2 E_j`. `None` with fewer than two genes or two wells.
fn genorm_m(wells: &[Vec<f64>], factors: &[f64]) -> Option<Vec<f64>> {
    let k = factors.len();
    if k < 2 || wells.len() < 2 {
        return None;
    }
    let sd = |j: usize, i: usize| {
        let v: Vec<f64> = wells.iter().map(|w| w[i] * factors[i].log2() - w[j] * factors[j].log2()).collect();
        let m = v.iter().sum::<f64>() / v.len() as f64;
        (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() as f64 - 1.0)).sqrt()
    };
    Some((0..k).map(|j| (0..k).filter(|i| *i != j).map(|i| sd(j, i)).sum::<f64>() / (k as f64 - 1.0)).collect())
}

/// geNorm's stepwise exclusion (T619): the genes steadiest first, the M each had when it was dropped (the last
/// pair shares theirs), and the pairwise variations `V n/n+1` for `n = 2 ..`.
struct GenormSteps {
    order: Vec<usize>,
    m: Vec<f64>,
    v: Vec<f64>,
}

/// [`GenormSteps`] of three or more genes (`None` otherwise): drop the highest M (the first of equal ones stays),
/// recompute on the rest, until two remain.
fn genorm_steps(wells: &[Vec<f64>], factors: &[f64]) -> Option<GenormSteps> {
    let k = factors.len();
    if k < 3 || wells.len() < 2 {
        return None;
    }
    let mut left: Vec<usize> = (0..k).collect();
    let mut dropped: Vec<(usize, f64)> = Vec::new();
    while left.len() > 2 {
        let sub: Vec<Vec<f64>> = wells.iter().map(|w| left.iter().map(|j| w[*j]).collect()).collect();
        let fs: Vec<f64> = left.iter().map(|j| factors[*j]).collect();
        let m = genorm_m(&sub, &fs)?;
        let worst = (0..m.len()).fold(0, |b, i| if m[i] > m[b] { i } else { b });
        dropped.push((left.remove(worst), m[worst]));
    }
    let sub: Vec<Vec<f64>> = wells.iter().map(|w| left.iter().map(|j| w[*j]).collect()).collect();
    let last = genorm_m(&sub, &[factors[left[0]], factors[left[1]]])?[0];
    let mut order = left.clone();
    let mut m = vec![last, last];
    for (j, mj) in dropped.iter().rev() {
        order.push(*j);
        m.push(*mj);
    }
    // log2 NF_n of a well: the mean of log2 Q_j = -Ct_j log2 E_j over the n steadiest genes.
    let nf = |w: &Vec<f64>, n: usize| -order[..n].iter().map(|j| w[*j] * factors[*j].log2()).sum::<f64>() / n as f64;
    let v = (2..k)
        .map(|n| {
            let d: Vec<f64> = wells.iter().map(|w| nf(w, n) - nf(w, n + 1)).collect();
            let mean = d.iter().sum::<f64>() / d.len() as f64;
            (d.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (d.len() as f64 - 1.0)).sqrt()
        })
        .collect();
    Some(GenormSteps { order, m, v })
}

const QPCR_COLUMNS: &str = "qPCR quantification takes the group, the target Ct and one or more reference Ct columns";

pub(super) fn run_curve(
    spec: &QpcrCurveSpec,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<Output, AnalysisError> {
    let [q_id, c_id] = columns else {
        return Err(AnalysisError::BadOption("the standard curve takes two columns: the quantity and the Ct".into()));
    };
    let column = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id));
    let read = |c: &Column| -> Result<Vec<f64>, AnalysisError> {
        sheet.values_of(c).map(|v| v.into_owned()).ok_or_else(|| AnalysisError::NotNumeric(c.short_name.clone()))
    };
    let (qc, cc) = (column(*q_id)?, column(*c_id)?);
    let (qs, cs) = (read(qc)?, read(cc)?);
    let n = qs.len().max(cs.len());
    if n == 0 {
        return Err(AnalysisError::Empty(cc.short_name.clone()));
    }
    let (first, last) = resolve_rows(rows, &cc.short_name, &[], n)?;
    let q: Vec<f64> = (first..=last).map(|r| qs.get(r).copied().unwrap_or(f64::NAN)).collect();
    let c: Vec<f64> = (first..=last).map(|r| cs.get(r).copied().unwrap_or(f64::NAN)).collect();
    let s = standard_curve(&q, &c).map_err(|e| AnalysisError::BadOption(e.to_string()))?;
    let mut table = ResultTable::new(&["Slope", "Intercept", "R^2", "Amplification factor", "Efficiency (%)"]);
    table.push_row(column_label(cc), vec![s.slope, s.intercept, s.r2, s.factor, s.efficiency], vec![String::new(); 5]);
    let notes = vec![format!(
        "Standard curve of {} on log10 {}: slope {}, R^2 {}; amplification factor {} (efficiency {} %).",
        column_label(cc),
        column_label(qc),
        num(s.slope),
        num(s.r2),
        num(s.factor),
        num(s.efficiency)
    )];
    let mut sheet_cols = vec![label_column("Data", vec![column_label(cc)])];
    for (i, h) in table.headers.iter().enumerate() {
        sheet_cols.push(column_of(h, Designation::Y, table.rows.iter().map(|(_, v)| v[i]).collect()));
    }
    let shift = sheet_cols.len();
    let pts: Vec<(f64, f64)> = q
        .iter()
        .zip(&c)
        .filter(|(a, b)| a.is_finite() && **a > 0.0 && b.is_finite())
        .map(|(a, b)| (a.log10(), *b))
        .collect();
    let (lo, hi) = pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.0), b.max(p.0)));
    let on_sheet = vec![
        column_of("log10 quantity", Designation::X, pts.iter().map(|p| p.0).collect()),
        column_of("Ct", Designation::Y, pts.iter().map(|p| p.1).collect()),
        column_of("Line X", Designation::X, vec![lo, hi]),
        column_of("Fitted Ct", Designation::Y, vec![s.intercept + s.slope * lo, s.intercept + s.slope * hi]),
    ];
    let graph = spec.graph.then(|| XyGraph {
        plots: vec![
            GraphPlot { x: 0, y: 1, kind: PlotKind::Scatter, label: column_label(cc), line_of: None },
            GraphPlot {
                x: 2,
                y: 3,
                kind: PlotKind::Line,
                label: format!("Ct = {} {} log10 q", num(s.intercept), num(s.slope)),
                line_of: Some(0),
            },
        ],
        x_scale: ScaleKind::Linear,
        y_scale: ScaleKind::Linear,
        x_title: format!("log10 {}", column_label(qc)),
        y_title: "Ct".into(),
        look: Default::default(),
    });
    sheet_cols.extend(on_sheet);
    Ok(Output { table: Some(table), on_sheet: sheet_cols, notes, graph, more_graphs: Vec::new() }.shift_graphs(shift))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The geNorm M column of a qPCR result sheet (T617).
    fn genorm_column(p: &Project, out: &Report) -> Vec<f64> {
        let sheet = &p.workbook(out.book).unwrap().sheets[out.new_sheet.unwrap()];
        sheet.columns.iter().find(|c| c.long_name == "geNorm M").unwrap().numeric().unwrap().to_vec()
    }

    #[test]
    fn three_reference_genes_are_ranked_stepwise_with_their_pairwise_variation() {
        // T619: B wanders, A and C move together; factors 2, so log2 Q = -Ct.
        let a = [18.0, 18.1, 17.9, 18.0, 18.2, 17.8];
        let b = [20.0, 20.3, 19.6, 21.0, 20.9, 21.1];
        let c = [22.0, 22.1, 21.95, 22.05, 22.2, 21.8];
        let sd = |v: &[f64]| {
            let m = v.iter().sum::<f64>() / v.len() as f64;
            (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() as f64 - 1.0)).sqrt()
        };
        let diff = |x: &[f64; 6], y: &[f64; 6]| -> Vec<f64> { x.iter().zip(y).map(|(p, q)| p - q).collect() };
        let (s_ab, s_ac, s_bc) = (sd(&diff(&a, &b)), sd(&diff(&a, &c)), sd(&diff(&b, &c)));
        let m_b = (s_ab + s_bc) / 2.0;
        // NF_2 from A and C, NF_3 from all three: log2 NF_2 - log2 NF_3 = -(A + C)/2 + (A + B + C)/3.
        let v23 = sd(&(0..6).map(|i| -(a[i] + c[i]) / 2.0 + (a[i] + b[i] + c[i]) / 3.0).collect::<Vec<_>>());

        let mut p = Project::new();
        let book = p.add_workbook("qpcr");
        let groups = ColumnData::text(["c", "c", "c", "t", "t", "t"].iter().map(|s| s.to_string()).collect());
        let g = p.add_column(book, 0, Designation::Y, groups).unwrap();
        let t = p
            .add_column(book, 0, Designation::Y, ColumnData::numeric(vec![25.0, 25.2, 24.8, 23.0, 23.1, 22.9]))
            .unwrap();
        let mut cols = vec![g, t];
        for (name, v) in [("A", a), ("B", b), ("C", c)] {
            let id = p.add_column(book, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap();
            p.column_mut(id).unwrap().long_name = name.to_string();
            cols.push(id);
        }
        let out =
            p.analyze(&Request { columns: cols, rows: RowRange::All, tool: Tool::Qpcr(Default::default()) }).unwrap();
        let sheet = &p.workbook(out.book).unwrap().sheets[out.new_sheet.unwrap()];
        let col = |name: &str| sheet.columns.iter().find(|c| c.long_name == name).unwrap();
        let order: Vec<String> =
            (0..3).map(|i| col("Stability order").data.text_cell(i).unwrap().to_string()).collect();
        assert_eq!(order, ["A", "C", "B"]);
        let m = col("M at exclusion").numeric().unwrap().to_vec();
        assert!((m[0] - s_ac).abs() < 1e-12 && (m[1] - s_ac).abs() < 1e-12 && (m[2] - m_b).abs() < 1e-12, "{m:?}");
        let v = col("V").numeric().unwrap().to_vec();
        assert!(v.len() == 1 && (v[0] - v23).abs() < 1e-12, "{v:?} vs {v23}");
        assert!(out.notes.iter().any(|n| n.starts_with("Pairwise variation: V2/3")), "{:?}", out.notes);
    }

    #[test]
    fn groups_against_the_control_and_a_standard_curve() {
        let mut p = Project::new();
        let book = p.add_workbook("qpcr");
        let g = p
            .add_column(
                book,
                0,
                Designation::Y,
                ColumnData::text(["c", "c", "c", "t", "t", "t"].iter().map(|s| s.to_string()).collect()),
            )
            .unwrap();
        let t = p
            .add_column(book, 0, Designation::Y, ColumnData::numeric(vec![25.0, 25.2, 24.8, 23.0, 23.1, 22.9]))
            .unwrap();
        let r = p
            .add_column(book, 0, Designation::Y, ColumnData::numeric(vec![18.0, 18.1, 17.9, 18.0, 18.0, 18.0]))
            .unwrap();
        let out = p
            .analyze(&Request { columns: vec![g, t, r], rows: RowRange::All, tool: Tool::Qpcr(Default::default()) })
            .unwrap();
        let tab = out.table.as_ref().unwrap();
        assert_eq!(tab.rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["c", "t"]);
        assert!((tab.rows[1].1[7] - 4.0).abs() < 1e-12, "{:?}", tab.rows[1]);
        let cols = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        assert_eq!(cols[0].1, "Ratio (plot)");
        let q = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 10.0, 100.0, 1000.0])).unwrap();
        let ct = p
            .add_column(
                book,
                0,
                Designation::Y,
                ColumnData::numeric(
                    [1.0f64, 10.0, 100.0, 1000.0].iter().map(|v| 30.0 - v.log10() / 2f64.log10()).collect(),
                ),
            )
            .unwrap();
        let out = p
            .analyze(&Request { columns: vec![q, ct], rows: RowRange::All, tool: Tool::QpcrCurve(Default::default()) })
            .unwrap();
        assert!((out.table.as_ref().unwrap().rows[0].1[4] - 100.0).abs() < 1e-9);
        let bad = QpcrSpec { control: "x".into(), ..Default::default() };
        assert!(p.analyze(&Request { columns: vec![g, t, r], rows: RowRange::All, tool: Tool::Qpcr(bad) }).is_err());
        // T585: a second reference gene; the well's reference Ct is the mean (18 and 20 -> 19). The treated group's
        // second gene is one cycle later, so its reference is half a cycle later and its ratio 2^2.5.
        let r2 = p
            .add_column(book, 0, Designation::Y, ColumnData::numeric(vec![20.0, 19.9, 20.1, 21.0, 21.0, 21.0]))
            .unwrap();
        let out = p
            .analyze(&Request { columns: vec![g, t, r, r2], rows: RowRange::All, tool: Tool::Qpcr(Default::default()) })
            .unwrap();
        let row = &out.table.as_ref().unwrap().rows[1].1;
        assert!((row[2] - 19.5).abs() < 1e-12 && (row[5] + 2.5).abs() < 1e-12, "{row:?}");
        assert!((row[7] - 2f64.powf(2.5)).abs() < 1e-12);
        assert!(out.notes.iter().any(|n| n.contains("geometric mean of 2 genes")), "{:?}", out.notes);
        // T617: at factor 2 the pairwise log2 ratios are the Ct differences -2, -1.8, -2.2, -3, -3, -3 (SD
        // sqrt(0.316)).
        let m = genorm_column(&p, &out);
        assert!((m[0] - 0.316f64.sqrt()).abs() < 1e-12, "{m:?}");
        let short = Request { columns: vec![g, t], rows: RowRange::All, tool: Tool::Qpcr(Default::default()) };
        assert!(p.analyze(&short).is_err());
        // T616: one factor per gene (1.9 and 2.1). Pfaffl with two references: 2^(25 - 23) over the geometric mean
        // of 1.9^(18 - 18) and 2.1^(20 - 21), that is 4 sqrt(2.1).
        let spec = QpcrSpec { e_references: vec![1.9, 2.1], ..Default::default() };
        let out =
            p.analyze(&Request { columns: vec![g, t, r, r2], rows: RowRange::All, tool: Tool::Qpcr(spec) }).unwrap();
        let ratio = out.table.as_ref().unwrap().rows[1].1[7];
        assert!((ratio - 4.0 * 2.1f64.sqrt()).abs() < 1e-12, "{ratio}");
        assert!(out.notes.iter().any(|n| n.contains("amplification factors 1.9, 2.1")), "{:?}", out.notes);
        // T617: geNorm M of two genes is the SD of log2(Q_actin / Q_gapdh) = Ct_gapdh log2 2.1 - Ct_actin log2 1.9.
        let (a, b) = ([18.0, 18.1, 17.9, 18.0, 18.0, 18.0], [20.0, 19.9, 20.1, 21.0, 21.0, 21.0]);
        let v: Vec<f64> = a.iter().zip(b).map(|(x, y): (&f64, f64)| y * 2.1f64.log2() - x * 1.9f64.log2()).collect();
        let mean = v.iter().sum::<f64>() / 6.0;
        let expected = (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 5.0).sqrt();
        let m = genorm_column(&p, &out);
        assert!(m.len() == 2 && (m[0] - expected).abs() < 1e-12 && (m[1] - expected).abs() < 1e-12, "{m:?}");
        assert!(out.notes.iter().any(|n| n.starts_with("geNorm stability M")), "{:?}", out.notes);
        for bad in [vec![2.0], vec![2.0, 3.5]] {
            let spec = QpcrSpec { e_references: bad, ..Default::default() };
            assert!(
                p.analyze(&Request { columns: vec![g, t, r, r2], rows: RowRange::All, tool: Tool::Qpcr(spec) })
                    .is_err()
            );
        }
    }
}
