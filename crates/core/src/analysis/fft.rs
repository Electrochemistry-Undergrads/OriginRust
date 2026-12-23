//! The FFT and IFFT tools of `Project::analyze` (Analysis > Signal Processing > FFT; analysis-tools.md 15 and 15.1):
//! the signal or spectrum is a column, or two with the real and the imaginary part (T765). The transforms are in
//! `argos_calc::fft`; this file reads the columns, writes the result sheet and plans the result graphs.

use super::*;

/// What [`Tool::Fft`] does (Origin's Signal Processing > FFT > FFT, `fft1`, measured;
/// analysis-tools.md 15).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FftSpec {
    pub options: FftOptions,
    /// Take the sampling interval from the input's X column (its mean step; 1 without X) instead of
    /// `options.interval`.
    pub auto_interval: bool,
    /// The imaginary part of the signal, row by row with the input; none: a real signal. A complex signal gives a
    /// two-sided spectrum (Origin's `<auto>` spectrum type).
    pub imaginary: Option<ColumnId>,
    /// Insist on a one-sided spectrum: refused for a complex signal, whose negative frequencies differ.
    pub one_sided: bool,
    /// Result graphs, one of each per input.
    pub graphs: Vec<FftGraphKind>,
}

/// What [`Tool::Ifft`] does (Origin's Signal Processing > FFT > IFFT, `ifft1`, measured;
/// analysis-tools.md 15.1): the input columns are real parts of a spectrum.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct IfftSpec {
    /// The imaginary part, row by row with the input; none: 0.
    pub imaginary: Option<ColumnId>,
    pub options: IfftOptions,
    /// Take the sampling interval (the frequency step) from the input's X column.
    pub auto_interval: bool,
    /// Result graphs, of the kinds in [`FftGraphKind::IFFT`].
    pub graphs: Vec<FftGraphKind>,
}

/// A graph of columns of an FFT or IFFT result sheet (Origin's Quantities and Plots, documented).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FftGraphKind {
    /// Two panels: the amplitude above the phase.
    AmplitudePhase,
    /// Two panels: the power above the phase.
    PowerPhase,
    /// Both parts in one panel.
    RealImaginary,
    Real,
    Imaginary,
    Magnitude,
    Amplitude,
    Phase,
    Power,
    Db,
}

impl FftGraphKind {
    pub const FFT: [FftGraphKind; 10] = [
        FftGraphKind::AmplitudePhase,
        FftGraphKind::PowerPhase,
        FftGraphKind::RealImaginary,
        FftGraphKind::Real,
        FftGraphKind::Imaginary,
        FftGraphKind::Magnitude,
        FftGraphKind::Amplitude,
        FftGraphKind::Phase,
        FftGraphKind::Power,
        FftGraphKind::Db,
    ];
    /// The graphs an inverse FFT offers (Origin's `plot`).
    pub const IFFT: [FftGraphKind; 5] = [
        FftGraphKind::AmplitudePhase,
        FftGraphKind::Real,
        FftGraphKind::Imaginary,
        FftGraphKind::Amplitude,
        FftGraphKind::Phase,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FftGraphKind::AmplitudePhase => "Amplitude/Phase",
            FftGraphKind::PowerPhase => "Power/Phase",
            FftGraphKind::RealImaginary => "Real/Imaginary",
            FftGraphKind::Real => "Real",
            FftGraphKind::Imaginary => "Imaginary",
            FftGraphKind::Magnitude => "Magnitude",
            FftGraphKind::Amplitude => "Amplitude",
            FftGraphKind::Phase => "Phase",
            FftGraphKind::Power => "Power",
            FftGraphKind::Db => "dB",
        }
    }

    /// The long names of the plotted columns, panel by panel from the top.
    fn panels(self) -> &'static [&'static [&'static str]] {
        match self {
            FftGraphKind::AmplitudePhase => &[&["Amplitude"], &["Phase"]],
            FftGraphKind::PowerPhase => &[&["Power"], &["Phase"]],
            FftGraphKind::RealImaginary => &[&["Real", "Imaginary"]],
            FftGraphKind::Real => &[&["Real"]],
            FftGraphKind::Imaginary => &[&["Imaginary"]],
            FftGraphKind::Magnitude => &[&["Magnitude"]],
            FftGraphKind::Amplitude => &[&["Amplitude"]],
            FftGraphKind::Phase => &[&["Phase"]],
            FftGraphKind::Power => &[&["Power"]],
            FftGraphKind::Db => &[&["dB"]],
        }
    }
}

/// One result graph: the positions of the plotted columns in the result sheet, panel by panel from the top.
pub(super) struct FftGraph {
    title: String,
    panels: Vec<Vec<usize>>,
}

#[derive(Default)]
pub(super) struct FftOutput {
    pub on_sheet: Vec<SheetColumn>,
    pub graphs: Vec<FftGraph>,
    pub notes: Vec<String>,
}

impl FftOutput {
    /// Adds the columns of one input, all with the comment `what`, and its graphs.
    fn add(&mut self, what: &str, columns: Vec<(&str, &str, Vec<f64>)>, graphs: &[FftGraphKind]) {
        let first = self.on_sheet.len();
        let position = |name: &str| columns.iter().position(|c| c.0 == name).map(|i| first + i);
        for kind in graphs {
            let panels = kind.panels().iter().map(|p| p.iter().filter_map(|n| position(n)).collect()).collect();
            self.graphs.push(FftGraph { title: format!("{}, {what}", kind.label()), panels });
        }
        self.on_sheet.extend(columns.into_iter().enumerate().map(|(i, (name, units, data))| SheetColumn {
            designation: if i == 0 { Designation::X } else { Designation::Y },
            long_name: name.into(),
            units: units.into(),
            comments: what.to_string(),
            data: ColumnData::numeric(data),
        }));
    }
}

/// The imaginary part from column `id`: its values in the rows of `inp`, `n` of them. Masked and filtered cells are
/// missing, as in the input; a missing value is refused, and so is one beyond the end of the real part.
fn imaginary_part(
    p: &Project,
    id: ColumnId,
    inp: &Input,
    rows: RowRange,
    n: usize,
) -> Result<(String, Vec<f64>), AnalysisError> {
    let (_, sheet, c) = p.locate(id).ok_or(AnalysisError::NoSuchColumn(id))?;
    let name = c.short_name.clone();
    let v = sheet.values_of(c).ok_or_else(|| AnalysisError::NotNumeric(name.clone()))?;
    // The input ends with its own column; the imaginary part may go on, which is an error unless the range ends there.
    let end = v.len().min(match rows {
        RowRange::All => usize::MAX,
        RowRange::Rows(_, to) => to,
        RowRange::XBetween(..) => inp.last + 1,
    });
    let rows = v.get(inp.first..end).unwrap_or(&[]);
    if let Some(i) = (0..n).find(|&i| !rows.get(i).is_some_and(|x| x.is_finite())) {
        return Err(AnalysisError::BadOption(format!(
            "column {name} has missing values (row {}); column {}, the real part, has a value there",
            inp.first + i + 1,
            inp.short
        )));
    }
    if let Some(i) = (n..rows.len()).find(|&i| !rows[i].is_nan()) {
        return Err(AnalysisError::BadOption(format!(
            "column {}, the real part, has no value in row {}, where column {name} has one",
            inp.short,
            inp.first + i + 1
        )));
    }
    Ok((name, rows[..n].to_vec()))
}

fn interval(auto: bool, given: f64, inp: &Input) -> Result<f64, AnalysisError> {
    let d = if auto { auto_interval(inp.xs()) } else { given };
    if d.is_finite() && d > 0.0 {
        Ok(d)
    } else {
        Err(AnalysisError::BadOption(format!("{d} is not a usable interval")))
    }
}

/// Refuses a window that is 0 at every point (two points and a window with 0 at its ends).
fn check_window(window: FftWindow, n: usize, name: &str) -> Result<(), AnalysisError> {
    if calc::fft_window(window, n).iter().all(|w| *w == 0.0) {
        return Err(AnalysisError::BadOption(format!(
            "{name}: the {window:?} window is 0 at all {n} points; choose another window"
        )));
    }
    Ok(())
}

pub(super) fn run_fft(
    spec: &FftSpec,
    p: &Project,
    rows: RowRange,
    inputs: &[Input],
) -> Result<FftOutput, AnalysisError> {
    let mut out = FftOutput::default();
    for inp in inputs {
        let re = signal_values(inp.ys(), &inp.short)?;
        let imaginary = spec.imaginary.map(|id| imaginary_part(p, id, inp, rows, re.len())).transpose()?;
        let mut o = spec.options;
        o.interval = interval(spec.auto_interval, o.interval, inp)?;
        check_window(o.window, re.len(), &inp.short)?;
        let mut what = format!("FFT of {}", inp.short);
        if let Some((name, im)) = &imaginary {
            what.push_str(&format!(" + i {name}"));
            if im.iter().all(|v| *v == 0.0) {
                out.notes
                    .push(format!("{what}: the imaginary part is 0 in every row, so the signal is taken as real."));
            } else if spec.one_sided {
                return Err(AnalysisError::BadOption(format!(
                    "{what}: a one-sided spectrum needs a real signal. The negative frequencies of a complex signal \
                     are not the mirror image of the positive ones; choose Two-sided or Auto"
                )));
            }
        }
        what.push_str(&inp.range_note());
        let r = calc::fft_spectrum_complex(&re, imaginary.as_ref().map(|(_, v)| v.as_slice()), &o);
        let columns = vec![
            ("Frequency", "", r.frequency),
            ("Real", "", r.real),
            ("Imaginary", "", r.imaginary),
            ("Magnitude", "", r.magnitude),
            ("Amplitude", inp.units.as_str(), r.amplitude),
            ("Phase", "Degrees", r.phase),
            ("Power", "", r.power),
            ("dB", "dB", r.db),
        ];
        out.add(&what, columns, &spec.graphs);
    }
    Ok(out)
}

pub(super) fn run_ifft(
    spec: &IfftSpec,
    p: &Project,
    rows: RowRange,
    inputs: &[Input],
) -> Result<FftOutput, AnalysisError> {
    if let Some(kind) = spec.graphs.iter().find(|k| !FftGraphKind::IFFT.contains(k)) {
        return Err(AnalysisError::BadOption(format!("an inverse FFT has no {} graph", kind.label())));
    }
    let mut out = FftOutput::default();
    for inp in inputs {
        let re = signal_values(inp.ys(), &inp.short)?;
        let imaginary = spec.imaginary.map(|id| imaginary_part(p, id, inp, rows, re.len())).transpose()?;
        let mut o = spec.options;
        o.interval = interval(spec.auto_interval, o.interval, inp)?;
        check_window(o.window, re.len(), &inp.short)?;
        let mut what = format!("IFFT of {}", inp.short);
        if let Some((name, _)) = &imaginary {
            what.push_str(&format!(" + i {name}"));
        }
        what.push_str(&inp.range_note());
        if o.window != FftWindow::Rectangle {
            what.push_str(&format!(", {:?} window {}", o.window, if o.undo_window { "undone" } else { "applied" }));
        }
        let r = calc::ifft_spectrum(&re, imaginary.as_ref().map(|(_, v)| v.as_slice()), &o);
        let lost: Vec<String> = (0..re.len()).filter(|&i| r.real[i].is_nan()).map(|i| (i + 1).to_string()).collect();
        if !lost.is_empty() {
            out.notes.push(format!(
                "{what}: row{} {} of the result {} missing. The window is 0 there, so the FFT does not hold these \
                 values and they cannot be recovered.",
                if lost.len() == 1 { "" } else { "s" },
                lost.join(" and "),
                if lost.len() == 1 { "is" } else { "are" },
            ));
        }
        let columns = vec![
            ("Time", "", r.time),
            ("Real", "", r.real),
            ("Imaginary", "", r.imaginary),
            ("Amplitude", "", r.amplitude),
            ("Phase", "Degrees", r.phase),
        ];
        out.add(&what, columns, &spec.graphs);
    }
    Ok(out)
}

impl Project {
    /// A result graph of an FFT or IFFT: line plots of the new sheet's columns, the panels stacked with one X axis.
    pub(super) fn fft_graph(&mut self, ids: &[ColumnId], plan: &FftGraph) -> WindowId {
        use crate::panels::{PanelLayout, PanelOrder, PanelPage};
        let template = crate::template::Template::Line;
        let groups: Vec<Vec<ColumnId>> = plan.panels.iter().map(|p| p.iter().map(|&i| ids[i]).collect()).collect();
        let graph = if groups.len() == 1 {
            self.add_graph(template)
        } else {
            let layout =
                PanelLayout { order: PanelOrder::TopDown, page: PanelPage::Keep, ..PanelLayout::stack(groups.len()) };
            self.plot_panels(template, &groups, &layout).expect("the new columns exist")
        };
        if let [group] = groups.as_slice() {
            for y in group {
                self.add_plot(graph, 0, *y).expect("the graph and the new columns exist");
            }
        }
        let g = self.graph_mut(graph).expect("just made");
        g.long_name = plan.title.clone();
        for l in &mut g.layers {
            // One curve needs no legend: the axis title names it.
            l.legend.visible = l.plots.len() > 1;
            if l.plots.len() > 1 {
                l.apply_palette();
                // The automatic names would be the comments of the columns, which are the same for both.
                l.legend.text = Some("\\l(1) Real\n\\l(2) Imaginary".into());
                l.y_axis.title = Some("Real, Imaginary".into());
            }
        }
        graph
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis_link::LinkTool;
    use crate::book_template::BookTemplate;
    use crate::column::{FormulaState, RecalcMode};

    const RE: [f64; 6] = [1.0, 3.0, -2.0, 4.0, 0.0, 5.0];
    const IM: [f64; 6] = [0.5, -1.0, 2.0, 0.0, 3.0, -0.5];

    /// A sheet with the time (step 0.5), the two parts and a column of zeros.
    fn project() -> (Project, WindowId, [ColumnId; 3]) {
        let mut p = Project::new();
        let book = p.add_workbook("signal");
        p.add_column(book, 0, Designation::X, ColumnData::numeric((0..6).map(|i| f64::from(i) * 0.5).collect()))
            .unwrap();
        let ids = [RE.to_vec(), IM.to_vec(), vec![0.0; 6]]
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap());
        (p, book, ids)
    }

    fn request(column: ColumnId, tool: Tool) -> Request {
        Request { columns: vec![column], rows: RowRange::All, tool }
    }

    fn fft(imaginary: ColumnId) -> FftSpec {
        FftSpec { imaginary: Some(imaginary), auto_interval: true, ..Default::default() }
    }

    fn values(p: &Project, id: ColumnId) -> Vec<f64> {
        p.numeric(id).unwrap().to_vec()
    }

    #[test]
    fn a_complex_signal_gives_a_two_sided_spectrum_and_the_inverse_undoes_the_window() {
        let (mut p, _, [re, im, _]) = project();
        for (window, ends_lost) in [(FftWindow::Hamming, false), (FftWindow::Hanning, true)] {
            let options = FftOptions { window, ..Default::default() };
            let r = p.analyze(&request(re, Tool::Fft(FftSpec { options, ..fft(im) }))).unwrap();
            let f = values(&p, r.new_columns[0]);
            let third = 1.0 / 3.0;
            assert!(
                f.iter().zip([-2.0, -1.0, 0.0, 1.0, 2.0, 3.0]).all(|(a, k)| (a - k * third).abs() < 1e-15),
                "{f:?}"
            );
            assert_eq!(p.column(r.new_columns[1]).unwrap().comments, "FFT of B + i C");
            let back = IfftSpec {
                imaginary: Some(r.new_columns[2]),
                options: IfftOptions { window, undo_window: true, ..Default::default() },
                auto_interval: true,
                ..Default::default()
            };
            let b = p.analyze(&request(r.new_columns[1], Tool::Ifft(back))).unwrap();
            let (t, x, y) = (values(&p, b.new_columns[0]), values(&p, b.new_columns[1]), values(&p, b.new_columns[2]));
            for i in 0..6 {
                assert!((t[i] - i as f64 * 0.5).abs() < 1e-14);
                if ends_lost && (i == 0 || i == 5) {
                    assert!(x[i].is_nan() && y[i].is_nan());
                } else {
                    assert!((x[i] - RE[i]).abs() < 1e-14 && (y[i] - IM[i]).abs() < 1e-14, "{window:?} row {i}");
                }
            }
            let what = &p.column(b.new_columns[1]).unwrap().comments;
            assert_eq!(*what, format!("IFFT of B + i C, {window:?} window undone"));
            assert_eq!(b.notes.len(), usize::from(ends_lost));
            if ends_lost {
                assert!(b.notes[0].contains("rows 1 and 6 of the result are missing"), "{}", b.notes[0]);
            }
        }
    }

    #[test]
    fn one_sided_needs_a_real_signal() {
        let (mut p, _, [re, im, zeros]) = project();
        let one_sided = |c| Tool::Fft(FftSpec { one_sided: true, ..fft(c) });
        let e = p.analyze(&request(re, one_sided(im))).unwrap_err().to_string();
        assert!(e.contains("one-sided spectrum needs a real signal"), "{e}");
        // A column of zeros is a real signal, and says so.
        let r = p.analyze(&request(re, one_sided(zeros))).unwrap();
        assert_eq!(values(&p, r.new_columns[0]).len(), 4);
        assert!(r.notes[0].contains("taken as real"), "{}", r.notes[0]);
    }

    #[test]
    fn rows_that_miss_one_part_are_refused() {
        let (mut p, book, [re, im, _]) = project();
        let run = |p: &mut Project, rows| {
            p.analyze(&Request { columns: vec![re], rows, tool: Tool::Fft(fft(im)) }).map_err(|e| e.to_string())
        };
        p.column_mut(im).unwrap().mask.insert(2);
        let e = run(&mut p, RowRange::All).unwrap_err();
        assert!(e.contains("column C has missing values (row 3)"), "{e}");
        // The same row counts in a row range, and a range without it works.
        let e = run(&mut p, RowRange::Rows(2, 5)).unwrap_err();
        assert!(e.contains("row 3"), "{e}");
        let r = run(&mut p, RowRange::Rows(4, 6)).unwrap();
        assert_eq!(p.column(r.new_columns[1]).unwrap().comments, "FFT of B + i C, rows 4 to 6");
        let want =
            calc::fft_spectrum_complex(&RE[3..], Some(&IM[3..]), &FftOptions { interval: 0.5, ..Default::default() });
        assert_eq!(values(&p, r.new_columns[1]), want.real);
        // The real part ends before the imaginary part.
        p.column_mut(im).unwrap().mask.clear();
        p.column_mut(re).unwrap().data = ColumnData::numeric(RE[..5].to_vec());
        let e = run(&mut p, RowRange::All).unwrap_err();
        assert!(e.contains("column B, the real part, has no value in row 6"), "{e}");
        assert_eq!(p.workbook(book).unwrap().sheets.len(), 2, "a refused run adds nothing");
        // Two points under a window that is 0 at both.
        let options = FftOptions { window: FftWindow::Hanning, ..Default::default() };
        let spec = FftSpec { options, ..Default::default() };
        let r = p.analyze(&Request { columns: vec![re], rows: RowRange::Rows(1, 2), tool: Tool::Fft(spec) });
        assert!(r.unwrap_err().to_string().contains("0 at all 2 points"));
    }

    #[test]
    fn graphs_are_made_on_request() {
        let (mut p, book, [re, im, _]) = project();
        let r = p.analyze(&request(re, Tool::Fft(fft(im)))).unwrap();
        assert!(r.new_graph.is_none() && r.more_graphs.is_empty(), "none by default");
        let spec = FftSpec { graphs: FftGraphKind::FFT.to_vec(), ..fft(im) };
        let columns = vec![re, im];
        let r =
            p.analyze(&Request { columns, rows: RowRange::All, tool: Tool::Fft(FftSpec { imaginary: None, ..spec }) });
        let r = r.unwrap();
        let graphs: Vec<WindowId> = r.new_graph.into_iter().chain(r.more_graphs).collect();
        assert_eq!(graphs.len(), 20, "each kind for each input");
        let sheet = p.workbook(book).unwrap().sheets.last().unwrap().clone();
        for (i, id) in graphs.iter().enumerate() {
            let kind = FftGraphKind::FFT[i % 10];
            let g = p.graph(*id).unwrap();
            let input = i / 10;
            assert_eq!(g.long_name, format!("{}, FFT of {}", kind.label(), ["B", "C"][input]));
            assert_eq!(g.layers.len(), kind.panels().len());
            let legends: Vec<bool> = g.layers.iter().map(|l| l.legend.visible).collect();
            assert_eq!(legends, vec![kind == FftGraphKind::RealImaginary; legends.len()]);
            for (l, names) in g.layers.iter().zip(kind.panels()) {
                let plotted: Vec<ColumnId> = l.plots.iter().map(|q| q.y).collect();
                let want: Vec<ColumnId> = names
                    .iter()
                    .map(|n| sheet.columns[input * 8..].iter().find(|c| c.long_name == *n).unwrap().id)
                    .collect();
                assert_eq!(plotted, want, "{kind:?}");
                assert!(l.plots.iter().all(|q| q.x == Some(sheet.columns[input * 8].id)));
            }
        }
        // The inverse FFT has fewer kinds.
        let spec = |graphs| Tool::Ifft(IfftSpec { graphs, ..Default::default() });
        let r = p.analyze(&request(re, spec(FftGraphKind::IFFT.to_vec()))).unwrap();
        assert_eq!(r.more_graphs.len(), 4);
        assert!(p.analyze(&request(re, spec(vec![FftGraphKind::Power]))).is_err());
    }

    #[test]
    fn a_linked_run_follows_both_parts_and_is_saved() {
        let (mut p, book, [re, im, _]) = project();
        let spec = FftSpec { graphs: vec![FftGraphKind::AmplitudePhase], ..fft(im) };
        let r = p.analyze_linked(&request(re, Tool::Fft(spec)), &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        let windows = p.windows.len();
        let before = p.clone();
        p.column_mut(im).unwrap().data = ColumnData::numeric(vec![1.0; 6]);
        assert!(p.update_analysis_links(&before).is_empty());
        let o = FftOptions { interval: 0.5, ..Default::default() };
        let want = calc::fft_spectrum_complex(&RE, Some(&[1.0; 6]), &o);
        assert_eq!(values(&p, r.new_columns[1]), want.real, "the same column, new values");
        assert_eq!(p.windows.len(), windows, "no second graph");
        let plotted = p.graph(r.new_graph.unwrap()).unwrap().layers[0].plots[0].y;
        assert_eq!(plotted, r.new_columns[4], "the graph shows the result columns");
        assert_eq!(p.book_operations(book)[0].inputs, [re, im]);
        // Saved and read back; a file of an earlier version has fewer options.
        let text = serde_json::to_string(&p.analysis_links).unwrap();
        let back: Vec<crate::analysis_link::AnalysisLink> = serde_json::from_str(&text).unwrap();
        assert_eq!(back, p.analysis_links);
        let old: LinkTool = serde_json::from_str(r#"{"Ifft":{"options":{"shift":false}}}"#).unwrap();
        let LinkTool::Ifft(old) = old else { panic!() };
        assert_eq!(old, IfftSpec { options: IfftOptions { shift: false, ..Default::default() }, ..Default::default() });
        // A template of the book reads its own imaginary column.
        let t = BookTemplate::analysis_from_workbook("t", &p, book).unwrap();
        let new = p.new_workbook_from_template(&t);
        let ids: Vec<ColumnId> = p.workbook(new).unwrap().sheets[0].columns.iter().map(|c| c.id).collect();
        assert_eq!(p.analysis_links.last().unwrap().sources(), [ids[1], ids[2]]);
        // Without its imaginary column the run is broken, not silently real.
        let before = p.clone();
        p.column_mut(im).unwrap().data = ColumnData::numeric(vec![1.0; 3]);
        assert_eq!(p.update_analysis_links(&before).len(), 1);
        let state = p.column(r.new_columns[1]).unwrap().analysis.unwrap().state;
        assert_eq!(state, FormulaState::Broken);
    }
}
