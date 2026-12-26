use crate::{ColumnRef, Expr, Host, SimpleHost};
use std::cell::Cell;

/// A host that has the values of its two columns one after another, in the order in which they are asked for.
struct InTurn {
    data: [Vec<f64>; 2],
    ready: std::cell::RefCell<[Vec<bool>; 2]>,
    /// The cell that the last evaluation missed first.
    needed: Cell<Option<(usize, usize)>>,
    reads: Cell<usize>,
}

impl InTurn {
    fn column(col: &ColumnRef) -> usize {
        usize::from(*col == ColumnRef::Short("B".into()))
    }
}

impl Host for InTurn {
    fn variable(&self, _: &str) -> Option<f64> {
        None
    }

    fn cell(&self, col: &ColumnRef, row: usize) -> Option<f64> {
        let c = Self::column(col);
        self.reads.set(self.reads.get() + 1);
        let v = *self.data[c].get(row)?;
        if self.ready.borrow()[c][row] {
            return Some(v);
        }
        if self.needed.get().is_none() {
            self.needed.set(Some((c, row)));
        }
        Some(f64::NAN)
    }

    fn column_len(&self, col: &ColumnRef) -> usize {
        self.data[Self::column(col)].len()
    }

    fn in_turn(&self) -> bool {
        true
    }

    fn ready(&self, col: &ColumnRef, rows: std::ops::Range<usize>) -> usize {
        let ready = &self.ready.borrow()[Self::column(col)];
        rows.clone().find(|r| !ready[*r]).unwrap_or(rows.end)
    }

    fn waits(&self) -> bool {
        self.needed.get().is_some()
    }

    fn named_block(&self, name: &str) -> Option<(Vec<ColumnRef>, usize, usize)> {
        (name == "Blk").then(|| (vec![ColumnRef::Short("A".into()), ColumnRef::Short("B".into())], 2, 5))
    }

    fn named_range(&self, name: &str) -> Option<(ColumnRef, usize, usize)> {
        (name == "Part").then(|| (ColumnRef::Short("A".into()), 2, 90))
    }
}

/// T821: on a host that works in turn every formula has the value it has on any other host, needs only cells that
/// its value depends on, and a function of a whole column reads it about once.
#[test]
fn formulas_of_a_host_that_works_in_turn() {
    const N: usize = 300;
    let a: Vec<f64> = (0..N).map(|i| if i % 7 == 3 { f64::NAN } else { (i as f64 * 1.37) % 11.0 }).collect();
    let mut b: Vec<f64> = (0..N).map(|i| ((i * 5) % N) as f64).collect();
    b[N - 2..].fill(f64::NAN);
    let cols = vec![ColumnRef::Short("A".into()), ColumnRef::Short("B".into())];
    let host = SimpleHost::new().short("A", &a).short("B", &b).block("Blk", cols, 2, 5).range(
        "Part",
        ColumnRef::Short("A".into()),
        2,
        90,
    );
    // The formula, and whether a row needs the rows below it.
    for (src, below) in [
        ("sum(col(A))", false),
        ("cumsum(col(A)[5:40]) + col(B)", true),
        ("diff(col(A))", true),
        ("diff(col(A)[3:9])", true),
        ("shift(col(A), 2)", false),
        ("shift(col(A), -2)", true),
        ("shift(col(A)[4:50], i)", true),
        ("sum(col(A)[2:i])", false),
        ("rank(col(B))", true),
        ("total(col(A)) - mean(col(A)[2:20]) + sd(col(B))", true),
        ("count(col(B)) + max(col(A)) + count(col(B)[1:9])", true),
        ("total(col(A)[1:i])", false),
        ("total(Blk) + count(Blk)", true),
        ("lookup(i, col(B), col(A))", true),
        ("lookup(col(A)+30, col(B)) + lookup(7, col(B), col(A))", true),
        ("sum(col(A)*2+col(B))", false),
        ("diff(sum(col(A))*2)", true),
        ("shift(col(A)*2, 1)", false),
        ("shift(col(A)*2, -1)", true),
        ("rank(col(A)*col(B))", true),
        ("total(col(A)*2) + count(col(A)+col(B)) + mean(sum(col(B)))", true),
        ("sum(col(A)*2+shift(sum(col(B)), 3))", false),
        ("date(col(A)+sum(col(B)), 1, 2)", false),
        ("%(col(A)) + col(B)", false),
        ("ifelse(col(A) > 3, col(B), col(A)[1])", false),
        ("diff(col(A), 1) + diff(col(B), 2)", true),
        ("diff(col(A), 2)", false),
        ("diff(col(A), 4)", false),
        ("diff(col(A)[3:9], 3)", true),
        ("diff(col(A)*2, 3)", true),
        ("rank(col(B), 1)", true),
        ("count(col(A), 1) + count(col(B)[2:30], 2)", true),
        ("count(col(A)[1:i], 1)", true),
        ("median(col(A), 3) + median(col(B)[4:60], 1)", true),
        ("median(col(A), col(B)-col(B))", true),
        ("percentile(col(A), 25)", true),
        ("percentile(col(B), i/3)", true),
        ("percentile(col(A)[1:i], 50)", false),
        ("percentile(col(A), col(B)/4)", true),
        ("movavg(col(A), 2, 3) + reverse(col(B))", true),
        ("integrate(col(B)*2) + derivative(col(A)[5:90])", true),
        ("interp(i/2, col(A), col(B)) + interp(col(B)[i], col(A), col(B))", true),
        ("ss(col(A), 2) + ss(col(A), i) + ss(col(B), col(A)[i])", true),
        ("sumproduct(col(A), col(B)*2)", true),
        ("countif(col(A), \"col(B)>20\") + sumif(col(B)[9:200], \"<77\")", true),
        ("averageif(col(A)*2, \">3\")", true),
        ("ismasked(0, col(A)) + ismasked(i, col(B))", false),
        ("lookup(col(A)+30, col(B), col(A), 1)", true),
        ("lookup(i, col(B), col(A), 2)", true),
        ("lookup(col(A)$, col(B), col(A), 0)", true),
        ("ifna(col(A), switch(i, 4, col(B), 11, 5, 0))", false),
        ("interp(col(A)[i], col(B), col(B))", true),
        ("ss(col(B), col(A)[i])", true),
        ("movavg(Part, 1, 1)", true),
        ("sum(Part) + movavg(Part, 2, 2)", true),
        ("treplace(col(A), max(col(B)), 0)", true),
        ("lookup(3, col(B), col(A), min(col(B)))", true),
        ("ss(col(A), col(B))", true),
        ("countif(col(A)[1:i], \"col(B)>1\")", true),
        ("countif(col(A), \"col(B)>20\") + countif(col(B), \"col(A)>2\")", true),
        ("countif(col(A), \"rnd()>0.5\")", true),
        ("countif(col(B), \"rnd()<0.5\")", true),
        ("sumif(col(A)*2, \"rnd()>0.5\")", true),
    ] {
        let expr = Expr::parse(src).unwrap();
        let want = expr.eval_rows_seeded(&host, N, 1).unwrap();
        for up in [true, false] {
            let turn = InTurn {
                data: [a.clone(), b.clone()],
                ready: std::cell::RefCell::new([vec![false; N], vec![false; N]]),
                needed: Cell::new(None),
                reads: Cell::new(0),
            };
            let c = loop {
                let c = expr.compile_values(&turn, 1).unwrap();
                let Some((col, r)) = turn.needed.take() else { break c };
                // Where the last value of a calculation stands is known only from the end of its columns, and a lookup
                // works out its option (a statistic of a column) while it is compiled.
                assert!(
                    ["integrate(col(B)*2)", "col(B)/4)", "min(col(B)))"].iter().any(|s| src.contains(s)),
                    "{src}: reads before a row is evaluated"
                );
                turn.ready.borrow_mut()[col][r] = true;
            };
            for k in 0..N {
                let row = if up { k } else { N - 1 - k };
                let v = loop {
                    let v = c.eval_row(row).number();
                    let Some((col, r)) = turn.needed.take() else { break v };
                    assert!(below || r <= row, "{src}: row {row} asks for row {r}");
                    turn.ready.borrow_mut()[col][r] = true;
                };
                assert!(
                    v.to_bits() == want[row].to_bits() || (v.is_nan() && want[row].is_nan()),
                    "{src} row {row}: {v}, not {}",
                    want[row]
                );
            }
            if !["i)", "i]", "(i,", "(i/", "(i ", "i/", "col(B)-col(B)", "col(B), col(A), "]
                .iter()
                .any(|i| src.contains(i))
            {
                assert!(turn.reads.get() < 20 * N, "{src}: {} reads for {N} rows", turn.reads.get());
            }
        }
    }
}

/// T821: a calculation in a function of a column ends where its columns do, as a column does: its trailing missing
/// cells are no rows, so `reverse` starts from the last value. On a host that works in turn too.
#[test]
fn a_calculation_in_a_column_function_ends_where_its_columns_do() {
    let b = vec![1.0, 2.0, 3.0, 4.0, f64::NAN, f64::NAN];
    let want = [8.0, 6.0, 4.0, 2.0];
    let host = SimpleHost::new().short("B", &b);
    let rows = Expr::parse("reverse(col(B)*2)").unwrap().eval_rows(&host, 6).unwrap();
    assert_eq!(rows[..4], want);
    assert!(rows[4].is_nan() && rows[5].is_nan(), "{rows:?}");
    let turn = InTurn {
        data: [vec![0.0; 6], b],
        ready: std::cell::RefCell::new([vec![true; 6], vec![true; 6]]),
        needed: Cell::new(None),
        reads: Cell::new(0),
    };
    let c = Expr::parse("reverse(col(B)*2)").unwrap().compile_values(&turn, 1).unwrap();
    let rows: Vec<f64> = (0..6).map(|r| c.eval_row(r).number()).collect();
    assert_eq!(rows[..4], want);
    assert!(rows[4].is_nan() && rows[5].is_nan(), "{rows:?}");
}

/// T821: a lookup whose keys are not all there yet does not scan them: it reads the first missing key and waits.
#[test]
fn a_lookup_waits_for_its_keys_without_scanning_them() {
    const N: usize = 300;
    let turn = InTurn {
        data: [vec![1.0; N], (0..N).map(|i| i as f64).collect()],
        ready: std::cell::RefCell::new([vec![true; N], (0..N).map(|i| i < 10).collect()]),
        needed: Cell::new(None),
        reads: Cell::new(0),
    };
    let c = Expr::parse("lookup(3, col(B), col(A), 1)").unwrap().compile_values(&turn, 1).unwrap();
    turn.needed.take();
    turn.reads.set(0);
    assert!(c.eval_row(0).number().is_nan());
    assert_eq!(turn.needed.get(), Some((1, 10)));
    assert!(turn.reads.get() <= 3, "{} reads for one row", turn.reads.get());
}
