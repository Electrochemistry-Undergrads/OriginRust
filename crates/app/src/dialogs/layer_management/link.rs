//! Endpoint formula editing uses the same links and scale validation as New Layer (Axes).
use super::*;

impl LayerManagementDialog {
    pub(super) fn link_tab(&mut self, ui: &mut egui::Ui, project: &Project) {
        let shown = self.selected.first().copied();
        if shown.is_none() || shown != self.link_shown_for {
            self.link_shown_for = shown;
            let link = shown.and_then(|i| self.work.layers.get(i)).and_then(|layer| layer.link.as_ref());
            self.link_to = link.map(|link| link.parent);
            self.link_x = link.map_or(ScaleLink::None, |link| link.x.clone());
            self.link_y = link.map_or(ScaleLink::None, |link| link.y.clone());
        }
        let first = shown.unwrap_or(0);
        let parents: Vec<_> =
            (0..first.min(self.work.layers.len())).filter(|&p| self.work.layers[p].link.is_none()).collect();
        if self.link_to.is_some_and(|p| !parents.contains(&p)) {
            self.link_to = None;
        }
        let selection = self.selection();
        egui::Grid::new("lm_link").num_columns(2).show(ui, |ui| {
            let label = ui.label("Link To");
            egui::ComboBox::from_id_salt("lm_link_to")
                .selected_text(self.link_to.map_or("None".to_string(), |p| (p + 1).to_string()))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.link_to, None, "None");
                    for &p in &parents {
                        ui.selectable_value(&mut self.link_to, Some(p), (p + 1).to_string());
                    }
                })
                .response
                .labelled_by(label.id);
            ui.end_row();
            let parent = self.link_to;
            let can_formula = |x| {
                parent.is_some_and(|p| supports_formula(&self.work.layers[p], x))
                    && !selection.is_empty()
                    && selection.iter().all(|&i| supports_formula(&self.work.layers[i], x))
            };
            scale_combo(ui, "X", &mut self.link_x, parent.is_some(), can_formula(true));
            scale_combo(ui, "Y", &mut self.link_y, parent.is_some(), can_formula(false));
            ui.add_enabled_ui(false, |ui| {
                ui.label("Units");
                egui::ComboBox::from_id_salt("lm_link_unit").selected_text("% of Linked Layer").show_ui(ui, |_| {});
                ui.end_row();
            });
        });
        if self.link_to.is_some()
            && [&self.link_x, &self.link_y].iter().any(|link| matches!(link, ScaleLink::Custom { .. }))
        {
            ui.weak("X1, X2, Y1 and Y2 are the parent's From and To limits.");
        }
        ui.add_enabled(
            false,
            egui::Checkbox::new(&mut false, "When dragged to reposition, also reposition parent layer"),
        );
        if ui.push_button("Apply").clicked() {
            let mut candidate = self.work.clone();
            let change = candidate
                .link_layers(&selection, self.link_to, self.link_x.clone(), self.link_y.clone())
                .map_err(|error| error.to_string())
                .and_then(|()| validate_formulas(project, &candidate, &selection));
            match change {
                Ok(()) => self.apply(|graph| {
                    *graph = candidate;
                    Ok(())
                }),
                Err(error) => self.problem = Some(error),
            }
        }
    }
}

fn supports_formula(layer: &Layer, x: bool) -> bool {
    layer.zoom.is_none() && layer.coords.ternary().is_none() && (!x || layer.coords.polar().is_none())
}

/// Resolve the proposed graph, since changing Straight to Custom can change automatic parent limits.
fn validate_formulas(project: &Project, candidate: &Graph, selection: &[usize]) -> Result<(), String> {
    if !selection.iter().any(|&i| {
        candidate
            .valid_link(i)
            .is_some_and(|link| [&link.x, &link.y].iter().any(|axis| matches!(axis, ScaleLink::Custom { .. })))
    }) {
        return Ok(());
    }
    let mut preview = project.clone();
    *preview.graph_mut(candidate.id).ok_or("The managed graph is gone.")? = candidate.clone();
    let geometry = argos_plot::layout_geometry(&preview, candidate.id)
        .map_err(|_| "The parent layer's scale could not be resolved.")?;
    for &i in selection {
        let Some(link) = candidate.valid_link(i) else { continue };
        let child = &candidate.layers[i];
        let parent = &candidate.layers[link.parent];
        let limits = &geometry[link.parent];
        for (axis, value, scale, x) in
            [("X", &link.x, child.x_axis.scale, true), ("Y", &link.y, child.y_axis.scale, false)]
        {
            if !matches!(value, ScaleLink::Custom { .. }) {
                continue;
            }
            if !supports_formula(child, x) || !supports_formula(parent, x) {
                return Err(format!("Layer {}: {axis} limits are controlled by coordinates or a zoom region.", i + 1));
            }
            let resolved = if x { &geometry[i].x } else { &geometry[i].y };
            if value.formula_limits(limits.x.endpoints(), limits.y.endpoints(), scale).is_none()
                || (scale == ScaleKind::CustomFormula && resolved.formula.is_none())
            {
                return Err(format!(
                    "Layer {}: enter {axis} formulas that give two different finite limits on the {axis} scale.",
                    i + 1
                ));
            }
        }
    }
    Ok(())
}

fn scale_combo(ui: &mut egui::Ui, axis: &str, value: &mut ScaleLink, linked: bool, can_formula: bool) {
    let label = ui.label(format!("{axis} Axis Link"));
    ui.add_enabled_ui(linked, |ui| {
        egui::ComboBox::from_id_salt(("lm_link", axis))
            .selected_text(match value {
                ScaleLink::None => "None",
                ScaleLink::Straight => "Straight (1 to 1)",
                ScaleLink::Custom { .. } => "Custom Formula",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(value, ScaleLink::None, "None");
                ui.selectable_value(value, ScaleLink::Straight, "Straight (1 to 1)");
                ui.add_enabled(false, egui::Button::selectable(false, "Align"));
                let custom = matches!(value, ScaleLink::Custom { .. });
                if ui
                    .add_enabled(can_formula, egui::Button::selectable(custom, "Custom Formula"))
                    .on_disabled_hover_text(
                        "Custom formulas are unavailable for fixed coordinate axes and zoom detail layers.",
                    )
                    .clicked()
                    && !custom
                {
                    *value = ScaleLink::Custom { from: format!("{axis}1"), to: format!("{axis}2") };
                }
            })
    })
    .inner
    .response
    .labelled_by(label.id);
    ui.end_row();
    if let ScaleLink::Custom { from, to } = value {
        for (end, text) in [("From", from), ("To", to)] {
            let label = ui.label(format!("{axis} {end} Formula"));
            ui.add_enabled(
                can_formula,
                egui::TextEdit::singleline(text).id_salt(("lm_link_formula", axis, end)).desired_width(180.0),
            )
            .labelled_by(label.id);
            ui.end_row();
        }
    }
}
