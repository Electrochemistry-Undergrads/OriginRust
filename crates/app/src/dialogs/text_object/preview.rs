//! A disposable one-label graph uses the same public rendering path as export.
use argos_core::graph::{AxisSide, Font, TextLabel};
use argos_core::template::Template;
use argos_core::{Color, Document, Project, WindowId};
use argos_plot::scene::{ItemList, LayerScene, ObjectKind, Scene};
use argos_plot::{ExportLayout, ExportSize, Margin, Raster};
use eframe::egui;

#[derive(Clone, Copy)]
pub(super) struct Context<'a> {
    pub doc: &'a Document,
    pub graph: WindowId,
    pub layer: usize,
    pub object: ObjectKind,
    /// The title of a legend.
    pub title: &'a str,
}

#[derive(Clone, PartialEq)]
struct Key {
    text: String,
    title: String,
    font: Font,
    rotation: f64,
    pixels_per_point: f32,
    context: Option<(u64, u64, WindowId, usize, ObjectKind)>,
}

#[derive(Default)]
pub(super) struct Preview {
    key: Option<Key>,
    texture: Option<egui::TextureHandle>,
    error: Option<String>,
}

fn render(key: &Key) -> Result<Raster, String> {
    if key.text.chars().count() > 8192 {
        return Err("Text is too long for a preview.".into());
    }
    let mut project = Project::default();
    let graph = project.add_graph(Template::Line);
    let layer = &mut project.graph_mut(graph).unwrap().layers[0];
    layer.display.show_x_axes = false;
    layer.display.show_y_axes = false;
    layer.legend.visible = false;
    let mut label = TextLabel::new(key.text.clone(), 0.5, 0.5, key.font.clone());
    label.rotation_deg = key.rotation;
    layer.labels.push(label);
    let dpi = 72.0 * f64::from(key.pixels_per_point);
    let layout = ExportLayout { margin: Margin::Border, border_px: Some(8.0 * f64::from(key.pixels_per_point)) };
    let bounds = argos_plot::export_area(&project, graph, layout, Some(dpi)).map_err(|e| e.to_string())?;
    let scale = (360.0 / bounds.w).min(130.0 / bounds.h).min(1.0);
    if !scale.is_finite() || scale < 0.01 {
        return Err("Text is too large for a preview.".into());
    }
    argos_plot::export_raster(&project, graph, dpi, ExportSize { ratio: Some(scale), ..ExportSize::default() }, layout)
        .map_err(|e| e.to_string())
}

impl Preview {
    pub fn show(&mut self, ui: &mut egui::Ui, text: &str, font: Font, rotation: f64) {
        let key = Key {
            text: text.to_string(),
            title: String::new(),
            font,
            rotation,
            pixels_per_point: ui.ctx().pixels_per_point(),
            context: None,
        };
        self.show_key(ui, key, render);
    }

    pub fn show_object(&mut self, ui: &mut egui::Ui, text: &str, font: Font, context: Context<'_>) {
        let key = Key {
            text: text.to_string(),
            title: context.title.to_string(),
            font,
            rotation: 0.0,
            pixels_per_point: ui.ctx().pixels_per_point(),
            context: Some((
                context.doc.generation(),
                context.doc.revision(),
                context.graph,
                context.layer,
                context.object,
            )),
        };
        self.show_key(ui, key, |key| render_object(key, context));
    }

    fn show_key(&mut self, ui: &mut egui::Ui, key: Key, render: impl FnOnce(&Key) -> Result<Raster, String>) {
        if self.key.as_ref() != Some(&key) {
            self.texture = None;
            self.error = None;
            if [&key.text, &key.title].iter().any(|t| !argos_plot::markup::plain(t).is_empty()) {
                match render(&key) {
                    Ok(image) => {
                        let image = egui::ColorImage::from_rgba_unmultiplied(
                            [image.width as usize, image.height as usize],
                            &image.rgba,
                        );
                        self.texture =
                            Some(ui.ctx().load_texture("text-object-preview", image, egui::TextureOptions::LINEAR));
                    }
                    Err(error) => self.error = Some(error),
                }
            }
            self.key = Some(key);
        }
        ui.label("Preview");
        egui::Frame::group(ui.style()).fill(egui::Color32::WHITE).show(ui, |ui| {
            ui.set_min_size(egui::vec2(370.0, 90.0));
            if let Some(texture) = &self.texture {
                let size = texture.size_vec2() / ui.ctx().pixels_per_point();
                ui.add(egui::Image::new((texture.id(), size)).alt_text("Formatted text preview"));
            } else if let Some(error) = &self.error {
                ui.label(error);
            }
        });
    }
}

fn render_object(key: &Key, context: Context<'_>) -> Result<Raster, String> {
    if key.text.chars().count() + key.title.chars().count() > 8192 {
        return Err("Text is too long for a preview.".into());
    }
    let mut project = context.doc.project().clone();
    let graph = project.graph_mut(context.graph).ok_or("The graph no longer exists.")?;
    let layer_index = context.layer;
    if matches!(context.object, ObjectKind::XTitle | ObjectKind::YTitle) {
        // Isolate the title without renumbering or removing any metadata sources.
        // Independent layers also avoid shared-title suppression in linked panels.
        for (index, layer) in graph.layers.iter_mut().enumerate() {
            layer.link = None;
            layer.display.hidden = index != layer_index;
        }
    }
    let layer = graph.layers.get_mut(layer_index).ok_or("The layer no longer exists.")?;
    layer.display = Default::default();
    match context.object {
        ObjectKind::XTitle | ObjectKind::YTitle => {
            let axis = if context.object == ObjectKind::YTitle { &mut layer.y_axis } else { &mut layer.x_axis };
            axis.title = Some(key.text.clone());
            axis.title_font = key.font.clone();
            axis.show_title = true;
            if axis.side == AxisSide::Hidden {
                axis.side = AxisSide::Normal;
            }
        }
        ObjectKind::Legend => {
            layer.legend.text = Some(key.text.clone());
            layer.legend.set_title(&key.title);
            layer.legend.font = key.font.clone();
            layer.legend.visible = true;
        }
        _ => return Err("This object has no text preview.".into()),
    }
    let source = argos_plot::graph_scene(&project, context.graph).map_err(|e| e.to_string())?;
    let (items, bounds) = source
        .layers
        .iter()
        .find_map(|layer| {
            let object = layer.objects.iter().find(|o| o.layer == layer_index && o.kind == context.object)?;
            let items = match object.list {
                ItemList::Overlay => &layer.overlay,
                ItemList::Plots => &layer.plots,
            };
            Some((items.get(object.items.clone())?.to_vec(), object.bounds))
        })
        .ok_or("There is no text to preview.")?;
    let region = argos_plot::Rect { x: bounds.x - 8.0, y: bounds.y - 8.0, w: bounds.w + 16.0, h: bounds.h + 16.0 };
    let scale = (360.0 / region.w).min(130.0 / region.h).min(1.0);
    if !scale.is_finite() || scale < 0.01 {
        return Err("Text is too large for a preview.".into());
    }
    let scene = Scene {
        width: source.width,
        height: source.height,
        background: Color::WHITE,
        layers: vec![LayerScene {
            clip: region,
            grid: vec![],
            plots: vec![],
            overlay: items,
            underlay_len: 0,
            data_on_top: false,
            objects: vec![],
        }],
    };
    argos_plot::render_scene_raster_region(&scene, region, f64::from(key.pixels_per_point) * scale)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use argos_core::{ColumnData, Designation};

    fn title_project() -> (Project, WindowId) {
        let mut project = Project::new();
        let book = project.add_workbook("preview");
        let x = project.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        project.column_mut(x).unwrap().long_name = "Potential".into();
        project.column_mut(x).unwrap().units = "V".into();
        let graph_id = project.add_graph(Template::LineSymbol);
        for (index, name) in ["First", "Second"].into_iter().enumerate() {
            let y = project.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![2.0, 3.0, 4.0])).unwrap();
            project.column_mut(y).unwrap().long_name = name.into();
            project.column_mut(y).unwrap().units = "mA".into();
            if index == 1 {
                let layer = project.graph(graph_id).unwrap().layers[0].clone();
                project.graph_mut(graph_id).unwrap().layers.push(layer);
            }
            let layer = &mut project.graph_mut(graph_id).unwrap().layers[index];
            layer.plots.clear();
            project.add_plot(graph_id, index, y).unwrap();
            let layer = &mut project.graph_mut(graph_id).unwrap().layers[index];
            let color = if index == 0 { Color::RED } else { Color::BLUE };
            layer.plots[0].line.color = color;
            layer.plots[0].symbol.color = color;
            layer.x_axis.title_color_follows_plot = true;
            layer.y_axis.title_color_follows_plot = true;
        }
        (project, graph_id)
    }

    fn assert_title_preview(
        project: &Project,
        graph: WindowId,
        layer: usize,
        object: ObjectKind,
        raw: &str,
        expected: &str,
        color: Color,
    ) {
        let doc = Document::new(project.clone());
        let before = doc.project().clone();
        let key = Key {
            text: raw.into(),
            title: String::new(),
            font: Font::new("Arial", 18.0),
            rotation: 0.0,
            pixels_per_point: 1.0,
            context: None,
        };
        let actual = render_object(&key, Context { doc: &doc, graph, layer, object, title: "" }).unwrap();
        let mut control = project.clone();
        let target = &mut control.graph_mut(graph).unwrap().layers[layer];
        let axis = if object == ObjectKind::XTitle { &mut target.x_axis } else { &mut target.y_axis };
        axis.title_color_follows_plot = false;
        let control = Document::new(control);
        let mut literal = key;
        literal.text = expected.into();
        literal.font.color = color;
        let expected_image =
            render_object(&literal, Context { doc: &control, graph, layer, object, title: "" }).unwrap();
        assert_eq!((actual.width, actual.height), (expected_image.width, expected_image.height), "{raw}");
        assert!(actual.rgba == expected_image.rgba, "{raw}: preview must match literal text and its source colour");
        assert_eq!(doc.project(), &before);
        assert_eq!((doc.revision(), doc.dirty), (0, false));
    }

    #[test]
    fn title_preview_keeps_other_layers_available_for_qualified_references() {
        let (project, graph) = title_project();
        assert_title_preview(&project, graph, 0, ObjectKind::YTitle, "%(2.1,@LL)", "Second", Color::BLUE);
    }

    #[test]
    fn title_preview_keeps_local_references_relative_to_the_selected_layer() {
        let (project, graph) = title_project();
        assert_title_preview(&project, graph, 1, ObjectKind::YTitle, "%(1,@LL)", "Second", Color::BLUE);
    }

    #[test]
    fn title_preview_keeps_the_selected_layers_original_saved_index() {
        let (project, graph) = title_project();
        assert_title_preview(&project, graph, 1, ObjectKind::YTitle, "%(1.1,@LL)", "First", Color::RED);
        assert_title_preview(&project, graph, 1, ObjectKind::XTitle, "%(1.1X,@LL)", "Potential", Color::RED);
    }

    #[test]
    fn title_preview_resolves_qualified_automatic_sources_and_metadata_patterns() {
        let (project, graph) = title_project();
        for (layer, object, raw, expected, color) in [
            (0, ObjectKind::YTitle, "%(2.?Y,@(@LL<@LU>))", "Second<mA>", Color::BLUE),
            (1, ObjectKind::XTitle, "%(1.?X,@(@LL<@LU>))", "Potential<V>", Color::RED),
            (0, ObjectKind::XTitle, r"\b(%(2.1Y,@(@LL<@LU>)))", r"\b(Second<mA>)", Color::BLUE),
            (1, ObjectKind::YTitle, "%(?Y,@LL)", "Second", Color::BLUE),
        ] {
            assert_title_preview(&project, graph, layer, object, raw, expected, color);
        }
    }

    #[test]
    fn title_preview_can_read_hidden_source_layers_and_saved_plot_slots() {
        let (mut project, graph) = title_project();
        let source = &mut project.graph_mut(graph).unwrap().layers[1];
        source.display.hidden = true;
        source.plots[0].visible = false;
        assert_title_preview(&project, graph, 0, ObjectKind::YTitle, "%(2.1,@LL)", "Second", Color::BLUE);
        project.graph_mut(graph).unwrap().layers[1].plots[0].visible = true;
        assert_title_preview(&project, graph, 0, ObjectKind::YTitle, "%(2.?Y,@LL)", "Second", Color::BLUE);
    }

    #[test]
    fn title_preview_isolates_shared_panel_titles_and_reveals_the_selected_title() {
        use argos_core::graph::{Frame, LayerLink, ScaleLink};
        let (mut project, graph) = title_project();
        let layers = &mut project.graph_mut(graph).unwrap().layers;
        for layer in layers.iter_mut() {
            layer.y_axis.title = Some("%(2.1,@LL)".into());
        }
        layers[1].link = Some(LayerLink { parent: 0, x: ScaleLink::Straight, y: ScaleLink::None });
        layers[1].frame = Frame { left: 0.0, top: 1.0, width: 1.0, height: 1.0 };
        let scene = argos_plot::graph_scene(&project, graph).unwrap();
        assert!(
            scene.layers[1].objects.iter().all(|o| o.kind != ObjectKind::YTitle),
            "the normal scene shares this title"
        );
        let selected = &mut project.graph_mut(graph).unwrap().layers[1];
        selected.display.hidden = true;
        selected.y_axis.side = AxisSide::Hidden;
        selected.y_axis.show_title = false;
        assert_title_preview(&project, graph, 1, ObjectKind::YTitle, "%(2.1,@LL)", "Second", Color::BLUE);
    }

    #[test]
    fn title_preview_keeps_fixed_font_colour_when_metadata_comes_from_another_layer() {
        let (mut project, graph) = title_project();
        project.graph_mut(graph).unwrap().layers[0].x_axis.title_color_follows_plot = false;
        assert_title_preview(&project, graph, 0, ObjectKind::XTitle, "%(2.1,@LL)", "Second", Color::BLACK);
    }

    fn named_title_project() -> (Project, WindowId) {
        let (mut project, graph) = title_project();
        let sources: Vec<_> =
            project.graph(graph).unwrap().layers.iter().map(|l| (l.plots[0].x.unwrap(), l.plots[0].y)).collect();
        for (index, (x, y)) in sources.into_iter().enumerate() {
            project.column_mut(x).unwrap().params.insert("RunNo".into(), "Time sweep".into());
            project.column_mut(y).unwrap().params.insert("RunNo".into(), format!("scan-{}", 17 + index * 12));
            project.column_mut(y).unwrap().params.insert("温度 / K".into(), format!("{} K", 298 + index));
        }
        (project, graph)
    }

    #[test]
    fn title_preview_named_metadata_matches_numeric_automatic_and_qualified_literal_controls() {
        let (project, graph) = named_title_project();
        for (layer, object, raw, expected, color) in [
            (0, ObjectKind::YTitle, r#"%(2.1,@LD"RunNo")"#, "scan-29", Color::BLUE),
            (1, ObjectKind::YTitle, r#"%(1.1,@LD"RunNo")"#, "scan-17", Color::RED),
            (0, ObjectKind::XTitle, r#"%(?X,@LD"RunNo")"#, "Time sweep", Color::RED),
            (1, ObjectKind::YTitle, r#"%(?Y,@LD"RunNo")"#, "scan-29", Color::BLUE),
            (0, ObjectKind::YTitle, r#"%(2.?Y,@(Run @LD"RunNo"))"#, "Run scan-29", Color::BLUE),
            (1, ObjectKind::XTitle, r#"%(1.?X,@(Time: @LD"RunNo"))"#, "Time: Time sweep", Color::RED),
        ] {
            assert_title_preview(&project, graph, layer, object, raw, expected, color);
        }
    }

    #[test]
    fn title_preview_named_metadata_preserves_hidden_slots_unicode_and_no_rescan_values() {
        let (mut project, graph) = named_title_project();
        let source = &mut project.graph_mut(graph).unwrap().layers[1];
        source.display.hidden = true;
        source.plots[0].visible = false;
        let y = source.plots[0].y;
        for (raw, expected) in [(r#"%(2.1,@LD"温度 / K")"#, "299 K"), (r#"%(2.1,@([@LD"Missing"]))"#, "[]")] {
            assert_title_preview(&project, graph, 0, ObjectKind::YTitle, raw, expected, Color::BLUE);
        }
        project.column_mut(y).unwrap().params.insert("RunNo".into(), r"Raw %(1,@LL) @LU".into());
        assert_title_preview(
            &project,
            graph,
            0,
            ObjectKind::YTitle,
            r#"%(2.1,@(Run @LD"RunNo"))"#,
            r"\v(Run Raw %(1,@LL) @LU)",
            Color::BLUE,
        );
    }

    #[test]
    fn cropped_scene_preview_includes_objects_outside_the_graph_page() {
        let region = argos_plot::Rect { x: -45.0, y: -35.0, w: 30.0, h: 20.0 };
        let scene = Scene {
            width: 80.0,
            height: 60.0,
            background: Color::WHITE,
            layers: vec![LayerScene {
                clip: region,
                grid: vec![],
                plots: vec![],
                underlay_len: 0,
                data_on_top: false,
                objects: vec![],
                overlay: vec![argos_plot::scene::Item::Rect {
                    rect: argos_plot::Rect { x: -40.0, y: -30.0, w: 20.0, h: 10.0 },
                    fill: Some(Color::RED),
                    stroke: None,
                }],
            }],
        };
        let image = argos_plot::render_scene_raster_region(&scene, region, 2.0).unwrap();
        assert_eq!((image.width, image.height), (60, 40));
        assert!(image.rgba.as_chunks::<4>().0.iter().any(|p| p[0] > 200 && p[1] < 40 && p[2] < 40));
    }

    #[test]
    fn preview_uses_published_colour_and_decoration_rendering_and_bounds_its_image() {
        let key = Key {
            text: r"\c4(\u(cm\+(-2)))".into(),
            title: String::new(),
            font: Font::new("Arial", 30.0),
            rotation: 25.0,
            pixels_per_point: 2.0,
            context: None,
        };
        let image = render(&key).unwrap();
        assert!(image.width <= 722 && image.height <= 262);
        assert!(
            image.rgba.as_chunks::<4>().0.iter().any(|p| p[2] > 150 && p[0] < 100 && p[1] < 100),
            "blue native-renderer strokes"
        );
    }
}
