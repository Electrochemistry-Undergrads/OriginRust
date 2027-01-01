//! Analysis results that follow their input (the Recalculate choice of the analysis windows).
//!
//! A run made with Recalculate Auto or Manual is remembered as an [`AnalysisLink`]: the input columns,
//! the rows, the tool with its options, where the results went and which columns hold them. When a
//! column the run read changes, an Auto link is run again at once (inside the same undo step as the
//! edit) and a Manual link is marked pending until [`Project::recalculate_analysis`] is called. The
//! results are replaced in place, so graphs and formulas that refer to the result columns keep working.
//! Which tools can be linked is what [`LinkTool`] lists; the other tools run once. A run is linked only when
//! no result column is one that it reads, itself or through other linked results and formulas
//! ([`Project::can_link_run`]): repeated, it would run on its own result.
//! After an edit a link runs behind every link that writes a column it reads ([`run_order`]).

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

use argos_calc::{DiffOptions, FirSpec, IirSpec, NormalizeMethod, PeakOptions, ReduceOptions, SmoothOptions};
use serde::{Deserialize, Serialize};

use crate::analysis::{
    AnalysisError, AverageSpec, BaselineSpec, ColumnMathSpec, CurveMathSpec, CurveOperand, EnvelopeSpec, FftFilterSpec,
    FftSpec, FsdOptions, IfftSpec, IirApplySpec, IntegrateSpec, InterpSpec, IntersectSpec, MedianFilterSpec,
    NormalizeRef, OutputTarget, ReduceByGroupSpec, ReduceDupSpec, Report, Request, RowRange, SimulateCurveSpec,
    SimulateX, SubtractLineSpec, Tool, TraceInterpSpec, TranslateSpec,
};
use crate::cell_links::CellSet;
use crate::column::{AnalysisMark, FormulaState, RecalcMode};
use crate::fitting::find_xy::FindTable;
use crate::{ColumnId, Designation, Project};

/// The tools whose runs can be repeated, in a form that is saved with the project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LinkTool {
    Smooth(SmoothOptions),
    Integrate(IntegrateSpec),
    FindPeaks(PeakOptions),
    AverageCurves(AverageSpec),
    Intersect(IntersectSpec),
    PolygonArea,
    SubtractLine(SubtractLineSpec),
    ReduceX(ReduceOptions),
    ReduceByGroup(ReduceByGroupSpec),
    ReduceDup(ReduceDupSpec),
    Translate(TranslateSpec),
    MedianFilter(MedianFilterSpec),
    Fsd(FsdOptions),
    SimulateCurve(SimulateCurveSpec),
    IirFilter(IirSpec),
    FirFilter(FirSpec),
    IirApply(IirApplySpec),
    /// A sheet of Find X from Y or Find Y from X after a fit (T779). Made by a fit, not by an analysis window.
    FindXY(Box<FindTable>),
    Fft(FftSpec),
    Ifft(IfftSpec),
    Differentiate(DiffOptions),
    Normalize(NormalizeMethod),
    NormalizeRef(NormalizeRef),
    SubtractBaseline(BaselineSpec),
    Interpolate(InterpSpec),
    CurveMath(CurveMathSpec),
    ColumnMath(ColumnMathSpec),
    FftFilter(FftFilterSpec),
    Envelope(EnvelopeSpec),
    Hilbert,
    TraceInterp(TraceInterpSpec),
}

impl LinkTool {
    pub fn from_tool(tool: &Tool) -> Option<Self> {
        match tool {
            Tool::Smooth(o) => Some(LinkTool::Smooth(*o)),
            Tool::Integrate(s) => Some(LinkTool::Integrate(*s)),
            Tool::FindPeaks(o) => Some(LinkTool::FindPeaks(*o)),
            Tool::AverageCurves(s) => Some(LinkTool::AverageCurves(*s)),
            Tool::Intersect(s) => Some(LinkTool::Intersect(*s)),
            Tool::PolygonArea => Some(LinkTool::PolygonArea),
            Tool::SubtractLine(s) => Some(LinkTool::SubtractLine(*s)),
            Tool::ReduceX(o) => Some(LinkTool::ReduceX(*o)),
            Tool::ReduceByGroup(s) => Some(LinkTool::ReduceByGroup(s.clone())),
            Tool::ReduceDup(s) => Some(LinkTool::ReduceDup(*s)),
            Tool::Translate(s) => Some(LinkTool::Translate(*s)),
            Tool::MedianFilter(s) => Some(LinkTool::MedianFilter(*s)),
            Tool::Fsd(s) => Some(LinkTool::Fsd(*s)),
            // The graphs of the first run stay; a repeated run does not draw others (FFT and IFFT the same).
            Tool::SimulateCurve(s) => Some(LinkTool::SimulateCurve(SimulateCurveSpec { plot: false, ..s.clone() })),
            Tool::IirFilter(s) => Some(LinkTool::IirFilter(*s)),
            Tool::FirFilter(s) => Some(LinkTool::FirFilter(*s)),
            Tool::IirApply(s) => Some(LinkTool::IirApply(s.clone())),
            Tool::Fft(s) => Some(LinkTool::Fft(FftSpec { graphs: Vec::new(), ..s.clone() })),
            Tool::Ifft(s) => Some(LinkTool::Ifft(IfftSpec { graphs: Vec::new(), ..s.clone() })),
            Tool::Differentiate(o) => Some(LinkTool::Differentiate(*o)),
            Tool::Normalize(m) => Some(LinkTool::Normalize(*m)),
            Tool::NormalizeRef(r) => Some(LinkTool::NormalizeRef(*r)),
            Tool::SubtractBaseline(b) => Some(LinkTool::SubtractBaseline(*b)),
            Tool::Interpolate(s) => Some(LinkTool::Interpolate(*s)),
            Tool::CurveMath(s) => Some(LinkTool::CurveMath(*s)),
            Tool::ColumnMath(s) => Some(LinkTool::ColumnMath(*s)),
            Tool::FftFilter(s) => Some(LinkTool::FftFilter(*s)),
            Tool::Envelope(s) => Some(LinkTool::Envelope(*s)),
            Tool::Hilbert => Some(LinkTool::Hilbert),
            Tool::TraceInterp(s) => Some(LinkTool::TraceInterp(*s)),
            _ => None,
        }
    }

    /// The analysis tool that repeats the run; `None` for a table of a fit.
    pub fn tool(&self) -> Option<Tool> {
        Some(match self {
            LinkTool::Smooth(o) => Tool::Smooth(*o),
            LinkTool::Integrate(s) => Tool::Integrate(*s),
            LinkTool::FindPeaks(o) => Tool::FindPeaks(*o),
            LinkTool::AverageCurves(s) => Tool::AverageCurves(*s),
            LinkTool::Intersect(s) => Tool::Intersect(*s),
            LinkTool::PolygonArea => Tool::PolygonArea,
            LinkTool::SubtractLine(s) => Tool::SubtractLine(*s),
            LinkTool::ReduceX(o) => Tool::ReduceX(*o),
            LinkTool::ReduceByGroup(s) => Tool::ReduceByGroup(s.clone()),
            LinkTool::ReduceDup(s) => Tool::ReduceDup(*s),
            LinkTool::Translate(s) => Tool::Translate(*s),
            LinkTool::MedianFilter(s) => Tool::MedianFilter(*s),
            LinkTool::Fsd(s) => Tool::Fsd(*s),
            LinkTool::SimulateCurve(s) => Tool::SimulateCurve(s.clone()),
            LinkTool::IirFilter(s) => Tool::IirFilter(*s),
            LinkTool::FirFilter(s) => Tool::FirFilter(*s),
            LinkTool::IirApply(s) => Tool::IirApply(s.clone()),
            LinkTool::Fft(s) => Tool::Fft(s.clone()),
            LinkTool::Ifft(s) => Tool::Ifft(s.clone()),
            LinkTool::Differentiate(o) => Tool::Differentiate(*o),
            LinkTool::Normalize(m) => Tool::Normalize(*m),
            LinkTool::NormalizeRef(r) => Tool::NormalizeRef(*r),
            LinkTool::SubtractBaseline(b) => Tool::SubtractBaseline(*b),
            LinkTool::Interpolate(s) => Tool::Interpolate(*s),
            LinkTool::CurveMath(s) => Tool::CurveMath(*s),
            LinkTool::ColumnMath(s) => Tool::ColumnMath(*s),
            LinkTool::FftFilter(s) => Tool::FftFilter(*s),
            LinkTool::Envelope(s) => Tool::Envelope(*s),
            LinkTool::Hilbert => Tool::Hilbert,
            LinkTool::TraceInterp(s) => Tool::TraceInterp(*s),
            LinkTool::FindXY(_) => return None,
        })
    }

    /// The columns that the options name, beside the input columns of the link.
    pub(crate) fn columns_mut(&mut self) -> Vec<&mut ColumnId> {
        match self {
            LinkTool::Fft(FftSpec { imaginary, .. }) | LinkTool::Ifft(IfftSpec { imaginary, .. }) => {
                imaginary.iter_mut().collect()
            }
            LinkTool::SimulateCurve(SimulateCurveSpec { x: SimulateX::OfColumn(x), .. }) => vec![x],
            LinkTool::IirApply(s) => s.data.iter_mut().collect(),
            LinkTool::ReduceByGroup(s) => s.reference.iter_mut().collect(),
            LinkTool::NormalizeRef(NormalizeRef::Column { column, .. } | NormalizeRef::Cell { column, .. }) => {
                vec![column]
            }
            LinkTool::CurveMath(CurveMathSpec { operand: CurveOperand::Reference(c), .. })
            | LinkTool::ColumnMath(ColumnMathSpec { operand: CurveOperand::Reference(c), .. }) => vec![c],
            LinkTool::Interpolate(InterpSpec { at, .. }) => at.iter_mut().collect(),
            _ => Vec::new(),
        }
    }
}

/// One analysis run that is repeated when its input changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalysisLink {
    /// Auto or Manual.
    pub mode: RecalcMode,
    pub columns: Vec<ColumnId>,
    pub rows: RowRange,
    pub tool: LinkTool,
    pub output: OutputTarget,
    /// Every column the run wrote, in the order of [`Report::new_columns`].
    pub outputs: Vec<ColumnId>,
}

impl AnalysisLink {
    /// The run as a request; `None` for a table of a fit.
    pub fn request(&self) -> Option<Request> {
        Some(Request { columns: self.columns.clone(), rows: self.rows, tool: self.tool.tool()? })
    }

    /// Every column the run reads itself: the inputs and those its options name.
    pub fn sources(&self) -> Vec<ColumnId> {
        let mut out = self.columns.clone();
        out.extend(self.tool.clone().columns_mut().into_iter().map(|c| *c).filter(|c| !self.columns.contains(c)));
        out
    }

    /// The result columns that the run made; none when it writes into columns of the user.
    fn made(&self) -> &[ColumnId] {
        made(&self.output, &self.outputs)
    }
}

/// The analysis lock a graph layer shows (T186): the plot whose data an analysis that follows it
/// reads, and whether a result waits for Recalculate.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PlotLock {
    pub plot: usize,
    /// The first such link, an index into `Project::analysis_links` (its lock menu acts on it, T195).
    pub link: usize,
    pub mode: RecalcMode,
    pub pending: bool,
}

/// Those of the result columns `outputs` that a run into `output` made itself.
fn made<'a>(output: &OutputTarget, outputs: &'a [ColumnId]) -> &'a [ColumnId] {
    if matches!(output, OutputTarget::Existing(_)) { &[] } else { outputs }
}

/// Whether two long names are the same label with a different number at the end
/// (`Intersection X1` and `Intersection X2`).
fn same_numbered_label(old: &str, new: &str) -> bool {
    let stem = |s: &str| s.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (a, b) = (stem(old), stem(new));
    a < old.len() && b < new.len() && old[..a] == new[..b]
}

/// The links that an edit can reach, in the order in which they run, each with whether it is in a circle.
/// `first` are the links that read a changed column and `readers` those that read a result of each link, both
/// ascending. A link comes behind all links that write what it reads and otherwise in the stored order; a circle
/// starts at a link that the edit or a link outside the circle reaches.
fn run_order(first: &[usize], readers: &[Vec<usize>]) -> Vec<(usize, bool)> {
    // Depth first: read backwards, the finished links are in an order that only the circles go against.
    let mut seen = vec![false; readers.len()];
    let mut order = Vec::new();
    for &root in first {
        if std::mem::replace(&mut seen[root], true) {
            continue;
        }
        let mut open = vec![(root, 0)];
        while let Some((i, at)) = open.last_mut() {
            let Some(&next) = readers[*i].get(*at) else {
                order.push(*i);
                open.pop();
                continue;
            };
            *at += 1;
            if !std::mem::replace(&mut seen[next], true) {
                open.push((next, 0));
            }
        }
    }
    order.reverse();
    // Against the direction of reading, in this order, each link reaches the rest of its circle and nothing else new.
    let mut writers: Vec<Vec<usize>> = vec![Vec::new(); readers.len()];
    for &i in &order {
        readers[i].iter().for_each(|&j| writers[j].push(i));
    }
    let mut circle = vec![false; readers.len()];
    for &i in &order {
        if !std::mem::replace(&mut seen[i], false) {
            continue;
        }
        let mut members = vec![i];
        let mut at = 0;
        while let Some(&m) = members.get(at) {
            at += 1;
            members.extend(writers[m].iter().copied().filter(|&w| std::mem::replace(&mut seen[w], false)));
        }
        let round = members.len() > 1 || writers[i].contains(&i);
        members.into_iter().for_each(|m| circle[m] = round);
    }
    // Without the steps that go against that order there is no circle left: always the lowest link that waits for none.
    let mut place = vec![0; readers.len()];
    order.iter().enumerate().for_each(|(at, &i)| place[i] = at);
    let mut waits = vec![0_usize; readers.len()];
    for &i in &order {
        waits[i] = writers[i].iter().filter(|&&w| place[w] < place[i]).count();
    }
    let mut ready: BinaryHeap<Reverse<usize>> = order.iter().filter(|&&i| waits[i] == 0).map(|&i| Reverse(i)).collect();
    let mut sorted = Vec::with_capacity(order.len());
    while let Some(Reverse(i)) = ready.pop() {
        sorted.push((i, circle[i]));
        for &r in readers[i].iter().filter(|&&r| place[r] > place[i]) {
            waits[r] -= 1;
            if waits[r] == 0 {
                ready.push(Reverse(r));
            }
        }
    }
    sorted
}

/// Whether the values, masks or Ignore Hidden Rows setting of `column` in `sheet` differ from those in `before`.
fn input_changed(before: &Project, sheet: &crate::Worksheet, column: &crate::Column) -> bool {
    before.locate(column.id).is_some_and(|(_, old_sheet, old)| {
        old.data != column.data
            || old.masked_in_data().ne(column.masked_in_data())
            || (old_sheet.view.ignore_hidden_rows != sheet.view.ignore_hidden_rows
                && (old_sheet.ignores_any_rows() || sheet.ignores_any_rows()))
    })
}

#[cfg(test)]
thread_local! {
    /// The links that were run, by their index, in order (tests only).
    pub(crate) static RUNS: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What the links of the turns after one edit have taken, so that they do not run again for values they have
/// already read (T03). Each turn is one call of [`Project::update_links_again`].
#[derive(Default)]
pub(crate) struct LastRound {
    /// The columns that the links of the last turn ran and wrote.
    pub(crate) wrote: HashSet<ColumnId>,
    /// The columns the edit changed, taken in the first turn: a link in a circle does not write over them.
    edited: Option<HashSet<ColumnId>>,
    /// The links in a circle that ran after the edit: they run once at most.
    ran: HashSet<usize>,
    /// Whether another turn can follow, so that a link in a circle can wait for it.
    more: bool,
    /// The links in a circle that wait for the next turn, because a new value is still on its way to them through a
    /// formula or a cell.
    pub(crate) put_off: HashSet<usize>,
}

impl LastRound {
    /// For a caller that takes another turn while [`LastRound::put_off`] holds a link.
    pub(crate) fn with_turns() -> Self {
        LastRound { more: true, ..Self::default() }
    }
}

impl Project {
    /// The lock of `layer` (T186): its first visible plot whose Y column is read by an Auto or Manual
    /// analysis link. Pending when a result column of such a link is not current.
    pub fn layer_analysis_lock(&self, layer: &crate::graph::Layer) -> Option<PlotLock> {
        layer.plots.iter().enumerate().filter(|(_, p)| p.visible).find_map(|(i, plot)| {
            let links: Vec<(usize, &AnalysisLink)> =
                self.analysis_links.iter().enumerate().filter(|(_, l)| l.sources().contains(&plot.y)).collect();
            let &(link, first) = links.first()?;
            let pending = links
                .iter()
                .flat_map(|(_, l)| &l.outputs)
                .any(|id| self.column(*id).and_then(|c| c.analysis).is_some_and(|m| m.state != FormulaState::Current));
            Some(PlotLock { plot: i, link, mode: first.mode, pending })
        })
    }

    /// True if the tool can be run with Recalculate Auto or Manual.
    pub fn can_link(tool: &Tool) -> bool {
        LinkTool::from_tool(tool).is_some()
    }

    /// True if a run of `request` into `output` can be linked: the tool can be linked and no result
    /// column is one that the run reads, itself or through other linked results and formulas. A run
    /// that writes into its own input (Existing columns on the input) would be run again on its own
    /// result at every edit, so it is not linked.
    pub fn can_link_run(&self, request: &Request, output: &OutputTarget) -> bool {
        let Some(tool) = LinkTool::from_tool(&request.tool) else { return false };
        match output {
            OutputTarget::Existing(ids) => {
                let reads = self.reads_through(self.run_reads(&request.columns, &tool, &[]));
                !ids.iter().any(|c| reads.contains(c))
            }
            _ => true,
        }
    }

    /// The columns a run of `tool` on `columns` reads: its inputs and the columns its options name,
    /// each with the X column that it reads from the sheet. `own` are the results the run made
    /// before: they are never the X column of its input (see [`Project::x_apart_from`]).
    fn run_reads(&self, columns: &[ColumnId], tool: &LinkTool, own: &[ColumnId]) -> Vec<ColumnId> {
        let mut tool = tool.clone();
        let mut sources = columns.to_vec();
        sources.extend(tool.columns_mut().into_iter().map(|c| *c).filter(|c| !columns.contains(c)));
        let mut out = Vec::new();
        for id in sources {
            out.push(id);
            if let Some((_, sheet, _)) = self.locate(id)
                && let Some(at) = sheet.column_index(id)
                && let Some(x) = self.x_apart_from(sheet, at, own)
            {
                out.push(x);
            }
        }
        out
    }

    /// The X column of the column at `index`, as [`crate::Worksheet::x_for`] finds it, but never one that
    /// comes from the columns `own`. In a sheet without an X column the InterpolatedX of a Trace
    /// Interpolation would else become the X of its own input.
    fn x_apart_from(&self, sheet: &crate::Worksheet, index: usize, own: &[ColumnId]) -> Option<ColumnId> {
        let mut x = sheet.x_for(index)?.id;
        if own.is_empty() || !self.comes_from(x, own) {
            return Some(x);
        }
        let columns = &sheet.columns;
        let all = columns[..index].iter().rev().chain(columns).filter(|c| c.designation == Designation::X);
        for c in all {
            x = c.id;
            if !self.comes_from(x, own) {
                return Some(x);
            }
        }
        None
    }

    /// Whether `column` is one of `own` or is worked out from one of them.
    fn comes_from(&self, column: ColumnId, own: &[ColumnId]) -> bool {
        own.contains(&column) || self.reads_through(vec![column]).iter().any(|c| own.contains(c))
    }

    /// `columns` and every column they are worked out from by linked runs and by column formulas that recalculate.
    fn reads_through(&self, columns: Vec<ColumnId>) -> HashSet<ColumnId> {
        let mut seen = HashSet::new();
        let mut next = columns;
        while let Some(id) = next.pop() {
            if !seen.insert(id) {
                continue;
            }
            for link in self.analysis_links.iter().filter(|l| l.outputs.contains(&id)) {
                next.extend(self.run_reads(&link.columns, &link.tool, &[]));
            }
            if self.column(id).is_some_and(|c| c.is_locked()) {
                next.extend(self.formula_sources(id));
            }
        }
        seen
    }

    /// Runs a tool like [`Project::analyze_to`]; with `mode` Auto or Manual (and a tool that can be
    /// linked) the run is remembered so that it follows its input.
    pub fn analyze_linked(
        &mut self,
        request: &Request,
        output: &OutputTarget,
        mode: RecalcMode,
    ) -> Result<Report, AnalysisError> {
        self.analyze_linked_into(None, request, output, mode).map(|(report, _)| report)
    }

    /// The run of an analysis window: like [`Project::analyze_linked`], but when `previous` names the
    /// columns of the window's earlier run (Apply, Auto Apply) they are replaced instead of adding
    /// new ones, and the link of that run is updated or dropped. Returns the report and the columns
    /// that now hold the results.
    pub fn analyze_linked_into(
        &mut self,
        previous: Option<&[ColumnId]>,
        request: &Request,
        output: &OutputTarget,
        mode: RecalcMode,
    ) -> Result<(Report, Vec<ColumnId>), AnalysisError> {
        let existing = previous.and_then(|p| p.first()).and_then(|c| self.analysis_link_of(*c));
        // The earlier run wrote into columns of the user and this one goes elsewhere: those columns stay.
        let users = existing.is_some_and(|i| {
            let link = &self.analysis_links[i];
            matches!(link.output, OutputTarget::Existing(_)) && link.output != *output
        });
        // What the run reads is looked up before it adds columns to the sheet.
        let own = if users { &[] } else { made(output, previous.unwrap_or_default()) };
        let linked = (mode != RecalcMode::None).then(|| LinkTool::from_tool(&request.tool)).flatten();
        let linked = linked.map(|tool| {
            let reads = self.reads_through(self.run_reads(&request.columns, &tool, own));
            (tool, reads)
        });
        let (report, outputs) = match previous {
            Some(prev) => self.analyze_over(prev, users, request, output)?,
            None => {
                let report = self.analyze_to(request, output)?;
                let ids = report.new_columns.clone();
                (report, ids)
            }
        };
        // A run that wrote into a column it reads runs once only (see `can_link_run`).
        let linked = linked.filter(|(_, reads)| !outputs.iter().any(|c| reads.contains(c))).map(|(tool, _)| tool);
        match linked {
            Some(tool) => {
                let link = AnalysisLink {
                    mode,
                    columns: request.columns.clone(),
                    rows: request.rows,
                    tool,
                    output: output.clone(),
                    outputs: outputs.clone(),
                };
                let at = match existing {
                    Some(i) => {
                        let old = std::mem::replace(&mut self.analysis_links[i], link);
                        for id in old.outputs {
                            if let Some(c) = self.column_mut(id) {
                                c.analysis = None;
                            }
                        }
                        i
                    }
                    None => {
                        self.analysis_links.push(link);
                        self.analysis_links.len() - 1
                    }
                };
                self.mark_link(at, FormulaState::Current);
            }
            None => {
                if let Some(i) = existing {
                    self.remove_analysis_link(i);
                }
            }
        }
        Ok((report, outputs))
    }

    /// Remembers a run that was made elsewhere and marks its result columns as following their input.
    pub(crate) fn add_analysis_link(&mut self, link: AnalysisLink) {
        self.analysis_links.push(link);
        self.mark_link(self.analysis_links.len() - 1, FormulaState::Current);
    }

    /// The link whose results include `column`.
    pub fn analysis_link_of(&self, column: ColumnId) -> Option<usize> {
        self.analysis_links.iter().position(|l| l.outputs.contains(&column))
    }

    /// Runs the tool again and replaces the columns in `outputs` with the new results, so that
    /// everything that refers to them keeps working. When the old columns are gone, the number of
    /// result columns changed or `output` names other existing columns, the columns just written stay
    /// and the returned list names them.
    pub fn analyze_into(
        &mut self,
        outputs: &[ColumnId],
        request: &Request,
        output: &OutputTarget,
    ) -> Result<(Report, Vec<ColumnId>), AnalysisError> {
        self.analyze_over(outputs, false, request, output)
    }

    /// [`Project::analyze_into`]; with `users` the old results are in columns of the user, which are left as they are.
    fn analyze_over(
        &mut self,
        outputs: &[ColumnId],
        users: bool,
        request: &Request,
        output: &OutputTarget,
    ) -> Result<(Report, Vec<ColumnId>), AnalysisError> {
        let own = if users { &[] } else { made(output, outputs) };
        let mut report = self.analyze_apart_from(own, request, output)?;
        // The run wrote into columns of the user: they are not copied into the old results and removed.
        let elsewhere = users || matches!(output, OutputTarget::Existing(t) if !outputs.starts_with(t));
        let new_ids = report.new_columns.clone();
        // An IIR filter has two kinds of results, the filtered columns and the sheets of the filter.
        if !elsewhere
            && matches!(request.tool, Tool::IirFilter(_))
            && let Some(ids) = self.replace_iir_run(outputs, &mut report)
        {
            return Ok((report, ids));
        }
        let usable = !elsewhere && outputs.len() == new_ids.len() && outputs.iter().all(|c| self.column(*c).is_some());
        if !usable {
            let keep = users || matches!(output, OutputTarget::Existing(_));
            self.retire_outputs(outputs, &new_ids, request, keep, &mut report);
            return Ok((report, new_ids));
        }
        // Columns that the run wrote in place (an existing-columns target) need no copying.
        let transplant: Vec<(ColumnId, ColumnId)> =
            outputs.iter().copied().zip(new_ids.iter().copied()).filter(|(old, new)| old != new).collect();
        // An Interpolate onto the X values of a column has no even grid: the old grid goes with the old values.
        let interp = matches!(request.tool, Tool::Interpolate(_));
        for (old, new) in &transplant {
            self.take_over(*old, *new);
            if interp {
                let grid = self.column(*new).and_then(|c| c.sampling.clone());
                if let Some(c) = self.column_mut(*old) {
                    c.sampling = grid;
                }
            }
        }
        let gone: HashSet<ColumnId> = transplant.iter().map(|(_, new)| *new).collect();
        let book = report.book;
        let added_sheet = report.new_sheet;
        if let Some(b) = self.workbook_mut(book) {
            for s in &mut b.sheets {
                s.columns.retain(|c| !gone.contains(&c.id));
            }
            // The sheets the run added are empty now when their columns were all copied into old ones.
            let mut added: Vec<usize> = added_sheet.iter().chain(&report.more_sheets).copied().collect();
            added.sort_unstable();
            for i in added.into_iter().rev() {
                if b.sheets.get(i).is_some_and(|s| s.columns.is_empty()) {
                    b.sheets.remove(i);
                }
            }
        }
        report.new_columns = outputs.to_vec();
        self.find_report_sheets(&mut report);
        Ok((report, outputs.to_vec()))
    }

    /// Runs the tool while the X columns that come from its own earlier results `own` do not count as X
    /// columns, so that a repeated run reads what the first one read (see [`Project::x_apart_from`]).
    fn analyze_apart_from(
        &mut self,
        own: &[ColumnId],
        request: &Request,
        output: &OutputTarget,
    ) -> Result<Report, AnalysisError> {
        let mut read = request.columns.clone();
        if let Some(mut tool) = LinkTool::from_tool(&request.tool) {
            read.extend(tool.columns_mut().into_iter().map(|c| *c));
        }
        let mut hidden: Vec<ColumnId> = Vec::new();
        if !own.is_empty() {
            for sheet in read.iter().filter_map(|c| self.locate(*c)).map(|(_, sheet, _)| sheet) {
                let xs = sheet.columns.iter().filter(|c| c.designation == Designation::X).map(|c| c.id);
                hidden.extend(xs.filter(|x| !read.contains(x) && self.comes_from(*x, own)));
            }
        }
        for id in &hidden {
            self.column_mut(*id).expect("just found").designation = Designation::Y;
        }
        let result = self.analyze_to(request, output);
        for id in &hidden {
            self.column_mut(*id).expect("a run removes no column").designation = Designation::X;
        }
        result
    }

    /// Gives the column `old` the values and labels that a run wrote into `new`.
    pub(crate) fn take_over(&mut self, old: ColumnId, new: ColumnId) {
        if old == new {
            return;
        }
        let (data, long_name, units, comments, designation, sampling) = {
            let c = self.column(new).expect("the run just wrote it");
            (
                c.data.clone(),
                c.long_name.clone(),
                c.units.clone(),
                c.comments.clone(),
                c.designation,
                c.sampling.clone(),
            )
        };
        let c = self.column_mut(old).expect("the caller looked it up");
        c.data = data;
        // An even grid (Interpolate) follows the X range of the data, so its interval is taken over too.
        if sampling.is_some() {
            c.sampling = sampling;
        }
        // A numbered label (Normalized1, Intersection X1, ...) keeps its number: the run counted the
        // old column itself and gave the next one (T322).
        if !same_numbered_label(&c.long_name, &long_name) {
            c.long_name = long_name;
        }
        c.units = units;
        c.comments = comments;
        c.designation = designation;
    }

    /// The places of the result sheets of `report` after sheets were removed: those that hold its columns, without
    /// the input's own sheet, in the order of the sheets.
    pub(crate) fn find_report_sheets(&self, report: &mut Report) {
        let Some(b) = self.workbook(report.book) else { return };
        let input = report.sheet;
        let mut at: Vec<usize> = report
            .new_columns
            .iter()
            .filter_map(|c| b.sheets.iter().position(|s| s.column(*c).is_some()))
            .filter(|i| *i != input)
            .collect();
        at.sort_unstable();
        at.dedup();
        let more = at.split_off(usize::from(report.new_sheet.is_some()).min(at.len()));
        report.new_sheet = at.first().copied();
        report.more_sheets = more;
    }

    /// The number of result columns changed, so the new columns stay and the old linked results
    /// would be left behind with a mark that no link names any more. Their columns (and a result
    /// sheet that becomes empty) are removed; with `keep` (a target of existing columns, the user's own)
    /// only the sheets of an IIR filter go and the other columns lose their mark. Old columns without a mark were never linked and are left alone,
    /// except for the tools that always write a sheet of their own whose width follows the data
    /// (cross tabulation, 2D binning: one column per level or bin) and are never linked: there the
    /// old sheet is the window's own earlier run and goes.
    fn retire_outputs(
        &mut self,
        old: &[ColumnId],
        new: &[ColumnId],
        request: &Request,
        keep: bool,
        report: &mut Report,
    ) {
        let own_sheet = matches!(request.tool, Tool::Crosstab(_) | Tool::Binning2D(_));
        // The sheets of an IIR filter's forms are such sheets too: those away from the first result. When that
        // was deleted: those away from the input that hold no filtered column.
        let main = old.first().and_then(|c| self.locate(*c)).map(|(_, s, _)| s.name.clone());
        let filter_sheet = |id: ColumnId| {
            matches!(request.tool, Tool::IirFilter(_))
                && self.locate(id).is_some_and(|(_, s, _)| match &main {
                    Some(main) => s.name != *main,
                    None => {
                        !request.columns.iter().any(|c| s.column(*c).is_some())
                            && !s.columns.iter().any(|c| c.long_name.ends_with(" IIR filtered"))
                    }
                })
        };
        let mut stale: Vec<ColumnId> = old
            .iter()
            .copied()
            .filter(|&id| {
                !new.contains(&id)
                    && self.column(id).is_some_and(|c| own_sheet || filter_sheet(id) || c.analysis.is_some())
            })
            .collect();
        if stale.is_empty() {
            return;
        }
        let sheets: Vec<ColumnId> = stale.iter().copied().filter(|&id| own_sheet || filter_sheet(id)).collect();
        for id in &stale {
            if let Some(c) = self.column_mut(*id) {
                c.analysis = None;
            }
        }
        if keep {
            stale = sheets;
        }
        if stale.is_empty() {
            return;
        }
        let book = report.book;
        let Some(b) = self.workbook_mut(book) else { return };
        let mut keep: Vec<bool> = Vec::new();
        for (i, sheet) in b.sheets.iter_mut().enumerate() {
            let had = sheet.columns.len();
            sheet.columns.retain(|c| !stale.contains(&c.id));
            if sheet.columns.len() != had {
                sheet.remap_cond_format_columns(&|c| (!stale.contains(&c)).then_some(c));
                sheet.remap_note_columns(&|c| (!stale.contains(&c)).then_some(c));
                sheet.remap_format_columns(&|c| (!stale.contains(&c)).then_some(c));
            }
            // A sheet that held only old results is gone; the indices in the report move with it.
            keep.push(sheet.columns.len() == had || !sheet.columns.is_empty() || i == report.sheet);
        }
        let mut k = keep.iter();
        b.sheets.retain(|_| *k.next().unwrap_or(&true));
        let position_of = |b: &crate::Workbook, id: ColumnId| b.sheets.iter().position(|s| s.column(id).is_some());
        if let Some(i) = request.columns.first().and_then(|c| position_of(b, *c)) {
            report.sheet = i;
        }
        report.new_columns = new.to_vec();
        self.find_report_sheets(report);
    }

    /// Runs the link `index` again now (Manual links wait for this) and marks its columns current.
    pub fn recalculate_analysis(&mut self, index: usize) -> Result<(), AnalysisError> {
        #[cfg(test)]
        RUNS.with(|r| r.borrow_mut().push(index));
        let link = self.analysis_links.get(index).cloned().ok_or(AnalysisError::NoSuchSheet)?;
        let done = match (&link.tool, link.request()) {
            (LinkTool::FindXY(table), _) => {
                let input = *link.columns.first().ok_or(AnalysisError::NoColumns)?;
                self.recompute_find_table(table, input, &link.outputs).map(|()| link.outputs.clone())
            }
            (_, Some(request)) => self.analyze_into(&link.outputs, &request, &link.output).map(|(_, outputs)| outputs),
            (_, None) => return Err(AnalysisError::NoColumns),
        };
        match done {
            Ok(outputs) => {
                self.analysis_links[index].outputs = outputs;
                self.mark_link(index, FormulaState::Current);
                Ok(())
            }
            Err(e) => {
                self.mark_link(index, FormulaState::Broken);
                Err(e)
            }
        }
    }

    /// The links whose results are in the workbook.
    fn links_of_book(&self, book: crate::WindowId) -> Vec<usize> {
        let first = |i: usize| self.analysis_links[i].outputs.first().and_then(|c| self.locate(*c));
        (0..self.analysis_links.len()).filter(|&i| first(i).is_some_and(|(b, _, _)| b.id == book)).collect()
    }

    /// Marks every link of the workbook as waiting.
    pub(crate) fn mark_analyses_pending(&mut self, book: crate::WindowId) {
        for i in self.links_of_book(book) {
            self.mark_link(i, FormulaState::Pending);
        }
    }

    /// The links of the workbook that wait to be run or failed.
    pub(crate) fn waiting_links(&self, book: crate::WindowId) -> Vec<usize> {
        let waits = |i: &usize| {
            let first = self.analysis_links[*i].outputs.first().and_then(|c| self.column(*c));
            first.and_then(|c| c.analysis).is_some_and(|m| m.state != FormulaState::Current)
        };
        self.links_of_book(book).into_iter().filter(waits).collect()
    }

    /// Runs every link of the workbook that is waiting. Returns what could not run.
    pub fn recalculate_pending_analyses(&mut self, book: crate::WindowId) -> Vec<String> {
        let mut problems = Vec::new();
        for i in self.waiting_links(book) {
            if let Err(e) = self.recalculate_analysis(i) {
                problems.push(e.to_string());
            }
        }
        problems
    }

    /// Forgets the link `index` (its columns become plain data).
    pub fn remove_analysis_link(&mut self, index: usize) {
        if index < self.analysis_links.len() {
            let link = self.analysis_links.remove(index);
            for id in link.outputs {
                if let Some(c) = self.column_mut(id) {
                    c.analysis = None;
                }
            }
        }
    }

    /// Brings the links up to date after an edit that turned `before` into `self`: Auto links whose
    /// input columns changed (their values, masks or Ignore Hidden Rows setting) run again.
    /// Manual links are marked pending, also those that read the result of a link that was just marked: it is out
    /// of date as well. An Auto link behind a pending one waits, since the values it reads are still the old ones.
    ///
    /// A link runs once at most, behind the links that write what it reads. Projects saved earlier can hold links
    /// that read one another in a circle: there an Auto link does not write over a column that the edit changed.
    /// Used by [`crate::Document`] inside the undo step of the edit.
    /// Returns what could not run.
    pub fn update_analysis_links(&mut self, before: &Project) -> Vec<String> {
        self.update_links_again(before, &mut LastRound::default())
    }

    /// [`Project::update_analysis_links`] as one of several turns after the same edit. `before` is the project
    /// after the links of the turn before ran (or the project before the edit): a run takes what changed since.
    /// A link in a circle runs at most once after the edit and does not write over what the edit changed. It waits
    /// for a later turn until the values on their way to it from outside the circle are there ([`LastRound::put_off`]).
    pub(crate) fn update_links_again(&mut self, before: &Project, last: &mut LastRound) -> Vec<String> {
        last.wrote.clear();
        let due = std::mem::take(&mut last.put_off);
        if self.analysis_links.is_empty() {
            return Vec::new();
        }
        let mut changed: HashSet<ColumnId> = HashSet::new();
        for b in self.workbooks() {
            for s in &b.sheets {
                changed.extend(s.columns.iter().filter(|c| input_changed(before, s, c)).map(|c| c.id));
            }
        }
        if changed.is_empty() && due.is_empty() {
            return Vec::new();
        }
        let edited = last.edited.get_or_insert_with(|| changed.clone()).clone();
        // The results of the Manual links marked here.
        let mut waiting: HashSet<ColumnId> = HashSet::new();
        let mut done = vec![false; self.analysis_links.len()];
        let mut problems = Vec::new();
        let mut cells = None;
        let (mut sources, mut order) = self.links_to_run(&changed, &waiting, &due, &done);
        let mut at = 0;
        while let Some(&(i, circle)) = order.get(at) {
            at += 1;
            done[i] = true;
            let new = due.contains(&i) || sources[i].iter().any(|c| changed.contains(c));
            if self.analysis_links[i].mode != RecalcMode::Auto {
                if new || sources[i].iter().any(|c| waiting.contains(c)) {
                    self.mark_link(i, FormulaState::Pending);
                    waiting.extend(&self.analysis_links[i].outputs);
                }
                continue;
            }
            let blocked =
                circle && (self.analysis_links[i].outputs.iter().any(|c| edited.contains(c)) || last.ran.contains(&i));
            if !new || blocked {
                continue;
            }
            if circle && last.more {
                // What the links wrote in this turn, and what those behind this one can still write.
                let mut written = last.wrote.clone();
                let rest = order[at..].iter().map(|(j, _)| &self.analysis_links[*j]);
                written.extend(rest.filter(|l| l.mode == RecalcMode::Auto).flat_map(|l| &l.outputs));
                let cells = cells.get_or_insert_with(|| self.cells_read());
                if self.value_on_its_way(i, &sources, cells, &written, &changed) {
                    last.put_off.insert(i);
                    continue;
                }
            }
            let shape = self.output_shape(i);
            if let Err(e) = self.recalculate_analysis(i) {
                problems.push(e.to_string());
                continue;
            }
            if circle {
                last.ran.insert(i);
            }
            for &c in &self.analysis_links[i].outputs {
                changed.insert(c);
                last.wrote.insert(c);
            }
            // With other result columns or X columns, links can read other columns than before.
            if self.output_shape(i) != shape {
                (sources, order) = self.links_to_run(&changed, &waiting, &due, &done);
                at = 0;
            }
        }
        problems
    }

    /// What each link reads, and the [`run_order`] of the links that are not `done` and that are `due` or that a
    /// `changed` column or the result of a `waiting` link reaches.
    fn links_to_run(
        &self,
        changed: &HashSet<ColumnId>,
        waiting: &HashSet<ColumnId>,
        due: &HashSet<usize>,
        done: &[bool],
    ) -> (Vec<Vec<ColumnId>>, Vec<(usize, bool)>) {
        let sources: Vec<Vec<ColumnId>> = (0..self.analysis_links.len()).map(|i| self.link_sources(i)).collect();
        let mut readers_of: HashMap<ColumnId, Vec<usize>> = HashMap::new();
        for (i, columns) in sources.iter().enumerate() {
            columns.iter().for_each(|c| readers_of.entry(*c).or_default().push(i));
        }
        let results = self.analysis_links.iter().map(|l| &l.outputs);
        let mut readers: Vec<Vec<usize>> = results
            .map(|outputs| {
                let mut all: Vec<usize> = outputs.iter().filter_map(|c| readers_of.get(c)).flatten().copied().collect();
                all.sort_unstable();
                all.dedup();
                all
            })
            .collect();
        let reached =
            |i: &usize| due.contains(i) || sources[*i].iter().any(|c| changed.contains(c) || waiting.contains(c));
        let mut first: Vec<usize> = (0..sources.len()).filter(reached).collect();
        let mut order = run_order(&first, &readers);
        if done.contains(&true) {
            // A circle is still one when some of its links have run; the order is that of the others alone.
            let circular: HashSet<usize> = order.iter().filter(|(_, circle)| *circle).map(|(i, _)| *i).collect();
            first.retain(|&i| !done[i]);
            for (i, r) in readers.iter_mut().enumerate() {
                r.retain(|&r| !done[i] && !done[r]);
            }
            order = run_order(&first, &readers);
            order.iter_mut().for_each(|(i, circle)| *circle = circular.contains(i));
        }
        let cyclic = self.cyclic_links(&sources);
        order.iter_mut().for_each(|(i, circle)| *circle |= cyclic[*i]);
        (sources, order)
    }

    /// Whether each link is in a circle: its inputs are worked out from its own results through other linked runs and
    /// through column formulas. [`run_order`] sees the runs alone (T03).
    fn cyclic_links(&self, sources: &[Vec<ColumnId>]) -> Vec<bool> {
        let mut writers: HashMap<ColumnId, Vec<usize>> = HashMap::new();
        for (j, l) in self.analysis_links.iter().enumerate() {
            l.outputs.iter().for_each(|c| writers.entry(*c).or_default().push(j));
        }
        let mut formula_reads: HashMap<ColumnId, Vec<ColumnId>> = HashMap::new();
        (0..self.analysis_links.len())
            .map(|i| {
                let own = &self.analysis_links[i].outputs;
                let mut seen: HashSet<ColumnId> = HashSet::new();
                let mut next: Vec<ColumnId> = sources[i].clone();
                while let Some(c) = next.pop() {
                    if own.contains(&c) {
                        return true;
                    }
                    if !seen.insert(c) {
                        continue;
                    }
                    for &j in writers.get(&c).into_iter().flatten() {
                        next.extend(sources[j].iter().copied());
                    }
                    if self.column(c).is_some_and(|col| col.is_locked()) {
                        let reads = formula_reads.entry(c).or_insert_with(|| self.formula_sources(c));
                        next.extend(reads.iter().copied());
                    }
                }
                false
            })
            .collect()
    }

    /// The columns that the linked cells and the cell formulas of each column read.
    fn cells_read(&self) -> HashMap<ColumnId, HashSet<ColumnId>> {
        let mut reads: HashMap<ColumnId, HashSet<ColumnId>> = HashMap::new();
        for l in self.sheets().flat_map(|s| &s.cell_links) {
            reads.entry(l.column).or_default().insert(l.source);
        }
        for (column, _, expr) in self.readable_formulas(&CellSet::new()) {
            let sources = expr.map(|e| self.columns_read(column, &e)).unwrap_or_default();
            reads.entry(column).or_default().extend(sources);
        }
        reads
    }

    /// Whether the link `index`, which is in a circle, would run with a value that is about to change: a formula or
    /// a cell on the way to it takes one only in the next turn. `written` are the results of the links of this turn,
    /// `cells` is [`Project::cells_read`]. There are two such cases:
    ///
    /// - a formula or a cell reads one of `written` that does not depend on the link. For one that does, the link
    ///   would wait for itself; of the circle it takes what is there.
    /// - a cell reads a column that changed in this turn and is worked out after the linked cells: one with cell
    ///   formulas, or a calculated one. A cell formula mostly has such a value already, but not always (a long chain
    ///   is worked out in several turns), and one turn more does no harm.
    ///
    /// The second ends when the cells come to rest. A link of a circle runs once, so no run keeps them moving; for
    /// cells that never rest the number of turns is limited.
    fn value_on_its_way(
        &self,
        index: usize,
        sources: &[Vec<ColumnId>],
        cells: &HashMap<ColumnId, HashSet<ColumnId>>,
        written: &HashSet<ColumnId>,
        changed: &HashSet<ColumnId>,
    ) -> bool {
        let mut writers: HashMap<ColumnId, Vec<usize>> = HashMap::new();
        for (j, l) in self.analysis_links.iter().enumerate() {
            l.outputs.iter().for_each(|c| writers.entry(*c).or_default().push(j));
        }
        let own = &self.analysis_links[index].outputs;
        let locked = |c: ColumnId| self.column(c).is_some_and(|c| c.is_locked());
        let with_formulas: HashSet<ColumnId> = self.sheets().flat_map(|s| &s.cell_formulas).map(|f| f.column).collect();
        // Back from the link: who reads each column on the way, and the results that it takes late.
        let mut readers: HashMap<ColumnId, Vec<ColumnId>> = HashMap::new();
        let mut late = Vec::new();
        let mut seen: HashSet<ColumnId> = HashSet::new();
        let mut next = sources[index].clone();
        while let Some(c) = next.pop() {
            if own.contains(&c) || !seen.insert(c) {
                continue;
            }
            let mut reads: Vec<ColumnId> = Vec::new();
            if locked(c) {
                reads.extend(self.formula_sources(c));
                reads.extend(self.formula_header_sources(c));
                late.extend(reads.iter().copied().filter(|s| written.contains(s)));
            }
            for &s in cells.get(&c).into_iter().flatten() {
                if changed.contains(&s) && (locked(s) || with_formulas.contains(&s)) {
                    return true;
                }
                reads.push(s);
                if written.contains(&s) {
                    late.push(s);
                }
            }
            writers.get(&c).into_iter().flatten().for_each(|&j| reads.extend(&sources[j]));
            for s in reads {
                readers.entry(s).or_default().push(c);
                next.push(s);
            }
        }
        // Forward from the results of the link: what depends on them is in the circle.
        let mut inside: HashSet<ColumnId> = HashSet::new();
        let mut next = own.clone();
        while let Some(c) = next.pop() {
            if inside.insert(c) {
                next.extend(readers.get(&c).into_iter().flatten());
            }
        }
        late.iter().any(|c| !inside.contains(c))
    }

    /// The result columns of a link with their designations.
    fn output_shape(&self, index: usize) -> Vec<(ColumnId, Option<Designation>)> {
        let outputs = &self.analysis_links[index].outputs;
        outputs.iter().map(|c| (*c, self.column(*c).map(|c| c.designation))).collect()
    }

    /// The input columns of a link and the X columns they read.
    pub(crate) fn link_sources(&self, index: usize) -> Vec<ColumnId> {
        let link = &self.analysis_links[index];
        self.run_reads(&link.columns, &link.tool, link.made())
    }

    fn mark_link(&mut self, index: usize, state: FormulaState) {
        let mode = self.analysis_links[index].mode;
        let outputs = self.analysis_links[index].outputs.clone();
        for id in outputs {
            if let Some(c) = self.column_mut(id) {
                c.analysis = Some(AnalysisMark { mode, state });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_numbered_label_keeps_its_number_when_the_run_is_replaced() {
        // T322: a run that sees its own old column counts on (Intersection X2); the old name stays.
        assert!(same_numbered_label("Intersection X1", "Intersection X2"));
        assert!(same_numbered_label("Normalized3", "Normalized4"));
        assert!(!same_numbered_label("Normalized B", "Normalized C"));
        assert!(!same_numbered_label("Intersection X1", "Intersection Y2"));
        assert!(!same_numbered_label("Area", "Area"));
    }
    use crate::{ColumnData, Designation};
    use argos_calc::{Boundary, SmoothMethod};

    fn setup() -> (Project, ColumnId, ColumnId, crate::WindowId) {
        let mut p = Project::new();
        let book = p.add_workbook("Book1");
        let x =
            p.add_column(book, 0, Designation::X, ColumnData::numeric((0..20).map(|i| i as f64).collect())).unwrap();
        let y = p
            .add_column(book, 0, Designation::Y, ColumnData::numeric((0..20).map(|i| (i % 4) as f64).collect()))
            .unwrap();
        (p, x, y, book)
    }

    fn smooth_request(y: ColumnId) -> Request {
        let o = SmoothOptions {
            method: SmoothMethod::AdjacentAveraging { weighted: false },
            npts: 3,
            boundary: Boundary::None,
        };
        Request { columns: vec![y], rows: RowRange::All, tool: Tool::Smooth(o) }
    }

    #[test]
    fn an_auto_link_follows_its_input_and_keeps_the_result_column() {
        let (mut p, _x, y, book) = setup();
        let report = p.analyze_linked(&smooth_request(y), &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        let out = report.new_columns[0];
        let before = p.clone();
        p.column_mut(y).unwrap().data = ColumnData::numeric(vec![9.0; 20]);
        let problems = p.update_analysis_links(&before);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(p.numeric(out).unwrap(), vec![9.0; 20].as_slice(), "same column, new values");
        assert_eq!(p.workbook(book).unwrap().sheets[0].columns.len(), 3, "no column was added");
        assert_eq!(p.column(out).unwrap().analysis.unwrap().state, FormulaState::Current);
    }

    #[test]
    fn a_mask_or_switch_that_hides_no_value_leaves_a_manual_link_current() {
        let (mut p, _x, y, _book) = setup();
        let report = p.analyze_linked(&smooth_request(y), &OutputTarget::NextToInput, RecalcMode::Manual).unwrap();
        let out = report.new_columns[0];
        let state = |p: &Project| p.column(out).unwrap().analysis.unwrap().state;
        let before = p.clone();
        p.set_masking_disabled(true);
        p.column_mut(y).unwrap().mask.insert(40);
        p.update_analysis_links(&before);
        assert_eq!(state(&p), FormulaState::Current);
        p.set_masking_disabled(false);
        p.column_mut(y).unwrap().mask.insert(3);
        p.update_analysis_links(&before);
        assert_eq!(state(&p), FormulaState::Pending);
    }

    #[test]
    fn an_auto_link_follows_the_worksheet_hidden_rows_setting() {
        let (mut p, _x, y, book) = setup();
        let mut values = vec![0.0; 20];
        values[4] = 90.0;
        p.column_mut(y).unwrap().data = ColumnData::numeric(values);
        p.set_row_filter(book, 0, "i != 5").unwrap();
        let report = p.analyze_linked(&smooth_request(y), &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        let out = report.new_columns[0];
        assert!(!p.numeric(out).unwrap().iter().any(|&value| value > 0.0));
        let before = p.clone();
        p.workbook_mut(book).unwrap().sheet_mut().view.ignore_hidden_rows = false;
        let problems = p.update_analysis_links(&before);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(p.numeric(out).unwrap().iter().any(|&value| value > 0.0));
        assert_eq!(p.column(out).unwrap().analysis.unwrap().state, FormulaState::Current);
    }

    #[test]
    fn a_linked_simulated_curve_follows_its_x_column() {
        use crate::analysis::{SimulateCurveSpec, SimulateX};
        let (mut p, x, _y, book) = setup();
        let spec = SimulateCurveSpec {
            function: "Line".into(),
            params: vec![("A".into(), 1.0), ("B".into(), 2.0)],
            x: SimulateX::OfColumn(x),
            plot: true,
        };
        let req = Request { columns: vec![x], rows: RowRange::All, tool: Tool::SimulateCurve(spec) };
        let report = p.analyze_linked(&req, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        let (sx, sy) = (report.new_columns[0], report.new_columns[1]);
        assert_eq!(p.numeric(sy).unwrap()[3], 1.0 + 2.0 * 3.0);
        let before = p.clone();
        p.column_mut(x).unwrap().data = ColumnData::numeric((0..20).map(|i| 10.0 * i as f64).collect());
        let problems = p.update_analysis_links(&before);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(p.numeric(sx).unwrap()[1], 10.0, "same columns, new values");
        assert_eq!(p.numeric(sy).unwrap()[1], 21.0);
        assert_eq!(p.workbook(book).unwrap().sheets.len(), 2, "no sheet was added");
        assert_eq!(p.graphs().count(), 1, "the repeated run draws no second graph");
    }

    #[test]
    fn a_manual_link_waits_until_it_is_recalculated() {
        let (mut p, _x, y, _) = setup();
        let report = p.analyze_linked(&smooth_request(y), &OutputTarget::NextToInput, RecalcMode::Manual).unwrap();
        let out = report.new_columns[0];
        let old = p.numeric(out).unwrap().to_vec();
        let before = p.clone();
        p.column_mut(y).unwrap().data = ColumnData::numeric(vec![9.0; 20]);
        p.update_analysis_links(&before);
        assert_eq!(p.numeric(out).unwrap(), old.as_slice(), "not recalculated yet");
        assert_eq!(p.column(out).unwrap().analysis.unwrap().state, FormulaState::Pending);
        let link = p.analysis_link_of(out).unwrap();
        p.recalculate_analysis(link).unwrap();
        assert_eq!(p.numeric(out).unwrap(), vec![9.0; 20].as_slice());
        assert_eq!(p.column(out).unwrap().analysis.unwrap().state, FormulaState::Current);
    }

    #[test]
    fn a_graph_layer_shows_the_lock_of_an_analysis_of_its_plot() {
        // T186: the lock follows the plot whose data a linked analysis reads.
        let (mut p, _x, y, _) = setup();
        let g = p.plot_columns(crate::template::Template::Line, &[y]).unwrap();
        let layer = |p: &Project| p.graph(g).unwrap().layers[0].clone();
        assert_eq!(p.layer_analysis_lock(&layer(&p)), None, "no linked analysis yet");
        // A run made once (no link) shows none either.
        p.analyze_linked(&smooth_request(y), &OutputTarget::NextToInput, RecalcMode::None).unwrap();
        assert_eq!(p.layer_analysis_lock(&layer(&p)), None);
        p.analyze_linked(&smooth_request(y), &OutputTarget::NextToInput, RecalcMode::Manual).unwrap();
        assert_eq!(
            p.layer_analysis_lock(&layer(&p)),
            Some(PlotLock { plot: 0, link: 0, mode: RecalcMode::Manual, pending: false })
        );
        let before = p.clone();
        p.column_mut(y).unwrap().data = ColumnData::numeric(vec![9.0; 20]);
        p.update_analysis_links(&before);
        assert!(p.layer_analysis_lock(&layer(&p)).unwrap().pending, "yellow until recalculated");
        // A hidden plot shows no lock.
        p.graph_mut(g).unwrap().layers[0].plots[0].visible = false;
        assert_eq!(p.layer_analysis_lock(&layer(&p)), None);
    }

    #[test]
    fn a_table_result_is_replaced_in_the_same_sheet() {
        let (mut p, _x, y, book) = setup();
        let req = Request {
            columns: vec![y],
            rows: RowRange::All,
            tool: Tool::Integrate(IntegrateSpec { cumulative: false, ..IntegrateSpec::default() }),
        };
        let report = p.analyze_linked(&req, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        let area = report.new_columns[1];
        let before = p.clone();
        p.column_mut(y).unwrap().data = ColumnData::numeric(vec![1.0; 20]);
        p.update_analysis_links(&before);
        assert_eq!(p.workbook(book).unwrap().sheets.len(), 2, "the result sheet was reused, not added");
        assert_eq!(p.numeric(area).unwrap()[0], 19.0);
    }

    #[test]
    fn output_can_go_to_a_new_sheet_or_to_existing_columns() {
        let (mut p, x, y, book) = setup();
        let report = p.analyze_to(&smooth_request(y), &OutputTarget::NewSheet).unwrap();
        let b = p.workbook(book).unwrap();
        assert_eq!((b.sheets.len(), b.sheets[0].columns.len()), (2, 2), "the input sheet is untouched");
        let sheet = &b.sheets[report.new_sheet.unwrap()];
        assert_eq!(sheet.columns.iter().map(|c| c.designation).collect::<Vec<_>>(), [Designation::X, Designation::Y]);
        assert_eq!(sheet.columns[0].numeric().unwrap(), p.numeric(x).unwrap());
        // Existing columns: the result replaces the values of the chosen column.
        let empty = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0; 20])).unwrap();
        let report = p.analyze_to(&smooth_request(y), &OutputTarget::Existing(vec![empty])).unwrap();
        assert_eq!(report.new_columns, [empty]);
        assert!(p.numeric(empty).unwrap().iter().any(|v| *v != 0.0));
        assert!(p.column(empty).unwrap().long_name.starts_with("Smoothed"));
        // A wrong number of columns is refused and nothing changes.
        let before = p.clone();
        assert!(p.analyze_to(&smooth_request(y), &OutputTarget::Existing(vec![empty, y])).is_err());
        assert_eq!(p, before);
    }

    #[test]
    fn applying_again_replaces_the_previous_result() {
        let (mut p, _x, y, book) = setup();
        let (_, first) =
            p.analyze_linked_into(None, &smooth_request(y), &OutputTarget::NextToInput, RecalcMode::Manual).unwrap();
        let (_, second) = p
            .analyze_linked_into(Some(&first), &smooth_request(y), &OutputTarget::NextToInput, RecalcMode::None)
            .unwrap();
        assert_eq!(first, second);
        assert_eq!(p.workbook(book).unwrap().sheets[0].columns.len(), 3);
        assert!(p.analysis_links.is_empty(), "mode None drops the link");
        assert!(p.column(first[0]).unwrap().analysis.is_none());
    }

    #[test]
    fn retiring_result_columns_drops_their_notes_and_conditional_formats() {
        use crate::condformat::{CondFormat, CondRange, Rule};
        let (mut p, _x, y, book) = setup();
        let y2 = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0; 20])).unwrap();
        let two = Request { columns: vec![y, y2], ..smooth_request(y) };
        let (_, first) = p.analyze_linked_into(None, &two, &OutputTarget::NextToInput, RecalcMode::Manual).unwrap();
        assert_eq!(first.len(), 2);
        let (keep, gone) = (first[0], first[1]);
        let s = p.workbook_mut(book).unwrap().sheet_mut();
        s.set_note(y, 0, "input stays");
        s.set_note(keep, 0, "goes");
        s.set_note(gone, 0, "goes too");
        for c in [y, keep, gone] {
            let rule = CondFormat::new(s, CondRange::whole_columns(vec![c]), Rule::min_max());
            s.cond_formats.push(rule);
        }
        // One input column now: fewer result columns, so the old second result is retired.
        let (_, second) = p
            .analyze_linked_into(Some(&first), &smooth_request(y), &OutputTarget::NextToInput, RecalcMode::Manual)
            .unwrap();
        assert!(p.column(gone).is_none(), "the old result column was removed");
        let s = p.workbook(book).unwrap().sheet();
        assert!(s.notes.iter().all(|n| n.column != gone && n.column != keep), "orphan note: {:?}", s.notes);
        assert!(s.cond_formats.iter().all(|r| !r.range.columns.contains(&gone) && !r.range.columns.contains(&keep)));
        assert_eq!(s.notes.len(), 1);
        assert_eq!(s.cond_formats.len(), 1);
        let _ = (keep, second);
    }

    #[test]
    fn retiring_result_columns_drops_their_cell_formats() {
        use crate::cellformat::{CellFormat, FormatTarget};
        let (mut p, _x, y, book) = setup();
        let y2 = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0; 20])).unwrap();
        let two = Request { columns: vec![y, y2], ..smooth_request(y) };
        let (_, first) = p.analyze_linked_into(None, &two, &OutputTarget::NextToInput, RecalcMode::Manual).unwrap();
        let (keep, gone) = (first[0], first[1]);
        let bold = CellFormat { bold: Some(true), ..Default::default() };
        let s = p.workbook_mut(book).unwrap().sheet_mut();
        s.apply_cell_format(FormatTarget::whole_columns(vec![y, keep, gone]), bold);
        let _ = p
            .analyze_linked_into(Some(&first), &smooth_request(y), &OutputTarget::NextToInput, RecalcMode::Manual)
            .unwrap();
        let s = p.workbook(book).unwrap().sheet();
        assert!(
            s.cell_formats.iter().all(|r| !r.target.columns().contains(&gone) && !r.target.columns().contains(&keep))
        );
        assert!(s.cell_format_at(y, 0).bold, "the input column keeps its format");
    }

    #[test]
    fn applying_again_with_a_different_width_replaces_the_cross_tabulation_sheet() {
        let mut p = Project::new();
        let book = p.add_workbook("Book1");
        let text = |v: &[&str]| ColumnData::text(v.iter().map(|s| s.to_string()).collect());
        let a = p.add_column(book, 0, Designation::Y, text(&["x", "y", "x", "y", "x", "y"])).unwrap();
        let two = p.add_column(book, 0, Designation::Y, text(&["u", "v", "u", "v", "v", "u"])).unwrap();
        let three = p.add_column(book, 0, Designation::Y, text(&["u", "v", "w", "u", "v", "w"])).unwrap();
        let request = |b: ColumnId| Request {
            columns: vec![a, b],
            rows: RowRange::All,
            tool: Tool::Crosstab(Default::default()),
        };
        let none = RecalcMode::None;
        let (_, first) = p.analyze_linked_into(None, &request(two), &OutputTarget::NewSheet, none).unwrap();
        assert_eq!(p.workbook(book).unwrap().sheets.len(), 2);
        // Same width: the columns are replaced in place.
        let (_, same) = p.analyze_linked_into(Some(&first), &request(two), &OutputTarget::NewSheet, none).unwrap();
        assert_eq!(same, first);
        assert_eq!(p.workbook(book).unwrap().sheets.len(), 2);
        // A column with three levels makes a wider table: the old sheet goes, the new one stays.
        let (report, wider) =
            p.analyze_linked_into(Some(&first), &request(three), &OutputTarget::NewSheet, none).unwrap();
        assert_ne!(wider.len(), first.len());
        let sheets = &p.workbook(book).unwrap().sheets;
        assert_eq!(sheets.len(), 2, "{:?}", sheets.iter().map(|s| &s.name).collect::<Vec<_>>());
        assert!(first.iter().all(|c| p.column(*c).is_none()));
        assert_eq!(report.new_sheet, Some(1));
        assert!(wider.iter().all(|c| sheets[1].column(*c).is_some()));
    }

    #[test]
    fn applying_again_with_a_different_bin_count_replaces_the_2d_binning_sheet() {
        let mut p = Project::new();
        let book = p.add_workbook("Book1");
        let x = p.add_column(book, 0, Designation::Y, ColumnData::numeric((0..20).map(f64::from).collect())).unwrap();
        let y = p
            .add_column(book, 0, Designation::Y, ColumnData::numeric((0..20).map(|i| f64::from(i * i)).collect()))
            .unwrap();
        let request = |ny: usize| {
            let axis = |n| argos_calc::AxisBins { size: argos_calc::BinSize::Count(n), ..Default::default() };
            Request {
                columns: vec![x, y],
                rows: RowRange::All,
                tool: Tool::Binning2D(argos_calc::Bin2dOptions { x: axis(4), y: axis(ny), ..Default::default() }),
            }
        };
        let none = RecalcMode::None;
        let (_, first) = p.analyze_linked_into(None, &request(5), &OutputTarget::NewSheet, none).unwrap();
        let (_, again) = p.analyze_linked_into(Some(&first), &request(7), &OutputTarget::NewSheet, none).unwrap();
        assert_ne!(first.len(), again.len());
        assert_eq!(p.workbook(book).unwrap().sheets.len(), 2, "the earlier matrix sheet is gone");
        assert!(first.iter().all(|c| p.column(*c).is_none()));
    }

    /// The values of `cols`, in order.
    fn values(p: &Project, cols: &[ColumnId]) -> Vec<Vec<f64>> {
        cols.iter().map(|c| p.numeric(*c).unwrap().to_vec()).collect()
    }

    /// Equal values, where a missing value (NaN) equals a missing value.
    fn same_values(a: &[Vec<f64>], b: &[Vec<f64>]) -> bool {
        a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(x, y)| x.len() == y.len() && x.iter().zip(y).all(|(p, q)| p == q || (p.is_nan() && q.is_nan())))
    }

    /// The values a fresh run of `request` gives on a copy of `p`, in the order of its new columns.
    fn fresh_values(p: &Project, request: &Request) -> Vec<Vec<f64>> {
        let mut copy = p.clone();
        let report = copy.analyze_to(request, &OutputTarget::NextToInput).unwrap();
        values(&copy, &report.new_columns)
    }

    #[test]
    fn the_newly_linked_tools_follow_their_input_with_auto() {
        use crate::analysis::{BaselineSpec, ColumnMathSpec, CurveMathSpec, CurveOperand, EnvelopeSpec};
        use crate::analysis::{FftFilterSpec, InterpSpec, NormalizeRef, TraceInterpSpec};
        use argos_calc::{CurveOp, DiffOptions, NormalizeMethod, RefStat};
        let tools = |r: ColumnId| {
            vec![
                Tool::Differentiate(DiffOptions::default()),
                Tool::Normalize(NormalizeMethod::ZeroToOne),
                Tool::NormalizeRef(NormalizeRef::Column { column: r, stat: RefStat::Mean }),
                Tool::SubtractBaseline(BaselineSpec::Minimum),
                Tool::Interpolate(InterpSpec::default()),
                Tool::CurveMath(CurveMathSpec {
                    op: CurveOp::Add,
                    operand: CurveOperand::Constant(1.0),
                    common_only: false,
                }),
                Tool::ColumnMath(ColumnMathSpec { op: CurveOp::Multiply, operand: CurveOperand::Constant(2.0) }),
                Tool::FftFilter(FftFilterSpec::default()),
                Tool::Envelope(EnvelopeSpec::default()),
                Tool::Hilbert,
                Tool::TraceInterp(TraceInterpSpec::default()),
            ]
        };
        // Eleven tools, one run each: the ones T03 made linkable.
        for n in 0..11 {
            let (mut p, _x, y, book) = setup();
            let r = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![10.0; 20])).unwrap();
            let tool = tools(r)[n].clone();
            let request = Request { columns: vec![y], rows: RowRange::All, tool: tool.clone() };
            let report = p.analyze_linked(&request, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
            let outputs = report.new_columns.clone();
            let sheets = p.workbook(book).unwrap().sheets.len();
            let columns: usize = p.workbook(book).unwrap().sheets.iter().map(|s| s.columns.len()).sum();
            let before = p.clone();
            let old = values(&p, &outputs);
            p.column_mut(y).unwrap().data =
                ColumnData::numeric((0..20).map(|i| f64::from((i * i) % 7) + 1.0).collect());
            let problems = p.update_analysis_links(&before);
            assert!(problems.is_empty(), "{tool:?}: {problems:?}");
            assert_eq!(p.analysis_links[0].outputs, outputs, "{tool:?}: the same result columns");
            let now = p.workbook(book).unwrap();
            assert_eq!(
                (now.sheets.len(), now.sheets.iter().map(|s| s.columns.len()).sum::<usize>()),
                (sheets, columns)
            );
            assert!(!same_values(&old, &values(&p, &outputs)), "{tool:?}: the results changed");
            let want = fresh_values(&p, &request);
            assert!(same_values(&values(&p, &outputs), &want), "{tool:?}: the results equal a fresh run");
            assert_eq!(p.column(outputs[0]).unwrap().analysis.unwrap().state, FormulaState::Current);
        }
    }

    #[test]
    fn a_reference_column_that_alone_changes_reruns_the_linked_run() {
        use crate::analysis::{ColumnMathSpec, CurveMathSpec, CurveOperand, NormalizeRef};
        use argos_calc::{CurveOp, RefStat};
        let tools = |r: ColumnId| {
            [
                Tool::ColumnMath(ColumnMathSpec { op: CurveOp::Add, operand: CurveOperand::Reference(r) }),
                Tool::CurveMath(CurveMathSpec {
                    op: CurveOp::Add,
                    operand: CurveOperand::Reference(r),
                    common_only: false,
                }),
                Tool::NormalizeRef(NormalizeRef::Column { column: r, stat: RefStat::Max }),
            ]
        };
        for n in 0..3 {
            let (mut p, _x, y, book) = setup();
            let r = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![10.0; 20])).unwrap();
            let tool = tools(r)[n].clone();
            let request = Request { columns: vec![y], rows: RowRange::All, tool: tool.clone() };
            let report = p.analyze_linked(&request, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
            let outputs = report.new_columns.clone();
            let before = p.clone();
            p.column_mut(r).unwrap().data = ColumnData::numeric(vec![20.0; 20]);
            let problems = p.update_analysis_links(&before);
            assert!(problems.is_empty(), "{tool:?}: {problems:?}");
            assert_eq!(p.analysis_links[0].outputs, outputs, "{tool:?}: the same result columns");
            assert!(same_values(&values(&p, &outputs), &fresh_values(&p, &request)), "{tool:?}: a fresh run");
            if n < 2 {
                // y at row 3 is 3; the reference is 20 now (a curve on the same X values).
                assert_eq!(p.numeric(outputs[0]).unwrap()[3], 3.0 + 20.0, "{tool:?}: the sum follows r");
            }
        }
    }

    #[test]
    fn an_even_grid_interpolation_takes_over_its_new_interval() {
        use crate::analysis::InterpSpec;
        let (mut p, x, y, _) = setup();
        let request = Request { columns: vec![y], rows: RowRange::All, tool: Tool::Interpolate(InterpSpec::default()) };
        let report = p.analyze_linked(&request, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        let out = report.new_columns[0];
        let first = p.column(out).unwrap().sampling.clone().expect("an even grid");
        let before = p.clone();
        // The X values now run from 0 to 38 instead of 0 to 19: the grid of the result doubles its step.
        p.column_mut(x).unwrap().data = ColumnData::numeric((0..20).map(|i| 2.0 * f64::from(i)).collect());
        assert!(p.update_analysis_links(&before).is_empty());
        let grid = p.column(out).unwrap().sampling.clone().expect("still an even grid");
        assert_eq!(grid.x0, first.x0);
        assert!((grid.inc - 2.0 * first.inc).abs() < 1e-12, "{} vs {}", grid.inc, first.inc);
    }

    #[test]
    fn a_linked_tool_that_reads_another_linked_result_follows_it() {
        use argos_calc::NormalizeMethod;
        let (mut p, _x, y, _) = setup();
        let normalize =
            Request { columns: vec![y], rows: RowRange::All, tool: Tool::Normalize(NormalizeMethod::ZeroToOne) };
        let first = p.analyze_linked(&normalize, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        let normalized = first.new_columns[0];
        let hilbert = Request { columns: vec![normalized], rows: RowRange::All, tool: Tool::Hilbert };
        let second = p.analyze_linked(&hilbert, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        let out = second.new_columns[0];
        let before = p.clone();
        p.column_mut(y).unwrap().data = ColumnData::numeric((0..20).map(|i| f64::from((i * 3) % 7)).collect());
        assert!(p.update_analysis_links(&before).is_empty());
        assert!(same_values(&values(&p, &[out]), &fresh_values(&p, &hilbert)));
    }

    #[test]
    fn links_survive_a_save_as_json() {
        use crate::analysis::{ColumnMathSpec, CurveOperand};
        use argos_calc::CurveOp;
        let (mut p, _x, y, book) = setup();
        p.analyze_linked(&smooth_request(y), &OutputTarget::NewSheet, RecalcMode::Manual).unwrap();
        // A link that names a reference column (T03): the reference is one of its sources.
        let r = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![10.0; 20])).unwrap();
        let math = Request {
            columns: vec![y],
            rows: RowRange::All,
            tool: Tool::ColumnMath(ColumnMathSpec { op: CurveOp::Add, operand: CurveOperand::Reference(r) }),
        };
        p.analyze_linked(&math, &OutputTarget::NextToInput, RecalcMode::Manual).unwrap();
        let text = serde_json::to_string(&p).unwrap();
        let back: Project = serde_json::from_str(&text).unwrap();
        assert_eq!(back.analysis_links, p.analysis_links);
        assert_eq!(back.analysis_links[1].sources(), vec![y, r]);
    }

    #[test]
    fn a_run_that_writes_into_its_own_input_runs_once_and_is_not_linked() {
        // Simple Column Math with its default Existing target (the input itself): repeated at each edit it
        // would add 10 again and again, so it is not remembered.
        use crate::analysis::ColumnMathSpec;
        use crate::analysis::CurveOperand;
        use argos_calc::CurveOp;
        let (mut p, _x, y, _) = setup();
        let before_values = p.numeric(y).unwrap().to_vec();
        let add = Request {
            columns: vec![y],
            rows: RowRange::All,
            tool: Tool::ColumnMath(ColumnMathSpec { op: CurveOp::Add, operand: CurveOperand::Constant(10.0) }),
        };
        let target = OutputTarget::Existing(vec![y]);
        assert!(!p.can_link_run(&add, &target), "the output is the input");
        assert!(p.can_link_run(&add, &OutputTarget::NextToInput));
        p.analyze_linked(&add, &target, RecalcMode::Auto).unwrap();
        assert_eq!(p.numeric(y).unwrap(), before_values.iter().map(|v| v + 10.0).collect::<Vec<_>>().as_slice());
        assert!(p.analysis_links.is_empty(), "no link is kept");
        assert!(p.column(y).unwrap().analysis.is_none(), "no mark either");
        let before = p.clone();
        p.column_mut(y).unwrap().data = ColumnData::numeric(vec![5.0; 20]);
        assert!(p.update_analysis_links(&before).is_empty());
        assert_eq!(p.numeric(y).unwrap(), vec![5.0; 20].as_slice(), "an edit is not added to again");
    }

    #[test]
    fn a_run_that_writes_into_the_x_column_it_reads_is_not_linked() {
        use crate::analysis::ColumnMathSpec;
        use crate::analysis::CurveOperand;
        use argos_calc::CurveOp;
        let (mut p, x, y, _) = setup();
        let add = Request {
            columns: vec![y],
            rows: RowRange::All,
            tool: Tool::ColumnMath(ColumnMathSpec { op: CurveOp::Add, operand: CurveOperand::Constant(1.0) }),
        };
        // Writing into the X column of the input is a run that reads its own result as well.
        assert!(!p.can_link_run(&add, &OutputTarget::Existing(vec![x])));
        p.analyze_linked(&add, &OutputTarget::Existing(vec![x]), RecalcMode::Auto).unwrap();
        assert!(p.analysis_links.is_empty());
    }

    #[test]
    fn a_non_finite_option_is_refused_so_that_no_link_with_null_is_saved() {
        use crate::analysis::{BaselineSpec, EnvelopeSpec, FftFilterSpec, InterpSpec};
        use argos_calc::{EnvelopeOptions, FftFilterOptions, FftFilterType};
        let (mut p, _x, y, _) = setup();
        let inf = f64::INFINITY;
        let refused = [
            Tool::SubtractBaseline(BaselineSpec::Constant(inf)),
            Tool::SubtractBaseline(BaselineSpec::Constant(f64::NAN)),
            Tool::SubtractBaseline(BaselineSpec::Line((0.0, f64::NAN), (1.0, 1.0))),
            Tool::Interpolate(InterpSpec { range: Some((0.0, inf)), ..InterpSpec::default() }),
            Tool::Interpolate(InterpSpec { smoothing: f64::NAN, ..InterpSpec::default() }),
            Tool::FftFilter(FftFilterSpec {
                options: FftFilterOptions {
                    kind: FftFilterType::LowPass,
                    cutoff: Some(inf),
                    ..FftFilterOptions::default()
                },
                interval: None,
            }),
            Tool::Envelope(EnvelopeSpec { options: EnvelopeOptions { npts: inf, ..EnvelopeOptions::default() } }),
        ];
        for tool in refused {
            let request = Request { columns: vec![y], rows: RowRange::All, tool: tool.clone() };
            let columns = p.workbook(p.workbooks().next().unwrap().id).unwrap().sheets[0].columns.len();
            let r = p.analyze_linked(&request, &OutputTarget::NextToInput, RecalcMode::Manual);
            assert!(matches!(r, Err(AnalysisError::BadOption(_))), "{tool:?} is refused, got {r:?}");
            assert!(p.analysis_links.is_empty(), "{tool:?}: nothing is saved");
            assert_eq!(p.workbook(p.workbooks().next().unwrap().id).unwrap().sheets[0].columns.len(), columns);
        }
        // Saved links with the valid values still load again.
        let valid = Request {
            columns: vec![y],
            rows: RowRange::All,
            tool: Tool::SubtractBaseline(BaselineSpec::Constant(2.0)),
        };
        p.analyze_linked(&valid, &OutputTarget::NextToInput, RecalcMode::Manual).unwrap();
        let back: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back.analysis_links, p.analysis_links);
    }

    #[test]
    fn an_interpolation_onto_a_column_drops_the_old_even_grid() {
        use crate::analysis::InterpSpec;
        let (mut p, x, y, _) = setup();
        let grid = Request { columns: vec![y], rows: RowRange::All, tool: Tool::Interpolate(InterpSpec::default()) };
        let (_, out) = p.analyze_linked_into(None, &grid, &OutputTarget::NextToInput, RecalcMode::Manual).unwrap();
        assert!(p.column(out[0]).unwrap().sampling.is_some(), "an even grid first");
        let at = Request {
            columns: vec![y],
            rows: RowRange::All,
            tool: Tool::Interpolate(InterpSpec { at: Some(x), ..InterpSpec::default() }),
        };
        let (_, again) =
            p.analyze_linked_into(Some(&out), &at, &OutputTarget::NextToInput, RecalcMode::Manual).unwrap();
        assert_eq!(again, out, "the same column is replaced");
        assert!(p.column(out[0]).unwrap().sampling.is_none(), "its old interval goes with its old X values");
    }

    fn column_math(columns: Vec<ColumnId>, add: f64) -> Request {
        use crate::analysis::{ColumnMathSpec, CurveOperand};
        let spec = ColumnMathSpec { op: argos_calc::CurveOp::Add, operand: CurveOperand::Constant(add) };
        Request { columns, rows: RowRange::All, tool: Tool::ColumnMath(spec) }
    }

    fn trace() -> Tool {
        Tool::TraceInterp(crate::analysis::TraceInterpSpec::default())
    }

    /// Changes `column` and brings everything calculated up to date, as an edit in a document does.
    fn edit(p: &mut Project, column: ColumnId, v: Vec<f64>) {
        let before = p.clone();
        p.column_mut(column).unwrap().data = ColumnData::numeric(v);
        p.follow_edit(&before);
    }

    #[test]
    fn a_trace_interpolation_in_a_sheet_without_x_keeps_following_its_input() {
        for mode in [RecalcMode::Auto, RecalcMode::Manual] {
            let mut p = Project::new();
            let book = p.add_workbook("Book1");
            let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 3.0, 2.0, 5.0])).unwrap();
            let request = Request { columns: vec![y], rows: RowRange::All, tool: trace() };
            assert!(p.can_link_run(&request, &OutputTarget::NextToInput));
            let mut fresh = p.clone();
            let (_, out) = p.analyze_linked_into(None, &request, &OutputTarget::NextToInput, mode).unwrap();
            assert_eq!(p.analysis_links.len(), 1, "{mode:?}: the run is linked");
            // Apply again in the same window reads the row numbers again, not InterpolatedX1.
            let first = values(&p, &out);
            let (_, again) = p.analyze_linked_into(Some(&out), &request, &OutputTarget::NextToInput, mode).unwrap();
            assert_eq!((again, p.analysis_links.len()), (out.clone(), 1));
            assert_eq!(values(&p, &out), first);
            // A second link on the same input reads InterpolatedX1, so its X is no X for the first one either.
            let second = p.analyze_linked(&request, &OutputTarget::NextToInput, mode).unwrap().new_columns;
            assert_eq!(p.analysis_links.len(), 2);

            let changed = vec![4.0, 1.0, 6.0, 2.0, 9.0];
            edit(&mut p, y, changed.clone());
            if mode == RecalcMode::Manual {
                assert_eq!(p.column(out[0]).unwrap().analysis.unwrap().state, FormulaState::Pending);
                let before = p.clone();
                assert!(p.recalculate_pending_analyses(book).is_empty());
                p.follow_edit(&before);
            }
            fresh.column_mut(y).unwrap().data = ColumnData::numeric(changed);
            assert_eq!(values(&p, &out), fresh_values(&fresh, &request), "{mode:?}");
            assert_eq!(p.column(out[0]).unwrap().designation, Designation::X);
            assert_eq!(p.column(second[0]).unwrap().designation, Designation::X);
            assert_eq!(p.column(out[0]).unwrap().analysis.unwrap().state, FormulaState::Current, "{mode:?}");
        }
    }

    #[test]
    fn a_trace_interpolation_whose_x_column_is_deleted_does_not_read_its_own_result() {
        let (mut p, x, y, book) = setup();
        let request = Request { columns: vec![y], rows: RowRange::All, tool: trace() };
        let out = p.analyze_linked(&request, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap().new_columns;
        let before = p.clone();
        p.workbook_mut(book).unwrap().sheets[0].columns.retain(|c| c.id != x);
        p.follow_edit(&before);
        let changed: Vec<f64> = (0..20).map(|i| f64::from((i * 3) % 7)).collect();
        edit(&mut p, y, changed);
        let mut alone = p.clone();
        alone.workbook_mut(book).unwrap().sheets[0].columns.retain(|c| c.id == y);
        assert_eq!(values(&p, &out), fresh_values(&alone, &request), "the row numbers are the X now");
    }

    #[test]
    fn a_circle_through_another_linked_result_or_a_formula_is_not_linked() {
        for formula in [false, true] {
            let mut p = Project::new();
            let book = p.add_workbook("Book1");
            p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
            let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
            let add = |c| column_math(vec![c], 10.0);
            let mut c = p.analyze_linked(&add(b), &OutputTarget::NextToInput, RecalcMode::Auto).unwrap().new_columns[0];
            if formula {
                // The way back to B goes through a calculated column as well.
                let name = p.column(c).unwrap().short_name.clone();
                let before = p.clone();
                c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0; 3])).unwrap();
                let d = p.column_mut(c).unwrap();
                d.formula = Some(format!("col({name})"));
                d.recalc = RecalcMode::Auto;
                p.follow_edit(&before);
                assert_eq!(p.numeric(c).unwrap(), [11.0, 12.0, 13.0]);
            }
            let target = OutputTarget::Existing(vec![b]);
            assert!(!p.can_link_run(&add(c), &target));
            let before = p.clone();
            p.analyze_linked(&add(c), &target, RecalcMode::Auto).unwrap();
            p.follow_edit(&before);
            assert_eq!(p.numeric(b).unwrap(), [21.0, 22.0, 23.0]);
            assert_eq!(p.analysis_links.len(), 1, "only the first run is linked");
            edit(&mut p, b, vec![5.0, 22.0, 23.0]);
            assert_eq!(p.numeric(b).unwrap(), [5.0, 22.0, 23.0], "the edit is kept");
            let first = p.analysis_links[0].outputs[0];
            assert_eq!(p.numeric(first).unwrap(), [15.0, 32.0, 33.0], "the first result follows it");
        }
    }

    #[test]
    fn applying_again_into_existing_columns_keeps_them() {
        for mode in [RecalcMode::Auto, RecalcMode::None] {
            let (mut p, _x, y, book) = setup();
            let d = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![7.0; 20])).unwrap();
            let e = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![8.0; 20])).unwrap();
            let request = column_math(vec![y], 10.0);
            let want: Vec<f64> = p.numeric(y).unwrap().iter().map(|v| v + 10.0).collect();
            let mut previous: Option<Vec<ColumnId>> = None;
            // Beside the input, then into D, then into E: each time the column named holds the result.
            for target in [None, Some(d), Some(e)] {
                let output = target.map_or(OutputTarget::NextToInput, |t| OutputTarget::Existing(vec![t]));
                let (report, ids) = p.analyze_linked_into(previous.as_deref(), &request, &output, mode).unwrap();
                assert_eq!(report.new_columns, ids);
                if let Some(t) = target {
                    assert_eq!(ids, [t], "{mode:?}");
                }
                assert_eq!(p.numeric(ids[0]).unwrap(), want);
                assert_eq!(p.workbook(book).unwrap().sheets[0].columns.len(), 5, "{mode:?}: no column is lost");
                let marked: Vec<ColumnId> = p.workbook(book).unwrap().sheets[0]
                    .columns
                    .iter()
                    .filter(|c| c.analysis.is_some())
                    .map(|c| c.id)
                    .collect();
                if mode == RecalcMode::Auto {
                    assert_eq!((p.analysis_links.len(), &p.analysis_links[0].outputs), (1, &ids));
                    assert_eq!(marked, ids, "only the result carries the mark");
                } else {
                    assert!(p.analysis_links.is_empty() && marked.is_empty());
                }
                previous = Some(ids);
            }
            if mode == RecalcMode::Auto {
                edit(&mut p, y, vec![1.0; 20]);
                assert_eq!(p.numeric(e).unwrap(), [11.0; 20]);
                assert_eq!(p.numeric(d).unwrap(), want, "D is no result any more");
                // Back beside the input: E is a column of the user and keeps what it holds.
                let (_, ids) =
                    p.analyze_linked_into(previous.as_deref(), &request, &OutputTarget::NextToInput, mode).unwrap();
                assert!(![y, d, e].contains(&ids[0]));
                assert!(p.column(e).unwrap().analysis.is_none());
                assert_eq!((p.analysis_links.len(), &p.analysis_links[0].outputs), (1, &ids));
            }
        }
    }

    #[test]
    fn applying_into_the_input_after_a_run_beside_it_keeps_the_input() {
        let (mut p, _x, y, book) = setup();
        let request = column_math(vec![y], 10.0);
        let want: Vec<f64> = p.numeric(y).unwrap().iter().map(|v| v + 10.0).collect();
        let (_, c) = p.analyze_linked_into(None, &request, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        let (_, ids) =
            p.analyze_linked_into(Some(&c), &request, &OutputTarget::Existing(vec![y]), RecalcMode::Auto).unwrap();
        assert_eq!(ids, [y]);
        assert_eq!(p.numeric(y).unwrap(), want);
        assert!(p.analysis_links.is_empty());
        assert!(p.workbook(book).unwrap().sheets[0].columns.iter().all(|c| c.analysis.is_none()));
    }

    #[test]
    fn an_iir_filter_moved_to_an_existing_column_keeps_one_set_of_sheets() {
        use argos_calc::{IirOutputs, IirSpec};
        let (mut p, _x, y, book) = setup();
        let d = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![7.0; 20])).unwrap();
        let spec = IirSpec { outputs: IirOutputs { sos: true, ..Default::default() }, ..Default::default() };
        let request = Request { columns: vec![y], rows: RowRange::All, tool: Tool::IirFilter(spec) };
        let (_, first) = p.analyze_linked_into(None, &request, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        let target = OutputTarget::Existing(vec![d]);
        let (_, ids) = p.analyze_linked_into(Some(&first), &request, &target, RecalcMode::Auto).unwrap();
        assert_eq!(ids[0], d);
        assert_eq!(p.numeric(d).unwrap(), p.numeric(first[0]).unwrap());
        assert_eq!(p.workbook(book).unwrap().sheets.len(), 2, "the filter sheet of the first run is gone");
    }

    /// A book with X and `n` columns of three rows: 1, 2, 3 in the first and zeros in the others.
    fn columns(n: usize) -> (Project, Vec<ColumnId>) {
        let mut p = Project::new();
        let book = p.add_workbook("Book1");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0, 2.0])).unwrap();
        let mut add = |v: Vec<f64>| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
        let c = (0..n).map(|i| add(if i == 0 { vec![1.0, 2.0, 3.0] } else { vec![0.0; 3] })).collect();
        (p, c)
    }

    /// Links `from` + `add` into the existing column `to`.
    fn sum_into(p: &mut Project, from: ColumnId, add: f64, to: ColumnId, mode: RecalcMode) {
        let before = p.clone();
        p.analyze_linked(&column_math(vec![from], add), &OutputTarget::Existing(vec![to]), mode).unwrap();
        p.follow_edit(&before);
    }

    fn state(p: &Project, c: ColumnId) -> FormulaState {
        p.column(c).unwrap().analysis.unwrap().state
    }

    #[test]
    fn a_link_runs_behind_a_later_link_that_writes_its_input() {
        let (p, c) = columns(3);
        let mut d = crate::Document::new(p);
        d.apply("b", |p| sum_into(p, c[1], 10.0, c[2], RecalcMode::Auto));
        d.apply("c", |p| sum_into(p, c[0], 1.0, c[1], RecalcMode::Auto));
        assert_eq!(d.project().numeric(c[2]).unwrap(), [12.0, 13.0, 14.0]);
        let old = d.project().clone();
        d.apply("edit", |p| p.column_mut(c[0]).unwrap().data = ColumnData::numeric(vec![5.0, 6.0, 7.0]));
        assert_eq!(d.project().numeric(c[1]).unwrap(), [6.0, 7.0, 8.0]);
        assert_eq!(d.project().numeric(c[2]).unwrap(), [16.0, 17.0, 18.0], "a + 11");
        assert_eq!(state(d.project(), c[2]), FormulaState::Current);
        d.undo();
        assert_eq!(values(d.project(), &c), values(&old, &c), "one undo step");
    }

    #[test]
    fn manual_links_wait_together_in_either_stored_order() {
        for turned in [false, true] {
            let (mut p, c) = columns(3);
            let mut runs = [(c[0], 1.0, c[1]), (c[1], 10.0, c[2])];
            if turned {
                runs.reverse();
            }
            for (from, add, to) in runs {
                sum_into(&mut p, from, add, to, RecalcMode::Manual);
            }
            for link in [p.analysis_link_of(c[1]).unwrap(), p.analysis_link_of(c[2]).unwrap()] {
                p.recalculate_analysis(link).unwrap();
            }
            edit(&mut p, c[0], vec![5.0, 6.0, 7.0]);
            assert_eq!([state(&p, c[1]), state(&p, c[2])], [FormulaState::Pending; 2], "turned: {turned}");
            assert_eq!(p.numeric(c[2]).unwrap(), [12.0, 13.0, 14.0], "nothing ran");
        }
    }

    #[test]
    fn a_manual_link_waits_behind_a_later_auto_link_and_an_auto_link_behind_a_manual_one() {
        for turned in [false, true] {
            for (one, two) in [(RecalcMode::Auto, RecalcMode::Manual), (RecalcMode::Manual, RecalcMode::Auto)] {
                let (mut p, c) = columns(3);
                let mut runs = [(c[0], 1.0, c[1], one), (c[1], 10.0, c[2], two)];
                if turned {
                    runs.reverse();
                }
                for (from, add, to, mode) in runs {
                    sum_into(&mut p, from, add, to, mode);
                }
                for link in [p.analysis_link_of(c[1]).unwrap(), p.analysis_link_of(c[2]).unwrap()] {
                    p.recalculate_analysis(link).unwrap();
                }
                edit(&mut p, c[0], vec![5.0, 6.0, 7.0]);
                let first_ran = one == RecalcMode::Auto;
                assert_eq!(p.numeric(c[1]).unwrap()[0], if first_ran { 6.0 } else { 2.0 });
                assert_eq!(p.numeric(c[2]).unwrap()[0], 12.0, "the old values, turned: {turned}");
                let expected = if first_ran { FormulaState::Pending } else { FormulaState::Current };
                assert_eq!(state(&p, c[2]), expected, "turned: {turned}");
                let link = p.analysis_link_of(if first_ran { c[2] } else { c[1] }).unwrap();
                let before = p.clone();
                p.recalculate_analysis(link).unwrap();
                p.follow_edit(&before);
                assert_eq!(p.numeric(c[2]).unwrap()[0], 16.0, "turned: {turned}");
            }
        }
    }

    #[test]
    fn a_chain_of_links_stored_in_reverse_is_right_after_one_edit() {
        let (mut p, c) = columns(4);
        for i in (0..3).rev() {
            sum_into(&mut p, c[i], 1.0, c[i + 1], RecalcMode::Auto);
        }
        edit(&mut p, c[0], vec![5.0, 6.0, 7.0]);
        assert_eq!(values(&p, &c[1..]), [[6.0, 7.0, 8.0], [7.0, 8.0, 9.0], [8.0, 9.0, 10.0]]);
    }

    #[test]
    fn a_link_runs_behind_a_later_link_that_writes_its_reference() {
        use crate::analysis::{ColumnMathSpec, CurveOperand};
        let (mut p, c) = columns(4);
        let spec = ColumnMathSpec { op: argos_calc::CurveOp::Add, operand: CurveOperand::Reference(c[1]) };
        let sum = Request { columns: vec![c[3]], rows: RowRange::All, tool: Tool::ColumnMath(spec) };
        p.analyze_linked(&sum, &OutputTarget::Existing(vec![c[2]]), RecalcMode::Auto).unwrap();
        sum_into(&mut p, c[0], 1.0, c[1], RecalcMode::Auto);
        edit(&mut p, c[0], vec![5.0, 6.0, 7.0]);
        assert_eq!(p.numeric(c[2]).unwrap(), [6.0, 7.0, 8.0]);
    }

    /// A saved project whose links read one another in a circle of columns 1, 2 and 3 (each the one before + 1);
    /// column 0 is the reference that the first of them adds, and column 4 is column 3 + 100. `order` is the
    /// stored order of the four links.
    fn circle(order: [usize; 4]) -> (Project, Vec<ColumnId>) {
        use crate::analysis::{ColumnMathSpec, CurveOperand};
        let (mut p, c) = columns(5);
        let runs = [(c[3], 0.0, c[1]), (c[1], 1.0, c[2]), (c[2], 1.0, c[3]), (c[3], 100.0, c[4])];
        for i in order {
            let (from, add, to) = runs[i];
            let mut tool = LinkTool::from_tool(&column_math(vec![from], add).tool).unwrap();
            if i == 0 {
                let operand = CurveOperand::Reference(c[0]);
                tool = LinkTool::ColumnMath(ColumnMathSpec { op: argos_calc::CurveOp::Add, operand });
            }
            p.add_analysis_link(AnalysisLink {
                mode: RecalcMode::Auto,
                columns: vec![from],
                rows: RowRange::All,
                tool,
                output: OutputTarget::Existing(vec![to]),
                outputs: vec![to],
            });
        }
        let text = serde_json::to_string(&p).unwrap();
        (serde_json::from_str(&text).unwrap(), c)
    }

    #[test]
    fn a_circle_of_links_from_a_saved_project_runs_once() {
        for order in [[0, 1, 2, 3], [3, 2, 1, 0], [2, 0, 3, 1], [1, 3, 0, 2]] {
            // An edit of a column of the circle stays, and the others follow it once.
            let (mut p, c) = circle(order);
            edit(&mut p, c[1], vec![5.0; 3]);
            let first = |p: &Project| c[1..].iter().map(|c| p.numeric(*c).unwrap()[0]).collect::<Vec<_>>();
            assert_eq!(first(&p), [5.0, 6.0, 7.0, 107.0], "{order:?}");
            // An edit outside the circle goes round once: 7 + 10, and not on from there.
            edit(&mut p, c[0], vec![10.0; 3]);
            assert_eq!(first(&p), [17.0, 18.0, 19.0, 119.0], "{order:?}");
        }
    }

    #[test]
    fn a_circle_of_links_runs_once_when_a_cell_formula_reads_it() {
        let (mut p, c) = circle([0, 1, 2, 3]);
        let book = p.workbooks().next().unwrap().id;
        let reader = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0; 3])).unwrap();
        let sheet = p.workbook_mut(book).unwrap().sheet_mut();
        sheet.set_cell_link(reader, 0, Some((c[3], 0)));
        edit(&mut p, c[1], vec![5.0; 3]);
        let first: Vec<f64> = c[1..].iter().map(|c| p.numeric(*c).unwrap()[0]).collect();
        assert_eq!(first, [5.0, 6.0, 7.0, 107.0]);
        assert_eq!(p.numeric(reader).unwrap()[0], 7.0);
    }

    #[test]
    fn a_circle_fed_by_another_link_runs_once_when_a_cell_link_reads_it() {
        // The feeding link is one, or a chain of two of which only the second runs again in the next round.
        for chain in [false, true] {
            let mode = RecalcMode::Auto;
            let (mut p, c) = circle([0, 1, 2, 3]);
            let book = p.workbooks().next().unwrap().id;
            let mut add = || p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0; 3])).unwrap();
            let (s, between, reader) = (add(), add(), add());
            if chain {
                sum_into(&mut p, between, 0.0, c[0], mode);
                sum_into(&mut p, s, 0.0, between, mode);
            } else {
                sum_into(&mut p, s, 0.0, c[0], mode);
            }
            c[1..].iter().for_each(|c| p.column_mut(*c).unwrap().data = ColumnData::numeric(vec![0.0; 3]));
            p.workbook_mut(book).unwrap().sheet_mut().set_cell_link(reader, 0, Some((c[3], 0)));
            edit(&mut p, s, vec![10.0; 3]);
            let first: Vec<f64> = c.iter().map(|c| p.numeric(*c).unwrap()[0]).collect();
            assert_eq!(first, [10.0, 10.0, 11.0, 12.0, 112.0], "chain: {chain}");
            assert_eq!(p.numeric(reader).unwrap()[0], 12.0);
        }
    }

    #[test]
    fn of_two_links_into_one_column_the_later_one_stays_last() {
        let (mut p, c) = columns(3);
        sum_into(&mut p, c[0], 1.0, c[1], RecalcMode::Auto);
        sum_into(&mut p, c[0], 100.0, c[2], RecalcMode::Auto);
        sum_into(&mut p, c[1], 10.0, c[2], RecalcMode::Auto);
        edit(&mut p, c[0], vec![5.0, 6.0, 7.0]);
        assert_eq!(p.numeric(c[2]).unwrap(), [16.0, 17.0, 18.0], "x + 10");
    }

    #[test]
    fn a_link_runs_when_a_run_gives_it_another_x_column() {
        for mode in [RecalcMode::Auto, RecalcMode::Manual] {
            let mut p = Project::new();
            let book = p.add_workbook("Book1");
            let mut add = |d, v: &[f64]| p.add_column(book, 0, d, ColumnData::numeric(v.to_vec())).unwrap();
            add(Designation::X, &[0.0, 1.0, 2.0, 3.0]);
            let b = add(Designation::Y, &[1.0, 3.0, 2.0, 5.0]);
            let request = Request { columns: vec![b], rows: RowRange::All, tool: trace() };
            let out = p.analyze_linked(&request, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap().new_columns;
            let n = p.column(out[0]).unwrap().len();
            let squares = ColumnData::numeric((0..n).map(|i| (i * i) as f64).collect());
            let e = p.add_column(book, 0, Designation::Y, squares).unwrap();
            let tool = Tool::Differentiate(DiffOptions::default());
            let slope = Request { columns: vec![e], rows: RowRange::All, tool };
            p.column_mut(out[0]).unwrap().designation = Designation::Y;
            let new = p.analyze_linked(&slope, &OutputTarget::NextToInput, mode).unwrap().new_columns;
            assert!(!p.link_sources(1).contains(&out[0]), "the X column is A");
            edit(&mut p, b, vec![4.0, 1.0, 6.0, 9.0]);
            assert!(p.link_sources(1).contains(&out[0]), "the X column is C again");
            if mode == RecalcMode::Manual {
                assert_eq!(state(&p, new[0]), FormulaState::Pending);
                continue;
            }
            assert_eq!(state(&p, new[0]), FormulaState::Current);
            let made = values(&p, &new);
            assert!(same_values(&made, &fresh_values(&p, &slope)), "{made:?}");
        }
    }

    #[test]
    fn links_keep_their_stored_order_where_nothing_else_is_needed() {
        let order = |first: &[usize], readers: &[&[usize]]| {
            let readers: Vec<Vec<usize>> = readers.iter().map(|r| r.to_vec()).collect();
            run_order(first, &readers)
        };
        let plain = |v: &[usize]| v.iter().map(|i| (*i, false)).collect::<Vec<_>>();
        assert_eq!(order(&[0, 1, 2], &[&[], &[], &[]]), plain(&[0, 1, 2]));
        assert_eq!(order(&[0, 1, 2], &[&[], &[], &[0]]), plain(&[1, 2, 0]));
        assert_eq!(order(&[0, 1], &[&[2], &[], &[]]), plain(&[0, 1, 2]), "a follower does not overtake");
        assert_eq!(
            order(&[0, 2], &[&[3], &[], &[], &[0, 1]]),
            [(0, true), (2, false), (3, true), (1, false)],
            "beside a circle too"
        );
        assert_eq!(order(&[1], &[&[], &[0, 2], &[], &[]]), plain(&[1, 0, 2]), "only what the edit reaches");
        assert_eq!(order(&[1], &[&[1], &[0, 2], &[]]), [(1, true), (0, true), (2, false)]);
        assert_eq!(order(&[0], &[&[0, 1], &[]]), [(0, true), (1, false)], "a link that reads its own result");
        // A long chain in reverse does not go deep.
        let n = 100_000;
        let chain: Vec<Vec<usize>> = (0..n).map(|i| if i == 0 { vec![] } else { vec![i - 1] }).collect();
        assert!(run_order(&[n - 1], &chain).into_iter().eq((0..n).rev().map(|i| (i, false))));
    }
}
