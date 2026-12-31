use argos_core::Color;
use argos_core::Project;
use argos_core::graph::{FieldPlot, LineStyle};
use argos_core::template::FieldTemplate;

fn contour() -> FieldPlot {
    let mut p = Project::new();
    let m = p.add_matrix_book("border");
    let g = p.plot_matrix(FieldTemplate::ContourFill, m, 0).unwrap();
    p.graph(g).unwrap().layers[0].field.clone().unwrap()
}

#[test]
fn the_border_is_off_by_default_and_round_trips_when_set() {
    let mut field = contour();
    // A plot without a border is written as before: no key at all.
    let json = serde_json::to_string(&field).unwrap();
    assert!(!json.contains("border"));
    assert!(serde_json::from_str::<FieldPlot>(&json).unwrap().border.is_none());

    field.border = Some(LineStyle::solid(Color::BLACK, 1.5));
    let json = serde_json::to_string(&field).unwrap();
    assert!(json.contains("\"border\""));
    let back: FieldPlot = serde_json::from_str(&json).unwrap();
    assert_eq!(back.border, field.border);
    assert_eq!(back, field);
}
