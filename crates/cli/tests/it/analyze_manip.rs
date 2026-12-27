//! `argos analyze subtract-line | reduce-x | translate | median-filter` (T23).

use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-manip-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// t = 0..=4 and y = 2t + 1 with a bump of 3 at t = 2; "spiky" is flat 5 with a spike of 100 at t = 2.
fn data_file(dir: &Path) -> PathBuf {
    let y = [1.0, 3.0, 8.0, 7.0, 9.0];
    let spiky = [5.0, 5.0, 100.0, 5.0, 5.0];
    let mut text = String::from("t,y,spiky\ns,A,A\n");
    for i in 0..5 {
        text.push_str(&format!("{i},{},{}\n", y[i], spiky[i]));
    }
    let path = dir.join("data.csv");
    std::fs::write(&path, text).unwrap();
    path
}

fn argos(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_argos")).args(args).output().expect("the program starts");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn run_export(dir: &Path, tag: &str, args: &[&str]) -> String {
    let data = data_file(dir);
    let out = dir.join(format!("{tag}.csv"));
    let mut full = vec!["analyze", args[0], data.to_str().unwrap(), "--y", args[1]];
    full.extend_from_slice(&args[2..]);
    full.extend_from_slice(&["--export", out.to_str().unwrap()]);
    let (ok, _, stderr) = argos(&full);
    assert!(ok, "stderr: {stderr}");
    std::fs::read_to_string(&out).unwrap()
}

#[test]
fn subtract_line_leaves_the_bump() {
    let dir = scratch("line");
    let text = run_export(&dir, "line", &["subtract-line", "y", "--x1", "0", "--x2", "4"]);
    assert!(text.lines().next().unwrap().contains("y minus line"), "{text}");
    assert!(text.lines().any(|l| l == "2,8,3,100"), "{text}");
    assert!(text.lines().any(|l| l == "4,9,0,5"), "{text}");
}

#[test]
fn subtract_line_outside_the_data_is_explained() {
    let dir = scratch("line-out");
    let data = data_file(&dir);
    let (ok, _, stderr) =
        argos(&["analyze", "subtract-line", data.to_str().unwrap(), "--y", "y", "--x1", "0", "--x2", "9"]);
    assert!(!ok);
    assert!(stderr.contains("inside the X range"), "{stderr}");
}

#[test]
fn reduce_x_by_intervals_and_every_n_points_as_origin() {
    let dir = scratch("reduce");
    // t = 0..4, y = 1 3 8 7 9. Intervals 2 wide: [0, 2) and [2, 4); the point at X End (4) is left out.
    let text = run_export(&dir, "reduce", &["reduce-x", "y", "--step", "2"]);
    assert!(text.lines().any(|l| l == "1,2"), "{text}");
    assert!(text.lines().any(|l| l == "3,7.5"), "{text}");
    assert!(!text.lines().any(|l| l.starts_with("5,")), "{text}");
    // The first point of every 2.
    let text = run_export(&dir, "reduce2", &["reduce-x", "y", "--every", "2", "--method", "first"]);
    for line in ["0,1", "2,8", "4,9"] {
        assert!(text.lines().any(|l| l == line), "{line} in {text}");
    }
}

#[test]
fn translate_in_x_and_in_y() {
    let dir = scratch("translate");
    let text = run_export(&dir, "tx", &["translate", "y", "--axis", "x", "--by", "-1"]);
    assert!(text.lines().any(|l| l == "-1,1"), "{text}");
    // The curve is 7 at t = 3; to bring it to 0 every value drops by 7.
    let text = run_export(&dir, "ty", &["translate", "y", "--axis", "y", "--at", "3", "--to", "0"]);
    assert!(text.lines().any(|l| l == "2,8,1,100"), "{text}");
}

#[test]
fn median_filter_removes_the_spike() {
    let dir = scratch("median");
    let text = run_export(&dir, "median", &["median-filter", "spiky", "--points", "3"]);
    assert!(text.lines().any(|l| l == "2,8,100,5"), "{text}");
    // An even window acts like the next odd one, as Origin's smoothing does.
    let even = run_export(&dir, "median4", &["median-filter", "spiky", "--points", "4"]);
    let odd = run_export(&dir, "median5", &["median-filter", "spiky", "--points", "5"]);
    assert_eq!(even, odd);
    let data = data_file(&dir);
    let (ok, _, stderr) = argos(&["analyze", "median-filter", data.to_str().unwrap(), "--y", "spiky", "--points", "0"]);
    assert!(!ok, "{stderr}");
}

/// T821: a sort by the command line is followed as an edit in the window is: a mirror of the sheet, a calculated
/// column and a linked cell are right in the saved project. The mirror sheet itself is not sorted.
#[test]
fn a_sorted_project_is_brought_up_to_date_and_a_mirror_is_refused() {
    use argos_core::{ColumnData, Designation, Project, RecalcMode};
    let dir = std::env::temp_dir().join(format!("argos-cli-test-mirror-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (input, output) = (dir.join("in.argos"), dir.join("out.argos"));
    let mut p = Project::new();
    let b = p.add_workbook("");
    let a = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
    let at = p.mirror_sheet(b, 0).unwrap();
    let sheet = p.workbook(b).unwrap().sheets[at].name.clone();
    let other = p.add_workbook("");
    let linked = p.add_column(other, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
    p.workbook_mut(other).unwrap().sheets[0].set_cell_link(linked, 0, Some((a, 0)));
    let twice = p.add_column(other, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
    p.set_column_values_with(twice, "[Book1]Sheet1!col(A)*2", None, RecalcMode::Auto).unwrap();
    argos_io::project_file::save(&p, &input).unwrap();
    let run = |sheet: &str| {
        std::process::Command::new(env!("CARGO_BIN_EXE_argos"))
            .args(["analyze", "sort", input.to_str().unwrap(), "--by", "A", "--descending", "--book", "Book1"])
            .args(["--sheet", sheet, "--save", output.to_str().unwrap()])
            .output()
            .expect("the program starts")
    };
    let out = run(&sheet);
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(!out.status.success() && said.contains("[Book1]Sheet1"), "{said}");
    assert!(!output.exists());
    let out = run("Sheet1");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let p = argos_io::project_file::load(&output).unwrap();
    let values = |book: usize, sheet: usize, column: usize| {
        let book = p.workbooks().nth(book).unwrap();
        book.sheets[sheet].columns[column].numeric().unwrap().to_vec()
    };
    assert_eq!(values(0, 0, 0), [3.0, 2.0, 1.0]);
    assert_eq!(values(0, at, 0), [3.0, 2.0, 1.0], "the mirror");
    assert_eq!(values(1, 0, 1), [6.0, 4.0, 2.0], "the calculated column");
    assert_eq!(values(1, 0, 0), [1.0], "the link stays with its cell, which is the last one now");
    let link = p.workbooks().nth(1).unwrap().sheets[0].cell_links[0];
    assert_eq!(link.source_row, 2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The input and both output columns printed on OriginLab's page of `reducexy` (T801).
#[test]
fn reduce_group_gives_the_printed_example() {
    let dir = scratch("group");
    let times = [
        "01:05:30", "01:30:30", "01:59:30", "02:02:30", "02:27:30", "02:36:30", "02:55:30", "03:25:30", "03:53:30",
        "04:22:30", "04:31:30", "04:40:30", "05:49:30", "05:59:30", "06:01:30", "07:00:00",
    ];
    let mut text = String::from("t,v\n");
    for (i, t) in times.iter().enumerate() {
        text.push_str(&format!("2022-02-02 {t},{}\n", i + 1));
    }
    let data = dir.join("times.csv");
    std::fs::write(&data, text).unwrap();
    let out = dir.join("out.csv");
    let run = |more: &[&str]| {
        let mut args = vec!["analyze", "reduce-group", data.to_str().unwrap(), "--y", "v", "--merge-x", "begin"];
        args.extend_from_slice(more);
        args.extend_from_slice(&["--export", out.to_str().unwrap()]);
        let (ok, said, err) = argos(&args);
        (ok, said, err, std::fs::read_to_string(&out).unwrap_or_default())
    };
    for (divide, want) in [
        ("source", ["2.5", "6", "8.5", "11", "14", "16", "0"]),
        ("binning", ["2", "5.5", "8.5", "11", "13.5", "15", "16"]),
    ] {
        let (ok, said, err, text) = run(&["--step", "1hour", "--x-min", "2022-02-02 01:00", "--divide", divide]);
        assert!(ok, "{err}");
        assert!(said.contains("16 input points, 7 output points"), "{said}");
        for (h, v) in want.iter().enumerate() {
            let end = format!("2022-02-02 0{}:00:00,{v}", h + 1);
            assert!(text.lines().any(|l| l.ends_with(&end)), "{end} in {text}");
        }
        assert_eq!(said.contains("1 X range holds no point; the Y there is 0"), divide == "source", "{said}");
    }
    let (ok, _, err, _) = run(&["--step", "soon"]);
    assert!(!ok && err.contains("1hour"), "{err}");
    let (ok, _, err, _) = run(&["--every", "3"]);
    assert!(!ok && err.contains("needs X ranges"), "{err}");
}

#[test]
fn reduce_group_by_points_groups_and_reference() {
    let dir = scratch("group2");
    // t = 0..4, y = 1 3 8 7 9.
    let text =
        run_export(&dir, "points", &["reduce-group", "y", "--every", "2", "--merge-y", "max", "--merge-x", "last"]);
    assert!(text.lines().next().unwrap().ends_with("ReducedX1,ReducedY1"), "{text}");
    for (line, tail) in text.lines().filter(|l| l.starts_with(|c: char| c.is_ascii_digit())).zip(["1,3", "3,8", "4,9"])
    {
        assert!(line.ends_with(tail), "{tail} in {text}");
    }
    let text =
        run_export(&dir, "groups", &["reduce-group", "y", "--groups", "2", "--merge-x", "center", "--merge-y", "sum"]);
    assert!(text.lines().any(|l| l.ends_with(",1,4")) && text.lines().any(|l| l.ends_with(",3,24")), "{text}");
    // spiky is 5 but for the third row.
    let text = run_export(&dir, "ref", &["reduce-group", "y", "--reference", "spiky"]);
    assert!(text.lines().any(|l| l.ends_with(",2,5,5")) && text.lines().any(|l| l.ends_with(",2,8,100")), "{text}");
    let data = data_file(&dir);
    let refuse = |more: &[&str], why: &str| {
        let mut args = vec!["analyze", "reduce-group", data.to_str().unwrap(), "--y", "y"];
        args.extend_from_slice(more);
        let (ok, _, err) = argos(&args);
        assert!(!ok && err.contains(why), "{more:?}: {err}");
    };
    refuse(&["--by", "groups", "--every", "2"], "--by does not fit");
    refuse(&["--every", "2", "--x-min", "1"], "change nothing here");
    refuse(&["--by", "reference"], "reference column");
    refuse(&["--reference", "nothing"], "nothing");
    refuse(&["--step", "0"], "above 0");
}
