//! The Link tab, after Origin's: Link To, the X and Y axis links (None, Straight(1 to 1), Align,
//! Custom), Units and the reposition-parent switch.
use super::*;

impl LayerManagementDialog {
    pub(super) fn link_tab(&mut self, ui: &mut egui::Ui, project: &Project) {
        let shown = self.selected.first().copied();
        if shown.is_none() || shown != self.link_shown_for {
            self.link_shown_for = shown;
            let layer = shown.and_then(|i| self.work.layers.get(i));
            let link = layer.and_then(|layer| layer.link.as_ref());
            self.link_to = link.map(|link| link.parent);
            self.link_x = link.map_or(ScaleLink::None, |link| link.x.clone());
            self.link_y = link.map_or(ScaleLink::None, |link| link.y.clone());
            self.link_units = match (link, layer) {
                (Some(_), Some(layer)) => layer.link_options.units,
                _ => LinkUnit::Page,
            };
            self.link_reposition = layer.is_some_and(|layer| layer.link_options.reposition_parent);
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
            let before = self.link_to;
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
            // Choosing another Link To layer sets the units to "% of Linked Layer", None to "% of Page".
            if self.link_to != before {
                self.link_units = if self.link_to.is_some() { LinkUnit::LinkedLayer } else { LinkUnit::Page };
            }
            let parent = self.link_to;
            let can_formula = |x| {
                parent.is_some_and(|p| supports_formula(&self.work.layers[p], x))
                    && !selection.is_empty()
                    && selection.iter().all(|&i| supports_formula(&self.work.layers[i], x))
            };
            scale_combo(ui, "X", &mut self.link_x, parent.is_some(), can_formula(true));
            scale_combo(ui, "Y", &mut self.link_y, parent.is_some(), can_formula(false));
            let label = ui.label("Units");
            ui.add_enabled_ui(parent.is_some(), |ui| {
                egui::ComboBox::from_id_salt("lm_link_unit")
                    .selected_text(self.link_units.name())
                    .show_ui(ui, |ui| {
                        for unit in LinkUnit::ALL {
                            ui.selectable_value(&mut self.link_units, unit, unit.name());
                        }
                    })
                    .response
                    .labelled_by(label.id);
            });
            ui.end_row();
        });
        if self.link_to.is_some()
            && [&self.link_x, &self.link_y]
                .iter()
                .any(|link| matches!(link, ScaleLink::Custom { .. } | ScaleLink::Align { .. }))
        {
            ui.weak("X1, X2, Y1 and Y2 in a formula are the parent's From and To limits.");
        }
        if self.link_to.is_some() && self.link_units == LinkUnit::LinkedLayer {
            ui.checkbox(&mut self.link_reposition, "When dragged to reposition, also reposition parent layer");
        }
        if ui.push_button("Apply").clicked() {
            let mut candidate = self.work.clone();
            let (units, reposition) = (self.link_units, self.link_reposition);
            let change = candidate
                .link_layers(&selection, self.link_to, self.link_x.clone(), self.link_y.clone())
                .map_err(|error| error.to_string())
                .and_then(|()| {
                    for &i in &selection {
                        candidate.set_link_options(i, units, reposition);
                    }
                    validate_formulas(project, &candidate, &selection)
                });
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

/// An empty Align box leaves the axis alone, so it needs no parent limits.
fn has_formula(link: &ScaleLink) -> bool {
    match link {
        ScaleLink::Custom { .. } => true,
        ScaleLink::Align { at } => !at.trim().is_empty(),
        ScaleLink::None | ScaleLink::Straight => false,
    }
}

/// Resolve the proposed graph, since changing Straight to Custom can change automatic parent limits.
fn validate_formulas(project: &Project, candidate: &Graph, selection: &[usize]) -> Result<(), String> {
    if !selection
        .iter()
        .any(|&i| candidate.valid_link(i).is_some_and(|link| has_formula(&link.x) || has_formula(&link.y)))
    {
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
        for (axis, value, scale, parent_scale, x) in [
            ("X", &link.x, child.x_axis.scale, parent.x_axis.scale, true),
            ("Y", &link.y, child.y_axis.scale, parent.y_axis.scale, false),
        ] {
            if !has_formula(value) {
                continue;
            }
            if !supports_formula(child, x) || !supports_formula(parent, x) {
                return Err(format!("Layer {}: {axis} limits are controlled by coordinates or a zoom region.", i + 1));
            }
            let resolved = if x { &geometry[i].x } else { &geometry[i].y };
            let (px, py) = (limits.x.endpoints(), limits.y.endpoints());
            let ok = if matches!(value, ScaleLink::Align { .. }) {
                value.align_at(px, py).is_some_and(|v| parent_scale.accepts(v))
            } else {
                value.formula_limits(px, py, scale).is_some()
                    && (scale != ScaleKind::CustomFormula || resolved.formula.is_some())
            };
            if !ok {
                return Err(if matches!(value, ScaleLink::Align { .. }) {
                    format!("Layer {}: enter a number or formula on the parent's {axis} scale for {axis}1.", i + 1)
                } else {
                    format!(
                        "Layer {}: enter {axis} formulas that give two different finite limits on the {axis} scale.",
                        i + 1
                    )
                });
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
                ScaleLink::Straight => "Straight(1 to 1)",
                ScaleLink::Align { .. } => "Align",
                ScaleLink::Custom { .. } => "Custom",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(value, ScaleLink::None, "None");
                ui.selectable_value(value, ScaleLink::Straight, "Straight(1 to 1)");
                let unavailable = "Unavailable for fixed coordinate axes and zoom detail layers.";
                let align = matches!(value, ScaleLink::Align { .. });
                if ui
                    .add_enabled(can_formula, egui::Button::selectable(align, "Align"))
                    .on_disabled_hover_text(unavailable)
                    .clicked()
                    && !align
                {
                    *value = ScaleLink::Align { at: String::new() };
                }
                let custom = matches!(value, ScaleLink::Custom { .. });
                if ui
                    .add_enabled(can_formula, egui::Button::selectable(custom, "Custom"))
                    .on_disabled_hover_text(unavailable)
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
    let mut unused = String::new();
    let fields = match value {
        ScaleLink::Custom { from, to } => [(from, true), (to, true)],
        // Align takes one value; Origin greys the second box.
        ScaleLink::Align { at } => [(at, true), (&mut unused, false)],
        ScaleLink::None | ScaleLink::Straight => return,
    };
    for (end, (text, used)) in [1, 2].into_iter().zip(fields) {
        let label = ui.label(format!("{axis}{end}"));
        ui.add_enabled(
            can_formula && used,
            egui::TextEdit::singleline(text).id_salt(("lm_link_formula", axis, end)).desired_width(180.0),
        )
        .labelled_by(label.id);
        ui.end_row();
    }
}
