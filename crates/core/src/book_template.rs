//! User workbook templates (File > Save Template As... on a workbook, File > New > From Template):
//! the structure and look of a workbook without its data (T160).
//!
//! A [`BookTemplate`] is a workbook whose columns hold no values. It keeps the sheets (names, long
//! names, comments, tab label, view switches, frozen panes, category fonts), and per column the
//! short and long names, units, comments, user parameter rows, designation, number format, width,
//! hidden and categorical flags, sampling interval and Set Column Values formula with its recalc
//! mode and rows; per sheet the row filter, conditional formats and cell formats stay. The values,
//! masks, cell notes, Set As Begin/End ranges, analysis marks and the import source go.
//! [`Project::new_workbook_from_template`] adds a copy with fresh ids and a free `Book<n>` name. The
//! rules are in `docs/spec/workbook-model.md` (13o).
//!
//! An analysis template (File > Save Workbook As Analysis Template..., T163) is the same, plus the
//! book's recalculating analysis runs ([`AnalysisLink`]s with Auto or Manual recalculation) whose
//! input and result columns are all in the book: a new book from it runs them again when data
//! arrives in their input columns.

use crate::analysis::OutputTarget;
use crate::analysis_link::AnalysisLink;
use crate::column::{AnalysisMark, Column, ColumnData, Designation, FormulaState};
use crate::ids::{ColumnId, WindowId};
use crate::project::Project;
use crate::worksheet::{Workbook, Worksheet};
use serde::{Deserialize, Serialize};

/// A named workbook structure without data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BookTemplate {
    /// The name the template is listed under.
    pub name: String,
    /// The workbook with its values removed (see the module docs). Its id and short name mean nothing.
    pub book: Workbook,
    /// The recalculating analysis runs of an analysis template (empty for a plain workbook
    /// template); their column ids are those of `book`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<AnalysisLink>,
}

impl BookTemplate {
    /// Takes the structure of `book`: everything but the data (see the module docs). The book's
    /// long name stays (a new book from the template shows it as its title).
    pub fn from_workbook(name: &str, book: &Workbook) -> BookTemplate {
        let mut b = book.clone();
        b.id = WindowId(0);
        b.name = name.to_string();
        b.source = None;
        for sheet in &mut b.sheets {
            sheet.notes.clear();
            // A graph sheet's graph is not in a template (T190).
            sheet.graph_sheet = None;
            sheet.cell_graphs.clear();
            sheet.cell_links.clear();
            sheet.comparison_source = None;
            for c in &mut sheet.columns {
                c.data = match &c.data {
                    ColumnData::Numeric(_) => ColumnData::numeric(Vec::new()),
                    ColumnData::Text(_) => ColumnData::text(Vec::new()),
                    ColumnData::Mixed { .. } => ColumnData::mixed_numbers(Vec::new()),
                };
                c.mask.clear();
                c.mask_disabled = false;
                c.analysis = None;
                c.fit_result = false;
                c.data_range = None;
                if c.formula_state == FormulaState::Pending {
                    c.formula_state = FormulaState::Current;
                }
            }
        }
        BookTemplate { name: name.to_string(), book: b, links: Vec::new() }
    }

    /// True for an analysis template: it carries analysis runs.
    pub fn is_analysis(&self) -> bool {
        !self.links.is_empty()
    }

    /// File > Save Workbook As Analysis Template...: the structure of workbook `book` (as
    /// [`BookTemplate::from_workbook`]) with the project's recalculating analysis runs that read and
    /// write only columns of that book. Their result columns keep their Auto or Manual mark (now
    /// current, as they are empty). `None` when there is no such workbook.
    pub fn analysis_from_workbook(name: &str, project: &Project, book: WindowId) -> Option<BookTemplate> {
        let source = project.workbook(book)?;
        let mut t = BookTemplate::from_workbook(name, source);
        let ids: std::collections::HashSet<ColumnId> =
            source.sheets.iter().flat_map(|s| s.columns.iter().map(|c| c.id)).collect();
        let inside = |c: &ColumnId| ids.contains(c);
        t.links = project
            .analysis_links
            .iter()
            .filter(|l| {
                !l.columns.is_empty()
                    && l.sources().iter().all(inside)
                    && l.outputs.iter().all(inside)
                    && match &l.output {
                        OutputTarget::Existing(cols) => cols.iter().all(inside),
                        OutputTarget::NextToInput | OutputTarget::NewSheet => true,
                    }
            })
            .cloned()
            .collect();
        for link in &t.links {
            let mark = AnalysisMark { mode: link.mode, state: FormulaState::Current };
            for c in t.book.sheets.iter_mut().flat_map(|s| s.columns.iter_mut()) {
                if link.outputs.contains(&c.id) {
                    c.analysis = Some(mark);
                }
            }
        }
        Some(t)
    }
}

/// What [`Project::new_workbook_from_template_with_data`] made (File > Batch Processing..., T165).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchBook {
    pub book: WindowId,
    /// Columns of the file copied into the book.
    pub filled: usize,
    /// Columns of the file beyond the book's data columns, left out.
    pub ignored: usize,
    /// Analysis runs that could not run on the new data.
    pub problems: Vec<String>,
}

/// The summary a batch run collects (T233): one sheet of every book made, stacked in a new book.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchSummaryRequest {
    /// The template sheet whose rows are collected (letter case ignored).
    pub sheet: String,
    /// The name of the summary's first column, which holds each row's dataset name.
    pub identifier: String,
    /// Delete the books made, with their analysis runs, once the summary holds their rows.
    pub delete_books: bool,
}

/// What [`Project::batch_process`] did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchRun {
    /// One per data set, in order (the books are gone when they were deleted).
    pub books: Vec<BatchBook>,
    /// The summary book, when a summary was asked for and some book had its sheet.
    pub summary: Option<WindowId>,
    /// Whether the books made were deleted.
    pub deleted: bool,
}

impl Project {
    /// File > Batch Processing... and `argos batch` (T165, T233, T235): one workbook per
    /// `(name, data)` from `template` ([`Project::new_workbook_from_template_with_data`]), then with
    /// `summary` the summary book ([`Project::batch_summary`], the names as identifiers) and, when
    /// asked and the summary was made, the books deleted with their analysis runs.
    pub fn batch_process(
        &mut self,
        template: &BookTemplate,
        data: &[(String, Workbook)],
        summary: Option<&BatchSummaryRequest>,
    ) -> BatchRun {
        let books = self.new_workbooks_with_data(template, data.iter().map(|(name, book)| (name.as_str(), book)));
        let mut run = BatchRun { books, summary: None, deleted: false };
        let Some(s) = summary else { return run };
        let named: Vec<(WindowId, String)> =
            run.books.iter().zip(data).map(|(b, (name, _))| (b.book, name.clone())).collect();
        run.summary = self.batch_summary(&named, &s.sheet, &s.identifier);
        if run.summary.is_some() && s.delete_books {
            for b in &run.books {
                let columns: std::collections::HashSet<ColumnId> = self
                    .workbook(b.book)
                    .map(|w| w.sheets.iter().flat_map(|s| s.columns.iter().map(|c| c.id)).collect())
                    .unwrap_or_default();
                self.analysis_links.retain(|l| !l.sources().iter().chain(&l.outputs).any(|c| columns.contains(c)));
                self.remove_window(b.book);
            }
            run.deleted = true;
        }
        run
    }

    /// File > Batch Processing... (T165): a new workbook from `template` (as
    /// [`Project::new_workbook_from_template`]) titled `title`, holding the first sheet of `data` (a
    /// data file as read by an importer). The file's columns fill, in order, the data columns of the
    /// book's first sheet: its columns that are neither the result of an analysis run nor computed
    /// by a formula. Each takes the file's values and the long name, units and comments the file
    /// gives (the template's designation and format stay); file columns beyond them are left out.
    /// Then everything that is calculated follows the new data, in the order in which it is read: the Auto
    /// formula columns, the cell formulas and the book's analysis runs (Auto and Manual).
    pub fn new_workbook_from_template_with_data(
        &mut self,
        template: &BookTemplate,
        data: &Workbook,
        title: &str,
    ) -> BatchBook {
        self.new_workbooks_with_data(template, std::iter::once((title, data))).remove(0)
    }

    /// [`Project::new_workbook_from_template_with_data`] for several `(title, data)`, calculated together.
    fn new_workbooks_with_data<'a>(
        &mut self,
        template: &BookTemplate,
        data: impl Iterator<Item = (&'a str, &'a Workbook)>,
    ) -> Vec<BatchBook> {
        let empty: Vec<_> = data.map(|d| (self.new_workbook_from_template(template), d)).collect();
        // The books are there before their data, so that what is calculated finds the data changed.
        let before = self.clone();
        let mut made: Vec<BatchBook> =
            empty.into_iter().map(|(book, (title, data))| self.fill_book(book, data, title)).collect();
        self.calculate_new_books(&before, &mut made, template.links.len());
        made
    }

    /// Puts the first sheet of `data` into the data columns of `book`.
    fn fill_book(&mut self, book: WindowId, data: &Workbook, title: &str) -> BatchBook {
        let outputs: std::collections::HashSet<ColumnId> =
            self.analysis_links.iter().flat_map(|l| l.outputs.iter().copied()).collect();
        let mut report = BatchBook { book, filled: 0, ignored: 0, problems: Vec::new() };
        let source: &[crate::column::Column] = data.sheets.first().map(|s| s.columns.as_slice()).unwrap_or(&[]);
        if let Some(b) = self.workbook_mut(book) {
            b.long_name = title.to_string();
            let targets = b.sheets.first_mut().map(|s| {
                s.columns.iter_mut().filter(|c| !outputs.contains(&c.id) && c.formula.is_none()).collect::<Vec<_>>()
            });
            let targets = targets.unwrap_or_default();
            report.ignored = source.len().saturating_sub(targets.len());
            for (col, src) in targets.into_iter().zip(source) {
                col.data = src.data.clone();
                for (mine, theirs) in [
                    (&mut col.long_name, &src.long_name),
                    (&mut col.units, &src.units),
                    (&mut col.comments, &src.comments),
                ] {
                    if !theirs.is_empty() {
                        mine.clone_from(theirs);
                    }
                }
                report.filled += 1;
            }
            // A value of the file under a cell formula of the template does not end the formula.
            b.sheets.iter_mut().for_each(Worksheet::note_shown_values);
        }
        report
    }

    /// Brings everything calculated up to date after `made` were filled; `before` has them empty, and each has up to
    /// `links` runs (T583). A run that fails is a problem of its book.
    fn calculate_new_books(&mut self, before: &Project, made: &mut [BatchBook], links: usize) {
        let books: Vec<WindowId> = made.iter().map(|b| b.book).collect();
        for &b in &books {
            self.mark_analyses_pending(b);
        }
        // Also the columns that read none of the new data, such as `i*0.5` or a column of another workbook.
        self.recalculate_books(&books);
        self.follow_edit(before);
        // What still waits are Manual runs, and those without new data or that failed. Their results can be read by
        // formulas and by further Manual runs of the same book, so a round for each run of a book is enough. Where
        // the same runs wait again, they failed or read a value that is another one each time, such as `rnd()`.
        let mut last = Vec::new();
        for _ in 0..links {
            let waiting: Vec<usize> = books.iter().flat_map(|b| self.waiting_links(*b)).collect();
            if waiting == last {
                break;
            }
            let before = self.clone();
            for &b in &books {
                self.recalculate_pending_analyses(b);
            }
            self.follow_edit(&before);
            last = waiting;
        }
        // The last word: what can run is current, and the rest says why not.
        for b in made {
            b.problems = self.recalculate_pending_analyses(b.book);
        }
    }

    /// File > Batch Processing...'s summary (T233): a new workbook (long name "Batch Summary", one
    /// sheet "Summary") that holds, for each `(book, identifier)` in turn, every row of that book's
    /// sheet named `sheet` (letter case ignored), each row led by the identifier in a first text
    /// column named `identifier` (designation X). The other columns follow that sheet in the first
    /// book that has it: long name (the short name when it has none), units, comments and
    /// designation; the books' columns are matched by position and cells keep numbers and text. A
    /// sheet's rows are as many as its longest column. The sheets are read as they are: a batch has
    /// calculated them before. `None` (and nothing added) when no book has the sheet.
    pub fn batch_summary(&mut self, books: &[(WindowId, String)], sheet: &str, identifier: &str) -> Option<WindowId> {
        let sheets: Vec<(&str, &Worksheet)> = books
            .iter()
            .filter_map(|(b, id)| {
                let ws = self.workbook(*b)?.sheets.iter().find(|s| s.name.eq_ignore_ascii_case(sheet))?;
                Some((id.as_str(), ws))
            })
            .collect();
        let first = sheets.first()?.1;
        let mut out = Worksheet::new("Summary");
        let mut ids = Vec::new();
        let width = first.columns.len();
        let mut numbers = vec![Vec::new(); width];
        let mut texts = vec![std::collections::BTreeMap::new(); width];
        for (id, ws) in &sheets {
            let rows = ws.columns.iter().map(Column::len).max().unwrap_or(0);
            for r in 0..rows {
                let at = ids.len();
                ids.push(id.to_string());
                for k in 0..width {
                    let c = ws.columns.get(k);
                    let x = c.and_then(|c| c.numeric()).and_then(|v| v.get(r).copied()).unwrap_or(f64::NAN);
                    numbers[k].push(x);
                    if let Some(t) = c.and_then(|c| c.data.text_cell(r)) {
                        texts[k].insert(at, t.to_string());
                    }
                }
            }
        }
        let mut lead = Column::new(ColumnId(0), "A", Designation::X, ColumnData::text(ids));
        lead.long_name = identifier.to_string();
        out.columns.push(lead);
        for (k, (nums, txt)) in numbers.into_iter().zip(texts).enumerate() {
            let model = &first.columns[k];
            let data = if txt.is_empty() { ColumnData::numeric(nums) } else { ColumnData::mixed(nums, txt) };
            let mut c = Column::new(ColumnId(k as u64 + 1), out.next_short_name(), model.designation, data);
            c.long_name = model.display_name().to_string();
            c.units.clone_from(&model.units);
            c.comments.clone_from(&model.comments);
            out.columns.push(c);
        }
        let mut book = Workbook::new(WindowId(0), "");
        book.long_name = "Batch Summary".into();
        book.sheets = vec![out];
        Some(self.adopt_workbook(book))
    }

    /// File > New > From Template with a workbook template: adds an empty workbook built like the
    /// template, with fresh window and column ids and a free `Book<n>` name. Returns its id.
    ///
    /// The analysis runs of an analysis template join the project with the new column ids, so data
    /// put into their input columns runs them (Auto) or marks them pending (Manual). A run that
    /// names a column the template does not hold is left out.
    pub fn new_workbook_from_template(&mut self, template: &BookTemplate) -> WindowId {
        let mut book = template.book.clone();
        book.active_sheet = book.active_sheet.min(book.sheets.len().saturating_sub(1));
        let (id, map) = self.adopt_workbook_mapped(book);
        let remap = |cols: &[ColumnId]| cols.iter().map(|c| map.get(c).copied()).collect::<Option<Vec<_>>>();
        for link in &template.links {
            let (Some(columns), Some(outputs)) = (remap(&link.columns), remap(&link.outputs)) else { continue };
            let output = match &link.output {
                OutputTarget::Existing(cols) => match remap(cols) {
                    Some(cols) => OutputTarget::Existing(cols),
                    None => continue,
                },
                other => other.clone(),
            };
            let mut tool = link.tool.clone();
            let mut named = tool.columns_mut();
            if named.iter().any(|c| !map.contains_key(c)) {
                continue;
            }
            for c in &mut named {
                **c = map[*c];
            }
            self.analysis_links.push(AnalysisLink { columns, outputs, output, tool, ..link.clone() });
        }
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> (Project, WindowId) {
        let mut p = Project::new();
        let book = p.add_workbook("Run log");
        let x = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![4.0, 5.0, 6.0])).unwrap();
        p.add_column(book, 0, Designation::Label, ColumnData::text(vec!["a".into()])).unwrap();
        let c = p.column_mut(y).unwrap();
        c.long_name = "Signal".into();
        c.units = "mV".into();
        c.comments = "raw".into();
        c.width = Some(14);
        c.mask.insert(1);
        c.formula = Some("col(A)*2".into());
        c.params.insert("Gain".into(), "10".into());
        p.column_mut(x).unwrap().data_range = Some(crate::data_range::DataRange { begin: 1, end: None });
        let b = p.workbook_mut(book).unwrap();
        b.sheets[0].name = "Raw".into();
        b.sheets[0].frozen = crate::worksheet::Frozen { rows: 1, columns: 0 };
        b.sheets.push(Worksheet::new("Summary"));
        b.source = Some(crate::worksheet::ImportSource::new("x.csv", "ascii"));
        (p, book)
    }

    #[test]
    fn the_template_keeps_structure_and_drops_values() {
        let (p, book) = sample();
        let t = BookTemplate::from_workbook("Log", p.workbook(book).unwrap());
        assert_eq!(t.name, "Log");
        assert_eq!(t.book.long_name, "Run log");
        assert!(t.book.source.is_none());
        let names: Vec<_> = t.book.sheets.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Raw", "Summary"]);
        assert_eq!(t.book.sheets[0].frozen.rows, 1);
        let cols = &t.book.sheets[0].columns;
        assert_eq!(cols.len(), 3);
        assert!(cols.iter().all(|c| c.is_empty()), "no values");
        let y = &cols[1];
        assert_eq!((y.long_name.as_str(), y.units.as_str(), y.comments.as_str()), ("Signal", "mV", "raw"));
        assert_eq!(y.formula.as_deref(), Some("col(A)*2"));
        assert_eq!(y.width, Some(14));
        assert_eq!(y.params.get("Gain").map(String::as_str), Some("10"));
        assert!(y.mask.is_empty());
        assert!(cols[0].data_range.is_none());
        assert!(matches!(cols[2].data, ColumnData::Text(_)), "a text column stays text");
        assert_eq!(
            cols.iter().map(|c| c.designation).collect::<Vec<_>>(),
            [Designation::X, Designation::Y, Designation::Label]
        );
    }

    #[test]
    fn a_new_book_from_the_template_gets_fresh_ids_and_a_free_name() {
        let (mut p, book) = sample();
        let t = BookTemplate::from_workbook("Log", p.workbook(book).unwrap());
        let made = p.new_workbook_from_template(&t);
        let made_again = p.new_workbook_from_template(&t);
        assert_ne!(made, made_again);
        let (a, b) = (p.workbook(made).unwrap(), p.workbook(made_again).unwrap());
        assert_eq!((a.name.as_str(), b.name.as_str()), ("Book2", "Book3"));
        let mut ids: Vec<_> =
            p.workbooks().flat_map(|b| b.sheets.iter().flat_map(|s| s.columns.iter().map(|c| c.id))).collect();
        let n = ids.len();
        ids.sort_by_key(|c| c.0);
        ids.dedup();
        assert_eq!(ids.len(), n, "column ids stay unique");
        assert_eq!(a.sheets.len(), 2);
        assert!(a.sheets[0].columns.iter().all(|c| c.is_empty()));
        // The source book still has its values.
        assert_eq!(p.workbook(book).unwrap().sheets[0].columns[0].len(), 3);
    }

    #[test]
    fn the_template_survives_serde() {
        let (p, book) = sample();
        let t = BookTemplate::from_workbook("Log", p.workbook(book).unwrap());
        let json = serde_json::to_string(&t).unwrap();
        let back: BookTemplate = serde_json::from_str(&json).unwrap();
        assert_eq!(back.book.sheets.len(), 2);
        assert_eq!(back.book.sheets[0].columns[1].long_name, "Signal");
    }

    fn linked_book() -> (Project, WindowId, ColumnId) {
        use crate::analysis::{Request, RowRange, Tool};
        use crate::column::RecalcMode;
        use argos_calc::{Boundary, SmoothMethod, SmoothOptions};
        let mut p = Project::new();
        let book = p.add_workbook("Assay");
        let x = (0..10).map(f64::from).collect();
        let y = (0..10).map(|i| f64::from(i % 3)).collect();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
        let o = SmoothOptions {
            method: SmoothMethod::AdjacentAveraging { weighted: false },
            npts: 3,
            boundary: Boundary::None,
        };
        let request = Request { columns: vec![y], rows: RowRange::All, tool: Tool::Smooth(o) };
        p.analyze_linked(&request, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        (p, book, y)
    }

    #[test]
    fn an_analysis_template_keeps_the_books_linked_runs_and_a_new_book_runs_them_on_new_data() {
        let (mut p, book, _) = linked_book();
        assert_eq!(p.analysis_links.len(), 1);
        let t = BookTemplate::analysis_from_workbook("Assay", &p, book).unwrap();
        assert!(t.is_analysis());
        let cols = &t.book.sheets[0].columns;
        assert_eq!(cols.len(), 3, "X, Y and the smoothed result");
        assert!(cols.iter().all(|c| c.is_empty()));
        assert!(cols[2].analysis.is_some(), "the result column keeps its mark");
        assert!(BookTemplate::from_workbook("Plain", p.workbook(book).unwrap()).links.is_empty());

        let made = p.new_workbook_from_template(&t);
        assert_eq!(p.analysis_links.len(), 2);
        let (nx, ny, out) = {
            let c = &p.workbook(made).unwrap().sheets[0].columns;
            (c[0].id, c[1].id, c[2].id)
        };
        assert_eq!(p.analysis_links[1].columns, [ny]);
        assert_eq!(p.analysis_links[1].outputs, [out]);

        // New data in the input: the Auto run fills the result column in place.
        let before = p.clone();
        p.column_mut(nx).unwrap().data = ColumnData::numeric(vec![0.0, 1.0, 2.0, 3.0, 4.0]);
        p.column_mut(ny).unwrap().data = ColumnData::numeric(vec![0.0, 3.0, 0.0, 3.0, 0.0]);
        let problems = p.update_analysis_links(&before);
        assert!(problems.is_empty(), "{problems:?}");
        let result = p.column(out).unwrap();
        assert_eq!(result.len(), 5);
        assert_eq!(p.workbook(made).unwrap().sheets[0].columns.len(), 3, "written in place, no new column");
        // The first book's run is untouched.
        assert_eq!(p.workbook(book).unwrap().sheets[0].columns[2].len(), 10);
    }

    #[test]
    fn a_reference_column_of_a_linked_run_is_remapped_in_a_new_book() {
        use crate::analysis::{ColumnMathSpec, CurveOperand, Request, RowRange, Tool};
        use crate::column::RecalcMode;
        use argos_calc::CurveOp;
        let (mut p, book, y) = linked_book();
        let r = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![10.0; 10])).unwrap();
        let math = Request {
            columns: vec![y],
            rows: RowRange::All,
            tool: Tool::ColumnMath(ColumnMathSpec { op: CurveOp::Add, operand: CurveOperand::Reference(r) }),
        };
        p.analyze_linked(&math, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        let t = BookTemplate::analysis_from_workbook("Assay", &p, book).unwrap();
        assert_eq!(t.links.len(), 2, "the smoothing run and the column math run");
        let made = p.new_workbook_from_template(&t);
        assert_eq!(p.analysis_links.len(), 4, "the two runs of the first book and the two of the new one");
        let ids: Vec<ColumnId> = p.workbook(made).unwrap().sheets[0].columns.iter().map(|c| c.id).collect();
        let sources = p.analysis_links[3].sources();
        assert_eq!(sources.len(), 2, "the input and the reference");
        assert!(ids.contains(&sources[1]), "the reference is a column of the new book");
        assert_ne!(sources[1], r, "and not a column of the first book");
        assert!(ids.contains(&p.analysis_links[3].outputs[0]));
    }

    #[test]
    fn a_linked_run_whose_reference_is_outside_the_book_is_left_out_of_a_template() {
        use crate::analysis::{ColumnMathSpec, CurveOperand, Request, RowRange, Tool};
        use crate::column::RecalcMode;
        use argos_calc::CurveOp;
        let (mut p, book, y) = linked_book();
        let other = p.add_workbook("Elsewhere");
        let foreign = p.add_column(other, 0, Designation::Y, ColumnData::numeric(vec![1.0; 10])).unwrap();
        let math = Request {
            columns: vec![y],
            rows: RowRange::All,
            tool: Tool::ColumnMath(ColumnMathSpec { op: CurveOp::Add, operand: CurveOperand::Reference(foreign) }),
        };
        let mut outside = p.clone();
        outside.analyze_linked(&math, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        p = outside;
        // The run is linked, and its reference is one of its sources (outside the book).
        assert_eq!(p.analysis_links.len(), 2, "the smoothing run and the math run");
        assert!(p.analysis_links[1].sources().contains(&foreign));
        let t = BookTemplate::analysis_from_workbook("Assay", &p, book).unwrap();
        assert_eq!(t.links.len(), 1, "only the smoothing run: its inputs are all in the book");
    }

    #[test]
    fn runs_that_reach_outside_the_book_are_left_out() {
        let (mut p, book, y) = linked_book();
        let other = p.add_workbook("Elsewhere");
        let foreign = p.add_column(other, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
        p.analysis_links[0].outputs.push(foreign);
        let t = BookTemplate::analysis_from_workbook("Assay", &p, book).unwrap();
        assert!(t.links.is_empty());
        assert!(!t.is_analysis());
        let _ = y;
        assert!(BookTemplate::analysis_from_workbook("x", &p, WindowId(999)).is_none());
    }
    #[test]
    fn batch_data_fills_the_data_columns_and_runs_the_analysis() {
        let (mut p, book, _) = linked_book();
        let t = BookTemplate::analysis_from_workbook("Assay", &p, book).unwrap();
        // A data file with three columns: two fill X and Y; the third has no data column to go to.
        let mut file = Workbook::new(WindowId(0), "f");
        let mut s = Worksheet::new("f");
        for (k, v) in [vec![1.0, 2.0, 3.0, 4.0], vec![0.0, 3.0, 0.0, 3.0], vec![9.0; 4]].into_iter().enumerate() {
            let mut c = crate::column::Column::new(
                ColumnId(k as u64 + 1),
                crate::column::default_short_name(k),
                Designation::Y,
                ColumnData::numeric(v),
            );
            c.long_name = format!("file {k}");
            s.columns.push(c);
        }
        file.sheets = vec![s];
        let r = p.new_workbook_from_template_with_data(&t, &file, "run1.csv");
        assert_eq!((r.filled, r.ignored), (2, 1));
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        let b = p.workbook(r.book).unwrap();
        assert_eq!(b.long_name, "run1.csv");
        let cols = &b.sheets[0].columns;
        assert_eq!(cols.len(), 3, "no column added for the file's third");
        assert_eq!(cols[0].designation, Designation::X, "the template's designation stays");
        assert_eq!(cols[1].long_name, "file 1");
        assert_eq!(cols[1].numeric().unwrap(), [0.0, 3.0, 0.0, 3.0]);
        assert_eq!(cols[2].len(), 4, "the smoothing ran on the new data");
    }

    /// A data file of one sheet with these columns.
    fn file(columns: &[&[f64]]) -> Workbook {
        let mut sheet = Worksheet::new("f");
        for (k, v) in columns.iter().enumerate() {
            let data = ColumnData::numeric(v.to_vec());
            let name = crate::column::default_short_name(k);
            sheet.columns.push(Column::new(ColumnId(k as u64 + 1), name, Designation::Y, data));
        }
        let mut book = Workbook::new(WindowId(0), "f");
        book.sheets = vec![sheet];
        book
    }

    /// Sheet Data of an analysis template: A (X) and B for data, C = B*2 (Auto), the linked integral of C, and the
    /// cell formulas D1 = the mean of B and D2 = the end of the integral.
    fn integral_template(mode: crate::column::RecalcMode) -> BookTemplate {
        use crate::analysis::{Request, RowRange, Tool};
        let mut p = Project::new();
        let book = p.add_workbook("Assay");
        let mut add = |d, v: &[f64]| p.add_column(book, 0, d, ColumnData::numeric(v.to_vec())).unwrap();
        let _ = (add(Designation::X, &[1.0, 2.0]), add(Designation::Y, &[100.0, 100.0]));
        let (c, d) = (add(Designation::Y, &[]), add(Designation::Y, &[]));
        p.workbook_mut(book).unwrap().sheets[0].name = "Data".into();
        p.set_column_values_with(c, "col(B)*2", None, crate::column::RecalcMode::Auto).unwrap();
        let request = Request { columns: vec![c], rows: RowRange::All, tool: Tool::Integrate(Default::default()) };
        p.analyze_linked(&request, &OutputTarget::NextToInput, mode).unwrap();
        let integral = p.column(p.analysis_links[0].outputs[0]).unwrap().short_name.clone();
        p.set_cell_formula(d, 0, "mean(B1:B5)").unwrap();
        p.set_cell_formula(d, 1, &format!("max(col({integral}))")).unwrap();
        BookTemplate::analysis_from_workbook("Assay", &p, book).unwrap()
    }

    /// The numbers of column D of the first sheet of `book`.
    fn column_d(p: &Project, book: WindowId) -> Vec<f64> {
        let columns = &p.workbook(book).unwrap().sheets[0].columns;
        columns.iter().find(|c| c.short_name == "D").unwrap().numeric().unwrap().to_vec()
    }

    #[test]
    fn batch_analyses_of_a_calculated_column_and_formulas_that_read_them_follow_the_data() {
        use crate::column::RecalcMode;
        // C is 2, 4, 12 and 8, 12: the integrals end at 3 + 8 and at 10.
        let one = file(&[&[1.0, 2.0, 3.0], &[1.0, 2.0, 6.0]]);
        let data = [("one".to_string(), one), ("two".to_string(), file(&[&[1.0, 2.0], &[4.0, 6.0]]))];
        let summary = BatchSummaryRequest { sheet: "Data".into(), identifier: "File".into(), delete_books: false };
        for mode in [RecalcMode::Auto, RecalcMode::Manual] {
            let mut d = crate::Document::new(Project::new());
            let run = d.apply("batch", |p| p.batch_process(&integral_template(mode), &data, Some(&summary)));
            let p = d.project();
            assert!(run.books.iter().all(|b| b.problems.is_empty()), "{:?}", run.books);
            assert_eq!(column_d(p, run.books[0].book)[..2], [3.0, 11.0], "{mode:?}");
            assert_eq!(column_d(p, run.books[1].book), [5.0, 10.0], "{mode:?}");
            for link in &p.analysis_links {
                let mark = p.column(link.outputs[0]).unwrap().analysis.unwrap();
                assert_eq!(mark.state, FormulaState::Current, "{mode:?}");
            }
            // The summary has a column in front, and three rows of the first book before those of the second.
            let rows = &p.workbook(run.summary.unwrap()).unwrap().sheets[0].columns;
            let at = p.workbook(run.books[0].book).unwrap().sheets[0].columns.iter().position(|c| c.short_name == "D");
            let results = rows[at.unwrap() + 1].numeric().unwrap();
            assert_eq!([results[0], results[1], results[3], results[4]], [3.0, 11.0, 5.0, 10.0], "{mode:?}");
            d.undo();
            assert_eq!(d.project().workbooks().count(), 0, "one undo step");
        }
    }

    #[test]
    fn a_batch_runs_an_analysis_a_few_times_when_one_fails_and_a_cell_changes_each_time() {
        use crate::analysis_link::RUNS;
        // D2 is another number each time, and C, which the Manual integral reads, takes it in.
        let mut t = integral_template(crate::column::RecalcMode::Manual);
        let sheet = &mut t.book.sheets[0];
        sheet.cell_formulas[1].formula = "rnd()".into();
        sheet.columns.iter_mut().find(|c| c.short_name == "C").unwrap().formula = Some("col(B)*2+col(D)[2]".into());
        let good = ("good".to_string(), file(&[&[1.0, 2.0], &[4.0, 6.0]]));
        let mut data = vec![good; 20];
        data[7].1 = file(&[&[1.0]]);
        RUNS.with(|r| r.borrow_mut().clear());
        let mut d = crate::Document::new(Project::new());
        let run = d.apply("batch", |p| p.batch_process(&t, &data, None));
        let runs = RUNS.with(|r| r.borrow().len());
        assert!(runs <= 3 * data.len(), "{runs} runs for {} files", data.len());
        for (k, (book, link)) in run.books.iter().zip(&d.project().analysis_links).enumerate() {
            let state = d.project().column(link.outputs[0]).unwrap().analysis.unwrap().state;
            let wanted = if k == 7 { (1, FormulaState::Broken) } else { (0, FormulaState::Current) };
            assert_eq!((book.problems.len(), state), wanted, "file {k}");
        }
    }

    #[test]
    fn batch_analyses_and_the_summary_read_calculated_columns_without_new_data() {
        use crate::analysis::{Request, RowRange, Tool};
        use crate::column::RecalcMode::Auto;
        // A (X) is 0, 0.5, 1, 1.5 whatever the file holds, B is the data and C reads another workbook.
        let mut p = Project::new();
        let cal = p.add_workbook("Cal");
        p.add_column(cal, 0, Designation::Y, ColumnData::numeric(vec![3.0, 4.0])).unwrap();
        let mut of_template = p.clone();
        let t = &mut of_template;
        let book = t.add_workbook("Assay");
        let mut add = |d, v: &[f64]| t.add_column(book, 0, d, ColumnData::numeric(v.to_vec())).unwrap();
        let (a, b, c) = (add(Designation::X, &[]), add(Designation::Y, &[1.0; 4]), add(Designation::Y, &[]));
        t.set_column_values_with(a, "(i-1)*0.5", Some(0..4), Auto).unwrap();
        t.set_column_values_with(c, "[Cal]Sheet1!col(A)*2", None, Auto).unwrap();
        let request = Request { columns: vec![b], rows: RowRange::All, tool: Tool::Integrate(Default::default()) };
        t.analyze_linked(&request, &OutputTarget::NextToInput, Auto).unwrap();
        let sheet = t.workbook(book).unwrap().sheets[0].name.clone();
        let t = BookTemplate::analysis_from_workbook("Assay", t, book).unwrap();

        let summary = BatchSummaryRequest { sheet, identifier: "File".into(), delete_books: false };
        let data = [("f".to_string(), file(&[&[2.0, 4.0, 6.0, 8.0]]))];
        let run = p.batch_process(&t, &data, Some(&summary));
        assert!(run.books[0].problems.is_empty(), "{:?}", run.books);
        // 0.5 * (3 + 5 + 7).
        let integral = p.column(p.analysis_links[0].outputs[0]).unwrap().numeric().unwrap();
        assert_eq!(integral.last(), Some(&7.5), "{integral:?}");
        let rows = &p.workbook(run.summary.unwrap()).unwrap().sheets[0].columns;
        assert_eq!(rows[1].numeric().unwrap(), [0.0, 0.5, 1.0, 1.5]);
        assert_eq!(rows.last().unwrap().numeric().unwrap()[..2], [6.0, 8.0]);
    }

    #[test]
    fn a_batch_run_without_values_is_a_problem_of_its_book() {
        let mut p = Project::new();
        let t = integral_template(crate::column::RecalcMode::Auto);
        let data = [("empty".to_string(), file(&[&[1.0]])), ("full".into(), file(&[&[1.0, 2.0], &[2.0, 2.0]]))];
        let run = p.batch_process(&t, &data, None);
        assert_eq!([run.books[0].problems.len(), run.books[1].problems.len()], [1, 0], "{:?}", run.books);
    }

    #[test]
    fn a_cell_formula_of_the_template_stays_when_the_file_has_a_value_there() {
        let mut p = Project::new();
        let t = integral_template(crate::column::RecalcMode::Auto);
        let r = p.new_workbook_from_template_with_data(&t, &file(&[&[1.0, 2.0], &[4.0, 6.0], &[7.0; 3]]), "f");
        assert_eq!(r.filled, 3, "C is calculated, so the third column of the file goes to D");
        assert_eq!(column_d(&p, r.book), [5.0, 10.0, 7.0]);
        assert_eq!(p.workbook(r.book).unwrap().sheets[0].cell_formulas.len(), 2);
    }

    #[test]
    fn the_batch_summary_stacks_one_sheet_of_every_book_led_by_its_identifier() {
        // T233: a template with X, Y, a Label column and an Auto formula column D = B * 10, and a
        // second sheet; two files of 3 and 2 rows.
        let mut p = Project::new();
        let book = p.add_workbook("Assay");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![])).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        let note = p.add_column(book, 0, Designation::Label, ColumnData::text(vec![])).unwrap();
        let f = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        p.column_mut(y).unwrap().units = "mV".into();
        p.column_mut(note).unwrap().long_name = "Note".into();
        let c = p.column_mut(f).unwrap();
        c.formula = Some("col(B)*10".into());
        c.recalc = crate::column::RecalcMode::Auto;
        let b = p.workbook_mut(book).unwrap();
        b.sheets[0].name = "Data".into();
        b.sheets.push(Worksheet::new("Other"));
        let t = BookTemplate::from_workbook("Assay", p.workbook(book).unwrap());
        let file = |x: Vec<f64>, y: Vec<f64>, notes: Vec<&str>| {
            let mut w = Workbook::new(WindowId(0), "f");
            let mut s = Worksheet::new("f");
            s.columns.push(Column::new(ColumnId(1), "A", Designation::X, ColumnData::numeric(x)));
            s.columns.push(Column::new(ColumnId(2), "B", Designation::Y, ColumnData::numeric(y)));
            let notes = notes.into_iter().map(String::from).collect();
            s.columns.push(Column::new(ColumnId(3), "C", Designation::Label, ColumnData::text(notes)));
            w.sheets = vec![s];
            w
        };
        let one = file(vec![1.0, 2.0, 3.0], vec![4.0, 5.0, 6.0], vec!["a", "", "c"]);
        let one = p.new_workbook_from_template_with_data(&t, &one, "one.csv");
        let two = file(vec![7.0, 8.0], vec![9.0, f64::NAN], vec!["z"]);
        let two = p.new_workbook_from_template_with_data(&t, &two, "two.csv");
        let books = [(one.book, "one.csv".to_string()), (two.book, "two.csv".to_string())];
        let windows = p.windows.len();
        assert_eq!(p.batch_summary(&books, "missing", "Dataset"), None, "no book has the sheet");
        assert_eq!(p.windows.len(), windows, "nothing added");
        let id = p.batch_summary(&books, "data", "Dataset").unwrap();
        let s = &p.workbook(id).unwrap().sheets[0];
        assert_eq!(p.workbook(id).unwrap().long_name, "Batch Summary");
        assert_eq!(s.name, "Summary");
        let names: Vec<&str> = s.columns.iter().map(|c| c.short_name.as_str()).collect();
        assert_eq!(names, ["A", "B", "C", "D", "E"]);
        assert_eq!(s.columns[0].long_name, "Dataset");
        assert_eq!(s.columns[0].text().unwrap(), ["one.csv", "one.csv", "one.csv", "two.csv", "two.csv"]);
        assert_eq!(s.columns[1].numeric().unwrap(), [1.0, 2.0, 3.0, 7.0, 8.0]);
        assert_eq!((s.columns[2].units.as_str(), s.columns[2].designation), ("mV", Designation::Y));
        assert_eq!(s.columns[3].long_name, "Note");
        let notes: Vec<String> = (0..5).map(|r| s.columns[3].cell_text(r)).collect();
        assert_eq!((notes[0].as_str(), notes[2].as_str(), notes[3].as_str()), ("a", "c", "z"));
        let tens = s.columns[4].numeric().unwrap();
        assert_eq!(&tens[..4], [40.0, 50.0, 60.0, 90.0], "the formula column is up to date");
        assert!(tens[4].is_nan());
        assert!(s.columns.iter().all(|c| c.formula.is_none()), "the summary holds values");
    }
}
