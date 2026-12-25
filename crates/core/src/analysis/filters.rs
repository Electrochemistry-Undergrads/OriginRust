//! The IIR Filter and FIR Filter tools of `Project::analyze` (Analysis > Signal Processing; T55,
//! analysis-tools.md 17). The filters are designed and applied by `argos_calc::{iir, fir}`; this
//! file reads the input, takes the sample frequency from the X column when the frequencies are in
//! Hz and writes the filtered column next to the input, with the filter in its comment. The forms of an IIR filter
//! that were asked for (SOS matrix, zeros and poles, state space, coefficients) go to sheets of their own, and
//! Apply IIR Filter reads such a sheet back (Origin's `dfilterapply`).

use super::*;
use crate::Workbook;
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

/// Whether two inputs have the same filter. Another X start gives the same step other last digits.
fn same_filter(a: &IirFilter, b: &IirFilter) -> bool {
    a.poles.len() == b.poles.len() && a.wn.iter().zip(&b.wn).all(|(a, b)| (a - b).abs() <= 1e-6 * a.abs())
}

fn ends_note(name: &str) -> String {
    format!(
        "{name}: at the ends of the column the start of the single sections is larger than the signal. \
         Forward-backward filtering runs each second-order section on its own with 6 extra points at both ends \
         (Origin's rule), which many or sharp sections cannot bear; a lower order or one-way filtering avoids it."
    )
}

/// Where the sample frequency of a run without one came from, for a refusal that compares with it.
fn taken_frequency(x: &[f64]) -> String {
    match x_step(x) {
        Some(step) => format!("the sample frequency {} Hz is 1 / the X step (1 without an X column)", num(1.0 / step)),
        None => "the input gives no X step (it has one row, or its X does not increase), so 1 Hz was taken as the \
                 sample frequency; give the sample frequency"
            .to_string(),
    }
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
        let y = inp.signal()?;
        let out = model.apply(&y, spec.forward_backward).map_err(|e| error(e, &inp.short))?;
        if spec.forward_backward
            && let FilterModel::Sos(sos) = &model
            && calc::ends_dominate(sos, &y, &out)
        {
            notes.push(ends_note(&inp.short));
        }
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
    notes: &mut Vec<String>,
) -> Result<(), AnalysisError> {
    // Inputs with another X step have another filter; each filter is written once, with what it is and the inputs
    // that it filtered.
    let mut written: Vec<(IirFilter, String, Vec<&str>)> = Vec::new();
    for inp in inputs {
        let y = inp.signal()?;
        let fs = 1.0 / auto_interval(inp.xs());
        let filter = spec.design(Some(fs)).map_err(|e| match e {
            // The frequencies are checked against a sample frequency that the user did not type.
            calc::FilterError::BadFrequency(text) if spec.unit == FreqUnit::Hz && spec.sample_frequency.is_none() => {
                AnalysisError::BadOption(format!("IIR filter: {text}; {}", taken_frequency(inp.xs())))
            }
            e => error(e, "IIR filter"),
        })?;
        let out = spec.apply(&filter, &y).map_err(|e| error(e, &inp.short))?;
        if spec.forward_backward && spec.origin_rules && calc::ends_dominate(&filter.sos, &y, &out) {
            notes.push(ends_note(&inp.short));
        }
        let fs_used = spec.sample_frequency.unwrap_or(fs);
        let mut how = format!("order {}, Fc {}", spec.shown_order(&filter), freqs(&filter.wn, spec.unit, fs_used));
        if spec.order.is_none() {
            how = format!("minimum {how}");
        }
        let kind = format!("{} {} IIR filter", spec.method.label(), word(spec.response));
        match written.iter_mut().find(|w| same_filter(&w.0, &filter)) {
            Some(w) => w.2.push(&inp.short),
            None => written.push((filter, format!("{kind} ({how})"), vec![&inp.short])),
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
    for (filter, mut what, of) in written {
        // With several inputs a sheet says whose filter it holds: a later run takes it over for those only.
        if inputs.len() > 1 {
            what = format!("{what} of {}", of.join(", "));
        }
        form_sheets(spec, &filter, &what, sheets);
    }
    Ok(())
}

/// The kind of a sheet of [`form_sheets`], from the long name of one of its columns; `None` when the user gave
/// every column another name.
fn sheet_kind(long_names: &[String]) -> Option<&'static str> {
    long_names.iter().find_map(|n| match n.as_str() {
        "b0" | "b1" | "b2" | "a0" | "a1" | "a2" => Some("sos"),
        "Zeros Re" | "Zeros Im" | "Poles Re" | "Poles Im" => Some("zpk"),
        "Numerator" | "Denominator" => Some("coefficients"),
        n if n.contains(" | ") => Some("state space"),
        _ => None,
    })
}

fn long_names(b: &Workbook, ids: &[ColumnId]) -> Vec<String> {
    ids.iter().filter_map(|id| b.sheets.iter().find_map(|s| s.column(*id))).map(|c| c.long_name.clone()).collect()
}

fn sheet_of(b: &Workbook, id: ColumnId) -> Option<usize> {
    b.sheets.iter().position(|s| s.column(id).is_some())
}

/// The short name of the input that a filtered column of [`run_iir`] names in its comment.
fn filtered_input(c: &Column) -> Option<&str> {
    Some(c.comments.split_once(" IIR filter of ")?.1.split_once(" (")?.0)
}

/// What each input was called at the earlier run and is called now, from the comments of its filtered column then
/// (`old`) and now (`new`), in the order of the inputs. A short name may have changed or gone to another input since.
/// An old comment that the user changed counts as the name of today, unless another old one has that name.
fn input_names(b: &Workbook, old: &[ColumnId], new: &[ColumnId]) -> [Vec<Option<String>>; 2] {
    let column = |id: &ColumnId| b.sheets.iter().find_map(|s| s.column(*id));
    let (mut said, mut now) = (Vec::new(), Vec::new());
    for (old, new) in old.iter().zip(new) {
        // A new sheet also holds copies of the X columns: they are not filtered columns.
        let Some(c) = column(new).filter(|c| c.designation != Designation::X) else { continue };
        said.push(column(old).and_then(filtered_input).map(str::to_string));
        now.push(filtered_input(c).map(str::to_string));
    }
    let then = said
        .iter()
        .zip(&now)
        .map(|(then, now)| then.clone().or_else(|| now.clone().filter(|_| !said.contains(now))))
        .collect();
    [then, now]
}

/// Whose filter a sheet holds, to tell whether an old sheet and a new one belong together: the places of the inputs
/// that the comment of the sheet names (`run_iir`), found in `names`, their names at the run that wrote the sheet.
/// With one input there is nothing to mix up; with several, `None` when the comment or a name is gone.
fn sheet_owner(b: &Workbook, ids: &[ColumnId], names: &[Option<String>]) -> Option<Vec<usize>> {
    if names.len() == 1 {
        return Some(vec![0]);
    }
    let mut columns = ids.iter().filter_map(|id| b.sheets.iter().find_map(|s| s.column(*id)));
    let of = columns.find_map(|c| c.comments.rsplit_once(") of ").map(|(_, inputs)| inputs))?;
    of.split(", ").map(|name| names.iter().position(|n| n.as_deref() == Some(name))).collect()
}

/// For each sheet of the new run, the old sheet it replaces (its place in the book) and, for each of its columns,
/// the old column that takes the values. `None`: the new sheet stays as it is.
type Pairs = Vec<Option<(usize, Vec<Option<ColumnId>>)>>;

/// Pairs by place, for a run with the same columns as the earlier one: `old` are the ids of the earlier run's
/// filter columns in the order the run wrote them, deleted ones included, so each keeps its place whatever it
/// is called now. `None` when the columns still there do not fit the sheets `new` of this run, or a sheet would get
/// the filter of other inputs ([`sheet_owner`]).
fn pairs_by_place(
    b: &Workbook,
    old: &[ColumnId],
    new: &[Vec<ColumnId>],
    [then, now]: &[Vec<Option<String>>; 2],
) -> Option<Pairs> {
    if old.len() != new.iter().map(Vec::len).sum::<usize>() {
        return None;
    }
    let mut rest = old;
    let mut taken: Vec<usize> = Vec::new();
    let mut pairs = Vec::new();
    for group in new {
        let (mine, others) = rest.split_at(group.len());
        rest = others;
        let partners: Vec<Option<ColumnId>> = mine.iter().map(|&id| sheet_of(b, id).map(|_| id)).collect();
        let live: Vec<ColumnId> = partners.iter().flatten().copied().collect();
        let Some(at) = live.first().and_then(|id| sheet_of(b, *id)) else {
            pairs.push(None);
            continue;
        };
        let kind = sheet_kind(&long_names(b, &live));
        if taken.contains(&at)
            || live.iter().any(|id| sheet_of(b, *id) != Some(at))
            || kind.is_some_and(|k| Some(k) != sheet_kind(&long_names(b, group)))
            || sheet_owner(b, &live, then).is_none_or(|o| Some(o) != sheet_owner(b, group, now))
        {
            return None;
        }
        taken.push(at);
        pairs.push(Some((at, partners)));
    }
    Some(pairs)
}

/// Pairs by kind, for a run that [`pairs_by_place`] cannot take (another order of a state space, a form ticked or
/// unticked, other inputs sharing a filter). A sheet is taken over only by a sheet of the filter of the same inputs
/// ([`sheet_owner`]). An old sheet left without one goes, so that whatever reads it reports it instead of going on
/// with another filter.
fn pairs_by_kind(
    b: &Workbook,
    old: &[ColumnId],
    new: &[Vec<ColumnId>],
    [then, now]: &[Vec<Option<String>>; 2],
) -> Pairs {
    let mut pairs: Pairs = vec![None; new.len()];
    let mut sheets: Vec<(usize, Vec<ColumnId>)> = Vec::new();
    for &id in old {
        let Some(i) = sheet_of(b, id) else { continue };
        match sheets.iter_mut().find(|(at, _)| *at == i) {
            Some((_, ids)) => ids.push(id),
            None => sheets.push((i, vec![id])),
        }
    }
    let describe = |ids: &[ColumnId], names| (sheet_owner(b, ids, names), sheet_kind(&long_names(b, ids)));
    let old_is: Vec<_> = sheets.iter().map(|(_, ids)| describe(ids, then)).collect();
    let new_is: Vec<_> = new.iter().map(|ids| describe(ids, now)).collect();
    let mut chosen: Vec<(usize, usize)> = Vec::new();
    for (n, (owner, kind)) in new_is.iter().enumerate() {
        let same = |(o, k): &(Option<Vec<usize>>, Option<&str>)| owner.is_some() && o == owner && k == kind;
        chosen.extend(old_is.iter().position(same).map(|o| (o, n)));
    }
    // Sheets whose columns were all renamed, when they are as many as the new sheets of their inputs still without one.
    for (n, (owner, _)) in new_is.iter().enumerate() {
        if owner.is_none() || chosen.iter().any(|c| c.1 == n) {
            continue;
        }
        let unnamed: Vec<usize> =
            (0..sheets.len()).filter(|&o| old_is[o].1.is_none() && old_is[o].0 == *owner).collect();
        let open: Vec<usize> =
            (0..new.len()).filter(|&m| new_is[m].0 == *owner && chosen.iter().all(|c| c.1 != m)).collect();
        if unnamed.len() == open.len() {
            chosen.extend(unnamed.into_iter().zip(open));
        }
    }
    for (o, n) in chosen {
        let (at, ids) = &sheets[o];
        pairs[n] = Some((*at, columns_by_name(b, ids, &new[n])));
    }
    pairs
}

/// The old column of a sheet for each new one: the one of the same long name; then, for those renamed, in order.
fn columns_by_name(b: &Workbook, old: &[ColumnId], new: &[ColumnId]) -> Vec<Option<ColumnId>> {
    let mut left = old.to_vec();
    let mut out: Vec<Option<ColumnId>> = new
        .iter()
        .map(|&id| {
            let name = long_names(b, &[id]);
            left.iter().position(|o| long_names(b, &[*o]) == name).map(|k| left.remove(k))
        })
        .collect();
    // The last column of a state space, B over D, stays the last one whatever the order.
    if sheet_kind(&long_names(b, new)) == Some("state space")
        && let Some(last @ None) = out.last_mut()
        && left.last() == old.last()
    {
        *last = left.pop();
    }
    let mut left = left.into_iter();
    for partner in out.iter_mut().filter(|p| p.is_none()) {
        *partner = left.next();
    }
    out
}

impl Project {
    /// Replaces the earlier run of an IIR filter (`outputs`) with the run that `report` describes, by the role of
    /// each column: a filtered column takes the new values where it stands, whatever happens to the sheets of the
    /// filter; while these have the same columns as before, each column takes its values where it stood, whatever
    /// it is called now ([`pairs_by_place`]), and otherwise the sheets are matched by kind ([`pairs_by_kind`]). With
    /// several filtered columns a sheet is only taken over for the inputs whose filter it held ([`sheet_owner`]). A
    /// sheet or column that was deleted is made again, one that is no longer asked for goes. Returns the columns
    /// that hold the results, the filtered ones first; `None` (and nothing changed) when the filtered columns of
    /// the earlier run are not all there or their number changed.
    pub(crate) fn replace_iir_run(&mut self, outputs: &[ColumnId], report: &mut Report) -> Option<Vec<ColumnId>> {
        let book = report.book;
        let b = self.workbook(book)?;
        let filter_new: Vec<usize> = report.more_sheets.clone();
        let main_new: Vec<ColumnId> = report
            .new_columns
            .iter()
            .copied()
            .filter(|id| sheet_of(b, *id).is_some_and(|i| !filter_new.contains(&i)))
            .collect();
        let main_sheet = sheet_of(b, *outputs.first()?)?;
        let main_old: Vec<ColumnId> =
            outputs.iter().copied().take_while(|id| sheet_of(b, *id) == Some(main_sheet)).collect();
        if main_old.len() != main_new.len() {
            return None;
        }
        let old = &outputs[main_old.len()..];
        let new: Vec<Vec<ColumnId>> =
            filter_new.iter().map(|&at| b.sheets[at].columns.iter().map(|c| c.id).collect()).collect();
        let names = input_names(b, &main_old, &main_new);
        let pairs = pairs_by_place(b, old, &new, &names).unwrap_or_else(|| pairs_by_kind(b, old, &new, &names));
        let kept: Vec<ColumnId> = pairs.iter().flatten().flat_map(|(_, p)| p.iter().flatten().copied()).collect();
        let stale: Vec<ColumnId> =
            old.iter().copied().filter(|id| sheet_of(b, *id).is_some() && !kept.contains(id)).collect();

        for (old, new) in main_old.iter().zip(&main_new) {
            self.take_over(*old, *new);
        }
        let mut result = main_old;
        let mut used: Vec<ColumnId> = main_new.iter().copied().filter(|id| !result.contains(id)).collect();
        for (new, pair) in new.into_iter().zip(pairs) {
            let Some((at, partners)) = pair else {
                result.extend(new);
                continue;
            };
            // Where the next column that the sheet does not have yet goes.
            let mut next = 0;
            for (id, partner) in new.into_iter().zip(partners) {
                // The copy in the sheet of the new run goes with the rest of that sheet.
                used.push(id);
                if let Some(old) = partner {
                    next = self.workbook(book)?.sheets[at].column_index(old).map_or(next, |i| i + 1);
                    self.take_over(old, id);
                    result.push(old);
                } else {
                    let mut column = self.column(id)?.clone();
                    let ws = &mut self.workbook_mut(book)?.sheets[at];
                    column.short_name = ws.next_short_name();
                    let i = next.min(ws.columns.len());
                    ws.columns.insert(i, column);
                    next = i + 1;
                    result.push(id);
                }
            }
        }
        // The new filtered columns and sheets that were copied into old ones go; so do old sheets with nothing left.
        let added: Vec<usize> = report.new_sheet.iter().chain(&report.more_sheets).copied().collect();
        let input = report.sheet;
        let b = self.workbook_mut(book)?;
        // The sheets have no id: the input's is known by a column that stays in it.
        let in_input = b.sheets.get(input)?.columns.first()?.id;
        let mut i = 0;
        b.sheets.retain_mut(|sheet| {
            let had = sheet.columns.len();
            // A column moved into an old sheet has the same id there: only the sheet it came from loses it.
            if added.contains(&i) || i == input {
                sheet.columns.retain(|c| !used.contains(&c.id));
            }
            if sheet.columns.iter().any(|c| stale.contains(&c.id)) {
                sheet.columns.retain(|c| !stale.contains(&c.id));
                sheet.remap_cond_format_columns(&|c| (!stale.contains(&c)).then_some(c));
                sheet.remap_note_columns(&|c| (!stale.contains(&c)).then_some(c));
                sheet.remap_format_columns(&|c| (!stale.contains(&c)).then_some(c));
            }
            i += 1;
            sheet.columns.len() == had || !sheet.columns.is_empty() || i - 1 == input
        });
        report.sheet = b.sheets.iter().position(|s| s.column(in_input).is_some()).unwrap_or(input);
        report.new_columns = result.clone();
        self.find_report_sheets(report);
        Some(result)
    }
}

pub(super) fn run_fir(spec: &FirSpec, inputs: &[Input], beside: &mut Vec<NewColumn>) -> Result<(), AnalysisError> {
    for inp in inputs {
        let y = inp.signal()?;
        let fs = 1.0 / auto_interval(inp.xs());
        let filter = spec.design(Some(fs)).map_err(|e| match e {
            calc::FilterError::BadFrequency(text) if spec.unit == FreqUnit::Hz && spec.sample_frequency.is_none() => {
                AnalysisError::BadOption(format!("FIR filter: {text}; {}", taken_frequency(inp.xs())))
            }
            e => error(e, "FIR filter"),
        })?;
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

    /// A linked run of `spec` whose filtered column is plotted.
    fn plotted(spec: IirSpec) -> (Project, crate::WindowId, ColumnId, ColumnId) {
        let (mut p, book, y) = wave();
        let tool = Tool::IirFilter(spec);
        let r = p.analyze_linked(&req(y, tool), &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        let out = r.new_columns[0];
        p.plot_columns(crate::template::Template::Line, &[out]).unwrap();
        (p, book, y, out)
    }

    fn sheet_names(p: &Project, book: crate::WindowId) -> Vec<String> {
        p.workbook(book).unwrap().sheets.iter().skip(1).map(|s| s.name.clone()).collect()
    }

    fn change_input(p: &mut Project, y: ColumnId) {
        let before = p.clone();
        p.column_mut(y).unwrap().data = ColumnData::numeric((0..60).map(|i| (0.3 * i as f64).cos()).collect());
        assert!(p.update_analysis_links(&before).is_empty());
    }

    #[test]
    fn a_deleted_filter_sheet_leaves_the_filtered_column_where_it_is() {
        let outputs = calc::IirOutputs { sos: true, zpk: true, ..Default::default() };
        let (mut p, book, y, out) = plotted(IirSpec { outputs, ..all_forms() });
        let old = p.numeric(out).unwrap().to_vec();
        p.workbook_mut(book).unwrap().sheets.remove(1);
        change_input(&mut p, y);
        assert_ne!(p.numeric(out).expect("the same column"), old.as_slice());
        assert_eq!(p.analysis_links[0].outputs[0], out);
        // The sheet is made again, the other one stays.
        assert_eq!(sheet_names(&p, book), ["ZPK1", "SOS Matrix1"]);
        assert_eq!(p.analysis_links[0].outputs.len(), 1 + 5 + 7);
        // So is a single column of a sheet, in the sheet that lost it.
        let gain = p.workbook(book).unwrap().sheets[2].columns[6].id;
        p.workbook_mut(book).unwrap().sheets[2].columns.remove(6);
        p.recalculate_analysis(0).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[2];
        assert_eq!((ws.columns.len(), ws.columns[6].long_name.as_str()), (7, "Gain"));
        assert!(ws.columns[6].id != gain && p.numeric(out).is_some());
        assert_eq!(sheet_names(&p, book), ["ZPK1", "SOS Matrix1"]);
    }

    #[test]
    fn a_new_order_with_state_space_keeps_the_columns_and_the_applied_filter() {
        let (mut p, book, y, out) = plotted(all_forms());
        let ids = |p: &Project, i: usize| {
            p.workbook(book).unwrap().sheets[i].columns.iter().map(|c| c.id).collect::<Vec<_>>()
        };
        let (sos, state) = (ids(&p, 1), ids(&p, 3));
        let apply = Tool::IirApply(IirApplySpec { data: sos.clone(), ..Default::default() });
        let a = p.analyze_linked(&req(y, apply), &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        for order in [6, 2, 4] {
            let before = p.clone();
            let tool = crate::analysis_link::LinkTool::IirFilter(IirSpec { order: Some(order), ..all_forms() });
            p.set_operation_tool(0, tool).unwrap();
            assert!(p.update_analysis_links(&before).is_empty());
            assert_eq!(p.analysis_links[0].outputs[0], out);
            assert_eq!(sheet_names(&p, book), ["SOS Matrix1", "ZPK1", "State Space1", "Coefficients1"]);
            assert_eq!(ids(&p, 1), sos);
            let now = ids(&p, 3);
            assert_eq!(now.len(), order + 1);
            // A1 | C and B | D stay the columns they were.
            assert_eq!((now[0], now[order]), (state[0], state[4]));
            let names: Vec<String> =
                p.workbook(book).unwrap().sheets[3].columns.iter().map(|c| c.long_name.clone()).collect();
            let want: Vec<String> = (1..=order).map(|k| format!("A{k} | C")).chain(["B | D".to_string()]).collect();
            assert_eq!(names, want);
            near(p.numeric(a.new_columns[0]).unwrap(), p.numeric(out).unwrap(), 1e-13);
        }
    }

    #[test]
    fn an_unticked_form_takes_its_sheet_and_nothing_else() {
        let (mut p, book, _, out) = plotted(all_forms());
        let none = IirSpec { outputs: Default::default(), ..all_forms() };
        p.set_operation_tool(0, crate::analysis_link::LinkTool::IirFilter(none)).unwrap();
        assert!(sheet_names(&p, book).is_empty());
        assert_eq!(p.analysis_links[0].outputs, [out]);
        p.set_operation_tool(0, crate::analysis_link::LinkTool::IirFilter(all_forms())).unwrap();
        assert_eq!(p.analysis_links[0].outputs[0], out);
        assert_eq!(sheet_names(&p, book).len(), 4);
    }

    #[test]
    fn a_window_without_recalculate_replaces_its_earlier_run() {
        for output in [OutputTarget::NextToInput, OutputTarget::NewSheet] {
            let (mut p, book, y) = wave();
            let mut previous: Option<Vec<ColumnId>> = None;
            let form = |sos, zpk| calc::IirOutputs { sos, zpk, ..Default::default() };
            let mut shape = Vec::new();
            for outputs in [form(true, false), form(true, true), form(false, true), form(true, false)] {
                let tool = Tool::IirFilter(IirSpec { outputs, ..all_forms() });
                let (_, ids) =
                    p.analyze_linked_into(previous.as_deref(), &req(y, tool), &output, RecalcMode::None).unwrap();
                previous = Some(ids);
                let b = p.workbook(book).unwrap();
                shape.push((b.sheets[0].columns.len(), b.sheets.len()));
            }
            let (cols, extra) = if output == OutputTarget::NextToInput { (3, 0) } else { (2, 1) };
            assert_eq!(shape, [2, 3, 2, 2].map(|n| (cols, n + extra)), "{output:?}");
            // Another number of inputs: the sheets of the earlier run do not stay behind.
            let other = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0; 60])).unwrap();
            let tool = Tool::IirFilter(IirSpec { outputs: form(true, false), ..all_forms() });
            let two = Request { columns: vec![y, other], rows: RowRange::All, tool };
            p.analyze_linked_into(previous.as_deref(), &two, &output, RecalcMode::None).unwrap();
            let names = sheet_names(&p, book);
            assert_eq!(names.iter().filter(|n| n.starts_with("SOS")).count(), 1, "{names:?}");
        }
    }

    #[test]
    fn another_x_start_does_not_give_a_second_filter_sheet() {
        let (mut p, book, y) = wave();
        let v = p.numeric(y).unwrap().to_vec();
        let mut columns = Vec::new();
        for k in 0..30 {
            let x: Vec<f64> = (k..k + 60).map(|i| 0.02 * i as f64).collect();
            p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
            columns.push(p.add_column(book, 0, Designation::Y, ColumnData::numeric(v.clone())).unwrap());
        }
        let tool = Tool::IirFilter(IirSpec {
            outputs: calc::IirOutputs { sos: true, ..Default::default() },
            cutoff: Some(5.0),
            unit: calc::FreqUnit::Hz,
            ..all_forms()
        });
        let r = p.analyze(&Request { columns, rows: RowRange::All, tool }).unwrap();
        assert_eq!(r.more_sheets.len(), 1);
    }

    #[test]
    fn ends_larger_than_the_signal_are_said() {
        let (mut p, _, y) = wave();
        let run = |order, forward_backward| {
            Tool::IirFilter(IirSpec { order: Some(order), cutoff: Some(0.12), forward_backward, ..Default::default() })
        };
        let r = p.analyze(&req(y, run(40, true))).unwrap();
        assert!(r.notes[0].contains("start of the single sections"), "{:?}", r.notes);
        for tool in [run(4, true), run(40, false)] {
            assert!(p.analyze(&req(y, tool)).unwrap().notes.is_empty());
        }
    }

    #[test]
    fn a_frequency_over_the_automatic_nyquist_says_where_it_is_from() {
        let (mut p, y) = gappy(vec![1.0; 2]);
        let tool = Tool::IirFilter(IirSpec { cutoff: Some(10.0), ..IirSpec::default() });
        let e = p.analyze(&req(y, tool)).unwrap_err().to_string();
        assert!(e.contains("the sample frequency 1 Hz is 1 / the X step"), "{e}");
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

    fn column_names(p: &Project, book: crate::WindowId, i: usize) -> Vec<(ColumnId, String)> {
        p.workbook(book).unwrap().sheets[i].columns.iter().map(|c| (c.id, c.long_name.clone())).collect()
    }

    #[test]
    fn a_renamed_column_of_a_filter_sheet_stays_the_column_it_was() {
        let (mut p, book, y, out) = plotted(all_forms());
        let sos = column_names(&p, book, 1);
        let zpk = column_names(&p, book, 2);
        let pole = zpk[3].0;
        p.plot_columns(crate::template::Template::Line, &[pole]).unwrap();
        p.column_mut(pole).unwrap().long_name = "Butterworth poles".into();
        p.column_mut(sos[0].0).unwrap().long_name = "first b".into();
        let data = sos.iter().map(|(id, _)| *id).collect();
        let apply = Tool::IirApply(IirApplySpec { data, ..Default::default() });
        let a = p.analyze_linked(&req(y, apply), &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        change_input(&mut p, y);
        assert_eq!((column_names(&p, book, 1), column_names(&p, book, 2)), (sos.clone(), zpk.clone()));
        near(p.numeric(a.new_columns[0]).unwrap(), p.numeric(out).unwrap(), 1e-13);

        // Every column of the sheet renamed, and a new order that widens the state space.
        for (id, _) in &sos {
            p.column_mut(*id).unwrap().long_name = "mine".into();
        }
        let state = column_names(&p, book, 3);
        p.column_mut(state[1].0).unwrap().long_name = "second".into();
        p.column_mut(state[4].0).unwrap().long_name = "input".into();
        let before = p.clone();
        let tool = crate::analysis_link::LinkTool::IirFilter(IirSpec { order: Some(6), ..all_forms() });
        p.set_operation_tool(0, tool).unwrap();
        assert!(p.update_analysis_links(&before).is_empty());
        assert_eq!(column_names(&p, book, 1), sos);
        let now = column_names(&p, book, 3);
        assert_eq!((now[1].0, now[6].0), (state[1].0, state[4].0));
        near(p.numeric(a.new_columns[0]).unwrap(), p.numeric(out).unwrap(), 1e-13);
    }

    #[test]
    fn a_deleted_sheet_does_not_hand_its_filter_to_the_next_one() {
        for order in [4, 6] {
            let (mut p, book, y) = wave();
            let x = (0..60).map(|i| 0.5 * i as f64).collect();
            p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
            let v = p.numeric(y).unwrap().to_vec();
            let fast = p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
            let outputs = calc::IirOutputs { sos: true, state_space: true, ..Default::default() };
            let spec = IirSpec { outputs, ..all_forms() };
            let run = Request { columns: vec![y, fast], rows: RowRange::All, tool: Tool::IirFilter(spec) };
            let r = p.analyze_linked(&run, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
            // SOS and state space of the first filter, then of the second.
            let second = column_names(&p, book, 3);
            assert_eq!(second[0].1, "b0");
            let data = second.iter().map(|(id, _)| *id).collect();
            let apply = Tool::IirApply(IirApplySpec { data, ..Default::default() });
            let a = p.analyze_linked(&req(fast, apply), &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
            p.workbook_mut(book).unwrap().sheets.remove(1);
            let old = p.numeric(a.new_columns[0]).unwrap().to_vec();
            let before = p.clone();
            let tool = crate::analysis_link::LinkTool::IirFilter(IirSpec { order: Some(order), ..spec });
            p.set_operation_tool(0, tool).unwrap();
            let problems = p.update_analysis_links(&before);
            let applied = p.numeric(a.new_columns[0]).unwrap();
            if order == 4 {
                // The same columns as before: each sheet keeps its filter.
                assert!(problems.is_empty(), "{problems:?}");
                assert_eq!(column_names(&p, book, 2), second);
                near(applied, p.numeric(r.new_columns[1]).unwrap(), 1e-13);
            } else {
                // A wider state space: the sheets are matched by the inputs they name, and the deleted one is made.
                assert!(problems.is_empty(), "{problems:?}");
                assert_eq!(column_names(&p, book, 2), second);
                near(applied, p.numeric(r.new_columns[1]).unwrap(), 1e-13);
                assert_ne!(applied, old);
                assert_eq!(p.workbook(book).unwrap().sheets.len(), 5);
            }
        }
    }

    /// A linked run over one input per X step, and Apply IIR Filter on the input `read` with the SOS sheet of its
    /// filter. Returns the book, the X columns, the applied column and that sheet's columns.
    fn several(steps: &[f64], read: usize) -> (Project, crate::WindowId, Vec<ColumnId>, ColumnId, Vec<ColumnId>) {
        let mut p = Project::new();
        let book = p.add_workbook("Book1");
        let (mut xs, mut ys) = (Vec::new(), Vec::new());
        for &step in steps {
            let x = (0..60).map(|i| step * i as f64).collect();
            xs.push(p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap());
            let y = (0..60).map(|i| 2.0 + (0.4 * i as f64).sin() + (2.5 * i as f64).cos()).collect();
            ys.push(p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap());
        }
        let outputs = calc::IirOutputs { sos: true, ..Default::default() };
        let spec = IirSpec { cutoff: Some(5.0), outputs, ..all_forms() };
        let run = Request { columns: ys.clone(), rows: RowRange::All, tool: Tool::IirFilter(spec) };
        let r = p.analyze_linked(&run, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        let mut distinct: Vec<f64> = Vec::new();
        for &step in &steps[..=read] {
            if !distinct.contains(&step) {
                distinct.push(step);
            }
        }
        let at = 1 + distinct.iter().position(|s| *s == steps[read]).unwrap();
        let data: Vec<ColumnId> = column_names(&p, book, at).iter().map(|c| c.0).collect();
        let apply = Tool::IirApply(IirApplySpec { data: data.clone(), ..Default::default() });
        let a = p.analyze_linked(&req(ys[read], apply), &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        near(p.numeric(a.new_columns[0]).unwrap(), p.numeric(r.new_columns[read]).unwrap(), 1e-13);
        (p, book, xs, a.new_columns[0], data)
    }

    #[test]
    fn one_input_in_a_new_sheet_keeps_its_filter_sheet() {
        let (mut p, book, y) = wave();
        let x = p.add_column(book, 0, Designation::X, ColumnData::numeric((0..60).map(|i| 0.02 * i as f64).collect()));
        let x = x.unwrap();
        let v = p.numeric(y).unwrap().to_vec();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
        let outputs = calc::IirOutputs { sos: true, ..Default::default() };
        let spec = IirSpec { cutoff: Some(5.0), outputs, ..all_forms() };
        let run = req(y, Tool::IirFilter(spec));
        let r = p.analyze_linked(&run, &OutputTarget::NewSheet, RecalcMode::Auto).unwrap();
        let filtered = *r.new_columns.iter().find(|c| p.column(**c).unwrap().designation == Designation::Y).unwrap();
        let data: Vec<ColumnId> = column_names(&p, book, 2).iter().map(|c| c.0).collect();
        let apply = Tool::IirApply(IirApplySpec { data: data.clone(), ..Default::default() });
        let a = p.analyze_linked(&req(y, apply), &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        let before = p.clone();
        set_step(&mut p, x, 0.01);
        assert!(p.update_analysis_links(&before).is_empty());
        assert!(data.iter().all(|id| p.column(*id).is_some()), "{:?}", sheet_names(&p, book));
        near(p.numeric(a.new_columns[0]).unwrap(), p.numeric(filtered).unwrap(), 1e-13);
    }

    #[test]
    fn a_changed_comment_of_a_filtered_column_does_not_remake_its_sheet() {
        let (mut p, _, xs, applied, data) = several(&[0.02, 0.005], 1);
        let filtered = p.analysis_links[0].outputs[1];
        p.column_mut(filtered).unwrap().comments = "mine".into();
        let before = p.clone();
        set_step(&mut p, xs[1], 0.004);
        assert!(p.update_analysis_links(&before).is_empty());
        assert!(data.iter().all(|id| p.column(*id).is_some()));
        near(p.numeric(applied).unwrap(), p.numeric(filtered).unwrap(), 1e-13);
    }

    #[test]
    fn filter_sheets_follow_inputs_that_exchange_their_short_names() {
        let (mut p, book, xs, applied, data) = several(&[0.02, 0.005], 1);
        let filtered = p.analysis_links[0].outputs[1];
        let inputs: Vec<ColumnId> = p.workbook(book).unwrap().sheets[0]
            .columns
            .iter()
            .filter(|c| c.designation == Designation::Y && !c.long_name.ends_with(" IIR filtered"))
            .map(|c| c.id)
            .collect();
        let names: Vec<String> = inputs.iter().map(|c| p.column(*c).unwrap().short_name.clone()).collect();
        let before = p.clone();
        for (id, name) in inputs.iter().zip(names.iter().rev()) {
            p.column_mut(*id).unwrap().short_name = name.clone();
        }
        set_step(&mut p, xs[1], 0.004);
        assert!(p.update_analysis_links(&before).is_empty());
        assert!(data.iter().all(|id| p.column(*id).is_some()));
        near(p.numeric(applied).unwrap(), p.numeric(filtered).unwrap(), 1e-13);
    }

    fn set_step(p: &mut Project, x: ColumnId, step: f64) {
        p.column_mut(x).unwrap().data = ColumnData::numeric((0..60).map(|i| step * i as f64).collect());
    }

    /// The applied column kept its values and says that its filter is gone.
    fn filter_is_gone(p: &mut Project, applied: ColumnId, was: &[f64], data: &[ColumnId]) {
        near(p.numeric(applied).unwrap(), was, 0.0);
        assert!(data.iter().all(|id| p.column(*id).is_none()));
        let link = p.analysis_link_of(applied).unwrap();
        let e = p.recalculate_analysis(link).unwrap_err().to_string();
        assert!(e.contains("no column"), "{e}");
    }

    fn comments(p: &Project, book: crate::WindowId) -> Vec<String> {
        p.workbook(book).unwrap().sheets.iter().skip(1).map(|s| s.columns[0].comments.clone()).collect()
    }

    #[test]
    fn a_sheet_shared_by_two_inputs_is_not_given_to_one_of_them() {
        let (mut p, book, xs, applied, data) = several(&[0.02, 0.02], 1);
        assert_eq!(comments(&p, book), ["Butterworth low pass IIR filter (order 4, Fc 5 Hz) of B, D"]);
        let was = p.numeric(applied).unwrap().to_vec();
        let before = p.clone();
        set_step(&mut p, xs[0], 0.005);
        assert!(p.update_analysis_links(&before).is_empty());
        filter_is_gone(&mut p, applied, &was, &data);
        assert!(comments(&p, book)[1].ends_with(") of D"), "{:?}", comments(&p, book));
    }

    #[test]
    fn filter_sheets_do_not_swap_when_an_input_takes_the_other_step() {
        let (mut p, book, xs, applied, data) = several(&[0.02, 0.02, 0.01], 2);
        let was = p.numeric(applied).unwrap().to_vec();
        let before = p.clone();
        set_step(&mut p, xs[0], 0.01);
        assert!(p.update_analysis_links(&before).is_empty());
        filter_is_gone(&mut p, applied, &was, &data);
        assert_eq!(p.workbook(book).unwrap().sheets.len(), 3);
    }

    #[test]
    fn a_renamed_filter_sheet_keeps_the_next_one_with_its_input() {
        let (mut p, book, _, applied, data) = several(&[0.02, 0.01], 1);
        let was = p.numeric(applied).unwrap().to_vec();
        let first: Vec<ColumnId> = column_names(&p, book, 1).iter().map(|c| c.0).collect();
        for id in &first {
            p.column_mut(*id).unwrap().long_name = "mine".into();
        }
        let outputs = calc::IirOutputs { sos: true, zpk: true, ..Default::default() };
        let spec = IirSpec { cutoff: Some(5.0), outputs, ..all_forms() };
        let before = p.clone();
        p.set_operation_tool(0, crate::analysis_link::LinkTool::IirFilter(spec)).unwrap();
        assert!(p.update_analysis_links(&before).is_empty());
        near(p.numeric(applied).unwrap(), &was, 1e-13);
        assert!(data.iter().all(|id| p.column(*id).is_some()));
    }

    #[test]
    fn a_window_without_recalculate_drops_its_sheets_after_the_filtered_column_was_deleted() {
        for output in [OutputTarget::NextToInput, OutputTarget::NewSheet] {
            let (mut p, book, y) = wave();
            let outputs = calc::IirOutputs { sos: true, zpk: true, ..Default::default() };
            let run = req(y, Tool::IirFilter(IirSpec { outputs, ..all_forms() }));
            let (_, ids) = p.analyze_linked_into(None, &run, &output, RecalcMode::None).unwrap();
            for s in &mut p.workbook_mut(book).unwrap().sheets {
                s.columns.retain(|c| c.long_name != "Signal IIR filtered");
            }
            p.analyze_linked_into(Some(&ids), &run, &output, RecalcMode::None).unwrap();
            let names = sheet_names(&p, book);
            assert_eq!(names.iter().filter(|n| n.starts_with("SOS")).count(), 1, "{names:?}");
            assert_eq!(names.iter().filter(|n| n.starts_with("ZPK")).count(), 1, "{names:?}");
            let left: Vec<String> = ids.iter().filter_map(|c| p.column(*c)).map(|c| c.long_name.clone()).collect();
            assert!(left.len() <= 1, "nothing of the old sheets stays: {left:?} {names:?}");
        }
    }

    #[test]
    fn a_refusal_names_the_row_of_the_worksheet() {
        let mut v = vec![1.0; 60];
        v[24] = f64::NAN;
        let (mut p, y) = gappy(v);
        for tool in both() {
            let run = Request { columns: vec![y], rows: RowRange::Rows(11, 50), tool };
            let e = p.analyze(&run).unwrap_err().to_string();
            assert!(e.contains("the first in row 25"), "{e}");
        }
    }

    #[test]
    fn one_row_says_that_it_gives_no_x_step() {
        let (mut p, y) = gappy(vec![1.0]);
        for tool in [
            Tool::IirFilter(IirSpec { order: Some(4), cutoff: Some(10.0), ..IirSpec::default() }),
            Tool::FirFilter(FirSpec { order: Some(4), cutoff: Some(10.0), ..FirSpec::default() }),
        ] {
            let e = p.analyze(&req(y, tool)).unwrap_err().to_string();
            assert!(e.contains("no X step") && e.contains("give the sample frequency"), "{e}");
        }
    }
}
