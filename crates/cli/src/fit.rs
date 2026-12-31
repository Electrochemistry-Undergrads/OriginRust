//! `argos fit`: fit a model to worksheet columns without a window and print Origin-style tables.

use crate::analyze::short_number;
use crate::args::FitArgs;
use crate::commands::{is_project, load_project, read_data_file, read_settings, save_project, write_sheet};
use anyhow::{Context, Result};
use argos_core::Project;
use argos_core::fitting::FitOutcome;
use argos_ops::cli_fit::fit_spec;
use argos_ops::fit::FitRun;

fn list_functions() {
    let functions = argos_ops::fit::list_models();
    let width = functions.iter().map(|f| f.name.len()).max().unwrap_or(4);
    let mut category = String::new();
    for f in &functions {
        if f.category != category {
            category = f.category.clone();
            println!(
                "
{category}"
            );
        }
        println!("  {:<width$}  {}", f.name, f.parameters.join(", "));
    }
    println!(
        "
linear and poly:ORDER are also available; any formula can be fitted with --formula and --params."
    );
}

/// Prints rows of cells as aligned columns; the first row is the header.
pub(crate) fn print_columns(rows: &[Vec<String>]) {
    let n = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> =
        (0..n).map(|c| rows.iter().filter_map(|r| r.get(c)).map(|s| s.chars().count()).max().unwrap_or(0)).collect();
    for r in rows {
        let line: Vec<String> = r.iter().enumerate().map(|(c, s)| format!("{s:<w$}", w = widths[c])).collect();
        println!("{}", line.join("  ").trim_end());
    }
}

fn print_outcome(o: &FitOutcome) {
    let r = &o.report;
    println!("{}: {}", r.model, r.equation);
    let level = format!("{}%", short_number(r.confidence_level * 100.0));
    let mut rows = vec![
        [
            "Parameter",
            "Value",
            "Standard Error",
            "t-Value",
            "Prob>|t|",
            &format!("LCL {level}"),
            &format!("UCL {level}"),
            "",
        ]
        .map(String::from)
        .to_vec(),
    ];
    for p in &r.params {
        rows.push(vec![
            p.name.clone(),
            short_number(p.value),
            short_number(p.std_error),
            short_number(p.t_value),
            short_number(p.prob_t),
            short_number(p.lcl),
            short_number(p.ucl),
            if p.fixed { "fixed".to_string() } else { String::new() },
        ]);
    }
    print_columns(&rows);

    let s = &r.stats;
    println!();
    let mut stats = vec![
        vec!["Number of points".to_string(), s.n_points.to_string()],
        vec!["Degrees of freedom".to_string(), s.dof.to_string()],
        vec!["Residual sum of squares".to_string(), short_number(s.rss)],
        vec!["Reduced chi-square".to_string(), short_number(s.reduced_chi_sqr)],
        vec!["R-square (COD)".to_string(), short_number(s.r_squared)],
        vec!["Adj. R-square".to_string(), short_number(s.adj_r_squared)],
    ];
    if let Some(p) = s.pearson_r {
        stats.push(vec!["Pearson's r".to_string(), short_number(p)]);
    }
    if let Some(i) = s.iterations {
        stats.push(vec!["Iterations".to_string(), i.to_string()]);
    }
    for (name, value) in &o.derived {
        stats.push(vec![name.clone(), short_number(*value)]);
    }
    print_columns(&stats);

    if let Some(a) = &r.anova {
        println!();
        let mut rows = vec![
            ["", "DF", "Sum of Squares", "Mean Square", "F Value", "Prob>F"].map(String::from).to_vec(),
            vec![
                "Model".into(),
                a.model_df.to_string(),
                short_number(a.model_ss),
                short_number(a.model_ms),
                short_number(a.f_value),
                short_number(a.prob_f),
            ],
            vec!["Error".into(), a.error_df.to_string(), short_number(a.error_ss), short_number(a.error_ms)],
        ];
        if a.uncorrected_total_ss.is_finite() {
            rows.push(vec![
                "Uncorrected Total".into(),
                (a.model_df + a.error_df).to_string(),
                short_number(a.uncorrected_total_ss),
            ]);
        }
        rows.push(vec!["Corrected Total".into(), a.total_df.to_string(), short_number(a.total_ss)]);
        print_columns(&rows);
    }
    if !o.band_columns.is_empty() {
        let level = o.bands.as_ref().map_or(f64::NAN, |b| b.level * 100.0);
        println!();
        println!("Bands at {}% confidence level, written to the curve sheet:", short_number(level));
        for b in &o.band_columns {
            println!("  {}", b.what);
        }
    }
    for w in &r.warnings {
        eprintln!("warning: {w}");
    }
    println!();
    println!("{}", o.message);
}

/// The values of Find X from Y and Find Y from X.
fn print_found(project: &Project, o: &FitOutcome) {
    for t in argos_ops::fit::find_tables(project, o) {
        println!("\nSheet {}:", t.sheet);
        let cell = |v: &f64| if v.is_nan() { "--".to_string() } else { short_number(*v) };
        let short = |c: &String| {
            c.replace("95% Lower Confidence Limit of", "LCL 95%").replace("95% Upper Confidence Limit of", "UCL 95%")
        };
        let mut rows: Vec<Vec<String>> = vec![t.columns.iter().map(short).collect()];
        rows.extend(t.rows.iter().map(|r| r.iter().map(cell).collect()));
        print_columns(&rows);
    }
}

pub fn fit(a: FitArgs) -> Result<()> {
    if a.list {
        list_functions();
        return Ok(());
    }
    let input = a.input.as_ref().expect("clap requires an input unless --list is given");
    let spec = fit_spec(&a);
    let prepared = argos_ops::fit::prepare(&spec)?;
    let mut project = if is_project(input) {
        load_project(input)?
    } else {
        let mut p = Project::made_now();
        p.adopt_workbook(read_data_file(input, &read_settings(&a.read)?)?.workbook);
        p
    };
    let before = project.clone();
    let result = argos_ops::fit::run(&mut project, &spec, &prepared)?;
    // A mask of --mask-outliers changes an input column: formulas, mirrors and linked cells follow it, as after an
    // edit in the window (T535).
    project.follow_edit(&before);
    let book = result.book;
    match &result.run {
        FitRun::Regression(out) => {
            print_regression(out);
            if let Some(r) = &out.residuals {
                crate::fit_residuals::print(&project, out.book, r, &spec.regress, "Y");
            }
        }
        FitRun::Comparison(out) => print_comparison(out),
        FitRun::Ranking(out) => print_ranking(out),
        FitRun::BestSubsets(out) => print_best_subsets(out),
        FitRun::Fits { summary, outcomes, columns } => {
            if let Some(message) = summary {
                println!(
                    "{message}
"
                );
            }
            for (i, outcome) in outcomes.iter().enumerate() {
                if i > 0 {
                    println!(
                        "
----------------------------------------------------------------
"
                    );
                }
                print_outcome(outcome);
                print_found(&project, outcome);
                if let Some(r) = &outcome.residuals {
                    let y = columns.get(i).map(|c| crate::fit_residuals::name(&project, *c)).unwrap_or_default();
                    crate::fit_residuals::print(&project, outcome.book, r, &["X".to_string()], &y);
                }
            }
        }
    }
    if let FitRun::Fits { outcomes, columns, .. } = &result.run
        && let Some(path) = &a.plot
    {
        crate::commands::require_positive("--dpi", Some(a.dpi))?;
        let sources = argos_ops::fit::plot_sources(columns, outcomes.len());
        let graph = argos_ops::fit::fit_graph_columns(&mut project, &outcomes[0], sources)?;
        if a.mark_ec50 {
            // T398: the fitted curves on the --plot figure get their marks (one for a single fit, as before). A
            // curve that another graph of the project shows is not on the figure and is not marked.
            let on_figure: Vec<_> = outcomes.iter().filter(|o| project.shows_fit_curve(graph, o)).collect();
            for outcome in on_figure {
                let m = project.mark_ec50(graph, outcome).map_err(anyhow::Error::msg)?;
                println!(
                    "EC50 marked at X = {} with the half response {}",
                    argos_core::format::format_general(m.x, 6),
                    argos_core::format::format_general(m.y, 6)
                );
            }
        }
        argos_plot::export_file(&project, graph, path, a.dpi)
            .with_context(|| format!("could not write '{}'", path.display()))?;
        println!("wrote {}", path.display());
    }
    if let Some(path) = &a.residual.residual_figure {
        crate::commands::require_positive("--dpi", Some(a.dpi))?;
        let analysis = match &result.run {
            FitRun::Fits { outcomes, .. } => outcomes[0].residuals.as_ref(),
            FitRun::Regression(o) => o.residuals.as_ref(),
            _ => None,
        };
        let graph = analysis
            .and_then(|r| r.graphs.first())
            .context("there are no residuals to draw for --residual-figure; the warning above gives the reason")?;
        argos_plot::export_file(&project, *graph, path, a.dpi)
            .with_context(|| format!("could not write '{}'", path.display()))?;
        println!("wrote {}", path.display());
    }
    if let Some(path) = &a.export {
        write_sheet(&project.workbook(book).expect("picked above").sheets[result.result_sheet()], path)?;
    }
    if let Some(path) = &a.save {
        save_project(&project, path)?;
    }
    Ok(())
}

fn print_regression(out: &argos_core::fitting::MultiRegOutcome) {
    println!(
        "{}: {}
",
        out.report.model, out.report.equation
    );
    let mut rows = vec![["Parameter", "Value", "Standard Error", "t-Value", "Prob>|t|", ""].map(String::from).to_vec()];
    for p in &out.report.params {
        rows.push(vec![
            p.name.clone(),
            short_number(p.value),
            short_number(p.std_error),
            short_number(p.t_value),
            short_number(p.prob_t),
            if p.fixed { "fixed".to_string() } else { String::new() },
        ]);
    }
    print_columns(&rows);
    let s = &out.report.stats;
    println!();
    print_columns(&[
        vec!["Number of points".to_string(), s.n_points.to_string()],
        vec!["Degrees of freedom".to_string(), s.dof.to_string()],
        vec!["Residual sum of squares".to_string(), short_number(s.rss)],
        vec!["R-square (COD)".to_string(), short_number(s.r_squared)],
        vec!["Adj. R-square".to_string(), short_number(s.adj_r_squared)],
    ]);
    if let Some(an) = &out.report.anova {
        println!(
            "
F = {}, Prob>F = {}",
            short_number(an.f_value),
            short_number(an.prob_f)
        );
    }
    for w in &out.report.warnings {
        eprintln!("warning: {w}");
    }
    println!(
        "
{}",
        out.message
    );
}

fn print_comparison(o: &argos_core::fitting::CompareOutcome) {
    use argos_core::fitting::Verdict;
    let c = &o.comparison;
    let names = [c.models[0].name.clone(), c.models[1].name.clone()];
    let verdict = |v: Verdict| match v {
        Verdict::Model(i) => format!("{} is preferred", names[i]),
        Verdict::Inconclusive => "inconclusive".to_string(),
        Verdict::NoConclusion => "no conclusion".to_string(),
    };
    let mut rows = vec![vec![String::new(), names[0].clone(), names[1].clone()]];
    let mut row = |q: &str, x: String, y: String| rows.push(vec![q.to_string(), x, y]);
    row("Points", c.models[0].n.to_string(), c.models[1].n.to_string());
    row("Parameters", c.models[0].params.to_string(), c.models[1].params.to_string());
    row("Residual sum of squares", short_number(c.models[0].rss), short_number(c.models[1].rss));
    row("AIC", short_number(c.aic[0]), short_number(c.aic[1]));
    row("Akaike weight", short_number(c.aic_weight[0]), short_number(c.aic_weight[1]));
    row("BIC", short_number(c.bic[0]), short_number(c.bic[1]));
    row("BIC minus the smaller", short_number(c.bic_delta[0]), short_number(c.bic_delta[1]));
    print_columns(&rows);
    println!();
    println!("AIC:    {}", verdict(c.aic_verdict));
    println!("BIC:    {}", verdict(c.bic_verdict));
    println!(
        "F-test: F = {}, df1 = {}, df2 = {}, Prob>F = {}: {}",
        short_number(c.ftest.f),
        c.ftest.df1,
        c.ftest.df2,
        short_number(c.ftest.prob),
        verdict(c.ftest.verdict)
    );
    for w in &c.warnings {
        eprintln!("warning: {w}");
    }
    println!("\n{}", o.message);
}

fn print_best_subsets(o: &argos_core::fitting::BestSubsetOutcome) {
    let head = ["Predictors", "k", "R^2", "Adj. R^2", "Cp", "AIC", "BIC", "Best by"].map(String::from).to_vec();
    let mut table = vec![head];
    let r = &o.result;
    for (i, m) in r.models.iter().enumerate() {
        let best: Vec<&str> = [(r.best_adj_r2, "adj R^2"), (r.best_cp, "Cp"), (r.best_aic, "AIC"), (r.best_bic, "BIC")]
            .iter()
            .filter(|(b, _)| *b == i)
            .map(|(_, t)| *t)
            .collect();
        table.push(vec![
            m.vars.iter().map(|&j| o.names[j].clone()).collect::<Vec<_>>().join(", "),
            m.vars.len().to_string(),
            short_number(m.r_squared),
            short_number(m.adj_r_squared),
            short_number(m.cp),
            short_number(m.aic),
            short_number(m.bic),
            best.join(", "),
        ]);
    }
    print_columns(&table);
    println!("\n{}", o.message);
}

fn print_ranking(o: &argos_core::fitting::RankOutcome) {
    let head =
        ["Rank", "Function", "Parameters", "RSS", "AIC", "AIC delta", "Weight", "BIC"].map(String::from).to_vec();
    let mut table = vec![head];
    for (i, r) in o.ranking.iter().enumerate() {
        table.push(vec![
            (i + 1).to_string(),
            r.summary.name.clone(),
            r.summary.params.to_string(),
            short_number(r.summary.rss),
            short_number(r.aic),
            short_number(r.aic_delta),
            short_number(r.aic_weight),
            short_number(r.bic),
        ]);
    }
    print_columns(&table);
    for (f, e) in &o.skipped {
        eprintln!("warning: {f} was skipped: {e}");
    }
    println!("\n{}", o.message);
}
