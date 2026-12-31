//! A formula of plain numbers at fixed points for many sets of parameters, as a curve fit asks for it.
//!
//! A fit changes one parameter at a time and wants the whole curve again. A [`Curve`] therefore keeps the values of every
//! step of the formula at all points and computes only the steps that depend on a parameter that changed. A part that the
//! formula holds twice is one step, and one without `x` is computed once for all points. Each value comes from the same
//! operations as in [`Compiled`](crate::Compiled), so the results are the same to the last bit.

use crate::ast::{Expr, Kind, Node, UnOp};
use crate::funcs::{self, BinOp, F1, F2, Func, NA, apply_bin, finite, truthy};

/// What a name in the formula of a [`Curve`] stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Read {
    X,
    /// The parameter with this place in the list given to [`Curve::values`].
    Param(usize),
}

/// One operation; the numbers are the places of earlier steps.
#[derive(Clone, Copy)]
enum Step {
    Num(f64),
    X,
    Param(usize),
    Unary(UnOp, usize),
    Bin(BinOp, usize, usize),
    One(F1, usize),
    Two(F2, usize, usize),
    Cond(usize, usize, usize),
}

impl Step {
    fn same(self, other: Step) -> bool {
        match (self, other) {
            (Step::Num(a), Step::Num(b)) => a.to_bits() == b.to_bits(),
            (Step::X, Step::X) => true,
            (Step::Param(a), Step::Param(b)) => a == b,
            (Step::Unary(f, a), Step::Unary(g, b)) => f == g && a == b,
            (Step::Bin(f, a, b), Step::Bin(g, c, d)) => f == g && (a, b) == (c, d),
            (Step::One(f, a), Step::One(g, b)) => std::ptr::fn_addr_eq(f, g) && a == b,
            (Step::Two(f, a, b), Step::Two(g, c, d)) => std::ptr::fn_addr_eq(f, g) && (a, b) == (c, d),
            (Step::Cond(a, b, c), Step::Cond(d, e, f)) => (a, b, c) == (d, e, f),
            _ => false,
        }
    }
}

/// Where the values of a step stand: one, or one for each point if it depends on `x`.
#[derive(Clone, Copy)]
struct Place {
    from: usize,
    len: usize,
    /// The parameters it depends on, one bit each.
    params: u64,
}

impl Place {
    fn of(self, values: &[f64]) -> &[f64] {
        &values[self.from..self.from + self.len]
    }
}

/// More steps than a formula somebody writes; each new one is compared with all before it.
const MOST_STEPS: usize = 300;
/// The most numbers kept (8 MB).
const MOST_VALUES: usize = 1 << 20;

/// See the module text. Create one with [`Expr::curve`].
pub struct Curve {
    xs: Vec<f64>,
    steps: Vec<Step>,
    places: Vec<Place>,
    values: Vec<f64>,
    /// The parameters that `values` belong to; `None` before the first call.
    params: Option<Vec<f64>>,
}

impl Expr {
    /// The formula at the points `xs`, with `0^0 = 1` as in every fitting function. `read` says what a name stands for.
    /// `None` for a formula with an unknown name or with more in it than operators, conditions and functions of one or
    /// two numbers, and for so many points that keeping the values would cost more memory than it is worth.
    pub fn curve(&self, xs: &[f64], read: &dyn Fn(&str) -> Option<Read>) -> Option<Curve> {
        let mut c = Curve { xs: xs.to_vec(), steps: Vec::new(), places: Vec::new(), values: Vec::new(), params: None };
        c.add(&self.root, read)?;
        let last = c.places.last()?;
        c.values = vec![0.0; last.from + last.len];
        Some(c)
    }
}

impl Curve {
    /// Adds the steps of `n` and gives the place of its value.
    fn add(&mut self, n: &Node, read: &dyn Fn(&str) -> Option<Read>) -> Option<usize> {
        crate::eval::grow_stack(|| self.add_inner(n, read))
    }

    fn add_inner(&mut self, n: &Node, read: &dyn Fn(&str) -> Option<Read>) -> Option<usize> {
        let step = match &n.kind {
            Kind::Num(v) => Step::Num(*v),
            Kind::Var { name, .. } => match read(name)? {
                Read::X => Step::X,
                Read::Param(j) => Step::Param(j),
            },
            Kind::Unary(op, a) => Step::Unary(*op, self.add(a, read)?),
            Kind::Binary(BinOp::Pow, a, b) => Step::Two(funcs::fitting_pow, self.add(a, read)?, self.add(b, read)?),
            Kind::Binary(op, a, b) => Step::Bin(*op, self.add(a, read)?, self.add(b, read)?),
            Kind::Cond(t, a, b) => Step::Cond(self.add(t, read)?, self.add(a, read)?, self.add(b, read)?),
            Kind::Call { func, args } => match *func {
                Func::U(f) => Step::One(f, self.add(&args[0], read)?),
                Func::B(f) => {
                    Step::Two(funcs::power_for(f, true), self.add(&args[0], read)?, self.add(&args[1], read)?)
                }
                Func::IfElse => {
                    Step::Cond(self.add(&args[0], read)?, self.add(&args[1], read)?, self.add(&args[2], read)?)
                }
                Func::Na => Step::Num(NA),
                _ => return None,
            },
            _ => return None,
        };
        if let Some(k) = self.steps.iter().position(|s| s.same(step)) {
            return Some(k);
        }
        let wide = |k: usize| self.has_all_points(k);
        let params = |k: usize| self.places[k].params;
        let (wide, params) = match step {
            Step::Num(_) => (false, 0),
            Step::X => (true, 0),
            Step::Param(j) => (false, 1u64.checked_shl(j as u32)?),
            Step::Unary(_, a) | Step::One(_, a) => (wide(a), params(a)),
            Step::Bin(_, a, b) | Step::Two(_, a, b) => (wide(a) || wide(b), params(a) | params(b)),
            Step::Cond(t, a, b) => (wide(t) || wide(a) || wide(b), params(t) | params(a) | params(b)),
        };
        let from = self.places.last().map_or(0, |p| p.from + p.len);
        let len = if wide { self.xs.len() } else { 1 };
        if self.steps.len() == MOST_STEPS || from + len > MOST_VALUES {
            return None;
        }
        self.steps.push(step);
        self.places.push(Place { from, len, params });
        Some(self.steps.len() - 1)
    }

    /// Whether step `k` has a value for each point.
    fn has_all_points(&self, k: usize) -> bool {
        self.places[k].len != 1 || self.xs.len() == 1
    }

    /// The values at all points for these parameters; anything undefined comes out as NaN.
    pub fn values(&mut self, params: &[f64]) -> Vec<f64> {
        let mut changed = 0;
        let first = match &mut self.params {
            Some(known) if known.len() == params.len() => {
                for (j, (old, new)) in known.iter_mut().zip(params).enumerate() {
                    if old.to_bits() != new.to_bits() {
                        changed |= 1u64.checked_shl(j as u32).unwrap_or(0);
                        *old = *new;
                    }
                }
                false
            }
            known => {
                *known = Some(params.to_vec());
                true
            }
        };
        for (step, place) in self.steps.iter().zip(&self.places) {
            if first || place.params & changed != 0 {
                let (before, rest) = self.values.split_at_mut(place.from);
                let of = |k: usize| self.places[k].of(before);
                compute(*step, of, &self.xs, params, &mut rest[..place.len]);
            }
        }
        // The formula itself is the last step.
        match self.places.last().map_or(&[][..], |p| p.of(&self.values)) {
            [v] => vec![*v; self.xs.len()],
            all => all.to_vec(),
        }
    }
}

fn compute<'v>(step: Step, of: impl Fn(usize) -> &'v [f64], xs: &[f64], params: &[f64], out: &mut [f64]) {
    match step {
        Step::Num(v) => out[0] = v,
        Step::X => out.copy_from_slice(xs),
        Step::Param(j) => out[0] = params.get(j).copied().unwrap_or(NA),
        Step::Unary(UnOp::Neg, a) => one(of(a), out, |v| -v),
        Step::Unary(UnOp::Plus, a) => out.copy_from_slice(of(a)),
        Step::Unary(UnOp::Not, a) => one(of(a), out, |v| f64::from(!truthy(v))),
        Step::One(f, a) => one(of(a), out, |v| finite(f(v))),
        Step::Two(f, a, b) => two(of(a), of(b), out, |a, b| finite(f(a, b))),
        // Those that nearly every step is: a loop for each, without the choice inside it.
        Step::Bin(BinOp::Add, a, b) => two(of(a), of(b), out, |a, b| apply_bin(BinOp::Add, a, b)),
        Step::Bin(BinOp::Sub, a, b) => two(of(a), of(b), out, |a, b| apply_bin(BinOp::Sub, a, b)),
        Step::Bin(BinOp::Mul, a, b) => two(of(a), of(b), out, |a, b| apply_bin(BinOp::Mul, a, b)),
        Step::Bin(BinOp::Div, a, b) => two(of(a), of(b), out, |a, b| apply_bin(BinOp::Div, a, b)),
        Step::Bin(op, a, b) => two(of(a), of(b), out, |a, b| apply_bin(op, a, b)),
        Step::Cond(t, a, b) => {
            let at = |v: &[f64], i: usize| if let [v] = v { *v } else { v[i] };
            let (t, a, b) = (of(t), of(a), of(b));
            for (i, out) in out.iter_mut().enumerate() {
                *out = if truthy(at(t, i)) { at(a, i) } else { at(b, i) };
            }
        }
    }
}

#[inline(always)]
fn one(a: &[f64], out: &mut [f64], f: impl Fn(f64) -> f64) {
    for (out, a) in out.iter_mut().zip(a) {
        *out = f(*a);
    }
}

#[inline(always)]
fn two(a: &[f64], b: &[f64], out: &mut [f64], f: impl Fn(f64, f64) -> f64) {
    match (a, b) {
        (&[a], &[b]) => out[0] = f(a, b),
        (&[a], b) => one(b, out, |b| f(a, b)),
        (a, &[b]) => one(a, out, |a| f(a, b)),
        (a, b) => {
            for ((out, a), b) in out.iter_mut().zip(a).zip(b) {
                *out = f(*a, *b);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ColumnRef, Host};
    use std::cell::Cell;

    struct Fit {
        x: Cell<f64>,
        params: [f64; 3],
    }

    impl Host for Fit {
        fn variable(&self, name: &str) -> Option<f64> {
            match read(name)? {
                Read::X => Some(self.x.get()),
                Read::Param(j) => Some(self.params[j]),
            }
        }
        fn varies(&self, name: &str) -> bool {
            name == "x"
        }
        fn cell(&self, _col: &ColumnRef, _row: usize) -> Option<f64> {
            None
        }
        fn fitting_power(&self) -> bool {
            true
        }
    }

    fn read(name: &str) -> Option<Read> {
        match name {
            "x" => Some(Read::X),
            "a" => Some(Read::Param(0)),
            "b" => Some(Read::Param(1)),
            "c" => Some(Read::Param(2)),
            _ => None,
        }
    }

    #[test]
    fn a_curve_has_the_bits_of_the_compiled_formula_whatever_changes() {
        let formulas = [
            "a + b*exp(-x/c)",
            "a*((x-b)/c)^2 - ((x-b)/c)^4 + ((x-b)/c)^b",
            "x < b ? a : (x > c && !(a == b) ? +x : -x^2)",
            "ifelse(x >= b || a, pow(x, 0), atan2(x, c))",
            "sqrt(x - a) + ln(b*x) % 3 + na()*0 + 1e300*x*1e300",
            "a*b - c/0 + (a <= b) + (a != c)",
            "2 + 3*4^0.5",
            "x",
            "0*x^0 + c/x",
        ];
        for xs in [vec![], vec![0.7], vec![-2.5, -0.0, 0.0, 0.3, 1.0, 7.25, f64::NAN, 1e200]] {
            for text in formulas {
                let e = Expr::parse(text).unwrap();
                let mut curve = e.curve(&xs, &read).unwrap();
                let mut params = [1.5, -0.5, 2.0];
                for (j, v) in [(0, 1.5), (1, 0.0), (1, 0.1), (0, -0.0), (0, 0.0), (2, 0.0), (2, 1e-9), (1, f64::NAN)] {
                    params[j] = v;
                    let host = Fit { x: Cell::new(0.0), params };
                    let compiled = e.compile(&host).unwrap();
                    let want = xs.iter().map(|x| {
                        host.x.set(*x);
                        compiled.eval_row(0)
                    });
                    let got = curve.values(&params);
                    assert_eq!(got.len(), xs.len());
                    for (got, want) in got.iter().zip(want) {
                        let same = got.to_bits() == want.to_bits() || got.is_nan() && want.is_nan();
                        assert!(same, "{text} with {params:?}: {got}, not {want}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_formula_without_parameters_is_computed_too() {
        let mut curve = Expr::parse("2*x + 1").unwrap().curve(&[1.0, 2.0], &read).unwrap();
        assert_eq!([curve.values(&[]), curve.values(&[])], [[3.0, 5.0], [3.0, 5.0]]);
    }

    #[test]
    fn a_part_that_stands_twice_is_one_step() {
        let steps = |text: &str| Expr::parse(text).unwrap().curve(&[1.0], &read).unwrap().steps.len();
        assert_eq!(steps("exp((x-a)/b) + 1/exp((x-a)/b)"), steps("exp((x-a)/b)") + 3);
    }

    #[test]
    fn formulas_with_more_than_numbers_have_no_curve() {
        for text in ["q + x", "rnd() + x", "col(A) + x", "mean(col(A))", "i + x"] {
            assert!(Expr::parse(text).unwrap().curve(&[1.0], &read).is_none(), "{text}");
        }
        assert!(Expr::parse("x + a").unwrap().curve(&vec![0.0; MOST_VALUES], &read).is_none());
    }
}
