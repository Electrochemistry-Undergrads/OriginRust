//! Running an analysis tool on worksheet columns.
//!
//! A [`Job`] is what was asked for with every column still given by name; [`run_job`] looks the
//! names up in the project, runs the tool and returns what happened.

use crate::args::WeightMethodArg;
use crate::pick::{named_columns, pick_book, pick_sheet};
use crate::read::{ReadSettings, read_data_file};
use crate::session::{is_project, load_project};
use anyhow::{Result, anyhow, bail};
use argos_core::analysis::{self, Tool};
use argos_core::template::Template;
use argos_core::{Project, WindowId};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Reads "FROM:TO" as two numbers.
pub fn parse_pair<T: std::str::FromStr>(text: &str, what: &str, example: &str) -> Result<(T, T)> {
    let parsed = text.split_once(':').and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)));
    parsed.ok_or_else(|| anyhow!("'{text}' is not a valid {what}; write it as FROM:TO, for example {example}"))
}

/// Reads "FROM:TO" where either number may be left out; `option` is the command-line option, for the message.
pub fn open_pair<T: std::str::FromStr>(text: &str, option: &str, example: &str) -> Result<(Option<T>, Option<T>)> {
    let one = |t: &str| match t.trim() {
        "" => Some(None),
        t => t.parse().ok().map(Some),
    };
    let parsed = text.split_once(':').and_then(|(a, b)| Some((one(a)?, one(b)?)));
    parsed.ok_or_else(|| {
        anyhow!("'{text}' is not a valid range for {option}; write it as FROM:TO, for example {example}")
    })
}

/// The rows an analysis or fit works on, as "FROM:TO" text: worksheet rows counted from 1, or the
/// first unbroken run of rows whose X value lies in an interval. `rows` wins over `x_range`.
pub fn row_range(rows: Option<&str>, x_range: Option<&str>) -> Result<analysis::RowRange> {
    Ok(match (rows, x_range) {
        (Some(r), _) => {
            let (from, to) = parse_pair::<usize>(r, "row range", "120:480")?;
            analysis::RowRange::Rows(from, to)
        }
        (None, Some(r)) => {
            let (from, to) = parse_pair::<f64>(r, "X range", "0.2:0.6")?;
            analysis::RowRange::XBetween(from, to)
        }
        (None, None) => analysis::RowRange::All,
    })
}

/// The second operand of curve math: a number, or a reference column.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct OperandSpec {
    pub value: Option<f64>,
    /// The Y column of the reference curve (short or long name).
    pub reference: Option<String>,
    /// Take the reference from this data file (or project).
    pub ref_file: Option<PathBuf>,
    pub ref_book: Option<String>,
    pub ref_sheet: Option<String>,
    /// Only the X range that data and reference both cover.
    pub common: bool,
}

/// A sheet that a tool reads beside its input: of another file, of another book, or of the same book.
#[derive(Clone, Debug, Default)]
pub struct SheetSpec {
    pub file: Option<PathBuf>,
    pub book: Option<String>,
    pub sheet: Option<String>,
}

/// What was asked for. Sorting and filtering change the sheet as a whole; every other tool
/// works on Y columns.
pub enum Job {
    Tool(Tool),
    /// Principal component analysis whose points are labelled with the texts of a named column (T29); the column
    /// is looked up once the project is loaded.
    PcaColumn {
        spec: analysis::PcaSpec,
        column: String,
    },
    /// Coherence; the second signal is looked up once the project is loaded.
    Coherence {
        other: String,
        options: analysis::CoherenceOptions,
    },
    /// Wavelet reconstruction; the detail column is looked up once the project is loaded.
    WaveletReconstruct {
        detail: String,
        wavelet: argos_core::analysis::Wavelet,
        extension: argos_core::analysis::WaveletExtension,
    },
    /// Continuous wavelet; the scale column is looked up once the project is loaded.
    ContinuousWavelet {
        scales: String,
        wavelet: argos_core::analysis::CwtWavelet,
        param: f64,
        outputs: argos_core::cwt_outputs::CwtOutputs,
    },
    /// Normalize with a reference column (T260); the column is looked up once the project is
    /// loaded. `stat` is the statistic matched (Origin's ref), `None` the cell at `row` (0-based).
    NormalizeRef {
        reference: String,
        stat: Option<analysis::RefStat>,
        row: usize,
    },
    /// Curve math; the reference column is looked up once the project is loaded.
    Math {
        op: analysis::CurveOp,
        operand: OperandSpec,
        /// Simple Column Math: row by row, no X.
        column: bool,
    },
    /// Convolution or correlation; the second column is looked up once the project is loaded.
    Signal {
        conv: bool,
        other: String,
        circular: bool,
        normalize: bool,
        interval: Option<f64>,
    },
    /// Deconvolution; the response column is looked up once the project is loaded.
    Deconvolution {
        response: String,
        normalize: bool,
        circular: bool,
        interval: Option<f64>,
    },
    /// Apply IIR Filter; the columns of the filter are looked up once the project is loaded.
    IirApply {
        from: SheetSpec,
        /// Empty: the first columns of the filter's sheet.
        columns: Vec<String>,
        structure: analysis::FilterStructure,
        forward_backward: bool,
    },
    /// FFT of a complex signal; the imaginary column is looked up once the project is loaded.
    Fft {
        imaginary: String,
        spec: analysis::FftSpec,
    },
    /// Inverse FFT; the imaginary column is looked up once the project is loaded.
    Ifft {
        imaginary: Option<String>,
        spec: analysis::IfftSpec,
    },
    /// Reduce by Group; the reference columns are looked up once the project is loaded.
    ReduceByGroup {
        spec: analysis::ReduceByGroupSpec,
        reference: Vec<String>,
    },
    /// Graphical summary; the group columns are looked up once the project is loaded.
    GraphSummary {
        groups: Vec<String>,
        level: f64,
        arrangement: analysis::GraphArrangement,
    },
    /// Statistics on Columns with weight or group columns, which are looked up once the project is loaded;
    /// `instrumental` when the weight columns hold errors.
    Statistics {
        spec: analysis::StatisticsSpec,
        weights: Vec<String>,
        instrumental: bool,
        groups: Vec<String>,
    },
    /// Discriminant analysis; the test columns are looked up once the project is loaded.
    Discriminant {
        spec: analysis::DiscriminantSpec,
        test: Vec<String>,
    },
    /// Partial correlation; the controlling columns are looked up once the project is loaded.
    PartialCorr {
        controls: Vec<String>,
        spec: analysis::PartialCorrSpec,
    },
    /// Pivot Table; the source columns are looked up once the project is loaded.
    Pivot {
        row: Vec<String>,
        column: String,
        data: Option<String>,
        options: Box<argos_core::pivot::PivotOptions>,
    },
    Sort {
        by: String,
        descending: bool,
    },
    Filter {
        condition: String,
        in_place: bool,
    },
    /// Append Worksheet. The sheets are looked up once the project is loaded: by name, or every sheet
    /// of the book when `sheets` is empty. `spec.sheets` is filled then.
    Append {
        sheets: Vec<String>,
        /// A value may be a list with commas (the command line); otherwise each value is one sheet.
        lists: bool,
        spec: Box<argos_core::append_sheets::AppendSpec>,
    },
}

impl Job {
    /// Statistics on Columns with the weights `method` names and the group columns `groups`. Without weight or group
    /// columns the job is the plain tool, with the statistical weighting of `method` if it asks for it.
    pub fn statistics(
        mut spec: analysis::StatisticsSpec,
        weights: Vec<String>,
        method: WeightMethodArg,
        groups: Vec<String>,
    ) -> Result<Job> {
        let instrumental = method == WeightMethodArg::Instrumental;
        match (method, weights.is_empty()) {
            (WeightMethodArg::Statistical, true) => spec.weights = analysis::StatWeights::Statistical,
            (WeightMethodArg::Statistical, false) => {
                bail!("statistical weighting takes 1/value of the data; leave the weight columns out")
            }
            (WeightMethodArg::Instrumental, true) => bail!("instrumental weighting needs the columns with the errors"),
            (WeightMethodArg::Direct, true) => {}
            (_, false) => return Ok(Job::Statistics { spec, weights, instrumental, groups }),
        }
        if groups.is_empty() {
            return Ok(Job::Tool(Tool::Statistics(spec)));
        }
        Ok(Job::Statistics { spec, weights, instrumental: false, groups })
    }
}

/// Which data an analysis works on.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Target {
    /// Y columns by short or long name (default: the columns a plot of the sheet would show).
    pub y: Vec<String>,
    pub book: Option<String>,
    pub sheet: Option<String>,
    /// "FROM:TO" worksheet rows.
    pub rows: Option<String>,
    /// "FROM:TO" interval of X.
    pub x_range: Option<String>,
    /// How a reference file of curve math is read.
    pub read: ReadSettings,
}

/// What a job did.
pub enum Outcome {
    /// A tool ran; the report says where the results went.
    Report(Box<analysis::Report>),
    Sorted {
        by: String,
    },
    Pivoted {
        sheet_name: String,
        rows: usize,
        columns: usize,
    },
    Filtered {
        kept: usize,
        before: usize,
        sheet_name: String,
    },
    /// The new sheet of Append Worksheet, and the notes it gave (a number format that differs, ...).
    Appended {
        sheet_name: String,
        rows: usize,
        columns: usize,
        notes: Vec<String>,
    },
}

/// A multiple comparisons plot to draw after a one-way ANOVA or two-sample t-test (`--comparison-plot`).
#[derive(Clone, Debug)]
pub struct ComparisonPlotRequest {
    pub path: PathBuf,
    pub options: argos_core::compplot::ComparisonPlotOptions,
}

/// Makes the multiple comparisons plot of the report `run` wrote and writes it to the request's file (the
/// format follows the extension). The graph stays in the project; its window id is returned.
pub fn write_comparison_plot(project: &mut Project, run: &Run, request: &ComparisonPlotRequest) -> Result<WindowId> {
    let Outcome::Report(report) = &run.outcome else { bail!("the tool gave no report to draw") };
    let sheet = report.new_sheet.ok_or_else(|| anyhow!("the report has no sheet to draw"))?;
    let graph = project.comparison_plot(run.book, sheet, &request.options).map_err(|e| anyhow!("{e}"))?;
    crate::render::write_graph(project, graph, &request.path, &crate::render::ExportSettings::default())?;
    Ok(graph)
}

/// The result of [`run_job`].
pub struct Run {
    pub book: WindowId,
    /// The sheet the job started from.
    pub sheet: usize,
    /// The sheet that holds the results.
    pub result_sheet: usize,
    pub outcome: Outcome,
    /// Warnings of a reference project that was opened.
    pub load_warnings: Vec<String>,
    /// Origin projects that were read for a reference.
    pub foreign_inputs: Vec<PathBuf>,
}

/// The book and sheet that `from` names, next to the input's own; its file is loaded into the project if it has one.
fn other_sheet(
    project: &mut Project,
    book: WindowId,
    sheet: usize,
    from: &SheetSpec,
    read: &ReadSettings,
    run: &mut Run,
) -> Result<(WindowId, usize)> {
    Ok(match &from.file {
        Some(file) => {
            let loaded = if is_project(file) {
                let l = load_project(file)?;
                run.load_warnings.extend(l.warnings);
                if l.foreign {
                    run.foreign_inputs.push(file.clone());
                }
                l.project
            } else {
                let mut p = Project::new();
                p.adopt_workbook(read_data_file(file, read)?.workbook);
                p
            };
            let source = pick_book(&loaded, from.book.as_deref())?;
            let book = loaded.workbook(source).expect("picked above").clone();
            let id = project.adopt_workbook(book);
            (id, pick_sheet(project, id, from.sheet.as_deref())?)
        }
        None => {
            let rb = match &from.book {
                Some(n) => pick_book(project, Some(n))?,
                None => book,
            };
            let rs = match (&from.sheet, rb == book) {
                (Some(n), _) => pick_sheet(project, rb, Some(n))?,
                (None, true) => sheet,
                (None, false) => pick_sheet(project, rb, None)?,
            };
            (rb, rs)
        }
    })
}

/// The columns of a filter for Apply IIR Filter.
fn filter_columns(
    project: &Project,
    (book, sheet): (WindowId, usize),
    names: &[String],
    structure: analysis::FilterStructure,
) -> Result<Vec<argos_core::ColumnId>> {
    let ws = &project.workbook(book).expect("picked by the caller").sheets[sheet];
    if !names.is_empty() {
        // Short names come first, so a file with the columns "b" and "a" would give them the other way round.
        for name in names.iter().map(|n| n.trim()) {
            let Some(by_short) = ws.column_by_name(name) else { continue };
            if let Some(by_long) = ws.columns.iter().find(|c| c.long_name == name && c.id != by_short.id) {
                bail!(
                    "'{name}' is the short name of column {} of sheet '{}' and the long name of column {}; name the \
                     filter's columns by other names, or leave the names out to take the first columns",
                    by_short.short_name,
                    ws.name,
                    by_long.short_name
                );
            }
        }
        return named_columns(project, book, sheet, names);
    }
    let (_, most) = structure.columns();
    Ok(ws.columns.iter().take(most).map(|c| c.id).collect())
}

/// Finds the reference column (loading its file if one was named) and builds the tool.
fn math_tool(
    project: &mut Project,
    book: WindowId,
    sheet: usize,
    op: analysis::CurveOp,
    operand: &OperandSpec,
    column: bool,
    read: &ReadSettings,
    run: &mut Run,
) -> Result<Tool> {
    let operand_value = match (&operand.reference, operand.value) {
        (None, Some(v)) => analysis::CurveOperand::Constant(v),
        (None, None) => bail!("give the second operand: --value NUMBER or --ref COLUMN"),
        (Some(name), _) => {
            let from = SheetSpec {
                file: operand.ref_file.clone(),
                book: operand.ref_book.clone(),
                sheet: operand.ref_sheet.clone(),
            };
            let (rb, rs) = other_sheet(project, book, sheet, &from, read, run)?;
            analysis::CurveOperand::Reference(named_columns(project, rb, rs, std::slice::from_ref(name))?[0])
        }
    };
    if column {
        if operand.common {
            bail!("--common only applies to curve math; column math goes row by row");
        }
        return Ok(Tool::ColumnMath(analysis::ColumnMathSpec { op, operand: operand_value }));
    }
    if operand.common && matches!(operand_value, analysis::CurveOperand::Constant(_)) {
        bail!("--common only applies to a reference curve");
    }
    Ok(Tool::CurveMath(analysis::CurveMathSpec { op, operand: operand_value, common_only: operand.common }))
}

/// Runs a job on the project.
pub fn run_job(project: &mut Project, target: &Target, job: Job) -> Result<Run> {
    run_job_to(project, target, job, &analysis::OutputTarget::NextToInput)
}

/// Runs a job with a choice of destination for per-row results. Table-producing tools retain
/// their intrinsic destinations. Sorting and filtering have their own sheet-level semantics.
pub fn run_job_to(project: &mut Project, target: &Target, job: Job, output: &analysis::OutputTarget) -> Result<Run> {
    if !matches!(output, analysis::OutputTarget::NextToInput)
        && matches!(&job, Job::Sort { .. } | Job::Filter { .. } | Job::Pivot { .. })
    {
        bail!("sort, filter and pivot require next_to_input output");
    }
    if matches!(&job, Job::Append { .. }) && !matches!(output, analysis::OutputTarget::NextToInput) {
        bail!("append makes a new sheet and takes no output choice");
    }
    let book = pick_book(project, target.book.as_deref())?;
    let sheet = pick_sheet(project, book, target.sheet.as_deref())?;
    let mut run = Run {
        book,
        sheet,
        result_sheet: sheet,
        outcome: Outcome::Sorted { by: String::new() },
        load_warnings: Vec::new(),
        foreign_inputs: Vec::new(),
    };
    let tool = match job {
        Job::Tool(tool) => tool,
        Job::PcaColumn { mut spec, column } => {
            let id = named_columns(project, book, sheet, std::slice::from_ref(&column))?[0];
            spec.labels = analysis::ObservationLabels::Column(id);
            Tool::Pca(spec)
        }
        Job::Math { op, operand, column } => {
            math_tool(project, book, sheet, op, &operand, column, &target.read, &mut run)?
        }
        Job::NormalizeRef { reference, stat, row } => {
            let column = named_columns(project, book, sheet, std::slice::from_ref(&reference))?[0];
            Tool::NormalizeRef(match stat {
                Some(stat) => analysis::NormalizeRef::Column { column, stat },
                None => analysis::NormalizeRef::Cell { column, row },
            })
        }
        Job::Coherence { other, options } => {
            let other = named_columns(project, book, sheet, std::slice::from_ref(&other))?[0];
            Tool::Coherence(analysis::CoherenceSpec { other, options })
        }
        Job::WaveletReconstruct { detail, wavelet, extension } => {
            let detail = named_columns(project, book, sheet, std::slice::from_ref(&detail))?[0];
            Tool::WaveletReconstruct(analysis::WaveletReconstructSpec { detail, wavelet, extension })
        }
        Job::ContinuousWavelet { scales, wavelet, param, outputs } => {
            let scales = named_columns(project, book, sheet, std::slice::from_ref(&scales))?[0];
            Tool::ContinuousWavelet(analysis::CwtSpec { scales, wavelet, param, outputs })
        }
        Job::Fft { imaginary, mut spec } => {
            spec.imaginary = Some(named_columns(project, book, sheet, std::slice::from_ref(&imaginary))?[0]);
            Tool::Fft(spec)
        }
        Job::Ifft { imaginary, mut spec } => {
            if let Some(name) = imaginary {
                spec.imaginary = Some(named_columns(project, book, sheet, std::slice::from_ref(&name))?[0]);
            }
            Tool::Ifft(spec)
        }
        Job::Signal { conv, other, circular, normalize, interval } => {
            let other = named_columns(project, book, sheet, std::slice::from_ref(&other))?[0];
            if conv {
                Tool::Convolution(analysis::ConvolutionSpec { response: other, circular, normalize, interval })
            } else {
                let interval = interval.unwrap_or(1.0);
                Tool::SignalCorrelation(analysis::SignalCorrelationSpec { other, circular, normalize, interval })
            }
        }
        Job::Deconvolution { response, normalize, circular, interval } => {
            let response = named_columns(project, book, sheet, std::slice::from_ref(&response))?[0];
            Tool::Deconvolution(analysis::DeconvolutionSpec { response, normalize, circular, interval })
        }
        Job::IirApply { from, columns, structure, forward_backward } => {
            let named = !columns.is_empty();
            let at = other_sheet(project, book, sheet, &from, &target.read, &mut run)?;
            if !named && at == (book, sheet) {
                bail!("name the filter: --filter-sheet or --filter-file, or its columns with --filter");
            }
            let data = filter_columns(project, at, &columns, structure)?;
            Tool::IirApply(analysis::IirApplySpec { structure, data, forward_backward })
        }
        Job::ReduceByGroup { mut spec, reference } => {
            if !reference.is_empty() {
                spec.reference = named_columns(project, book, sheet, &reference)?;
            }
            Tool::ReduceByGroup(spec)
        }
        Job::GraphSummary { groups, level, arrangement } => {
            let groups = if groups.is_empty() { Vec::new() } else { named_columns(project, book, sheet, &groups)? };
            Tool::GraphSummary(analysis::GraphSummarySpec { groups, level, arrangement })
        }
        Job::Statistics { mut spec, weights, instrumental, groups } => {
            // Without weight columns the weighting of the spec (statistical, or none) stays.
            if !weights.is_empty() {
                let columns = named_columns(project, book, sheet, &weights)?;
                spec.weights = if instrumental {
                    analysis::StatWeights::Instrumental(columns)
                } else {
                    analysis::StatWeights::Direct(columns)
                };
            }
            if !groups.is_empty() {
                spec.groups = named_columns(project, book, sheet, &groups)?;
            }
            Tool::Statistics(spec)
        }
        Job::Discriminant { mut spec, test } => {
            if !test.is_empty() {
                spec.test = named_columns(project, book, sheet, &test)?;
            }
            Tool::Discriminant(spec)
        }
        Job::PartialCorr { controls, mut spec } => {
            spec.controls = named_columns(project, book, sheet, &controls)?;
            Tool::PartialCorrelation(spec)
        }
        Job::Pivot { row, column, data, mut options } => {
            options.rows = named_columns(project, book, sheet, &row)?;
            options.column = named_columns(project, book, sheet, std::slice::from_ref(&column))?[0];
            options.data = match &data {
                Some(d) => Some(named_columns(project, book, sheet, std::slice::from_ref(d))?[0]),
                None => None,
            };
            let at = project.pivot_table(book, sheet, &options).map_err(|e| anyhow!("{e}"))?;
            let made = &project.workbook(book).expect("picked above").sheets[at];
            run.result_sheet = at;
            run.outcome =
                Outcome::Pivoted { sheet_name: made.name.clone(), rows: made.row_count(), columns: made.columns.len() };
            return Ok(run);
        }
        Job::Sort { by, descending } => {
            let key = named_columns(project, book, sheet, std::slice::from_ref(&by))?[0];
            project.sort_sheet(book, sheet, key, descending)?;
            run.outcome = Outcome::Sorted { by };
            return Ok(run);
        }
        Job::Filter { condition, in_place } => {
            let before = project.workbook(book).expect("picked above").sheets[sheet].row_count();
            let (kept, at) = project.filter_sheet(book, sheet, &condition, !in_place)?;
            let sheet_name = project.workbook(book).expect("picked above").sheets[at].name.clone();
            run.result_sheet = at;
            run.outcome = Outcome::Filtered { kept, before, sheet_name };
            return Ok(run);
        }
        Job::Append { sheets, lists, mut spec } => {
            spec.sheets = if sheets.is_empty() {
                let count = project.workbook(book).expect("picked above").sheets.len();
                (0..count).map(|i| (book, i)).collect()
            } else {
                let mut found = Vec::new();
                for value in &sheets {
                    match lists {
                        true => found.extend(project.sheet_list(book, value)?),
                        false => found.push(project.sheet_ref(book, value)?),
                    }
                }
                found
            };
            let result_book = spec.sheets.first().map_or(book, |s| s.0);
            let (at, notes) = project.append_sheets(&spec)?;
            let made = &project.workbook(result_book).expect("the sheets are in it").sheets[at];
            run.book = result_book;
            run.result_sheet = at;
            run.outcome = Outcome::Appended {
                sheet_name: made.name.clone(),
                rows: made.row_count(),
                columns: made.columns.len(),
                notes,
            };
            return Ok(run);
        }
    };
    let columns = if target.y.is_empty() && matches!(tool, Tool::XyzArea | Tool::XyzTraceInterp(_)) {
        // XYZ Surface Area and XYZ Trace Interpolation work on the Z column with its Y and X, not on the plotted Y columns.
        let found = project.workbook(book).and_then(|b| b.sheets.get(sheet)).and_then(analysis::xyz_default_columns);
        found
            .map(|c| c.to_vec())
            .ok_or_else(|| anyhow!("the sheet has no X, Y and Z columns; name them with --y X,Y,Z"))?
    } else if target.y.is_empty() && matches!(tool, Tool::InterpolateZ(_)) {
        // The places' columns cannot be guessed from the sheet: the five are named.
        bail!("name the five columns with --y X,Y,Z,XN,YN: the points' X, Y and Z, then the places' X and Y");
    } else if target.y.is_empty() && matches!(tool, Tool::Discriminant(_)) {
        // The numeric Y columns would leave out a text group column and take the last measurement as the group.
        bail!("name the training variables and then the group column with --y");
    } else if target.y.is_empty() {
        let mut found = project.default_plot_columns(book, sheet, Template::Line);
        // The imaginary part belongs to the input; it is not a signal of its own (FFT and IFFT alike).
        // As in the window, it stays when it is the only column.
        let imaginary = match &tool {
            Tool::Fft(analysis::FftSpec { imaginary, .. }) | Tool::Ifft(analysis::IfftSpec { imaginary, .. }) => {
                *imaginary
            }
            _ => None,
        };
        if let Some(im) = imaginary
            && found.iter().any(|c| *c != im)
        {
            found.retain(|c| *c != im);
        }
        if let Tool::IirApply(spec) = &tool {
            found.retain(|c| !spec.data.contains(c));
        }
        // A numeric label column holds the names of the points, not a variable: it stays out of the PCA.
        if let Tool::Pca(analysis::PcaSpec { labels: analysis::ObservationLabels::Column(label), .. }) = &tool
            && found.iter().any(|c| c != label)
        {
            found.retain(|c| c != label);
        }
        found
    } else {
        named_columns(project, book, sheet, &target.y)?
    };
    if columns.is_empty() {
        bail!("there are no numeric Y columns to work on; name them with --y");
    }
    let rows = row_range(target.rows.as_deref(), target.x_range.as_deref())?;
    let report = project.analyze_to(&analysis::Request { columns, rows, tool }, output)?;
    run.result_sheet = report.new_sheet.unwrap_or(sheet);
    run.outcome = Outcome::Report(Box::new(report));
    Ok(run)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_are_read_as_from_colon_to() {
        assert_eq!(parse_pair::<usize>("120:480", "row range", "120:480").unwrap(), (120, 480));
        assert_eq!(parse_pair::<f64>("-0.5: 0.1", "X range", "0.2:0.6").unwrap(), (-0.5, 0.1));
        assert!(parse_pair::<usize>("12-48", "row range", "120:480").is_err());
        assert!(parse_pair::<usize>("a:3", "row range", "120:480").is_err());
    }
}
