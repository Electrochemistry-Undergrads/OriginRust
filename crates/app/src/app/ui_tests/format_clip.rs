//! Copy Format and Paste Format (brief T72): the Edit menu, the page, axis and legend context
//! menus, the Apply Formats window and the one undo step "Apply Theme".

use super::*;
use argos_core::Color;

fn edit_layer(h: &mut Harness<'static, ArgosApp>, change: impl FnOnce(&mut argos_core::Layer)) {
    let id = *h.state().graphs.keys().next().unwrap();
    h.state_mut().doc.apply("test edit", |p| change(&mut p.graph_mut(id).unwrap().layers[0]));
    settle(h);
}

/// Right-click on the page margin, outside every layer.
fn right_click_page(h: &mut Harness<'static, ArgosApp>) {
    let g = graph(h);
    let at = graph_ui(h).page_point(g.page.width_pt - 4.0, g.page.height_pt - 4.0).expect("page corner is drawn");
    right_click_at(h, at);
}

fn right_click_on(h: &mut Harness<'static, ArgosApp>, kind: ObjectKind) {
    let at = on(h, 0, kind);
    right_click_at(h, at);
}

/// Copy Format from the page menu that is open on the page margin.
fn page_copy(h: &mut Harness<'static, ArgosApp>, choice: &str) {
    right_click_page(h);
    pick(h, "Copy Format");
    pick(h, choice);
}

fn styled(h: &mut Harness<'static, ArgosApp>) {
    edit_layer(h, |l| {
        l.x_axis.color = Color::RED;
        l.x_axis.tick_font.color = Color::BLUE;
        l.x_axis.tick_font.size_pt = 22.0;
        l.x_axis.line_width_pt = 3.0;
        l.x_axis.min = Some(1.0);
        l.x_axis.max = Some(3.0);
        l.background = Some(Color::rgb(1, 2, 3));
    });
}

fn plain(h: &mut Harness<'static, ArgosApp>) {
    edit_layer(h, |l| {
        l.x_axis.color = Color::BLACK;
        l.x_axis.tick_font.color = Color::BLACK;
        l.x_axis.tick_font.size_pt = 10.0;
        l.x_axis.line_width_pt = 1.0;
        l.x_axis.min = None;
        l.x_axis.max = None;
        l.background = None;
    });
}

fn pick(h: &mut Harness<'static, ArgosApp>, label: &str) {
    menu_entry(h, label).click();
    settle(h);
}

fn disabled(h: &Harness<'static, ArgosApp>, label: &str) -> bool {
    menu_entry(h, label).accesskit_node().is_disabled()
}

#[test]
fn edit_menu_copy_format_all_then_paste_format_window_applies_in_one_undo_step() {
    let mut h = start(vec![data_file("fmt-edit")]);
    styled(&mut h);
    menu_path(&mut h, &["Edit", "Copy Format", "All"]);
    plain(&mut h);
    menu(&mut h, "Edit", "Paste Format...");
    click(&mut h, "Apply");
    let l = &graph(&h).layers[0];
    assert_eq!((l.x_axis.min, l.x_axis.max), (Some(1.0), Some(3.0)));
    assert_eq!((l.x_axis.color, l.x_axis.tick_font.color, l.x_axis.tick_font.size_pt), (Color::RED, Color::BLUE, 22.0));
    assert_eq!(l.x_axis.line_width_pt, 3.0);
    assert_eq!(l.background, Some(Color::rgb(1, 2, 3)));
    assert_eq!(h.state().doc.undo_label(), Some("Apply Theme"));
    click(&mut h, "Undo Apply");
    assert_eq!(graph(&h).layers[0].x_axis.color, Color::BLACK);
    click(&mut h, "Close");
    assert!(h.query_by_label("Apply").is_none(), "the window is closed");
}

#[test]
fn the_apply_formats_window_pastes_only_the_ticked_groups() {
    let mut h = start(vec![data_file("fmt-window")]);
    styled(&mut h);
    menu_path(&mut h, &["Edit", "Copy Format", "All"]);
    plain(&mut h);
    menu(&mut h, "Edit", "Paste Format...");
    click(&mut h, "Colors");
    click(&mut h, "Apply");
    let l = &graph(&h).layers[0];
    assert_eq!(l.x_axis.min, Some(1.0));
    assert_eq!(l.x_axis.color, Color::BLACK, "Colors is unticked");
    assert_eq!(l.x_axis.tick_font.size_pt, 22.0);
    // The same paste again changes nothing: no undo step.
    let undo = h.state().doc.undo_label().map(str::to_string);
    assert_eq!(undo.as_deref(), Some("Apply Theme"));
    let steps = h.state().doc.undo_label().map(str::to_string);
    click(&mut h, "Apply");
    assert_eq!(h.state().doc.undo_label().map(str::to_string), steps);
    menu(&mut h, "Edit", "Undo Apply Theme");
    assert_ne!(h.state().doc.undo_label(), Some("Apply Theme"), "the repeated paste made no step of its own");
}

#[test]
fn the_window_says_so_when_the_clipboard_is_empty() {
    let mut h = start(vec![data_file("fmt-empty")]);
    let before = h.state().doc.undo_label().map(str::to_string);
    menu(&mut h, "Edit", "Paste Format...");
    assert!(h.query_by_value("The clipboard holds no format.").is_some());
    assert!(disabled(&h, "Apply"));
    assert_eq!(h.state().doc.undo_label().map(str::to_string), before);
}

#[test]
fn page_menu_copy_colors_then_paste_format_changes_colours_only() {
    let mut h = start(vec![data_file("fmt-page")]);
    styled(&mut h);
    page_copy(&mut h, "Colors");
    plain(&mut h);
    right_click_page(&mut h);
    pick(&mut h, "Paste Format");
    let l = &graph(&h).layers[0];
    assert_eq!((l.x_axis.color, l.x_axis.tick_font.color), (Color::RED, Color::BLUE));
    assert_eq!(l.background, Some(Color::rgb(1, 2, 3)));
    assert_eq!(l.x_axis.tick_font.size_pt, 10.0, "no fonts");
    assert_eq!(l.x_axis.line_width_pt, 1.0, "no thickness");
    assert_eq!(l.x_axis.min, None, "no scales");
    assert_eq!(h.state().doc.undo_label(), Some("Apply Theme"));
    menu(&mut h, "Edit", "Undo Apply Theme");
    assert_eq!(graph(&h).layers[0].x_axis.color, Color::BLACK);
}

#[test]
fn page_menu_copy_format_lists_the_supported_choices() {
    let mut h = start(vec![data_file("fmt-pagelist")]);
    right_click_page(&mut h);
    pick(&mut h, "Copy Format");
    for label in [
        "Page Background",
        "Legend Translation Mode",
        "Dimensions",
        "Scales",
        "Colors",
        "Fonts",
        "Background",
        "All Style Formats",
        "All",
    ] {
        assert!(!disabled(&h, label), "{label} is enabled");
    }
}

#[test]
fn page_legend_translation_paste_keeps_the_target_legend_and_other_format() {
    use argos_core::graph::{LegendTranslation, LegendTranslationMode};

    let mut h = start(vec![data_file("fmt-legend-translation")]);
    let id = *h.state().graphs.keys().next().unwrap();
    let translation = LegendTranslation { mode: LegendTranslationMode::Custom, custom_format: "Curve @LL".into() };
    h.state_mut().doc.apply("source", |p| {
        let g = p.graph_mut(id).unwrap();
        g.page.style.legend_translation = translation.clone();
        g.layers[0].legend.text = Some(r"Source \l(1) %(1)".into());
    });
    settle(&mut h);
    page_copy(&mut h, "Legend Translation Mode");

    h.state_mut().doc.apply("target", |p| {
        let g = p.graph_mut(id).unwrap();
        g.page.style.legend_translation = LegendTranslation::default();
        g.layers[0].legend.text = Some(r"Target \l(1) %(1)".into());
        g.layers[0].legend.font.color = Color::BLUE;
        g.page.background = Color::BLUE;
    });
    settle(&mut h);
    let target = graph(&h).clone();
    let mut expected = target.clone();
    expected.page.style.legend_translation = translation;

    right_click_page(&mut h);
    pick(&mut h, "Paste Format");
    assert_eq!(graph(&h), &expected);
    assert_eq!(h.state().doc.undo_label(), Some("Apply Theme"));
    menu(&mut h, "Edit", "Undo Apply Theme");
    assert_eq!(graph(&h), &target);

    menu(&mut h, "Edit", "Paste Format...");
    click(&mut h, "Apply");
    assert_eq!(graph(&h), &expected);
    click(&mut h, "Undo Apply");
    assert_eq!(graph(&h), &target);
}

#[test]
fn page_copy_format_page_background_gives_another_graph_the_page_colour() {
    let mut h = start(vec![data_file("fmt-pagebg")]);
    let id = *h.state().graphs.keys().next().unwrap();
    h.state_mut().doc.apply("colour", |p| p.graph_mut(id).unwrap().page.background = Color::rgb(250, 240, 200));
    settle(&mut h);
    page_copy(&mut h, "Page Background");
    let width = graph(&h).page.width_pt;
    h.state_mut().doc.apply("plain", |p| {
        let g = p.graph_mut(id).unwrap();
        g.page.background = Color::WHITE;
        g.page.width_pt = width + 50.0;
    });
    settle(&mut h);
    right_click_page(&mut h);
    pick(&mut h, "Paste Format");
    let g = graph(&h);
    assert_eq!(g.page.background, Color::rgb(250, 240, 200));
    assert_eq!(g.page.width_pt, width + 50.0, "only the colour pastes");
}

#[test]
fn page_menu_paste_format_is_greyed_until_something_is_copied() {
    let mut h = start(vec![data_file("fmt-nopaste")]);
    right_click_page(&mut h);
    assert!(disabled(&h, "Paste Format"));
}

#[test]
fn page_menu_copy_dimensions_and_all_style_formats() {
    let mut h = start(vec![data_file("fmt-dims")]);
    edit_layer(&mut h, |l| {
        l.frame.left = 0.3;
        l.frame.width = 0.4;
        l.x_axis.max = Some(50.0);
    });
    page_copy(&mut h, "Dimensions");
    edit_layer(&mut h, |l| l.frame.left = 0.1);
    right_click_page(&mut h);
    pick(&mut h, "Paste Format");
    assert_eq!(graph(&h).layers[0].frame.left, 0.3);
    assert_eq!(graph(&h).layers[0].x_axis.max, Some(50.0), "the scale was not touched");
    // All Style Formats holds no dimensions, no scales and no text.
    styled(&mut h);
    page_copy(&mut h, "All Style Formats");
    plain(&mut h);
    edit_layer(&mut h, |l| l.frame.left = 0.2);
    right_click_page(&mut h);
    pick(&mut h, "Paste Format");
    let l = &graph(&h).layers[0];
    assert_eq!((l.x_axis.color, l.x_axis.tick_font.size_pt, l.x_axis.line_width_pt), (Color::RED, 22.0, 3.0));
    assert_eq!(l.frame.left, 0.2);
    assert_eq!(l.x_axis.min, None);
}

#[test]
fn axis_menu_copy_format_all_then_paste_format_to_all_changes_only_that_axis() {
    let mut h = start(vec![data_file("fmt-axis")]);
    styled(&mut h);
    edit_layer(&mut h, |l| l.y_axis.max = Some(99.0));
    let y_before = graph(&h).layers[0].y_axis.clone();
    right_click_on(&mut h, ObjectKind::XAxis);
    pick(&mut h, "Copy Format");
    assert!(!disabled(&h, "Styles"));
    assert!(!disabled(&h, "Dimensions"));
    assert!(!disabled(&h, "Scales"));
    pick(&mut h, "All");
    plain(&mut h);
    right_click_on(&mut h, ObjectKind::XAxis);
    pick(&mut h, "Paste Format To");
    assert!(!disabled(&h, "Tick Direction") && !disabled(&h, "Title Text"), "the finer groups paste (T171)");
    assert!(!disabled(&h, "Title Dimensions"));
    pick(&mut h, "All");
    let l = &graph(&h).layers[0];
    assert_eq!((l.x_axis.min, l.x_axis.max), (Some(1.0), Some(3.0)));
    assert_eq!((l.x_axis.color, l.x_axis.tick_font.color, l.x_axis.tick_font.size_pt), (Color::RED, Color::BLUE, 22.0));
    assert_eq!(l.y_axis, y_before, "the other axis is untouched");
    assert_eq!(l.background, None, "the layer is untouched");
    assert_eq!(h.state().doc.undo_label(), Some("Apply Theme"));
}

#[test]
fn axis_title_dimensions_work_in_the_context_menu_and_apply_formats() {
    let mut h = start(vec![data_file("fmt-axis-title-dimensions")]);
    edit_layer(&mut h, |layer| {
        layer.x_axis.title_offset_pt = (7.0, -4.0);
        layer.x_axis.title_rotation_deg = Some(31.0);
        layer.x_axis.title = Some("Source title".into());
        layer.x_axis.title_font.size_pt = 26.0;
        layer.y_axis.title = Some("Target title".into());
    });
    right_click_on(&mut h, ObjectKind::XAxis);
    pick(&mut h, "Copy Format");
    pick(&mut h, "Styles");
    right_click_on(&mut h, ObjectKind::YAxis);
    pick(&mut h, "Paste Format To");
    assert!(disabled(&h, "Title Dimensions"));
    close_menus(&mut h);

    let before = graph(&h).clone();
    let revision = h.state().doc.revision();
    right_click_on(&mut h, ObjectKind::XAxis);
    pick(&mut h, "Copy Format");
    pick(&mut h, "Dimensions");
    assert_eq!(h.state().doc.revision(), revision);

    let mut expected = before.clone();
    expected.layers[0].y_axis.title_offset_pt = (7.0, -4.0);
    right_click_on(&mut h, ObjectKind::YAxis);
    pick(&mut h, "Paste Format To");
    pick(&mut h, "Title Dimensions");
    assert_eq!(graph(&h), &expected);
    menu(&mut h, "Edit", "Undo Apply Theme");
    assert_eq!(graph(&h), &before);

    h.state_mut().graphs.values_mut().next().unwrap().selected = None;
    menu(&mut h, "Edit", "Paste Format...");
    click(&mut h, "All");
    assert!(!h.get_by_label("Title Dimensions").accesskit_node().is_disabled());
    assert!(h.get_by_label("Line").accesskit_node().is_disabled(), "the copy holds dimensions only");
    click(&mut h, "Title Dimensions");
    click(&mut h, "Left Axes");
    click(&mut h, "Apply");
    assert_eq!(graph(&h), &expected);
    click(&mut h, "Undo Apply");
    assert_eq!(graph(&h), &before);
}

#[test]
fn the_clipboard_kind_chooses_the_paste_menu() {
    let mut h = start(vec![data_file("fmt-kinds")]);
    right_click_on(&mut h, ObjectKind::XAxis);
    assert!(not_toolbar(&h, "Paste Format To").is_empty(), "nothing copied");
    pick(&mut h, "Copy Format");
    pick(&mut h, "All");
    right_click_page(&mut h);
    assert!(h.query_by_label("Paste Format").is_none());
    pick(&mut h, "Paste Format To");
    assert!(!disabled(&h, "Bottom Axes") && !disabled(&h, "All Axes"), "the axis targets paste (T174)");
    // A graph format gives the axis menu no Paste Format To (no axis selected, so Edit copies the graph).
    h.state_mut().graphs.values_mut().next().unwrap().selected = None;
    menu_path(&mut h, &["Edit", "Copy Format", "All"]);
    right_click_on(&mut h, ObjectKind::XAxis);
    assert!(not_toolbar(&h, "Paste Format To").is_empty());
}

#[test]
fn legend_menu_copies_and_pastes_styles_as_one_undo_step() {
    use argos_core::graph::{Font, LegendPosition};

    let mut h = start(vec![data_file("fmt-legend")]);
    edit_layer(&mut h, |l| {
        l.legend.font = Font { color: Color::RED, bold: true, ..Font::new("Arial", 16.0) };
        l.legend.frame = true;
        l.legend.background = Some(Color::rgb(246, 225, 200));
    });
    let source = graph(&h).clone();
    right_click_on(&mut h, ObjectKind::Legend);
    assert!(not_toolbar(&h, "Paste Format To").is_empty());
    pick(&mut h, "Copy Format");
    assert!(!disabled(&h, "Styles"));
    for label in ["Dimensions", "All"] {
        assert!(!disabled(&h, label), "{label} copies too (T179)");
    }
    let revision = h.state().doc.revision();
    pick(&mut h, "Styles");
    assert_eq!(h.state().doc.revision(), revision);
    assert_eq!(graph(&h), &source);
    assert_eq!(crate::format_clip_ui::kind(), Some(crate::format_clip_ui::ClipKind::Legend));

    edit_layer(&mut h, |l| {
        l.legend.font = Font { color: Color::BLUE, ..Font::new("Arial", 9.0) };
        l.legend.frame = false;
        l.legend.background = None;
        l.legend.position = LegendPosition::ManualTopLeft { x: 0.55, y: 0.2 };
        l.legend.text = Some(r"Target \l(1) %(1)".into());
        l.legend.columns = 2;
    });
    let before = graph(&h).clone();
    let mut expected = before.clone();
    let (from, to) = (&source.layers[0].legend, &mut expected.layers[0].legend);
    to.font.clone_from(&from.font);
    to.frame = from.frame;
    to.background = from.background;
    // A Styles copy lists Rotation, Colors, Fonts, Background | All (Origin, graphing 26.20).
    right_click_on(&mut h, ObjectKind::Legend);
    pick(&mut h, "Paste Format To");
    assert!(disabled(&h, "Rotation"), "Argos legends have no rotation");
    for label in ["Colors", "Fonts", "Background", "All"] {
        assert!(!disabled(&h, label), "{label}");
    }
    for label in ["Styles", "Dimensions", "Text", "Script"] {
        assert!(h.query_by_label(label).is_none(), "{label} is not listed");
    }
    pick(&mut h, "All");
    assert_eq!(graph(&h), &expected);
    right_click_on(&mut h, ObjectKind::Legend);
    pick(&mut h, "Paste Format To");
    pick(&mut h, "All");
    assert_eq!(graph(&h), &expected);
    menu(&mut h, "Edit", "Undo Apply Theme");
    assert_eq!(graph(&h), &before);
    menu(&mut h, "Edit", "Redo Apply Theme");
    assert_eq!(graph(&h), &expected);
}

#[test]
fn legend_copy_all_leaves_the_page_translation_mode_and_is_one_undo_step() {
    use argos_core::graph::{Font, LegendPosition, LegendTranslation, LegendTranslationMode};

    let mut h = start(vec![data_file("fmt-legend-all-translation")]);
    let id = *h.state().graphs.keys().next().unwrap();
    h.state_mut().doc.apply("source", |p| {
        let g = p.graph_mut(id).unwrap();
        g.page.style.legend_translation =
            LegendTranslation { mode: LegendTranslationMode::Custom, custom_format: "Curve @LL".into() };
        g.page.background = Color::RED;
        g.layers[0].legend.font = Font { color: Color::RED, ..Font::new("Arial", 16.0) };
        g.layers[0].legend.text = Some(r"\l(1) %(1)".into());
    });
    settle(&mut h);
    let source = graph(&h).clone();
    let at = legend_at(&h);
    right_click_on(&mut h, ObjectKind::Legend);
    pick(&mut h, "Copy Format");
    let revision = h.state().doc.revision();
    pick(&mut h, "All");
    assert_eq!(h.state().doc.revision(), revision);

    h.state_mut().doc.apply("target", |p| {
        let g = p.graph_mut(id).unwrap();
        g.page.style.legend_translation.mode = LegendTranslationMode::ShortName;
        g.page.style.legend_translation.custom_format = "receiver format".into();
        g.page.background = Color::BLUE;
        g.layers[0].legend.font = Font { color: Color::BLUE, ..Font::new("Arial", 9.0) };
        g.layers[0].legend.position = LegendPosition::ManualTopLeft { x: 0.55, y: 0.2 };
        g.layers[0].legend.text = Some(r"Receiver \l(1) %(1)".into());
        g.layers[0].legend.columns = 2;
    });
    settle(&mut h);
    let before = graph(&h).clone();
    let mut expected = before.clone();
    expected.layers[0].legend = source.layers[0].legend.clone();
    expected.layers[0].legend.position = LegendPosition::ManualTopLeft { x: at.0, y: at.1 };
    right_click_on(&mut h, ObjectKind::Legend);
    pick(&mut h, "Paste Format To");
    assert!(disabled(&h, "Rotation") && disabled(&h, "Script"));
    for label in ["Colors", "Fonts", "Background", "Styles", "Dimensions", "Text"] {
        assert!(!disabled(&h, label), "{label}");
    }
    pick(&mut h, "All");
    assert_eq!(graph(&h), &expected);
    assert_eq!(h.state().doc.undo_label(), Some("Apply Theme"));
    menu(&mut h, "Edit", "Undo Apply Theme");
    assert_eq!(graph(&h), &before);
    menu(&mut h, "Edit", "Redo Apply Theme");
    assert_eq!(graph(&h), &expected);
}

#[test]
fn edit_menu_copy_format_lists_nine_choices_all_enabled() {
    let mut h = start(vec![data_file("fmt-editlist")]);
    menu(&mut h, "Edit", "Copy Format");
    for label in [
        "All",
        "All Style Formats",
        "Colors",
        "Fonts",
        "Background",
        "Symbol/Line/Fill",
        "Dimensions",
        "Scales",
        "Text",
    ] {
        assert!(!disabled(&h, label), "{label} is enabled");
    }
}

#[test]
fn edit_copy_format_with_an_axis_selected_copies_the_axis_format() {
    let mut h = start(vec![data_file("fmt-editaxis")]);
    styled(&mut h);
    h.state_mut().graphs.values_mut().next().unwrap().selected = Some((0, ObjectKind::XAxis));
    settle(&mut h);
    menu_path(&mut h, &["Edit", "Copy Format", "All"]);
    assert_eq!(crate::format_clip_ui::kind(), Some(crate::format_clip_ui::ClipKind::Axis));
}

#[test]
fn the_window_follows_the_clipboard_while_it_is_open() {
    let mut h = start(vec![data_file("fmt-sync")]);
    menu_path(&mut h, &["Edit", "Copy Format", "Fonts"]);
    menu(&mut h, "Edit", "Paste Format...");
    assert!(h.query_by_label("Background").is_none());
    menu_path(&mut h, &["Edit", "Copy Format", "All"]);
    settle(&mut h);
    assert!(h.query_by_label("Background").is_some(), "the check boxes follow the new clip");
}

#[test]
fn axis_paste_format_to_line_takes_only_the_line_of_the_copied_axis() {
    let mut h = start(vec![data_file("fmt-axis-groups")]);
    styled(&mut h);
    edit_layer(&mut h, |l| l.x_axis.title = Some("Copied title".into()));
    right_click_on(&mut h, ObjectKind::XAxis);
    pick(&mut h, "Copy Format");
    pick(&mut h, "All");
    let before = graph(&h).layers[0].y_axis.clone();
    right_click_on(&mut h, ObjectKind::YAxis);
    pick(&mut h, "Paste Format To");
    pick(&mut h, "Line");
    let y = graph(&h).layers[0].y_axis.clone();
    assert_eq!((y.color, y.line_width_pt), (Color::RED, 3.0), "the line takes the copy");
    assert_eq!(y.tick_font, before.tick_font, "tick labels stay");
    assert_eq!((y.min, y.max), (before.min, before.max), "the scale stays");
    assert_eq!(h.state().doc.undo_label(), Some("Apply Theme"), "one undo step, as the other pastes");
    right_click_on(&mut h, ObjectKind::YAxis);
    pick(&mut h, "Paste Format To");
    pick(&mut h, "Title Text");
    assert_eq!(graph(&h).layers[0].y_axis.title.as_deref(), Some("Copied title"));
}

#[test]
fn page_paste_format_to_all_axes_gives_every_axis_the_copied_thickness() {
    let mut h = start(vec![data_file("fmt-page-axes")]);
    styled(&mut h);
    right_click_on(&mut h, ObjectKind::XAxis);
    pick(&mut h, "Copy Format");
    pick(&mut h, "Styles");
    edit_layer(&mut h, |l| l.x_axis.line_width_pt = 1.0);
    let before = graph(&h).layers[0].clone();
    right_click_page(&mut h);
    pick(&mut h, "Paste Format To");
    pick(&mut h, "All Axes");
    pick(&mut h, "Thickness");
    let l = &graph(&h).layers[0];
    assert_eq!((l.x_axis.line_width_pt, l.y_axis.line_width_pt), (3.0, 3.0));
    assert_eq!(l.y_axis.color, before.y_axis.color, "Thickness leaves the colours");
    assert_eq!(h.state().doc.undo_label(), Some("Apply Theme"));
}

#[test]
fn page_paste_format_to_all_lists_the_measured_kinds_and_pastes_what_origin_pasted() {
    let mut h = start(vec![data_file("fmt-page-all")]);
    styled(&mut h);
    right_click_on(&mut h, ObjectKind::XAxis);
    pick(&mut h, "Copy Format");
    pick(&mut h, "Styles");
    edit_layer(&mut h, |l| {
        l.x_axis.line_width_pt = 1.0;
        l.y_axis.line_width_pt = 1.0;
        l.x_axis.color = Color::BLACK;
    });
    let before = graph(&h).layers[0].clone();
    right_click_page(&mut h);
    pick(&mut h, "Paste Format To");
    pick(&mut h, "All");
    for label in ["Color", "Line Style", "Line Width", "Border", "Fill", "Fonts"] {
        assert!(!disabled(&h, label), "{label} is enabled, as in Origin");
    }
    // Color changes nothing for an axis format (measured): no undo step either.
    let undo = h.state().doc.undo_label().map(str::to_string);
    pick(&mut h, "Color");
    assert_eq!(graph(&h).layers[0].x_axis.color, before.x_axis.color);
    assert_eq!(h.state().doc.undo_label().map(str::to_string), undo);
    // Line Width gives every axis the copied thickness and nothing else.
    right_click_page(&mut h);
    pick(&mut h, "Paste Format To");
    pick(&mut h, "All");
    pick(&mut h, "Line Width");
    let l = &graph(&h).layers[0];
    assert_eq!((l.x_axis.line_width_pt, l.y_axis.line_width_pt), (3.0, 3.0));
    assert_eq!(l.x_axis.color, before.x_axis.color, "the colour stays");
    assert_eq!(h.state().doc.undo_label(), Some("Apply Theme"));
}

#[test]
fn legend_copy_format_dimensions_pastes_only_the_place_and_columns() {
    use argos_core::graph::LegendPosition;
    let mut h = start(vec![data_file("fmt-legend-dims")]);
    edit_layer(&mut h, |l| {
        l.legend.position = LegendPosition::Manual { x: 0.25, y: 0.6 };
        l.legend.columns = 2;
    });
    let source = legend_at(&h);
    right_click_on(&mut h, ObjectKind::Legend);
    pick(&mut h, "Copy Format");
    pick(&mut h, "Dimensions");
    edit_layer(&mut h, |l| {
        l.legend.position = LegendPosition::TopRight;
        l.legend.columns = 1;
        l.legend.frame = !l.legend.frame;
    });
    let frame = graph(&h).layers[0].legend.frame;
    right_click_on(&mut h, ObjectKind::Legend);
    pick(&mut h, "Paste Format To");
    for label in ["Rotation", "Colors", "Styles"] {
        assert!(h.query_by_label(label).is_none(), "a Dimensions copy lists Dimensions | All, not {label}");
    }
    pick(&mut h, "Dimensions");
    let l = &graph(&h).layers[0].legend;
    assert_eq!((l.position, l.columns), (LegendPosition::ManualTopLeft { x: source.0, y: source.1 }, 2));
    assert_eq!(l.frame, frame, "the frame is a style");
    assert_eq!(h.state().doc.undo_label(), Some("Apply Theme"));
}

/// The drawn legend's top-left corner in fractions of the layer frame.
fn legend_at(h: &Harness<'static, ArgosApp>) -> (f64, f64) {
    let id = *h.state().graphs.keys().next().unwrap();
    crate::format_clip_ui::legend_top_left(h.state().doc.project(), id, 0).expect("a drawn legend")
}

#[test]
fn a_legend_dimensions_paste_keeps_the_top_left_corner_of_a_legend_of_another_size() {
    use argos_core::graph::LegendPosition;
    let mut h = start(vec![data_file("fmt-legend-corner")]);
    // A centred (dragged) place and a corner preset: neither is stored by its top-left corner.
    for place in [LegendPosition::Manual { x: 0.3, y: 0.55 }, LegendPosition::BottomRight] {
        for (page, label) in [(false, "Dimensions"), (true, "All Legends")] {
            edit_layer(&mut h, |l| {
                l.legend.position = place;
                l.legend.frame = true;
                l.legend.font.size_pt = 10.0;
                l.legend.text = None;
            });
            let source = legend_at(&h);
            right_click_on(&mut h, ObjectKind::Legend);
            pick(&mut h, "Copy Format");
            pick(&mut h, "Dimensions");
            edit_layer(&mut h, |l| {
                l.legend.position = LegendPosition::TopLeft;
                l.legend.font.size_pt = 24.0;
                l.legend.text = Some("a much longer legend entry than before".into());
            });
            assert_ne!(legend_at(&h), source);
            if page {
                right_click_page(&mut h);
            } else {
                right_click_on(&mut h, ObjectKind::Legend);
            }
            pick(&mut h, "Paste Format To");
            if page {
                pick(&mut h, label);
            }
            pick(&mut h, "Dimensions");
            let target = legend_at(&h);
            assert!(
                (target.0 - source.0).abs() < 1e-6 && (target.1 - source.1).abs() < 1e-6,
                "{place:?} through {label}: {target:?}, source {source:?}"
            );
        }
    }
}

#[test]
fn a_legend_format_gives_the_axis_menu_colour_and_fonts() {
    use argos_core::graph::Font;
    let mut h = start(vec![data_file("fmt-legend-axis")]);
    edit_layer(&mut h, |l| l.legend.font = Font { color: Color::RED, ..Font::new("Times New Roman", 22.0) });
    right_click_on(&mut h, ObjectKind::Legend);
    pick(&mut h, "Copy Format");
    pick(&mut h, "All");
    let before = graph(&h).layers[0].clone();
    right_click_on(&mut h, ObjectKind::XAxis);
    pick(&mut h, "Paste Format To");
    for label in ["Color", "Line Style", "Line Width", "Border", "Fill", "Fonts", "All"] {
        assert!(!disabled(&h, label), "{label} is enabled, as in Origin");
    }
    assert!(h.query_by_label("Tick Direction").is_none(), "not the axis format's list");
    pick(&mut h, "Color");
    let l = &graph(&h).layers[0];
    assert_eq!(
        (l.x_axis.color, l.x_axis.tick_font.color, l.x_axis.title_font.color),
        (Color::RED, Color::RED, Color::RED)
    );
    assert_eq!(l.x_axis.tick_font.size_pt, before.x_axis.tick_font.size_pt, "no fonts");
    assert_eq!(l.y_axis, before.y_axis);
    assert_eq!(h.state().doc.undo_label(), Some("Apply Theme"));
    right_click_on(&mut h, ObjectKind::XAxis);
    pick(&mut h, "Paste Format To");
    pick(&mut h, "Fonts");
    let l = &graph(&h).layers[0];
    assert_eq!((l.x_axis.tick_font.size_pt, l.x_axis.title_font.size_pt), (22.0, 22.0));
    assert_eq!(l.legend, before.legend);
}

#[test]
fn a_legend_format_gives_the_page_menu_all_legends_and_all() {
    use argos_core::graph::Font;
    let mut h = start(vec![data_file("fmt-legend-page")]);
    edit_layer(&mut h, |l| l.legend.font = Font { color: Color::RED, ..Font::new("Arial", 22.0) });
    right_click_on(&mut h, ObjectKind::Legend);
    pick(&mut h, "Copy Format");
    pick(&mut h, "Styles");
    edit_layer(&mut h, |l| l.legend.font = Font { color: Color::BLUE, ..Font::new("Arial", 9.0) });
    right_click_page(&mut h);
    assert!(h.query_by_label("Paste Format").is_none());
    pick(&mut h, "Paste Format To");
    pick(&mut h, "All Legends");
    pick(&mut h, "Fonts");
    let l = &graph(&h).layers[0];
    assert_eq!((l.legend.font.size_pt, l.legend.font.color), (22.0, Color::BLUE));
    assert_ne!(l.x_axis.tick_font.size_pt, 22.0, "All Legends leaves the axes");
    right_click_page(&mut h);
    pick(&mut h, "Paste Format To");
    pick(&mut h, "All");
    pick(&mut h, "Color");
    let l = &graph(&h).layers[0];
    assert_eq!([l.legend.font.color, l.x_axis.color, l.y_axis.color], [Color::RED; 3]);
}

#[test]
fn a_plot_menu_pastes_the_line_width_of_a_copied_axis_format() {
    let mut h = start(vec![data_file("fmt-plot")]);
    right_click_on(&mut h, ObjectKind::Plot(0));
    assert!(!disabled(&h, "Copy Format"));
    assert!(not_toolbar(&h, "Paste Format To").is_empty(), "nothing copied");
    key(&mut h, egui::Key::Escape);
    edit_layer(&mut h, |l| l.x_axis.line_width_pt = 4.0);
    right_click_on(&mut h, ObjectKind::XAxis);
    pick(&mut h, "Copy Format");
    pick(&mut h, "All");
    let before = graph(&h).layers[0].plots[0].clone();
    right_click_on(&mut h, ObjectKind::Plot(0));
    pick(&mut h, "Paste Format To");
    for label in ["Color", "Line Style", "Line Width", "Border", "Fill", "Fonts", "All"] {
        assert!(!disabled(&h, label), "{label} is enabled, as in Origin");
    }
    pick(&mut h, "Line Width");
    let after = &graph(&h).layers[0].plots[0];
    assert_eq!(after.line.width_pt, 4.0);
    assert_eq!(after.line.color, before.line.color);
    assert_eq!(h.state().doc.undo_label(), Some("Apply Theme"));
}

#[test]
fn a_copied_plot_format_pastes_onto_a_plot_an_axis_and_the_page() {
    let mut h = start(vec![data_file("fmt-plot-copy")]);
    let set = |h: &mut Harness<'static, ArgosApp>, color: Color, width: f64| {
        edit_layer(h, move |l| {
            l.plots[0].line.color = color;
            l.plots[0].line.width_pt = width;
        });
    };
    set(&mut h, Color::RED, 4.0);
    let undo = h.state().doc.undo_label().map(str::to_string);
    right_click_on(&mut h, ObjectKind::Plot(0));
    pick(&mut h, "Copy Format");
    assert_eq!(h.state().doc.undo_label().map(str::to_string), undo, "copying is no edit");
    set(&mut h, Color::BLACK, 1.0);
    // The plot: the twelve entries of a plot format.
    right_click_on(&mut h, ObjectKind::Plot(0));
    pick(&mut h, "Paste Format To");
    for part in argos_core::format_clip::PlotPart::ALL {
        assert!(!disabled(&h, part.label()), "{part:?}");
    }
    pick(&mut h, "Line Width");
    let l = graph(&h).layers[0].clone();
    assert_eq!((l.plots[0].line.width_pt, l.plots[0].line.color), (4.0, Color::BLACK));
    assert_eq!(h.state().doc.undo_label(), Some("Apply Theme"));
    // One axis: no Border and no Fill.
    right_click_on(&mut h, ObjectKind::XAxis);
    pick(&mut h, "Paste Format To");
    assert!(h.query_by_label("Border").is_none() && h.query_by_label("Symbol Size").is_none());
    pick(&mut h, "Color");
    let l = graph(&h).layers[0].clone();
    assert_eq!((l.x_axis.color, l.y_axis.color), (Color::RED, Color::BLACK));
    // The page: its plots, then all with the axes.
    right_click_page(&mut h);
    pick(&mut h, "Paste Format To");
    pick(&mut h, "All Line Symbol Group Plots");
    pick(&mut h, "Plot Colors");
    let l = graph(&h).layers[0].clone();
    assert_eq!((l.plots[0].line.color, l.y_axis.color), (Color::RED, Color::BLACK));
    right_click_page(&mut h);
    pick(&mut h, "Paste Format To");
    pick(&mut h, "All");
    pick(&mut h, "Line Width");
    let l = graph(&h).layers[0].clone();
    assert_eq!([l.x_axis.line_width_pt, l.y_axis.line_width_pt], [4.0; 2]);
    assert_eq!(l.y_axis.color, Color::BLACK);
    // The legend offers nothing for a plot format.
    right_click_on(&mut h, ObjectKind::Legend);
    assert!(not_toolbar(&h, "Paste Format To").is_empty());
}
