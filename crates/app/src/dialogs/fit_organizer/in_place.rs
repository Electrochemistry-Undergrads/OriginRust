//! Edit Function for a definition Sheaf did not write (T742): the description, the initial values and the formula
//! are changed in the file's own text, and everything else in it stays.

use super::super::fit_builder::{FitBuilder, InPlace};
use sheaf_fit::fdf::{FdfEdit, FdfFunction, edit_fdf, parse_fdf};

/// The draft of an imported definition, or `None` when it cannot be used for a fit (code that cannot be read, more
/// variables than a fit takes).
pub(super) fn draft(definition: &FdfFunction) -> Option<FitBuilder> {
    let now = FdfEdit::of(definition)?;
    definition.to_fit_function().ok()?;
    let params = definition.params.iter().map(|p| match p.initial {
        Some(value) => format!("{}={value}", p.name),
        None => p.name.clone(),
    });
    Some(FitBuilder {
        name: definition.name.clone(),
        params: params.collect::<Vec<_>>().join(", "),
        description: now.description,
        formula: now.formula,
        problem: None,
        in_place: Some(InPlace {
            dependent: definition.dependent.first().map_or("y", String::as_str).to_string(),
            independent: definition.independent.join(", "),
        }),
    })
}

/// The file's text with the draft's changes.
pub(super) fn build(source: &str, draft: &FitBuilder) -> Result<String, String> {
    let definition = parse_fdf(source).map_err(|e| e.to_string())?;
    let names: Vec<&str> = definition.params.iter().map(|p| p.name.as_str()).collect();
    let edit = FdfEdit {
        description: draft.description.clone(),
        initial: initial_values(&draft.params, &names)?,
        formula: draft.formula.clone(),
    };
    edit_fdf(source, &edit).map_err(|e| e.to_string())
}

/// Reads `a=1, b` for the parameters `names`, which keep their names and order: the file's other parts use them.
fn initial_values(text: &str, names: &[&str]) -> Result<Vec<Option<f64>>, String> {
    let keep = || format!("Keep the parameters {} in this order.", names.join(", "));
    let parts: Vec<&str> = text.split(',').map(str::trim).filter(|p| !p.is_empty()).collect();
    if parts.len() != names.len() {
        return Err(keep());
    }
    parts
        .iter()
        .zip(names)
        .map(|(part, name)| {
            let (given, value) = part.split_once('=').map_or((*part, None), |(n, v)| (n.trim(), Some(v.trim())));
            if given != *name {
                return Err(keep());
            }
            value.map(|v| v.parse::<f64>().map_err(|_| format!("\"{v}\" is not a number"))).transpose()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameters_keep_their_names_and_order_and_may_stay_without_a_value() {
        assert_eq!(initial_values("a=1, b , c=-2e-3", &["a", "b", "c"]).unwrap(), [Some(1.0), None, Some(-0.002)]);
        for bad in ["a=1, b=2", "b=1, a=2, c", "a, b, c, d", "a, b, c=one", ""] {
            assert!(initial_values(bad, &["a", "b", "c"]).is_err(), "{bad}");
        }
    }
}
