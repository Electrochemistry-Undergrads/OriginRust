//! Shared selection editor for free labels, existing axis titles and legend content.
//! Text, font and visibility edits stay in a draft until OK or Apply. A new empty label
//! adds nothing; Cancel discards the unapplied draft. Each changed apply is one undo step.
//! Preview uses the published graph renderer, including raw metadata and legend notation.
//! The controls stand in the order of Origin's Object Properties dialog (graphing 7.13); those Argos has no
//! setting for are grey.

use crate::buttons::PushButton as _;
use argos_core::graph::{Font, Graph, LegendScope, TextLabel};
use argos_core::{Document, WindowId};
use argos_plot::scene::ObjectKind;
use eframe::egui::{self, DragValue};
use egui::text::{CCursor, CCursorRange};

mod editor;
mod family;
mod paired;
mod palette;
mod preview;
use editor::Format;

/// The title Add Legend Title proposes (T751).
const NEW_LEGEND_TITLE: &str = "Legend Title";

pub struct TextDialog {
    graph: WindowId,
    layer: usize,
    /// The label being edited; `None` while it is new and not yet added.
    label: Option<usize>,
    object: Option<ObjectKind>,
    automatic: bool,
    /// The title of a legend; empty without one (T747).
    title: String,
    title_selection: CCursorRange,
    /// The caret was last in the title: the format buttons work on it.
    in_title: bool,
    visible: bool,
    generation: u64,
    /// Where a new label goes (fractions of the layer frame).
    at: (f64, f64),
    /// The font of the label (family and colour are kept; the dialog sets size, bold, italic).
    font: Font,
    text: String,
    size: f64,
    bold: bool,
    italic: bool,
    underline: bool,
    rotation: f64,
    problem: Option<String>,
    /// The text box takes the keyboard when the window opens.
    focus: bool,
    selection: CCursorRange,
    preview: preview::Preview,
    colors: palette::Picker,
    families: family::Picker,
    scripts: paired::Picker,
}

/// The layer whose legend lists the plots of `layer`: its own when that is shown, otherwise the shown or
/// else the first shared legend of the frame (a right Y layer has no legend of its own), otherwise its
/// own hidden one. `None` when that legend cannot be drawn: its layer is hidden, or it lists no visible
/// plot or a parallel plot. A visible plot of a column without numbers counts, though it has no entry.
pub fn legend_layer(graph: &Graph, layer: usize) -> Option<usize> {
    let shown = |i: usize| graph.layers[i].legend.visible;
    let shared = |i: usize| graph.layers[i].legend.scope == LegendScope::Graph;
    graph.layers.get(layer)?;
    let together = graph.same_frame(layer);
    let owner = if shown(layer) {
        layer
    } else {
        let legends = || together.iter().copied().filter(|&i| shared(i));
        legends().find(|&i| shown(i)).or_else(|| legends().next()).unwrap_or(layer)
    };
    if graph.layers[owner].display.hidden {
        return None;
    }
    let listed = if shared(owner) { together } else { vec![owner] };
    let mut plots = listed.iter().flat_map(|&i| &graph.layers[i].plots).filter(|p| p.visible).peekable();
    (plots.peek().is_some() && !plots.any(|p| p.legend_lists_entries())).then_some(owner)
}

impl TextDialog {
    /// For a new label in `layer`, at `at` (fractions of the layer frame).
    pub fn new_label(doc: &Document, graph: WindowId, layer: usize, at: (f64, f64)) -> Option<Self> {
        let font = doc.project().graph(graph)?.layers.get(layer)?.new_label_font();
        Some(TextDialog {
            graph,
            layer,
            label: None,
            object: None,
            automatic: false,
            title: String::new(),
            title_selection: CCursorRange::default(),
            in_title: false,
            visible: true,
            generation: doc.generation(),
            at,
            size: font.size_pt,
            colors: palette::Picker::new(font.color),
            families: family::Picker::default(),
            scripts: paired::Picker::default(),
            bold: font.bold,
            italic: font.italic,
            underline: font.underline,
            font,
            text: String::new(),
            rotation: 0.0,
            problem: None,
            focus: true,
            selection: CCursorRange::default(),
            preview: preview::Preview::default(),
        })
    }

    /// For label number `label` of `layer`.
    pub fn edit(doc: &Document, graph: WindowId, layer: usize, label: usize) -> Option<Self> {
        let l = doc.project().graph(graph)?.layers.get(layer)?.labels.get(label)?;
        Some(TextDialog {
            graph,
            layer,
            label: Some(label),
            object: None,
            automatic: false,
            title: String::new(),
            title_selection: CCursorRange::default(),
            in_title: false,
            visible: true,
            generation: doc.generation(),
            at: (l.x, l.y),
            font: l.font.clone(),
            colors: palette::Picker::new(l.font.color),
            families: family::Picker::default(),
            scripts: paired::Picker::default(),
            text: l.text.clone(),
            size: l.font.size_pt,
            bold: l.font.bold,
            italic: l.font.italic,
            underline: l.font.underline,
            rotation: l.rotation_deg,
            problem: None,
            focus: true,
            selection: CCursorRange::one(CCursor::new(l.text.chars().count())),
            preview: preview::Preview::default(),
        })
    }

    /// The text and base font of an existing axis title.
    pub fn axis_title(doc: &Document, graph: WindowId, layer: usize, vertical: bool) -> Option<Self> {
        Self::for_object(doc, graph, layer, if vertical { ObjectKind::YTitle } else { ObjectKind::XTitle })
    }

    /// The existing legend content, including its plot-symbol and name substitutions.
    pub fn legend(doc: &Document, graph: WindowId, layer: usize) -> Option<Self> {
        Self::for_object(doc, graph, layer, ObjectKind::Legend)
    }

    /// The legend content with its title selected, so that typing replaces it (T751). A legend without a
    /// title gets a proposed one, or its own first line when that can be a title: there is no second title.
    /// The entries stay automatic when they are.
    pub fn legend_title(doc: &Document, graph: WindowId, layer: usize) -> Option<Self> {
        let mut dialog = Self::legend(doc, graph, layer)?;
        if dialog.title.trim().is_empty() {
            if !dialog.automatic
                && let Some((line, entries)) = argos_plot::legend_split_title(&dialog.text)
            {
                (dialog.title, dialog.text) = (line.to_string(), entries.to_string());
                dialog.automatic = dialog.automatic_text(doc).is_some_and(|text| text == dialog.text);
            }
            if dialog.title.trim().is_empty() {
                dialog.title = NEW_LEGEND_TITLE.to_string();
            }
        }
        dialog.visible = true;
        dialog.in_title = true;
        let end = dialog.title.chars().count();
        dialog.title_selection = CCursorRange::two(CCursor::new(0), CCursor::new(end));
        Some(dialog)
    }

    fn for_object(doc: &Document, graph: WindowId, layer: usize, object: ObjectKind) -> Option<Self> {
        let l = doc.project().graph(graph)?.layers.get(layer)?;
        let (text, font, automatic, visible) = match object {
            ObjectKind::XTitle | ObjectKind::YTitle => {
                let vertical = object == ObjectKind::YTitle;
                let axis = if vertical { &l.y_axis } else { &l.x_axis };
                (
                    argos_plot::axis_title(doc.project(), graph, layer, vertical).ok()?,
                    axis.title_font.clone(),
                    axis.title.is_none(),
                    axis.show_title,
                )
            }
            ObjectKind::Legend => (
                argos_plot::legend_text(doc.project(), graph, layer).ok()?,
                l.legend.font.clone(),
                l.legend.text.is_none(),
                l.legend.visible,
            ),
            _ => return None,
        };
        let mut dialog = Self::new_label(doc, graph, layer, (0.5, 0.5))?;
        dialog.object = Some(object);
        if object == ObjectKind::Legend {
            dialog.title = l.legend.title.clone().unwrap_or_default();
        }
        dialog.automatic = automatic;
        dialog.visible = visible;
        dialog.selection = CCursorRange::one(CCursor::new(text.chars().count()));
        dialog.text = text;
        dialog.size = font.size_pt;
        dialog.bold = font.bold;
        dialog.italic = font.italic;
        dialog.underline = font.underline;
        dialog.font = font;
        dialog.colors = palette::Picker::new(dialog.font.color);
        Some(dialog)
    }

    fn automatic_text(&self, doc: &Document) -> Option<String> {
        match self.object? {
            ObjectKind::Legend => argos_plot::legend_automatic_text(doc.project(), self.graph, self.layer).ok(),
            ObjectKind::XTitle | ObjectKind::YTitle => {
                let vertical = self.object == Some(ObjectKind::YTitle);
                let mut project = doc.project().clone();
                let l = project.graph_mut(self.graph)?.layers.get_mut(self.layer)?;
                if vertical {
                    l.y_axis.title = None
                } else {
                    l.x_axis.title = None
                }
                argos_plot::axis_title(&project, self.graph, self.layer, vertical).ok()
            }
            _ => None,
        }
    }

    fn is_new_label(&self) -> bool {
        self.object.is_none() && self.label.is_none()
    }

    /// Draws the window. Returns `false` when it was closed.
    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> bool {
        let exists = doc
            .project()
            .graph(self.graph)
            .and_then(|g| g.layers.get(self.layer))
            .is_some_and(|l| self.label.is_none_or(|k| k < l.labels.len()));
        if !exists || doc.generation() != self.generation {
            return false;
        }
        let mut open = true;
        let mut close = false;
        let caption = match self.object {
            Some(ObjectKind::XTitle) => "X Axis Title",
            Some(ObjectKind::YTitle) => "Y Axis Title",
            Some(ObjectKind::Legend) => "Legend Text",
            _ => "Text",
        };
        let caption = if self.object.is_some() && doc.project().graph(self.graph).is_some_and(|g| g.layers.len() > 1) {
            format!("{caption} - Layer {}", self.layer + 1)
        } else {
            caption.to_string()
        };
        egui::Window::new(caption)
            .id(egui::Id::new("text_object"))
            .default_pos(ctx.content_rect().center() - egui::vec2(200.0, 180.0))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                let (mut ok, mut cancel, mut apply) = (false, false, false);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| self.settings_rows(ui));
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ok = ui.push_button("OK").clicked();
                        cancel = ui.push_button("Cancel").clicked();
                        greyed_button(ui, "Set Default", "Argos keeps no default text settings from here");
                        apply = ui.push_button("Apply").clicked();
                    });
                });
                let text_id = ui.make_persistent_id("text_object_content");
                let title_id = ui.make_persistent_id("text_object_title");
                let legend = self.object == Some(ObjectKind::Legend);
                // The keys and buttons below work on the box that has, or last had, the caret.
                if ctx.memory(|m| m.has_focus(title_id)) {
                    self.in_title = true;
                } else if ctx.memory(|m| m.has_focus(text_id)) {
                    self.in_title = false;
                }
                let edit_id = if self.in_title { title_id } else { text_id };
                let mut command = None;
                let mut scripts = None;
                if ctx.memory(|m| m.has_focus(edit_id)) {
                    for (key, shift, format) in [
                        (egui::Key::B, false, Format::Bold),
                        (egui::Key::I, false, Format::Italic),
                        (egui::Key::U, false, Format::Underline),
                        (egui::Key::G, false, Format::Greek),
                        (egui::Key::Equals, true, Format::Superscript),
                        (egui::Key::Equals, false, Format::Subscript),
                    ] {
                        let modifiers = egui::Modifiers { ctrl: true, shift, ..Default::default() };
                        if ui.input_mut(|i| i.consume_key(modifiers, key)) {
                            command = Some(format);
                        }
                    }
                }
                ui.horizontal(|ui| {
                    egui::containers::menu::MenuButton::new("Text font")
                        .config(
                            egui::containers::menu::MenuConfig::new()
                                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
                        )
                        .ui(ui, |ui| {
                            if let Some(name) = self.families.show(ui) {
                                command = Some(Format::Family(name));
                                ui.close();
                            }
                        })
                        .0
                        .on_hover_text("Set the font of selected text, or insert text in that font at the caret");
                    egui::containers::menu::MenuButton::new("Text color")
                        .config(
                            egui::containers::menu::MenuConfig::new()
                                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
                        )
                        .ui(ui, |ui| {
                            if let Some(color) = self.colors.show(ui) {
                                command = Some(Format::Color(color));
                                ui.close();
                            }
                        })
                        .0
                        .on_hover_text("Color selected text, or insert colored text at the caret");
                    for format in Format::DIALOG {
                        let button = ui.push_button(format.icon()).on_hover_text(format.tip());
                        button.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), format.label())
                        });
                        if button.clicked() {
                            command = Some(format);
                        }
                    }
                });
                // What Origin's dialog does not have.
                ui.horizontal(|ui| {
                    let format = Format::Strike;
                    let button = ui.push_button(format.icon()).on_hover_text(format.tip());
                    button.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), format.label())
                    });
                    if button.clicked() {
                        command = Some(format);
                    }
                    let response = egui::containers::menu::MenuButton::new("Paired scripts")
                        .config(
                            egui::containers::menu::MenuConfig::new()
                                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
                        )
                        .ui(ui, |ui| {
                            if let Some(pair) = self.scripts.show(ui) {
                                scripts = Some(pair);
                                ui.close();
                            }
                        })
                        .0;
                    if response.clicked() {
                        let (text, selection) = self.edited();
                        let (text, selection) = (text.clone(), *selection);
                        self.scripts.start(&text, selection, legend);
                    }
                });
                // Paste Link while the text is edited (T756): the copied cell's notation at the caret.
                let mut link = None;
                if self.object.is_none() {
                    let copied = crate::cell_link_clip::single(doc.project());
                    let button = ui
                        .add_enabled(copied.is_some(), crate::buttons::push(egui::Button::new("Paste Link")))
                        .on_hover_text("Insert the copied worksheet cell; the text follows its value")
                        .on_disabled_hover_text("Copy one worksheet cell first");
                    if button.clicked() {
                        link = copied;
                    }
                }
                let formatting = command.is_some() || scripts.is_some() || link.is_some();
                if formatting {
                    let (text, selection) = self.edited();
                    let before = text.clone();
                    if let Some(link) = link {
                        *selection = editor::replace(text, *selection, &link);
                    } else if let Some((sub, sup)) = scripts {
                        *selection = paired::insert(text, *selection, legend, &sub, &sup);
                    } else if let Some(format) = command {
                        *selection = if legend {
                            editor::apply_legend(text, *selection, format)
                        } else {
                            editor::apply(text, *selection, format)
                        };
                    }
                    if *text != before && !self.in_title {
                        self.automatic = false;
                    }
                    let mut state = egui::text_edit::TextEditState::load(ctx, edit_id).unwrap_or_default();
                    state.cursor.set_char_range(Some(*self.edited().1));
                    state.store(ctx, edit_id);
                    // Keyboard activation of a format button must not insert into the text.
                    ui.input_mut(|i| {
                        i.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
                        i.consume_key(egui::Modifiers::NONE, egui::Key::Space);
                    });
                    ctx.memory_mut(|m| m.request_focus(edit_id));
                }
                if self.focus {
                    let mut state = egui::text_edit::TextEditState::load(ctx, edit_id).unwrap_or_default();
                    state.cursor.set_char_range(Some(*self.edited().1));
                    state.store(ctx, edit_id);
                }
                let mut title_box = None;
                if legend {
                    ui.horizontal(|ui| {
                        let label = ui.label("Title");
                        let edit = egui::TextEdit::singleline(&mut self.title)
                            .id(title_id)
                            .desired_width(ui.available_width().min(330.0))
                            .hint_text("No title");
                        let output = edit.show(ui);
                        title_box = Some(output.response.labelled_by(label.id));
                        if let Some(selection) = output.cursor_range {
                            self.title_selection = selection;
                        }
                    });
                }
                let edit = egui::TextEdit::multiline(&mut self.text)
                    .id(text_id)
                    .desired_rows(3)
                    .desired_width(370.0)
                    .hint_text(r"Text, with Origin's escapes such as \b(bold) and \g(a)");
                let output = edit.show(ui);
                if output.response.changed() {
                    self.automatic = false;
                }
                if let Some(selection) = output.cursor_range {
                    self.selection = selection;
                }
                if self.focus || formatting {
                    title_box.filter(|_| self.in_title).unwrap_or(output.response).request_focus();
                    self.focus = false;
                }
                ui.horizontal(|ui| {
                    ui.label("Whole text");
                    ui.checkbox(&mut self.bold, "Bold");
                    ui.checkbox(&mut self.italic, "Italic");
                    ui.checkbox(&mut self.underline, "Underline");
                });
                if self.object.is_some() {
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut self.automatic, "Automatic text").changed()
                            && self.automatic
                            && let Some(text) = self.automatic_text(doc)
                        {
                            self.text = text;
                            self.in_title = false;
                            self.selection = CCursorRange::one(CCursor::new(self.text.chars().count()));
                            self.focus = true;
                        }
                        ui.checkbox(&mut self.visible, "Show on graph");
                    });
                }
                let mut preview_font = self.font.clone();
                preview_font.size_pt = self.size;
                preview_font.bold = self.bold;
                preview_font.italic = self.italic;
                preview_font.underline = self.underline;
                if let Some(object) = self.object {
                    self.preview.show_object(
                        ui,
                        &self.text,
                        preview_font,
                        preview::Context { doc, graph: self.graph, layer: self.layer, object, title: &self.title },
                    );
                } else {
                    let shown = doc.project().resolve_label_links(&self.text, false);
                    self.preview.show(ui, &shown, preview_font, self.rotation);
                }
                if let Some(p) = &self.problem {
                    ui.colored_label(egui::Color32::from_rgb(170, 30, 30), p);
                }
                if ok {
                    if self.is_empty() && self.is_new_label() {
                        close = true; // an empty new label cancels
                    } else if self.apply(doc) {
                        close = true;
                    }
                }
                if cancel {
                    close = true;
                }
                if apply && !(self.is_empty() && self.is_new_label()) {
                    self.apply(doc);
                }
            });
        open && !close
    }

    /// Origin's first four rows: background and line spacing; rotation; multi line and White Out; tab and size.
    fn settings_rows(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Background");
            greyed_combo(ui, "Background", "(None)", "Argos text has no background yet");
            ui.label("Line Spacing (%)");
            greyed_combo(ui, "Line Spacing", "<auto>", "Argos has no line spacing setting; use \\sep:nn");
        });
        ui.horizontal(|ui| {
            ui.label("Rotate (deg.)");
            let rotate = DragValue::new(&mut self.rotation).range(-360.0..=360.0).speed(1.0).suffix(" \u{b0}");
            ui.add_enabled(self.object.is_none(), rotate).on_disabled_hover_text("Titles and legends do not rotate");
            greyed_check(ui, "Use System Font");
            greyed_check(ui, "Verbatim");
        });
        ui.horizontal(|ui| {
            greyed_check(ui, "Center Multi Line");
            greyed_check(ui, "White Out");
        });
        ui.horizontal(|ui| {
            ui.label("Tab");
            let mut tab = 8;
            ui.add_enabled(false, DragValue::new(&mut tab)).on_disabled_hover_text("Argos has no tab width setting");
            ui.label("Size");
            ui.add(DragValue::new(&mut self.size).range(1.0..=1000.0).speed(0.2).suffix(" pt"));
            greyed_check(ui, "Apply formatting to all labels in layer");
        });
    }

    /// The box that the format buttons work on: its text and selection.
    fn edited(&mut self) -> (&mut String, &mut CCursorRange) {
        if self.in_title { (&mut self.title, &mut self.title_selection) } else { (&mut self.text, &mut self.selection) }
    }

    fn is_empty(&self) -> bool {
        argos_plot::markup::plain(&self.text).trim().is_empty()
    }

    /// Writes the fields to the label (adding it when it is new). Returns `false` when they are
    /// not usable.
    fn apply(&mut self, doc: &mut Document) -> bool {
        if self.object.is_none() && self.is_empty() {
            self.problem = Some("Type some text, or press Delete on the label to remove it.".to_string());
            return false;
        }
        self.problem = None;
        let mut font = self.font.clone();
        font.size_pt = self.size;
        font.bold = self.bold;
        font.italic = self.italic;
        font.underline = self.underline;
        let (graph, layer, text, rotation) = (self.graph, self.layer, self.text.clone(), self.rotation);
        if let Some(object) = self.object {
            let (automatic, visible) = (self.automatic, self.visible);
            let title = self.title.clone();
            let label = if object == ObjectKind::Legend { "Edit legend text" } else { "Edit axis title" };
            doc.apply(label, |p| {
                if let Some(l) = p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)) {
                    if object == ObjectKind::Legend {
                        l.legend.text = (!automatic).then_some(text);
                        l.legend.set_title(&title);
                        l.legend.font = font;
                        l.legend.visible = visible;
                    } else {
                        let axis = if object == ObjectKind::YTitle { &mut l.y_axis } else { &mut l.x_axis };
                        axis.title = (!automatic).then_some(text);
                        axis.title_font = font;
                        axis.show_title = visible;
                    }
                }
            });
            return true;
        }
        match self.label {
            None => {
                let mut label = TextLabel::new(text, self.at.0, self.at.1, font);
                label.rotation_deg = rotation;
                let mut index = 0;
                doc.apply("Add text", |p| {
                    if let Some(l) = p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)) {
                        l.labels.push(label);
                        index = l.labels.len() - 1;
                    }
                });
                // From now on the window changes this label.
                self.label = Some(index);
            }
            Some(k) => {
                doc.apply("Edit text", |p| {
                    if let Some(l) =
                        p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)).and_then(|l| l.labels.get_mut(k))
                    {
                        l.text = text;
                        l.font = font;
                        l.rotation_deg = rotation;
                    }
                });
            }
        }
        true
    }
}

fn greyed_button(ui: &mut egui::Ui, text: &str, why: &str) {
    ui.add_enabled_ui(false, |ui| {
        ui.push_button(text);
    })
    .response
    .on_disabled_hover_text(why);
}

fn greyed_check(ui: &mut egui::Ui, text: &str) {
    let mut off = false;
    ui.add_enabled(false, egui::Checkbox::new(&mut off, text)).on_disabled_hover_text("Argos has no such text setting");
}

fn greyed_combo(ui: &mut egui::Ui, id: &str, value: &str, why: &str) {
    ui.add_enabled_ui(false, |ui| {
        egui::ComboBox::from_id_salt(("text_object", id)).selected_text(value).width(70.0).show_ui(ui, |_| {});
    })
    .response
    .on_disabled_hover_text(why);
}
