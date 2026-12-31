//! All integration tests of this crate in one program: linking one is much faster than one for each file, and takes less
//! disk space. A new file needs a `mod` line here. A file whose tests change something the whole process shares (the
//! current folder, environment variables) belongs in `tests/` itself, where Cargo makes it a program of its own.

mod anova_extras;
mod best_subsets;
mod colstats_groups;
mod comparison_plot;
mod contour_border;
mod cross_sheet_formulas;
mod data_on_top;
mod data_range_fit;
mod data_range_row_statistics;
mod data_range_statistics;
mod descriptive_statistics;
mod fill_sidelines;
mod find_xy;
mod fit_residuals;
mod formula_format_defaults;
mod graph_summary_arrangements;
mod implicit_compare;
mod independent_formulas_matrices;
mod label_frames;
mod label_leaders;
mod label_whiteout;
mod matrix_expand;
mod matrix_origin;
mod offset_multipliers;
mod origin_axis_range;
mod origin_axis_range_more;
mod origin_cases;
mod origin_clipboard;
mod origin_vector_hist;
mod parameter_labels;
mod peak_results;
mod pivot_combine;
mod rank_comparisons;
mod recalc;
mod reciprocal_autorange;
mod renumber;
mod set_multiple;
mod sort_selected_rows;
mod string_substitution;
mod surface_fit;
mod swap_transpose;
mod symbol_line_gaps;
mod worksheet_substitution;

/// A test file that no `mod` line names is never compiled, and nothing else would say so. Covers every crate.
#[test]
fn every_test_file_is_part_of_its_program() {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = 0;
    for krate in std::fs::read_dir(crates).unwrap() {
        let it = krate.unwrap().path().join("tests/it");
        let Ok(main) = std::fs::read_to_string(it.join("main.rs")) else { continue };
        for file in std::fs::read_dir(&it).unwrap() {
            let path = file.unwrap().path();
            let name = path.file_stem().unwrap().to_str().unwrap();
            if name != "main" && path.extension().is_some_and(|e| e == "rs") {
                files += 1;
                let line = format!("mod {name};");
                assert!(main.lines().any(|l| l == line), "add `{line}` to {}", it.join("main.rs").display());
            }
        }
    }
    assert!(files > 200, "only {files} test files found");
}
