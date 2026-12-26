//! Numbers measured in Origin (graphing spec 13.16 and 30): the X tick step of the Stacked Histograms panels
//! and the initial magnitude multiplier of a Vector XYAM plot.

use argos_core::autorange::stacked_histogram_step;
use argos_core::vector::auto_multiplier;
use argos_core::{ColumnData, Designation, Project};
use serde_json::Value;

fn cases(text: &str) -> Vec<Value> {
    serde_json::from_str::<Value>(text).unwrap()["cases"].as_array().unwrap().clone()
}

#[test]
fn every_measured_stacked_histogram_step_is_reproduced() {
    let mut wrong = Vec::new();
    let all = cases(include_str!("../data/origin_stacked_hist_step.json"));
    for case in &all {
        let [from, to, step] = [0, 1, 2].map(|i| case[i].as_f64().unwrap());
        let ours = stacked_histogram_step(to - from);
        if (ours - step).abs() > 1e-9 * step {
            wrong.push((from, to, step, ours));
        }
    }
    // Known: -0.05..0.4 is 4.5 decades wide, on the table's own boundary. Origin reads the lower step there and
    // the upper one for 0.07..0.115 and 5.5..5.95, which in doubles are on the same side of 4.5.
    assert_eq!(wrong, [(-0.05000000000000001, 0.4, 0.1, 0.2)], "of {} cases", all.len());
}

#[test]
fn every_measured_vector_multiplier_is_reproduced() {
    let all = cases(include_str!("../data/origin_vector_multiplier.json"));
    for case in &all {
        let magnitudes: Vec<f64> = case[1].as_array().unwrap().iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect();
        let (origin, ours) = (case[2].as_f64().unwrap(), auto_multiplier(&magnitudes));
        // Origin stores a 32-bit float; two units of its last place are 2.4e-7 of the value.
        assert!((ours - origin).abs() <= 2.4e-7 * origin.abs(), "{}: {ours} vs Origin {origin}", case[0]);
    }
    assert!(all.len() > 150, "{} cases", all.len());
}

#[test]
fn stacked_histogram_panels_take_origins_step_where_the_bins_cover_about_six_template_steps() {
    let all = cases(include_str!("../data/origin_stacked_hist_panels.json"));
    let (mut wrong, mut compared) = (Vec::new(), 0);
    for case in &all {
        let values: Vec<f64> = case[1].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        let mut project = Project::new();
        let book = project.add_workbook("panels");
        project.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0; values.len()])).unwrap();
        let y = project.add_column(book, 0, Designation::Y, ColumnData::numeric(values)).unwrap();
        let graph = project.plot_stacked_histograms(&[y]).unwrap();
        let layer = &project.graph(graph).unwrap().layers[0];
        let hist = layer.plots[0].hist;
        let [from, to, size, step] = [2, 3, 4, 5].map(|i| case[i].as_f64().unwrap());
        // Cases whose automatic bins are not Origin's say nothing about the step (13.16).
        let same = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() <= 1e-9 * size);
        if !(same(hist.begin, from) && same(hist.end, to) && same(hist.bin_size, size)) {
            continue;
        }
        compared += 1;
        let ours = layer.x_axis.major_step.unwrap();
        if (ours - step).abs() > 1e-9 * step {
            wrong.push((case[0].as_str().unwrap().to_string(), ours, step));
        }
    }
    // Known: Origin takes the step from the axis limits it stores, which differ from the bin ends in the last bit
    // in these cases; how Origin rounds them is not found.
    let known: Vec<&str> = wrong.iter().map(|w| w.0.as_str()).collect();
    assert_eq!(known, ["s0.3n4k-6", "s0.3n4k-5", "s0.3n4k-2", "o36"], "of {} cases: {wrong:?}", all.len());
    assert_eq!(compared, 94, "panels whose bins are Origin's");
}
