//! The crate-independent part of the data-driven Origin comparisons (see `tools/origin-ref/README.md`,
//! "Data-driven comparisons"): the input books, tolerances, the comparison of one case and the report. Each crate
//! with case files has a `tests/it/origin_cases.rs` that includes this module and gives its own `run_tool`:
//!
//! ```ignore
//! #[path = "../../../calc/tests/origin_common/mod.rs"]
//! mod origin_common;
//! ```
#![allow(dead_code)]

use std::collections::BTreeMap;

use serde_json::Value;

/// The outputs of a tool by name; text outputs are numbers made by [`text_code`].
pub type Outputs = BTreeMap<String, Vec<f64>>;

/// Maps a tool name of the case files to the crate's function: `(tool, book, args)`.
pub type RunTool = fn(&str, &Book, &Value) -> Result<Outputs, String>;

/// Input columns of one book, by letter. Missing values are NaN.
pub struct Book(pub BTreeMap<String, Vec<f64>>);

impl Book {
    pub fn col(&self, args: &Value, key: &str) -> Result<Vec<f64>, String> {
        let letter = args[key].as_str().ok_or_else(|| format!("argument {key} is not a column letter"))?;
        self.0.get(letter).cloned().ok_or_else(|| format!("the book has no column {letter}"))
    }
    /// A column with the missing values left out, as Origin's tests take it.
    pub fn present(&self, args: &Value, key: &str) -> Result<Vec<f64>, String> {
        Ok(self.col(args, key)?.into_iter().filter(|v| !v.is_nan()).collect())
    }
    /// A column of factor levels numbered from 1, as indices from 0.
    pub fn levels(&self, args: &Value, key: &str) -> Result<Vec<usize>, String> {
        self.col(args, key)?
            .iter()
            .map(|&v| if v >= 1.0 { Ok(v as usize - 1) } else { Err(format!("level {v}")) })
            .collect()
    }
}

pub fn arg_f64(args: &Value, key: &str) -> Result<f64, String> {
    args[key].as_f64().ok_or_else(|| format!("argument {key} is missing or not a number"))
}

pub fn arg_bool(args: &Value, key: &str) -> Result<bool, String> {
    args[key].as_bool().ok_or_else(|| format!("argument {key} is missing or not true/false"))
}

static TEXTS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Text outputs (the labels of a frequency table) are compared as numbers: each distinct text gets a code, in
/// Origin's fixture and on Argos's side alike. An output with `"text": true` in its tolerance is shown as text.
pub fn text_code(s: &str) -> f64 {
    let mut t = TEXTS.lock().unwrap();
    let at = t.iter().position(|x| x == s).unwrap_or_else(|| {
        t.push(s.to_string());
        t.len() - 1
    });
    (at as f64 + 1.0) * 1024.0
}

/// The text behind a code (for the report only).
pub fn text_of(code: f64) -> String {
    let t = TEXTS.lock().unwrap();
    let at = (code / 1024.0) as usize;
    if at >= 1 && at <= t.len() && at as f64 * 1024.0 == code { format!("{:?}", t[at - 1]) } else { format!("{code}") }
}

/// `|got - want| <= abs + rel * |want|`; NaN only matches NaN (Origin showed nothing).
pub fn within(got: f64, want: f64, tol: &Value) -> bool {
    if want.is_nan() || got.is_nan() {
        return want.is_nan() && got.is_nan();
    }
    if got == want {
        return true; // also equal infinities
    }
    let rel = tol["rel"].as_f64().unwrap_or(0.0);
    let abs = tol["abs"].as_f64().unwrap_or(0.0);
    (got - want).abs() <= abs + rel * want.abs()
}

/// The tolerance of element `i` of an output: an object, or a list used in turn (one per field of a record).
pub fn tol_for<'a>(tols: &'a Value, name: &str, i: usize) -> &'a Value {
    static DEFAULT: std::sync::LazyLock<Value> =
        std::sync::LazyLock::new(|| serde_json::json!({ "rel": 1e-9, "abs": 1e-12 }));
    let t = tols.get(name).or_else(|| tols.get("*"));
    match t {
        Some(Value::Array(list)) if !list.is_empty() => &list[i % list.len()],
        Some(t @ Value::Object(_)) => t,
        _ => &DEFAULT,
    }
}

pub fn origin_value(x: &Value) -> f64 {
    match x {
        Value::String(s) if s == "Infinity" => f64::INFINITY,
        Value::String(s) if s == "-Infinity" => f64::NEG_INFINITY,
        Value::String(s) => text_code(s),
        other => other.as_f64().unwrap_or(f64::NAN),
    }
}

pub fn origin_values(v: &Value) -> Vec<f64> {
    match v {
        Value::Array(a) => a.iter().map(origin_value).collect(),
        other => vec![origin_value(other)],
    }
}

#[derive(Default)]
pub struct Report {
    lines: Vec<String>,
    failures: usize,
    known: usize,
    passed: usize,
}

/// Compares one case; returns the problems (empty = pass) and the known disagreements seen.
///
/// `"other_ending": {"why": ..., "outputs": {...}}` holds a second set of Origin's own numbers for a calculation whose
/// end the last bit of the data decides in Origin itself. Argos must then give one of the two sets, whole.
pub fn check_case(
    case: &Value,
    books: &BTreeMap<String, Book>,
    run_tool: RunTool,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let first = check_one(case, books, run_tool);
    let other = &case["other_ending"];
    if first.0.is_empty() || !other.is_object() {
        return first;
    }
    let mut case = case.clone();
    case["origin"]["outputs"] = other["outputs"].clone();
    let mut second = check_one(&case, books, run_tool);
    if !second.0.is_empty() {
        return first;
    }
    second.2.push(format!("Origin's other ending: {}", other["why"].as_str().unwrap_or("(no reason)")));
    second
}

fn check_one(
    case: &Value,
    books: &BTreeMap<String, Book>,
    run_tool: RunTool,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut bad = Vec::new();
    let mut known_seen = Vec::new();
    let mut notes = Vec::new();
    let origin = &case["origin"];
    let status = origin["status"].as_str().unwrap_or("?");
    // `"refusal": "match"`: Origin's error status means that it refused the case, and Argos must refuse it as well
    // (and must not refuse a case that Origin answers). For a sweep whose cases are chosen just either side of a limit.
    let origin_errs = case["origin_expect"].as_str() == Some("error")
        || (case["refusal"].as_str() == Some("match") && status == "error");
    // A case may record that Origin refuses it (`origin_expect: "error"`); then only Argos's `expect` is checked.
    if status != "ok" && !(origin_errs && status == "error") {
        bad.push(format!("Origin status {status}: {}", origin["messages"]));
        return (bad, known_seen, notes);
    }
    if status == "ok" && origin_errs {
        bad.push("Origin was expected to refuse this case but answered".into());
    }
    let Some(book) = case["book"].as_str().and_then(|b| books.get(b)) else {
        bad.push("unknown book".into());
        return (bad, known_seen, notes);
    };
    let tool = case["tool"].as_str().unwrap_or("");
    let got = run_tool(tool, book, &case["args"]);
    if case["refusal"].as_str() == Some("match") {
        match (&got, origin_errs) {
            (Ok(_), true) => bad.push("Origin refuses this case and Argos answers it".into()),
            (Err(e), false) => bad.push(format!("Origin answers this case and Argos refuses it: {e}")),
            _ => {}
        }
        if origin_errs {
            return (bad, known_seen, notes);
        }
    }
    if case["expect"].as_str() == Some("error") {
        if let Ok(out) = got {
            bad.push(format!("Argos was expected to refuse this case but returned {} outputs", out.len()));
        } else if status == "ok" {
            notes.push(format!(
                "Origin answers this case and Argos refuses it: {}",
                case["note"].as_str().unwrap_or("(no note)")
            ));
        }
        return (bad, known_seen, notes);
    }
    if status != "ok" {
        return (bad, known_seen, notes);
    }
    let got = match got {
        Ok(g) => g,
        Err(e) => {
            // `"known": {"error": why}`: Argos does not answer this case at all, for the stated reason.
            match case["known"]["error"].as_str() {
                Some(why) => {
                    known_seen.push(format!("Argos: {e}"));
                    notes.push(format!("known: {why}"));
                }
                None => bad.push(format!("Argos: {e}")),
            }
            return (bad, known_seen, notes);
        }
    };
    let known = &case["known"];
    let origin_only: Vec<&str> =
        case["origin_only"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let empty = serde_json::Map::new();
    for (name, want) in origin["outputs"].as_object().unwrap_or(&empty) {
        if origin_only.contains(&name.as_str()) {
            continue;
        }
        let want = origin_values(want);
        let mut problems = Vec::new();
        match got.get(name) {
            None => problems.push(format!("{name}: Origin gave {want:?}, Argos has no such output")),
            // Origin lists the entries with nothing in them where Argos lists none (for example the pairs of a
            // comparison with no error degrees of freedom).
            Some(g) if g.is_empty() && want.iter().all(|w| w.is_nan()) => {}
            Some(g) if g.len() != want.len() => {
                problems.push(format!("{name}: Origin gave {} values, Argos {}", want.len(), g.len()));
            }
            Some(g) => {
                for (i, (&g, &w)) in g.iter().zip(&want).enumerate() {
                    let tol = tol_for(&case["tol"], name, i);
                    if !within(g, w, tol) {
                        let idx = if want.len() > 1 { format!("[{i}]") } else { String::new() };
                        let rel = (g - w).abs() / w.abs().max(f64::MIN_POSITIVE);
                        problems.push(if tol["text"].as_bool() == Some(true) {
                            format!("{name}{idx}: Argos {}, Origin {}", text_of(g), text_of(w))
                        } else {
                            format!(
                                "{name}{idx}: Argos {g:?}, Origin {w:?} (relative difference {rel:.1e}, tolerance {tol})"
                            )
                        });
                    }
                }
            }
        }
        match (known.get(name).and_then(Value::as_str), problems.is_empty()) {
            (Some(why), false) => {
                let more =
                    if problems.len() > 1 { format!(" (and {} more)", problems.len() - 1) } else { String::new() };
                known_seen.push(format!("{}{more}", problems[0]));
                let reason = format!("known: {why}");
                if !notes.contains(&reason) {
                    notes.push(reason);
                }
            }
            (Some(_), true) => notes.push(format!("{name} is listed as a known disagreement but now matches")),
            (None, false) => bad.extend(problems),
            (None, true) => {}
        }
    }
    (bad, known_seen, notes)
}

pub fn load_books(v: &Value) -> BTreeMap<String, Book> {
    let empty = serde_json::Map::new();
    v.as_object()
        .unwrap_or(&empty)
        .iter()
        .map(|(name, cols)| {
            let cols = cols.as_object().unwrap_or(&empty).iter().map(|(k, v)| (k.clone(), origin_values(v))).collect();
            (name.clone(), Book(cols))
        })
        .collect()
}

type Checked = (Vec<String>, Vec<String>, Vec<String>);

/// Checks the cases of one file on scoped threads (at most `available_parallelism`), and returns the results in case
/// order. Each case is independent of the others.
fn check_all(cases: &[&Value], books: &BTreeMap<String, Book>, run_tool: RunTool) -> Vec<Checked> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(cases.len());
    let mut done: Vec<(usize, Checked)> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut out = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(case) = cases.get(i) else { break };
                        out.push((i, check_case(case, books, run_tool)));
                    }
                    out
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| match w.join() {
                Ok(v) => v,
                Err(e) => std::panic::resume_unwind(e),
            })
            .collect()
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, c)| c).collect()
}

/// Runs every fixture in `<manifest_dir>/tests/data/origin/` through `run_tool`, prints PASS, KNOWN or FAIL per case
/// and panics if any case failed.
pub fn run_fixtures(manifest_dir: &str, run_tool: RunTool) {
    let dir = std::path::Path::new(manifest_dir).join("tests/data/origin");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("tests/data/origin")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no fixtures in {}", dir.display());
    let mut rep = Report::default();
    for path in &files {
        let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let suite = fixture["suite"].as_str().unwrap_or("?");
        let books = load_books(&fixture["books"]);
        let cases: Vec<&Value> = fixture["cases"].as_array().into_iter().flatten().collect();
        for (case, (bad, known, notes)) in cases.iter().zip(check_all(&cases, &books, run_tool)) {
            let id = format!("{suite}/{}", case["id"].as_str().unwrap_or("?"));
            let verdict = if !bad.is_empty() {
                rep.failures += 1;
                "FAIL"
            } else if !known.is_empty() {
                rep.known += 1;
                "KNOWN"
            } else {
                rep.passed += 1;
                "PASS"
            };
            rep.lines.push(format!("{verdict:5} {id}"));
            rep.lines.extend(bad.iter().chain(&known).chain(&notes).map(|l| format!("        {l}")));
        }
    }
    let summary = format!("{} passed, {} known disagreements, {} failed", rep.passed, rep.known, rep.failures);
    println!("{}\n{summary}", rep.lines.join("\n"));
    assert!(
        rep.failures == 0,
        "{summary}\n{}",
        rep.lines.iter().filter(|l| !l.starts_with("PASS")).cloned().collect::<Vec<_>>().join("\n")
    );
}
