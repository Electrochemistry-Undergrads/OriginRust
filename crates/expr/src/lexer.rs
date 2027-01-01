//! Turns formula text into tokens.

use crate::error::ExprError;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Tok {
    Num(f64),
    Ident(String),
    Str(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    /// A substitution inside a quoted string retains its text result.
    QuotedSubstitution,
    Caret,
    LParen,
    /// The bracket that the lowering of a quoted text puts around its pieces; no parentheses were written.
    LGroup,
    RParen,
    LBracket,
    RBracket,
    Comma,
    Question,
    Colon,
    Lt,
    Le,
    Gt,
    Ge,
    EqEq,
    Ne,
    Not,
    Dollar,
    AndAnd,
    OrOr,
    End,
}

impl Tok {
    /// Short description for error messages.
    pub(crate) fn describe(&self) -> String {
        match self {
            Tok::Num(_) => "a number".into(),
            Tok::Ident(s) => format!("the name '{s}'"),
            Tok::Str(_) => "a text string".into(),
            Tok::Plus => "'+'".into(),
            Tok::Minus => "'-'".into(),
            Tok::Star => "'*'".into(),
            Tok::Slash => "'/'".into(),
            Tok::Percent => "'%'".into(),
            Tok::QuotedSubstitution => "a string substitution".into(),
            Tok::Caret => "'^'".into(),
            Tok::LParen | Tok::LGroup => "'('".into(),
            Tok::RParen => "')'".into(),
            Tok::LBracket => "'['".into(),
            Tok::RBracket => "']'".into(),
            Tok::Comma => "','".into(),
            Tok::Question => "'?'".into(),
            Tok::Colon => "':'".into(),
            Tok::Lt => "'<'".into(),
            Tok::Le => "'<='".into(),
            Tok::Gt => "'>'".into(),
            Tok::Ge => "'>='".into(),
            Tok::EqEq => "'=='".into(),
            Tok::Ne => "'!='".into(),
            Tok::Dollar => "'$'".into(),
            Tok::Not => "'!'".into(),
            Tok::AndAnd => "'&&'".into(),
            Tok::OrOr => "'||'".into(),
            Tok::End => "the end of the expression".into(),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Token {
    pub tok: Tok,
    pub pos: usize,
}

fn is_ident_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_ident_part(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

fn is_number_start(bytes: &[u8], pos: usize) -> bool {
    let digit = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_digit);
    digit(pos) || (bytes.get(pos) == Some(&b'.') && digit(pos + 1))
}

/// The end of the number that starts at `pos`: digits, optional fraction, optional exponent (only when digits follow).
fn number_end(bytes: &[u8], pos: usize) -> usize {
    let digits = |from: usize| from + bytes[from..].iter().take_while(|b| b.is_ascii_digit()).count();
    let mut end = digits(pos);
    if bytes.get(end) == Some(&b'.') {
        end = digits(end + 1);
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let exponent = end + 1 + sign;
        if bytes.get(exponent).is_some_and(u8::is_ascii_digit) {
            end = digits(exponent);
        }
    }
    end
}

/// The end of the name that starts at `pos`.
fn name_end(src: &str, pos: usize) -> usize {
    let end = src[pos..].find(|c| !is_ident_part(c)).map_or(src.len(), |n| pos + n);
    // `stdev.s(` and `stdev.p(` are function names (T808).
    let suffix = src[pos..end].eq_ignore_ascii_case("stdev")
        && matches!(src.as_bytes().get(end..end + 2), Some([b'.', b's' | b'S' | b'p' | b'P']))
        && !src[end + 2..].chars().next().is_some_and(is_ident_part);
    if suffix { end + 2 } else { end }
}

/// A name or a number of a formula, as [`word_at`] finds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    Name,
    Number,
}

/// The name or number that starts at byte `pos` of a formula and where it ends, cut as the formula itself is read.
/// It also works in a text that cannot be parsed as a whole, such as a script or `mean(B1:B5)` (T434).
pub fn word_at(src: &str, pos: usize) -> Option<(Word, usize)> {
    if is_number_start(src.as_bytes(), pos) {
        return Some((Word::Number, number_end(src.as_bytes(), pos)));
    }
    src[pos..].starts_with(is_ident_start).then(|| (Word::Name, name_end(src, pos)))
}

/// Where the `)` is that closes the substitution `%(` at byte `start` of a formula.
pub fn substitution_close(src: &str, start: usize) -> Option<usize> {
    substitution_end(src, start, 0, 0).ok()
}

/// The text that `%(inner)` in quotes stands for when `inner` is a keyword and not a formula.
pub fn substitution_keyword(inner: &str) -> Option<&'static str> {
    match inner.trim().to_ascii_uppercase().as_str() {
        "TAB" => Some("\t"),
        "CRLF" => Some("\r\n"),
        _ => None,
    }
}

/// Splits `src` into tokens; the last token is always [`Tok::End`].
pub(crate) fn lex(src: &str) -> Result<Vec<Token>, ExprError> {
    lex_at(src, 0, 0)
}

const MAX_SUBSTITUTION_NESTING: usize = 64;

fn lex_at(src: &str, base: usize, depth: usize) -> Result<Vec<Token>, ExprError> {
    let bytes = src.as_bytes();
    let mut out = Vec::new();
    let mut chars = src.char_indices().peekable();
    while let Some(&(pos, c)) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }
        if is_number_start(bytes, pos) {
            let end = number_end(bytes, pos);
            let text = &src[pos..end];
            let value: f64 =
                text.parse().map_err(|_| ExprError::at(base + pos, format!("malformed number '{text}'")))?;
            if !value.is_finite() {
                return Err(ExprError::at(base + pos, format!("number '{text}' is too large")));
            }
            while chars.peek().is_some_and(|&(i, _)| i < end) {
                chars.next();
            }
            out.push(Token { tok: Tok::Num(value), pos: base + pos });
            continue;
        }
        if is_ident_start(c) {
            let end = name_end(src, pos);
            while chars.peek().is_some_and(|&(i, _)| i < end) {
                chars.next();
            }
            out.push(Token { tok: Tok::Ident(src[pos..end].to_string()), pos: base + pos });
            continue;
        }
        if c == '"' {
            let (tokens, end) = quoted_tokens(src, pos, base, depth)?;
            out.extend(tokens);
            while chars.peek().is_some_and(|&(i, _)| i < end) {
                chars.next();
            }
            continue;
        }
        chars.next();
        let next = chars.peek().map(|&(_, ch)| ch);
        let tok = match (c, next) {
            ('<', Some('=')) => Tok::Le,
            ('>', Some('=')) => Tok::Ge,
            ('=', Some('=')) => Tok::EqEq,
            ('!', Some('=')) => Tok::Ne,
            ('&', Some('&')) => Tok::AndAnd,
            ('|', Some('|')) => Tok::OrOr,
            _ => single(c, base + pos)?,
        };
        if matches!(tok, Tok::Le | Tok::Ge | Tok::EqEq | Tok::Ne | Tok::AndAnd | Tok::OrOr) {
            chars.next();
        }
        out.push(Token { tok, pos: base + pos });
    }
    out.push(Token { tok: Tok::End, pos: base + src.len() });
    Ok(out)
}

/// Finds a closing quote or substitution without building tokens. The mutual scans preserve
/// quotes inside substitutions and substitutions inside quoted arguments, with bounded depth.
fn quoted_end(src: &str, start: usize, base: usize, depth: usize) -> Result<usize, ExprError> {
    if depth >= MAX_SUBSTITUTION_NESTING {
        return Err(ExprError::at(base + start, "string substitution is nested too deeply"));
    }
    let mut at = start + 1;
    while at < src.len() {
        if src[at..].starts_with("%%") {
            at += 2;
        } else if src[at..].starts_with("%(") {
            at = substitution_end(src, at, base, depth + 1)? + 1;
        } else if src.as_bytes()[at] == b'"' {
            return Ok(at + 1);
        } else {
            at += src[at..].chars().next().expect("inside the string").len_utf8();
        }
    }
    Err(ExprError::at(base + start, "text string is missing its closing '\"'"))
}

/// The characters of `src` outside quoted text, with their byte positions: a quoted name may hold any separator or
/// bracket (T834). A quote that is never closed counts as an ordinary character; the lexer reports it later.
pub(crate) fn outside_quotes(src: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut at = 0;
    std::iter::from_fn(move || {
        while src[at..].starts_with('"')
            && let Ok(end) = quoted_end(src, at, 0, 0)
        {
            at = end;
        }
        let c = src[at..].chars().next()?;
        let pos = at;
        at += c.len_utf8();
        Some((pos, c))
    })
}

fn substitution_end(src: &str, start: usize, base: usize, depth: usize) -> Result<usize, ExprError> {
    if depth >= MAX_SUBSTITUTION_NESTING {
        return Err(ExprError::at(base + start, "string substitution is nested too deeply"));
    }
    let mut at = start + 2;
    let mut parens = 1usize;
    while at < src.len() {
        match src.as_bytes()[at] {
            b'"' => {
                at = quoted_end(src, at, base, depth + 1)?;
                continue;
            }
            b'(' => parens += 1,
            b')' => {
                parens -= 1;
                if parens == 0 {
                    return Ok(at);
                }
            }
            _ => {}
        }
        at += src[at..].chars().next().expect("inside the substitution").len_utf8();
    }
    Err(ExprError::at(base + start, "string substitution is missing its closing ')'"))
}

/// Lowers interpolation to grouped string concatenation. Only formula text is tokenized;
/// text read from cells or metadata is never reparsed as an expression or command.
fn quoted_tokens(src: &str, start: usize, base: usize, depth: usize) -> Result<(Vec<Token>, usize), ExprError> {
    if depth >= MAX_SUBSTITUTION_NESTING {
        return Err(ExprError::at(base + start, "string substitution is nested too deeply"));
    }
    let mut out = Vec::new();
    let mut literal = String::new();
    let mut at = start + 1;
    let mut interpolated = false;
    while at < src.len() {
        if src.as_bytes()[at] == b'"' {
            out.push(Token { tok: Tok::Str(literal), pos: base + start });
            if interpolated {
                out.push(Token { tok: Tok::RParen, pos: base + at });
            }
            return Ok((out, at + 1));
        }
        if src[at..].starts_with("%%") {
            literal.push('%');
            at += 2;
            continue;
        }
        if src[at..].starts_with("%(") {
            let close = substitution_end(src, at, base, depth + 1)?;
            if !interpolated {
                out.push(Token { tok: Tok::LGroup, pos: base + start });
                interpolated = true;
            }
            out.push(Token { tok: Tok::Str(std::mem::take(&mut literal)), pos: base + start });
            out.push(Token { tok: Tok::Plus, pos: base + at });
            out.push(Token { tok: Tok::QuotedSubstitution, pos: base + at });
            out.push(Token { tok: Tok::LParen, pos: base + at });
            let inner = &src[at + 2..close];
            if let Some(keyword) = substitution_keyword(inner) {
                out.push(Token { tok: Tok::Str(keyword.into()), pos: base + at });
            } else {
                let mut tokens = lex_at(inner, base + at + 2, depth + 1)?;
                tokens.pop(); // The surrounding expression supplies its own end token.
                out.extend(tokens);
            }
            out.push(Token { tok: Tok::RParen, pos: base + close });
            out.push(Token { tok: Tok::Plus, pos: base + close });
            at = close + 1;
            continue;
        }
        let ch = src[at..].chars().next().expect("inside the string");
        literal.push(ch);
        at += ch.len_utf8();
    }
    Err(ExprError::at(base + start, "text string is missing its closing '\"'"))
}

fn single(c: char, pos: usize) -> Result<Tok, ExprError> {
    Ok(match c {
        '+' => Tok::Plus,
        '-' => Tok::Minus,
        '*' => Tok::Star,
        '/' => Tok::Slash,
        '%' => Tok::Percent,
        '^' => Tok::Caret,
        '(' => Tok::LParen,
        ')' => Tok::RParen,
        '[' => Tok::LBracket,
        ']' => Tok::RBracket,
        ',' => Tok::Comma,
        '?' => Tok::Question,
        ':' => Tok::Colon,
        '<' => Tok::Lt,
        '>' => Tok::Gt,
        '!' => Tok::Not,
        '$' => Tok::Dollar,
        '=' => {
            return Err(ExprError::at(pos, "a single '=' is not an operator here; use '==' to compare"));
        }
        '&' => {
            return Err(ExprError::at(pos, "'&' must be doubled ('&&') to mean logical and"));
        }
        '|' => {
            return Err(ExprError::at(pos, "'|' must be doubled ('||') to mean logical or"));
        }
        _ => return Err(ExprError::at(pos, format!("unexpected character '{c}'"))),
    })
}
