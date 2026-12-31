//! `argos analyze gage` (T795, `docs/spec/statistics.md` section 60): the crossed, Xbar and R, nested, Type 1 and linearity
//! studies from the command line, the refusals with their reasons, and a saved project that opens again.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-gage-{tag}-{}", std::process::id()));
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

/// 4 parts, 2 operators, 3 trials, as text factors.
fn crossed_csv() -> String {
    let mut s = String::from("part,operator,value\n");
    for i in 0..4 {
        for j in 0..2 {
            for k in 0..3 {
                let v = 10.0 + 1.5 * i as f64 + 0.3 * j as f64 + 0.2 * ((i + 2 * j + k) % 3) as f64;
                s.push_str(&format!("P{},Op{},{v}\n", i + 1, j + 1));
            }
        }
    }
    s
}

#[test]
fn the_crossed_study_runs_saves_and_opens_again() {
    let dir = scratch("crossed");
    let path = dir.join("gage.csv");
    std::fs::write(&path, crossed_csv()).unwrap();
    let file = path.to_str().unwrap();
    let project = dir.join("gage.argos");
    let project_s = project.to_str().unwrap();
    let (ok, out, err) =
        argos(&["analyze", "gage", file, "--y", "part,operator,value", "--tolerance", "10", "--save", project_s]);
    assert!(ok, "{err}");
    assert!(out.contains("GageRR1"), "{out}");
    let (ok, info, err) = argos(&["info", project_s]);
    assert!(ok, "{err}");
    assert!(info.contains("GageRR1") && info.contains("GageANOVA"), "{info}");
    // The saved table has no infinity or NaN text; the file opens and the sheets read back.
    assert!(!info.contains("NaN") && !info.contains("Infinity"), "{info}");
}

#[test]
fn the_crossed_study_by_xbar_and_r_and_the_refusals() {
    let dir = scratch("refusals");
    let path = dir.join("gage.csv");
    std::fs::write(&path, crossed_csv()).unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&["analyze", "gage", file, "--y", "part,operator,value", "--kind", "xbar-r"]);
    assert!(ok, "{err} {out}");
    // One operator: refused with the reason.
    let one = dir.join("one.csv");
    let text: String =
        crossed_csv().lines().filter(|l| l.contains("Op1") || l.starts_with("part")).collect::<Vec<_>>().join("\n");
    std::fs::write(&one, text + "\n").unwrap();
    let (ok, _, err) = argos(&["analyze", "gage", one.to_str().unwrap(), "--y", "part,operator,value"]);
    assert!(!ok && err.contains("two operators"), "{err}");
    // Type 1 needs its reference; an unknown kind is refused.
    let (ok, _, err) = argos(&["analyze", "gage", file, "--y", "value", "--kind", "type1"]);
    assert!(!ok && err.contains("--reference"), "{err}");
    let (ok, _, err) = argos(&["analyze", "gage", file, "--y", "value", "--kind", "bogus"]);
    assert!(!ok && err.contains("--kind must be"), "{err}");
}

#[test]
fn type1_and_linearity_from_the_command_line() {
    let dir = scratch("type1");
    let path = dir.join("t1.csv");
    let mut s = String::from("v\n");
    for k in 0..30 {
        s.push_str(&format!("{}\n", 5.0 + 0.001 * ((k * 7 % 11) as f64 - 5.0)));
    }
    std::fs::write(&path, s).unwrap();
    let file = path.to_str().unwrap();
    let (ok, out, err) = argos(&[
        "analyze",
        "gage",
        file,
        "--y",
        "v",
        "--kind",
        "type1",
        "--reference",
        "5",
        "--tolerance",
        "0.1",
        "--resolution",
        "0.0005",
    ]);
    assert!(ok && out.contains("GageType1"), "{err} {out}");
    let lin = dir.join("lin.csv");
    let mut t = String::from("part,reference,value\n");
    for i in 0..6 {
        let rv = 2.0 + 4.0 * i as f64;
        for k in 0..4 {
            t.push_str(&format!(
                "{},{rv},{}\n",
                i + 1,
                rv + 0.1 + 0.02 * (rv - 12.0) + 0.05 * ((k * 3 + i) % 4) as f64
            ));
        }
    }
    std::fs::write(&lin, t).unwrap();
    let (ok, out, err) = argos(&[
        "analyze",
        "gage",
        lin.to_str().unwrap(),
        "--y",
        "part,reference,value",
        "--kind",
        "linearity",
        "--process-variation",
        "0.083",
        "--no-graph",
    ]);
    assert!(ok && out.contains("GageLinearity"), "{err} {out}");
}
