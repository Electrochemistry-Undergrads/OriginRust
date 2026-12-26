//! The distribution and special functions of T786 against independent numbers: `tools/expr-dist-ref.py` (mpmath with 40
//! digits; scipy for the studentized range). `ARGOS_DIST_REFERENCE=file` checks another output of that script.

use argos_expr::{Expr, SimpleHost};

/// How far a function may be off, as a share of its value.
fn limit(name: &str) -> f64 {
    match name {
        // scipy's own numbers are good to about this.
        "srangecdf" | "srangeinv" => 1e-9,
        // The phase of the waves is about the power 3/2 of the argument, so its rounding counts more.
        n if n.starts_with("airy") => 1e-11,
        _ => 1e-12,
    }
}

/// Functions with waves: beside a zero their error is small against 1 or against the height of the waves only.
fn waves(name: &str) -> bool {
    matches!(
        name,
        "jn" | "yn" | "y0" | "y1" | "besselj" | "bessely" | "cos_integral" | "real_polygamma" | "log_gamma" | "gammaln"
    ) || ["bessel_y", "airy_", "kelvin_", "jacobian"].iter().any(|p| name.starts_with(p))
}

#[test]
fn distribution_and_special_functions_give_the_reference_numbers() {
    let own = std::env::var("ARGOS_DIST_REFERENCE").ok().map(|p| std::fs::read_to_string(p).unwrap());
    let table = own.as_deref().unwrap_or(include_str!("../fixtures/dist_reference.tsv"));
    let host = SimpleHost::new();
    let (mut lines, mut wrong) = (0, Vec::new());
    let mut worst = std::collections::BTreeMap::<&str, (f64, &str)>::new();
    for line in table.lines() {
        let (formula, want) = line.split_once('\t').unwrap();
        let want: f64 = want.parse().unwrap();
        let got = Expr::parse(formula).unwrap_or_else(|e| panic!("{formula}: {e}")).eval(&host).unwrap();
        lines += 1;
        let name = formula.split('(').next().unwrap();
        let off = if want.is_nan() || got.is_nan() {
            if want.is_nan() && got.is_nan() { 0.0 } else { f64::INFINITY }
        } else {
            let size = if waves(name) && want.abs() < 1.0 && (got - want).abs() < 1e-14 { 1.0 } else { want.abs() };
            (got - want).abs() / size.max(f64::MIN_POSITIVE)
        };
        let w = worst.entry(name).or_insert((0.0, formula));
        if off > w.0 {
            *w = (off, formula);
        }
        if off > limit(name) {
            wrong.push(format!("{formula} = {got:e}, reference {want:e}, off by {off:.1e}"));
        }
    }
    for (name, (off, formula)) in &worst {
        println!("{name:24} {off:8.1e}  {formula}");
    }
    println!("{lines} lines");
    let shown = wrong.iter().take(60).map(String::as_str).collect::<Vec<_>>().join("\n");
    assert!(wrong.is_empty(), "{} of {lines} differ:\n{shown}", wrong.len());
    assert!(own.is_some() || lines > 900);
}
