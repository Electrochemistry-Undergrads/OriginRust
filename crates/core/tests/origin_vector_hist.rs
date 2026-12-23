//! Numbers measured in Origin (graphing spec 13.16 and 30): the X tick step of the Stacked Histograms panels
//! and the initial magnitude multiplier of a Vector XYAM plot.

use argos_core::autorange::stacked_histogram_step;
use argos_core::vector::auto_multiplier;
use serde_json::Value;

fn cases(text: &str) -> Vec<Value> {
    serde_json::from_str::<Value>(text).unwrap()["cases"].as_array().unwrap().clone()
}

#[test]
fn every_measured_stacked_histogram_step_is_reproduced() {
    let mut wrong = Vec::new();
    let all = cases(include_str!("data/origin_stacked_hist_step.json"));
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
    let all = cases(include_str!("data/origin_vector_multiplier.json"));
    for case in &all {
        let magnitudes: Vec<f64> = case[1].as_array().unwrap().iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect();
        let (origin, ours) = (case[2].as_f64().unwrap(), auto_multiplier(&magnitudes));
        // Origin stores a 32-bit float; two units of its last place are 2.4e-7 of the value.
        assert!((ours - origin).abs() <= 2.4e-7 * origin.abs(), "{}: {ours} vs Origin {origin}", case[0]);
    }
    assert!(all.len() > 150, "{} cases", all.len());
}
