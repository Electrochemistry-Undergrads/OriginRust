//! The IIR Filter and FIR Filter tools of `Project::analyze` (Analysis > Signal Processing; T55,
//! analysis-tools.md 17). The filters are designed and applied by `argos_calc::{iir, fir}`; this
//! file reads the input, takes the sample frequency from the X column when the frequencies are in
//! Hz and writes the filtered column next to the input, with the filter in its comment. The forms of an IIR filter
//! that were asked for (SOS matrix, zeros and poles, state space, coefficients) go to sheets of their own, and
//! Apply IIR Filter reads such a sheet back (Origin's `dfilterapply`).

use super::*;
use argos_calc::{FilterModel, FirMethod, FirSpec, FreqUnit, IirFilter, IirSpec};
use serde::{Deserialize, Serialize};

/// Where [`IirApplySpec`] finds its filter (Origin's `struct`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FilterStructure {
    /// Second-order sections: the columns b0, b1, b2, a0, a1, a2 and, as a seventh, the gain.
    #[default]
    Sos,
    /// The coefficients: a column of the numerator and one of the denominator.
    Coefficients,
}

impl FilterStructure {
    pub fn label(self) -> &'static str {
        match self {
            FilterStructure::Sos => "SOS matrix",
            FilterStructure::Coefficients => "coefficients",
        }
    }

    /// How many columns the filter takes: the fewest and the most.
    pub fn columns(self) -> (usize, usize) {
        match self {
            FilterStructure::Sos => (6, 7),
            FilterStructure::Coefficients => (2, 2),
        }
    }
}

/// What [`Tool::IirApply`] does (Signal Processing > Apply IIR Filter; Origin's `dfilterapply`, documented, not
/// measured; analysis-tools.md 17.1): filters the inputs with a filter that stands in columns of a sheet.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct IirApplySpec {
    pub structure: FilterStructure,
    /// The columns of the filter, in the order of [`FilterStructure`].
    pub data: Vec<ColumnId>,
    pub forward_backward: bool,
}

fn error(e: calc::FilterError, name: &str) -> AnalysisError {
    AnalysisError::BadOption(format!("{name}: {e}"))
}

/// `1.5`, `20`, `0.123457`: six decimals at most, no trailing zeros.
fn num(v: f64) -> String {
    let s = format!("{v:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Frequencies (normalized, Nyquist = 1) as the user gave them: Hz with the sample frequency, or normalized.
fn freqs(wn: &[f64], unit: FreqUnit, fs: f64) -> String {
    let conv = |w: f64| if unit == FreqUnit::Hz { w * fs / 2.0 } else { w };
    let list = wn.iter().map(|w| num(conv(*w))).collect::<Vec<_>>().join(" to ");
    if unit == FreqUnit::Hz { format!("{list} Hz") } else { list }
}

fn word(r: calc::FilterResponse) -> &'static str {
    r.label()
}

/// The sheets of the forms of `filter` that `spec` asks for.
fn form_sheets(spec: &IirSpec, filter: &IirFilter, how: &str, sheets: &mut Vec<(&'static str, Vec<SheetColumn>)>) {
    let column = |name: &str, data: Vec<f64>| SheetColumn {
        designation: Designation::Y,
        long_name: name.to_string(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::numeric(data),
    };
    let mut add = |name: &'static str, mut columns: Vec<SheetColumn>| {
        // Which filter this is, once, on the first column.
        columns[0].comments = how.to_string();
        sheets.push((name, columns));
    };
    if spec.outputs.sos {
        let (rows, gain) = filter.sections_and_gain();
        let mut columns: Vec<SheetColumn> = ["b0", "b1", "b2", "a0", "a1", "a2"]
            .iter()
            .enumerate()
            .map(|(k, name)| column(name, rows.iter().map(|r| r[k]).collect()))
            .collect();
        columns.push(column("Gain", vec![gain]));
        add("SOS Matrix", columns);
    }
    if spec.outputs.zpk {
        let columns = vec![
            column("Zeros Re", filter.zeros.iter().map(|z| z.re).collect()),
            column("Zeros Im", filter.zeros.iter().map(|z| z.im).collect()),
            column("Poles Re", filter.poles.iter().map(|z| z.re).collect()),
            column("Poles Im", filter.poles.iter().map(|z| z.im).collect()),
            column("Gain", vec![filter.gain]),
        ];
        add("ZPK", columns);
    }
    if spec.outputs.state_space {
        // One block matrix [A B; C D]: the last column is B with D under it, the last row C.
        let rows = filter.state_space();
        let m = rows.len() - 1;
        let columns = (0..=m)
            .map(|k| {
                let name = if k < m { format!("A{} | C", k + 1) } else { "B | D".to_string() };
                column(&name, rows.iter().map(|r| r[k]).collect())
            })
            .collect();
        add("State Space", columns);
    }
    if spec.outputs.coefficients {
        let (b, a) = filter.coefficients();
        add("Coefficients", vec![column("Numerator", b), column("Denominator", a)]);
    }
}

/// The filter in the columns `data` of a sheet.
fn read_model(spec: &IirApplySpec, project: &Project) -> Result<(FilterModel, String), AnalysisError> {
    let bad = |text: String| AnalysisError::BadOption(text);
    let (least, most) = spec.structure.columns();
    if !(least..=most).contains(&spec.data.len()) {
        let want = match spec.structure {
            FilterStructure::Sos => "an SOS matrix takes 6 columns (b0, b1, b2, a0, a1, a2), or 7 with the gain",
            FilterStructure::Coefficients => "the coefficients take 2 columns, the numerator and the denominator",
        };
        return Err(bad(format!("{want}; {} were given", spec.data.len())));
    }
    let mut columns: Vec<Vec<f64>> = Vec::new();
    let mut from = String::new();
    for id in &spec.data {
        let (_, sheet, c) = project.locate(*id).ok_or(AnalysisError::NoSuchColumn(*id))?;
        let v = c.numeric().ok_or_else(|| AnalysisError::NotNumeric(c.short_name.clone()))?;
        // Blank cells below the values are not values.
        let end = v.iter().rposition(|x| !x.is_nan()).map_or(0, |i| i + 1);
        columns.push(v[..end].to_vec());
        from = sheet.name.clone();
    }
    let model = match spec.structure {
        FilterStructure::Coefficients => FilterModel::from_coefficients(&columns[0], &columns[1]),
        FilterStructure::Sos => {
            let gain = match columns.get(6).map(Vec::as_slice) {
                None => 1.0,
                Some([g]) => *g,
                Some(g) => {
                    return Err(bad(format!("the gain column must have one value, in its first row, not {}", g.len())));
                }
            };
            let n = columns[..6].iter().map(Vec::len).max().unwrap_or(0);
            let at = |k: usize, i: usize| columns[k].get(i).copied().unwrap_or(f64::NAN);
            let rows: Vec<[f64; 6]> = (0..n).map(|i| std::array::from_fn(|k| at(k, i))).collect();
            FilterModel::from_sos(&rows, gain)
        }
    };
    Ok((model.map_err(|e| error(e, "the filter"))?, from))
}

pub(super) fn run_apply(
    spec: &IirApplySpec,
    project: &Project,
    inputs: &[Input],
    beside: &mut Vec<NewColumn>,
    notes: &mut Vec<String>,
) -> Result<(), AnalysisError> {
    if let Some(inp) = inputs.iter().find(|i| spec.data.contains(&i.id)) {
        return Err(AnalysisError::BadOption(format!(
            "column {} is both a signal and a part of the filter",
            inp.short
        )));
    }
    let (model, from) = read_model(spec, project)?;
    if !model.is_stable() {
        notes.push(
            "The filter is not stable: it has a pole on or outside the unit circle, so its output can grow.".into(),
        );
    }
    let both = if spec.forward_backward { ", forward-backward" } else { "" };
    for inp in inputs {
        let y = signal_values(inp.ys(), &inp.short)?;
        let out = model.apply(&y, spec.forward_backward).map_err(|e| error(e, &inp.short))?;
        beside.push(NewColumn {
            after: inp.id,
            long_name: format!("{} IIR filtered", inp.name),
            units: inp.units.clone(),
            comments: format!(
                "IIR filter of {} ({} in {from}, order {}{both}){}",
                inp.short,
                spec.structure.label(),
                model.order(),
                inp.range_note()
            ),
            data: inp.aligned(&out),
        });
    }
    Ok(())
}

pub(super) fn run_iir(
    spec: &IirSpec,
    inputs: &[Input],
    beside: &mut Vec<NewColumn>,
    sheets: &mut Vec<(&'static str, Vec<SheetColumn>)>,
) -> Result<(), AnalysisError> {
    // Inputs with another X step have another filter; each filter is written once.
    let mut written: Vec<IirFilter> = Vec::new();
    for inp in inputs {
        let y = signal_values(inp.ys(), &inp.short)?;
        let fs = 1.0 / auto_interval(inp.xs());
        let filter = spec.design(Some(fs)).map_err(|e| error(e, "IIR filter"))?;
        let out = spec.apply(&filter, &y).map_err(|e| error(e, &inp.short))?;
        let fs_used = spec.sample_frequency.unwrap_or(fs);
        let mut how = format!("order {}, Fc {}", spec.shown_order(&filter), freqs(&filter.wn, spec.unit, fs_used));
        if spec.order.is_none() {
            how = format!("minimum {how}");
        }
        let kind = format!("{} {} IIR filter", spec.method.label(), word(spec.response));
        if !written.contains(&filter) {
            form_sheets(spec, &filter, &format!("{kind} ({how})"), sheets);
            written.push(filter);
        }
        if spec.forward_backward {
            how.push_str(", forward-backward");
        }
        beside.push(NewColumn {
            after: inp.id,
            long_name: format!("{} IIR filtered", inp.name),
            units: inp.units.clone(),
            comments: format!("{kind} of {} ({how}){}", inp.short, inp.range_note()),
            data: inp.aligned(&out),
        });
    }
    Ok(())
}

pub(super) fn run_fir(spec: &FirSpec, inputs: &[Input], beside: &mut Vec<NewColumn>) -> Result<(), AnalysisError> {
    for inp in inputs {
        let y = signal_values(inp.ys(), &inp.short)?;
        let fs = 1.0 / auto_interval(inp.xs());
        let filter = spec.design(Some(fs)).map_err(|e| error(e, "FIR filter"))?;
        let out = filter.apply(&y, spec.forward_backward).map_err(|e| error(e, &inp.short))?;
        let fs_used = spec.sample_frequency.unwrap_or(fs);
        let design = match (spec.method, spec.order) {
            (FirMethod::LeastSquares, _) => "least squares".to_string(),
            _ => format!("{} window", spec.window.label()),
        };
        let mut how = format!("order {}", filter.order());
        if spec.order.is_none() {
            how = format!("minimum {how}");
        }
        match (spec.method, spec.order) {
            (FirMethod::LeastSquares, _) => {
                let k = filter.edges.len() / 2;
                how.push_str(&format!(
                    ", pass {}, stop {}",
                    freqs(&filter.edges[..k], spec.unit, fs_used),
                    freqs(&filter.edges[k..], spec.unit, fs_used)
                ));
            }
            _ => how.push_str(&format!(", Fc {}", freqs(&filter.edges, spec.unit, fs_used))),
        }
        if spec.forward_backward {
            how.push_str(", forward-backward");
        }
        beside.push(NewColumn {
            after: inp.id,
            long_name: format!("{} FIR filtered", inp.name),
            units: inp.units.clone(),
            comments: format!(
                "{} {} FIR filter of {} ({how}){}",
                design,
                word(spec.response),
                inp.short,
                inp.range_note()
            ),
            data: inp.aligned(&out),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::RecalcMode;

    fn setup() -> (Project, ColumnId) {
        let mut p = Project::new();
        let book = p.add_workbook("Book1");
        let x: Vec<f64> = (0..20).map(|i| i as f64).collect();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0; 20])).unwrap();
        (p, y)
    }

    fn req(y: ColumnId, tool: Tool) -> Request {
        Request { columns: vec![y], rows: RowRange::All, tool }
    }

    #[test]
    fn iir_and_fir_runs_follow_their_input_and_survive_json() {
        for tool in [
            Tool::IirFilter(IirSpec { order: Some(2), cutoff: Some(0.2), ..IirSpec::default() }),
            Tool::FirFilter(FirSpec { order: Some(4), cutoff: Some(0.2), ..FirSpec::default() }),
        ] {
            let (mut p, y) = setup();
            assert!(Project::can_link(&tool));
            let r = p.analyze_linked(&req(y, tool), &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
            let out = r.new_columns[0];
            let before = p.clone();
            p.column_mut(y).unwrap().data = ColumnData::numeric(vec![3.0; 20]);
            assert!(p.update_analysis_links(&before).is_empty());
            let got = p.numeric(out).unwrap().to_vec();
            if matches!(p.analysis_links[0].tool, crate::analysis_link::LinkTool::FirFilter(_)) {
                assert!(got.iter().all(|v| (v - 3.0).abs() < 1e-9), "{got:?}");
            } else {
                // one way starts from zero state: the end has settled at the level, the start has not
                assert!((got[19] - 3.0).abs() < 1e-3 && (got[0] - 3.0).abs() > 1.0, "{got:?}");
            }
            let text = serde_json::to_string(&p).unwrap();
            let back: Project = serde_json::from_str(&text).unwrap();
            assert_eq!(back.analysis_links, p.analysis_links);
        }
    }

    fn gappy(values: Vec<f64>) -> (Project, ColumnId) {
        let mut p = Project::new();
        let book = p.add_workbook("Book1");
        let x: Vec<f64> = (0..values.len()).map(|i| i as f64).collect();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(values)).unwrap();
        (p, y)
    }

    fn both() -> [Tool; 2] {
        [
            Tool::IirFilter(IirSpec { order: Some(2), cutoff: Some(0.2), ..IirSpec::default() }),
            Tool::FirFilter(FirSpec { order: Some(4), cutoff: Some(0.2), ..FirSpec::default() }),
        ]
    }

    #[test]
    fn a_missing_value_inside_the_input_is_refused() {
        // a recursive filter would carry the NaN to the end of the column
        for tool in both() {
            let mut v = vec![1.0; 20];
            v[7] = f64::NAN;
            let (mut p, y) = gappy(v);
            let e = p.analyze(&req(y, tool)).unwrap_err();
            assert!(matches!(&e, AnalysisError::BadOption(m) if m.contains("missing values")), "{e:?}");
            assert!(p.analysis_links.is_empty());
        }
    }

    #[test]
    fn trailing_missing_values_are_left_missing_in_the_output() {
        for tool in both() {
            let mut v = vec![2.0; 20];
            v[16..].fill(f64::NAN);
            let (mut p, y) = gappy(v);
            let r = p.analyze(&req(y, tool)).unwrap();
            let got = p.numeric(r.new_columns[0]).unwrap().to_vec();
            assert_eq!(got.len(), 20);
            assert!(got[..16].iter().all(|v| v.is_finite()), "{got:?}");
            assert!(got[16..].iter().all(|v| v.is_nan()), "{got:?}");
        }
    }

    fn wave() -> (Project, crate::WindowId, ColumnId) {
        let (mut p, y) = gappy((0..60).map(|i| 2.0 + (0.4 * i as f64).sin() + (2.5 * i as f64).cos()).collect());
        let book = p.workbooks().next().unwrap().id;
        p.column_mut(y).unwrap().long_name = "Signal".into();
        (p, book, y)
    }

    fn all_forms() -> IirSpec {
        IirSpec {
            order: Some(4),
            cutoff: Some(0.2),
            outputs: calc::IirOutputs { sos: true, zpk: true, state_space: true, coefficients: true },
            ..IirSpec::default()
        }
    }

    fn near(a: &[f64], b: &[f64], tol: f64) {
        assert_eq!(a.len(), b.len());
        for (i, (a, b)) in a.iter().zip(b).enumerate() {
            assert!((a - b).abs() <= tol, "[{i}] {a} vs {b}");
        }
    }

    #[test]
    fn the_forms_of_the_filter_go_to_sheets_and_can_be_applied_again() {
        let (mut p, book, y) = wave();
        let r = p.analyze(&req(y, Tool::IirFilter(all_forms()))).unwrap();
        let names = |p: &Project| -> Vec<String> {
            p.workbook(book).unwrap().sheets.iter().skip(1).map(|s| s.name.clone()).collect()
        };
        assert_eq!(names(&p), ["SOS Matrix1", "ZPK1", "State Space1", "Coefficients1"]);
        assert_eq!((r.new_sheet, r.more_sheets.clone()), (None, vec![1, 2, 3, 4]), "the result is the column");
        assert!(r.message.contains("SOS Matrix1, ZPK1, State Space1, Coefficients1"), "{}", r.message);
        let sheets = p.workbook(book).unwrap().sheets.clone();
        let widths: Vec<usize> = sheets.iter().skip(1).map(|s| s.columns.len()).collect();
        assert_eq!(widths, [7, 5, 5, 2]);
        assert_eq!(sheets[1].columns[0].comments, "Butterworth low pass IIR filter (order 4, Fc 0.2 Hz)");
        assert_eq!((sheets[1].columns[0].len(), sheets[1].columns[6].len()), (2, 1));

        // The filtered column again, from the sheet of the sections and from the coefficients, both ways.
        let direct = p.numeric(r.new_columns[0]).unwrap().to_vec();
        let ids = |i: usize| sheets[i].columns.iter().map(|c| c.id).collect::<Vec<_>>();
        let apply =
            |structure, data, forward_backward| Tool::IirApply(IirApplySpec { structure, data, forward_backward });
        let r = p.analyze(&req(y, apply(FilterStructure::Sos, ids(1), false))).unwrap();
        near(p.numeric(r.new_columns[0]).unwrap(), &direct, 1e-13);
        let c = p.column(r.new_columns[0]).unwrap();
        assert_eq!(c.comments, "IIR filter of B (SOS matrix in SOS Matrix1, order 4)");
        assert_eq!(c.long_name, "Signal IIR filtered");
        let r = p.analyze(&req(y, apply(FilterStructure::Coefficients, ids(4), false))).unwrap();
        near(p.numeric(r.new_columns[0]).unwrap(), &direct, 1e-12);
        let both = IirSpec { forward_backward: true, outputs: Default::default(), ..all_forms() };
        let r = p.analyze(&req(y, Tool::IirFilter(both))).unwrap();
        assert!(r.more_sheets.is_empty() && r.new_sheet.is_none(), "no sheet without a box");
        let direct = p.numeric(r.new_columns[0]).unwrap().to_vec();
        let r = p.analyze(&req(y, apply(FilterStructure::Sos, ids(1), true))).unwrap();
        near(p.numeric(r.new_columns[0]).unwrap(), &direct, 1e-12);
    }

    #[test]
    fn a_filter_that_cannot_be_read_is_refused() {
        let (mut p, book, y) = wave();
        p.analyze(&req(y, Tool::IirFilter(all_forms()))).unwrap();
        let ids: Vec<ColumnId> = p.workbook(book).unwrap().sheets[1].columns.iter().map(|c| c.id).collect();
        let mut run = |structure, data: &[ColumnId]| {
            let spec = IirApplySpec { structure, data: data.to_vec(), forward_backward: false };
            p.analyze(&req(y, Tool::IirApply(spec))).unwrap_err().to_string()
        };
        assert!(run(FilterStructure::Sos, &ids[..5]).contains("6 columns"));
        assert!(run(FilterStructure::Coefficients, &ids[..3]).contains("2 columns"));
        assert!(run(FilterStructure::Coefficients, &[y, ids[0]]).contains("both a signal"));
        let mut twice = ids.clone();
        twice[6] = ids[0];
        assert!(run(FilterStructure::Sos, &twice).contains("one value"));
        p.column_mut(ids[3]).unwrap().data = ColumnData::numeric(vec![1.0]);
        let spec = IirApplySpec { data: ids.clone(), ..Default::default() };
        let e = p.analyze(&req(y, Tool::IirApply(spec))).unwrap_err().to_string();
        assert!(e.contains("row 2 of the SOS matrix"), "{e}");
    }

    #[test]
    fn an_unstable_filter_is_applied_with_a_note() {
        let (mut p, book, y) = wave();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
        let a = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, -1.0])).unwrap();
        let spec = |forward_backward| IirApplySpec {
            structure: FilterStructure::Coefficients,
            data: vec![b, a],
            forward_backward,
        };
        let r = p.analyze(&req(y, Tool::IirApply(spec(false)))).unwrap();
        assert!(r.notes[0].contains("not stable"), "{:?}", r.notes);
        assert!(p.analyze(&req(y, Tool::IirApply(spec(true)))).unwrap_err().to_string().contains("not stable"));
    }

    #[test]
    fn linked_sheets_are_replaced_in_place_and_an_applied_filter_follows_them() {
        let (mut p, book, y) = wave();
        let run = |spec| req(y, Tool::IirFilter(spec));
        let r = p.analyze_linked(&run(all_forms()), &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        let sos: Vec<ColumnId> = p.workbook(book).unwrap().sheets[1].columns.iter().map(|c| c.id).collect();
        let apply = Tool::IirApply(IirApplySpec { data: sos.clone(), ..Default::default() });
        let a = p.analyze_linked(&req(y, apply), &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        let text = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Project>(&text).unwrap().analysis_links, p.analysis_links);

        // Other data: the same sheets and columns, no copies.
        let before = p.clone();
        p.column_mut(y).unwrap().data = ColumnData::numeric((0..60).map(|i| (0.3 * i as f64).cos()).collect());
        assert!(p.update_analysis_links(&before).is_empty());
        assert_eq!(p.workbook(book).unwrap().sheets.len(), 5);
        assert_eq!(p.workbook(book).unwrap().sheets[0].columns.len(), 4);
        near(p.numeric(a.new_columns[0]).unwrap(), p.numeric(r.new_columns[0]).unwrap(), 1e-13);

        // Another cutoff: the sheet of the sections changes and the applied filter with it.
        let before = p.clone();
        let other = IirSpec { cutoff: Some(0.1), ..all_forms() };
        p.set_operation_tool(0, crate::analysis_link::LinkTool::IirFilter(other)).unwrap();
        assert!(p.update_analysis_links(&before).is_empty());
        assert_eq!(p.workbook(book).unwrap().sheets[1].columns[0].id, sos[0]);
        near(p.numeric(a.new_columns[0]).unwrap(), p.numeric(r.new_columns[0]).unwrap(), 1e-13);

        // Another order: the state-space sheet has another width, so the sheets are made anew and the old ones go.
        let other = IirSpec { order: Some(6), ..all_forms() };
        p.set_operation_tool(0, crate::analysis_link::LinkTool::IirFilter(other)).unwrap();
        let widths: Vec<usize> = p.workbook(book).unwrap().sheets.iter().skip(1).map(|s| s.columns.len()).collect();
        assert_eq!(widths, [7, 5, 7, 2]);
    }

    #[test]
    fn a_window_run_again_reports_where_its_sheets_are() {
        let (mut p, book, y) = wave();
        let to = OutputTarget::NextToInput;
        let (_, first) =
            p.analyze_linked_into(None, &req(y, Tool::IirFilter(all_forms())), &to, RecalcMode::Manual).unwrap();
        for order in [4, 6] {
            let tool = Tool::IirFilter(IirSpec { order: Some(order), ..all_forms() });
            let (r, _) = p.analyze_linked_into(Some(&first), &req(y, tool), &to, RecalcMode::Manual).unwrap();
            let sheets = &p.workbook(book).unwrap().sheets;
            assert_eq!((sheets.len(), r.new_sheet, r.more_sheets), (5, None, vec![1, 2, 3, 4]));
            assert_eq!(sheets[3].columns.len(), order + 1);
        }
    }

    #[test]
    fn each_sampling_has_its_own_filter_sheet() {
        let (mut p, book, y) = wave();
        let x = p.add_column(book, 0, Designation::X, ColumnData::numeric((0..60).map(|i| 0.5 * i as f64).collect()));
        x.unwrap();
        let v = p.numeric(y).unwrap().to_vec();
        let fast = p.add_column(book, 0, Designation::Y, ColumnData::numeric(v.clone())).unwrap();
        let same = p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
        let outputs = calc::IirOutputs { sos: true, ..Default::default() };
        let tool = Tool::IirFilter(IirSpec { outputs, ..all_forms() });
        let r = p.analyze(&Request { columns: vec![y, fast, same], rows: RowRange::All, tool }).unwrap();
        assert_eq!(r.more_sheets.len(), 2);
    }

    #[test]
    fn a_link_saved_before_the_rules_were_known_gives_what_it_gave() {
        // A link of an earlier file has no `origin_rules`: the order of a band counts the prototype, and the ends of
        // forward-backward filtering are scipy's.
        let (mut p, _, y) = wave();
        let spec = IirSpec {
            response: calc::FilterResponse::BandPass,
            order: Some(2),
            cutoff: Some(0.1),
            cutoff2: Some(0.2),
            forward_backward: true,
            ..IirSpec::default()
        };
        let r =
            p.analyze_linked(&req(y, Tool::IirFilter(spec)), &OutputTarget::NextToInput, RecalcMode::Manual).unwrap();
        let text = serde_json::to_string(&p.analysis_links[0]).unwrap();
        assert_eq!(text.matches(r#","origin_rules":true"#).count(), 1);
        let mut old = p.clone();
        old.analysis_links[0] = serde_json::from_str(&text.replace(r#","origin_rules":true"#, "")).unwrap();
        old.recalculate_analysis(0).unwrap();
        let v = p.numeric(y).unwrap();
        let f =
            calc::iir_filter(2, &[0.2, 0.4], calc::FilterResponse::BandPass, calc::IirMethod::Butterworth, 1.0, 80.0);
        near(old.numeric(r.new_columns[0]).unwrap(), &calc::sosfiltfilt(&f.unwrap().sos, v).unwrap(), 1e-12);
        assert_ne!(old.numeric(r.new_columns[0]).unwrap(), p.numeric(r.new_columns[0]).unwrap());
    }
}
