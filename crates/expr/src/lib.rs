//! The expression language of Argos: worksheet column formulas (`col(B)*1000`,
//! `sin(col(A)) + i/10`) and user-defined fit functions (`y0 + A*exp(-x/t)`).
//!
//! Parse once with [`Expr::parse`], then evaluate against a [`Host`] that supplies variable
//! values and column cells:
//!
//! ```
//! use argos_expr::{Expr, SimpleHost};
//!
//! let a = [1.0, 2.0, 3.0];
//! let host = SimpleHost::new().short("A", &a);
//! let formula = Expr::parse("col(A) * 1000 + i").unwrap();
//! let values = formula.eval_rows(&host, a.len()).unwrap();
//! assert_eq!(values, [1001.0, 2002.0, 3003.0]);
//! ```
//!
//! The language itself is described in `docs/spec/expression-language.md`.

mod ast;
mod bessel;
mod convert;
mod curve;
mod date_fn;
mod decimal;
mod density;
pub mod digits;
mod dist;
mod dist_integral;
mod error;
mod eval;
mod funcs;
mod lexer;
mod logic;
mod match_fn;
mod math_ext;
mod moving;
mod numeric;
pub mod numfmt;
mod parser;
mod rows;
mod special;
mod stats_fn;
mod text;

pub use ast::{CellReads, ColumnLabel, ColumnRef, Expr, WorksheetRef};
pub use curve::{Curve, Read};
pub use decimal::round_decimals;
pub use error::ExprError;
pub use eval::{Compiled, CompiledValues, Host, SimpleHost};
pub use funcs::{condition_argument, is_function_name};
pub use lexer::{Word, substitution_close, substitution_keyword, word_at};
pub use parser::condition_code;
pub use rows::RowReads;
pub use text::{Value, token, tokens};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_in_turn;
