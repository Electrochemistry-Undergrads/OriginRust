//! Prints what the Origin project readers find in the files of a folder (or in one file), one line per
//! window, sheet, column and plot, so that an `.opj` and an `.opju` file of the same project can be compared.
//!
//! `cargo run -p argos-io --example opju_dump -- <folder or file> [--cells]`

use argos_core::ColumnData;
use argos_io::{opj, opju};
use std::path::{Path, PathBuf};

fn main() {
    let mut args = std::env::args().skip(1);
    let target = PathBuf::from(args.next().expect("a folder, an .opj or an .opju file"));
    let cells = args.any(|a| a == "--cells");
    let is_project =
        |p: &PathBuf| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("opju") || e.eq_ignore_ascii_case("opj"));
    let mut files: Vec<PathBuf> = if target.is_dir() {
        std::fs::read_dir(&target)
            .expect("folder")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(is_project)
            .collect()
    } else {
        vec![target]
    };
    files.sort();
    for f in files {
        report(&f, cells);
    }
}

fn report(path: &Path, cells: bool) {
    println!("FILE {}", path.file_name().unwrap_or_default().to_string_lossy());
    let unicode = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("opju"));
    let import = match if unicode { opju::read_opju(path) } else { opj::read_opj(path) } {
        Ok(i) => i,
        Err(e) => return println!("  ERROR {e}"),
    };
    println!("  version {}", import.version);
    for w in &import.warnings {
        println!("  WARNING {w}");
    }
    for wb in &import.workbooks {
        println!("  book {} [{}]", wb.name, wb.long_name);
        for sheet in &wb.sheets {
            println!("    sheet {} [{}]", sheet.name, sheet.long_name);
            for c in &sheet.columns {
                let (kind, filled) = match &c.data {
                    ColumnData::Numeric(v) => ("numbers", v.iter().filter(|x| !x.is_nan()).count()),
                    ColumnData::Text(v) => ("text", v.iter().filter(|t| !t.is_empty()).count()),
                    ColumnData::Mixed { numbers, texts } => {
                        ("mixed", numbers.iter().filter(|x| !x.is_nan()).count() + texts.len())
                    }
                };
                println!(
                    "      {} #{} {:?} {kind} rows {} filled {filled} masked {} width {:?} {:?} long {:?} units {:?} comments {:?}",
                    c.short_name,
                    c.id.0,
                    c.designation,
                    c.len(),
                    c.mask.len(),
                    c.width,
                    c.format,
                    c.long_name,
                    c.units,
                    c.comments
                );
                if let Some(f) = &c.formula {
                    println!("        = {f:?} {:?} rows {:?}", c.recalc, c.formula_rows);
                }
                if cells {
                    println!("        {:?}", c.data);
                }
            }
        }
    }
    for m in &import.matrices {
        println!("  matrix {} [{}]", m.name, m.long_name);
        for s in &m.sheets {
            println!("    sheet {} {} x {} x {:?} y {:?} z {:?}", s.name, s.rows, s.cols, s.x, s.y, s.z);
        }
    }
    for g in &import.graphs {
        println!("  graph {} [{}] page {:?}", g.name, g.long_name, g.page);
        for l in &g.layers {
            println!("    layer {:?} x {:?}", l.frame, l.x_axis);
            println!("      y {:?}", l.y_axis);
            println!("      legend {:?}", l.legend);
            for t in &l.labels {
                println!("      label {t:?}");
            }
            for p in &l.plots {
                println!("      plot {p:?}");
            }
        }
    }
    for (name, text) in import.notes.iter().chain(&import.comments) {
        println!("  note or comments {name}: {text:?}");
    }
    println!("  folders {:?}", import.folders);
}
