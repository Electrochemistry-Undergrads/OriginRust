//! The page rule for implicit plot names in legends (T72).

use crate::layout::legend_name;
use argos_core::Project;
use argos_core::graph::{LegendTranslation, LegendTranslationMode, Plot};

pub(crate) fn name(project: &Project, plot: &Plot, option: &str, translation: &LegendTranslation) -> String {
    use LegendTranslationMode::*;

    if !option.trim().is_empty() {
        return legend_name(project, plot, option);
    }
    let option = match translation.mode {
        Comments => "",
        DataRange => "@R",
        LongNameAndUnits => "@U",
        UserParameter => "@LD",
        LongName => "@LA",
        ShortName => "@LS",
        Parameter => "@LP",
        Custom => return custom_name(project, plot, &translation.custom_format),
    };
    metadata(project, plot, option)
}

fn metadata(project: &Project, plot: &Plot, option: &str) -> String {
    if option.get(..3).is_some_and(|prefix| prefix.eq_ignore_ascii_case("@LD")) {
        let suffix = &option[3..];
        let index =
            if suffix.is_empty() { Some(0) } else { suffix.parse::<usize>().ok().and_then(|row| row.checked_sub(1)) };
        return project
            .locate(plot.y)
            .and_then(|(_, sheet, column)| {
                let names = sheet.parameter_names();
                let row = names.iter().filter(|name| name.as_str() != "Parameter 1").nth(index?)?;
                column.params.get(row).cloned()
            })
            .unwrap_or_default();
    }
    if option.eq_ignore_ascii_case("@LP") || option.eq_ignore_ascii_case("@LP1") {
        return project.column(plot.y).and_then(|c| c.params.get("Parameter 1")).cloned().unwrap_or_default();
    }
    legend_name(project, plot, option)
}

fn custom_name(project: &Project, plot: &Plot, format: &str) -> String {
    let mut text = String::with_capacity(format.len());
    let mut rest = format;
    while let Some(at) = rest.find('@') {
        text.push_str(&rest[..at]);
        let mut end = at + 1 + rest[at + 1..].bytes().take_while(u8::is_ascii_alphabetic).count();
        let option = &rest[at..end];
        if option.eq_ignore_ascii_case("@LD") || option.eq_ignore_ascii_case("@LP") {
            end += rest[end..].bytes().take_while(u8::is_ascii_digit).count();
        }
        if end == at + 1 {
            text.push('@');
        } else {
            text.push_str(&metadata(project, plot, &rest[at..end]));
        }
        rest = &rest[end..];
    }
    text.push_str(rest);
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FixedMetrics;
    use crate::layout::build_scene;
    use crate::scene::{Item, ObjectKind};
    use argos_core::graph::LegendScope;
    use argos_core::{ColumnData, Designation, template::Template};

    #[test]
    fn page_format_expands_the_recipients_legend_with_its_own_labels() {
        let mut project = Project::new();
        let book = project.add_workbook("Target");
        let values = ColumnData::numeric(vec![1.0, 2.0]);
        project.add_column(book, 0, Designation::X, values.clone()).unwrap();
        let y = project.add_column(book, 0, Designation::Y, values).unwrap();
        let column = project.column_mut(y).unwrap();
        let short = column.short_name.clone();
        column.long_name = "Receiver voltage".into();
        column.units = "V".into();
        column.comments = "Receiver comment\nSecond line".into();
        column.params.insert("Batch".into(), "4".into());
        column.params.insert("Parameter 1".into(), "system".into());
        column.params.insert("Replicate".into(), "two".into());
        let id = project.add_graph(Template::Line);
        project.add_plot(id, 0, y).unwrap();
        let graph = project.graph_mut(id).unwrap();
        graph.layers[0].legend.text = Some(r"\l(1) %(1) / %(1,@LS)".into());
        graph.page.style.legend_translation = LegendTranslation {
            mode: LegendTranslationMode::Custom,
            custom_format: "Curve @LL (@LU), batch @LD1, replicate @LD2, @LP".into(),
        };
        let result = format!("Curve Receiver voltage (V), batch 4, replicate two, system / {short}");
        for scope in [LegendScope::Layer, LegendScope::Graph] {
            project.graph_mut(id).unwrap().layers[0].legend.scope = scope;
            let scene = build_scene(&project, id, &FixedMetrics).unwrap();
            let layer = &scene.layers[0];
            let legend = layer.objects.iter().find(|object| object.kind == ObjectKind::Legend).unwrap();
            let rendered = &layer.overlay[legend.items.clone()];
            assert!(rendered.iter().any(|item| matches!(item, Item::Text(text) if text.text == result)));
        }
        assert_eq!(project.graph(id).unwrap().layers[0].legend.text.as_deref(), Some(r"\l(1) %(1) / %(1,@LS)"));
    }
}
