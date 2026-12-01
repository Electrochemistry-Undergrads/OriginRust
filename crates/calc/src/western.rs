//! Western blot band quantification (Origin 2027's assay apps, "analyze Western blot experiments"; not in Origin
//! 2016, so nothing here is measured in Origin; `docs/spec/statistics.md` section 54).
//!
//! Each lane has a group, a target band intensity and a loading-control band intensity (densitometry volumes, such
//! as those of an image tool). With a background `b` subtracted from both bands, the lane's **normalized ratio** is
//! `(target - b) / (loading - b)`, and its **fold change** is that ratio over the control group's mean ratio, so the
//! control's mean fold change is 1. Per group: the mean and sample SD of the ratio and of the fold change, the
//! standard error of the mean fold change (`SD / sqrt(n)`), its t interval with `n - 1` degrees of freedom and
//! Welch's two-sided t test of the group's fold changes against the control's.
//!
//! Checked against numpy and scipy (`tools/western-ref.py`) in the tests below.

use statrs::distribution::{ContinuousCDF, StudentsT};

/// One group's result.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupResult {
    pub n: usize,
    pub mean_ratio: f64,
    pub sd_ratio: f64,
    pub mean_fold: f64,
    pub sd_fold: f64,
    pub sem_fold: f64,
    pub fold_low: f64,
    pub fold_high: f64,
    /// Welch's two-sided test against the control (NaN for the control itself).
    pub p: f64,
}

/// One lane used: its group, normalized ratio and fold change.
#[derive(Debug, Clone, PartialEq)]
pub struct Lane {
    pub group: String,
    pub ratio: f64,
    pub fold: f64,
}

/// The quantification: the lanes used (in row order) and the groups (in order of first appearance).
#[derive(Debug, Clone, PartialEq)]
pub struct Western {
    pub lanes: Vec<Lane>,
    pub groups: Vec<(String, GroupResult)>,
}

/// Why the quantification failed.
#[derive(Debug, Clone, PartialEq)]
pub enum WesternError {
    Ragged,
    NoControl,
    TooFewLanes(String),
    /// A lane (0-based among the rows given) whose loading band is not above the background.
    NoLoading(usize),
    ControlNotPositive,
    BadLevel,
}

impl std::fmt::Display for WesternError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WesternError::Ragged => f.write_str("the groups, target and loading-control bands differ in length"),
            WesternError::NoControl => f.write_str("no lane belongs to the control group"),
            WesternError::TooFewLanes(g) => write!(f, "group {g} needs at least two lanes"),
            WesternError::NoLoading(i) => {
                write!(f, "lane {} has a loading-control band at or below the background", i + 1)
            }
            WesternError::ControlNotPositive => {
                f.write_str("the control group's mean normalized ratio is not positive")
            }
            WesternError::BadLevel => f.write_str("the confidence level must lie between 0 and 1"),
        }
    }
}

impl std::error::Error for WesternError {}

fn mean_sd(v: &[f64]) -> (f64, f64) {
    let n = v.len() as f64;
    let m = v.iter().sum::<f64>() / n;
    let sd = if v.len() > 1 { (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0)).sqrt() } else { f64::NAN };
    (m, sd)
}

/// Quantifies every group against `control`; `groups[i]` is lane i's group. Lanes with a missing band are skipped.
pub fn quantify(
    groups: &[String],
    target: &[f64],
    loading: &[f64],
    background: f64,
    control: &str,
    confidence: f64,
) -> Result<Western, WesternError> {
    if groups.len() != target.len() || groups.len() != loading.len() {
        return Err(WesternError::Ragged);
    }
    if !(confidence > 0.0 && confidence < 1.0) {
        return Err(WesternError::BadLevel);
    }
    let b = if background.is_finite() { background } else { 0.0 };
    let mut lanes: Vec<(String, f64)> = Vec::new();
    for (i, ((g, t), l)) in groups.iter().zip(target).zip(loading).enumerate() {
        if !(t.is_finite() && l.is_finite()) {
            continue;
        }
        if l - b <= 0.0 {
            return Err(WesternError::NoLoading(i));
        }
        lanes.push((g.clone(), (t - b) / (l - b)));
    }
    let mut names: Vec<String> = Vec::new();
    for (g, _) in &lanes {
        if !names.contains(g) {
            names.push(g.clone());
        }
    }
    if !names.iter().any(|n| n == control) {
        return Err(WesternError::NoControl);
    }
    let of = |name: &str| -> Vec<f64> { lanes.iter().filter(|l| l.0 == name).map(|l| l.1).collect() };
    if let Some(n) = names.iter().find(|n| of(n).len() < 2) {
        return Err(WesternError::TooFewLanes(n.clone()));
    }
    let (mc, _) = mean_sd(&of(control));
    if mc.is_nan() || mc <= 0.0 {
        return Err(WesternError::ControlNotPositive);
    }
    let folds = |name: &str| -> Vec<f64> { of(name).iter().map(|r| r / mc).collect() };
    let control_folds = folds(control);
    let (cm, csd) = mean_sd(&control_folds);
    let cn = control_folds.len() as f64;
    let groups = names
        .iter()
        .map(|name| {
            let r = of(name);
            let f = folds(name);
            let n = f.len() as f64;
            let (mr, sr) = mean_sd(&r);
            let (mf, sf) = mean_sd(&f);
            let sem = sf / n.sqrt();
            let (low, high) = match StudentsT::new(0.0, 1.0, n - 1.0) {
                Ok(d) => {
                    let tq = d.inverse_cdf(0.5 + confidence / 2.0);
                    (mf - tq * sem, mf + tq * sem)
                }
                Err(_) => (f64::NAN, f64::NAN),
            };
            let p = if name == control {
                f64::NAN
            } else {
                let (va, vb) = (sf * sf / n, csd * csd / cn);
                let se = (va + vb).sqrt();
                let df = (va + vb).powi(2) / (va * va / (n - 1.0) + vb * vb / (cn - 1.0));
                match StudentsT::new(0.0, 1.0, df) {
                    Ok(d) if se > 0.0 => 2.0 * d.sf(((mf - cm) / se).abs()),
                    _ => f64::NAN,
                }
            };
            (
                name.clone(),
                GroupResult {
                    n: f.len(),
                    mean_ratio: mr,
                    sd_ratio: sr,
                    mean_fold: mf,
                    sd_fold: sf,
                    sem_fold: sem,
                    fold_low: low,
                    fold_high: high,
                    p,
                },
            )
        })
        .collect();
    Ok(Western {
        lanes: lanes.into_iter().map(|(group, ratio)| Lane { group, ratio, fold: ratio / mc }).collect(),
        groups,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-12 * b.abs().max(1.0)
    }

    #[test]
    fn three_groups_match_scipy() {
        // tools/western-ref.py: three groups, background 100.
        let g: Vec<String> = ["ctrl", "ctrl", "ctrl", "drug", "drug", "drug", "drug", "dose2", "dose2", "dose2"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let target = [1200.0, 1350.0, 1100.0, 2600.0, 2900.0, 2400.0, 2750.0, 800.0, 950.0, 700.0];
        let loading = [5000.0, 5200.0, 4800.0, 5100.0, 4900.0, 5000.0, 5300.0, 5000.0, 5100.0, 4950.0];
        let w = quantify(&g, &target, &loading, 100.0, "ctrl", 0.95).unwrap();
        let names: Vec<&str> = w.groups.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["ctrl", "drug", "dose2"]);
        let c = &w.groups[0].1;
        assert!(close(c.mean_ratio, 0.227451264193621) && close(c.sd_ratio, 0.0163682191650878));
        assert!(
            close(c.mean_fold, 1.0) && close(c.sd_fold, 0.0719636323988693) && close(c.sem_fold, 0.0415482225373505)
        );
        assert!(close(c.fold_low, 0.821232426883431) && close(c.fold_high, 1.17876757311657) && c.p.is_nan());
        let d = &w.groups[1].1;
        assert_eq!(d.n, 4);
        assert!(close(d.mean_ratio, 0.51558411826269) && close(d.mean_fold, 2.26678941570442), "{d:?}");
        assert!(close(d.sd_fold, 0.21241204814456) && close(d.sem_fold, 0.10620602407228));
        assert!(close(d.fold_low, 1.92879444679672) && close(d.fold_high, 2.60478438461212));
        assert!((d.p - 0.000456504969967942).abs() < 1e-10, "{}", d.p);
        let e = &w.groups[2].1;
        assert!(close(e.mean_fold, 0.639797840665761) && close(e.fold_low, 0.385769778047637));
        assert!((e.p - 0.00995796821593658).abs() < 1e-10, "{}", e.p);
        assert!(close(w.lanes[3].fold, 2.19827311917848) && close(w.lanes[9].fold, 0.543902627425604));
        assert_eq!(w.lanes.len(), 10);
    }

    #[test]
    fn bad_input_is_refused_and_missing_bands_are_skipped() {
        let g: Vec<String> = ["c", "c", "t", "t", "t"].iter().map(|s| s.to_string()).collect();
        let w = quantify(&g, &[1.0, 2.0, 4.0, f64::NAN, 6.0], &[1.0, 1.0, 1.0, 1.0, 1.0], 0.0, "c", 0.95).unwrap();
        assert_eq!(w.lanes.len(), 4, "the lane without a target band is left out");
        assert!(close(w.groups[1].1.mean_fold, 5.0 / 1.5));
        assert_eq!(quantify(&g, &[1.0], &[1.0; 5], 0.0, "c", 0.95), Err(WesternError::Ragged));
        assert_eq!(quantify(&g, &[1.0; 5], &[1.0; 5], 0.0, "x", 0.95), Err(WesternError::NoControl));
        assert_eq!(
            quantify(&g, &[1.0; 5], &[1.0, 1.0, 1.0, 0.5, 1.0], 0.5, "c", 0.95),
            Err(WesternError::NoLoading(3))
        );
        assert_eq!(quantify(&g[1..], &[1.0; 4], &[1.0; 4], 0.0, "c", 0.95), Err(WesternError::TooFewLanes("c".into())));
        assert_eq!(quantify(&g, &[0.0; 5], &[1.0; 5], 0.0, "c", 0.95), Err(WesternError::ControlNotPositive));
        assert_eq!(quantify(&g, &[1.0; 5], &[1.0; 5], 0.0, "c", 1.0), Err(WesternError::BadLevel));
    }
}
