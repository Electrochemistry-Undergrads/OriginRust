//! Changes the description, the initial values and the formula of an `.FDF` file in its own text, so that everything
//! else in the file (comments, bounds, constraints, derived parameters, starting-value code, line ends) stays as it
//! was. Used by the Fitting Function Organizer for definitions Sheaf did not write (T742).

use super::{FdfFunction, clean_value, parse_fdf, to_fdf_formula};
use crate::report::FitError;
use sheaf_expr::Expr;

/// What a definition should say after [`edit_fdf`]. A field equal to what the file already says leaves its text alone.
#[derive(Debug, Clone, PartialEq)]
pub struct FdfEdit {
    pub description: String,
    /// One per parameter, in the file's order; `None` where the file gives no initial value.
    pub initial: Vec<Option<f64>>,
    /// The right-hand side in the expression language, as [`FdfFunction::formula`] shows it.
    pub formula: String,
}

impl FdfEdit {
    /// What the file says now; `None` when its formula could not be translated.
    pub fn of(f: &FdfFunction) -> Option<FdfEdit> {
        Some(FdfEdit {
            description: f.description.clone().unwrap_or_default(),
            initial: f.params.iter().map(|p| p.initial).collect(),
            formula: f.formula.clone()?,
        })
    }
}

/// The text of `source` with the changed fields of `edit` written into it. The result is read back: an edit that
/// would change anything else, or give a function that cannot be fitted, is refused.
pub fn edit_fdf(source: &str, edit: &FdfEdit) -> Result<String, FitError> {
    let bad = |why: &str| FitError::BadFunction(why.to_string());
    let before = parse_fdf(source)?;
    let now = FdfEdit::of(&before).ok_or_else(|| bad("the formula of this file cannot be edited"))?;
    if edit.initial.len() != now.initial.len() {
        return Err(bad("the parameters of the file cannot be added or removed"));
    }
    let mut text = Lines::new(source);
    let description = edit.description.trim();
    if description != now.description {
        text.set(GENERAL, "Brief Description", description, "Function Name");
    }
    let changed: Vec<(usize, f64)> = edit
        .initial
        .iter()
        .zip(&now.initial)
        .enumerate()
        .filter(|(_, (new, old))| new != old)
        .map(|(i, (new, _))| match new {
            Some(v) if v.is_finite() => Ok((i, *v)),
            Some(_) => Err(bad(&format!("{}: the initial value is not a number", before.params[i].name))),
            None => Err(bad(&format!("{}: give an initial value", before.params[i].name))),
        })
        .collect::<Result<_, _>>()?;
    if !changed.is_empty() {
        let old = text.value(PARAMETERS, "Initial Values").unwrap_or_default();
        text.set(PARAMETERS, "Initial Values", &with_initials(&old, &changed, now.initial.len()), "Names");
    }
    let formula = edit.formula.trim();
    let new_formula = formula != now.formula;
    if new_formula {
        Expr::parse(formula).map_err(|e| bad(e.message()))?;
        let dependent = before.dependent.first().map_or("y", String::as_str);
        text.set_body("formula", &format!("{dependent} = {};", to_fdf_formula(formula)));
        // The link to a compiled routine would go on computing the old formula in Origin.
        if text.value(GENERAL, "Function Source").is_some_and(|v| !v.is_empty() && !v.eq_ignore_ascii_case("N/A")) {
            text.set(GENERAL, "Function Source", "N/A", "Function Name");
        }
        if text.value(GENERAL, "Function Type").is_some_and(|v| !v.eq_ignore_ascii_case("User-Defined")) {
            text.set(GENERAL, "Function Type", "User-Defined", "Function Name");
        }
    }
    let text = text.0.concat();

    let after = parse_fdf(&text)?;
    let mut expected = before;
    expected.description = (!description.is_empty()).then(|| description.to_string());
    for (param, value) in expected.params.iter_mut().zip(&edit.initial) {
        param.initial = *value;
    }
    if new_formula {
        after.to_fit_function()?;
        expected.formula.clone_from(&after.formula);
    }
    if after != expected {
        return Err(bad("this change cannot be written into the file without changing other parts of it"));
    }
    Ok(text)
}

const GENERAL: &str = "general information";
const PARAMETERS: &str = "fitting parameters";

/// The file's lines with their line ends.
struct Lines(Vec<String>);

impl Lines {
    fn new(source: &str) -> Self {
        Lines(source.split_inclusive('\n').map(str::to_string).collect())
    }

    fn line_end(&self) -> &'static str {
        if self.0.iter().any(|l| l.ends_with("\r\n")) { "\r\n" } else { "\n" }
    }

    /// The lines of the first section of that name, without its header (as the reader finds them).
    fn section(&self, name: &str) -> Option<std::ops::Range<usize>> {
        let header = |l: &String| {
            let t = l.trim();
            (t.starts_with('[') && t.ends_with(']') && t.len() > 2)
                .then(|| t[1..t.len() - 1].trim().to_ascii_lowercase())
        };
        let start = self.0.iter().position(|l| header(l).as_deref() == Some(name))? + 1;
        let len = self.0[start..].iter().position(|l| header(l).is_some()).unwrap_or(self.0.len() - start);
        Some(start..start + len)
    }

    fn find(&self, section: &str, key: &str) -> Option<usize> {
        self.section(section)?
            .find(|i| self.0[*i].split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key)))
    }

    fn value(&self, section: &str, key: &str) -> Option<String> {
        let (_, value) = self.0[self.find(section, key)?].split_once('=')?;
        Some(clean_value(value).to_string())
    }

    /// Sets a key's value, keeping the spaces and the comment around it; a missing key goes after the key `after`.
    fn set(&mut self, section: &str, key: &str, value: &str, after: &str) {
        if let Some(i) = self.find(section, key) {
            let line = &self.0[i];
            let start = line.find('=').expect("a found key has a value") + 1;
            let (from, to) = value_span(&line[start..]);
            self.0[i] = format!("{}{value}{}", &line[..start + from], &line[start + to..]);
        } else if let Some(range) = self.section(section) {
            let at = self.find(section, after).map_or(range.start, |i| i + 1);
            let end = self.line_end();
            if !self.0[at - 1].ends_with('\n') {
                self.0[at - 1].push_str(end);
            }
            self.0.insert(at, format!("{key}={value}{end}"));
        }
    }

    /// Replaces what a section holds by one line, keeping the empty lines at its end.
    fn set_body(&mut self, section: &str, body: &str) {
        let Some(range) = self.section(section) else { return };
        let empty = self.0[range.clone()].iter().rev().take_while(|l| l.trim().is_empty()).count();
        let end = self.line_end();
        self.0.splice(range.start..range.end - empty, [format!("{body}{end}")]);
    }
}

/// Where the value stands in the text after `=`, without the spaces around it and an inline comment.
fn value_span(text: &str) -> (usize, usize) {
    let mut end = text.len();
    let mut space = false;
    for (i, c) in text.char_indices() {
        if c == ';' && space {
            end = i;
            break;
        }
        space = c.is_whitespace();
    }
    let value = &text[..end];
    if value.trim().is_empty() {
        return (0, 0);
    }
    (value.len() - value.trim_start().len(), value.trim_end().len())
}

/// An `Initial Values` list with the numbers at the given places replaced; flags such as `(F)` stay.
fn with_initials(old: &str, changed: &[(usize, f64)], count: usize) -> String {
    // The list's own text, split at the commas outside parentheses.
    let mut items: Vec<String> = Vec::new();
    if !old.is_empty() {
        let mut depth = 0;
        items.push(String::new());
        for c in old.chars() {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            if c == ',' && depth == 0 {
                items.push(String::new());
            } else {
                items.last_mut().expect("an item").push(c);
            }
        }
    }
    let last = changed.iter().map(|(i, _)| i + 1).max().unwrap_or(0);
    // A file without the list gets a whole one.
    let wanted = if items.is_empty() { count } else { last };
    while items.len() < wanted {
        items.push("--(V)".into());
    }
    for (i, value) in changed {
        let item = &items[*i];
        let spaces = &item[..item.len() - item.trim_start().len()];
        let flags = item.find('(').map_or("", |at| &item[at..]);
        items[*i] = format!("{spaces}{value}{flags}");
    }
    items.join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "[General Information]\r\nFunction Name=MyDecay\r\n\
Brief Description = Old text \t; shown in the list\r\nFunction Source=fgroup.MyDecay\r\nFunction Type=Built-in ; source type\r\n\r\n\
[Fitting Parameters]\r\nNames=y0,A1,t1\r\nMeanings=offset,amp,time\r\n\
Lower Bounds=--(X,Off),--(X,Off),0.0(X,ON)\r\nUpper Bounds=--,--,--\r\nInitial Values= 0(F), --(V) ,1(V)\t; start here\r\n\r\n\
[Formula]\r\n// a decay\r\ndouble t = x/t1;\r\ny = y0 + A1*exp(-t);\r\n\r\n\
[Constraints]\r\nt1 > 0;\r\n[Parameters Initialization]\r\nsort( x_y_curve );\r\n\
[Independent Variables]\r\nx=\r\n[Dependent Variables]\r\ny=\r\n\
[Derived Parameters]\r\ntau = t1*log(2); // half life\r\n[Notes]\r\nlast line without an end";

    fn edit() -> FdfEdit {
        FdfEdit::of(&parse_fdf(FILE).unwrap()).unwrap()
    }

    /// The lines that differ, as (old, new).
    fn differences(new: &str) -> Vec<(&str, &str)> {
        assert_eq!(FILE.lines().count(), new.lines().count());
        FILE.split('\n').zip(new.split('\n')).filter(|(a, b)| a != b).collect()
    }

    #[test]
    fn an_edit_without_a_change_keeps_every_byte() {
        assert_eq!(edit_fdf(FILE, &edit()).unwrap(), FILE);
    }

    #[test]
    fn a_description_and_initial_values_change_only_their_own_text() {
        let mut e = edit();
        assert_eq!(e.initial, [Some(0.0), None, Some(1.0)]);
        e.description = "New text".into();
        e.initial = vec![Some(0.5), Some(-2.0), Some(1.0)];
        let text = edit_fdf(FILE, &e).unwrap();
        assert_eq!(
            differences(&text),
            [
                (
                    "Brief Description = Old text \t; shown in the list\r",
                    "Brief Description = New text \t; shown in the list\r"
                ),
                (
                    "Initial Values= 0(F), --(V) ,1(V)\t; start here\r",
                    "Initial Values= 0.5(F), -2(V) ,1(V)\t; start here\r"
                ),
            ]
        );
        let f = parse_fdf(&text).unwrap();
        assert!(f.params[0].fixed && !f.params[1].fixed);
        assert_eq!(f.params[2].lower, parse_fdf(FILE).unwrap().params[2].lower);
        // A description can be taken away; its key and comment stay.
        e.description.clear();
        let text = edit_fdf(FILE, &e).unwrap();
        assert!(text.contains("Brief Description =  \t; shown in the list\r\n"), "{text}");
        assert_eq!(parse_fdf(&text).unwrap().description, None);
    }

    #[test]
    fn a_new_formula_replaces_the_code_and_drops_the_link_to_the_compiled_routine() {
        let mut e = edit();
        e.formula = "y0 + A1*ln(x/t1) + log(x)".into();
        let text = edit_fdf(FILE, &e).unwrap();
        assert!(text.contains("[Formula]\r\ny = y0 + A1*log(x/t1) + log10(x);\r\n\r\n[Constraints]\r\nt1 > 0;\r\n"));
        assert!(text.contains("Function Source=N/A\r\nFunction Type=User-Defined ; source type\r\n"));
        assert!(text.contains("sort( x_y_curve );\r\n") && text.ends_with("last line without an end"));
        let f = parse_fdf(&text).unwrap();
        assert_eq!(f.formula.as_deref(), Some("y0 + A1*ln(x/t1) + log10(x)"));
        assert_eq!(f.derived, parse_fdf(FILE).unwrap().derived);
        assert_eq!(f.params, parse_fdf(FILE).unwrap().params);
    }

    #[test]
    fn missing_keys_are_added_after_the_name() {
        let small = "[General Information]\nFunction Name=T\n[Fitting Parameters]\nNames=a,b,c\n[Formula]\ny = a*x + b + c\n\
[Independent Variables]\nx=\n[Dependent Variables]\ny=\n";
        let mut e = FdfEdit::of(&parse_fdf(small).unwrap()).unwrap();
        e.description = "A line".into();
        e.initial[1] = Some(3.0);
        let text = edit_fdf(small, &e).unwrap();
        assert!(
            text.starts_with("[General Information]\nFunction Name=T\nBrief Description=A line\n[Fitting"),
            "{text}"
        );
        assert!(text.contains("Names=a,b,c\nInitial Values=--(V),3(V),--(V)\n[Formula]\ny = a*x + b + c\n"), "{text}");
        // A list shorter than the names grows as far as it must.
        let short = small.replace("Names=a,b,c\n", "Names=a,b,c\nInitial Values=1\n");
        let mut e = FdfEdit::of(&parse_fdf(&short).unwrap()).unwrap();
        e.initial[2] = Some(1e-7);
        assert!(edit_fdf(&short, &e).unwrap().contains("Initial Values=1,--(V),0.0000001(V)\n"));
    }

    #[test]
    fn a_change_that_cannot_be_written_is_refused() {
        let refused = |change: &dyn Fn(&mut FdfEdit)| {
            let mut e = edit();
            change(&mut e);
            edit_fdf(FILE, &e).unwrap_err().to_string()
        };
        assert!(refused(&|e| e.initial[2] = None).contains("t1: give an initial value"));
        assert!(refused(&|e| e.initial[0] = Some(f64::NAN)).contains("y0"));
        assert!(refused(&|e| e.initial.truncate(2)).contains("added or removed"));
        assert!(refused(&|e| e.formula = "y0 + ".into()).len() > 5);
        assert!(refused(&|e| e.formula = "y0 + q*x".into()).contains("'q'"));
        assert!(refused(&|e| e.formula = "y0; y = 2".into()).len() > 5);
        // The reader would take the end for a comment.
        assert!(refused(&|e| e.description = "a ; b".into()).contains("without changing other parts"));
        assert!(refused(&|e| e.description = "a\n[Formula]".into()).contains("without changing other parts"));
        // Code that cannot be translated.
        let loops = FILE.replace("double t = x/t1;", "for(;;) t = 1;");
        assert!(FdfEdit::of(&parse_fdf(&loops).unwrap()).is_none());
        assert!(edit_fdf(&loops, &edit()).is_err());
    }
}
