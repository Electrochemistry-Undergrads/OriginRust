//! Which columns a formula reads row by row, so that its values belong to the rows of those columns (T821).

use crate::ast::{ColumnRef, Expr, Kind, Node};
use crate::eval::{diff_operand, grow_stack};
use crate::funcs::{Func, VecFn};
use crate::parser::column_result;
use crate::text::StrFn;

/// The reads of a formula that change from row to row. A read that is the same in every row is not among them: a
/// cell with a constant subscript (`col(A)[1]`), a statistic of a whole column (`mean(col(A))`), the columns that
/// `lookup` searches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RowReads {
    pub columns: Vec<ColumnRef>,
    /// The 1-based positions of the columns that `cell(row, column)` reads, where the column is a plain number.
    pub positions: Vec<usize>,
    /// Whether a `cell()` with a computed column may read any column of the sheet.
    pub any: bool,
    /// The names of ranges that are read row by row (`sum(Name)`).
    pub names: Vec<String>,
}

impl RowReads {
    fn column(&mut self, base: &Node) {
        match &base.kind {
            Kind::Col { r, .. } if !self.columns.contains(r) => self.columns.push(r.clone()),
            Kind::Var { name, .. } if !self.names.contains(name) => self.names.push(name.clone()),
            _ => {}
        }
    }

    /// Notes the reads of a node; true when its value can change from row to row.
    fn node(&mut self, n: &Node) -> bool {
        grow_stack(|| self.node_inner(n))
    }

    fn all(&mut self, nodes: &[Node]) -> bool {
        nodes.iter().fold(false, |varies, n| self.node(n) | varies)
    }

    /// A read of `base` at rows that `varies` tells about.
    fn at(&mut self, base: &Node, varies: bool) -> bool {
        if varies {
            self.column(base);
        }
        varies
    }

    fn node_inner(&mut self, n: &Node) -> bool {
        match &n.kind {
            Kind::Num(_) | Kind::Str(_) | Kind::Label { .. } | Kind::Parameter { .. } => false,
            Kind::Var { name, .. } => name.eq_ignore_ascii_case("i"),
            Kind::Col { .. } => self.at(n, true),
            Kind::Unary(_, a) | Kind::Text(a) => self.node(a),
            Kind::Binary(_, a, b) => self.node(a) | self.node(b),
            Kind::Cond(a, b, c) => self.node(a) | self.node(b) | self.node(c),
            // The value of the first row in every row.
            Kind::Once(_) => false,
            // Read over the rows of the function's column, the same ones for every row.
            Kind::Condition(_) => false,
            Kind::Index { base, idx } => {
                let varies = self.node(idx);
                self.at(base, varies)
            }
            Kind::Range { base, from, to, .. } => {
                let varies = self.node(from) | self.node(to);
                self.at(base, varies)
            }
            Kind::Call { func, args } => match func {
                // Of a column, a named range or a calculation over whole columns: the same in every row.
                Func::Agg(_) if !matches!(args[0].kind, Kind::Range { .. }) => self.all(&args[1..]),
                Func::Column(f) => {
                    // The rows of `movavg(col(A), 2, 2)` are those of its columns. Those of `sort(col(A))` are not, and
                    // `interp(col(A), col(B), col(C))` goes by the rows of the values looked up.
                    let by_column = column_result(f, args) && f.flex.is_empty() && !f.reorders;
                    let mut varies = false;
                    for (k, a) in args.iter().enumerate() {
                        varies |= match &a.kind {
                            _ if !f.takes_column(k, a) || f.flex.contains(&k) => self.node(a),
                            Kind::Range { base, from, to, .. } => {
                                let rows = self.node(from) | self.node(to);
                                self.at(base, rows || by_column)
                            }
                            _ => by_column && self.node(a),
                        };
                    }
                    varies
                }
                Func::Vec(VecFn::Diff)
                    if matches!(args[0].kind, Kind::Binary(..) | Kind::Unary(..) | Kind::Call { .. }) =>
                {
                    match diff_operand(&args[0]) {
                        Some(read) => {
                            self.node(read);
                            self.at(read, true)
                        }
                        None => false,
                    }
                }
                Func::Vec(_) => {
                    let base = match args.first().map(|a| &a.kind) {
                        Some(Kind::Range { base, .. }) => Some(&**base),
                        _ => args.first(),
                    };
                    self.all(args);
                    base.is_some_and(|b| self.at(b, true))
                }
                Func::Lookup => self.all(&args[..1]),
                Func::Cell => {
                    let varies = self.all(args);
                    if varies {
                        match args[1].kind {
                            Kind::Num(v) => self.positions.push(v.round().clamp(0.0, 1.0e9) as usize),
                            _ => self.any = true,
                        }
                    }
                    varies
                }
                Func::Str(StrFn::WorksheetCell) => {
                    let varies = self.all(&args[1..]);
                    self.at(&args[0], varies)
                }
                Func::Rand { .. } => true,
                _ => self.all(args),
            },
        }
    }
}

impl Expr {
    /// The columns that the formula reads row by row. Named subscripts must be [resolved](Expr::resolve_parameters)
    /// before.
    pub fn row_reads(&self) -> RowReads {
        let mut reads = RowReads::default();
        reads.node(&self.root);
        reads
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_reads_that_change_from_row_to_row_count() {
        let reads = |src: &str| {
            let r = Expr::parse(src).unwrap().row_reads();
            let mut all: Vec<String> = r.columns.iter().map(|c| c.to_string()).collect();
            all.extend(r.positions.iter().map(|p| format!("#{p}")));
            all.extend(r.names);
            if r.any {
                all.push("any".into());
            }
            all.join(" ")
        };
        for (src, want) in [
            ("col(A)*2", "col(A)"),
            ("col(A)*[Book2]Sheet1!col(A)[1]", "col(A)"),
            ("col(A)*col(B)[2+3]", "col(A)"),
            ("col(A)/col(A)[1]", "col(A)"),
            ("col(A)*col(B)[i]", "col(A) col(B)"),
            ("col(A)*col(B)[col(C)]", "col(A) col(C) col(B)"),
            ("col(A)*col(B)[col(C)[1]]", "col(A)"),
            ("col(A)/max(col(B)) - mean(col(C)[1:9])", "col(A)"),
            ("total(col(B)[1:i])", "col(B)"),
            ("sum(col(B))", "col(B)"),
            ("diff(col(B)[2:9])", "col(B)"),
            ("sum(col(A)*col(B))", "col(A) col(B)"),
            ("diff(col(A)*2+col(B))", "col(A)"),
            ("diff(2*col(A))", ""),
            ("col(A)/total(col(B)*col(C))", "col(A)"),
            ("total(col(B)*i)", ""),
            ("col(A)/max(abs(col(B)))", "col(A)"),
            ("max(col(A), col(B)[1])", "col(A)"),
            ("col(A)+%(col(B)[2])", "col(A)"),
            ("lookup(col(A), col(B))", "col(A)"),
            ("date(col(A)+col(B), 1, 2)", "col(A) col(B)"),
            ("sum(Part) + mean(Part)", "Part"),
            ("lookup(col(A), col(B), col(C))", "col(A)"),
            ("cell(1, 2)", ""),
            ("cell(i, 2)", "#2"),
            ("cell(1, i)", "any"),
            ("col(A)$ + col(B)[1]$", "col(A)"),
            ("ifelse(col(A)>0, col(B), col(C)[1])", "col(A) col(B)"),
            ("i*2", ""),
            ("median(col(A), 2)", ""),
            ("movavg(col(A), 1, 1)", "col(A)"),
            ("derivative(col(A)[2:9])", "col(A)"),
            ("sort(col(A))", ""),
            ("countif(col(A), \"col(B)>1\")*col(C)", "col(C)"),
            ("interp(col(A), col(B), col(C))", "col(A)"),
            ("percentile(col(A), 50)", ""),
            ("percentile(col(A), col(B))", "col(B)"),
            ("percentile(col(A)[1:i], 50)", "col(A)"),
            ("ifna(col(A), 0)", "col(A)"),
        ] {
            assert_eq!(reads(src), want, "{src}");
        }
    }
}
