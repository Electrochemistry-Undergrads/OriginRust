//! The view transform of a graph window: zoom and scroll over the page (clean-room: behaviour only).
//!
//! Zoom 1 is Origin's 100 %: the whole page fits in the window. At a larger zoom the page is larger
//! than the window and `scroll` (the page point at the top left of the window's content area) says
//! which part shows. All of it is screen-only view state; the model and the export are untouched.

use eframe::egui::{Pos2, Rect, Vec2, vec2};

/// The grey border kept round the page at zoom 1, in UI points.
pub const MARGIN: f32 = 12.0;
/// The largest zoom: 3200 % (Origin went on doubling to 1600 %; its limit was not reached).
pub const MAX_ZOOM: f32 = 32.0;
/// The smallest zoom: 25 % (Origin's Zoom Out stopped there).
pub const MIN_ZOOM: f32 = 0.25;
/// The zoom factor of one Zoom In click and of Zoom Out (Origin: 100 % to 200 % and back, by halves
/// down to 25 %).
pub const CLICK_FACTOR: f32 = 2.0;
/// The Zoom-Panning tool's "+" and "-" (measured: 100 % to 125 % and to 85 %); Sheaf uses them for
/// one wheel notch with the tool too.
pub const PAN_ZOOM_IN: f32 = 1.25;
pub const PAN_ZOOM_OUT: f32 = 0.85;
/// The Zoom-Panning tool's arrow-key step, in page points (measured: about 2 px a press at 200 %).
pub const ARROW_STEP_PT: f32 = 2.0;
/// One wheel message scrolls a zoomed page by this part of the fitted page (measured: 29 px of a
/// 290 px page and 59 px of a 587 px page, at 200 % and at 400 %, whatever the delta).
pub const WHEEL_STEP: f32 = 0.1;
/// The largest side of the page raster, in pixels.
pub const MAX_RASTER_PX: f32 = 4096.0;

/// The zoom and scroll of one graph window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zoom {
    /// 1.0 = the whole page fits in the window.
    pub factor: f32,
    /// The page point (points from the page's top left) at the top left of the content area.
    pub scroll: Vec2,
}

impl Default for Zoom {
    fn default() -> Self {
        Zoom { factor: 1.0, scroll: Vec2::ZERO }
    }
}

/// Where the page is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// The page on screen.
    pub image: Rect,
    /// UI points per page point (fit scale times zoom).
    pub scale: f32,
    /// The scroll after clamping (zero up to zoom 1, where the page is centred).
    pub scroll: Vec2,
    /// The page at zoom 1 (fitted to the window), in UI points: Origin's scroll range above zoom 1
    /// is `(zoom - 1)` of it per axis, so the far edge of the page can come back as far as its
    /// fitted position and no further, and the scroll bar thumb is `1 / zoom` of its track.
    pub fit: Vec2,
    /// Whether the page is zoomed past 100 %: only then do the scroll bars show.
    pub zoomed: bool,
}

/// UI points per page point at zoom 1.
pub fn fit_scale(window: Rect, page: Vec2) -> f32 {
    ((window.width() - 2.0 * MARGIN) / page.x).min((window.height() - 2.0 * MARGIN) / page.y).max(0.05)
}

/// The part of the window the page is drawn in.
pub fn content(window: Rect) -> Rect {
    window.shrink(MARGIN)
}

/// The page rectangle for `zoom` in `window`. The scroll is clamped so that the page cannot be
/// scrolled away; an axis on which the page is smaller than the window is centred.
pub fn layout(window: Rect, page: Vec2, zoom: Zoom) -> Layout {
    let factor = zoom.factor.clamp(MIN_ZOOM, MAX_ZOOM);
    let fit_scale = fit_scale(window, page);
    let scale = fit_scale * factor;
    let content = content(window);
    let zoomed = factor > 1.0 + 1e-4;
    // Origin (measured, T65): the page fitted to the window sits flush at the top left (grey
    // beside or below it where the window's shape differs), a page below 100 % is centred in that
    // fitted box, and above 100 % the page scrolls back until its far edge is where the fitted
    // page's far edge was: `(zoom - 1) * fitted page` per axis, whichever side has spare room.
    let axis = |size: f32, fitted: f32, scroll: f32| -> (f32, f32) {
        if !zoomed {
            ((fitted - size) / 2.0, 0.0)
        } else {
            let scroll = scroll.clamp(0.0, (size - fitted) / scale);
            (-scroll * scale, scroll)
        }
    };
    let fit = page * fit_scale;
    let (ox, sx) = axis(page.x * scale, fit.x, zoom.scroll.x);
    let (oy, sy) = axis(page.y * scale, fit.y, zoom.scroll.y);
    let min = content.min + vec2(ox, oy);
    Layout { image: Rect::from_min_size(min, page * scale), scale, scroll: vec2(sx, sy), fit, zoomed }
}

/// The zoom with `factor` after the change, keeping the page point under `anchor` (a screen
/// position) where it is, as far as the scroll range allows.
pub fn zoom_about(window: Rect, page: Vec2, zoom: Zoom, factor: f32, anchor: Pos2) -> Zoom {
    let old = layout(window, page, zoom);
    let factor = factor.clamp(MIN_ZOOM, MAX_ZOOM);
    let scale = fit_scale(window, page) * factor;
    let under = (anchor - old.image.min) / old.scale;
    let min = anchor - under * scale;
    let scroll = (content(window).min - min) / scale;
    let new = Zoom { factor, scroll };
    Zoom { factor, scroll: layout(window, page, new).scroll }
}

/// The zoom with `factor` after the change, with the page point under `at` (a screen position)
/// moved to the middle of the window as far as the scroll range allows: Origin's Zoom In click
/// re-centres the view on the clicked point (measured at 200, 400, 800 and 1600 %).
pub fn centre_on(window: Rect, page: Vec2, zoom: Zoom, factor: f32, at: Pos2) -> Zoom {
    let old = layout(window, page, zoom);
    let point = (at - old.image.min) / old.scale;
    let factor = factor.clamp(MIN_ZOOM, MAX_ZOOM);
    let scale = fit_scale(window, page) * factor;
    let view = content(window).size() / scale;
    let scroll = point - view / 2.0;
    Zoom { factor, scroll: layout(window, page, Zoom { factor, scroll }).scroll }
}

/// The zoom after moving the view by `delta` UI points (a pan drag moves the page with the pointer).
pub fn pan(window: Rect, page: Vec2, zoom: Zoom, delta: Vec2) -> Zoom {
    let l = layout(window, page, zoom);
    let scroll = zoom.scroll - delta / l.scale;
    Zoom { factor: zoom.factor, scroll: layout(window, page, Zoom { scroll, ..zoom }).scroll }
}

/// The largest raster side: [`MAX_RASTER_PX`], or less where the graphics card takes smaller textures.
pub fn max_raster(max_texture_side: usize) -> f32 {
    MAX_RASTER_PX.min(max_texture_side as f32)
}

/// The raster scale (pixels per page point) for a page drawn at `ui_scale` UI points per page
/// point: capped so that neither side of the raster exceeds [`MAX_RASTER_PX`]. The texture is then
/// stretched over the page.
pub fn raster_scale(ui_scale: f32, pixels_per_point: f32, page: Vec2, max_texture_side: usize) -> f32 {
    let wanted = ui_scale * pixels_per_point;
    let cap = max_raster(max_texture_side) / page.x.max(page.y).max(1.0);
    wanted.min(cap)
}

/// The scroll bar thumb along a track: `(start, length)` in track points, for a view of `view`
/// page points out of `total`, scrolled to `scroll`.
pub fn thumb(track: f32, total: f32, view: f32, scroll: f32) -> (f32, f32) {
    let len = (track * view / total).clamp(20.0_f32.min(track), track);
    let max = (total - view).max(f32::EPSILON);
    (((track - len) * (scroll / max)).clamp(0.0, track - len), len)
}

/// The scroll for a thumb centred at `at` on a track (the inverse of [`thumb`]).
pub fn scroll_for_thumb(track: f32, total: f32, view: f32, at: f32) -> f32 {
    let (_, len) = thumb(track, total, view, 0.0);
    let free = (track - len).max(f32::EPSILON);
    ((at - len / 2.0) / free).clamp(0.0, 1.0) * (total - view).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    fn window() -> Rect {
        Rect::from_min_size(pos2(10.0, 20.0), vec2(800.0, 600.0))
    }
    fn page() -> Vec2 {
        vec2(504.0, 360.0)
    }

    #[test]
    fn zoom_one_fits_the_page_flush_at_the_top_left() {
        let l = layout(window(), page(), Zoom::default());
        assert!(window().contains_rect(l.image));
        assert!((l.image.min - content(window()).min).length() < 0.1);
        // below 100 % the page is centred in the fitted box
        let half = layout(window(), page(), Zoom { factor: 0.5, scroll: Vec2::ZERO });
        assert!((half.image.center() - (content(window()).min + l.fit / 2.0)).length() < 0.1);
        assert_eq!(l.scroll, Vec2::ZERO);
    }

    #[test]
    fn the_point_under_the_pointer_stays_there() {
        let anchor = pos2(400.0, 300.0);
        let z0 = Zoom::default();
        let l0 = layout(window(), page(), z0);
        let before = (anchor - l0.image.min) / l0.scale;
        let z1 = zoom_about(window(), page(), z0, 2.0, anchor);
        let l = layout(window(), page(), z1);
        let after = (anchor - l.image.min) / l.scale;
        assert!((before - after).length() < 0.01, "{before:?} {after:?}");
        assert!((l.scale / fit_scale(window(), page()) - 2.0).abs() < 1e-4);
    }

    #[test]
    fn the_scroll_range_is_zoom_minus_one_fitted_pages() {
        // Origin (measured): the page is anchored at the top left, scrolls back until its far
        // edge is where the fitted page's far edge was, and the thumb is 1/zoom of the track.
        let z = Zoom { factor: 4.0, scroll: vec2(-500.0, 9e6) };
        let l = layout(window(), page(), z);
        assert_eq!(l.scroll.x, 0.0);
        let fit = page() * fit_scale(window(), page());
        let c = content(window());
        assert!((l.image.min.x - c.min.x).abs() < 0.01, "flush at the left");
        assert!((l.fit - fit).length() < 0.01);
        assert!((l.scroll.y * l.scale - 3.0 * fit.y).abs() < 0.01, "3 fitted pages at 400 %");
        assert!((l.image.max.y - (c.min.y + fit.y)).abs() < 0.01);
        let far = layout(window(), page(), Zoom { factor: 2.0, scroll: vec2(0.0, 9e6) });
        assert!((far.image.max.y - (c.min.y + fit.y)).abs() < 0.01);
        assert!(far.image.max.y < c.max.y, "a grey strip below a page fitted by width");
        let (_, len) = thumb(400.0, l.image.height(), l.fit.y, 0.0);
        assert!((len - 100.0).abs() < 0.01, "the thumb is 1/4 of the track at 400 %: {len}");
        assert_eq!(zoom_about(window(), page(), Zoom::default(), 100.0, window().center()).factor, MAX_ZOOM);
        assert_eq!(zoom_about(window(), page(), Zoom::default(), 0.1, window().center()).factor, MIN_ZOOM);
    }

    #[test]
    fn zooming_out_to_one_recentres_the_page() {
        let z = zoom_about(window(), page(), Zoom::default(), 2.0, pos2(100.0, 100.0));
        let back = zoom_about(window(), page(), z, 1.0, window().center());
        assert_eq!(back.scroll, Vec2::ZERO);
    }

    #[test]
    fn a_zoom_in_click_centres_the_clicked_point() {
        let at = pos2(250.0, 200.0);
        let l0 = layout(window(), page(), Zoom::default());
        let point = (at - l0.image.min) / l0.scale;
        let z = centre_on(window(), page(), Zoom::default(), 2.0, at);
        let l = layout(window(), page(), z);
        let shown = l.image.min + point * l.scale;
        assert!((shown - content(window()).center()).length() < 0.5, "{shown:?}");
        // below 100 % the page is smaller than the window and stays centred
        let small = layout(window(), page(), Zoom { factor: 0.5, scroll: Vec2::ZERO });
        assert!((small.image.center() - (content(window()).min + l0.image.size() / 2.0)).length() < 0.1);
    }

    #[test]
    fn a_pan_moves_the_page_with_the_pointer() {
        let z = zoom_about(window(), page(), Zoom::default(), 4.0, window().center());
        let before = layout(window(), page(), z).image.min;
        let moved = layout(window(), page(), pan(window(), page(), z, vec2(-30.0, -20.0))).image.min;
        assert!((moved - before - vec2(-30.0, -20.0)).length() < 0.01);
    }

    #[test]
    fn the_raster_is_capped() {
        assert!((raster_scale(1.0, 2.0, page(), 8192) - 2.0).abs() < 1e-6);
        let s = raster_scale(30.0, 2.0, page(), 8192);
        assert!(page().x * s <= MAX_RASTER_PX + 0.01);
        let s = raster_scale(30.0, 2.0, page(), 2048);
        assert!(page().x * s <= 2048.01, "a smaller texture limit caps it further");
    }

    #[test]
    fn the_thumb_and_its_inverse_agree() {
        let (start, len) = thumb(400.0, 2000.0, 500.0, 750.0);
        assert!(len > 90.0 && len < 110.0);
        assert!((start - (400.0 - len) / 2.0).abs() < 0.01);
        let back = scroll_for_thumb(400.0, 2000.0, 500.0, start + len / 2.0);
        assert!((back - 750.0).abs() < 0.01);
    }
}
