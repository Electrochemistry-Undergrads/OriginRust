//! The heat map of the coefficient matrix of Continuous Wavelet (T803): a tick label from the pseudo-frequency or
//! scale column stands beside the row of its scale.

use argos_core::analysis::{CwtSpec, CwtWavelet, Request, RowRange, Tool};
use argos_core::cwt_outputs::CwtOutputs;
use argos_core::{ColumnData, Designation, Project};

/// The Y tick labels of the heat map, each with the row of blocks it stands beside (1 is the lowest).
fn y_labels(scales: &[f64], pseudo_frequency: bool) -> Vec<(usize, String)> {
    let mut p = Project::new();
    let book = p.add_workbook("cwt");
    let n = 64;
    let mut column = |d, v: Vec<f64>| p.add_column(book, 0, d, ColumnData::numeric(v)).unwrap();
    column(Designation::X, (0..n).map(f64::from).collect());
    let y = column(Designation::Y, (0..n).map(|i| (f64::from(i) * 0.4).sin()).collect());
    let s = column(Designation::Y, scales.to_vec());
    let outputs = CwtOutputs { pseudo_frequency, coefficient_matrix: true };
    let tool = Tool::ContinuousWavelet(CwtSpec { scales: s, wavelet: CwtWavelet::Morlet, param: 5.0, outputs });
    let report = p.analyze(&Request { columns: vec![y], rows: RowRange::All, tool }).unwrap();
    let svg = argos_plot::render_svg(&p, report.new_graph.unwrap()).unwrap();

    let d = roxmltree::Document::parse(&svg).unwrap();
    let number = |n: &roxmltree::Node, name: &str| n.attribute(name).unwrap().parse::<f64>().unwrap();
    let plots = d.descendants().find(|n| n.attribute("class") == Some("plots")).unwrap();
    let mut tops: Vec<f64> = plots.children().filter(|n| n.has_tag_name("rect")).map(|n| number(&n, "y")).collect();
    tops.sort_by(|a, b| b.total_cmp(a));
    tops.dedup();
    assert_eq!(tops.len(), scales.len(), "one row of blocks for each scale");
    // The texts that end at the axis are the Y labels; the row of a label is the lowest that begins above it.
    let mut labels: Vec<(usize, String)> = d
        .descendants()
        .filter(|n| n.has_tag_name("text") && n.attribute("text-anchor") == Some("end"))
        .map(|n| (1 + tops.iter().position(|top| *top < number(&n, "y")).unwrap(), n.text().unwrap().to_string()))
        .collect();
    labels.sort();
    labels
}

fn rows(labels: &[&str]) -> Vec<(usize, String)> {
    (1..).zip(labels.iter().map(|l| l.to_string())).collect()
}

#[test]
fn a_label_stands_beside_the_row_of_its_scale() {
    // Morlet 5 and an X step of 1: Fa = 0.8125 / s, with 5 significant digits.
    assert_eq!(
        y_labels(&[1.0, 2.0, 4.0, 8.0, 16.0], true),
        rows(&["0.8125", "0.40625", "0.20313", "0.10156", "0.050781"])
    );
    assert_eq!(y_labels(&[2.0, 4.0, 6.0], true), rows(&["0.40625", "0.20313", "0.13542"]));
    assert_eq!(y_labels(&[1.0, 2.0, 4.0, 8.0, 16.0], false), rows(&["1", "2", "4", "8", "16"]));
    assert_eq!(y_labels(&[3.0, 3.0], false), rows(&["3", "3"]));
}
