//! The shared executor (docs/spec/mcp.md 11.10): the headless server runs on a `Document` and the
//! app runs the same code with an undo history. These tests drive both the way the app will.

use argos_core::column::{ColumnData, Designation, RecalcMode};
use argos_core::graph::{ScaleLink, TickDirection};
use argos_core::template::Template;
use argos_core::{Document, Project};
use argos_mcp::Server;
use argos_mcp::exec::{Policy, Session, run_on_document};
use argos_mcp::files::{OpenFiles, protected_set};
use argos_mcp::roots::Roots;
use serde_json::{Value, json};
use std::path::PathBuf;

struct Dirs {
    base: PathBuf,
    root: PathBuf,
}

impl Dirs {
    fn new(tag: &str) -> Dirs {
        let base = std::env::temp_dir().join(format!("argos-mcp-exec-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let base = base.canonicalize().unwrap();
        let root = base.join("root");
        std::fs::create_dir_all(&root).unwrap();
        Dirs { base, root }
    }

    fn roots(&self) -> Roots {
        Roots::new(std::slice::from_ref(&self.root)).unwrap()
    }

    fn names(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(&self.root)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }
}

impl Drop for Dirs {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

/// The reply of `tools/call` through the headless server.
fn headless(s: &mut Server, name: &str, args: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}});
    let out = s.handle_line(&line.to_string()).expect("a reply");
    serde_json::from_str::<Value>(&out).unwrap()["result"].clone()
}

/// A caller of the executor, as the app is.
struct Caller {
    doc: Document,
    session: Session,
    policy: Policy,
}

impl Caller {
    fn new(doc: Document, policy: Policy) -> Caller {
        Caller { doc, session: Session::default(), policy }
    }

    fn with_history(d: &Dirs) -> Caller {
        Caller::new(Document::default(), Policy::headless(d.roots()))
    }

    fn attached(d: &Dirs) -> Caller {
        Caller::new(Document::default(), Policy::attached(d.roots()))
    }

    fn call(&mut self, name: &str, args: Value) -> Value {
        match run_on_document(&mut self.doc, &mut self.session, &self.policy, name, &args) {
            Ok(out) => out.into_result(true),
            Err(e) => e.into_result(true),
        }
    }
}

fn text(r: &Value) -> String {
    r["content"][0]["text"].as_str().unwrap_or("").to_string()
}

fn ok(r: &Value) -> Value {
    assert_eq!(r["isError"], false, "{r}");
    serde_json::from_str(&text(r)).unwrap()
}

fn refused(r: &Value) -> String {
    assert_eq!(r["isError"], true, "{r}");
    text(r)
}

fn write_csv(d: &Dirs, name: &str) {
    // A line with a little deterministic scatter, so a fit is not a perfect one.
    let rows: String =
        (0..20).map(|i| format!("{i},{}\n", 2.0 * f64::from(i) + 1.0 + f64::from(i * 7 % 5) * 0.1)).collect();
    std::fs::write(d.root.join(name), format!("x,y\n{rows}")).unwrap();
}

fn rows(project: &Project, column: &str) -> Vec<f64> {
    let ws = &project.workbooks().next().unwrap().sheets[0];
    ws.columns.iter().find(|c| c.short_name == column).unwrap().numeric().unwrap().to_vec()
}

// ----- the headless server on a Document ---------------------------------------------------

/// A project with B = col(A)*2 as an automatic formula, and values in C that no formula gives.
fn project_with_formula_column() -> Project {
    let mut p = Project::new();
    let book = p.add_workbook("");
    let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
    let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(Vec::new())).unwrap();
    p.column_mut(a).unwrap().short_name = "A".into();
    p.column_mut(b).unwrap().short_name = "B".into();
    p.set_column_values_with(b, "col(A)*2", None, RecalcMode::Auto).unwrap();
    p
}

fn project_with_merge_sources() -> Project {
    let mut p = project_with_formula_column();
    let book = p.workbooks().next().unwrap().id;
    let b = p.workbook(book).unwrap().sheets[0].columns[1].id;
    let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![9.0, 5.0, 8.0])).unwrap();
    p.plot_columns(Template::Line, &[b]).unwrap();
    p.plot_columns(Template::Scatter, &[c]).unwrap();
    p
}

#[test]
fn merge_graphs_creates_an_exportable_stack_in_source_order() {
    let d = Dirs::new("merge-graphs");
    let before = project_with_merge_sources();
    let sources: Vec<_> = before.graphs().cloned().collect();
    argos_io::save::save_project(&before, &d.root.join("source.argos")).unwrap();
    let mut s = Server::new(d.roots());
    ok(&headless(&mut s, "open_project", json!({"path": "source.argos"})));
    let result = ok(&headless(
        &mut s,
        "merge_graphs",
        json!({
            "graphs": ["graph2", "Graph1"], "rows": 3, "cols": 1, "gap": [5, 0], "share_x": true,
            "hide_inner": true, "add_extra_layers": true, "text_scale": "keep"
        }),
    ));
    assert_eq!(
        result,
        json!({"graph": "Graph3", "layers": 3, "sources": ["Graph2", "Graph1"], "removed_sources": false, "warnings": []})
    );
    assert_eq!(s.project().graphs().take(2).cloned().collect::<Vec<_>>(), sources);
    let merged = s.project().graphs().last().unwrap();
    assert_eq!(merged.layers[0].plots, sources[1].layers[0].plots);
    assert_eq!(merged.layers[1].plots, sources[0].layers[0].plots);
    let link = merged.valid_link(1).unwrap();
    assert_eq!((link.parent, &link.x), (0, &ScaleLink::Straight));
    assert_eq!(merged.layers[0].x_axis.major_tick, TickDirection::None);
    assert!(merged.layers[2].plots.is_empty() && merged.layers[2].link.is_none());
    assert!(merged.absolute_frame(1).unwrap().top > merged.absolute_frame(0).unwrap().top);
    ok(&headless(&mut s, "export_graph", json!({"graph": "Graph3", "path": "stack.svg"})));
    assert!(std::fs::read_to_string(d.root.join("stack.svg")).unwrap().contains("<svg"));
}

#[test]
fn attached_merge_rejects_bad_input_and_removes_sources_in_one_undo_step() {
    let d = Dirs::new("merge-graphs-undo");
    let mut c = Caller::new(Document::new(project_with_merge_sources()), Policy::attached(d.roots()));
    let before = c.doc.project().clone();
    for request in [
        json!({}),
        json!({"all_graphs": true, "graphs": ["Graph1", "Graph2"]}),
        json!({"graphs": ["Graph1"]}),
        json!({"graphs": ["Graph1", "graph1"]}),
        json!({"graphs": ["Graph1", "missing"]}),
        json!({"all_graphs": true, "rows": 1, "cols": 1}),
        json!({"all_graphs": true, "margins": [1, 2]}),
        json!({"all_graphs": true, "text_scale": 21}),
    ] {
        refused(&c.call("merge_graphs", request));
        assert_eq!(c.doc.project(), &before);
        assert_eq!(c.doc.revision(), 0);
        assert!(c.doc.undo_label().is_none());
    }
    let result = ok(&c.call(
        "merge_graphs",
        json!({"all_graphs": true, "remove_sources": true, "page_size": [9, 6], "portrait": true, "text_scale": 0.5}),
    ));
    assert_eq!(result["sources"], json!(["Graph1", "Graph2"]));
    assert_eq!(result["removed_sources"], true);
    assert_eq!(c.doc.project().graphs().count(), 1);
    let merged = c.doc.project().graphs().next().unwrap();
    assert_eq!((merged.page.width_pt, merged.page.height_pt), (6.0 * 72.0, 9.0 * 72.0));
    let stock = before.graphs().next().unwrap().layers[0].x_axis.title_font.size_pt;
    assert_eq!(merged.layers[0].x_axis.title_font.size_pt, 0.5 * stock);
    assert!(c.doc.project().workbooks().eq(before.workbooks()));
    assert_eq!(c.doc.undo_label(), Some("AI: merge_graphs"));
    let after = c.doc.project().clone();
    c.doc.undo();
    assert_eq!(c.doc.project(), &before);
    assert!(c.doc.undo_label().is_none());
    c.doc.redo();
    assert_eq!(c.doc.project(), &after);
}

#[test]
fn a_formula_column_follows_set_column_values_in_the_headless_server() {
    let d = Dirs::new("follow");
    let file = d.root.join("f.argos");
    argos_io::save::save_project(&project_with_formula_column(), &file).unwrap();
    let mut s = Server::new(d.roots());
    ok(&headless(&mut s, "open_project", json!({"path": "f.argos"})));
    let before = ok(&headless(&mut s, "read_columns", json!({"columns": ["B"]})));
    assert_eq!(before["rows"], json!([[2.0], [4.0], [6.0]]));
    ok(&headless(&mut s, "set_column_values", json!({"column": "A", "formula": "col(A)*10"})));
    let after = ok(&headless(&mut s, "read_columns", json!({"columns": ["B"]})));
    assert_eq!(after["rows"], json!([[20.0], [40.0], [60.0]]), "B follows its input");
}

/// T810: a formula can write numbers in Origin's custom formats.
#[test]
fn set_column_values_writes_text_in_a_custom_format() {
    let d = Dirs::new("custom-format");
    argos_io::save::save_project(&project_with_formula_column(), &d.root.join("f.argos")).unwrap();
    let mut s = Server::new(d.roots());
    ok(&headless(&mut s, "open_project", json!({"path": "f.argos"})));
    // A text in a formula cannot hold a quote; char(34) is one.
    let formula = r##"text(col(A)/8, "# #/8 " + char(34) + "m" + char(34))"##;
    ok(&headless(&mut s, "set_column_values", json!({"column": "C", "formula": formula, "create": {}})));
    let read = ok(&headless(&mut s, "read_columns", json!({"columns": ["C"]})));
    assert_eq!(read["rows"], json!([["1/8 m"], ["2/8 m"], ["3/8 m"]]), "{read}");
}

#[test]
fn opening_a_project_with_a_formula_column_leaves_its_data_unchanged() {
    let d = Dirs::new("open");
    // The stored values of B are not what the formula gives: a recalculation would show.
    let mut p = project_with_formula_column();
    let b = p.workbooks().next().unwrap().sheets[0].columns[1].id;
    *p.column_mut(b).unwrap().numeric_mut().unwrap() = vec![100.0, 200.0, 300.0];
    argos_io::save::save_project(&p, &d.root.join("stale.argos")).unwrap();

    let mut s = Server::new(d.roots());
    ok(&headless(&mut s, "open_project", json!({"path": "stale.argos"})));
    assert_eq!(rows(s.project(), "B"), [100.0, 200.0, 300.0]);
    // The same through the executor with a history: replace, not an edit.
    let mut c = Caller::with_history(&d);
    ok(&c.call("open_project", json!({"path": "stale.argos"})));
    assert_eq!(rows(c.doc.project(), "B"), [100.0, 200.0, 300.0]);
    assert!(c.doc.undo_label().is_none(), "opening is no undo step");
    assert_eq!(c.doc.generation(), 1);
    assert!(!c.doc.dirty);
}

#[test]
fn new_project_replaces_the_document_and_clears_the_history() {
    let d = Dirs::new("new");
    write_csv(&d, "a.csv");
    let mut c = Caller::with_history(&d);
    ok(&c.call("import_files", json!({"files": ["a.csv"]})));
    assert!(c.doc.undo_label().is_some());
    ok(&c.call("new_project", json!({})));
    assert!(c.doc.undo_label().is_none());
    assert_eq!(c.doc.project().workbooks().count(), 0);
    let root = &c.doc.project().root;
    assert!(root.created.is_some() && root.modified >= root.created, "{root:?}");
    assert_eq!(c.doc.generation(), 1);
    assert!(c.session.suggested.is_empty());
}

#[test]
fn a_failed_open_keeps_the_project() {
    let d = Dirs::new("failopen");
    write_csv(&d, "a.csv");
    let mut c = Caller::with_history(&d);
    ok(&c.call("import_files", json!({"files": ["a.csv"]})));
    let before = c.doc.project().clone();
    refused(&c.call("open_project", json!({"path": "missing.argos"})));
    refused(&c.call("open_project", json!({"path": "a.csv"})));
    assert_eq!(c.doc.project(), &before);
    assert_eq!(c.doc.generation(), 0);
}

#[test]
fn a_fit_whose_plot_cannot_be_written_leaves_no_fit_behind() {
    let d = Dirs::new("fit");
    write_csv(&d, "a.csv");
    let mut s = Server::new(d.roots());
    ok(&headless(&mut s, "import_files", json!({"files": ["a.csv"]})));
    let before = ok(&headless(&mut s, "list_contents", json!({})));
    let e = refused(&headless(&mut s, "fit", json!({"model": "linear", "y": ["B"], "plot": "no_such_folder/fit.png"})));
    assert!(e.contains("could not write"), "{e}");
    assert_eq!(ok(&headless(&mut s, "list_contents", json!({}))), before, "no fit sheets, columns or graph");
    // Without a plot the same fit works and adds its results.
    ok(&headless(&mut s, "fit", json!({"model": "linear", "y": ["B"]})));
    assert_ne!(ok(&headless(&mut s, "list_contents", json!({}))), before);
}

/// T535: with `options` the structured `rout` and `mask_outliers` still count: the outlier is left out and masked.
#[test]
fn the_fit_tool_masks_the_rout_outliers_also_with_options() {
    let d = Dirs::new("fit-rout");
    let rows: String = (0..30)
        .map(|i| {
            let x = f64::from(i) * 0.5;
            let off = if i == 9 { 1.5 } else { 0.0 };
            format!("{x},{}\n", 2.0 + 3.0 * (-x / 4.0).exp() + 0.01 * (5.0 * x).sin() + off)
        })
        .collect();
    std::fs::write(d.root.join("a.csv"), format!("x,y\n{rows}")).unwrap();
    let fit = |mut args: Value| {
        args["model"] = json!("ExpDec1");
        args["y"] = json!(["B"]);
        let mut c = Caller::with_history(&d);
        ok(&c.call("import_files", json!({"files": ["a.csv"]})));
        let points = ok(&c.call("fit", args))["outcomes"][0]["statistics"]["n"].clone();
        let ws = &c.doc.project().workbooks().next().unwrap().sheets[0];
        let column = ws.columns.iter().find(|c| c.short_name == "B").unwrap();
        (points, column.mask.iter().copied().collect::<Vec<usize>>())
    };
    let masked = (json!(29), vec![9]);
    assert_eq!(fit(json!({"rout": 1, "mask_outliers": true})), masked);
    assert_eq!(fit(json!({"mask_outliers": true, "options": {"rout": 1}})), masked);
    assert_eq!(fit(json!({"rout": 1, "mask_outliers": true, "options": {"no_auto_init": true}})), masked);
    // Not asked for: the outlier is left out of the fit, but not masked.
    assert_eq!(fit(json!({"rout": 1, "mask_outliers": false, "options": {"no_auto_init": true}})), (json!(29), vec![]));
}

#[test]
fn the_fit_tool_adds_the_covariance_and_correlation_matrices_on_request() {
    let d = Dirs::new("covar");
    write_csv(&d, "a.csv");
    let mut s = Server::new(d.roots());
    ok(&headless(&mut s, "import_files", json!({"files": ["a.csv"]})));
    let fit = json!({"model": "linear", "y": ["B"], "covariance_matrix": true, "correlation_matrix": true});
    ok(&headless(&mut s, "fit", fit));
    ok(&headless(&mut s, "export_data", json!({"path": "p.csv", "sheet": "FitLinear1"})));
    let csv = std::fs::read_to_string(d.root.join("p.csv")).unwrap();
    assert!(csv.lines().next().unwrap().ends_with("Intercept,Slope,Intercept,Slope"), "{csv}");
}

#[test]
fn the_fit_tool_finds_x_from_y_and_y_from_x() {
    let d = Dirs::new("findxy");
    write_csv(&d, "a.csv");
    let mut s = Server::new(d.roots());
    ok(&headless(&mut s, "import_files", json!({"files": ["a.csv"]})));
    let fit =
        ok(&headless(&mut s, "fit", json!({"model": "linear", "y": ["B"], "find_y": [2.5], "find_limits": true})));
    let found = &fit["outcomes"][0]["found"][0];
    assert_eq!(found["sheet"], "FitLinearFindYfromX1");
    let y = found["rows"][0][1].as_f64().unwrap();
    // The Y found gives the X back.
    let fit = ok(&headless(&mut s, "fit", json!({"model": "linear", "y": ["B"], "find_x": [y]})));
    let found = &fit["outcomes"][0]["found"][0];
    assert!((found["rows"][0][1].as_f64().unwrap() - 2.5).abs() < 1e-9, "{found}");
    // The same through the options of the command line.
    let fit = ok(&headless(&mut s, "fit", json!({"options": {"y": ["B"], "find_x": [y], "find_ci": true}})));
    assert_eq!(fit["outcomes"][0]["found"][0]["columns"].as_array().unwrap().len(), 4);
}

#[test]
fn the_fit_tool_makes_a_residual_analysis() {
    let d = Dirs::new("residuals");
    let y = [2.3, 2.0, 3.0, 3.3, 3.1, 4.6, 7.9, 5.5, 5.2, 6.6];
    let x = [1, 1, 2, 2, 2, 3, 3, 5, 5, 6];
    let rows: String = x.iter().zip(&y).map(|(x, y)| format!("{x},{y}\n")).collect();
    std::fs::write(d.root.join("a.csv"), format!("x,y\n{rows}")).unwrap();
    let mut s = Server::new(d.roots());
    ok(&headless(&mut s, "import_files", json!({"files": ["a.csv"]})));
    let analysis = json!({"columns": ["deleted", "leverage"], "outliers": true, "lack_of_fit": true, "statistics": true,
        "plots": ["predicted", "normal"]});
    let fit = ok(&headless(&mut s, "fit", json!({"model": "linear", "residual_analysis": analysis})));
    let r = &fit["outcomes"][0]["residual_analysis"];
    assert_eq!(r["columns"].as_array().unwrap().len(), 2, "{r}");
    assert_eq!((&r["outliers"][0]["row"], r["outliers"].as_array().unwrap().len()), (&json!(7), 1), "{r}");
    assert_eq!(r["lack_of_fit"]["pure_df"], 5);
    assert_eq!(r["statistics"].as_array().unwrap().len(), 3);
    assert_eq!(r["graphs"].as_array().unwrap().len(), 1);
    // The same through the options of the command line; a plain fit has none.
    let fit = ok(&headless(&mut s, "fit", json!({"options": {"outliers": true}})));
    assert_eq!(fit["outcomes"][0]["residual_analysis"]["outliers"][0]["row"], 7);
    let fit = ok(&headless(&mut s, "fit", json!({"model": "linear"})));
    assert!(fit["outcomes"][0]["residual_analysis"].is_null());
}

#[test]
fn the_fit_tool_fits_with_errors_in_x_and_y() {
    let d = Dirs::new("odr");
    let mut text = String::from("x,y,ey,ex\n");
    for i in 0..=20 {
        let x = 0.5 * f64::from(i);
        text.push_str(&format!("{x},{},0.05,0.1\n", 1.0 + 8.0 * (-x / 1.5).exp() + 0.05 * (7.0 * x).cos()));
    }
    std::fs::write(d.root.join("a.csv"), text).unwrap();
    let mut s = Server::new(d.roots());
    ok(&headless(&mut s, "import_files", json!({"files": ["a.csv"]})));
    let fit = |algorithm: &str| json!({"model": "ExpDec1", "y": ["y"], "weighting": "instrumental", "yerr": ["ey"], "xerr": "ex", "algorithm": algorithm});
    let r = ok(&headless(&mut s, "fit", fit("odr"))).to_string();
    assert!(r.contains("ExpDec1 (ODR)"), "{r}");
    let e = refused(&headless(&mut s, "fit", fit("lm")));
    assert!(e.contains("odr"), "{e}");
    let e = refused(&headless(&mut s, "fit", fit("york")));
    assert!(e.contains("algorithm"), "{e}");
}

#[test]
fn the_fit_tool_takes_the_computation_method_of_the_straight_line_with_x_error() {
    // The data of T832 (x = 1..8 with the errors of the brief): mpmath's York, FV and Deming slopes.
    let d = Dirs::new("xerr-methods");
    let text = "x,y,sx,sy\n1,2.3,0.1,0.2\n2,3.9,0.2,0.3\n3,6.4,0.15,0.25\n4,7.7,0.3,0.4\n5,10.6,0.25,0.3\n6,11.5,0.2,0.2\n7,14.4,0.1,0.45\n8,15.8,0.35,0.3\n";
    std::fs::write(d.root.join("a.csv"), text).unwrap();
    let mut s = Server::new(d.roots());
    ok(&headless(&mut s, "import_files", json!({"files": ["a.csv"]})));
    let fit = |s: &mut Server, more: Value| {
        let mut args =
            json!({"model": "linearx", "y": ["y"], "xerr": "sx", "weighting": "instrumental", "yerr": ["sy"]});
        args.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        headless(s, "fit", args)
    };
    let york = ok(&fit(&mut s, json!({}))).to_string();
    assert!(york.contains("1.96002") && york.contains("0.291932"), "{york}");
    let corr = ok(&fit(&mut s, json!({"xy_correlation": 0.5}))).to_string();
    assert!(corr.contains("1.96042") && corr.contains("0.293527"), "{corr}");
    let fv = ok(&fit(&mut s, json!({"xerr_method": "fv"}))).to_string();
    assert!(fv.contains("1.96002") && fv.contains("0.237969"), "{fv}");
    // Deming takes no error columns and no weighting.
    let deming =
        ok(&headless(&mut s, "fit", json!({"model": "linearx", "y": ["y"], "xerr_method": "deming", "sd_y": 2.0})))
            .to_string();
    assert!(deming.contains("1.9730353") && deming.contains("0.1963409"), "{deming}");
    let e = refused(&fit(&mut s, json!({"xerr_method": "fv", "xy_correlation": 0.5})));
    assert!(e.contains("york"), "{e}");
    let e = refused(&headless(&mut s, "fit", json!({"model": "linear", "y": ["y"], "xerr_method": "deming"})));
    assert!(e.contains("linearx"), "{e}");
}

#[test]
fn results_name_the_book_and_the_sheet() {
    let d = Dirs::new("names");
    write_csv(&d, "a.csv");
    let mut s = Server::new(d.roots());
    ok(&headless(&mut s, "import_files", json!({"files": ["a.csv"]})));
    let set = ok(&headless(&mut s, "set_column_values", json!({"column": "C", "formula": "col(B)+1", "create": {}})));
    assert_eq!((set["book"].as_str(), set["sheet"].as_str()), (Some("Book1"), Some("a")));
    let plot = ok(&headless(&mut s, "plot", json!({"y": ["B"]})));
    assert_eq!((plot["book"].as_str(), plot["sheet"].as_str()), (Some("Book1"), Some("a")));
    assert_eq!(plot["graph"], "Graph1");
    let restyle = ok(&headless(&mut s, "plot", json!({"graph": "Graph1", "style": {"line_width": 2.0}})));
    assert!(restyle["book"].is_null() && restyle["sheet"].is_null(), "{restyle}");
    let sort = ok(&headless(&mut s, "sort_sheet", json!({"key": "B", "descending": true})));
    assert_eq!((sort["book"].as_str(), sort["sheet"].as_str()), (Some("Book1"), Some("a")));
    let filter = ok(&headless(&mut s, "filter_sheet", json!({"condition": "col(B)>10"})));
    assert_eq!(filter["book"], "Book1");
    assert_eq!(filter["source_sheet"], "a");
    assert_ne!(filter["sheet"], "a", "the rows went to a new sheet, as before");
    let export = ok(&headless(&mut s, "export_data", json!({"path": "out.csv", "sheet": "a"})));
    assert_eq!((export["book"].as_str(), export["sheet"].as_str()), (Some("Book1"), Some("a")));
    let xlsx = ok(&headless(&mut s, "export_data", json!({"path": "out.xlsx"})));
    assert_eq!((xlsx["book"].as_str(), xlsx["sheet"].as_str()), (Some("Book1"), Some("a")));
}

/// T821: a mirror sheet is not sorted or filtered away from its source; the answer names the source sheet.
#[test]
fn sorting_a_mirror_sheet_is_refused_with_its_source() {
    let d = Dirs::new("mirror");
    let mut p = Project::new();
    let book = p.add_workbook("");
    p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
    let at = p.mirror_sheet(book, 0).unwrap();
    let sheet = p.workbook(book).unwrap().sheets[at].name.clone();
    let before = p.clone();
    let mut c = Caller::new(Document::new(p), Policy::headless(d.roots()));
    for (tool, args) in [
        ("sort_sheet", json!({"key": "A", "descending": true, "sheet": sheet})),
        ("filter_sheet", json!({"condition": "col(A)>1", "in_place": true, "sheet": sheet})),
    ] {
        let said = refused(&c.call(tool, args));
        assert!(said.contains("[Book1]Sheet1"), "{tool}: {said}");
        assert!(c.doc.project() == &before);
    }
    ok(&c.call("sort_sheet", json!({"key": "A", "descending": true, "sheet": "Sheet1"})));
    let sheets = &c.doc.project().workbooks().next().unwrap().sheets;
    assert_eq!(sheets[at].columns[0].numeric().unwrap(), [3.0, 2.0, 1.0], "the mirror follows");
}

#[test]
fn the_plot_tool_accepts_the_sort_x_style_flag() {
    let d = Dirs::new("sortx");
    write_csv(&d, "a.csv");
    let mut s = Server::new(d.roots());
    ok(&headless(&mut s, "import_files", json!({"files": ["a.csv"]})));
    let plot = ok(&headless(&mut s, "plot", json!({"y": ["B"], "style": {"sort_x": true}})));
    assert_eq!(plot["graph"], "Graph1");
    ok(&headless(&mut s, "plot", json!({"graph": "Graph1", "style": {"sort_x": true}})));
}

// ----- with a history ----------------------------------------------------------------------

#[test]
fn each_mutating_call_is_one_named_undo_step_and_undo_restores_the_project() {
    let d = Dirs::new("steps");
    write_csv(&d, "a.csv");
    let mut c = Caller::with_history(&d);
    let empty = c.doc.project().clone();
    ok(&c.call("import_files", json!({"files": ["a.csv"]})));
    assert_eq!(c.doc.undo_label(), Some("AI: import_files a.csv"));
    let imported = c.doc.project().clone();
    ok(&c.call("plot", json!({"y": ["B"]})));
    assert_eq!(c.doc.undo_label(), Some("AI: plot Book1 B(Y)"));
    ok(&c.call("set_column_values", json!({"column": "C", "formula": "col(B)*2", "create": {}})));
    assert_eq!(c.doc.undo_label(), Some("AI: set_column_values Book1 C = col(B)*2"));
    assert!(c.doc.dirty);
    c.doc.undo();
    c.doc.undo();
    assert_eq!(c.doc.project(), &imported);
    c.doc.undo();
    assert_eq!(c.doc.project(), &empty);
}

#[test]
fn failing_panicking_and_empty_calls_leave_no_step_and_reads_leave_none() {
    let d = Dirs::new("nosteps");
    write_csv(&d, "a.csv");
    let mut c = Caller::with_history(&d);
    ok(&c.call("import_files", json!({"files": ["a.csv"]})));
    let revision = c.doc.revision();
    let before = c.doc.project().clone();
    // A failure.
    refused(&c.call("set_column_values", json!({"column": "B", "formula": "col(Nope)+"})));
    refused(&c.call("plot", json!({"y": ["Nope"]})));
    // A change that changes nothing: the data is sorted already.
    ok(&c.call("sort_sheet", json!({"key": "A"})));
    // Reads.
    ok(&c.call("list_contents", json!({})));
    ok(&c.call("read_columns", json!({})));
    ok(&c.call("export_data", json!({"path": "out.csv"})));
    assert_eq!(c.doc.project(), &before);
    assert_eq!(c.doc.revision(), revision);
    assert_eq!(c.doc.undo_label(), Some("AI: import_files a.csv"));
}

#[test]
fn the_call_cap_refuses_further_changes_but_not_reads() {
    let d = Dirs::new("cap");
    write_csv(&d, "a.csv");
    let mut c = Caller::with_history(&d);
    c.policy.change_cap = Some(3);
    ok(&c.call("import_files", json!({"files": ["a.csv"]})));
    refused(&c.call("plot", json!({"y": ["Nope"]})));
    ok(&c.call("sort_sheet", json!({"key": "B", "descending": true})));
    let e = refused(&c.call("sort_sheet", json!({"key": "B"})));
    assert!(e.starts_with("this connection has made 3 changes"), "{e}");
    ok(&c.call("list_contents", json!({})));
    assert_eq!(c.session.mutating_calls(), 3);
}

#[test]
fn attached_the_tools_that_open_replace_or_save_are_refused_and_hidden() {
    let d = Dirs::new("hidden");
    write_csv(&d, "a.csv");
    let mut c = Caller::attached(&d);
    ok(&c.call("import_files", json!({"files": ["a.csv"]})));
    let before = c.doc.project().clone();
    for (tool, args) in [
        ("new_project", json!({})),
        ("open_project", json!({"path": "a.argos"})),
        ("save_project", json!({"path": "a.opj"})),
    ] {
        let e = refused(&c.call(tool, args));
        assert_eq!(e, "not available while attached: the person using Argos opens and saves projects", "{tool}");
    }
    assert_eq!(c.doc.project(), &before);
    assert_eq!(c.doc.generation(), 0);
    assert_eq!(d.names(), ["a.csv"]);
    let all: Vec<String> = argos_mcp::tools::list().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
    let shown: Vec<String> =
        argos_mcp::tools::list_attached().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
    // 22 tools with append_sheets (T846); the attached list hides only the three that open, replace or save.
    assert_eq!(all.len(), 22);
    assert_eq!(shown.len(), 19);
    assert!(shown.iter().any(|name| name == "merge_graphs"));
    for hidden in ["new_project", "open_project", "save_project"] {
        assert!(all.iter().any(|n| n == hidden) && !shown.iter().any(|n| n == hidden), "{hidden}");
    }
}

// ----- files written while attached --------------------------------------------------------

fn graph_caller(d: &Dirs) -> Caller {
    write_csv(d, "a.csv");
    let mut c = Caller::attached(d);
    ok(&c.call("import_files", json!({"files": ["a.csv"]})));
    ok(&c.call("plot", json!({"y": ["B"]})));
    c
}

#[test]
fn attached_exports_never_replace_a_file() {
    let d = Dirs::new("noreplace");
    let mut c = graph_caller(&d);
    for (tool, args) in [
        ("export_data", json!({"path": "out.csv"})),
        ("export_data", json!({"path": "out.xlsx"})),
        ("export_graph", json!({"graph": "Graph1", "path": "fig.png"})),
        ("export_graph", json!({"graph": "Graph1", "path": "fig.pdf"})),
    ] {
        let path = args["path"].as_str().unwrap().to_string();
        ok(&c.call(tool, args.clone()));
        let written = std::fs::read(d.root.join(&path)).unwrap();
        assert!(!written.is_empty(), "{path}");
        let e = refused(&c.call(tool, args));
        assert!(e.starts_with("will not overwrite: '"), "{path}: {e}");
        assert!(e.contains("choose a new file name"), "{e}");
        assert_eq!(std::fs::read(d.root.join(&path)).unwrap(), written, "{path} is as it was");
    }
    assert_eq!(d.names(), ["a.csv", "fig.pdf", "fig.png", "out.csv", "out.xlsx"], "no temporary file is left");
}

#[test]
fn an_attached_multi_page_pdf_never_replaces_a_file_either() {
    let d = Dirs::new("multipdf");
    let mut c = graph_caller(&d);
    ok(&c.call("plot", json!({"y": ["B"], "template": "scatter"})));
    ok(&c.call("export_graph", json!({"all_graphs": true, "path": "all.pdf"})));
    let first = std::fs::read(d.root.join("all.pdf")).unwrap();
    let e = refused(&c.call("export_graph", json!({"all_graphs": true, "path": "all.pdf"})));
    assert!(e.contains("will not overwrite"), "{e}");
    assert_eq!(std::fs::read(d.root.join("all.pdf")).unwrap(), first);
    assert!(!d.names().iter().any(|n| n.contains("tmp")), "{:?}", d.names());
}

#[test]
fn headless_exports_still_replace_a_file() {
    let d = Dirs::new("replace");
    write_csv(&d, "a.csv");
    let mut s = Server::new(d.roots());
    ok(&headless(&mut s, "import_files", json!({"files": ["a.csv"]})));
    std::fs::write(d.root.join("out.csv"), "old").unwrap();
    ok(&headless(&mut s, "export_data", json!({"path": "out.csv"})));
    assert_ne!(std::fs::read_to_string(d.root.join("out.csv")).unwrap(), "old");
    // The attach rules do not apply to a caller with a history either, when it is not attached.
    let mut c = Caller::with_history(&d);
    ok(&c.call("import_files", json!({"files": ["a.csv"]})));
    ok(&c.call("export_data", json!({"path": "out.csv"})));
}

#[test]
fn an_attached_fit_plot_is_checked_before_the_fit_and_written_once() {
    let d = Dirs::new("fitplot");
    write_csv(&d, "a.csv");
    let mut c = Caller::attached(&d);
    ok(&c.call("import_files", json!({"files": ["a.csv"]})));
    std::fs::write(d.root.join("fit.png"), "mine").unwrap();
    let before = c.doc.project().clone();
    let e = refused(&c.call("fit", json!({"model": "linear", "y": ["B"], "plot": "fit.png"})));
    assert!(e.contains("will not overwrite"), "{e}");
    assert_eq!(c.doc.project(), &before, "no fit was made");
    assert_eq!(std::fs::read_to_string(d.root.join("fit.png")).unwrap(), "mine");
    let done = ok(&c.call("fit", json!({"model": "linear", "y": ["B"], "plot": "fit2.png"})));
    assert!(done["image"].as_str().unwrap().ends_with("fit2.png"), "{done}");
    assert!(std::fs::metadata(d.root.join("fit2.png")).unwrap().len() > 100);
    assert_eq!(c.doc.undo_label(), Some("AI: fit linear Book1 B(Y)"));
}

#[test]
fn attached_exports_refuse_the_names_of_the_open_project() {
    let d = Dirs::new("protected");
    let mut c = graph_caller(&d);
    let open = OpenFiles {
        project: Some(d.root.join("work.opj")),
        origin: Some(d.root.join("original.opju")),
        recovered_from: None,
    };
    c.policy.protected = protected_set(&open, &[d.root.join("recovery")]);
    std::fs::create_dir(d.root.join("recovery")).unwrap();
    for name in [
        "work.opj",
        "work.opj.argos",
        "work.opj.bak",
        "original.opju.bak",
        "original.opju.argos",
        "planted.bak",
        "other.opj",
        "recovery/autosave.txt",
    ] {
        let e = refused(&c.call("export_data", json!({"path": name})));
        assert!(e.contains("belongs to the project open in Argos") || e.contains("kept for"), "{name}: {e}");
    }
    assert!(!d.root.join("planted.bak").exists());
    assert!(!d.root.join("work.opj.argos").exists());
    // A name that is not the project's is fine.
    ok(&c.call("export_data", json!({"path": "work.csv"})));
}

#[cfg(unix)]
#[test]
fn an_attached_export_never_follows_a_link() {
    let d = Dirs::new("links");
    let mut c = graph_caller(&d);
    let outside = d.base.join("outside.txt");
    std::fs::write(&outside, "keep").unwrap();
    // A link inside the root that points outside it is refused by the roots; one that points at a file
    // inside the root is refused as an existing name.
    std::os::unix::fs::symlink(d.root.join("a.csv"), d.root.join("alias.csv")).unwrap();
    std::os::unix::fs::symlink(d.root.join("not_yet.csv"), d.root.join("dangling.csv")).unwrap();
    for name in ["alias.csv", "dangling.csv"] {
        refused(&c.call("export_data", json!({"path": name})));
    }
    assert!(!d.root.join("not_yet.csv").exists());
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "keep");
    assert_eq!(std::fs::read_to_string(d.root.join("a.csv")).unwrap().lines().next(), Some("x,y"));
}

// ----- one result in both modes ------------------------------------------------------------

/// The same script, through the headless server, through the executor on a document with a history, and
/// attached (new files only, written through a temporary name), gives the same replies and the same
/// project. The attached run may differ in nothing the caller can read here.
#[test]
fn the_headless_server_and_the_executor_give_the_same_results() {
    let d = Dirs::new("parity");
    write_csv(&d, "a.csv");
    let script: Vec<(&str, Value)> = vec![
        ("import_files", json!({"files": ["a.csv"]})),
        ("list_contents", json!({})),
        ("set_column_values", json!({"column": "C", "formula": "col(B)*2", "create": {}})),
        ("read_columns", json!({"columns": ["A", "C"], "from": 3, "limit": 12})),
        ("plot", json!({"y": ["B"], "template": "scatter"})),
        ("analyze", json!({"tool": "statistics", "columns": ["B"]})),
        ("analyze", json!({"tool": "integrate", "columns": ["B"]})),
        ("sort_sheet", json!({"key": "B", "descending": true})),
        ("filter_sheet", json!({"condition": "col(B)>11"})),
        ("fit", json!({"model": "linear", "y": ["B"], "plot": "fit.png"})),
        ("export_data", json!({"path": "out.csv"})),
        ("export_data", json!({"path": "out", "format": "xlsx"})),
        ("export_data", json!({"path": "out2.xlsx", "all_sheets": true})),
        ("export_graph", json!({"graph": "Graph1", "path": "fig.png", "return_image": false})),
        ("list_contents", json!({})),
        ("read_columns", json!({"columns": ["B"], "from": 2, "limit": 5})),
    ];
    let clean = |d: &Dirs| {
        for f in ["fit.png", "out.csv", "out.xlsx", "out2.xlsx", "fig.png"] {
            let _ = std::fs::remove_file(d.root.join(f));
        }
    };
    let mut s = Server::new(d.roots());
    let first: Vec<Value> = script.iter().map(|(t, a)| headless(&mut s, t, a.clone())).collect();
    clean(&d);
    let mut c = Caller::with_history(&d);
    // The server's reply went through text; so does the caller's (the parser rounds the last digit of
    // some numbers, which must not count as a difference).
    let second: Vec<Value> =
        script.iter().map(|(t, a)| serde_json::from_str(&c.call(t, a.clone()).to_string()).unwrap()).collect();
    for (i, ((tool, _), (a, b))) in script.iter().zip(first.iter().zip(&second)).enumerate() {
        assert_eq!(a["isError"], false, "step {i} {tool}: {a}");
        assert_eq!(a, b, "step {i} {tool}");
    }
    // The two were made at different moments, so their folders carry different dates.
    assert!(s.project().root.created.is_some() && c.doc.project().root.modified.is_some());
    assert_eq!(s.project().without_folder_dates(), c.doc.project().without_folder_dates());
    assert!(d.root.join("out.xlsx").exists(), "an extension-less xlsx export is written as .xlsx");

    clean(&d);
    let mut a = Caller::attached(&d);
    let third: Vec<Value> =
        script.iter().map(|(t, a2)| serde_json::from_str(&a.call(t, a2.clone()).to_string()).unwrap()).collect();
    for (i, ((tool, _), (x, y))) in script.iter().zip(first.iter().zip(&third)).enumerate() {
        assert_eq!(x, y, "attached, step {i} {tool}");
    }
    assert_eq!(s.project().without_folder_dates(), a.doc.project().without_folder_dates());
    assert_eq!(d.names().iter().filter(|n| n.contains("tmp")).count(), 0, "{:?}", d.names());
}

#[test]
fn an_extension_less_xlsx_export_reports_the_file_that_was_written() {
    let d = Dirs::new("xlsxname");
    write_csv(&d, "a.csv");
    for attached in [false, true] {
        let name = if attached { "att" } else { "head" };
        let mut c = if attached { Caller::attached(&d) } else { Caller::with_history(&d) };
        ok(&c.call("import_files", json!({"files": ["a.csv"]})));
        let out = ok(&c.call("export_data", json!({"path": name, "format": "xlsx"})));
        let reported = PathBuf::from(out["path"].as_str().unwrap());
        let expected = argos_mcp::roots::plain(d.root.join(format!("{name}.xlsx")));
        assert_eq!(reported, expected, "attached: {attached}");
        assert!(reported.exists());
        // The name the writer would have made is checked like any other: it exists now.
        if attached {
            let e = refused(&c.call("export_data", json!({"path": name, "format": "xlsx"})));
            assert!(e.contains("will not overwrite"), "{e}");
        }
    }
    assert!(!d.root.join("head").exists() && !d.root.join("att").exists());
}

/// Concatenate Fit (T836) through the MCP fit tool: one outcome for several columns, and the refusals.
#[test]
fn the_fit_tool_fits_the_columns_as_one_when_concatenate_is_true() {
    let d = Dirs::new("concat");
    let rows: String = (0..10)
        .map(|i| {
            let x = f64::from(i);
            format!("{x},{},{}\n", 2.0 * x + 1.0 + 0.1 * f64::from(i % 3), 2.0 * x + 3.0 - 0.1 * f64::from(i % 4))
        })
        .collect();
    std::fs::write(d.root.join("two.csv"), format!("x,y,z\n{rows}")).unwrap();
    let mut s = Server::new(d.roots());
    ok(&headless(&mut s, "import_files", json!({"files": ["two.csv"]})));
    let r = ok(&headless(&mut s, "fit", json!({"model": "linear", "y": ["B", "C"], "concatenate": true})));
    let outcomes = r["outcomes"].as_array().unwrap();
    assert_eq!(outcomes.len(), 1, "one fit of both columns: {r}");
    let names: Vec<&str> =
        outcomes[0]["parameters"].as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Intercept", "Slope"]);
    assert_eq!(outcomes[0]["statistics"]["n"], json!(20), "both columns' points: {r}");
    // Refused: global, with a message (the MCP side can bypass the command line's own checks).
    let e = refused(&headless(
        &mut s,
        "fit",
        json!({"model": "linear", "y": ["B", "C"], "concatenate": true, "global": {}}),
    ));
    assert!(e.contains("does not work with global"), "{e}");
}

/// Concatenate Fit (T836) through MCP: `plot` shows every joined column; `concatenate` with `options` is still one
/// fit; `compare_with` with `concatenate` is refused.
#[test]
fn the_fit_tool_plots_every_joined_column_and_takes_options_with_concatenate() {
    let d = Dirs::new("concat-plot");
    let rows: String = (0..10)
        .map(|i| {
            let x = f64::from(i);
            format!("{x},{},{}\n", 2.0 * x + 1.0 + 0.1 * f64::from(i % 3), 2.0 * x + 3.0 - 0.1 * f64::from(i % 4))
        })
        .collect();
    std::fs::write(d.root.join("joined.csv"), format!("x,y1,y2\n{rows}")).unwrap();
    let mut s = Server::new(d.roots());
    ok(&headless(&mut s, "import_files", json!({"files": ["joined.csv"]})));
    ok(&headless(
        &mut s,
        "fit",
        json!({"model": "linear", "y": ["B", "C"], "concatenate": true, "plot": "joined.svg"}),
    ));
    let svg = std::fs::read_to_string(d.root.join("joined.svg")).unwrap();
    assert!(svg.contains("y2"), "the joined graph shows the second column too");
    let r = ok(&headless(
        &mut s,
        "fit",
        json!({"model": "linear", "y": ["B", "C"], "concatenate": true, "options": {"confidence": 0.9}}),
    ));
    assert_eq!(r["outcomes"].as_array().unwrap().len(), 1, "options and concatenate together: one fit: {r}");
    let e = refused(&headless(
        &mut s,
        "fit",
        json!({"model": "linear", "y": ["B", "C"], "concatenate": true, "compare_with": "poly:2"}),
    ));
    assert!(e.contains("does not work with compare"), "{e}");
}
