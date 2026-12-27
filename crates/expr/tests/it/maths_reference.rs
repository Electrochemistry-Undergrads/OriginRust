//! The maths functions of T785 against independent numbers: `tools/expr-maths-ref.py` (Python's decimal module, exact
//! integers and fractions, mpmath with 60 digits). `ARGOS_MATHS_REFERENCE=file` checks another output of that script.

use argos_expr::{Expr, SimpleHost};

#[test]
fn maths_functions_give_the_reference_numbers() {
    let own = std::env::var("ARGOS_MATHS_REFERENCE").ok().map(|p| std::fs::read_to_string(p).unwrap());
    let table = own.as_deref().unwrap_or(include_str!("../fixtures/maths_reference.tsv"));
    let host = SimpleHost::new();
    let (mut lines, mut wrong) = (0, Vec::new());
    let mut worst = std::collections::BTreeMap::<&str, f64>::new();
    for line in table.lines() {
        let (formula, want) = line.split_once('\t').unwrap();
        let want: f64 = want.parse().unwrap();
        let got = Expr::parse(formula).unwrap_or_else(|e| panic!("{formula}: {e}")).eval(&host).unwrap();
        lines += 1;
        let name = formula.split('(').next().unwrap();
        // What is decided in decimal or in whole numbers is the same double; the rest is good to a few units in the
        // last place (a long product of `combine` to about a thousand of them).
        let limit = match name {
            "round" | "prec" | "ceil" | "floor" | "mod" | "mod2" | "rmod" | "rmod2" | "gcd" | "decimal" | "hex2dec"
            | "bin2dec" | "bitand" | "bitor" | "bitxor" | "bitlshift" | "bitrshift" => 0.0,
            "combine" | "combina" | "permut" => 1e-13,
            _ => 2e-15,
        };
        let off = if want.is_nan() || got.is_nan() {
            if want.is_nan() && got.is_nan() { 0.0 } else { f64::INFINITY }
        } else {
            (got - want).abs() / want.abs().max(f64::MIN_POSITIVE)
        };
        let w = worst.entry(name).or_default();
        *w = w.max(off);
        if off > limit {
            wrong.push(format!("{formula} = {got}, reference {want}"));
        }
    }
    println!("{lines} lines, largest relative error per function: {worst:?}");
    assert!(lines > 700);
    let shown = wrong.iter().take(40).map(String::as_str).collect::<Vec<_>>().join("\n");
    assert!(wrong.is_empty(), "{} of {lines} differ:\n{shown}", wrong.len());
}
