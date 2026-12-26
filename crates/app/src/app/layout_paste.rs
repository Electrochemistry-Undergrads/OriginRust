//! Copy Page, Paste, Paste Link, Insert Images From Files and New Table on a layout page (T823, layout-page
//! spec).

use super::{ArgosApp, COPY_PAGE_SIZE_FACTOR};
use crate::actions::Action;
use crate::dialogs::table_editor::{TableEditor, TableTarget};
use crate::layout_clip::{self, ItemClip, Link, Mark, Pasted, Pixels};
use crate::menus::LayoutMenu;
use argos_core::WindowId;
use argos_core::graph::table_text;
use argos_core::layout_page::{LayoutContent, LayoutPicture};
use eframe::egui;

/// The letters of a pasted or new table, in points (Argos's choice; Origin's were not measured).
pub(super) const TABLE_SIZE: u16 = 12;
/// The resolution of the pictures that are copied.
const COPY_DPI: f64 = 300.0;

impl ArgosApp {
    /// What the menus of the active layout page can work on. Only the right-click menu reads the clipboard.
    pub(super) fn layout_menu(&self) -> LayoutMenu {
        let project = self.doc.project();
        let Some((id, page)) = self.active.and_then(|id| Some((id, project.layout(id)?))) else {
            return LayoutMenu::default();
        };
        let selected = self.layouts.get(&id).and_then(|s| s.selected);
        LayoutMenu { picture: page.picture_at_index(selected), ..Default::default() }
    }

    /// Ctrl+C, Ctrl+X, Ctrl+V and Ctrl+Alt+V on a layout page; the first three reach the program as events
    /// of their own.
    pub(super) fn layout_clipboard_keys(&mut self, ctx: &egui::Context, typing: bool, actions: &mut Vec<Action>) {
        let events = ctx.input(|i| i.events.clone());
        let (time, modifiers) = ctx.input(|i| (i.time, i.modifiers));
        self.paste_key.frame(time, modifiers);
        let mut missed = None;
        for event in &events {
            missed = self.paste_key.missed(time, event).or(missed);
        }
        let Some(layout) = self.active.filter(|id| self.doc.project().layout(*id).is_some()) else { return };
        // The keys belong to the Project Explorer while it has the keyboard, as they do for worksheets.
        if typing || self.panels.explorer.focus || self.dialog_open() || egui::Popup::is_any_open(ctx) {
            return;
        }
        let selected = self.layouts.get(&layout).and_then(|s| s.selected);
        let paste = |link| match link {
            true => Action::LayoutPasteLink { layout, at: None, transpose: false },
            false => Action::LayoutPaste { layout, at: None },
        };
        for event in &events {
            match (event, selected) {
                (egui::Event::Copy, Some(index)) => actions.push(Action::LayoutCopyItem { layout, index, cut: false }),
                (egui::Event::Cut, Some(index)) => actions.push(Action::LayoutCopyItem { layout, index, cut: true }),
                (egui::Event::Copy, None) => actions.push(Action::CopyPage(layout)),
                (egui::Event::Paste(_), _) => actions.push(paste(modifiers.alt)),
                _ => {}
            }
        }
        if let Some(link) = missed {
            actions.push(paste(link));
        }
    }

    /// Copy Page of a layout page: as of a graph page, a picture at 300 dpi of 40 % of its size.
    pub(super) fn copy_layout_page(&mut self, layout: WindowId, ctx: &egui::Context) {
        let project = self.doc.project();
        let Some(page) = project.layout(layout) else { return };
        let size_pt = (page.width_pt * COPY_PAGE_SIZE_FACTOR, page.height_pt * COPY_PAGE_SIZE_FACTOR);
        let copied = argos_plot::render_layout_raster(project, layout, COPY_DPI * COPY_PAGE_SIZE_FACTOR)
            .map_err(|e| e.to_string())
            .and_then(|r| {
                let emf = cfg!(windows).then(|| argos_plot::picture_emf(&r, size_pt));
                self.put_picture(&r, emf.as_deref(), ctx).map(|with_emf| (r, with_emf))
            });
        match copied {
            Ok((r, with_emf)) => {
                layout_clip::set_page(None);
                self.say_copied_page(&r, with_emf);
            }
            Err(e) => self.warn(format!("Could not copy the page: {e}")),
        }
    }

    /// Copies item `index`: the item itself for Paste on a layout page, and its text or its picture on the
    /// system's clipboard for other programs.
    pub(super) fn layout_copy_item(&mut self, layout: WindowId, index: usize, cut: bool, ctx: &egui::Context) {
        let project = self.doc.project();
        let Some((page, item)) = project.layout(layout).and_then(|l| Some((l, l.items.get(index)?))) else { return };
        let (content, size_pt) = (item.content.clone(), (item.w * page.width_pt, item.h * page.height_pt));
        let mark = if let Some(text) = argos_plot::layout_shown_text(project, &content) {
            let text = text.into_owned();
            #[cfg(test)]
            layout_clip::set_system(layout_clip::SystemClip { text: Some(text.clone()), picture: None });
            ctx.copy_text(text.clone());
            Mark::Text(text)
        } else {
            let width = (size_pt.0 * COPY_DPI / 72.0).round().clamp(1.0, 6000.0) as u32;
            let Some(picture) = argos_plot::render_layout_item(project, &content, size_pt, width) else {
                return self.warn("What the object showed is gone; there is nothing to copy");
            };
            // On white, as programs differ in what they show for transparent pixels.
            let copied = picture.map_err(|e| e.to_string()).and_then(|mut r| {
                for px in r.rgba.as_chunks_mut::<4>().0 {
                    let a = u32::from(px[3]);
                    for c in &mut px[..3] {
                        *c = ((u32::from(*c) * a + 255 * (255 - a) + 127) / 255) as u8;
                    }
                    px[3] = 255;
                }
                let emf = cfg!(windows).then(|| argos_plot::picture_emf(&r, size_pt));
                self.put_picture(&r, emf.as_deref(), ctx).map(|_| r)
            });
            match copied {
                Ok(r) => Mark::Picture(Pixels { width: r.width, height: r.height, rgba: r.rgba }),
                Err(_) => Mark::Nothing(layout_clip::read()),
            }
        };
        let reached = !matches!(mark, Mark::Nothing(_));
        layout_clip::set_item(ItemClip { content, size_pt, mark });
        if cut {
            if let Some(state) = self.layouts.get_mut(&layout) {
                state.selected = None;
            }
            self.doc.apply("Cut layout item", |p| {
                if let Some(l) = p.layout_mut(layout) {
                    l.items.remove(index);
                }
            });
        }
        let what = if cut { "Cut" } else { "Copied" };
        if reached {
            self.say(format!("{what} the object"));
        } else {
            self.warn(format!("{what} the object for layout pages; other programs cannot paste it"));
        }
    }

    /// Paste on a layout page: what the clipboard holds.
    pub(super) fn layout_paste(&mut self, layout: WindowId, at: Option<(f64, f64)>) {
        let pasted = match layout_clip::pasted(layout_clip::read(), self.doc.project()) {
            Ok(Some(pasted)) => pasted,
            Ok(None) => return self.warn(format!("Nothing to paste: {}", crate::menus::CLIPBOARD_EMPTY)),
            Err(e) => return self.warn(e),
        };
        let content = match pasted {
            Pasted::Item(item) => return self.put_on_page(layout, at, item.content, Some(item.size_pt), "Paste"),
            Pasted::Text(text) => LayoutContent::Text { text, size: crate::dialogs::layout_text::DEFAULT_SIZE },
            Pasted::Table(cells) => LayoutContent::Table { text: table_text(&cells), size: TABLE_SIZE },
            Pasted::Picture(p) => match argos_io::image_import::page_picture_of_pixels(p.width, p.height, p.rgba) {
                Ok(picture) => LayoutContent::Image { picture },
                Err(e) => return self.warn(e),
            },
        };
        self.put_on_page(layout, at, content, None, "Paste");
    }

    /// Paste Link on a layout page: the graph page last copied as a live picture, as Add Graph... puts it, or
    /// the worksheet cells last copied as a text or a table that follows them.
    pub(super) fn layout_paste_link(&mut self, layout: WindowId, at: Option<(f64, f64)>, transpose: bool) {
        let project = self.doc.project();
        let label = if transpose { "Paste Link Transpose" } else { "Paste Link" };
        match layout_clip::link(project) {
            None => self.warn(format!("Nothing to link to: {}", crate::menus::NOTHING_TO_LINK)),
            Some(Link::Graph(graph)) => {
                let content = LayoutContent::Graph { graph };
                let Some(page) = project.layout(layout) else { return };
                let at = at.or_else(|| self.layouts.get(&layout)?.last_click).unwrap_or((0.5, 0.5));
                let rect = page.click_rect(at, argos_plot::layout_item_aspect(project, &content));
                self.add_layout_item(layout, content, rect, label);
            }
            Some(Link::Cells) => match crate::cell_link_clip::links(project, transpose) {
                Err(e) => self.warn(e),
                Ok(cells) => {
                    let content = match cells.as_slice() {
                        [row] if row.len() == 1 && crate::cell_link_clip::shows_nothing(project, &row[0]) => {
                            return self.warn("The copied cell is empty: a text linked to it could not be seen");
                        }
                        [row] if row.len() == 1 => {
                            let size = crate::dialogs::layout_text::DEFAULT_SIZE;
                            LayoutContent::Text { text: row[0].clone(), size }
                        }
                        _ => LayoutContent::Table { text: table_text(&cells), size: TABLE_SIZE },
                    };
                    self.put_on_page(layout, at, content, None, label);
                    self.say(format!("Linked to {} cell(s)", cells.iter().map(Vec::len).sum::<usize>()));
                }
            },
        }
    }

    pub(super) fn layout_pick_image(&mut self, layout: WindowId, at: Option<(f64, f64)>, ctx: &egui::Context) {
        let picked = crate::file_dialog::FileDialog::new()
            .set_title("Insert Images From Files")
            .add_filter("Pictures", &argos_io::image_import::EXTENSIONS)
            .pick_file();
        let Some(path) = picked else { return };
        match std::fs::read(&path) {
            Ok(file) => self.apply(Action::LayoutInsertImage { layout, at, file }, ctx),
            Err(e) => self.warn(format!("{}: {e}", path.display())),
        }
    }

    /// Puts a picture file on the page with its top left corner at `at`; without a point it waits for a click.
    pub(super) fn layout_insert_image(&mut self, layout: WindowId, at: Option<(f64, f64)>, file: Vec<u8>) {
        let picture: LayoutPicture = match argos_io::image_import::page_picture(file) {
            Ok(picture) => picture,
            Err(e) => return self.warn(format!("The picture was not inserted: {e}")),
        };
        let content = LayoutContent::Image { picture };
        if at.is_some() {
            self.put_on_page(layout, at, content, None, "Insert Image");
        } else {
            self.layouts.entry(layout).or_default().placing = Some(content);
            self.say("Click on the page where the picture's top left corner goes, or drag its width");
        }
    }

    /// Puts `content` on the page with its top left corner (of a text, the left end of its first line) at `at`,
    /// or where the page was clicked last, or in the middle; as large as it is by itself unless `size_pt` says
    /// so. One undo step, and the new item is selected.
    fn put_on_page(
        &mut self,
        layout: WindowId,
        at: Option<(f64, f64)>,
        content: LayoutContent,
        size_pt: Option<(f64, f64)>,
        label: &str,
    ) {
        let project = self.doc.project();
        let Some(page) = project.layout(layout) else { return };
        let clicked = at.or_else(|| self.layouts.get(&layout)?.last_click);
        let place = |at| match size_pt {
            Some((w, h)) => (at, (w / page.width_pt, h / page.height_pt)),
            None => {
                let (x, y, w, h) = crate::layout_view::natural_rect(project, page, &content, at);
                ((x, y), (w, h))
            }
        };
        let ((mut x, mut y), (w, h)) = place(clicked.unwrap_or((0.0, 0.0)));
        if clicked.is_none() {
            (x, y) = (0.5 - w / 2.0, 0.5 - h / 2.0);
        }
        // Pasted twice at one place, the second copy would hide the first: it goes down and to the right. The
        // copies turn back at the edge they would cross, each direction by itself, so that they stay on the
        // page. After as many steps as there are objects the place is taken as it is.
        let (mut dx, mut dy) = (0.02, 0.02);
        for _ in 0..page.items.len() {
            if !page.items.iter().any(|i| (i.x - x).abs() < 1e-6 && (i.y - y).abs() < 1e-6) {
                break;
            }
            // Only at the edge the step points to: a text clicked near the top starts above the page and goes down.
            let turned = |at: f64, step: f64| {
                if (step > 0.0 && at + step >= 1.0) || (step < 0.0 && at + step < 0.0) { -step } else { step }
            };
            (dx, dy) = (turned(x, dx), turned(y, dy));
            (x, y) = (x + dx, y + dy);
        }
        self.add_layout_item(layout, content, (x, y, w, h), label);
    }

    fn add_layout_item(&mut self, layout: WindowId, content: LayoutContent, rect: (f64, f64, f64, f64), label: &str) {
        let mut index = None;
        self.doc.apply(label, |p| index = p.layout_mut(layout).map(|l| l.add_at(content, rect)));
        self.layouts.entry(layout).or_default().selected = index;
    }

    /// New Table... (`index` `None`) or a double-click on a table: its cells in a window.
    pub(super) fn open_layout_table(&mut self, layout: WindowId, index: Option<usize>, at: Option<(f64, f64)>) {
        let target = TableTarget::Layout { layout, index, at };
        self.table_editor = match index {
            None => Some(TableEditor::new_table(target)),
            Some(k) => self
                .doc
                .project()
                .layout(layout)
                .and_then(|l| l.items.get(k))
                .and_then(|i| if let LayoutContent::Table { text, .. } = &i.content { Some(text) } else { None })
                .map(|text| TableEditor::edit(target, split_cells(text))),
        };
    }

    /// OK in that window: a new table waits for a click unless `at` says where it goes; a changed one keeps
    /// its corner and the size of its letters.
    pub(super) fn set_layout_table(
        &mut self,
        layout: WindowId,
        index: Option<usize>,
        at: Option<(f64, f64)>,
        cells: &[Vec<String>],
        opened: &[Vec<String>],
    ) {
        let text = table_text(cells);
        let target = TableTarget::Layout { layout, index, at };
        let Some(k) = index else {
            let content = LayoutContent::Table { text, size: TABLE_SIZE };
            if at.is_some() {
                self.put_on_page(layout, at, content, None, "New table");
            } else {
                self.layouts.entry(layout).or_default().placing = Some(content);
                self.say("Click on the page where the table's top left corner goes");
            }
            return;
        };
        let done = self.doc.edit("Edit table", |p| {
            let gone = "the table is gone";
            let old = p.layout(layout).and_then(|l| l.items.get(k)).ok_or(gone)?.content.clone();
            let LayoutContent::Table { text: ref now, size } = old else { return Err(gone) };
            // Deleting an object or Undo can put another table at this index.
            if TableEditor::edit(target, split_cells(now)).cells != opened {
                return Err("the table was changed or removed; nothing was written");
            }
            let new = LayoutContent::Table { text, size };
            let size_of = |c: &LayoutContent| crate::layout_view::natural_size(p, c).ok_or(gone);
            let (before, after) = (size_of(&old)?, size_of(&new)?);
            let it = p.layout_mut(layout).and_then(|l| l.items.get_mut(k)).ok_or(gone)?;
            it.content = new;
            (it.w, it.h) = (it.w * after.0 / before.0, it.h * after.1 / before.1);
            Ok(())
        });
        if let Err(e) = done {
            self.warn(e);
        }
    }
}

/// The cells of a table item's text.
fn split_cells(text: &str) -> Vec<Vec<String>> {
    text.split('\n').map(|r| r.split('\t').map(str::to_string).collect()).collect()
}
