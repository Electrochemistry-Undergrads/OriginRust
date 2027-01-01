//! ADF and KPSS statistics against numpy, made by `tools/stationarity-ref.py` (T372; none of these numbers come from
//! Origin). Tolerance 1e-9 relative; lag choices and p-values exact to 1e-12.

#[path = "../fixtures/stationarity_reference.rs"]
mod fixtures;

use argos_calc::stationarity::{AdfTerms, KpssNull, adf, kpss, pp};

#[test]
fn adf_and_kpss_match_numpy() {
    for (name, y, adfs, kpsses) in fixtures::CASES {
        for (terms, lags, stat, used, nobs) in *adfs {
            let t = match *terms {
                "c" => AdfTerms::Constant,
                "ct" => AdfTerms::Trend,
                _ => AdfTerms::None,
            };
            let a = adf(y, t, *lags).unwrap();
            let what = format!("{name} ADF {terms} {lags:?}");
            assert_eq!((a.lags, a.nobs), (*used, *nobs), "{what}");
            assert!((a.statistic - stat).abs() <= 1e-9 * stat.abs().max(1.0), "{what}: {} vs {stat}", a.statistic);
        }
        for (null, lags, stat, used, p) in *kpsses {
            let h = if *null == "c" { KpssNull::Level } else { KpssNull::Trend };
            let k = kpss(y, h, *lags).unwrap();
            let what = format!("{name} KPSS {null} {lags:?}");
            assert_eq!(k.lags, *used, "{what}");
            assert!((k.statistic - stat).abs() <= 1e-9 * stat.abs().max(1.0), "{what}: {} vs {stat}", k.statistic);
            assert!((k.p - p).abs() < 1e-12, "{what}: p {} vs {p}", k.p);
        }
    }
}

#[test]
fn phillips_perron_matches_numpy() {
    // The Z(t) and Z(rho) of tools/stationarity-ref.py: the regression without lagged differences, the Newey-West
    // long-run variance with the lags given (None: the default of the test), and the corrections of the formulas.
    // The values of PP_CASES were also checked, all 36 rows, against arch 9.0.0's `PhillipsPerron` (test_type "tau"
    // for Z(t) and "rho" for Z(rho), trend "c", "ct" and "n", the same lags): they agree to about 1e-13.
    for (name, rows) in fixtures::PP_CASES {
        let y = fixtures::CASES.iter().find(|c| c.0 == *name).expect("the series of a PP case").1;
        for (terms, lags, zt, zrho, used, nobs) in *rows {
            let t = match *terms {
                "c" => AdfTerms::Constant,
                "ct" => AdfTerms::Trend,
                _ => AdfTerms::None,
            };
            let r = pp(y, t, *lags).unwrap();
            let what = format!("{name} PP {terms} {lags:?}");
            assert_eq!((r.lags, r.nobs), (*used, *nobs), "{what}");
            assert!((r.statistic - zt).abs() <= 1e-9 * zt.abs().max(1.0), "{what}: {} vs {zt}", r.statistic);
            assert!(
                (r.rho_statistic - zrho).abs() <= 1e-9 * zrho.abs().max(1.0),
                "{what}: {} vs {zrho}",
                r.rho_statistic
            );
        }
    }
}
