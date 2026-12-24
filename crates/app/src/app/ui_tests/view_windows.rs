//! View > View Windows, Window > Folders and folder Properties (T100, workbook-model.md "Folders").

use super::*;

#[test]
fn the_workspace_shows_the_active_folders_windows_and_follows_the_folder() {
    let mut h = start(vec![data_file("view-windows")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let ctx = h.ctx.clone();
    // A folder "Sub" holding a new workbook.
    h.state_mut().apply(Action::NewFolder(Vec::new()), &ctx);
    settle(&mut h);
    h.state_mut().apply(Action::NewWorkbook, &ctx);
    settle(&mut h);
    let other = project(&h).workbooks().map(|b| b.id).find(|b| *b != book).unwrap();
    h.state_mut().apply(Action::MoveWindow { window: other, folder: vec![0] }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).view_windows, argos_core::project::ViewWindows::ActiveFolder, "Origin's default");
    // In the root folder the workbook of Sub is not drawn and not listed.
    h.state_mut().apply(Action::GoToFolder(Vec::new()), &ctx);
    settle(&mut h);
    assert_eq!(h.state().active, Some(book), "the root's window comes forward");
    let menu = h.state().menu_context();
    assert!(menu.windows.iter().all(|(id, _)| *id != other));
    assert_eq!(menu.folders.len(), 2, "{:?}", menu.folders);
    // Window > Folders > Sub: its workbook comes forward.
    h.state_mut().apply(Action::GoToFolder(vec![0]), &ctx);
    settle(&mut h);
    assert_eq!(h.state().active, Some(other));
    let menu = h.state().menu_context();
    assert!(menu.windows.iter().all(|(id, _)| *id != book));
    // None: every window shows again.
    h.state_mut().apply(Action::ViewWindows(argos_core::project::ViewWindows::None), &ctx);
    settle(&mut h);
    assert!(h.state().menu_context().windows.iter().any(|(id, _)| *id == book));
}

#[test]
fn folder_properties_rename_and_keep_comments() {
    let mut h = start(vec![]);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::NewFolder(Vec::new()), &ctx);
    settle(&mut h);
    h.state_mut().apply(Action::FolderProperties(vec![0]), &ctx);
    settle(&mut h);
    {
        let d = h.state_mut().folder_props.as_mut().expect("the window opened");
        d.name = "Runs".into();
        d.comments = "first week".into();
    }
    settle(&mut h);
    click(&mut h, "OK");
    let f = &project(&h).root.folders[0];
    assert_eq!((f.name.as_str(), f.comments.as_str()), ("Runs", "first week"));
    assert_eq!(h.state().doc.undo_label(), Some("Folder properties"));
}

#[test]
fn the_title_follows_the_active_subfolder_and_its_ancestors() {
    let mut h = start(vec![]);
    let ctx = h.ctx.clone();
    assert_eq!(h.state().shown_title, "Argos - UNTITLED");
    h.state_mut().apply(Action::NewFolder(Vec::new()), &ctx);
    h.state_mut().apply(Action::NewFolder(vec![0]), &ctx);
    settle(&mut h);
    assert_eq!(h.state().shown_title, "Argos - UNTITLED * - /Folder1/Folder1/");

    h.state_mut().apply(Action::RenameFolder(vec![0]), &ctx);
    h.state_mut().rename.as_mut().unwrap().long_name = "Runs".into();
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(h.state().shown_title, "Argos - UNTITLED * - /Runs/Folder1/");
    assert_eq!(h.state().doc.undo_label(), Some("Rename folder"));
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(h.state().shown_title, "Argos - UNTITLED * - /Folder1/Folder1/");

    click(&mut h, "UNTITLED");
    assert_eq!(h.state().shown_title, "Argos - UNTITLED *");
}

#[test]
fn folder_properties_walks_the_folders_and_applies_without_closing() {
    let mut h = start(vec![]);
    let ctx = h.ctx.clone();
    // made in this order: B, then A, then a folder in B
    for (parent, name) in [(vec![], "B"), (vec![], "A"), (vec![0], "Deep")] {
        h.state_mut().apply(Action::NewFolder(parent.clone()), &ctx);
        let name = name.to_string();
        h.state_mut().doc.apply("name", |p| {
            let f = explorer::folder_at_mut(&mut p.root, &parent).expect("the parent");
            f.folders.last_mut().expect("the new folder").name = name;
        });
    }
    let root = &project(&h).root;
    assert!(root.created.is_some() && root.folders.iter().all(|f| f.created.is_some() && f.modified.is_some()));

    h.state_mut().apply(Action::FolderProperties(Vec::new()), &ctx);
    settle(&mut h);
    let mut seen = Vec::new();
    for _ in 0..3 {
        click(&mut h, "Next >>");
        let path = h.state().folder_props.as_ref().expect("open").path.clone();
        assert_eq!(h.state().panels.explorer.folder, path);
        seen.push(path);
    }
    assert_eq!(seen, [vec![0], vec![0, 0], vec![1]]);
    click(&mut h, "<< Previous");
    assert_eq!(h.state().folder_props.as_ref().expect("open").path, [0, 0]);

    h.state_mut().folder_props.as_mut().expect("open").comments = "kept".into();
    settle(&mut h);
    click(&mut h, "Apply");
    assert!(h.state().folder_props.is_some(), "Apply leaves the window open");
    assert_eq!(project(&h).root.folders[0].folders[0].comments, "kept");
}

#[test]
fn folder_properties_leads_to_a_window_it_holds_and_edits_the_user_tree() {
    use crate::dialogs::folder_props::{NodeEdit, Tab};
    let mut h = start(vec![]);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::NewFolder(Vec::new()), &ctx);
    settle(&mut h);
    h.state_mut().apply(Action::FolderProperties(vec![0]), &ctx);
    settle(&mut h);
    {
        let d = h.state_mut().folder_props.as_mut().expect("open");
        d.tab = Tab::UserTree;
        d.open_node(NodeEdit::AddTree(Vec::new()));
        let node = d.node.as_mut().expect("the node window");
        (node.name, node.label) = ("1bad".into(), String::new());
        d.apply_node();
        assert!(d.node.is_some() && d.user_tree.is_empty(), "a name must start with a letter");
        d.node.as_mut().expect("still open").name = "sec".into();
        d.apply_node();
        d.open_node(NodeEdit::AddNode(vec![0]));
        d.node.as_mut().expect("the node window").name = "val".into();
        d.apply_node();
        d.user_tree[0].children[0].value = "seven".into();
    }
    settle(&mut h);
    click(&mut h, "OK");
    let tree = &project(&h).root.folders[0].user_tree;
    assert_eq!((tree[0].name.as_str(), tree[0].children[0].value.as_str()), ("sec", "seven"));

    // Window...: the properties of the window in the folder take the folder's place
    h.state_mut().apply(Action::NewWorkbook, &ctx);
    settle(&mut h);
    let book = project(&h).windows[0].id();
    h.state_mut().apply(Action::MoveWindow { window: book, folder: vec![0] }, &ctx);
    h.state_mut().apply(Action::FolderProperties(vec![0]), &ctx);
    h.state_mut().folder_props.as_mut().expect("open").tab = Tab::Properties;
    settle(&mut h);
    click(&mut h, "Window...");
    assert!(h.state().folder_props.is_none());
    assert_eq!(h.state().rename.as_ref().expect("Window Properties").window, book);
}
