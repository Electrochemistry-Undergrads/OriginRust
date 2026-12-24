//! The values of linked cells and formula cells worked out cell by cell, each after the cells it reads, whatever
//! order they were made in and however long the way is (T821). [`Project::follow_edit`] needs it where going round
//! over the whole project does not end soon: a chain that comes back to the same columns row after row (a running
//! total made of links to the row above), and a circle, which it finds exactly.
//!
//! A cell of a calculated column is worked out here only to know what the cells after it get; the column itself is
//! calculated by `formula.rs` as always. The result of an analysis is taken as it stands.

use crate::cell_formula::Moment;
use crate::cell_links::{CellSet, Value, converted, read};
use crate::column::{Column, FormulaState, RecalcMode};
use crate::formula::{SheetHost, column_expr};
use crate::ids::ColumnId;
use crate::project::Project;
use argos_expr::{ColumnLabel, ColumnRef, CompiledValues, Expr, Host};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

pub(crate) struct Solution {
    /// The value of every linked cell and formula cell.
    pub values: Vec<(ColumnId, usize, Value)>,
    /// The linked cells and formula cells that read themselves, also through others. They keep their values.
    pub circles: CellSet,
    /// False when a circle may be none: it goes through an analysis or through a function such as the running sum,
    /// whose value in a row need not depend on every cell it is given.
    pub sure: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Node {
    Cell(ColumnId, usize),
    /// A recalculating analysis: it reads its source columns and stands for its results.
    Analysis(usize),
}

/// What the cells of the project get their values from.
struct Cells<'a> {
    columns: HashMap<ColumnId, &'a Column>,
    links: HashMap<(ColumnId, usize), (ColumnId, usize)>,
    /// The program of a formula cell.
    formulas: HashMap<(ColumnId, usize), usize>,
    /// The program of a calculated column, and the rows it fills.
    calculated: HashMap<ColumnId, (usize, Range<usize>)>,
    /// The linked and formula rows of a column.
    rows: HashMap<ColumnId, Vec<usize>>,
    analyses: HashMap<ColumnId, usize>,
    /// The nodes that have their value.
    done: RefCell<HashMap<Node, Option<Value>>>,
    /// What the last evaluation read and did not have.
    needed: RefCell<Vec<Node>>,
}

impl Cells<'_> {
    fn is_worked_out(&self, c: ColumnId, row: usize) -> bool {
        self.links.contains_key(&(c, row))
            || self.formulas.contains_key(&(c, row))
            || self.calculated.get(&c).is_some_and(|(_, rows)| rows.contains(&row))
    }

    /// Whether some cells of the column are worked out here or wait for an analysis.
    fn has_nodes(&self, c: ColumnId) -> bool {
        self.rows.contains_key(&c) || self.calculated.contains_key(&c) || self.analyses.contains_key(&c)
    }

    /// The value of a cell that is worked out here (missing as long as it is not); `None` for one that has its value
    /// in the column.
    fn value(&self, c: ColumnId, row: usize) -> Option<Value> {
        if let Some(Some(v)) = self.done.borrow().get(&Node::Cell(c, row)) {
            return Some(v.clone());
        }
        if self.is_worked_out(c, row) {
            self.needed.borrow_mut().push(Node::Cell(c, row));
            return Some(Value::Number(f64::NAN));
        }
        if let Some(i) = self.analyses.get(&c)
            && !self.done.borrow().contains_key(&Node::Analysis(*i))
        {
            self.needed.borrow_mut().push(Node::Analysis(*i));
        }
        None
    }

    fn missing(&self) -> bool {
        !self.needed.borrow().is_empty()
    }
}

/// A sheet as its formulas see it, with the values worked out so far.
struct Live<'c, 'a> {
    sheet: SheetHost<'a>,
    cells: &'c Cells<'a>,
}

impl Live<'_, '_> {
    fn number(&self, c: &Column, row: usize) -> Option<f64> {
        if c.active_mask().is_some_and(|m| m.contains(&row)) {
            return (row < c.len()).then_some(f64::NAN);
        }
        match self.cells.value(c.id, row) {
            Some(Value::Number(x)) => Some(x),
            Some(Value::Text(_)) => Some(f64::NAN),
            None => match c.numeric() {
                Some(v) => v.get(row).copied(),
                None => (row < c.len()).then_some(f64::NAN),
            },
        }
    }
}

impl Host for Live<'_, '_> {
    fn variable(&self, name: &str) -> Option<f64> {
        let named = self.sheet.book.and_then(|b| b.named_cell(name)).filter(|n| !n.is_range() && !n.is_block());
        if !name.eq_ignore_ascii_case("j")
            && let Some(n) = named
            && let Some(v) = self.cells.value(n.column, n.row)
        {
            return Some(if let Value::Number(x) = v { x } else { f64::NAN });
        }
        self.sheet.variable(name)
    }

    fn cell(&self, col: &ColumnRef, row: usize) -> Option<f64> {
        self.number(self.sheet.find(col)?, row)
    }

    fn text_cell(&self, col: &ColumnRef, row: usize) -> Option<String> {
        match self.cells.value(self.sheet.find(col)?.id, row) {
            Some(Value::Text(t)) => Some(t),
            Some(Value::Number(_)) => None,
            None => self.sheet.text_cell(col, row),
        }
    }

    fn formatted_numeric_cell(&self, col: &ColumnRef, row: usize) -> Option<String> {
        let c = self.sheet.find(col)?;
        match self.cells.value(c.id, row) {
            Some(Value::Number(x)) if !x.is_nan() => {
                (c.format != crate::format::NumberFormat::General).then(|| c.format.format(x))
            }
            Some(_) => Some("--".into()),
            None => self.sheet.formatted_numeric_cell(col, row),
        }
    }

    fn column_data(&self, col: &ColumnRef) -> Option<&[f64]> {
        if self.cells.has_nodes(self.sheet.find(col)?.id) { None } else { self.sheet.column_data(col) }
    }

    fn has_column(&self, col: &ColumnRef) -> bool {
        self.sheet.has_column(col)
    }

    fn names_column(&self, name: &str) -> bool {
        self.sheet.names_column(name)
    }

    fn column_len(&self, col: &ColumnRef) -> usize {
        self.sheet.column_len(col)
    }

    fn column_has_text(&self, col: &ColumnRef) -> bool {
        self.sheet.column_has_text(col)
    }

    fn column_label(&self, col: &ColumnRef, label: ColumnLabel) -> Option<String> {
        self.sheet.column_label(col, label)
    }

    fn column_parameter(&self, col: &ColumnRef, name: &str) -> Option<String> {
        self.sheet.column_parameter(col, name)
    }

    fn named_range(&self, name: &str) -> Option<(ColumnRef, usize, usize)> {
        self.sheet.named_range(name)
    }

    fn named_block(&self, name: &str) -> Option<(Vec<ColumnRef>, usize, usize)> {
        self.sheet.named_block(name)
    }

    fn now(&self) -> f64 {
        self.sheet.now()
    }
}

struct Program<'c, 'a> {
    expr: Expr,
    host: Live<'c, 'a>,
    /// See [`Solution::sure`]. Such a function also keeps the column it has read, so a run that missed a value must
    /// not be used again.
    keeps: bool,
}

/// Works out the linked cells and formula cells of `project`, but those of the cells `still`; the cells of a circle
/// get the values they have in `start`. Without `columns` only the formula cells, with the rest of the project as it
/// stands.
pub(crate) fn solve(project: &Project, start: &Project, still: &CellSet, moment: Moment, columns: bool) -> Solution {
    let mut cells = Cells {
        columns: project.columns_by_id(),
        links: HashMap::new(),
        formulas: HashMap::new(),
        calculated: HashMap::new(),
        rows: HashMap::new(),
        analyses: HashMap::new(),
        done: RefCell::default(),
        needed: RefCell::default(),
    };
    let mut exprs: Vec<(ColumnId, Option<Expr>)> = Vec::new();
    let mut roots = Vec::new();
    if columns {
        for l in project.sheets().flat_map(|s| &s.cell_links) {
            let at = (l.column, l.row);
            let there = cells.columns.contains_key(&l.column) && cells.columns.contains_key(&l.source);
            if there && !still.contains(&at) && cells.links.insert(at, (l.source, l.source_row)).is_none() {
                roots.push(at);
            }
        }
        for (id, c) in &cells.columns {
            if c.is_locked()
                && c.recalc == RecalcMode::Auto
                && c.formula_state == FormulaState::Current
                && let Ok(expr) = column_expr(c)
            {
                let rows = c.formula_rows.clone().unwrap_or(0..c.len());
                cells.calculated.insert(*id, (exprs.len(), rows));
                exprs.push((*id, Some(expr)));
            }
        }
        for (i, a) in project.analysis_links.iter().enumerate().filter(|(_, a)| a.mode == RecalcMode::Auto) {
            cells.analyses.extend(a.outputs.iter().map(|c| (*c, i)));
        }
    }
    for (column, row, expr) in project.readable_formulas(still) {
        // A formula goes over a link in the same cell, as in a round of the document.
        if cells.formulas.insert((column, row), exprs.len()).is_none() && !cells.links.contains_key(&(column, row)) {
            roots.push((column, row));
        }
        exprs.push((column, expr));
    }
    for (c, row) in &roots {
        cells.rows.entry(*c).or_default().push(*row);
    }

    let cells = &cells;
    let programs: Vec<Option<Program>> = exprs
        .into_iter()
        .map(|(column, expr)| {
            let expr = expr?;
            let sheet = SheetHost::of_cell(project, column, moment.now)?;
            Some(Program { keeps: expr.has_column_functions(), expr, host: Live { sheet, cells } })
        })
        .collect();
    let mut compiled: Vec<Option<CompiledValues>> = programs.iter().map(|_| None).collect();
    // The value of program `k` in a row: `None` when it cannot run. What it needs first is in `cells.needed`.
    let mut run = |k: usize, row: usize| -> Option<Value> {
        let p = programs[k].as_ref()?;
        if compiled[k].is_none() {
            compiled[k] = Some(p.expr.compile_values(&p.host, moment.seed).ok()?);
            if cells.missing() {
                compiled[k] = None;
                return None;
            }
        }
        let v = compiled[k].as_ref()?.eval_row(row);
        if p.keeps && cells.missing() {
            compiled[k] = None;
        }
        Some(v.into())
    };
    let keeps = |k: usize| programs[k].as_ref().is_some_and(|p| p.keeps);

    let mut circles = CellSet::new();
    let mut sure = true;
    let mut stack = Vec::new();
    // The nodes on the way from the first to the one in work, with their places on the stack.
    let mut open: HashMap<Node, usize> = HashMap::new();
    for (c, row) in &roots {
        stack.push(Node::Cell(*c, *row));
        while let Some(node) = stack.last().copied() {
            if cells.done.borrow().contains_key(&node) {
                stack.pop();
                continue;
            }
            open.entry(node).or_insert(stack.len() - 1);
            let value = match node {
                Node::Cell(c, row) => Some({
                    let column = cells.columns[&c];
                    if let Some(k) = cells.formulas.get(&(c, row)) {
                        converted(column, run(*k, 0).unwrap_or(Value::Number(f64::NAN)))
                    } else if let Some((source, at)) = cells.links.get(&(c, row)) {
                        let v = cells.value(*source, *at).unwrap_or_else(|| read(cells.columns[source], *at));
                        converted(column, v)
                    } else {
                        match run(cells.calculated[&c].0, row) {
                            Some(Value::Text(t)) if t.is_empty() => Value::Number(f64::NAN),
                            Some(v) => v,
                            None => read(column, row),
                        }
                    }
                }),
                Node::Analysis(i) => {
                    let sources: HashSet<ColumnId> = project.link_sources(i).into_iter().collect();
                    for c in sources {
                        let calculated = cells.calculated.get(&c).map_or(0..0, |(_, rows)| rows.clone());
                        for row in calculated.chain(cells.rows.get(&c).into_iter().flatten().copied()) {
                            cells.value(c, row);
                        }
                        cells.value(c, usize::MAX);
                    }
                    None
                }
            };
            let needed = std::mem::take(&mut *cells.needed.borrow_mut());
            if needed.is_empty() {
                cells.done.borrow_mut().insert(node, value);
                open.remove(&node);
                stack.pop();
                continue;
            }
            let Some(from) = needed.iter().find_map(|n| open.get(n).copied()) else {
                stack.extend(needed);
                continue;
            };
            // A circle: the links and formulas on it copy nothing, and the rest goes on from their values.
            let mut done = cells.done.borrow_mut();
            let mut round = Vec::new();
            for (k, n) in stack.iter().enumerate().skip(from) {
                if open.get(n) == Some(&k) {
                    round.push(*n);
                }
            }
            stack.truncate(from);
            let mut cut = false;
            for n in &round {
                open.remove(n);
                match n {
                    Node::Analysis(_) => sure = false,
                    Node::Cell(c, row) => {
                        let at = (*c, *row);
                        let program = cells.formulas.get(&at).or(cells.calculated.get(c).map(|(k, _)| k));
                        let linked = cells.links.contains_key(&at) && !cells.formulas.contains_key(&at);
                        sure &= linked || !program.is_some_and(|k| keeps(*k));
                        if linked || cells.formulas.contains_key(&at) {
                            let old = start.column(*c).unwrap_or(cells.columns[c]);
                            done.insert(*n, Some(read(old, *row)));
                            circles.insert(at);
                            cut = true;
                        }
                    }
                }
            }
            if !cut {
                // Calculated columns and analyses alone: they stand as they are.
                for n in round {
                    let value = match n {
                        Node::Cell(c, row) => Some(read(cells.columns[&c], row)),
                        Node::Analysis(_) => None,
                    };
                    done.insert(n, value);
                }
            }
        }
    }
    let mut done = cells.done.borrow_mut();
    let values = roots.into_iter().filter_map(|(c, row)| Some((c, row, done.remove(&Node::Cell(c, row))??))).collect();
    drop(done);
    Solution { values, circles, sure }
}
