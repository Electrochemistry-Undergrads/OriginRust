//! `analyze` reaches every `argos analyze` tool: the hand-mapped ones and, through the command
//! line's own clap definitions, all the others. The tests enumerate the subcommands from clap, call
//! each with empty options (nothing may panic) and compare the numbers of bridged tools with the
//! command line's code run in-process on the same synthetic file.

use argos_mcp::Server;
use argos_mcp::roots::Roots;
use argos_ops::analyze::{Outcome, Target, run_job};
use argos_ops::args::{Cli, Command};
use argos_ops::cli_analyze::job_from;
use argos_ops::{ReadSettings, read::read_data_file};
use clap::{CommandFactory, Parser};
use serde_json::{Value, json};
use std::path::PathBuf;

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let p = std::env::temp_dir().join(format!("argos-mcp-bridge-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Dir(p.canonicalize().unwrap())
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Four numeric columns, 120 rows: a slow sine with a fast ripple, a scaled copy with a
/// different phase, a pseudo-random column and a second pseudo-random column.
fn csv() -> String {
    let mut seed: u64 = 12345;
    let mut next = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as f64 / (1u64 << 31) as f64
    };
    let mut s = String::from("T,A,B,C,D\n");
    for i in 0..120 {
        let t = i as f64 * 0.01;
        let a = (2.0 * std::f64::consts::PI * 3.0 * t).sin() + 0.1 * (2.0 * std::f64::consts::PI * 40.0 * t).sin();
        let b = 0.5 * a + 0.2 * (7.0 * t).cos() + 0.05 * next();
        s.push_str(&format!("{t},{a},{b},{},{}\n", next() * 4.0, next() * 4.0 + 1.0));
    }
    s
}

fn server(dir: &Dir) -> Server {
    let mut s = Server::new(Roots::new(std::slice::from_ref(&dir.0)).unwrap());
    let reply = call(&mut s, "import_files", json!({"files": ["data.csv"]}));
    assert_eq!(reply["isError"], false, "{reply}");
    s
}

fn call(s: &mut Server, name: &str, args: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}});
    let out = s.handle_line(&line.to_string()).expect("a reply");
    let v: Value = serde_json::from_str(&out).unwrap();
    v["result"].clone()
}

fn text(r: &Value) -> String {
    r["content"][0]["text"].as_str().unwrap_or("").to_string()
}

fn payload(r: &Value) -> Value {
    assert_eq!(r["isError"], false, "{r}");
    serde_json::from_str(&text(r)).unwrap()
}

fn analyze_subcommands() -> Vec<String> {
    let cmd = Cli::command();
    let analyze = cmd.find_subcommand("analyze").unwrap();
    analyze.get_subcommands().map(|c| c.get_name().to_string()).filter(|n| n != "help").collect()
}

#[test]
fn every_cli_analysis_tool_is_listed_and_reachable_and_none_panics_without_options() {
    let dir = Dir::new("all");
    std::fs::write(dir.0.join("data.csv"), csv()).unwrap();
    let mut s = server(&dir);
    let listed: Vec<String> = payload(&call(&mut s, "list_analysis_tools", json!({})))["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect();
    let subs = analyze_subcommands();
    assert!(subs.len() >= 55, "{} subcommands", subs.len());
    for sub in &subs {
        let snake = sub.replace('-', "_");
        let alias = match snake.as_str() {
            "peaks" => "find_peaks",
            "stats" => "statistics",
            "rowstats" => "row_statistics",
            other => other,
        };
        assert!(listed.iter().any(|n| n == alias), "{sub} is not listed (as {alias})");
        for name in [snake.as_str(), sub.as_str()] {
            // A fresh project each time: results become Y columns the next tool would work on.
            let mut fresh = server(&dir);
            let r = call(&mut fresh, "analyze", json!({"tool": name, "options": {}}));
            let t = text(&r);
            assert!(!t.contains("unknown analysis tool"), "{name}: {t}");
            assert!(!t.contains("internal error"), "{name} panicked: {t}");
        }
    }
    // The listing has the hand-mapped tools, then the others with a JSON Schema.
    let all = payload(&call(&mut s, "list_analysis_tools", json!({})));
    let ttest = all["tools"].as_array().unwrap().iter().find(|t| t["name"] == "ttest").unwrap();
    assert_eq!(ttest["bridged"], true);
    assert!(ttest["options"].as_array().unwrap().iter().any(|o| o["name"] == "mean" && o["type"] == "number"));
    assert_eq!(ttest["input_schema"]["additionalProperties"], false);
    // T801: an X that can be written as a date or a time is announced as a text, a plain number is not.
    let group = all["tools"].as_array().unwrap().iter().find(|t| t["name"] == "reduce_group").unwrap();
    for (name, ty) in [("step", "string"), ("x_min", "string"), ("x_max", "string"), ("every", "integer")] {
        assert_eq!(group["input_schema"]["properties"][name]["type"], ty, "{name}");
        assert!(group["options"].as_array().unwrap().iter().any(|o| o["name"] == name && o["type"] == ty), "{name}");
    }
    // An unknown tool names the tools.
    let t = text(&call(&mut s, "analyze", json!({"tool": "nope"})));
    assert!(t.contains("unknown analysis tool") && t.contains("mannwhitney") && t.contains("integrate"), "{t}");
}

/// The result of `argos analyze` run in-process: the table, the message and the result sheet's
/// numeric columns.
struct CliRun {
    table: Option<Vec<(String, Vec<f64>)>>,
    headers: Vec<String>,
    message: String,
    sheet: Vec<Vec<f64>>,
}

fn run_cli(dir: &Dir, argv: &[&str]) -> CliRun {
    let path = dir.0.join("data.csv");
    let mut full = vec!["argos", "analyze"];
    full.push(argv[0]);
    full.push("data.csv");
    full.extend_from_slice(&argv[1..]);
    let cli = Cli::try_parse_from(&full).unwrap_or_else(|e| panic!("{argv:?}: {e}"));
    let Command::Analyze(a) = cli.command else { panic!("analyze") };
    let (t, job) = job_from(a.tool).unwrap();
    let mut project = argos_core::Project::new();
    project.adopt_workbook(read_data_file(&path, &ReadSettings::default()).unwrap().workbook);
    let target = Target { y: t.y, book: t.book, sheet: t.sheet, rows: t.rows, x_range: t.x_range, ..Target::default() };
    let run = run_job(&mut project, &target, job).unwrap();
    let ws = &project.workbook(run.book).unwrap().sheets[run.result_sheet];
    let sheet = ws.columns.iter().map(|c| c.numeric().map(<[f64]>::to_vec).unwrap_or_default()).collect();
    let Outcome::Report(r) = run.outcome else { panic!("report") };
    CliRun {
        table: r.table.as_ref().map(|t| t.rows.clone()),
        headers: r.table.as_ref().map(|t| t.headers.clone()).unwrap_or_default(),
        message: r.message,
        sheet,
    }
}

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}

/// Equal up to the last digit that a JSON text keeps (serde_json without `float_roundtrip` reads a
/// float with an error of a few units in the last place).
fn same(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || a == b || (a - b).abs() <= 1e-13 * a.abs().max(b.abs())
}

/// Calls `analyze` and compares the table and the result sheet with the command line's.
fn parity(dir: &Dir, tool: &str, columns: &[&str], options: Value, argv: &[&str]) {
    let mut s = server(dir);
    let r = call(&mut s, "analyze", json!({"tool": tool, "columns": columns, "options": options}));
    let out = payload(&r);
    let cli = run_cli(dir, argv);
    assert_eq!(out["message"], json!(cli.message), "{tool}: message");
    match (&cli.table, out["table"].as_object()) {
        (Some(rows), Some(t)) => {
            assert_eq!(t["headers"], json!(cli.headers), "{tool}: headers");
            let got = t["rows"].as_array().unwrap();
            assert_eq!(got.len(), rows.len(), "{tool}: table rows");
            for (g, (label, values)) in got.iter().zip(rows) {
                assert_eq!(g["label"], json!(label), "{tool}");
                let gv = g["values"].as_array().unwrap();
                assert_eq!(gv.len(), values.len(), "{tool}");
                for (x, y) in gv.iter().zip(values) {
                    assert!(same(number(x), *y), "{tool}: {label}: {x} vs {y}");
                }
            }
        }
        (None, None) => {}
        _ => panic!("{tool}: one has a table and the other has not: {out}"),
    }
    // The sheet that holds the results, read back through the server.
    let sheet = out["new_sheet"].as_str().or(out["sheet"].as_str()).unwrap().to_string();
    let read = payload(&call(&mut s, "read_columns", json!({"sheet": sheet, "limit": 10000})));
    let rows = read["rows"].as_array().unwrap();
    for (c, col) in cli.sheet.iter().enumerate() {
        // The server reads only a cell cap per page; these sheets are small.
        let n = col.len();
        assert!(rows.len() >= n, "{tool}: column {c} has {n} rows, the server gave {}", rows.len());
        for (r, y) in col.iter().enumerate() {
            let x = number(&rows[r][c]);
            assert!(same(x, *y), "{tool}: sheet column {c} row {r}: {x} vs {y}");
        }
    }
}

#[test]
fn bridged_tools_give_the_numbers_of_the_command_line() {
    let dir = Dir::new("parity");
    std::fs::write(dir.0.join("data.csv"), csv()).unwrap();
    parity(&dir, "ttest", &["B", "C"], json!({}), &["ttest", "--y", "B,C"]);
    parity(
        &dir,
        "ttest",
        &["C"],
        json!({"test": "one-sample", "mean": 2.0}),
        &["ttest", "--y", "C", "--test", "one-sample", "--mean", "2"],
    );
    parity(&dir, "anova", &["B", "C", "D"], json!({}), &["anova", "--y", "B,C,D"]);
    // T773: Welch's test, and the added tables of the pooled one.
    parity(
        &dir,
        "anova",
        &["B", "C", "D"],
        json!({"unequal": true, "levene": true}),
        &["anova", "--y", "B,C,D", "--unequal", "--levene"],
    );
    parity(
        &dir,
        "anova",
        &["B", "C", "D"],
        json!({"brown_forsythe": true, "effect_size": true, "power": true, "power_sizes": [50, 100]}),
        &["anova", "--y", "B,C,D", "--brown-forsythe", "--effect-size", "--power", "--power-sizes", "50,100"],
    );
    // T833: the grouping letters table of the one-way ANOVA.
    parity(&dir, "anova", &["B", "C", "D"], json!({"letters": true}), &["anova", "--y", "B,C,D", "--letters"]);
    // T840: the means plot of the one-way ANOVA, with SD and SE.
    parity(
        &dir,
        "anova",
        &["B", "C", "D"],
        json!({"means_plot": ["sd", "se"]}),
        &["anova", "--y", "B,C,D", "--means-plot", "sd,se"],
    );
    parity(
        &dir,
        "anova",
        &["B", "C", "D"],
        json!({"means_comparison_plot": true}),
        &["anova", "--y", "B,C,D", "--means-comparison-plot"],
    );
    parity(
        &dir,
        "histogram",
        &["C"],
        json!({"bins": 8, "no_graph": true}),
        &["histogram", "--y", "C", "--bins", "8", "--no-graph"],
    );
    parity(&dir, "normality", &["B", "C"], json!({}), &["normality", "--y", "B,C"]);
    parity(
        &dir,
        "stemleaf",
        &["C"],
        json!({"leaf_unit": 0.5, "split": true}),
        &["stemleaf", "--y", "C", "--leaf-unit", "0.5", "--split"],
    );
    // T772: a list of measures, and one column of counts for each level.
    parity(
        &dir,
        "crosstab",
        &["A", "D", "E"],
        json!({"contingency": true, "association": ["gamma", "lambda"], "contribution": true}),
        &["crosstab", "--y", "A,D,E", "--contingency", "--association", "gamma,lambda", "--contribution"],
    );
    parity(&dir, "graphsummary", &["B", "C"], json!({"level": 90.0}), &["graphsummary", "--y", "B,C", "--level", "90"]);
    parity(
        &dir,
        "graphsummary",
        &["B", "C"],
        json!({"level": 90.0, "arrangement": "all-in-one"}),
        &["graphsummary", "--y", "B,C", "--level", "90", "--arrangement", "all-in-one"],
    );
    parity(&dir, "corr", &["A", "B", "C"], json!({"spearman": true}), &["corr", "--y", "A,B,C", "--spearman"]);
    parity(&dir, "mannwhitney", &["C", "D"], json!({}), &["mannwhitney", "--y", "C,D"]);
    // T791: the pairwise comparisons of the rank tests.
    parity(
        &dir,
        "kruskal",
        &["B", "C", "D"],
        json!({"dunn": true, "adjust": "holm"}),
        &["kruskal", "--y", "B,C,D", "--dunn", "--adjust", "holm"],
    );
    parity(
        &dir,
        "friedman",
        &["B", "C", "D"],
        json!({"dunn": true, "nemenyi": true, "comparison_alpha": 0.1}),
        &["friedman", "--y", "B,C,D", "--dunn", "--nemenyi", "--comparison-alpha", "0.1"],
    );
    parity(
        &dir,
        "fft_filter",
        &["A"],
        json!({"type": "low-pass", "cutoff": 10.0}),
        &["fft-filter", "--y", "A", "--type", "low-pass", "--cutoff", "10"],
    );
    parity(
        &dir,
        "iir_filter",
        &["B"],
        json!({"type": "band-pass", "method": "chebyshev1", "order": 4, "cutoff": 2.0, "cutoff2": 20.0, "forward_backward": true}),
        &[
            "iir-filter",
            "--y",
            "B",
            "--type",
            "band-pass",
            "--method",
            "chebyshev1",
            "--order",
            "4",
            "--cutoff",
            "2",
            "--cutoff2",
            "20",
            "--forward-backward",
        ],
    );
    parity(
        &dir,
        "fir_filter",
        &["B"],
        json!({"order": 30, "cutoff": 10.0, "window": "blackman"}),
        &["fir-filter", "--y", "B", "--order", "30", "--cutoff", "10", "--window", "blackman"],
    );
    parity(
        &dir,
        "fft",
        &["B"],
        json!({"imaginary": "C", "window": "welch", "science": true, "graphs": ["amplitude_phase", "db"]}),
        &["fft", "--y", "B", "--imaginary", "C", "--window", "welch", "--science", "--graphs", "amplitude-phase,db"],
    );
    parity(
        &dir,
        "ifft",
        &["B"],
        json!({"imaginary": "C", "window": "hamming", "undo_window": true, "graphs": ["real"]}),
        &["ifft", "--y", "B", "--imaginary", "C", "--window", "hamming", "--undo-window", "--graphs", "real"],
    );
    // T801: Reduce by Group through the generated options.
    parity(
        &dir,
        "reduce_group",
        &["B"],
        json!({"step": 0.07, "divide": "binning", "x_min": 0.1, "x_max": 0.9, "merge_x": "center", "merge_y": "sd"}),
        &[
            "reduce-group",
            "--y",
            "B",
            "--step",
            "0.07",
            "--divide",
            "binning",
            "--x-min",
            "0.1",
            "--x-max",
            "0.9",
            "--merge-x",
            "center",
            "--merge-y",
            "sd",
        ],
    );
    parity(&dir, "polygon_area", &["A"], json!({}), &["polygon-area", "--y", "A"]);
    parity(&dir, "xyz_area", &["A", "B", "C"], json!({}), &["xyz-area", "--y", "A,B,C"]);
    parity(&dir, "hilbert", &["A"], json!({}), &["hilbert", "--y", "A"]);
}

/// A list option left out takes each of its default values (the bridge takes the value delimiters away, so a
/// default written as one joined text would arrive as one value).
#[test]
fn list_options_left_out_take_their_defaults() {
    let dir = Dir::new("defaults");
    std::fs::write(dir.0.join("data.csv"), csv()).unwrap();
    for (tool, columns, options, spelled) in [
        ("rowttest", ["B", "C"], json!({"second": ["D", "E"]}), ("show", json!(["t", "p"]))),
        ("rowttest", ["B", "C"], json!({"second": ["D", "E"], "paired": true}), ("show", json!(["t", "p"]))),
        ("quantreg", ["B", "C"], json!({"no_graph": true}), ("quantiles", json!([0.1, 0.25, 0.5, 0.75, 0.9]))),
    ] {
        let mut given = options.clone();
        given[spelled.0] = spelled.1;
        let [left_out, given] = [options, given].map(|options| {
            let mut s = server(&dir);
            let out = payload(&call(&mut s, "analyze", json!({"tool": tool, "columns": columns, "options": options})));
            let sheet = out["new_sheet"].as_str().or(out["sheet"].as_str()).unwrap().to_string();
            let read = payload(&call(&mut s, "read_columns", json!({"sheet": sheet, "limit": 10000})));
            (out["message"].clone(), read["rows"].clone())
        });
        assert_eq!(left_out, given, "{tool}");
    }
}

#[test]
fn selection_keys_map_to_the_command_line_options_and_bad_options_are_named() {
    let dir = Dir::new("sel");
    std::fs::write(dir.0.join("data.csv"), csv()).unwrap();
    let mut s = server(&dir);
    // rows and x_range as on the command line, a negative number as a value.
    let r = call(&mut s, "analyze", json!({"tool": "normality", "columns": ["C"], "rows": "5:100"}));
    assert_eq!(r["isError"], false, "{}", text(&r));
    let t = text(&call(&mut s, "analyze", json!({"tool": "normality", "options": {"nope": 1}})));
    assert!(t.contains("unknown option 'nope'") && t.contains("alpha"), "{t}");
    let t = text(&call(&mut s, "analyze", json!({"tool": "normality", "options": {"export": "x.csv"}})));
    assert!(t.contains("unknown option 'export'"), "{t}");
    for (options, want) in [
        (json!({"imaginary": "C", "one_sided": true}), "needs a real signal"),
        (json!({"two_sided": true, "one_sided": true}), "not both"),
        (json!({"graphs": ["waterfall"]}), "unknown graph"),
        (json!({"imaginary": "Nope"}), "Nope"),
    ] {
        let t = text(&call(&mut s, "analyze", json!({"tool": "fft", "columns": ["B"], "options": options})));
        assert!(t.contains(want), "{t}");
    }
    let t = text(&call(&mut s, "analyze", json!({"tool": "ttest", "columns": ["Nope"]})));
    assert!(t.contains("Nope"), "{t}");
}

#[test]
fn power_puts_its_workbook_into_the_session_project() {
    let dir = Dir::new("power");
    std::fs::write(dir.0.join("data.csv"), csv()).unwrap();
    let mut s = server(&dir);
    // A workbook already there: the power table is not the first one.
    call(&mut s, "import_files", json!({"files": ["data.csv"]}));
    let before = payload(&call(&mut s, "list_contents", json!({})))["workbooks"].as_array().unwrap().len();
    let out = payload(&call(
        &mut s,
        "analyze",
        json!({"tool": "power", "options": {"test": "two-sample", "sizes": [10, 20, 40], "mean2": 1.0, "sd": 1.0}}),
    ));
    let book = out["book"].as_str().unwrap().to_string();
    assert!(out["message"].as_str().unwrap().ends_with(&format!("in workbook {book}")), "{out}");
    let after = payload(&call(&mut s, "list_contents", json!({})));
    assert_eq!(after["workbooks"].as_array().unwrap().len(), before + 1);
    assert!(after["workbooks"].as_array().unwrap().iter().any(|b| b["name"] == json!(book)));
    let read = payload(&call(&mut s, "read_columns", json!({"book": book})));
    assert_eq!(read["rows"].as_array().unwrap().len(), 3);
    // The numbers are the command line's.
    let spec = argos_ops::cli_analyze::power_spec(
        match Cli::try_parse_from([
            "argos",
            "analyze",
            "power",
            "--test",
            "two-sample",
            "--sizes",
            "10,20,40",
            "--mean2",
            "1",
            "--sd",
            "1",
        ])
        .unwrap()
        .command
        {
            Command::Analyze(a) => a.tool,
            _ => panic!(),
        },
    )
    .unwrap();
    let mut p = argos_core::Project::new();
    p.power_analysis(&spec).unwrap();
    let want = p.workbooks().next().unwrap().sheets[0].columns[1].numeric().unwrap().to_vec();
    for (row, w) in read["rows"].as_array().unwrap().iter().zip(want) {
        assert!(same(number(&row[1]), w));
    }
}

/// T770: the curves of a power analysis and Sample Size for Estimation go into the session project too; the numbers are
/// those printed in OriginLab's tutorial "Power and Sample Size".
#[test]
fn power_curves_and_estimation_sizes_go_into_the_session_project() {
    let dir = Dir::new("power-curves");
    std::fs::write(dir.0.join("data.csv"), csv()).unwrap();
    let mut s = server(&dir);
    let options = json!({"test": "two-variances", "sizes": [40, 50], "mean1": 0.75, "mean2": 1.0, "curve": true});
    let out = payload(&call(&mut s, "analyze", json!({"tool": "power", "options": options})));
    let read = payload(&call(&mut s, "read_columns", json!({"book": out["book"], "sheet": "Power"})));
    assert!((number(&read["rows"][0][1]) - 0.12877).abs() < 5.1e-6, "{read}");
    let contents = payload(&call(&mut s, "list_contents", json!({})));
    assert_eq!(contents["graphs"].as_array().unwrap().len(), 2, "{contents}");
    let options = json!({"value": 200, "margins": [25]});
    let out = payload(&call(&mut s, "analyze", json!({"tool": "estimation-size", "options": options})));
    let read = payload(&call(&mut s, "read_columns", json!({"book": out["book"]})));
    assert_eq!(number(&read["rows"][0][1]), 249.0, "{read}");
}

/// The MCP `analyze` tool must give the same job as the command line for the same request.
#[test]
fn mcp_defaults_equal_the_command_line_defaults() {
    // (subcommand, extra arguments, MCP tool, MCP options)
    let cases: [(&str, &[&str], &str, serde_json::Value); 19] = [
        ("integrate", &[], "integrate", serde_json::json!({})),
        ("smooth", &[], "smooth", serde_json::json!({})),
        ("differentiate", &[], "differentiate", serde_json::json!({})),
        ("normalize", &[], "normalize", serde_json::json!({})),
        ("interpolate", &[], "interpolate", serde_json::json!({})),
        ("fft", &[], "fft", serde_json::json!({})),
        ("hilbert", &[], "hilbert", serde_json::json!({})),
        ("envelope", &[], "envelope", serde_json::json!({})),
        ("level-crossing", &["--level", "0.5"], "level_crossing", serde_json::json!({"level": 0.5})),
        ("median-filter", &[], "median_filter", serde_json::json!({})),
        ("decimate", &[], "decimate", serde_json::json!({})),
        ("decimate", &["--filter", "fir"], "decimate", serde_json::json!({"filter": "fir"})),
        ("wavelet-decompose", &[], "wavelet_decompose", serde_json::json!({})),
        (
            "wavelet-denoise",
            &["--wavelet", "db4", "--ext", "pad0", "--level", "2"],
            "wavelet_denoise",
            serde_json::json!({"wavelet": "db4", "ext": "pad0", "level": 2}),
        ),
        ("wavelet-smooth", &["--cutoff", "30"], "wavelet_smooth", serde_json::json!({"cutoff": 30.0})),
        ("translate", &["--by", "5"], "translate", serde_json::json!({"by": 5.0})),
        ("peaks", &[], "find_peaks", serde_json::json!({})),
        ("stats", &[], "statistics", serde_json::json!({})),
        ("intersect", &[], "intersect", serde_json::json!({})),
    ];
    for (sub, extra, tool, options) in cases {
        let mut argv = vec!["argos", "analyze", sub, "data.csv"];
        argv.extend_from_slice(extra);
        let cli = Cli::try_parse_from(&argv).unwrap_or_else(|e| panic!("{sub}: {e}"));
        let Command::Analyze(a) = cli.command else { panic!("{sub}: not analyze") };
        let (_, cli_job) = job_from(a.tool).unwrap();
        let mcp_job = argos_mcp::analysis_tools::build(tool, options.as_object().unwrap()).unwrap();
        let (argos_ops::analyze::Job::Tool(c), argos_ops::analyze::Job::Tool(m)) = (cli_job, mcp_job) else {
            panic!("{sub}: not a plain tool")
        };
        assert_eq!(c, m, "{sub} {extra:?}");
    }
}

/// T795: the gage study of the command line, through the bridge, gives the same report (4 parts, 2 operators, 3 trials).
#[test]
fn bridged_gage_study_gives_the_numbers_of_the_command_line() {
    let dir = Dir::new("gage");
    let mut s = String::from("part,operator,value\n");
    for i in 0..4 {
        for j in 0..2 {
            for k in 0..3 {
                let v = 10.0 + 1.5 * i as f64 + 0.3 * j as f64 + 0.2 * ((i + 2 * j + k) % 3) as f64;
                s.push_str(&format!("P{},Op{},{v}\n", i + 1, j + 1));
            }
        }
    }
    std::fs::write(dir.0.join("data.csv"), s).unwrap();
    parity(
        &dir,
        "gage",
        &["part", "operator", "value"],
        json!({"tolerance": 10.0}),
        &["gage", "--y", "part,operator,value", "--tolerance", "10"],
    );
    parity(
        &dir,
        "gage",
        &["part", "operator", "value"],
        json!({"kind": "xbar-r"}),
        &["gage", "--y", "part,operator,value", "--kind", "xbar-r"],
    );
}

/// T803: Continuous Wavelet's two outputs reach `analyze` as the command line's options: the notes name the pseudo-frequency
/// column and the matrix book, and the graph is the heat map. Without them the notes are empty.
#[test]
fn cwt_outputs_reach_mcp_as_the_command_line_options() {
    let dir = Dir::new("cwt-outputs");
    // The impulse of the command line's test: scales 1, 2.9 and 4 in rows 0 to 2, X = 0 to 15.
    let mut text = String::from("t,sig,scale\n");
    for i in 0..16 {
        let s = ["1", "2.9", "4"].get(i).copied().unwrap_or("");
        text.push_str(&format!("{i},{},{s}\n", if i == 8 { 1 } else { 0 }));
    }
    std::fs::write(dir.0.join("data.csv"), text).unwrap();
    let mut s = server(&dir);
    let listing = payload(&call(&mut s, "list_analysis_tools", json!({})));
    let cwt = listing["tools"].as_array().unwrap().iter().find(|t| t["name"] == "cwt").unwrap();
    assert_eq!(cwt["input_schema"]["properties"]["pseudo_frequency"]["type"], "boolean");
    assert_eq!(cwt["input_schema"]["properties"]["coefficient_matrix"]["type"], "boolean");
    let plain =
        payload(&call(&mut s, "analyze", json!({"tool": "cwt", "columns": ["sig"], "options": {"with": "scale"}})));
    assert_eq!(plain["notes"], json!([]), "{plain}");
    let mut s = server(&dir);
    let r = call(
        &mut s,
        "analyze",
        json!({
            "tool": "cwt",
            "columns": ["sig"],
            "options": {"with": "scale", "pseudo_frequency": true, "coefficient_matrix": true}
        }),
    );
    let out = payload(&r);
    let notes: Vec<&str> = out["notes"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect();
    assert!(notes.iter().any(|n| n.starts_with("Pseudo-Frequency added as column")), "{notes:?}");
    assert!(notes.iter().any(|n| n.starts_with("coefficient matrix in book ")), "{notes:?}");
    assert!(out["new_graph"].is_string(), "{out}");
    assert!(out["message"].as_str().unwrap().contains("graph"), "{out}");
}
