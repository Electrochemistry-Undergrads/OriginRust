//! Insert Images From Files... on a graph page and a data cell (T202, T216, T823). Every picture file goes through
//! `argos_io::image_import`, the same reading as on a layout page; a graph page and a cell keep PNG.

use super::ArgosApp;
use super::layout_paste::{free_corner, step_corner};
use crate::actions::Action;
use argos_core::shape::{Picture, Shape};
use argos_core::{ColumnId, WindowId};
use eframe::egui;
use std::path::PathBuf;

/// The distance in points between two pictures of one choice on a graph page: each lies this much further right
/// and down than the one before, so that they do not cover each other fully (`step_corner` turns it at the edge).
const GRAPH_STEP_PT: f64 = 18.0;

impl ArgosApp {
    /// A data cell's Insert Images from Files...: the file picker. A cell keeps one picture.
    pub(super) fn pick_cell_image(&mut self, column: ColumnId, row: usize, ctx: &egui::Context) {
        let picked = crate::file_dialog::pictures().set_title("Insert Images from Files").pick_file();
        if let Some(path) = picked {
            self.insert_cell_image(column, row, &[path], ctx);
        }
    }

    /// Puts the first picture of the chosen files in the cell, as PNG; the others are not used. A file that cannot be
    /// read or is no picture is named in a message.
    pub(super) fn insert_cell_image(&mut self, column: ColumnId, row: usize, paths: &[PathBuf], ctx: &egui::Context) {
        let (pictures, failed) = argos_io::image_import::read_files(paths, argos_io::image_import::png_picture);
        if let Some(message) = failed {
            self.warn(message);
        }
        if let Some(picture) = pictures.into_iter().next() {
            self.apply(Action::SetCellImage { column, row, png: Some(picture.file) }, ctx);
        }
    }

    /// The graph page's Insert Images From Files...: the file picker, several files at once (T823).
    pub(super) fn pick_graph_images(&mut self, graph: WindowId, layer: usize, page: (f64, f64), ctx: &egui::Context) {
        let picked = crate::file_dialog::pictures().set_title("Insert Images From Files").pick_files();
        if let Some(paths) = picked {
            self.insert_graph_images(graph, layer, page, &paths, ctx);
        }
    }

    /// Reads the chosen files and puts them on the page, all in one undo step. A file that cannot be read or is no
    /// picture is named in one message; the others are still inserted.
    pub(super) fn insert_graph_images(
        &mut self,
        graph: WindowId,
        layer: usize,
        page: (f64, f64),
        paths: &[PathBuf],
        ctx: &egui::Context,
    ) {
        let (pictures, failed) = argos_io::image_import::read_files(paths, argos_io::image_import::png_picture);
        if let Some(message) = failed {
            self.warn(message);
        }
        if pictures.is_empty() {
            return;
        }
        let pictures = pictures
            .into_iter()
            .map(|p| Picture { png: p.file, width_px: p.width_px, height_px: p.height_px })
            .collect();
        self.apply(Action::InsertGraphImage { graph, layer, page, pictures }, ctx);
    }

    /// Makes the picture objects of one choice, the first with its corner at `page`, and puts them on the layer.
    pub(super) fn put_graph_pictures(
        &mut self,
        graph: WindowId,
        layer: usize,
        page: (f64, f64),
        pictures: Vec<Picture>,
    ) {
        let placed: Vec<Shape> = match self.doc.project().graph(graph) {
            Some(g) => {
                // Each next picture steps from the one before, turning back at the page's edge and off the corners
                // already taken, so that the copies stay on the page and do not cover each other fully.
                let bounds = (g.page.width_pt, g.page.height_pt);
                let mut taken = Vec::with_capacity(pictures.len());
                let mut step = (GRAPH_STEP_PT, GRAPH_STEP_PT);
                let mut corner = page;
                let mut placed = Vec::with_capacity(pictures.len());
                for (i, picture) in pictures.into_iter().enumerate() {
                    if i > 0 {
                        corner = step_corner(corner, &mut step, bounds);
                    }
                    corner = free_corner(&taken, corner, &mut step, bounds);
                    taken.push(corner);
                    placed.extend(crate::shape_clip::picture_at(g, layer, corner, picture));
                }
                placed
            }
            None => return,
        };
        if placed.is_empty() {
            return;
        }
        let label = if placed.len() == 1 { "Insert Image" } else { "Insert Images" };
        self.doc.apply(label, |p| {
            if let Some(l) = p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)) {
                l.shapes.extend(placed);
            }
        });
    }
}
