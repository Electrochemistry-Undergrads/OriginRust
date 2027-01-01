//! The means comparison plot (T840) as it is drawn: which pair labels are written under the X axis.

use argos_core::analysis::{AnovaExtras, AnovaSpec, MeansComparison, Request, RowRange, Tool};
use argos_core::{ColumnData, Designation, Project};
use argos_plot::scene::{Item, ObjectKind};

/// The texts drawn with the X axis of the Tukey comparison plot of `levels` groups; blank ones are left out.
fn x_labels(levels: usize) -> Vec<String> {
    let mut p = Project::new();
    let book = p.add_workbook("groups");
    let mut columns = Vec::new();
    for g in 0..levels {
        let low = g as f64;
        let id = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![low, low + 1.0, low + 0.5])).unwrap();
        p.column_mut(id).unwrap().long_name = format!("g{g}");
        columns.push(id);
    }
    let spec = AnovaSpec {
        comparison: Some(MeansComparison::Tukey),
        extras: AnovaExtras { means_comparison_plot: true, ..Default::default() },
        ..Default::default()
    };
    let r = p.analyze(&Request { columns, rows: RowRange::All, tool: Tool::Anova(spec) }).unwrap();
    let scene = argos_plot::graph_scene(&p, r.new_graph.expect("the comparison plot")).unwrap();
    let layer = &scene.layers[0];
    // The axis is two objects: its ticks, and its labels.
    let axis = layer.objects.iter().filter(|o| o.kind == ObjectKind::XAxis);
    let texts = axis.flat_map(|o| &layer.overlay[o.items.clone()]).filter_map(|i| match i {
        Item::Text(t) => Some(t.text.trim().to_string()),
        _ => None,
    });
    texts.filter(|t| !t.is_empty()).collect()
}

/// With 91 pairs every fourth label is written, with 28 every second one. The ticks between them have no text, not the
/// number of their position.
#[test]
fn the_labels_left_out_are_drawn_blank_and_not_as_numbers() {
    for (levels, shown) in [(14, 23), (8, 14), (3, 3)] {
        let labels = x_labels(levels);
        assert_eq!(labels.len(), shown, "{levels} levels: {labels:?}");
        assert!(labels.iter().all(|l| l.contains(" - ")), "{levels} levels: {labels:?}");
        assert_eq!(labels[0], "g1 - g0");
    }
}
