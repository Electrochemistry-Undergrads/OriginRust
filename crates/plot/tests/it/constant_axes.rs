//! Axes over constant data (T689, review fixes T692).

use argos_core::Project;
use argos_core::graph::{Axis, ScaleKind};
use argos_core::scales::CustomScale;
use argos_core::template::Template;
use argos_plot::ticks::resolve_axis;

fn axis(scale: ScaleKind) -> Axis {
    let mut project = Project::new();
    let graph = project.add_graph(Template::Line);
    let mut axis = project.graph(graph).unwrap().layers[0].y_axis.clone();
    axis.scale = scale;
    axis
}

#[test]
fn a_constant_column_takes_origins_range_on_a_linear_axis() {
    let r = resolve_axis(&axis(ScaleKind::Linear), Some((5.0, 5.0)));
    assert_eq!((r.min, r.max, r.step), (3.5, 6.5, 1.0));
    // At -10 the measured rule gives no width: the older widening keeps the data inside.
    let r = resolve_axis(&axis(ScaleKind::Linear), Some((-10.0, -10.0)));
    assert!(r.min < -10.0 && r.max > -10.0, "{}..{}", r.min, r.max);
}

#[test]
fn a_custom_formula_axis_keeps_its_formula_for_constant_data() {
    let mut a = axis(ScaleKind::CustomFormula);
    a.custom_scale = Some(CustomScale { direct: "ln(x)".into(), inverse: "exp(x)".into() });
    for c in [0.5, 1.0, 2.0] {
        let r = resolve_axis(&a, Some((c, c)));
        assert_eq!(r.scale, ScaleKind::CustomFormula, "{c}: {}..{}", r.min, r.max);
    }
}

#[test]
fn log_axes_over_extreme_constants_stay_finite() {
    for (lo, hi) in [(1e280, 1e280), (1e-300, 1e-300), (f64::MAX, f64::MAX), (1e-310, 1.0), (1e-200, 1e200)] {
        let r = resolve_axis(&axis(ScaleKind::Log10), Some((lo, hi)));
        assert!(r.min > 0.0 && r.max.is_finite() && r.max > r.min, "{lo}..{hi}: {}..{}", r.min, r.max);
    }
}
