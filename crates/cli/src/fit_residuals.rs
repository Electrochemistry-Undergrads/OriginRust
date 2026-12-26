//! The residual analysis of `argos fit`, printed.

use crate::analyze::short_number;
use crate::fit::print_columns;
use argos_core::Project;
use argos_core::fitting::ResidualOutcome;
use argos_core::{ColumnId, WindowId};

/// Prints what the fit of `y` on `x` added.
pub fn print(project: &Project, book: WindowId, o: &ResidualOutcome, x: &[String], y: &str) {
    if !o.statistics.is_empty() {
        println!();
        let rows: Vec<Vec<String>> =
            o.statistics.iter().map(|(name, v)| vec![name.to_string(), short_number(*v)]).collect();
        print_columns(&rows);
    }
    if let Some(l) = &o.lack_of_fit {
        println!("\nLack-of-fit test:");
        let head = ["", "DF", "Sum of Squares", "Mean Square", "F Value", "Prob>F"].map(String::from).to_vec();
        let line =
            |name: &str, df: usize, ss, ms| vec![name.to_string(), df.to_string(), short_number(ss), short_number(ms)];
        let mut lack = line("Lack of Fit", l.lack_df, l.lack_ss, l.lack_ms);
        lack.extend([short_number(l.f_value), short_number(l.prob_f)]);
        let error_ms = l.error_ss / l.error_df as f64;
        print_columns(&[
            head,
            lack,
            line("Pure Error", l.pure_df, l.pure_ss, l.pure_ms),
            line("Error", l.error_df, l.error_ss, error_ms),
        ]);
    }
    if let Some((head, rows)) = argos_ops::fit_residuals::outlier_table(o, x, y) {
        println!();
        if rows.is_empty() {
            println!("No outliers (no studentized residual is beyond 2).");
        } else {
            println!("Outliers (studentized residual beyond 2):");
            let cells = rows.iter().map(|r| r.iter().map(|v| short_number(*v)).collect());
            print_columns(&std::iter::once(head).chain(cells).collect::<Vec<_>>());
        }
    }
    if !o.columns.is_empty() {
        println!("\nColumns beside the data:");
        for (_, id) in &o.columns {
            println!("  {}", name(project, *id));
        }
    }
    for id in &o.graphs {
        if let Some(g) = project.graph(*id) {
            println!("\n{}: {}", g.name, g.long_name);
        }
    }
    let sheets = project.workbook(book).map(|b| b.sheets.as_slice()).unwrap_or_default();
    if let Some(s) = o.plot_sheet.and_then(|i| sheets.get(i)) {
        println!("The data of the residual plots is in sheet {}.", s.name);
    }
}

/// The name of a column.
pub fn name(project: &Project, id: ColumnId) -> String {
    project.column(id).map(|c| c.display_name().to_string()).unwrap_or_default()
}
