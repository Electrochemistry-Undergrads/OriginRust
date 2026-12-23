//! A desktop without a file window says so (T740; only Linux can lack one).

use super::*;

#[test]
fn a_missing_file_window_is_reported_once() {
    let mut h = start(vec![data_file("no-file-window")]);
    assert!(h.state().message.is_none());
    crate::file_dialog::set_problem_for_test("Install zenity.");
    h.run_steps(3);
    let (title, text) = h.state().message.clone().expect("the failure is shown");
    assert_eq!((title.as_str(), text.as_str()), ("Could not open a file window", "Install zenity."));
    click(&mut h, "OK");
    h.run_steps(3);
    assert!(h.state().message.is_none(), "said once");
}
