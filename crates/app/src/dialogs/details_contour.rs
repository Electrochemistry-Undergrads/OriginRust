//! Plot Details of a contour plot of XYZ columns: Origin's Color Fill Control of the tab Color Map/Contours and the
//! boundary of the tab Contouring Info (`docs/spec/matrices.md`, section 6, "From XYZ columns").

use argos_core::contour_mesh::is_outline;
use argos_core::graph::{ContourBoundary, FieldPlot, FieldSource, Layer};
use argos_core::{ColumnId, Project};
use eframe::egui;

use super::graph_props::{color_button, dash_ui, grid, group_box};

/// The plot in the tree: its book, sheet and columns, as the plots of curves are named.
pub(super) fn name(project: &Project, field: &FieldPlot) -> String {
    let (columns, letters): (Vec<ColumnId>, &[&str]) = match field.source {
        FieldSource::Xyz { x, y, z } => (vec![x, y, z], &["X", "Y", "Z"]),
        FieldSource::Ternary { a, b, c, z } => (vec![a, b, c, z], &["X", "Y", "Z", "Z"]),
        _ => (Vec::new(), &[]),
    };
    let Some((book, sheet, _)) = columns.last().and_then(|z| project.locate(*z)) else { return "Contour".into() };
    let short = |id: &ColumnId| project.column(*id).map(|c| c.short_name.clone()).unwrap_or_default();
    let columns: Vec<String> = columns.iter().zip(letters).map(|(id, l)| format!("{}({l})", short(id))).collect();
    format!("[{}]{}! {}", book.name, sheet.name, columns.join(", "))
}

pub(super) fn color_map_tab(ui: &mut egui::Ui, field: &mut FieldPlot) {
    // The triangles and the data points are those of XYZ columns only.
    let xyz = field.is_xyz_contour();
    group_box(ui, "Color Fill Control", |ui| {
        ui.checkbox(&mut field.fill, "Color Fill");
        if xyz {
            ui.checkbox(&mut field.xyz.show_triangles, "Show Grid Lines")
                .on_hover_text("The triangles between neighbouring data points. The plot is drawn on them.");
            ui.checkbox(&mut field.xyz.show_points, "Show Data Points");
        }
    });
    group_box(ui, "Boundary", |ui| {
        let mut on = field.border.is_some();
        ui.checkbox(&mut on, "Show").on_hover_text(
            "A line along the border of the drawn area: the outline of the triangles or of the cells with data, and a custom boundary. It is drawn over the fill and the lines.",
        );
        let mut style = field.border.clone().unwrap_or_else(|| field.line.clone());
        ui.add_enabled_ui(on, |ui| {
            grid(ui, "contour_border", |ui| {
                ui.label("Color");
                color_button(ui, &mut style.color);
                ui.end_row();
                ui.label("Width");
                ui.add(egui::DragValue::new(&mut style.width_pt).range(0.0..=20.0).speed(0.05).suffix(" pt"));
                ui.end_row();
                ui.label("Dash");
                dash_ui(ui, "contour_border_dash", &mut style.dash);
                ui.end_row();
            });
        });
        field.border = on.then_some(style);
    });
}

/// `columns` are all columns of the project with their names, `numeric` those that can be chosen.
pub(super) fn contouring_info_tab(
    ui: &mut egui::Ui,
    layer: &mut Layer,
    project: &Project,
    columns: &[(ColumnId, String)],
    numeric: &[ColumnId],
) {
    let polar = layer.coords.polar().is_some();
    let Some(field) = layer.field.as_mut() else { return };
    let ternary = matches!(field.source, FieldSource::Ternary { .. });
    let boundary = &mut field.xyz.boundary;
    if ui.radio(boundary.is_none(), "Data Boundary").on_hover_text("Up to the outermost data points.").clicked() {
        *boundary = None;
    }
    if ui.radio(boundary.is_some(), "Custom Boundary").on_hover_text("Only inside an outline.").clicked()
        && boundary.is_none()
    {
        *boundary = Some(ContourBoundary::default());
    }
    ui.add_space(4.0);
    let custom = boundary.is_some();
    let mut chosen = boundary.unwrap_or_default();
    ui.add_enabled_ui(custom, |ui| {
        grid(ui, "contour_boundary", |ui| {
            let mut row = |label: &str, id: &mut Option<ColumnId>| {
                let label_id = ui.label(label).id;
                let find = |c: ColumnId| columns.iter().find(|(x, _)| *x == c).map(|(_, n)| n.as_str());
                egui::ComboBox::from_id_salt(label)
                    .selected_text(id.and_then(find).unwrap_or("None"))
                    .width(260.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(id, None, "None");
                        for (c, n) in columns.iter().filter(|(c, _)| numeric.contains(c)) {
                            ui.selectable_value(id, Some(*c), n);
                        }
                    })
                    .response
                    .labelled_by(label_id);
                ui.end_row();
            };
            row("Boundary X Data", &mut chosen.x);
            row("Boundary Y Data", &mut chosen.y);
            if ternary {
                row("Boundary Z Data", &mut chosen.z);
            }
        });
    });
    if custom {
        *boundary = Some(chosen);
        if !is_outline(project, chosen, ternary) {
            ui.weak("Choose columns with at least three points. Until then the plot ends at the data.");
        } else if polar {
            ui.weak("The boundary is an angle and a radius, like the data.");
        }
    }
}
