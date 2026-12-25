//! Options of Signal Processing > Apply IIR Filter, for the shared analysis window in `analysis.rs`: a filter that
//! stands in columns of a sheet (Origin's `dfilterapply`), as an SOS matrix or as coefficients. Spec:
//! `docs/spec/analysis-tools.md` 17.1.

use argos_core::analysis::{FilterStructure, IirApplySpec, Tool};
use argos_core::{ColumnId, Project};
use eframe::egui;

/// Six neighbouring columns with numbers that can hold an SOS matrix.
#[derive(Debug, Clone)]
struct Block {
    columns: Vec<ColumnId>,
    /// The column after them, if it holds one number: the gain.
    gain: Option<ColumnId>,
    label: String,
}

#[derive(Debug, Clone, Default)]
pub struct ApplyFilterOptions {
    structure: FilterStructure,
    blocks: Vec<Block>,
    block: usize,
    /// Leave the gain column out.
    no_gain: bool,
    columns: Vec<(ColumnId, String)>,
    numerator: usize,
    denominator: usize,
    pub forward_backward: bool,
}

const SOS_NAMES: [&str; 6] = ["b0", "b1", "b2", "a0", "a1", "a2"];

impl ApplyFilterOptions {
    /// Lists the filters of the project; `inputs` are the signals. A sheet that IIR Filter wrote is chosen at first.
    pub fn list(&mut self, project: &Project, inputs: &[ColumnId]) {
        self.blocks.clear();
        self.columns.clear();
        let mut best = None;
        let mut pair = None;
        for book in project.workbooks() {
            for sheet in &book.sheets {
                let place = format!("{} / {}", book.name, sheet.name);
                let usable = |i: usize| {
                    sheet.columns.get(i).filter(|c| c.data.is_numeric() && !inputs.contains(&c.id) && !c.is_empty())
                };
                for (i, c) in sheet.columns.iter().enumerate() {
                    if usable(i).is_none() {
                        continue;
                    }
                    let name = if c.long_name.is_empty() { String::new() } else { format!("  {}", c.long_name) };
                    if c.long_name == "Numerator" && usable(i + 1).is_some_and(|d| d.long_name == "Denominator") {
                        pair = Some(self.columns.len());
                    }
                    self.columns.push((c.id, format!("{place}: {}{name}", c.short_name)));
                    let Some(six) = (i..i + 6).map(usable).collect::<Option<Vec<_>>>() else { continue };
                    if six.iter().zip(SOS_NAMES).all(|(c, n)| c.long_name == n) {
                        best = Some(self.blocks.len());
                    }
                    let names = match (c.long_name.as_str(), six[5].long_name.as_str()) {
                        ("", _) | (_, "") => String::new(),
                        (first, last) => format!(" ({first} to {last})"),
                    };
                    let one_value = |c: &&argos_core::Column| {
                        c.numeric().is_some_and(|v| v.iter().filter(|x| !x.is_nan()).count() == 1)
                    };
                    self.blocks.push(Block {
                        columns: six.iter().map(|c| c.id).collect(),
                        gain: usable(i + 6).filter(one_value).map(|c| c.id),
                        label: format!("{place}: {} to {}{names}", c.short_name, six[5].short_name),
                    });
                }
            }
        }
        self.block = best.unwrap_or(0);
        self.numerator = pair.unwrap_or(0);
        self.denominator = pair.map_or(1, |i| i + 1).min(self.columns.len().saturating_sub(1));
        // Without a sheet of sections the coefficients are the likelier filter.
        if best.is_none() && pair.is_some() {
            self.structure = FilterStructure::Coefficients;
        }
    }

    pub fn tool(&self) -> Result<Tool, String> {
        let data = match self.structure {
            FilterStructure::Sos => {
                let b = self.blocks.get(self.block).ok_or("no sheet has the six columns of an SOS matrix")?;
                b.columns.iter().copied().chain(b.gain.filter(|_| !self.no_gain)).collect()
            }
            FilterStructure::Coefficients => {
                let pick = |i: usize| self.columns.get(i).map(|c| c.0);
                match (pick(self.numerator), pick(self.denominator)) {
                    (Some(b), Some(a)) if a != b => vec![b, a],
                    _ => return Err("choose two columns, the numerator and the denominator".into()),
                }
            }
        };
        Ok(Tool::IirApply(IirApplySpec { structure: self.structure, data, forward_backward: self.forward_backward }))
    }

    pub fn options(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Filter Given As");
            egui::ComboBox::from_id_salt("apply_filter_structure")
                .selected_text(structure_name(self.structure))
                .show_ui(ui, |ui| {
                    for s in [FilterStructure::Sos, FilterStructure::Coefficients] {
                        ui.selectable_value(&mut self.structure, s, structure_name(s));
                    }
                });
        });
        match self.structure {
            FilterStructure::Sos => {
                let text = self.blocks.get(self.block).map_or("(none)", |b| b.label.as_str());
                combo(
                    ui,
                    "Filter Data",
                    "apply_filter_sos",
                    text,
                    self.blocks.iter().map(|b| &b.label),
                    &mut self.block,
                );
                match self.blocks.get(self.block) {
                    None => {
                        ui.weak(
                            "No sheet has six columns with numbers side by side (b0, b1, b2, a0, a1, a2). IIR Filter \
                             writes such a sheet when SOS Matrix is ticked under Output Results.",
                        );
                    }
                    Some(b) => {
                        let mut gain = b.gain.is_some() && !self.no_gain;
                        let gain_box = egui::Checkbox::new(&mut gain, "Gain from the Next Column");
                        if ui.add_enabled(b.gain.is_some(), gain_box).changed() {
                            self.no_gain = !gain;
                        }
                        ui.weak("One row for each section, its columns b0, b1, b2, a0, a1, a2.");
                    }
                }
            }
            FilterStructure::Coefficients => {
                for (label, id, chosen) in [
                    ("Numerator", "apply_filter_b", &mut self.numerator),
                    ("Denominator", "apply_filter_a", &mut self.denominator),
                ] {
                    let text = self.columns.get(*chosen).map_or("(none)", |c| c.1.as_str());
                    combo(ui, label, id, text, self.columns.iter().map(|c| &c.1), chosen);
                }
                ui.weak("Coefficients of 1, z^-1, z^-2, ... from the first row down. For a high order an SOS matrix keeps more digits.");
            }
        }
        ui.separator();
        ui.checkbox(&mut self.forward_backward, "Forward-Backward Filtering");
    }
}

fn structure_name(s: FilterStructure) -> &'static str {
    match s {
        FilterStructure::Sos => "SOS Matrix",
        FilterStructure::Coefficients => "Coefficients",
    }
}

fn combo<'a>(
    ui: &mut egui::Ui,
    label: &str,
    id: &str,
    text: &str,
    names: impl Iterator<Item = &'a String>,
    chosen: &mut usize,
) {
    ui.horizontal(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt(id).selected_text(text).width(300.0).show_ui(ui, |ui| {
            for (i, name) in names.enumerate() {
                ui.selectable_value(chosen, i, name);
            }
        });
    });
}
