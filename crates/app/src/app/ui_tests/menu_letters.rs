//! Letters in open menus (T844): the underlined letter of an entry runs it, or opens its submenu.
//! The keys come the way the window system sends them: the key press and the text it types arrive
//! in one frame. The letters are read from the menu table (`mnemonic`), not written here.
use super::*;
use crate::menus::{Entry, WindowKind, bar, is_menu_key_text, mnemonic, plain};
use argos_core::Designation;
use argos_io::recent::RecentList;

/// One key press with its modifiers, and the text it types, in one frame; then the release.
pub(super) fn press(
    h: &mut Harness<'static, ArgosApp>,
    modifiers: egui::Modifiers,
    key: egui::Key,
    text: Option<&str>,
) {
    press_keys(h, modifiers, key, text, false);
}

/// A key press, or a repeat of it while the key is held (`repeat`).
pub(super) fn press_keys(
    h: &mut Harness<'static, ArgosApp>,
    modifiers: egui::Modifiers,
    key: egui::Key,
    text: Option<&str>,
    repeat: bool,
) {
    let input = h.input_mut();
    input.modifiers = modifiers;
    input.events.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat, modifiers });
    if let Some(text) = text {
        input.events.push(egui::Event::Text(text.to_string()));
    }
    h.step();
    let input = h.input_mut();
    input.modifiers = egui::Modifiers::NONE;
    input.events.push(egui::Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers });
    settle(h);
}

pub(super) fn key_of(c: char) -> egui::Key {
    egui::Key::from_name(&c.to_ascii_uppercase().to_string()).expect("a letter or digit key")
}

/// A plain letter or digit typed with its key.
pub(super) fn type_letter(h: &mut Harness<'static, ArgosApp>, c: char) {
    press(h, egui::Modifiers::NONE, key_of(c), Some(&c.to_string()));
}

/// Alt and a letter: the key that opens a menu of the bar.
pub(super) fn alt_letter(h: &mut Harness<'static, ArgosApp>, c: char) {
    press(h, egui::Modifiers::ALT, key_of(c), Some(&c.to_string()));
}

/// The entries at a menu path of the table: `["Column", "Set As"]` is the Set As submenu.
pub(super) fn entries_at(kind: WindowKind, path: &[&str]) -> &'static [Entry] {
    let mut entries: &'static [Entry] = &[];
    for (depth, name) in path.iter().enumerate() {
        entries = if depth == 0 {
            &bar(kind).iter().find(|m| plain(&m.label) == *name).unwrap_or_else(|| panic!("no menu {name}")).entries
        } else {
            entries
                .iter()
                .find_map(|e| match e {
                    Entry::Submenu(s) if plain(&s.label) == *name => Some(&s.entries[..]),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("no submenu {name}"))
        };
    }
    entries
}

/// The letter underlined in the entry (or menu, for a path of one name) at a path of the table.
pub(super) fn letter_at(kind: WindowKind, path: &[&str]) -> char {
    let (name, parent) = path.split_last().expect("a path");
    if parent.is_empty() {
        let menu = bar(kind).iter().find(|m| plain(&m.label) == *name).unwrap_or_else(|| panic!("no menu {name}"));
        return mnemonic(&menu.label).unwrap_or_else(|| panic!("{name} has no letter"));
    }
    let label = entries_at(kind, parent)
        .iter()
        .find_map(|e| match e {
            Entry::Item(i) if plain(&i.label) == *name => Some(i.label.clone()),
            Entry::Submenu(s) if plain(&s.label) == *name => Some(s.label.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no entry {name}"));
    mnemonic(&label).unwrap_or_else(|| panic!("{name} has no letter"))
}

/// The letters the entries of one level use.
fn letters_of(entries: &[Entry]) -> Vec<char> {
    entries
        .iter()
        .filter_map(|e| match e {
            Entry::Item(i) => mnemonic(&i.label),
            Entry::Submenu(s) => mnemonic(&s.label),
            _ => None,
        })
        .collect()
}

/// A letter that no entry of the level has.
pub(super) fn free_letter(entries: &[Entry]) -> char {
    let used = letters_of(entries);
    ('a'..='z').find(|c| !used.contains(c)).expect("a free letter")
}

/// The text of the cell being edited, if one is.
pub(super) fn editing_text(h: &Harness<'static, ArgosApp>) -> Option<String> {
    h.state().books.values().next().and_then(|b| b.editing.as_ref().map(|(_, _, text)| text.clone()))
}

pub(super) fn designations(h: &Harness<'static, ArgosApp>) -> Vec<Designation> {
    project(h).workbooks().next().unwrap().sheet().columns.iter().map(|c| c.designation).collect()
}

#[test]
fn alt_and_the_letter_of_undo_undo_the_last_change_once_and_close_the_menu() {
    let mut h = start(vec![data_file("letter_undo")]);
    show_window(&mut h, "Book1 - sample.csv");
    edit_cell(&mut h, "B", 0, "7.25");
    edit_cell(&mut h, "B", 1, "9");
    assert_eq!(column(&h, "B"), [7.25, 9.0, 6.5, 8.5]);
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Edit"]));
    type_letter(&mut h, letter_at(WindowKind::Workbook, &["Edit", "Undo"]));
    assert_eq!(column(&h, "B"), [7.25, 4.5, 6.5, 8.5], "the last change is undone, and once only");
    assert_eq!(h.state().doc.undo_label(), Some("Edit cell"), "the earlier change is still there");
    assert!(!egui::Popup::is_any_open(&h.ctx), "the menu is closed");
}

#[test]
fn alt_column_then_set_as_then_the_letter_of_z_designates_the_column_z_and_nothing_else() {
    let mut h = start(vec![data_file("letter_z")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    let before = designations(&h);
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Column"]));
    type_letter(&mut h, letter_at(WindowKind::Workbook, &["Column", "Set As"]));
    assert!(has_label(&h, "Z"), "the letter of Set As opens the submenu");
    // A letter that the submenu has no entry for does nothing; the submenu stays open.
    let free = free_letter(entries_at(WindowKind::Workbook, &["Column", "Set As"]));
    type_letter(&mut h, free);
    assert!(has_label(&h, "Z"), "the submenu stays open");
    assert_eq!(designations(&h), before, "a letter with no entry changes nothing");
    type_letter(&mut h, letter_at(WindowKind::Workbook, &["Column", "Set As", "Z"]));
    let after = designations(&h);
    let changed: Vec<usize> = (0..after.len()).filter(|&i| after[i] != before[i]).collect();
    assert_eq!(changed.len(), 1, "one column changes: {changed:?}");
    assert_eq!(after[changed[0]], Designation::Z);
    assert!(!egui::Popup::is_any_open(&h.ctx), "the menu is closed");
}

#[test]
fn a_letter_with_no_entry_and_a_greyed_entry_do_nothing_and_the_menu_stays_open() {
    let mut h = start(vec![data_file("letter_none")]);
    show_window(&mut h, "Book1 - sample.csv");
    edit_cell(&mut h, "B", 0, "7.25");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Edit"]));
    // Nothing was undone, so Redo is greyed.
    assert!(menu_entry(&h, "Redo").accesskit_node().is_disabled(), "Redo is greyed");
    type_letter(&mut h, letter_at(WindowKind::Workbook, &["Edit", "Redo"]));
    assert!(egui::Popup::is_any_open(&h.ctx), "the menu stays open for a greyed entry");
    assert_eq!(column(&h, "B"), [7.25, 4.5, 6.5, 8.5]);
    let free = free_letter(entries_at(WindowKind::Workbook, &["Edit"]));
    type_letter(&mut h, free);
    assert!(egui::Popup::is_any_open(&h.ctx), "the menu stays open for a letter with no entry");
    assert_eq!(column(&h, "B"), [7.25, 4.5, 6.5, 8.5]);
    assert_eq!(h.state().doc.undo_label(), Some("Edit cell"));
}

#[test]
fn a_letter_in_an_open_menu_is_not_typed_into_a_selected_cell() {
    let mut h = start(vec![data_file("letter_cell")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    menu_path(&mut h, &["Edit"]);
    let free = free_letter(entries_at(WindowKind::Workbook, &["Edit"]));
    type_letter(&mut h, free);
    assert_eq!(editing_text(&h), None, "no cell is being edited");
    assert_eq!(column(&h, "B"), [2.5, 4.5, 6.5, 8.5]);
    assert!(egui::Popup::is_any_open(&h.ctx), "the menu stays open");
}

#[test]
fn a_letter_in_an_open_menu_is_not_typed_into_a_cell_being_edited() {
    let mut h = start(vec![data_file("letter_editing")]);
    show_window(&mut h, "Book1 - sample.csv");
    let cell = grid_text(&h, "4.5");
    cell.click();
    cell.click();
    settle(&mut h);
    assert_eq!(editing_text(&h).as_deref(), Some("4.5"), "the cell is being edited");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Edit"]));
    let free = free_letter(entries_at(WindowKind::Workbook, &["Edit"]));
    type_letter(&mut h, free);
    assert_eq!(editing_text(&h).as_deref(), Some("4.5"), "the letter is not typed into the cell");
    assert!(egui::Popup::is_any_open(&h.ctx), "the menu stays open");
}

#[test]
fn an_alt_letter_that_opens_a_menu_types_nothing_into_a_selected_cell() {
    let mut h = start(vec![data_file("letter_alt_cell")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["File"]));
    assert_eq!(editing_text(&h), None, "Alt+F does not start editing the cell");
    assert!(egui::Popup::is_any_open(&h.ctx), "the File menu is open");
}

#[test]
fn a_digit_in_the_window_menu_brings_that_window_to_the_front() {
    let mut h = start(vec![data_file("letter_win_a"), data_file("letter_win_b")]);
    show_window(&mut h, "Book1 - sample.csv");
    let windows: Vec<WindowId> = h.state().menu_context().windows.iter().map(|w| w.0).collect();
    let active = h.state().active;
    // The entry numbered k+1 is the first window that is not active now.
    let k = windows.iter().position(|w| Some(*w) != active).expect("a window that is not active");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Window"]));
    type_letter(&mut h, char::from_digit(k as u32 + 1, 10).expect("a digit"));
    assert_eq!(h.state().active, Some(windows[k]), "the digit brings its window to the front");
    assert!(!egui::Popup::is_any_open(&h.ctx), "the menu is closed");
}

#[test]
fn with_no_menu_open_a_letter_starts_editing_the_selected_cell() {
    let mut h = start(vec![data_file("letter_plain")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    type_letter(&mut h, 'x');
    assert_eq!(editing_text(&h).as_deref(), Some("x"), "the letter starts editing, as before");
    assert_eq!(column(&h, "B"), [2.5, 4.5, 6.5, 8.5], "nothing is stored until Enter");
}

#[test]
fn a_right_click_menu_does_not_react_to_letters() {
    let mut h = start(vec![data_file("letter_context")]);
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "C(Y1)");
    menu_path(&mut h, &["Set As"]);
    assert!(has_label(&h, "Z"), "the Set As submenu of the right-click menu is open");
    // The right-click menus have no underlined letters (their labels carry no `&`), so the key
    // that would be the letter of Z is typed: it must not set the column.
    let before = designations(&h);
    type_letter(&mut h, 'z');
    assert_eq!(designations(&h), before, "the letter does not set the column as Z");
    assert_eq!(editing_text(&h), None, "the letter is not typed into a cell");
    assert!(egui::Popup::is_any_open(&h.ctx), "the right-click menu stays open");
}

#[test]
fn ctrl_with_a_letter_is_a_shortcut_and_not_a_menu_letter() {
    let mut h = start(vec![data_file("letter_ctrl")]);
    show_window(&mut h, "Book1 - sample.csv");
    edit_cell(&mut h, "B", 0, "7.25");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Edit"]));
    // Ctrl+U is not the letter of Undo: the change stays.
    press(&mut h, egui::Modifiers::CTRL, key_of('u'), None);
    assert_eq!(column(&h, "B"), [7.25, 4.5, 6.5, 8.5]);
    assert_eq!(h.state().doc.undo_label(), Some("Edit cell"));
}

#[test]
fn shift_with_a_letter_counts_as_the_letter() {
    let mut h = start(vec![data_file("letter_shift")]);
    show_window(&mut h, "Book1 - sample.csv");
    edit_cell(&mut h, "B", 0, "7.25");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Edit"]));
    press(&mut h, egui::Modifiers::SHIFT, key_of('u'), Some("U"));
    assert_eq!(column(&h, "B"), [2.5, 4.5, 6.5, 8.5], "Shift+U is the letter of Undo");
    assert!(!egui::Popup::is_any_open(&h.ctx), "the menu is closed");
}

#[test]
fn the_mask_entries_answer_to_their_letters_under_their_changing_labels() {
    let mut h = start(vec![data_file("letter_mask")]);
    show_window(&mut h, "Book1 - sample.csv");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Column"]));
    type_letter(&mut h, letter_at(WindowKind::Workbook, &["Column", "Mask"]));
    assert!(has_label(&h, "Apply"), "the Mask submenu is open");
    type_letter(&mut h, letter_at(WindowKind::Workbook, &["Column", "Mask", "Disable Masking"]));
    assert!(project(&h).masking_disabled(), "Disable Masking ran once");
    // The label is now Enable Masking; its letter is the one the label shows.
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Column"]));
    type_letter(&mut h, letter_at(WindowKind::Workbook, &["Column", "Mask"]));
    type_letter(&mut h, mnemonic("&Enable Masking").expect("a letter"));
    assert!(!project(&h).masking_disabled(), "Enable Masking ran once");
    // Hide Masked Points, then its label Show Masked Points.
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Column"]));
    type_letter(&mut h, letter_at(WindowKind::Workbook, &["Column", "Mask"]));
    type_letter(&mut h, letter_at(WindowKind::Workbook, &["Column", "Mask", "Hide Masked Points"]));
    assert!(project(&h).hide_masked, "Hide Masked Points ran once");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Column"]));
    type_letter(&mut h, letter_at(WindowKind::Workbook, &["Column", "Mask"]));
    type_letter(&mut h, mnemonic("Show &Masked Points").expect("a letter"));
    assert!(!project(&h).hide_masked, "Show Masked Points ran once");
}

/// Moves the pointer onto the entry with this name (it rests there, as a hand on the mouse does).
fn rest_on(h: &mut Harness<'static, ArgosApp>, entry: &str) {
    let at = menu_entry(h, entry).rect().center();
    h.hover_at(at);
    settle(h);
}

/// Starts the application with a recent file, so that the lists are kept and read back.
fn start_recent(recent: PathBuf) -> Harness<'static, ArgosApp> {
    let startup = Startup { recent_path: Some(recent), ..Default::default() };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_step_dt(0.02)
        .build_eframe(|cc| ArgosApp::new(cc, startup));
    h.state_mut().panels.set_pinned(PanelId::Explorer, true);
    settle(&mut h);
    h
}

#[test]
fn a_submenu_opened_by_a_letter_stays_open_while_the_pointer_rests_on_another_entry() {
    let mut h = start(vec![data_file("letter_held")]);
    show_window(&mut h, "Book1 - sample.csv");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Column"]));
    rest_on(&mut h, "Recalculate");
    type_letter(&mut h, letter_at(WindowKind::Workbook, &["Column", "Mask"]));
    assert!(has_label(&h, "Apply"), "the Mask submenu stays open with the pointer on another entry");
    type_letter(&mut h, letter_at(WindowKind::Workbook, &["Column", "Mask", "Disable Masking"]));
    assert!(project(&h).masking_disabled(), "Disable Masking ran once");
    assert!(!has_label(&h, "Apply"), "the submenu closes after the entry ran");
    assert!(!egui::Popup::is_any_open(&h.ctx), "the menu is closed");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Column"]));
    assert!(!has_label(&h, "Apply"), "opening the menu again does not show the submenu");
}

#[test]
fn a_submenu_opened_by_a_letter_closes_when_the_pointer_moves_to_another_entry() {
    let mut h = start(vec![data_file("letter_moves")]);
    show_window(&mut h, "Book1 - sample.csv");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Column"]));
    rest_on(&mut h, "Recalculate");
    type_letter(&mut h, letter_at(WindowKind::Workbook, &["Column", "Mask"]));
    assert!(has_label(&h, "Apply"), "the Mask submenu is open");
    rest_on(&mut h, "Set as Categorical");
    assert!(!has_label(&h, "Apply"), "the pointer on another entry closes it, as with the mouse");
    assert!(egui::Popup::is_any_open(&h.ctx), "the Column menu stays open");
}

#[test]
fn escape_closes_a_submenu_opened_by_a_letter_and_opening_again_does_not_show_it() {
    let mut h = start(vec![data_file("letter_escape")]);
    show_window(&mut h, "Book1 - sample.csv");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Column"]));
    rest_on(&mut h, "Recalculate");
    type_letter(&mut h, letter_at(WindowKind::Workbook, &["Column", "Mask"]));
    assert!(has_label(&h, "Apply"), "the Mask submenu is open");
    press(&mut h, egui::Modifiers::NONE, egui::Key::Escape, None);
    assert!(!egui::Popup::is_any_open(&h.ctx), "Escape closes the menu");
    assert!(!has_label(&h, "Apply"), "the submenu closes with it");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Column"]));
    assert!(!has_label(&h, "Apply"), "opening the menu again does not show the submenu");
}

/// Presses a key and keeps it down (no release yet): the frames it is held are repeats.
pub(super) fn key_down(h: &mut Harness<'static, ArgosApp>, key: egui::Key, text: &str, repeat: bool) {
    let input = h.input_mut();
    input.events.push(egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat,
        modifiers: egui::Modifiers::NONE,
    });
    input.events.push(egui::Event::Text(text.to_string()));
    h.step();
}

pub(super) fn key_up(h: &mut Harness<'static, ArgosApp>, key: egui::Key) {
    let input = h.input_mut();
    input.events.push(egui::Event::Key {
        key,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    settle(h);
}

#[test]
fn a_held_letter_repeats_choose_nothing_in_the_submenu_it_opened() {
    let mut h = start(vec![data_file("letter_repeat")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    // Hide/Unhide Columns has the letter h, and its entry Hide Selected has h too: the held key
    // that opens the submenu would choose Hide Selected if its repeats reached the submenu.
    let open = letter_at(WindowKind::Workbook, &["Column", "Hide/Unhide Columns"]);
    let entry = letter_at(WindowKind::Workbook, &["Column", "Hide/Unhide Columns", "Hide Selected"]);
    assert_eq!(open, entry, "the two letters coincide");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Column"]));
    let before = h.state().doc.undo_label().map(str::to_string);
    let key = key_of(open);
    key_down(&mut h, key, &open.to_string(), false);
    settle(&mut h);
    assert!(has_label(&h, "Unhide All"), "the first press opens the submenu");
    key_down(&mut h, key, &open.to_string(), true);
    key_down(&mut h, key, &open.to_string(), true);
    assert_eq!(h.state().doc.undo_label().map(str::to_string), before, "the repeats chose nothing");
    assert!(has_label(&h, "Unhide All"), "the submenu stays open");
    key_up(&mut h, key);
    type_letter(&mut h, entry);
    assert_ne!(h.state().doc.undo_label().map(str::to_string), before, "a new press runs Hide Selected");
}

#[test]
fn a_digit_in_recent_imports_imports_that_file_again() {
    let csv = data_file("letter_recent_imports");
    let recent = csv.parent().unwrap().join("recent.json");
    let mut h = start_recent(recent.clone());
    h.state_mut().open_paths(vec![csv.clone()], false);
    settle(&mut h);
    assert_eq!(project(&h).workbooks().count(), 1);
    assert_eq!(RecentList::load(&recent).imports, [csv], "the import is listed");
    // Three levels deep by letters alone, with the letters of the graph the import made.
    alt_letter(&mut h, letter_at(WindowKind::Graph, &["File"]));
    type_letter(&mut h, letter_at(WindowKind::Graph, &["File", "Import"]));
    assert!(!has_label(&h, "Clear Recent Imports"), "only Import is open");
    type_letter(&mut h, letter_at(WindowKind::Graph, &["File", "Import", "Recent Imports"]));
    assert!(has_label(&h, "Clear Recent Imports"), "the third level is open");
    let labels: Vec<String> = h
        .query_all_by_label_contains("letter_recent_imports")
        .map(|n| n.accesskit_node().label().unwrap_or_default().to_string())
        .collect();
    assert!(
        labels.iter().any(|l| l.starts_with("1 ")),
        "the Recent Imports submenu lists the file as entry 1: {labels:?}"
    );
    type_letter(&mut h, '1');
    assert_eq!(
        project(&h).workbooks().count(),
        2,
        "the file is imported again, once; message {:?}, import open {}, listed {:?}",
        h.state().message,
        h.state().import.is_some(),
        h.state().recent.imports()
    );
    assert!(!egui::Popup::is_any_open(&h.ctx), "the menu is closed");
}

#[test]
fn a_digit_in_most_recently_used_runs_the_command_once_and_records_it() {
    let csv = data_file("letter_mru");
    let recent = csv.parent().unwrap().join("recent.json");
    let mut h = start_recent(recent.clone());
    h.state_mut().open_paths(vec![csv.clone()], false);
    settle(&mut h);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    menu_path(&mut h, &["Plot", "Symbol", "Scatter"]);
    assert_eq!(project(&h).graphs().count(), 2);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Plot"]));
    type_letter(&mut h, letter_at(WindowKind::Workbook, &["Plot", "Most Recently Used"]));
    type_letter(&mut h, '1');
    assert_eq!(project(&h).graphs().count(), 3, "the command ran once");
    let keys = RecentList::load(&recent).command_keys("plot").to_vec();
    assert_eq!(keys.len(), 1, "{keys:?}");
    assert!(keys[0].starts_with("Plot > ") && keys[0].ends_with("Scatter"), "{keys:?}");
}

#[test]
fn only_the_menus_of_the_bar_take_letters_and_the_right_click_mask_menu_keeps_its_label() {
    let mut h = start(vec![data_file("letter_context_mask")]);
    show_window(&mut h, "Book1 - sample.csv");
    h.state_mut().doc.apply("Disable masking", |p| p.set_masking_disabled(true));
    settle(&mut h);
    right_click_text(&mut h, "4.5");
    menu_path(&mut h, &["Mask"]);
    assert!(has_label(&h, "Enable Masking"), "the right-click Mask menu offers Enable Masking");
    type_letter(&mut h, 'e');
    assert!(project(&h).masking_disabled(), "its letter does not choose in a right-click menu");
}

#[test]
fn on_macos_option_keeps_its_characters_and_other_systems_take_the_letter_text() {
    // Option+E types a euro sign on macOS: that text stays. Elsewhere the text of Alt+E is the letter.
    assert!(!is_menu_key_text("€", 'e', true), "Option+E keeps its euro sign on macOS");
    assert!(!is_menu_key_text("ł", 'l', true), "Option+L keeps its Polish letter on macOS");
    assert!(is_menu_key_text("e", 'e', true), "the letter itself is taken on macOS");
    assert!(is_menu_key_text("E", 'e', true), "a capital letter is taken on macOS");
    assert!(is_menu_key_text("€", 'e', false), "elsewhere the text of the key press is taken");
}
