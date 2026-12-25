//! What Paste and Paste Link put on a layout page (T823, layout-page spec, "Paste").
//!
//! Paste takes what the system's clipboard holds: a text, a table (text with tabs, as a worksheet copies
//! it) or a picture. An object copied on a layout page (Ctrl+C) is kept here as well, with its size, and
//! its picture or text goes on the system's clipboard; Paste puts the object itself for as long as the
//! clipboard still holds that picture or text, so that whatever was copied last is what is pasted.
//!
//! Paste Link needs no clipboard: it links to the graph page or the worksheet cells last copied.

use argos_core::layout_page::LayoutContent;
use argos_core::{Project, WindowId};
use std::cell::RefCell;

/// The most characters of a text that is pasted: a page holds a few thousand.
pub const MAX_TEXT: usize = 20_000;

/// Pixels in straight RGBA, 8 bits each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// What the system's clipboard holds. A picture is read only when there is no text but blanks: programs that
/// copy a table or formatted text often put a picture of it beside the text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SystemClip {
    pub text: Option<String>,
    pub picture: Option<Pixels>,
}

impl SystemClip {
    #[cfg(not(test))]
    fn from(clipboard: &mut arboard::Clipboard) -> Self {
        let text = clipboard.get_text().ok().map(|t| t.replace("\r\n", "\n"));
        let words = text.as_deref().is_some_and(|t| !t.trim().is_empty());
        let picture = if words { None } else { clipboard.get_image().ok() };
        let picture = picture.map(|p| Pixels {
            width: u32::try_from(p.width).unwrap_or(0),
            height: u32::try_from(p.height).unwrap_or(0),
            rgba: p.bytes.into_owned(),
        });
        SystemClip { text, picture: picture.filter(|p| p.width > 0 && p.height > 0) }
    }
}

impl SystemClip {
    /// The text Paste puts on a page as a text or a table: one of blanks only is none. An object copied on a
    /// page is compared with the text as it is, since the cells of an empty table are blanks only.
    fn plain_text(&self) -> Option<&str> {
        self.text.as_deref().filter(|t| !t.trim().is_empty())
    }

    /// Whether the clipboard still holds what `then` did.
    fn same(&self, then: &SystemClip) -> bool {
        self.text == then.text
            && match (&self.picture, &then.picture) {
                (Some(a), Some(b)) => same_picture(a, b),
                (a, b) => a.is_none() && b.is_none(),
            }
    }
}

/// What an object copied on a layout page left on the system's clipboard.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    Text(String),
    Picture(Pixels),
    /// The object could not be put on the clipboard: what that held then.
    Nothing(SystemClip),
}

/// An object copied on a layout page, with its size in points.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemClip {
    pub content: LayoutContent,
    pub size_pt: (f64, f64),
    pub mark: Mark,
}

/// What Paste puts on the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Pasted {
    Item(ItemClip),
    Text(String),
    /// Rows of cells.
    Table(Vec<Vec<String>>),
    Picture(Pixels),
}

/// What Paste Link links to.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Link {
    Graph(WindowId),
    Cells,
}

thread_local! {
    static ITEM: RefCell<Option<ItemClip>> = const { RefCell::new(None) };
    static PAGE: RefCell<Option<WindowId>> = const { RefCell::new(None) };
    #[cfg(test)]
    static SYSTEM: RefCell<SystemClip> = RefCell::new(SystemClip::default());
}

/// Reads the system's clipboard. Under test it is one of its own: the real one is left alone.
pub fn read() -> SystemClip {
    #[cfg(test)]
    return SYSTEM.with(|c| c.borrow().clone());
    #[cfg(all(not(test), target_os = "linux"))]
    return crate::linuxclip::with(SystemClip::from).unwrap_or_default();
    #[cfg(all(not(test), not(target_os = "linux")))]
    return arboard::Clipboard::new().map(|mut c| SystemClip::from(&mut c)).unwrap_or_default();
}

/// What the tests' clipboard holds from now on.
#[cfg(test)]
pub fn set_system(clip: SystemClip) {
    SYSTEM.with(|c| *c.borrow_mut() = clip);
}

/// An object was copied on a layout page; a graph page copied before is no longer the copy.
pub fn set_item(item: ItemClip) {
    ITEM.with(|c| *c.borrow_mut() = Some(item));
    set_page(None);
}

/// Copy Page of a graph (`Some`), or another copy that takes its place.
pub fn set_page(graph: Option<WindowId>) {
    PAGE.with(|c| *c.borrow_mut() = graph);
}

/// Another project is open: the objects and the page name windows of the one before.
pub fn forget() {
    ITEM.with(|c| *c.borrow_mut() = None);
    set_page(None);
}

/// Whether the clipboard gives back the picture that was put on it. The pixels are compared at some places
/// and with a tolerance, as some systems convert the colours.
fn same_picture(a: &Pixels, b: &Pixels) -> bool {
    if (a.width, a.height, a.rgba.len()) != (b.width, b.height, b.rgba.len()) {
        return false;
    }
    let step = (a.rgba.len() / 4 / 4096).max(1) * 4;
    (0..a.rgba.len()).step_by(step).all(|k| (k..(k + 3).min(a.rgba.len())).all(|i| a.rgba[i].abs_diff(b.rgba[i]) < 24))
}

/// The copied object when it is still what the clipboard holds and what it shows is still there.
fn item(system: &SystemClip, project: &Project) -> Option<ItemClip> {
    let item = ITEM.with(|c| c.borrow().clone())?;
    let current = match &item.mark {
        Mark::Text(text) => system.text.as_ref() == Some(text),
        Mark::Picture(p) => {
            system.plain_text().is_none() && system.picture.as_ref().is_some_and(|q| same_picture(p, q))
        }
        Mark::Nothing(then) => system.same(then),
    };
    let there = item.content.window().is_none_or(|id| project.window(id).is_some());
    (current && there).then_some(item)
}

/// Whether Paste has something to put on a page.
pub fn has(system: &SystemClip, project: &Project) -> bool {
    system.plain_text().is_some() || system.picture.is_some() || item(system, project).is_some()
}

/// What Paste puts on a page; `None` when there is nothing.
pub fn pasted(system: SystemClip, project: &Project) -> Result<Option<Pasted>, String> {
    if let Some(item) = item(&system, project) {
        return Ok(Some(Pasted::Item(item)));
    }
    let Some(text) = system.plain_text().map(str::to_string) else {
        return Ok(system.picture.map(Pasted::Picture));
    };
    // Several cells of one column have no tab between them; they are a table when they are the copied cells.
    let column = || {
        crate::cell_link_clip::get().is_some_and(|(columns, rows)| {
            columns.len() == 1 && rows.len() > 1 && text.trim_end_matches('\n').lines().count() == rows.len()
        })
    };
    if text.contains('\t') || column() {
        let cells = argos_core::clipboard::parse_table(&text);
        let count = cells.iter().map(Vec::len).sum::<usize>();
        let max = crate::cell_link_clip::MAX_CELLS;
        if count > max {
            return Err(format!("{count} cells are too many for a table on a page; copy at most {max}"));
        }
        return Ok(Some(Pasted::Table(cells)));
    }
    let count = text.chars().count();
    if count > MAX_TEXT {
        return Err(format!("a text of {count} characters is too long for a page; copy at most {MAX_TEXT}"));
    }
    Ok(Some(Pasted::Text(text.trim_end().to_string())))
}

/// What Paste Link links to: the graph page last copied, else the worksheet cells last copied.
pub fn link(project: &Project) -> Option<Link> {
    let graph = PAGE.with(|c| *c.borrow()).filter(|id| project.graph(*id).is_some());
    graph.map(Link::Graph).or_else(|| crate::cell_link_clip::available(project).then_some(Link::Cells))
}

/// Finds the paste key when the clipboard holds a picture and no text. The window library then takes the key
/// press away and reports nothing, but it does report that the key came up again, with whatever is held by
/// then: Ctrl or Alt may have been let go first.
#[derive(Default)]
pub struct PasteKey {
    /// The press was seen, as a paste or as a key.
    seen: bool,
    ctrl: Held,
    shift: Held,
    /// Alt was down together with Ctrl.
    alt: bool,
}

/// A modifier key: whether it is down, and until when it was.
#[derive(Default)]
struct Held {
    down: bool,
    at: Option<f64>,
}

/// How long before the paste key its modifier may have been let go.
const LET_GO_SECONDS: f64 = 1.0;

impl Held {
    fn frame(&mut self, time: f64, down: bool) {
        if down || self.down {
            self.at = Some(time);
        }
        self.down = down;
    }

    /// Down now, or let go a moment ago.
    fn lately(&self, time: f64) -> bool {
        self.at.is_some_and(|at| time - at <= LET_GO_SECONDS)
    }
}

impl PasteKey {
    /// The modifiers of a frame at `time` seconds; before its events.
    pub fn frame(&mut self, time: f64, modifiers: eframe::egui::Modifiers) {
        if modifiers.command {
            self.alt = modifiers.alt || (self.alt && self.ctrl.down);
        }
        self.ctrl.frame(time, modifiers.command);
        self.shift.frame(time, modifiers.shift);
    }

    /// `Some` when `event` ends a press of a paste key that was never reported; true when Alt was held with it
    /// (Paste Link). The keys are those the window library takes: Ctrl+V, the Paste key and, on Windows,
    /// Shift+Insert.
    pub fn missed(&mut self, time: f64, event: &eframe::egui::Event) -> Option<bool> {
        use eframe::egui::{Event, Key};
        match event {
            Event::Paste(_) | Event::Key { key: Key::V | Key::Insert | Key::Paste, pressed: true, .. } => {
                self.seen = true;
            }
            Event::WindowFocused(_) => *self = PasteKey::default(),
            Event::Key { key: key @ (Key::V | Key::Insert | Key::Paste), pressed: false, modifiers, .. } => {
                let alt = modifiers.alt || self.alt;
                self.alt = modifiers.alt;
                let chord = match key {
                    Key::V => modifiers.command || self.ctrl.lately(time),
                    Key::Insert => cfg!(target_os = "windows") && (modifiers.shift || self.shift.lately(time)),
                    _ => true,
                };
                return (!std::mem::take(&mut self.seen) && chord).then_some(alt && *key == Key::V);
            }
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Event, Key, Modifiers};

    fn text(t: &str) -> SystemClip {
        SystemClip { text: Some(t.into()), picture: None }
    }

    #[test]
    fn a_text_a_table_and_a_picture_are_told_apart() {
        forget();
        crate::cell_link_clip::set(None);
        let p = Project::new();
        assert_eq!(pasted(SystemClip::default(), &p), Ok(None));
        assert_eq!(pasted(text("one, two\nthree\n"), &p), Ok(Some(Pasted::Text("one, two\nthree".into()))));
        let cells = |rows: &[&[&str]]| rows.iter().map(|r| r.iter().map(|c| c.to_string()).collect()).collect();
        assert_eq!(pasted(text("a\tb\n1\t2\n"), &p), Ok(Some(Pasted::Table(cells(&[&["a", "b"], &["1", "2"]])))));
        // One column of a worksheet is a table when it is what was copied there.
        crate::cell_link_clip::set(Some((vec![argos_core::ColumnId(7)], 0..2)));
        assert_eq!(pasted(text("1\n2"), &p), Ok(Some(Pasted::Table(cells(&[&["1"], &["2"]])))));
        assert_eq!(pasted(text("1\n2\n3"), &p), Ok(Some(Pasted::Text("1\n2\n3".into()))));
        crate::cell_link_clip::set(None);
        assert!(pasted(text(&"x\ty\n".repeat(600)), &p).is_err() && pasted(text(&"x".repeat(20_001)), &p).is_err());
        let picture = Pixels { width: 1, height: 1, rgba: vec![1, 2, 3, 255] };
        let clip = SystemClip { text: None, picture: Some(picture.clone()) };
        assert_eq!(pasted(clip, &p), Ok(Some(Pasted::Picture(picture))));
    }

    #[test]
    fn a_copied_object_is_pasted_until_something_else_is_copied() {
        forget();
        let p = Project::new();
        let content = LayoutContent::Text { text: "Figure".into(), size: 30 };
        let clip = ItemClip { content, size_pt: (10.0, 5.0), mark: Mark::Text("Figure".into()) };
        set_item(clip.clone());
        assert_eq!(pasted(text("Figure"), &p), Ok(Some(Pasted::Item(clip))));
        assert_eq!(pasted(text("other"), &p), Ok(Some(Pasted::Text("other".into()))));
        assert!(!has(&SystemClip::default(), &p));
        // An object that is all blanks, as an empty table: pasted as itself, and blanks alone are nothing.
        assert_eq!(pasted(text("\t\n\t"), &p), Ok(None));
        assert!(!has(&text("  "), &p));
        let content = LayoutContent::Table { text: "\t\n\t".into(), size: 12 };
        let empty = ItemClip { content, size_pt: (10.0, 5.0), mark: Mark::Text("\t\n\t".into()) };
        set_item(empty.clone());
        assert!(has(&text("\t\n\t"), &p));
        assert_eq!(pasted(text("\t\n\t"), &p), Ok(Some(Pasted::Item(empty))));
        // One that did not reach the clipboard is pasted until that holds something else.
        let content = LayoutContent::Text { text: "kept".into(), size: 30 };
        let unsent = ItemClip { content, size_pt: (10.0, 5.0), mark: Mark::Nothing(text("before")) };
        set_item(unsent.clone());
        assert_eq!(pasted(text("before"), &p), Ok(Some(Pasted::Item(unsent))));
        assert_eq!(pasted(text("later"), &p), Ok(Some(Pasted::Text("later".into()))));
        // A graph that is gone: its picture is still on the clipboard.
        let pixels = Pixels { width: 2, height: 1, rgba: vec![10, 20, 30, 255, 200, 210, 220, 255] };
        let content = LayoutContent::Graph { graph: WindowId(99) };
        set_item(ItemClip { content, size_pt: (10.0, 5.0), mark: Mark::Picture(pixels.clone()) });
        let clip = SystemClip { text: None, picture: Some(pixels.clone()) };
        assert_eq!(pasted(clip, &p), Ok(Some(Pasted::Picture(pixels.clone()))));
        let mut near = pixels.clone();
        near.rgba[0] = 14;
        assert!(same_picture(&pixels, &near));
        near.rgba[4] = 90;
        assert!(!same_picture(&pixels, &near));
        forget();
    }

    #[test]
    fn a_paste_key_that_was_not_reported_is_found_when_it_comes_up() {
        let event = |key, pressed, modifiers| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
        let key = |pressed, modifiers| event(Key::V, pressed, modifiers);
        let none = Modifiers::NONE;
        let mut k = PasteKey::default();
        assert_eq!(k.missed(0.0, &key(false, Modifiers::COMMAND)), Some(false), "a picture: only the release arrives");
        assert_eq!(k.missed(0.0, &Event::Paste("text".into())), None);
        assert_eq!(k.missed(0.0, &key(false, Modifiers::COMMAND)), None, "a text: the paste arrived");
        assert_eq!(k.missed(0.0, &key(true, none)).or(k.missed(0.0, &key(false, none))), None, "a typed v");
        assert_eq!(k.missed(0.0, &key(false, none)), None, "Ctrl was not held");
        // Ctrl let go a moment before V.
        k.frame(1.0, Modifiers::COMMAND);
        k.frame(1.1, none);
        assert_eq!(k.missed(1.2, &key(false, none)), Some(false));
        // Long ago.
        assert_eq!(k.missed(9.0, &key(false, none)), None);
        // Alt let go before V, with Ctrl still down or not: still Paste Link.
        let link = Modifiers::COMMAND.plus(Modifiers::ALT);
        k.frame(10.0, link);
        k.frame(10.1, Modifiers::COMMAND);
        assert_eq!(k.missed(10.2, &key(false, Modifiers::COMMAND)), Some(true));
        assert_eq!(k.missed(10.3, &key(false, Modifiers::COMMAND)), Some(false), "the next V without Alt");
        k.frame(11.0, link);
        k.frame(11.1, none);
        assert_eq!(k.missed(11.2, &key(false, none)), Some(true));
        // A window that just gained the keyboard knows nothing of what was held.
        k.frame(12.0, Modifiers::COMMAND);
        k.missed(12.1, &Event::WindowFocused(true));
        assert_eq!(k.missed(12.2, &key(false, none)), None);
        // The Paste key and Shift+Insert.
        assert_eq!(k.missed(13.0, &event(Key::Paste, false, none)), Some(false));
        let insert = k.missed(14.0, &event(Key::Insert, false, Modifiers::SHIFT));
        assert_eq!(insert, cfg!(target_os = "windows").then_some(false));
        assert_eq!(k.missed(20.0, &event(Key::Insert, false, none)), None);
    }
}
