//! The graph page's Send Graphs to PowerPoint... (T232, graphing.md 17.11).

use super::*;

#[test]
fn send_graphs_to_powerpoint_picks_the_graphs_and_writes_one_slide_each() {
    let entries = menus::graph_page_menu(0, (100.0, 80.0));
    assert!(entries.iter().any(|e| matches!(e, menus::Entry::Item(i)
        if i.label == "Send Graphs to PowerPoint..." && i.cmd == Some(menus::Cmd::SendGraphsToPowerPoint))));
    let mut h = start(vec![data_file("send-ppt")]);
    let graph = project(&h).graphs().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::SendGraphsToPowerPoint(graph), &ctx);
    settle(&mut h);
    assert_eq!(h.state().send_ppt.as_ref().unwrap().chosen(), vec![graph], "the active graph by default");
    click(&mut h, "All graphs in the project (1)");
    assert!(h.state().send_ppt.as_ref().unwrap().all_graphs);
    click(&mut h, "Cancel");
    assert!(h.state().send_ppt.is_none());

    let dir = std::env::temp_dir().join(format!("argos-app-send-ppt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("graphs.pptx");
    h.state_mut().apply(Action::WriteGraphDocument { graphs: vec![graph, graph], path: path.clone() }, &ctx);
    // The part names stand uncompressed in the zip's directory.
    let bytes = std::fs::read(&path).unwrap();
    let has = |name: &str| bytes.windows(name.len()).any(|w| w == name.as_bytes());
    assert!(has("ppt/slides/slide2.xml") && has("ppt/media/image2.png") && !has("ppt/slides/slide3.xml"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_word_choice_writes_a_docx_with_a_page_per_graph() {
    let mut h = start(vec![data_file("send-word")]);
    let graph = project(&h).graphs().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::SendGraphsToPowerPoint(graph), &ctx);
    settle(&mut h);
    assert!(!h.state().send_ppt.as_ref().unwrap().word, "PowerPoint by default");
    click(&mut h, "Word (.docx)");
    assert!(h.state().send_ppt.as_ref().unwrap().word);
    click(&mut h, "Cancel");
    let dir = std::env::temp_dir().join(format!("argos-app-send-word-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("graphs.docx");
    h.state_mut().apply(Action::WriteGraphDocument { graphs: vec![graph, graph], path: path.clone() }, &ctx);
    let bytes = std::fs::read(&path).unwrap();
    let has = |name: &str| bytes.windows(name.len()).any(|w| w == name.as_bytes());
    assert!(has("word/document.xml") && has("word/media/image2.png") && !has("ppt/"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two graphs in the folder Runs, one in its subfolder Sub, the import's graph in the root (T232).
fn folder_graphs(h: &mut Harness<'static, ArgosApp>) -> (WindowId, Vec<WindowId>) {
    let import = project(h).graphs().next().unwrap().id;
    let (ids, _) = super::export_folder::three_graphs(h);
    let (a, b, c) = (ids[0], ids[1], ids[2]);
    h.state_mut().doc.apply("Folders", |p| {
        p.root.windows = vec![import];
        let sub = argos_core::project::Folder { name: "Sub".into(), windows: vec![c], ..Default::default() };
        p.root.folders.push(argos_core::project::Folder {
            name: "Runs".into(),
            windows: vec![a, b],
            folders: vec![sub],
            ..Default::default()
        });
    });
    settle(h);
    (import, vec![a, b])
}

#[test]
fn a_folder_sends_its_own_graphs_to_powerpoint() {
    let mut h = start(vec![data_file("send-folder")]);
    let (_, own) = folder_graphs(&mut h);
    let all: Vec<WindowId> = project(&h).graphs().map(|g| g.id).collect();
    right_click(&mut h, "Runs");
    click(&mut h, "Send Graphs to PowerPoint...");
    let d = h.state().send_ppt.as_ref().expect("the window opens for the folder");
    assert_eq!(d.chosen(), own, "the folder's own graphs, not those of its subfolder");
    click(&mut h, "All graphs in the project (4)");
    assert_eq!(h.state().send_ppt.as_ref().unwrap().chosen(), all);
    click(&mut h, "Cancel");
    assert!(h.state().send_ppt.is_none());
}

#[test]
fn an_empty_folder_opens_nothing() {
    let mut h = start(vec![data_file("send-folder-empty")]);
    folder_graphs(&mut h);
    h.state_mut().doc.apply("Empty folder", |p| {
        p.root.folders.push(argos_core::project::Folder { name: "Empty".into(), ..Default::default() });
    });
    settle(&mut h);
    right_click(&mut h, "Empty");
    // The item is there, disabled: a folder without graphs has nothing to send.
    assert!(h.get_by_label("Send Graphs to PowerPoint...").accesskit_node().is_disabled());
    assert!(h.state().send_ppt.is_none(), "no graph, no window");
}

#[test]
fn a_folder_that_no_longer_exists_opens_nothing_and_does_not_panic() {
    let mut h = start(vec![data_file("send-folder-gone")]);
    folder_graphs(&mut h);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::SendFolderGraphsToPowerPoint(vec![7, 3]), &ctx);
    settle(&mut h);
    assert!(h.state().send_ppt.is_none());
}
