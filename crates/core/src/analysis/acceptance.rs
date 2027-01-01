//! Statistics > Statistical Process Control > Acceptance Sampling (T369, Origin 2026b's Acceptance Sampling app): an
//! attribute single sampling plan designed from AQL, LTPD and the two risks, or a plan given by hand, with its
//! operating characteristic and, with a lot size, the average outgoing quality and total inspection. Needs no
//! worksheet data; the result is a new workbook and a graph of the OC curve. Rules: `docs/spec/statistics.md`,
//! "Acceptance sampling"; the numbers are `argos_calc::acceptance`.

use super::{AnalysisError, Report};
use crate::template::Template;
use crate::{ColumnData, Designation, Project, Worksheet};
use argos_calc::acceptance::{self as acc, SamplingPlan};

/// What Acceptance Sampling is asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct AcceptanceSpec {
    /// Acceptable quality level: the fraction defective a lot should be accepted at (0.01 is 1 %).
    pub aql: f64,
    /// Lot tolerance percent defective (rejectable quality level), as a fraction.
    pub ltpd: f64,
    /// Producer's risk: the largest chance of rejecting a lot at the AQL.
    pub alpha: f64,
    /// Consumer's risk: the largest chance of accepting a lot at the LTPD.
    pub beta: f64,
    /// A plan given by hand (sample size, acceptance number) instead of a designed one.
    pub plan: Option<(u64, u64)>,
    /// Lot size, for the average outgoing quality (AOQ, AOQL) and the average total inspection (ATI).
    pub lot: Option<u64>,
    /// The exact (hypergeometric) numbers for a lot of `lot` items instead of the large-lot binomial (T369).
    /// Needs a lot size. Off by default.
    pub exact_lot: bool,
}

impl Default for AcceptanceSpec {
    fn default() -> Self {
        AcceptanceSpec { aql: 0.01, ltpd: 0.05, alpha: 0.05, beta: 0.10, plan: None, lot: None, exact_lot: false }
    }
}

/// The plan and its numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct AcceptanceOutput {
    pub plan: SamplingPlan,
    /// Probability of acceptance at the AQL and at the LTPD.
    pub pa_aql: f64,
    pub pa_ltpd: f64,
    /// The AOQL and the fraction defective where it is reached, with a lot size.
    pub aoql: Option<(f64, f64)>,
    /// Whether the numbers are exact for a finite lot (T369) rather than the large-lot binomial.
    pub exact: bool,
    /// The OC curve: fractions defective and probabilities of acceptance (and AOQ, ATI with a lot size).
    pub p: Vec<f64>,
    pub pa: Vec<f64>,
    pub aoq: Vec<f64>,
    pub ati: Vec<f64>,
}

fn bad(e: acc::AcceptanceError) -> AnalysisError {
    AnalysisError::BadOption(e.to_string())
}

/// Designs or checks the plan and computes its curves. With `exact_lot` the lot is finite: the numbers are
/// hypergeometric, the AQL and LTPD are whole defective items, and the curve's fractions are `defectives / lot`.
pub fn acceptance_sampling(spec: &AcceptanceSpec) -> Result<AcceptanceOutput, AnalysisError> {
    if spec.exact_lot && spec.lot.is_none() {
        return Err(AnalysisError::BadOption("the exact curve needs a lot size".to_string()));
    }
    let plan = match spec.plan {
        Some((n, c)) => {
            let plan = SamplingPlan { n, c };
            acc::check_plan(plan).map_err(bad)?;
            plan
        }
        None => match spec.lot {
            Some(lot) if spec.exact_lot => {
                acc::design_lot(spec.aql, spec.ltpd, spec.alpha, spec.beta, lot).map_err(bad)?
            }
            _ => acc::design(spec.aql, spec.ltpd, spec.alpha, spec.beta).map_err(bad)?,
        },
    };
    if let Some(lot) = spec.lot
        && lot < plan.n
    {
        return Err(AnalysisError::BadOption(format!("the lot size ({lot}) is smaller than the sample ({})", plan.n)));
    }
    if let (Some(lot), true) = (spec.lot, spec.exact_lot) {
        acc::check_exact(plan, lot).map_err(bad)?;
        // A plan by hand passes no design check; as a count of items a negative or NaN fraction would become 0.
        for (name, v) in [("AQL", spec.aql), ("LTPD", spec.ltpd)] {
            if !(0.0..=1.0).contains(&v) {
                return Err(AnalysisError::BadOption(format!("{name} must be from 0 to 1, not {v}")));
            }
        }
        return Ok(exact_output(spec, plan, lot));
    }
    let p = acc::curve_fractions(plan, spec.ltpd.max(spec.aql), 101);
    let pa: Vec<f64> = p.iter().map(|&x| acc::accept_probability(plan, x)).collect();
    let (aoq, ati) = match spec.lot {
        Some(lot) => {
            (p.iter().map(|&x| acc::aoq(plan, lot, x)).collect(), p.iter().map(|&x| acc::ati(plan, lot, x)).collect())
        }
        None => (Vec::new(), Vec::new()),
    };
    Ok(AcceptanceOutput {
        plan,
        pa_aql: acc::accept_probability(plan, spec.aql),
        pa_ltpd: acc::accept_probability(plan, spec.ltpd),
        aoql: spec.lot.map(|lot| acc::aoql(plan, lot)),
        exact: false,
        p,
        pa,
        aoq,
        ati,
    })
}

/// The exact numbers of [`acceptance_sampling`] for a lot of `lot` items (T369).
fn exact_output(spec: &AcceptanceSpec, plan: SamplingPlan, lot: u64) -> AcceptanceOutput {
    let (d_aql, d_ltpd) = (acc::defectives(lot, spec.aql), acc::defectives(lot, spec.ltpd));
    let ds = acc::curve_defectives(plan, lot, d_ltpd);
    let p: Vec<f64> = ds.iter().map(|&d| d as f64 / lot as f64).collect();
    AcceptanceOutput {
        plan,
        pa_aql: acc::accept_probability_lot(plan, lot, d_aql),
        pa_ltpd: acc::accept_probability_lot(plan, lot, d_ltpd),
        aoql: Some(acc::aoql_lot(plan, lot)),
        exact: true,
        pa: ds.iter().map(|&d| acc::accept_probability_lot(plan, lot, d)).collect(),
        aoq: ds.iter().map(|&d| acc::aoq_lot(plan, lot, d)).collect(),
        ati: ds.iter().map(|&d| acc::ati_lot(plan, lot, d)).collect(),
        p,
    }
}

impl Project {
    /// Runs Acceptance Sampling and puts the result in a new workbook: sheet `Plan` (the quantities and their
    /// values) and sheet `OC Curve` (fraction defective, probability of acceptance, and AOQ and ATI with a lot
    /// size), with a line graph of the OC curve.
    pub fn acceptance_sampling(&mut self, spec: &AcceptanceSpec) -> Result<Report, AnalysisError> {
        let out = acceptance_sampling(spec)?;
        let book = self.add_workbook("Acceptance Sampling");
        let mut rows: Vec<(&str, f64)> = vec![
            ("Sample size n", out.plan.n as f64),
            ("Acceptance number c", out.plan.c as f64),
            ("AQL", spec.aql),
            ("LTPD", spec.ltpd),
            ("P(accept) at AQL", out.pa_aql),
            ("P(accept) at LTPD", out.pa_ltpd),
            ("Producer's risk", 1.0 - out.pa_aql),
            ("Consumer's risk", out.pa_ltpd),
        ];
        if let (Some(lot), Some((q, at))) = (spec.lot, out.aoql) {
            rows.extend([("Lot size", lot as f64), ("AOQL", q), ("Fraction defective at AOQL", at)]);
        }
        if let (Some(lot), true) = (spec.lot, out.exact) {
            rows.extend([
                ("Defective items at AQL", acc::defectives(lot, spec.aql) as f64),
                ("Defective items at LTPD", acc::defectives(lot, spec.ltpd) as f64),
            ]);
        }
        let labels: Vec<String> = rows.iter().map(|r| r.0.to_string()).collect();
        let values: Vec<f64> = rows.iter().map(|r| r.1).collect();
        let quantity = self.add_column(book, 0, Designation::Label, ColumnData::text(labels)).expect("new book");
        let value = self.add_column(book, 0, Designation::Y, ColumnData::numeric(values)).expect("new book");
        for (id, name) in [(quantity, "Quantity"), (value, "Value")] {
            if let Some(c) = self.column_mut(id) {
                c.long_name = name.to_string();
            }
        }
        if let Some(b) = self.workbook_mut(book) {
            b.sheets[0].name = "Plan".to_string();
            b.sheets.push(Worksheet::new("OC Curve"));
        }
        let mut curve =
            vec![("Fraction Defective", Designation::X, out.p.clone()), ("P(accept)", Designation::Y, out.pa.clone())];
        if spec.lot.is_some() {
            curve.push(("AOQ", Designation::Y, out.aoq.clone()));
            curve.push(("ATI", Designation::Y, out.ati.clone()));
        }
        let mut pa_column = None;
        for (name, designation, data) in curve {
            let id = self.add_column(book, 1, designation, ColumnData::numeric(data)).expect("the sheet was added");
            if let Some(c) = self.column_mut(id) {
                c.long_name = name.to_string();
            }
            if name == "P(accept)" {
                pa_column = Some(id);
            }
        }
        let graph = self.add_graph(Template::Line);
        if let Some(id) = pa_column {
            self.add_plot(graph, 0, id).map_err(|e| AnalysisError::BadOption(e.to_string()))?;
        }
        let mut notes = vec![format!(
            "Plan: sample {} items, accept the lot with at most {} defective. P(accept) {:.4} at AQL {} and {:.4} at LTPD {}.",
            out.plan.n, out.plan.c, out.pa_aql, spec.aql, out.pa_ltpd, spec.ltpd
        )];
        if let Some((q, at)) = out.aoql {
            notes.push(format!("AOQL {q:.6} at a fraction defective of {at:.6}."));
        }
        if out.exact {
            let lot = spec.lot.unwrap_or_default();
            notes.push(format!(
                "Exact (hypergeometric) for a lot of {lot}; AQL is {} and LTPD {} defective items.",
                acc::defectives(lot, spec.aql),
                acc::defectives(lot, spec.ltpd)
            ));
        }
        Ok(Report {
            book,
            sheet: 0,
            new_columns: Vec::new(),
            new_sheet: Some(0),
            more_sheets: Vec::new(),
            new_graph: Some(graph),
            more_graphs: Vec::new(),
            table: None,
            message: format!("Acceptance Sampling: n = {}, c = {}", out.plan.n, out.plan.c),
            notes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_designed_plan_fills_a_book_and_draws_the_oc_curve() {
        let mut p = Project::new();
        let spec = AcceptanceSpec { lot: Some(1000), ..AcceptanceSpec::default() };
        let r = p.acceptance_sampling(&spec).unwrap();
        let b = p.workbook(r.book).unwrap();
        assert_eq!(b.sheets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Plan", "OC Curve"]);
        // scipy: AQL 1 %, LTPD 5 %, risks 5 % and 10 % give n 132, c 3 (tools/acceptance-ref.py).
        assert_eq!(b.sheets[0].columns[1].numeric().unwrap()[..2], [132.0, 3.0]);
        assert_eq!(b.sheets[0].columns[0].shown_text(8), "Lot size");
        assert_eq!(b.sheets[1].columns.len(), 4, "p, P(accept), AOQ, ATI");
        let g = p.graph(r.new_graph.unwrap()).unwrap();
        assert_eq!(g.layers[0].plots.len(), 1);
        assert!(r.message.contains("n = 132"));
    }

    #[test]
    fn an_exact_curve_is_hypergeometric_for_a_finite_lot() {
        // T369: the curve's fractions are whole items of the lot, and each probability is the exact one.
        let mut p = Project::new();
        let exact = AcceptanceSpec { plan: Some((50, 1)), lot: Some(1000), exact_lot: true, ..Default::default() };
        let r = p.acceptance_sampling(&exact).unwrap();
        let b = p.workbook(r.book).unwrap();
        let x = b.sheets[1].columns[0].numeric().unwrap().to_vec();
        let pa = b.sheets[1].columns[1].numeric().unwrap().to_vec();
        assert_eq!(b.sheets[1].columns.len(), 4, "p, P(accept), AOQ, ATI");
        for (&v, &q) in x.iter().zip(&pa) {
            let d = (v * 1000.0).round() as u64;
            assert!((v * 1000.0 - d as f64).abs() < 1e-9, "{v} is not a whole number of items");
            assert!((q - acc::accept_probability_lot(SamplingPlan { n: 50, c: 1 }, 1000, d)).abs() < 1e-15);
        }
        assert!(
            r.notes.iter().any(|n| n.starts_with("Exact (hypergeometric) for a lot of 1000; AQL is 10")),
            "{:?}",
            r.notes
        );
        // The Plan sheet names the defective items too (spec 39), and the OC sheet's AOQ and ATI follow the
        // hypergeometric probability of each row: AOQ = p Pa (N - n) / N, ATI = n + (1 - Pa) (N - n).
        let plan_sheet = &b.sheets[0];
        let at = |label: &str| {
            let i = (0..plan_sheet.columns[0].len()).find(|&i| plan_sheet.columns[0].shown_text(i) == label);
            plan_sheet.columns[1].numeric().unwrap()[i.expect(label)]
        };
        assert_eq!(at("Defective items at AQL"), 10.0);
        assert_eq!(at("Defective items at LTPD"), 50.0);
        let aoq = b.sheets[1].columns[2].numeric().unwrap().to_vec();
        let ati = b.sheets[1].columns[3].numeric().unwrap().to_vec();
        for i in 0..x.len() {
            let q = pa[i];
            assert!((aoq[i] - x[i] * q * 0.95).abs() < 1e-12, "AOQ at {}", x[i]);
            assert!((ati[i] - (50.0 + (1.0 - q) * 950.0)).abs() < 1e-9, "ATI at {}", x[i]);
        }
        // The large-lot binomial answers differently at the same fractions.
        let large = AcceptanceSpec { plan: Some((50, 1)), lot: Some(1000), ..Default::default() };
        let l = acceptance_sampling(&large).unwrap();
        assert!(
            l.p.iter()
                .zip(&l.pa)
                .any(|(&v, &q)| (q - acc::accept_probability(SamplingPlan { n: 50, c: 1 }, v)).abs() < 1e-15)
        );
        assert!((acceptance_sampling(&exact).unwrap().pa_ltpd - 0.27169117580505153).abs() < 1e-12);
        // Binomial at 5 % with n 50, c 1 is 0.2794; the exact value for 50 of 1000 items is 0.2717.
        assert!((l.pa_ltpd - 0.2794).abs() < 1e-3 && (l.pa_ltpd - 0.27169117580505153).abs() > 1e-3);
        // The exact curve needs a lot size, and a lot above its bound is refused rather than computed.
        assert!(acceptance_sampling(&AcceptanceSpec { lot: None, ..exact.clone() }).is_err());
        let huge = AcceptanceSpec { lot: Some(1_000_000_000_000), ..exact };
        assert!(acceptance_sampling(&huge).is_err());
    }

    #[test]
    fn the_exact_curve_refuses_an_aql_or_ltpd_outside_0_to_1() {
        // A negative or NaN fraction is not "0 defective items", which every plan accepts.
        let exact = AcceptanceSpec { plan: Some((50, 1)), lot: Some(100), exact_lot: true, ..Default::default() };
        for v in [-0.5, f64::NAN, 1.5] {
            let aql = acceptance_sampling(&AcceptanceSpec { aql: v, ..exact.clone() });
            assert!(matches!(&aql, Err(AnalysisError::BadOption(m)) if m.contains("AQL")), "AQL {v}: {aql:?}");
            let ltpd = acceptance_sampling(&AcceptanceSpec { ltpd: v, ..exact.clone() });
            assert!(matches!(&ltpd, Err(AnalysisError::BadOption(m)) if m.contains("LTPD")), "LTPD {v}: {ltpd:?}");
        }
        // The ends are lots without and with only defective items.
        let ends = acceptance_sampling(&AcceptanceSpec { aql: 0.0, ltpd: 1.0, ..exact }).unwrap();
        assert_eq!((ends.pa_aql, ends.pa_ltpd), (1.0, 0.0));
    }

    #[test]
    fn a_plan_by_hand_is_checked_and_a_lot_smaller_than_the_sample_is_refused() {
        let mut p = Project::new();
        let by_hand = AcceptanceSpec { plan: Some((50, 1)), ..AcceptanceSpec::default() };
        let r = p.acceptance_sampling(&by_hand).unwrap();
        assert_eq!(p.workbook(r.book).unwrap().sheets[1].columns.len(), 2, "no lot size: p and P(accept)");
        assert!(p.acceptance_sampling(&AcceptanceSpec { plan: Some((5, 5)), ..by_hand.clone() }).is_err());
        assert!(p.acceptance_sampling(&AcceptanceSpec { lot: Some(10), ..by_hand }).is_err());
    }
}
