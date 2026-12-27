//! Evaluation: the [`Host`] trait, a ready-made host, and the compiled form of an expression.
//!
//! Evaluating against a host first *compiles* the parsed tree: variables are looked up once and
//! become constants, column references are resolved to a slice when the host can hand one out,
//! and constant sub-expressions are folded. The compiled tree is then run once per row without
//! any heap allocation (except for statistics over a moving row range on a host that cannot
//! lend column slices).

use crate::ast::{ColumnLabel, ColumnRef, Expr, Kind, Node, UnOp};
use crate::error::ExprError;
use crate::funcs::{self, Agg, BinOp, F1, F2, FnN, Func, NA, VecFn, apply_bin, max2, min2, truthy};
use crate::logic;
use crate::parser::{column_result, reads_whole_column};
use crate::stats_fn::{Check, ColumnFn, whole_in};
use crate::text::{self, StrFn, Value};
use std::cell::{Cell, OnceCell, RefCell};
use std::ops::Range;

/// Where an expression gets the values of variables and worksheet cells.
///
/// Only [`variable`](Host::variable) and [`cell`](Host::cell) are required. The other methods
/// have defaults and let a host be stricter (reject unknown columns) or faster (lend whole
/// columns as slices).
pub trait Host {
    /// The value of a named variable (a fit parameter, `x`, ...), or `None` if there is none.
    /// Names are matched exactly as typed in the formula. The value is read once per
    /// evaluation call, not once per row.
    fn variable(&self, name: &str) -> Option<f64>;

    /// Whether this variable may change while a [`Compiled`] form lives: it is then read at every evaluation (the x of a
    /// curve that is evaluated at many places for the same parameters). The default says no.
    fn varies(&self, _name: &str) -> bool {
        false
    }

    /// The value of a cell, with `row` counted from 0. `None` means "no such cell" (past the
    /// end of the column) and is treated as a missing value (NaN); a stored missing value
    /// should be returned as `Some(f64::NAN)`.
    fn cell(&self, col: &ColumnRef, row: usize) -> Option<f64>;

    /// Whether the column exists. If this returns `false`, evaluation fails with an
    /// "unknown column" error that points at the reference. The default accepts every column.
    fn has_column(&self, _col: &ColumnRef) -> bool {
        true
    }

    /// Whether a column is called `name` (its short name), so that an unknown variable of that
    /// name can say how to read the column (`col(A)`; T338: Origin 2016 has no bare column names
    /// either). The default knows no columns.
    fn names_column(&self, _name: &str) -> bool {
        false
    }

    /// The column's values as one slice, if the host stores them that way. This is the fast
    /// path for column formulas; return `None` to have [`cell`](Host::cell) called per value.
    fn column_data(&self, _col: &ColumnRef) -> Option<&[f64]> {
        None
    }

    /// Number of rows in the column. The default uses [`column_data`](Host::column_data) or
    /// counts rows until [`cell`](Host::cell) returns `None`.
    fn column_len(&self, col: &ColumnRef) -> usize {
        if let Some(d) = self.column_data(col) {
            return d.len();
        }
        let mut n = 0;
        while n < (1 << 31) && self.cell(col, n).is_some() {
            n += 1;
        }
        n
    }

    /// The values of these rows of a column, missing where there is no cell.
    fn cells(&self, col: &ColumnRef, rows: Range<usize>) -> Vec<f64> {
        rows.map(|r| self.cell(col, r).unwrap_or(NA)).collect()
    }

    /// Whether the host works out its cells in the order in which formulas read them. A formula that reads a cell
    /// whose value is not there yet is given up and evaluated again later; the functions of a column then stop at
    /// that cell and go on from there the next time, instead of reading the whole column again for every row.
    fn in_turn(&self) -> bool {
        false
    }

    /// For a host that works [in turn](Host::in_turn): the end of the rows from `rows.start` on that have their
    /// values, at most `rows.end`.
    fn ready(&self, _col: &ColumnRef, rows: Range<usize>) -> usize {
        rows.end
    }

    /// For a host that works [in turn](Host::in_turn): whether the evaluation has read a cell without a value.
    fn waits(&self) -> bool {
        false
    }

    /// The current date and time as a date number (days since the Julian epoch, 2440587 is
    /// 1970-01-01), for `now()` and `today()`. The default is the system clock in UTC; a host that
    /// knows the local time zone should override it.
    fn now(&self) -> f64 {
        funcs::system_now()
    }

    /// The text of the cell if it is a text cell (a text column, or a text cell of a Text &
    /// Numeric column); `None` for a number or a missing value. Numeric reads
    /// ([`cell`](Host::cell)) see a text cell as missing. The default has no text.
    fn text_cell(&self, _col: &ColumnRef, _row: usize) -> Option<String> {
        None
    }

    /// Whether the cell is masked, for `ismasked` (a masked cell reads as missing through [`cell`](Host::cell)).
    fn cell_masked(&self, _col: &ColumnRef, _row: usize) -> bool {
        false
    }

    /// Whether the column holds any text cell. Formulas that read such a column bare, as in
    /// `col(A)`, are evaluated with text values (see [`Expr::eval_values`]).
    fn column_has_text(&self, _col: &ColumnRef) -> bool {
        false
    }

    /// The text of a built-in column header. A host without metadata returns `None`, read as
    /// empty text (or missing in a numeric header read). Column existence is checked separately.
    fn column_label(&self, _col: &ColumnRef, _label: ColumnLabel) -> Option<String> {
        None
    }

    /// A user parameter row's text. `Some("")` means the row exists but this cell is empty;
    /// `None` means no such row. Known parameter names take precedence over index variables.
    /// A host may also resolve `D1`, `D2`, ... to its displayed user parameter row order.
    fn column_parameter(&self, _col: &ColumnRef, _name: &str) -> Option<String> {
        None
    }

    /// The numeric cell written in its column's display format, for `text(col(A))` without
    /// an explicit format. Return `None` to use the general number formatter. This does not
    /// expose text cells: numeric conversion still treats them as missing.
    fn formatted_numeric_cell(&self, _col: &ColumnRef, _row: usize) -> Option<String> {
        None
    }

    /// The 0-based row that [`Expr::eval`] evaluates. The variable `i` is this row plus one.
    fn row(&self) -> usize {
        0
    }

    /// A named range of cells (T400): the column and the first and last rows (1-based, inclusive) that `name`
    /// stands for, so that `mean(Name)` means `mean(col(A)[first:last])`. The default knows no ranges.
    fn named_range(&self, _name: &str) -> Option<(ColumnRef, usize, usize)> {
        None
    }

    /// A named block of several columns (T432): the columns, in order, and the first and last rows (1-based,
    /// inclusive), so that `mean(Name)` takes every cell of the block. The default knows no blocks.
    fn named_block(&self, _name: &str) -> Option<(Vec<ColumnRef>, usize, usize)> {
        None
    }

    /// Whether `^` and `pow()` work as in a fitting function, where `0^0` is 1, rather than as in a worksheet
    /// formula, where it is missing (T685). Origin compiles its fitting functions, and they give 1 (measured with
    /// `nlf_Weibull3` at `w2 = 1`). The default is the worksheet rule.
    fn fitting_power(&self) -> bool {
        false
    }

    /// Whether ordered comparisons (`<`, `<=`, `>`, `>=`) work as in a worksheet query condition, where a missing
    /// operand makes the comparison false, rather than as in a worksheet formula, where a missing value compares as
    /// -1.23456789e-300 (T685). Measured in Origin 2016's `wxt` (T687): `col(A)<2` and `col(B)>15 && col(A)>-5`
    /// leave out a row whose A is missing, `col(A)<2 || col(B)>15` keeps it. The default is the formula rule.
    fn query_comparisons(&self) -> bool {
        false
    }
}

/// A host built from plain data: named variables and columns that are borrowed slices.
///
/// Meant for fit functions (variables only), tests and simple callers. Variable names match
/// exactly; short column names match ignoring case, long names match exactly.
///
/// ```
/// use argos_expr::{Expr, SimpleHost};
/// let host = SimpleHost::new().var("A", 2.0).var("x", 3.0);
/// let e = Expr::parse("A * x^2").unwrap();
/// assert_eq!(e.eval(&host).unwrap(), 18.0);
/// ```
#[derive(Debug, Clone, Default)]
pub struct SimpleHost<'a> {
    vars: Vec<(String, f64)>,
    cols: Vec<(ColumnRef, &'a [f64])>,
    ranges: Vec<(String, ColumnRef, usize, usize)>,
    blocks: Vec<(String, Vec<ColumnRef>, usize, usize)>,
    row: usize,
}

impl<'a> SimpleHost<'a> {
    /// An empty host.
    pub fn new() -> Self {
        Self::default()
    }

    /// A host with the given variables.
    pub fn from_vars<S: AsRef<str>>(vars: impl IntoIterator<Item = (S, f64)>) -> Self {
        let mut h = Self::new();
        for (n, v) in vars {
            h.set_var(n.as_ref(), v);
        }
        h
    }

    /// Adds or replaces a variable.
    #[must_use]
    pub fn var(mut self, name: &str, value: f64) -> Self {
        self.set_var(name, value);
        self
    }

    /// Adds or replaces a variable in place (handy inside a fitting loop).
    pub fn set_var(&mut self, name: &str, value: f64) {
        if let Some(slot) = self.vars.iter_mut().find(|(n, _)| n == name) {
            slot.1 = value;
        } else {
            self.vars.push((name.to_string(), value));
        }
    }

    /// Adds a column under any kind of reference.
    #[must_use]
    pub fn column(mut self, col: ColumnRef, data: &'a [f64]) -> Self {
        self.cols.push((col, data));
        self
    }

    /// Adds a column that `col(name)` finds by its short name.
    #[must_use]
    pub fn short(self, name: &str, data: &'a [f64]) -> Self {
        self.column(ColumnRef::Short(name.to_string()), data)
    }

    /// Adds a column that `col("name")` finds by its long name.
    #[must_use]
    pub fn long(self, name: &str, data: &'a [f64]) -> Self {
        self.column(ColumnRef::Long(name.to_string()), data)
    }

    /// Adds a named range: `name` stands for rows `first..=last` (1-based) of `col` (T400).
    #[must_use]
    pub fn range(mut self, name: &str, col: ColumnRef, first: usize, last: usize) -> Self {
        self.ranges.push((name.to_string(), col, first, last));
        self
    }

    /// Adds a named block: `name` stands for rows `first..=last` (1-based) of the columns `cols` (T432).
    #[must_use]
    pub fn block(mut self, name: &str, cols: Vec<ColumnRef>, first: usize, last: usize) -> Self {
        self.blocks.push((name.to_string(), cols, first, last));
        self
    }

    /// Sets the 0-based row used by [`Expr::eval`].
    #[must_use]
    pub fn at_row(mut self, row: usize) -> Self {
        self.row = row;
        self
    }

    fn find(&self, col: &ColumnRef) -> Option<&'a [f64]> {
        self.cols.iter().find_map(|(k, d)| {
            let same = match (k, col) {
                (ColumnRef::Short(a), ColumnRef::Short(b)) => a.eq_ignore_ascii_case(b),
                (a, b) => a == b,
            };
            same.then_some(*d)
        })
    }
}

impl Host for SimpleHost<'_> {
    fn variable(&self, name: &str) -> Option<f64> {
        self.vars.iter().find(|(n, _)| n == name).map(|(_, v)| *v)
    }

    fn cell(&self, col: &ColumnRef, row: usize) -> Option<f64> {
        self.find(col)?.get(row).copied()
    }

    fn has_column(&self, col: &ColumnRef) -> bool {
        self.find(col).is_some()
    }

    fn column_data(&self, col: &ColumnRef) -> Option<&[f64]> {
        self.find(col)
    }

    fn row(&self) -> usize {
        self.row
    }

    fn named_range(&self, name: &str) -> Option<(ColumnRef, usize, usize)> {
        self.ranges.iter().find(|(n, ..)| n.eq_ignore_ascii_case(name)).map(|(_, c, a, b)| (c.clone(), *a, *b))
    }

    fn named_block(&self, name: &str) -> Option<(Vec<ColumnRef>, usize, usize)> {
        self.blocks.iter().find(|(n, ..)| n.eq_ignore_ascii_case(name)).map(|(_, c, a, b)| (c.clone(), *a, *b))
    }
}

enum Col<'h> {
    Slice(&'h [f64]),
    Cell(ColumnRef),
    /// The values of a calculation over columns, such as the `col(A)*2` of `total(col(A)*2)`.
    Owned(Vec<f64>),
    /// The same on a host that works in turn.
    Calc(Calc<'h>),
}

/// A calculation over columns whose rows are worked out one after another, as far as the cells they read have their
/// values.
struct Calc<'h> {
    cell: Box<C<'h>>,
    rows: usize,
    values: RefCell<Vec<f64>>,
}

impl Calc<'_> {
    /// Works out the rows up to `end`; false when one of them reads a cell without a value.
    fn fill(&self, host: &dyn Host, end: usize) -> bool {
        let mut values = self.values.borrow_mut();
        while values.len() < end {
            let v = ev(host, &self.cell, values.len());
            if host.waits() {
                return false;
            }
            values.push(v);
        }
        true
    }

    fn get(&self, host: &dyn Host, row: usize) -> f64 {
        if row >= self.rows {
            return NA;
        }
        let known = self.values.borrow().get(row).copied();
        known.unwrap_or_else(|| ev(host, &self.cell, row))
    }
}

impl Col<'_> {
    #[inline]
    fn get(&self, host: &dyn Host, row: usize) -> f64 {
        match self {
            Col::Slice(s) => s.get(row).copied().unwrap_or(NA),
            Col::Owned(v) => v.get(row).copied().unwrap_or(NA),
            Col::Calc(c) => c.get(host, row),
            Col::Cell(r) => host.cell(r, row).unwrap_or(NA),
        }
    }
}

impl Col<'_> {
    /// The length up to the last value that is not missing: Origin does not store trailing
    /// missing cells, so they are not rows.
    fn used_len(&self, host: &dyn Host) -> usize {
        // A calculation has one value per row it ran over, missing or not.
        if matches!(self, Col::Owned(_) | Col::Calc(_)) {
            return self.len(host);
        }
        let mut n = self.len(host);
        while n > 0 && self.get(host, n - 1).is_nan() {
            n -= 1;
        }
        n
    }

    fn len(&self, host: &dyn Host) -> usize {
        match self {
            Col::Slice(s) => s.len(),
            Col::Owned(v) => v.len(),
            Col::Calc(c) => c.rows,
            Col::Cell(r) => host.column_len(r),
        }
    }

    /// Rows `lo..=hi` (1-based, already clamped) as a vector.
    fn rows(&self, host: &dyn Host, lo: usize, hi: usize) -> Vec<f64> {
        if lo > hi {
            return Vec::new();
        }
        match self {
            Col::Slice(s) => s[lo - 1..hi].to_vec(),
            Col::Owned(v) => v[lo - 1..hi].to_vec(),
            Col::Calc(c) => c.values.borrow()[lo - 1..hi].to_vec(),
            Col::Cell(r) => host.cells(r, lo - 1..hi),
        }
    }

    /// Whether the 0-based `rows` have their values, for a host that works in turn. `done` is where the last call
    /// stopped. The first row without a value is read, which tells the host what is needed. A calculation has its
    /// values itself.
    fn all_ready(&self, host: &dyn Host, rows: Range<usize>, done: &Cell<usize>) -> bool {
        let r = match self {
            Col::Cell(r) => r,
            Col::Calc(c) => return c.fill(host, rows.end),
            _ => return true,
        };
        let start = rows.start.max(done.get());
        if start >= rows.end {
            return true;
        }
        let end = host.ready(r, start..rows.end);
        done.set(end);
        if end < rows.end {
            host.cell(r, end);
        }
        end >= rows.end
    }
}

/// What a function of a column has worked out so far, on a host that works in turn.
#[derive(Default)]
struct SoFar {
    done: Cell<usize>,
    sum: RefCell<(funcs::RunningSum, Vec<f64>)>,
    /// The whole column of a rank, or the one value of a statistic.
    all: OnceCell<Vec<f64>>,
}

/// The value of a column-in, column-out function in one row, on a host that works in turn: it reads only the cells
/// that the value depends on. `rows` are the 0-based rows it is given; with `so_far` they are the same for every row.
fn vector_in_turn(
    host: &dyn Host,
    (kind, n): (VecFn, f64),
    col: &Col<'_>,
    rows: Range<usize>,
    row: usize,
    so_far: Option<&SoFar>,
) -> f64 {
    let new = SoFar::default();
    let kept = so_far.unwrap_or(&new);
    let last = rows.len() - 1;
    let step = |k: usize| {
        let x = col.get(host, rows.start + k);
        funcs::finite(col.get(host, rows.start + k + 1) - x)
    };
    match kind {
        VecFn::Cumsum => {
            let mut sum = kept.sum.borrow_mut();
            let (running, values) = &mut *sum;
            if values.len() <= row {
                let rows = rows.start + values.len()..rows.start + row + 1;
                let done = Cell::new(rows.start);
                let all = col.all_ready(host, rows.clone(), &done);
                let end = match col {
                    _ if all => rows.end,
                    Col::Calc(c) => c.values.borrow().len().max(rows.start),
                    _ => done.get(),
                };
                values.extend(col.rows(host, rows.start + 1, end).into_iter().map(|v| running.add(v)));
            }
            values.get(row).copied().map_or(NA, funcs::finite)
        }
        // The paddings of `funcs::vec_fn`; the total of `n` 3 stands in the row after the last.
        VecFn::Diff if n == 0.0 || n == 1.0 => {
            if row < last {
                step(row)
            } else if n == 1.0 {
                0.0
            } else {
                NA
            }
        }
        VecFn::Diff if n == 2.0 || n == 3.0 || n == 4.0 => match row {
            0 if n == 4.0 => NA,
            0 => 0.0,
            _ if row <= last => step(row - 1),
            _ if !col.all_ready(host, rows.clone(), &kept.done) => NA,
            _ => funcs::vec_fn(kind, &col.rows(host, rows.start + 1, rows.end), n).get(row).copied().unwrap_or(NA),
        },
        VecFn::Diff => NA,
        VecFn::Shift => {
            let from = (!n.is_nan()).then(|| row as i64 - n.round().clamp(-4.0e15, 4.0e15) as i64);
            match from.and_then(|k| usize::try_from(k).ok()).filter(|k| *k < rows.len()) {
                Some(k) => funcs::finite(col.get(host, rows.start + k)),
                None => NA,
            }
        }
        VecFn::Rank => {
            if kept.all.get().is_none() && !col.all_ready(host, rows.clone(), &kept.done) {
                return NA;
            }
            let ranks = kept.all.get_or_init(|| funcs::vec_fn(kind, &col.rows(host, rows.start + 1, rows.end), n));
            ranks.get(row).copied().unwrap_or(NA)
        }
    }
}

enum C<'h> {
    /// The value of the first row, in every row.
    Once(Box<C<'h>>),
    Num(f64),
    /// A variable that the host changes between evaluations.
    Live(String),
    Row,
    Col(Col<'h>),
    Index(Col<'h>, Box<C<'h>>),
    Unary(UnOp, Box<C<'h>>),
    Bin(BinOp, Box<C<'h>>, Box<C<'h>>),
    Cond(Box<C<'h>>, Box<C<'h>>, Box<C<'h>>),
    IfNa(Box<C<'h>>, Box<C<'h>>),
    /// The value compared, the pairs of a value and its result, and the default.
    Switch(Box<C<'h>>, Vec<(C<'h>, C<'h>)>, Box<C<'h>>),
    U(F1, Box<C<'h>>),
    B(F2, Box<C<'h>>, Box<C<'h>>),
    MinMax(bool, Vec<C<'h>>),
    /// The number that the texts of the parts, one after another, read as (see [`date_argument`]).
    Joined(Vec<Piece<'h>>),
    Agg {
        kind: Agg,
        col: Col<'h>,
        range: Option<(Box<C<'h>>, Box<C<'h>>)>,
        /// The second argument of `count` and `median`.
        option: Option<Box<C<'h>>>,
        so_far: SoFar,
    },
    /// A function of whole columns (T808).
    Columns(Box<ColumnCall<'h>>),
    /// `lookup` with a match option.
    LookupWith(Box<C<'h>>, Option<ColumnRef>, Box<LookupWith<'h>>),
    /// A statistic over every cell of rows `first..=last` (1-based) of several columns: a named block (T432).
    AggBlock {
        kind: Agg,
        cols: Vec<Col<'h>>,
        first: usize,
        last: usize,
        /// By column, how far its cells had their values, and the statistic once all have, on a host that works in
        /// turn.
        so_far: (Vec<Cell<usize>>, OnceCell<f64>),
    },
    /// Column-in, column-out; `cache` holds the whole result when nothing depends on the row.
    Vector {
        kind: VecFn,
        col: Col<'h>,
        range: Option<(Box<C<'h>>, Box<C<'h>>)>,
        arg: Option<Box<C<'h>>>,
        cache: OnceCell<Vec<f64>>,
        so_far: SoFar,
    },
    N(FnN, Vec<C<'h>>),
    Rand {
        gauss: bool,
        state: Cell<u64>,
    },
    /// `lookup(x, ref, result)`. The column `x` reads bare when it holds text, whose cells are then compared as
    /// they are.
    Lookup(Box<C<'h>>, Option<ColumnRef>, Keys<'h>, Col<'h>),
    CellAt(Box<C<'h>>, Box<C<'h>>),
}

/// A call of a [`ColumnFn`]: its columns, its numbers and, for `countif` and the like, its condition.
struct ColumnCall<'h> {
    f: &'static ColumnFn,
    /// One value per row, else one number for every row.
    vector: bool,
    cols: Vec<ColumnArg<'h>>,
    numbers: Vec<C<'h>>,
    condition: Option<V<'h>>,
    /// An argument that depends on `i` and reads no column as a whole, with its place among the columns.
    by_row: Option<(usize, C<'h>)>,
    /// The results of the rows worked out so far, when the looked-up value of `by_row` is taken for many rows at once.
    looked: RefCell<Vec<f64>>,
    /// The column of the first argument when it is a plain column, for its text cells.
    texts: Option<ColumnRef>,
    /// The result when nothing depends on the row.
    cache: OnceCell<Vec<f64>>,
    /// Whether `by_row` reads cells.
    by_row_reads: bool,
    /// On a host that works in turn: by column, and last for the rows of the condition, how far the cells had their
    /// values, when the rows that are read are the same for every row.
    done: Vec<Cell<usize>>,
    /// On a host that works in turn: whether the condition holds at each sheet row (0 not worked out yet, 1 no, 2
    /// yes), so that a row's condition is worked out once, by [`column_ready`], and `read` uses that value.
    truth: RefCell<Vec<u8>>,
}

/// The reference column of a `lookup` with a match option.
struct LookupWith<'h> {
    keys: Col<'h>,
    key_ref: ColumnRef,
    result: Col<'h>,
    /// 0 the value or the nearest smaller, 1 the value or the nearest larger, 2 the value (for numbers the closest).
    option: u8,
    case: bool,
    /// How far the keys had their values, on a host that works in turn.
    done: Cell<usize>,
}

/// An expression bound to a host: variables and columns are resolved, ready to run row by row.
///
/// Create one with [`Expr::compile`]. It borrows the host, so the host's variable values are
/// fixed for as long as it lives.
pub struct Compiled<'h> {
    host: &'h dyn Host,
    root: C<'h>,
}

impl Compiled<'_> {
    /// Value for the 0-based `row` (the variable `i` is `row + 1`). Never fails: anything
    /// undefined comes out as NaN.
    pub fn eval_row(&self, row: usize) -> f64 {
        ev(self.host, &self.root, row)
    }
}

/// Like [`Compiled`], for a formula whose value may be text (see [`Expr::eval_values`]). Create one with
/// [`Expr::compile_values`].
pub struct CompiledValues<'h> {
    host: &'h dyn Host,
    root: V<'h>,
}

impl CompiledValues<'_> {
    /// Value for the 0-based `row`, as [`Expr::eval_values`] gives it.
    pub fn eval_row(&self, row: usize) -> Value {
        text::clip(ev_v(self.host, &self.root, row))
    }
}

impl Expr {
    fn bound_parameters(&self, host: &dyn Host) -> std::borrow::Cow<'_, Self> {
        // Fits evaluate once per point and iteration. Expressions without subscripts cannot
        // read labels, so keep their existing path without cloning a tree for each point.
        if self.source.contains('[') {
            std::borrow::Cow::Owned(self.resolve_parameters(host))
        } else {
            std::borrow::Cow::Borrowed(self)
        }
    }

    /// Resolves variables and columns against `host` and returns a form that is fast to
    /// evaluate repeatedly. Fails if a variable or column is unknown.
    pub fn compile<'h>(&self, host: &'h dyn Host) -> Result<Compiled<'h>, ExprError> {
        self.compile_seeded(host, funcs::system_seed())
    }

    /// Like [`compile`](Expr::compile), with the seed of the random numbers (`rnd()`, `grnd()`)
    /// fixed, so that the same seed gives the same numbers.
    pub fn compile_seeded<'h>(&self, host: &'h dyn Host, seed: u64) -> Result<Compiled<'h>, ExprError> {
        let seeds = Cell::new(seed);
        let resolved = self.bound_parameters(host);
        Ok(Compiled { host, root: build(host, &seeds, &resolved.root)? })
    }

    /// Evaluates the expression once, at the host's [`row`](Host::row).
    ///
    /// Division by zero, `sqrt` of a negative number and similar give NaN, not an error. Errors
    /// are only unknown variables or columns.
    pub fn eval(&self, host: &dyn Host) -> Result<f64, ExprError> {
        if is_dynamic(host, &self.root) {
            let seeds = Cell::new(funcs::system_seed());
            let resolved = self.bound_parameters(host);
            let v = build_v(host, &seeds, &resolved.root, true, false)?;
            return Ok(text::clip(ev_v(host, &v, host.row())).number());
        }
        Ok(self.compile(host)?.eval_row(host.row()))
    }

    /// Evaluates the expression for rows `0..n` (the column-formula case) and returns the
    /// values in row order. The expression is compiled once; the loop does no parsing and no
    /// per-row allocation.
    pub fn eval_rows(&self, host: &dyn Host, n: usize) -> Result<Vec<f64>, ExprError> {
        self.eval_rows_seeded(host, n, funcs::system_seed())
    }

    /// [`eval_rows`](Expr::eval_rows) with a fixed seed for `rnd()` and `grnd()`.
    ///
    /// A formula with text in it gives its numbers, and a missing value where the result is text.
    pub fn eval_rows_seeded(&self, host: &dyn Host, n: usize, seed: u64) -> Result<Vec<f64>, ExprError> {
        if is_dynamic(host, &self.root) {
            let values = self.eval_values_seeded(host, n, seed)?;
            return Ok(values.iter().map(Value::number).collect());
        }
        let c = self.compile_seeded(host, seed)?;
        Ok((0..n).map(|r| c.eval_row(r)).collect())
    }

    /// Evaluates the expression for rows `0..n` like [`eval_rows`](Expr::eval_rows), but a row
    /// may come out as text: a string, `col(A)$`, a string function such as `left(col(A)$, 3)`,
    /// or a plain `col(A)` on a column with text cells. Text takes part in calculations as a
    /// missing value; `+` joins two texts.
    pub fn eval_values(&self, host: &dyn Host, n: usize) -> Result<Vec<Value>, ExprError> {
        self.eval_values_seeded(host, n, funcs::system_seed())
    }

    /// [`eval_values`](Expr::eval_values) with a fixed seed for `rnd()` and `grnd()`.
    pub fn eval_values_seeded(&self, host: &dyn Host, n: usize, seed: u64) -> Result<Vec<Value>, ExprError> {
        let c = self.compile_values(host, seed)?;
        Ok((0..n).map(|r| c.eval_row(r)).collect())
    }

    /// The compiled form behind [`eval_values`](Expr::eval_values), for a caller that wants the rows one by one and
    /// in its own order. The seed is that of the random numbers.
    pub fn compile_values<'h>(&self, host: &'h dyn Host, seed: u64) -> Result<CompiledValues<'h>, ExprError> {
        let seeds = Cell::new(seed);
        let resolved = self.bound_parameters(host);
        Ok(CompiledValues { host, root: build_v(host, &seeds, &resolved.root, true, false)? })
    }

    /// Whether the formula can give another value each time it runs: it reads the clock or random numbers.
    pub fn is_volatile(&self) -> bool {
        let mut found = false;
        self.root.walk(&mut |n| {
            found |= matches!(n.kind, Kind::Call { func: Func::Rand { .. } | Func::Clock { .. }, .. });
        });
        found
    }

    /// Whether the formula involves text (a string, `col(A)$`, a string function, or a column
    /// with text cells), so that its result may be text.
    pub fn involves_text(&self, host: &dyn Host) -> bool {
        is_dynamic(host, &self.root)
    }
}

/// The column, and the rows if limited, of a statistics or vector function's first argument: `col(A)`,
/// `col(A)[1:10]` or the name of a named range (T400).
type ColumnArg<'h> = (Col<'h>, Option<(Box<C<'h>>, Box<C<'h>>)>);

/// The statistic `kind` over a named block (T432), when `n` names one.
fn build_block<'h>(host: &'h dyn Host, kind: Agg, n: &Node) -> Option<Result<C<'h>, ExprError>> {
    let Kind::Var { name, pos } = &n.kind else { return None };
    let (refs, first, last) = host.named_block(name)?;
    let mut cols = Vec::with_capacity(refs.len());
    for r in refs {
        if !host.has_column(&r) {
            return Some(Err(ExprError::at(*pos, format!("a column of the named block '{name}' is gone"))));
        }
        cols.push(match host.column_data(&r) {
            Some(d) => Col::Slice(d),
            None => Col::Cell(r),
        });
    }
    let so_far = (vec![Cell::new(0); cols.len()], OnceCell::new());
    Some(Ok(C::AggBlock { kind, cols, first: first.max(1), last, so_far }))
}

/// What Origin's `diff` takes of a calculation: the column (or `sum`/`diff` of one) at the far left of
/// its arithmetic, so that `diff(col(A)*2+col(B))` is `diff(col(A))`; nothing when something else
/// stands there, as in `diff(2*col(A))`, `diff(abs(col(A)))` or `diff((col(A)+1)*col(B))` (measured).
pub(crate) fn diff_operand(n: &Node) -> Option<&Node> {
    let rank = |op: BinOp| match op {
        BinOp::Add | BinOp::Sub => Some(1),
        BinOp::Mul | BinOp::Div => Some(2),
        BinOp::Pow => Some(3),
        _ => None,
    };
    let (mut at, mut outer) = (n, 0);
    loop {
        match &at.kind {
            // In parentheses at the far left it gives nothing (measured: `diff((col(A)*2))`).
            Kind::Binary(..) if at.parens > 0 => return None,
            Kind::Binary(op, x, _) => {
                // A looser operator under a tighter one stood in parentheses.
                let inner = rank(*op).filter(|r| *r >= outer)?;
                (at, outer) = (x, inner);
            }
            Kind::Col { .. } | Kind::Call { func: Func::Vec(VecFn::Cumsum | VecFn::Diff), .. } => return Some(at),
            // A named range; the row number `i` is no column.
            Kind::Var { name, .. } if !name.eq_ignore_ascii_case("i") => return Some(at),
            _ => return None,
        }
    }
}

fn build_column_arg<'h>(host: &'h dyn Host, seeds: &Cell<u64>, n: &Node) -> Result<ColumnArg<'h>, ExprError> {
    let b = |n: &Node| build(host, seeds, n).map(Box::new);
    match &n.kind {
        Kind::Range { base, from, to, .. } => Ok((build_col(host, base)?, Some((b(from)?, b(to)?)))),
        Kind::Var { name, pos } => {
            if host.named_block(name).is_some() {
                return Err(ExprError::at(
                    *pos,
                    format!("'{name}' names a block of several columns; only statistics such as mean({name}) take it"),
                ));
            }
            let Some((r, first, last)) = host.named_range(name) else {
                return Err(ExprError::at(
                    *pos,
                    format!("'{name}' is not a named range; give a column such as col(A) or col(A)[1:10]"),
                ));
            };
            if !host.has_column(&r) {
                return Err(ExprError::at(*pos, format!("the column of the named range '{name}' is gone")));
            }
            let col = match host.column_data(&r) {
                Some(d) => Col::Slice(d),
                None => Col::Cell(r),
            };
            Ok((col, Some((Box::new(C::Num(first as f64)), Box::new(C::Num(last as f64))))))
        }
        Kind::Col { .. } => Ok((build_col(host, n)?, None)),
        // A calculation over whole columns, such as `total(col(A)*2)`: evaluated once, row by row,
        // over the longest column it reads (measured: `count(col(A)+col(B))` of 5 and 3 rows is 5).
        _ => match whole_column_rows(host, n) {
            Some(rows) => {
                let c = build(host, seeds, n)?;
                if host.in_turn() {
                    return Ok((Col::Calc(Calc { cell: Box::new(c), rows, values: RefCell::default() }), None));
                }
                let values = (0..rows).map(|row| ev(host, &c, row)).collect();
                Ok((Col::Owned(values), None))
            }
            None => Err(ExprError::at(
                n.pos(),
                "a statistic needs a column such as col(A), or a calculation over whole columns",
            )),
        },
    }
}

/// The number of rows of the longest column that an expression reads as a whole, or `None` when it
/// reads none. A cell such as `col(A)[2]` and the argument of an inner statistic are single values.
fn whole_column_rows(host: &dyn Host, n: &Node) -> Option<usize> {
    rows_read(host, n, false)
}

/// [`whole_column_rows`], or with `used` the same up to the last value of each column.
fn rows_read(host: &dyn Host, n: &Node, used: bool) -> Option<usize> {
    let whole_column_rows = |host: &dyn Host, n: &Node| rows_read(host, n, used);
    grow_stack(|| match &n.kind {
        Kind::Col { r, .. } => {
            let col = host.column_data(r).map_or_else(|| Col::Cell(r.clone()), Col::Slice);
            host.has_column(r).then(|| if used { col.used_len(host) } else { col.len(host) })
        }
        Kind::Unary(_, a) => whole_column_rows(host, a),
        Kind::Binary(_, a, b) => whole_column_rows(host, a).max(whole_column_rows(host, b)),
        Kind::Cond(a, b, c) => {
            whole_column_rows(host, a).max(whole_column_rows(host, b)).max(whole_column_rows(host, c))
        }
        Kind::Call { func: Func::Cell, .. } => None,
        Kind::Call { func: Func::Agg(_), args } => args.get(1).and_then(|a| whole_column_rows(host, a)),
        Kind::Call { func: Func::Column(f), args } => args
            .iter()
            .enumerate()
            .filter(|(k, a)| column_result(f, args) || !f.takes_column(*k, a))
            .filter_map(|(_, a)| whole_column_rows(host, a))
            .max(),
        // `lookup` has a value for every row of its first argument.
        Kind::Call { func: Func::Lookup, args } => args.first().and_then(|a| whole_column_rows(host, a)),
        Kind::Call { args, .. } => args.iter().filter_map(|a| whole_column_rows(host, a)).max(),
        _ => None,
    })
}

/// The result cell of the row whose ref text is the largest not above the text of `x`, the first of
/// equal ones.
fn lookup(host: &dyn Host, x: &str, refs: &Keys<'_>, result: &Col<'_>) -> f64 {
    let Some(refs) = refs.sorted(host) else { return NA };
    let x = x.to_lowercase();
    let at = refs.partition_point(|(key, _)| *key <= x);
    let Some((best, _)) = at.checked_sub(1).map(|k| &refs[k]) else {
        return NA;
    };
    let first = refs.partition_point(|(key, _)| key < best);
    result.get(host, refs[first].1)
}

/// The reference column of `lookup`, read when a row first needs it.
struct Keys<'h> {
    r: ColumnRef,
    col: Col<'h>,
    /// How far the cells had their values, on a host that works in turn.
    done: Cell<usize>,
    /// The cells as the lower-case texts that are compared, with their rows, sorted by text and then row.
    sorted: OnceCell<Vec<(String, usize)>>,
}

impl Keys<'_> {
    /// `None` when a cell has no value yet: the largest text below another can stand in any row.
    fn sorted(&self, host: &dyn Host) -> Option<&[(String, usize)]> {
        let rows = self.col.len(host);
        if self.sorted.get().is_none() && host.in_turn() && !self.col.all_ready(host, 0..rows, &self.done) {
            return None;
        }
        Some(self.sorted.get_or_init(|| {
            let text =
                |row| host.text_cell(&self.r, row).unwrap_or_else(|| text::format_general(self.col.get(host, row)));
            let mut keys: Vec<(String, usize)> = (0..rows).map(|row| (text(row).to_lowercase(), row)).collect();
            keys.sort_unstable();
            keys
        }))
    }
}

fn lookup_keys<'h>(host: &'h dyn Host, n: &Node) -> Result<Keys<'h>, ExprError> {
    let col = build_col(host, n)?;
    Ok(Keys { r: cell_ref(host, n)?.0, col, done: Cell::new(0), sorted: OnceCell::new() })
}

fn build_col<'h>(host: &'h dyn Host, n: &Node) -> Result<Col<'h>, ExprError> {
    let Kind::Col { r, pos } = &n.kind else {
        return Err(ExprError::general("internal error: expected a column reference"));
    };
    if !host.has_column(r) {
        return Err(ExprError::at(*pos, format!("unknown column {r}")));
    }
    Ok(match host.column_data(r) {
        Some(d) => Col::Slice(d),
        None => Col::Cell(r.clone()),
    })
}

/// Runs `f`, first moving to a newly allocated stack segment if less than 64 KiB of the current
/// stack is left. The tree of a long operator chain (`a+b+c+...`, up to about 1000 terms) is as
/// deep as the chain is long, and building or evaluating it recurses once per level; without
/// this a debug build overflows the 1 MB main thread at about 200 terms.
#[inline]
pub(crate) fn grow_stack<R>(f: impl FnOnce() -> R) -> R {
    stacker::maybe_grow(64 * 1024, 1024 * 1024, f)
}

fn build<'h>(host: &'h dyn Host, seeds: &Cell<u64>, n: &Node) -> Result<C<'h>, ExprError> {
    grow_stack(|| build_inner(host, seeds, n))
}

fn build_inner<'h>(host: &'h dyn Host, seeds: &Cell<u64>, n: &Node) -> Result<C<'h>, ExprError> {
    let b = |n: &Node| build(host, seeds, n).map(Box::new);
    let c = match &n.kind {
        Kind::Num(v) => C::Num(*v),
        Kind::Str(_) | Kind::Text(_) | Kind::Label { text: true, .. } | Kind::Parameter { text: true, .. } => {
            return Err(ExprError::at(
                n.pos(),
                "text values are not available here (only as the result of a column formula)",
            ));
        }
        Kind::Once(a) => C::Once(b(a)?),
        // `column_call` takes the condition out; nothing else holds one.
        Kind::Condition(a) => build(host, seeds, a)?,
        Kind::Var { name, pos } => match host.variable(name) {
            Some(_) if host.varies(name) => C::Live(name.clone()),
            Some(v) => C::Num(v),
            // `I` is the row as `i` is: Origin 2016's column formulas ignore the case (T736: `I*10` gave 10, 20, 30).
            None if name.eq_ignore_ascii_case("i") => C::Row,
            None if host.named_range(name).is_some() || host.named_block(name).is_some() => {
                return Err(ExprError::at(
                    *pos,
                    format!(
                        "'{name}' names a range of cells; use it in a function of a column such as mean({name}) or total({name})"
                    ),
                ));
            }
            None if host.names_column(name) => {
                return Err(ExprError::at(
                    *pos,
                    format!("unknown variable '{name}'; to read column {name}, write col({name})"),
                ));
            }
            None => return Err(ExprError::at(*pos, format!("unknown variable '{name}'"))),
        },
        Kind::Col { .. } => C::Col(build_col(host, n)?),
        Kind::Label { r, label, text: false } => {
            let s = read_label(host, r, *label, n.pos())?;
            C::Num(if s.is_empty() { NA } else { s.trim().parse().ok().filter(|v: &f64| v.is_finite()).unwrap_or(NA) })
        }
        Kind::Parameter { r, name, text: false } => {
            // Origin stores user labels as text; direct numeric reads do not convert them.
            read_parameter(host, r, name, n.pos())?;
            C::Num(NA)
        }
        Kind::Index { base, idx } => C::Index(build_col(host, base)?, b(idx)?),
        Kind::Range { pos, .. } => {
            return Err(ExprError::at(
                *pos,
                "a row range such as [1:10] can only be used inside a statistics function like mean()",
            ));
        }
        Kind::Unary(op, a) => C::Unary(*op, b(a)?),
        Kind::Binary(BinOp::Pow, a, c) if host.fitting_power() => C::B(funcs::fitting_pow, b(a)?, b(c)?),
        Kind::Binary(op, a, c) if host.query_comparisons() && funcs::query_compare(*op).is_some() => {
            C::B(funcs::query_compare(*op).expect("an ordered comparison"), b(a)?, b(c)?)
        }
        Kind::Binary(op, a, c) => C::Bin(*op, b(a)?, b(c)?),
        Kind::Cond(a, x, y) => C::Cond(b(a)?, b(x)?, b(y)?),
        Kind::Call { func, args, .. } => match *func {
            Func::U(f) => C::U(f, b(&args[0])?),
            Func::B(f) => C::B(funcs::power_for(f, host.fitting_power()), b(&args[0])?, b(&args[1])?),
            // `max(Name)` of a named range is its largest value, as `max(col(A)[1:10])` (T400).
            Func::MinMax { max } if args.len() == 1 && build_block(host, Agg::Max, &args[0]).is_some() => {
                build_block(host, if max { Agg::Max } else { Agg::Min }, &args[0]).unwrap_or(Ok(C::Num(NA)))?
            }
            Func::MinMax { max }
                if args.len() == 1
                    && matches!(&args[0].kind, Kind::Var { name, .. } if host.named_range(name).is_some()) =>
            {
                let (col, range) = build_column_arg(host, seeds, &args[0])?;
                C::Agg {
                    kind: if max { Agg::Max } else { Agg::Min },
                    col,
                    range,
                    option: None,
                    so_far: SoFar::default(),
                }
            }
            Func::MinMax { max } => {
                let list = args.iter().map(|a| build(host, seeds, a)).collect::<Result<Vec<_>, _>>()?;
                if list.len() == 1 {
                    // A single scalar argument: min(x) is just x.
                    list.into_iter().next().unwrap_or(C::Num(NA))
                } else {
                    C::MinMax(max, list)
                }
            }
            Func::IfElse => C::Cond(b(&args[0])?, b(&args[1])?, b(&args[2])?),
            Func::IfNa => C::IfNa(b(&args[0])?, b(&args[1])?),
            Func::Switch => {
                let pairs = args[1..args.len() - 1].as_chunks::<2>().0.iter();
                let pairs = pairs.map(|p| Ok((build(host, seeds, &p[0])?, build(host, seeds, &p[1])?)));
                C::Switch(b(&args[0])?, pairs.collect::<Result<_, ExprError>>()?, b(&args[args.len() - 1])?)
            }
            Func::Ifs => unreachable!("lowered by the parser"),
            Func::Na => C::Num(NA),
            Func::DateArg => date_argument(host, seeds, &args[0])?,
            Func::N(f, _) | Func::Span(f, ..) => {
                C::N(f, args.iter().map(|a| build(host, seeds, a)).collect::<Result<Vec<_>, _>>()?)
            }
            Func::Clock { date_only } => {
                let now = host.now();
                C::Num(if date_only { now.floor() } else { now })
            }
            Func::Rand { gauss } => C::Rand { gauss, state: Cell::new(funcs::next_u64(seeds)) },
            Func::Lookup => {
                let texts = match &args[0].kind {
                    Kind::Col { r, .. } if host.column_has_text(r) => Some(r.clone()),
                    _ => None,
                };
                if args.len() > 3 {
                    let with = lookup_with(host, seeds, args)?;
                    C::LookupWith(b(&args[0])?, texts, Box::new(with))
                } else {
                    let refs = lookup_keys(host, &args[1])?;
                    let result = build_col(host, args.get(2).unwrap_or(&args[1]))?;
                    C::Lookup(b(&args[0])?, texts, refs, result)
                }
            }
            Func::Cell => C::CellAt(b(&args[0])?, b(&args[1])?),
            Func::Column(f) => C::Columns(Box::new(column_call(host, seeds, f, args)?)),
            Func::Str(_) => {
                return Err(ExprError::at(n.pos(), "text functions are not available here (only in a column formula)"));
            }
            Func::Vec(kind) => {
                // The order of `rank` and the padding of `diff` are one number, not a column (measured for `diff`:
                // `diff(col(A), col(B))` is empty).
                if kind != VecFn::Shift && args.get(1).is_some_and(reads_whole_column) {
                    return Ok(C::Num(NA));
                }
                let arg = args.get(1).map(b).transpose()?;
                if let (Some(node), Some(value)) = (args.get(1), &arg) {
                    let checks = match kind {
                        VecFn::Diff => DIFF_OPTION,
                        VecFn::Rank => RANK_OPTION,
                        VecFn::Shift | VecFn::Cumsum => &[],
                    };
                    check_option(checks, 1, node, value)?;
                }
                let calculation = matches!(&args[0].kind, Kind::Binary(..) | Kind::Unary(..) | Kind::Call { .. });
                let (col, range) = match diff_operand(&args[0]) {
                    Some(operand) if kind == VecFn::Diff => build_column_arg(host, seeds, operand)?,
                    None if kind == VecFn::Diff && calculation => (Col::Owned(Vec::new()), None),
                    _ => build_column_arg(host, seeds, &args[0])?,
                };
                C::Vector { kind, col, range, arg, cache: OnceCell::new(), so_far: SoFar::default() }
            }
            Func::Agg(kind) => match build_block(host, kind, &args[0]) {
                Some(_) if args.len() > 1 => {
                    return Err(ExprError::at(n.pos(), "a named block of several columns takes no option"));
                }
                Some(block) => block?,
                None => {
                    let (col, range) = build_column_arg(host, seeds, &args[0])?;
                    let option = args.get(1).map(b).transpose()?;
                    if let (Agg::Median, Some(node), Some(value)) = (kind, args.get(1), &option) {
                        check_option(MEDIAN_OPTION, 1, node, value)?;
                    }
                    C::Agg { kind, col, range, option, so_far: SoFar::default() }
                }
            },
        },
    };
    Ok(fold(host, c))
}

const DIFF_OPTION: &[Check] = &[(1, |v| whole_in(v, 0.0, 4.0), "the n of diff is a whole number from 0 to 4")];
const RANK_OPTION: &[Check] = &[(1, |v| whole_in(v, 0.0, 1.0), "the order of rank is 0 or 1")];
/// `count` has none: Origin gives -1 for an `n` it does not know (`count-arity2` of the measured cases).
const MEDIAN_OPTION: &[Check] = &[(1, |v| whole_in(v, 0.0, 5.0), "the method of median is a whole number from 0 to 5")];

/// Replaces nodes whose inputs are all constants by their value.
fn fold<'h>(host: &'h dyn Host, c: C<'h>) -> C<'h> {
    let constant = match &c {
        C::Unary(_, a) | C::U(_, a) => matches!(**a, C::Num(_)),
        C::Bin(_, a, b) | C::B(_, a, b) => matches!((&**a, &**b), (C::Num(_), C::Num(_))),
        // On a host that works in turn the cells may not have their values yet.
        C::Agg { .. } | C::AggBlock { .. } if host.in_turn() => false,
        C::AggBlock { .. } => true,
        C::Agg { range, option, .. } => {
            range.as_ref().is_none_or(|(a, b)| matches!((&**a, &**b), (C::Num(_), C::Num(_))))
                && option.as_ref().is_none_or(|o| matches!(**o, C::Num(_)))
        }
        C::N(_, a) => a.iter().all(|x| matches!(x, C::Num(_))),
        _ => false,
    };
    if constant { C::Num(ev(host, &c, 0)) } else { c }
}

fn ev(host: &dyn Host, c: &C<'_>, row: usize) -> f64 {
    match c {
        // Leaves need no stack check; this keeps the common case fast.
        C::Num(v) => *v,
        C::Live(name) => host.variable(name).unwrap_or(NA),
        C::Row => (row + 1) as f64,
        C::Col(col) => col.get(host, row),
        C::Once(a) => ev(host, a, 0),
        _ => grow_stack(|| ev_inner(host, c, row)),
    }
}

/// The 1-based rows `[a:b]` of a column of `len` rows; `None` when a bound is missing.
fn row_range(a: f64, b: f64, len: usize) -> Option<(usize, usize)> {
    if a.is_nan() || b.is_nan() {
        return None;
    }
    Some((a.round().clamp(1.0, 4.0e15) as usize, b.round().clamp(0.0, len as f64) as usize))
}

/// Calls `f` with the values of `args`, on the stack for up to ten of them (`angleint2`).
fn call_n<T>(f: FnN, args: &[T], value: impl Fn(&T) -> f64) -> f64 {
    let mut buf = [0.0; 10];
    funcs::finite(match buf.get_mut(..args.len()) {
        Some(slots) => {
            slots.iter_mut().zip(args).for_each(|(slot, a)| *slot = value(a));
            f(slots)
        }
        None => f(&args.iter().map(value).collect::<Vec<_>>()),
    })
}

fn ev_inner(host: &dyn Host, c: &C<'_>, row: usize) -> f64 {
    match c {
        C::Num(v) => *v,
        C::Live(name) => host.variable(name).unwrap_or(NA),
        C::Row => (row + 1) as f64,
        C::Col(col) => col.get(host, row),
        C::Once(a) => ev(host, a, 0),
        C::Index(col, idx) => {
            let v = ev(host, idx, row);
            if v.is_nan() {
                return NA;
            }
            let r = v.round();
            if !(1.0..=4.0e15).contains(&r) {
                return NA;
            }
            col.get(host, r as usize - 1)
        }
        C::Unary(op, a) => {
            let v = ev(host, a, row);
            match op {
                UnOp::Neg => -v,
                UnOp::Plus => v,
                UnOp::Not => f64::from(!truthy(v)),
            }
        }
        C::Bin(op, a, b) => apply_bin(*op, ev(host, a, row), ev(host, b, row)),
        C::Cond(t, a, b) => {
            if truthy(ev(host, t, row)) {
                ev(host, a, row)
            } else {
                ev(host, b, row)
            }
        }
        C::IfNa(a, b) => {
            let x = ev(host, a, row);
            if x.is_nan() { ev(host, b, row) } else { x }
        }
        C::Switch(x, pairs, default) => {
            let x = ev(host, x, row);
            let found = pairs.iter().find(|(v, _)| truthy(apply_bin(BinOp::Eq, x, ev(host, v, row))));
            ev(host, found.map_or(default, |(_, result)| result), row)
        }
        C::U(f, a) => funcs::finite(f(ev(host, a, row))),
        C::B(f, a, b) => funcs::finite(f(ev(host, a, row), ev(host, b, row))),
        C::MinMax(max, args) => {
            let mut it = args.iter().map(|a| ev(host, a, row));
            let first = it.next().unwrap_or(NA);
            if *max { it.fold(first, max2) } else { it.fold(first, min2) }
        }
        C::N(f, args) => call_n(*f, args, |a| ev(host, a, row)),
        C::Rand { gauss, state } => {
            if *gauss {
                funcs::normal(state)
            } else {
                funcs::uniform(state)
            }
        }
        C::Lookup(x, texts, refs, result) => {
            // Origin compares texts (measured): the row of the largest ref text not above the text
            // of `x`, the first of equal ones. The ref cells are short (`1E10`), `x` is written in
            // full (`10000000000`); a missing value is `--`.
            let text = texts.as_ref().and_then(|r| host.text_cell(r, row));
            let x = text.unwrap_or_else(|| text::format_precision(ev(host, x, row), 15));
            lookup(host, &x, refs, result)
        }
        C::CellAt(r, c) => {
            let (r, c) = (ev(host, r, row).round(), ev(host, c, row).round());
            if !(r.is_finite() && c.is_finite()) || r < 1.0 || c < 1.0 || r > 4.0e15 || c > 1.0e9 {
                return NA;
            }
            host.cell(&ColumnRef::Index(c as usize), r as usize - 1).unwrap_or(NA)
        }
        C::Vector { .. } => vector_value(host, c, row).unwrap_or(NA),
        C::Joined(pieces) => {
            let mut text = String::new();
            join_pieces(host, pieces, row, &mut text);
            // A missing cell before the first number is as if it were not there (`--1` is 1).
            text.trim_start_matches("--").parse().unwrap_or(NA)
        }
        C::AggBlock { kind, cols, first, last, so_far: (done, value) } => {
            if let Some(v) = value.get() {
                return *v;
            }
            let mut all = Vec::new();
            for (col, done) in cols.iter().zip(done) {
                let len = col.len(host);
                let read = if *kind == Agg::Rows { 0..len } else { *first - 1..(*last).min(len) };
                if host.in_turn() && !col.all_ready(host, read, done) {
                    return NA;
                }
                let len = if *kind == Agg::Rows { col.used_len(host) } else { col.len(host) };
                all.extend(col.rows(host, *first, (*last).min(len)));
            }
            let v = funcs::aggregate(*kind, &all);
            if host.in_turn() {
                let _ = value.set(v);
            }
            v
        }
        C::Columns(call) => column_value(host, call, row),
        C::LookupWith(x, texts, with) => {
            let x = match texts.as_ref().and_then(|r| host.text_cell(r, row)) {
                Some(t) => Value::Text(t),
                None => Value::Num(ev(host, x, row)),
            };
            lookup_matching(host, &x, with)
        }
        C::Agg { kind, col, range, option, so_far } => {
            let same_rows = range.as_ref().is_none_or(|(a, b)| matches!((&**a, &**b), (C::Num(_), C::Num(_))));
            let fixed = same_rows && option.as_ref().is_none_or(|o| matches!(**o, C::Num(_)));
            if fixed && let Some(v) = so_far.all.get() {
                return v[0];
            }
            let bounds = range.as_ref().map(|(a, b)| (ev(host, a, row), ev(host, b, row)));
            let rows = |len| bounds.map_or(Some((1, len)), |(a, b)| row_range(a, b, len));
            if host.in_turn() {
                // `count` looks for the column's last value.
                let read = if *kind == Agg::Rows { Some((1, col.len(host))) } else { rows(col.len(host)) };
                let Some((lo, hi)) = read else { return NA };
                let new = Cell::new(0);
                if lo <= hi && !col.all_ready(host, lo - 1..hi, if same_rows { &so_far.done } else { &new }) {
                    return NA;
                }
            }
            let option = option.as_ref().map(|o| ev(host, o, row));
            let reduce = |data: &[f64]| match option {
                Some(o) => funcs::aggregate_with(*kind, data, o),
                None => funcs::aggregate(*kind, data),
            };
            let len = if *kind == Agg::Rows { col.used_len(host) } else { col.len(host) };
            let Some((lo, hi)) = rows(len) else { return NA };
            let value = if lo > hi {
                reduce(&[])
            } else {
                match col {
                    Col::Slice(s) => reduce(&s[lo - 1..hi]),
                    Col::Owned(v) => reduce(&v[lo - 1..hi]),
                    Col::Calc(c) => reduce(&c.values.borrow()[lo - 1..hi]),
                    Col::Cell(r) => reduce(&host.cells(r, lo - 1..hi)),
                }
            };
            if fixed && host.in_turn() {
                let _ = so_far.all.set(vec![value]);
            }
            value
        }
    }
}

/// One part of a [`C::Joined`].
enum Piece<'h> {
    Value(C<'h>),
    Choice(C<'h>, Vec<Piece<'h>>, Vec<Piece<'h>>),
}

fn join_pieces(host: &dyn Host, pieces: &[Piece<'_>], row: usize, out: &mut String) {
    for piece in pieces {
        match piece {
            Piece::Value(c) => {
                let x = match c {
                    C::Vector { .. } => vector_value(host, c, row),
                    _ => Some(ev(host, c, row)),
                };
                out.extend(x.map(text::format_general));
            }
            Piece::Choice(c, a, b) => {
                let chosen = if truthy(ev(host, c, row)) { a } else { b };
                grow_stack(|| join_pieces(host, chosen, row, out));
            }
        }
    }
}

fn unsigned(mut n: &Node) -> &Node {
    while let Kind::Unary(UnOp::Neg | UnOp::Plus, a) = &n.kind {
        n = a;
    }
    n
}

/// The parts of a sum, left to right.
fn terms<'a>(mut n: &'a Node, out: &mut Vec<&'a Node>) {
    let first = out.len();
    while let Kind::Binary(BinOp::Add, a, b) = &n.kind {
        out.push(b);
        n = a;
    }
    out.push(n);
    out[first..].reverse();
}

/// A statistic of a column that the arithmetic of `n` reads itself, not through a function.
fn reads_statistic(n: &Node) -> bool {
    grow_stack(|| match &n.kind {
        Kind::Call { func: Func::Agg(kind), .. } => {
            matches!(kind, Agg::Sum | Agg::Mean | Agg::Median | Agg::Sd | Agg::Sdp)
        }
        Kind::Unary(_, a) => reads_statistic(a),
        Kind::Binary(_, a, b) => reads_statistic(a) || reads_statistic(b),
        _ => false,
    })
}

/// The column, `sum` or `diff` that `n` adds to a join, if it is one.
fn joined_column(n: &Node) -> Option<&Node> {
    match &unsigned(n).kind {
        Kind::Col { .. } | Kind::Call { func: Func::Vec(VecFn::Cumsum | VecFn::Diff), .. } => Some(unsigned(n)),
        Kind::Text(inner) if matches!(inner.kind, Kind::Col { .. }) => Some(inner),
        _ => None,
    }
}

/// What the term `n` after the first column of a date's sum joins to it, as after a text ([`appended`]).
fn pieces<'h>(host: &'h dyn Host, seeds: &Cell<u64>, n: &Node, out: &mut Vec<Piece<'h>>) -> Result<(), ExprError> {
    if let Some(column) = joined_column(n) {
        out.push(Piece::Value(build(host, seeds, column)?));
        return Ok(());
    }
    let n = unsigned(n);
    match &n.kind {
        Kind::Index { base, idx } if matches!(base.kind, Kind::Col { .. }) && uses_row(idx) => {
            out.push(Piece::Value(build(host, seeds, base)?));
        }
        Kind::Binary(BinOp::Add, ..) => {
            let mut parts = Vec::new();
            terms(n, &mut parts);
            if joined_column(parts[0]).is_some() {
                for part in parts {
                    grow_stack(|| pieces(host, seeds, part, out))?;
                }
            }
        }
        Kind::Cond(c, a, b) => {
            let c = build(host, seeds, &condition_of_appended(c)?)?;
            let branch = |n: &Node| {
                let mut out = Vec::new();
                grow_stack(|| pieces(host, seeds, n, &mut out)).map(|()| out)
            };
            out.push(Piece::Choice(c, branch(a)?, branch(b)?));
        }
        _ => {}
    }
    Ok(())
}

/// An argument of `date` or `time` that is a whole column, or a sum starting with one (measured). Origin reads the
/// column as its text, of six digits (1234567 is 1234570), and joins the sum as texts: `col(A)+45` is `col(A)`, and
/// `col(A)+col(B)` of 1 and 10 is 110. With a statistic among the terms the sum is made of numbers.
fn date_argument<'h>(host: &'h dyn Host, seeds: &Cell<u64>, n: &Node) -> Result<C<'h>, ExprError> {
    let mut parts = Vec::new();
    terms(n, &mut parts);
    let Some(head) = joined_column(parts[0]) else { return build(host, seeds, n) };
    if parts.iter().any(|p| reads_statistic(p)) {
        return build(host, seeds, n);
    }
    let mut joined = vec![Piece::Value(build(host, seeds, head)?)];
    for part in &parts[1..] {
        pieces(host, seeds, part, &mut joined)?;
    }
    Ok(C::Joined(joined))
}

/// The value of `sum` or `diff` (`c` is a `C::Vector`) in `row`; `None` past the last one.
fn vector_value(host: &dyn Host, c: &C<'_>, row: usize) -> Option<f64> {
    let C::Vector { kind, col, range, arg, cache, so_far } = c else { return None };
    let nv = arg.as_ref().map_or(0.0, |a| ev(host, a, row));
    let fixed = range.as_ref().is_none_or(|(a, b)| matches!((&**a, &**b), (C::Num(_), C::Num(_))))
        && arg.as_ref().is_none_or(|a| matches!(**a, C::Num(_)));
    let bounds = || {
        let len = col.len(host);
        match range {
            None => Some((1, len)),
            Some((a, b)) => row_range(ev(host, a, row), ev(host, b, row), len),
        }
    };
    if host.in_turn() && matches!(col, Col::Cell(_) | Col::Calc(_)) {
        let (lo, hi) = bounds().filter(|(lo, hi)| lo <= hi)?;
        let rows = lo - 1..hi;
        let end = match kind {
            VecFn::Diff if nv == 0.0 => rows.len() - 1,
            VecFn::Diff if nv == 3.0 => rows.len() + 1,
            _ => rows.len(),
        };
        return (row < end).then(|| vector_in_turn(host, (*kind, nv), col, rows, row, fixed.then_some(so_far)));
    }
    let compute = || bounds().map_or_else(Vec::new, |(lo, hi)| funcs::vec_fn(*kind, &col.rows(host, lo, hi), nv));
    // `diff` has one value less than the rows it reads, unless it pads them.
    let value = |v: &[f64]| {
        let end = if *kind == VecFn::Diff && nv == 0.0 { v.len().saturating_sub(1) } else { v.len() };
        v.get(..end).and_then(|v| v.get(row)).copied()
    };
    if fixed { value(cache.get_or_init(compute)) } else { value(&compute()) }
}

/// Binds a call of a column function: the columns, the numbers and the condition.
fn column_call<'h>(
    host: &'h dyn Host,
    seeds: &Cell<u64>,
    f: &'static ColumnFn,
    args: &[Node],
) -> Result<ColumnCall<'h>, ExprError> {
    let (mut cols, mut numbers, mut condition, mut by_row) = (Vec::new(), Vec::new(), None, None);
    let mut by_row_reads = false;
    for (k, a) in args.iter().enumerate() {
        if let Kind::Condition(c) = &a.kind {
            condition = Some(build_v(host, seeds, c, false, true)?);
        } else if f.takes_column(k, a) {
            let mut arg = build_column_arg(host, seeds, a)?;
            // A calculation ends where the columns it reads do, as a column ends at its last value.
            if matches!(arg, (Col::Owned(_) | Col::Calc(_), None))
                && !(f.whole || f.masks || f.condition.is_some())
                && let Some(rows) = rows_read(host, a, true)
            {
                match &mut arg.0 {
                    Col::Owned(values) => values.truncate(rows),
                    Col::Calc(c) => c.rows = c.rows.min(rows),
                    _ => {}
                }
            }
            cols.push(arg);
        } else {
            let number = build(host, seeds, a)?;
            check_option(f.checks, k, a, &number)?;
            // The reference of `ss` is per element; a looked-up value may be, unless it draws numbers or reads
            // names that could change between rows.
            if f.flex.contains(&k) && reads_row(a) && (f.per_element == Some(k) || only_the_row_varies(a)) {
                by_row = Some((cols.len(), number));
                by_row_reads = reads_cells(a);
            } else {
                numbers.push(number);
            }
        }
    }
    let texts = match args.first().map(|a| &a.kind) {
        Some(Kind::Col { r, .. }) if condition.is_some() && host.column_has_text(r) => Some(r.clone()),
        _ => None,
    };
    Ok(ColumnCall {
        f,
        vector: column_result(f, args),
        done: vec![Cell::new(0); cols.len() + 1],
        cols,
        numbers,
        condition,
        by_row,
        looked: RefCell::default(),
        texts,
        cache: OnceCell::new(),
        by_row_reads,
        truth: RefCell::default(),
    })
}

/// Refuses an option that is written as a number the function cannot do. One that comes from data is left to the
/// function, so that a recalculation does not fail when the data change.
fn check_option(checks: &[Check], k: usize, node: &Node, value: &C<'_>) -> Result<(), ExprError> {
    if let C::Num(v) = value
        && written_number(node)
        && let Some((_, _, why)) = checks.iter().find(|(at, ok, _)| *at == k && !ok(*v))
    {
        return Err(ExprError::at(node.pos(), *why));
    }
    Ok(())
}

fn written_number(n: &Node) -> bool {
    match &n.kind {
        Kind::Num(_) => true,
        Kind::Unary(_, a) => written_number(a),
        Kind::Binary(_, a, b) => written_number(a) && written_number(b),
        _ => false,
    }
}

/// Whether an expression reads the row number `i`.
fn reads_row(n: &Node) -> bool {
    let mut found = false;
    n.walk(&mut |m| found |= matches!(&m.kind, Kind::Var { name, .. } if name.eq_ignore_ascii_case("i")));
    found
}

/// Whether an expression reads cells of a worksheet.
fn reads_cells(n: &Node) -> bool {
    let mut found = false;
    n.walk(&mut |m| found |= matches!(&m.kind, Kind::Col { .. } | Kind::Call { func: Func::Cell, .. }));
    found
}

/// Whether the value of an expression is settled by the row alone.
fn only_the_row_varies(n: &Node) -> bool {
    let mut only = true;
    n.walk(&mut |m| {
        only &= !matches!(&m.kind, Kind::Call { func: Func::Rand { .. }, .. })
            && !matches!(&m.kind, Kind::Var { name, .. } if !name.eq_ignore_ascii_case("i"));
    });
    only
}

/// The 1-based rows `lo..=hi` that a function reads of one column argument in `row`: up to the last value that is not
/// missing, or the rows of a range that the column has. `None` when there are none.
fn column_rows(host: &dyn Host, f: &ColumnFn, arg: &ColumnArg<'_>, row: usize) -> Option<(usize, usize)> {
    let (col, range) = arg;
    let (lo, hi) = match range {
        None => (1, if f.masks || f.whole || f.condition.is_some() { col.len(host) } else { col.used_len(host) }),
        Some((a, b)) => row_range(ev(host, a, row), ev(host, b, row), col.len(host))?,
    };
    (lo <= hi).then_some((lo, hi))
}

/// The values of one column argument in `row`, and the 0-based sheet row of the first.
fn column_values(host: &dyn Host, f: &ColumnFn, arg: &ColumnArg<'_>, row: usize) -> (Vec<f64>, usize) {
    let Some((lo, hi)) = column_rows(host, f, arg, row) else { return (Vec::new(), 0) };
    let values = if f.masks { mask_flags(host, &arg.0, lo, hi) } else { arg.0.rows(host, lo, hi) };
    (values, lo - 1)
}

/// Whether the cells that a column function reads in `row` have their values, on a host that works in turn. The
/// function gets its columns as a whole, so it needs them all, also where one value of its result would not.
fn column_ready(host: &dyn Host, call: &ColumnCall<'_>, row: usize) -> bool {
    // A statistic of a column among the numbers has its value before the function reads its columns, so that they are
    // not read for nothing while it waits.
    for c in call.numbers.iter().filter(|c| matches!(c, C::Agg { .. } | C::AggBlock { .. })) {
        ev(host, c, row);
        if host.waits() {
            return false;
        }
    }
    let new = Cell::new(0);
    let mark = |k: usize| {
        new.set(0);
        let range = call.cols.get(k).or(call.cols.first()).and_then(|(_, r)| r.as_ref());
        let fixed = range.is_none_or(|(a, b)| matches!((&**a, &**b), (C::Num(_), C::Num(_))));
        if fixed { &call.done[k] } else { &new }
    };
    for (k, arg) in call.cols.iter().enumerate() {
        // Whether a cell is masked is known without its value.
        if call.f.masks {
            break;
        }
        // Without a range, where the last value stands is known once all are there.
        let rows = match &arg.1 {
            None => Some((1, arg.0.len(host))),
            Some(_) => column_rows(host, call.f, arg, row),
        };
        if host.waits() || rows.is_some_and(|(lo, hi)| lo <= hi && !arg.0.all_ready(host, lo - 1..hi, mark(k))) {
            return false;
        }
    }
    if let (Some(condition), Some(arg)) = (&call.condition, call.cols.first())
        && let Some((lo, hi)) = column_rows(host, call.f, arg, row)
    {
        let done = mark(call.cols.len());
        for at in done.get().max(lo - 1)..hi {
            // A row without a value or a text in the function's column is never counted: its condition is not read.
            if counted(host, call, arg, at) {
                holds(host, call, condition, at);
                if host.waits() {
                    return false;
                }
            }
            done.set(at + 1);
        }
    }
    true
}

/// Whether row `at` (0-based) of the function's column is counted: it has a value, or a text.
fn counted(host: &dyn Host, call: &ColumnCall<'_>, arg: &ColumnArg<'_>, at: usize) -> bool {
    let text = call.texts.as_ref().and_then(|r| host.text_cell(r, at)).is_some_and(|t| !t.is_empty());
    !arg.0.get(host, at).is_nan() || text
}

/// Whether the condition of a call holds at sheet row `at`. On a host that works in turn the value is kept for the row,
/// so a `rnd()` in it is drawn once; a condition over a range that changes from row to row is still the same at each row.
fn holds(host: &dyn Host, call: &ColumnCall<'_>, condition: &V<'_>, at: usize) -> bool {
    let known = call.truth.borrow().get(at).copied().unwrap_or(0);
    if known != 0 {
        return known == 2;
    }
    let value = truthy(ev_v(host, condition, at).number());
    // A value worked out while a cell had no value yet is not kept.
    if host.in_turn() && !host.waits() {
        let mut truth = call.truth.borrow_mut();
        if truth.len() <= at {
            truth.resize(at + 1, 0);
        }
        truth[at] = if value { 2 } else { 1 };
    }
    value
}

/// 1 for each masked cell of rows `lo..=hi` (1-based), 0 for the others.
fn mask_flags(host: &dyn Host, col: &Col<'_>, lo: usize, hi: usize) -> Vec<f64> {
    let masked = |k: usize| match col {
        Col::Cell(r) => host.cell_masked(r, k),
        _ => false,
    };
    (lo.saturating_sub(1)..hi).map(|k| f64::from(masked(k))).collect()
}

fn column_value(host: &dyn Host, call: &ColumnCall<'_>, row: usize) -> f64 {
    if host.in_turn() && call.cache.get().is_none() && !column_ready(host, call, row) {
        return NA;
    }
    // The columns as the function gets them, and the 0-based sheet row of the first one's first value.
    let read = || {
        let mut cols = Vec::with_capacity(call.cols.len() + 1);
        let mut first = 0;
        for (k, arg) in call.cols.iter().enumerate() {
            let (values, start) = column_values(host, call.f, arg, row);
            if k == 0 {
                first = start;
            }
            cols.push(values);
        }
        if let (true, Some((col, _))) = (call.f.masks, call.cols.first()) {
            cols.push(mask_flags(host, col, 1, col.len(host)));
        }
        if let Some(condition) = &call.condition
            && let Some(values) = cols.first_mut()
        {
            // A row without a value or a text in the function's column is never counted.
            let kept = values.iter().enumerate().filter_map(|(k, &x)| {
                let at = first + k;
                let text = call.texts.as_ref().and_then(|r| host.text_cell(r, at)).is_some_and(|t| !t.is_empty());
                ((!x.is_nan() || text) && holds(host, call, condition, at)).then_some(x)
            });
            *values = kept.collect();
        }
        (cols, first)
    };
    let numbers = || call.numbers.iter().map(|c| ev(host, c, row)).collect::<Vec<f64>>();
    // A statistic of whole columns that has its value stored is the same in every row (on a host that works in turn).
    let fixed = |c: &C<'_>| match c {
        C::Num(_) => true,
        C::Agg { so_far, .. } => so_far.all.get().is_some(),
        C::AggBlock { so_far: (_, value), .. } => value.get().is_some(),
        _ => false,
    };
    let cached = call.numbers.iter().all(fixed)
        && call.cols.iter().all(|(_, r)| r.as_ref().is_none_or(|(a, b)| fixed(a) && fixed(b)));
    let value = |v: &[f64]| v.get(if call.vector { row } else { 0 }).copied().unwrap_or(NA);
    // A result made with a cell that has no value yet is not kept.
    let result = |compute: &dyn Fn() -> Vec<f64>| {
        if let Some(v) = call.cache.get() {
            return value(v);
        }
        let v = compute();
        if cached && !host.waits() { value(call.cache.get_or_init(|| v)) } else { value(&v) }
    };
    let Some((place, c)) = &call.by_row else {
        return result(&|| (call.f.run)(&read().0, &numbers()));
    };
    if call.f.per_element.is_some() {
        // One value for each element of the first column, by the element's own row.
        return result(&|| {
            let (mut cols, first) = read();
            let elements = cols.first().map_or(0, Vec::len);
            cols.insert(*place, (first..first + elements).map(|r| ev(host, c, r)).collect());
            (call.f.run)(&cols, &numbers())
        });
    }
    // A looked-up value: the function gives one answer for each, so many rows are done in one pass.
    let run = |rows: std::ops::Range<usize>| {
        let (mut cols, _) = read();
        cols.insert(*place, rows.map(|r| ev(host, c, r)).collect());
        (call.f.run)(&cols, &numbers())
    };
    // A host that works in turn may not have the cells of the later rows, and this row does not need them.
    if !cached || (host.in_turn() && call.by_row_reads) {
        return run(row..row + 1).first().copied().unwrap_or(NA);
    }
    let mut looked = call.looked.borrow_mut();
    if row >= looked.len() {
        let done = looked.len();
        let more = run(done..(row + 1).max(2 * done).max(256));
        looked.extend(more);
    }
    looked.get(row).copied().unwrap_or(NA)
}

/// `lookup(x, keys, result, option[, case])`.
fn lookup_with<'h>(host: &'h dyn Host, seeds: &Cell<u64>, args: &[Node]) -> Result<LookupWith<'h>, ExprError> {
    let number = |n: &Node, what: &str, most: f64| {
        let c = build(host, seeds, n)?;
        let v = match &c {
            C::Num(v) => *v,
            // A statistic of a column is worked out now on a host that works in turn. If a cell it reads has no value
            // yet, the compile is given up and repeated later, so any value will do.
            C::Agg { .. } | C::AggBlock { .. } if host.in_turn() => {
                let v = ev(host, &c, 0);
                if host.waits() {
                    return Ok(0);
                }
                v
            }
            _ => NA,
        };
        if v.fract() == 0.0 && (0.0..=most).contains(&v) {
            Ok(v as u8)
        } else {
            Err(ExprError::at(n.pos(), format!("the {what} of lookup is a whole number from 0 to {most}")))
        }
    };
    Ok(LookupWith {
        keys: build_col(host, &args[1])?,
        key_ref: cell_ref(host, &args[1])?.0,
        result: build_col(host, &args[2])?,
        option: number(&args[3], "option", 2.0)?,
        case: args.get(4).map(|n| number(n, "case", 1.0)).transpose()? == Some(1),
        done: Cell::new(0),
    })
}

/// The result of the matching row, the first of equal ones. A text is looked up among the texts, without case unless
/// `case`; a number among the numbers, skipping text cells (a column without any number is compared as texts).
/// Empty cells are never the nearest smaller or larger text.
fn lookup_matching(host: &dyn Host, x: &Value, with: &LookupWith<'_>) -> f64 {
    let fold = |s: String| if with.case { s } else { s.to_lowercase() };
    let n = with.keys.len(host);
    // The best key can stand in any row.
    if host.in_turn() && !with.keys.all_ready(host, 0..n, &with.done) {
        return NA;
    }
    let texts = matches!(x, Value::Text(_)) || (0..n).all(|k| with.keys.get(host, k).is_nan());
    let found = if texts {
        let x = fold(match x {
            Value::Text(t) => t.clone(),
            Value::Num(v) => text::format_precision(*v, 15),
        });
        let keys = (0..n).map(|k| {
            let key = host.text_cell(&with.key_ref, k).unwrap_or_else(|| {
                let v = with.keys.get(host, k);
                if v.is_nan() { String::new() } else { text::format_general(v) }
            });
            (fold(key), k)
        });
        match with.option {
            0 => first_best(keys.filter(|(key, _)| !key.is_empty() && *key <= x), |a, b| a > b),
            1 => first_best(keys.filter(|(key, _)| !key.is_empty() && *key >= x), |a, b| a < b),
            _ => first_best(keys.filter(|(key, _)| *key == x), |_, _| false),
        }
    } else {
        let x = x.number();
        if x.is_nan() {
            return NA;
        }
        let keys = (0..n).map(|k| (with.keys.get(host, k), k)).filter(|(key, _)| !key.is_nan());
        match with.option {
            0 => first_best(keys.filter(|(key, _)| *key <= x), |a, b| a > b),
            1 => first_best(keys.filter(|(key, _)| *key >= x), |a, b| a < b),
            _ => first_best(keys, |a, b| (a - x).abs() < (b - x).abs()),
        }
    };
    found.map_or(NA, |k| with.result.get(host, k))
}

/// The row of the best key, the first of those that none is better than.
fn first_best<K>(keys: impl Iterator<Item = (K, usize)>, better: impl Fn(&K, &K) -> bool) -> Option<usize> {
    keys.reduce(|best, next| if better(&next.0, &best.0) { next } else { best }).map(|(_, k)| k)
}

// ---------------------------------------------------------------------------------------------
// Formulas with text: a second, slower evaluator that works on `Value`s
// ---------------------------------------------------------------------------------------------

/// Whether a subtree contains a text construct: a string, `col(A)$` or a string function.
fn explicit_text(n: &Node) -> bool {
    let mut found = false;
    n.walk_if(&mut |m| {
        found |= matches!(
            m.kind,
            Kind::Str(_)
                | Kind::Text(_)
                | Kind::Label { text: true, .. }
                | Kind::Parameter { text: true, .. }
                | Kind::Call { func: Func::Str(_), .. }
        );
        // The texts of a condition stay within it.
        !matches!(m.kind, Kind::Condition(_))
    });
    found
}

/// Whether the value of a node is a text by its construction (a string, `col(A)$`, a function
/// that returns text, a join with `+`).
fn is_str(n: &Node) -> bool {
    match &n.kind {
        Kind::Str(_) | Kind::Text(_) | Kind::Label { text: true, .. } | Kind::Parameter { text: true, .. } => true,
        Kind::Once(a) => is_str(a),
        Kind::Call { func: Func::Str(f), .. } => f.returns_text(),
        Kind::Binary(BinOp::Add, a, b) => is_str(a) || is_str(b),
        Kind::Cond(_, a, b) => is_str(a) || is_str(b),
        Kind::Call { func: Func::IfElse, args } => is_str(&args[1]) || is_str(&args[2]),
        Kind::Call { func: Func::IfNa, args } => is_str(&args[0]) || is_str(&args[1]),
        Kind::Call { func: Func::Switch, args } => logic::switch_results(args).any(is_str),
        _ => false,
    }
}

/// Whether the value of a node could be a bare read of a text column (the whole formula, or a
/// branch of `?:`), which copies the text as it is.
fn bare_text_read(host: &dyn Host, n: &Node) -> bool {
    match &n.kind {
        Kind::Col { r, .. } => host.column_has_text(r),
        Kind::Index { base, .. } => bare_text_read(host, base),
        Kind::Once(a) => bare_text_read(host, a),
        Kind::Cond(_, a, b) => bare_text_read(host, a) || bare_text_read(host, b),
        Kind::Call { func: Func::IfElse, args } => bare_text_read(host, &args[1]) || bare_text_read(host, &args[2]),
        Kind::Call { func: Func::IfNa, args } => bare_text_read(host, &args[0]) || bare_text_read(host, &args[1]),
        Kind::Call { func: Func::Switch, args } => logic::switch_results(args).any(|a| bare_text_read(host, a)),
        _ => false,
    }
}

/// Whether a subtree needs the text evaluator. `free` says that a bare column read may stay a
/// text (the whole formula, an argument of a string function, an operand next to a string).
/// Elsewhere a bare column is a number, and text in it is missing, as in Origin.
fn needs_v(host: &dyn Host, n: &Node, free: bool) -> bool {
    explicit_text(n) || (free && bare_text_read(host, n))
}

/// Whether the whole formula needs the text evaluator.
fn is_dynamic(host: &dyn Host, n: &Node) -> bool {
    needs_v(host, n, true)
}

enum V<'h> {
    Once(Box<V<'h>>),
    Num(C<'h>),
    /// A number as the text it is written as; a text as it is.
    AsText(Box<V<'h>>),
    /// The values of `sum` or `diff` joined after a text: nothing past the last value.
    Appended(C<'h>),
    /// A piece that a join inside a function argument or a comparison leaves out of the first row.
    NotFirst(Box<V<'h>>),
    /// `lookup` of a text.
    Lookup(Box<V<'h>>, Keys<'h>, Col<'h>),
    /// `lookup` of a text with a match option.
    LookupWith(Box<V<'h>>, Box<LookupWith<'h>>),
    Str(String),
    /// A cell read bare: its text if it is a text cell, else its number.
    Cell(ColumnRef, Option<Box<V<'h>>>),
    /// `col(A)$`.
    TextOf(ColumnRef, Option<Box<V<'h>>>),
    /// A numeric cell formatted according to its column (`text(col(A))`).
    Displayed(ColumnRef, Option<Box<V<'h>>>),
    WorksheetCell(ColumnRef, Box<V<'h>>, Option<String>),
    Unary(UnOp, Box<V<'h>>),
    Bin(BinOp, Box<V<'h>>, Box<V<'h>>),
    Cond(Box<V<'h>>, Box<V<'h>>, Box<V<'h>>),
    IfNa(Box<V<'h>>, Box<V<'h>>),
    /// As `C::Switch`; the flag says that a pair is compared as texts.
    Switch(Box<V<'h>>, Vec<(V<'h>, bool, V<'h>)>, Box<V<'h>>),
    U(F1, Box<V<'h>>),
    B(F2, Box<V<'h>>, Box<V<'h>>),
    N(FnN, Vec<V<'h>>),
    MinMax(bool, Vec<V<'h>>),
    Str1(StrFn, Vec<V<'h>>),
}

fn read_label(host: &dyn Host, r: &ColumnRef, label: ColumnLabel, pos: usize) -> Result<String, ExprError> {
    if !host.has_column(r) {
        return Err(ExprError::at(pos, format!("unknown column {r}")));
    }
    Ok(host.column_label(r, label).unwrap_or_default())
}

fn read_parameter(host: &dyn Host, r: &ColumnRef, name: &str, pos: usize) -> Result<String, ExprError> {
    if !host.has_column(r) {
        return Err(ExprError::at(pos, format!("unknown column {r}")));
    }
    Ok(host.column_parameter(r, name).unwrap_or_default())
}

fn cell_ref(host: &dyn Host, n: &Node) -> Result<(ColumnRef, Option<Node>), ExprError> {
    let (col, idx) = match &n.kind {
        Kind::Index { base, idx } => (&**base, Some((**idx).clone())),
        _ => (n, None),
    };
    let Kind::Col { r, pos } = &col.kind else {
        return Err(ExprError::general("internal error: expected a column reference"));
    };
    if !host.has_column(r) {
        return Err(ExprError::at(*pos, format!("unknown column {r}")));
    }
    Ok((r.clone(), idx))
}

/// `free`: see [`needs_v`]. `nested`: the node is inside a function argument or an operand of `==` or `!=`.
fn build_v<'h>(host: &'h dyn Host, seeds: &Cell<u64>, n: &Node, free: bool, nested: bool) -> Result<V<'h>, ExprError> {
    grow_stack(|| build_v_inner(host, seeds, n, free, nested))
}

fn build_v_inner<'h>(
    host: &'h dyn Host,
    seeds: &Cell<u64>,
    n: &Node,
    free: bool,
    nested: bool,
) -> Result<V<'h>, ExprError> {
    if !needs_v(host, n, free) {
        return Ok(V::Num(build(host, seeds, n)?));
    }
    let b = |n: &Node, free: bool| build_v(host, seeds, n, free, nested).map(Box::new);
    let arg = |n: &Node, free: bool| build_v(host, seeds, n, free, true).map(Box::new);
    let list = |args: &[Node]| args.iter().map(|a| build_v(host, seeds, a, false, true)).collect::<Result<Vec<_>, _>>();
    Ok(match &n.kind {
        Kind::Str(s) => V::Str(s.clone()),
        // `%()` is substituted before the formula runs, so what is around it does not count.
        Kind::Once(a) => V::Once(Box::new(build_v(host, seeds, a, free, false)?)),
        Kind::Label { r, label, text: true } => V::Str(read_label(host, r, *label, n.pos())?),
        Kind::Parameter { r, name, text: true } => V::Str(read_parameter(host, r, name, n.pos())?),
        Kind::Text(inner) => {
            let (r, idx) = cell_ref(host, inner)?;
            V::TextOf(r, idx.map(|i| b(&i, false)).transpose()?)
        }
        Kind::Col { .. } | Kind::Index { .. } => {
            let (r, idx) = cell_ref(host, n)?;
            V::Cell(r, idx.map(|i| b(&i, false)).transpose()?)
        }
        Kind::Unary(op, a) => V::Unary(*op, b(a, false)?),
        Kind::Binary(BinOp::Pow, x, y) if host.fitting_power() => V::B(funcs::fitting_pow, b(x, false)?, b(y, false)?),
        Kind::Binary(op, x, y)
            if host.query_comparisons() && funcs::query_compare(*op).is_some() && !is_str(x) && !is_str(y) =>
        {
            V::B(funcs::query_compare(*op).expect("an ordered comparison"), b(x, false)?, b(y, false)?)
        }
        Kind::Binary(op, x, y)
            if !host.query_comparisons() && (is_str(x) || is_str(y)) && text_comparison(*op, x, y).is_some() =>
        {
            match text_comparison(*op, x, y).expect("a comparison of texts") {
                Comparison::Nothing => V::Num(C::Num(NA)),
                Comparison::Numbers => {
                    let number = |n: &Node| {
                        if is_str(n) { compared_number(host, seeds, n, nested).map(Box::new) } else { b(n, false) }
                    };
                    V::Bin(*op, number(x)?, number(y)?)
                }
                // A number written out or calculated over columns is compared as the text it is written as (measured:
                // `col(A)$==col(A)` is 1); a single cell such as `col(A)[1]` equals no text.
                Comparison::Texts => {
                    let text = |n: &Node| {
                        let written = !is_str(n) && (reads_whole_column(n) || matches!(n.kind, Kind::Num(_)));
                        arg(n, true).map(|v| if written { Box::new(V::AsText(v)) } else { v })
                    };
                    V::Bin(*op, text(x)?, text(y)?)
                }
            }
        }
        Kind::Binary(op, x, y) => {
            let joined = matches!(op, BinOp::Add | BinOp::Eq | BinOp::Ne) && (is_str(x) || is_str(y));
            // Two bare columns are compared as numbers, where a text cell is missing (measured:
            // `col(B)==col(C)` of the texts x and y is 1).
            let bare = |n: &Node| matches!(n.kind, Kind::Col { .. } | Kind::Index { .. });
            if matches!(op, BinOp::Eq | BinOp::Ne) && bare(x) && bare(y) {
                return build(host, seeds, n).map(V::Num);
            }
            // After a text with a value in every row, `col(B)$+(y1+y2)` is `col(B)$+y1+y2` when `y1` is a text with a
            // value of its own: `col(B)$+("x"+col(A))` appends both, though `"x"+col(A)` alone is empty, and
            // `col(B)$+(col(A)+"x")` appends nothing (measured).
            if let Kind::Binary(BinOp::Add, y1, y2) = &y.kind
                && *op == BinOp::Add
                && is_str(x)
                && is_str(y1)
                && has_value(y1)
                && whole_text(x)
            {
                let head = Node::new(Kind::Binary(BinOp::Add, x.clone(), y1.clone()), n.pos())?;
                let all = Node::new(Kind::Binary(BinOp::Add, Box::new(head), y2.clone()), n.pos())?;
                return build_v(host, seeds, &all, free, nested);
            }
            let operand = |n: &Node| if matches!(op, BinOp::Eq | BinOp::Ne) { arg(n, joined) } else { b(n, joined) };
            if *op == BinOp::Add && is_str(x) && (!is_str(y) || is_choice(y)) {
                // A number is added to a text only when the text has a value of its own in every row, as
                // `col(B)$` has and `"v="` or `col(B)[1]$` have not: `"v="+col(A)` is empty (measured).
                if !whole_text(x) {
                    return Ok(V::Num(C::Num(NA)));
                }
                return Ok(match appended(host, seeds, y, nested)? {
                    Some(piece) => V::Bin(*op, operand(x)?, Box::new(piece)),
                    None => *operand(x)?,
                });
            }
            if *op == BinOp::Add && is_str(x) && is_str(y) {
                if vanishes(n) {
                    return Ok(V::Num(C::Num(NA)));
                }
                // A later text with a value in every row brings back what `vanishes` would have dropped:
                // `"v"+("u"+"w")+col(B)$` is `vuw` and the cell.
                if !whole_text(x) && !has_value(x) {
                    return Ok(V::Num(C::Num(NA)));
                }
                if vanishes(x) {
                    return Ok(V::Bin(*op, Box::new(joined_as_written(host, seeds, x, nested)?), b(y, true)?));
                }
            }
            // A number before a text is nothing, and so is a column read bare there, whatever its cells
            // hold (measured: `col(B)+col(B)$` of a text column is empty).
            if *op == BinOp::Add && !is_str(x) && is_str(y) {
                return Ok(V::Num(C::Num(NA)));
            }
            V::Bin(*op, operand(x)?, operand(y)?)
        }
        Kind::Cond(c, x, y) => V::Cond(b(c, false)?, b(x, free)?, b(y, free)?),
        Kind::Call { func, args } => match *func {
            Func::Str(f) => {
                if f == StrFn::WorksheetCell {
                    let (r, _) = cell_ref(host, &args[0])?;
                    let format = args.get(2).map(|n| match &n.kind {
                        Kind::Str(s) => s.clone(),
                        _ => unreachable!("worksheet formats are static strings"),
                    });
                    V::WorksheetCell(r, arg(&args[1], false)?, format)
                } else if f == StrFn::Text
                    && args.len() == 1
                    && matches!(args[0].kind, Kind::Col { .. } | Kind::Index { .. })
                {
                    let (r, idx) = cell_ref(host, &args[0])?;
                    V::Displayed(r, idx.map(|i| b(&i, false)).transpose()?)
                } else if f == StrFn::Text && matches!(args[0].kind, Kind::Call { func: Func::IfNa, .. }) {
                    // `ifna(v, other)$`: the value as it is without the `$`, texts of a column kept, then written.
                    let mut list = vec![*b(&args[0], true)?];
                    for a in &args[1..] {
                        list.push(*arg(a, true)?);
                    }
                    V::Str1(f, list)
                } else {
                    let list = args
                        .iter()
                        .enumerate()
                        .map(|(i, a)| build_v(host, seeds, a, f.text_arg(i), true))
                        .collect::<Result<Vec<_>, _>>()?;
                    V::Str1(f, list)
                }
            }
            Func::Lookup if args.len() > 3 => {
                V::LookupWith(arg(&args[0], true)?, Box::new(lookup_with(host, seeds, args)?))
            }
            Func::Lookup => {
                let refs = lookup_keys(host, &args[1])?;
                let result = build_col(host, args.get(2).unwrap_or(&args[1]))?;
                V::Lookup(arg(&args[0], true)?, refs, result)
            }
            Func::Column(_) => V::Num(build(host, seeds, n)?),
            Func::U(f) => V::U(f, arg(&args[0], false)?),
            Func::B(f) => V::B(funcs::power_for(f, host.fitting_power()), arg(&args[0], false)?, arg(&args[1], false)?),
            Func::DateArg => V::Num(build(host, seeds, n)?),
            Func::N(f, _) | Func::Span(f, ..) => V::N(f, list(args)?),
            Func::MinMax { max } => V::MinMax(max, list(args)?),
            Func::IfElse => V::Cond(b(&args[0], false)?, b(&args[1], free)?, b(&args[2], free)?),
            Func::IfNa => V::IfNa(b(&args[0], free)?, b(&args[1], free)?),
            Func::Switch => {
                let pairs = args[1..args.len() - 1].as_chunks::<2>().0.iter().map(|p| {
                    let as_texts = is_str(&args[0]) || is_str(&p[0]);
                    Ok((*arg(&p[0], true)?, as_texts, *b(&p[1], free)?))
                });
                let pairs = pairs.collect::<Result<_, ExprError>>()?;
                V::Switch(arg(&args[0], true)?, pairs, b(&args[args.len() - 1], free)?)
            }
            _ => return Err(ExprError::at(n.pos(), "text cannot be used in this function")),
        },
        Kind::Num(_)
        | Kind::Var { .. }
        | Kind::Range { .. }
        | Kind::Condition(_)
        | Kind::Label { text: false, .. }
        | Kind::Parameter { text: false, .. } => build(host, seeds, n).map(V::Num)?,
    })
}

/// A text as an operand of a comparison of numbers (measured). Only the `$` read of a whole column has a number, the
/// number of its cell in full: a literal, a label, `col(A)[1]$`, `text()`, a join and a text cell are missing,
/// whatever digits they hold. A `?:` takes the chosen branch.
fn compared_number<'h>(host: &'h dyn Host, seeds: &Cell<u64>, n: &Node, nested: bool) -> Result<V<'h>, ExprError> {
    let branch = |n: &Node| {
        grow_stack(|| {
            if is_str(n) {
                compared_number(host, seeds, n, nested).map(Box::new)
            } else {
                build_v(host, seeds, n, false, nested).map(Box::new)
            }
        })
    };
    Ok(match &n.kind {
        Kind::Text(inner) if matches!(inner.kind, Kind::Col { .. }) => V::Num(build(host, seeds, inner)?),
        Kind::Cond(c, x, y) => V::Cond(Box::new(build_v(host, seeds, c, false, nested)?), branch(x)?, branch(y)?),
        Kind::Call { func: Func::IfElse, args } => {
            V::Cond(Box::new(build_v(host, seeds, &args[0], false, nested)?), branch(&args[1])?, branch(&args[2])?)
        }
        Kind::Call { func: Func::Switch, args } => {
            let pairs = args[1..args.len() - 1].as_chunks::<2>().0.iter().map(|p| {
                let as_texts = is_str(&args[0]) || is_str(&p[0]);
                Ok((build_v(host, seeds, &p[0], true, true)?, as_texts, *branch(&p[1])?))
            });
            let pairs = pairs.collect::<Result<_, ExprError>>()?;
            let x = Box::new(build_v(host, seeds, &args[0], true, true)?);
            V::Switch(x, pairs, branch(&args[args.len() - 1])?)
        }
        _ => V::Num(C::Num(NA)),
    })
}

/// Whether a text has a value of its own: `"x"` and `"x"+"y"` have, `"x"+col(A)` and `col(A)+"x"` have not.
fn has_value(n: &Node) -> bool {
    grow_stack(|| match &n.kind {
        Kind::Binary(BinOp::Add, a, b) => {
            is_str(a) && has_value(a) && (reads_whole_column(a) || is_str(b) && has_value(b))
        }
        _ => true,
    })
}

/// Whether a text has a value of its own in every row, read from a column as a whole: `col(B)$`,
/// `upper(col(B))`, `"x"+col(B)$`, `col(B)$+col(A)`, but not `"v="+col(A)` or `col(B)[1]$`.
fn whole_text(n: &Node) -> bool {
    grow_stack(|| match &n.kind {
        Kind::Binary(BinOp::Add, a, b) => is_str(a) && (whole_text(a) || has_value(a) && whole_text(b)),
        _ => is_str(n) && reads_whole_column(n),
    })
}

/// Whether a join of texts is empty: none of them has a value in every row, and one after the first stands in
/// parentheses or comes from a function (measured: `"v"+("u"+"w")`, `col(B)[1]$+("x")` and
/// `col(B)[1]$+upper("a")` are empty, `"v"+"u"` is not).
fn vanishes(n: &Node) -> bool {
    grow_stack(|| match &n.kind {
        Kind::Binary(BinOp::Add, x, y) => {
            !whole_text(n) && is_str(x) && is_str(y) && (!appends_to_constant(x, y) || vanishes(x))
        }
        _ => false,
    })
}

/// A join that [`vanishes`], made all the same.
fn joined_as_written<'h>(host: &'h dyn Host, seeds: &Cell<u64>, n: &Node, nested: bool) -> Result<V<'h>, ExprError> {
    match &n.kind {
        Kind::Binary(BinOp::Add, x, y) if vanishes(n) => Ok(V::Bin(
            BinOp::Add,
            Box::new(grow_stack(|| joined_as_written(host, seeds, x, nested))?),
            Box::new(build_v(host, seeds, y, true, nested)?),
        )),
        _ => build_v(host, seeds, n, true, nested),
    }
}

/// Whether the text `y` is added to the text `x`, which has no value of its own in every row.
fn appends_to_constant(x: &Node, y: &Node) -> bool {
    // Origin leaves a text function of constants alone empty, which Argos fills; a join of them is filled too.
    fn of_constants(n: &Node) -> bool {
        grow_stack(|| match &n.kind {
            Kind::Str(_) | Kind::Num(_) => true,
            Kind::Unary(_, a) => of_constants(a),
            Kind::Binary(BinOp::Add, a, b) => of_constants(a) && of_constants(b),
            Kind::Call { args, .. } => args.iter().all(of_constants),
            _ => false,
        })
    }
    let function = matches!(y.kind, Kind::Call { func: Func::Str(_), .. });
    whole_text(y) || (y.parens == 0 && (!function || of_constants(x) && of_constants(y)))
}

/// How a comparison with a text on either side is made.
enum Comparison {
    Texts,
    /// As numbers, where a text is missing.
    Numbers,
    /// An empty column.
    Nothing,
}

/// The rules of Origin's column formulas, or `None` when `op` is no comparison (all measured).
///
/// An ordered comparison is made of numbers. It gives nothing when the left operand is a text with a value in
/// every row, or a constant (a text or a number) beside a text.
///
/// `==` and `!=` compare texts when one side is a text as written: without its parentheses it starts with a
/// quote or ends with `$`. Otherwise they compare numbers, and give nothing when the left operand is a text
/// calculated over columns, such as `col(B)$+col(A)` or `upper(col(B))`, or a constant beside one.
fn text_comparison(op: BinOp, x: &Node, y: &Node) -> Option<Comparison> {
    let constant = |n: &Node| !reads_whole_column(n);
    let text = |n: &Node| whole_text(n) || (constant(n) && is_str(n));
    let nothing = match op {
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => whole_text(x) || (constant(x) && text(y)),
        BinOp::Eq | BinOp::Ne => {
            if written_as_text(x) || written_as_text(y) {
                return Some(Comparison::Texts);
            }
            whole_text(x) || (constant(x) && whole_text(y))
        }
        _ => return None,
    };
    Some(if nothing { Comparison::Nothing } else { Comparison::Numbers })
}

/// See [`text_comparison`]. A `?:` with a text, which Origin leaves empty and Argos fills, counts too.
fn written_as_text(n: &Node) -> bool {
    fn starts_with_quote(n: &Node) -> bool {
        grow_stack(|| match &n.kind {
            Kind::Str(_) | Kind::Once(_) => true,
            Kind::Binary(BinOp::Add, a, _) => a.parens == 0 && starts_with_quote(a),
            _ => false,
        })
    }
    fn ends_with_dollar(n: &Node) -> bool {
        grow_stack(|| match &n.kind {
            Kind::Text(_) | Kind::Label { text: true, .. } | Kind::Parameter { text: true, .. } | Kind::Once(_) => true,
            Kind::Binary(BinOp::Add, _, b) => b.parens == 0 && ends_with_dollar(b),
            _ => false,
        })
    }
    let choice = matches!(n.kind, Kind::Cond(..) | Kind::Call { func: Func::IfElse | Func::Switch, .. }) && is_str(n);
    choice || (n.parens <= 1 && (starts_with_quote(n) || ends_with_dollar(n)))
}

/// `?:`, which after a text is chosen by the rule of [`condition_of_appended`].
fn is_choice(n: &Node) -> bool {
    matches!(n.kind, Kind::Cond(..))
}

/// What `y` in `col(B)$+y` adds, if it is not nothing: a text as it is; a column as its cell (signs are dropped,
/// and so is a row subscript that depends on the row: `+-col(A)` and `+col(A)[i+1]` add `col(A)`); `sum` and
/// `diff` as their values; for `?:` what the chosen branch adds. Another number adds nothing (all measured).
/// Inside a function argument or a comparison the first row gets no column, `sum` or `diff`.
fn appended<'h>(host: &'h dyn Host, seeds: &Cell<u64>, y: &Node, nested: bool) -> Result<Option<V<'h>>, ExprError> {
    if let Kind::Cond(c, a, b) = &y.kind {
        let c = build_v(host, seeds, &condition_of_appended(c)?, false, nested)?;
        let part = |n: &Node| {
            grow_stack(|| appended(host, seeds, n, nested))
                .map(|p| Box::new(p.unwrap_or_else(|| V::Str(String::new()))))
        };
        return Ok(Some(V::Cond(Box::new(c), part(a)?, part(b)?)));
    }
    if is_str(y) {
        return build_v(host, seeds, y, true, nested).map(Some);
    }
    let mut at = y;
    while let Kind::Unary(UnOp::Neg | UnOp::Plus, a) = &at.kind {
        at = a;
    }
    let piece = match &at.kind {
        Kind::Col { .. } => V::TextOf(cell_ref(host, at)?.0, None),
        Kind::Index { base, idx } if matches!(base.kind, Kind::Col { .. }) && uses_row(idx) => {
            V::TextOf(cell_ref(host, base)?.0, None)
        }
        Kind::Call { func: Func::Vec(VecFn::Cumsum | VecFn::Diff), .. } => V::Appended(build(host, seeds, at)?),
        _ => return Ok(None),
    };
    Ok(Some(if nested { V::NotFirst(Box::new(piece)) } else { piece }))
}

/// The condition of a `?:` that is appended to a text, as Origin evaluates it (measured): a column, `sum` or
/// `diff` that the condition reads itself is a missing value (which compares as -1.23456789e-300), so that
/// `col(B)$+(col(C)>0?"p":"n")` ends in `n` on every row; `i`, `col(C)[1]` and what a function other than `sum`
/// and `diff` reads are the real values.
fn condition_of_appended(n: &Node) -> Result<Node, ExprError> {
    grow_stack(|| {
        let go = |n: &Node| condition_of_appended(n).map(Box::new);
        let kind = match &n.kind {
            Kind::Col { .. } | Kind::Call { func: Func::Vec(VecFn::Cumsum | VecFn::Diff), .. } => Kind::Num(NA),
            Kind::Index { idx, .. } if uses_row(idx) => Kind::Num(NA),
            Kind::Unary(op, a) => Kind::Unary(*op, go(a)?),
            Kind::Binary(op, a, b) => Kind::Binary(*op, go(a)?, go(b)?),
            Kind::Cond(a, b, c) => Kind::Cond(go(a)?, go(b)?, go(c)?),
            _ => return Ok(n.clone()),
        };
        Node::new(kind, n.pos())
    })
}

fn uses_row(n: &Node) -> bool {
    let mut found = false;
    n.walk(&mut |m| found |= matches!(&m.kind, Kind::Var { name, .. } if name.eq_ignore_ascii_case("i")));
    found
}

/// The 0-based row an optional subscript points at; `None` when it is missing or out of range.
fn subscript(host: &dyn Host, idx: &Option<Box<V<'_>>>, row: usize) -> Option<usize> {
    let Some(i) = idx else {
        return Some(row);
    };
    let r = ev_v(host, i, row).number().round();
    (1.0..=4.0e15).contains(&r).then(|| r as usize - 1)
}

fn ev_v(host: &dyn Host, v: &V<'_>, row: usize) -> Value {
    grow_stack(|| ev_v_inner(host, v, row))
}

fn ev_v_inner(host: &dyn Host, v: &V<'_>, row: usize) -> Value {
    let num = |v: &V<'_>| ev_v(host, v, row).number();
    match v {
        V::Num(c) => Value::Num(ev(host, c, row)),
        V::Str(s) => Value::Text(s.clone()),
        V::Once(a) => ev_v(host, a, 0),
        V::AsText(a) => match ev_v(host, a, row) {
            Value::Num(x) => Value::Text(text::format_general(x)),
            text => text,
        },
        V::Appended(c) => {
            // A missing value within the values is `--`, as a missing cell is; the others are written in full.
            let x = match c {
                C::Vector { .. } => vector_value(host, c, row),
                _ => Some(ev(host, c, row)),
            };
            Value::Text(x.map_or_else(String::new, |x| text::format_precision(x, 15)))
        }
        V::NotFirst(a) => {
            if row == 0 {
                Value::Text(String::new())
            } else {
                ev_v(host, a, row)
            }
        }
        V::Lookup(x, refs, result) => {
            let x = match ev_v(host, x, row) {
                Value::Text(t) => t,
                Value::Num(x) => text::format_precision(x, 15),
            };
            Value::Num(lookup(host, &x, refs, result))
        }
        V::LookupWith(x, with) => Value::Num(lookup_matching(host, &ev_v(host, x, row), with)),
        V::Cell(r, idx) => {
            let Some(k) = subscript(host, idx, row) else {
                return Value::Num(NA);
            };
            match host.text_cell(r, k) {
                Some(t) => Value::Text(t),
                None => Value::Num(host.cell(r, k).unwrap_or(NA)),
            }
        }
        V::TextOf(r, idx) => {
            let Some(k) = subscript(host, idx, row) else {
                return Value::Text(String::new());
            };
            Value::Text(match host.text_cell(r, k) {
                Some(t) => t,
                None => host.cell(r, k).map_or_else(String::new, text::format_general),
            })
        }
        V::Displayed(r, idx) => {
            let Some(k) = subscript(host, idx, row) else { return Value::Text("--".into()) };
            Value::Text(
                host.formatted_numeric_cell(r, k)
                    .unwrap_or_else(|| text::format_general(host.cell(r, k).unwrap_or(NA))),
            )
        }
        V::WorksheetCell(r, index, format) => {
            let index = num(index);
            if !(1.0..=4.0e15).contains(&index) {
                return Value::Text("###".into());
            }
            let k = index.round() as usize - 1;
            if let Some(text) = host.text_cell(r, k) {
                return Value::Text(text);
            }
            let Some(x) = host.cell(r, k) else { return Value::Text(String::new()) };
            let format = format.as_deref().unwrap_or("").trim();
            Value::Text(if format.is_empty() {
                text::format_precision(x, 15)
            } else if format.eq_ignore_ascii_case("W") {
                host.formatted_numeric_cell(r, k).unwrap_or_else(|| text::format_general(x))
            } else {
                text::format_number(x, format)
            })
        }
        V::Unary(op, a) => {
            let x = num(a);
            Value::Num(match op {
                UnOp::Neg => -x,
                UnOp::Plus => x,
                UnOp::Not => f64::from(!truthy(x)),
            })
        }
        V::Bin(op, a, b) => bin_value(*op, ev_v(host, a, row), ev_v(host, b, row), host.query_comparisons()),
        V::Cond(c, a, b) => {
            if truthy(num(c)) {
                ev_v(host, a, row)
            } else {
                ev_v(host, b, row)
            }
        }
        V::IfNa(a, b) => match ev_v(host, a, row) {
            // `--` is how a missing cell reads as text.
            Value::Text(s) if !s.is_empty() && s != "--" => Value::Text(s),
            Value::Num(x) if !x.is_nan() => Value::Num(x),
            _ => ev_v(host, b, row),
        },
        V::Switch(x, pairs, default) => {
            let x = ev_v(host, x, row);
            let found = pairs.iter().find(|(v, as_texts, _)| {
                // Texts without case, a number beside a text as it is written; two numbers as `==` takes them.
                let side = |v: Value| match v {
                    Value::Num(n) if *as_texts => Value::Text(text::format_general(n)),
                    Value::Text(_) if !*as_texts => Value::Num(NA),
                    v => v,
                };
                let v = side(ev_v(host, v, row));
                truthy(bin_value(BinOp::Eq, side(x.clone()), v, false).number())
            });
            ev_v(host, found.map_or(default, |(_, _, result)| result), row)
        }
        V::U(f, a) => Value::Num(funcs::finite(f(num(a)))),
        V::B(f, a, b) => Value::Num(funcs::finite(f(num(a), num(b)))),
        V::N(f, args) => Value::Num(call_n(*f, args, num)),
        V::MinMax(max, args) => {
            let mut it = args.iter().map(num);
            let first = it.next().unwrap_or(NA);
            Value::Num(if *max { it.fold(first, max2) } else { it.fold(first, min2) })
        }
        V::Str1(f, args) => text::apply(*f, args.iter().map(|a| text::clip(ev_v(host, a, row))).collect()),
    }
}

/// A binary operator on values. Text is missing in arithmetic and ordered comparisons; `==` and
/// `!=` compare two texts; `+` joins texts, and a number added to a text adds nothing (Origin).
/// `query`: the host's [`Host::query_comparisons`], so that an ordered comparison of two numbers follows the query
/// rule here too (a comparison whose operand may be text is built as `V::Bin`, T692).
fn bin_value(op: BinOp, a: Value, b: Value, query: bool) -> Value {
    match (a, b) {
        (Value::Num(x), Value::Num(y)) => Value::Num(match funcs::query_compare(op).filter(|_| query) {
            Some(compare) => compare(x, y),
            None => apply_bin(op, x, y),
        }),
        (a, b) => match op {
            // The left operand decides (measured): a text plus a number is the text, a number plus
            // a text is missing.
            BinOp::Add => match (a, b) {
                // `char(0)` ends a text: nothing joined after it shows.
                (Value::Text(x), Value::Text(y)) => Value::Text(if x.ends_with('\0') { x } else { x + &y }),
                (Value::Text(x), _) => Value::Text(x),
                _ => Value::Num(NA),
            },
            // Origin's `==` of texts ignores the case (measured: `col(B)$=="Ab"` is 1 for `ab`).
            BinOp::Eq | BinOp::Ne => {
                let (a, b) = (text::clip(a), text::clip(b));
                let same = matches!((&a, &b), (Value::Text(x), Value::Text(y)) if x.to_lowercase() == y.to_lowercase());
                Value::Num(f64::from(same == (op == BinOp::Eq)))
            }
            BinOp::And | BinOp::Or => Value::Num(apply_bin(op, a.number(), b.number())),
            _ => Value::Num(NA),
        },
    }
}
