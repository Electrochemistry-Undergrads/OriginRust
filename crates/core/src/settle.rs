//! What follows an edit: calculated columns, mirrors, linked cells, cell formulas and analyses take the new values,
//! all inside the undo step of the edit (T615, T211, T448, T821).
//!
//! They read one another in any order, so a round over all of them is repeated until a round changes no cell. A
//! round works out every calculated column after those it reads and every chain of linked cells from its first
//! source, so one or two rounds are the rule, and a project without links and cell formulas has none to repeat.
//! After a few rounds, and where the columns read one another in a circle, `solve.rs` works out the cells one by one,
//! which finds the circles of cells; those keep the values they had when the edit was made.

use crate::analysis_link::LastRound;
use crate::cell_formula::Moment;
use crate::cell_links::CellSet;
use crate::ids::{ColumnId, WindowId};
use crate::project::Project;
use crate::row_moves::Moves;
use std::collections::{HashMap, HashSet};

/// The rounds before the cells are worked out one by one.
const FEW: usize = 5;

/// What the turns after one edit have taken (T03).
struct Turns {
    /// The project when the formulas were last worked out: what changed since is what they take.
    formulas: Option<Project>,
    /// The project when the linked runs last finished: what changed since is what they take.
    links: Option<Project>,
    last: LastRound,
}

impl Turns {
    fn new() -> Self {
        Turns { formulas: None, links: None, last: LastRound::with_turns() }
    }
}

#[cfg(test)]
thread_local! {
    /// How many times the calculated columns and analyses were taken up after an edit (tests only).
    pub(crate) static CALCULATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl Project {
    /// Brings everything that is calculated up to date after an edit that turned `before` into `self`.
    /// [`crate::Document`] does it for every edit; a program that changes a project without a document calls it
    /// itself. Returns how many cell links ended because their source is gone.
    pub fn follow_edit(&mut self, before: &Project) -> usize {
        // Columns the edit added take the project's masking switch before anything reads them.
        self.apply_mask_switch();
        // Mirrors (T615) follow renames and new columns of their sources.
        self.sync_mirrors();
        let moves = self.take_row_moves();
        self.move_objects_of_calculated_columns(&moves);
        // Links stay with their source cells when rows move. What was written over ends.
        let mut ended = self.follow_cell_links(before, &moves);
        self.end_formulas_written_since(before, &moves);
        self.settle(before, &moves);
        ended += self.end_links_without_source(before);
        self.apply_mask_switch();
        self.follow_label_links(before, &moves);
        ended
    }

    fn settle(&mut self, before: &Project, moves: &Moves) {
        if !self.has_cell_links() && !self.has_cell_formulas() {
            if self.analysis_links.is_empty() {
                self.recalculate_since(before);
                return;
            }
            // Calculated columns and analyses go round until no run gives a result that a formula reads and none waits
            // for one. A link runs at most once a round, so a chain of them needs one round each; the limit ends a
            // circle.
            let mut turns = Turns::new();
            for _ in 0..self.analysis_links.len() + FEW {
                if !self.calculate(before, &mut turns) {
                    break;
                }
            }
            return;
        }
        if !moves.is_empty() && self.has_cell_links() {
            // A calculated column or a mirror still holds the values of the old rows. Links to it must not copy one
            // of them, not even for a moment.
            self.recalculate_since(before);
        }
        let start = self.clone();
        let moment = Moment::now();
        let mut still = CellSet::new();
        for again in 0.. {
            let circles = self.rounds(before, &start, &still, moment);
            let known = still.len();
            still.extend(circles);
            if still.len() == known {
                break;
            }
            if again == 4 {
                // Something gives another value each time: no linked cell and no formula cell takes any.
                for s in self.sheets() {
                    still.extend(s.cell_links.iter().map(|l| (l.column, l.row)));
                    still.extend(s.cell_formulas.iter().map(|f| (f.column, f.row)));
                }
            }
            // Again from the start, without the cells of the circles: nothing keeps a value of the rounds.
            *self = start.clone();
        }
        self.note_shown_values();
    }

    /// Repeats the rounds until nothing changes. Returns the cells of circles, which are to stay as they are; the
    /// project is of no use then.
    fn rounds(&mut self, before: &Project, start: &Project, still: &CellSet, moment: Moment) -> CellSet {
        let cells = self.sheets().map(|s| s.cell_links.len() + s.cell_formulas.len()).sum::<usize>();
        let first = (cells + 2).min(FEW);
        // Once the cells are worked out one by one, only the results of analyses can need more rounds, one for each
        // analysis on the way. A value that is another one each time ends here too.
        let most = if self.analysis_links.is_empty() {
            first + FEW
        } else {
            let calculated = self.sheets().flat_map(|s| &s.columns).filter(|c| c.is_locked()).map(|c| c.len());
            first + (10_000_000 / (cells + calculated.sum::<usize>() + 1)).clamp(FEW, 50)
        };
        let mut turns = Turns::new();
        let mut circles = CellSet::new();
        // Whether the last calculation gave a result that a formula reads: then another round is needed.
        let mut feeds = false;
        for round in 1.. {
            let mut changed = self.refresh_links_except(still);
            changed.extend(self.refresh_formulas_except(still, moment).0);
            if round > 1 && changed.is_empty() && !feeds {
                if round <= first && self.columns_go_round(still) {
                    // The values agree with one another, but those of a circle are not the ones from before the edit.
                    let way = crate::solve::solve(self, start, still, moment, true);
                    if way.sure {
                        return way.circles;
                    }
                }
                break;
            }
            feeds = self.calculate(before, &mut turns);
            // Two rounds between, for what is not worked out there: a column that becomes one of texts, an analysis.
            if round >= first && (round - first) % 3 == 0 {
                let way = crate::solve::solve(self, start, still, moment, true);
                if way.circles.is_empty() {
                    // The columns take these values before a link reads them again, or it would copy an old one back.
                    self.write_cells(way.values);
                    feeds = self.calculate(before, &mut turns);
                } else if way.sure {
                    return way.circles;
                }
                circles = way.circles;
            }
            if round >= most {
                return if circles.is_empty() { changed } else { circles };
            }
        }
        CellSet::new()
    }

    /// Whether columns read one another in a circle in which a cell formula or a calculated column takes part, so
    /// that some of their cells may too. Circles of links alone are found when the links are followed.
    pub(crate) fn columns_go_round(&self, still: &CellSet) -> bool {
        // Which columns a column reads, and whether through more than links.
        let mut reads: HashMap<ColumnId, HashMap<ColumnId, bool>> = HashMap::new();
        for l in self.sheets().flat_map(|s| &s.cell_links).filter(|l| !still.contains(&(l.column, l.row))) {
            reads.entry(l.column).or_default().entry(l.source).or_default();
        }
        for c in self.sheets().flat_map(|s| &s.columns).filter(|c| c.is_locked()) {
            let sources = self.formula_sources(c.id);
            reads.entry(c.id).or_default().extend(sources.into_iter().map(|s| (s, true)));
        }
        for (column, _, expr) in self.readable_formulas(still) {
            let sources = expr.map(|e| self.columns_read(column, &e)).unwrap_or_default();
            reads.entry(column).or_default().extend(sources.into_iter().map(|s| (s, true)));
        }
        // Take away the columns that read none of the rest, again and again: what stays leads into a circle.
        let mut readers: HashMap<ColumnId, Vec<ColumnId>> = HashMap::new();
        for (c, sources) in &reads {
            sources.keys().for_each(|s| readers.entry(*s).or_default().push(*c));
        }
        let mut open: HashMap<ColumnId, usize> = reads.iter().map(|(c, s)| (*c, s.len())).collect();
        let mut free: Vec<ColumnId> = readers.keys().filter(|c| !reads.contains_key(c)).copied().collect();
        free.extend(reads.iter().filter(|(_, s)| s.is_empty()).map(|(c, _)| *c));
        let mut gone: HashSet<ColumnId> = HashSet::new();
        while let Some(c) = free.pop() {
            if !gone.insert(c) {
                continue;
            }
            for reader in readers.get(&c).into_iter().flatten() {
                let left = open.get_mut(reader).expect("a reader reads");
                *left -= 1;
                if *left == 0 {
                    free.push(*reader);
                }
            }
        }
        reads
            .iter()
            .filter(|(c, _)| !gone.contains(c))
            .any(|(_, s)| s.iter().any(|(c, more)| *more && !gone.contains(c)))
    }

    /// Works out the linked cells, the cell formulas and the calculated columns of `books`, whose data was just read
    /// from their source files again on opening the project: the project file holds neither the data nor the values
    /// that were calculated beside it. Analyses keep the results that were saved.
    pub fn settle_read_books(&mut self, books: &[WindowId]) {
        let analyses = std::mem::take(&mut self.analysis_links);
        self.recalculate_books(books);
        let read = self.clone();
        self.settle(&read, &Moves::default());
        self.analysis_links = analyses;
    }

    /// One turn: the calculated columns take what changed since the formulas were last worked out (at first since
    /// `before`), then the linked runs take what changed since the links last ran. Returns whether another
    /// turn is needed: a formula, a cell formula or a cell link reads a result that a run wrote, or a run in a circle
    /// waits for one.
    fn calculate(&mut self, before: &Project, turns: &mut Turns) -> bool {
        #[cfg(test)]
        CALCULATIONS.with(|c| c.set(c.get() + 1));
        self.recalculate_since(turns.formulas.as_ref().unwrap_or(before));
        turns.formulas = Some(self.clone());
        self.update_links_again(turns.links.as_ref().unwrap_or(before), &mut turns.last);
        turns.links = Some(self.clone());
        !turns.last.put_off.is_empty() || self.feeds_on(&turns.last.wrote)
    }

    /// Whether a calculated column, a cell formula or a cell link reads one of the `written` columns.
    fn feeds_on(&self, written: &HashSet<ColumnId>) -> bool {
        if written.is_empty() {
            return false;
        }
        let calculated = self.sheets().flat_map(|s| &s.columns).filter(|c| c.is_locked());
        let by_column = calculated.into_iter().any(|c| {
            self.formula_sources(c.id).iter().chain(&self.formula_header_sources(c.id)).any(|s| written.contains(s))
        });
        let by_link = self.sheets().flat_map(|s| &s.cell_links).any(|l| written.contains(&l.source));
        let by_formula = self.readable_formulas(&CellSet::new()).into_iter().any(|(column, _, expr)| {
            expr.is_some_and(|e| self.columns_read(column, &e).iter().any(|s| written.contains(s)))
        });
        by_column || by_link || by_formula
    }
}

#[cfg(test)]
mod tests {
    use super::CALCULATIONS;
    use crate::analysis::{OutputTarget, Request, RowRange, Tool};
    use crate::column::{ColumnData, Designation, FormulaState, RecalcMode, Storage};
    use crate::{ColumnId, Document, Project, WindowId};

    fn column(p: &mut Project, b: WindowId, v: &[f64]) -> ColumnId {
        p.add_column(b, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap()
    }

    fn calculated(p: &mut Project, b: WindowId, formula: &str) -> ColumnId {
        let c = column(p, b, &[]);
        p.set_column_values_with(c, formula, None, RecalcMode::Auto).unwrap();
        c
    }

    fn link(p: &mut Project, target: (ColumnId, usize), source: (ColumnId, usize)) {
        let b = p.locate(target.0).unwrap().0.id;
        let sheets = &mut p.workbook_mut(b).unwrap().sheets;
        let sheet = sheets.iter_mut().find(|s| s.column(target.0).is_some()).unwrap();
        sheet.set_cell_link(target.0, target.1, Some(source));
    }

    fn shown(d: &Document, c: ColumnId) -> String {
        let c = d.project().column(c).unwrap();
        (0..c.len()).map(|r| c.cell_text(r)).collect::<Vec<_>>().join(" ")
    }

    fn touch(d: &mut Document) {
        d.apply("touch", |p| {
            let b = p.workbooks().next().unwrap().id;
            p.workbook_mut(b).unwrap().long_name.push('.');
        });
    }

    fn set(d: &mut Document, c: ColumnId, row: usize, text: &str) {
        d.apply("type", |p| {
            p.drop_cell_link(c, row);
            p.column_mut(c).unwrap().set_cell_text(row, text);
        });
    }

    /// 0, 1, 2, ... in an order that is neither up nor down.
    fn orders(n: usize) -> [Vec<usize>; 3] {
        let mixed = (0..n).step_by(2).chain((0..n).skip(1).step_by(2)).collect();
        [(0..n).collect(), (0..n).rev().collect(), mixed]
    }

    #[test]
    fn a_chain_of_links_is_right_after_the_same_edit() {
        for n in [2, 3, 7, 40] {
            for order in orders(n) {
                let mut p = Project::new();
                let b = p.add_workbook("");
                let c: Vec<ColumnId> = (0..=n).map(|k| column(&mut p, b, &[k as f64, 0.5])).collect();
                let mut d = Document::new(p);
                for k in &order {
                    d.apply("Paste Link", |p| link(p, (c[k + 1], 0), (c[*k], 0)));
                }
                for value in ["77", "78"] {
                    set(&mut d, c[0], 0, value);
                    for c in &c {
                        assert_eq!(shown(&d, *c), format!("{value} 0.5"), "{n} links, made in the order {order:?}");
                    }
                }
                d.undo();
                assert_eq!(shown(&d, c[n]), "77 0.5");
            }
        }
    }

    /// Links down one column, and all of them made by one edit.
    #[test]
    fn a_chain_within_one_column() {
        for order in orders(50) {
            let mut p = Project::new();
            let b = p.add_workbook("");
            let a = column(&mut p, b, &(0..51).map(f64::from).collect::<Vec<_>>());
            let mut d = Document::new(p);
            d.apply("Paste Link", |p| order.iter().for_each(|k| link(p, (a, k + 1), (a, *k))));
            assert_eq!(shown(&d, a), ["0"; 51].join(" "));
            set(&mut d, a, 0, "5");
            assert_eq!(shown(&d, a), ["5"; 51].join(" "));
        }
    }

    /// Links whose values go through calculated columns, mirrors and cell formulas on the way.
    #[test]
    fn a_chain_through_calculated_columns_mirrors_and_cell_formulas() {
        const STAGES: usize = 6;
        for order in orders(STAGES) {
            let mut p = Project::new();
            let b = p.add_workbook("");
            let first = column(&mut p, b, &[1.0, 2.0, 3.0]);
            // Each stage is a book of its own: A with a linked cell, B = A+1, C with the cell formula B2+1 and a
            // mirror of the sheet. The next stage takes C's cell from the mirror.
            let mut stages = Vec::new();
            for _ in 0..STAGES {
                let k = p.add_workbook("");
                let a = column(&mut p, k, &[1.0, 2.0, 3.0]);
                let c1 = calculated(&mut p, k, "col(A)+1");
                let f = column(&mut p, k, &[0.0, 0.0]);
                p.set_cell_formula(f, 1, "B2+1").unwrap();
                let at = p.mirror_sheet(k, 0).unwrap();
                let m = p.workbook(k).unwrap().sheets[at].columns[2].id;
                stages.push((a, c1, f, m));
            }
            let mut d = Document::new(p);
            for k in &order {
                let source = if *k == 0 { (first, 1) } else { (stages[k - 1].3, 1) };
                d.apply("Paste Link", |p| link(p, (stages[*k].0, 1), source));
            }
            for value in [100.0, 200.0] {
                set(&mut d, first, 1, &value.to_string());
                for (k, (a, c, f, m)) in stages.iter().enumerate() {
                    let at = |c: &ColumnId| d.project().column(*c).unwrap().numeric().unwrap()[1];
                    let v = value + 2.0 * k as f64;
                    assert_eq!([at(a), at(c), at(f), at(m)], [v, v + 1.0, v + 2.0, v + 2.0], "stage {k}, {order:?}");
                }
            }
        }
    }

    /// A running total: each row of A takes the row above of C = A + B. By columns this is a circle, by cells it is
    /// a chain.
    #[test]
    fn a_running_total_through_a_calculated_column() {
        const ROWS: usize = 20_000;
        for order in orders(ROWS - 1) {
            let mut p = Project::new();
            let b = p.add_workbook("");
            let a = column(&mut p, b, &[0.0; ROWS]);
            let v = column(&mut p, b, &[1.0; ROWS]);
            let c = calculated(&mut p, b, "col(A)+col(B)");
            let mut d = Document::new(p);
            d.apply("Paste Link", |p| order.iter().for_each(|k| link(p, (a, k + 1), (c, *k))));
            let total = |d: &Document| d.project().column(c).unwrap().numeric().unwrap().to_vec();
            assert_eq!(total(&d), (1..=ROWS).map(|i| i as f64).collect::<Vec<_>>());
            set(&mut d, v, 0, "11");
            assert_eq!(total(&d), (1..=ROWS).map(|i| i as f64 + 10.0).collect::<Vec<_>>());
        }
    }

    /// The running sum of a column reads only the rows above, so this is no circle either.
    #[test]
    fn a_link_to_a_function_of_the_whole_column() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let a = column(&mut p, b, &[1.0, 2.0, 3.0, 0.0]);
        let sum = calculated(&mut p, b, "sum(col(A))");
        let mut d = Document::new(p);
        d.apply("Paste Link", |p| link(p, (a, 3), (sum, 2)));
        assert_eq!(shown(&d, sum), "1 3 6 12");
        set(&mut d, a, 0, "11");
        assert_eq!((shown(&d, a).as_str(), shown(&d, sum).as_str()), ("11 2 3 16", "11 13 16 32"));
    }

    /// A value takes the type of every column it passes.
    #[test]
    fn a_chain_through_columns_of_other_types() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let a = p.add_column(b, 0, Designation::Y, ColumnData::text(vec!["x".into()])).unwrap();
        let n = column(&mut p, b, &[1.0]);
        let t = p.add_column(b, 0, Designation::Y, ColumnData::text(vec!["y".into()])).unwrap();
        let mut d = Document::new(p);
        d.apply("Paste Link", |p| link(p, (t, 0), (n, 0)));
        d.apply("Paste Link", |p| link(p, (n, 0), (a, 0)));
        for (typed, number, text) in [("007", "7", "7"), ("word", "--", ""), ("2.50", "2.5", "2.5")] {
            set(&mut d, a, 0, typed);
            assert_eq!((shown(&d, n).as_str(), shown(&d, t).as_str()), (number, text), "{typed}");
        }
        assert_eq!(d.project().column(t).unwrap().storage(), Storage::Text);
    }

    /// A circle ends at once: its cells keep their values, however often something else is edited, and the cells
    /// that only take a value from it have the right one.
    #[test]
    fn a_circle_of_links_ends_and_does_not_count_up() {
        type Make = fn(&mut Project, WindowId, &[ColumnId]);
        let circles: [(&str, Make); 6] = [
            ("two cells", |p, _, c| {
                link(p, (c[0], 0), (c[1], 0));
                link(p, (c[1], 0), (c[0], 0));
            }),
            ("three cells", |p, _, c| {
                link(p, (c[0], 0), (c[1], 0));
                link(p, (c[1], 0), (c[2], 0));
                link(p, (c[2], 0), (c[0], 0));
            }),
            ("itself", |p, _, c| link(p, (c[0], 0), (c[0], 0))),
            ("a calculated column", |p, b, c| {
                let up = calculated(p, b, "col(A)+1");
                link(p, (c[0], 0), (up, 0));
            }),
            ("a cell formula", |p, _, c| {
                p.set_cell_formula(c[1], 0, "A1+1").unwrap();
                link(p, (c[0], 0), (c[1], 0));
            }),
            ("a total", |p, b, c| {
                let total = calculated(p, b, "total(col(A))+0*col(A)");
                link(p, (c[0], 0), (total, 0));
            }),
        ];
        for (name, make) in circles {
            let mut p = Project::new();
            let b = p.add_workbook("");
            let c: Vec<ColumnId> = (1..=4).map(|k| column(&mut p, b, &[k as f64, 2.0])).collect();
            let other = p.add_workbook("");
            let elsewhere = column(&mut p, other, &[0.0]);
            let mut d = Document::new(p);
            d.apply("follower", |p| link(p, (c[3], 0), (c[0], 0)));
            d.apply("circle", |p| make(p, b, &c));
            let state = |d: &Document| {
                let s = &d.project().workbook(b).unwrap().sheets[0];
                s.columns.iter().map(|c| c.numeric().unwrap().to_vec()).collect::<Vec<_>>()
            };
            let first = state(&d);
            assert!(first[0][0] <= 4.0, "{name}: {first:?}");
            for k in 0..3 {
                touch(&mut d);
                assert_eq!(state(&d), first, "{name}");
                // Entering, filling and pasting formulas elsewhere works out every formula once more.
                d.edit("Cell Formula", |p| {
                    p.set_cell_formula(elsewhere, 0, "2+3")?;
                    p.fill_cell_formula_down(elsewhere, 0, k + 1)
                })
                .unwrap();
                d.edit("Paste", |p| p.paste_text(other, 0, 0, 0, "=1+1\n=A1*2")).unwrap();
                assert_eq!(state(&d), first, "{name}, and a formula elsewhere");
                assert_eq!(&shown(&d, elsewhere)[..3], "2 4");
            }
            assert_eq!(first[3][0], first[0][0], "{name}: the cell beside the circle");
            // The rest of the project goes on.
            set(&mut d, c[2], 1, "8");
            assert_eq!(state(&d)[0], first[0], "{name}");
            // Typing into the circle opens it.
            set(&mut d, c[0], 0, "50");
            assert_eq!(state(&d)[0][0], 50.0, "{name}");
            assert_eq!(state(&d)[3][0], 50.0, "{name}: the cell beside it follows");
        }
    }

    /// The result of an analysis goes back into the column it reads.
    #[test]
    fn a_circle_through_an_analysis() {
        use crate::analysis::*;
        let mut p = Project::new();
        let b = p.add_workbook("");
        let y = column(&mut p, b, &[1.0, 2.0, 4.0, 8.0, 16.0]);
        let method = SmoothMethod::AdjacentAveraging { weighted: false };
        let tool = Tool::Smooth(SmoothOptions { method, npts: 3, boundary: Boundary::None });
        let request = Request { columns: vec![y], rows: RowRange::All, tool };
        let out = p.analyze_linked(&request, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap().new_columns[0];
        let mut d = Document::new(p);
        d.apply("Paste Link", |p| link(p, (y, 2), (out, 2)));
        let first = shown(&d, y);
        for _ in 0..3 {
            touch(&mut d);
            assert_eq!(shown(&d, y), first);
        }
    }

    /// A cell formula that reads itself.
    #[test]
    fn a_cell_formula_that_reads_itself_does_not_count_up() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let a = column(&mut p, b, &[1.0, 2.0]);
        let mut d = Document::new(p);
        d.edit("Cell Formula", |p| p.set_cell_formula(a, 0, "A1+1")).unwrap();
        let first = shown(&d, a);
        for _ in 0..3 {
            touch(&mut d);
            assert_eq!(shown(&d, a), first);
        }
    }

    /// More cell formulas in a row than one pass over them can settle.
    #[test]
    fn a_long_chain_of_cell_formulas() {
        for order in orders(40) {
            let mut p = Project::new();
            let b = p.add_workbook("");
            let a = column(&mut p, b, &[1.0; 41]);
            let mut d = Document::new(p);
            for k in order {
                d.edit("Cell Formula", |p| p.set_cell_formula(a, k + 1, &format!("A{}+1", k + 1))).unwrap();
            }
            set(&mut d, a, 0, "100");
            assert_eq!(shown(&d, a), (100..=140).map(|i| i.to_string()).collect::<Vec<_>>().join(" "));
        }
    }

    /// The cells of a circle keep the values they had, the first one too, whatever closes it.
    #[test]
    fn a_formula_that_closes_a_circle_changes_nothing() {
        for (calculated_from, formula, typed) in [
            ("col(A)*2", "B1+1", "5"),
            ("col(A)", "B1+1", "5"),
            ("sum(col(A))", "B1", "5"),
            ("diff(col(A))", "B1", "5"),
        ] {
            let mut p = Project::new();
            let b = p.add_workbook("");
            let a = column(&mut p, b, &[5.0, 1.0]);
            let c = calculated(&mut p, b, calculated_from);
            let e = column(&mut p, b, &[0.0; 9]);
            let mut d = Document::new(p);
            let first = shown(&d, c);
            d.edit("Cell Formula", |p| p.set_cell_formula(a, 0, formula)).unwrap();
            for row in 0..8 {
                d.edit("Cell Formula", |p| p.set_cell_formula(e, row, "2+3")).unwrap();
                let at = d.project().column(a).unwrap().cell_text(0);
                assert_eq!((at.as_str(), shown(&d, c)), (typed, first.clone()), "{calculated_from}, {row}");
            }
        }
        // `diff` in row 2 does not read A1, so this is no circle.
        let mut p = Project::new();
        let b = p.add_workbook("");
        let a = column(&mut p, b, &[5.0, 1.0, 4.0]);
        calculated(&mut p, b, "diff(col(A))");
        let mut d = Document::new(p);
        d.edit("Cell Formula", |p| p.set_cell_formula(a, 0, "B2")).unwrap();
        assert_eq!(shown(&d, a), "3 1 4");
    }

    /// Also where the values of the circle would agree with one another after a round.
    #[test]
    fn a_text_in_a_circle_stays() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let a = column(&mut p, b, &[5.0]);
        let t = p.add_column(b, 0, Designation::Y, ColumnData::text(vec!["abc".into()])).unwrap();
        let largest = column(&mut p, b, &[2.0]);
        let mut d = Document::new(p);
        d.edit("Cell Formula", |p| p.set_cell_formula(a, 0, "B1+1")).unwrap();
        assert_eq!(shown(&d, a), "--", "a text is no number");
        d.apply("Paste Link", |p| link(p, (t, 0), (a, 0)));
        d.edit("Cell Formula", |p| p.set_cell_formula(largest, 0, "max(C1, 7)")).unwrap();
        for _ in 0..2 {
            assert_eq!((shown(&d, a), shown(&d, t), shown(&d, largest)), ("--".into(), "abc".into(), "2".into()));
            touch(&mut d);
        }
    }

    /// The functions of a whole column, in circles and in chains of many rows. Reading the column again for each of its
    /// rows took from 10 s up to minutes here; the limit is wide, for slow and busy computers.
    #[test]
    fn many_links_through_functions_of_a_column_are_fast() {
        const ROWS: usize = 10_000;
        for formula in [
            "sum(col(A))",
            "sum(col(A)*2+1)",
            "diff(col(A))",
            "total(col(A))+i*0",
            "total(col(A)*2)+i*0",
            "col(A)*0+mean(col(A))",
            "rank(col(A))",
            "lookup(i, col(A))",
        ] {
            let mut p = Project::new();
            let b = p.add_workbook("");
            let a = column(&mut p, b, &(0..ROWS).map(|i| i as f64).collect::<Vec<_>>());
            let c = calculated(&mut p, b, formula);
            let other = column(&mut p, b, &[0.0]);
            let mut d = Document::new(p);
            let first = d.project().clone();
            let t = std::time::Instant::now();
            // Every cell of A takes the cell beside it: circles all over.
            d.apply("Paste Link", |p| {
                (0..ROWS).for_each(|r| {
                    p.workbook_mut(b).unwrap().sheets[0].cell_links.push(crate::cell_links::CellLink {
                        column: a,
                        row: r,
                        source: c,
                        source_row: r,
                    })
                })
            });
            set(&mut d, other, 0, "5");
            let took = t.elapsed().as_secs_f64();
            // The last row of `diff` is missing and reads nothing, so its link copies that.
            let rows = if formula.starts_with("diff") { ROWS - 1 } else { ROWS };
            let numbers = |p: &Project| p.column(a).unwrap().numeric().unwrap()[..rows].to_vec();
            assert_eq!(numbers(d.project()), numbers(&first), "{formula}");
            assert!(took < 5.0, "{formula}: {took} s");
        }
        // No circle: each cell of A takes the running sum of the rows above it, for more rows than there are rounds.
        for (order, formula) in orders(500).into_iter().flat_map(|o| [(o.clone(), "sum(col(A))"), (o, "sum(col(A)*1)")])
        {
            let mut p = Project::new();
            let b = p.add_workbook("");
            let a = column(&mut p, b, &[0.0; 100_000]);
            let c = calculated(&mut p, b, formula);
            let mut d = Document::new(p);
            let t = std::time::Instant::now();
            d.apply("Paste Link", |p| order.iter().for_each(|k| link(p, (a, k + 1), (c, *k))));
            set(&mut d, a, 0, "1");
            let v = d.project().column(c).unwrap().numeric().unwrap();
            assert_eq!((v[1], v[200], v[500]), (2.0, 2f64.powi(200), 2f64.powi(500)));
            assert!(t.elapsed().as_secs_f64() < 5.0, "{:?}", t.elapsed());
        }
    }

    /// A count asks for the conditions of the rows it counts only: a row whose value is missing is not read, so the
    /// count that stands in that row does not wait for itself (T821).
    #[test]
    fn a_countif_asks_only_for_the_rows_it_counts() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        column(&mut p, b, &[1.0, 2.0, f64::NAN, 4.0]);
        let v = column(&mut p, b, &[5.0, 6.0, 0.0, 7.0]);
        p.set_cell_formula(v, 2, "countif(col(A), \"col(B)>5\")").unwrap();
        let mut d = Document::new(p);
        assert_eq!(shown(&d, v), "5 6 2 7");
        set(&mut d, v, 0, "9");
        assert_eq!(shown(&d, v), "9 6 3 7");
        d.undo();
        assert_eq!(shown(&d, v), "5 6 2 7");
    }

    /// `formula` in the first cell of a running total made of links to the row above: too long for the rounds.
    fn total_from(formula: &str) -> (Document, ColumnId, ColumnId, ColumnId) {
        const ROWS: usize = 40;
        let mut p = Project::new();
        let b = p.add_workbook("");
        let a = column(&mut p, b, &(0..100).map(f64::from).collect::<Vec<_>>());
        let x = column(&mut p, b, &[0.0; ROWS]);
        let ones = column(&mut p, b, &[1.0; ROWS]);
        let total = calculated(&mut p, b, "col(B)+col(C)");
        let mut d = Document::new(p);
        d.apply("Paste Link", |p| {
            p.set_cell_formula(x, 0, formula).unwrap();
            (0..ROWS - 1).for_each(|k| link(p, (x, k + 1), (total, k)));
        });
        (d, a, ones, total)
    }

    /// A random count at the start of a long running total gives one number, so the links go on from it (T821).
    #[test]
    fn a_random_count_at_the_start_of_a_running_total() {
        let (mut d, _, ones, total) = total_from("countif(col(A), \"rnd()>0.5\")");
        for first in ["1", "11"] {
            set(&mut d, ones, 0, first);
            let v = d.project().column(total).unwrap().numeric().unwrap().to_vec();
            assert!((1..v.len()).all(|k| v[k] == v[0] + k as f64), "{v:?}");
        }
    }

    /// The running total follows the mask that `ismasked` reads at the start of it (T821).
    #[test]
    fn a_running_total_follows_the_mask_that_ismasked_reads() {
        let (mut d, a, _, total) = total_from("ismasked(2, col(A))");
        let want = |n: usize| (n..n + 40).map(|k| k.to_string()).collect::<Vec<_>>().join(" ");
        assert_eq!(shown(&d, total), want(1));
        d.apply("Mask", |p| p.column_mut(a).unwrap().mask.insert(1));
        assert_eq!(shown(&d, total), want(2));
        d.apply("Unmask", |p| p.column_mut(a).unwrap().mask.clear());
        assert_eq!(shown(&d, total), want(1));
    }

    /// Position of `c` in its sheet, as a formula names it: `col(k)`.
    fn at(p: &Project, c: ColumnId) -> String {
        let (_, sheet, _) = p.locate(c).unwrap();
        format!("col({})", sheet.columns.iter().position(|x| x.id == c).unwrap() + 1)
    }

    /// A smoothing of `c` into the column next to it, run `mode`.
    fn smooth_of(p: &mut Project, c: ColumnId, mode: RecalcMode) -> ColumnId {
        use crate::analysis::*;
        let method = SmoothMethod::AdjacentAveraging { weighted: false };
        let tool = Tool::Smooth(SmoothOptions { method, npts: 3, boundary: Boundary::None });
        let request = Request { columns: vec![c], rows: RowRange::All, tool };
        p.analyze_linked(&request, &OutputTarget::NextToInput, mode).unwrap().new_columns[0]
    }

    /// Every column of `d` as numbers, in the order of `ids`; missing values compare as equal.
    fn numbers(d: &Document, ids: &[ColumnId]) -> Vec<Vec<f64>> {
        ids.iter().map(|c| d.project().numeric(*c).unwrap().to_vec()).collect()
    }

    fn same_numbers(a: &[Vec<f64>], b: &[Vec<f64>]) -> bool {
        a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(x, y)| x.len() == y.len() && x.iter().zip(y).all(|(p, q)| p == q || (p.is_nan() && q.is_nan())))
    }

    /// Builds a project whose first input cell is `first`; returns it with the columns to compare, in order.
    type Build = fn(f64) -> (Project, Vec<ColumnId>);

    fn input(p: &mut Project, b: WindowId, first: f64) -> ColumnId {
        let mut v: Vec<f64> = (0..20).map(|k| f64::from((k * k) % 7)).collect();
        v[0] = first;
        column(p, b, &v)
    }

    /// Input, analysis, formula: the formula reads the result of the analysis of the input.
    fn in_out_formula(first: f64) -> (Project, Vec<ColumnId>) {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let y = input(&mut p, b, first);
        let o = smooth_of(&mut p, y, RecalcMode::Auto);
        let at_o = at(&p, o);
        let f = calculated(&mut p, b, &format!("{at}+1", at = at_o));
        (p, vec![y, o, f])
    }

    /// Input, formula, analysis: the analysis reads a formula of the input.
    fn in_formula_out(first: f64) -> (Project, Vec<ColumnId>) {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let y = input(&mut p, b, first);
        let at_y = at(&p, y);
        let f = calculated(&mut p, b, &format!("{at}*2", at = at_y));
        let o = smooth_of(&mut p, f, RecalcMode::Auto);
        (p, vec![y, f, o])
    }

    /// Input, analysis, formula, analysis, formula.
    fn long_chain(first: f64) -> (Project, Vec<ColumnId>) {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let y = input(&mut p, b, first);
        let o1 = smooth_of(&mut p, y, RecalcMode::Auto);
        let at_o1 = at(&p, o1);
        let f1 = calculated(&mut p, b, &format!("{at}+1", at = at_o1));
        let o2 = smooth_of(&mut p, f1, RecalcMode::Auto);
        let at_o2 = at(&p, o2);
        let f2 = calculated(&mut p, b, &format!("{at}*3", at = at_o2));
        (p, vec![y, o1, f1, o2, f2])
    }

    /// Checks that one edit of the first input gives what a project built with the new input gives, and that undo
    /// and redo restore the values of each.
    fn edit_matches_fresh(build: Build) {
        let (p0, ids) = build(1.0);
        let before = numbers(&Document::new(p0.clone()), &ids);
        let mut d = Document::new(p0);
        set(&mut d, ids[0], 0, "100");
        let (fresh, fresh_ids) = build(100.0);
        let want = numbers(&Document::new(fresh), &fresh_ids);
        assert!(same_numbers(&numbers(&d, &ids), &want), "after one edit: {:?} != {want:?}", numbers(&d, &ids));
        d.undo();
        assert!(same_numbers(&numbers(&d, &ids), &before), "undo");
        d.redo();
        assert!(same_numbers(&numbers(&d, &ids), &want), "redo");
    }

    /// The formula reads the analysis of the input: right after one edit.
    #[test]
    fn a_formula_after_an_analysis_is_right_after_one_edit() {
        edit_matches_fresh(in_out_formula);
    }

    /// The analysis reads the formula of the input: right after one edit.
    #[test]
    fn an_analysis_after_a_formula_is_right_after_one_edit() {
        edit_matches_fresh(in_formula_out);
    }

    /// Analysis, formula, analysis, formula: all right after one edit, and undone in one step.
    #[test]
    fn a_long_chain_of_analyses_and_formulas_is_right_after_one_edit() {
        edit_matches_fresh(long_chain);
    }

    /// A Manual analysis in the chain waits: the formula that reads it keeps the values it has.
    #[test]
    fn a_manual_analysis_leaves_the_formula_that_reads_it_as_it_was() {
        let (mut p, ids) = in_out_formula(1.0);
        let (y, o, f) = (ids[0], ids[1], ids[2]);
        let link = p.analysis_link_of(o).unwrap();
        p.analysis_links[link].mode = RecalcMode::Manual;
        let mut d = Document::new(p);
        let before = numbers(&d, &[o, f]);
        set(&mut d, y, 0, "100");
        assert!(same_numbers(&numbers(&d, &[o, f]), &before), "a pending analysis keeps its values");
        let state = d.project().column(o).unwrap().analysis.unwrap().state;
        assert_eq!(state, FormulaState::Pending);
    }

    /// An analysis that reads a formula that reads the analysis itself: it runs once for an edit and the circle ends.
    #[test]
    fn a_circle_through_an_analysis_and_a_formula_ends() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let y = input(&mut p, b, 1.0);
        let at_y = at(&p, y);
        let f = calculated(&mut p, b, &at_y);
        let o = smooth_of(&mut p, f, RecalcMode::Auto);
        p.set_column_values_with(f, &format!("{}+{}", at(&p, o), at(&p, y)), None, RecalcMode::Auto).unwrap();
        let mut d = Document::new(p);
        let before = numbers(&d, &[y, f, o]);
        let l = link_index(&d, o);
        clear_runs();
        set(&mut d, y, 0, "100");
        assert_eq!(runs_of(l), 1, "the analysis of the circle runs once for one edit");
        set(&mut d, y, 1, "50");
        assert_eq!(runs_of(l), 2, "and once for the next");
        d.undo();
        d.undo();
        assert!(same_numbers(&numbers(&d, &[y, f, o]), &before), "undo restores the circle");
    }

    /// A project without links or cell formulas makes no round over its calculated columns after an edit.
    #[test]
    fn a_project_without_links_does_no_extra_round() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let y = input(&mut p, b, 1.0);
        for k in 0..200 {
            let at_y = at(&p, y);
            calculated(&mut p, b, &format!("{at}+{k}", at = at_y));
        }
        let mut d = Document::new(p);
        CALCULATIONS.with(|c| c.set(0));
        set(&mut d, y, 0, "100");
        assert_eq!(CALCULATIONS.with(|c| c.get()), 0);
        assert_eq!(
            d.project().numeric(d.project().workbooks().next().unwrap().sheets[0].columns[200].id).unwrap()[0],
            100.0 + 199.0
        );
    }

    /// The index of the analysis link that makes `c`.
    fn link_index(d: &Document, c: ColumnId) -> usize {
        d.project().analysis_link_of(c).unwrap()
    }

    /// How many times the link `index` ran since the log was cleared.
    fn runs_of(index: usize) -> usize {
        crate::analysis_link::RUNS.with(|r| r.borrow().iter().filter(|i| **i == index).count())
    }

    fn clear_runs() {
        crate::analysis_link::RUNS.with(|r| r.borrow_mut().clear());
    }

    /// Input, run, run, and a formula that reads both results: the second run runs once for one edit.
    #[test]
    fn a_run_behind_a_run_runs_once_per_edit() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let y = input(&mut p, b, 1.0);
        let o1 = smooth_of(&mut p, y, RecalcMode::Auto);
        let o2 = smooth_of(&mut p, o1, RecalcMode::Auto);
        let at_o1 = at(&p, o1);
        let at_o2 = at(&p, o2);
        calculated(&mut p, b, &format!("{at_o2}+1"));
        calculated(&mut p, b, &format!("{at_o1}+1"));
        let mut d = Document::new(p);
        let (l1, l2) = (link_index(&d, o1), link_index(&d, o2));
        clear_runs();
        set(&mut d, y, 0, "100");
        assert_eq!((runs_of(l1), runs_of(l2)), (1, 1), "each run of the chain runs once");
    }

    /// A run that reads a result of a circle of formula and run: the run runs once per edit, whatever the other
    /// links of the project are.
    #[test]
    fn a_circle_through_a_formula_and_a_run_runs_once_per_edit() {
        for extra in [0, 10] {
            let mut p = Project::new();
            let b = p.add_workbook("");
            let y = input(&mut p, b, 1.0);
            for _ in 0..extra {
                let u = input(&mut p, b, 2.0);
                smooth_of(&mut p, u, RecalcMode::Auto);
            }
            let at_y = at(&p, y);
            let f = calculated(&mut p, b, &at_y);
            let o = smooth_of(&mut p, f, RecalcMode::Auto);
            p.set_column_values_with(f, &format!("{}+{}", at(&p, o), at(&p, y)), None, RecalcMode::Auto).unwrap();
            let mut d = Document::new(p);
            let l = link_index(&d, o);
            clear_runs();
            set(&mut d, y, 0, "100");
            assert_eq!(runs_of(l), 1, "{extra} other links");
        }
    }

    /// A circle of a column formula and two runs, one of which writes over the input of the edit: the edited value
    /// stays, the other run takes it, whatever the other links of the project are.
    #[test]
    fn a_run_that_writes_over_a_column_of_a_circle_keeps_it() {
        use crate::analysis::{ColumnMathSpec, CurveOperand};
        for extra in [0, 10] {
            let mut p = Project::new();
            let b = p.add_workbook("");
            let data = column(&mut p, b, &[1.0, 2.0, 3.0]);
            let e = column(&mut p, b, &[0.0, 0.0, 0.0]);
            let c = column(&mut p, b, &[0.0, 0.0, 0.0]);
            let math = |from: ColumnId, add: f64| {
                let spec = ColumnMathSpec { op: argos_calc::CurveOp::Add, operand: CurveOperand::Constant(add) };
                Request { columns: vec![from], rows: RowRange::All, tool: Tool::ColumnMath(spec) }
            };
            p.analyze_linked(&math(data, 10.0), &OutputTarget::Existing(vec![c]), RecalcMode::Auto).unwrap();
            p.analyze_linked(&math(e, 10.0), &OutputTarget::Existing(vec![data]), RecalcMode::Auto).unwrap();
            p.set_column_values_with(e, &at(&p, c), None, RecalcMode::Auto).unwrap();
            for _ in 0..extra {
                let u = column(&mut p, b, &[1.0, 2.0, 3.0]);
                smooth_of(&mut p, u, RecalcMode::Auto);
            }
            assert_eq!(p.analysis_links.len(), 2 + extra);
            let mut d = Document::new(p);
            set(&mut d, data, 0, "5");
            let got = |d: &Document, c: ColumnId| d.project().numeric(c).unwrap()[0];
            assert_eq!((got(&d, data), got(&d, c)), (5.0, 15.0), "{extra} other links: the edited input stays");
            assert_eq!(got(&d, e), 15.0, "{extra} other links");
        }
    }

    /// A calculated column that reads the comment of a normalized result follows the reference cell.
    #[test]
    fn a_formula_that_reads_the_comment_of_a_result_follows_it_after_one_edit() {
        use crate::analysis::NormalizeRef;
        let mut p = Project::new();
        let b = p.add_workbook("");
        let ramp = column(&mut p, b, &[0.0, 1.0, 2.0, 3.0]);
        let reference = column(&mut p, b, &[2.0, 4.0, 6.0, 8.0]);
        let tool = Tool::NormalizeRef(NormalizeRef::Cell { column: reference, row: 1 });
        let request = Request { columns: vec![ramp], rows: RowRange::All, tool };
        let d_col = p.analyze_linked(&request, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap().new_columns[0];
        let formula = format!("{}[C]$", at(&p, d_col));
        let f = calculated(&mut p, b, &formula);
        let mut d = Document::new(p);
        set(&mut d, reference, 1, "8");
        let comment = d.project().column(d_col).unwrap().comments.clone();
        assert!(comment.contains("= 8"), "the result takes the new comment: {comment}");
        let text = d.project().column(f).unwrap().cell_text(0);
        assert!(text.contains("= 8"), "the formula reads the new comment: {text}");
    }

    /// A calculated column with the values of `c`.
    fn same_as(p: &mut Project, b: WindowId, c: ColumnId) -> ColumnId {
        let formula = at(p, c);
        calculated(p, b, &formula)
    }

    /// A run of simple column math: `from` + `other` beside `from`.
    fn plus(p: &mut Project, from: ColumnId, other: crate::analysis::CurveOperand) -> ColumnId {
        let spec = crate::analysis::ColumnMathSpec { op: argos_calc::CurveOp::Add, operand: other };
        let request = Request { columns: vec![from], rows: RowRange::All, tool: Tool::ColumnMath(spec) };
        p.analyze_linked(&request, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap().new_columns[0]
    }

    /// A circle of a formula and a run, where the formula also reads the result of a run outside the circle: the run
    /// of the circle runs once, and with the new result of the outer run, in either stored order.
    #[test]
    fn a_circle_waits_for_a_run_outside_it_that_its_formula_reads() {
        for reversed in [false, true] {
            let mut p = Project::new();
            let b = p.add_workbook("");
            let y = input(&mut p, b, 1.0);
            let q = smooth_of(&mut p, y, RecalcMode::Auto);
            let f = same_as(&mut p, b, y);
            let o = smooth_of(&mut p, f, RecalcMode::Auto);
            let formula = format!("{}+{}+{}", at(&p, o), at(&p, y), at(&p, q));
            p.set_column_values_with(f, &formula, None, RecalcMode::Auto).unwrap();
            if reversed {
                p.analysis_links.reverse();
            }
            let mut d = Document::new(p);
            let start = numbers(&d, &[y, q, f, o]);
            let l = link_index(&d, o);
            clear_runs();
            set(&mut d, y, 0, "100");
            assert_eq!(runs_of(l), 1, "reversed: {reversed}");
            // What the run read: the new input and the new outer result, and its own result from before the edit.
            let now = numbers(&d, &[y, q]);
            let read: Vec<f64> = (0..20).map(|r| start[3][r] + now[0][r] + now[1][r]).collect();
            let mut fresh = Project::new();
            let fb = fresh.add_workbook("");
            let c = column(&mut fresh, fb, &read);
            let want = smooth_of(&mut fresh, c, RecalcMode::Auto);
            let want = fresh.numeric(want).unwrap().to_vec();
            assert!(same_numbers(&numbers(&d, &[o]), &[want]), "reversed: {reversed}");
            d.undo();
            assert!(same_numbers(&numbers(&d, &[y, q, f, o]), &start), "undo");
        }
    }

    /// A run in a circle that reads, beside the formula of the circle, a formula of an outer result: both are new
    /// when it runs. The way from the outer result may be longer, and go through cells; a cell formula elsewhere
    /// in the project changes nothing.
    #[test]
    fn a_circle_waits_for_a_formula_of_an_outer_result() {
        use crate::analysis::CurveOperand;
        for (way, cell) in
            [(0, false), (0, true), (1, false), (1, true), (2, true), (3, true), (4, true), (5, true), (6, true)]
        {
            let mut p = Project::new();
            let b = p.add_workbook("");
            let y = column(&mut p, b, &[1.0]);
            let mut o1 = plus(&mut p, y, CurveOperand::Constant(10.0));
            match way {
                // Another formula and another run.
                1 => {
                    let between = same_as(&mut p, b, o1);
                    o1 = plus(&mut p, between, CurveOperand::Constant(0.0));
                }
                // A linked cell.
                2 => {
                    let between = column(&mut p, b, &[11.0]);
                    link(&mut p, (between, 0), (o1, 0));
                    o1 = between;
                }
                // A formula, a cell that takes its value, and the formula that the run reads.
                3 => {
                    let first = same_as(&mut p, b, o1);
                    let between = column(&mut p, b, &[11.0]);
                    link(&mut p, (between, 0), (first, 0));
                    o1 = between;
                }
                // A cell formula of the input and a cell that takes its value; then the same two again.
                4 | 5 => {
                    let mut from = "A1+10".to_string();
                    for _ in 3..way {
                        let first = column(&mut p, b, &[11.0]);
                        p.set_cell_formula(first, 0, &from).unwrap();
                        o1 = column(&mut p, b, &[11.0]);
                        link(&mut p, (o1, 0), (first, 0));
                        from = format!("{}1", p.column(o1).unwrap().short_name);
                    }
                }
                // Many cell formulas, each of which reads one that was made later.
                6 => {
                    let chain: Vec<ColumnId> = (0..25).map(|_| column(&mut p, b, &[11.0])).collect();
                    for k in 0..25 {
                        let next = chain.get(k + 1).map(|c| format!("{}1", p.column(*c).unwrap().short_name));
                        p.set_cell_formula(chain[k], 0, &next.unwrap_or("A1+10".into())).unwrap();
                    }
                    o1 = chain[0];
                }
                _ => {}
            }
            let g = same_as(&mut p, b, o1);
            let f = same_as(&mut p, b, y);
            let o = plus(&mut p, f, CurveOperand::Reference(g));
            p.set_column_values_with(f, &format!("{}+0*{}", at(&p, y), at(&p, o)), None, RecalcMode::Auto).unwrap();
            if cell {
                let other = column(&mut p, b, &[0.0]);
                p.set_cell_formula(other, 0, "1+1").unwrap();
            }
            let mut d = Document::new(p);
            assert_eq!(numbers(&d, &[o]), [[12.0]], "way {way}, cell formula {cell}");
            let l = link_index(&d, o);
            clear_runs();
            set(&mut d, y, 0, "5");
            assert_eq!(numbers(&d, &[g, f, o]), [[15.0], [5.0], [20.0]], "way {way}, cell formula {cell}");
            assert_eq!(runs_of(l), 1, "way {way}, cell formula {cell}");
            // An outer result that the edit leaves as it is gives nothing to wait for in vain.
            touch(&mut d);
            assert_eq!(runs_of(l), 1);
            d.undo();
            d.undo();
            assert_eq!(numbers(&d, &[g, f, o]), [[11.0], [1.0], [12.0]], "undo");
        }
    }

    /// The new value of the input goes through a cell formula that is itself in the circle, and a linked cell takes it
    /// from there: the run waits for that too.
    #[test]
    fn a_circle_waits_for_an_input_that_comes_through_a_cell_of_the_circle() {
        use crate::analysis::CurveOperand;
        let mut p = Project::new();
        let b = p.add_workbook("");
        let y = column(&mut p, b, &[1.0]);
        let q = column(&mut p, b, &[11.0]);
        let m = column(&mut p, b, &[11.0]);
        link(&mut p, (m, 0), (q, 0));
        let f = same_as(&mut p, b, y);
        let o = plus(&mut p, f, CurveOperand::Reference(m));
        p.set_column_values_with(f, &format!("{}+0*{}", at(&p, y), at(&p, o)), None, RecalcMode::Auto).unwrap();
        let formula = format!("A1+10+0*{}1", p.column(o).unwrap().short_name);
        p.set_cell_formula(q, 0, &formula).unwrap();
        let mut d = Document::new(p);
        let l = link_index(&d, o);
        clear_runs();
        set(&mut d, y, 0, "5");
        assert_eq!(numbers(&d, &[q, m, f, o]), [[15.0], [15.0], [5.0], [20.0]]);
        assert_eq!(runs_of(l), 1);
    }

    /// The formula that the circle waits for keeps its value: the run of the circle still takes the edit.
    #[test]
    fn a_circle_runs_when_the_outer_result_changes_nothing() {
        use crate::analysis::CurveOperand;
        let mut p = Project::new();
        let b = p.add_workbook("");
        let y = column(&mut p, b, &[1.0]);
        let o1 = plus(&mut p, y, CurveOperand::Constant(10.0));
        let f = same_as(&mut p, b, y);
        let o = plus(&mut p, f, CurveOperand::Constant(1.0));
        let formula = format!("{}+0*{}+0*{}", at(&p, y), at(&p, o), at(&p, o1));
        p.set_column_values_with(f, &formula, None, RecalcMode::Auto).unwrap();
        let mut d = Document::new(p);
        set(&mut d, y, 0, "5");
        assert_eq!(numbers(&d, &[f, o]), [[5.0], [6.0]]);
    }
}
