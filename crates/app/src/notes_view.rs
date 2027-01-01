//! A Notes window (T154): one text box over the whole window. The text being typed is kept here and
//! written to the project as one undo step ("Edit notes") when the box loses the keyboard.
//!
//! Linked reports (T439): Preview shows the text as a report, its links resolved and its figure lines as figures;
//! Export Report... writes it as HTML or Markdown with the figures' graphs as PNG files beside it.

use crate::actions::Action;
use crate::buttons::PushButton as _;
use argos_core::report_text::{Block, Span};
use argos_core::{Document, DrawnFrom, WindowId};
use eframe::egui;

/// What a Notes window keeps between frames.
#[derive(Default)]
pub struct NotesUi {
    /// While the text is edited: the project's text when the editing began, and the text typed.
    editing: Option<(String, String)>,
    /// Showing the resolved report instead of the text box (T439).
    pub preview: bool,
    /// The pictures of the Preview's figures (T459), by graph.
    figures: Figures,
}

/// The pictures of graphs by graph (the Notes Preview's figures and the Project Browser's picture, T433).
pub(crate) type Figures = std::collections::HashMap<WindowId, Figure>;

/// A figure's picture: the project revision at which it was last known to be right, what it was drawn from
/// (T827), the width in pixels it was drawn for and the texture.
pub(crate) struct Figure {
    revision: u64,
    from: DrawnFrom,
    width: u32,
    texture: egui::TextureHandle,
}

#[cfg(test)]
impl NotesUi {
    /// The picture of the figure of `graph`: another one each time it is drawn.
    pub fn figure_picture(&self, graph: WindowId) -> Option<egui::TextureId> {
        self.figures.get(&graph).map(|f| f.texture.id())
    }
}

#[cfg(test)]
impl Figure {
    /// The id of the picture's texture: another one each time it is drawn.
    pub(crate) fn texture_id(&self) -> egui::TextureId {
        self.texture.id()
    }
}

/// The widest a figure is drawn in the Preview, in points.
const FIGURE_WIDTH: f32 = 480.0;

/// Graph `graph` drawn `width` points wide, kept until what it shows or the width in pixels changes (another
/// width in points, or another interface scale).
pub(crate) fn figure_texture(
    ui: &egui::Ui,
    doc: &Document,
    graph: WindowId,
    width: f32,
    cache: &mut Figures,
) -> Option<egui::TextureHandle> {
    let key = (width * ui.ctx().pixels_per_point()).round() as u32;
    if let Some(f) = cache.get_mut(&graph)
        && f.width == key
        && f.from.current(&mut f.revision, doc)
    {
        return Some(f.texture.clone());
    }
    let page = doc.project().graph(graph)?.page.width_pt;
    let scale = f64::from(width) * f64::from(ui.ctx().pixels_per_point()) / page.max(1.0);
    let scene = argos_plot::graph_scene(doc.project(), graph).ok()?;
    let raster = argos_plot::render_scene_raster(&scene, scale).ok()?;
    let image = egui::ColorImage::from_rgba_unmultiplied([raster.width as usize, raster.height as usize], &raster.rgba);
    let texture = ui.ctx().load_texture(format!("report-figure-{}", graph.0), image, egui::TextureOptions::LINEAR);
    let from = DrawnFrom::graph(doc.project(), graph);
    cache.insert(graph, Figure { revision: doc.revision(), from, width: key, texture: texture.clone() });
    Some(texture)
}

/// Writes the report of Notes window `id` to `path`: Markdown for a `.md` or `.markdown` name, else HTML. Each
/// figure's graph goes beside it as `<name>_<graph>.png` (150 dpi). Returns how many pictures were written.
pub fn export_report(project: &argos_core::Project, id: WindowId, path: &std::path::Path) -> Result<usize, String> {
    let notes = project.notes_window(id).ok_or("the Notes window is gone")?;
    export_report_text(project, &notes.title(), &notes.text, path)
}

/// [`export_report`] of a report `text` titled `title` (T583: Batch Processing writes a re-pointed report this way).
pub fn export_report_text(
    project: &argos_core::Project,
    title: &str,
    text: &str,
    path: &std::path::Path,
) -> Result<usize, String> {
    use argos_core::report::{ReportPart, to_html, to_markdown};
    let parts = project.report_parts(text);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("report").to_string();
    let dir = path.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    let picture = |name: &str| format!("{stem}_{name}.png");
    let mut written = 0;
    for p in &parts {
        if let ReportPart::Figure { name, graph: Some(g), .. } = p {
            let png = argos_plot::render_png(project, *g, 150.0).map_err(|e| e.to_string())?;
            std::fs::write(dir.join(picture(name)), png).map_err(|e| e.to_string())?;
            written += 1;
        }
    }
    let markdown = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"));
    let text = if markdown { to_markdown(&parts, &picture) } else { to_html(title, &parts, &picture) };
    std::fs::write(path, text).map_err(|e| e.to_string())?;
    Ok(written)
}

/// One block of a linked report as the Preview shows it (T439): a heading as before, paragraphs, lists and
/// tables with bold and italic spans. `salt` keeps the table grids apart.
fn preview_block(ui: &mut egui::Ui, block: &Block, salt: (usize, usize)) {
    match block {
        Block::Heading(level, spans) => {
            let style = if *level == 1 { SpanStyle::Heading } else { SpanStyle::Strong };
            preview_spans(ui, spans, style);
        }
        Block::Paragraph(lines) => {
            for line in lines {
                preview_spans(ui, line, SpanStyle::Body);
            }
        }
        Block::List { ordered, start, items } => {
            for (n, item) in items.iter().enumerate() {
                // The number as typed for the first item, counting on from it (as the HTML `start` does).
                let marker =
                    if *ordered { format!("{}.  ", start.saturating_add(n as u64)) } else { "\u{2022}  ".into() };
                // Wrapped, so a long item flows over lines inside the window instead of running past its edge.
                ui.horizontal_wrapped(|ui| {
                    ui.label(marker);
                    span_labels(ui, item, SpanStyle::Body);
                });
            }
        }
        Block::Table { head, rows } => {
            // A grid cell is not wrapped: its column grows to the text, so a header is never broken mid-word.
            // A table wider than the window scrolls sideways on its own.
            egui::ScrollArea::horizontal().id_salt(("report_table_scroll", salt)).show(ui, |ui| {
                egui::Grid::new(("report_table", salt)).striped(true).show(ui, |ui| {
                    for cell in head {
                        ui.horizontal(|ui| span_labels(ui, cell, SpanStyle::Strong));
                    }
                    ui.end_row();
                    for row in rows {
                        for cell in row {
                            ui.horizontal(|ui| span_labels(ui, cell, SpanStyle::Body));
                        }
                        ui.end_row();
                    }
                });
            });
        }
    }
}

/// The look of a line before its own bold and italic.
#[derive(Clone, Copy, PartialEq)]
enum SpanStyle {
    Body,
    /// A table's header cells and the headings below the first level.
    Strong,
    /// A first-level heading.
    Heading,
}

impl SpanStyle {
    fn text(self, text: &str) -> egui::RichText {
        let text = egui::RichText::new(text);
        match self {
            SpanStyle::Body => text,
            SpanStyle::Strong => text.strong(),
            SpanStyle::Heading => text.heading(),
        }
    }
}

/// The spans of a paragraph line or a heading: one plain label when there is nothing to format, else the spans
/// side by side with bold and italic, wrapped.
fn preview_spans(ui: &mut egui::Ui, spans: &[Span], style: SpanStyle) {
    if let [only] = spans
        && !only.bold
        && !only.italic
    {
        ui.label(style.text(&only.text));
        return;
    }
    ui.horizontal_wrapped(|ui| span_labels(ui, spans, style));
}

/// The spans as labels in the current row, with no space between them.
fn span_labels(ui: &mut egui::Ui, spans: &[Span], style: SpanStyle) {
    let saved = ui.spacing().item_spacing.x;
    ui.spacing_mut().item_spacing.x = 0.0;
    for span in spans {
        let mut text = style.text(&span.text);
        if span.bold {
            text = text.strong();
        }
        if span.italic {
            text = text.italics();
        }
        ui.label(text);
    }
    ui.spacing_mut().item_spacing.x = saved;
}

/// The report, resolved, as it will read.
fn preview(ui: &mut egui::Ui, doc: &Document, id: WindowId, state: &mut NotesUi) {
    use argos_core::report::ReportPart;
    let Some(notes) = doc.project().notes_window(id) else { return };
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for (part_no, part) in doc.project().report_parts(&notes.text).into_iter().enumerate() {
            match part {
                ReportPart::Text { blocks, .. } => {
                    for (block_no, block) in blocks.iter().enumerate() {
                        // A blank line between blocks (a new paragraph) shows as a line of space.
                        if block_no > 0 {
                            ui.add_space(ui.text_style_height(&egui::TextStyle::Body));
                        }
                        preview_block(ui, block, (part_no, block_no));
                    }
                }
                ReportPart::Figure { name, graph, caption } => {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        // The graph itself (T459), as wide as the window allows up to FIGURE_WIDTH.
                        let width = ui.available_width().clamp(120.0, FIGURE_WIDTH);
                        match graph.and_then(|g| figure_texture(ui, doc, g, width, &mut state.figures)) {
                            Some(t) => {
                                let [w, h] = t.size();
                                let size = egui::vec2(width, width * h as f32 / w.max(1) as f32);
                                ui.add(egui::Image::new((t.id(), size)).alt_text(format!("Figure: {name}")));
                            }
                            None => {
                                ui.label(format!("Figure: no graph is called {name}"));
                            }
                        }
                        ui.label(egui::RichText::new(caption).italics());
                    });
                }
            }
        }
    });
}

pub fn show(ui: &mut egui::Ui, doc: &Document, id: WindowId, state: &mut NotesUi, actions: &mut Vec<Action>) {
    let Some(notes) = doc.project().notes_window(id) else { return };
    ui.horizontal(|ui| {
        ui.selectable_value(&mut state.preview, false, "Edit");
        ui.selectable_value(&mut state.preview, true, "Preview");
        if ui.push_button("Export Report...").clicked() {
            actions.push(Action::ExportReport(id));
        }
    });
    if state.preview {
        preview(ui, doc, id, state);
        return;
    }
    // An undo or redo that changed the text meanwhile wins over what was typed before it.
    if state.editing.as_ref().is_some_and(|(base, _)| *base != notes.text) {
        state.editing = None;
    }
    let (base, text) = state.editing.get_or_insert_with(|| (notes.text.clone(), notes.text.clone()));
    let edit = egui::TextEdit::multiline(text)
        .id_salt(("notes_window", id.0))
        .desired_width(f32::INFINITY)
        .font(egui::TextStyle::Monospace);
    let r = egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| ui.add_sized(ui.available_size(), edit))
        .inner;
    if !r.has_focus() {
        if *text != *base {
            actions.push(Action::SetNotesText { id, text: text.clone() });
        }
        state.editing = None;
    }
}
