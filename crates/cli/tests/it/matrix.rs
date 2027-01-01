//! Checks of `argos matrix`: new, set, transform, convert, to-sheet, stats and plot.

use argos_core::Project;
use argos_core::graph::FieldSource;
use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-matrix-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn argos(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_argos")).args(args).output().expect("the program starts");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn ok(args: &[&str]) -> String {
    let (good, out, err) = argos(args);
    assert!(good, "{args:?}: {err}");
    out
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn load(path: &Path) -> Project {
    argos_io::project_file::load(path).expect("the saved project loads")
}

/// The first sheet of the first matrix of a saved project.
fn sheet0(path: &Path) -> argos_core::MatrixSheet {
    load(path).matrix_books().next().expect("a matrix").sheets[0].clone()
}

fn new_matrix(dir: &Path) -> PathBuf {
    let path = dir.join("m.argos");
    ok(&[
        "matrix",
        "new",
        "-o",
        s(&path),
        "--cols",
        "4",
        "--rows",
        "3",
        "--x-range=10:40",
        "--y-range=1:3",
        "--formula",
        "i*10+j",
        "--long-name",
        "demo",
    ]);
    path
}

#[test]
fn new_makes_a_matrix_from_a_formula() {
    let dir = scratch("new");
    let p = load(&new_matrix(&dir));
    let m = p.matrix_books().next().unwrap();
    assert_eq!(m.long_name, "demo");
    let sheet = &m.sheets[0];
    assert_eq!((sheet.rows, sheet.cols), (3, 4));
    assert_eq!(sheet.value(2, 3), 34.0);
    assert_eq!((sheet.x_at(1), sheet.y_at(2)), (20.0, 3.0));
}

#[test]
fn set_changes_values_and_size_and_a_bad_formula_is_an_error() {
    let dir = scratch("set");
    let path = new_matrix(&dir);
    ok(&[
        "matrix",
        "set",
        s(&path),
        "--formula",
        "x+y",
        "--cols",
        "2",
        "--rows",
        "2",
        "--x-range=0:1",
        "--y-range=0:2",
    ]);
    let sheet = &sheet0(&path);
    assert_eq!((sheet.rows, sheet.cols), (2, 2));
    assert_eq!(sheet.value(1, 1), 3.0);
    let before = std::fs::read(&path).unwrap();
    let (good, _, err) = argos(&["matrix", "set", s(&path), "--formula", "i +"]);
    assert!(!good && err.contains("error"), "{err}");
    assert_eq!(std::fs::read(&path).unwrap(), before, "the project is untouched");
}

#[test]
fn transform_operations() {
    let dir = scratch("transform");
    let path = new_matrix(&dir);
    let out = dir.join("t.argos");
    ok(&["matrix", "transform", s(&path), "transpose", "-o", s(&out)]);
    let sheet = &sheet0(&out);
    assert_eq!((sheet.rows, sheet.cols), (4, 3));
    assert_eq!(sheet.value(3, 2), 34.0);
    ok(&["matrix", "transform", s(&path), "expand", "-o", s(&out)]);
    assert_eq!(sheet0(&out).cols, 8);
    ok(&["matrix", "transform", s(&path), "flip-horizontal", "--coordinates", "-o", s(&out)]);
    let sheet = &sheet0(&out);
    assert_eq!((sheet.value(0, 0), sheet.x_at(0)), (14.0, 40.0));
    ok(&["matrix", "transform", s(&path), "rotate-cw", "-o", s(&out)]);
    assert_eq!(sheet0(&out).value(0, 0), 31.0);
    let (good, _, err) = argos(&["matrix", "transform", s(&path), "shrink", "--cols", "0", "-o", s(&out)]);
    assert!(!good && err.contains("at least 1"), "{err}");
}

#[test]
fn stats_prints_the_numbers() {
    let dir = scratch("stats");
    let path = new_matrix(&dir);
    let out = ok(&["matrix", "stats", s(&path)]);
    assert!(out.contains("n        12") && out.contains("sum      270") && out.contains("min      11"), "{out}");
}

#[test]
fn convert_a_worksheet_and_xyz_columns_and_back() {
    let dir = scratch("convert");
    let csv = dir.join("table.csv");
    std::fs::write(&csv, "A,B,C\n1,5,9\n2,6,10\n3,7,11\n4,8,12\n").unwrap();
    let out = dir.join("c.argos");
    ok(&["matrix", "convert", s(&csv), "-o", s(&out)]);
    let p = load(&out);
    let sheet = &p.matrix_books().next().unwrap().sheets[0];
    assert_eq!((sheet.rows, sheet.cols), (4, 3));
    assert_eq!((sheet.value(0, 2), sheet.x_at(2), sheet.y_at(3)), (9.0, 3.0, 4.0));

    let xyz = dir.join("xyz.csv");
    let mut text = String::from("x,y,z\n");
    for x in [1, 2, 3] {
        for y in [10, 20, 30, 40] {
            text.push_str(&format!("{x},{y},{}\n", x * 100 + y));
        }
    }
    std::fs::write(&xyz, text).unwrap();
    let out2 = dir.join("g.argos");
    ok(&["matrix", "convert", s(&xyz), "-o", s(&out2), "--xyz"]);
    let sheet = &sheet0(&out2);
    assert_eq!((sheet.rows, sheet.cols), (4, 3));
    assert_eq!((sheet.value(1, 2), sheet.y_at(3)), (320.0, 40.0));

    // Back to a worksheet, written as text too.
    let txt = dir.join("back.txt");
    ok(&["matrix", "to-sheet", s(&out2), "--method", "xyz", "--export", s(&txt), "-o", s(&dir.join("b.argos"))]);
    let text = std::fs::read_to_string(&txt).unwrap();
    assert_eq!(text.lines().count(), 1 + 12, "{text}");
    assert!(text.lines().nth(1).unwrap().contains("1\t10\t110"), "{text}");

    // Scattered points are refused by the regular gridding.
    let scatter = dir.join("scatter.csv");
    std::fs::write(&scatter, "x,y,z\n0.113,0.207,1\n0.911,0.1,2\n0.5,0.549,3\n0.2,0.9,4\n0.83,0.8,5\n0.4,0.151,6\n")
        .unwrap();
    let (good, _, err) = argos(&["matrix", "convert", s(&scatter), "-o", s(&dir.join("x.argos")), "--xyz"]);
    assert!(!good && err.contains("regular grid"), "{err}");
}

#[test]
fn scattered_points_are_gridded_by_the_chosen_method() {
    let dir = scratch("gridding");
    let csv = dir.join("scatter.csv");
    // A plane z = 1 + 2x + 3y at scattered places.
    let mut text = String::from("x,y,z\n");
    for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.3, 0.6), (0.7, 0.2), (0.5, 0.45), (0.8, 0.9)] {
        text.push_str(&format!("{x},{y},{}\n", 1.0 + 2.0 * x + 3.0 * y));
    }
    std::fs::write(&csv, text).unwrap();
    let base = ["matrix", "convert", s(&csv), "--xyz", "--cols", "5", "--rows", "3", "--method"];
    for method in ["renka-cline", "shepard", "kriging", "auto"] {
        let out = dir.join(format!("{method}.argos"));
        let printed = ok(&[&base[..], &[method, "-o", s(&out)]].concat());
        assert!(printed.contains("Gridding method:"), "{printed}");
        let m = sheet0(&out);
        assert_eq!((m.rows, m.cols, m.x_to, m.y_to), (3, 5, 1.0, 1.0), "{method}");
        if method != "kriging" {
            assert!((m.value(1, 2) - 3.5).abs() < 1e-9, "{method}: {}", m.value(1, 2));
        }
    }
    // The thin plate spline smooths, and takes 35 x 35 without a size.
    let out = dir.join("tps.argos");
    ok(&["matrix", "convert", s(&csv), "--xyz", "--method", "tps", "-o", s(&out)]);
    assert_eq!((sheet0(&out).rows, sheet0(&out).cols), (35, 35));
    // A restricted range and no extrapolation.
    let out = dir.join("in.argos");
    ok(&[
        "matrix",
        "convert",
        s(&csv),
        "--xyz",
        "--method",
        "nearest",
        "--x-range",
        "-1:2",
        "--no-extrapolation",
        "-o",
        s(&out),
    ]);
    let m = sheet0(&out);
    assert_eq!((m.x_from, m.x_to), (-1.0, 2.0));
    assert!(m.value(0, 0).is_nan() && m.value(10, 10).is_finite());
    // A parameter needs a method, and a bad one is named.
    let (good, _, err) = argos(&["matrix", "convert", s(&csv), "--xyz", "--cols", "4", "-o", s(&out)]);
    assert!(!good && err.contains("--method"), "{err}");
    let (good, _, err) = argos(&[&base[..], &["kriging", "--smoothing", "3", "-o", s(&out)]].concat());
    assert!(!good && err.contains("between 0 and 2"), "{err}");
}

#[test]
fn plot_a_matrix_in_each_template_and_save_the_graph() {
    let dir = scratch("plot");
    let path = new_matrix(&dir);
    for t in ["contour", "contour-lines", "heatmap"] {
        let svg = dir.join(format!("{t}.svg"));
        let saved = dir.join(format!("{t}.argos"));
        ok(&["matrix", "plot", s(&path), "-o", s(&svg), "-t", t, "--save", s(&saved)]);
        let text = std::fs::read_to_string(&svg).unwrap();
        assert!(text.contains("<svg") && text.contains("<path") || text.contains("<rect"), "{t}");
        let p = load(&saved);
        let g = p.graphs().next().expect("the graph is saved");
        let f = g.layers[0].field.as_ref().expect("with its field");
        assert!(matches!(f.source, FieldSource::Matrix { .. }));
    }
    let png = dir.join("c.png");
    ok(&["matrix", "plot", s(&path), "-o", s(&png), "--dpi", "50", "--major", "4", "--z-min=0", "--z-max=50"]);
    assert_eq!(&std::fs::read(&png).unwrap()[1..4], b"PNG");
    let (good, _, err) = argos(&["matrix", "plot", s(&path), "-o", s(&png), "-t", "nonsense"]);
    assert!(!good && err.contains("unknown template"), "{err}");
}

#[test]
fn plot_xyz_columns_with_and_without_a_grid() {
    let dir = scratch("plotxyz");
    let csv = dir.join("pts.csv");
    let mut text = String::from("x,y,z\n");
    for i in 0..40 {
        let (x, y) = (
            f64::from(i * 7 % 40) / 10.0 + f64::from(i % 3) * 0.031,
            f64::from(i * 13 % 40) / 10.0 + f64::from(i % 5) * 0.017,
        );
        text.push_str(&format!("{x},{y},{}\n", x * x - y));
    }
    std::fs::write(&csv, text).unwrap();
    let svg = dir.join("o.svg");
    ok(&["matrix", "plot", s(&csv), "-o", s(&svg)]);
    assert!(std::fs::read_to_string(&svg).unwrap().contains("<path"));
    let (good, _, err) = argos(&["matrix", "plot", s(&csv), "-o", s(&svg), "-t", "heatmap"]);
    assert!(!good && err.contains("regular grid"), "a heat map needs a grid: {err}");
}

#[test]
fn a_contour_of_scattered_points_shows_its_triangles_points_and_a_boundary() {
    let dir = scratch("tricontour");
    let csv = dir.join("pts.csv");
    // Five points of a pyramid, and an outline round its lower half. The spare rows of the outline are empty.
    let text = "x,y,z,ex,ey\n0,0,0,0,0\n4,0,0,4,0\n4,4.1,0,4,2\n0,4,0,0,2\n2,2,8,,\n";
    std::fs::write(&csv, text).unwrap();
    let (svg, project) = (dir.join("o.svg"), dir.join("o.argos"));
    let base = ["matrix", "plot", s(&csv), "--xyz", "x,y,z", "-o", s(&svg)];
    let run = |more: &[&str]| argos(&[&base[..], more].concat());
    assert!(run(&[]).0);
    let plain = std::fs::read_to_string(&svg).unwrap();
    let more = ["--show-triangles", "--show-points", "--boundary", "ex,ey", "--save", s(&project)];
    let (good, _, err) = run(&more);
    assert!(good, "{err}");
    assert_ne!(std::fs::read_to_string(&svg).unwrap(), plain);
    let saved = argos_io::open_project(&project).unwrap().project;
    let field = saved.graphs().next().unwrap().layers[0].field.clone().unwrap();
    assert!(field.xyz.show_triangles && field.xyz.show_points);
    let b = field.xyz.boundary.unwrap();
    assert_eq!(saved.numeric(b.x.unwrap()).unwrap()[..4], [0.0, 4.0, 4.0, 0.0]);
    assert_eq!(saved.numeric(b.y.unwrap()).unwrap()[..4], [0.0, 0.0, 2.0, 2.0]);
    for (more, want) in [
        (&["--boundary", "ex"][..], "two columns"),
        (&["--boundary", "ex,nowhere"], "nowhere"),
        (&["--boundary", "ex,ey", "-t", "heatmap"], "contour of XYZ columns"),
    ] {
        let (good, _, err) = run(more);
        assert!(!good && err.contains(want), "{more:?}: {err}");
    }
    // Points on one line have no surface.
    std::fs::write(&csv, "x,y,z\n1,1,1\n2,2,5\n3.5,3.5,2\n").unwrap();
    let (good, _, err) = run(&[]);
    assert!(!good && err.contains("line"), "{err}");
}

#[test]
fn a_matrix_survives_saving_as_opj() {
    // T472: the Origin project holds the matrix itself, so no companion is needed.
    let dir = scratch("opj");
    let opj = dir.join("m.opj");
    let (good, out, err) = argos(&["matrix", "new", "-o", s(&opj), "--cols", "3", "--rows", "2", "--formula", "i+j"]);
    assert!(good, "{err}");
    assert!(!dir.join("m.opj.argos").exists(), "nothing is left out of the .opj: {out}{err}");
    let opened = argos_io::open_project(&opj).expect("the .opj opens");
    let m = opened.project.matrix_books().next().expect("a matrix").sheets[0].clone();
    assert_eq!((m.rows, m.cols, m.value(1, 2)), (2, 3, 5.0));
}

#[test]
fn filter_writes_a_new_matrix_or_replaces_the_values() {
    let dir = scratch("filter");
    // Rows 11..14, 21..24, 31..34.
    let path = new_matrix(&dir);
    let out = ok(&["matrix", "filter", s(&path), "horizontal-sobel"]);
    assert!(out.contains("sheet Horizontal Sobel (4 columns x 3 rows, x from 10 to 40"), "{out}");
    let p = load(&path);
    let books: Vec<_> = p.matrix_books().collect();
    assert_eq!(books.len(), 2);
    assert_eq!(books[0].sheets[0].value(1, 1), 22.0, "the input stays");
    let f = &books[1].sheets[0];
    // Inside: 11 + 2*12 + 13 - (31 + 2*32 + 33) = -80. In the corner zeros pad: 0 - (2*21 + 22) = -64.
    assert_eq!((f.value(1, 1), f.value(0, 0)), (-80.0, -64.0));
    let copy = dir.join("copy.argos");
    let out = ok(&["matrix", "filter", s(&path), "average", "--padding", "repeat", "--in-place", "-o", s(&copy)]);
    assert!(out.contains("Average written over sheet MSheet1 of MBook1"), "{out}");
    let p = load(&copy);
    assert_eq!(p.matrix_books().count(), 2, "no new window");
    let f = sheet0(&copy);
    // The corner: (4*11 + 2*12 + 2*21 + 22) / 9 = 132 / 9.
    assert!((f.value(0, 0) - 132.0 / 9.0).abs() < 1e-12 && (f.value(1, 1) - 22.0).abs() < 1e-12);
    assert_eq!(f.name, "MSheet1");
    assert_eq!(sheet0(&path).value(0, 0), 11.0, "-o leaves the project alone");
}

/// T803: Analysis > Signal Processing > Wavelet > 2D Decompose and 2D Reconstruction.
#[test]
fn wavelet2d_decomposes_into_four_sheets_and_reconstructs_the_matrix() {
    let dir = scratch("wavelet2d");
    let path = dir.join("w.argos");
    // Value (r, c) = 10 (r + 1) + (c + 1), as in the filter test.
    ok(&["matrix", "new", "-o", s(&path), "--cols", "6", "--rows", "4", "--formula", "i*10+j", "--long-name", "demo"]);
    ok(&["matrix", "wavelet2d", s(&path), "decompose"]);
    let p = load(&path);
    let books: Vec<_> = p.matrix_books().collect();
    assert_eq!(books.len(), 2, "a new matrix book");
    let d = books[1];
    let names: Vec<&str> = d.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["ca", "ch", "cv", "cd"]);
    assert_eq!((d.sheets[0].rows, d.sheets[0].cols), (2, 3));
    // Haar: the approximation is the sum of a 2 x 2 block over 2: (11 + 12 + 21 + 22) / 2 and (35 + 36 + 45 + 46) / 2.
    assert!((d.sheets[0].value(0, 0) - 33.0).abs() < 1e-9 && (d.sheets[0].value(1, 2) - 81.0).abs() < 1e-9);
    // Numbers that go up by the same step along both directions have no diagonal detail.
    assert!(d.sheets[3].values().iter().all(|v| v.abs() < 1e-12));
    // Reconstruction from the same book (Haar, the default) gives the input back.
    let name = d.name.clone();
    ok(&["matrix", "wavelet2d", s(&path), "reconstruct", "--matrix", name.as_str()]);
    let p = load(&path);
    let back = p.matrix_books().nth(2).expect("the reconstruction").sheets[0].clone();
    for r in 0..4 {
        for c in 0..6 {
            let want = (10 * (r + 1) + (c + 1)) as f64;
            assert!((back.value(r, c) - want).abs() < 1e-9, "({r}, {c}) = {}", back.value(r, c));
        }
    }
}

/// T803: 2D Decompose refuses an odd size and a wrong wavelet name, and changes nothing.
#[test]
fn wavelet2d_refuses_an_odd_size_and_an_unknown_wavelet() {
    let dir = scratch("wavelet2d-bad");
    let path = new_matrix(&dir);
    let (good, _, err) = argos(&["matrix", "wavelet2d", s(&path), "decompose"]);
    assert!(!good && err.contains("even"), "{err}");
    let (good, _, err) = argos(&["matrix", "wavelet2d", s(&path), "decompose", "--wavelet", "bogus"]);
    assert!(!good && err.contains("is not a wavelet"), "{err}");
    assert_eq!(load(&path).matrix_books().count(), 1, "no new window");
}

/// T818: Convert to Matrix > Expand.
#[test]
fn convert_expand_joins_rows_or_columns_and_says_what_did_not_fit() {
    let dir = scratch("expand");
    let csv = dir.join("wrapped.csv");
    // A matrix of 6 columns written 3 to a line, and one line too many.
    std::fs::write(&csv, "a,b,c\n1,2,3\n4,5,6\n7,8,9\n10,11,12\n13,14,15\n").unwrap();
    let out = dir.join("m.argos");
    let (good, text, err) = argos(&["matrix", "convert", s(&csv), "-o", s(&out), "--expand", "2"]);
    assert!(good, "{err}");
    assert!(text.contains("(6 columns x 3 rows, x from 1 to 10, y from 1 to 10)"), "{text}");
    assert!(err.contains("note: the last matrix row got only 1 of 2 worksheet rows, the rest is empty"), "{err}");
    let m = sheet0(&out);
    let expected: Vec<f64> = (1..=15).map(f64::from).collect();
    assert_eq!(&m.values()[..15], expected);
    assert!(m.values()[15..].iter().all(|v| v.is_nan()));
    assert_eq!(load(&out).workbooks().count(), 1, "the worksheet stays");

    // Columns, of named columns only: b under a.
    let (good, _, err) = argos(&[
        "matrix",
        "convert",
        s(&csv),
        "-o",
        s(&out),
        "--expand",
        "2",
        "--order",
        "columns",
        "--columns",
        "A,B",
    ]);
    assert!(good && !err.contains("note:"), "{err}");
    let m = sheet0(&out);
    assert_eq!((m.rows, m.cols), (10, 1));
    assert_eq!(m.values(), [1.0, 4.0, 7.0, 10.0, 13.0, 2.0, 5.0, 8.0, 11.0, 14.0]);

    // The empty end stays, as in Origin.
    ok(&["matrix", "convert", s(&csv), "-o", s(&out), "--expand", "6"]);
    assert_eq!((sheet0(&out).rows, sheet0(&out).cols), (1, 18));

    let saved = std::fs::read(&out).unwrap();
    for bad in ["0", "-2", "1.5", "two"] {
        let (good, _, err) = argos(&["matrix", "convert", s(&csv), "-o", s(&out), "--expand", bad]);
        assert!(!good && err.contains("a whole number of at least 1") && err.contains(bad), "{bad}: {err}");
    }
    let (good, _, err) = argos(&["matrix", "convert", s(&csv), "-o", s(&out), "--expand", "1000000000"]);
    assert!(!good && err.contains("too large"), "{err}");
    for other in [
        &["--expand", "2", "--xyz"][..],
        &["--expand", "2", "--layout", "x-across"],
        &["--expand", "2", "--no-trim"],
        &["--order", "columns"],
    ] {
        let (good, _, err) = argos(&[&["matrix", "convert", s(&csv), "-o", s(&out)][..], other].concat());
        assert!(!good && err.contains("--expand"), "{other:?}: {err}");
    }
    assert_eq!(std::fs::read(&out).unwrap(), saved, "a refusal writes nothing");
}

#[test]
fn gridding_options_a_method_does_not_use_are_refused() {
    let dir = scratch("gridding-options");
    let csv = dir.join("g.csv");
    std::fs::write(&csv, "x,y,z\n0,0,1\n1,0,2\n0,1,3\n1,1,4\n").unwrap();
    let out = dir.join("g.argos");
    let run = |more: &[&str]| argos(&[&["matrix", "convert", s(&csv), "-o", s(&out), "--xyz"][..], more].concat());
    for (method, option) in [
        ("regular", &["--cols", "9"][..]),
        ("renka-cline", &["--radius", "0.1"]),
        ("renka-cline", &["--smoothing", "9"]),
        ("tps", &["--duplicates", "max"]),
        ("sparse", &["--no-extrapolation"]),
        ("auto", &["--min-points", "3"]),
    ] {
        let (good, _, err) = run(&[&["--method", method][..], option].concat());
        assert!(!good && err.contains("does not use") && err.contains(option[0]), "{method} {option:?}: {err}");
    }
    let (good, _, err) = run(&["--method", "nearest", "--cols", "0", "--rows", "3"]);
    assert!(!good && err.contains("at least 1"), "{err}");
    assert!(!out.exists(), "a refusal writes nothing");

    let (good, _, err) = run(&["--method", "auto", "--cols", "9", "--rows", "9"]);
    assert!(good && err.contains("laid out as it is"), "{err}");
    // The spline through the points takes several values at one place as one.
    let (good, _, err) =
        run(&["--method", "tps", "--smoothing", "0", "--duplicates", "max", "--cols", "2", "--rows", "2"]);
    assert!(good, "{err}");
    assert!((sheet0(&out).value(1, 1) - 4.0).abs() < 1e-9);
    // No point of the four lies on a node inside this range.
    let (good, _, err) = run(&["--method", "sparse", "--cols", "3", "--rows", "3", "--x-range=-0.3:1.6"]);
    assert!(good && err.contains("every cell of the matrix is empty"), "{err}");
}

/// A project with one matrix of `rows` x `cols` values (row by row) on the given X and Y ranges (T835).
fn matrix_with_values(path: &Path, rows: usize, cols: usize, values: Vec<f64>, x: (f64, f64), y: (f64, f64)) {
    let mut p = Project::made_now();
    let id = p.add_matrix_book("");
    let old = p.matrix_sheet(id, 0).unwrap().clone();
    *p.matrix_sheet_mut(id, 0).unwrap() =
        argos_core::MatrixSheet::from_values(old.name, old.data_id, rows, cols, values, x, y).unwrap();
    argos_io::project_file::save(&p, path).unwrap();
}

/// The brief's A(1) matrix: 3 rows x 4 columns, X 0..3 and Y 0..2.
fn small_matrix(path: &Path) {
    matrix_with_values(
        path,
        3,
        4,
        vec![1.0, 2.0, 4.0, 7.0, 2.0, 3.0, 5.0, 8.0, 5.0, 6.0, 8.0, 11.0],
        (0.0, 3.0),
        (0.0, 2.0),
    );
}

#[test]
fn integrate_prints_the_volume_and_the_cells_left_out() {
    // Expected values from scipy.integrate.trapezoid applied twice (the brief's case A1).
    let dir = scratch("integrate");
    let path = dir.join("a.argos");
    small_matrix(&path);
    let out = ok(&["matrix", "integrate", s(&path)]);
    assert!(out.contains("volume  29\n") && out.contains("cells left out  0"), "{out}");
    matrix_with_values(
        &path,
        3,
        4,
        vec![1.0, 2.0, 4.0, 7.0, 2.0, 3.0, 5.0, 8.0, 5.0, 6.0, 8.0, 11.0],
        (3.0, 0.0),
        (0.0, 2.0),
    );
    assert!(ok(&["matrix", "integrate", s(&path)]).contains("volume  29\n"), "a reversed range gives the same");
    matrix_with_values(
        &path,
        3,
        4,
        vec![f64::NAN, 2.0, 4.0, 7.0, 2.0, 3.0, 5.0, 8.0, 5.0, 6.0, 8.0, 11.0],
        (0.0, 3.0),
        (0.0, 2.0),
    );
    let out = ok(&["matrix", "integrate", s(&path)]);
    assert!(out.contains("volume  27\n") && out.contains("cells left out  1"), "{out}");
}

/// Writes a copy of the 2 x 3 matrix of the brief's case C: [-3, -1, 0], [1, 2.005, --].
fn replace_input(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    matrix_with_values(&path, 2, 3, vec![-3.0, -1.0, 0.0, 1.0, 2.005, f64::NAN], (1.0, 3.0), (1.0, 2.0));
    path
}

#[test]
fn replace_follows_the_brief_cases() {
    let dir = scratch("replace");
    // equal 2 within 0.01 becomes 9: only 2.005
    let p = replace_input(&dir, "eq.argos");
    let out = ok(&["matrix", "replace", s(&p), "--condition", "eq", "--find", "2", "--replace", "9"]);
    assert!(out.contains("cells found  1"), "{out}");
    let f = sheet0(&p);
    assert_eq!(
        f.values().to_vec().iter().map(|v| if v.is_nan() { 0.0 } else { *v }).collect::<Vec<_>>(),
        vec![-3.0, -1.0, 0.0, 1.0, 9.0, 0.0]
    );
    // greater than 1.5, absolute value, keep sign: [-10, -1, 0], [1, 10, --]
    let p = replace_input(&dir, "gt.argos");
    let out = ok(&[
        "matrix",
        "replace",
        s(&p),
        "--condition",
        "gt",
        "--find",
        "1.5",
        "--replace",
        "10",
        "--absolute",
        "--keep-sign",
    ]);
    assert!(out.contains("cells found  2"), "{out}");
    let f = sheet0(&p);
    assert_eq!((f.value(0, 0), f.value(0, 1), f.value(1, 1)), (-10.0, -1.0, 10.0));
    // not equal 0, replace 1, else missing: [1, 1, --], [1, 1, --]
    let p = replace_input(&dir, "ne.argos");
    ok(&["matrix", "replace", s(&p), "--condition", "ne", "--find", "0", "--replace", "1", "--else-missing"]);
    let f = sheet0(&p);
    assert_eq!((f.value(0, 0), f.value(0, 1), f.value(1, 0), f.value(1, 1)), (1.0, 1.0, 1.0, 1.0));
    assert!(f.value(0, 2).is_nan() && f.value(1, 2).is_nan());
    // equal -- replaced by 7: only the last cell
    let p = replace_input(&dir, "missing.argos");
    let out = ok(&["matrix", "replace", s(&p), "--find", "--", "--replace", "7", "-o", s(&dir.join("m2.argos"))]);
    assert!(out.contains("cells found  1"), "{out}");
    let f = sheet0(&dir.join("m2.argos"));
    assert_eq!((f.value(1, 2), f.value(1, 1), f.value(0, 0)), (7.0, 2.005, -3.0));
    assert!(sheet0(&p).value(1, 2).is_nan(), "-o leaves the project alone");
}

#[test]
fn interpolate_gives_the_brief_numbers_by_each_method() {
    // The brief's B input: X 0..4, Y 0..3, z = sin(x) + 0.5 y^2 + 0.1 x y; output 4 x 3, same ranges.
    // Expected from scipy (RectBivariateSpline, RegularGridInterpolator), rows from first to last.
    let dir = scratch("interpolate");
    let path = dir.join("i.argos");
    let mut vals = Vec::new();
    for r in 0..4 {
        for c in 0..5 {
            let (x, y) = (c as f64, r as f64);
            vals.push(x.sin() + 0.5 * y * y + 0.1 * x * y);
        }
    }
    matrix_with_values(&path, 4, 5, vals, (0.0, 4.0), (0.0, 3.0));
    let cases = [
        (
            "spline",
            vec![
                vec![0.0, 0.9626088883, 0.4559613570, -0.7568024953],
                vec![1.1250000000, 2.2876088883, 1.9809613570, 0.9681975047],
                vec![4.5000000000, 5.8626088883, 5.7559613570, 4.9431975047],
            ],
        ),
        (
            "bilinear",
            vec![
                vec![0.0, 0.8640797988, 0.3971791476, -0.7568024953],
                vec![1.2500000000, 2.3140797988, 2.0471791476, 1.0931975047],
                vec![4.5000000000, 5.7640797988, 5.6971791476, 4.9431975047],
            ],
        ),
        (
            "nearest",
            vec![
                vec![0.0, 0.8414709848, 0.1411200081, -0.7568024953],
                vec![2.0000000000, 3.0414709848, 2.7411200081, 2.0431975047],
                vec![4.5000000000, 5.6414709848, 5.5411200081, 4.9431975047],
            ],
        ),
    ];
    for (method, expect) in cases {
        let out = dir.join(format!("{method}.argos"));
        let text =
            ok(&["matrix", "interpolate", s(&path), "--method", method, "--cols", "4", "--rows", "3", "-o", s(&out)]);
        assert!(text.contains("sheet"), "{text}");
        let p = load(&out);
        let book = p.matrix_books().nth(1).expect("a new matrix book");
        assert_eq!(book.long_name, "Interpolation of MBook1");
        let f = &book.sheets[0];
        assert_eq!((f.rows, f.cols), (3, 4));
        for (r, row) in expect.iter().enumerate() {
            for (c, v) in row.iter().enumerate() {
                assert!((f.value(r, c) - v).abs() < 1e-9, "{method} at ({r}, {c}): {} vs {v}", f.value(r, c));
            }
        }
    }
    // Spline refuses a missing value
    let holey = dir.join("holey.argos");
    let mut vals = vec![0.0; 20];
    vals[7] = f64::NAN;
    matrix_with_values(&holey, 4, 5, vals, (0.0, 4.0), (0.0, 3.0));
    let (good, _, err) = argos(&["matrix", "interpolate", s(&holey), "--cols", "4", "--rows", "3"]);
    assert!(!good && err.contains("fill the missing ones first"), "{err}");
}

#[test]
fn export_writes_the_matrix_as_ascii_with_or_without_coordinates() {
    let dir = scratch("export");
    let path = dir.join("e.argos");
    small_matrix(&path);
    let dat = dir.join("e.dat");
    ok(&["matrix", "export", s(&path), "-o", s(&dat)]);
    assert_eq!(std::fs::read_to_string(&dat).unwrap(), "1\t2\t4\t7\r\n2\t3\t5\t8\r\n5\t6\t8\t11\r\n");
    let xy = dir.join("exy.txt");
    ok(&["matrix", "export", s(&path), "-o", s(&xy), "--xy"]);
    assert_eq!(
        std::fs::read_to_string(&xy).unwrap(),
        "--\t0\t1\t2\t3\r\n0\t1\t2\t4\t7\r\n1\t2\t3\t5\t8\r\n2\t5\t6\t8\t11\r\n"
    );
    // a csv file: comma by default, a semicolon with decimal commas
    let two = dir.join("two.argos");
    matrix_with_values(&two, 2, 2, vec![1.5, 2.0, 3.0, 4.0], (0.0, 1.0), (0.0, 1.0));
    let csv = dir.join("c.csv");
    ok(&["matrix", "export", s(&two), "-o", s(&csv)]);
    assert_eq!(std::fs::read_to_string(&csv).unwrap(), "1.5,2\r\n3,4\r\n");
    let semi = dir.join("s.csv");
    ok(&["matrix", "export", s(&two), "-o", s(&semi), "--separator", "semicolon"]);
    assert_eq!(std::fs::read_to_string(&semi).unwrap(), "1,5;2\r\n3;4\r\n");
    // a csv file takes a comma or a semicolon only
    let (good, _, err) = argos(&["matrix", "export", s(&two), "-o", s(&csv), "--separator", "tab"]);
    assert!(!good && err.contains("comma or a semicolon"), "{err}");
}

#[test]
fn export_writes_missing_values_at_the_end_of_a_column_as_dashes() {
    // Review of T835: a missing value in the last row of a column is "--" too, with each separator.
    let dir = scratch("export-missing");
    let path = dir.join("m.argos");
    matrix_with_values(&path, 2, 2, vec![1.0, 2.0, 3.0, f64::NAN], (0.0, 1.0), (0.0, 1.0));
    let tab = dir.join("tab.dat");
    ok(&["matrix", "export", s(&path), "-o", s(&tab)]);
    assert_eq!(std::fs::read_to_string(&tab).unwrap(), "1\t2\r\n3\t--\r\n");
    let space = dir.join("space.txt");
    ok(&["matrix", "export", s(&path), "-o", s(&space), "--separator", "space"]);
    assert_eq!(std::fs::read_to_string(&space).unwrap(), "1 2\r\n3 --\r\n");
    // a missing value in the middle and a last row of only missing values
    matrix_with_values(&path, 2, 2, vec![f64::NAN, 2.0, 3.0, 4.0], (0.0, 1.0), (0.0, 1.0));
    let mid = dir.join("mid.dat");
    ok(&["matrix", "export", s(&path), "-o", s(&mid), "--separator", "space"]);
    assert_eq!(std::fs::read_to_string(&mid).unwrap(), "-- 2\r\n3 4\r\n");
    matrix_with_values(&path, 2, 2, vec![1.0, 2.0, f64::NAN, f64::NAN], (0.0, 1.0), (0.0, 1.0));
    let last = dir.join("last.dat");
    ok(&["matrix", "export", s(&path), "-o", s(&last)]);
    assert_eq!(std::fs::read_to_string(&last).unwrap(), "1\t2\r\n--\t--\r\n");
}

#[test]
fn interpolate_takes_negative_and_reversed_x_and_y_ranges() {
    // values equal the X coordinate, so a linear method gives back the positions of the new grid
    let dir = scratch("interp-ranges");
    let path = dir.join("r.argos");
    let mut vals = Vec::new();
    for _ in 0..2 {
        for c in 0..5 {
            vals.push(c as f64);
        }
    }
    matrix_with_values(&path, 2, 5, vals, (0.0, 4.0), (0.0, 1.0));
    let out = dir.join("neg.argos");
    ok(&[
        "matrix",
        "interpolate",
        s(&path),
        "--method",
        "bilinear",
        "--cols",
        "3",
        "--rows",
        "2",
        "--x-range=-3:-1",
        "--y-range=0:1",
        "-o",
        s(&out),
    ]);
    let loaded = load(&out);
    let f = &loaded.matrix_books().nth(1).unwrap().sheets[0];
    assert_eq!((f.value(0, 0), f.value(0, 1), f.value(0, 2)), (-3.0, -2.0, -1.0));
    assert_eq!((f.x_from, f.x_to), (-3.0, -1.0));
    let rev = dir.join("rev.argos");
    ok(&[
        "matrix",
        "interpolate",
        s(&path),
        "--method",
        "bilinear",
        "--cols",
        "3",
        "--rows",
        "2",
        "--x-range=2:0",
        "--y-range=1:0",
        "-o",
        s(&rev),
    ]);
    let loaded = load(&rev);
    let f = &loaded.matrix_books().nth(1).unwrap().sheets[0];
    assert_eq!((f.value(0, 0), f.value(0, 1), f.value(0, 2)), (2.0, 1.0, 0.0));
    assert_eq!((f.y_from, f.y_to), (1.0, 0.0));
}

#[test]
fn replace_and_interpolate_refuse_infinity_and_nan_typed_as_a_number() {
    let dir = scratch("refuse-inf");
    let path = dir.join("i.argos");
    small_matrix(&path);
    for text in ["inf", "-inf", "NaN"] {
        let (good, _, err) = argos(&["matrix", "replace", s(&path), "--find", text, "--replace", "1"]);
        assert!(!good && err.contains("must be a number or --"), "{text}: {err}");
        let (good, _, err) = argos(&["matrix", "replace", s(&path), "--find", "2", "--replace", text]);
        assert!(!good && err.contains("must be a number or --"), "{text}: {err}");
    }
}

#[test]
fn a_matrix_range_that_is_not_finite_is_refused_and_nothing_is_written() {
    // The project file cannot hold such a range: it was written and could not be opened again.
    let dir = scratch("refuse-range");
    let path = new_matrix(&dir);
    let before = std::fs::read(&path).unwrap();
    let csv = dir.join("g.csv");
    std::fs::write(&csv, "x,y,z\n0,0,1\n1,0,2\n0,1,3\n1,1,4\n").unwrap();
    let out = dir.join("out.argos");
    let runs: [&[&str]; 5] = [
        &["new", "-o", s(&out)],
        &["set", s(&path)],
        &["interpolate", s(&path), "--method", "nearest", "-o", s(&out)],
        &["convert", s(&csv), "-o", s(&out), "--xyz"],
        &["convert", s(&csv), "-o", s(&out), "--xyz", "--method", "nearest"],
    ];
    for run in runs {
        for option in ["--x-range", "--y-range"] {
            for range in ["nan:1", "1:NaN", "-inf:1", "0:inf", "0:1e999"] {
                let typed = format!("{option}={range}");
                let (good, _, err) = argos(&[&["matrix"][..], run, &[typed.as_str()]].concat());
                assert!(!good && err.contains("range"), "{run:?} {typed}: {err}");
                assert!(!out.exists(), "{run:?} {typed}: a refusal writes nothing");
            }
        }
    }
    assert!(std::fs::read(&path).unwrap() == before, "the project is as it was");
}

/// T755: Analysis > Mathematics > Custom Filter, with the kernel typed in or taken from the sheet of another matrix.
#[test]
fn custom_filter_takes_a_typed_kernel_or_the_sheet_of_another_matrix() {
    let dir = scratch("custom-filter");
    let path = new_matrix(&dir);
    // The input holds 10 (r + 1) + (c + 1): 22 at (1, 1) and 11 at (0, 0).
    assert_eq!(sheet0(&path).value(1, 1), 22.0);
    // The kernel matrix, MBook2 of the same project: the values 1 to 9 row by row (the formula counts from 1).
    ok(&[
        "matrix",
        "new",
        "-o",
        s(&path),
        "--cols",
        "3",
        "--rows",
        "3",
        "--formula",
        "(i-1)*3+j",
        "--long-name",
        "kernel",
    ]);
    let kernel = load(&path).matrix_books().nth(1).expect("the kernel matrix").sheets[0].clone();
    assert_eq!((kernel.value(0, 0), kernel.value(2, 2)), (1.0, 9.0));
    // Typed, not divided: the inner cell is 1 2 3 / 4 5 6 / 7 8 9 over 11..13, 21..23, 31..33, that is
    // 11 + 24 + 39 + 84 + 110 + 138 + 217 + 256 + 297 = 1176. At (0, 0) with zero padding:
    // 5 * 11 + 6 * 12 + 8 * 21 + 9 * 22 = 493.
    let typed_path = dir.join("typed.argos");
    ok(&["matrix", "custom-filter", s(&path), "--kernel", "1 2 3; 4 5 6; 7 8 9", "--no-divide", "-o", s(&typed_path)]);
    let typed = load(&typed_path);
    let books: Vec<_> = typed.matrix_books().collect();
    assert_eq!(books.len(), 3, "a new matrix window");
    let result = &books[2].sheets[0];
    assert_eq!(result.name, "Custom Filter");
    assert_eq!((result.value(1, 1), result.value(0, 0)), (1176.0, 493.0));
    // The same filter taken from the sheet of MBook2 gives the same cells.
    let from_matrix_path = dir.join("from-matrix.argos");
    let out = ok(&[
        "matrix",
        "custom-filter",
        s(&path),
        "--kernel-matrix",
        "MBook2",
        "--no-divide",
        "-o",
        s(&from_matrix_path),
    ]);
    assert!(out.contains("sheet Custom Filter"), "{out}");
    let from_matrix = load(&from_matrix_path);
    assert_eq!(from_matrix.matrix_books().nth(2).expect("the filter").sheets[0].values(), result.values());
    // Divided by the sum 45 (the default).
    let divided_path = dir.join("divided.argos");
    ok(&["matrix", "custom-filter", s(&path), "--kernel", "1 2 3; 4 5 6; 7 8 9", "-o", s(&divided_path)]);
    let divided = load(&divided_path).matrix_books().nth(2).expect("the filter").sheets[0].clone();
    assert!((divided.value(1, 1) - 1176.0 / 45.0).abs() < 1e-12);
    // In place: the input's values change and no window is added; the ones over 9 give 198 / 9 = 22 inside.
    let inplace_path = dir.join("inplace.argos");
    let out = ok(&[
        "matrix",
        "custom-filter",
        s(&path),
        "--kernel",
        "1 1 1; 1 1 1; 1 1 1",
        "--in-place",
        "-o",
        s(&inplace_path),
    ]);
    assert!(out.contains("Custom Filter written over sheet MSheet1 of MBook1"), "{out}");
    let inplace = load(&inplace_path);
    assert_eq!(inplace.matrix_books().count(), 2, "no new window");
    assert_eq!(sheet0(&inplace_path).value(1, 1), 22.0);
    // A kernel that starts with a minus sign is a value, not a flag (the Sobel filter in x). The values are
    // 10 (r + 1) + (c + 1), so the filter gives at (1, 1): -11 + 13 - 2 * 21 + 2 * 23 - 31 + 33 = 8. Its sum is 0,
    // so nothing is divided.
    let sobel_path = dir.join("sobel.argos");
    ok(&["matrix", "custom-filter", s(&path), "--kernel", "-1 0 1; -2 0 2; -1 0 1", "-o", s(&sobel_path)]);
    let sobel = load(&sobel_path).matrix_books().nth(2).expect("the filter").sheets[0].clone();
    assert_eq!(sobel.value(1, 1), 8.0);
    // Not both kernels, not none, and an even side is refused with what to change.
    let (both, _, _) = argos(&["matrix", "custom-filter", s(&path), "--kernel", "1", "--kernel-matrix", "MBook2"]);
    assert!(!both, "the two kernels are refused");
    let (none, _, _) = argos(&["matrix", "custom-filter", s(&path)]);
    assert!(!none, "one kernel is needed");
    let (even, _, err) = argos(&["matrix", "custom-filter", s(&path), "--kernel", "1 2; 3 4"]);
    assert!(!even && err.contains("needs an odd number"), "{err}");
}
