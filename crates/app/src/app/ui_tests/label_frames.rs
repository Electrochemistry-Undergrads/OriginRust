use super::*;
use sheaf_core::graph::LabelFrame;

#[test]
fn label_frames_and_margins_follow_group_editing_cancel_apply_and_history() {
    let mut h = start(vec![data_file("label-frames")]);
    let open = |h: &mut Harness<'static, SheafApp>| {
        open_props(h, 0, PropsTab::Plots, Some(0));
        click(h, "Label");
    };
    let frame = |h: &mut Harness<'static, SheafApp>, name: &str| {
        click(h, "Frame");
        click(h, name);
    };
    open(&mut h);
    assert!(is_disabled(&h, "Frame"));
    assert!(is_disabled(&h, "Margin (% Font Height)"));
    click(&mut h, "Enable");
    frame(&mut h, "Box");
    click(&mut h, "Margin (% Font Height)");
    key_with(&mut h, egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("20".into()));
    settle(&mut h);
    key(&mut h, egui::Key::Enter);
    assert!(
        graph(&h).layers[0]
            .plots
            .iter()
            .all(|p| p.decor.labels.frame == LabelFrame::Box && p.decor.labels.margin_percent == 20.0)
    );
    click(&mut h, "Cancel");
    assert_eq!(graph(&h).layers[0].plots[0].decor.labels.frame, LabelFrame::None);
    open(&mut h);
    click(&mut h, "Enable");
    frame(&mut h, "Shadow");
    click(&mut h, "Apply");
    frame(&mut h, "Box");
    click(&mut h, "Cancel");
    assert_eq!(graph(&h).layers[0].plots[0].decor.labels.frame, LabelFrame::Shadow);
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert_eq!(graph(&h).layers[0].plots[0].decor.labels.frame, LabelFrame::None);
    menu(&mut h, "Edit", "Redo Change graph settings");
    assert_eq!(graph(&h).layers[0].plots[0].decor.labels.frame, LabelFrame::Shadow);
}

fn leader_click(h: &mut Harness<'static, SheafApp>, name: &str) {
    h.get_by_label(name).scroll_to_me();
    settle(h);
    click(h, name);
}

fn leader_value(h: &mut Harness<'static, SheafApp>, name: &str, text: &str) {
    leader_click(h, name);
    key_with(h, egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.into()));
    settle(h);
    key(h, egui::Key::Enter);
}

#[test]
fn data_label_leaders_preview_cancel_apply_and_undo_restore_the_complete_project() {
    let data = data_file("label-leader-history");
    let mut h = start(vec![data.clone()]);
    let before = project(&h).clone();
    let id = graph(&h).id;
    let before_svg = sheaf_plot::render_svg(project(&h), id).unwrap();
    let open = |h: &mut Harness<'static, SheafApp>| {
        open_props(h, 0, PropsTab::Plots, Some(0));
        click(h, "Label");
    };
    open(&mut h);
    assert!(is_disabled(&h, "Show Leader Line if Offset Exceeds (%)"));
    leader_click(&mut h, "Enable");
    assert!(is_disabled(&h, "Leader threshold (%)"));
    leader_click(&mut h, "Show Leader Line if Offset Exceeds (%)");
    leader_value(&mut h, "Leader threshold (%)", "0");
    leader_value(&mut h, "Leader width (pt)", "1.5");
    assert!(
        graph(&h).layers[0]
            .plots
            .iter()
            .all(|p| p.decor.labels.leader.enabled && p.decor.labels.leader.width_pt == 1.5)
    );
    click(&mut h, "Cancel");
    assert_eq!(project(&h), &before);
    open(&mut h);
    leader_click(&mut h, "Enable");
    leader_click(&mut h, "Show Leader Line if Offset Exceeds (%)");
    leader_value(&mut h, "Leader threshold (%)", "0");
    click(&mut h, "Apply");
    let committed = project(&h).clone();
    let after_svg = sheaf_plot::render_svg(project(&h), id).unwrap();
    assert_ne!(after_svg, before_svg);
    let mut without_leaders = committed.clone();
    for plot in &mut without_leaders.graph_mut(id).unwrap().layers[0].plots {
        plot.decor.labels.leader.enabled = false;
    }
    assert_ne!(after_svg, sheaf_plot::render_svg(&without_leaders, id).unwrap(), "enabled leaders reach export");
    leader_value(&mut h, "Leader threshold (%)", "10");
    click(&mut h, "Cancel");
    assert_eq!(project(&h), &committed);
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert_eq!(project(&h), &before);
    assert_eq!(sheaf_plot::render_svg(project(&h), id).unwrap(), before_svg);
    menu(&mut h, "Edit", "Redo Change graph settings");
    assert_eq!(project(&h), &committed);
    let folder = data.parent().unwrap();
    std::fs::write(folder.join("label-leaders-before.svg"), before_svg).unwrap();
    std::fs::write(folder.join("label-leaders-after.svg"), after_svg).unwrap();
    println!("Label leader export artifacts: {}", folder.display());
}

#[test]
fn data_label_leaders_keep_disabled_preferences_in_a_native_project_round_trip() {
    let data = data_file("label-leader-roundtrip");
    let mut h = start(vec![data.clone()]);
    let id = graph(&h).id;
    let before_svg = sheaf_plot::render_svg(project(&h), id).unwrap();
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    click(&mut h, "Label");
    leader_click(&mut h, "Enable");
    leader_click(&mut h, "Show Leader Line if Offset Exceeds (%)");
    leader_value(&mut h, "Leader threshold (%)", "10");
    leader_value(&mut h, "Leader width (pt)", "1.5");
    leader_click(&mut h, "Automatic leader color");
    leader_click(&mut h, "Show Leader Line if Offset Exceeds (%)");
    leader_click(&mut h, "Enable");
    click(&mut h, "OK");
    let labels = &graph(&h).layers[0].plots[0].decor.labels;
    assert!(!labels.enable && !labels.leader.enabled);
    assert_eq!(labels.leader.threshold_percent, 10.0);
    assert_eq!(labels.leader.width_pt, 1.5);
    assert_eq!(labels.leader.color, Some(labels.font.color));
    let file = data.parent().unwrap().join("label-leaders-disabled.sheaf");
    sheaf_io::project_file::save(project(&h), &file).unwrap();
    let loaded = sheaf_io::project_file::load(&file).unwrap();
    assert_eq!(&loaded, project(&h));
    assert_eq!(sheaf_plot::render_svg(&loaded, id).unwrap(), before_svg);
}
