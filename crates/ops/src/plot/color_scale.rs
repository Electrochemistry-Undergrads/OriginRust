//! Opt-in creation of the existing layer colour-scale object (T80).

use anyhow::{Result, bail};
use argos_core::graph::Graph;
use argos_core::layer_scale::{LayerScale, LayerScaleKind};

pub(super) fn ensure(graph: &mut Graph) -> Result<()> {
    let kind = LayerScaleKind::Color;
    if !graph.layers.iter().any(|layer| LayerScale::applies(layer, kind)) {
        bail!(
            "--color-scale needs a visible colour-mapped symbol plot or colour map surface; use a graph with a mapped Z column"
        );
    }
    for layer in &mut graph.layers {
        if LayerScale::applies(layer, kind) && !layer.scales.iter().any(|scale| scale.kind == kind) {
            layer.scales.push(LayerScale::new(kind));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::plot::{PlotSpec, Style, build_graph};
    use argos_core::template::Template;
    use argos_core::{ColumnData, ColumnId, Designation, Project};

    fn data() -> (Project, ColumnId) {
        let mut p = Project::new();
        let book = p.add_workbook("Signals");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0])).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![2.0, 3.0])).unwrap();
        (p, y)
    }

    #[test]
    fn unsupported_new_and_existing_graph_requests_leave_the_whole_project_unchanged() {
        for existing in [false, true] {
            let (mut p, y) = data();
            let graph = existing.then(|| {
                let id = p.plot_columns(Template::Scatter, &[y]).unwrap();
                p.graph(id).unwrap().name.clone()
            });
            let before = p.clone();
            let request = PlotSpec {
                color_scale: true,
                graph,
                style: Style { width: Some(7.0), ..Default::default() },
                ..Default::default()
            };
            let error = build_graph(&mut p, &request, Template::Scatter).unwrap_err().to_string();
            assert!(error.contains("--color-scale") && error.contains("colour-mapped"), "{error}");
            assert_eq!(p, before, "no graph, IDs or style changes survive an unsupported request");
        }
    }

    #[test]
    fn a_later_styling_error_discards_the_new_scale() {
        let (mut p, y) = data();
        let id = p.plot_columns(Template::Scatter, &[y]).unwrap();
        p.graph_mut(id).unwrap().layers[0].plots[0].color_from = Some(y);
        let before = p.clone();
        let request = PlotSpec {
            color_scale: true,
            graph: Some(p.graph(id).unwrap().name.clone()),
            style: Style { width: Some(0.0), ..Default::default() },
            ..Default::default()
        };
        let error = build_graph(&mut p, &request, Template::Scatter).unwrap_err().to_string();
        assert!(error.contains("--width"), "{error}");
        assert_eq!(p, before, "a failed style must not leave the newly ensured scale behind");
    }

    #[test]
    fn saved_plot_requests_default_to_no_scale_and_accept_the_opt_in() {
        let old: PlotSpec = serde_json::from_value(serde_json::json!({})).unwrap();
        assert!(!old.color_scale);
        let requested: PlotSpec = serde_json::from_value(serde_json::json!({"color_scale": true})).unwrap();
        assert!(requested.color_scale);
        assert_eq!(serde_json::from_value::<PlotSpec>(serde_json::to_value(&requested).unwrap()).unwrap(), requested);
    }
}
