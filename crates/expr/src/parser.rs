//! Recursive-descent parser.
//!
//! ```text
//! ternary  := or ( '?' ternary ':' ternary )?
//! or       := and ( '||' and )*
//! and      := compare ( '&&' compare )*
//! compare  := additive ( ('=='|'!='|'<'|'<='|'>'|'>=') additive )*
//! additive := multiplicative ( ('+'|'-') multiplicative )*
//! multiplicative := unary ( ('*'|'/'|'%') unary )*
//! unary    := ('-'|'+'|'!') unary | power
//! power    := postfix ( '^' signed )*          -- left associative as Origin, exponent may be signed
//! signed   := ('-'|'+'|'!') signed | postfix
//! postfix  := primary ( '[' ternary ( ':' ternary )? ']' )? '$'?
//!             -- subscripts only on columns; '$' on a column/cell or text-returning function
//! primary  := number | "text" | name | name '(' args ')' | col-reference | '(' ternary ')'
//! ```

use crate::ast::{ColumnLabel, ColumnRef, Kind, Node, UnOp, WorksheetRef};
use crate::error::ExprError;
use crate::eval::grow_stack;
use crate::funcs::{Agg, BinOp, Func, Resolved, VecFn, resolve};
use crate::lexer::{Tok, Token, lex};
use crate::logic;
use crate::stats_fn::ColumnFn;
use crate::text::StrFn;

/// How deeply parentheses, signs and `?:` may nest before the parser gives up.
const MAX_NESTING: u32 = 64;

const OR: &[(Tok, BinOp)] = &[(Tok::OrOr, BinOp::Or)];
const AND: &[(Tok, BinOp)] = &[(Tok::AndAnd, BinOp::And)];
const COMPARE: &[(Tok, BinOp)] = &[
    (Tok::EqEq, BinOp::Eq),
    (Tok::Ne, BinOp::Ne),
    (Tok::Lt, BinOp::Lt),
    (Tok::Le, BinOp::Le),
    (Tok::Gt, BinOp::Gt),
    (Tok::Ge, BinOp::Ge),
];

struct Parser {
    source: String,
    toks: Vec<Token>,
    at: usize,
    nesting: u32,
}

pub(crate) fn parse_root(src: &str) -> Result<Node, ExprError> {
    let toks = lex(src)?;
    if toks.len() == 1 {
        return Err(ExprError::at(0, "the expression is empty"));
    }
    let mut p = Parser { source: src.to_string(), toks, at: 0, nesting: 0 };
    let node = p.ternary()?;
    let t = p.peek();
    if t.tok != Tok::End {
        let msg = match t.tok {
            Tok::RParen => "unmatched ')'".to_string(),
            _ => format!("expected an operator or the end of the expression, found {}", t.tok.describe()),
        };
        return Err(ExprError::at(t.pos, msg));
    }
    Ok(node)
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.toks[self.at.min(self.toks.len() - 1)]
    }

    fn peek_tok(&self) -> &Tok {
        &self.peek().tok
    }

    fn advance(&mut self) -> Token {
        let t = self.peek().clone();
        if self.at < self.toks.len() - 1 {
            self.at += 1;
        }
        t
    }

    fn eat(&mut self, tok: &Tok) -> bool {
        if self.peek_tok() == tok {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, tok: Tok, what: &str) -> Result<(), ExprError> {
        if self.eat(&tok) {
            Ok(())
        } else {
            Err(ExprError::at(self.peek().pos, format!("expected {} {what}", tok.describe())))
        }
    }

    fn enter(&mut self) -> Result<(), ExprError> {
        self.nesting += 1;
        if self.nesting > MAX_NESTING {
            return Err(ExprError::at(self.peek().pos, "expression is nested too deeply"));
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.nesting -= 1;
    }

    fn ternary(&mut self) -> Result<Node, ExprError> {
        self.enter()?;
        // Each nesting level passes through about ten parsing functions; in debug builds their
        // frames are large, so grow the stack on demand instead of overflowing a 1 MB thread.
        let r = crate::eval::grow_stack(|| self.ternary_inner());
        self.leave();
        r
    }

    fn ternary_inner(&mut self) -> Result<Node, ExprError> {
        let cond = self.or()?;
        let q = self.peek().pos;
        if self.eat(&Tok::Question) {
            let a = self.ternary()?;
            self.expect(Tok::Colon, "in the '?' conditional expression")?;
            let b = self.ternary()?;
            return Node::new(Kind::Cond(Box::new(cond), Box::new(a), Box::new(b)), q);
        }
        Ok(cond)
    }

    fn binary_level(
        &mut self,
        next: fn(&mut Parser) -> Result<Node, ExprError>,
        ops: &[(Tok, BinOp)],
    ) -> Result<Node, ExprError> {
        let lhs = next(self)?;
        self.rest_of_level(lhs, next, ops)
    }

    /// The operators of one level and their right operands, after the first operand `lhs`.
    fn rest_of_level(
        &mut self,
        mut lhs: Node,
        next: fn(&mut Parser) -> Result<Node, ExprError>,
        ops: &[(Tok, BinOp)],
    ) -> Result<Node, ExprError> {
        loop {
            let Some(&(_, op)) = ops.iter().find(|(t, _)| t == self.peek_tok()) else {
                return Ok(lhs);
            };
            let pos = self.advance().pos;
            let rhs = next(self)?;
            lhs = Node::new(Kind::Binary(op, Box::new(lhs), Box::new(rhs)), pos)?;
        }
    }

    fn or(&mut self) -> Result<Node, ExprError> {
        self.binary_level(Parser::and, OR)
    }

    fn and(&mut self) -> Result<Node, ExprError> {
        self.binary_level(Parser::compare, AND)
    }

    fn compare(&mut self) -> Result<Node, ExprError> {
        self.binary_level(Parser::additive, COMPARE)
    }

    fn additive(&mut self) -> Result<Node, ExprError> {
        self.binary_level(Parser::multiplicative, &[(Tok::Plus, BinOp::Add), (Tok::Minus, BinOp::Sub)])
    }

    fn multiplicative(&mut self) -> Result<Node, ExprError> {
        self.binary_level(
            Parser::unary,
            &[(Tok::Star, BinOp::Mul), (Tok::Slash, BinOp::Div), (Tok::Percent, BinOp::Rem)],
        )
    }

    fn unary(&mut self) -> Result<Node, ExprError> {
        let op = match self.peek_tok() {
            Tok::Minus => Some(UnOp::Neg),
            Tok::Plus => Some(UnOp::Plus),
            Tok::Not => Some(UnOp::Not),
            _ => None,
        };
        let Some(op) = op else {
            return self.power();
        };
        let pos = self.advance().pos;
        self.enter()?;
        let operand = self.unary();
        self.leave();
        Node::new(Kind::Unary(op, Box::new(operand?)), pos)
    }

    /// `2^3^2` is 64: Origin's `^` groups from the left (measured).
    fn power(&mut self) -> Result<Node, ExprError> {
        let mut base = self.postfix()?;
        while matches!(self.peek_tok(), Tok::Caret) {
            let pos = self.advance().pos;
            let exp = self.exponent()?;
            base = Node::new(Kind::Binary(BinOp::Pow, Box::new(base), Box::new(exp)), pos)?;
        }
        Ok(base)
    }

    fn exponent(&mut self) -> Result<Node, ExprError> {
        let op = match self.peek_tok() {
            Tok::Minus => Some(UnOp::Neg),
            Tok::Plus => Some(UnOp::Plus),
            Tok::Not => Some(UnOp::Not),
            _ => None,
        };
        let Some(op) = op else {
            return self.postfix();
        };
        let pos = self.advance().pos;
        self.enter()?;
        let operand = self.exponent();
        self.leave();
        Node::new(Kind::Unary(op, Box::new(operand?)), pos)
    }

    fn postfix(&mut self) -> Result<Node, ExprError> {
        let node = self.primary()?;
        if matches!(node.kind, Kind::Col { .. }) && matches!(self.peek_tok(), Tok::Dollar) {
            let pos = self.advance().pos;
            return Node::new(Kind::Text(Box::new(node)), pos);
        }
        let text_call = match &node.kind {
            Kind::Call { func: Func::Str(f), .. } => f.returns_text(),
            Kind::Call { func: Func::IfElse | Func::Switch, .. } => true,
            _ => false,
        };
        // `ifna(v, other)$` is the text of the value, a number too (OriginLab's page), with the 14 digits its
        // picture shows: that of `text(v, "")`.
        if matches!(node.kind, Kind::Call { func: Func::IfNa, .. }) && matches!(self.peek_tok(), Tok::Dollar) {
            let pos = self.advance().pos;
            let format = Node::new(Kind::Str(String::new()), pos)?;
            return Node::new(Kind::Call { func: Func::Str(StrFn::Text), args: vec![node, format] }, pos);
        }
        if text_call && self.eat(&Tok::Dollar) {
            // The call already produces text; accept Origin's string-result suffix without
            // converting a numeric function or changing the existing unsuffixed syntax.
            return Ok(node);
        }
        if !matches!(self.peek_tok(), Tok::LBracket) {
            return Ok(node);
        }
        let pos = self.advance().pos;
        if !matches!(node.kind, Kind::Col { .. }) {
            return Err(ExprError::at(
                pos,
                "only a column reference such as col(A) can be followed by a [row] subscript",
            ));
        }
        if let Tok::Ident(code) = self.peek_tok()
            && let Some(label) = ColumnLabel::from_code(code)
            && self.toks.get(self.at + 1).is_some_and(|t| t.tok == Tok::RBracket)
        {
            // A standalone label-row character takes precedence over a variable of that name.
            self.advance();
            self.advance();
            let text = self.eat(&Tok::Dollar);
            let Kind::Col { r, .. } = node.kind else { unreachable!("checked above") };
            return Node::new(Kind::Label { r, label, text }, pos);
        }
        // Origin permits bare parameter names containing spaces, e.g. [Bath Temp]$.
        // A single identifier remains an index until the host resolves label/variable precedence.
        let start = self.at;
        let mut end = start;
        while self.toks.get(end).is_some_and(|t| matches!(t.tok, Tok::Ident(_) | Tok::Num(_))) {
            end += 1;
        }
        if matches!(self.peek_tok(), Tok::Ident(_))
            && end > start + 1
            && self.toks.get(end).is_some_and(|t| t.tok == Tok::RBracket)
        {
            let name = self.source[self.toks[start].pos..self.toks[end].pos].trim_end().to_string();
            self.at = end + 1;
            let text = self.eat(&Tok::Dollar);
            let Kind::Col { r, .. } = node.kind else { unreachable!("checked above") };
            return Node::new(Kind::Parameter { r, name, text }, pos);
        }
        let first = self.ternary()?;
        if self.eat(&Tok::Colon) {
            let last = self.ternary()?;
            self.expect(Tok::RBracket, "after the row range")?;
            Node::new(Kind::Range { base: Box::new(node), from: Box::new(first), to: Box::new(last), pos }, pos)
        } else {
            self.expect(Tok::RBracket, "after the row index")?;
            let cell = Node::new(Kind::Index { base: Box::new(node), idx: Box::new(first) }, pos)?;
            if matches!(self.peek_tok(), Tok::Dollar) {
                let pos = self.advance().pos;
                return Node::new(Kind::Text(Box::new(cell)), pos);
            }
            Ok(cell)
        }
    }

    fn primary(&mut self) -> Result<Node, ExprError> {
        let t = self.advance();
        match t.tok {
            Tok::Percent => self.substitution(t.pos, false),
            Tok::QuotedSubstitution => self.substitution(t.pos, true),
            Tok::LBracket => {
                let book = self.reference_name("workbook")?;
                self.expect(Tok::RBracket, "after the workbook name")?;
                let sheet = self.worksheet_ref()?;
                self.scoped_column(Some(book), sheet, t.pos)
            }
            Tok::Ident(name) | Tok::Str(name) if matches!(self.peek_tok(), Tok::Not) => {
                self.scoped_column(None, WorksheetRef::Name(name), t.pos)
            }
            Tok::Num(index) if matches!(self.peek_tok(), Tok::Not) => {
                let sheet = Self::worksheet_index(index, t.pos)?;
                self.scoped_column(None, sheet, t.pos)
            }
            Tok::Num(v) => Node::new(Kind::Num(v), t.pos),
            Tok::Ident(name) => {
                if matches!(self.peek_tok(), Tok::LParen) {
                    self.advance();
                    self.call(name, t.pos)
                } else if name.eq_ignore_ascii_case("pi") {
                    Node::new(Kind::Num(std::f64::consts::PI), t.pos)
                } else if name.eq_ignore_ascii_case("e") {
                    Node::new(Kind::Num(std::f64::consts::E), t.pos)
                } else {
                    Node::new(Kind::Var { name, pos: t.pos }, t.pos)
                }
            }
            Tok::LGroup => {
                let inner = self.ternary()?;
                self.expect(Tok::RParen, &format!("to close the '(' opened at offset {}", t.pos))?;
                Ok(inner)
            }
            Tok::LParen => {
                let mut inner = self.ternary()?;
                self.expect(Tok::RParen, &format!("to close the '(' opened at offset {}", t.pos))?;
                inner.parens = inner.parens.saturating_add(1);
                Ok(inner)
            }
            Tok::Str(s) => Node::new(Kind::Str(s), t.pos),
            Tok::End => Err(ExprError::at(t.pos, "unexpected end of expression; expected a value")),
            other => Err(ExprError::at(t.pos, format!("expected a value, found {}", other.describe()))),
        }
    }

    fn reference_name(&mut self, what: &str) -> Result<String, ExprError> {
        let token = self.advance();
        match token.tok {
            Tok::Ident(name) | Tok::Str(name) if !name.is_empty() => Ok(name),
            _ => Err(ExprError::at(token.pos, format!("expected a {what} name or a quoted name"))),
        }
    }

    fn substitution(&mut self, pos: usize, quoted: bool) -> Result<Node, ExprError> {
        self.expect(Tok::LParen, "after '%' string substitution")?;
        // A static [book]sheet,column prefix distinguishes the legacy cell form from a
        // single expression such as %([Book]Sheet!col(A)$). Names remain real dependencies.
        let worksheet =
            matches!(self.peek_tok(), Tok::LBracket) && self.toks.get(self.at + 4).is_some_and(|t| t.tok == Tok::Comma);
        let value = if worksheet { self.worksheet_substitution(pos)? } else { self.ternary()? };
        self.expect(Tok::RParen, "after the substituted expression")?;
        let value = Node::new(Kind::Once(Box::new(value)), pos)?;
        if quoted { Ok(value) } else { Node::new(Kind::Call { func: Func::Str(StrFn::Value), args: vec![value] }, pos) }
    }

    fn worksheet_substitution(&mut self, pos: usize) -> Result<Node, ExprError> {
        let column_pos = self.advance().pos; // '['
        let book = self.reference_name("workbook")?;
        self.expect(Tok::RBracket, "after the workbook name")?;
        let sheet = self.worksheet_ref()?;
        self.expect(Tok::Comma, "after the worksheet")?;
        let column = self.advance();
        let column = match column.tok {
            Tok::Ident(name) => ColumnRef::Short(name),
            Tok::Str(name) => ColumnRef::Long(name),
            Tok::Num(n) if n >= 1.0 && n.fract() == 0.0 && n < 1e9 => ColumnRef::Index(n as usize),
            _ => {
                return Err(ExprError::at(
                    column.pos,
                    "expected a column name, quoted long name or positive column number",
                ));
            }
        };
        let r = ColumnRef::Scoped { book: Some(book), sheet, column: Box::new(column) };
        let column = Node::new(Kind::Col { r, pos: column_pos }, column_pos)?;
        self.expect(Tok::Comma, "before the worksheet cell row")?;
        // Keep the row separate from Kind::Index: a variable matching a parameter-row name
        // is still a numeric row expression here, never a metadata read.
        let mut args = vec![column, self.ternary()?];
        if self.eat(&Tok::Comma) {
            let start = self.at;
            let format = if let Tok::Str(s) = self.peek_tok() {
                let s = s.clone();
                self.advance();
                s
            } else {
                while matches!(self.peek_tok(), Tok::Num(_) | Tok::Ident(_) | Tok::Star) {
                    self.advance();
                }
                if self.at == start {
                    return Err(ExprError::at(self.toks[start].pos, "expected a static worksheet cell format"));
                }
                self.source[self.toks[start].pos..self.toks[self.at].pos].trim().to_string()
            };
            args.push(Node::new(Kind::Str(format), self.toks[start].pos)?);
        }
        Node::new(Kind::Call { func: Func::Str(StrFn::WorksheetCell), args }, pos)
    }

    fn worksheet_index(value: f64, pos: usize) -> Result<WorksheetRef, ExprError> {
        if value >= 1.0 && value.fract() == 0.0 && value < 1e9 {
            Ok(WorksheetRef::Index(value as usize))
        } else {
            Err(ExprError::at(pos, "a worksheet number must be a whole number, 1 or more"))
        }
    }

    fn worksheet_ref(&mut self) -> Result<WorksheetRef, ExprError> {
        if let Tok::Num(value) = self.peek_tok() {
            let value = *value;
            let pos = self.advance().pos;
            Self::worksheet_index(value, pos)
        } else {
            self.reference_name("worksheet").map(WorksheetRef::Name)
        }
    }

    fn scoped_column(&mut self, book: Option<String>, sheet: WorksheetRef, pos: usize) -> Result<Node, ExprError> {
        self.expect(Tok::Not, "between the worksheet and column")?;
        let token = self.advance();
        let wcol = match &token.tok {
            Tok::Ident(name) if name.eq_ignore_ascii_case("col") => false,
            Tok::Ident(name) if name.eq_ignore_ascii_case("wcol") => true,
            _ => return Err(ExprError::at(token.pos, "expected col(...) or wcol(...) after the worksheet")),
        };
        self.expect(Tok::LParen, "after col or wcol")?;
        let node = self.column_ref(pos, wcol)?;
        let Kind::Col { r, .. } = node.kind else { unreachable!("column_ref creates a column") };
        Node::new(Kind::Col { r: ColumnRef::Scoped { book, sheet, column: Box::new(r) }, pos }, pos)
    }

    /// Parses after `name (`.
    fn call(&mut self, name: String, pos: usize) -> Result<Node, ExprError> {
        if name.eq_ignore_ascii_case("col") || name.eq_ignore_ascii_case("wcol") {
            return self.column_ref(pos, name.eq_ignore_ascii_case("wcol"));
        }
        let mut args = Vec::new();
        if !self.eat(&Tok::RParen) {
            loop {
                // `if(c, a, )` leaves the last argument out (OriginLab's page).
                let empty = args.len() == 2
                    && (name.eq_ignore_ascii_case("if") || name.eq_ignore_ascii_case("ifelse"))
                    && matches!(self.peek_tok(), Tok::RParen);
                if empty {
                    self.advance();
                    break;
                }
                args.push(self.ternary()?);
                if self.eat(&Tok::Comma) {
                    continue;
                }
                // `time(20:50:25)` of OriginLab's examples: a time is read as a text only.
                if (name.eq_ignore_ascii_case("date") || name.eq_ignore_ascii_case("time"))
                    && matches!(self.peek_tok(), Tok::Colon | Tok::Num(_))
                {
                    let what = "write a time, or a date with a time, in quotes, such as time(\"20:50:25\")";
                    return Err(ExprError::at(self.peek().pos, what));
                }
                self.expect(Tok::RParen, "after argument list")?;
                break;
            }
        }
        logic::written_arguments(&name, &mut args)?;
        match resolve(&name, args.len()) {
            Resolved::Found(mut func, canonical) => {
                // `date` and `time` ignore a minus sign in front of a column (measured: `time(29, -col(B), 0)`
                // adds the minutes of B), which `-col(B)*1` or `0-col(B)` do not.
                if matches!(canonical, "date" | "time") && args.len() == 3 {
                    args = args.into_iter().map(date_argument).collect::<Result<_, _>>()?;
                }
                if matches!(func, Func::IfElse | Func::Ifs | Func::Switch) {
                    return logic::lower(func, canonical, args, pos);
                }
                // `min(col(A))`, and `min(abs(col(A)))`, are column statistics, not the identity.
                if let Func::MinMax { max } = func
                    && args.len() == 1
                    && reads_whole_column(&args[0])
                {
                    func = Func::Agg(if max { Agg::Max } else { Agg::Min });
                }
                // A bare name may be a named range (T400); the host says so when the formula is bound.
                // Or a calculation that reads a column, as in `total(col(A)*2)`.
                let reads_col = |n: &Node| {
                    let mut found = false;
                    n.walk(&mut |m| found |= matches!(m.kind, Kind::Col { .. }));
                    found
                };
                let is_col_or_name = |n: &Node| reads_col(n) || matches!(n.kind, Kind::Var { .. });
                if matches!(func, Func::Agg(_)) && !args.first().is_some_and(is_col_or_name) {
                    return Err(ExprError::at(
                        pos,
                        format!("function '{canonical}' needs a column such as col(A) or col(A)[1:10] as its argument"),
                    ));
                }
                if let Func::Column(f) = func {
                    for (k, a) in args.iter().enumerate() {
                        if (f.all || f.cols.contains(&k)) && !is_col_or_name(a) {
                            return Err(ExprError::at(
                                pos,
                                format!("function '{canonical}' needs a column such as col(A) as argument {}", k + 1),
                            ));
                        }
                    }
                    if let Some(k) = f.condition {
                        let Kind::Str(text) = &args[k].kind else {
                            return Err(ExprError::at(
                                pos,
                                format!("function '{canonical}' needs a condition in quotes, such as \"col(A)>5\""),
                            ));
                        };
                        let (parsed, at) = (condition(text, &args[0], args[k].pos())?, args[k].pos());
                        args[k] = Node::new(Kind::Condition(Box::new(parsed)), at)?;
                    }
                }
                let needs_col = |what: &str| {
                    ExprError::at(
                        pos,
                        format!("function '{canonical}' needs a column such as col(A) as its {what} argument"),
                    )
                };
                if matches!(func, Func::Vec(_)) && !args.first().is_some_and(is_col_or_name) {
                    return Err(needs_col("first"));
                }
                if matches!(func, Func::Lookup) {
                    let plain = |n: &Node| matches!(n.kind, Kind::Col { .. });
                    if !plain(&args[1]) {
                        return Err(needs_col("second"));
                    }
                    if args.get(2).is_some_and(|n| !plain(n)) {
                        return Err(needs_col("third"));
                    }
                }
                Node::new(Kind::Call { func, args }, pos)
            }
            // The fits give two outputs, so they are statements of Before Formula Scripts only (T834).
            Resolved::Unknown if ["gamfit", "wblfit"].iter().any(|f| name.eq_ignore_ascii_case(f)) => {
                Err(ExprError::at(
                    pos,
                    format!("{name} gives two outputs: put {name}(col(A), a, b); in the Before Formula Scripts box"),
                ))
            }
            Resolved::Unknown => Err(ExprError::at(pos, format!("unknown function '{name}'"))),
            Resolved::BadArity { name, expected } => Err(ExprError::at(
                pos,
                format!(
                    "function '{name}' takes {expected}, but {} {} given",
                    args.len(),
                    if args.len() == 1 { "was" } else { "were" }
                ),
            )),
        }
    }

    /// Parses after `col (` or `wcol (`: a short name, a quoted long name, a 1-based number or `j` with an offset.
    /// In `wcol` a bare `j` is the position of the formula's column: Origin 2016 read its own column for `wcol(j)` on
    /// a sheet that has a column J, where `col(j)` read column J (T734).
    fn column_ref(&mut self, pos: usize, wcol: bool) -> Result<Node, ExprError> {
        let t = self.advance();
        let r = match t.tok {
            Tok::Ident(s) if wcol && s == "j" && self.peek_tok() == &Tok::RParen => ColumnRef::Relative(0),
            Tok::Ident(s) if s == "j" && matches!(self.peek_tok(), Tok::Plus | Tok::Minus) => {
                let sign = if self.advance().tok == Tok::Minus { -1 } else { 1 };
                let offset = self.advance();
                match offset.tok {
                    Tok::Num(v) if v.fract() == 0.0 && (0.0..1e9).contains(&v) => ColumnRef::Relative(sign * v as i64),
                    _ => return Err(ExprError::at(offset.pos, "expected a whole number after j+ or j- inside col()")),
                }
            }
            Tok::Ident(s) => ColumnRef::Short(s),
            Tok::Str(s) => ColumnRef::Long(s),
            Tok::Num(v) => {
                if v >= 1.0 && v.fract() == 0.0 && v < 1e9 {
                    ColumnRef::Index(v as usize)
                } else {
                    return Err(ExprError::at(t.pos, "a column number must be a whole number, 1 or more"));
                }
            }
            other => {
                return Err(ExprError::at(
                    t.pos,
                    format!("expected a column name, \"long name\" or number inside col(), found {}", other.describe()),
                ));
            }
        };
        self.expect(Tok::RParen, "after the column name")?;
        Node::new(Kind::Col { r, pos }, pos)
    }
}

/// Whether an expression reads a column as a whole, so that it has a value for every row: `col(A)*2`,
/// `abs(col(A))`, `col(A)$`, but not the cell `col(A)[1]`, a statistic such as `mean(col(A))`, or a `%()`.
pub(crate) fn reads_whole_column(n: &Node) -> bool {
    grow_stack(|| match &n.kind {
        Kind::Col { .. } | Kind::Range { .. } => true,
        Kind::Unary(_, a) | Kind::Text(a) => reads_whole_column(a),
        Kind::Binary(_, a, b) => reads_whole_column(a) || reads_whole_column(b),
        Kind::Cond(a, b, c) => reads_whole_column(a) || reads_whole_column(b) || reads_whole_column(c),
        // `lookup` has a value for every row of its first argument only; `cell` is one cell.
        Kind::Call { func: Func::Lookup, args } => args.first().is_some_and(reads_whole_column),
        // `count` and `median` have a value for every row only through their option.
        Kind::Call { func: Func::Agg(_), args } => args.get(1).is_some_and(reads_whole_column),
        Kind::Call { func: Func::Cell, .. } => false,
        Kind::Call { func: Func::Column(f), args } => {
            column_result(f, args)
                || args.iter().enumerate().any(|(k, a)| !f.takes_column(k, a) && reads_whole_column(a))
        }
        Kind::Call { args, .. } => args.iter().any(reads_whole_column),
        _ => false,
    })
}

/// Whether a column function gives a column for these arguments: `percentile` gives one value for one percentage.
pub(crate) fn column_result(f: &ColumnFn, args: &[Node]) -> bool {
    f.vector && (f.flex.is_empty() || f.flex.iter().any(|&k| args.get(k).is_some_and(reads_whole_column)))
}

/// Parses what follows the comparison sign of a short condition, as if `element` and the sign stood before it:
/// `5 && col(A)<10` after `>` is `(element > 5) && col(A) < 10`. A bare name right after the sign is a column.
/// Also gives where in `rest` the text after such a bare name starts (0 without one).
fn parse_short_condition(element: Node, op: BinOp, rest: &str, pos: usize) -> Result<(Node, usize), ExprError> {
    let toks = lex(rest)?;
    let mut p = Parser { source: rest.to_string(), toks, at: 0, nesting: 0 };
    let mut operand = p.additive()?;
    let mut after_column = 0;
    if let Kind::Var { name, .. } = &operand.kind
        && !name.eq_ignore_ascii_case("i")
    {
        operand = Node::new(Kind::Col { r: ColumnRef::Short(name.clone()), pos }, pos)?;
        after_column = p.peek().pos;
    }
    let first = Node::new(Kind::Binary(op, Box::new(element), Box::new(operand)), pos)?;
    let compared = p.rest_of_level(first, Parser::additive, COMPARE)?;
    let both = p.rest_of_level(compared, Parser::compare, AND)?;
    let node = p.rest_of_level(both, Parser::and, OR)?;
    let t = p.peek();
    if t.tok != Tok::End {
        return Err(ExprError::at(t.pos, format!("expected an operator, found {}", t.tok.describe())));
    }
    Ok((node, after_column))
}

/// Parses the text of a condition, in which a text may also stand in single quotes (`col(A)=='x'`).
fn parse_condition(text: &str) -> Result<Node, ExprError> {
    parse_root(text).or_else(|e| parse_root(&text.replace('\'', "\"")).map_err(|_| e))
}

/// The comparison sign a short condition starts with, and the text after it.
fn leading_comparison(text: &str) -> Option<(&str, BinOp)> {
    let operators = [
        ("==", BinOp::Eq),
        ("!=", BinOp::Ne),
        ("<>", BinOp::Ne),
        ("<=", BinOp::Le),
        (">=", BinOp::Ge),
        ("=", BinOp::Eq),
        ("<", BinOp::Lt),
        (">", BinOp::Gt),
    ];
    operators.iter().find_map(|(s, op)| text.strip_prefix(s).map(|r| (r.trim(), *op)))
}

/// Whether a condition text without a leading sign compares; any other one is a value to be equal to.
fn is_comparison(node: &Node) -> bool {
    matches!(
        node.kind,
        Kind::Binary(
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::Eq | BinOp::Ne | BinOp::And | BinOp::Or,
            ..,
        ) | Kind::Unary(UnOp::Not, _)
    )
}

/// Where in the condition text of `countif` and the like the code starts that can read names of cells, as
/// [`condition`] reads it: after the column of a short form such as `>F`. `None` when it is a plain value or text, or
/// cannot be read (T434: a rename of a name changes the code and leaves texts).
pub fn condition_code(text: &str) -> Option<usize> {
    let start = |part: &str| part.as_ptr() as usize - text.as_ptr() as usize;
    let trimmed = text.trim();
    let Some((rest, op)) = leading_comparison(trimmed) else {
        return parse_condition(trimmed).ok().filter(is_comparison).map(|_| start(trimmed));
    };
    let parse = |rest: &str| {
        let element = Node::new(Kind::Num(0.0), 0)?;
        parse_short_condition(element, op, rest, 0)
    };
    let (_, after_column) = parse(rest).or_else(|_| parse(&rest.replace('\'', "\""))).ok()?;
    Some(start(rest) + after_column)
}

/// The condition text of `countif` and the like as an expression over the rows of `column`: a condition that compares
/// (`col(A)>5 && col(A)<10`), a comparison of the column's value (`>5`, `!=2`, `<>146`, `=F` with column F), a
/// number or a text to be equal to.
fn condition(text: &str, column: &Node, pos: usize) -> Result<Node, ExprError> {
    // The value of the function's own column in the row looked at.
    let element = match &column.kind {
        Kind::Range { base, .. } => (**base).clone(),
        _ => column.clone(),
    };
    let text = text.trim();
    let compare = |op: BinOp, rhs: Node| Node::new(Kind::Binary(op, Box::new(element.clone()), Box::new(rhs)), pos);
    let literal = |s: &str| {
        let s = s.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')).unwrap_or(s);
        Node::new(Kind::Str(s.to_string()), pos)
    };
    if let Some((rest, op)) = leading_comparison(text) {
        let refuse = |why: &str| ExprError::at(pos, format!("in the condition \"{text}\": {why}"));
        if rest.is_empty() {
            return Err(refuse("nothing to compare with after the sign"));
        }
        let parse = |rest: &str| parse_short_condition(element.clone(), op, rest, pos).map(|(node, _)| node);
        return parse(rest).or_else(|e| {
            parse(&rest.replace('\'', "\"")).or_else(|_| {
                // Only plain words, or a text in single quotes, are a text: every number compares as smaller than
                // one, so a mistyped number or function taken as a text would count all rows or none.
                let quoted = rest.len() > 1 && rest.starts_with('\'') && rest.ends_with('\'');
                let words = rest.starts_with(char::is_alphabetic)
                    && rest.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '.'));
                if words || (quoted && !rest.contains(['<', '>', '=', '&', '|'])) {
                    compare(op, literal(rest)?)
                } else {
                    Err(refuse(&format!("{} (a text goes in single quotes)", e.message())))
                }
            })
        });
    }
    match parse_condition(text) {
        Ok(node) => match &node.kind {
            _ if is_comparison(&node) => Ok(node),
            Kind::Num(_) => compare(BinOp::Eq, node),
            Kind::Unary(UnOp::Neg | UnOp::Plus, a) if matches!(a.kind, Kind::Num(_)) => compare(BinOp::Eq, node),
            _ => compare(BinOp::Eq, literal(text)?),
        },
        Err(e) if text.contains(['<', '>', '=', '&', '|']) => {
            Err(ExprError::at(pos, format!("in the condition \"{text}\": {}", e.message())))
        }
        Err(_) => compare(BinOp::Eq, literal(text)?),
    }
}

/// An argument of `date` or `time`. A column, or a sum that starts with one, loses its signs and is marked, so
/// that it is read as Origin reads it (see `date_argument` in `eval.rs`).
fn date_argument(n: Node) -> Result<Node, ExprError> {
    let mut inner = &n;
    while let Kind::Unary(UnOp::Neg | UnOp::Plus, a) = &inner.kind {
        inner = a;
    }
    let mut head = inner;
    while let Kind::Binary(BinOp::Add, a, _) = &head.kind {
        head = a;
        while let Kind::Unary(UnOp::Neg | UnOp::Plus, a) = &head.kind {
            head = a;
        }
    }
    let column = matches!(
        head.kind,
        Kind::Col { .. } | Kind::Text(_) | Kind::Call { func: Func::Vec(VecFn::Cumsum | VecFn::Diff), .. }
    );
    if !column || matches!(inner.kind, Kind::Call { .. }) {
        return Ok(unsigned_column(n));
    }
    let pos = inner.pos();
    Node::new(Kind::Call { func: Func::DateArg, args: vec![inner.clone()] }, pos)
}

/// `-col(A)`, however many minus signs, as `col(A)`; anything else as it is.
fn unsigned_column(n: Node) -> Node {
    let mut inner = &n;
    while let Kind::Unary(UnOp::Neg, a) = &inner.kind {
        inner = a;
    }
    if matches!(inner.kind, Kind::Col { .. }) { inner.clone() } else { n }
}
