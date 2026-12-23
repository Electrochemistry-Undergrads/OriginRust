//! Formulas of project files written before T785 keep the results they had: `mod` was a remainder of real numbers and
//! `rmod` had the sign of the divisor, where Origin's `mod` takes whole numbers and its `rmod` has the sign of the
//! dividend. Origin's `rmod` and `rmod2` are what those two were, so the names are changed on opening.

use crate::condformat::{Rule, highlight::Cond};
use crate::{Project, Window, Worksheet};

/// `formula` with `mod(` written `rmod(` and `rmod(` written `rmod2(`; text in quotes stays. `None` when it calls
/// neither.
fn with_new_names(formula: &str) -> Option<String> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::with_capacity(formula.len() + 1);
    let (mut rest, mut quoted, mut changed) = (formula, false, false);
    while let Some(c) = rest.chars().next() {
        let end = if word(c) { rest.find(|c| !word(c)).unwrap_or(rest.len()) } else { c.len_utf8() };
        let (piece, after) = rest.split_at(end);
        quoted ^= c == '"';
        let new = match piece.to_ascii_lowercase().as_str() {
            "mod" => "rmod",
            "rmod" => "rmod2",
            _ => piece,
        };
        let call = !quoted && new != piece && after.trim_start().starts_with('(');
        out.push_str(if call { new } else { piece });
        changed |= call;
        rest = after;
    }
    changed.then_some(out)
}

impl Project {
    /// Renames `mod` and `rmod` in every formula a project file keeps, for a file from before T785: columns and cells,
    /// row filters, conditional formats, tick labels and formula axes. The values are not worked out again: they are
    /// the same.
    pub fn keep_old_remainders(&mut self) {
        let update = |s: &mut String| {
            if let Some(new) = with_new_names(s) {
                *s = new;
            }
        };
        for window in &mut self.windows {
            match window {
                Window::Workbook(book) => book.sheets.iter_mut().for_each(|sheet| in_sheet(sheet, update)),
                Window::Graph(graph) => {
                    for axis in graph.layers.iter_mut().flat_map(|l| [&mut l.x_axis, &mut l.y_axis]) {
                        update(&mut axis.tick_label_formula);
                        axis.opposite_style.tick_label_formula.iter_mut().for_each(update);
                        if let Some(scale) = &mut axis.custom_scale {
                            update(&mut scale.direct);
                            update(&mut scale.inverse);
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

fn in_sheet(sheet: &mut Worksheet, update: impl Fn(&mut String) + Copy) {
    for column in &mut sheet.columns {
        column.formula.iter_mut().chain(&mut column.before_formula).for_each(update);
    }
    sheet.cell_formulas.iter_mut().for_each(|f| update(&mut f.formula));
    if let Some(filter) = &mut sheet.filter {
        update(&mut filter.condition);
    }
    for format in &mut sheet.cond_formats {
        if let Rule::Highlight { first, second, .. } = &mut format.rule {
            for cond in [Some(first), second.as_mut().map(|s| &mut s.1)].into_iter().flatten() {
                if let Cond::Custom(source) = cond {
                    update(source);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::with_new_names;

    #[test]
    fn only_calls_of_the_two_functions_change() {
        let new = |s| with_new_names(s);
        assert_eq!(new("mod(col(A), 0.5) + rmod (i, 3)").as_deref(), Some("rmod(col(A), 0.5) + rmod2 (i, 3)"));
        assert_eq!(new("MOD(A1,2)").as_deref(), Some("rmod(A1,2)"));
        for same in ["mod + 1", "\"mod(\" + text(1)", "col(\"rmod(µ)\")", "rmod2(1,2) + mymod(3) + mod2(4,5)", "7 % 2"]
        {
            assert_eq!(new(same), None, "{same}");
        }
    }

    #[test]
    fn every_formula_of_a_project_is_reached() {
        use crate::condformat::{
            CondFormat, CondRange, Rule,
            highlight::{Cond, Join},
        };
        let mut p = crate::Project::new();
        let data = crate::ColumnData::numeric(vec![1.0, 2.0]);
        let b = p.add_workbook("");
        p.add_column(b, 0, crate::Designation::Y, data).unwrap();
        let old = || "mod(x, 2)".to_string();
        let g = p.add_graph(crate::template::Template::Line);
        let axis = &mut p.graph_mut(g).unwrap().layers[0].y_axis;
        axis.tick_label_formula = old();
        axis.opposite_style.tick_label_formula = Some(old());
        axis.custom_scale = Some(crate::scales::CustomScale { direct: old(), inverse: old() });
        let sheet = &mut p.workbook_mut(b).unwrap().sheets[0];
        sheet.columns[0].formula = Some(old());
        sheet.columns[0].before_formula = Some(old());
        sheet.filter = Some(crate::rowfilter::RowFilter { condition: old(), enabled: true, keep: vec![] });
        let mut rule = Rule::highlight();
        if let Rule::Highlight { first, second, .. } = &mut rule {
            *first = Cond::Custom(old());
            *second = Some((Join::Or, Cond::Custom(old())));
        }
        let range = CondRange::whole_columns(vec![sheet.columns[0].id]);
        sheet.cond_formats.push(CondFormat::new(sheet, range, rule));
        let count = |p: &crate::Project, s: &str| serde_json::to_string(p).unwrap().matches(s).count();
        let b = &mut p.workbook_mut(b).unwrap().sheets[0];
        b.cell_formulas.push(crate::cell_formula::CellFormula { column: b.columns[0].id, row: 0, formula: old() });
        assert_eq!(count(&p, "\"mod(x, 2)"), 10);
        p.keep_old_remainders();
        assert_eq!((count(&p, "\"mod(x, 2)"), count(&p, "\"rmod(x, 2)")), (0, 10));
    }
}
