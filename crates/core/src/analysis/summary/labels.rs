//! The texts of the arrangements in their space: how wide a text is about, and how the name of a variable and its
//! group is shortened. The group's values are kept as long as they fit alone: the variable's name is cut first, then
//! the group columns' names. Two different names never get the same short text.

use crate::label_links::closing;
use std::collections::{BTreeSet, HashMap};

/// The least a name is cut to before the next part is cut, in em: a letter or two and "...".
const STUB_EM: f64 = 2.5;

/// The width of a character in em: at least the advance width in Arial Bold and Arial for the letters, digits and
/// signs of a keyboard (0.78 for most capitals), one em for the ideographs and other wide characters from U+2E80.
fn char_em(c: char) -> f64 {
    match c {
        ' ' | '.' | ',' | '\'' | '/' | '\\' | '|' | 'i' | 'j' | 'l' | 'I' => 0.3,
        '-' | '!' | ':' | ';' | '(' | ')' | '[' | ']' | '{' | '}' | '*' | '`' | 'f' | 'r' | 't' => 0.4,
        '0'..='9' => 0.56,
        'm' | 'M' | '%' => 0.89,
        'W' | '@' => 1.02,
        'w' | '&' | 'A'..='Z' => 0.78,
        '\0'..='\x7f' => 0.62,
        // A pictograph of the emoji fonts is wider than it is high.
        '\u{1F000}'.. => 1.25,
        c if c < '\u{2E80}' && c.is_lowercase() => 0.8,
        _ => 1.0,
    }
}

/// The width of a text in em of its font size.
pub(super) fn text_em(text: &str) -> f64 {
    text.chars().map(char_em).sum()
}

/// The text shortened to at most `room` em. Its first `same` characters are also those of another text: when the cut
/// would leave only these, the text goes on at the word in which it differs ("Sample... with the number 7").
fn cut(text: &str, room: f64, same: usize) -> String {
    const DOTS: &str = "...";
    if text_em(text) <= room {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    // How many of the characters from `from` on fit in `room`.
    let fitting = |from: usize, room: f64| {
        let mut used = 0.0;
        chars[from..]
            .iter()
            .take_while(|c| {
                used += char_em(**c);
                used <= room + 1e-9
            })
            .count()
    };
    let part = |from: usize, to: usize| chars[from..to].iter().collect::<String>();
    let room = room - text_em(DOTS);
    let head = fitting(0, room);
    if head > same || same == 0 {
        return format!("{}{DOTS}", part(0, head).trim_end());
    }
    // The start of the word in which the text differs, and before it a short start of the text.
    let differs = same.min(chars.len() - 1);
    let mut from = differs;
    while from > 0 && differs - from < 8 && chars[from - 1].is_alphanumeric() {
        from -= 1;
    }
    let lead = fitting(0, room * 0.3).min(from);
    let room = room - text_em(&part(0, lead));
    if text_em(&part(from, chars.len())) > room {
        // The end does not fit either. The place where the text differs has to.
        if from + fitting(from, room - text_em(DOTS)) <= differs {
            from = differs;
        }
        let to = from + fitting(from, room - text_em(DOTS));
        return format!("{}{DOTS}{}{DOTS}", part(0, lead), part(from, to));
    }
    while from > lead && text_em(&part(from - 1, chars.len())) <= room {
        from -= 1;
    }
    format!("{}{DOTS}{}", part(0, lead), part(from, chars.len()))
}

/// The text shortened with "..." to `width_in` inches at `pt` points.
pub(super) fn fit(text: &str, width_in: f64, pt: f64) -> String {
    cut(text, width_in * 72.0 / pt, 0)
}

/// The text of a name with its units in brackets, shortened to `width_in` inches at `pt` points. The units stay: when the
/// name does not fit beside them, the name is cut first, and the units only when not even a stub of the name fits.
pub(super) fn fit_with_unit(name: &str, units: &str, width_in: f64, pt: f64) -> String {
    let room = width_in * 72.0 / pt;
    if units.is_empty() {
        return cut(name, room, 0);
    }
    let tail = format!(" ({units})");
    let tail_em = text_em(&tail);
    if text_em(name) + tail_em <= room {
        return format!("{name}{tail}");
    }
    // A name shorter than a stub keeps all of itself: the stub is what it would be cut to.
    if tail_em + text_em(name).min(STUB_EM) <= room {
        return format!("{}{tail}", cut(name, room - tail_em, 0));
    }
    let inside = cut(units, room - text_em(" ()"), 0);
    format!("({inside})")
}

/// Shares `room` among parts that want these widths: none gets more than it wants, and what the short ones leave goes
/// to the long ones.
fn share(wanted: &[f64], room: f64) -> Vec<f64> {
    let mut order: Vec<usize> = (0..wanted.len()).collect();
    order.sort_by(|a, b| wanted[*a].total_cmp(&wanted[*b]));
    let mut out = vec![0.0; wanted.len()];
    let mut left = room.max(0.0);
    for (k, i) in order.iter().enumerate() {
        out[*i] = wanted[*i].min(left / (wanted.len() - k) as f64);
        left -= out[*i];
    }
    out
}

/// The name of a row: its variable, the names of the group columns and the group's values. The names or the variable
/// are left out where a label does not show them.
#[derive(Clone, Debug, Default)]
pub(super) struct Name {
    pub var: String,
    pub group_names: Vec<String>,
    pub values: Vec<String>,
}

/// "Weight Luxury=N, Sex=M", "Weight N, M" without the group columns' names.
fn joined(var: &str, group_names: &[String], values: &[String]) -> String {
    let group: Vec<String> = match group_names {
        [] => values.to_vec(),
        names => names.iter().zip(values).map(|(n, v)| format!("{n}={v}")).collect(),
    };
    let group = group.join(", ");
    if var.is_empty() || group.is_empty() { format!("{var}{group}") } else { format!("{var} {group}") }
}

/// For each different text of `texts` the number of characters it has in common with the start of another one.
fn same_starts<'a>(texts: impl Iterator<Item = &'a str>) -> HashMap<&'a str, usize> {
    let sorted: Vec<&str> = texts.collect::<BTreeSet<_>>().into_iter().collect();
    let common = |a: &str, b: &str| a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    let mut out: HashMap<&str, usize> = sorted.iter().map(|t| (*t, 0)).collect();
    // In the order of their characters the text with the longest common start stands beside each text.
    for pair in sorted.windows(2) {
        let n = common(pair[0], pair[1]);
        for t in pair {
            let same = out.get_mut(t).expect("every text is listed");
            *same = n.max(*same);
        }
    }
    out
}

impl Name {
    pub fn full(&self) -> String {
        joined(&self.var, &self.group_names, &self.values)
    }

    /// The name in `room` em. `same` and `same_values` are the common starts of the variable's name and of the values.
    /// The variable may be left out for a value that fits only alone, unless `keep_var`.
    fn shortened(&self, room: f64, same: usize, same_values: &[usize], keep_var: bool) -> String {
        let (var, names, values) = (&self.var, &self.group_names, &self.values);
        let em = |var: &str, names: &[String]| text_em(&joined(var, names, values));
        let stub = |text: &str| text_em(text).min(STUB_EM);
        let full = self.full();
        if text_em(&full) <= room || values.is_empty() {
            return cut(&full, room, same);
        }
        // The variable's name.
        let left = room - em(var, names) + text_em(var);
        if !var.is_empty() && left >= stub(var) {
            return joined(&cut(var, left, same), names, values);
        }
        // The names of the group columns, beside the shortest name of the variable.
        let short = cut(var, STUB_EM, 0);
        if !names.is_empty() {
            let wanted: Vec<f64> = names.iter().map(|n| text_em(n)).collect();
            let shares = share(&wanted, room - em(&short, names) + wanted.iter().sum::<f64>());
            if names.iter().zip(&shares).all(|(n, s)| *s >= stub(n) - 1e-9) {
                let names: Vec<String> = names.iter().zip(&shares).map(|(n, s)| cut(n, *s + 1e-9, 0)).collect();
                return joined(&short, &names, values);
            }
            let left = room - em(var, &[]) + text_em(var);
            if !var.is_empty() && left >= stub(var) {
                return joined(&cut(var, left, same), &[], values);
            }
        }
        // The values alone.
        if (var.is_empty() || !keep_var) && em("", &[]) <= room {
            return joined("", &[], values);
        }
        let short = cut(var, room * 0.3, same);
        let wanted: Vec<f64> = values.iter().map(|v| text_em(v)).collect();
        let shares = share(&wanted, room - em(&short, &[]) + wanted.iter().sum::<f64>());
        let values: Vec<String> =
            values.iter().zip(&shares).zip(same_values).map(|((v, s), same)| cut(v, *s + 1e-9, *same)).collect();
        cut(&joined(&short, &[], &values), room, 0)
    }
}

/// The names, each at most `width_in` inches wide at `pt` points. Names that differ stay different: a cut text shows
/// the place where it differs from the others, and where even this does not do the names are numbered.
pub(super) fn shortened(names: &[Name], width_in: f64, pt: f64) -> Vec<String> {
    let room = width_in * 72.0 / pt;
    let vars = same_starts(names.iter().map(|n| n.var.as_str()));
    let columns = names.iter().map(|n| n.values.len()).max().unwrap_or(0);
    let values: Vec<HashMap<&str, usize>> =
        (0..columns).map(|k| same_starts(names.iter().filter_map(|n| n.values.get(k)).map(String::as_str))).collect();
    let all = |room: f64, keep_var: bool| -> Vec<String> {
        let one = |n: &Name| {
            let same: Vec<usize> = n.values.iter().zip(&values).map(|(v, s)| s[v.as_str()]).collect();
            n.shortened(room, vars[n.var.as_str()], &same, keep_var)
        };
        names.iter().map(one).collect()
    };
    let full: Vec<String> = names.iter().map(Name::full).collect();
    for keep_var in [false, true] {
        let short = all(room, keep_var);
        let mut of: HashMap<&str, &str> = HashMap::new();
        if short.iter().zip(&full).all(|(s, f)| *of.entry(s).or_insert(f) == f) {
            return short;
        }
    }
    let mut numbers: HashMap<&str, usize> = HashMap::new();
    let numbers: Vec<String> = full
        .iter()
        .map(|f| {
            let next = numbers.len() + 1;
            format!(" #{}", numbers.entry(f).or_insert(next))
        })
        .collect();
    let widest = numbers.iter().map(|n| text_em(n)).fold(0.0, f64::max);
    all(room - widest, true).into_iter().zip(numbers).map(|(s, n)| s + &n).collect()
}

/// The text for a label or a title of a graph: `%(1)` and `\l(1)` in a name are marked to be drawn as they are, not as
/// the name and the symbol of a plot. The other markup of a name (`\g(m)`) works as in every title.
pub(super) fn literal(text: &str) -> String {
    let text = text.replace(['\n', '\r', '\t'], " ");
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        // The length of the token that starts here with `open`, when it is closed.
        let token = |open: &[&str]| {
            let open = open.iter().find(|o| rest.starts_with(**o))?;
            closing(&rest[open.len()..], false).map(|k| open.len() + k + 1)
        };
        let len = if rest.starts_with(r"\\") {
            2
        } else if let Some(len) = token(&[r"\v(", r"\h(", r"\ww("]) {
            len
        } else if let Some(len) = token(&["%(", r"\l(", r"\L("]) {
            out.push_str(&format!(r"\v({})", &rest[..len]));
            at += len;
            continue;
        } else {
            c.len_utf8()
        };
        out.push_str(&rest[..len]);
        at += len;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Advance widths of Arial Bold in em, from the font's own table (the texts below use no other characters).
    fn arial_bold(text: &str) -> f64 {
        let one = |c: char| match c {
            ' ' | '.' | ',' | 'i' | 'j' | 'l' | 'I' => 0.278,
            '(' | ')' | '-' | 'f' | 't' => 0.333,
            '*' | 'r' => 0.389,
            'z' => 0.5,
            '0'..='9' | 'a' | 'c' | 'e' | 'k' | 's' | 'v' | 'x' | 'y' | 'J' => 0.556,
            '=' | '+' => 0.584,
            'b' | 'd' | 'g' | 'h' | 'n'..='q' | 'u' | 'F' | 'L' | 'T' | 'Z' => 0.611,
            'E' | 'P' | 'S' | 'V' | 'X' | 'Y' => 0.667,
            'A'..='D' | 'H' | 'K' | 'N' | 'R' | 'U' => 0.722,
            'G' | 'O' | 'Q' | 'w' => 0.778,
            'M' => 0.833,
            'm' | '%' => 0.889,
            'W' => 0.944,
            '@' => 0.975,
            '\u{4E00}'..='\u{9FFF}' | '\u{3040}'..='\u{30FF}' => 1.0,
            _ => panic!("no width for {c:?}"),
        };
        text.chars().map(one).sum()
    }

    fn name(var: &str, groups: &[(&str, &str)]) -> Name {
        Name {
            var: var.into(),
            group_names: groups.iter().map(|g| g.0.into()).collect(),
            values: groups.iter().map(|g| g.1.into()).collect(),
        }
    }

    /// Cut texts fit their width in the font, whatever they are written with, and use most of it.
    #[test]
    fn cut_texts_fit_their_width_in_the_font() {
        let texts = [
            "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW".to_string(),
            "MMMMMMMMMMWWWWWWWWWWMMMMMMMMMMWWWWWWWWWWMMMM".to_string(),
            "TOTAL OXYGEN CONSUMPTION OF THE CONTROL ELECTRODE".to_string(),
            "Total oxygen consumption of the control electrode after conditioning".to_string(),
            "mmmmmmmmmmmmmmmmmmmmmm%%%%%%%%%%%%@@@@@@@@@@@@@@@@".to_string(),
            "电极表面氧还原反应电流密度测量值在不同条件下的结果比较电极表面氧还原".to_string(),
            "ウェハーのひょうめんウェハーのひょうめんウェハーのひょうめん".to_string(),
            "0123456789.0123456789.0123456789.0123456789.0123456789".to_string(),
        ];
        for text in &texts {
            for (width_in, pt) in [(3.8, 10.0), (3.0, 10.0), (2.0, 10.0), (2.6, 8.0)] {
                let short = fit(text, width_in, pt);
                let wide = arial_bold(&short) * pt / 72.0;
                assert!(short.ends_with("..."), "{short}");
                assert!(wide <= width_in, "{short:?} is {wide:.2} in wide in {width_in} in");
                assert!(wide >= 0.8 * width_in, "{short:?} is only {wide:.2} in wide in {width_in} in");
            }
        }
        assert_eq!(fit("Height Lot=a", 3.0, 10.0), "Height Lot=a");
    }

    /// The variable's name is cut first, then the names of the group columns; a value that fits alone stays whole.
    #[test]
    fn the_value_of_a_group_is_cut_last() {
        let luxury = [name("Engine Displacement", &[("Luxury", "N")]), name("Engine Displacement", &[("Luxury", "Y")])];
        assert_eq!(shortened(&luxury, 3.0, 10.0), ["Engine Displacement Luxury=N", "Engine Displacement Luxury=Y"]);
        assert_eq!(shortened(&luxury, 1.8, 10.0), ["Engine Displ... Luxury=N", "Engine Displ... Luxury=Y"]);
        assert_eq!(shortened(&luxury, 1.0, 10.0), ["En... Lux...=N", "En... Lux...=Y"]);
        assert_eq!(shortened(&luxury, 0.6, 10.0), ["Engi... N", "Engi... Y"]);
        let site = [name("Oxygen", &[("Manufacturing site", "Northern plant")])];
        assert_eq!(shortened(&site, 1.2, 10.0), ["Northern plant"]);
        // Several group columns: each value stays.
        let two = [
            name("Engine Displacement", &[("Luxury", "N"), ("Manufacturer", "Toyota")]),
            name("Engine Displacement", &[("Luxury", "N"), ("Manufacturer", "Nissan")]),
        ];
        for (width, want) in [
            (3.0, ["Engine... Luxury=N, Manufacturer=Toyota", "Engine... Luxury=N, Manufacturer=Nissan"]),
            (2.0, ["En... Lu...=N, Ma...=Toyota", "En... Lu...=N, Ma...=Nissan"]),
        ] {
            assert_eq!(shortened(&two, width, 10.0), want);
        }
    }

    /// Whatever the width, names that differ stay different and fit.
    #[test]
    fn different_groups_keep_different_labels() {
        let values = |f: &dyn Fn(usize) -> String| -> Vec<String> { (0..12).map(f).collect() };
        let sets = [
            values(&|k| format!("A very long group name number {k} with more text than fits in any panel")),
            values(&|k| format!("Northern plant line {}", "one ".repeat(k + 1))),
            values(&|k| format!("{k} Northern plant line number one (night shift)")),
            values(&|k| "第一条生产线夜班工人测量的样品组别甲乙丙丁戊己庚辛".chars().take(12 + k).collect()),
        ];
        let long = "Total oxygen consumption of the control electrode after conditioning";
        for set in &sets {
            for vars in [vec![""], vec![long, "Tiny leakage current density at the counter electrode"]] {
                for more in
                    [None, Some(["The first of the two shifts of the day", "The first of the two shifts of the week"])]
                {
                    let mut names = Vec::new();
                    for var in &vars {
                        for v in set {
                            match more {
                                None => names.push(name(var, &[("Manufacturing site and line", v)])),
                                Some(both) => names.extend(
                                    both.map(|b| name(var, &[("Manufacturing site and line", v), ("Shift", b)])),
                                ),
                            }
                        }
                    }
                    for width in [3.8, 3.0, 2.0, 1.3] {
                        let short = shortened(&names, width, 10.0);
                        let different: BTreeSet<&String> = short.iter().collect();
                        assert_eq!(different.len(), names.len(), "{width} in: {short:?}");
                        for s in &short {
                            let wide = arial_bold(&s.replace('#', "0")) * 10.0 / 72.0;
                            assert!(wide <= width, "{s:?} is {wide:.2} in wide in {width} in");
                        }
                    }
                }
            }
        }
        // The cut shows where the names differ.
        let numbered = values(&|k| format!("Sample of the year 2024 with the number {k}"));
        let names: Vec<Name> = numbered.iter().map(|v| name("", &[("Sample", v)])).collect();
        assert_eq!(shortened(&names, 2.0, 10.0)[7], "Sample... with the number 7");
        // Two columns with the same name have the same label, uncut or cut.
        let same = [name(long, &[]), name(long, &[])];
        assert_eq!(shortened(&same, 1.2, 10.0), ["Total oxygen c...", "Total oxygen c..."]);
    }

    /// A name with its units stays whole when the whole fits, however short the name is: a one-letter name beside long
    /// units keeps its name (T794 review: the name was dropped although "T (units)" fitted the panel).
    #[test]
    fn a_short_name_keeps_its_name_when_the_whole_title_fits() {
        assert_eq!(fit_with_unit("T", "degrees Celsius at inlet 1", 2.0, 9.0), "T (degrees Celsius at inlet 1)");
        assert_eq!(fit_with_unit("B", "micrograms per cubic cm", 2.0, 9.0), "B (micrograms per cubic cm)");
        // Where the whole does not fit, the name is cut to a stub before the units are given up.
        let long = fit_with_unit("Northern plant line number one", "mg/L", 2.0, 9.0);
        assert!(long.starts_with("Northern") && long.ends_with("... (mg/L)"), "{long:?}");
        // Units too long for even a stub of the name: the units alone, in brackets.
        assert_eq!(
            fit_with_unit("B", "micrograms per cubic centimetre of air in the room", 2.0, 9.0).chars().next(),
            Some('(')
        );
    }

    /// `%(1)` and `\l(1)` of a name are marked as literal text once; other markup and open parentheses stay.
    #[test]
    fn plot_references_in_a_name_are_literal() {
        for (text, want) in [
            ("%(1) site=%(2)", r"\v(%(1)) site=\v(%(2))"),
            (r"\l(1) x", r"\v(\l(1)) x"),
            (r"\v(%(1))", r"\v(%(1))"),
            (r"Rate \g(a) (%(1", r"Rate \g(a) (%(1"),
            ("%([Book1]Sheet1,1,1)", r"\v(%([Book1]Sheet1,1,1))"),
            ("温度 %(1)", r"温度 \v(%(1))"),
            ("50% (w/w)", "50% (w/w)"),
        ] {
            assert_eq!(literal(text), want);
        }
    }
}
