//! Select Graph(s) in Export Graphs: All in Active Folder (Open) and Specified, through the window (T250, T05).

use super::*;
use argos_core::project::Folder;
use argos_core::template::Template;

/// Three graphs plotted from the sample's two columns, named GraphA, GraphB and GraphC (no long names, so each
/// file is named by its short name); returns their ids and names. The import's own graph is left as it is.
fn three_graphs(h: &mut Harness<'static, ArgosApp>) -> (Vec<WindowId>, Vec<String>) {
    let ys: Vec<_> = {
        let b = project(h).workbooks().next().unwrap();
        b.sheet().y_columns().into_iter().map(|i| b.sheet().columns[i].id).collect()
    };
    let before = project(h).graphs().count();
    for k in 0..3 {
        h.state_mut().doc.apply("Plot", |p| p.plot_columns(Template::Line, &[ys[k % ys.len()]]).unwrap());
    }
    let names = ["GraphA", "GraphB", "GraphC"];
    let ids: Vec<WindowId> = project(h).graphs().skip(before).map(|g| g.id).collect();
    h.state_mut().doc.apply("Name graphs", |p| {
        for (&id, name) in ids.iter().zip(names) {
            let g = p.graph_mut(id).unwrap();
            g.name = name.into();
            g.long_name.clear();
        }
    });
    // The frame in which the new windows appear on the workspace.
    settle(h);
    (ids, names.map(String::from).to_vec())
}

/// Opens Export Graphs on graph `graph` as the Graph menu does, and sets the folder the files go to.
fn open_export(h: &mut Harness<'static, ArgosApp>, graph: WindowId, dir: &std::path::Path) {
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::ExportGraph(graph), &ctx);
    settle(h);
    assert!(h.state().export.is_some(), "the Export Graphs window is open");
    h.state_mut().export.as_mut().unwrap().set_path(dir);
}

#[test]
fn all_in_active_folder_open_exports_only_the_shown_graphs() {
    let mut h = start(vec![data_file("export-folder-open")]);
    let (ids, names) = three_graphs(&mut h);
    // The first two graphs are in the folder Runs; the third is in the root, outside it.
    h.state_mut().doc.apply("Folder", |p| {
        p.root.windows = vec![ids[2]];
        p.root.folders.push(Folder { name: "Runs".into(), windows: ids[..2].to_vec(), ..Default::default() });
    });
    h.state_mut().panels.explorer.folder = vec![0];
    // The second graph is hidden when the window opens; the window opens on the first.
    h.state_mut().workspace.hide(ids[1]);
    h.state_mut().focus(ids[0]);
    settle(&mut h);
    assert!(!h.state().workspace.is_shown(ids[1]), "the hidden graph is not shown before the window opens");
    let dir = save_dir("export-folder-open");
    open_export(&mut h, ids[0], &dir);
    h.get_by_value("Active Page").click();
    settle(&mut h);
    click(&mut h, "All in Active Folder (Open)");
    click(&mut h, "Apply");
    assert!(dir.join(format!("{}.png", names[0])).is_file(), "the shown graph is exported");
    assert!(!dir.join(format!("{}.png", names[1])).exists(), "the hidden graph is not exported");
    assert!(!dir.join(format!("{}.png", names[2])).exists(), "a graph outside the folder is not exported");
}

#[test]
fn specified_exports_the_ticked_graphs_and_nothing_else() {
    let mut h = start(vec![data_file("export-specified")]);
    let (ids, names) = three_graphs(&mut h);
    h.state_mut().focus(ids[0]);
    settle(&mut h);
    let dir = save_dir("export-specified");
    // The window opens on the first graph, which is ticked; the second is ticked too.
    open_export(&mut h, ids[0], &dir);
    h.get_by_value("Active Page").click();
    settle(&mut h);
    click(&mut h, "Specified");
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, &names[1]).click();
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().export.is_none(), "OK closes the window");
    assert!(dir.join(format!("{}.png", names[0])).is_file());
    assert!(dir.join(format!("{}.png", names[1])).is_file(), "the ticked graph is exported");
    assert!(!dir.join(format!("{}.png", names[2])).exists(), "the graph not ticked is not exported");
}

#[test]
fn a_graph_deleted_while_the_window_is_open_leaves_the_tick_list() {
    let mut h = start(vec![data_file("export-specified-deleted")]);
    let (ids, names) = three_graphs(&mut h);
    h.state_mut().focus(ids[0]);
    settle(&mut h);
    let dir = save_dir("export-specified-deleted");
    open_export(&mut h, ids[0], &dir);
    h.get_by_value("Active Page").click();
    settle(&mut h);
    click(&mut h, "Specified");
    let check = |h: &Harness<'static, ArgosApp>, label: &str| {
        h.query(By::new().role(egui::accesskit::Role::CheckBox).label(label)).is_some()
    };
    assert!(check(&h, &names[1]));
    // Deleted by an edit made meanwhile (an undo or a command would do the same): its row goes.
    h.state_mut().doc.apply("Delete graph", |p| p.windows.retain(|w| w.id() != ids[1]));
    settle(&mut h);
    assert!(!check(&h, &names[1]), "the deleted graph is not listed");
    assert!(!check(&h, "?"), "no row of a graph that is gone");
    assert!(check(&h, &names[2]), "the other graphs stay listed");
}
