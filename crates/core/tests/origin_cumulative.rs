//! Cumulative stacking as measured in Origin (graphing spec 13.15): positive and negative piles by row,
//! whatever the X values, and an automatic range that leaves out the points at Y = 0.

use argos_core::graph::Stack;
use argos_core::template::Template;
use argos_core::{ColumnData, Designation, Project};
use serde_json::Value;

fn numbers(cells: &Value) -> Vec<f64> {
    cells.as_array().unwrap().iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect()
}

#[test]
fn every_measured_cumulative_range_is_reproduced() {
    let data: Value = serde_json::from_str(include_str!("data/origin_cumulative.json")).unwrap();
    let cases = data["cases"].as_array().unwrap();
    for case in cases {
        let mut project = Project::new();
        let book = project.add_workbook("cumulative");
        let mut ys = Vec::new();
        for plot in case[1].as_array().unwrap() {
            project.add_column(book, 0, Designation::X, ColumnData::numeric(numbers(&plot[0]))).unwrap();
            ys.push(project.add_column(book, 0, Designation::Y, ColumnData::numeric(numbers(&plot[1]))).unwrap());
        }
        let graph = project.plot_columns(Template::Line, &ys).unwrap();
        project.graph_mut(graph).unwrap().layers[0].stack = Stack::Cumulative;
        let layer = &project.graph(graph).unwrap().layers[0];
        let add = argos_core::stack::cumulative_add(&project, layer);
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for (plot, add) in layer.plots.iter().zip(add) {
            let x = project.numeric(plot.x.unwrap()).unwrap();
            for (row, (y, add)) in project.numeric(plot.y).unwrap().iter().zip(add.unwrap()).enumerate() {
                let drawn = y + add;
                if drawn.is_finite() && drawn != 0.0 && x.get(row).is_some_and(|x| x.is_finite()) {
                    (lo, hi) = (lo.min(drawn), hi.max(drawn));
                }
            }
        }
        assert_eq!((lo, hi), (case[2].as_f64().unwrap(), case[3].as_f64().unwrap()), "{}", case[0]);
    }
    assert!(cases.len() > 160, "{} cases", cases.len());
}
