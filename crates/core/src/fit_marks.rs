//! EC50 marks on dose-response fit graphs (T398; Origin 2027's "mark IC50/EC50 on dose-response fits", not in Origin
//! 2016, so the look is Argos's own; `docs/spec/fitting.md`, "EC50 marks").
//!
//! For a fit whose function has an EC50 (a parameter or a derived value) and two asymptotes, two dashed straight lines
//! in the fitted curve's colour cross where the curve passes the half response: a vertical one at the EC50 on the
//! plot's X scale (its logarithm when the function's X is the log dose, as in DoseResp), labelled `EC50 = number`
//! with the EC50 itself (the label takes the logarithm back), and a horizontal one at the half response, labelled with
//! its value. A function whose EC50 belongs to another curve (that without the
//! antagonist, DoseRespShift for example) is refused.
//! The marks are opt-in: Origin 2016's fit graphs, which Argos copies, have none.

use crate::fitting::FitOutcome;
use crate::graph::Dash;
use crate::ids::WindowId;
use crate::project::Project;
use crate::straight_line::{LabelNumber, StraightLine, StraightLineLabel};

/// Where the EC50 marks were drawn: the X position and the half response.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ec50Mark {
    pub x: f64,
    pub y: f64,
}

impl Project {
    /// Marks the EC50 of `outcome` on `graph` (the layer that draws the fitted curve, else the first).
    pub fn mark_ec50(&mut self, graph: WindowId, outcome: &FitOutcome) -> Result<Ec50Mark, String> {
        let model = &outcome.report.model;
        let param =
            |name: &str| outcome.report.params.iter().find(|p| p.name.eq_ignore_ascii_case(name)).map(|p| p.value);
        let ec50 = outcome
            .derived
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case("EC50"))
            .map(|(_, v)| *v)
            .or_else(|| param("EC50"))
            .ok_or_else(|| format!("the {model} fit has no EC50 to mark"))?;
        let (a1, a2) = [("A1", "A2"), ("Bt", "Tp"), ("Amin", "Amax")]
            .iter()
            .find_map(|(a, b)| Some((param(a)?, param(b)?)))
            .ok_or_else(|| format!("the {model} fit has no two asymptotes"))?;
        let y = 0.5 * (a1 + a2);
        let function =
            argos_fit::library::get(model).ok_or_else(|| format!("{model} is not a function of the library"))?;
        let params: Vec<f64> = outcome.report.params.iter().map(|p| p.value).collect();
        // The X of the curve is the dose or its logarithm: the one at which the curve is half way. Its label shows the
        // EC50 itself (T398): the rule that takes the X back to the EC50 goes with the line.
        let (x, x_rule) =
            [(ec50, LabelNumber::Value), (ec50.log10(), LabelNumber::PowerOfTen), (ec50.ln(), LabelNumber::PowerOfE)]
                .into_iter()
                .find(|(x, _)| x.is_finite() && (function.eval(&params, *x) - y).abs() <= 1e-6 * (a2 - a1).abs())
                .ok_or_else(|| {
                    format!("the EC50 of the {model} fit ({ec50}) is not at the half response of this curve")
                })?;
        let g = self.graph_mut(graph).ok_or_else(|| "the graph does not exist".to_string())?;
        let li = g.layers.iter().position(|l| l.plots.iter().any(|p| p.y == outcome.curve_y)).unwrap_or(0);
        let layer = g.layers.get_mut(li).ok_or_else(|| "the graph has no layer".to_string())?;
        let color =
            layer.plots.iter().find(|p| p.y == outcome.curve_y).map(|p| p.line.color).unwrap_or(crate::Color::BLACK);
        let marks = [
            (true, x, StraightLineLabel::Top, x_rule, "EC50"),
            (false, y, StraightLineLabel::Right, LabelNumber::Value, ""),
        ];
        for (vertical, value, location, label_number, label_name) in marks {
            let name = StraightLine::next_name(&layer.straight_lines, vertical);
            layer.straight_lines.push(StraightLine {
                color,
                width_pt: 1.0,
                dash: Dash::Dash,
                location,
                name,
                label_number,
                label_name: label_name.to_string(),
                ..StraightLine::new(vertical, value)
            });
        }
        Ok(Ec50Mark { x, y })
    }

    /// Whether `graph` shows the curve that `outcome` fitted (T398): one of its layers plots that column.
    pub fn shows_fit_curve(&self, graph: WindowId, outcome: &FitOutcome) -> bool {
        self.graph(graph).is_some_and(|g| g.layers.iter().any(|l| l.plots.iter().any(|p| p.y == outcome.curve_y)))
    }

    /// Marks the EC50 of each outcome of a multiple or global fit (T398). An outcome goes on the graph its fit already
    /// put its curve on; otherwise on `made`, the graph the caller made for the fits, when that graph shows the
    /// outcome's curve. An outcome whose curve is on no graph is not marked. An error (no EC50, say) is returned as
    /// `mark_ec50` returns it, and the marks made before it stay for the caller to undo.
    pub fn mark_ec50s(&mut self, outcomes: &[FitOutcome], made: Option<WindowId>) -> Result<Vec<Ec50Mark>, String> {
        let mut marks = Vec::new();
        for outcome in outcomes {
            let shown_on_made = made.filter(|&g| self.shows_fit_curve(g, outcome));
            let Some(graph) = outcome.graphs.first().copied().or(shown_on_made) else { continue };
            marks.push(self.mark_ec50(graph, outcome)?);
        }
        Ok(marks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{ColumnData, Designation};
    use crate::fitting::{FitModel, FitRequest, ParamSetting};

    #[test]
    fn a_dose_response_fit_is_marked_at_log_ec50_and_the_half_response() {
        let mut p = Project::new();
        let book = p.add_workbook("dr");
        // log10 dose from -3 to 1; a DoseResp curve with A1 = 5, A2 = 95, LOGx0 = -1, p = 1.2 and a little wobble.
        let xs: Vec<f64> = (0..21).map(|i| -3.0 + 0.2 * f64::from(i)).collect();
        let ys: Vec<f64> = xs
            .iter()
            .enumerate()
            .map(|(i, x)| 5.0 + 90.0 / (1.0 + 10f64.powf((-1.0 - x) * 1.2)) + 0.3 * (i as f64 * 1.7).sin())
            .collect();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(xs)).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(ys)).unwrap();
        let out = p.fit(&FitRequest::new(y, FitModel::BuiltIn("DoseResp".into()))).unwrap();
        let g = p.plot_fit(&out, y).unwrap();
        assert!(p.graph(g).unwrap().layers[0].straight_lines.is_empty(), "plot_fit alone draws no marks");
        let m = p.mark_ec50(g, &out).unwrap();
        let logx0 = out.report.params.iter().find(|q| q.name == "LOGx0").unwrap().value;
        assert!((m.x - logx0).abs() < 1e-9, "{} vs {logx0}", m.x);
        assert!((m.x + 1.0).abs() < 0.05 && (m.y - 50.0).abs() < 1.0, "{m:?}");
        let lines = &p.graph(g).unwrap().layers[0].straight_lines;
        assert_eq!(lines.len(), 2);
        assert!(lines[0].vertical && !lines[1].vertical);
        assert_eq!((lines[0].name.as_str(), lines[1].name.as_str()), ("vline", "hline"));
        // The vertical mark is labelled with the EC50 itself: the log dose's rule takes it back to 0.1 (T398).
        assert_eq!((lines[0].label_name.as_str(), lines[0].label_number), ("EC50", LabelNumber::PowerOfTen));
        assert!((lines[0].label_number.of(lines[0].value) - 0.1).abs() < 0.01, "{:?}", lines[0]);
        assert!(lines[1].label_name.is_empty() && lines[1].label_number == LabelNumber::Value);
        // A straight line has no EC50.
        let lin = p.fit(&FitRequest::new(y, FitModel::Linear)).unwrap();
        assert!(p.mark_ec50(g, &lin).is_err());
    }

    #[test]
    fn a_logistic_fit_is_marked_with_its_ec50_as_the_value() {
        // Logistic's X is the dose itself (T398): the mark is at the EC50 and its label shows that value.
        let mut p = Project::new();
        let book = p.add_workbook("lg");
        let xs: Vec<f64> = (0..21).map(|i| 0.02 * f64::from(i) + 0.01).collect();
        let ys: Vec<f64> = xs.iter().map(|x| 5.0 + 90.0 / (1.0 + (x / 0.2).powi(2))).collect();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(xs)).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(ys)).unwrap();
        let out = p.fit(&FitRequest::new(y, FitModel::BuiltIn("Logistic".into()))).unwrap();
        let g = p.plot_fit(&out, y).unwrap();
        let m = p.mark_ec50(g, &out).unwrap();
        assert!((m.x - 0.2).abs() < 0.01, "{m:?}");
        let line = &p.graph(g).unwrap().layers[0].straight_lines[0];
        assert_eq!((line.label_name.as_str(), line.label_number), ("EC50", LabelNumber::Value));
    }

    #[test]
    fn several_fits_on_one_graph_each_get_their_marks_in_their_own_colour() {
        // Two dose-response columns (LOGx0 -1 and 0.5) on one graph, fitted independently and then as a global fit.
        for shared in [None, Some(&[][..])] {
            let mut p = Project::new();
            let book = p.add_workbook("dr");
            let xs: Vec<f64> = (0..21).map(|i| -3.0 + 0.2 * f64::from(i)).collect();
            let curve = |logx0: f64| -> Vec<f64> {
                xs.iter()
                    .enumerate()
                    .map(|(i, x)| 5.0 + 90.0 / (1.0 + 10f64.powf((logx0 - x) * 1.2)) + 0.3 * (i as f64 * 1.7).sin())
                    .collect()
            };
            p.add_column(book, 0, Designation::X, ColumnData::numeric(xs.clone())).unwrap();
            let y1 = p.add_column(book, 0, Designation::Y, ColumnData::numeric(curve(-1.0))).unwrap();
            let y2 = p.add_column(book, 0, Designation::Y, ColumnData::numeric(curve(0.5))).unwrap();
            let g = p.plot_columns(crate::template::Template::Scatter, &[y1, y2]).unwrap();
            let requests = [y1, y2].map(|y| FitRequest::new(y, FitModel::BuiltIn("DoseResp".into())));
            let out = p.fit_multi(&requests, shared).unwrap();
            let marks = p.mark_ec50s(&out.outcomes, None).unwrap();
            assert_eq!(marks.len(), 2, "one mark per fitted curve");
            let layer = &p.graph(g).unwrap().layers[0];
            assert_eq!(layer.straight_lines.len(), 4, "two lines for each curve");
            for (outcome, expect) in out.outcomes.iter().zip([-1.0, 0.5]) {
                let colour = layer.plots.iter().find(|pl| pl.y == outcome.curve_y).unwrap().line.color;
                let vertical: Vec<_> =
                    layer.straight_lines.iter().filter(|l| l.vertical && l.color == colour).collect();
                assert_eq!(vertical.len(), 1, "one vertical mark in the colour of its curve");
                assert!((vertical[0].value - expect).abs() < 0.05, "{} vs {expect}", vertical[0].value);
                assert_eq!(layer.straight_lines.iter().filter(|l| !l.vertical && l.color == colour).count(), 1);
            }
        }
    }

    /// The functions of T780: a log dose under another parameter name, asymptotes under other names, and an EC50 that
    /// is not the middle of the fitted curve.
    #[test]
    fn the_mark_lies_on_the_curve_or_is_refused() {
        let fit = |name: &str, truth: &[f64], from: f64, to: f64, held: &[usize]| {
            let f = argos_fit::library::get(name).unwrap();
            let mut p = Project::new();
            let book = p.add_workbook("dr");
            let xs: Vec<f64> = (0..81).map(|i| from + (to - from) * f64::from(i) / 80.0).collect();
            let ys: Vec<f64> =
                xs.iter().enumerate().map(|(i, x)| f.eval(truth, *x) + 0.02 * (i as f64 * 1.7).sin()).collect();
            p.add_column(book, 0, Designation::X, ColumnData::numeric(xs)).unwrap();
            let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(ys)).unwrap();
            let mut request = FitRequest::new(y, FitModel::BuiltIn(name.into()));
            for &i in held {
                request.params.push(ParamSetting {
                    name: f.params[i].name.clone(),
                    initial: Some(truth[i]),
                    fixed: true,
                    ..Default::default()
                });
            }
            let out = p.fit(&request).unwrap();
            let g = p.plot_fit(&out, y).unwrap();
            p.mark_ec50(g, &out)
        };
        let m = fit("DoseResp5P", &[3.0, 94.0, -5.0, 0.9, 1.6], -9.0, 0.0, &[]).unwrap();
        assert!((m.x + 5.0).abs() < 0.01 && (m.y - 48.5).abs() < 0.1, "{m:?}");
        let m = fit("LogisticRichard5", &[3.0, 94.0, 2.0, 2.5, 1.0], 0.0, 12.0, &[4]).unwrap();
        assert!((m.x - 2.0).abs() < 0.01 && (m.y - 48.5).abs() < 0.1, "{m:?}");
        let m = fit("Boltzmann", &[3.0, 94.0, 2.0, 0.5], 0.0, 5.0, &[]).unwrap();
        assert!((m.x - 2.0).abs() < 0.01, "x0 is the natural logarithm of the EC50: {m:?}");
        let m = fit("Logistic5", &[3.0, 94.0, 2.0, 2.5, 1.5], 0.0, 12.0, &[4]).unwrap();
        let middle = 2.0 / (2f64.powf(1.0 / 1.5) - 1.0).powf(1.0 / 2.5);
        assert!((m.y - 48.5).abs() < 0.1 && (m.x - middle).abs() < 0.01, "{m:?}");
        let m = fit("OneSiteCompFitKi", &[94.0, 3.0, -7.0, 9.0, 1.0], -10.0, -2.0, &[3, 4]).unwrap();
        assert!((m.x + 6.0).abs() < 0.01, "log10 of Ki (1 + H1/H2): {m:?}");
        let e = fit("DoseRespShift", &[-5.0, 5.0, 3.0, 94.0, 0.9], -9.0, 0.0, &[1]).unwrap_err();
        assert!(e.contains("not at the half response"), "{e}");
    }

    /// A Boltzmann fit's x0 is the natural logarithm of its EC50, so the vertical mark is labelled with e^x0 (T398).
    #[test]
    fn a_boltzmann_mark_is_labelled_with_e_to_the_x0() {
        let f = argos_fit::library::get("Boltzmann").unwrap();
        let truth = [3.0, 94.0, 2.0, 0.5];
        let mut p = Project::new();
        let book = p.add_workbook("bz");
        let xs: Vec<f64> = (0..81).map(|i| 5.0 * f64::from(i) / 80.0).collect();
        let ys: Vec<f64> =
            xs.iter().enumerate().map(|(i, x)| f.eval(&truth[..], *x) + 0.02 * (i as f64 * 1.7).sin()).collect();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(xs)).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(ys)).unwrap();
        let out = p.fit(&FitRequest::new(y, FitModel::BuiltIn("Boltzmann".into()))).unwrap();
        let g = p.plot_fit(&out, y).unwrap();
        let m = p.mark_ec50(g, &out).unwrap();
        let line = &p.graph(g).unwrap().layers[0].straight_lines[0];
        assert!(line.vertical && line.value == m.x, "{line:?}");
        assert_eq!((line.label_name.as_str(), line.label_number), ("EC50", LabelNumber::PowerOfE));
        assert!((line.label_number.of(line.value) - 2f64.exp()).abs() < 0.01, "{line:?}");
    }
}
