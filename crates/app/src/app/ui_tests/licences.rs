//! Help > About > Licences: the button in the About window opens the licence texts, and closing the window hides them.

use super::*;

#[test]
fn the_about_window_opens_the_licences_and_shows_the_first_line_of_the_file() {
    let first = include_str!(concat!(env!("OUT_DIR"), "/third-party-licenses.txt")).lines().next().unwrap();
    let mut h = start(vec![]);
    menu_path(&mut h, &["Help", "About Argos..."]);
    assert!(h.query_by_label(first).is_none(), "the texts are not shown before the button");
    click(&mut h, "Licences");
    assert!(h.state().licences, "the button opens the window");
    assert!(h.query_by_label(first).is_some(), "the first line of the file is in view");

    h.state_mut().licences = false;
    settle(&mut h);
    assert!(h.query_by_label(first).is_none(), "the window is closed");
}
