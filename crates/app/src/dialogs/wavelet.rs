//! Options of Signal Processing > Wavelet > Decompose, Reconstruction, Denoise and Smooth, for the
//! shared analysis window in `analysis.rs`. The fields follow the X-Function windows of Origin
//! `dwt`, `idwt`, `wtdenoise` and `wtsmooth` (spec `docs/spec/analysis-tools.md` 19.7): Wavelet Type,
//! Extension Mode ("Boundary" in Reconstruction), Threshold Type, Thresholding Level, Threshold of
//! every Level (%) and Cutoff (%).

use argos_core::analysis::{
    CwtSpec, CwtWavelet, MultiScaleSpec, Tool, Wavelet, WaveletDecomposeSpec, WaveletDenoiseSpec, WaveletExtension,
    WaveletReconstructSpec, WaveletSmoothSpec, WaveletThresholdKind,
};
use argos_core::cwt_outputs::CwtOutputs;
use argos_core::ids::ColumnId;
use eframe::egui::{self, DragValue};

/// The most levels the Thresholding Level box offers (Origin: 1 to 7).
const MAX_LEVEL: usize = 7;

/// The most levels the Multi-Scale DWT box offers (the sheet grows by two columns a level).
const MAX_MULTISCALE_LEVEL: usize = 10;

/// The options of the four tools; the window uses the one of its kind.
#[derive(Debug, Clone, Copy)]
pub struct WaveletOptions {
    pub decompose: WaveletDecomposeSpec,
    pub multiscale: MultiScaleSpec,
    /// Wavelet and boundary of Reconstruction; the detail column comes from the window.
    pub reconstruct: (Wavelet, WaveletExtension),
    pub denoise: WaveletDenoiseSpec,
    pub smooth: WaveletSmoothSpec,
    /// Mother wavelet and its wave number or order for Continuous Wavelet; the scale column comes from the window.
    pub cwt: (CwtWavelet, f64),
    /// Use Pseudo-Frequency and Coefficient Matrix of Continuous Wavelet (`cwt_outputs.rs`).
    pub cwt_outputs: CwtOutputs,
}

impl Default for WaveletOptions {
    fn default() -> Self {
        WaveletOptions {
            decompose: WaveletDecomposeSpec::default(),
            multiscale: MultiScaleSpec::default(),
            reconstruct: (Wavelet::Haar, WaveletExtension::Periodic),
            denoise: WaveletDenoiseSpec::default(),
            smooth: WaveletSmoothSpec::default(),
            cwt: (CwtWavelet::Morlet, 5.0),
            cwt_outputs: CwtOutputs::default(),
        }
    }
}

impl WaveletOptions {
    pub fn decompose_tool(&self) -> Tool {
        Tool::WaveletDecompose(self.decompose)
    }

    pub fn multiscale_tool(&self) -> Tool {
        Tool::WaveletMultiScale(self.multiscale)
    }

    pub fn reconstruct_tool(&self, detail: ColumnId) -> Tool {
        Tool::WaveletReconstruct(WaveletReconstructSpec {
            detail,
            wavelet: self.reconstruct.0,
            extension: self.reconstruct.1,
        })
    }

    pub fn denoise_tool(&self) -> Tool {
        Tool::WaveletDenoise(self.denoise)
    }

    pub fn smooth_tool(&self) -> Tool {
        Tool::WaveletSmooth(self.smooth)
    }

    pub fn cwt_tool(&self, scales: ColumnId) -> Tool {
        Tool::ContinuousWavelet(CwtSpec { scales, wavelet: self.cwt.0, param: self.cwt.1, outputs: self.cwt_outputs })
    }
}

fn wavelet_combo(ui: &mut egui::Ui, id: &str, label: &str, w: &mut Wavelet) {
    ui.horizontal(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt(id).selected_text(w.name()).show_ui(ui, |ui| {
            for c in Wavelet::all() {
                ui.selectable_value(w, c, c.name());
            }
        });
    });
}

fn extension_combo(ui: &mut egui::Ui, id: &str, label: &str, e: &mut WaveletExtension) {
    ui.horizontal(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt(id).selected_text(e.label()).show_ui(ui, |ui| {
            for c in [WaveletExtension::Periodic, WaveletExtension::ZeroPadded] {
                ui.selectable_value(e, c, c.label());
            }
        });
    });
}

fn percent_row(ui: &mut egui::Ui, label: &str, v: &mut f64) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::Slider::new(v, 0.0..=100.0).integer());
    });
}

pub fn decompose_options(ui: &mut egui::Ui, spec: &mut WaveletDecomposeSpec) {
    wavelet_combo(ui, "wt_decompose_type", "Wavelet Type && Order", &mut spec.wavelet);
    extension_combo(ui, "wt_decompose_ext", "Extension Mode", &mut spec.extension);
    ui.weak(
        "One level. A periodic transform needs an even number of points; zero-padded gives (n + L - 1) / 2 values.",
    );
}

/// Multi-Scale DWT: Wavelet Type, Extension Mode and Decomposition Level (Origin's `mdwt` box, 19.9).
pub fn multiscale_options(ui: &mut egui::Ui, spec: &mut MultiScaleSpec) {
    wavelet_combo(ui, "wt_mdwt_type", "Wavelet Type", &mut spec.wavelet);
    extension_combo(ui, "wt_mdwt_ext", "Extension Mode", &mut spec.extension);
    ui.horizontal(|ui| {
        ui.label("Decomposition Level");
        ui.add(DragValue::new(&mut spec.level).range(1..=MAX_MULTISCALE_LEVEL));
    });
    ui.weak(
        "Each level transforms the approximation of the level before. The sheet has the last approximation (CA) and \
         the details from the coarsest to the finest (CD). Missing values count as 0, as in Decompose. A level above \
         the limit of the signal is refused with the limit: periodic, how often its length halves evenly; zero-padded, \
         until one point is left. Origin's Multiple Coeff Data option is not available.",
    );
}

pub fn reconstruct_options(ui: &mut egui::Ui, (wavelet, extension): &mut (Wavelet, WaveletExtension)) {
    wavelet_combo(ui, "wt_reconstruct_type", "Wavelet Type", wavelet);
    extension_combo(ui, "wt_reconstruct_ext", "Boundary", extension);
}

pub fn denoise_options(ui: &mut egui::Ui, spec: &mut WaveletDenoiseSpec) {
    wavelet_combo(ui, "wt_denoise_type", "Wavelet Type", &mut spec.wavelet);
    extension_combo(ui, "wt_denoise_ext", "Extension Mode", &mut spec.extension);
    ui.horizontal(|ui| {
        ui.label("Threshold Type");
        egui::ComboBox::from_id_salt("wt_denoise_thrt")
            .selected_text(match spec.threshold {
                WaveletThresholdKind::Custom => "custom",
                WaveletThresholdKind::SqtwoLog => "sqtwolog",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut spec.threshold, WaveletThresholdKind::Custom, "custom");
                ui.selectable_value(&mut spec.threshold, WaveletThresholdKind::SqtwoLog, "sqtwolog");
            });
    });
    ui.horizontal(|ui| {
        ui.label("Thresholding Level");
        ui.add(DragValue::new(&mut spec.level).range(1..=MAX_LEVEL));
    });
    ui.add_enabled_ui(spec.threshold == WaveletThresholdKind::Custom, |ui| {
        percent_row(ui, "Threshold of every Level (%)", &mut spec.percent);
    });
    ui.weak(
        "Hard threshold of the detail coefficients. A level needs a signal of 2^(level+1) points periodic, 2^level \
         zero-padded. sqtwolog computes its threshold from the number of detail coefficients and ignores the percentage. \
         Periodic denoising pads to a multiple of 128 points and returns the original length.",
    );
}

pub fn smooth_options(ui: &mut egui::Ui, spec: &mut WaveletSmoothSpec) {
    wavelet_combo(ui, "wt_smooth_type", "Wavelet Type", &mut spec.wavelet);
    extension_combo(ui, "wt_smooth_ext", "Extension Mode", &mut spec.extension);
    percent_row(ui, "Cutoff (%)", &mut spec.cutoff);
    ui.weak(
        "Zeros the last cutoff % of the detail coefficients, finest level first. Periodic smoothing pads to a \
         multiple of 128 points and returns the original length. The Zero-padded mode can differ from Origin.",
    );
}

/// Continuous Wavelet: Wavelet Type (Morlet, DGauss, MexHat) and Wave Number (Morlet 5 to 20, DGauss order 1 to
/// 8; Origin's box is an editable list that starts at 5). The scale column is chosen above.
pub fn cwt_options(ui: &mut egui::Ui, (wavelet, param): &mut (CwtWavelet, f64), outputs: &mut CwtOutputs) {
    ui.horizontal(|ui| {
        ui.label("Wavelet Type");
        egui::ComboBox::from_id_salt("cwt_type").selected_text(wavelet.name()).show_ui(ui, |ui| {
            for c in CwtWavelet::ALL {
                ui.selectable_value(wavelet, c, c.name());
            }
        });
    });
    if let Some((lo, hi)) = wavelet.param_range() {
        ui.horizontal(|ui| {
            ui.label(if *wavelet == CwtWavelet::Morlet { "Wave Number" } else { "Order" });
            ui.add(DragValue::new(param).range(f64::from(lo)..=f64::from(hi)).speed(0.1));
        });
    }
    ui.checkbox(&mut outputs.pseudo_frequency, "Use Pseudo-Frequency");
    ui.checkbox(&mut outputs.coefficient_matrix, "Coefficient Matrix");
    ui.weak(
        "One column of coefficients per scale in a new sheet, one row per sample. Scales below 1 are refused and \
         fractional scales count as their integer part, as in Origin. Pseudo-Frequency adds a column to the scale \
         sheet; Coefficient Matrix makes a matrix (rows: scales, columns: samples) and its heat map.",
    );
}
