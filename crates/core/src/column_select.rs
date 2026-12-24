//! The rules of Edit > Select... in a workbook (T756): which columns a condition on a label row, or a
//! pattern of columns to take and to skip, picks. `docs/spec/workbook-model.md` 13e-1.

use std::cmp::Ordering;

/// The comparison of By Column Label.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Compare {
    #[default]
    Equal,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    NotEqual,
}

impl Compare {
    pub const ALL: [Compare; 6] = [
        Compare::Equal,
        Compare::Less,
        Compare::LessOrEqual,
        Compare::Greater,
        Compare::GreaterOrEqual,
        Compare::NotEqual,
    ];

    pub fn symbol(self) -> &'static str {
        match self {
            Compare::Equal => "=",
            Compare::Less => "<",
            Compare::LessOrEqual => "<=",
            Compare::Greater => ">",
            Compare::GreaterOrEqual => ">=",
            Compare::NotEqual => "!=",
        }
    }

    /// Whether a column with this label is picked. Two numbers compare as numbers, anything else as
    /// text without regard to letter case. For `=` and `!=`, `*` in `wanted` stands for any text and
    /// `?` for one character. An empty label is never smaller or larger than anything.
    pub fn matches(self, label: &str, wanted: &str) -> bool {
        let (label, wanted) = (label.trim(), wanted.trim());
        let number = |s: &str| s.parse::<f64>().ok().filter(|x| !x.is_nan());
        let numbers = number(label).zip(number(wanted));
        let (text, pattern) = (label.to_lowercase(), wanted.to_lowercase());
        let equal = || match numbers {
            Some((a, b)) => a == b,
            None => wildcard_match(&text, &pattern),
        };
        let order = || {
            if label.is_empty() {
                return None;
            }
            match numbers {
                Some((a, b)) => a.partial_cmp(&b),
                None => Some(text.cmp(&pattern)),
            }
        };
        match self {
            Compare::Equal => equal(),
            Compare::NotEqual => !equal(),
            Compare::Less => order() == Some(Ordering::Less),
            Compare::LessOrEqual => matches!(order(), Some(Ordering::Less | Ordering::Equal)),
            Compare::Greater => order() == Some(Ordering::Greater),
            Compare::GreaterOrEqual => matches!(order(), Some(Ordering::Greater | Ordering::Equal)),
        }
    }
}

/// Whether the whole of `text` fits `pattern` (`*` any text, `?` one character).
fn wildcard_match(text: &str, pattern: &str) -> bool {
    let (t, p): (Vec<char>, Vec<char>) = (text.chars().collect(), pattern.chars().collect());
    let (mut i, mut j) = (0, 0);
    // The last `*` and the text position it currently reaches to.
    let mut star: Option<(usize, usize)> = None;
    while i < t.len() {
        if p.get(j) == Some(&'*') {
            star = Some((j, i));
            j += 1;
        } else if p.get(j).is_some_and(|c| *c == '?' || *c == t[i]) {
            i += 1;
            j += 1;
        } else if let Some((at, reached)) = star {
            star = Some((at, reached + 1));
            (i, j) = (reached + 1, at + 1);
        } else {
            return false;
        }
    }
    p[j..].iter().all(|c| *c == '*')
}

/// By Select N columns and Skip M columns: the positions (from 0) picked among `count` columns,
/// starting at column `start` (from 1).
pub fn take_and_skip(count: usize, take: usize, skip: usize, start: usize) -> Vec<usize> {
    let period = take.saturating_add(skip).max(1);
    let first = start.max(1) - 1;
    (first..count).filter(|i| (i - first) % period < take).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_match_with_wildcards_and_compare_as_numbers_or_text() {
        use Compare::*;
        for (op, label, wanted, hit) in [
            (Equal, "Absorption", "a*", true),
            (Equal, "Absorption", "abs", false),
            (Equal, "Sample 12", "sample ?2", true),
            (Equal, "Sample 2", "sample ?2", false),
            (Equal, "a.b.c", "*b*c", true),
            (Equal, "a.b.cd", "*b*c", false),
            (Equal, "", "", true),
            (Equal, "", "?", false),
            (Equal, "1.50", "1.5", true),
            (NotEqual, "Absorption", "a*", false),
            (NotEqual, "", "a*", true),
            (Less, "9", "10", true),
            (Less, "9 K", "10 K", false),
            (Less, "", "10", false),
            (LessOrEqual, "10", "10", true),
            (Greater, "Beta", "alpha", true),
            (GreaterOrEqual, "alpha", "Alpha", true),
            (Greater, "alpha", "Alpha", false),
        ] {
            assert_eq!(op.matches(label, wanted), hit, "'{label}' {} '{wanted}'", op.symbol());
        }
        // No exponential search.
        assert!(!Equal.matches(&"a".repeat(3000), &format!("{}b", "*a".repeat(200))));
    }

    #[test]
    fn columns_are_taken_and_skipped_from_the_start_column() {
        assert_eq!(take_and_skip(12, 1, 4, 5), [4, 9], "one of every five from the fifth");
        assert_eq!(take_and_skip(8, 2, 1, 2), [1, 2, 4, 5, 7]);
        assert_eq!(take_and_skip(3, 1, 0, 1), [0, 1, 2]);
        assert_eq!(take_and_skip(3, 1, 1, 9), [0usize; 0]);
        assert_eq!(take_and_skip(3, 0, 0, 1), [0usize; 0]);
    }
}
