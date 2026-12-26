//! CLI fit arguments converted to a shared operation specification.
use crate as argos_ops;
use crate::args::{AlgorithmKind, BandKind, FitArgs, WeightKind};
use crate::fit::FitSpec;

pub fn fit_spec(a: &FitArgs) -> FitSpec {
    FitSpec {
        model: a.model.clone(),
        formula: a.formula.clone(),
        params: a.params.clone(),
        fdf: a.fdf.clone(),
        init: a.init.clone(),
        fix: a.fix.clone(),
        bounds: a.bounds.clone(),
        weight: match a.weight {
            WeightKind::None => argos_ops::fit::WeightKind::None,
            WeightKind::Instrumental => argos_ops::fit::WeightKind::Instrumental,
            WeightKind::Statistical => argos_ops::fit::WeightKind::Statistical,
            WeightKind::Direct => argos_ops::fit::WeightKind::Direct,
        },
        yerr: a.yerr.clone(),
        xerr: a.xerr.clone(),
        regress: a.regress.clone(),
        best_subsets: a.best_subsets,
        compare: a.compare.clone(),
        rank: a.rank.clone(),
        no_scale_errors: a.no_scale_errors,
        covariance_matrix: a.covariance,
        correlation_matrix: a.correlation,
        global: a.global,
        share: a.share.clone(),
        confidence: a.confidence,
        bands: match a.bands {
            BandKind::None => argos_ops::fit::BandKind::None,
            BandKind::Confidence => argos_ops::fit::BandKind::Confidence,
            BandKind::Prediction => argos_ops::fit::BandKind::Prediction,
            BandKind::Both => argos_ops::fit::BandKind::Both,
        },
        level: a.level,
        algorithm: match a.algorithm {
            AlgorithmKind::Lm => argos_ops::fit::AlgorithmKind::Lm,
            AlgorithmKind::Simplex => argos_ops::fit::AlgorithmKind::Simplex,
            AlgorithmKind::Odr => argos_ops::fit::AlgorithmKind::Odr,
        },
        max_iterations: a.max_iterations,
        tolerance: a.tolerance,
        no_auto_init: a.no_auto_init,
        rout: a.rout,
        find_x: (!a.find_x.is_empty()).then(|| a.find_x.clone()),
        find_y: (!a.find_y.is_empty()).then(|| a.find_y.clone()),
        find_x_columns: a.find_x_columns,
        find_limits: a.find_ci,
        residuals: a.residual.spec(),
        y: a.y.clone(),
        book: a.book.clone(),
        sheet: a.sheet.clone(),
        rows: a.rows.clone(),
        x_range: a.x_range.clone(),
        z: a.z.clone(),
        x: a.x.clone(),
    }
}
