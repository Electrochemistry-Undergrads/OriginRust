//! `argos plot -t box` with the options of the Box tab (T783).

use argos_core::box_form::{BoxRange, BoxStyle, RangeKind};
use argos_core::graph::SymbolShape;
use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-box-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("d.csv"), "Kind,A,B\nx,1,2\ny,2,4\nx,3,6\ny,4,8\nx,5,9\n").unwrap();
    dir
}

fn argos(dir: &Path, args: &[&str]) -> (bool, String) {
    let out =
        Command::new(env!("CARGO_BIN_EXE_argos")).current_dir(dir).args(args).output().expect("the program starts");
    (out.status.success(), String::from_utf8_lossy(&out.stderr).into_owned())
}

/// The forms of the boxes of the first layer.
fn forms(dir: &Path) -> Vec<argos_core::box_form::BoxForm> {
    let p = argos_io::project_file::load(&dir.join("p.argos")).unwrap();
    p.graphs().last().unwrap().layers[0].plots.iter().map(|q| q.decor.boxes.form.clone()).collect()
}

#[test]
fn the_options_set_every_box_and_change_a_saved_graph() {
    let dir = scratch("form");
    let new = ["plot", "d.csv", "-t", "box", "-y", "B,C", "-o", "a.svg", "--save", "p.argos"];
    let options = [
        "--box-style",
        "diamond",
        "--box-range",
        "sd:2",
        "--whisker-range",
        "ci:90",
        "--box-width",
        "size",
        "--box-percentiles",
        "max,min",
        "--box-outliers",
        "extreme",
        "--box-connect",
        "mean,25,75",
    ];
    let (ok, e) = argos(&dir, &[&new[..], &options].concat());
    assert!(ok, "{e}");
    let made = forms(&dir);
    assert_eq!(made.len(), 2);
    assert_eq!(made[0], made[1]);
    let f = &made[0];
    assert_eq!((f.style, f.range), (BoxStyle::Diamond, BoxRange { coef: 2.0, ..RangeKind::Sd.into() }));
    assert_eq!(f.whisker, BoxRange { level: 90.0, ..RangeKind::Confidence.into() });
    assert_eq!((f.marks.max, f.marks.p99), (Some(SymbolShape::HBar), None));
    assert!(f.width_by_size.is_some() && f.connect.mean.is_some() && f.connect.at == [25.0, 75.0]);

    // the graph is found again; what is not named stays
    let bars = ["plot", "p.argos", "--graph", "Graph1", "--box-bar", "median", "--box-error", "-se", "-o", "b.svg"];
    let (ok, e) = argos(&dir, &[&bars[..], &["--save", "p.argos"]].concat());
    assert!(ok, "{e}");
    let f = forms(&dir).remove(0);
    assert_eq!((f.style, f.bar.map(|b| b.error.kind)), (BoxStyle::Diamond, Some(RangeKind::Se)));
    let (ok, e) = argos(&dir, &["export", "p.argos", "--graph", "Graph1", "-o", "c.svg", "--box-bar", "none"]);
    assert!(ok, "{e}");
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap();
    assert!(read("a.svg") != read("b.svg") && read("a.svg") == read("c.svg"), "back to the first picture");
}

#[test]
fn a_bar_of_the_number_of_values_starts_without_an_error_bar() {
    let dir = scratch("count");
    let new = ["plot", "d.csv", "-t", "box", "-y", "B", "--box-bar", "n", "-o", "n.svg", "--save", "p.argos"];
    let (ok, e) = argos(&dir, &new);
    assert!(ok, "{e}");
    assert_eq!(forms(&dir)[0].bar.unwrap().error.kind, RangeKind::None);
    let (ok, e) = argos(&dir, &[&new[..], &["--box-error", "+constant:2"]].concat());
    assert!(ok, "{e}");
    assert_eq!(forms(&dir)[0].bar.unwrap().error, BoxRange { coef: 2.0, ..RangeKind::Constant.into() });
}

#[test]
fn a_grouped_box_chart_takes_them_and_others_refuse_them() {
    let dir = scratch("refuse");
    let grouped = ["plot", "d.csv", "-t", "grouped-box", "-y", "B", "--group", "A", "-o", "g.svg"];
    let (ok, e) = argos(&dir, &[&grouped[..], &["--box-style", "notched", "--save", "p.argos"]].concat());
    assert!(ok, "{e}");
    assert!(forms(&dir).iter().all(|f| f.style == BoxStyle::Notched));

    for (args, part) in [
        (vec!["-t", "scatter", "--box-style", "i"], "need -t box"),
        (vec!["-t", "box", "--whisker-range", "wide"], "choose one of none, 10-90"),
        (vec!["-t", "box", "--box-range", "ci"], "choose one of se"),
        (vec!["-t", "box", "--box-error", "sd"], "--box-bar"),
        (vec!["-t", "box", "--box-bar", "sum", "--box-error", "min-max"], "not on the scale of the data"),
        (vec!["-t", "box", "--box-connect", "mode"], "from 0 to 100"),
    ] {
        let (ok, e) = argos(&dir, &[&["plot", "d.csv", "-y", "B", "-o", "x.svg"], &args[..]].concat());
        assert!(!ok && e.contains(part), "{args:?}: {e}");
        assert!(!dir.join("x.svg").exists());
    }
}
