//! What `argos analyze` means: the command line's parsed options turned into an analysis [`Job`]
//! and [`Target`] for [`crate::analyze::run_job`]. Nothing here prints.
//! `argos-cli` and `argos-mcp` (which builds the same options from JSON) both call it.

use crate::analyze::{Job, OperandSpec, SheetSpec, open_pair, parse_pair};
use crate::args::*;
use anyhow::{Result, anyhow, bail};
use argos_core::analysis::Wavelet;
use argos_core::analysis::{self, BaselineSpec, IntegrateSpec, InterpSpec, Tool};
use argos_core::analysis::{EstimatedParameter, EstimationPlan, IntervalSide};

pub(crate) fn tail_of(tail: TailArg) -> analysis::Tail {
    match tail {
        TailArg::Two => analysis::Tail::Two,
        TailArg::Upper => analysis::Tail::Upper,
        TailArg::Lower => analysis::Tail::Lower,
    }
}

fn family_of(family: FamilyArg) -> analysis::DistFamily {
    use analysis::DistFamily as F;
    match family {
        FamilyArg::Normal => F::Normal,
        FamilyArg::Lognormal => F::Lognormal,
        FamilyArg::Exponential => F::Exponential,
        FamilyArg::Gamma => F::Gamma,
        FamilyArg::Weibull => F::Weibull,
    }
}

fn comparison_of(comparison: ComparisonArg) -> Option<analysis::MeansComparison> {
    use analysis::MeansComparison as M;
    match comparison {
        ComparisonArg::Tukey => Some(M::Tukey),
        ComparisonArg::Bonferroni => Some(M::Bonferroni),
        ComparisonArg::Sidak => Some(M::Sidak),
        ComparisonArg::Lsd => Some(M::FisherLsd),
        ComparisonArg::Scheffe => Some(M::Scheffe),
        ComparisonArg::HolmBonferroni => Some(M::HolmBonferroni),
        ComparisonArg::HolmSidak => Some(M::HolmSidak),
        ComparisonArg::Dunnett => Some(M::Dunnett),
        ComparisonArg::None => None,
    }
}

fn filter_response(kind: FilterTypeArg) -> analysis::FilterResponse {
    match kind {
        FilterTypeArg::LowPass => analysis::FilterResponse::LowPass,
        FilterTypeArg::HighPass => analysis::FilterResponse::HighPass,
        FilterTypeArg::BandPass => analysis::FilterResponse::BandPass,
        FilterTypeArg::BandStop => analysis::FilterResponse::BandStop,
    }
}

fn freq_unit(unit: FreqUnitArg) -> analysis::FreqUnit {
    match unit {
        FreqUnitArg::Hz => analysis::FreqUnit::Hz,
        FreqUnitArg::Normalized => analysis::FreqUnit::Normalized,
    }
}

/// The multiple comparisons plot an `argos analyze anova` or `ttest` call asked for (`--comparison-plot`), checked.
pub fn comparison_plot_request(tool: &AnalyzeTool) -> Result<Option<crate::analyze::ComparisonPlotRequest>> {
    use argos_core::compplot::{BracketLabels, ComparisonErrorBar, ComparisonPlotOptions, ComparisonPlotType};
    let (plot, what) = match tool {
        AnalyzeTool::Anova(tool::Anova { plot, comparison, .. }) => {
            if plot.comparison_plot.is_some() && *comparison == Some(ComparisonArg::None) {
                bail!("--comparison-plot needs a means comparison: choose --comparison other than none");
            }
            (plot, "anova")
        }
        AnalyzeTool::Kruskal(tool::Kruskal { plot, comparisons, .. })
        | AnalyzeTool::Mediantest(tool::Mediantest { plot, comparisons, .. }) => {
            if plot.comparison_plot.is_some() && !comparisons.dunn {
                bail!("--comparison-plot needs the pairwise comparisons: add --dunn");
            }
            (plot, "rank test")
        }
        AnalyzeTool::Friedman(tool::Friedman { plot, comparisons, nemenyi, .. }) => {
            if plot.comparison_plot.is_some() && !comparisons.dunn && !nemenyi {
                bail!("--comparison-plot needs the pairwise comparisons: add --dunn or --nemenyi");
            }
            (plot, "Friedman")
        }
        // Two-sample and paired tests give a multiple comparisons plot, a one-sample test a significance plot (T519).
        AnalyzeTool::Ttest(tool::Ttest { plot, .. }) => (plot, "t-test"),
        AnalyzeTool::Anova2(tool::Anova2 { plot, comparison, no_interaction, .. }) => {
            if plot.comparison_plot.is_some() && comparison_of(*comparison).is_none() {
                bail!("--comparison-plot needs a means comparison: choose --comparison other than none");
            }
            if plot.factor == ComparisonFactorArg::Cells && *no_interaction {
                bail!("--factor cells needs the interaction (leave out --no-interaction)");
            }
            (plot, "two-way ANOVA")
        }
        _ => return Ok(None),
    };
    if plot.factor != ComparisonFactorArg::A && !matches!(tool, AnalyzeTool::Anova2(_)) {
        bail!("--factor chooses a factor of the two-way ANOVA (anova2)");
    }
    let Some(path) = &plot.comparison_plot else { return Ok(None) };
    if !(plot.threshold > 0.0 && plot.threshold <= 1.0) {
        bail!("--threshold must lie between 0 and 1, not {}", plot.threshold);
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if !matches!(ext.as_str(), "png" | "svg" | "pdf") {
        bail!("--comparison-plot writes .png, .svg or .pdf, not '{}' (for the {what} plot)", path.display());
    }
    let options = ComparisonPlotOptions {
        plot_type: match plot.plot_type {
            ComparisonPlotTypeArg::Bar => ComparisonPlotType::Bar,
            ComparisonPlotTypeArg::Box => ComparisonPlotType::Box,
            ComparisonPlotTypeArg::Violin => ComparisonPlotType::Violin,
            ComparisonPlotTypeArg::Scatter => ComparisonPlotType::Scatter,
        },
        error_bar: match plot.error_bar {
            ErrorBarArg::Sd => ComparisonErrorBar::Sd,
            ErrorBarArg::Sem => ComparisonErrorBar::Sem,
            ErrorBarArg::Ci95 => ComparisonErrorBar::Ci95,
        },
        labels: match plot.labels {
            BracketLabelsArg::Asterisks => BracketLabels::Asterisks,
            BracketLabelsArg::PValues => BracketLabels::PValues,
        },
        significant_only: !plot.all_pairs,
        threshold: plot.threshold,
        alpha: 0.05,
        pairs: Vec::new(),
        factor: match plot.factor {
            ComparisonFactorArg::A => 0,
            ComparisonFactorArg::B => 1,
            ComparisonFactorArg::Cells => 2,
        },
    };
    Ok(Some(crate::analyze::ComparisonPlotRequest { path: path.clone(), options }))
}

pub fn job_from(tool: AnalyzeTool) -> Result<(TargetArgs, Job)> {
    Ok(match tool {
        AnalyzeTool::CvCharge(tool::CvCharge { target, scan_rate, baseline }) => {
            (target, Job::Tool(Tool::CvCharge(analysis::CvChargeSpec { scan_rate, end_point_baseline: baseline })))
        }
        AnalyzeTool::Integrate(tool::Integrate { target, baseline, absolute, no_cumulative, ranges, row_ranges }) => {
            if ranges.is_empty() && row_ranges.is_empty() {
                (
                    target,
                    Job::Tool(Tool::Integrate(IntegrateSpec {
                        area_type: if absolute {
                            analysis::AreaType::Absolute
                        } else {
                            analysis::AreaType::Mathematical
                        },
                        end_point_baseline: baseline,
                        cumulative: !no_cumulative,
                    })),
                )
            } else {
                if absolute || no_cumulative {
                    bail!(
                        "--absolute and --no-cumulative do not apply to --ranges: the result table always \
                         has both the signed and the absolute area and no running integral"
                    );
                }
                let mut list = Vec::new();
                for text in &ranges {
                    let (a, b) = parse_pair::<f64>(text, "X range", "0.2:0.6")?;
                    list.push(analysis::RowRange::XBetween(a, b));
                }
                for text in &row_ranges {
                    let (a, b) = parse_pair::<usize>(text, "row range", "120:480")?;
                    list.push(analysis::RowRange::Rows(a, b));
                }
                (
                    target,
                    Job::Tool(Tool::IntegrateRanges(analysis::IntegrateRangesSpec {
                        ranges: list,
                        end_point_baseline: baseline,
                    })),
                )
            }
        }
        AnalyzeTool::SubtractRef(tool::SubtractRef { target, operand }) => {
            if operand.reference.is_none() {
                bail!("subtract-ref needs the reference curve: --ref COLUMN (use 'math --value' for a constant)");
            }
            (target, Job::Math { op: analysis::CurveOp::Subtract, operand: operand_spec(operand), column: false })
        }
        AnalyzeTool::Math(tool::Math { target, op, operand }) => {
            (target, Job::Math { op: curve_op(op), operand: operand_spec(operand), column: false })
        }
        AnalyzeTool::ColumnMath(tool::ColumnMath { target, op, operand }) => {
            (target, Job::Math { op: curve_op(op), operand: operand_spec(operand), column: true })
        }
        AnalyzeTool::Envelope(tool::Envelope { target, kind, npts }) => {
            let kind = match kind {
                EnvelopeArg::Upper => analysis::EnvelopeType::Upper,
                EnvelopeArg::Lower => analysis::EnvelopeType::Lower,
                EnvelopeArg::Both => analysis::EnvelopeType::Both,
            };
            let options = analysis::EnvelopeOptions { kind, npts };
            (target, Job::Tool(Tool::Envelope(analysis::EnvelopeSpec { options })))
        }
        AnalyzeTool::Hilbert(tool::Hilbert { target }) => (target, Job::Tool(Tool::Hilbert)),
        AnalyzeTool::Coherence(tool::Coherence {
            target,
            other,
            fft_len,
            win_len,
            overlap,
            window,
            alpha,
            beta,
            interval,
        }) => {
            let window = match window {
                CoherenceWindowArg::Rectangle => analysis::CoherenceWindow::Rectangle,
                CoherenceWindowArg::Welch => analysis::CoherenceWindow::Welch,
                CoherenceWindowArg::Triangular => analysis::CoherenceWindow::Triangular,
                CoherenceWindowArg::Bartlett => analysis::CoherenceWindow::Bartlett,
                CoherenceWindowArg::Hanning => analysis::CoherenceWindow::Hanning,
                CoherenceWindowArg::Hamming => analysis::CoherenceWindow::Hamming,
                CoherenceWindowArg::Blackman => analysis::CoherenceWindow::Blackman,
                CoherenceWindowArg::Gaussian => analysis::CoherenceWindow::Gaussian { alpha },
                CoherenceWindowArg::Kaiser => analysis::CoherenceWindow::Kaiser { beta },
            };
            let options = analysis::CoherenceOptions { fft_len, win_len, overlap, window, interval };
            (target, Job::Coherence { other, options })
        }
        AnalyzeTool::Decimate(tool::Decimate { target, factor, filter, order }) => {
            let filter = match filter {
                DecimateFilterArg::None => analysis::DecimateFilter::None,
                DecimateFilterArg::Ave => analysis::DecimateFilter::MovingAverage,
                DecimateFilterArg::Fir => analysis::DecimateFilter::Fir,
            };
            let options = analysis::DecimateOptions { factor, filter, order };
            (target, Job::Tool(Tool::Decimate(analysis::DecimateSpec { options })))
        }
        AnalyzeTool::WaveletDecompose(tool::WaveletDecompose { target, wavelet, ext }) => {
            let spec = analysis::WaveletDecomposeSpec { wavelet: wavelet_arg(&wavelet)?, extension: wavelet_ext(ext) };
            (target, Job::Tool(Tool::WaveletDecompose(spec)))
        }
        AnalyzeTool::WaveletMultiScale(tool::WaveletMultiScale { target, wavelet, ext, level }) => {
            let spec = analysis::MultiScaleSpec { wavelet: wavelet_arg(&wavelet)?, extension: wavelet_ext(ext), level };
            (target, Job::Tool(Tool::WaveletMultiScale(spec)))
        }
        AnalyzeTool::WaveletReconstruct(tool::WaveletReconstruct { target, detail, wavelet, ext }) => {
            (target, Job::WaveletReconstruct { detail, wavelet: wavelet_arg(&wavelet)?, extension: wavelet_ext(ext) })
        }
        AnalyzeTool::ContinuousWavelet(tool::ContinuousWavelet {
            target,
            scales,
            wavelet,
            param,
            pseudo_frequency,
            coefficient_matrix,
        }) => {
            let wavelet = match wavelet {
                CwtWaveletArg::Morlet => analysis::CwtWavelet::Morlet,
                CwtWaveletArg::Dgauss => analysis::CwtWavelet::DGauss,
                CwtWaveletArg::Mexhat => analysis::CwtWavelet::MexHat,
            };
            let outputs = argos_core::cwt_outputs::CwtOutputs { pseudo_frequency, coefficient_matrix };
            (target, Job::ContinuousWavelet { scales, wavelet, param, outputs })
        }
        AnalyzeTool::WaveletDenoise(tool::WaveletDenoise { target, wavelet, ext, threshold, level, percent }) => {
            let threshold = match threshold {
                WaveletThresholdArg::Custom => analysis::WaveletThresholdKind::Custom,
                WaveletThresholdArg::Sqtwolog => analysis::WaveletThresholdKind::SqtwoLog,
            };
            let spec = analysis::WaveletDenoiseSpec {
                wavelet: wavelet_arg(&wavelet)?,
                extension: wavelet_ext(ext),
                threshold,
                level,
                percent,
            };
            (target, Job::Tool(Tool::WaveletDenoise(spec)))
        }
        AnalyzeTool::WaveletSmooth(tool::WaveletSmooth { target, wavelet, ext, cutoff }) => {
            let spec =
                analysis::WaveletSmoothSpec { wavelet: wavelet_arg(&wavelet)?, extension: wavelet_ext(ext), cutoff };
            (target, Job::Tool(Tool::WaveletSmooth(spec)))
        }
        AnalyzeTool::IirFilter(tool::IirFilter {
            target,
            kind,
            method,
            order,
            minimum,
            unit,
            fs,
            cutoff,
            cutoff2,
            pass,
            pass2,
            stop,
            stop2,
            ripple,
            attenuation,
            forward_backward,
            sos,
            zpk,
            state_space,
            coefficients,
        }) => {
            let spec = analysis::IirSpec {
                response: filter_response(kind),
                method: match method {
                    IirMethodArg::Butterworth => analysis::IirMethod::Butterworth,
                    IirMethodArg::Chebyshev1 => analysis::IirMethod::Chebyshev1,
                    IirMethodArg::Chebyshev2 => analysis::IirMethod::Chebyshev2,
                    IirMethodArg::Elliptic => analysis::IirMethod::Elliptic,
                },
                order: if minimum { None } else { Some(order) },
                unit: freq_unit(unit),
                sample_frequency: fs,
                cutoff,
                cutoff2,
                pass,
                pass2,
                stop,
                stop2,
                passband_ripple: ripple,
                stopband_attenuation: attenuation,
                forward_backward,
                outputs: analysis::IirOutputs { sos, zpk, state_space, coefficients },
                ..Default::default()
            };
            (target, Job::Tool(Tool::IirFilter(spec)))
        }
        AnalyzeTool::IirApply(tool::IirApply {
            target,
            filter,
            filter_file,
            filter_book,
            filter_sheet,
            coefficients,
            forward_backward,
        }) => {
            let from = SheetSpec { file: filter_file, book: filter_book, sheet: filter_sheet };
            let structure = match coefficients {
                true => analysis::FilterStructure::Coefficients,
                false => analysis::FilterStructure::Sos,
            };
            (target, Job::IirApply { from, columns: filter, structure, forward_backward })
        }
        AnalyzeTool::FirFilter(tool::FirFilter {
            target,
            kind,
            method,
            order,
            minimum,
            window,
            window_param,
            no_scale,
            unit,
            fs,
            cutoff,
            cutoff2,
            pass,
            pass2,
            stop,
            stop2,
            pass_weight,
            stop_weight,
            magnitude_unit,
            ripple,
            attenuation,
            forward_backward,
        }) => {
            use analysis::FirWindow as W;
            let window = match window {
                FirWindowArg::Bartlett => W::Bartlett,
                FirWindowArg::BartlettHanning => W::BartlettHanning,
                FirWindowArg::Blackman => W::Blackman,
                FirWindowArg::BlackmanHarris => W::BlackmanHarris,
                FirWindowArg::Bohman => W::Bohman,
                FirWindowArg::Chebyshev => W::Chebyshev,
                FirWindowArg::FlatTop => W::FlatTop,
                FirWindowArg::Gaussian => W::Gaussian,
                FirWindowArg::Hamming => W::Hamming,
                FirWindowArg::Hanning => W::Hanning,
                FirWindowArg::Kaiser => W::Kaiser,
                FirWindowArg::Nuttall => W::Nuttall,
                FirWindowArg::Parzen => W::Parzen,
                FirWindowArg::Rectangle => W::Rectangle,
                FirWindowArg::Taylor => W::Taylor,
                FirWindowArg::Triangular => W::Triangular,
                FirWindowArg::Tukey => W::Tukey,
            };
            let spec = analysis::FirSpec {
                response: filter_response(kind),
                method: match method {
                    FirMethodArg::LeastSquares => analysis::FirMethod::LeastSquares,
                    FirMethodArg::Window => analysis::FirMethod::Window,
                },
                order: if minimum { None } else { Some(order) },
                window,
                window_param,
                scale_passband: !no_scale,
                unit: freq_unit(unit),
                sample_frequency: fs,
                cutoff,
                cutoff2,
                pass,
                pass2,
                stop,
                stop2,
                pass_weight,
                stop_weight,
                magnitude_unit: match magnitude_unit {
                    MagnitudeUnitArg::Db => analysis::MagnitudeUnit::Db,
                    MagnitudeUnitArg::Linear => analysis::MagnitudeUnit::Linear,
                },
                passband_ripple: ripple,
                stopband_attenuation: attenuation,
                forward_backward,
            };
            (target, Job::Tool(Tool::FirFilter(spec)))
        }
        AnalyzeTool::FftFilter(tool::FftFilter {
            target,
            kind,
            cutoff,
            freq1,
            freq2,
            threshold,
            pass,
            stop,
            no_offset,
            interval,
        }) => {
            let kind = match kind {
                FftFilterArg::LowPass => analysis::FftFilterType::LowPass,
                FftFilterArg::HighPass => analysis::FftFilterType::HighPass,
                FftFilterArg::BandPass => analysis::FftFilterType::BandPass,
                FftFilterArg::BandBlock => analysis::FftFilterType::BandBlock,
                FftFilterArg::Threshold => analysis::FftFilterType::Threshold,
                FftFilterArg::Parabolic => analysis::FftFilterType::LowPassParabolic,
            };
            let options = analysis::FftFilterOptions {
                kind,
                cutoff,
                freq1,
                freq2,
                threshold,
                pass,
                stop,
                keep_offset: !no_offset,
            };
            (target, Job::Tool(Tool::FftFilter(analysis::FftFilterSpec { options, interval })))
        }
        AnalyzeTool::XyzTraceInterp(tool::XyzTraceInterp { target, method, points }) => {
            let method = match method {
                TraceMethodArg::Linear => analysis::TraceMethod::Linear,
                TraceMethodArg::Spline => analysis::TraceMethod::CubicSpline,
                TraceMethodArg::Bspline => analysis::TraceMethod::CubicBSpline,
            };
            (target, Job::Tool(Tool::XyzTraceInterp(analysis::TraceInterpSpec { method, points })))
        }
        AnalyzeTool::TraceInterp(tool::TraceInterp { target, method, points }) => {
            let method = match method {
                TraceMethodArg::Linear => analysis::TraceMethod::Linear,
                TraceMethodArg::Spline => analysis::TraceMethod::CubicSpline,
                TraceMethodArg::Bspline => analysis::TraceMethod::CubicBSpline,
            };
            (target, Job::Tool(Tool::TraceInterp(analysis::TraceInterpSpec { method, points })))
        }
        AnalyzeTool::Ifft(tool::Ifft {
            target,
            imaginary,
            interval,
            no_shift,
            no_unwrap,
            science,
            window,
            correction,
            undo_window,
            graphs,
        }) => {
            let options = analysis::IfftOptions {
                interval: interval.unwrap_or(1.0),
                shift: !no_shift,
                unwrap: !no_unwrap,
                science,
                window: fft_window(window),
                correction: fft_correction(correction),
                undo_window,
            };
            let spec = analysis::IfftSpec {
                options,
                auto_interval: interval.is_none(),
                graphs: fft_graphs(&graphs),
                ..Default::default()
            };
            (target, Job::Ifft { imaginary, spec })
        }
        AnalyzeTool::Fft(tool::Fft {
            target,
            imaginary,
            interval,
            window,
            correction,
            normalize,
            two_sided,
            one_sided,
            no_shift,
            no_unwrap,
            science,
            power,
            graphs,
        }) => {
            let options = analysis::FftOptions {
                interval: interval.unwrap_or(1.0),
                window: fft_window(window),
                correction: fft_correction(correction),
                normalize,
                two_sided,
                shift: !no_shift,
                unwrap: !no_unwrap,
                science,
                power: match power {
                    FftPowerArg::Msa => analysis::PowerNorm::Msa,
                    FftPowerArg::Ssa => analysis::PowerNorm::Ssa,
                    FftPowerArg::Tisa => analysis::PowerNorm::Tisa,
                },
            };
            let spec = analysis::FftSpec {
                options,
                auto_interval: interval.is_none(),
                one_sided,
                graphs: fft_graphs(&graphs),
                ..Default::default()
            };
            let job = match imaginary {
                Some(imaginary) => Job::Fft { imaginary, spec },
                None => Job::Tool(Tool::Fft(spec)),
            };
            (target, job)
        }
        AnalyzeTool::LevelCrossing(tool::LevelCrossing { target, level, row, min_gap, deadtime, details }) => {
            let index = match row {
                CrossingRow::Any => analysis::CrossingIndex::Nearest,
                CrossingRow::Left => analysis::CrossingIndex::Left,
                CrossingRow::Right => analysis::CrossingIndex::Right,
            };
            let spec = analysis::LevelCrossingSpec { level, index, min_gap, deadtime, details };
            (target, Job::Tool(Tool::LevelCrossing(spec)))
        }
        AnalyzeTool::Convolution(tool::Convolution { target, response, circular, normalize, interval }) => {
            (target, Job::Signal { conv: true, other: response, circular, normalize, interval })
        }
        AnalyzeTool::Deconvolution(tool::Deconvolution { target, response, normalize, circular, interval }) => {
            (target, Job::Deconvolution { response, normalize, circular, interval })
        }
        AnalyzeTool::Stft(tool::Stft { target, interval, window, window_len, fft_len, overlap, output, matrix }) => {
            let options = analysis::StftOptions {
                interval: interval.unwrap_or(1.0),
                window: fft_window(window),
                window_len,
                fft_len,
                overlap,
                output: match output {
                    StftOutputArg::Amplitude => analysis::StftOutput::Amplitude,
                    StftOutputArg::Db => analysis::StftOutput::Db,
                },
            };
            let spec = analysis::StftSpec { options, auto_interval: interval.is_none(), matrix };
            (target, Job::Tool(Tool::Stft(spec)))
        }
        AnalyzeTool::SignalCorrelation(tool::SignalCorrelation { target, other, circular, normalize, interval }) => {
            (target, Job::Signal { conv: false, other, circular, normalize, interval: Some(interval) })
        }
        AnalyzeTool::Differentiate(tool::Differentiate { target, order, smooth, poly, points }) => {
            (target, Job::Tool(Tool::Differentiate(analysis::DiffOptions { order, smooth, poly, npts: points })))
        }
        AnalyzeTool::Smooth(tool::Smooth { target, method, points, poly, percent, span, order, boundary }) => {
            let method = match method {
                SmoothKind::SavitzkyGolay => analysis::SmoothMethod::SavitzkyGolay { poly_order: poly },
                SmoothKind::Average => analysis::SmoothMethod::AdjacentAveraging { weighted: false },
                SmoothKind::WeightedAverage => analysis::SmoothMethod::AdjacentAveraging { weighted: true },
                SmoothKind::Percentile => analysis::SmoothMethod::Percentile { percent },
                SmoothKind::Fft => analysis::SmoothMethod::FftFilter,
                SmoothKind::Lowess => analysis::SmoothMethod::Lowess { span: local_span(span) },
                SmoothKind::Loess => analysis::SmoothMethod::Loess { span: local_span(span) },
                SmoothKind::Binomial => analysis::SmoothMethod::Binomial { order },
            };
            let boundary = match boundary {
                BoundaryKind::None => analysis::Boundary::None,
                BoundaryKind::Reflect => analysis::Boundary::Reflect,
                BoundaryKind::Repeat => analysis::Boundary::Repeat,
                BoundaryKind::Periodic => analysis::Boundary::Periodic,
                BoundaryKind::Extrapolate => analysis::Boundary::Extrapolate,
            };
            (target, Job::Tool(Tool::Smooth(analysis::SmoothOptions { method, npts: points, boundary })))
        }
        AnalyzeTool::Normalize(tool::Normalize {
            target,
            method: kind @ (NormalizeKind::Ref | NormalizeKind::Cell),
            reference,
            stat,
            row,
            ..
        }) => {
            // T260: Origin's ref and cell methods.
            let reference =
                reference.ok_or_else(|| anyhow!("--method ref and cell need the reference column: --ref COLUMN"))?;
            if row == 0 {
                bail!("--row counts from 1");
            }
            let stat = (kind == NormalizeKind::Ref).then_some(match stat {
                RefStatArg::Min => analysis::RefStat::Min,
                RefStatArg::Max => analysis::RefStat::Max,
                RefStatArg::Mean => analysis::RefStat::Mean,
                RefStatArg::Median => analysis::RefStat::Median,
                RefStatArg::Sum => analysis::RefStat::Sum,
            });
            (target, Job::NormalizeRef { reference, stat, row: row - 1 })
        }
        AnalyzeTool::Normalize(tool::Normalize { target, method, value, .. }) => {
            use analysis::NormalizeMethod as M;
            let method = match method {
                NormalizeKind::Max => M::Max,
                NormalizeKind::Range => M::ZeroToOne,
                NormalizeKind::Range100 => M::ZeroToHundred,
                NormalizeKind::ZScore => M::ZScore,
                NormalizeKind::Min => M::Min,
                NormalizeKind::Mean => M::Mean,
                NormalizeKind::Median => M::Median,
                NormalizeKind::Sd => M::Sd,
                NormalizeKind::Norm => M::Norm,
                NormalizeKind::Mode => M::Mode,
                NormalizeKind::Sum => M::Sum,
                NormalizeKind::Divide => {
                    M::Divide(value.ok_or_else(|| anyhow!("--method divide needs the divisor: --value NUMBER"))?)
                }
                NormalizeKind::Ref | NormalizeKind::Cell => unreachable!("handled above"),
            };
            (target, Job::Tool(Tool::Normalize(method)))
        }
        AnalyzeTool::Baseline(tool::Baseline { target, constant, end_points, line }) => {
            let spec = match (constant, end_points, line.as_slice()) {
                (Some(level), _, _) => BaselineSpec::Constant(level),
                (None, true, _) => BaselineSpec::EndPoints,
                (None, false, [x1, y1, x2, y2]) => BaselineSpec::Line((*x1, *y1), (*x2, *y2)),
                (None, false, []) => BaselineSpec::Minimum,
                _ => bail!("--line needs four numbers: X1,Y1,X2,Y2"),
            };
            (target, Job::Tool(Tool::SubtractBaseline(spec)))
        }
        AnalyzeTool::Interpolate(tool::Interpolate { target, method, points, x_min, x_max, smoothing }) => {
            let method = match method {
                InterpKind::Linear => analysis::InterpMethod::Linear,
                InterpKind::Spline => analysis::InterpMethod::CubicSpline,
                InterpKind::Akima => analysis::InterpMethod::Akima,
                InterpKind::BSpline => analysis::InterpMethod::BSpline,
            };
            let range = match (x_min, x_max) {
                (None, None) => None,
                (Some(lo), Some(hi)) => Some((lo, hi)),
                _ => bail!("give both --x-min and --x-max, or neither"),
            };
            (
                target,
                Job::Tool(Tool::Interpolate(InterpSpec {
                    method,
                    npts: points,
                    range,
                    smoothing,
                    ..InterpSpec::default()
                })),
            )
        }
        AnalyzeTool::Average(tool::Average {
            target,
            x: which,
            points,
            reference_curve,
            method,
            sd,
            se,
            count,
            min,
            max,
            x_min,
            x_max,
            tolerance,
            merge,
            sort,
            sd2,
            sd3,
        }) => {
            // clap waives the argument's `requires` when another option rules --merge out.
            if sort.is_some() && !merge {
                bail!("--sort needs --merge");
            }
            if which != AverageX::Custom && (x_min.is_some() || x_max.is_some()) {
                bail!("--x-min and --x-max need --x custom");
            }
            if which != AverageX::Same && tolerance.is_some() {
                bail!("--tolerance needs --x same");
            }
            if which == AverageX::Trace && reference_curve.is_some() {
                bail!("--reference-curve does not go with --x trace");
            }
            if which == AverageX::Custom && reference_curve.is_some() {
                bail!("--reference-curve does not go with --x custom");
            }
            let merge = merge.then_some(match sort {
                Some(MergeSortArg::None) => analysis::MergeSort::None,
                Some(MergeSortArg::Descending) => analysis::MergeSort::Descending,
                Some(MergeSortArg::Ascending) | None => analysis::MergeSort::Ascending,
            });
            let evenly = points.map_or(analysis::CommonX::Auto, analysis::CommonX::Evenly);
            let (x, range) = match (which, reference_curve) {
                (_, Some(0)) => bail!("--reference-curve counts from 1"),
                (_, Some(r)) => (analysis::CommonX::Reference(r - 1), analysis::XRange::Intersection),
                (AverageX::Same, None) => (analysis::CommonX::Points, analysis::XRange::Intersection),
                (AverageX::Common, None) => (evenly, analysis::XRange::Intersection),
                (AverageX::Full, None) => (evenly, analysis::XRange::Full),
                (AverageX::Any, None) => (evenly, analysis::XRange::Union),
                (AverageX::Custom, None) => (evenly, analysis::XRange::Custom),
                (AverageX::Trace, None) => (analysis::CommonX::Trace(points), analysis::XRange::Full),
            };
            let options = analysis::AverageOptions {
                x,
                range,
                method: match method {
                    AverageInterp::Linear => analysis::AverageMethod::Linear,
                    AverageInterp::Spline => analysis::AverageMethod::CubicSpline,
                    AverageInterp::Akima => analysis::AverageMethod::Akima,
                    AverageInterp::BSpline => analysis::AverageMethod::BSpline,
                },
                x_min,
                x_max,
                tolerance: tolerance.unwrap_or(analysis::AVERAGE_TOLERANCE),
            };
            let spec = analysis::AverageSpec { options, sd, count, se, min, max, sd2, sd3, merge };
            (target, Job::Tool(Tool::AverageCurves(spec)))
        }
        AnalyzeTool::Intersect(tool::Intersect { target, touching }) => {
            (target, Job::Tool(Tool::Intersect(analysis::IntersectSpec { include_touching: touching })))
        }
        AnalyzeTool::PolygonArea(tool::PolygonArea { target }) => (target, Job::Tool(Tool::PolygonArea)),
        AnalyzeTool::XyzArea(tool::XyzArea { target }) => (target, Job::Tool(Tool::XyzArea)),
        AnalyzeTool::InterpolateZ(a) => {
            let options = interp_z_options(&a)?;
            (a.target, Job::Tool(Tool::InterpolateZ(options)))
        }
        AnalyzeTool::SubtractLine(tool::SubtractLine { target, x1, x2, y1, y2 }) => (
            target,
            Job::Tool(Tool::SubtractLine(analysis::SubtractLineSpec {
                p1: analysis::LinePoint { x: x1, y: y1 },
                p2: analysis::LinePoint { x: x2, y: y2 },
            })),
        ),
        AnalyzeTool::ReduceDup(tool::ReduceDup { target, method, tol, count }) => {
            use analysis::DupMethod as M;
            let method = match method {
                DupKind::Mean => M::Mean,
                DupKind::Median => M::Median,
                DupKind::Min => M::Min,
                DupKind::Max => M::Max,
                DupKind::Sum => M::Sum,
                DupKind::Sd => M::Sd,
                DupKind::Se => M::Se,
                DupKind::Rms => M::Rms,
            };
            (target, Job::Tool(Tool::ReduceDup(analysis::ReduceDupSpec { method, tol, count })))
        }
        AnalyzeTool::ReduceX(tool::ReduceX {
            target,
            every,
            step,
            intervals,
            frequency,
            method,
            x_min,
            x_max,
            tolerance,
        }) => {
            let range = match (x_min, x_max) {
                (None, None) => None,
                (Some(lo), Some(hi)) => Some((lo, hi)),
                _ => bail!("give both --x-min and --x-max, or neither"),
            };
            let group = match (every, step, intervals, frequency) {
                (_, Some(s), _, _) => analysis::ReduceGroup::Interval(s),
                (_, _, Some(n), _) => analysis::ReduceGroup::Intervals(n),
                (_, _, _, Some(f)) => analysis::ReduceGroup::Frequency(f),
                (n, ..) => analysis::ReduceGroup::EveryN(n.unwrap_or(analysis::REDUCE_AUTO_FACTOR)),
            };
            let method = match method {
                ReduceKind::Mean => analysis::ReduceMethod::Mean,
                ReduceKind::First => analysis::ReduceMethod::First,
            };
            let opts = analysis::ReduceOptions { group, method, range, tolerance_pct: tolerance };
            (target, Job::Tool(Tool::ReduceX(opts)))
        }
        AnalyzeTool::ReduceGroup(tool::ReduceGroup {
            target,
            by,
            every,
            groups,
            step,
            reference,
            divide,
            x_min,
            x_max,
            merge_x,
            merge_y,
            no_group_info,
        }) => {
            use analysis::{GroupMethod as G, MergedX as X, MergedY as Y};
            let given = match (every, groups, step, reference.is_empty()) {
                (Some(_), ..) => Some(GroupByKind::Points),
                (_, Some(_), ..) => Some(GroupByKind::Groups),
                (_, _, Some(_), _) => Some(GroupByKind::Increment),
                (_, _, _, false) => Some(GroupByKind::Reference),
                _ => None,
            };
            if by.is_some() && given.is_some() && by != given {
                bail!(
                    "--by does not fit the other options: points goes with --every, groups with --groups, \
                     increment with --step and reference with --reference"
                );
            }
            let method = match by.or(given) {
                None | Some(GroupByKind::Points) => G::EveryN,
                Some(GroupByKind::Groups) => G::Groups,
                Some(GroupByKind::Increment) => G::Increment,
                Some(GroupByKind::Reference) => G::Reference,
            };
            let options = analysis::GroupReduceOptions {
                method,
                points: every,
                groups,
                increment: step.map(|v| v.0),
                divide: match divide {
                    GroupDivideKind::Source => analysis::GroupDivide::SourceX,
                    GroupDivideKind::Binning => analysis::GroupDivide::BinningX,
                },
                start: x_min.map(|v| v.0),
                end: x_max.map(|v| v.0),
                merged_x: match merge_x {
                    MergeXKind::Mean => X::Average,
                    MergeXKind::Median => X::Median,
                    MergeXKind::First => X::First,
                    MergeXKind::Last => X::Last,
                    MergeXKind::OfMinY => X::OfMinY,
                    MergeXKind::OfMaxY => X::OfMaxY,
                    MergeXKind::Begin => X::Begin,
                    MergeXKind::Center => X::Center,
                    MergeXKind::End => X::End,
                },
                merged_y: match merge_y {
                    MergeYKind::Mean => Y::Average,
                    MergeYKind::Min => Y::Min,
                    MergeYKind::Max => Y::Max,
                    MergeYKind::Median => Y::Median,
                    MergeYKind::First => Y::First,
                    MergeYKind::Last => Y::Last,
                    MergeYKind::Sum => Y::Sum,
                    MergeYKind::Sd => Y::Sd,
                    MergeYKind::Se => Y::Se,
                    MergeYKind::Rms => Y::Rms,
                },
            };
            if (x_min.is_some() || x_max.is_some()) && !options.uses_span() {
                bail!(
                    "--x-min and --x-max change nothing here: they need X ranges (--groups or --step) with \
                     --divide binning, or with --merge-x begin, center or end"
                );
            }
            let spec = analysis::ReduceByGroupSpec { options, reference: Vec::new(), group_info: !no_group_info };
            (target, Job::ReduceByGroup { spec, reference })
        }
        AnalyzeTool::Translate(tool::Translate { target, axis, by, at, to }) => {
            let shift = match (by, at, to) {
                (Some(d), _, _) => analysis::Shift::By(d),
                (None, Some(at), Some(to)) => analysis::Shift::PointTo { at, to },
                _ => bail!("give --by AMOUNT, or --at X together with --to VALUE"),
            };
            let axis = match axis {
                AxisKind::X => analysis::TranslateAxis::X,
                AxisKind::Y => analysis::TranslateAxis::Y,
            };
            (target, Job::Tool(Tool::Translate(analysis::TranslateSpec { axis, shift })))
        }
        AnalyzeTool::Fsd(tool::Fsd { target, fwhm, k, apodization }) => {
            let apodization = match apodization {
                ApodizationKind::Boxcar => analysis::Apodization::Boxcar,
                ApodizationKind::Triangle => analysis::Apodization::Triangle,
                ApodizationKind::TriangleSquared => analysis::Apodization::TriangleSquared,
            };
            (target, Job::Tool(Tool::Fsd(analysis::FsdOptions { fwhm, enhancement: k, apodization })))
        }
        AnalyzeTool::MedianFilter(tool::MedianFilter { target, points, edge }) => {
            let edge = match edge {
                MedianEdgeKind::Shrink => analysis::MedianEdge::Shrink,
                MedianEdgeKind::Repeat => analysis::MedianEdge::Repeat,
                MedianEdgeKind::Reflect => analysis::MedianEdge::Reflect,
            };
            (target, Job::Tool(Tool::MedianFilter(analysis::MedianFilterSpec { npts: points, edge })))
        }
        AnalyzeTool::Peaks(tool::Peaks {
            target,
            direction,
            points,
            min_height,
            count,
            all,
            method,
            smooth,
            min_width,
            baseline,
            baseline_points,
            baseline_goal,
            anchors,
            regions,
            fsd_fwhm,
            fsd_k,
            als_asymmetric,
            als_threshold,
            als_smoothing,
            als_iterations,
            end_points,
            more,
            limits,
            integrate,
            fit,
            fit_baseline,
            fit_shapes,
            results,
        }) => {
            let direction = match direction {
                PeakKind::Both => analysis::PeakDirection::Both,
                PeakKind::Positive => analysis::PeakDirection::Positive,
                PeakKind::Negative => analysis::PeakDirection::Negative,
            };
            let filter = match (min_height, count, all) {
                (Some(h), _, _) => analysis::PeakFilter::at_least(h),
                (None, Some(n), _) => analysis::PeakFilter::Number(n),
                (None, None, true) => analysis::PeakFilter::None,
                (None, None, false) => analysis::PeakFilter::Height(0.0),
            };
            // Origin's baseline goals start on User Defined.
            let baseline = match (baseline_goal, baseline, &anchors) {
                (Some(_), None, None) => Some(PeakBaselineKind::SecondDerivative),
                (_, b, _) => b,
            };
            let PeakBaselineArgs {
                intercept,
                slope,
                final_height,
                tougaard_parameter,
                xps_rows,
                xps_energies,
                xps_start,
                xps_snap,
            } = *more;
            let xps = matches!(baseline, Some(PeakBaselineKind::Shirley | PeakBaselineKind::Tougaard));
            if !xps
                && (final_height.is_some()
                    || tougaard_parameter.is_some()
                    || xps_rows.is_some()
                    || xps_energies.is_some()
                    || xps_snap.is_some()
                    || xps_start != XpsStartKind::Auto)
            {
                bail!(
                    "--final-height, --tougaard-parameter and the --xps options need --baseline shirley or --baseline tougaard"
                );
            }
            if baseline != Some(PeakBaselineKind::StraightLine) && (intercept.is_some() || slope.is_some()) {
                bail!("--intercept and --slope need --baseline straight-line");
            }
            let chain = integrate
                || baseline_goal.is_some()
                || fit.is_some()
                || method.is_some()
                || smooth > 0
                || min_width > 0.0
                || baseline.is_some()
                || anchors.is_some()
                || fsd_fwhm.is_some()
                || regions.is_some()
                || limits.is_some();
            if !chain {
                (
                    target,
                    Job::Tool(Tool::FindPeaks(analysis::PeakOptions {
                        npts: points,
                        direction,
                        filter,
                        ..Default::default()
                    })),
                )
            } else {
                let baseline = match (baseline, &anchors) {
                    (Some(PeakBaselineKind::Anchors), None) => bail!("--baseline anchors needs --anchors X1:Y1,X2:Y2"),
                    (None | Some(PeakBaselineKind::Anchors), Some(text)) => {
                        let mut pts = Vec::new();
                        for part in text.split(',') {
                            pts.push(parse_pair::<f64>(part, "anchor point", "1.5:0.02")?);
                        }
                        if pts.len() < 2 {
                            bail!("--anchors needs at least two points, for example 0:0.1,20:0.3");
                        }
                        analysis::ChainBaseline::Anchors(pts, analysis::InterpMethod::Linear)
                    }
                    (Some(PeakBaselineKind::None), Some(_)) => {
                        bail!("--anchors cannot be combined with --baseline none")
                    }
                    (Some(PeakBaselineKind::EndPoints), _) => analysis::ChainBaseline::EndPoints,
                    (Some(PeakBaselineKind::Minima), _) => {
                        analysis::ChainBaseline::AutoMinima(baseline_points.unwrap_or(5))
                    }
                    (Some(PeakBaselineKind::SecondDerivative), _) => analysis::ChainBaseline::SecondDerivative {
                        points: baseline_points.unwrap_or(8),
                        method: analysis::InterpMethod::Linear,
                    },
                    (Some(PeakBaselineKind::Minimum), _) => {
                        analysis::ChainBaseline::ConstantStat(analysis::BaselineStat::Minimum)
                    }
                    (Some(PeakBaselineKind::Maximum), _) => {
                        analysis::ChainBaseline::ConstantStat(analysis::BaselineStat::Maximum)
                    }
                    (Some(PeakBaselineKind::Mean), _) => {
                        analysis::ChainBaseline::ConstantStat(analysis::BaselineStat::Mean)
                    }
                    (Some(PeakBaselineKind::Median), _) => {
                        analysis::ChainBaseline::ConstantStat(analysis::BaselineStat::Median)
                    }
                    (Some(PeakBaselineKind::Als), _) => {
                        let o = analysis::AlsOptions {
                            asymmetric: als_asymmetric,
                            threshold: als_threshold,
                            smoothing: als_smoothing,
                            iterations: als_iterations,
                        };
                        o.check().map_err(anyhow::Error::msg)?;
                        analysis::ChainBaseline::Als(o)
                    }
                    (Some(PeakBaselineKind::EndPointsWeighted), _) => {
                        if end_points.is_nan() || end_points <= 0.0 || end_points > 50.0 {
                            bail!("--end-points must be a percentage above 0 and at most 50, not {end_points}");
                        }
                        analysis::ChainBaseline::EndPointsWeighted { end_percent: end_points }
                    }
                    (Some(PeakBaselineKind::StraightLine), _) => analysis::ChainBaseline::Line { intercept, slope },
                    (Some(PeakBaselineKind::MinMax), _) => analysis::ChainBaseline::MinMax,
                    (Some(kind @ (PeakBaselineKind::Shirley | PeakBaselineKind::Tougaard)), _) => {
                        let method = match (kind, tougaard_parameter) {
                            (PeakBaselineKind::Shirley, Some(_)) => {
                                bail!("--tougaard-parameter needs --baseline tougaard")
                            }
                            (PeakBaselineKind::Shirley, None) => analysis::XpsMethod::Shirley { final_height },
                            (_, None) => analysis::XpsMethod::TougaardHeight { final_height },
                            (_, parameter) => analysis::XpsMethod::TougaardParameter { parameter },
                        };
                        let range = match (&xps_rows, &xps_energies) {
                            (_, Some(text)) => {
                                let (a, b) = open_pair(text, "--xps-energies", "280:295")?;
                                analysis::XpsRange::Energy(a, b)
                            }
                            (Some(text), None) => {
                                let (a, b) = open_pair(text, "--xps-rows", "10:200")?;
                                analysis::XpsRange::Rows(a, b)
                            }
                            (None, None) => analysis::XpsRange::Rows(None, None),
                        };
                        analysis::ChainBaseline::Xps(analysis::XpsOptions {
                            method,
                            range,
                            start: match xps_start {
                                XpsStartKind::Auto => analysis::XpsStart::Auto,
                                XpsStartKind::LowX => analysis::XpsStart::LowX,
                                XpsStartKind::HighX => analysis::XpsStart::HighX,
                            },
                            snap: xps_snap.unwrap_or(baseline_goal.is_none()),
                        })
                    }
                    (Some(PeakBaselineKind::None) | None, None) => analysis::ChainBaseline::None,
                };
                let method = match method.unwrap_or(PeakMethodKind::LocalMax) {
                    PeakMethodKind::LocalMax => analysis::FindMethod::LocalMax,
                    PeakMethodKind::Window => analysis::FindMethod::Window,
                    PeakMethodKind::FirstDerivative => analysis::FindMethod::FirstDerivative,
                    PeakMethodKind::SecondDerivative => analysis::FindMethod::SecondDerivative,
                };
                let limits = match limits.unwrap_or(PeakLimitKind::Baseline) {
                    PeakLimitKind::Baseline => analysis::LimitMode::Baseline,
                    PeakLimitKind::HalfHeight => analysis::LimitMode::HalfHeight,
                    PeakLimitKind::AnchorPoints => analysis::LimitMode::AnchorPoints,
                };
                let limits = results.limits()?.unwrap_or(limits);
                let bounds = results.bounds()?;
                let fit = fit.map(|shape| analysis::PeakFitSpec {
                    shape,
                    baseline: match fit_baseline {
                        PeakFitBaselineKind::Constant => analysis::FitBaseline::Constant,
                        PeakFitBaselineKind::Linear => analysis::FitBaseline::Linear,
                    },
                    shapes: fit_shapes,
                    peak_curves: false,
                    bounds: bounds.map(Box::new),
                    properties: Box::new(results.properties()),
                    parameters: results.parameters,
                });
                let find = analysis::FindOptions {
                    method,
                    npts: points,
                    smooth_points: smooth,
                    direction,
                    filter,
                    min_fwhm: min_width,
                    fsd: fsd_fwhm.map(|fwhm| analysis::FsdOptions { fwhm, enhancement: fsd_k, ..Default::default() }),
                };
                if let Some(goal) = baseline_goal {
                    if integrate || fit.is_some() {
                        bail!("--baseline-goal only makes the baseline; leave out --integrate and --fit");
                    }
                    let subtract = goal == BaselineGoalKind::Subtract;
                    return Ok((
                        target,
                        Job::Tool(Tool::PeakBaseline(analysis::PeakBaselineSpec { baseline, subtract })),
                    ));
                }
                (
                    target,
                    Job::Tool(Tool::PeakChain(analysis::PeakChainSpec {
                        centers: Vec::new(),
                        regions: match &regions {
                            None => Vec::new(),
                            Some(text) => {
                                let mut out = Vec::new();
                                for part in text.split(',') {
                                    out.push(parse_pair::<f64>(part, "region", "2:8")?);
                                }
                                out
                            }
                        },
                        chain: analysis::ChainOptions { baseline, find, limits },
                        integrate,
                        fit,
                        integral: results.integral(),
                    })),
                )
            }
        }
        AnalyzeTool::Stats(tool::Stats {
            target,
            all,
            add,
            level,
            percentiles,
            weights,
            weight_method,
            divisor,
            group,
            combined,
            extremes,
            quantile_method,
        }) => {
            let mut spec = if all { analysis::StatisticsSpec::all() } else { analysis::StatisticsSpec::default() };
            for name in &add {
                spec.add(name).map_err(|e| anyhow!(e))?;
            }
            spec.level = level;
            spec.percentiles = percentiles;
            spec.divisor = divisor.of();
            spec.combined = combined;
            spec.extremes = extremes;
            spec.quantile = quantile_method.of();
            (target, Job::statistics(spec, weights, weight_method, group)?)
        }
        AnalyzeTool::Ttest(tool::Ttest { target, test, mean, difference, unequal, tail, alpha, .. }) => {
            let kind = match test {
                TTestKindArg::OneSample => analysis::TTestKind::OneSample { mean },
                TTestKindArg::TwoSample => analysis::TTestKind::TwoSample { equal_variance: !unequal, difference },
                TTestKindArg::Paired => analysis::TTestKind::Paired { difference },
            };
            (target, Job::Tool(Tool::TTest(analysis::TTestSpec { kind, tail: tail_of(tail), alpha })))
        }
        AnalyzeTool::Vartest(tool::Vartest { target, variance, ratio, tail, alpha, levels }) => {
            let two = ratio.is_some() || (variance.is_none() && target.y.len() == 2);
            let kind = if two {
                analysis::VarTestKind::TwoSample { ratio: ratio.unwrap_or(1.0) }
            } else {
                analysis::VarTestKind::OneSample { variance: variance.unwrap_or(1.0) }
            };
            let spec =
                analysis::VarTestSpec { kind, tail: tail_of(tail), alpha, intervals: !levels.is_empty(), levels };
            (target, Job::Tool(Tool::VarTest(spec)))
        }
        AnalyzeTool::Proptest(tool::Proptest {
            target,
            successes,
            size,
            success_value,
            indexed,
            proportion,
            difference,
            tail,
            alpha,
            exact,
            exact_only,
            pooled,
            levels,
            power,
            power_sizes,
            power_alpha,
        }) => {
            let (kind, input) = match success_value {
                // Raw or Indexed input: the counts come from the columns of -y.
                Some(success) => {
                    if target.y.is_empty() {
                        bail!("--success-value needs the column or columns of the outcomes in --y");
                    }
                    let kind = if indexed || target.y.len() == 2 {
                        if target.y.len() != 2 {
                            bail!("--indexed needs --y GROUP,OUTCOME (two columns)");
                        }
                        analysis::PropTestKind::TwoSample { first: (0, 0), second: (0, 0), difference }
                    } else if target.y.len() == 1 {
                        analysis::PropTestKind::OneSample { successes: 0, size: 0, proportion }
                    } else {
                        bail!("give one --y column for one sample, two for two samples");
                    };
                    let input = if indexed {
                        analysis::PropInput::Indexed { success }
                    } else {
                        analysis::PropInput::Raw { success }
                    };
                    (kind, input)
                }
                None => {
                    if successes.len() != size.len() || !(1..=2).contains(&successes.len()) {
                        bail!(
                            "give one --successes and one --size for the one-sample test, two of each for the two-sample test"
                        );
                    }
                    let kind = if successes.len() == 1 {
                        analysis::PropTestKind::OneSample { successes: successes[0], size: size[0], proportion }
                    } else {
                        analysis::PropTestKind::TwoSample {
                            first: (successes[0], size[0]),
                            second: (successes[1], size[1]),
                            difference,
                        }
                    };
                    (kind, analysis::PropInput::Summarized)
                }
            };
            let spec = analysis::PropTestSpec {
                kind,
                input,
                tail: tail_of(tail),
                alpha,
                intervals: !levels.is_empty(),
                levels,
                normal: !exact_only,
                exact,
                pooled,
                power: analysis::PropPowerSpec {
                    actual: power,
                    hypothetical: !power_sizes.is_empty(),
                    alpha: power_alpha,
                    sizes: if power_sizes.is_empty() { analysis::PropPowerSpec::default().sizes } else { power_sizes },
                },
            };
            (target, Job::Tool(Tool::PropTest(spec)))
        }
        AnalyzeTool::Poissontest(tool::Poissontest {
            target,
            total,
            size,
            exposure,
            rate,
            difference,
            tail,
            alpha,
            no_exact,
            no_normal,
            unpooled,
            levels,
        }) => {
            if total.len() != size.len() || !(1..=2).contains(&total.len()) {
                bail!("give one --total and one --size for the one-sample test, two of each for the two-sample test");
            }
            if exposure.len() > total.len() {
                bail!("give at most one --exposure per sample");
            }
            let exposure_of = |i: usize| exposure.get(i).or(exposure.first()).copied().unwrap_or(1.0);
            let kind = if total.len() == 1 {
                analysis::PoissonTestKind::OneSample { total: total[0], size: size[0], exposure: exposure_of(0), rate }
            } else {
                analysis::PoissonTestKind::TwoSample {
                    first: (total[0], size[0]),
                    second: (total[1], size[1]),
                    exposures: (exposure_of(0), exposure_of(1)),
                    difference,
                }
            };
            let spec = analysis::PoissonTestSpec {
                kind,
                tail: tail_of(tail),
                alpha,
                intervals: !levels.is_empty(),
                levels,
                normal: !no_normal,
                exact: !no_exact,
                pooled: !unpooled,
            };
            (target, Job::Tool(Tool::PoissonTest(spec)))
        }
        AnalyzeTool::Anova(tool::Anova { target, indexed, unequal, comparison, control, alpha, extras, .. }) => {
            if control == 0 {
                bail!("--control counts the groups from 1");
            }
            if indexed {
                no_x_range(&target, "the one-way ANOVA with --indexed")?;
                if target.y.len() != 2 {
                    bail!("the one-way ANOVA with --indexed needs --y FACTOR,DATA (two columns)");
                }
            }
            if unequal && comparison.is_some_and(|c| c != ComparisonArg::None) {
                bail!(
                    "--unequal compares the means with the Games-Howell method; leave --comparison out, or give none"
                );
            }
            (
                target,
                Job::Tool(Tool::Anova(analysis::AnovaSpec {
                    indexed,
                    equal_variance: !unequal,
                    alpha,
                    comparison: comparison_of(comparison.unwrap_or(ComparisonArg::Tukey)),
                    control: control - 1,
                    extras: anova_extras(extras),
                })),
            )
        }
        AnalyzeTool::Crosstab(tool::Crosstab {
            target,
            no_row_percent,
            no_column_percent,
            no_total_percent,
            no_expected,
            alpha,
            layer,
            association,
            contribution,
            contingency,
        }) => {
            no_x_range(&target, "the cross tabulation")?;
            (
                target,
                Job::Tool(Tool::Crosstab(analysis::CrosstabSpec {
                    row_percent: !no_row_percent,
                    column_percent: !no_column_percent,
                    total_percent: !no_total_percent,
                    expected: !no_expected,
                    alpha,
                    layer,
                    measures: crosstab_measures(&association),
                    contribution,
                    contingency,
                })),
            )
        }
        AnalyzeTool::Power(_) | AnalyzeTool::EstimationSize(_) | AnalyzeTool::Acceptance(_) => {
            unreachable!("handled before the data file is read")
        }
        AnalyzeTool::Anova2(tool::Anova2 {
            target,
            raw,
            levels_a,
            levels_b,
            no_interaction,
            comparison,
            alpha,
            extras,
            ..
        }) => {
            no_x_range(&target, "the two-way ANOVA")?;
            let layout = if raw {
                if levels_a.len() != target.y.len() || levels_b.len() != target.y.len() {
                    bail!(
                        "--raw needs one level of factor A (--levels-a) and one of factor B (--levels-b) for each \
                         of the {} --y columns; {} and {} were given",
                        target.y.len(),
                        levels_a.len(),
                        levels_b.len()
                    );
                }
                analysis::TwoWayLayout::Raw { levels: levels_a.into_iter().zip(levels_b).collect() }
            } else {
                if target.y.len() != 3 {
                    bail!(
                        "the two-way ANOVA with indexed data needs --y FACTOR_A,FACTOR_B,DATA (three columns), \
                         or --raw with --levels-a and --levels-b"
                    );
                }
                analysis::TwoWayLayout::Indexed
            };
            (
                target,
                Job::Tool(Tool::TwoWayAnova(analysis::TwoWayAnovaSpec {
                    layout,
                    interaction: !no_interaction,
                    comparison: comparison_of(comparison),
                    alpha,
                    extras: anova_extras(extras),
                })),
            )
        }
        AnalyzeTool::Anova3(tool::Anova3 {
            target,
            no_ab,
            no_ac,
            no_bc,
            no_abc,
            comparison,
            comparison_alpha,
            levene,
            power,
            power_sizes,
            power_alpha,
            no_descriptive,
            alpha,
            letters,
            means_plot,
        }) => {
            no_x_range(&target, "the three-way ANOVA")?;
            if target.y.len() != 4 {
                bail!("the three-way ANOVA needs --y FACTOR_A,FACTOR_B,FACTOR_C,DATA (four columns)");
            }
            let comparisons: Vec<analysis::MeansComparison> =
                comparison.into_iter().filter_map(comparison_of).collect();
            if comparisons.contains(&analysis::MeansComparison::Dunnett) {
                bail!("Dunnett's test is not part of the three-way ANOVA");
            }
            let defaults = analysis::ThreeWayAnovaSpec::default();
            (
                target,
                Job::Tool(Tool::ThreeWayAnova(analysis::ThreeWayAnovaSpec {
                    terms: analysis::ThreeWayTerms { ab: !no_ab, ac: !no_ac, bc: !no_bc, abc: !no_abc },
                    levene,
                    descriptive: if no_descriptive { Vec::new() } else { defaults.descriptive },
                    descriptive_overall: !no_descriptive,
                    comparisons,
                    comparison_alpha,
                    letters,
                    means_plots: means_errors(&means_plot),
                    power_actual: power,
                    power_sizes,
                    power_alpha,
                    alpha,
                })),
            )
        }
        AnalyzeTool::Rmanova(tool::Rmanova {
            target,
            two_way,
            interaction,
            between,
            comparison,
            control,
            control_b,
            comparison_alpha,
            cell_comparison,
            no_descriptive,
            cell_descriptive,
            alpha,
            letters,
            means_plot,
        }) => {
            no_x_range(&target, "the repeated measures ANOVA")?;
            // Before the columns are counted: an option of the other design is the likelier mistake.
            if between.is_some() && !two_way {
                bail!("--between belongs to the two-way design (--two-way)");
            }
            if interaction && !two_way {
                bail!("--interaction belongs to the two-way design (--two-way)");
            }
            if cell_comparison.is_some() && !(two_way && interaction) {
                bail!("--cell-comparison needs --two-way and --interaction");
            }
            if cell_descriptive && !(two_way && interaction) {
                bail!("--cell-descriptive needs --two-way and --interaction");
            }
            if control_b != 1 && !two_way {
                bail!("--control-b belongs to the two-way design (--two-way)");
            }
            let wanted = if two_way { 4 } else { 3 };
            if target.y.len() != wanted {
                bail!(
                    "the {} repeated measures ANOVA needs --y {} ({wanted} columns)",
                    if two_way { "two-way" } else { "one-way" },
                    if two_way { "FACTOR_A,FACTOR_B,DATA,SUBJECT" } else { "FACTOR,DATA,SUBJECT" }
                );
            }
            let given = !comparison.is_empty();
            let comparisons: Vec<analysis::MeansComparison> =
                comparison.into_iter().filter_map(comparison_of).collect();
            if control == 0 || control_b == 0 {
                bail!("--control and --control-b count the levels from 1");
            }
            let mut spec = analysis::RmAnovaSpec::new(two_way);
            if given {
                spec.comparisons = comparisons;
            }
            spec.between = between.map(|f| match f {
                RmFactorArg::A => analysis::RmTerm::A,
                RmFactorArg::B => analysis::RmTerm::B,
            });
            spec.cell_comparison = match cell_comparison {
                Some(RmCellArg::BWithinA) => analysis::RmCellComparison::BWithinA,
                Some(RmCellArg::AWithinB) => analysis::RmCellComparison::AWithinB,
                Some(RmCellArg::Both) | None => analysis::RmCellComparison::Both,
            };
            spec.interaction = interaction;
            if no_descriptive {
                spec.descriptive = Vec::new();
            }
            if cell_descriptive {
                spec.descriptive.push(analysis::RmTerm::Ab);
            }
            spec.control = control - 1;
            spec.control_b = control_b - 1;
            spec.comparison_alpha = comparison_alpha;
            spec.alpha = alpha;
            spec.letters = letters;
            spec.means_plots = means_errors(&means_plot);
            (target, Job::Tool(Tool::RmAnova(spec)))
        }
        AnalyzeTool::PartialCorr(tool::PartialCorr {
            target,
            control,
            listwise,
            one_tailed,
            show_significance,
            flag_significant,
        }) => {
            no_x_range(&target, "the partial correlation")?;
            (
                target,
                Job::PartialCorr {
                    controls: control,
                    spec: analysis::PartialCorrSpec {
                        controls: Vec::new(),
                        listwise,
                        one_tailed,
                        show_significance,
                        flag_significant,
                    },
                },
            )
        }
        AnalyzeTool::Mannwhitney(tool::Mannwhitney { target, tail, exact, indexed, alpha }) => (
            target,
            Job::Tool(Tool::MannWhitney(analysis::MannWhitneySpec { tail: tail_of(tail), exact, alpha, indexed })),
        ),
        AnalyzeTool::Signrank(tool::Signrank { target, test, median, tail, asymptotic, alpha }) => {
            let kind = match test {
                SignRankKindArg::OneSample => analysis::SignedRankKind::OneSample { median },
                SignRankKindArg::Paired => analysis::SignedRankKind::Paired,
            };
            (
                target,
                Job::Tool(Tool::SignedRank(analysis::SignedRankSpec {
                    kind,
                    tail: tail_of(tail),
                    exact: !asymptotic,
                    alpha,
                })),
            )
        }
        AnalyzeTool::Rowstats(tool::Rowstats { target, add, no_mean_sd, level, percentiles, quantile_method }) => {
            let mut spec = analysis::RowStatsSpec {
                mean: !no_mean_sd,
                sd: !no_mean_sd,
                level,
                percentiles,
                quantile: quantile_method.of(),
                ..Default::default()
            };
            for name in &add {
                spec.add(name).map_err(|e| anyhow!(e))?;
            }
            (target, Job::Tool(Tool::RowStatistics(spec)))
        }
        AnalyzeTool::Rowttest(tool::Rowttest { mut target, second, paired, variance, show, mean, tail }) => {
            if target.y.is_empty() {
                bail!("name the columns of the first group with --y and those of the second with --second");
            }
            let mut outputs = analysis::RowTTestOutputs::NONE;
            for name in &show {
                match name.trim().to_ascii_lowercase().as_str() {
                    "t" => outputs.t = true,
                    "df" => outputs.df = true,
                    "p" => outputs.p = true,
                    "sig" => outputs.significant = true,
                    other => bail!("unknown output {other:?}; use t, df, p, sig"),
                }
            }
            let only = |which: RowVarianceArg| {
                if paired || variance == RowVarianceArg::Both || variance == which {
                    outputs
                } else {
                    analysis::RowTTestOutputs::NONE
                }
            };
            let spec = analysis::RowTTestSpec {
                first: target.y.len(),
                paired,
                difference: mean,
                tail: tail_of(tail),
                pooled: only(RowVarianceArg::Pooled),
                welch: only(RowVarianceArg::Welch),
            };
            target.y.extend(second);
            (target, Job::Tool(Tool::RowTTest(spec)))
        }
        AnalyzeTool::Grubbs(tool::Grubbs { target, alpha }) => {
            (target, Job::Tool(Tool::Grubbs(analysis::OutlierSpec { alpha })))
        }
        AnalyzeTool::Dixon(tool::Dixon { target, alpha }) => {
            (target, Job::Tool(Tool::Dixon(analysis::OutlierSpec { alpha })))
        }
        AnalyzeTool::Sign(tool::Sign { target, tail, alpha }) => {
            (target, Job::Tool(Tool::SignTest(analysis::SignTestSpec { tail: tail_of(tail), alpha })))
        }
        AnalyzeTool::Ks2(tool::Ks2 { target, tail, indexed, alpha }) => {
            (target, Job::Tool(Tool::KsTwoSample(analysis::KsTwoSampleSpec { tail: tail_of(tail), alpha, indexed })))
        }
        AnalyzeTool::Mediantest(tool::Mediantest { target, indexed, comparisons, alpha, .. }) => {
            let comparisons = rank_comparisons(&comparisons, false)?;
            (target, Job::Tool(Tool::MedianTest(analysis::MedianTestSpec { alpha, indexed, comparisons })))
        }
        AnalyzeTool::Friedman(tool::Friedman { target, indexed, comparisons, nemenyi, alpha, .. }) => {
            let comparisons = rank_comparisons(&comparisons, nemenyi)?;
            (target, Job::Tool(Tool::Friedman(analysis::FriedmanSpec { alpha, indexed, comparisons, nemenyi })))
        }
        AnalyzeTool::Kruskal(tool::Kruskal { target, indexed, comparisons, alpha, .. }) => {
            let comparisons = rank_comparisons(&comparisons, false)?;
            (target, Job::Tool(Tool::KruskalWallis(analysis::KruskalWallisSpec { alpha, indexed, comparisons })))
        }
        AnalyzeTool::Corr(tool::Corr { target, spearman, kendall, no_pearson, listwise, alpha }) => (
            target,
            Job::Tool(Tool::Correlation(analysis::CorrelationSpec {
                pearson: !no_pearson,
                spearman,
                kendall,
                listwise,
                alpha,
            })),
        ),
        AnalyzeTool::Histogram(tool::Histogram { target, bin_size, bins, min, max, below, above, no_graph }) => {
            let size = match (bin_size, bins) {
                (Some(w), _) => analysis::BinSize::Width(w),
                (None, Some(n)) => analysis::BinSize::Count(n),
                (None, None) => analysis::BinSize::Auto,
            };
            let freq = analysis::FreqOptions { min, max, size, below, above };
            (target, Job::Tool(Tool::Histogram(analysis::HistogramSpec { freq, graph: !no_graph })))
        }
        AnalyzeTool::Discfreq(tool::Discfreq {
            target,
            relative,
            cumulative,
            percent,
            no_count,
            case_sensitive,
            sort,
        }) => {
            let spec = analysis::DiscreteFreqSpec {
                count: !no_count,
                relative,
                cumulative,
                percent,
                case_sensitive,
                sort: analysis::DiscSort::from_code(&sort).expect("clap checks the value"),
            };
            (target, Job::Tool(Tool::DiscreteFrequency(spec)))
        }
        AnalyzeTool::Bin2d(tool::Bin2d {
            target,
            stat,
            x_inc,
            x_bins,
            x_min,
            x_max,
            x_centers,
            x_below,
            x_above,
            y_inc,
            y_bins,
            y_min,
            y_max,
            y_centers,
            y_below,
            y_above,
        }) => {
            let size = |inc: Option<f64>, bins: Option<usize>| match (inc, bins) {
                (Some(w), _) => analysis::BinSize::Width(w),
                (None, Some(n)) => analysis::BinSize::Count(n),
                (None, None) => analysis::BinSize::Auto,
            };
            let x = analysis::AxisBins {
                min: x_min,
                max: x_max,
                size: size(x_inc, x_bins),
                centers: x_centers,
                below: x_below,
                above: x_above,
            };
            let y = analysis::AxisBins {
                min: y_min,
                max: y_max,
                size: size(y_inc, y_bins),
                centers: y_centers,
                below: y_below,
                above: y_above,
            };
            let stat = analysis::Bin2dStat::from_code(&stat).expect("clap checks the value");
            (target, Job::Tool(Tool::Binning2D(analysis::Bin2dOptions { x, y, stat })))
        }
        AnalyzeTool::Stemleaf(tool::Stemleaf { target, leaf_unit, split, max_leaves, trim_outliers }) => (
            target,
            Job::Tool(Tool::StemLeaf(analysis::StemLeafOptions {
                leaf_unit,
                auto_split: split,
                max_leaves,
                trim_outliers,
            })),
        ),
        AnalyzeTool::Normality(tool::Normality { target, alpha }) => {
            (target, Job::Tool(Tool::Normality(analysis::NormalitySpec { alpha })))
        }
        AnalyzeTool::Distfit(tool::Distfit { target, family, sample_size }) => {
            use analysis::{DistDiscreteFamily as D, DistFamily as F};
            let mut continuous = Vec::new();
            let mut discrete = Vec::new();
            for f in family {
                match f {
                    DistfitFamilyArg::Normal => continuous.push(F::Normal),
                    DistfitFamilyArg::Lognormal => continuous.push(F::Lognormal),
                    DistfitFamilyArg::Exponential => continuous.push(F::Exponential),
                    DistfitFamilyArg::Gamma => continuous.push(F::Gamma),
                    DistfitFamilyArg::Weibull => continuous.push(F::Weibull),
                    DistfitFamilyArg::Binomial => discrete.push(D::Binomial),
                    DistfitFamilyArg::Poisson => discrete.push(D::Poisson),
                }
            }
            if !continuous.is_empty() && !discrete.is_empty() {
                bail!(
                    "--family mixes continuous and discrete distributions: the Binomial and the Poisson are fitted in a run of their own (run binomial,poisson and the continuous families separately)"
                );
            }
            // No family chosen: the five continuous ones, as before. Discrete families only: no continuous family.
            let families = if continuous.is_empty() && discrete.is_empty() { F::ALL.to_vec() } else { continuous };
            let spec = analysis::DistFitSpec { families, discrete, sample_size };
            (target, Job::Tool(Tool::DistFit(spec)))
        }
        AnalyzeTool::Probplot(tool::Probplot { target, family, no_graph, scores, band }) => (
            target,
            Job::Tool(Tool::ProbPlot(analysis::ProbPlotSpec {
                kind: analysis::ProbPlotKind::Probability,
                family: family_of(family),
                graph: !no_graph,
                scores: scores_of(scores),
                band,
                data_on_x: false,
            })),
        ),
        AnalyzeTool::Qqplot(tool::Qqplot { target, family, no_graph, scores, data_on_x }) => (
            target,
            Job::Tool(Tool::ProbPlot(analysis::ProbPlotSpec {
                kind: analysis::ProbPlotKind::QQ,
                family: family_of(family),
                graph: !no_graph,
                scores: scores_of(scores),
                band: None,
                data_on_x,
            })),
        ),
        AnalyzeTool::Discriminant(tool::Discriminant {
            target,
            priors,
            quadratic,
            no_canonical,
            cross_validation,
            test,
            test_rows,
            all,
            matrices,
            anova,
            equality,
            pooled,
            within,
            functions,
            structure,
            coefficients,
            distance,
            atypicality,
            no_statistics,
            no_scores,
            no_posterior,
            no_summary,
            summary_plot,
            no_graph,
        }) => {
            let priors = match priors.to_ascii_lowercase().as_str() {
                "equal" => analysis::DiscrimPriors::Equal,
                "proportional" => analysis::DiscrimPriors::Proportional,
                other => bail!("--priors takes equal or proportional, not {other:?}"),
            };
            let test_rows = test_rows.as_deref().map(|t| parse_pair::<usize>(t, "row range", "121:150")).transpose()?;
            if test.is_empty() && test_rows.is_some() {
                bail!("--test-rows only applies with --test");
            }
            let spec = analysis::DiscriminantSpec {
                priors,
                function: if quadratic {
                    analysis::DiscrimFunction::Quadratic
                } else {
                    analysis::DiscrimFunction::Linear
                },
                canonical: !no_canonical,
                cross_validation,
                test_rows,
                statistics: !no_statistics,
                scores: !no_scores,
                posterior: !no_posterior,
                summary: !no_summary,
                matrices: all || matrices,
                anova: all || anova,
                equality: all || equality,
                pooled: all || pooled,
                within: all || within,
                functions: all || functions,
                structure: all || structure,
                coefficients: all || coefficients,
                distance: all || distance,
                atypicality: all || atypicality,
                summary_plot: summary_plot && !no_graph,
                score_plot: !no_graph,
                ..Default::default()
            };
            (target, Job::Discriminant { spec, test })
        }
        AnalyzeTool::Pca(tool::Pca {
            target,
            covariance,
            pairwise,
            components,
            standardize_scores,
            no_scores,
            no_graph,
            no_loading_plot,
            no_biplot,
            score_plot,
            x_component,
            y_component,
            label_rows,
            label_column,
        }) => {
            let spec = analysis::PcaSpec {
                correlation: !covariance,
                pairwise,
                components,
                standardize_scores,
                scores: !no_scores,
                scree: !no_graph,
                loading_plot: !no_graph && !no_loading_plot,
                score_plot: score_plot && !no_graph,
                biplot: !no_graph && !no_biplot,
                x_component,
                y_component,
                labels: if label_rows { analysis::ObservationLabels::Rows } else { Default::default() },
            };
            let job = match label_column {
                Some(column) => Job::PcaColumn { spec, column },
                None => Job::Tool(Tool::Pca(spec)),
            };
            (target, job)
        }
        AnalyzeTool::Roc(tool::Roc {
            target,
            positive,
            lower_is_positive,
            confidence,
            cutpoint,
            mark_cutpoint,
            speed,
            no_graph,
        }) => (
            target,
            Job::Tool(Tool::Roc(analysis::RocSpec {
                positive,
                higher_is_positive: !lower_is_positive,
                confidence,
                curve: !no_graph,
                cut_rule: if cutpoint == "youden" {
                    analysis::CutRule::Youden
                } else {
                    analysis::CutRule::EqualSensSpec
                },
                mark_cut_point: mark_cutpoint,
                speed,
            })),
        ),
        AnalyzeTool::Qpcr(tool::Qpcr {
            target,
            control,
            e_target,
            e_reference,
            e_references,
            confidence,
            no_graph,
        }) => (
            target,
            Job::Tool(Tool::Qpcr(analysis::QpcrSpec {
                control,
                e_target,
                e_reference,
                e_references,
                confidence: confidence / 100.0,
                graph: !no_graph,
            })),
        ),
        AnalyzeTool::QpcrCurve(tool::QpcrCurve { target, no_graph }) => {
            (target, Job::Tool(Tool::QpcrCurve(analysis::QpcrCurveSpec { graph: !no_graph })))
        }
        AnalyzeTool::Western(tool::Western { target, control, background, confidence, log2, no_graph }) => (
            target,
            Job::Tool(Tool::Western(analysis::WesternSpec {
                control,
                background,
                confidence: confidence / 100.0,
                graph: !no_graph,
                log2,
            })),
        ),
        AnalyzeTool::Cox(tool::Cox {
            target,
            censor,
            confidence,
            ties,
            strata,
            at,
            residuals,
            ph_test,
            ph_transform,
            ph_graph,
            frequency,
            no_graph,
            reference,
            as_factor,
            interactions,
        }) => {
            let efron = match ties.to_ascii_lowercase().as_str() {
                "breslow" => false,
                "efron" => true,
                other => bail!("--ties takes breslow or efron, not {other:?}"),
            };
            (
                target,
                Job::Tool(Tool::Cox(analysis::CoxSpec {
                    censor,
                    confidence: confidence / 100.0,
                    graph: !no_graph,
                    frequency,
                    efron,
                    strata,
                    at,
                    residuals,
                    ph_test,
                    ph_transform: match ph_transform.as_str() {
                        "km" => analysis::PhTransform::Km,
                        "identity" => analysis::PhTransform::Identity,
                        "log" => analysis::PhTransform::Log,
                        _ => analysis::PhTransform::Rank,
                    },
                    ph_graph,
                    reference,
                    as_factor,
                    interactions,
                })),
            )
        }
        AnalyzeTool::Lifereg(tool::Lifereg {
            target,
            distribution,
            censor,
            frequency,
            percentiles,
            at,
            also_at,
            graph,
            graph_against,
            confidence,
            windows,
            residuals,
            residual_plot,
            reference,
            as_factor,
            interactions,
        }) => {
            let mut more = Vec::new();
            for text in &also_at {
                let v: Vec<f64> = text
                    .split(',')
                    .map(|t| {
                        t.trim()
                            .parse::<f64>()
                            .map_err(|_| anyhow::anyhow!("--also-at: '{}' is not a number", t.trim()))
                    })
                    .collect::<Result<_, _>>()?;
                more.push(v);
            }
            let dist = match distribution.to_ascii_lowercase().as_str() {
                "weibull" => analysis::LifeDist::Weibull,
                "lognormal" => analysis::LifeDist::Lognormal,
                "exponential" => analysis::LifeDist::Exponential,
                other => bail!("--distribution takes weibull, lognormal or exponential, not {other:?}"),
            };
            (
                target,
                Job::Tool(Tool::LifeRegression(analysis::LifeRegressionSpec {
                    dist,
                    censor,
                    frequency,
                    percentiles: percentiles.iter().map(|p| p / 100.0).collect(),
                    at,
                    also_at: more,
                    graph,
                    graph_against,
                    confidence: confidence / 100.0,
                    windows,
                    reference,
                    as_factor,
                    interactions,
                    residuals,
                    residual_plot,
                })),
            )
        }
        AnalyzeTool::Turnbull(tool::Turnbull { target, no_graph, frequency, confidence, band, limits }) => (
            target,
            Job::Tool(Tool::Turnbull(analysis::TurnbullSpec {
                graph: !no_graph,
                frequency,
                confidence: confidence / 100.0,
                band,
                loglog: limits == "loglog",
            })),
        ),
        AnalyzeTool::LifedistInterval(tool::LifedistInterval { target, distribution, no_graph, frequency }) => {
            let dist = match distribution.to_ascii_lowercase().as_str() {
                "weibull" => analysis::LifeDist::Weibull,
                "lognormal" => analysis::LifeDist::Lognormal,
                "exponential" => analysis::LifeDist::Exponential,
                "normal" => analysis::LifeDist::Normal,
                other => bail!("--distribution takes weibull, lognormal, exponential or normal, not {other:?}"),
            };
            (
                target,
                Job::Tool(Tool::LifeDistArbitrary(analysis::LifeDistArbitrarySpec {
                    dist,
                    graph: !no_graph,
                    frequency,
                })),
            )
        }
        AnalyzeTool::Lifedist(tool::Lifedist {
            target,
            distribution,
            censor,
            no_graph,
            frequency,
            band,
            confidence,
        }) => {
            let dist = match distribution.to_ascii_lowercase().as_str() {
                "weibull" => analysis::LifeDist::Weibull,
                "lognormal" => analysis::LifeDist::Lognormal,
                "exponential" => analysis::LifeDist::Exponential,
                "normal" => analysis::LifeDist::Normal,
                other => bail!("--distribution takes weibull, lognormal, exponential or normal, not {other:?}"),
            };
            let spec = analysis::LifeDistSpec {
                dist,
                censor,
                graph: !no_graph,
                frequency,
                band,
                confidence: confidence / 100.0,
            };
            (target, Job::Tool(Tool::LifeDist(spec)))
        }
        AnalyzeTool::Stability(tool::Stability { target, lsl, usl, confidence, alpha, no_graph }) => (
            target,
            Job::Tool(Tool::Stability(analysis::StabilitySpec {
                lower: lsl,
                upper: usl,
                confidence: confidence / 100.0,
                alpha,
                graph: !no_graph,
            })),
        ),
        AnalyzeTool::Gage(tool::Gage {
            target,
            kind,
            study_k,
            tolerance,
            historical_sd,
            alpha,
            reference,
            k_percent,
            resolution,
            process_variation,
            range_method,
            no_graph,
        }) => {
            let kind = match kind.to_ascii_lowercase().as_str() {
                "crossed" | "anova" => analysis::GageKind::Crossed,
                "xbar-r" | "xbar_r" => analysis::GageKind::CrossedXbarR,
                "nested" => analysis::GageKind::Nested,
                "type1" | "type-1" => analysis::GageKind::Type1,
                "linearity" => analysis::GageKind::Linearity,
                other => bail!("--kind must be crossed, xbar-r, nested, type1 or linearity, not {other}"),
            };
            if kind == analysis::GageKind::Type1 && reference.is_none() {
                bail!("--reference is needed for the Type 1 study");
            }
            (
                target,
                Job::Tool(Tool::Gage(analysis::GageSpec {
                    kind,
                    study_k,
                    tolerance,
                    historical_sd,
                    alpha,
                    reference: reference.unwrap_or(0.0),
                    k_percent,
                    resolution,
                    process_variation,
                    range_method,
                    graph: !no_graph,
                })),
            )
        }
        AnalyzeTool::Capability(tool::Capability {
            target,
            lsl,
            usl,
            subgroup,
            within,
            model,
            lambda,
            cpm_target,
            confidence,
            one_sided,
            subgroup_column,
            options,
            no_graph,
        }) => {
            use analysis::{BetweenSigma, NonnormalMethod, WithinSigma};
            let within = match within.to_ascii_lowercase().as_str() {
                "auto" => WithinSigma::Auto,
                "ranges" | "range" | "rbar" => WithinSigma::Ranges,
                "pooled" => WithinSigma::Pooled,
                "sbar" | "s-bar" => WithinSigma::Sbar,
                "median" => WithinSigma::MedianRange,
                "mssd" => WithinSigma::Mssd,
                other => bail!("--within takes auto, ranges, pooled, sbar, median or mssd, not {other:?}"),
            };
            if matches!(within, WithinSigma::Pooled | WithinSigma::Sbar) && subgroup < 2 && !subgroup_column {
                bail!("--within pooled or sbar needs --subgroup 2 or more");
            }
            let between = match options.between.as_deref().map(str::to_ascii_lowercase).as_deref() {
                None => None,
                Some("ranges") => Some(BetweenSigma::Ranges),
                Some("median") => Some(BetweenSigma::MedianRange),
                Some("mssd") => Some(BetweenSigma::Mssd),
                Some(other) => bail!("--between takes ranges, median or mssd, not {other:?}"),
            };
            let nonnormal = match options.nonnormal.to_ascii_lowercase().as_str() {
                "zscore" | "z-score" => NonnormalMethod::ZScore,
                "iso" => NonnormalMethod::Iso,
                other => bail!("--nonnormal takes zscore or iso, not {other:?}"),
            };
            let model = match model.to_ascii_lowercase().as_str() {
                "normal" => analysis::CapModel::Normal,
                "lognormal" => analysis::CapModel::Lognormal,
                "weibull" => analysis::CapModel::Weibull,
                "boxcox" | "box-cox" => analysis::CapModel::BoxCox,
                "johnson" => analysis::CapModel::Johnson,
                other => bail!("--model takes normal, lognormal, weibull, boxcox or johnson, not {other:?}"),
            };
            if (lambda.is_some() || options.exact_lambda) && model != analysis::CapModel::BoxCox {
                bail!("--lambda and --exact-lambda go with --model boxcox");
            }
            (
                target,
                Job::Tool(Tool::Capability(analysis::CapabilitySpec {
                    lsl,
                    usl,
                    subgroup,
                    model,
                    graph: !no_graph,
                    subgroup_column,
                    options: analysis::CapOptions {
                        lambda,
                        round_lambda: !options.exact_lambda,
                        target: cpm_target,
                        confidence: confidence / 100.0,
                        within,
                        moving_range: options.moving_range,
                        between,
                        unbias_within: !options.raw_within,
                        unbias_overall: options.unbias_overall,
                        tolerance: options.tolerance,
                        mean: options.mean,
                        sigma: options.sigma,
                        nonnormal,
                        one_sided,
                    },
                })),
            )
        }
        AnalyzeTool::Controlchart(tool::Controlchart { target, chart, no_graph }) => {
            (target, Job::Tool(Tool::ControlChart(control_chart_spec(&chart, !no_graph)?)))
        }
        AnalyzeTool::Rarechart(tool::Rarechart { target, chart, limits, distribution, sigma, no_graph }) => {
            use analysis::{GLimits, RareChartKind, TDistribution};
            let kind = match chart.to_ascii_lowercase().as_str() {
                "g" => RareChartKind::G,
                "t" => RareChartKind::T,
                other => bail!("--chart takes g or t, not {other:?}"),
            };
            let g_limits = match limits.to_ascii_lowercase().as_str() {
                "probability" => GLimits::Probability,
                "sigma" => GLimits::Sigma,
                other => bail!("--limits takes probability or sigma, not {other:?}"),
            };
            let t_distribution = match distribution.to_ascii_lowercase().as_str() {
                "weibull" => TDistribution::Weibull,
                "exponential" => TDistribution::Exponential,
                other => bail!("--distribution takes weibull or exponential, not {other:?}"),
            };
            (
                target,
                Job::Tool(Tool::RareChart(analysis::RareChartSpec {
                    kind,
                    g_limits,
                    t_distribution,
                    sigma,
                    graph: !no_graph,
                })),
            )
        }
        AnalyzeTool::MonteCarlo(tool::MonteCarlo {
            target,
            inputs,
            formula,
            samples,
            seed,
            lsl,
            usl,
            optimize,
            aim,
            correlations,
            no_graph,
        }) => {
            let mut parsed = Vec::new();
            for text in &inputs {
                parsed.push(analysis::parse_monte_carlo_input(text).map_err(anyhow::Error::msg)?);
            }
            let mut controls = Vec::new();
            for text in &optimize {
                controls.extend(analysis::parse_monte_carlo_controls(text).map_err(anyhow::Error::msg)?);
            }
            let names: Vec<&str> = parsed.iter().map(|(n, _)| n.as_str()).collect();
            let mut pairs = Vec::new();
            for text in &correlations {
                for (i, j, r) in analysis::parse_monte_carlo_correlations(text, &names).map_err(anyhow::Error::msg)? {
                    pairs.push((names[i].to_string(), names[j].to_string(), r));
                }
            }
            (
                target,
                Job::Tool(Tool::MonteCarlo(analysis::MonteCarloSpec {
                    inputs: parsed,
                    formula,
                    samples,
                    seed,
                    lsl,
                    usl,
                    optimize: controls,
                    goal: aim.map_or(analysis::McGoal::Capability, analysis::McGoal::Target),
                    correlations: pairs,
                    graph: !no_graph,
                })),
            )
        }
        AnalyzeTool::MixtureDesign(tool::MixtureDesign {
            target,
            components,
            centroid_design,
            degree,
            axial,
            centroid,
            replicates,
            totals,
            lower,
            no_randomize,
            seed,
        }) => (
            target,
            Job::Tool(Tool::MixtureDesign(analysis::MixtureDesignSpec {
                components,
                kind: if centroid_design {
                    analysis::MixtureKind::SimplexCentroid
                } else {
                    analysis::MixtureKind::SimplexLattice
                },
                degree,
                axial,
                centroid,
                replicates,
                totals,
                lower,
                randomize: !no_randomize,
                seed,
            })),
        ),
        AnalyzeTool::FactorialDesign(tool::FactorialDesign {
            target,
            factors,
            fraction,
            replicates,
            center_points,
            no_randomize,
            seed,
        }) => (
            target,
            Job::Tool(Tool::FactorialDesign(analysis::FactorialDesignSpec {
                factors,
                fraction,
                replicates,
                center_points,
                randomize: !no_randomize,
                seed,
            })),
        ),
        AnalyzeTool::SplitPlotDesign(tool::SplitPlotDesign {
            target,
            whole_plot_factors,
            subplot_factors,
            replicates,
            no_randomize,
            seed,
        }) => (
            target,
            Job::Tool(Tool::SplitPlotDesign(analysis::SplitPlotDesignSpec {
                whole_plot_factors,
                subplot_factors,
                replicates,
                randomize: !no_randomize,
                seed,
            })),
        ),
        AnalyzeTool::SplitPlotEffects(tool::SplitPlotEffects { target, whole_plot_factors, no_graph }) => (
            target,
            Job::Tool(Tool::SplitPlotEffects(analysis::SplitPlotEffectsSpec { whole_plot_factors, graph: !no_graph })),
        ),
        AnalyzeTool::FactorialEffects(tool::FactorialEffects { target, no_graph, half_normal }) => (
            target,
            Job::Tool(Tool::FactorialEffects(analysis::FactorialEffectsSpec { graph: !no_graph, half_normal })),
        ),
        AnalyzeTool::Randomforest(tool::Randomforest {
            target,
            task,
            trees,
            mtry,
            min_leaf,
            max_depth,
            seed,
            no_graph,
        }) => {
            let task = match task.to_ascii_lowercase().as_str() {
                "auto" => analysis::ForestTask::Auto,
                "classification" => analysis::ForestTask::Classification,
                "regression" => analysis::ForestTask::Regression,
                other => bail!("--task takes auto, classification or regression, not {other:?}"),
            };
            (
                target,
                Job::Tool(Tool::RandomForest(analysis::RandomForestSpec {
                    task,
                    trees,
                    mtry,
                    min_leaf,
                    max_depth,
                    seed,
                    graph: !no_graph,
                })),
            )
        }
        AnalyzeTool::Arima(tool::Arima {
            target,
            p,
            d,
            q,
            no_constant,
            horizon,
            confidence,
            auto,
            max_p,
            max_q,
            sp,
            sd,
            sq,
            period,
            method,
            no_graph,
        }) => (
            target,
            Job::Tool(Tool::Arima(analysis::ArimaSpec {
                p,
                d,
                q,
                constant: !no_constant,
                horizon,
                confidence: confidence / 100.0,
                graph: !no_graph,
                auto: auto.then_some((max_p, max_q)),
                seasonal: analysis::ArimaSeasonal { p: sp, d: sd, q: sq, period },
                method: if method == "ml" { analysis::ArimaMethod::Ml } else { analysis::ArimaMethod::Css },
            })),
        ),
        AnalyzeTool::Forecast(tool::Forecast {
            target,
            model,
            period,
            constants,
            horizon,
            damped,
            phi,
            confidence,
            initial,
            init_points,
            arima_constants,
            season_level,
            plot_smoothed,
            no_graph,
        }) => {
            let auto = model.eq_ignore_ascii_case("auto");
            let model = match model.to_ascii_lowercase().as_str() {
                "simple" => analysis::SmoothModel::Simple,
                "holt" | "auto" => analysis::SmoothModel::Holt,
                "additive" => analysis::SmoothModel::WintersAdditive,
                "multiplicative" => analysis::SmoothModel::WintersMultiplicative,
                other => bail!("--model takes simple, holt, additive, multiplicative or auto, not {other:?}"),
            };
            let constants = match constants {
                None => None,
                Some(text) => {
                    let v: Vec<f64> = text
                        .split(',')
                        .map(|t| t.trim().parse::<f64>())
                        .collect::<std::result::Result<_, _>>()
                        .map_err(|_| anyhow::anyhow!("--constants takes numbers separated by commas (got {text:?})"))?;
                    if v.len() != model.constants() {
                        bail!("--constants: the {} model takes {} constant(s)", model.name(), model.constants());
                    }
                    let mut c = [0.0; 3];
                    c[..v.len()].copy_from_slice(&v);
                    Some(c)
                }
            };
            (
                target,
                Job::Tool(Tool::ExpSmooth(analysis::ExpSmoothSpec {
                    model,
                    period,
                    constants,
                    horizon,
                    graph: !no_graph,
                    damping: match (damped, phi) {
                        (_, Some(p)) => analysis::Damping::Given(p),
                        (true, None) => analysis::Damping::Fitted,
                        (false, None) => analysis::Damping::None,
                    },
                    confidence: confidence / 100.0,
                    auto,
                    init: match (init_points, initial.as_str()) {
                        (Some(0), _) => bail!("--init-points takes at least 1"),
                        (Some(k), "heuristic" | "regression") => analysis::SmoothInit::FirstPoints(k),
                        (Some(_), other) => bail!("--init-points does not go with --initial {other}"),
                        (None, "estimated") => analysis::SmoothInit::Estimated,
                        (None, "regression") => analysis::SmoothInit::FirstPoints(0),
                        (None, "detrended") => analysis::SmoothInit::Detrended,
                        _ => analysis::SmoothInit::Heuristic,
                    },
                    arima_constants,
                    season: if season_level == "old" {
                        analysis::SeasonUpdate::OldLevel
                    } else {
                        analysis::SeasonUpdate::NewLevel
                    },
                    plot_smoothed,
                })),
            )
        }
        AnalyzeTool::TrendAnalysis(tool::TrendAnalysis { target, model, horizon, no_graph }) => {
            let model = match model.as_str() {
                "quadratic" => analysis::TrendModel::Quadratic,
                "exponential" => analysis::TrendModel::Exponential,
                "logistic" => analysis::TrendModel::Logistic,
                _ => analysis::TrendModel::Linear,
            };
            let spec = analysis::TrendAnalysisSpec { model, horizon, graph: !no_graph };
            (target, Job::Tool(Tool::TrendAnalysis(spec)))
        }
        AnalyzeTool::MovingAverage(tool::MovingAverage {
            target,
            length,
            centre,
            horizon,
            confidence,
            plot_fits,
            no_graph,
        }) => {
            let spec = analysis::MovingAverageSpec {
                length,
                centre,
                horizon,
                confidence: confidence / 100.0,
                graph: !no_graph,
                plot_fits,
            };
            (target, Job::Tool(Tool::MovingAverage(spec)))
        }
        AnalyzeTool::Stationarity(tool::Stationarity {
            target,
            adf_terms,
            adf_lags,
            kpss_null,
            kpss_lags,
            kpss_auto,
            pp,
            pp_lags,
        }) => {
            let adf_terms = match adf_terms.to_ascii_lowercase().as_str() {
                "constant" => analysis::AdfTerms::Constant,
                "trend" => analysis::AdfTerms::Trend,
                "none" => analysis::AdfTerms::None,
                other => bail!("--adf-terms takes constant, trend or none, not {other:?}"),
            };
            let kpss_null = match kpss_null.to_ascii_lowercase().as_str() {
                "level" => analysis::KpssNull::Level,
                "trend" => analysis::KpssNull::Trend,
                other => bail!("--kpss-null takes level or trend, not {other:?}"),
            };
            (
                target,
                Job::Tool(Tool::Stationarity(analysis::StationaritySpec {
                    adf_terms,
                    adf_lags,
                    kpss_null,
                    kpss_lags,
                    kpss_auto,
                    pp,
                    pp_lags,
                })),
            )
        }
        AnalyzeTool::Decompose(tool::Decompose {
            target,
            period,
            model,
            method,
            seasonal_only,
            horizon,
            stl,
            stl_seasonal,
            robust,
            no_graph,
        }) => {
            let trend_line = method == "line";
            if (seasonal_only || horizon > 0) && (stl || !trend_line) {
                bail!("--seasonal-only and --horizon belong to the method line");
            }
            let model = match model.to_ascii_lowercase().as_str() {
                "additive" => analysis::DecomposeModel::Additive,
                "multiplicative" => analysis::DecomposeModel::Multiplicative,
                other => bail!("--model takes additive or multiplicative, not {other:?}"),
            };
            let stl = stl.then_some(analysis::StlOptions { seasonal: stl_seasonal, robust });
            let spec =
                analysis::DecomposeSpec { period, model, graph: !no_graph, stl, trend_line, seasonal_only, horizon };
            (target, Job::Tool(Tool::Decompose(spec)))
        }
        AnalyzeTool::Acf(tool::Acf { target, lags, confidence, no_graph }) => (
            target,
            Job::Tool(Tool::Acf(analysis::AcfSpec {
                lags: lags.unwrap_or(0),
                confidence: confidence / 100.0,
                graph: !no_graph,
            })),
        ),
        AnalyzeTool::Manhattan(tool::Manhattan { target, threshold, palette, gap, label_hits, no_graph }) => (
            target,
            Job::Tool(Tool::Manhattan(analysis::ManhattanSpec {
                threshold,
                graph: !no_graph,
                alternate: !palette,
                gap_percent: gap,
                label_hits,
            })),
        ),
        AnalyzeTool::Pivot(args) => {
            let PivotArgs {
                target,
                row,
                column,
                data,
                method,
                row_totals,
                column_totals,
                sort_rows,
                sort_columns,
                normalize,
                no_zeros,
                info,
                param_from,
                combine,
                mode,
                threshold,
                reference,
                label,
                extra_rows,
                extra_columns,
            } = *args;
            use argos_core::pivot::{Combine, CombineMode, InfoPosition, Method, Normalize, PivotOptions, Sort};
            if !target.y.is_empty() || target.rows.is_some() || target.x_range.is_some() {
                bail!("a pivot table takes its columns from --row, --column and --data and reads the whole sheet");
            }
            // An option the chosen settings do not use is refused, not dropped.
            if combine == "none" {
                let given = [
                    ("--mode", mode.is_some()),
                    ("--threshold", threshold.is_some()),
                    ("--reference", reference.is_some()),
                    ("--label", label.is_some()),
                ];
                if let Some((option, _)) = given.iter().find(|(_, given)| *given) {
                    bail!("{option} is for combining smaller values: add --combine column or --combine row");
                }
            } else if reference.is_some() && !matches!(mode.as_deref(), Some("ref-percent" | "ref-top")) {
                bail!("--reference is used by --mode ref-percent and ref-top only");
            }
            if param_from.is_some() && info != "param" {
                bail!("--param-from names the parameter row: add --info param");
            }
            let sort = |s: &str| match s {
                "label" => Sort::LabelsAscending,
                "label-desc" => Sort::LabelsDescending,
                "total" => Sort::TotalsAscending,
                "total-desc" => Sort::TotalsDescending,
                _ => Sort::None,
            };
            let method = match method.as_str() {
                "sum" => Method::Sum,
                "mean" => Method::Mean,
                "min" => Method::Min,
                "max" => Method::Max,
                _ => Method::Count,
            };
            if method != Method::Count && data.is_none() {
                bail!("choose a data column to summarize with --data");
            }
            let options = PivotOptions {
                method,
                row_totals,
                column_totals,
                sort_rows: sort(&sort_rows),
                sort_columns: sort(&sort_columns),
                normalize: match normalize.as_str() {
                    "fraction" => Normalize::Fraction,
                    "percent" => Normalize::Percent,
                    _ => Normalize::None,
                },
                zeros: !no_zeros,
                info: match info.as_str() {
                    "long" => InfoPosition::LongName,
                    "append" => InfoPosition::AppendToLongName,
                    "param" => InfoPosition::Parameter,
                    _ => InfoPosition::Comments,
                },
                combine: match combine.as_str() {
                    "column" => Combine::Column,
                    "row" => Combine::Row,
                    _ => Combine::None,
                },
                mode: match mode.as_deref().unwrap_or("percent") {
                    "ref-percent" => CombineMode::PercentOfReference,
                    "top" => CombineMode::TopOfTotal,
                    "ref-top" => CombineMode::TopOfReference,
                    _ => CombineMode::PercentOfTotal,
                },
                threshold,
                reference: reference.unwrap_or_default(),
                others_label: label.unwrap_or_default(),
                extra_rows: extra_rows.unwrap_or_default(),
                extra_columns: extra_columns.unwrap_or_default(),
                param_from: param_from.unwrap_or_default(),
                // The columns are looked up once the project is loaded.
                ..PivotOptions::new(Vec::new(), argos_core::ColumnId(0), None)
            };
            (target, Job::Pivot { row, column, data, options: Box::new(options) })
        }
        AnalyzeTool::Timepivot(tool::Timepivot { target, period, stat, every, fiscal_start, by }) => {
            let by = match by.as_deref().map(|b| b.trim().to_ascii_lowercase()) {
                None => None,
                Some(b) if b == "minute" => Some(analysis::PivotBy::MinuteOfHour),
                Some(b) if b == "hour" => Some(analysis::PivotBy::HourOfDay),
                Some(b) if b == "weekday" || b == "day" => Some(analysis::PivotBy::DayOfWeek),
                Some(b) if b == "monthday" => Some(analysis::PivotBy::DayOfMonth),
                Some(b) if b == "month" => Some(analysis::PivotBy::MonthOfYear),
                Some(other) => {
                    bail!("--by must be minute, hour, weekday, monthday or month (got \"{other}\")")
                }
            };
            if every == 0 {
                bail!("--every must be at least 1");
            }
            if !(1..=12).contains(&fiscal_start) {
                bail!("--fiscal-start must be a month from 1 to 12 (got {fiscal_start})");
            }
            let period = match analysis::PivotPeriod::ALL
                .into_iter()
                .find(|p| p.name().eq_ignore_ascii_case(period.trim()))
            {
                Some(p) => p,
                None => bail!("--period must be minute, hour, day, week, month, quarter or year (got \"{period}\")"),
            };
            let stat = match stat.trim().to_ascii_lowercase().as_str() {
                "sum" => analysis::PivotStat::Sum,
                "mean" => analysis::PivotStat::Mean,
                "count" => analysis::PivotStat::Count,
                "min" | "minimum" => analysis::PivotStat::Min,
                "max" | "maximum" => analysis::PivotStat::Max,
                "median" => analysis::PivotStat::Median,
                other => bail!("--stat must be sum, mean, count, min, max or median (got \"{other}\")"),
            };
            (target, Job::Tool(Tool::TimePivot(analysis::TimePivotSpec { period, stat, every, fiscal_start, by })))
        }
        AnalyzeTool::Binscatter(tool::Binscatter { target, bins, equal_width, width, error, fit, no_graph }) => {
            if bins == 0 {
                bail!("--bins must be at least 1");
            }
            let rule = match width {
                Some(w) => analysis::BinRule::Width(w),
                None if equal_width => analysis::BinRule::EqualWidth(bins),
                None => analysis::BinRule::EqualCount(bins),
            };
            let error = match error.as_str() {
                "sd" => analysis::BinError::Sd,
                "se" => analysis::BinError::Se,
                "ci" => analysis::BinError::Ci95,
                _ => analysis::BinError::None,
            };
            (target, Job::Tool(Tool::BinScatter(analysis::BinScatterSpec { rule, graph: !no_graph, error, fit })))
        }
        AnalyzeTool::Changepoint(tool::Changepoint { target, change, penalty, min_segment, no_graph }) => {
            let kind = match change.trim().to_ascii_lowercase().as_str() {
                "mean" => analysis::ChangeKind::Mean,
                "variance" | "var" => analysis::ChangeKind::Variance,
                "meanvar" | "meanvariance" | "both" => analysis::ChangeKind::MeanVariance,
                other => bail!("--change must be mean, variance or meanvar (got \"{other}\")"),
            };
            let penalty = match penalty.trim().to_ascii_lowercase().as_str() {
                "mbic" => analysis::ChangePenalty::Mbic,
                "bic" | "sic" => analysis::ChangePenalty::Bic,
                "aic" => analysis::ChangePenalty::Aic,
                "hq" | "hannan-quinn" => analysis::ChangePenalty::HannanQuinn,
                other => match other.parse::<f64>() {
                    Ok(v) if v.is_finite() && v >= 0.0 => analysis::ChangePenalty::Manual(v),
                    _ => bail!("--penalty must be mbic, bic, aic, hq or a number of at least 0 (got \"{other}\")"),
                },
            };
            (
                target,
                Job::Tool(Tool::ChangePoint(analysis::ChangePointSpec {
                    kind,
                    penalty,
                    min_segment,
                    graph: !no_graph,
                })),
            )
        }
        AnalyzeTool::Quantreg(tool::Quantreg { target, quantiles, no_intercept, no_graph, se }) => (
            target,
            Job::Tool(Tool::QuantReg(analysis::QuantRegSpec {
                quantiles,
                intercept: !no_intercept,
                graph: !no_graph,
                se: match se.as_str() {
                    "iid" => Some(analysis::QuantRegSe::Iid),
                    "none" => None,
                    _ => Some(analysis::QuantRegSe::Robust),
                },
            })),
        ),
        AnalyzeTool::Kmeans(tool::Kmeans { target, clusters, max_passes, no_anova, no_membership, no_graph }) => (
            target,
            Job::Tool(Tool::Kmeans(analysis::KmeansSpec {
                clusters,
                max_passes,
                anova: !no_anova,
                membership: !no_membership,
                member_distance: !no_membership,
                graph: !no_graph,
            })),
        ),
        AnalyzeTool::KaplanMeier(tool::KaplanMeier {
            target,
            censor,
            confidence,
            no_quartiles,
            no_mean,
            log_rank,
            breslow,
            tarone_ware,
            band,
            loglog,
            frequency,
            one_minus,
            hazard,
            log_survival,
            pairwise,
            no_graph,
        }) => (
            target,
            Job::Tool(Tool::KaplanMeier(analysis::KaplanMeierSpec {
                censor,
                confidence,
                quartiles: !no_quartiles,
                mean: !no_mean,
                log_rank,
                breslow,
                tarone_ware,
                curve: !no_graph,
                band,
                loglog,
                frequency,
                one_minus,
                hazard,
                log_survival,
                pairwise,
            })),
        ),
        AnalyzeTool::WeibullFit(tool::WeibullFit {
            target,
            censor,
            confidence,
            covariance,
            hazard,
            no_survival,
            frequency,
        }) => (
            target,
            Job::Tool(Tool::WeibullFit(analysis::WeibullFitSpec {
                censor,
                confidence,
                covariance,
                survival_plot: !no_survival,
                hazard_plot: hazard,
                frequency,
            })),
        ),
        AnalyzeTool::GraphSummary(tool::GraphSummary { target, groups, level, arrangement }) => {
            no_x_range(&target, "the graphical summary")?;
            let Some(arrangement) = analysis::GraphArrangement::from_word(&arrangement) else {
                bail!("--arrangement is separate, per-variable, per-group or all-in-one; got \"{arrangement}\"");
            };
            (target, Job::GraphSummary { groups, level, arrangement })
        }
        AnalyzeTool::Sort(tool::Sort { target, by, descending }) => {
            whole_sheet_only(&target, "sort")?;
            (target, Job::Sort { by, descending })
        }
        AnalyzeTool::Filter(tool::Filter { target, condition, in_place }) => {
            whole_sheet_only(&target, "filter")?;
            (target, Job::Filter { condition, in_place })
        }
        AnalyzeTool::Append(_) => bail!("append takes a project and runs on its own path (analyze append)"),
    })
}

/// The switches of `--association`.
fn crosstab_measures(chosen: &[AssociationArg]) -> analysis::CrosstabMeasures {
    let on = |m: AssociationArg| chosen.contains(&m) || chosen.contains(&AssociationArg::All);
    analysis::CrosstabMeasures {
        phi: on(AssociationArg::Phi),
        cramer_v: on(AssociationArg::Cramer),
        contingency: on(AssociationArg::Ccoeff),
        gamma: on(AssociationArg::Gamma),
        kendall: on(AssociationArg::Kendall),
        somers_d: on(AssociationArg::Somer),
        lambda: on(AssociationArg::Lambda),
        uncertainty: on(AssociationArg::Ucoeff),
    }
}

/// The options of `analyze controlchart`.
fn control_chart_spec(a: &ControlChartArgs, graph: bool) -> Result<analysis::ControlChartSpec> {
    use analysis::{ChartType, ControlOptions, ControlSigma};
    let chart = ChartType::parse(&a.chart)
        .ok_or_else(|| anyhow!("--chart takes {}, not {:?}", ChartType::ALL.map(ChartType::key).join(", "), a.chart))?;
    let method = match a.method.to_ascii_lowercase().as_str() {
        "auto" => ControlSigma::Auto,
        "rbar" => ControlSigma::Rbar,
        "sbar" => ControlSigma::Sbar,
        "pooled" => ControlSigma::Pooled,
        "mr" => ControlSigma::MovingRange,
        "median-mr" => ControlSigma::MedianRange,
        "mssd" => ControlSigma::Mssd,
        other => bail!("--method takes auto, rbar, sbar, pooled, mr, median-mr or mssd, not {other:?}"),
    };
    Ok(analysis::ControlChartSpec {
        options: ControlOptions {
            chart,
            mean: a.mean,
            sigma: a.sigma,
            method,
            unbias: !a.raw,
            range_length: a.mr_length,
            average_length: a.average_length,
            weight: a.weight,
            target: a.target,
            h: a.h,
            slack: a.slack,
            fir: a.fir,
            reset: a.reset,
            tests: analysis::parse_control_tests(&a.tests).map_err(anyhow::Error::msg)?,
        },
        subgroup: a.subgroup,
        last_column: a.subgroup_column,
        graph,
    })
}

/// The added tables of the one-way and two-way ANOVA.
fn anova_extras(args: AnovaExtraArgs) -> analysis::AnovaExtras {
    let on = [args.levene, args.levene_squared, args.brown_forsythe];
    analysis::AnovaExtras {
        variance_tests: analysis::EqualVarianceTest::ALL
            .into_iter()
            .zip(on)
            .filter_map(|(t, on)| on.then_some(t))
            .collect(),
        variance_alpha: args.variance_alpha,
        effect_size: args.effect_size,
        power_actual: args.power,
        power_sizes: args.power_sizes,
        power_alpha: args.power_alpha,
        letters: args.letters,
        means_plots: means_errors(&args.means_plot),
        means_comparison_plot: args.means_comparison_plot,
    }
}

/// The error bars of the means plots the command line asked for (T840), in the order given.
fn means_errors(args: &[MeansErrorArg]) -> Vec<analysis::MeansError> {
    args.iter()
        .map(|a| match a {
            MeansErrorArg::Sd => analysis::MeansError::Sd,
            MeansErrorArg::Se => analysis::MeansError::Se,
        })
        .collect()
}

/// The tools that read factor columns have no X column to limit; say so before running instead of failing in
/// the tool.
fn no_x_range(target: &TargetArgs, tool: &str) -> Result<()> {
    if target.x_range.is_some() {
        bail!("{tool} has no X column to limit, so --x-range cannot be used with it; choose rows with --rows");
    }
    Ok(())
}

/// The comparisons of a rank test as the command line gives them; `other` is a second kind of comparison (Nemenyi)
/// that also uses `--comparison-alpha`.
fn rank_comparisons(args: &DunnArgs, other: bool) -> Result<analysis::RankComparisons> {
    if args.comparison_alpha.is_some() && !args.dunn && !other {
        bail!("--comparison-alpha is the level of the pairwise comparisons; ask for them with --dunn");
    }
    let default = analysis::RankComparisons::default();
    Ok(analysis::RankComparisons {
        dunn: args.dunn,
        adjust: match args.adjust {
            None | Some(AdjustArg::Bonferroni) => analysis::PAdjust::Bonferroni,
            Some(AdjustArg::Holm) => analysis::PAdjust::Holm,
            Some(AdjustArg::None) => analysis::PAdjust::None,
        },
        alpha: args.comparison_alpha.unwrap_or(default.alpha),
    })
}

/// The job of `analyze append` (T846) and the workbook it names (`--book`). The sheets are looked up in the project
/// once it is loaded; the options are read here so a wrong value is refused before anything runs.
pub fn append_job(a: &tool::Append) -> Result<(Option<String>, Job)> {
    let spec = argos_core::append_sheets::AppendSpec {
        sheets: Vec::new(),
        by: match a.by {
            AppendByArg::Column => argos_core::append_sheets::AppendBy::Column,
            AppendByArg::Row => argos_core::append_sheets::AppendBy::Row,
        },
        end_of_column: a.end_of_column,
        match_names: a.match_names,
        common_only: a.common_only,
        identifier: match a.identifier.unwrap_or(if a.end_of_column {
            AppendIdentifierArg::None
        } else {
            AppendIdentifierArg::Sheet
        }) {
            AppendIdentifierArg::None => argos_core::append_sheets::AppendIdentifier::None,
            AppendIdentifierArg::Range => argos_core::append_sheets::AppendIdentifier::Range,
            AppendIdentifierArg::Book => argos_core::append_sheets::AppendIdentifier::Book,
            AppendIdentifierArg::Sheet => argos_core::append_sheets::AppendIdentifier::Sheet,
            AppendIdentifierArg::Index => argos_core::append_sheets::AppendIdentifier::Index,
            AppendIdentifierArg::Label => argos_core::append_sheets::AppendIdentifier::Label,
        },
        // Read only when the identifier is Index: a bad index does not block the other identifiers.
        index: match a.identifier {
            Some(AppendIdentifierArg::Index) => argos_core::append_sheets::parse_index(&a.index)?,
            _ => (1.0, 1.0),
        },
        identifier_first: a.identifier_first,
    };
    Ok((a.book.clone(), Job::Append { sheets: a.sheets.clone(), lists: true, spec: Box::new(spec) }))
}

/// Sorting and filtering work on all rows and columns of a sheet; refuse the options that choose
/// rows or columns instead of silently ignoring them.
fn whole_sheet_only(target: &TargetArgs, tool: &str) -> Result<()> {
    let given: Vec<&str> =
        [(!target.y.is_empty(), "--y"), (target.rows.is_some(), "--rows"), (target.x_range.is_some(), "--x-range")]
            .into_iter()
            .filter_map(|(set, name)| set.then_some(name))
            .collect();
    if given.is_empty() {
        Ok(())
    } else {
        bail!("{tool} works on all rows and columns of the sheet; {} cannot be used with it", given.join(", "))
    }
}

/// The power tool's request (`analyze power`). Needs no data.
pub fn power_spec(a: AnalyzeTool) -> Result<analysis::PowerSpec> {
    let AnalyzeTool::Power(tool::Power {
        test,
        sizes,
        powers,
        mean1,
        mean2,
        alternatives,
        sd,
        levels,
        css,
        alpha,
        one_sided,
        side,
        ratio,
        pooled,
        unpooled,
        exact,
        variance_method,
        exposure,
        curve,
        export: _,
        save: _,
    }) = a
    else {
        unreachable!("called for the power tool only");
    };
    if sizes.is_empty() == powers.is_empty() {
        bail!("give either --sizes (to find powers) or --powers (to find sample sizes)");
    }
    if (pooled || unpooled) && test != PowerTestArg::TwoProportions {
        bail!("--{} is for the two-proportion test", if pooled { "pooled" } else { "unpooled" });
    }
    if variance_method != VarianceMethodArg::Both && test != PowerTestArg::TwoVariances {
        bail!("--variance-method is for the two-variance test");
    }
    let exposure = match exposure[..] {
        [] => (1.0, 1.0),
        [t] if test == PowerTestArg::TwoPoissonRates => (t, t),
        [t] => (t, 1.0),
        [t1, t2] => (t1, t2),
        _ => bail!("--exposure takes one value, or two for two groups"),
    };
    Ok(analysis::PowerSpec {
        kind: match test {
            PowerTestArg::OneSample => analysis::PowerKind::OneSampleT,
            PowerTestArg::TwoSample => analysis::PowerKind::TwoSampleT,
            PowerTestArg::Paired => analysis::PowerKind::PairedT,
            PowerTestArg::Anova => analysis::PowerKind::Anova,
            PowerTestArg::OneProportion => analysis::PowerKind::OneProportion,
            PowerTestArg::TwoProportions => analysis::PowerKind::TwoProportions,
            PowerTestArg::OneVariance => analysis::PowerKind::OneVariance,
            PowerTestArg::TwoVariances => analysis::PowerKind::TwoVariances,
            PowerTestArg::OnePoissonRate => analysis::PowerKind::OnePoissonRate,
            PowerTestArg::TwoPoissonRates => analysis::PowerKind::TwoPoissonRates,
        },
        goal: if sizes.is_empty() {
            analysis::PowerGoal::SampleSize(powers)
        } else {
            analysis::PowerGoal::Power(sizes)
        },
        alpha,
        two_sided: !one_sided && side.is_none(),
        mean1,
        mean2,
        sd,
        levels,
        css,
        ratio,
        pooled: !unpooled,
        exact,
        alternatives,
        side: side.map(|s| match s {
            PowerSideArg::Greater => analysis::PowerSide::Greater,
            PowerSideArg::Less => analysis::PowerSide::Less,
        }),
        levene: variance_method != VarianceMethodArg::F,
        f_test: variance_method != VarianceMethodArg::Levene,
        exposure,
        curve,
    })
}

/// The request of `analyze estimation-size`. Needs no data.
pub fn estimation_spec(a: AnalyzeTool) -> Result<analysis::EstimationSpec> {
    let AnalyzeTool::EstimationSize(tool::EstimationSize {
        parameter,
        value,
        margins,
        sizes,
        level,
        interval,
        sd_known,
        exposure,
        export: _,
        save: _,
    }) = a
    else {
        unreachable!("called for the estimation tool only");
    };
    if sizes.is_empty() == margins.is_empty() {
        bail!("give either --margins (to find sample sizes) or --sizes (to find margins of error)");
    }
    if sd_known && parameter != EstimatedParameterArg::Mean {
        bail!("--sd-known is for the mean");
    }
    if exposure != 1.0 && parameter != EstimatedParameterArg::PoissonRate {
        bail!("--exposure is for a Poisson rate");
    }
    Ok(analysis::EstimationSpec {
        plan: EstimationPlan {
            parameter: match parameter {
                EstimatedParameterArg::Mean => EstimatedParameter::Mean { sd_known },
                EstimatedParameterArg::Sd => EstimatedParameter::StandardDeviation,
                EstimatedParameterArg::Variance => EstimatedParameter::Variance,
                EstimatedParameterArg::Proportion => EstimatedParameter::Proportion,
                EstimatedParameterArg::PoissonRate => EstimatedParameter::PoissonRate,
                EstimatedParameterArg::PoissonMean => EstimatedParameter::PoissonMean,
            },
            value,
            level: level / 100.0,
            side: match interval {
                EstimationSideArg::TwoSided => IntervalSide::TwoSided,
                EstimationSideArg::LowerBound => IntervalSide::LowerBound,
                EstimationSideArg::UpperBound => IntervalSide::UpperBound,
            },
            exposure,
        },
        goal: if sizes.is_empty() {
            analysis::EstimationGoal::SampleSizes(margins)
        } else {
            analysis::EstimationGoal::Margins(sizes)
        },
    })
}

/// The operator of `math` and `subtract-ref`.
pub(crate) fn curve_op(op: MathKind) -> analysis::CurveOp {
    match op {
        MathKind::Add => analysis::CurveOp::Add,
        MathKind::Subtract => analysis::CurveOp::Subtract,
        MathKind::Multiply => analysis::CurveOp::Multiply,
        MathKind::Divide => analysis::CurveOp::Divide,
        MathKind::Power => analysis::CurveOp::Power,
    }
}

pub(crate) fn operand_spec(o: OperandArgs) -> OperandSpec {
    OperandSpec {
        value: o.value,
        reference: o.reference,
        ref_file: o.ref_file,
        ref_book: o.ref_book,
        ref_sheet: o.ref_sheet,
        common: o.common,
    }
}

pub(crate) fn local_span(span: f64) -> analysis::LocalSpan {
    if span > 0.0 { analysis::LocalSpan::Proportion(span) } else { analysis::LocalSpan::Points }
}

fn wavelet_ext(ext: WaveletExtArg) -> analysis::WaveletExtension {
    match ext {
        WaveletExtArg::Periodic => analysis::WaveletExtension::Periodic,
        WaveletExtArg::Pad0 => analysis::WaveletExtension::ZeroPadded,
    }
}

fn wavelet_arg(text: &str) -> Result<Wavelet> {
    Wavelet::parse(text).ok_or_else(|| {
        anyhow!("{text:?} is not a wavelet: haar, db2..db10, b11, b13, b15, b22, b24, b26, b28, b31, b33, b35 or b37")
    })
}

fn fft_correction(c: FftCorrectionArg) -> analysis::WindowCorrection {
    match c {
        FftCorrectionArg::None => analysis::WindowCorrection::None,
        FftCorrectionArg::Amplitude => analysis::WindowCorrection::Amplitude,
        FftCorrectionArg::Power => analysis::WindowCorrection::Power,
    }
}

fn fft_graphs(kinds: &[FftGraphArg]) -> Vec<analysis::FftGraphKind> {
    use analysis::FftGraphKind as K;
    kinds
        .iter()
        .map(|k| match k {
            FftGraphArg::AmplitudePhase => K::AmplitudePhase,
            FftGraphArg::PowerPhase => K::PowerPhase,
            FftGraphArg::RealImaginary => K::RealImaginary,
            FftGraphArg::Real => K::Real,
            FftGraphArg::Imaginary => K::Imaginary,
            FftGraphArg::Magnitude => K::Magnitude,
            FftGraphArg::Amplitude => K::Amplitude,
            FftGraphArg::Phase => K::Phase,
            FftGraphArg::Power => K::Power,
            FftGraphArg::Db => K::Db,
        })
        .collect()
}

fn fft_window(w: FftWindowArg) -> analysis::FftWindow {
    match w {
        FftWindowArg::Rectangle => analysis::FftWindow::Rectangle,
        FftWindowArg::Welch => analysis::FftWindow::Welch,
        FftWindowArg::Triangular => analysis::FftWindow::Triangular,
        FftWindowArg::Bartlett => analysis::FftWindow::Bartlett,
        FftWindowArg::Hanning => analysis::FftWindow::Hanning,
        FftWindowArg::Hamming => analysis::FftWindow::Hamming,
        FftWindowArg::Blackman => analysis::FftWindow::Blackman,
    }
}

fn scores_of(s: ScoresArg) -> analysis::PlotScores {
    match s {
        ScoresArg::Filliben => analysis::PlotScores::Filliben,
        ScoresArg::Blom => analysis::PlotScores::Blom,
        ScoresArg::Benard => analysis::PlotScores::Benard,
        ScoresArg::Hazen => analysis::PlotScores::Hazen,
        ScoresArg::VanDerWaerden => analysis::PlotScores::VanDerWaerden,
        ScoresArg::KaplanMeier => analysis::PlotScores::KaplanMeier,
    }
}

/// The gridding settings of Interpolate Z from XY. A setting the method does not use is refused, as the matrix
/// conversion refuses it; the method itself is checked by the core (Automatic, regular and sparse are refused).
fn interp_z_options(a: &tool::InterpolateZ) -> Result<argos_core::matrix_grid::GridOptions> {
    use argos_core::matrix_grid::{Duplicates, GridMethod as M, GridOptions};
    let method = match a.method {
        GridMethodArg::Auto => M::Auto,
        GridMethodArg::Regular => M::Regular,
        GridMethodArg::Sparse => M::Sparse,
        GridMethodArg::RenkaCline => M::RenkaCline,
        GridMethodArg::Shepard => M::Shepard,
        GridMethodArg::ThinPlateSpline => M::ThinPlateSpline,
        GridMethodArg::Kriging => M::Kriging,
        GridMethodArg::WeightedAverage => M::WeightedAverage,
        GridMethodArg::Nearest => M::Nearest,
    };
    let smoothed_tps = method == M::ThinPlateSpline && a.smoothing != Some(0.0);
    for (name, given, used) in [
        ("--quadratic-factor", a.quadratic_factor.is_some(), method == M::Shepard),
        ("--weight-factor", a.weight_factor.is_some(), method == M::Shepard),
        ("--smoothing", a.smoothing.is_some(), matches!(method, M::Kriging | M::ThinPlateSpline)),
        ("--radius", a.radius.is_some(), matches!(method, M::Kriging | M::WeightedAverage)),
        ("--min-points", a.min_points.is_some(), method == M::Kriging),
        ("--duplicates", a.duplicates.is_some(), !smoothed_tps),
    ] {
        if given && !used {
            let hint = if name == "--duplicates" { " with smoothing (it takes the points as they are)" } else { "" };
            bail!("the {} method does not use {name}{hint}", method.label());
        }
    }
    let d = GridOptions::default();
    Ok(GridOptions {
        method,
        q: a.quadratic_factor.unwrap_or(d.q),
        w: a.weight_factor.unwrap_or(d.w),
        lambda: a.smoothing.unwrap_or(d.lambda),
        tps_smoothing: a.smoothing.unwrap_or(d.tps_smoothing),
        radius: a.radius.unwrap_or(d.radius),
        min_points: a.min_points.unwrap_or(d.min_points),
        duplicates: match a.duplicates {
            None | Some(DuplicatesArg::Mean) => Duplicates::Mean,
            Some(DuplicatesArg::Median) => Duplicates::Median,
            Some(DuplicatesArg::Max) => Duplicates::Maximum,
            Some(DuplicatesArg::Min) => Duplicates::Minimum,
            Some(DuplicatesArg::Sum) => Duplicates::Sum,
        },
        no_extrapolation: a.no_extrapolation,
        ..d
    })
}
