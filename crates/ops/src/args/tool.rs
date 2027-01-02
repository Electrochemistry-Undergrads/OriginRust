//! The options of each `argos analyze` tool: one struct for each variant of [`AnalyzeTool`](super::AnalyzeTool), whose
//! comment there is the tool's help text.
//!
//! They are structs of their own, not fields of the enum, because clap derives one function for a whole enum: with all
//! the options in it that function alone took over a minute to compile (docs/perf/README.md). `group(skip)` keeps clap from
//! adding an argument group for each struct, which nothing asks for.

use super::*;

#[derive(Args, Debug)]
#[group(skip)]
pub struct CvCharge {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Scan rate in potential units per second (V/s for a potential in V).
    #[arg(long)]
    pub scan_rate: f64,
    /// Subtract the straight line through each sweep's first and last point first.
    #[arg(long)]
    pub baseline: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Integrate {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Subtract the straight line through the first and last point of the row range first.
    #[arg(long)]
    pub baseline: bool,
    /// Integrate the absolute value of the curve instead of the signed curve.
    #[arg(long)]
    pub absolute: bool,
    /// Do not add a column with the running integral.
    #[arg(long)]
    pub no_cumulative: bool,
    /// Integrate several X intervals at once, for example 0.2:0.5,0.6:0.9 (write negative
    /// limits as --ranges=-0.5:0.1,0.2:0.4). One result row per interval and column, with
    /// the signed and the absolute area, peak position and height and the half-height width.
    /// Each interval is the first unbroken run of rows inside it; for the return sweep of a
    /// cyclic voltammogram use --row-ranges. The baseline option applies to each interval.
    #[arg(long, value_delimiter = ',', value_name = "FROM:TO,...", allow_hyphen_values = true)]
    pub ranges: Vec<String>,
    /// Like --ranges, but worksheet rows counted from 1, for example 1:200,201:400 (the
    /// charge of each cycle).
    #[arg(long, value_delimiter = ',', value_name = "FROM:TO,...")]
    pub row_ranges: Vec<String>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct SubtractRef {
    #[command(flatten)]
    pub target: TargetArgs,
    #[command(flatten)]
    pub operand: OperandArgs,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Math {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, value_enum, default_value_t = MathKind::Subtract)]
    pub op: MathKind,
    #[command(flatten)]
    pub operand: OperandArgs,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct ColumnMath {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, value_enum, default_value_t = MathKind::Add)]
    pub op: MathKind,
    #[command(flatten)]
    pub operand: OperandArgs,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Convolution {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The response column (short or long name).
    #[arg(long)]
    pub response: String,
    #[arg(long)]
    pub circular: bool,
    /// Divide the response by its Euclidean norm first.
    #[arg(long)]
    pub normalize: bool,
    /// Sampling interval of the result.
    #[arg(long)]
    pub interval: Option<f64>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Deconvolution {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The response column (short or long name), not longer than the signal.
    #[arg(long)]
    pub response: String,
    /// Divide the response by its Euclidean norm first.
    #[arg(long)]
    pub normalize: bool,
    /// Circular deconvolution (the FFT over the signal's points) instead of the default linear one.
    #[arg(long)]
    pub circular: bool,
    /// Sampling interval of the result.
    #[arg(long)]
    pub interval: Option<f64>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Stft {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Sampling interval; by default the X step of the column (1 without an X column).
    #[arg(long)]
    pub interval: Option<f64>,
    #[arg(long, value_enum, default_value_t = FftWindowArg::Hanning)]
    pub window: FftWindowArg,
    /// Points in each segment (Origin's default 256).
    #[arg(long, default_value_t = 256)]
    pub window_len: usize,
    /// Points of each transform (at least the window length; zeros are padded).
    #[arg(long, default_value_t = 256)]
    pub fft_len: usize,
    /// Points shared by neighbouring segments.
    #[arg(long, default_value_t = 128)]
    pub overlap: usize,
    /// Amplitude in dB by default, as Origin.
    #[arg(long, value_enum, default_value_t = StftOutputArg::Db)]
    pub output: StftOutputArg,
    /// Also write a matrix book (rows the frequencies, columns the segments) and its heat map.
    #[arg(long)]
    pub matrix: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct SignalCorrelation {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The second signal (may be the same column for an autocorrelation).
    #[arg(long = "with")]
    pub other: String,
    #[arg(long)]
    pub circular: bool,
    /// Divide by the square root of the product of the two sums of squares.
    #[arg(long)]
    pub normalize: bool,
    /// Lag step of the result.
    #[arg(long, default_value_t = 1.0)]
    pub interval: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Fft {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The column with the imaginary part of the signal (without it the signal is real). A complex signal gives a
    /// two-sided spectrum.
    #[arg(long)]
    pub imaginary: Option<String>,
    /// Sampling interval; by default the X step of the column (1 without an X column).
    #[arg(long)]
    pub interval: Option<f64>,
    #[arg(long, value_enum, default_value_t = FftWindowArg::Rectangle)]
    pub window: FftWindowArg,
    #[arg(long, value_enum, default_value_t = FftCorrectionArg::Amplitude)]
    pub correction: FftCorrectionArg,
    /// Divide the real and imaginary parts and the magnitude by the number of points.
    #[arg(long)]
    pub normalize: bool,
    /// All frequencies instead of 0 to the Nyquist frequency.
    #[arg(long)]
    pub two_sided: bool,
    /// Insist on 0 to the Nyquist frequency (the default for a real signal): refused for a complex one.
    #[arg(long, conflicts_with = "two_sided")]
    pub one_sided: bool,
    /// Two-sided: keep the FFT order instead of putting zero in the middle.
    #[arg(long)]
    pub no_shift: bool,
    #[arg(long)]
    pub no_unwrap: bool,
    /// The +1 sign convention of the exponent.
    #[arg(long)]
    pub science: bool,
    #[arg(long, value_enum, default_value_t = FftPowerArg::Msa)]
    pub power: FftPowerArg,
    /// Make these graphs of each result, comma-separated.
    #[arg(long, value_enum, value_delimiter = ',', value_name = "KINDS")]
    pub graphs: Vec<FftGraphArg>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Ifft {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The column with the imaginary part (0 without).
    #[arg(long)]
    pub imaginary: Option<String>,
    /// Sampling interval of the spectrum; by default the X step of the column.
    #[arg(long)]
    pub interval: Option<f64>,
    /// The input is in FFT order (zero frequency first), not shifted.
    #[arg(long)]
    pub no_shift: bool,
    #[arg(long)]
    pub no_unwrap: bool,
    /// The +1 sign convention of the forward transform.
    #[arg(long)]
    pub science: bool,
    /// Multiply the rows of the spectrum by this window before the transform; with --undo-window the window that
    /// the FFT used.
    #[arg(long, value_enum, default_value_t = FftWindowArg::Rectangle)]
    pub window: FftWindowArg,
    #[arg(long, value_enum, default_value_t = FftCorrectionArg::Amplitude)]
    pub correction: FftCorrectionArg,
    /// Divide the result by the window and correction of the FFT, to get the original signal back. Rows where the
    /// window is 0 (the ends of Bartlett, Hanning and Blackman) are lost and stay missing.
    #[arg(long)]
    pub undo_window: bool,
    /// Make these graphs of each result, comma-separated: amplitude-phase, real, imaginary, amplitude or phase.
    #[arg(long, value_enum, value_delimiter = ',', value_name = "KINDS")]
    pub graphs: Vec<FftGraphArg>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct FftFilter {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long = "type", value_enum, default_value_t = FftFilterArg::LowPass)]
    pub kind: FftFilterArg,
    /// Low and high pass.
    #[arg(long)]
    pub cutoff: Option<f64>,
    /// Band pass and block: the lower and upper cutoff.
    #[arg(long)]
    pub freq1: Option<f64>,
    #[arg(long)]
    pub freq2: Option<f64>,
    /// Threshold filter: the smallest magnitude kept.
    #[arg(long)]
    pub threshold: Option<f64>,
    /// Parabolic low pass: pass and stop frequencies.
    #[arg(long)]
    pub pass: Option<f64>,
    #[arg(long)]
    pub stop: Option<f64>,
    /// High pass, band pass and block: remove the zero frequency (the mean) too.
    #[arg(long)]
    pub no_offset: bool,
    /// Sampling interval; by default the X step of the column.
    #[arg(long)]
    pub interval: Option<f64>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct IirFilter {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long = "type", value_enum, default_value_t = FilterTypeArg::LowPass)]
    pub kind: FilterTypeArg,
    #[arg(long, value_enum, default_value_t = IirMethodArg::Butterworth)]
    pub method: IirMethodArg,
    /// Filter order: the number of poles, so an even number for band pass and band stop.
    #[arg(long, default_value_t = 10)]
    pub order: usize,
    /// The smallest order that meets the pass and stop frequencies (`--order` is ignored).
    #[arg(long)]
    pub minimum: bool,
    #[arg(long, value_enum, default_value_t = FreqUnitArg::Hz)]
    pub unit: FreqUnitArg,
    /// Sample frequency in Hz; by default 1 / the X step of the column.
    #[arg(long)]
    pub fs: Option<f64>,
    /// Cutoff frequency (low and high pass) or the first cutoff (band pass and band stop). Butterworth: the
    /// -3 dB point; Chebyshev I and elliptic: the passband edge (gain down by --ripple); Chebyshev II: the
    /// stopband edge (gain down by --attenuation).
    #[arg(long)]
    pub cutoff: Option<f64>,
    /// The second cutoff of band pass and band stop.
    #[arg(long)]
    pub cutoff2: Option<f64>,
    /// Minimum order: pass and stop frequencies (the first of two for the band responses).
    #[arg(long)]
    pub pass: Option<f64>,
    #[arg(long)]
    pub pass2: Option<f64>,
    #[arg(long)]
    pub stop: Option<f64>,
    #[arg(long)]
    pub stop2: Option<f64>,
    /// Passband ripple in dB (Chebyshev I, elliptic, minimum order).
    #[arg(long, default_value_t = 1.0)]
    pub ripple: f64,
    /// Stopband attenuation in dB (Chebyshev II, elliptic, minimum order).
    #[arg(long, default_value_t = 80.0)]
    pub attenuation: f64,
    /// Filter forward and backward: zero phase.
    #[arg(long)]
    pub forward_backward: bool,
    /// Write the second-order sections (b0, b1, b2, a0, a1, a2) and the gain to a sheet SOS Matrix.
    #[arg(long)]
    pub sos: bool,
    /// Write the zeros, the poles and the gain to a sheet ZPK.
    #[arg(long)]
    pub zpk: bool,
    /// Write the state-space form, one block matrix [A B; C D], to a sheet State Space.
    #[arg(long)]
    pub state_space: bool,
    /// Write the numerator and the denominator to a sheet Coefficients.
    #[arg(long)]
    pub coefficients: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct IirApply {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The filter's columns: b0,b1,b2,a0,a1,a2 and, if it has one, the gain; with --coefficients the numerator
    /// and the denominator. By default the first 7 (or 6) columns of the filter's sheet, or the first 2.
    #[arg(long, value_delimiter = ',')]
    pub filter: Vec<String>,
    /// Take the filter from this data file or project.
    #[arg(long)]
    pub filter_file: Option<PathBuf>,
    #[arg(long)]
    pub filter_book: Option<String>,
    #[arg(long)]
    pub filter_sheet: Option<String>,
    /// The columns are the numerator and the denominator, not an SOS matrix.
    #[arg(long)]
    pub coefficients: bool,
    /// Filter forward and backward: zero phase.
    #[arg(long)]
    pub forward_backward: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct FirFilter {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long = "type", value_enum, default_value_t = FilterTypeArg::LowPass)]
    pub kind: FilterTypeArg,
    #[arg(long, value_enum, default_value_t = FirMethodArg::Window)]
    pub method: FirMethodArg,
    /// Filter order (one less than the number of coefficients); high pass and band stop need an even one.
    #[arg(long, default_value_t = 20)]
    pub order: usize,
    /// Window method: the order from the Kaiser formula for the pass and stop frequencies.
    #[arg(long)]
    pub minimum: bool,
    #[arg(long, value_enum, default_value_t = FirWindowArg::Hamming)]
    pub window: FirWindowArg,
    /// Parameter of the Chebyshev, Gaussian, Kaiser, Taylor and Tukey windows.
    #[arg(long)]
    pub window_param: Option<f64>,
    /// Do not scale the passband centre to gain 1.
    #[arg(long)]
    pub no_scale: bool,
    #[arg(long, value_enum, default_value_t = FreqUnitArg::Hz)]
    pub unit: FreqUnitArg,
    /// Sample frequency in Hz; by default 1 / the X step of the column.
    #[arg(long)]
    pub fs: Option<f64>,
    #[arg(long)]
    pub cutoff: Option<f64>,
    #[arg(long)]
    pub cutoff2: Option<f64>,
    #[arg(long)]
    pub pass: Option<f64>,
    #[arg(long)]
    pub pass2: Option<f64>,
    #[arg(long)]
    pub stop: Option<f64>,
    #[arg(long)]
    pub stop2: Option<f64>,
    /// Least Squares weights of the passbands and the stopbands.
    #[arg(long, default_value_t = 1.0)]
    pub pass_weight: f64,
    #[arg(long, default_value_t = 1.0)]
    pub stop_weight: f64,
    /// Unit of `--ripple` and `--attenuation` (minimum order).
    #[arg(long, value_enum, default_value_t = MagnitudeUnitArg::Db)]
    pub magnitude_unit: MagnitudeUnitArg,
    #[arg(long, default_value_t = 1.0)]
    pub ripple: f64,
    #[arg(long, default_value_t = 60.0)]
    pub attenuation: f64,
    /// Filter forward and backward: zero phase.
    #[arg(long)]
    pub forward_backward: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Envelope {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long = "type", value_enum, default_value_t = EnvelopeArg::Upper)]
    pub kind: EnvelopeArg,
    /// Points on each side of an extreme point (cut to a whole number, at least 1).
    #[arg(long, default_value_t = 2.0)]
    pub npts: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Coherence {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The second signal (may be the same column).
    #[arg(long = "with")]
    pub other: String,
    /// FFT length: each segment is zero padded to it.
    #[arg(long, default_value_t = 256)]
    pub fft_len: usize,
    /// Segment length, at most the FFT length.
    #[arg(long, default_value_t = 256)]
    pub win_len: usize,
    /// Points shared by neighbouring segments, less than the window length.
    #[arg(long, default_value_t = 128)]
    pub overlap: usize,
    #[arg(long, value_enum, default_value_t = CoherenceWindowArg::Rectangle)]
    pub window: CoherenceWindowArg,
    /// Gaussian window: the reciprocal of the standard deviation.
    #[arg(long, default_value_t = 0.0)]
    pub alpha: f64,
    /// Kaiser window: the beta parameter.
    #[arg(long, default_value_t = 0.0)]
    pub beta: f64,
    /// Sampling interval (Origin: 1 unless given, not taken from the X column).
    #[arg(long, default_value_t = 1.0)]
    pub interval: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Decimate {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Keep every n-th point.
    #[arg(long, short = 'd', default_value_t = 2)]
    pub factor: usize,
    #[arg(long, value_enum, default_value_t = DecimateFilterArg::None)]
    pub filter: DecimateFilterArg,
    /// FIR filter: half width of the smoothing, 8 to 60.
    #[arg(long, default_value_t = 30)]
    pub order: usize,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct WaveletDecompose {
    #[command(flatten)]
    pub target: TargetArgs,
    /// haar, db2..db10, b11, b13, b15, b22, b24, b26, b28, b31, b33, b35, b37.
    #[arg(long, default_value = "haar")]
    pub wavelet: String,
    #[arg(long, value_enum, default_value_t = WaveletExtArg::Periodic)]
    pub ext: WaveletExtArg,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct WaveletMultiScale {
    #[command(flatten)]
    pub target: TargetArgs,
    /// haar, db2..db10, b11, b13, b15, b22, b24, b26, b28, b31, b33, b35, b37.
    #[arg(long, default_value = "haar")]
    pub wavelet: String,
    #[arg(long, value_enum, default_value_t = WaveletExtArg::Periodic)]
    pub ext: WaveletExtArg,
    /// Number of levels, 1 or more. A level above the limit of the signal is refused with the limit: periodic, how
    /// often its length halves evenly; zero-padded, until one point is left. Missing values count as 0.
    #[arg(long, default_value_t = 1)]
    pub level: usize,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct WaveletReconstruct {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The column of detail coefficients.
    #[arg(long = "with")]
    pub detail: String,
    #[arg(long, default_value = "haar")]
    pub wavelet: String,
    #[arg(long, value_enum, default_value_t = WaveletExtArg::Periodic)]
    pub ext: WaveletExtArg,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct ContinuousWavelet {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The column of scales (each cut to its integer part, 1 or more).
    #[arg(long = "with")]
    pub scales: String,
    #[arg(long, value_enum, default_value_t = CwtWaveletArg::Morlet)]
    pub wavelet: CwtWaveletArg,
    /// Wave number of the Morlet (5 to 20) or order of the DGauss (1 to 8).
    #[arg(long, default_value_t = 5.0)]
    pub param: f64,
    /// Origin's Use Pseudo-Frequency: a Pseudo-Frequency column at the end of the scale column's sheet (`Fa = Fc / (s dt)`).
    #[arg(long)]
    pub pseudo_frequency: bool,
    /// Origin's Coefficient Matrix: a matrix book with the coefficients (rows = scales) and a heat map of it.
    #[arg(long)]
    pub coefficient_matrix: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct WaveletDenoise {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, default_value = "haar")]
    pub wavelet: String,
    #[arg(long, value_enum, default_value_t = WaveletExtArg::Periodic)]
    pub ext: WaveletExtArg,
    #[arg(long, value_enum, default_value_t = WaveletThresholdArg::Custom)]
    pub threshold: WaveletThresholdArg,
    /// Levels to threshold, 1 to 7.
    #[arg(long, default_value_t = 1)]
    pub level: usize,
    /// Threshold of every level in percent of the largest coefficient (custom only).
    #[arg(long, default_value_t = 50.0)]
    pub percent: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct WaveletSmooth {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, default_value = "haar")]
    pub wavelet: String,
    #[arg(long, value_enum, default_value_t = WaveletExtArg::Periodic)]
    pub ext: WaveletExtArg,
    /// Cutoff in percent.
    #[arg(long, default_value_t = 20.0)]
    pub cutoff: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct TraceInterp {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, value_enum, default_value_t = TraceMethodArg::Linear)]
    pub method: TraceMethodArg,
    /// Number of points of the result.
    #[arg(long, default_value_t = 100)]
    pub points: usize,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Hilbert {
    #[command(flatten)]
    pub target: TargetArgs,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct LevelCrossing {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    pub level: f64,
    /// The row given for a crossing between two rows.
    #[arg(long, value_enum, default_value_t = CrossingRow::Any)]
    pub row: CrossingRow,
    /// Drop both crossings of a pair whose rows are closer than this (Origin's Duration Points).
    #[arg(long, default_value_t = 1)]
    pub min_gap: usize,
    /// Origin's Deadtime Points: ignore every crossing within this many rows of the last kept one
    /// (1: off). Above 1 it replaces the pairs of --min-gap, which must not be larger.
    #[arg(long, default_value_t = 1)]
    pub deadtime: usize,
    /// Also write the direction of each crossing (1 up, -1 down, 0 on the level without
    /// passing through), its row and its Y.
    #[arg(long)]
    pub details: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Differentiate {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Derivative order, 1 to 9.
    #[arg(long, default_value_t = 1)]
    pub order: usize,
    /// Smooth while differentiating, with a local polynomial fit of --poly over --points.
    #[arg(long)]
    pub smooth: bool,
    #[arg(long, default_value_t = 2)]
    pub poly: usize,
    #[arg(long, default_value_t = 20)]
    pub points: usize,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Smooth {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, value_enum, default_value_t = SmoothKind::SavitzkyGolay)]
    pub method: SmoothKind,
    /// Points of the window.
    #[arg(long, default_value_t = 5)]
    pub points: usize,
    /// Savitzky-Golay: polynomial order.
    #[arg(long, default_value_t = 2)]
    pub poly: usize,
    /// Percentile filter: the percentile, 0 to 100.
    #[arg(long, default_value_t = 50.0)]
    pub percent: f64,
    /// Lowess and Loess: the share of the points in each local fit, 0 to 1 (default 0.1);
    /// with `--span 0` the window is `--points` points.
    #[arg(long, default_value_t = 0.1)]
    pub span: f64,
    /// Binomial filter: how many times the 1 2 1 / 4 filter is applied.
    #[arg(long, default_value_t = 1)]
    pub order: usize,
    /// How the window is filled where it sticks out of the data.
    #[arg(long, value_enum, default_value_t = BoundaryKind::None)]
    pub boundary: BoundaryKind,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Normalize {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, value_enum, default_value_t = NormalizeKind::Max)]
    pub method: NormalizeKind,
    /// The divisor for --method divide.
    #[arg(long, allow_hyphen_values = true)]
    pub value: Option<f64>,
    /// The reference column for --method ref or cell (short or long name, same sheet).
    #[arg(long = "ref", value_name = "COLUMN")]
    pub reference: Option<String>,
    /// The statistic --method ref matches (Origin's default: min).
    #[arg(long, value_enum, default_value_t = RefStatArg::Min)]
    pub stat: RefStatArg,
    /// The row of the reference cell for --method cell, counted from 1.
    #[arg(long, default_value_t = 1)]
    pub row: usize,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Baseline {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Subtract this constant.
    #[arg(long, allow_hyphen_values = true, group = "kind")]
    pub constant: Option<f64>,
    /// Subtract the straight line through the first and last point of the row range.
    #[arg(long, group = "kind")]
    pub end_points: bool,
    /// Subtract the straight line through two points, written as X1,Y1,X2,Y2.
    #[arg(long, value_delimiter = ',', allow_hyphen_values = true, value_name = "X1,Y1,X2,Y2", group = "kind")]
    pub line: Vec<f64>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Interpolate {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, value_enum, default_value_t = InterpKind::Linear)]
    pub method: InterpKind,
    /// Number of points of the result.
    #[arg(long, default_value_t = 100)]
    pub points: usize,
    /// First X of the result (default: the smallest X of the data).
    #[arg(long, allow_hyphen_values = true)]
    pub x_min: Option<f64>,
    /// Last X of the result (default: the largest X of the data).
    #[arg(long, allow_hyphen_values = true)]
    pub x_max: Option<f64>,
    /// B-spline smoothing factor: the allowed sum of squared residuals (matches Origin's `sf`).
    /// 0 chooses the factor from the data as Origin does.
    #[arg(long, default_value_t = 0.0)]
    pub smoothing: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Average {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Which X values (Origin's Averaged X; full by default).
    #[arg(long, value_enum, default_value_t = AverageX::Full)]
    pub x: AverageX,
    /// Number of evenly spaced X values (default Origin's Auto: five times the mean number of
    /// points per curve, at most 1000).
    #[arg(long, conflicts_with = "reference_curve")]
    pub points: Option<usize>,
    /// Evaluate at the X values of this curve, counted from 1 among the chosen columns.
    #[arg(long)]
    pub reference_curve: Option<usize>,
    #[arg(long, value_enum, default_value_t = AverageInterp::Linear)]
    pub method: AverageInterp,
    /// --x custom: the first X (default: the smallest X of the curves).
    #[arg(long, allow_negative_numbers = true)]
    pub x_min: Option<f64>,
    /// --x custom: the last X (default: the largest X of the curves).
    #[arg(long, allow_negative_numbers = true)]
    pub x_max: Option<f64>,
    /// --x same: X values closer than this are one X (default 1e-8).
    #[arg(long)]
    pub tolerance: Option<f64>,
    /// Join all points into one curve instead of averaging (Origin's Method Merge).
    #[arg(long, conflicts_with_all = ["x", "points", "reference_curve", "method", "sd", "se", "count", "min", "max", "sd2", "sd3", "x_min", "x_max", "tolerance"])]
    pub merge: bool,
    /// With --merge: Origin's Sort X (default ascending). Without --merge it is refused by Argos, so
    /// the message names it (clap's `requires` would name --merge instead).
    #[arg(long, value_enum)]
    pub sort: Option<MergeSortArg>,
    /// Add two standard deviations (Origin's SD times 2).
    #[arg(long)]
    pub sd2: bool,
    /// Add three standard deviations (Origin's SD times 3).
    #[arg(long)]
    pub sd3: bool,
    /// Add the standard deviation column (Origin's Std Dev).
    #[arg(long)]
    pub sd: bool,
    /// Add the standard error column.
    #[arg(long)]
    pub se: bool,
    /// Add the count column (Origin's N).
    #[arg(long)]
    pub count: bool,
    /// Add the minimum column.
    #[arg(long)]
    pub min: bool,
    /// Add the maximum column.
    #[arg(long)]
    pub max: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Intersect {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Also list the points where the curves touch without crossing.
    #[arg(long)]
    pub touching: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct PolygonArea {
    #[command(flatten)]
    pub target: TargetArgs,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct XyzTraceInterp {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, value_enum, default_value_t = TraceMethodArg::Linear)]
    pub method: TraceMethodArg,
    /// Number of points of the result.
    #[arg(long, default_value_t = 100)]
    pub points: usize,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct XyzArea {
    #[command(flatten)]
    pub target: TargetArgs,
}

/// Interpolate Z from XY (Origin's `interp2`, T789): the Z of the surface through XYZ points, read at the places of
/// two more columns. Name the five columns with --y X,Y,Z,XN,YN: the points' X, Y and Z, then the places' X and Y.
#[derive(Args, Debug)]
#[group(skip)]
pub struct InterpolateZ {
    #[command(flatten)]
    pub target: TargetArgs,
    /// How the surface is made (default: renka-cline). Automatic, regular and sparse have no value between nodes.
    #[arg(long, value_enum, default_value_t = GridMethodArg::RenkaCline)]
    pub method: GridMethodArg,
    /// Shepard: the number of neighbours that sets the radius of the local quadratic fits (default 13).
    #[arg(long, value_name = "N")]
    pub quadratic_factor: Option<usize>,
    /// Shepard: the number of neighbours that sets the radius of the weights (default 19).
    #[arg(long, value_name = "N")]
    pub weight_factor: Option<usize>,
    /// Kriging: the exponent of the variogram, between 0 and 2 (default 1). Thin plate spline: the smoothing factor
    /// (default 0.5; 0 goes through the points).
    #[arg(long)]
    pub smoothing: Option<f64>,
    /// The search radius, with X and Y scaled to 0 to 1 (default 2). Weighted average: a distance there.
    #[arg(long)]
    pub radius: Option<f64>,
    /// Kriging: the fewest points in each quarter round a node (default 10).
    #[arg(long, value_name = "N")]
    pub min_points: Option<usize>,
    /// What several Z values at one place become (default mean).
    #[arg(long, value_enum)]
    pub duplicates: Option<DuplicatesArg>,
    /// Places outside the border of the points get no value.
    #[arg(long)]
    pub no_extrapolation: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct SubtractLine {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, allow_hyphen_values = true)]
    pub x1: f64,
    #[arg(long, allow_hyphen_values = true)]
    pub x2: f64,
    /// Y of the first point (default: the curve's value at --x1).
    #[arg(long, allow_hyphen_values = true)]
    pub y1: Option<f64>,
    /// Y of the second point (default: the curve's value at --x2).
    #[arg(long, allow_hyphen_values = true)]
    pub y2: Option<f64>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct ReduceDup {
    #[command(flatten)]
    pub target: TargetArgs,
    /// What replaces the Y values of a group (Origin's rms gives the mean, as measured).
    #[arg(long, value_enum, default_value_t = DupKind::Mean)]
    pub method: DupKind,
    /// Tolerance as a fraction of the X range (Origin's default 1e-8).
    #[arg(long, default_value_t = 1e-8)]
    pub tol: f64,
    /// Also write the X values that had duplicates and how many points each had.
    #[arg(long)]
    pub count: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct ReduceX {
    #[command(flatten)]
    pub target: TargetArgs,
    /// One point for every N points (Origin's Every N Points; 5 by default).
    #[arg(long, group = "grid")]
    pub every: Option<usize>,
    /// Intervals of this width in X (By Sampling Interval).
    #[arg(long, group = "grid")]
    pub step: Option<f64>,
    /// This many intervals over the X range (By Number of Intervals).
    #[arg(long, group = "grid")]
    pub intervals: Option<usize>,
    /// Intervals of width 1 / frequency (By Frequency).
    #[arg(long, group = "grid")]
    pub frequency: Option<f64>,
    /// mean (default): the mean of each group; first: its first point.
    #[arg(long, value_enum, default_value_t = ReduceKind::Mean)]
    pub method: ReduceKind,
    /// X Start of the intervals (default: the smallest X of the data).
    #[arg(long, allow_hyphen_values = true)]
    pub x_min: Option<f64>,
    /// X End of the intervals (default: the largest X of the data); a point there is left out.
    #[arg(long, allow_hyphen_values = true)]
    pub x_max: Option<f64>,
    /// Every N points: X steps further than this (percent) from even make the data be
    /// interpolated onto even X first.
    #[arg(long, default_value_t = 5.0)]
    pub tolerance: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct ReduceGroup {
    #[command(flatten)]
    pub target: TargetArgs,
    /// How the groups are made (default: by the option below that is given, else every 5 points). Without its
    /// value a method takes its automatic one, about 5 points in a group.
    #[arg(long, value_enum)]
    pub by: Option<GroupByKind>,
    /// By points: this many points in a row make a group (5 by default).
    #[arg(long, group = "group_size")]
    pub every: Option<usize>,
    /// By groups: this many X ranges of equal width.
    #[arg(long, group = "group_size")]
    pub groups: Option<usize>,
    /// By increment: X ranges of this width; for date-time X also a time such as 30min, 1hour or 2days.
    #[arg(long, group = "group_size", value_parser = x_length)]
    pub step: Option<DateTimeNumber>,
    /// By reference: rows with the same values in these columns make a group.
    #[arg(long, group = "group_size", value_delimiter = ',')]
    pub reference: Vec<String>,
    /// Count the X ranges from the smallest X of the data (source, the default) or from --x-min (binning).
    #[arg(long, value_enum, default_value_t = GroupDivideKind::Source)]
    pub divide: GroupDivideKind,
    /// X Start, a number or a date and time (default: the smallest X of the data).
    #[arg(long, allow_hyphen_values = true, value_parser = x_value)]
    pub x_min: Option<DateTimeNumber>,
    /// X End, a number or a date and time (default: the largest X of the data).
    #[arg(long, allow_hyphen_values = true, value_parser = x_value)]
    pub x_max: Option<DateTimeNumber>,
    /// The X of each new point; begin, center and end are those of the X range.
    #[arg(long, value_enum, default_value_t = MergeXKind::Mean)]
    pub merge_x: MergeXKind,
    /// The Y of each new point.
    #[arg(long, value_enum, default_value_t = MergeYKind::Mean)]
    pub merge_y: MergeYKind,
    /// By reference: do not write the values of the reference columns beside the result.
    #[arg(long)]
    pub no_group_info: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Translate {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, value_enum, default_value_t = AxisKind::X)]
    pub axis: AxisKind,
    /// Shift by this amount.
    #[arg(long, allow_hyphen_values = true, group = "shift")]
    pub by: Option<f64>,
    /// X of the point to move (with --to).
    #[arg(long, allow_hyphen_values = true, requires = "to")]
    pub at: Option<f64>,
    /// Where the point lands: its new X (axis x) or its new Y value (axis y).
    #[arg(long, allow_hyphen_values = true, group = "shift", requires = "at")]
    pub to: Option<f64>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct MedianFilter {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Points of the window; an even number acts like the next odd one, as in Origin.
    #[arg(long, default_value_t = 5)]
    pub points: usize,
    /// shrink (default): the window shrinks symmetrically at the ends; repeat or reflect fill it.
    #[arg(long, value_enum, default_value_t = MedianEdgeKind::Shrink)]
    pub edge: MedianEdgeKind,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Fsd {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Full width at half maximum of the bands, in X units.
    #[arg(long)]
    pub fwhm: f64,
    /// Resolution enhancement factor K (above 1).
    #[arg(long, default_value_t = 2.0)]
    pub k: f64,
    /// The apodization that ends the deconvolution.
    #[arg(long, value_enum, default_value_t = ApodizationKind::TriangleSquared)]
    pub apodization: ApodizationKind,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Peaks {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, value_enum, default_value_t = PeakKind::Both)]
    pub direction: PeakKind,
    /// A peak must stand out against this many neighbours on each side.
    #[arg(long, default_value_t = 2)]
    pub points: usize,
    /// Keep peaks at least this high (default: 20 % of the largest magnitude; 0 keeps every peak, as Origin).
    #[arg(long, group = "keep")]
    pub min_height: Option<f64>,
    /// Keep only this many of the highest peaks.
    #[arg(long, group = "keep")]
    pub count: Option<usize>,
    /// Keep every local extremum.
    #[arg(long, group = "keep")]
    pub all: bool,
    /// How peaks are located. This and every option below switch to the peak chain
    /// (baseline, search, per-peak limits), which also writes a baseline column.
    #[arg(long, value_enum)]
    pub method: Option<PeakMethodKind>,
    /// Smooth the curve over this many points (Savitzky-Golay) before searching.
    #[arg(long, default_value_t = 0)]
    pub smooth: usize,
    /// Drop peaks narrower than this full width at half height (X units).
    #[arg(long, default_value_t = 0.0)]
    pub min_width: f64,
    /// Baseline to subtract before the search: none, end-points (straight line through the
    /// first and last point), minima (the lowest point of each of --baseline-points stretches),
    /// second-derivative (Origin's User Defined anchors), anchors (--anchors), or one of
    /// Origin's other modes below.
    #[arg(long, value_enum)]
    pub baseline: Option<PeakBaselineKind>,
    /// Number of anchor points of the minima (default 5) and second-derivative (default 8)
    /// baselines.
    #[arg(long)]
    pub baseline_points: Option<usize>,
    /// Only make the baseline (Origin's Peak Analyzer goals Create Baseline and Subtract
    /// Baseline): Baseline_Data Y<n> beside each curve, after Subtracted_Data Y<n> for
    /// subtract. Without --baseline, Origin's User Defined (second-derivative) baseline.
    #[arg(long, value_enum)]
    pub baseline_goal: Option<BaselineGoalKind>,
    /// Anchor points of the anchors baseline, written X1:Y1,X2:Y2,... (linear interpolation).
    #[arg(long)]
    pub anchors: Option<String>,
    /// Piecewise peak fitting: run the analysis (baseline, search, integration, fit) separately in
    /// each X region, written FROM:TO,FROM:TO,...; each region has its own baseline.
    #[arg(long, value_name = "REGIONS")]
    pub regions: Option<String>,
    /// Search on the Fourier self-deconvolved curve with bands of this FWHM (X units), so that
    /// hidden peaks are found; heights and areas are measured on the data. Needs evenly spaced X.
    #[arg(long, value_name = "FWHM")]
    pub fsd_fwhm: Option<f64>,
    /// Enhancement factor K of the --fsd-fwhm search.
    #[arg(long, default_value_t = 2.0, value_name = "K")]
    pub fsd_k: f64,
    /// ALS baseline: Asymmetric Factor, between 0 and 1 (close to 0 for positive peaks).
    #[arg(long, default_value_t = 0.001)]
    pub als_asymmetric: f64,
    /// ALS baseline: Threshold, the fraction of the largest distance above which a point counts
    /// as part of a peak.
    #[arg(long, default_value_t = 0.05)]
    pub als_threshold: f64,
    /// ALS baseline: Smoothing Factor, the base-10 logarithm of the smoothness penalty.
    #[arg(long, default_value_t = 4.0)]
    pub als_smoothing: f64,
    /// ALS baseline: Number of Iterations.
    #[arg(long, default_value_t = 10)]
    pub als_iterations: usize,
    /// End Points Weighted baseline: End Points(%), the share of the rows at each end.
    #[arg(long, default_value_t = 12.0)]
    pub end_points: f64,
    #[command(flatten)]
    pub more: Box<PeakBaselineArgs>,
    /// Where a peak starts and ends: baseline (Origin's base markers: the first point below 0.8 x
    /// the noise level, else the point nearest the baseline before the next peak), half-height, or
    /// anchor-points (the anchor points of the anchors, second-derivative and minima baselines).
    #[arg(long, value_enum)]
    pub limits: Option<PeakLimitKind>,
    /// Add area, area percent, FWHM and limits of every peak.
    #[arg(long)]
    pub integrate: bool,
    /// Fit all peaks together (sum of peaks, started at the found peaks) and report each one.
    #[arg(long, value_name = "FUNCTION", ignore_case = true, value_parser = crate::peak_options::shape_parser())]
    pub fit: Option<argos_core::analysis::PeakShape>,
    /// Baseline of the multi-peak fit.
    #[arg(long, value_enum, default_value_t = PeakFitBaselineKind::Linear)]
    pub fit_baseline: PeakFitBaselineKind,
    /// A function per peak, in the order found, comma-separated (for example gauss,voigt);
    /// peaks beyond the list take the --fit function.
    #[arg(long, value_name = "FUNCTIONS", ignore_case = true, value_delimiter = ',', requires = "fit",
        value_parser = crate::peak_options::shape_parser())]
    pub fit_shapes: Vec<argos_core::analysis::PeakShape>,
    #[command(flatten)]
    pub results: Box<crate::peak_options::PeakResultArgs>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Stats {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Also IQR, variance, skewness, kurtosis, coefficient of variation and confidence limits.
    #[arg(long)]
    pub all: bool,
    /// Add these quantities (comma separated): iqr, variance, skewness, kurtosis, cv, limits (of the mean), uss and
    /// css (uncorrected and corrected sum of squares), meanabsdev, sd2, sd3 (SD times 2 and 3), geomean, geosd,
    /// mode, sumweights, harmonic, indexmin, indexmax, range, mad (median absolute deviation), robustcv; every for
    /// all of them.
    #[arg(long, value_delimiter = ',')]
    pub add: Vec<String>,
    /// Confidence level of the limits of the mean.
    #[arg(long, default_value_t = 0.95)]
    pub level: f64,
    /// Percentiles in percent (comma separated, for example 5,95): one column each, P5, P95, ...
    #[arg(long, value_delimiter = ',')]
    pub percentiles: Vec<f64>,
    /// Weight columns (comma separated): one for every data column, in the same order, or one for all of them.
    #[arg(long, value_delimiter = ',', value_name = "COLUMNS")]
    pub weights: Vec<String>,
    #[arg(long, value_enum, default_value_t = WeightMethodArg::Direct)]
    pub weight_method: WeightMethodArg,
    /// The divisor of the variance.
    #[arg(long, value_enum, default_value_t = DivisorArg::Df)]
    pub divisor: DivisorArg,
    /// Group columns (comma separated): one data set per group, with the group values in the result.
    #[arg(long, value_delimiter = ',', value_name = "COLUMNS")]
    pub group: Vec<String>,
    /// All the columns as one data set, in the order given (Combined as Single Dataset).
    #[arg(long)]
    pub combined: bool,
    /// A sheet of the l lowest and l highest values of each data set (l = 5, or n / 2 below ten numbers).
    #[arg(long)]
    pub extremes: bool,
    /// The interpolation rule of the quartiles, the median, the IQR and the percentiles.
    #[arg(long, value_enum, default_value_t = QuantileMethodArg::Averaging)]
    pub quantile_method: QuantileMethodArg,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Ttest {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, value_enum, default_value_t = TTestKindArg::TwoSample)]
    pub test: TTestKindArg,
    /// One-sample test: the hypothesized mean.
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    pub mean: f64,
    /// Two-sample and paired test: the hypothesized difference of the means (first minus second).
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    pub difference: f64,
    /// Two-sample test: do not assume equal variances (Welch's test).
    #[arg(long)]
    pub unequal: bool,
    #[arg(long, value_enum, default_value_t = TailArg::Two)]
    pub tail: TailArg,
    /// Significance level.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
    #[command(flatten)]
    pub plot: ComparisonPlotArgs,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Vartest {
    #[command(flatten)]
    pub target: TargetArgs,
    /// One-sample test: the hypothesized variance (default 1).
    #[arg(long, conflicts_with = "ratio")]
    pub variance: Option<f64>,
    /// Two-sample test: the hypothesized ratio of the variances (default 1).
    #[arg(long)]
    pub ratio: Option<f64>,
    #[arg(long, value_enum, default_value_t = TailArg::Two)]
    pub tail: TailArg,
    /// Significance level.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
    /// Confidence levels in percent, for example 90,95,99; none means no intervals.
    #[arg(long, value_delimiter = ',')]
    pub levels: Vec<f64>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Proptest {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Number of successes of each sample (not with --success-value).
    #[arg(long, value_delimiter = ',', required_unless_present = "success_value", conflicts_with = "success_value")]
    pub successes: Vec<u64>,
    /// Sample size of each sample (not with --success-value).
    #[arg(long, value_delimiter = ',', required_unless_present = "success_value", conflicts_with = "success_value")]
    pub size: Vec<u64>,
    /// Raw data (Origin's Raw input): the value that counts as a success, in the column(s) named with -y: one
    /// column is one sample, two columns are two samples. Counts as typed with --successes and --size are then
    /// not used (T26).
    #[arg(long, value_name = "VALUE")]
    pub success_value: Option<String>,
    /// With --success-value: -y names the group column and then the outcome column, the two groups are the two
    /// samples (Origin's Indexed input).
    #[arg(long, requires = "success_value")]
    pub indexed: bool,
    /// One-sample test: the test proportion.
    #[arg(long, default_value_t = 0.5)]
    pub proportion: f64,
    /// Two-sample test: the hypothesized difference of the proportions (first minus second).
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    pub difference: f64,
    #[arg(long, value_enum, default_value_t = TailArg::Two)]
    pub tail: TailArg,
    /// Significance level.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
    /// Also the exact test (binomial; Fisher's for two samples).
    #[arg(long)]
    pub exact: bool,
    /// Only the exact test, not the normal approximation.
    #[arg(long, requires = "exact")]
    pub exact_only: bool,
    /// Two-sample test: take the standard error of z from the pooled proportion (Origin's "Use pooled p for
    /// test", off by default).
    #[arg(long)]
    pub pooled: bool,
    /// Confidence levels in percent, for example 90,95,99; none means no intervals.
    #[arg(long, value_delimiter = ',')]
    pub levels: Vec<f64>,
    /// Power analysis: the power at the observed sample sizes (Origin's "Actual Power").
    #[arg(long)]
    pub power: bool,
    /// Power analysis: also the power at these sample sizes, for example 50,100,200 (Origin's "Hypothetical
    /// Power"; per sample for the two-sample test).
    #[arg(long, value_delimiter = ',')]
    pub power_sizes: Vec<u64>,
    /// Significance level of the power analysis (separate from --alpha, as in Origin).
    #[arg(long, default_value_t = 0.05)]
    pub power_alpha: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Poissontest {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Total occurrence (number of events) of each sample.
    #[arg(long, value_delimiter = ',', required = true)]
    pub total: Vec<u64>,
    /// Sample size (number of observations) of each sample.
    #[arg(long, value_delimiter = ',', required = true)]
    pub size: Vec<u64>,
    /// Exposure (length of each observation: time, area, ...) of each sample; default 1.
    #[arg(long, value_delimiter = ',')]
    pub exposure: Vec<f64>,
    /// One-sample test: the test rate.
    #[arg(long, default_value_t = 1.0)]
    pub rate: f64,
    /// Two-sample test: the hypothesized difference of the rates (first minus second).
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    pub difference: f64,
    #[arg(long, value_enum, default_value_t = TailArg::Two)]
    pub tail: TailArg,
    /// Significance level.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
    /// Leave out the exact test.
    #[arg(long)]
    pub no_exact: bool,
    /// Leave out the normal approximation.
    #[arg(long, conflicts_with = "no_exact")]
    pub no_normal: bool,
    /// Two-sample test: the unpooled standard error even for a hypothesized difference of 0.
    #[arg(long)]
    pub unpooled: bool,
    /// Confidence levels in percent, for example 90,95,99; none means no intervals.
    #[arg(long, value_delimiter = ',')]
    pub levels: Vec<f64>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Anova {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Read the groups from a factor column: --y FACTOR,DATA (Origin's "Indexed" input).
    #[arg(long)]
    pub indexed: bool,
    /// Do not assume equal variances: Welch's test, and the Games-Howell comparison instead of --comparison.
    #[arg(long)]
    pub unequal: bool,
    /// Means comparison method (default: tukey). With --unequal only none can be given.
    #[arg(long, value_enum)]
    pub comparison: Option<ComparisonArg>,
    /// Dunnett's control group: its number among the --y columns, counted from 1 (with --indexed: among the levels
    /// in the order they first appear).
    #[arg(long, default_value_t = 1)]
    pub control: usize,
    /// Significance level.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
    #[command(flatten)]
    pub extras: AnovaExtraArgs,
    #[command(flatten)]
    pub plot: ComparisonPlotArgs,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Power {
    #[arg(long, value_enum, default_value_t = PowerTestArg::TwoSample)]
    pub test: PowerTestArg,
    /// Sample sizes to find the power of, comma-separated.
    #[arg(long, value_delimiter = ',', conflicts_with = "powers")]
    pub sizes: Vec<f64>,
    /// Wanted powers (between 0 and 1) to find sample sizes for, comma-separated.
    #[arg(long, value_delimiter = ',')]
    pub powers: Vec<f64>,
    /// t tests: the mean (first group), or the mean of the sample; with --mean2 the hypothesized or second
    /// mean (paired: the mean difference with --mean2 0). Proportion, variance and rate tests: the proportion,
    /// variance or rate, with --mean2 the hypothesized or second one.
    #[arg(long, default_value_t = 0.0, allow_negative_numbers = true)]
    pub mean1: f64,
    #[arg(long, default_value_t = 1.0, allow_negative_numbers = true)]
    pub mean2: f64,
    /// Several alternative values, comma-separated, in place of --mean1 (one sample) or --mean2 (two groups).
    #[arg(long, value_delimiter = ',', allow_negative_numbers = true)]
    pub alternatives: Vec<f64>,
    /// Standard deviation (pooled; of the differences when paired; the root of the error mean square for the ANOVA).
    #[arg(long, default_value_t = 1.0)]
    pub sd: f64,
    /// ANOVA: the number of groups.
    #[arg(long, default_value_t = 3.0)]
    pub levels: f64,
    /// ANOVA: the corrected sum of squares of the group means.
    #[arg(long, default_value_t = 1.0)]
    pub css: f64,
    /// Significance level.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
    /// One-sided test, in the direction of the difference, instead of two-sided.
    #[arg(long)]
    pub one_sided: bool,
    /// Proportion, variance and rate tests: a one-sided test for this side.
    #[arg(long, value_enum)]
    pub side: Option<PowerSideArg>,
    /// Two-proportion and two-variance tests: the second group's size over the first's.
    #[arg(long, default_value_t = 1.0)]
    pub ratio: f64,
    /// Two-proportion test: the pooled z test. It is the default.
    #[arg(long)]
    pub pooled: bool,
    /// Two-proportion test: the unpooled z test.
    #[arg(long, conflicts_with = "pooled")]
    pub unpooled: bool,
    /// One-proportion test: the exact binomial test.
    #[arg(long)]
    pub exact: bool,
    /// Two-variance test: Levene's test, the F test or both.
    #[arg(long, value_enum, default_value_t = VarianceMethodArg::Both)]
    pub variance_method: VarianceMethodArg,
    /// Poisson rate tests: the exposure of one observation; two values, comma-separated, for two groups.
    #[arg(long, value_delimiter = ',')]
    pub exposure: Vec<f64>,
    /// Also draw the power curve: the power against the alternative value, one line per sample size.
    #[arg(long)]
    pub curve: bool,
    /// Write the table to this file (CSV or text, by extension).
    #[arg(long)]
    pub export: Option<std::path::PathBuf>,
    /// Save the project (the table and the power curves) to this file.
    #[arg(long)]
    pub save: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct EstimationSize {
    #[arg(long, value_enum, default_value_t = EstimatedParameterArg::Mean)]
    pub parameter: EstimatedParameterArg,
    /// The value expected: the standard deviation (also for the mean), variance, proportion, rate or mean.
    #[arg(long)]
    pub value: f64,
    /// Wanted margins of error to find sample sizes for, comma-separated.
    #[arg(long, value_delimiter = ',', conflicts_with = "sizes")]
    pub margins: Vec<f64>,
    /// Sample sizes to find the margin of error of, comma-separated.
    #[arg(long, value_delimiter = ',')]
    pub sizes: Vec<f64>,
    /// Confidence level in percent.
    #[arg(long, default_value_t = 95.0)]
    pub level: f64,
    /// A two-sided interval, or a lower or upper bound only.
    #[arg(long, value_enum, default_value_t = EstimationSideArg::TwoSided)]
    pub interval: EstimationSideArg,
    /// Mean: the population standard deviation is known (normal instead of Student quantiles).
    #[arg(long)]
    pub sd_known: bool,
    /// Poisson rate: the exposure of one observation.
    #[arg(long, default_value_t = 1.0)]
    pub exposure: f64,
    /// Write the table to this file (CSV or text, by extension).
    #[arg(long)]
    pub export: Option<std::path::PathBuf>,
    /// Save the project to this file.
    #[arg(long)]
    pub save: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Acceptance {
    /// Acceptable quality level.
    #[arg(long, default_value_t = 0.01)]
    pub aql: f64,
    /// Lot tolerance percent defective, as a fraction.
    #[arg(long, default_value_t = 0.05)]
    pub ltpd: f64,
    /// Producer's risk.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
    /// Consumer's risk.
    #[arg(long, default_value_t = 0.10)]
    pub beta: f64,
    /// Evaluate this sample size (with --c) instead of designing a plan.
    #[arg(long, requires = "c")]
    pub n: Option<u64>,
    /// The acceptance number of the plan given with --n.
    #[arg(long, requires = "n")]
    pub c: Option<u64>,
    /// Lot size, for AOQ, AOQL and ATI.
    #[arg(long)]
    pub lot: Option<u64>,
    /// With --lot: the exact (hypergeometric) numbers for that finite lot instead of the large-lot binomial (T369).
    #[arg(long, requires = "lot")]
    pub exact: bool,
    /// Write the OC curve table to this file (CSV or text, by extension).
    #[arg(long)]
    pub export: Option<std::path::PathBuf>,
    /// Save the project (the Acceptance Sampling book and its OC graph) to this file.
    #[arg(long)]
    pub save: Option<std::path::PathBuf>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Anova2 {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Every chosen column is one cell of the design (Origin's "Raw Data").
    #[arg(long, requires_all = ["levels_a", "levels_b"])]
    pub raw: bool,
    /// Raw data: the level of factor A of each --y column, comma-separated.
    #[arg(long, value_delimiter = ',')]
    pub levels_a: Vec<String>,
    /// Raw data: the level of factor B of each --y column, comma-separated.
    #[arg(long, value_delimiter = ',')]
    pub levels_b: Vec<String>,
    /// Leave the interaction of the two factors out of the model.
    #[arg(long)]
    pub no_interaction: bool,
    #[arg(long, value_enum, default_value_t = ComparisonArg::Tukey)]
    pub comparison: ComparisonArg,
    /// Significance level.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
    #[command(flatten)]
    pub extras: AnovaExtraArgs,
    #[command(flatten)]
    pub plot: ComparisonPlotArgs,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Anova3 {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Leave the interaction A*B out of the model.
    #[arg(long)]
    pub no_ab: bool,
    /// Leave the interaction A*C out of the model.
    #[arg(long)]
    pub no_ac: bool,
    /// Leave the interaction B*C out of the model.
    #[arg(long)]
    pub no_bc: bool,
    /// Leave the interaction A*B*C out of the model.
    #[arg(long)]
    pub no_abc: bool,
    /// Means comparison methods (comma-separated; `none` for no comparison). Dunnett is not offered.
    #[arg(long, value_enum, value_delimiter = ',', default_values_t = [ComparisonArg::Tukey])]
    pub comparison: Vec<ComparisonArg>,
    /// Significance level of the means comparisons.
    #[arg(long, default_value_t = 0.05)]
    pub comparison_alpha: f64,
    /// Levene's test of equal variances.
    #[arg(long)]
    pub levene: bool,
    /// Power of the F tests for the actual sample size.
    #[arg(long)]
    pub power: bool,
    /// Power for these hypothetical sample sizes (comma-separated, for example 50,100,200).
    #[arg(long, value_delimiter = ',')]
    pub power_sizes: Vec<f64>,
    /// Significance level of the power analysis.
    #[arg(long, default_value_t = 0.05)]
    pub power_alpha: f64,
    /// Leave the descriptive statistics out.
    #[arg(long)]
    pub no_descriptive: bool,
    /// Significance level of the F tests.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
    /// Grouping letters tables of the means comparisons, one per method and effect.
    #[arg(long)]
    pub letters: bool,
    /// Means plots of the effects in the model, with these error bars (comma-separated: sd, se).
    #[arg(long, value_enum, value_delimiter = ',')]
    pub means_plot: Vec<MeansErrorArg>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Rmanova {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Two repeated factors (Origin's Two-Way Repeated Measures ANOVA).
    #[arg(long)]
    pub two_way: bool,
    /// The A*B interaction of the two-way design (off by default, as in Origin).
    #[arg(long)]
    pub interaction: bool,
    /// The factor of the two-way design that is not repeated (each subject has one level of it).
    #[arg(long, value_enum)]
    pub between: Option<RmFactorArg>,
    /// Means comparison methods (comma-separated; `none` for no comparison). When not given: Tukey in the
    /// one-way design, none in the two-way one. Dunnett is not offered with --between.
    #[arg(long, value_enum, value_delimiter = ',')]
    pub comparison: Vec<ComparisonArg>,
    /// Dunnett's control level: its number among the factor's levels, in the order they first appear, from 1. In
    /// the two-way design, the control of factor A.
    #[arg(long, default_value_t = 1)]
    pub control: usize,
    /// Dunnett's control level of factor B of the two-way design: its number among B's levels, from 1.
    #[arg(long, default_value_t = 1)]
    pub control_b: usize,
    /// Significance level of the means comparisons.
    #[arg(long, default_value_t = 0.05)]
    pub comparison_alpha: f64,
    /// Which pairs of cells the two-way comparisons list with --interaction.
    #[arg(long, value_enum)]
    pub cell_comparison: Option<RmCellArg>,
    /// Leave the descriptive statistics out.
    #[arg(long)]
    pub no_descriptive: bool,
    /// Also list the descriptive statistics of the A*B cells (with --two-way and --interaction).
    #[arg(long, conflicts_with = "no_descriptive")]
    pub cell_descriptive: bool,
    /// Significance level (confidence limits of the descriptive statistics and the verdicts).
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
    /// Grouping letters tables of the means comparisons (one per method and factor; not for the cells).
    #[arg(long)]
    pub letters: bool,
    /// Means plot of the one-way design with these error bars (only se is offered).
    #[arg(long, value_enum, value_delimiter = ',')]
    pub means_plot: Vec<MeansErrorArg>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct PartialCorr {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The controlling variables (columns of the same sheet, comma-separated; at least one).
    #[arg(long, value_delimiter = ',', required = true)]
    pub control: Vec<String>,
    /// Leave out every row where any column has no number (default: pair by pair).
    #[arg(long)]
    pub listwise: bool,
    /// One-tailed instead of two-tailed test.
    #[arg(long)]
    pub one_tailed: bool,
    /// Add the p-value and df blocks ("Show Significance in Result Table").
    #[arg(long)]
    pub show_significance: bool,
    /// Flag the coefficients that are significant at 0.05 with a `*`.
    #[arg(long)]
    pub flag_significant: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Mannwhitney {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, value_enum, default_value_t = TailArg::Two)]
    pub tail: TailArg,
    /// Exact p-value (permutation distribution of the rank sum) instead of the normal approximation.
    #[arg(long)]
    pub exact: bool,
    /// Read the two groups from a factor column: --y FACTOR,DATA.
    #[arg(long)]
    pub indexed: bool,
    /// Significance level.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Signrank {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, value_enum, default_value_t = SignRankKindArg::OneSample)]
    pub test: SignRankKindArg,
    /// One-sample test: the hypothesized median.
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    pub median: f64,
    #[arg(long, value_enum, default_value_t = TailArg::Two)]
    pub tail: TailArg,
    /// Decide with the asymptotic p-value even where an exact one exists (up to 80 differences).
    #[arg(long)]
    pub asymptotic: bool,
    /// Significance level.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Rowstats {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Add these quantities (comma separated): sem, min, max, n, sum, q1, median, q3 (the row's quartiles, as
    /// Origin's rowquantiles), missing, limits (the 95 % limits of the mean, see --level), and the quantities of the
    /// stats tool but for sumweights (variance, cv, geomean, mode, mad, range, indexmin, ...; an index counts the
    /// chosen columns).
    #[arg(long, value_delimiter = ',')]
    pub add: Vec<String>,
    /// Leave out the mean and the standard deviation.
    #[arg(long)]
    pub no_mean_sd: bool,
    /// Confidence level of the limits of the mean (with limits in --add).
    #[arg(long, default_value_t = 0.95)]
    pub level: f64,
    /// Percentiles in percent (comma separated, for example 10,90): one column each, P10, P90, ...
    #[arg(long, value_delimiter = ',')]
    pub percentiles: Vec<f64>,
    /// The interpolation rule of the quartiles and the percentiles.
    #[arg(long, value_enum, default_value_t = QuantileMethodArg::Averaging)]
    pub quantile_method: QuantileMethodArg,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Rowttest {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The columns of the second group, comma-separated; --y is the first group.
    #[arg(long, value_delimiter = ',', required = true)]
    pub second: Vec<String>,
    /// Pair-sample test instead of the two-sample test.
    #[arg(long)]
    pub paired: bool,
    /// Which two-sample tests to output.
    #[arg(long, value_enum, default_value_t = RowVarianceArg::Both, conflicts_with = "paired")]
    pub variance: RowVarianceArg,
    /// The numbers to output (comma separated): t, df, p, sig (default t,p).
    #[arg(long, value_delimiter = ',', default_values = ["t", "p"])]
    pub show: Vec<String>,
    /// The hypothetical difference of the means, first minus second.
    #[arg(long, default_value_t = 0.0, allow_hyphen_values = true)]
    pub mean: f64,
    /// The alternative about first minus second.
    #[arg(long, value_enum, default_value_t = TailArg::Two)]
    pub tail: TailArg,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Grubbs {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Significance level (two-sided).
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Dixon {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Significance level: 0.1, 0.05 or 0.01.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Sign {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, value_enum, default_value_t = TailArg::Two)]
    pub tail: TailArg,
    /// Significance level.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Ks2 {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, value_enum, default_value_t = TailArg::Two)]
    pub tail: TailArg,
    /// Read the two groups from a factor column: --y FACTOR,DATA.
    #[arg(long)]
    pub indexed: bool,
    /// Significance level.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Mediantest {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Read the groups from a factor column: --y FACTOR,DATA.
    #[arg(long)]
    pub indexed: bool,
    #[command(flatten)]
    pub comparisons: DunnArgs,
    #[command(flatten)]
    pub plot: ComparisonPlotArgs,
    /// Significance level.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Friedman {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Read the design from three columns: --y FACTOR,DATA,SUBJECT.
    #[arg(long)]
    pub indexed: bool,
    #[command(flatten)]
    pub comparisons: DunnArgs,
    /// The Wilcoxon-Nemenyi-McDonald-Thompson test of all pairs of treatments.
    #[arg(long)]
    pub nemenyi: bool,
    #[command(flatten)]
    pub plot: ComparisonPlotArgs,
    /// Significance level.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Kruskal {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Read the groups from a factor column: --y FACTOR,DATA.
    #[arg(long)]
    pub indexed: bool,
    #[command(flatten)]
    pub comparisons: DunnArgs,
    #[command(flatten)]
    pub plot: ComparisonPlotArgs,
    /// Significance level.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Corr {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long)]
    pub spearman: bool,
    #[arg(long)]
    pub kendall: bool,
    /// Leave Pearson's coefficient out.
    #[arg(long)]
    pub no_pearson: bool,
    /// Leave out every row where any column has no number (default: pair by pair).
    #[arg(long)]
    pub listwise: bool,
    /// Level for the sentence that names the significant pairs.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Histogram {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Width of a bin.
    #[arg(long, conflicts_with = "bins")]
    pub bin_size: Option<f64>,
    /// Number of bins over the range (needs --min and --max, or takes the data range).
    #[arg(long)]
    pub bins: Option<usize>,
    /// Start of the first bin.
    #[arg(long, allow_hyphen_values = true)]
    pub min: Option<f64>,
    /// End of the last bin.
    #[arg(long, allow_hyphen_values = true)]
    pub max: Option<f64>,
    /// Add a row for the values below the first bin.
    #[arg(long)]
    pub below: bool,
    /// Add a row for the values above the last bin.
    #[arg(long)]
    pub above: bool,
    /// Do not make a graph.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Crosstab {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Leave out the percentages of the row totals.
    #[arg(long)]
    pub no_row_percent: bool,
    /// Leave out the percentages of the column totals.
    #[arg(long)]
    pub no_column_percent: bool,
    /// Leave out the percentages of the grand total.
    #[arg(long)]
    pub no_total_percent: bool,
    /// Leave out the expected counts.
    #[arg(long)]
    pub no_expected: bool,
    /// Level for the sentence about the tests; the confidence limits of the odds ratio and relative risks are at 1 - alpha.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
    /// The last --y column is a layer variable: the tables, tests and measures for each of its levels and for the
    /// total, and for a 2 x 2 table the Cochran-Mantel-Haenszel test, the Mantel-Haenszel common odds ratio and
    /// the tests of Breslow-Day and Tarone over the levels (checked against Origin).
    #[arg(long)]
    pub layer: bool,
    /// Add measures of association with their standard errors: phi, cramer, ccoeff (contingency coefficient),
    /// gamma, kendall (tau-b, tau-c), somer, lambda, ucoeff (uncertainty coefficient) or all; several with commas.
    /// Gamma, Kendall's tau and Somers' D use the order of the levels in the table.
    #[arg(long, value_enum, value_delimiter = ',', value_name = "MEASURE,...")]
    pub association: Vec<AssociationArg>,
    /// Add what each cell adds to Pearson's chi-square, (O - E)^2 / E.
    #[arg(long)]
    pub contribution: bool,
    /// The input is a table of counts: --y ROW_FACTOR,COUNTS,COUNTS[,...][,LAYER], one column of counts for each
    /// level of the column variable, named after it.
    #[arg(long)]
    pub contingency: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Discfreq {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Add the relative frequency.
    #[arg(long)]
    pub relative: bool,
    /// Add the cumulative (relative) frequency.
    #[arg(long)]
    pub cumulative: bool,
    /// Give the frequencies in percent instead of fractions.
    #[arg(long)]
    pub percent: bool,
    /// Leave the Count column out.
    #[arg(long)]
    pub no_count: bool,
    /// Tell "a" and "A" apart.
    #[arg(long)]
    pub case_sensitive: bool,
    /// Order: cdesc (descending counts, the default), casc, vasc (ascending values), vdesc.
    #[arg(long, default_value = "cdesc", value_parser = ["cdesc", "casc", "vasc", "vdesc"])]
    pub sort: String,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Bin2d {
    #[command(flatten)]
    pub target: TargetArgs,
    /// What each cell holds: count, freq (percent of the binned points), or sum, mean, min, max,
    /// median of the Y values.
    #[arg(long, default_value = "count", value_parser = ["count", "freq", "sum", "mean", "min", "max", "median"])]
    pub stat: String,
    /// Width of an X bin.
    #[arg(long, conflicts_with = "x_bins")]
    pub x_inc: Option<f64>,
    /// Number of X bins.
    #[arg(long)]
    pub x_bins: Option<usize>,
    /// First X edge (the first bin's centre with --x-centers).
    #[arg(long, allow_hyphen_values = true)]
    pub x_min: Option<f64>,
    /// Last X edge (the last bin's centre with --x-centers).
    #[arg(long, allow_hyphen_values = true)]
    pub x_max: Option<f64>,
    /// Label the X bins by their centres, and read --x-min and --x-max as centres.
    #[arg(long)]
    pub x_centers: bool,
    /// Add an X bin for the values below the range.
    #[arg(long)]
    pub x_below: bool,
    /// Add an X bin for the values at or above the range.
    #[arg(long)]
    pub x_above: bool,
    /// Width of a Y bin.
    #[arg(long, conflicts_with = "y_bins")]
    pub y_inc: Option<f64>,
    /// Number of Y bins.
    #[arg(long)]
    pub y_bins: Option<usize>,
    /// First Y edge (the first bin's centre with --y-centers).
    #[arg(long, allow_hyphen_values = true)]
    pub y_min: Option<f64>,
    /// Last Y edge (the last bin's centre with --y-centers).
    #[arg(long, allow_hyphen_values = true)]
    pub y_max: Option<f64>,
    /// Read --y-min and --y-max as the centres of the first and last Y bin.
    #[arg(long)]
    pub y_centers: bool,
    /// Add a Y bin for the values below the range.
    #[arg(long)]
    pub y_below: bool,
    /// Add a Y bin for the values at or above the range.
    #[arg(long)]
    pub y_above: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Normality {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Significance level.
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Stemleaf {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The value of one leaf digit; chosen from the range when left out.
    #[arg(long)]
    pub leaf_unit: Option<f64>,
    /// Two lines per stem (leaves 0-4 and 5-9) when there would be fewer than five lines.
    #[arg(long)]
    pub split: bool,
    /// The most leaves written on a line; more are counted as +N.
    #[arg(long, default_value_t = 50)]
    pub max_leaves: usize,
    /// Put values more than 1.5 IQR outside the quartiles on Low and High lines.
    #[arg(long)]
    pub trim_outliers: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Distfit {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The families to fit, comma separated (default: the five continuous ones). binomial and poisson are discrete:
    /// they cannot be mixed with the others in one run.
    #[arg(long, value_enum, value_delimiter = ',')]
    pub family: Vec<DistfitFamilyArg>,
    /// Sample size N of the Binomial: each value is a count out of N trials (default 10). Not used by the Poisson.
    #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u32).range(1..))]
    pub sample_size: u32,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Probplot {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, value_enum, default_value_t = FamilyArg::Normal)]
    pub family: FamilyArg,
    /// Do not make a graph.
    #[arg(long)]
    pub no_graph: bool,
    /// Plotting positions (Origin documents Blom as its default; scipy uses Filliben).
    #[arg(long, value_enum, default_value_t = ScoresArg::Filliben)]
    pub scores: ScoresArg,
    /// A confidence band of this level (0.95 for 95 %) round the fitted line, Origin's for every family.
    #[arg(long)]
    pub band: Option<f64>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Qqplot {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, value_enum, default_value_t = FamilyArg::Normal)]
    pub family: FamilyArg,
    /// Do not make a graph.
    #[arg(long)]
    pub no_graph: bool,
    /// Plotting positions (Origin documents Blom as its default; scipy uses Filliben).
    #[arg(long, value_enum, default_value_t = ScoresArg::Filliben)]
    pub scores: ScoresArg,
    /// The ordered data on X and the quantiles on Y, as Origin's guide describes.
    #[arg(long)]
    pub data_on_x: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Discriminant {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Prior probabilities of the groups: equal or proportional to the group sizes.
    #[arg(long, default_value = "equal")]
    pub priors: String,
    /// The quadratic function (one covariance matrix per group) instead of the linear one.
    #[arg(long)]
    pub quadratic: bool,
    /// Skip the canonical discriminant analysis.
    #[arg(long)]
    pub no_canonical: bool,
    /// Also classify every row from the other rows (leave-one-out).
    #[arg(long)]
    pub cross_validation: bool,
    /// Columns of further rows to classify, one per variable, comma-separated.
    #[arg(long, value_delimiter = ',')]
    pub test: Vec<String>,
    /// The rows of the test data, counted from 1, for example 121:150 (default: all).
    #[arg(long, value_name = "FROM:TO")]
    pub test_rows: Option<String>,
    /// Write every table of the report (matrices, ANOVA, covariance test, coefficients, structure).
    #[arg(long)]
    pub all: bool,
    /// Total covariance and correlation and the group distance matrix.
    #[arg(long)]
    pub matrices: bool,
    /// Univariate analysis of variance of every variable.
    #[arg(long)]
    pub anova: bool,
    /// Test that the covariance matrices of the groups are equal.
    #[arg(long)]
    pub equality: bool,
    /// Pooled within-group covariance and correlation matrices.
    #[arg(long)]
    pub pooled: bool,
    /// The covariance matrix of every group.
    #[arg(long)]
    pub within: bool,
    /// Coefficients of the linear discriminant functions.
    #[arg(long)]
    pub functions: bool,
    /// Canonical structure matrix.
    #[arg(long)]
    pub structure: bool,
    /// Standardized and unstandardized canonical coefficients.
    #[arg(long)]
    pub coefficients: bool,
    /// Write the squared Mahalanobis distance of every row from every group.
    #[arg(long)]
    pub distance: bool,
    /// Write the atypicality index of every row for every group.
    #[arg(long)]
    pub atypicality: bool,
    /// Do not write the descriptive statistics.
    #[arg(long)]
    pub no_statistics: bool,
    /// Do not write the canonical group means (nor, with --no-graph, the canonical scores).
    #[arg(long)]
    pub no_scores: bool,
    /// Do not write the posterior probabilities.
    #[arg(long)]
    pub no_posterior: bool,
    /// Do not write the classification summary and error rate tables.
    #[arg(long)]
    pub no_summary: bool,
    /// Graph of the number of rows of each group allocated to each group.
    #[arg(long)]
    pub summary_plot: bool,
    /// Do not make the canonical score plot.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Pca {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Analyze the covariance matrix instead of the correlation matrix.
    #[arg(long)]
    pub covariance: bool,
    /// Leave missing values out pairwise instead of dropping the whole row.
    #[arg(long)]
    pub pairwise: bool,
    /// Number of components whose loadings and scores are written.
    #[arg(long, default_value_t = 2)]
    pub components: usize,
    /// Divide each column of scores by the square root of its eigenvalue.
    #[arg(long)]
    pub standardize_scores: bool,
    /// Do not write the scores.
    #[arg(long)]
    pub no_scores: bool,
    /// Do not make the scree plot, loading plot and biplot.
    #[arg(long)]
    pub no_graph: bool,
    /// Do not make the loading plot (the loadings of two components as vectors).
    #[arg(long)]
    pub no_loading_plot: bool,
    /// Do not make the biplot (scores as points with the loading vectors on the top and right axes).
    #[arg(long)]
    pub no_biplot: bool,
    /// Also make a score plot (the scores of two components as points).
    #[arg(long)]
    pub score_plot: bool,
    /// The component on the horizontal axis of the loading plot, score plot and biplot.
    #[arg(long, default_value_t = 1)]
    pub x_component: usize,
    /// The component on the vertical axis of those plots.
    #[arg(long, default_value_t = 2)]
    pub y_component: usize,
    /// Label the points of the score plot and the biplot with their row numbers of the sheet (written to the result
    /// sheet as the column Observation). Not with --label-column.
    #[arg(long, conflicts_with = "label_column")]
    pub label_rows: bool,
    /// Label the points of the score plot and the biplot with the texts of this column, as the worksheet shows
    /// them (short or long name). Not with --label-rows.
    #[arg(long, value_name = "NAME", conflicts_with = "label_rows")]
    pub label_column: Option<String>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Roc {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The value of the state column that is the positive state (a number or a text).
    #[arg(long, default_value = "1")]
    pub positive: String,
    /// Lower test values point to the positive state (default: higher values do).
    #[arg(long)]
    pub lower_is_positive: bool,
    /// Confidence level of the interval of the area, in percent.
    #[arg(long, default_value_t = 95.0)]
    pub confidence: f64,
    /// The rule of the best cut-off: equal (sensitivity closest to specificity, as Origin) or youden (the largest
    /// sensitivity + specificity - 1).
    #[arg(long, default_value = "equal", value_parser = ["equal", "youden"])]
    pub cutpoint: String,
    /// Mark the best cut-off on the graph.
    #[arg(long)]
    pub mark_cutpoint: bool,
    /// Speed Mode: cut-offs at the bounds of 100 equal intervals of the test variable.
    #[arg(long)]
    pub speed: bool,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Manhattan {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The significance level drawn as a line.
    #[arg(long, default_value_t = 5e-8)]
    pub threshold: f64,
    /// Colour every group from the palette instead of two alternating colours.
    #[arg(long)]
    pub palette: bool,
    /// A gap between groups, in percent of the summed group spans.
    #[arg(long, default_value_t = 0.0)]
    pub gap: f64,
    /// Label the points at or above the line with their position.
    #[arg(long)]
    pub label_hits: bool,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct FactorialDesign {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Number of factors.
    #[arg(long, default_value_t = 3)]
    pub factors: usize,
    /// p of a 2^(k-p) fraction (0: full design).
    #[arg(long, default_value_t = 0)]
    pub fraction: usize,
    #[arg(long, default_value_t = 1)]
    pub replicates: usize,
    #[arg(long, default_value_t = 0)]
    pub center_points: usize,
    /// Keep the standard order instead of shuffling the runs.
    #[arg(long)]
    pub no_randomize: bool,
    /// Seed of the run order.
    #[arg(long, default_value_t = 1)]
    pub seed: u64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct MonteCarlo {
    #[command(flatten)]
    pub target: TargetArgs,
    /// An input, as name=normal(10,1) (repeat for each input).
    #[arg(long = "input", required = true, value_name = "NAME=DIST")]
    pub inputs: Vec<String>,
    /// The output as an expression of the input names.
    #[arg(long)]
    pub formula: String,
    #[arg(long, default_value_t = 10000)]
    pub samples: usize,
    #[arg(long, default_value_t = 1)]
    pub seed: u64,
    /// Lower specification limit of the output.
    #[arg(long)]
    pub lsl: Option<f64>,
    /// Upper specification limit of the output.
    #[arg(long)]
    pub usl: Option<f64>,
    /// Optimize: move this input's centre between LOW and HIGH to the best setting (repeat, at most 4).
    #[arg(long = "optimize", value_name = "NAME=LOW:HIGH")]
    pub optimize: Vec<String>,
    /// The optimisation aims the output's mean at this value with the least spread (default: the highest Cpk).
    #[arg(long)]
    pub aim: Option<f64>,
    /// Correlate two inputs' normal scores, as A,B=R (repeat for each pair).
    #[arg(long = "correlation", value_name = "A,B=R")]
    pub correlations: Vec<String>,
    /// Do not make the histogram of the output.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct MixtureDesign {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Number of components q.
    #[arg(long, default_value_t = 3)]
    pub components: usize,
    /// Simplex centroid instead of the simplex lattice.
    #[arg(long)]
    pub centroid_design: bool,
    /// Lattice degree m.
    #[arg(long, default_value_t = 2)]
    pub degree: usize,
    /// Add the axial check blends.
    #[arg(long)]
    pub axial: bool,
    /// Add the overall centroid.
    #[arg(long)]
    pub centroid: bool,
    #[arg(long, default_value_t = 1)]
    pub replicates: usize,
    /// The totals the components add up to, comma separated (one design per total).
    #[arg(long, value_delimiter = ',', default_value = "1")]
    pub totals: Vec<f64>,
    /// Lower bound of each component, comma separated (default all 0).
    #[arg(long, value_delimiter = ',')]
    pub lower: Vec<f64>,
    /// Keep the standard order instead of shuffling the runs.
    #[arg(long)]
    pub no_randomize: bool,
    /// Seed of the run order.
    #[arg(long, default_value_t = 1)]
    pub seed: u64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct FactorialEffects {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
    /// Also draw a half-normal plot of the effects, with the active ones named.
    #[arg(long)]
    pub half_normal: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct SplitPlotDesign {
    #[command(flatten)]
    pub target: TargetArgs,
    #[arg(long, default_value_t = 1)]
    pub whole_plot_factors: usize,
    #[arg(long, default_value_t = 2)]
    pub subplot_factors: usize,
    /// Replicates of the whole plots.
    #[arg(long, default_value_t = 2)]
    pub replicates: usize,
    /// Keep the standard order instead of shuffling plots and subplots.
    #[arg(long)]
    pub no_randomize: bool,
    #[arg(long, default_value_t = 1)]
    pub seed: u64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct SplitPlotEffects {
    #[command(flatten)]
    pub target: TargetArgs,
    /// How many of the factor columns (the first ones) are whole-plot factors.
    #[arg(long, default_value_t = 1)]
    pub whole_plot_factors: usize,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Randomforest {
    #[command(flatten)]
    pub target: TargetArgs,
    /// auto (classes for a text response), classification or regression.
    #[arg(long, default_value = "auto")]
    pub task: String,
    /// Number of trees.
    #[arg(long, default_value_t = 100)]
    pub trees: usize,
    /// Predictors tried at each node (0: sqrt p for classes, p/3 for values).
    #[arg(long, default_value_t = 0)]
    pub mtry: usize,
    /// Smallest leaf (0: 1 for classes, 5 for values).
    #[arg(long, default_value_t = 0)]
    pub min_leaf: usize,
    /// Depth limit (0: none).
    #[arg(long, default_value_t = 0)]
    pub max_depth: usize,
    /// Seed of the random draws.
    #[arg(long, default_value_t = 1)]
    pub seed: u64,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Arima {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Autoregressive order.
    #[arg(long, default_value_t = 1)]
    pub p: usize,
    /// Differences.
    #[arg(long, default_value_t = 0)]
    pub d: usize,
    /// Moving-average order.
    #[arg(long, default_value_t = 0)]
    pub q: usize,
    /// Leave out the constant (the mean of the differenced series).
    #[arg(long)]
    pub no_constant: bool,
    /// Steps to forecast.
    #[arg(long, default_value_t = 10)]
    pub horizon: usize,
    /// Confidence level of the forecast bands, in percent.
    #[arg(long, default_value_t = 95.0)]
    pub confidence: f64,
    /// Choose p and q by the smallest AIC, up to --max-p and --max-q (--p and --q are then ignored).
    #[arg(long)]
    pub auto: bool,
    /// Largest AR order tried with --auto.
    #[arg(long, default_value_t = 3)]
    pub max_p: usize,
    /// Largest MA order tried with --auto.
    #[arg(long, default_value_t = 3)]
    pub max_q: usize,
    /// Seasonal AR order P (with --period).
    #[arg(long, default_value_t = 0)]
    pub sp: usize,
    /// Seasonal differences D (with --period).
    #[arg(long, default_value_t = 0)]
    pub sd: usize,
    /// Seasonal MA order Q (with --period).
    #[arg(long, default_value_t = 0)]
    pub sq: usize,
    /// The seasonal period s (points per season).
    #[arg(long, default_value_t = 0)]
    pub period: usize,
    /// How the coefficients are estimated: css (conditional sum of squares) or ml (exact maximum likelihood).
    #[arg(long, default_value = "css", value_parser = ["css", "ml"])]
    pub method: String,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Forecast {
    #[command(flatten)]
    pub target: TargetArgs,
    /// simple, holt, additive (Holt-Winters) or multiplicative (Holt-Winters).
    #[arg(long, default_value = "holt")]
    pub model: String,
    /// Points per season (Holt-Winters).
    #[arg(long, default_value_t = 12)]
    pub period: usize,
    /// Fixed smoothing constants alpha[,beta[,gamma]] (default: fitted by least squares).
    #[arg(long)]
    pub constants: Option<String>,
    /// Steps to forecast.
    #[arg(long, default_value_t = 10)]
    pub horizon: usize,
    /// Damp the trend, with the damping factor fitted in [0.8, 0.98] (or given by --phi).
    #[arg(long)]
    pub damped: bool,
    /// The damping factor, in (0, 1] (implies --damped).
    #[arg(long)]
    pub phi: Option<f64>,
    /// Level of the prediction intervals, in percent.
    #[arg(long, default_value_t = 95.0)]
    pub confidence: f64,
    /// Initial states: heuristic (from the first values; Origin's "Averaging First Period" for a season), estimated
    /// (least squares), regression (all values over time; for a season Origin's "Intercept Difference between
    /// Groups") or detrended (a season's "Fitting Detrended Data").
    #[arg(long, default_value = "heuristic", value_parser = ["heuristic", "estimated", "regression", "detrended"])]
    pub initial: String,
    /// Take the initial states from the first K values only: their mean (simple) or their regression over time
    /// (Origin's "Number of Points to Initialize"; implies --initial regression).
    #[arg(long, value_name = "K")]
    pub init_points: Option<usize>,
    /// Take the smoothing constants from the best ARIMA model instead of least squares of the one-step forecasts,
    /// after Origin's "Optimal ARIMA": ARIMA(0,1,1) by unconditional least squares (simple) or ARIMA(0,2,2) by its
    /// exact likelihood (holt without a damped trend). Origin's own search can stop a little earlier.
    #[arg(long, conflicts_with = "constants")]
    pub arima_constants: bool,
    /// Update the season against the level after the value (new, as Origin) or before it (old, as statsmodels).
    #[arg(long, default_value = "new", value_parser = ["new", "old"])]
    pub season_level: String,
    /// Draw the smoothed values instead of the one-step forecasts.
    #[arg(long)]
    pub plot_smoothed: bool,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct TrendAnalysis {
    #[command(flatten)]
    pub target: TargetArgs,
    /// linear, quadratic, exponential (y = B0 B1^t) or logistic (y = 1 / (B0 + B1 B2^t)).
    #[arg(long, default_value = "linear", value_parser = ["linear", "quadratic", "exponential", "logistic"])]
    pub model: String,
    /// Steps to forecast.
    #[arg(long, default_value_t = 0)]
    pub horizon: usize,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct MovingAverage {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Values per average.
    #[arg(long, default_value_t = 3)]
    pub length: usize,
    /// Put each average at the centre of its values instead of at the last of them.
    #[arg(long)]
    pub centre: bool,
    /// Steps to forecast.
    #[arg(long, default_value_t = 0)]
    pub horizon: usize,
    /// Level of the limits around the forecasts, in percent.
    #[arg(long, default_value_t = 95.0)]
    pub confidence: f64,
    /// Draw the one-step forecasts instead of the averages.
    #[arg(long)]
    pub plot_fits: bool,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Stationarity {
    #[command(flatten)]
    pub target: TargetArgs,
    /// ADF deterministic terms: constant, trend or none.
    #[arg(long, default_value = "constant")]
    pub adf_terms: String,
    /// ADF lagged differences (default: chosen by AIC).
    #[arg(long)]
    pub adf_lags: Option<usize>,
    /// KPSS null hypothesis: level or trend.
    #[arg(long, default_value = "level")]
    pub kpss_null: String,
    /// KPSS autocovariance lags (default ceil(12 (n/100)^(1/4))).
    #[arg(long)]
    pub kpss_lags: Option<usize>,
    /// KPSS lags by Hobijn et al.'s automatic rule (statsmodels' nlags="auto") instead of the length rule.
    #[arg(long, conflicts_with = "kpss_lags")]
    pub kpss_auto: bool,
    /// Also the Phillips-Perron test, with the ADF terms (not in the default output).
    #[arg(long)]
    pub pp: bool,
    /// Autocovariance lags of the Phillips-Perron long-run variance (default ceil(12 (n/100)^(1/4))); needs --pp.
    #[arg(long, requires = "pp")]
    pub pp_lags: Option<usize>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Decompose {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Points per season (12 for monthly data with a yearly pattern).
    #[arg(long, default_value_t = 12)]
    pub period: usize,
    /// additive or multiplicative.
    #[arg(long, default_value = "additive")]
    pub model: String,
    /// line (a trend line and medians per season, as Origin) or classical (the centred moving average as the trend
    /// and means per season).
    #[arg(long, default_value = "line", value_parser = ["line", "classical"])]
    pub method: String,
    /// No trend, only a season about the mean (method line).
    #[arg(long)]
    pub seasonal_only: bool,
    /// Steps to forecast (method line).
    #[arg(long, default_value_t = 0)]
    pub horizon: usize,
    /// Decompose by STL (loess) instead (additive).
    #[arg(long)]
    pub stl: bool,
    /// The STL seasonal smoother's length (odd, at least 3).
    #[arg(long, default_value_t = 7)]
    pub stl_seasonal: usize,
    /// STL robustness passes against outliers.
    #[arg(long)]
    pub robust: bool,
    /// Do not make the graphs.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Acf {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The largest lag (default min(10 log10 n, n - 1)).
    #[arg(long)]
    pub lags: Option<usize>,
    /// Confidence level of the bounds, in percent.
    #[arg(long, default_value_t = 95.0)]
    pub confidence: f64,
    /// Do not make the graphs.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Lifedist {
    #[command(flatten)]
    pub target: TargetArgs,
    /// weibull, lognormal, exponential or normal.
    #[arg(long, default_value = "weibull")]
    pub distribution: String,
    /// The value of the censor column that marks a censored case.
    #[arg(long, default_value = "1")]
    pub censor: String,
    /// Do not make the graphs.
    #[arg(long)]
    pub no_graph: bool,
    /// The last --y column holds each row's frequency (count).
    #[arg(long)]
    pub frequency: bool,
    /// Draw the confidence limits of the percentile times on the probability plot (T366).
    #[arg(long)]
    pub band: bool,
    /// Level of those confidence limits, in percent.
    #[arg(long, default_value_t = 95.0)]
    pub confidence: f64,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Stability {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Lower specification limit.
    #[arg(long)]
    pub lsl: Option<f64>,
    /// Upper specification limit.
    #[arg(long)]
    pub usl: Option<f64>,
    /// Confidence level of the bounds, in percent.
    #[arg(long, default_value_t = 95.0)]
    pub confidence: f64,
    /// Significance level of the poolability tests.
    #[arg(long, default_value_t = 0.25)]
    pub alpha: f64,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Qpcr {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The control group (default: the first group).
    #[arg(long, default_value = "")]
    pub control: String,
    /// Amplification factor of the target (2 = 100 % efficiency).
    #[arg(long, default_value_t = 2.0)]
    pub e_target: f64,
    /// Amplification factor of the reference.
    #[arg(long, default_value_t = 2.0)]
    pub e_reference: f64,
    /// One amplification factor per reference gene, in column order (T616), such as `1.95,2.02`; replaces
    /// --e-reference.
    #[arg(long, value_delimiter = ',')]
    pub e_references: Vec<f64>,
    /// Confidence level of the ratio interval, in percent.
    #[arg(long, default_value_t = 95.0)]
    pub confidence: f64,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct QpcrCurve {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Western {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The control group (default: the first group).
    #[arg(long, default_value = "")]
    pub control: String,
    /// Background subtracted from both bands.
    #[arg(long, default_value_t = 0.0)]
    pub background: f64,
    /// Confidence level of the fold-change interval, in percent.
    #[arg(long, default_value_t = 95.0)]
    pub confidence: f64,
    /// Run the statistics on log2 fold changes (geometric means; T621).
    #[arg(long)]
    pub log2: bool,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Cox {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The value of the censor column that marks a censored case.
    #[arg(long, default_value = "1")]
    pub censor: String,
    /// Confidence level of the hazard-ratio intervals, in percent.
    #[arg(long, default_value_t = 95.0)]
    pub confidence: f64,
    /// Tied failure times: breslow or efron.
    #[arg(long, default_value = "breslow")]
    pub ties: String,
    /// A stratum column follows the censor column (before the frequency).
    #[arg(long)]
    pub strata: bool,
    /// Also draw the survival at these covariate values, comma-separated, one per covariate.
    #[arg(long, value_delimiter = ',', allow_negative_numbers = true)]
    pub at: Option<Vec<f64>>,
    /// Write the martingale, deviance and Schoenfeld residuals.
    #[arg(long)]
    pub residuals: bool,
    /// Test the proportional-hazards assumption (Grambsch-Therneau).
    #[arg(long)]
    pub ph_test: bool,
    /// The time scale of the proportional-hazards test: rank, km, identity or log.
    #[arg(long, default_value = "rank", value_parser = ["rank", "km", "identity", "log"])]
    pub ph_transform: String,
    /// With --ph-test: a graph of the scaled Schoenfeld residuals of each covariate against the test's time scale, with
    /// their least-squares line and the coefficient dotted (one graph per covariate). Independent of --no-graph, which
    /// turns off the survival graph only.
    #[arg(long, requires = "ph_test")]
    pub ph_graph: bool,
    /// Reference levels of text covariates, comma-separated: a text covariate with one of them is compared
    /// against it (default: its first level).
    #[arg(long, value_delimiter = ',')]
    pub reference: Vec<String>,
    /// Numeric covariates to take as factors (one indicator per value), comma-separated column names.
    #[arg(long, value_delimiter = ',')]
    pub as_factor: Vec<String>,
    /// Interaction terms A*B of two covariates (column names), comma-separated or repeated.
    #[arg(long = "interaction", value_delimiter = ',')]
    pub interactions: Vec<String>,
    /// The last --y column holds each row's frequency (count).
    #[arg(long)]
    pub frequency: bool,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Lifereg {
    #[command(flatten)]
    pub target: TargetArgs,
    /// weibull, lognormal or exponential.
    #[arg(long, default_value = "weibull")]
    pub distribution: String,
    /// The value of the censor column that marks a censored case.
    #[arg(long, default_value = "1")]
    pub censor: String,
    /// The last --y column holds each row's frequency (count).
    #[arg(long)]
    pub frequency: bool,
    /// Percentile lives to predict, in percent, comma-separated.
    #[arg(long, value_delimiter = ',', default_values_t = [10.0, 50.0, 90.0])]
    pub percentiles: Vec<f64>,
    /// The covariate values of the prediction, comma-separated, one per covariate (default: their means).
    #[arg(long, value_delimiter = ',', allow_negative_numbers = true)]
    pub at: Option<Vec<f64>>,
    /// A further covariate setting to predict at, comma-separated (repeat for each).
    #[arg(long = "also-at", value_name = "V,V..", allow_hyphen_values = true)]
    pub also_at: Vec<String>,
    /// Draw the percentile lives against the first covariate (the others at their means).
    #[arg(long)]
    pub graph: bool,
    /// With --graph: the covariate to draw against, by its short name, long name or label, or a design column such as
    /// `A: mid` (T509); the others stay at their means.
    #[arg(long, value_name = "COLUMN", default_value = "", requires = "graph")]
    pub graph_against: String,
    /// Level of the percentile intervals, in percent.
    #[arg(long, default_value_t = 95.0)]
    pub confidence: f64,
    /// The last two --y columns are the start and end of each failure window (as lifedist-interval) instead of
    /// the time and censor columns.
    #[arg(long)]
    pub windows: bool,
    /// Write the standardized and Cox-Snell residuals of each case.
    #[arg(long)]
    pub residuals: bool,
    /// Draw a probability plot of the Cox-Snell residuals against the exponential line (time and censor data).
    #[arg(long)]
    pub residual_plot: bool,
    /// Reference levels of text covariates, comma-separated: a text covariate with one of them is compared
    /// against it (default: its first level).
    #[arg(long, value_delimiter = ',')]
    pub reference: Vec<String>,
    /// Numeric covariates to take as factors (one indicator per value), comma-separated column names.
    #[arg(long, value_delimiter = ',')]
    pub as_factor: Vec<String>,
    /// Interaction terms A*B of two covariates (column names), comma-separated or repeated.
    #[arg(long = "interaction", value_delimiter = ',')]
    pub interactions: Vec<String>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Turnbull {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
    /// The last --y column holds each row's frequency (count).
    #[arg(long)]
    pub frequency: bool,
    /// Level of the survival's confidence limits, in percent.
    #[arg(long, default_value_t = 95.0)]
    pub confidence: f64,
    /// Draw the confidence limits on the survival graph.
    #[arg(long)]
    pub band: bool,
    /// The survival's limits: linear (plus and minus z standard errors) or loglog.
    #[arg(long, default_value = "linear", value_parser = ["linear", "loglog"])]
    pub limits: String,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct LifedistInterval {
    #[command(flatten)]
    pub target: TargetArgs,
    /// weibull, lognormal, exponential or normal.
    #[arg(long, default_value = "weibull")]
    pub distribution: String,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
    /// The last --y column holds each row's frequency (count).
    #[arg(long)]
    pub frequency: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Capability {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Lower specification limit.
    #[arg(long)]
    pub lsl: Option<f64>,
    /// Upper specification limit.
    #[arg(long)]
    pub usl: Option<f64>,
    /// Subgroup size for the within deviation (1: individual values).
    #[arg(long, default_value_t = 1)]
    pub subgroup: usize,
    /// The within deviation. Subgroups: pooled (the pooled standard deviation), ranges (R bar / d2) or sbar (the
    /// mean subgroup standard deviation over c4). Individual values: ranges (the mean moving range over d2), median
    /// (the median moving range over d4) or mssd (the mean squared successive difference). auto: pooled for
    /// subgroups, ranges for individual values.
    #[arg(long, default_value = "auto")]
    pub within: String,
    /// normal, lognormal, weibull, boxcox or johnson (normal after a Box-Cox or Johnson transformation).
    #[arg(long, default_value = "normal")]
    pub model: String,
    /// Box-Cox: this lambda instead of the one with the least deviation.
    #[arg(long, allow_negative_numbers = true)]
    pub lambda: Option<f64>,
    /// The target for Cpm, CCpk and the t test of the mean.
    #[arg(long, allow_negative_numbers = true)]
    pub cpm_target: Option<f64>,
    /// Confidence level of the intervals, in percent.
    #[arg(long, default_value_t = 95.0)]
    pub confidence: f64,
    /// One-sided confidence bounds instead of two-sided intervals (a level above 50): lower ones of the indices,
    /// upper ones of the parts per million.
    #[arg(long)]
    pub one_sided: bool,
    /// The last --y column holds subgroup IDs: consecutive rows with the same ID form a subgroup.
    #[arg(long)]
    pub subgroup_column: bool,
    #[command(flatten)]
    pub options: CapabilityArgs,
    /// Do not make the graphs.
    #[arg(long)]
    pub no_graph: bool,
}

/// Gage Study (T795): crossed R&R by ANOVA or by Xbar and R, nested R&R, Type 1 study, or linearity and bias. The columns are
/// the --y columns in order: part, operator, measurement (Type 1: the measurements; linearity: part, reference,
/// measurement).
#[derive(Args, Debug)]
#[group(skip)]
pub struct Gage {
    #[command(flatten)]
    pub target: TargetArgs,
    /// crossed (ANOVA), xbar-r (crossed by Xbar and R), nested, type1 or linearity.
    #[arg(long, default_value = "crossed")]
    pub kind: String,
    /// The number of standard deviations of the study variation (6).
    #[arg(long, default_value_t = 6.0)]
    pub study_k: f64,
    /// The tolerance (USL - LSL); leaving it off leaves out %Tolerance, Cg and Cgk.
    #[arg(long)]
    pub tolerance: Option<f64>,
    /// The historical standard deviation of the process (used when it is larger than the gage's).
    #[arg(long)]
    pub historical_sd: Option<f64>,
    /// Level of the interaction test: an interaction with p at or above it is left out (crossed ANOVA).
    #[arg(long, default_value_t = 0.05)]
    pub alpha: f64,
    /// Type 1 and the bias: the reference value (required for type1).
    #[arg(long, allow_negative_numbers = true)]
    pub reference: Option<f64>,
    /// Type 1: K, the percent of the tolerance used for Cg and Cgk (20).
    #[arg(long, default_value_t = 20.0)]
    pub k_percent: f64,
    /// Type 1: the gage resolution, compared with 5 % of the tolerance.
    #[arg(long)]
    pub resolution: Option<f64>,
    /// Linearity: the process variation (6 SD); leaves out Linearity and %Linearity without it.
    #[arg(long)]
    pub process_variation: Option<f64>,
    /// Linearity: the repeatability from the sample ranges (d2*) instead of the sample SD.
    #[arg(long)]
    pub range_method: bool,
    /// Do not make the graphs.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Controlchart {
    #[command(flatten)]
    pub target: TargetArgs,
    #[command(flatten)]
    pub chart: Box<ControlChartArgs>,
    /// Do not make the graphs.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Rarechart {
    #[command(flatten)]
    pub target: TargetArgs,
    /// g (counts between events) or t (times between events).
    #[arg(long, default_value = "g")]
    pub chart: String,
    /// G chart limits: probability (geometric quantiles) or sigma (gbar +- k sqrt(gbar (gbar + 1))).
    #[arg(long, default_value = "probability")]
    pub limits: String,
    /// T chart distribution: weibull or exponential.
    #[arg(long, default_value = "weibull")]
    pub distribution: String,
    /// The limits are at this many sigmas (or the matching normal tail probability).
    #[arg(long, default_value_t = 3.0)]
    pub sigma: f64,
    /// Do not make the graphs.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Timepivot {
    #[command(flatten)]
    pub target: TargetArgs,
    /// minute, hour, day, week (from Monday), month, quarter or year.
    #[arg(long, default_value = "day")]
    pub period: String,
    /// sum, mean, count, min, max or median.
    #[arg(long, default_value = "mean")]
    pub stat: String,
    /// How many periods make one group (15 with --period minute: quarter hours).
    #[arg(long, default_value_t = 1)]
    pub every: u32,
    /// The month (1 to 12) a fiscal year starts in, for months, quarters and years.
    #[arg(long, default_value_t = 1)]
    pub fiscal_start: u32,
    /// A second grouping within each period: minute (of the hour), hour, weekday, monthday (day of the month) or month
    /// (one column per group).
    #[arg(long)]
    pub by: Option<String>,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Binscatter {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The number of bins.
    #[arg(long, default_value_t = 10)]
    pub bins: usize,
    /// Bins of equal width instead of equal counts.
    #[arg(long)]
    pub equal_width: bool,
    /// Bins of this width, with edges at its multiples (instead of --bins).
    #[arg(long, conflicts_with = "equal_width")]
    pub width: Option<f64>,
    /// Error bars on the bin means: none, sd, se or ci (95 % confidence interval).
    #[arg(long, default_value = "none", value_parser = ["none", "sd", "se", "ci"])]
    pub error: String,
    /// Draw the least-squares line of the data.
    #[arg(long)]
    pub fit: bool,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Changepoint {
    #[command(flatten)]
    pub target: TargetArgs,
    /// What changes: mean, variance or meanvar.
    #[arg(long, default_value = "mean")]
    pub change: String,
    /// The penalty per change: mbic, bic, aic, hq (Hannan-Quinn) or a number.
    #[arg(long, default_value = "mbic")]
    pub penalty: String,
    /// The fewest points in a segment (2 or more when the variance changes).
    #[arg(long, default_value_t = 2)]
    pub min_segment: usize,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Quantreg {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The quantiles, each between 0 and 1 (default 0.1,0.25,0.5,0.75,0.9).
    #[arg(long, value_delimiter = ',', default_values = ["0.1", "0.25", "0.5", "0.75", "0.9"])]
    pub quantiles: Vec<f64>,
    /// Fit without an intercept.
    #[arg(long)]
    pub no_intercept: bool,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
    /// Standard errors of the coefficients: robust (kernel sandwich), iid or none.
    #[arg(long, default_value = "robust", value_parser = ["robust", "iid", "none"])]
    pub se: String,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Kmeans {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Number of clusters.
    #[arg(long, default_value_t = 3)]
    pub clusters: usize,
    /// Upper limit of the passes of single-case moves.
    #[arg(long, default_value_t = 100)]
    pub max_passes: usize,
    /// Leave out the analysis of variance.
    #[arg(long)]
    pub no_anova: bool,
    /// Do not write the cluster of every row.
    #[arg(long)]
    pub no_membership: bool,
    /// Do not make the graph.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct KaplanMeier {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The value of the censor column that marks a censored case (a number or a text); several separated by
    /// commas, such as 0,2.
    #[arg(long, default_value = "1")]
    pub censor: String,
    /// Confidence level of the quartile and mean limits, in percent.
    #[arg(long, default_value_t = 95.0)]
    pub confidence: f64,
    /// Leave out the quartile estimates.
    #[arg(long)]
    pub no_quartiles: bool,
    /// Leave out the mean estimate.
    #[arg(long)]
    pub no_mean: bool,
    /// Log-rank test of the groups.
    #[arg(long)]
    pub log_rank: bool,
    /// Breslow test of the groups.
    #[arg(long)]
    pub breslow: bool,
    /// Tarone-Ware test of the groups.
    #[arg(long)]
    pub tarone_ware: bool,
    /// Add the confidence limits of the curves to the graph.
    #[arg(long)]
    pub band: bool,
    /// Log-log limits of the curves (with --band) instead of the linear ones.
    #[arg(long)]
    pub loglog: bool,
    /// The last --y column holds each row's frequency (count).
    #[arg(long)]
    pub frequency: bool,
    /// Columns and a graph of one minus the survival.
    #[arg(long)]
    pub one_minus: bool,
    /// Columns and a graph of the cumulative hazard, -ln S.
    #[arg(long)]
    pub hazard: bool,
    /// Columns and a graph of ln S.
    #[arg(long)]
    pub log_survival: bool,
    /// The chosen tests for every pair of three or more groups (not corrected for multiplicity).
    #[arg(long)]
    pub pairwise: bool,
    /// Do not make the survival graph.
    #[arg(long)]
    pub no_graph: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct WeibullFit {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The value of the censor column that marks a censored case; several separated by commas.
    #[arg(long, default_value = "1")]
    pub censor: String,
    /// Confidence level of the limits, in percent.
    #[arg(long, default_value_t = 95.0)]
    pub confidence: f64,
    /// Write the covariance matrix of the intercept and the scale.
    #[arg(long)]
    pub covariance: bool,
    /// Also the hazard curve.
    #[arg(long)]
    pub hazard: bool,
    /// Leave out the survival curve.
    #[arg(long)]
    pub no_survival: bool,
    /// The last --y column holds each row's frequency (count).
    #[arg(long)]
    pub frequency: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct GraphSummary {
    #[command(flatten)]
    pub target: TargetArgs,
    /// Group columns, comma-separated short or long names; each group (combination of values) is summarized
    /// on its own.
    #[arg(long, value_delimiter = ',')]
    pub groups: Vec<String>,
    /// Confidence level of the intervals, in percent.
    #[arg(long, default_value_t = 95.0)]
    pub level: f64,
    /// Graph arrangement: separate (one graph per variable and group, the default), per-variable (one graph per
    /// variable with a panel row per group), per-group (one graph per group with a row per variable) or all-in-one
    /// (one graph with a row per variable and group). Each panel row has a histogram with the normal curve, a box
    /// chart and the intervals of the mean and median; the table under the panels has the numbers of the report.
    /// A graph holds up to 40 rows; more rows continue on further graphs.
    #[arg(long, default_value = "separate")]
    pub arrangement: String,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Sort {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The column to sort by (short or long name).
    #[arg(long)]
    pub by: String,
    #[arg(long)]
    pub descending: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Filter {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The condition, in the column-formula language.
    #[arg(long = "where", value_name = "CONDITION")]
    pub condition: String,
    /// Remove the other rows from the sheet itself instead of copying the kept rows to a new sheet.
    #[arg(long)]
    pub in_place: bool,
}

#[derive(Args, Debug)]
#[group(skip)]
pub struct Append {
    /// A project (.argos, or an Origin .opj or .opju), or a data file with several sheets (Excel), read with the
    /// default import settings. A data file with one sheet cannot be appended.
    pub input: PathBuf,
    /// For a project with several workbooks: the workbook (default: the first one). Without --sheets every sheet of
    /// this workbook is taken.
    #[arg(long)]
    pub book: Option<String>,
    /// The sheets in the order of the result, by name; `[Book2]Sheet1` names a sheet of another book. Several
    /// names with commas between them, or the option several times. A name may hold a comma; where a list can be read
    /// in two ways it is refused: then give the option once for each sheet. Without it every sheet of the book is taken.
    #[arg(long, value_name = "SHEETS")]
    pub sheets: Vec<String>,
    /// Column: the sheets side by side, the columns copied after each other (default). Row: one below the other.
    #[arg(long, value_enum, default_value_t = AppendByArg::Column)]
    pub by: AppendByArg,
    /// By row: each column's data goes right after the end of the same column of the sheet before. Its default
    /// identifier is none (not sheet); an identifier given with it is refused.
    #[arg(long)]
    pub end_of_column: bool,
    /// By row: columns with the same long name (else the same short name) go together, upper and lower case alike.
    #[arg(long)]
    pub match_names: bool,
    /// Keep only the columns that all sheets have (by name: the long name, else the short name); by row they also go together by name.
    #[arg(long)]
    pub common_only: bool,
    /// What names each sheet: none, range (`[Book1]Sheet1`), book, sheet, index or label (the long name). Without
    /// it: sheet, or none with --end-of-column.
    #[arg(long, value_enum)]
    pub identifier: Option<AppendIdentifierArg>,
    /// With --identifier index: the first value and the step, as start:increment (default 1:1).
    #[arg(long, value_name = "START:STEP", default_value = "1:1", allow_hyphen_values = true)]
    pub index: String,
    /// By row: the identifier column goes first instead of last.
    #[arg(long)]
    pub identifier_first: bool,
    /// Save the project with the new sheet to this file: .opj (also when no extension is given, with a companion
    /// .opj.argos if the .opj cannot hold everything) or .argos.
    #[arg(long, value_name = "PROJECT")]
    pub save: Option<PathBuf>,
    /// Write the new sheet as delimited text (.tsv or .txt gives tabs, anything else commas).
    #[arg(long, value_name = "FILE")]
    pub export: Option<PathBuf>,
}
