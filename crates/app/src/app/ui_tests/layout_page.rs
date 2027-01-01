//! File > New > Layout, the layout page window and Layout > Add Graph... (T237).

use super::*;

#[test]
fn a_layout_page_is_made_and_shows_an_added_graph() {
    let mut h = start(vec![data_file("layout-page")]);
    let ctx = h.ctx.clone();
    let ctx_graph = project(&h).graphs().next().map(|g| g.id);
    if ctx_graph.is_none() {
        let book = project(&h).workbooks().next().unwrap().id;
        let cols: Vec<_> = project(&h).workbook(book).unwrap().sheet().columns.iter().map(|c| c.id).collect();
        h.state_mut().apply(
            Action::PlotColumns { book, columns: vec![cols[1]], template: argos_core::template::Template::Line },
            &ctx,
        );
        settle(&mut h);
    }
    let graph = project(&h).graphs().next().unwrap().id;
    menu_path(&mut h, &["File", "New", "Layout"]);
    let layouts: Vec<_> = project(&h).layouts().map(|l| (l.id, l.name.clone())).collect();
    assert_eq!(layouts.len(), 1);
    let (id, name) = layouts[0].clone();
    assert_eq!(name, "Layout1");
    assert_eq!(h.state().doc.undo_label(), Some("New layout"));
    assert_eq!(h.state().menu_context().kind, menus::WindowKind::Layout, "the new page is active");
    // Layout > Add Graph... opens its window; OK adds the graph's picture.
    let action = menus::resolve(&menus::Cmd::LayoutAddGraph, &h.state().menu_context()).unwrap();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    assert!(h.state().layout_add_graph.is_some());
    click(&mut h, "OK");
    assert!(h.state().layouts[&id].placing.is_some(), "it waits for a click on the page");
    assert!(project(&h).layout(id).unwrap().items.is_empty());
    let screen = h.state().layouts[&id].page_on_screen.expect("the page was drawn");
    let at = screen.min + egui::vec2(0.3 * screen.width(), 0.4 * screen.height());
    click_at(&mut h, at);
    let page = project(&h).layout(id).unwrap().clone();
    assert_eq!(page.graphs().collect::<Vec<_>>(), [graph]);
    assert_eq!(h.state().doc.undo_label(), Some("Add graph to layout"));
    // 120 pt wide with the graph page's shape, centred where the click was.
    let g = project(&h).graph(graph).unwrap().page.clone();
    let it = page.items[0].clone();
    assert!((it.w * page.width_pt - 120.0).abs() < 1e-6, "{it:?}");
    assert!((it.h * page.height_pt - 120.0 * g.height_pt / g.width_pt).abs() < 1e-6, "{it:?}");
    assert!((it.x + it.w / 2.0 - 0.3).abs() < 0.01 && (it.y + it.h / 2.0 - 0.4).abs() < 0.01, "{it:?}");
    // The page draws the picture (a texture for the graph) without trouble.
    settle(&mut h);
    assert!(h.state().layouts.contains_key(&id), "the layout window was drawn");
    // The Standard toolbar's New Layout makes another page.
    let action = menus::resolve(&menus::Cmd::NewLayout, &h.state().menu_context()).unwrap();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).layouts().count(), 2);
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).layouts().count(), 1);
}

#[test]
fn layout_items_are_moved_resized_and_deleted_with_the_mouse() {
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let mut id = argos_core::WindowId(0);
    h.state_mut().doc.apply("Layout", |p| {
        let g = p.add_graph(argos_core::template::Template::Line);
        id = p.add_layout();
        let graph = argos_core::layout_page::LayoutContent::Graph { graph: g };
        p.layout_mut(id).unwrap().add_at(graph, (0.04, 0.04, 0.4, 0.4));
    });
    settle(&mut h);
    h.state_mut().focus(id);
    settle(&mut h);
    let page = h.state().layouts.get(&id).and_then(|l| l.page_on_screen).expect("the page was drawn");
    let item = |h: &Harness<'static, ArgosApp>| project(h).layout(id).unwrap().items[0].clone();
    let at = |r: egui::Rect, fx: f64, fy: f64| {
        egui::pos2(r.left() + fx as f32 * r.width(), r.top() + fy as f32 * r.height())
    };
    // Drag from the middle of the item: it moves by the same page fraction.
    let before = item(&h);
    let from = at(page, before.x + before.w / 2.0, before.y + before.h / 2.0);
    let to = from + egui::vec2(page.width() * 0.1, page.height() * 0.05);
    drag(&mut h, from, to);
    let moved = item(&h);
    assert!((moved.x - before.x - 0.1).abs() < 0.01 && (moved.y - before.y - 0.05).abs() < 0.01, "{moved:?}");
    assert_eq!((moved.w, moved.h), (before.w, before.h));
    assert_eq!(h.state().doc.undo_label(), Some("Move layout item"));
    // The selected item's corner handle resizes it.
    let corner = at(page, moved.x + moved.w, moved.y + moved.h);
    drag(&mut h, corner, corner + egui::vec2(page.width() * 0.05, page.height() * 0.05));
    let resized = item(&h);
    assert!((resized.w - moved.w - 0.05).abs() < 0.01 && resized.x == moved.x, "{resized:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Resize layout item"));
    // Delete removes the selected item, one undo step.
    let middle = at(page, resized.x + resized.w / 2.0, resized.y + resized.h / 2.0);
    h.event(egui::Event::PointerMoved(middle));
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    assert!(project(&h).layout(id).unwrap().items.is_empty());
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).layout(id).unwrap().items.len(), 1);
}

#[test]
fn a_layout_page_is_exported_as_a_picture_file() {
    let mut p = argos_core::Project::new();
    let g = p.add_graph(argos_core::template::Template::Line);
    let id = p.add_layout();
    let graph = argos_core::layout_page::LayoutContent::Graph { graph: g };
    p.layout_mut(id).unwrap().add_at(graph, (0.04, 0.04, 0.4, 0.4));
    let dir = std::env::temp_dir().join(format!("argos-layout-export-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let written = crate::layout_view::write_layout_image(&p, id, &dir.join("page")).unwrap();
    assert_eq!(written.extension().and_then(|e| e.to_str()), Some("png"), "no extension: PNG");
    assert!(std::fs::read(&written).unwrap().starts_with(&[0x89, b'P', b'N', b'G']));
    let jpg = crate::layout_view::write_layout_image(&p, id, &dir.join("page.JPG")).unwrap();
    assert!(std::fs::read(jpg).unwrap().starts_with(&[0xff, 0xd8]));
    let svg = crate::layout_view::write_layout_image(&p, id, &dir.join("page.svg")).unwrap();
    assert!(std::fs::read(svg).unwrap().starts_with(b"<svg"));
    let emf = crate::layout_view::write_layout_image(&p, id, &dir.join("page.emf")).unwrap();
    assert_eq!(&std::fs::read(emf).unwrap()[40..44], b" EMF");
    assert!(crate::layout_view::write_layout_image(&p, id, &dir.join("page.eps")).is_err());
    assert!(menus::bar(menus::WindowKind::Layout).iter().any(|m| m.label == "&Layout"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn layout_page_properties_turn_the_page_to_a4_portrait_in_one_undo_step() {
    let mut h = start(vec![]);
    let ctx = h.ctx.clone();
    menu_path(&mut h, &["File", "New", "Layout"]);
    let id = project(&h).layouts().next().unwrap().id;
    let format = menus::bar(menus::WindowKind::Layout).iter().find(|m| m.label == "F&ormat").unwrap();
    assert_eq!(format.entries.len(), 1, "Format > Layout Page...");
    // F2 (the graph's Page Properties key) opens the layout page's window here.
    let f2 = menus::Cmd::GraphProps(crate::dialogs::graph_props::PropsTab::Page);
    let action = menus::resolve(&f2, &h.state().menu_context()).unwrap();
    assert!(matches!(action, Action::LayoutPageSetup { layout } if layout == id), "{action:?}");
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    h.state_mut().doc.apply("Graph", |p| {
        let graph = p.add_graph(argos_core::template::Template::Line);
        let l = p.layout_mut(id).unwrap();
        l.add_at(argos_core::layout_page::LayoutContent::Graph { graph }, (0.25, 0.25, 0.5, 0.5));
    });
    let d = h.state_mut().layout_page_setup.as_mut().expect("the Page Setup window is open");
    (d.width_pt, d.height_pt) = (595.28, 841.89);
    settle(&mut h);
    // The other tabs show Origin's controls; what Argos cannot do is greyed.
    click(&mut h, "Miscellaneous");
    click(&mut h, "Display");
    click(&mut h, "Print/Dimensions");
    click(&mut h, "OK");
    assert!(h.state().layout_page_setup.is_none(), "OK closes the window");
    let l = project(&h).layout(id).unwrap();
    assert_eq!((l.width_pt, l.height_pt), (595.28, 841.89));
    // The graph keeps its size in points and its corner's fractions of the page.
    let it = l.items[0].clone();
    assert!((it.w * l.width_pt - 384.0).abs() < 1e-9 && (it.h * l.height_pt - 288.0).abs() < 1e-9, "{it:?}");
    assert_eq!((it.x, it.y), (0.25, 0.25));
    assert_eq!(h.state().doc.undo_label(), Some("Layout page properties"));
}

#[test]
fn add_worksheet_puts_a_sheet_picture_on_the_layout_page() {
    let mut h = start(vec![data_file("layout-sheet")]);
    let ctx = h.ctx.clone();
    let book = project(&h).workbooks().next().unwrap().id;
    menu_path(&mut h, &["File", "New", "Layout"]);
    let id = project(&h).layouts().next().unwrap().id;
    assert!(menus::bar(menus::WindowKind::Layout).iter().any(|m| m.label == "&Layout"));
    let action = menus::resolve(&menus::Cmd::LayoutAddSheet, &h.state().menu_context()).unwrap();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    let d = h.state().layout_add_graph.as_ref().expect("the Add Worksheet window is open");
    assert!(d.sheets && d.choices[0].1.starts_with('['), "{:?}", d.choices[0].1);
    click(&mut h, "OK");
    settle(&mut h);
    // A drag gives the worksheet the dragged rectangle.
    let screen = h.state().layouts[&id].page_on_screen.expect("the page was drawn");
    let at = |fx: f32, fy: f32| screen.min + egui::vec2(fx * screen.width(), fy * screen.height());
    drag(&mut h, at(0.1, 0.1), at(0.6, 0.4));
    let page = project(&h).layout(id).unwrap().clone();
    assert_eq!(page.items.len(), 1);
    let it = page.items[0].clone();
    assert!((it.x - 0.1).abs() < 0.01 && (it.y - 0.1).abs() < 0.01, "{it:?}");
    assert!((it.w - 0.5).abs() < 0.01 && (it.h - 0.3).abs() < 0.01, "{it:?}");
    assert_eq!(page.items[0].content, argos_core::layout_page::LayoutContent::Sheet { book, sheet: 0 });
    assert_eq!(h.state().doc.undo_label(), Some("Add worksheet to layout"));
    settle(&mut h);
    assert!(h.state().layouts.contains_key(&id), "the layout window was drawn");
}

#[test]
fn layout_text_is_added_and_a_double_click_edits_it() {
    use argos_core::layout_page::LayoutContent;
    let mut h = start(vec![]);
    let ctx = h.ctx.clone();
    menu_path(&mut h, &["File", "New", "Layout"]);
    let id = project(&h).layouts().next().unwrap().id;
    let action = menus::resolve(&menus::Cmd::LayoutAddText, &h.state().menu_context()).unwrap();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    h.state_mut().layout_text.as_mut().expect("the Add Text window is open").text = "Figure 1".into();
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().layout_text.is_none());
    settle(&mut h);
    let screen = h.state().layouts[&id].page_on_screen.expect("the page was drawn");
    let point = screen.min + egui::vec2(0.3 * screen.width(), 0.5 * screen.height());
    click_at(&mut h, point);
    assert_eq!(h.state().doc.undo_label(), Some("Add text to layout"));
    let first = project(&h).layout(id).unwrap().items[0].clone();
    assert_eq!(first.content, LayoutContent::Text { text: "Figure 1".into(), size: 22 });
    // The letters start at the point, a margin of 0.3 size inside the box, and the line is centred.
    let page = project(&h).layout(id).unwrap().clone();
    assert!((first.x + 6.6 / page.width_pt - 0.3).abs() < 0.01, "{first:?}");
    assert!((first.y + first.h / 2.0 - 0.5).abs() < 0.01, "{first:?}");
    // A double-click on it opens it again; a bigger size makes its box bigger, the corner stays.
    settle(&mut h);
    let page = h.state().layouts[&id].page_on_screen.expect("the page was drawn");
    let at = page.min
        + egui::vec2(
            ((first.x + first.w / 2.0) as f32) * page.width(),
            ((first.y + first.h / 2.0) as f32) * page.height(),
        );
    double_click_at(&mut h, at);
    settle(&mut h);
    let d = h.state_mut().layout_text.as_mut().expect("the double-click opened the text");
    assert_eq!((d.index, d.text.as_str()), (Some(0), "Figure 1"));
    d.size = 36;
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Edit layout text"));
    let after = project(&h).layout(id).unwrap().items[0].clone();
    assert_eq!(after.content, LayoutContent::Text { text: "Figure 1".into(), size: 36 });
    assert!(after.w > first.w * 1.5 && (after.x, after.y) == (first.x, first.y), "{first:?} {after:?}");
}

#[test]
fn file_print_takes_the_active_layout_page() {
    let mut h = start(vec![]);
    menu_path(&mut h, &["File", "New", "Layout"]);
    let id = project(&h).layouts().next().unwrap().id;
    let action = menus::resolve(&menus::Cmd::Print, &h.state().menu_context()).unwrap();
    assert!(matches!(action, Action::Print(w) if w == id), "{action:?}");
    let ctx = h.ctx.clone();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
}

#[test]
fn a_drawn_rectangle_is_added_and_a_double_click_sets_its_colour() {
    use argos_core::layout_page::{LayoutContent, LayoutShape};
    let mut h = start(vec![]);
    let ctx = h.ctx.clone();
    menu_path(&mut h, &["File", "New", "Layout"]);
    let id = project(&h).layouts().next().unwrap().id;
    menu_path(&mut h, &["Layout", "Add Rectangle"]);
    assert_eq!(h.state().doc.undo_label(), Some("Add drawing to layout"));
    let it = project(&h).layout(id).unwrap().items[0].clone();
    assert!(matches!(it.content, LayoutContent::Shape { shape: LayoutShape::Rectangle, .. }), "{it:?}");
    settle(&mut h);
    let page = h.state().layouts[&id].page_on_screen.expect("the page was drawn");
    // The frame's left edge (the inside is empty but the whole box takes the clicks).
    let at = page.min + egui::vec2(((it.x + 0.01) as f32) * page.width(), ((it.y + it.h / 2.0) as f32) * page.height());
    double_click_at(&mut h, at);
    settle(&mut h);
    let d = h.state_mut().layout_shape.as_mut().expect("the double-click opened the object's properties");
    d.color = argos_core::Color::RED;
    d.shape = LayoutShape::Ellipse;
    d.fill = Some(argos_core::Color::WHITE);
    d.arrow = true;
    d.arrow_start = true;
    d.dash = argos_core::graph::Dash::Dot;
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Layout object properties"));
    let after = project(&h).layout(id).unwrap().items[0].content.clone();
    let want = LayoutContent::Shape {
        shape: LayoutShape::Ellipse,
        color: argos_core::Color::RED,
        width: 10,
        fill: Some(argos_core::Color::WHITE),
        arrow: false,
        dash: argos_core::graph::Dash::Dot,
        arrow_start: false,
    };
    assert_eq!(after, want, "an ellipse keeps its fill and dash and has no arrowheads");
    // Layout > Add Arrow: a horizontal line with a head.
    menu_path(&mut h, &["Layout", "Add Arrow"]);
    let arrow = project(&h).layout(id).unwrap().items[1].content.clone();
    assert!(matches!(arrow, LayoutContent::Shape { shape: LayoutShape::HLine, arrow: true, .. }), "{arrow:?}");
    let _ = ctx;
}

#[test]
fn the_pages_right_click_menu_adds_text_there_and_rotates_the_page() {
    let mut h = start(vec![]);
    menu_path(&mut h, &["File", "New", "Layout"]);
    let id = project(&h).layouts().next().unwrap().id;
    let screen = h.state().layouts[&id].page_on_screen.expect("the page was drawn");
    let point = screen.min + egui::vec2(0.5 * screen.width(), 0.5 * screen.height());
    right_click_at(&mut h, point);
    click(&mut h, "Add Text...");
    h.state_mut().layout_text.as_mut().expect("the Add Text window is open").text = "Here".into();
    settle(&mut h);
    click(&mut h, "OK");
    let page = project(&h).layout(id).unwrap().clone();
    let it = page.items[0].clone();
    assert!((it.y + it.h / 2.0 - 0.5).abs() < 0.01 && (it.x + 6.6 / page.width_pt - 0.5).abs() < 0.01, "{it:?}");
    // Off the page: Rotate Page. A graph on the page keeps its shape, scaled by the ratio of the
    // page widths (576 / 768), as in Origin.
    h.state_mut().doc.apply("Graph", |p| {
        let graph = p.add_graph(argos_core::template::Template::Line);
        let l = p.layout_mut(id).unwrap();
        let rect = l.click_rect((0.2, 0.2), Some(4.0 / 3.0));
        l.add_at(argos_core::layout_page::LayoutContent::Graph { graph }, rect);
    });
    settle(&mut h);
    h.state_mut().focus(id);
    settle(&mut h);
    let outside = egui::pos2(screen.left() - 4.0, screen.center().y);
    right_click_at(&mut h, outside);
    click(&mut h, "Rotate Page");
    let page = project(&h).layout(id).unwrap();
    assert_eq!((page.width_pt, page.height_pt), (576.0, 768.0));
    assert_eq!(h.state().doc.undo_label(), Some("Rotate layout page"));
    let g = page.items[1].clone();
    let size = (g.w * page.width_pt, g.h * page.height_pt);
    assert!((size.0 - 90.0).abs() < 1e-9 && (size.1 - 67.5).abs() < 1e-9, "{size:?}");
}

/// A right-click that did not end in the page menu's Add Text... does not place the text of the menu
/// bar's Add Text..., which waits for a click.
#[test]
fn the_menu_bars_add_text_waits_for_a_click_after_a_right_click() {
    let mut h = start(vec![]);
    menu_path(&mut h, &["File", "New", "Layout"]);
    let id = project(&h).layouts().next().unwrap().id;
    let screen = h.state().layouts[&id].page_on_screen.expect("the page was drawn");
    let add = |h: &mut Harness<'static, ArgosApp>| {
        menu_path(h, &["Layout", "Add Text..."]);
        h.state_mut().layout_text.as_mut().expect("the Add Text window is open").text = "Here".into();
        settle(h);
        click(h, "OK");
        assert!(h.state().layouts[&id].placing.is_some(), "it waits for a click");
    };
    // The page menu is closed with Esc.
    right_click_at(&mut h, screen.center());
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    add(&mut h);
    assert!(project(&h).layout(id).unwrap().items.is_empty());
    // A right-click on an object opens no menu.
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    menu_path(&mut h, &["Layout", "Add Rectangle"]);
    right_click_at(&mut h, screen.center());
    add(&mut h);
    assert_eq!(project(&h).layout(id).unwrap().items.len(), 1);
}

/// Holding the button still, or a jitter of the hand, places at the click's size; another button's
/// drag places nothing.
#[test]
fn a_slow_click_places_an_object_at_its_click_size() {
    let mut h = start(vec![]);
    let ctx = h.ctx.clone();
    if project(&h).workbooks().next().is_none() {
        h.state_mut().doc.apply("Book", |p| {
            p.add_workbook("Book1");
        });
        settle(&mut h);
    }
    menu_path(&mut h, &["File", "New", "Layout"]);
    let id = project(&h).layouts().next().unwrap().id;
    settle(&mut h);
    let screen = h.state().layouts[&id].page_on_screen.expect("the page was drawn");
    let at = screen.min + egui::vec2(0.4 * screen.width(), 0.4 * screen.height());
    let button =
        |pos, button, pressed| egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::NONE };
    let action = menus::resolve(&menus::Cmd::LayoutAddSheet, &h.state().menu_context()).unwrap();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    click(&mut h, "OK");
    // A drag with the right button.
    pause(&mut h);
    h.event(egui::Event::PointerMoved(at));
    h.event(button(at, egui::PointerButton::Secondary, true));
    h.step();
    let far = at + egui::vec2(80.0, 60.0);
    h.event(egui::Event::PointerMoved(far));
    h.step();
    h.event(button(far, egui::PointerButton::Secondary, false));
    settle(&mut h);
    assert!(project(&h).layout(id).unwrap().items.is_empty());
    assert!(h.state().layouts[&id].placing.is_some());
    // Held for 1.2 s, moving 3 points: egui calls this a drag.
    pause(&mut h);
    h.event(egui::Event::PointerMoved(at));
    h.event(button(at, egui::PointerButton::Primary, true));
    h.run_steps(60);
    let near = at + egui::vec2(3.0, 2.0);
    h.event(egui::Event::PointerMoved(near));
    h.step();
    h.event(button(near, egui::PointerButton::Primary, false));
    settle(&mut h);
    let page = project(&h).layout(id).unwrap().clone();
    let it = page.items[0].clone();
    assert!((it.w * page.width_pt - 120.0).abs() < 1e-6 && (it.h * page.height_pt - 120.0).abs() < 1e-6, "{it:?}");
}
