//! Bounded `@(...)` patterns for column-backed axis titles. Values are never rescanned.

enum Part<'a> {
    Literal(&'a str),
    Column(&'a str),
}

fn parts(option: &str) -> Option<Vec<Part<'_>>> {
    let raw = option.trim().strip_prefix("@(")?;
    let close = crate::axis_title_refs::closing_parenthesis(raw)?;
    if close + 1 != raw.len() {
        return None;
    }
    let body = &raw[..close];
    let mut parts = Vec::new();
    let (mut from, mut at) = (0, 0);
    while at < body.len() {
        let rest = &body[at..];
        if rest.starts_with(r"\\") {
            at += 2;
            continue;
        }
        if let Some(prefix) = [r"\h(", r"\v("].into_iter().find(|prefix| rest.starts_with(prefix)) {
            at += crate::axis_title_refs::closing_parenthesis(&rest[prefix.len()..])
                .map_or(rest.len(), |end| prefix.len() + end + 1);
            continue;
        }
        if rest.starts_with("%(") || rest.starts_with("$(") {
            return None; // General substitutions and numeric expressions are not pattern fields.
        }
        if let Some(after) = rest.strip_prefix('@') {
            let mut len = 1 + after.bytes().take_while(u8::is_ascii_alphanumeric).count();
            if len > 1 {
                if rest[..len].eq_ignore_ascii_case("@LD") && rest[len..].starts_with('"') {
                    // Consume the whole quoted key so field-like text in its name stays data.
                    len += 2 + rest[len + 1..].find('"')?;
                    crate::layout::named_user_parameter(&rest[..len])?;
                } else if !matches!(
                    rest[..len].to_ascii_uppercase().as_str(),
                    "@LG"
                        | "@U"
                        | "@LL"
                        | "@L"
                        | "@LU"
                        | "@LC"
                        | "@LS"
                        | "@C"
                        | "@LA"
                        | "@LN"
                        | "@D"
                        | "@W"
                        | "@WL"
                        | "@WS"
                        | "@LP"
                ) {
                    return None;
                }
                if from < at {
                    parts.push(Part::Literal(&body[from..at]));
                }
                parts.push(Part::Column(&rest[..len]));
                at += len;
                from = at;
                continue;
            }
            if after.starts_with('(') {
                return None; // Nested pattern evaluation is outside this bounded form.
            }
        }
        at += rest.chars().next().map_or(1, char::len_utf8);
    }
    if from < body.len() {
        parts.push(Part::Literal(&body[from..]));
    }
    Some(parts)
}

pub(crate) fn supported(option: &str) -> bool {
    parts(option).is_some()
}

pub(crate) fn render(option: &str, mut column: impl FnMut(&str) -> String) -> Option<String> {
    let parts = parts(option)?;
    let mut out = String::with_capacity(option.len());
    for part in parts {
        match part {
            Part::Literal(text) => out.push_str(text),
            Part::Column(code) => out.push_str(&column(code)),
        }
    }
    Some(out)
}
