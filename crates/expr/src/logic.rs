//! The logical functions after OriginLab's function reference (T809): `if` without its last argument, `ifs`,
//! `switch`, `ifna` and `iferror`. `ifs` becomes nested `ifelse` calls; `switch` keeps one node, so that the
//! compared value is computed once a row. In both only the chosen value is computed, every column they name is a
//! dependency of the formula, and texts work as in `?:`.
//! Also the arguments that may be written without quotes.

use crate::ast::{Kind, Node};
use crate::error::ExprError;
use crate::funcs::{BinOp, Func, NA};

pub(crate) static TABLE: &[(&str, Func)] =
    &[("ifs", Func::Ifs), ("switch", Func::Switch), ("ifna", Func::IfNa), ("iferror", Func::IfNa)];

fn call(args: Vec<Node>, pos: usize) -> Result<Node, ExprError> {
    Node::new(Kind::Call { func: Func::IfElse, args }, pos)
}

/// What a choice gives when nothing is chosen: an empty text among texts, else a missing value.
fn nothing<'a>(mut values: impl Iterator<Item = &'a Node>, pos: usize) -> Result<Node, ExprError> {
    let text = values.any(|v| matches!(v.kind, Kind::Str(_) | Kind::Text(_)));
    Node::new(if text { Kind::Str(String::new()) } else { Kind::Num(NA) }, pos)
}

/// The values a `switch` can give, of its arguments `[x, v1, r1, ..., default]`.
pub(crate) fn switch_results(args: &[Node]) -> impl Iterator<Item = &Node> {
    args.iter().skip(2).step_by(2).chain(args.last())
}

/// The tree of an `if`, `ifs` or `switch` call.
pub(crate) fn lower(func: Func, name: &str, mut args: Vec<Node>, pos: usize) -> Result<Node, ExprError> {
    match func {
        Func::Ifs => {
            if !args.len().is_multiple_of(2) {
                return Err(ExprError::at(pos, format!("function '{name}' takes pairs of a condition and a value")));
            }
            let mut out = nothing(args.iter().skip(1).step_by(2), pos)?;
            while let (Some(value), Some(condition)) = (args.pop(), args.pop()) {
                out = call(vec![condition, value, out], pos)?;
            }
            Ok(out)
        }
        Func::Switch => {
            // `[x, v1, r1, ..., default]`, with the default filled in.
            if args.len() % 2 == 1 {
                let other = nothing(args.iter().skip(2).step_by(2), pos)?;
                args.push(other);
            }
            Node::new(Kind::Call { func: Func::Switch, args }, pos)
        }
        _ => {
            if args.len() == 2 {
                let other = nothing(args[1..].iter(), pos)?;
                args.push(other);
            }
            call(args, pos)
        }
    }
}

/// OriginLab's examples write a date (`date(3/5/2014)`) and a part of one (`datepart(yyyy, d)`) without quotes:
/// those are read as the texts they are, not as a division and a variable.
pub(crate) fn written_arguments(name: &str, args: &mut [Node]) -> Result<(), ExprError> {
    let text = if name.eq_ignore_ascii_case("date") && matches!(args.len(), 1 | 2) {
        slashed(&args[0]).map(|[a, b, c]| format!("{a}/{b}/{c}"))
    } else if name.eq_ignore_ascii_case("datepart") && args.len() > 1 {
        match &args[0].kind {
            Kind::Var { name, .. } => Some(name.clone()),
            _ => None,
        }
    } else {
        None
    };
    if let Some(text) = text {
        args[0] = Node::new(Kind::Str(text), args[0].pos())?;
    }
    Ok(())
}

/// The three numbers of `a/b/c`.
fn slashed(n: &Node) -> Option<[f64; 3]> {
    let number = |n: &Node| match n.kind {
        Kind::Num(v) => Some(v),
        _ => None,
    };
    let Kind::Binary(BinOp::Div, ab, c) = &n.kind else { return None };
    let Kind::Binary(BinOp::Div, a, b) = &ab.kind else { return None };
    Some([number(a)?, number(b)?, number(c)?])
}
