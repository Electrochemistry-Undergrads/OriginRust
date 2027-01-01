//! A layout page's Copy Page, Paste, Paste Link, Insert Images From Files, New Table and picture holders (T823).

use super::*;
use crate::layout_clip::{self, Pixels, SystemClip};
use argos_core::WindowId;
use argos_core::layout_page::{LayoutContent, LayoutItem, LayoutPage};

/// A new layout page, with nothing copied.
fn page(h: &mut Harness<'static, ArgosApp>) -> WindowId {
    crate::cell_link_clip::set(None);
    layout_clip::forget();
    layout_clip::set_system(SystemClip::default());
    menu_path(h, &["File", "New", "Layout"]);
    settle(h);
    project(h).layouts().next().unwrap().id
}

fn layout(h: &Harness<'static, ArgosApp>, id: WindowId) -> LayoutPage {
    project(h).layout(id).unwrap().clone()
}

/// The screen point of a page point.
fn at(h: &Harness<'static, ArgosApp>, id: WindowId, x: f64, y: f64) -> egui::Pos2 {
    let r = h.state().layouts[&id].page_on_screen.expect("the page was drawn");
    r.min + egui::vec2(x as f32 * r.width(), y as f32 * r.height())
}

fn centre(h: &Harness<'static, ArgosApp>, id: WindowId, it: &LayoutItem) -> egui::Pos2 {
    at(h, id, it.x + it.w / 2.0, it.y + it.h / 2.0)
}

fn size_pt(l: &LayoutPage, i: usize) -> (f64, f64) {
    (l.items[i].w * l.width_pt, l.items[i].h * l.height_pt)
}

fn near(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

fn picture_file(w: u32, h: u32, format: image::ImageFormat) -> Vec<u8> {
    let img = image::RgbImage::from_fn(w, h, |x, _| image::Rgb(if x < w / 2 { [255, 0, 0] } else { [0, 0, 255] }));
    let mut file = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut file), format).unwrap();
    file
}

fn undo_label(h: &Harness<'static, ArgosApp>) -> Option<String> {
    h.state().doc.undo_label().map(str::to_string)
}

fn items(entries: &[menus::Entry]) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    menus::walk(entries, &mut |i| out.push((i.label.replace('&', ""), i.cmd.is_some())));
    out
}

/// What Argos cannot do stays grey; the reasons are in the layout-page spec.
#[test]
fn only_the_entries_argos_lacks_are_grey() {
    let grey = |entries: &[menus::Entry]| -> Vec<String> {
        items(entries).into_iter().filter(|(_, live)| !live).map(|(label, _)| label).collect()
    };
    let common = ["Insert OLE Object", "Copy Format", "Save Format as Theme..."];
    assert_eq!(grey(&menus::layout_context_menu(true)), common);
    assert_eq!(
        grey(&menus::layout_context_menu(false)),
        [&common[..], &["Print View", "Global Speed Control"]].concat()
    );
    let bar = menus::bar(menus::WindowKind::Layout);
    let layout = bar.iter().find(|m| m.label == "&Layout").unwrap();
    assert_eq!(grey(&layout.entries), ["Global Speed Control"]);
}

#[test]
fn copy_page_copies_the_layout_page_at_40_percent() {
    let mut h = start(vec![]);
    let id = page(&mut h);
    let ctx = h.ctx.clone();
    menu_path(&mut h, &["Layout", "Add Rectangle"]);
    // 768 x 576 pt at 300 dpi, 40 % size.
    let outside = at(&h, id, 0.0, 0.5) - egui::vec2(4.0, 0.0);
    right_click_at(&mut h, outside);
    click(&mut h, "Copy Page Ctrl+J");
    assert_eq!(h.state().copied_page, Some([1280, 960]));
    // The page's own shortcut, and Ctrl+C with nothing selected (OriginLab documents both).
    h.state_mut().copied_page = None;
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::J);
    settle(&mut h);
    assert_eq!(h.state().copied_page, Some([1280, 960]));
    h.state_mut().copied_page = None;
    assert_eq!(h.state().layouts[&id].selected, None);
    h.event(egui::Event::Copy);
    settle(&mut h);
    assert_eq!(h.state().copied_page, Some([1280, 960]));
    // The picture has the rectangle's frame in it, and is what Paste now puts on a page.
    let copied = layout_clip::read().picture.unwrap();
    assert_eq!((copied.width, copied.height), (1280, 960));
    assert!(copied.rgba.chunks(4).any(|p| p[0] < 60));
    h.state_mut().apply(Action::LayoutPaste { layout: id, at: Some((0.1, 0.1)) }, &ctx);
    assert!(matches!(layout(&h, id).items[1].content, LayoutContent::Image { .. }));
}

#[test]
fn an_inserted_picture_is_kept_moved_resized_and_undone() {
    let mut h = start(vec![]);
    let id = page(&mut h);
    let ctx = h.ctx.clone();
    // From the page's menu the picture's corner is at the clicked point.
    let action = menus::resolve(&menus::Cmd::LayoutInsertImage, &h.state().menu_context()).unwrap();
    assert!(matches!(action, Action::LayoutPickImage { layout, at: None } if layout == id), "{action:?}");
    let file = picture_file(400, 200, image::ImageFormat::Jpeg);
    h.state_mut().apply(
        Action::LayoutInsertImage { layout: id, at: Some((0.2, 0.3)), pictures: vec![page_pic(file.clone())] },
        &ctx,
    );
    settle(&mut h);
    let l = layout(&h, id);
    assert_eq!((l.items[0].x, l.items[0].y), (0.2, 0.3));
    // 96 pixels to the inch.
    assert!(near(size_pt(&l, 0).0, 300.0, 1e-9) && near(size_pt(&l, 0).1, 150.0, 1e-9), "{:?}", size_pt(&l, 0));
    let LayoutContent::Image { picture } = &l.items[0].content else { panic!("{:?}", l.items[0]) };
    assert_eq!(*picture.file, file, "the file's own bytes");
    assert_eq!(undo_label(&h).as_deref(), Some("Insert Image"));
    assert_eq!(h.state().layouts[&id].selected, Some(0));
    // It is dragged and resized as the other items.
    let from = centre(&h, id, &l.items[0]);
    drag(&mut h, from, from + egui::vec2(40.0, 30.0));
    assert_eq!(undo_label(&h).as_deref(), Some("Move layout item"));
    let moved = layout(&h, id).items[0].clone();
    assert!(moved.x > 0.21 && moved.y > 0.31, "{moved:?}");
    let corner = at(&h, id, moved.x + moved.w, moved.y + moved.h);
    drag(&mut h, corner, corner - egui::vec2(40.0, 0.0));
    assert!(layout(&h, id).items[0].w < moved.w - 0.02);
    for _ in 0..3 {
        h.state_mut().apply(Action::Undo, &ctx);
    }
    assert!(layout(&h, id).items.is_empty(), "one step each");
    // From the ground's menu it waits for a click; a very large one is made two thirds of the page wide.
    let file = picture_file(3000, 300, image::ImageFormat::Png);
    h.state_mut().apply(Action::LayoutInsertImage { layout: id, at: None, pictures: vec![page_pic(file)] }, &ctx);
    settle(&mut h);
    assert!(layout(&h, id).items.is_empty());
    let point = at(&h, id, 0.1, 0.5);
    click_at(&mut h, point);
    let l = layout(&h, id);
    assert!(near(l.items[0].x, 0.1, 0.01) && near(size_pt(&l, 0).0, 512.0, 1e-6), "{:?}", l.items[0]);
    assert_eq!(undo_label(&h).as_deref(), Some("Insert Image"));
    settle(&mut h);
}

/// The page picture of a picture file's bytes, as the file window's choice makes it.
fn page_pic(file: Vec<u8>) -> argos_core::layout_page::LayoutPicture {
    argos_io::image_import::page_picture(file).unwrap()
}

/// Writes `files` (name, bytes) into a folder of this test and returns their paths.
fn picture_files(tag: &str, files: &[(&str, Vec<u8>)]) -> Vec<std::path::PathBuf> {
    let dir = std::env::temp_dir().join(format!("argos-app-layout-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    files
        .iter()
        .map(|(name, bytes)| {
            let path = dir.join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        })
        .collect()
}

#[test]
fn a_broken_picture_file_is_refused_with_a_message() {
    let mut h = start(vec![]);
    let id = page(&mut h);
    let ctx = h.ctx.clone();
    let before = undo_label(&h);
    let file = picture_file(40, 20, image::ImageFormat::Png);
    let broken = [vec![1, 2, 3], Vec::new(), file[..file.len() / 2].to_vec()];
    for (k, bytes) in broken.into_iter().enumerate() {
        let name = format!("broken{k}.png");
        let paths = picture_files(&format!("broken{k}"), &[(name.as_str(), bytes)]);
        h.state_mut().layout_insert_images_from(id, Some((0.2, 0.2)), &paths, &ctx);
        assert!(h.state().status.contains(&format!("{name}: ")), "{}", h.state().status);
        assert!(h.state().status.contains("not a picture Argos can read"), "{}", h.state().status);
        assert!(layout(&h, id).items.is_empty());
        assert_eq!(undo_label(&h), before);
    }
    // One broken file among good ones: the good ones are put on the page, the broken one is named.
    let good = picture_file(40, 20, image::ImageFormat::Png);
    let paths = picture_files("mixed", &[("a.png", good.clone()), ("b.png", vec![7, 7]), ("c.png", good)]);
    h.state_mut().layout_insert_images_from(id, Some((0.2, 0.2)), &paths, &ctx);
    settle(&mut h);
    assert_eq!(layout(&h, id).items.len(), 2, "the two good files are on the page");
    // The first at the clicked point, the second stepped right and down from it.
    let items = layout(&h, id).items;
    assert!(near(items[0].x, 0.2, 1e-9) && near(items[0].y, 0.2, 1e-9), "{:?}", items[0]);
    assert!(items[1].x > items[0].x && items[1].y > items[0].y, "{:?} {:?}", items[0], items[1]);
    assert!(h.state().status.contains("b.png"), "{}", h.state().status);
    assert!(!h.state().status.contains("a.png") && !h.state().status.contains("c.png"), "{}", h.state().status);
    h.state_mut().apply(Action::Undo, &ctx);
    assert!(layout(&h, id).items.is_empty(), "one undo step takes both");
    h.state_mut().apply(Action::Redo, &ctx);
    assert_eq!(layout(&h, id).items.len(), 2);
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    // A picture damaged in the project file is drawn as a frame that says so.
    let picture = argos_core::layout_page::LayoutPicture {
        file: std::sync::Arc::new(vec![0xff, 0xd8, 1]),
        width_px: 40,
        height_px: 20,
    };
    h.state_mut().doc.apply("Damaged", |p| {
        p.layout_mut(id).unwrap().add_at(LayoutContent::Image { picture }, (0.1, 0.1, 0.3, 0.3));
    });
    settle(&mut h);
    assert_eq!(layout(&h, id).items.len(), 1);
}

/// `n` good PNG files of 40 x 20 pixels in a folder of this test.
fn good_pictures(tag: &str, n: usize) -> Vec<std::path::PathBuf> {
    let file = picture_file(40, 20, image::ImageFormat::Png);
    let names: Vec<String> = (0..n).map(|k| format!("{k}.png")).collect();
    let files: Vec<(&str, Vec<u8>)> = names.iter().map(|name| (name.as_str(), file.clone())).collect();
    picture_files(tag, &files)
}

/// Every corner of the page's items lies on the page, and no two corners are the same.
fn corners_on_page_and_apart(l: &LayoutPage) {
    for (k, it) in l.items.iter().enumerate() {
        assert!((0.0..1.0).contains(&it.x) && (0.0..1.0).contains(&it.y), "item {k} at {:?}", (it.x, it.y));
        for other in &l.items[..k] {
            assert!(
                (other.x - it.x).abs() > 1e-6 || (other.y - it.y).abs() > 1e-6,
                "two corners at {:?}",
                (it.x, it.y)
            );
        }
    }
}

#[test]
fn several_pictures_keep_on_the_page_and_apart_from_each_other() {
    let mut h = start(vec![]);
    let id = page(&mut h);
    let ctx = h.ctx.clone();
    // Right-clicked near the lower right corner: the steps turn back at the edges.
    h.state_mut().layout_insert_images_from(id, Some((0.97, 0.5)), &good_pictures("edge", 3), &ctx);
    settle(&mut h);
    assert_eq!(layout(&h, id).items.len(), 3);
    corners_on_page_and_apart(&layout(&h, id));
    // The same two files twice at one point: the second choice keeps off the first.
    h.state_mut().layout_insert_images_from(id, Some((0.2, 0.2)), &good_pictures("twice-a", 2), &ctx);
    h.state_mut().layout_insert_images_from(id, Some((0.2, 0.2)), &good_pictures("twice-b", 2), &ctx);
    settle(&mut h);
    assert_eq!(layout(&h, id).items.len(), 7);
    corners_on_page_and_apart(&layout(&h, id));
    // Six files from a point near the lower right corner.
    h.state_mut().layout_insert_images_from(id, Some((0.9, 0.9)), &good_pictures("six", 6), &ctx);
    settle(&mut h);
    assert_eq!(layout(&h, id).items.len(), 13);
    corners_on_page_and_apart(&layout(&h, id));
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(layout(&h, id).items.len(), 7, "one undo step takes all six");
}

/// Where both steps turn back at once the path runs back over the corners already taken: it goes on past them.
#[test]
fn pictures_put_twice_near_the_lower_right_corner_do_not_hide_each_other() {
    let mut h = start(vec![]);
    let id = page(&mut h);
    let ctx = h.ctx.clone();
    for (at, n) in [((0.95, 0.95), 2), ((0.95, 0.96), 2), ((0.91, 0.92), 3), ((0.9, 0.9), 4), ((0.93, 0.93), 6)] {
        h.state_mut().doc.apply("Clear", |p| p.layout_mut(id).unwrap().items.clear());
        let files = good_pictures("back", n);
        for _ in 0..3 {
            h.state_mut().layout_insert_images_from(id, Some(at), &files, &ctx);
        }
        assert_eq!(layout(&h, id).items.len(), 3 * n, "{at:?}");
        corners_on_page_and_apart(&layout(&h, id));
    }
    // One picture at a time, as a paste puts it.
    h.state_mut().doc.apply("Clear", |p| p.layout_mut(id).unwrap().items.clear());
    let file = good_pictures("back-one", 1);
    for _ in 0..12 {
        h.state_mut().layout_insert_images_from(id, Some((0.93, 0.93)), &file, &ctx);
    }
    assert_eq!(layout(&h, id).items.len(), 12);
    corners_on_page_and_apart(&layout(&h, id));
}

#[test]
fn a_broken_file_is_named_when_one_picture_waits_for_a_click() {
    let mut h = start(vec![]);
    let id = page(&mut h);
    let ctx = h.ctx.clone();
    let good = picture_file(40, 20, image::ImageFormat::Png);
    let paths = picture_files("waiting", &[("ok.png", good), ("bad.png", vec![7, 7])]);
    // From the ground's menu (no point): one picture is left, so it waits for a click.
    h.state_mut().layout_insert_images_from(id, None, &paths, &ctx);
    settle(&mut h);
    assert!(layout(&h, id).items.is_empty());
    let status = h.state().status.clone();
    assert!(status.contains("bad.png") && status.contains("not a picture Argos can read"), "{status}");
    assert!(status.contains("Click on the page"), "{status}");
    let point = at(&h, id, 0.1, 0.5);
    click_at(&mut h, point);
    settle(&mut h);
    assert_eq!(layout(&h, id).items.len(), 1, "the click puts the good picture");
}

#[test]
fn paste_takes_a_text_a_picture_and_copied_cells() {
    let mut h = start(vec![data_file("layout-paste")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let id = page(&mut h);
    let ctx = h.ctx.clone();
    // With an empty clipboard Paste and both Paste Links are grey.
    let point = at(&h, id, 0.1, 0.1);
    right_click_at(&mut h, point);
    for entry in ["Paste Ctrl+V", "Paste Link Ctrl+Alt+V", "Paste Link Transpose"] {
        assert!(!entry_enabled(&h, entry), "{entry}");
    }
    close_menus(&mut h);
    // A text goes where the menu was opened, 22 pt as a typed text.
    layout_clip::set_system(SystemClip { text: Some("Figure 1\n".into()), picture: None });
    right_click_at(&mut h, point);
    assert!(!entry_enabled(&h, "Paste Link Ctrl+Alt+V"));
    click(&mut h, "Paste Ctrl+V");
    let l = layout(&h, id);
    assert_eq!(l.items[0].content, LayoutContent::Text { text: "Figure 1".into(), size: 22 });
    assert!(near(l.items[0].x, 0.1 - 6.6 / 768.0, 0.01), "{:?}", l.items[0]);
    assert_eq!(undo_label(&h).as_deref(), Some("Paste"));
    // Ctrl+V pastes where the page was clicked last.
    let picture = Pixels { width: 40, height: 20, rgba: [9, 99, 199, 255].repeat(800) };
    layout_clip::set_system(SystemClip { text: None, picture: Some(picture) });
    let point = at(&h, id, 0.5, 0.6);
    click_at(&mut h, point);
    // Of the key press only the release arrives when the clipboard holds a picture.
    h.event(egui::Event::Key {
        key: egui::Key::V,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    });
    settle(&mut h);
    let l = layout(&h, id);
    assert!(matches!(&l.items[1].content, LayoutContent::Image { picture } if picture.width_px == 40));
    assert!(near(l.items[1].x, 0.5, 0.01) && near(l.items[1].y, 0.6, 0.01), "{:?}", l.items[1]);
    assert!(near(size_pt(&l, 1).0, 30.0, 1e-9));
    // Cells copied from a worksheet: Paste gives a table of their values, Paste Link one that follows them.
    let columns: Vec<_> = project(&h).workbook(book).unwrap().sheet().columns.iter().map(|c| c.id).collect();
    let cell =
        |h: &Harness<'static, ArgosApp>, c: usize, r: usize| project(h).column(columns[c]).unwrap().shown_text(r);
    crate::cell_link_clip::set(Some((columns[..2].to_vec(), 0..3)));
    let text: Vec<String> = (0..3).map(|r| format!("{}\t{}", cell(&h, 0, r), cell(&h, 1, r))).collect();
    let text = text.join("\n");
    layout_clip::set_system(SystemClip { text: Some(text.clone()), picture: None });
    h.event(egui::Event::Paste(text.clone()));
    settle(&mut h);
    let l = layout(&h, id);
    assert_eq!(l.items[2].content, LayoutContent::Table { text: text.clone(), size: 12 });
    assert!(l.items[2].x > l.items[1].x + 0.01, "beside the picture that has its corner there");
    let point = at(&h, id, 0.3, 0.3);
    right_click_at(&mut h, point);
    click(&mut h, "Paste Link Ctrl+Alt+V");
    assert_eq!(undo_label(&h).as_deref(), Some("Paste Link"));
    let shown = |h: &Harness<'static, ArgosApp>, i: usize| {
        argos_plot::layout_shown_text(project(h), &layout(h, id).items[i].content).unwrap().into_owned()
    };
    assert_eq!(shown(&h, 3), text);
    h.state_mut().doc.apply("Edit", |p| {
        p.column_mut(columns[1]).unwrap().set_cell_text(0, "77");
    });
    assert!(shown(&h, 3).starts_with(&format!("{}\t77\n", cell(&h, 0, 0))), "{}", shown(&h, 3));
    assert_eq!(shown(&h, 2), text, "the pasted table keeps its values");
    let point = at(&h, id, 0.05, 0.9);
    right_click_at(&mut h, point);
    click(&mut h, "Paste Link Transpose");
    assert_eq!(shown(&h, 4).lines().count(), 2, "rows and columns swapped");
    // One cell is a text.
    crate::cell_link_clip::set(Some((vec![columns[1]], 0..1)));
    h.state_mut().apply(Action::LayoutPasteLink { layout: id, at: Some((0.7, 0.1)), transpose: false }, &ctx);
    assert!(matches!(layout(&h, id).items[5].content, LayoutContent::Text { .. }));
    assert_eq!(shown(&h, 5), "77");
    settle(&mut h);
}

#[test]
fn paste_link_puts_a_copied_graph_page_as_a_live_picture() {
    let mut h = start(vec![data_file("layout-paste-graph")]);
    let graph = project(&h).graphs().next().unwrap().id;
    let id = page(&mut h);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::CopyPage(graph), &ctx);
    h.state_mut().focus(id);
    settle(&mut h);
    let point = at(&h, id, 0.5, 0.5);
    right_click_at(&mut h, point);
    assert!(!entry_enabled(&h, "Paste Link Transpose"), "a graph has no rows to swap");
    click(&mut h, "Paste Link Ctrl+Alt+V");
    let l = layout(&h, id);
    assert_eq!(l.items[0].content, LayoutContent::Graph { graph });
    // As Add Graph... for a click: 1000 page units wide, centred.
    assert!(near(size_pt(&l, 0).0, 120.0, 1e-6) && near(l.items[0].x + l.items[0].w / 2.0, 0.5, 0.01));
    // Paste puts the picture that was copied.
    let point = at(&h, id, 0.05, 0.05);
    right_click_at(&mut h, point);
    click(&mut h, "Paste Ctrl+V");
    assert!(matches!(layout(&h, id).items[1].content, LayoutContent::Image { .. }));
    settle(&mut h);
}

#[test]
fn a_copied_object_is_pasted_as_it_is() {
    let mut h = start(vec![]);
    let id = page(&mut h);
    let ctx = h.ctx.clone();
    let shape = LayoutContent::Shape {
        shape: argos_core::layout_page::LayoutShape::Ellipse,
        color: argos_core::Color::RED,
        width: 20,
        fill: None,
        arrow: false,
        dash: argos_core::graph::Dash::Solid,
        arrow_start: false,
    };
    h.state_mut().doc.apply("Objects", |p| {
        let l = p.layout_mut(id).unwrap();
        l.add_at(shape.clone(), (0.1, 0.1, 0.2, 0.2));
        l.add_at(LayoutContent::Text { text: "\\b(Bold)".into(), size: 40 }, (0.6, 0.6, 0.3, 0.2));
    });
    settle(&mut h);
    let l = layout(&h, id);
    for (i, content) in [(0, shape), (1, l.items[1].content.clone())] {
        let point = centre(&h, id, &l.items[i]);
        click_at(&mut h, point);
        assert_eq!(h.state().layouts[&id].selected, Some(i));
        h.event(egui::Event::Copy);
        settle(&mut h);
        h.event(egui::Event::Paste("the text of the event does not matter".into()));
        settle(&mut h);
        let new = layout(&h, id).items.last().unwrap().clone();
        assert_eq!(new.content, content);
        assert!(near(new.w, l.items[i].w, 1e-9) && near(new.h, l.items[i].h, 1e-9), "{new:?}");
        assert!(near(new.x, l.items[i].x + l.items[i].w / 2.0, 0.01), "at the clicked point: {new:?}");
        assert_eq!(undo_label(&h).as_deref(), Some("Paste"));
    }
    // Something copied elsewhere since then is what is pasted.
    layout_clip::set_system(SystemClip { text: Some("other".into()), picture: None });
    h.state_mut().apply(Action::LayoutPaste { layout: id, at: None }, &ctx);
    assert_eq!(layout(&h, id).items[4].content, LayoutContent::Text { text: "other".into(), size: 22 });
    // Ctrl+X takes the object off the page, one undo step.
    h.state_mut().layouts.get_mut(&id).unwrap().selected = Some(0);
    h.event(egui::Event::Cut);
    settle(&mut h);
    assert_eq!((layout(&h, id).items.len(), undo_label(&h).as_deref()), (4, Some("Cut layout item")));
    h.state_mut().apply(Action::LayoutPaste { layout: id, at: Some((0.0, 0.5)) }, &ctx);
    assert!(matches!(layout(&h, id).items[4].content, LayoutContent::Shape { .. }));
}

#[test]
fn a_new_table_is_placed_and_a_double_click_edits_it() {
    let mut h = start(vec![]);
    let id = page(&mut h);
    let ctx = h.ctx.clone();
    menu_path(&mut h, &["Layout", "New Table..."]);
    let d = h.state_mut().table_editor.as_mut().expect("the window is open");
    d.cells = vec![vec!["Sample".into(), "E / V".into()], vec!["1".into(), "0.42".into()]];
    settle(&mut h);
    // While that window is open the page does not take the clipboard keys.
    layout_clip::set_system(SystemClip { text: Some("behind".into()), picture: None });
    h.event(egui::Event::Paste("behind".into()));
    settle(&mut h);
    assert!(layout(&h, id).items.is_empty());
    click(&mut h, "OK");
    let point = at(&h, id, 0.25, 0.5);
    click_at(&mut h, point);
    let l = layout(&h, id);
    assert_eq!(l.items[0].content, LayoutContent::Table { text: "Sample\tE / V\n1\t0.42".into(), size: 12 });
    assert_eq!(undo_label(&h).as_deref(), Some("Add table to layout"));
    assert!(near(l.items[0].x, 0.25, 0.01) && near(size_pt(&l, 0).1, 2.0 * 1.6 * 12.0 + 0.5, 1e-6));
    settle(&mut h);
    let point = centre(&h, id, &l.items[0]);
    double_click_at(&mut h, point);
    settle(&mut h);
    let d = h.state_mut().table_editor.as_mut().expect("the double-click opened the table");
    assert_eq!(d.cells[1][1], "0.42");
    d.cells.push(vec!["2".into(), "0.44".into()]);
    settle(&mut h);
    click(&mut h, "OK");
    let after = layout(&h, id);
    assert_eq!(undo_label(&h).as_deref(), Some("Edit table"));
    assert_eq!((after.items[0].x, after.items[0].y), (l.items[0].x, l.items[0].y));
    assert!(near(size_pt(&after, 0).1, 3.0 * 1.6 * 12.0 + 0.5, 1e-6) && near(after.items[0].w, l.items[0].w, 1e-9));
    // From the page's own menu it goes to the clicked point.
    let point = at(&h, id, 0.6, 0.2);
    right_click_at(&mut h, point);
    click(&mut h, "New Table...");
    click(&mut h, "OK");
    let new = layout(&h, id).items[1].clone();
    assert!(near(new.x, 0.6, 0.01) && near(new.y, 0.2, 0.01), "{new:?}");
    h.state_mut().apply(Action::Undo, &ctx);
    assert_eq!(layout(&h, id).items.len(), 1);
}

#[test]
fn a_picture_holder_replaces_a_picture_on_the_screen_only() {
    let mut h = start(vec![]);
    let id = page(&mut h);
    let resolve =
        |h: &Harness<'static, ArgosApp>, on| menus::resolve(&menus::Cmd::LayoutHolder(on), &h.state().menu_context());
    assert!(resolve(&h, true).is_err(), "nothing is selected");
    h.state_mut().doc.apply("Objects", |p| {
        let graph = p.add_graph(argos_core::template::Template::Line);
        let l = p.layout_mut(id).unwrap();
        l.add_at(LayoutContent::Graph { graph }, (0.1, 0.1, 0.4, 0.4));
        l.add_at(LayoutContent::Text { text: "text".into(), size: 22 }, (0.6, 0.6, 0.2, 0.1));
    });
    settle(&mut h);
    h.state_mut().focus(id);
    settle(&mut h);
    let l = layout(&h, id);
    let point = centre(&h, id, &l.items[1]);
    click_at(&mut h, point);
    assert!(resolve(&h, true).is_err(), "a text has no holder");
    let point = centre(&h, id, &l.items[0]);
    click_at(&mut h, point);
    assert!(resolve(&h, false).is_err());
    menu_path(&mut h, &["Layout", "Set Picture Holder"]);
    assert!(layout(&h, id).items[0].holder);
    assert_eq!(undo_label(&h).as_deref(), Some("Set Picture Holder"));
    assert!(resolve(&h, true).is_err());
    let picture = |h: &Harness<'static, ArgosApp>| argos_plot::render_layout_raster(project(h), id, 36.0).unwrap().rgba;
    let with = picture(&h);
    menu_path(&mut h, &["Layout", "Clear Picture Holder"]);
    assert!(!layout(&h, id).items[0].holder);
    assert!(with == picture(&h), "prints and exports show the picture either way");
}

/// The page's keys wait while the table window is open, and OK never writes over another table.
#[test]
fn a_table_window_cannot_overwrite_another_table() {
    let mut h = start(vec![]);
    let id = page(&mut h);
    let ctx = h.ctx.clone();
    let table = |text: &str| LayoutContent::Table { text: text.into(), size: 12 };
    h.state_mut().doc.apply("Tables", |p| {
        let l = p.layout_mut(id).unwrap();
        l.add_at(table("first\t1"), (0.1, 0.1, 0.2, 0.1));
        l.add_at(table("second\t2"), (0.6, 0.6, 0.2, 0.1));
    });
    settle(&mut h);
    let l = layout(&h, id);
    let point = centre(&h, id, &l.items[0]);
    double_click_at(&mut h, point);
    settle(&mut h);
    assert!(h.state().table_editor.is_some());
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    settle(&mut h);
    assert_eq!(layout(&h, id).items, l.items, "Delete and Ctrl+Z leave the page alone");
    // Deleted by another way: OK says so.
    h.state_mut().apply(Action::LayoutDeleteItem { layout: id, index: 0 }, &ctx);
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(layout(&h, id).items[0].content, table("second\t2"));
    assert!(h.state().status.contains("changed or removed"), "{}", h.state().status);
}

#[test]
fn a_tall_table_keeps_the_buttons_on_the_screen() {
    let mut h = start(vec![]);
    let id = page(&mut h);
    let text = vec!["a\tb"; 50].join("\n");
    h.state_mut().doc.apply("Table", |p| {
        p.layout_mut(id).unwrap().add_at(LayoutContent::Table { text, size: 12 }, (0.1, 0.1, 0.2, 0.8));
    });
    settle(&mut h);
    let l = layout(&h, id);
    let point = centre(&h, id, &l.items[0]);
    double_click_at(&mut h, point);
    settle(&mut h);
    let screen = h.ctx.content_rect();
    for button in ["OK", "Cancel", "Add Row"] {
        let r = h.get_by_label(button).rect();
        assert!(screen.contains_rect(r), "{button}: {r:?} in {screen:?}");
    }
    click(&mut h, "OK");
    assert!(h.state().table_editor.is_none());
}

/// Ctrl or Alt let go before V still pastes, or links.
#[test]
fn the_paste_keys_may_come_up_in_any_order() {
    let mut h = start(vec![data_file("layout-paste-keys")]);
    let graph = project(&h).graphs().next().unwrap().id;
    let id = page(&mut h);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::CopyPage(graph), &ctx);
    h.state_mut().focus(id);
    settle(&mut h);
    // The page was made from a menu that lies over the Project Explorer: the keys are still the page's.
    assert!(!h.state().panels.explorer.focus);
    let release = |h: &mut Harness<'static, ArgosApp>, held: egui::Modifiers| {
        h.input_mut().modifiers = held;
        h.step();
        h.input_mut().modifiers = egui::Modifiers::NONE;
        h.step();
        h.event(egui::Event::Key {
            key: egui::Key::V,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        settle(h);
    };
    release(&mut h, egui::Modifiers::COMMAND);
    assert!(matches!(layout(&h, id).items[0].content, LayoutContent::Image { .. }));
    release(&mut h, egui::Modifiers::COMMAND.plus(egui::Modifiers::ALT));
    assert_eq!(layout(&h, id).items[1].content, LayoutContent::Graph { graph });
}

#[test]
fn pasted_copies_stay_on_the_page_and_the_explorer_keeps_its_keys() {
    let mut h = start(vec![]);
    let id = page(&mut h);
    let ctx = h.ctx.clone();
    layout_clip::set_system(SystemClip { text: Some("corner".into()), picture: None });
    for _ in 0..3 {
        h.state_mut().apply(Action::LayoutPaste { layout: id, at: Some((0.985, 0.985)) }, &ctx);
    }
    let l = layout(&h, id);
    assert!(l.items.iter().all(|i| i.x < 1.0 && i.y < 1.0), "{:?}", l.items);
    let apart =
        |a: usize, b: usize| (l.items[a].x - l.items[b].x).abs() > 0.01 || (l.items[a].y - l.items[b].y).abs() > 0.01;
    assert!(apart(0, 1) && apart(0, 2) && apart(1, 2), "none hides another: {:?}", l.items);
    h.state_mut().layouts.get_mut(&id).unwrap().selected = Some(0);
    for event in [egui::Event::Cut, egui::Event::Paste("corner".into())] {
        h.state_mut().panels.explorer.focus = true;
        h.event(event);
        settle(&mut h);
    }
    h.state_mut().panels.explorer.focus = true;
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    assert_eq!(layout(&h, id).items, l.items);
}

/// An object that could not be put on the clipboard does not come back after something else was copied.
#[test]
fn an_object_that_did_not_reach_the_clipboard_gives_way_to_a_later_copy() {
    let mut h = start(vec![]);
    let id = page(&mut h);
    let ctx = h.ctx.clone();
    let picture = argos_core::layout_page::LayoutPicture {
        file: std::sync::Arc::new(vec![0xff, 0xd8, 1]),
        width_px: 40,
        height_px: 20,
    };
    h.state_mut().doc.apply("Damaged", |p| {
        p.layout_mut(id).unwrap().add_at(LayoutContent::Image { picture }, (0.1, 0.1, 0.3, 0.3));
    });
    h.state_mut().apply(Action::LayoutCopyItem { layout: id, index: 0, cut: false }, &ctx);
    h.state_mut().apply(Action::LayoutPaste { layout: id, at: None }, &ctx);
    assert!(matches!(layout(&h, id).items[1].content, LayoutContent::Image { .. }));
    layout_clip::set_system(SystemClip { text: Some("later text".into()), picture: None });
    h.state_mut().apply(Action::LayoutPaste { layout: id, at: None }, &ctx);
    assert_eq!(layout(&h, id).items[2].content, LayoutContent::Text { text: "later text".into(), size: 22 });
    settle(&mut h);
}

/// A panel that is not drawn has no keyboard: after the Project Explorer has slid away or was hidden, Delete
/// and Ctrl+V work on the page again.
#[test]
fn the_keys_return_to_the_page_when_the_explorer_is_gone() {
    let mut h = start_auto_hide(vec![]);
    let id = page(&mut h);
    let rect = (0.4, 0.4, 0.2, 0.2);
    h.state_mut().doc.apply("Rectangle", |p| {
        let l = p.layout_mut(id).unwrap();
        l.add_at(LayoutContent::Text { text: "object".into(), size: 22 }, rect);
    });
    for alt_1 in [false, true] {
        layout_clip::set_system(SystemClip { text: Some("pasted".into()), picture: None });
        if h.state().panels.is_pinned(PanelId::Explorer) != alt_1 {
            h.state_mut().panels.set_pinned(PanelId::Explorer, alt_1);
        }
        settle(&mut h);
        if !alt_1 {
            h.get_by_label("Project Explorer tab").hover();
            settle(&mut h);
        }
        // The page's title bar shows the name too; the row of the explorer is the one that can be clicked.
        let row = h.get_by_role_and_label(egui::accesskit::Role::Button, "Layout1").rect().center();
        double_click_at(&mut h, row);
        pause(&mut h);
        assert!(
            h.state().panels.explorer.focus,
            "the double click was in the explorer: {alt_1} {:?}",
            h.state().panels.flyout()
        );
        if alt_1 {
            h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::Num1);
            settle(&mut h);
            assert!(!h.state().panels.is_shown(PanelId::Explorer));
        }
        let l = layout(&h, id);
        let point = centre(&h, id, &l.items[0]);
        click_at(&mut h, point);
        assert_eq!(h.state().panels.flyout(), None);
        h.event(egui::Event::Paste("pasted".into()));
        settle(&mut h);
        assert_eq!(layout(&h, id).items.len(), 2, "Ctrl+V, {alt_1}");
        h.key_press(egui::Key::Delete);
        settle(&mut h);
        assert_eq!(layout(&h, id).items, l.items, "Delete takes the object, not the window, {alt_1}");
    }
}

/// A text of many lines or a long table is higher than the largest texture; the page still draws it.
#[test]
fn a_very_high_text_or_table_does_not_stop_the_program() {
    let mut h = start(vec![]);
    let id = page(&mut h);
    let ctx = h.ctx.clone();
    let lines: Vec<String> = (0..1000).map(|i| i.to_string()).collect();
    layout_clip::set_system(SystemClip { text: Some(lines.join("\n")), picture: None });
    h.state_mut().apply(Action::LayoutPaste { layout: id, at: None }, &ctx);
    settle(&mut h);
    let rows: Vec<String> = (0..500).map(|i| format!("{i}\t{i}")).collect();
    h.state_mut().doc.apply("Table", |p| {
        let content = LayoutContent::Table { text: rows.join("\n"), size: 12 };
        p.layout_mut(id).unwrap().add_at(content, (0.1, 0.1, 0.5, 80.0));
    });
    settle(&mut h);
    assert_eq!(layout(&h, id).items.len(), 2);
}

/// Copies pasted near any corner stay on the page and do not hide each other.
#[test]
fn pasted_copies_turn_back_at_the_edge_they_would_cross() {
    let mut h = start(vec![]);
    let ctx = h.ctx.clone();
    let id = page(&mut h);
    layout_clip::set_system(SystemClip { text: Some("x".into()), picture: None });
    for at in [(0.985, 0.03), (0.005, 0.985), (0.985, 0.985), (0.5, 0.0)] {
        h.state_mut().doc.apply("Clear", |p| p.layout_mut(id).unwrap().items.clear());
        for _ in 0..8 {
            h.state_mut().apply(Action::LayoutPaste { layout: id, at: Some(at) }, &ctx);
        }
        let items = layout(&h, id).items;
        for (k, a) in items.iter().enumerate() {
            assert!(a.x + a.w > 0.0 && a.x < 1.0 && a.y < 1.0 && a.y + a.h / 2.0 > -0.001, "{at:?}: {k} {items:?}");
            let same = |b: &LayoutItem| (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01;
            assert!(!items[..k].iter().any(same), "{at:?}: {k} {items:?}");
        }
    }
}
