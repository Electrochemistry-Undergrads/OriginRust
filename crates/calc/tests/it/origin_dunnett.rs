//! Origin 2016 measurements (re-workspace/scratch/stats-origin/m2/dunnett, fixtures.json; spec section 15.1):
//! the Dunnett table of the one-way repeated measures ANOVA and the independent one-way Tukey and Holm tables.
//!
//! Origin's independent One-Way ANOVA has no Dunnett, so Argos's Dunnett is checked on the repeated-measures
//! numbers: Origin ran its Dunnett with the error mean square 0.17136904761904606 on 14 degrees of freedom and 8
//! values per level, which is exactly what `compare_to_control` takes. Tolerances: differences, standard errors,
//! statistics 1e-12 relative (plain arithmetic). Dunnett p-values 1e-5 relative and limits 1e-7 absolute (measured
//! gaps: 1.3e-6 relative and 3.1e-8 absolute; the two multivariate t integrals differ in the last digits). Tukey p-values 1e-6
//! relative in the mid range (gap 2.3e-7), 1e-3 and 1e-2 in the far tail (Origin 1.4296e-4 and 5.3696e-6, Argos 1.43006e-4
//! and 5.3999e-6). Argos agrees with scipy's studentized range there (scipy sf = 5.399866909283624e-06), so it is Origin's
//! far tail that is less accurate; do not move Argos toward it. The Tukey limits 2e-5 absolute (gap 8.6e-6, the same
//! reason: scipy's critical value 3.5646248 gives 1.663373185 against Origin's 1.663381823). Holm p-values 1e-4 relative.

use argos_calc::{MeansComparison, anova_one_way, compare_to_control};

const A: [f64; 8] = [10.2, 11.5, 9.8, 12.1, 10.7, 11.0, 9.5, 10.9];
const B: [f64; 8] = [12.8, 13.9, 12.1, 14.6, 13.3, 12.7, 13.8, 14.2];
const C: [f64; 8] = [10.9, 11.8, 10.1, 12.4, 11.6, 11.2, 10.5, 12.0];
const MS_ERROR_RM: f64 = 0.17136904761904606;

fn close(got: f64, want: f64, rel: f64, what: &str) {
    assert!((got - want).abs() <= rel * want.abs().max(1e-300), "{what}: got {got:e}, Origin {want:e}");
}

fn mean(x: &[f64]) -> f64 {
    x.iter().sum::<f64>() / x.len() as f64
}

/// (label of the row, diff, |t|, p, lcl, ucl) of every row Origin printed.
type Row = (usize, f64, f64, f64, f64, f64);

fn check_dunnett(control: usize, rows: &[Row]) {
    let levels = [(8, mean(&A)), (8, mean(&B)), (8, mean(&C))];
    let got = compare_to_control(&levels, control, MS_ERROR_RM, 14.0, 0.05);
    assert_eq!(got.len(), rows.len());
    for (g, &(level, diff, stat, p, lcl, ucl)) in got.iter().zip(rows) {
        assert_eq!((g.i, g.j), (control, level), "control skipped, levels in data order, level minus control");
        close(g.diff, diff, 1e-12, "MeanDiff");
        close(g.se, 0.20698372376774343, 1e-12, "SEM");
        close(g.stat.abs(), stat, 1e-12, "|t|");
        assert_eq!(g.stat.signum(), diff.signum());
        close(g.p, p, 1e-5, "Prob");
        assert!((g.lcl - lcl).abs() < 1e-7 && (g.ucl - ucl).abs() < 1e-7, "limits {} {} vs {lcl} {ucl}", g.lcl, g.ucl);
        assert_eq!(g.alpha, 0.05);
        assert!(g.significant);
    }
}

#[test]
fn dunnett_with_control_a_matches_origin() {
    check_dunnett(
        0,
        &[
            (1, 2.712500000000002, 13.104895160953332, 5.850308792965109e-09, 2.2039488140692, 3.221051185930804),
            (2, 0.6000000000000032, 2.8987786531141144, 0.021491818079307112, 0.09144881406920113, 1.1085511859308053),
        ],
    );
}

#[test]
fn dunnett_with_control_b_matches_origin() {
    check_dunnett(
        1,
        &[
            (0, -2.712500000000002, 13.104895160953332, 5.850308792965109e-09, -3.221051185930804, -2.2039488140692),
            (2, -2.112499999999999, 10.206116507839218, 1.412933109401493e-07, -2.621051185930801, -1.6039488140691969),
        ],
    );
}

#[test]
fn dunnett_with_control_c_matches_origin() {
    check_dunnett(
        2,
        &[
            (
                0,
                -0.6000000000000032,
                2.8987786531141144,
                0.021491818079307112,
                -1.1085511859308053,
                -0.09144881406920113,
            ),
            (1, 2.112499999999999, 10.206116507839218, 1.412933109401493e-07, 1.6039488140691969, 2.621051185930801),
        ],
    );
}

/// Independent one-way ANOVA of the same data (Origin run o1): the table of the ANOVA and the Tukey and Holm rows.
#[test]
fn independent_one_way_tukey_and_holm_match_origin() {
    let an = anova_one_way(&[&A, &B, &C]).unwrap();
    close(an.error.mean_sq, 0.6929761904761907, 1e-12, "MSE");
    close(an.f, 23.43574987115615, 1e-12, "F");
    // Origin's order and sign: (B A), (C A), (C B), later level minus earlier level.
    let tukey = an.compare(MeansComparison::Tukey, 0.05);
    let want = [
        (2.7125000000000004, 9.216278369178225, 5.369597519733205e-06, 1.663381823164354, 3.761618176835647, true),
        (0.6000000000000014, 2.0386237867306716, 0.3385770722314926, -0.4491181768356449, 1.6491181768356478, false),
        (-2.112499999999999, 7.177654582447554, 0.00014296086610077197, -3.1616181768356455, -1.0633818231643526, true),
    ];
    assert_eq!(tukey.len(), 3);
    let p_tol = [1e-2, 1e-6, 1e-3];
    for ((g, (diff, q, p, lcl, ucl, sig)), tol) in tukey.iter().zip(want).zip(p_tol) {
        close(g.diff, diff, 1e-12, "Tukey MeanDiff");
        close(g.se, 0.4162259574066083, 1e-12, "Tukey SEM");
        close(g.stat, q, 1e-12, "q");
        close(g.p, p, tol, "Tukey Prob");
        assert!((g.lcl - lcl).abs() < 2e-5 && (g.ucl - ucl).abs() < 2e-5, "Tukey limits {} {}", g.lcl, g.ucl);
        assert_eq!((g.alpha, g.significant), (0.05, sig));
    }
    assert_eq!(
        [(tukey[0].i, tukey[0].j), (tukey[1].i, tukey[1].j), (tukey[2].i, tukey[2].j)],
        [(0, 1), (0, 2), (1, 2)]
    );
    // Holm: sorted by p, signed t, level alpha / (m - rank + 1).
    let holm = an.compare(MeansComparison::HolmBonferroni, 0.05);
    let want = [
        ((0, 1), 2.7125000000000004, 6.516892932148818, 1.863491685945366e-06, 0.05 / 3.0, true),
        ((1, 2), -2.112499999999999, -5.075368228263362, 5.017639962362629e-05, 0.025, true),
        ((0, 2), 0.6000000000000014, 1.441524703885456, 0.16418359678714534, 0.05, false),
    ];
    for (g, (pair, diff, t, p, alpha, sig)) in holm.iter().zip(want) {
        assert_eq!((g.i, g.j), pair);
        close(g.diff, diff, 1e-12, "Holm MeanDiff");
        close(g.stat, t, 1e-12, "t");
        close(g.p, p, 1e-4, "Holm Prob");
        close(g.alpha, alpha, 1e-12, "Holm Alpha");
        assert_eq!(g.significant, sig);
    }
}
