//! Data-driven comparisons with Origin for graphs (see `tools/origin-ref/README.md`, "Data-driven comparisons"):
//! every fixture in `tests/data/origin/` is run here. The matrix commands of a case are read by
//! `crates/core/tests/origin_matrix/mod.rs`.

#[path = "../../../calc/tests/origin_common/mod.rs"]
mod origin_common;
#[path = "../../../core/tests/origin_matrix/mod.rs"]
mod origin_matrix;

use origin_common::*;
use origin_matrix::matrix_of;
use serde_json::Value;

/// The colour scale of the contour plot of the case's matrix: the lowest level and the width of one of the 48
/// bands (8 major x 5 minor levels of the Contour - Color Fill template).
fn contour_range(book: &Book, args: &Value) -> Result<Outputs, String> {
    let m = matrix_of(book, args)?;
    let (lo, hi) = argos_plot::contour_scale_range(m.values()).ok_or("the matrix has no number")?;
    Ok(Outputs::from([("lo".to_string(), vec![lo]), ("step".to_string(), vec![(hi - lo) / 48.0])]))
}

/// The levels of a new colour-mapped scatter: the rounded range a contour plot's colour scale covers, and for
/// equal values the range widened by 10 % and rounded the same way.
fn cmap_range(book: &Book) -> Result<Outputs, String> {
    let z = book.0.get("C").ok_or("no Z column")?;
    let (lo, hi) = argos_plot::color_map_range(z).ok_or("no number")?;
    Ok(Outputs::from([("lo".to_string(), vec![lo]), ("hi".to_string(), vec![hi])]))
}

fn run_tool(tool: &str, book: &Book, args: &Value) -> Result<Outputs, String> {
    match tool {
        "contour_range" => contour_range(book, args),
        "cmap_range" => cmap_range(book),
        other => Err(format!("no Argos side for tool {other}")),
    }
}

#[test]
fn every_origin_case_matches() {
    run_fixtures(env!("CARGO_MANIFEST_DIR"), run_tool);
}
