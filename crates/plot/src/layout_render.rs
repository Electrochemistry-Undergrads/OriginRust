//! A layout page as one picture (T237 slice 3, layout-page spec): every graph or worksheet item is
//! rendered at the pixel size it takes on the page and laid, at its place, on a white page.

use crate::Rect;
use crate::fonts::SystemFonts;
use crate::scene::{LayerScene, Scene};
use crate::{PlotError, Raster, RasterOptions, raster};
use argos_core::layout_page::{LayoutContent, LayoutPicture, LayoutShape};
use argos_core::{Color, Project, WindowId};

/// The font of layout text (T237 slice 8).
const TEXT_FAMILY: &str = "Arial";

/// Layout text as an SVG document and its natural size in points (T237 slices 8 and 10): laid out
/// as a graph's free text label is, in Arial, black, at `size` points, so Origin's markup works
/// (`\b()`, `\i()`, `\u()`, `\+()`, `\-()`, `\f:Font()`, `\c()` ...) and lines are 1.3 sizes
/// apart; the box is the text's bounds with a margin of 0.3 size all round. `text` is the text as it
/// is shown (see [`layout_shown_text`]).
pub fn layout_text_svg(text: &str, size: u16) -> (String, (f64, f64)) {
    let (items, view) = text_items(text, size, false);
    items_svg(items, view)
}

/// A layout table (T823) as an SVG document and its natural size in points: drawn as a graph's table is,
/// in Arial, black, at `size` points. The rows of `text` are its lines and tabs part the cells.
pub fn layout_table_svg(text: &str, size: u16) -> (String, (f64, f64)) {
    let (items, view) = text_items(text, size, true);
    items_svg(items, view)
}

/// The text of a layout text or table with the worksheet cells it names replaced by their values (T823).
pub fn layout_shown_text<'a>(project: &Project, content: &'a LayoutContent) -> Option<std::borrow::Cow<'a, str>> {
    let table = matches!(content, LayoutContent::Table { .. });
    content.text().map(|text| project.resolve_label_links(text, table))
}

/// What is drawn of a text or table and the rectangle it takes.
fn text_items(text: &str, size: u16, table: bool) -> (Vec<crate::scene::Item>, Rect) {
    let s = f64::from(size.max(1));
    let font = argos_core::graph::Font::new(TEXT_FAMILY, s);
    let m = SystemFonts::shared();
    let mut items = Vec::new();
    if table {
        let label =
            argos_core::graph::TextLabel { table: true, ..argos_core::graph::TextLabel::new(text, 0.0, 0.0, font) };
        let r = crate::table::draw_table(&mut items, m, &label, Rect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 });
        // Room for the half of the outer lines' width that lies outside the grid.
        let pad = 0.25;
        return (items, Rect { x: r.x - pad, y: r.y - pad, w: r.w + 2.0 * pad, h: r.h + 2.0 * pad });
    }
    crate::text::place_label(&mut items, m, text, &font, (0.0, 0.0), 0.0, &|_| None);
    let bounds = items
        .iter()
        .filter_map(|it| crate::hit::item_bounds(it, m))
        .reduce(crate::hit::union)
        .unwrap_or(Rect { x: 0.0, y: -0.8 * s, w: s, h: s });
    let pad = 0.3 * s;
    let view = Rect { x: bounds.x - pad, y: bounds.y - pad, w: bounds.w.max(s) + 2.0 * pad, h: bounds.h + 2.0 * pad };
    (items, view)
}

fn items_svg(items: Vec<crate::scene::Item>, view: Rect) -> (String, (f64, f64)) {
    let scene = Scene {
        width: view.w,
        height: view.h,
        background: argos_core::Color::TRANSPARENT,
        layers: vec![LayerScene {
            clip: view,
            grid: Vec::new(),
            plots: Vec::new(),
            overlay: items,
            underlay_len: 0,
            data_on_top: false,
            objects: Vec::new(),
        }],
    };
    (crate::svg::write_svg_view(&scene, view, 1.0), (view.w, view.h))
}

/// A text or table as it is drawn in a box of `size_pt` points: stretched with the box when it was typed;
/// one that names worksheet cells can change its length at any time, so its box is given the shape of
/// `size_pt` with the text at the top left, which then is made smaller to fit and never stretched (T823).
/// Returns the SVG and the size of its view box in points.
fn text_in_box(project: &Project, content: &LayoutContent, size_pt: (f64, f64)) -> Option<(String, (f64, f64))> {
    let size = match content {
        LayoutContent::Text { size, .. } | LayoutContent::Table { size, .. } => *size,
        _ => return None,
    };
    let shown = layout_shown_text(project, content)?;
    let linked = content.text().is_some_and(|t| *t != *shown);
    let (items, mut view) = text_items(&shown, size, matches!(content, LayoutContent::Table { .. }));
    if linked {
        let shape = size_pt.0.max(0.1) / size_pt.1.max(0.1);
        (view.w, view.h) = (view.w.max(view.h * shape), view.h.max(view.w / shape));
    }
    Some(items_svg(items, view))
}

fn decode_picture(picture: &LayoutPicture) -> Result<image::DynamicImage, PlotError> {
    image::load_from_memory(&picture.file)
        .map_err(|e| PlotError::Image(format!("a picture on the layout page cannot be read: {e}")))
}

/// A picture file drawn `width` x `height` pixels large, stretched to that shape. Each pixel is the mean of
/// what it covers, so that a large photo stays smooth when it is drawn small.
pub fn layout_picture_raster(picture: &LayoutPicture, width: u32, height: u32) -> Result<Raster, PlotError> {
    let img = decode_picture(picture)?;
    let (width, height) = (width.max(1), height.max(1));
    let rgba = if (img.width(), img.height()) == (width, height) {
        img.into_rgba8()
    } else {
        img.resize_exact(width, height, image::imageops::FilterType::Triangle).into_rgba8()
    };
    Ok(Raster { width, height, rgba: rgba.into_raw() })
}

/// The picture file itself in an SVG document `size_pt` points large.
fn picture_svg(picture: &LayoutPicture, size_pt: (f64, f64)) -> String {
    let (w, h) = (size_pt.0.max(0.1), size_pt.1.max(0.1));
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}pt\" height=\"{h}pt\" viewBox=\"0 0 {w} {h}\">\
         <image x=\"0\" y=\"0\" width=\"{w}\" height=\"{h}\" preserveAspectRatio=\"none\" \
         href=\"data:{};base64,{}\"/></svg>\n",
        picture.media_type(),
        argos_core::worksheet::encode_base64(&picture.file)
    )
}

/// A drawn layout object as an SVG document `size_pt` points large (T237 slices 11 and 12): the
/// line is `width` tenths of a point and stays inside the box; a rectangle or an ellipse can be
/// filled; a line can end in a filled arrowhead (4 line widths long, at least 6 pt, 0.8 of that
/// wide), kept inside the box. `None` when `content` is not a drawn object.
pub fn layout_shape_svg(content: &LayoutContent, size_pt: (f64, f64)) -> Option<String> {
    let LayoutContent::Shape { shape, color, width, fill, arrow, dash, arrow_start } = content else { return None };
    let (w, h) = (size_pt.0.max(0.1), size_pt.1.max(0.1));
    let lw = f64::from((*width).max(1)) / 10.0;
    let paint = |c: &Color| format!("rgb({},{},{})\" {{}}-opacity=\"{}", c.r, c.g, c.b, f64::from(c.a) / 255.0);
    let stroke = paint(color).replace("{}", "stroke");
    // The dash lengths of graphs (T237): the same list as a graph's line, in points, rounded so that
    // the text stays short; a solid line adds nothing.
    let dash_attr = match crate::dash::lengths(*dash, lw) {
        lengths if lengths.is_empty() => String::new(),
        lengths => {
            let numbers: Vec<String> = lengths.iter().map(|v| format!("{}", (v * 1e4).round() / 1e4)).collect();
            format!(" stroke-dasharray=\"{}\"", numbers.join(" "))
        }
    };
    let stroke = format!("stroke=\"{stroke}\" stroke-width=\"{lw}\"{dash_attr}");
    let i = (lw / 2.0).min(w / 2.0).min(h / 2.0);
    let fill_attr = match fill {
        Some(f) if shape.closed() => format!("fill=\"{}\"", paint(f).replace("{}", "fill")),
        _ => "fill=\"none\"".to_string(),
    };
    let body = match shape {
        LayoutShape::Rectangle => format!(
            "<rect x=\"{i}\" y=\"{i}\" width=\"{}\" height=\"{}\" {fill_attr} {stroke}/>",
            w - 2.0 * i,
            h - 2.0 * i
        ),
        LayoutShape::Ellipse => format!(
            "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" {fill_attr} {stroke}/>",
            w / 2.0,
            h / 2.0,
            w / 2.0 - i,
            h / 2.0 - i
        ),
        LayoutShape::Line | LayoutShape::LineUp | LayoutShape::HLine | LayoutShape::VLine => {
            let ends = usize::from(*arrow) + usize::from(*arrow_start && !shape.closed());
            let head_len = if ends > 0 { (4.0 * lw).max(6.0) } else { 0.0 };
            // A diagonal line is pulled in from the corners so that its arrowheads fit the box.
            let m = if ends > 0 { (0.4 * head_len + lw / 2.0).min(w / 2.0).min(h / 2.0) } else { 0.0 };
            let (x1, y1, x2, y2) = match shape {
                LayoutShape::Line => (m, m, w - m, h - m),
                LayoutShape::LineUp => (m, h - m, w - m, m),
                LayoutShape::HLine => (0.0, h / 2.0, w, h / 2.0),
                _ => (w / 2.0, 0.0, w / 2.0, h),
            };
            let len = (x2 - x1).hypot(y2 - y1).max(1e-9);
            let (dx, dy) = ((x2 - x1) / len, (y2 - y1) / len);
            // Two heads share the line: each is at most half of it, so they do not cross, and each keeps its shape
            // (0.8 of its length wide). One head is only cut short by the line's length; it keeps the width it has
            // in a longer line, as the pages drawn before two heads were possible.
            let head = head_len.min(len / ends.max(1) as f64);
            let half = if ends == 2 { 0.4 * head } else { 0.4 * head_len };
            let start_head = *arrow_start && !shape.closed();
            let (sx, sy) = if start_head { (x1 + dx * head, y1 + dy * head) } else { (x1, y1) };
            let (bx, by) = if *arrow { (x2 - dx * head, y2 - dy * head) } else { (x2, y2) };
            let mut out = format!("<line x1=\"{sx}\" y1=\"{sy}\" x2=\"{bx}\" y2=\"{by}\" fill=\"none\" {stroke}/>");
            // A filled head with its tip at (tx, ty), pointing along (dx, dy): its base is `head` back.
            let tip = |out: &mut String, tx: f64, ty: f64, dx: f64, dy: f64| {
                let (bx, by) = (tx - dx * head, ty - dy * head);
                let (lx, ly, rx, ry) = (bx - dy * half, by + dx * half, bx + dy * half, by - dx * half);
                let _ = std::fmt::Write::write_fmt(
                    out,
                    format_args!(
                        "<polygon points=\"{tx},{ty} {lx},{ly} {rx},{ry}\" fill=\"{}\" stroke=\"none\"/>",
                        paint(color).replace("{}", "fill")
                    ),
                );
            };
            if *arrow {
                tip(&mut out, x2, y2, dx, dy);
            }
            if start_head {
                tip(&mut out, x1, y1, -dx, -dy);
            }
            out
        }
    };
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}pt\" height=\"{h}pt\" viewBox=\"0 0 {w} {h}\">{body}</svg>\n"
    ))
}

/// The picture of a layout item `pixel_width` pixels wide, the item taking `size_pt` points on the
/// page (drawn objects are drawn at that size, unstretched); `None` when what it shows is gone.
pub fn render_layout_item(
    project: &Project,
    content: &LayoutContent,
    size_pt: (f64, f64),
    pixel_width: u32,
) -> Option<Result<Raster, PlotError>> {
    let px = f64::from(pixel_width.max(1));
    match content {
        LayoutContent::Shape { .. } => {
            let svg = layout_shape_svg(content, size_pt)?;
            Some(raster::rasterise(&svg, px / size_pt.0.max(0.1), SystemFonts::shared()))
        }
        LayoutContent::Graph { graph } => {
            let g = project.graph(*graph)?;
            Some(crate::render_raster(project, *graph, px / g.page.width_pt.max(1.0)))
        }
        LayoutContent::Sheet { book, sheet } => {
            let ws = project.workbook(*book)?.sheets.get(*sheet)?;
            let svg = crate::sheet::layout_sheet_svg(ws, size_pt);
            Some(raster::rasterise(&svg, px / size_pt.0.max(0.1), SystemFonts::shared()))
        }
        LayoutContent::Text { .. } | LayoutContent::Table { .. } => {
            let (svg, (w, _)) = text_in_box(project, content, size_pt)?;
            Some(raster::rasterise(&svg, px / w.max(1.0), SystemFonts::shared()))
        }
        LayoutContent::Image { picture } => {
            let height = (px * size_pt.1 / size_pt.0.max(1e-9)).round().clamp(1.0, 32_000.0) as u32;
            Some(layout_picture_raster(picture, pixel_width, height))
        }
    }
}

/// The picture of a layout item for the screen: as large as its box, `pixels` wide and high, and neither side
/// over `max_side`, the largest texture of the graphics card (a long text or table has a box many pages high).
/// The screen stretches it over the box. A graph keeps the shape of its page.
pub fn render_layout_item_on_screen(
    project: &Project,
    content: &LayoutContent,
    size_pt: (f64, f64),
    pixels: (u32, u32),
    max_side: u32,
) -> Option<Result<Raster, PlotError>> {
    let (w, h) = (pixels.0.clamp(1, max_side), pixels.1.clamp(1, max_side));
    let svg = match content {
        LayoutContent::Shape { .. } => layout_shape_svg(content, size_pt)?,
        LayoutContent::Sheet { book, sheet } => {
            crate::sheet::layout_sheet_svg(project.workbook(*book)?.sheets.get(*sheet)?, size_pt)
        }
        LayoutContent::Text { .. } | LayoutContent::Table { .. } => text_in_box(project, content, size_pt)?.0,
        LayoutContent::Graph { graph } => {
            let page = &project.graph(*graph)?.page;
            let scale = (f64::from(w) / page.width_pt.max(1.0)).min(f64::from(max_side) / page.height_pt.max(1.0));
            return Some(crate::render_raster(project, *graph, scale));
        }
        LayoutContent::Image { picture } => return Some(layout_picture_raster(picture, w, h)),
    };
    Some(raster::rasterise_exact(&svg, w, h, SystemFonts::shared(), None))
}

/// The width / height a graph (or a picture, T823) keeps when it is added to a layout page; `None` for what Origin
/// gives a free rectangle (a worksheet, text, drawn objects) and a table or when the graph is gone.
pub fn layout_item_aspect(project: &Project, content: &LayoutContent) -> Option<f64> {
    match content {
        LayoutContent::Graph { graph } => {
            let g = project.graph(*graph)?;
            Some(g.page.width_pt / g.page.height_pt.max(1.0))
        }
        LayoutContent::Image { picture } => {
            Some(f64::from(picture.width_px.max(1)) / f64::from(picture.height_px.max(1)))
        }
        LayoutContent::Sheet { .. }
        | LayoutContent::Text { .. }
        | LayoutContent::Table { .. }
        | LayoutContent::Shape { .. } => None,
    }
}

/// The layout page `layout` as a raster at `dpi` dots per inch, on the page colour. An item whose graph or sheet is gone
/// is left blank. A picture stretched by a resize is drawn stretched (nearest pixel).
pub fn render_layout_raster(project: &Project, layout: WindowId, dpi: f64) -> Result<Raster, PlotError> {
    let page = project
        .layout(layout)
        .ok_or_else(|| PlotError::Image(format!("there is no layout page with id {}", layout.0)))?;
    if !(dpi.is_finite() && dpi > 0.0) {
        return Err(PlotError::Image("the resolution must be a positive number".into()));
    }
    let width = (page.width_pt * dpi / 72.0).round().max(1.0) as u32;
    let height = (page.height_pt * dpi / 72.0).round().max(1.0) as u32;
    let total = u64::from(width) * u64::from(height);
    if total > 400_000_000 {
        return Err(PlotError::Image(format!("a {width} x {height} pixel page is too large")));
    }
    let bg = page.background;
    let mut rgba = [bg.r, bg.g, bg.b, 255].repeat((width as usize) * (height as usize));
    for item in &page.items {
        let (x0, y0) = ((item.x * f64::from(width)).round() as i64, (item.y * f64::from(height)).round() as i64);
        let (iw, ih) = ((item.w * f64::from(width)).round() as i64, (item.h * f64::from(height)).round() as i64);
        if iw <= 0 || ih <= 0 {
            continue;
        }
        let size_pt = (item.w * page.width_pt, item.h * page.height_pt);
        let Some(pic) = render_layout_item(project, &item.content, size_pt, iw as u32) else { continue };
        let pic = pic?;
        if pic.width == 0 || pic.height == 0 {
            continue;
        }
        for dy in 0..ih {
            let py = y0 + dy;
            if py < 0 || py >= i64::from(height) {
                continue;
            }
            let sy = ((dy as f64 + 0.5) * f64::from(pic.height) / ih as f64) as usize;
            let sy = sy.min(pic.height as usize - 1);
            for dx in 0..iw {
                let px = x0 + dx;
                if px < 0 || px >= i64::from(width) {
                    continue;
                }
                let sx = ((dx as f64 + 0.5) * f64::from(pic.width) / iw as f64) as usize;
                let sx = sx.min(pic.width as usize - 1);
                let s = (sy * pic.width as usize + sx) * 4;
                let d = (py as usize * width as usize + px as usize) * 4;
                // Straight alpha over what is below.
                let a = f64::from(pic.rgba[s + 3]) / 255.0;
                for c in 0..3 {
                    let v = f64::from(pic.rgba[s + c]) * a + f64::from(rgba[d + c]) * (1.0 - a);
                    rgba[d + c] = v.round() as u8;
                }
                rgba[d + 3] = 255;
            }
        }
    }
    Ok(Raster { width, height, rgba })
}

/// The layout page encoded as `ext` (png, jpg, tif, bmp, ...) at `dpi`, with the graph exports'
/// default options.
pub fn render_layout_image(project: &Project, layout: WindowId, ext: &str, dpi: f64) -> Result<Vec<u8>, PlotError> {
    let ext = ext.to_ascii_lowercase();
    match ext.as_str() {
        "svg" => return Ok(render_layout_svg(project, layout)?.into_bytes()),
        "emf" => return render_layout_emf(project, layout, dpi),
        "pdf" => return raster::to_pdf(&render_layout_svg(project, layout)?, SystemFonts::shared()),
        _ => {}
    }
    if !raster::is_raster_ext(&ext) {
        return Err(PlotError::Image(format!(
            "a layout page is exported as png, jpg, tif, bmp, svg, pdf or emf, not .{ext}"
        )));
    }
    let r = render_layout_raster(project, layout, dpi)?;
    raster::encode_raster(&r, &ext, dpi, &RasterOptions::default())
}

/// The layout page as an Enhanced Metafile (T237 slice 9): the page picture at `dpi` as one bitmap
/// the size of the page, for printing on Windows and for EMF export.
pub fn render_layout_emf(project: &Project, layout: WindowId, dpi: f64) -> Result<Vec<u8>, PlotError> {
    let page = project
        .layout(layout)
        .ok_or_else(|| PlotError::Image(format!("there is no layout page with id {}", layout.0)))?;
    let r = render_layout_raster(project, layout, dpi)?;
    Ok(picture_emf(&r, (page.width_pt, page.height_pt)))
}

/// The picture `r` as an Enhanced Metafile `size_pt` points large (Copy Page of a layout page, T823).
pub fn picture_emf(r: &Raster, size_pt: (f64, f64)) -> Vec<u8> {
    crate::emf::write_emf_picture(size_pt.0, size_pt.1, r)
}

/// The vector picture of what a layout item shows; `None` when it is gone.
fn item_svg(project: &Project, content: &LayoutContent, size_pt: (f64, f64)) -> Option<Result<String, PlotError>> {
    match content {
        LayoutContent::Shape { .. } => layout_shape_svg(content, size_pt).map(Ok),
        LayoutContent::Graph { graph } => {
            project.graph(*graph)?;
            Some(crate::render_svg(project, *graph))
        }
        LayoutContent::Sheet { book, sheet } => {
            let ws = project.workbook(*book)?.sheets.get(*sheet)?;
            Some(Ok(crate::sheet::layout_sheet_svg(ws, size_pt)))
        }
        LayoutContent::Text { .. } | LayoutContent::Table { .. } => {
            text_in_box(project, content, size_pt).map(|(svg, _)| Ok(svg))
        }
        // The file goes into the SVG as it is, so it is read here to say when it cannot be.
        LayoutContent::Image { picture } => Some(decode_picture(picture).map(|_| picture_svg(picture, size_pt))),
    }
}

/// Makes the ids of a nested picture its own (`k` is the item's index), so two graphs' clip paths
/// do not meet.
fn own_ids(svg: &str, k: usize) -> String {
    svg.replace(" id=\"", &format!(" id=\"i{k}-"))
        .replace("url(#", &format!("url(#i{k}-"))
        .replace("href=\"#", &format!("href=\"#i{k}-"))
}

/// T237 slice 7: the layout page as an SVG document in points, on the page colour, with each item's
/// own SVG (the graph's or the worksheet image's) nested at its place and stretched to its rectangle.
/// An item whose graph or sheet is gone is left out.
pub fn render_layout_svg(project: &Project, layout: WindowId) -> Result<String, PlotError> {
    use std::fmt::Write as _;
    let page = project
        .layout(layout)
        .ok_or_else(|| PlotError::Image(format!("there is no layout page with id {}", layout.0)))?;
    let (w, h) = (page.width_pt, page.height_pt);
    let bg = page.background;
    let mut s = String::new();
    let _ = writeln!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}pt\" height=\"{h}pt\" viewBox=\"0 0 {w} {h}\">"
    );
    let _ =
        writeln!(s, "<rect x=\"0\" y=\"0\" width=\"{w}\" height=\"{h}\" fill=\"rgb({},{},{})\"/>", bg.r, bg.g, bg.b);
    for (k, item) in page.items.iter().enumerate() {
        let Some(inner) = item_svg(project, &item.content, (item.w * w, item.h * h)) else { continue };
        let inner = inner?;
        // The nested root: its viewBox kept, placed and sized on the page.
        let Some(open) = inner.find("<svg") else { continue };
        let Some(close) = inner[open..].find('>').map(|e| open + e) else { continue };
        let tag = &inner[open..close];
        let view = tag
            .find("viewBox=\"")
            .map(|v| v + "viewBox=\"".len())
            .and_then(|v| tag[v..].find('"').map(|e| &tag[v..v + e]))
            .unwrap_or("0 0 1 1");
        let _ = write!(
            s,
            "<svg x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" viewBox=\"{view}\" preserveAspectRatio=\"none\">",
            item.x * w,
            item.y * h,
            item.w * w,
            item.h * h
        );
        s.push_str(&own_ids(&inner[close + 1..], k));
        s.push('\n');
    }
    s.push_str("</svg>\n");
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use argos_core::graph::Dash;
    use argos_core::template::Template;
    use argos_core::{ColumnData, Designation};

    #[test]
    fn graph_pictures_land_at_their_places_on_a_white_page() {
        let mut p = Project::new();
        let book = p.add_workbook("d");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0, 2.0])).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 2.0, 1.0])).unwrap();
        let g = p.add_graph(Template::Line);
        p.add_plot(g, 0, y).unwrap();
        let id = p.add_layout();
        // The numbers below are for an 11 x 8.5 in page (the default is Origin's 768 x 576 pt).
        {
            let l = p.layout_mut(id).unwrap();
            (l.width_pt, l.height_pt) = (792.0, 612.0);
        }
        let grid = |x: f64, y: f64| (x, y, 0.44, 0.44);
        p.layout_mut(id).unwrap().add_at(LayoutContent::Graph { graph: g }, grid(0.04, 0.04));
        let r = render_layout_raster(&p, id, 36.0).unwrap();
        assert_eq!((r.width, r.height), (396, 306), "11 x 8.5 in at 36 dpi");
        let px = |x: u32, y: u32| {
            let k = ((y * r.width + x) * 4) as usize;
            [r.rgba[k], r.rgba[k + 1], r.rgba[k + 2]]
        };
        assert_eq!(px(r.width - 2, r.height - 2), [255, 255, 255], "the empty cell stays white");
        // Something other than white is drawn inside the first cell (axes, curve, text).
        let item = p.layout(id).unwrap().items[0].clone();
        let (x0, y0) = ((item.x * 396.0) as u32, (item.y * 306.0) as u32);
        let (x1, y1) = (((item.x + item.w) * 396.0) as u32, ((item.y + item.h) * 306.0) as u32);
        let inked =
            (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| px(x, y) != [255, 255, 255]).count();
        assert!(inked > 100, "the graph picture is drawn: {inked} inked pixels");
        let png = render_layout_image(&p, id, "PNG", 36.0).unwrap();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
        assert!(render_layout_image(&p, id, "eps", 36.0).is_err());
        let emf = render_layout_image(&p, id, "emf", 36.0).unwrap();
        assert_eq!(&emf[40..44], b" EMF", "an Enhanced Metafile");
        assert!(emf.len() > 396 * 306 * 3, "the page bitmap is in it");
        // The vector page: the graph's own SVG nested at its place, its ids made its own.
        let svg = String::from_utf8(render_layout_image(&p, id, "SVG", 36.0).unwrap()).unwrap();
        assert!(svg.starts_with("<svg xmlns") && svg.contains("width=\"792pt\""), "{}", &svg[..200]);
        assert_eq!(svg.matches("<svg").count(), 2, "the page and one graph");
        assert!(svg.contains("id=\"i0-clip0\"") && svg.contains("url(#i0-clip0)"));
        assert!(!svg.contains("url(#clip"), "no id left shared");
        let pdf = render_layout_image(&p, id, "pdf", 36.0).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        // A worksheet item is drawn in the second cell; a gone sheet stays blank.
        let sheet = |sheet| LayoutContent::Sheet { book, sheet };
        p.layout_mut(id).unwrap().add_at(sheet(0), grid(0.52, 0.04));
        p.layout_mut(id).unwrap().add_at(sheet(7), grid(0.04, 0.52));
        assert!(layout_item_aspect(&p, &sheet(0)).is_none(), "a worksheet takes any shape");
        let r = render_layout_raster(&p, id, 36.0).unwrap();
        let px = |x: u32, y: u32| {
            let k = ((y * r.width + x) * 4) as usize;
            [r.rgba[k], r.rgba[k + 1], r.rgba[k + 2]]
        };
        let ink = |it: &argos_core::layout_page::LayoutItem| {
            let (x0, y0) = ((it.x * 396.0) as u32, (it.y * 306.0) as u32);
            let (x1, y1) = (((it.x + it.w) * 396.0) as u32, ((it.y + it.h) * 306.0) as u32);
            (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| px(x, y) != [255, 255, 255]).count()
        };
        let items = p.layout(id).unwrap().items.clone();
        assert!(ink(&items[1]) > 20, "the sheet picture is drawn: {}", ink(&items[1]));
        assert_eq!(ink(&items[2]), 0, "a gone sheet stays blank");
        let svg = render_layout_svg(&p, id).unwrap();
        assert_eq!(svg.matches("<svg").count(), 3, "the page, the graph and the sheet; the gone sheet left out");
        assert!(svg.contains("url(#i0-clip0)"));
        // Text: drawn in its box, written as SVG text (escaped).
        let (_, size) = layout_text_svg("A < B", 24);
        let rect = (0.4, 0.04, size.0 / 792.0, size.1 / 612.0);
        p.layout_mut(id).unwrap().add_at(LayoutContent::Text { text: "A < B".into(), size: 24 }, rect);
        let r = render_layout_raster(&p, id, 72.0).unwrap();
        let t = p.layout(id).unwrap().items[3].clone();
        let (x0, y0) = ((t.x * 792.0) as u32, (t.y * 612.0) as u32);
        let (x1, y1) = (((t.x + t.w) * 792.0) as u32, ((t.y + t.h) * 612.0) as u32);
        let k = |x: u32, y: u32| ((y * r.width + x) * 4) as usize;
        let dark = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| r.rgba[k(x, y)] < 128).count();
        assert!(dark > 30, "the text is drawn: {dark} dark pixels");
        let svg = render_layout_svg(&p, id).unwrap();
        assert!(svg.contains("A &lt; B"), "escaped text");
        // Origin's markup: a bold run and a superscript, on two lines.
        let (rich, (w2, h2)) = layout_text_svg("\\b(Bold) x\\+(2)\nsecond line", 24);
        assert!(rich.contains("bold") && !rich.contains("\\b("), "the markup is read: {rich}");
        let (_, (w1, h1)) = layout_text_svg("Bold x2", 24);
        assert!(h2 > 1.8 * h1 - 0.6 * 24.0 && w2 > w1, "two lines are taller: {h1} {h2}");
        // A red rectangle: its frame is drawn inside its box, its middle stays the page colour.
        let k = p.layout_mut(id).unwrap().add_shape(LayoutShape::Rectangle, false);
        p.layout_mut(id).unwrap().items[k].content = LayoutContent::Shape {
            shape: LayoutShape::Rectangle,
            color: Color::RED,
            width: 40,
            fill: None,
            arrow: false,
            dash: Dash::Solid,
            arrow_start: false,
        };
        let r = render_layout_raster(&p, id, 72.0).unwrap();
        let at = |x: f64, y: f64| {
            let k = (((y as u32) * r.width + x as u32) * 4) as usize;
            [r.rgba[k], r.rgba[k + 1], r.rgba[k + 2]]
        };
        let (x0, y0) = (0.35 * 792.0, 0.4 * 612.0);
        assert_eq!(at(x0 + 1.5, 0.5 * 612.0), [255, 0, 0], "the left side of the frame");
        assert_eq!(at(0.5 * 792.0, 0.5 * 612.0), [255, 255, 255], "the inside is not filled");
        assert_eq!(at(x0 + 1.5, y0 - 2.0), [255, 255, 255], "nothing above the box");
        let svg = render_layout_svg(&p, id).unwrap();
        assert!(
            svg.contains(
                "<rect x=\"2\" y=\"2\" width=\"233.6\" height=\"118.4\" fill=\"none\" stroke=\"rgb(255,0,0)\""
            ),
            "{svg}"
        );
        // A fill paints the inside; a horizontal arrow ends in a filled head at the right end.
        p.layout_mut(id).unwrap().items[k].content = LayoutContent::Shape {
            shape: LayoutShape::Rectangle,
            color: Color::RED,
            width: 40,
            fill: Some(Color::BLUE),
            arrow: false,
            dash: Dash::Solid,
            arrow_start: false,
        };
        let r = render_layout_raster(&p, id, 72.0).unwrap();
        let k2 = (((306u32) * r.width + 396) * 4) as usize;
        assert_eq!(&r.rgba[k2..k2 + 3], &[0, 0, 255], "the inside is filled");
        let arrow = LayoutContent::Shape {
            shape: LayoutShape::HLine,
            color: Color::BLACK,
            width: 10,
            fill: None,
            arrow: true,
            dash: Dash::Solid,
            arrow_start: false,
        };
        let svg = layout_shape_svg(&arrow, (100.0, 20.0)).unwrap();
        assert!(svg.contains("<line x1=\"0\" y1=\"10\" x2=\"94\" y2=\"10\""), "the line stops at the head: {svg}");
        assert!(svg.contains("<polygon points=\"100,10 94,12.4 94,7.6\""), "{svg}");
        assert!(layout_shape_svg(&LayoutContent::Text { text: "x".into(), size: 9 }, (1.0, 1.0)).is_none());
    }

    /// T237 layout dashes and start arrowheads: the graph's dash lengths, and a head at each end of a line.
    #[test]
    fn a_drawn_layout_line_has_dashes_and_a_head_at_each_end() {
        let line = |arrow: bool, arrow_start: bool, dash: Dash| LayoutContent::Shape {
            shape: LayoutShape::HLine,
            color: Color::BLACK,
            width: 10,
            fill: None,
            arrow,
            dash,
            arrow_start,
        };
        // Both heads: 6 pt long (4 line widths, at least 6), the line between them, none crossing.
        let both = layout_shape_svg(&line(true, true, Dash::Solid), (100.0, 20.0)).unwrap();
        assert!(both.contains("<line x1=\"6\" y1=\"10\" x2=\"94\" y2=\"10\""), "{both}");
        assert!(both.contains("<polygon points=\"100,10 94,12.4 94,7.6\""), "{both}");
        assert!(both.contains("<polygon points=\"0,10 6,7.6 6,12.4\""), "{both}");
        // One head on a line shorter than the head (4 pt in a box 4 pt wide): it keeps the width of a head 6 pt long,
        // as a page saved before the start head drew it.
        let one = layout_shape_svg(&line(true, false, Dash::Solid), (4.0, 20.0)).unwrap();
        assert!(one.contains("<polygon points=\"4,10 0,12.4 0,7.6\""), "{one}");
        // A box 8 pt wide: each head is 4 pt long, they meet and do not cross.
        let short = layout_shape_svg(&line(true, true, Dash::Solid), (8.0, 20.0)).unwrap();
        assert!(short.contains("<line x1=\"4\" y1=\"10\" x2=\"4\" y2=\"10\""), "{short}");
        assert!(short.contains("<polygon points=\"8,10 4,11.6 4,8.4\""), "{short}");
        assert!(short.contains("<polygon points=\"0,10 4,8.4 4,11.6\""), "{short}");
        // A rectangle 4 pt wide: the dash pattern 5.1 and 4.9 line widths, times 4.
        let rect = LayoutContent::Shape {
            shape: LayoutShape::Rectangle,
            color: Color::BLACK,
            width: 40,
            fill: None,
            arrow: false,
            dash: Dash::Dash,
            arrow_start: false,
        };
        let dashed = layout_shape_svg(&rect, (100.0, 50.0)).unwrap();
        assert!(dashed.contains("stroke-dasharray=\"20.4 19.6\""), "{dashed}");
        let solid = LayoutContent::Shape {
            shape: LayoutShape::Rectangle,
            color: Color::BLACK,
            width: 40,
            fill: None,
            arrow: false,
            dash: Dash::Solid,
            arrow_start: false,
        };
        let solid = layout_shape_svg(&solid, (100.0, 50.0)).unwrap();
        assert!(!solid.contains("dasharray"), "{solid}");
        // The same lines, 4 pt wide and drawn on the page: a dashed one has white gaps, a solid one none.
        let mut p = Project::new();
        let id = p.add_layout();
        (p.layout_mut(id).unwrap().width_pt, p.layout_mut(id).unwrap().height_pt) = (792.0, 612.0);
        for (k, dash) in [(0usize, Dash::Solid), (1, Dash::Dash)] {
            let content = LayoutContent::Shape {
                shape: LayoutShape::HLine,
                color: Color::BLACK,
                width: 40,
                fill: None,
                arrow: false,
                dash,
                arrow_start: false,
            };
            p.layout_mut(id).unwrap().add_at(content, (0.1, 0.2 + 0.3 * k as f64, 0.8, 0.1));
        }
        let r = render_layout_raster(&p, id, 72.0).unwrap();
        let dark_and_light = |k: usize| {
            let y = ((0.2 + 0.3 * k as f64) * 612.0 + 30.6) as u32;
            let xs = (0.1 * 792.0) as u32 + 10..(0.9 * 792.0) as u32 - 10;
            let dark: Vec<bool> = xs.map(|x| pixel(&r, f64::from(x), f64::from(y))[0] < 128).collect();
            (dark.iter().any(|d| *d), dark.iter().any(|d| !*d))
        };
        assert_eq!(dark_and_light(0), (true, false), "a solid line is all dark");
        assert_eq!(dark_and_light(1), (true, true), "a dashed line has gaps");
    }

    /// A picture file of `w` x `h` pixels, the left half red and the right half blue.
    fn two_colours(w: u32, h: u32, format: image::ImageFormat) -> LayoutPicture {
        let img = image::RgbImage::from_fn(w, h, |x, _| image::Rgb(if x < w / 2 { [255, 0, 0] } else { [0, 0, 255] }));
        let mut file = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut file), format).unwrap();
        LayoutPicture { file: std::sync::Arc::new(file), width_px: w, height_px: h }
    }

    fn pixel(r: &Raster, x: f64, y: f64) -> [u8; 3] {
        let k = ((y as u32 * r.width + x as u32) * 4) as usize;
        [r.rgba[k], r.rgba[k + 1], r.rgba[k + 2]]
    }

    /// T823: a picture is drawn into every kind of export, stretched to its box; a picture holder is only
    /// for the screen.
    #[test]
    fn a_picture_file_is_drawn_in_every_export() {
        for format in [image::ImageFormat::Png, image::ImageFormat::Jpeg] {
            let mut p = Project::new();
            let id = p.add_layout();
            let picture = two_colours(80, 40, format);
            let content = LayoutContent::Image { picture: picture.clone() };
            assert_eq!(layout_item_aspect(&p, &content), Some(2.0));
            let page = p.layout_mut(id).unwrap();
            page.add_at(content, (0.25, 0.25, 0.5, 0.25));
            page.items[0].holder = true;
            let red = |c: [u8; 3]| c[0] > 230 && c[1] < 40 && c[2] < 40;
            let blue = |c: [u8; 3]| c[2] > 230 && c[0] < 40 && c[1] < 40;
            // 768 x 576 pixels: the picture is at (192, 144), 384 x 144.
            let r = render_layout_raster(&p, id, 72.0).unwrap();
            assert!(red(pixel(&r, 200.0, 150.0)) && red(pixel(&r, 200.0, 282.0)), "{:?}", pixel(&r, 200.0, 150.0));
            assert!(blue(pixel(&r, 570.0, 150.0)) && blue(pixel(&r, 570.0, 282.0)));
            assert_eq!(pixel(&r, 200.0, 140.0), [255; 3], "nothing above it");
            assert_eq!(pixel(&r, 200.0, 292.0), [255; 3], "nothing below it");
            // The vector page holds the file itself, and draws the same.
            let svg = render_layout_svg(&p, id).unwrap();
            let file = argos_core::worksheet::encode_base64(&picture.file);
            assert!(svg.contains(&format!("data:{};base64,{file}", picture.media_type())));
            let drawn = raster::rasterise(&svg, 1.0, SystemFonts::shared()).unwrap();
            assert!(red(pixel(&drawn, 200.0, 150.0)) && blue(pixel(&drawn, 570.0, 282.0)), "the SVG draws it");
            let empty = {
                let mut p = p.clone();
                p.layout_mut(id).unwrap().items.clear();
                render_layout_image(&p, id, "pdf", 72.0).unwrap()
            };
            let pdf = render_layout_image(&p, id, "pdf", 72.0).unwrap();
            let has = |pdf: &[u8]| pdf.windows(9).any(|w| w == b"/Width 80");
            assert!(has(&pdf) && !has(&empty), "the PDF has the picture");
            assert_eq!(&render_layout_image(&p, id, "emf", 36.0).unwrap()[40..44], b" EMF");
        }
        // A damaged file gives an error and no panic, in every export.
        let cut = two_colours(80, 40, image::ImageFormat::Png).file[..60].to_vec();
        for file in [vec![1, 2, 3], vec![0xff, 0xd8, 1], cut] {
            let bad = LayoutPicture { file: std::sync::Arc::new(file), width_px: 5, height_px: 5 };
            assert!(layout_picture_raster(&bad, 10, 10).is_err());
            let mut p = Project::new();
            let id = p.add_layout();
            p.layout_mut(id).unwrap().add_at(LayoutContent::Image { picture: bad }, (0.1, 0.1, 0.5, 0.5));
            for ext in ["png", "emf", "svg", "pdf"] {
                let e = render_layout_image(&p, id, ext, 36.0).unwrap_err().to_string();
                assert!(e.contains("a picture on the layout page cannot be read"), "{ext}: {e}");
            }
        }
    }

    /// Fine black and white stripes drawn small become grey, not a pattern of stripes.
    #[test]
    fn a_large_picture_drawn_small_is_averaged() {
        let img = image::RgbImage::from_fn(640, 64, |x, _| image::Rgb([if x % 2 == 0 { 0 } else { 255 }; 3]));
        let mut file = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut file), image::ImageFormat::Png).unwrap();
        let picture = LayoutPicture { file: std::sync::Arc::new(file), width_px: 640, height_px: 64 };
        let r = layout_picture_raster(&picture, 37, 4).unwrap();
        assert!(r.rgba.chunks(4).all(|p| (110..=145).contains(&p[0])), "{:?}", &r.rgba[..16]);
    }

    /// T823: a table is a grid with its cells' text; a text or table that names worksheet cells shows
    /// their values, made smaller when they grow, never stretched.
    #[test]
    fn a_table_and_linked_cells_are_drawn() {
        let mut p = Project::new();
        let book = p.add_workbook("d");
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.5, 2.5])).unwrap();
        let link = p.label_link(y, 1).unwrap();
        let (svg, (w, h)) = layout_table_svg("a\tb\nc\td", 10);
        // Two columns of at least 2.5 sizes and a margin of 0.4 on each side, two rows of 1.6 sizes.
        assert!((w - 66.5).abs() < 0.01 && (h - 32.5).abs() < 0.01, "{w} x {h}");
        assert!(svg.contains(">a</text>") && svg.contains(">d</text>"), "{svg}");
        let table = LayoutContent::Table { text: format!("x\t{link}"), size: 10 };
        assert_eq!(layout_shown_text(&p, &table).unwrap(), "x\t2.5");
        let svg = item_svg(&p, &table, (66.5, 16.5)).unwrap().unwrap();
        assert!(svg.contains(">2.5</text>"), "{svg}");
        // The same box when the cell's text is longer: the view box keeps the box's shape.
        let shape = |svg: &str| {
            let v = svg.split("viewBox=\"").nth(1).unwrap().split('"').next().unwrap();
            let v: Vec<f64> = v.split(' ').map(|n| n.parse().unwrap()).collect();
            (v[2] / v[3], v[2])
        };
        let (before, short) = shape(&svg);
        assert!((before - 66.5 / 16.5).abs() < 0.01, "{before}");
        let long = LayoutContent::Text { text: format!("{link} {link} {link} {link}"), size: 10 };
        let (after, wide) = shape(&item_svg(&p, &long, (20.0, 16.5)).unwrap().unwrap());
        assert!((after - 20.0 / 16.5).abs() < 0.01 && wide > short, "{after}");
        // Typed text still takes the shape of its box.
        let typed = LayoutContent::Text { text: "2.5 2.5 2.5".into(), size: 10 };
        let (after, _) = shape(&item_svg(&p, &typed, (20.0, 16.5)).unwrap().unwrap());
        assert!((after - 20.0 / 16.5).abs() > 0.5, "stretched: {after}");
    }
}
