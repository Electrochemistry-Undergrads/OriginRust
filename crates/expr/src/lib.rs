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
mod error;
mod eval;
mod funcs;
mod lexer;
mod parser;
mod rows;
mod text;

pub use ast::{CellReads, ColumnLabel, ColumnRef, Expr, WorksheetRef};
pub use error::ExprError;
pub use eval::{Compiled, CompiledValues, Host, SimpleHost};
pub use rows::RowReads;
pub use text::{Value, token, tokens};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_in_turn;
