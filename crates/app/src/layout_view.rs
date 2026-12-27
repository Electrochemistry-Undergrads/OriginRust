//! A layout page window (T237): the page on a grey ground, scaled to fit the window, with a live
//! picture of each graph item. A graph that no longer exists leaves an outlined empty box. The
//! pictures are rendered by `argos-plot` and kept until the project or the size changes.
//! A graph, worksheet or text being added waits for a click or a drag on the page, as in Origin.

use crate::actions::Action;
use crate::layout_clip;
use argos_core::layout_page::{LayoutContent, LayoutPage, LayoutPicture};
use argos_core::{Document, DrawnFrom, WindowId};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, TextureHandle, TextureOptions, vec2};
use std::collections::HashMap;

const GROUND: Color32 = Color32::from_gray(192);

/// An item's picture: the document revision at which it was last known to be right, what it was drawn from
/// (T827), its size in pixels and in page points (as bits) and the texture.
struct Picture {
    revision: u64,
    from: DrawnFrom,
    size: (u32, u32, u64, u64),
    texture: TextureHandle,
}

/// What a layout window keeps between frames.
#[derive(Default)]
pub struct LayoutUi {
    /// The pictures of the items, by place and content.
    pictures: HashMap<(usize, LayoutContent), Picture>,
    /// The picture files on the page (T823), read once and drawn at any size; `None` when a file is damaged.
    images: Vec<(LayoutPicture, Option<TextureHandle>)>,
    /// The page point clicked last with either button: Paste by its key puts things there (T823).
    pub last_click: Option<(f64, f64)>,
    /// The clipboard held something for Paste when the right-click menu was opened.
    clip: bool,
    /// The selected item (T237 slice 2).
    pub selected: Option<usize>,
    /// An item being moved or resized: (index, resize, how far the pointer went in page fractions).
    drag: Option<(usize, bool, (f64, f64))>,
    /// Where the page was drawn in the last frame (tests aim at it).
    pub page_on_screen: Option<Rect>,
    /// What waits for its place on the page (Add Graph..., Add Worksheet..., Add Text...).
    pub placing: Option<LayoutContent>,
    /// Where the pointer went down while placing, in page fractions.
    place_from: Option<(f64, f64)>,
    /// Where the right-click menu was opened, in page fractions: its own Add Text... puts the text
    /// there (the menu bar's waits for a click).
    menu_at: Option<(f64, f64)>,
    /// The right-click menu that is open: the page's (`true`) or the grey ground's.
    menu_on: Option<bool>,
}

/// The size of the corner handle that resizes, in screen points.
const HANDLE: f32 = 7.0;

/// A placing drag no longer than this, in screen points, is a click (egui's own click distance).
/// egui starts a drag for a button held still for 0.8 s or for a jitter of the hand.
const CLICK_SLOP: f32 = 6.0;

/// An item's rectangle in fractions of the page after a drag of `delta` (page fractions): moved, or
/// resized from its bottom right corner (at least 2 % of the page each way).
pub fn dragged(rect: (f64, f64, f64, f64), resize: bool, delta: (f64, f64)) -> (f64, f64, f64, f64) {
    let (x, y, w, h) = rect;
    if resize { (x, y, (w + delta.0).max(0.02), (h + delta.1).max(0.02)) } else { (x + delta.0, y + delta.1, w, h) }
}

/// The rectangle (x, y, w, h in page fractions) text of `size` points takes when it is put at `at`:
/// as Origin, its left end at the point and its first line centred on it (measured 2026-12-23).
pub fn text_rect(page: &LayoutPage, text: &str, size: u16, at: (f64, f64)) -> (f64, f64, f64, f64) {
    let (_, (w, h)) = argos_plot::layout_text_svg(text, size);
    let first = text.lines().next().unwrap_or_default();
    let (_, (_, first_h)) = argos_plot::layout_text_svg(first, size);
    // The box has a margin of 0.3 size round the letters.
    let pad = 0.3 * f64::from(size);
    (at.0 - pad / page.width_pt, at.1 - first_h / 2.0 / page.height_pt, w / page.width_pt, h / page.height_pt)
}

/// The size in points that a text, a table or a picture file (96 pixels to the inch) has by itself.
pub fn natural_size(project: &argos_core::Project, content: &LayoutContent) -> Option<(f64, f64)> {
    let shown = || argos_plot::layout_shown_text(project, content);
    Some(match content {
        LayoutContent::Text { size, .. } => argos_plot::layout_text_svg(&shown()?, *size).1,
        LayoutContent::Table { size, .. } => argos_plot::layout_table_svg(&shown()?, *size).1,
        LayoutContent::Image { picture } => (f64::from(picture.width_px) * 0.75, f64::from(picture.height_px) * 0.75),
        _ => return None,
    })
}

/// Where a text, a table or a picture goes with its top left corner at `at` (T823): a text as Origin puts it;
/// a table or a picture that is too large is made smaller to fit two thirds of the page. Anything else is
/// centred on the point, as Add Graph... and Add Worksheet... do for a click.
pub fn natural_rect(
    project: &argos_core::Project,
    page: &LayoutPage,
    content: &LayoutContent,
    at: (f64, f64),
) -> (f64, f64, f64, f64) {
    match (content, natural_size(project, content)) {
        (LayoutContent::Text { size, .. }, _) => {
            let shown = argos_plot::layout_shown_text(project, content).unwrap_or_default();
            text_rect(page, &shown, *size, at)
        }
        (_, Some(size_pt)) => page.picture_rect(at, size_pt),
        _ => page.click_rect(at, argos_plot::layout_item_aspect(project, content)),
    }
}

/// Where `content` goes for a click at `from`, or for a drag from `from` to `to`.
fn placed_rect(
    project: &argos_core::Project,
    page: &LayoutPage,
    content: &LayoutContent,
    from: (f64, f64),
    to: Option<(f64, f64)>,
) -> (f64, f64, f64, f64) {
    let aspect = argos_plot::layout_item_aspect(project, content);
    match (content, to) {
        // A text and a table have their own size.
        (LayoutContent::Text { .. } | LayoutContent::Table { .. }, _) | (_, None) => {
            natural_rect(project, page, content, from)
        }
        (_, Some(to)) => page.drag_rect(from, to, aspect),
    }
}

/// Layout > Export Page as Image (T237 slices 3 and 7): writes `layout` to `path` in the format of
/// its extension (`.png` when it has none; pictures at 300 dpi, or SVG/PDF drawings) and returns the
/// path written.
pub fn write_layout_image(
    project: &argos_core::Project,
    layout: WindowId,
    path: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    let mut path = path.to_path_buf();
    let ext = match path.extension().and_then(|e| e.to_str()) {
        Some(e) => e.to_ascii_lowercase(),
        None => {
            path.set_extension("png");
            "png".to_string()
        }
    };
    let bytes = argos_plot::render_layout_image(project, layout, &ext, 300.0).map_err(|e| e.to_string())?;
    std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
impl LayoutUi {
    /// The document revisions the pictures on the page were drawn at.
    pub fn picture_revisions(&self) -> Vec<u64> {
        self.pictures.values().map(|p| p.revision).collect()
    }

    /// The picture of item `k`: another one each time it is drawn.
    pub fn picture_of(&self, k: usize) -> Option<egui::TextureId> {
        self.pictures.iter().find(|((i, _), _)| *i == k).map(|(_, p)| p.texture.id())
    }
}

/// Where the page lies in `area`: the largest rectangle of the page's shape, centred.
pub fn page_rect(area: Rect, width_pt: f64, height_pt: f64) -> Rect {
    let aspect = (width_pt / height_pt.max(1.0)) as f32;
    let margin = 8.0;
    let (aw, ah) = ((area.width() - 2.0 * margin).max(1.0), (area.height() - 2.0 * margin).max(1.0));
    let (w, h) = if aw / ah > aspect { (ah * aspect, ah) } else { (aw, aw / aspect) };
    Rect::from_center_size(area.center(), vec2(w, h))
}

pub fn show(ui: &mut egui::Ui, doc: &Document, id: WindowId, state: &mut LayoutUi, actions: &mut Vec<Action>) {
    let Some(page) = doc.project().layout(id) else { return };
    if state.selected.is_some_and(|k| k >= page.items.len()) {
        state.selected = None;
    }
    if state.drag.is_some_and(|d| d.0 >= page.items.len()) {
        state.drag = None;
    }
    if state.placing.is_some() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        (state.placing, state.place_from) = (None, None);
    }
    let area = ui.available_rect_before_wrap();
    // The page takes the clicks and drags of its whole area (T237 slice 2).
    let response = ui.interact(area, ui.id().with(("layout_page", id.0)), egui::Sense::click_and_drag());
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 0.0, GROUND);
    let rect = page_rect(area, page.width_pt, page.height_pt);
    state.page_on_screen = Some(rect);
    let bg = page.background;
    painter.rect_filled(rect, 0.0, Color32::from_rgb(bg.r, bg.g, bg.b));
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0_f32, Color32::from_gray(96)), egui::StrokeKind::Outside);
    let ppp = ui.ctx().pixels_per_point();
    let screen = |(x, y, w, h): (f64, f64, f64, f64)| {
        Rect::from_min_size(
            Pos2::new(rect.left() + x as f32 * rect.width(), rect.top() + y as f32 * rect.height()),
            vec2(w as f32 * rect.width(), h as f32 * rect.height()),
        )
    };
    let shown = |k: usize, it: &argos_core::layout_page::LayoutItem| {
        let base = (it.x, it.y, it.w, it.h);
        match state.drag {
            Some((d, resize, delta)) if d == k => dragged(base, resize, delta),
            _ => base,
        }
    };
    // A picture file is read once: a photo takes a moment, and dragging draws the page many times.
    state.images.retain(|(p, _)| {
        page.items.iter().any(|i| matches!(&i.content, LayoutContent::Image { picture } if picture == p))
    });
    for (k, item) in page.items.iter().enumerate() {
        let r = screen(shown(k, item));
        if item.holder {
            paint_holder(&painter, r, &holder_name(doc.project(), &item.content));
            continue;
        }
        if let LayoutContent::Image { picture } = &item.content {
            let known = state.images.iter().position(|(p, _)| p == picture);
            let at = known.unwrap_or_else(|| {
                state.images.push((picture.clone(), picture_texture(ui.ctx(), picture)));
                state.images.len() - 1
            });
            match &state.images[at].1 {
                Some(tex) => {
                    painter.image(tex.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                }
                None => paint_holder(&painter, r, "This picture cannot be read"),
            }
            continue;
        }
        let content = (k, item.content.clone());
        let px = (r.width() * ppp).round().max(1.0) as u32;
        let py = (r.height() * ppp).round().max(1.0) as u32;
        let (_, _, sw, sh) = shown(k, item);
        let size_pt = (sw * page.width_pt, sh * page.height_pt);
        let size = (px, py, size_pt.0.to_bits(), size_pt.1.to_bits());
        let fresh =
            state.pictures.get_mut(&content).is_some_and(|p| p.size == size && p.from.current(&mut p.revision, doc));
        if !fresh {
            let most = ui.input(|i| i.max_texture_side).try_into().unwrap_or(u32::MAX);
            match argos_plot::render_layout_item_on_screen(doc.project(), &content.1, size_pt, (px, py), most) {
                None => {
                    // What the item showed is gone: an empty frame.
                    state.pictures.remove(&content);
                    painter.rect_stroke(r, 0.0, Stroke::new(1.0_f32, Color32::GRAY), egui::StrokeKind::Inside);
                    continue;
                }
                Some(Ok(raster)) => {
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [raster.width as usize, raster.height as usize],
                        &raster.rgba,
                    );
                    let name = format!("layout-{}-{k}", id.0);
                    let tex = ui.ctx().load_texture(name, image, TextureOptions::LINEAR);
                    let from = match &content.1 {
                        LayoutContent::Graph { graph } => DrawnFrom::graph(doc.project(), *graph),
                        LayoutContent::Sheet { book, .. } => DrawnFrom::window(doc.project(), *book),
                        // A text and a table can name worksheet cells (T823).
                        LayoutContent::Text { text, .. } => DrawnFrom::text(doc.project(), text, false),
                        LayoutContent::Table { text, .. } => DrawnFrom::text(doc.project(), text, true),
                        // Drawn from the item itself, which is the picture's key.
                        LayoutContent::Shape { .. } | LayoutContent::Image { .. } => DrawnFrom::nothing(doc.project()),
                    };
                    let picture = Picture { revision: doc.revision(), from, size, texture: tex };
                    state.pictures.insert(content.clone(), picture);
                }
                Some(Err(_)) => {}
            }
        }
        if let Some(p) = state.pictures.get(&content) {
            painter.image(p.texture.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
    }
    // The selection: a frame and the resize handle at the bottom right corner.
    if let Some(k) = state.selected
        && let Some(item) = page.items.get(k)
    {
        let r = screen(shown(k, item));
        let blue = Color32::from_rgb(0, 90, 200);
        painter.rect_stroke(r, 0.0, Stroke::new(1.0_f32, blue), egui::StrokeKind::Outside);
        painter.rect_filled(Rect::from_center_size(r.right_bottom(), vec2(HANDLE, HANDLE)), 0.0, blue);
    }
    let hit = |p: Pos2| {
        page.items.iter().enumerate().rev().find(|(_, it)| screen((it.x, it.y, it.w, it.h)).contains(p)).map(|(k, _)| k)
    };
    let fraction =
        |p: Pos2| (f64::from((p.x - rect.left()) / rect.width()), f64::from((p.y - rect.top()) / rect.height()));
    // Placing, moving and resizing are drags of the primary button only. A drag whose release was
    // never seen (the window lost the pointer) is forgotten.
    let released = response.drag_stopped_by(egui::PointerButton::Primary);
    if !released && !ui.input(|i| i.pointer.primary_down()) {
        (state.place_from, state.drag) = (None, None);
    }
    let started = response.drag_started_by(egui::PointerButton::Primary);
    if let Some(content) = state.placing.clone() {
        if response.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        if started && let Some(p) = ui.input(|i| i.pointer.press_origin()) {
            state.place_from = Some(fraction(p));
        }
        let pointer = response.interact_pointer_pos().map(fraction);
        let mut done = None;
        let mut click = None;
        if let (Some(from), Some(to)) = (state.place_from, pointer) {
            // A graph takes only the drag's width, so only that must be more than a click.
            let long = |d: f64, side: f32| d.abs() as f32 * side > CLICK_SLOP;
            let by_width = matches!(content, LayoutContent::Graph { .. } | LayoutContent::Image { .. });
            let dragged = long(to.0 - from.0, rect.width()) && (by_width || long(to.1 - from.1, rect.height()));
            if dragged {
                let outline = screen(placed_rect(doc.project(), page, &content, from, Some(to)));
                painter.rect_stroke(outline, 0.0, Stroke::new(1.0_f32, Color32::BLACK), egui::StrokeKind::Inside);
            }
            if released {
                state.place_from = None;
                if dragged {
                    done = Some(placed_rect(doc.project(), page, &content, from, Some(to)));
                } else {
                    click = Some(from);
                }
            }
        } else if response.clicked() {
            click = pointer;
        }
        // As in Origin, a click off the page places nothing.
        if let Some(at) = click
            && (0.0..=1.0).contains(&at.0)
            && (0.0..=1.0).contains(&at.1)
        {
            done = Some(placed_rect(doc.project(), page, &content, at, None));
        }
        if let Some(r) = done {
            (state.placing, state.place_from) = (None, None);
            state.selected = Some(page.items.len());
            actions.push(Action::LayoutPlace { layout: id, content, rect: r });
        }
        return;
    }
    // The right-click menus of the page and of the grey ground (Origin's lists). Those of the
    // objects were not measured, so a right-click on one opens nothing.
    if response.secondary_clicked()
        && let Some(p) = response.interact_pointer_pos()
    {
        state.menu_on = hit(p).is_none().then(|| rect.contains(p));
        state.menu_at = rect.contains(p).then(|| fraction(p));
        state.clip = state.menu_on.is_some() && layout_clip::has(&layout_clip::read(), doc.project());
    }
    if (response.clicked() || response.secondary_clicked())
        && let Some(p) = response.interact_pointer_pos().filter(|p| rect.contains(*p))
    {
        state.last_click = Some(fraction(p));
    }
    if let Some(on_page) = state.menu_on {
        let mut c = crate::graph_view::layout_context(id);
        c.layout.paste = state.clip;
        c.layout.link = layout_clip::link(doc.project());
        let menu_at = state.menu_at;
        response.context_menu(|ui| {
            let before = actions.len();
            crate::menus::show_context(ui, &crate::menus::layout_context_menu(on_page), &c, actions);
            for action in &mut actions[before..] {
                if let Action::LayoutText { index: None, at, .. }
                | Action::LayoutTable { index: None, at, .. }
                | Action::LayoutPaste { at, .. }
                | Action::LayoutPasteLink { at, .. }
                | Action::LayoutPickImage { at, .. } = action
                {
                    *at = menu_at;
                }
            }
        });
    }
    if response.clicked()
        && let Some(p) = response.interact_pointer_pos()
    {
        state.selected = hit(p);
    }
    // A double-click on text opens it for editing (T237 slice 8), on a drawn object its
    // properties (slice 11).
    if response.double_clicked()
        && let Some(p) = response.interact_pointer_pos()
        && let Some(k) = hit(p)
    {
        match page.items[k].content {
            LayoutContent::Text { .. } => actions.push(Action::LayoutText { layout: id, index: Some(k), at: None }),
            LayoutContent::Table { .. } => actions.push(Action::LayoutTable { layout: id, index: Some(k), at: None }),
            LayoutContent::Shape { .. } => actions.push(Action::LayoutShape { layout: id, index: k }),
            _ => {}
        }
    }
    if started && let Some(p) = ui.input(|i| i.pointer.press_origin()) {
        let on_handle = state.selected.and_then(|k| page.items.get(k).map(|it| (k, it))).and_then(|(k, it)| {
            let corner = screen((it.x, it.y, it.w, it.h)).right_bottom();
            (corner.distance(p) <= HANDLE).then_some(k)
        });
        match on_handle {
            Some(k) => state.drag = Some((k, true, (0.0, 0.0))),
            None => {
                state.selected = hit(p);
                state.drag = state.selected.map(|k| (k, false, (0.0, 0.0)));
            }
        }
    }
    if let Some((k, resize, delta)) = state.drag {
        let d = response.drag_delta();
        let delta = (delta.0 + f64::from(d.x / rect.width()), delta.1 + f64::from(d.y / rect.height()));
        state.drag = Some((k, resize, delta));
        if released {
            state.drag = None;
            if (delta.0 != 0.0 || delta.1 != 0.0)
                && let Some(it) = page.items.get(k)
            {
                let rect = dragged((it.x, it.y, it.w, it.h), resize, delta);
                actions.push(Action::LayoutSetItem { layout: id, index: k, rect, resize });
            }
        }
    }
    // Delete on the selected item is handled with the app's keys (`ArgosApp::shortcuts`).
}

/// A picture file as a texture, at most 2048 pixels wide and high; `None` when it cannot be read.
fn picture_texture(ctx: &egui::Context, picture: &LayoutPicture) -> Option<TextureHandle> {
    let most = ctx.input(|i| i.max_texture_side).min(2048) as f64;
    let (w, h) = (f64::from(picture.width_px.max(1)), f64::from(picture.height_px.max(1)));
    let k = (most / w.max(h)).min(1.0);
    let raster = argos_plot::layout_picture_raster(picture, (w * k).round() as u32, (h * k).round() as u32).ok()?;
    let image = egui::ColorImage::from_rgba_unmultiplied([raster.width as usize, raster.height as usize], &raster.rgba);
    // Drawn small, a picture without smaller copies of itself would shimmer.
    let options = TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR };
    Some(ctx.load_texture("layout-picture", image, options))
}

/// What a picture holder says it stands for.
fn holder_name(project: &argos_core::Project, content: &LayoutContent) -> String {
    let named = match content {
        LayoutContent::Graph { graph } => project.graph(*graph).map(|g| g.name.clone()),
        LayoutContent::Sheet { book, sheet } => {
            project.workbook(*book).and_then(|b| b.sheets.get(*sheet).map(|s| format!("[{}]{}", b.name, s.name)))
        }
        _ => None,
    };
    named.unwrap_or_else(|| "Picture".to_string())
}

/// Layout > Set Picture Holder (T823): a grey frame with crossed lines and the name of what it stands for.
fn paint_holder(painter: &egui::Painter, r: Rect, name: &str) {
    let line = Stroke::new(1.0_f32, Color32::from_gray(150));
    let painter = painter.with_clip_rect(r.expand(1.0).intersect(painter.clip_rect()));
    painter.rect_filled(r, 0.0, Color32::from_gray(238));
    painter.line_segment([r.left_top(), r.right_bottom()], line);
    painter.line_segment([r.right_top(), r.left_bottom()], line);
    painter.rect_stroke(r, 0.0, line, egui::StrokeKind::Inside);
    let text = painter.layout_no_wrap(name.to_string(), egui::FontId::proportional(12.0), Color32::from_gray(60));
    let at = Rect::from_center_size(r.center(), text.size());
    painter.rect_filled(at.expand(3.0), 0.0, Color32::from_gray(238));
    painter.galley(at.min, text, Color32::from_gray(60));
}

#[cfg(test)]
mod tests {
    use super::{dragged, page_rect};

    #[test]
    fn a_drag_moves_or_resizes_from_the_corner() {
        assert_eq!(dragged((0.1, 0.2, 0.3, 0.4), false, (0.05, -0.1)), (0.15000000000000002, 0.1, 0.3, 0.4));
        assert_eq!(dragged((0.1, 0.2, 0.3, 0.4), true, (0.1, 0.1)), (0.1, 0.2, 0.4, 0.5));
        assert_eq!(dragged((0.1, 0.2, 0.3, 0.4), true, (-1.0, -1.0)), (0.1, 0.2, 0.02, 0.02), "a smallest size");
    }
    use eframe::egui::{Pos2, Rect};

    #[test]
    fn the_page_keeps_its_shape_and_is_centred() {
        let area = Rect::from_min_max(Pos2::ZERO, Pos2::new(1000.0, 400.0));
        let r = page_rect(area, 792.0, 612.0);
        assert!((r.width() / r.height() - 792.0 / 612.0).abs() < 1e-4);
        assert!((r.center().x - 500.0).abs() < 1e-3 && (r.height() - 384.0).abs() < 1e-3);
    }
}
