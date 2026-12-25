//! Survival and ROC options (T797): the Weibull Fit window, the added curves and tests of the Kaplan-Meier window and
//! the cut-point controls of the ROC window.

use super::*;

/// The long names of the columns of the last sheet of the first workbook.
fn last_sheet_columns(h: &Harness<'static, ArgosApp>) -> Vec<String> {
    let sheet = project(h).workbooks().next().unwrap().sheets.last().unwrap().clone();
    sheet.columns.iter().map(|c| c.long_name.clone()).collect()
}

/// The centre of the "Censoring value(s)" box, which holds 1 (cells behind the window show the same text).
fn censor_box(h: &Harness<'static, ArgosApp>) -> egui::Pos2 {
    let role = egui::accesskit::Role::TextInput;
    h.get_by(|n| n.role() == role && n.value().as_deref() == Some("1")).rect().center()
}

/// Id (the X column), time, censor and group of three groups.
const SURVIVAL: &str = "id,time,censor,group
1,3,0,1
2,5,0,1
3,8,0,1
4,12,2,1
5,15,0,2
6,21,0,2
7,30,0,2
8,34,2,2
9,40,0,3
10,55,0,3
11,60,0,3
12,61,0,3
";

#[test]
fn the_weibull_fit_window_makes_the_report_and_two_graphs() {
    // Times and censor of the group-free part of the data, without the group column.
    let data: String = SURVIVAL.lines().map(|l| l.rsplit_once(',').unwrap().0.to_string() + "\n").collect();
    let mut h = start(vec![csv_file("weibull", "w", &data)]);
    show_window(&mut h, "Book1 - w.csv");
    let graphs = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Survival Analysis", "Weibull Fit..."]);
    assert!(h.state().analysis.is_some(), "the Weibull Fit window is open");
    click(&mut h, "Covariance matrix");
    click(&mut h, "Hazard plot (new graph)");
    // The data's censoring value is 2, the default is 1.
    let at = censor_box(&h);
    double_click_at(&mut h, at);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("2".into()));
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    assert_eq!(h.state().doc.undo_label(), Some("Weibull fit"));
    let columns = last_sheet_columns(&h);
    for name in ["Standard Error", "Cov Scale", "Survival", "Hazard"] {
        assert!(columns.iter().any(|c| c == name), "{name}: {columns:?}");
    }
    let (_, censored) = result_column(&h, "Censored");
    assert_eq!(censored, [2.0]);
    assert_eq!(project(&h).graphs().count(), graphs + 2);
}

#[test]
fn the_kaplan_meier_window_takes_two_censoring_values_and_the_other_curves() {
    let mut h = start(vec![csv_file("kmmore", "km", SURVIVAL)]);
    show_window(&mut h, "Book1 - km.csv");
    let graphs = project(&h).graphs().count();
    menu_path(&mut h, &["Statistics", "Survival Analysis", "Kaplan-Meier Estimator..."]);
    let at = censor_box(&h);
    double_click_at(&mut h, at);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("2, 9".into()));
    settle(&mut h);
    click(&mut h, "Log-rank");
    click(&mut h, "Pairwise comparisons (three or more groups)");
    for label in ["One minus survival (new graph)", "Hazard, -ln S (new graph)", "Log survival, ln S (new graph)"] {
        h.get_by_label(label).scroll_to_me();
        settle(&mut h);
        click(&mut h, label);
    }
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let columns = last_sheet_columns(&h);
    for name in ["One minus survival", "Hazard", "Log survival", "Group 1", "Log-rank Chi-Square"] {
        assert!(columns.iter().any(|c| c == name), "{name}: {columns:?}");
    }
    assert_eq!(project(&h).graphs().count(), graphs + 4);
}

#[test]
fn the_roc_window_marks_the_cut_point_in_speed_mode_and_by_youden() {
    let data = "id,score,state\n1,3,1\n2,4,1\n3,5,1\n4,1,0\n5,2,0\n6,4,0\n";
    let mut h = start(vec![csv_file("roccut", "r", data)]);
    show_window(&mut h, "Book1 - r.csv");
    menu_path(&mut h, &["Statistics", "ROC Curve..."]);
    click(&mut h, "Youden's index");
    click(&mut h, "Speed Mode (100 intervals)");
    click(&mut h, "Optimal cut-point on the curve");
    click(&mut h, "OK");
    assert!(h.state().analysis.is_none());
    let (_, best) = result_column(&h, "Best cut-off");
    let (_, sens) = result_column(&h, "Cut-point Sensitivity");
    let (_, cuts) = result_column(&h, "Cut-off");
    assert!(cuts.len() > 100, "{}", cuts.len());
    // Youden's point: all three positives and one of three negatives; the highest bound that gives it is 3.
    assert_eq!(sens, [1.0]);
    assert_eq!(best, [3.0]);
}
