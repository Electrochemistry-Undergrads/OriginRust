//! What follows an edit: calculated columns, mirrors, linked cells, cell formulas and analyses take the new values,
//! all inside the undo step of the edit (T615, T211, T448, T821).
//!
//! They read one another in any order, so a round over all of them is repeated until a round changes no cell. A
//! round works out every calculated column after those it reads and every chain of linked cells from its first
//! source, so one or two rounds are the rule, and a project without links and cell formulas has none to repeat.
//! After a few rounds `solve.rs` works out the cells one by one, which also finds the circles; their cells keep the
//! values they had when the edit was made.

use crate::cell_formula::Moment;
use crate::cell_links::CellSet;
use crate::project::Project;
use crate::row_moves::Moves;

/// The rounds before the cells are worked out one by one.
const FEW: usize = 5;

impl Project {
    /// Brings everything that is calculated up to date after an edit that turned `before` into `self`.
    /// [`crate::Document`] does it for every edit; a program that changes a project without a document calls it
    /// itself. Returns how many cell links ended because their source is gone.
    pub fn follow_edit(&mut self, before: &Project) -> usize {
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
            self.recalculate_since(before);
            self.update_analysis_links(before);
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
            if again == 8 {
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
        let calculated = self.sheets().flat_map(|s| &s.columns).filter(|c| c.is_locked()).map(|c| c.len());
        // Every round brings at least one more cell of a chain to its value, so after as many rounds there is a
        // circle, or a value that is another one each time. No more than a second or so is spent on that.
        let affordable = 10_000_000 / (cells + calculated.sum::<usize>() + 1);
        let affordable = if self.analysis_links.is_empty() { affordable } else { affordable.min(50) };
        let most = (cells + 2).min(affordable).max(2);
        // The project when its columns were last calculated.
        let mut seen: Option<Project> = None;
        let mut circles = CellSet::new();
        for round in 1.. {
            let mut changed = self.refresh_links_except(still);
            changed.extend(self.refresh_formulas_except(still, moment).0);
            if round > 1 && changed.is_empty() {
                break;
            }
            self.calculate(before, &mut seen);
            if round == most.min(FEW) {
                let way = crate::solve::solve(self, start, still, moment, true);
                if way.circles.is_empty() {
                    // The columns take these values before a link reads them again, or it would copy an old one back.
                    self.write_cells(way.values);
                    self.calculate(before, &mut seen);
                } else if way.sure {
                    return way.circles;
                }
                circles = way.circles;
            }
            if round >= most + FEW {
                return if circles.is_empty() { changed } else { circles };
            }
        }
        CellSet::new()
    }

    /// Calculated columns and analyses take what changed since the last time (`seen`), at first since `before`.
    fn calculate(&mut self, before: &Project, seen: &mut Option<Project>) {
        let since = seen.as_ref().unwrap_or(before);
        self.recalculate_since(since);
        let now = self.clone();
        self.update_analysis_links(since);
        *seen = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use crate::column::{ColumnData, Designation, RecalcMode, Storage};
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
            let mut d = Document::new(p);
            d.apply("follower", |p| link(p, (c[3], 0), (c[0], 0)));
            d.apply("circle", |p| make(p, b, &c));
            let state = |d: &Document| {
                let s = &d.project().workbook(b).unwrap().sheets[0];
                s.columns.iter().map(|c| c.numeric().unwrap().to_vec()).collect::<Vec<_>>()
            };
            let first = state(&d);
            assert!(first[0][0] <= 4.0, "{name}: {first:?}");
            for _ in 0..3 {
                touch(&mut d);
                assert_eq!(state(&d), first, "{name}");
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
}
