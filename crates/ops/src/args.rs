//! Command-line arguments.

use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

pub mod tool;

#[derive(Parser, Debug)]
#[command(name = "argos", version, about = "Import lab data, make figures and export them without a window")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Describe a data file or a project: windows, sheets, columns, row counts.
    Info(InfoArgs),
    /// Import data files into a project file.
    Import(ImportArgs),
    /// Make a figure from a data file or a project and write it as PNG, TIFF, JPEG, BMP, GIF, TGA, PCX, SVG, PDF, EPS or EMF.
    Plot(Box<PlotArgs>),
    /// Print a graph using the saved Page Setup, or write a paper-sized vector PDF.
    Print(PrintArgs),
    /// Write a graph of a project as PNG, TIFF, JPEG, BMP, GIF, TGA, PCX, SVG, PDF, EPS or EMF, or
    /// the project (or a data file) as an Origin .opj project or an Excel .xlsx workbook.
    Export(Box<ExportArgs>),
    /// Write a worksheet of a project as delimited text, or as an Excel .xlsx workbook.
    ExportData(ExportDataArgs),
    /// Run an analysis tool on worksheet columns: integrate, differentiate, smooth, normalize,
    /// baseline, interpolate, peaks, stats, sort, filter.
    Analyze(AnalyzeArgs),
    /// Fit a model to a column: straight line, polynomial, a built-in function, a formula or an
    /// Origin .FDF function. Prints the parameters, statistics and ANOVA table.
    Fit(Box<FitArgs>),
    /// Simulate Curve: the values of a built-in fit function for typed parameters, at X values from a range
    /// or from a column. Writes X and Y as delimited text or an Excel workbook, or adds them to a project.
    Simulate(SimulateArgs),
    /// Simulate Surface: XYZ data of a surface fit function (the 22 of Origin's window) for typed parameters on a
    /// grid, with optional noise. Writes X, Y and Z as delimited text or an Excel workbook, or adds them to a project.
    SimulateSurface(SimulateSurfaceArgs),
    /// Nonlinear Implicit Curve Fit: a circle or an ellipse fitted to the points of two columns by orthogonal
    /// distance regression. Prints the parameters and statistics.
    FitImplicit(FitImplicitArgs),
    /// Compare Datasets: the same model fitted to two Y columns and compared (Argos's F-test of one parameter set
    /// for both). Prints the report.
    CompareDatasets(CompareDatasetsArgs),
    /// Merge Graph Windows: copy graphs of a project into the cells of one new graph (Origin's
    /// merge_graph defaults), then write it as a figure and/or save the project with it.
    MergeGraphs(MergeGraphsArgs),
    /// Matrices: make one, set its values by a formula, transpose, flip, rotate, expand or shrink
    /// it, convert between worksheets and matrices, and plot heat maps and contour plots (T192).
    Matrix(MatrixArgs),
    /// Batch Processing: one workbook per data file from a saved workbook or analysis template (its
    /// analysis runs again on each file's data), optionally a summary book that stacks one sheet of
    /// every book; saves the project and/or writes the summary as delimited text.
    Batch(BatchArgs),
}

/// `argos batch`: File > Batch Processing... without a window (T235; workbook-model 13p).
#[derive(Args, Debug)]
pub struct BatchArgs {
    /// Data files; each becomes one workbook made from the template.
    #[arg(required = true)]
    pub files: Vec<PathBuf>,
    /// The workbook or analysis template file (.argosbooktemplate, saved by File > Save Template As...
    /// or Save Workbook As Analysis Template... on a workbook), or the name of a saved workbook template
    /// (see --templates-dir). A file of that name in the current folder is used first.
    #[arg(long, short = 't', value_name = "FILE|NAME")]
    pub template: PathBuf,
    /// The folder of the saved workbook templates a name given to --template is looked up in (default:
    /// `$ARGOS_TEMPLATES_DIR`, else `templates` in the settings folder). Only read when -t names no file.
    #[arg(long, value_name = "DIR")]
    pub templates_dir: Option<PathBuf>,
    /// Save the project with the books (and the summary) here: .argos, or .opj for Origin.
    #[arg(long, short = 'o', value_name = "FILE")]
    pub output: Option<PathBuf>,
    /// Add to the existing project at --output instead of starting a new one.
    #[arg(long, requires = "output")]
    pub append: bool,
    /// The template sheet whose rows from every file are stacked in a new summary book.
    #[arg(long, value_name = "SHEET")]
    pub summary: Option<String>,
    /// The name of the summary's first column, which holds each row's file name.
    #[arg(long, value_name = "NAME", default_value = "Dataset", requires = "summary")]
    pub identifier: String,
    /// Delete the books made from the files once the summary holds their rows.
    #[arg(long, requires = "summary")]
    pub delete_books: bool,
    /// Write the summary sheet as delimited text (CSV, or TSV/TXT by the extension).
    #[arg(long, value_name = "FILE", requires = "summary")]
    pub summary_csv: Option<PathBuf>,
    /// The name of a Notes window of the project at --output whose report is written for each file, re-pointed
    /// at the book made from it (Batch Processing's Report for Each File, T583). Needs --append and --report-folder.
    #[arg(long, value_name = "NAME", requires_all = ["append", "report_folder"], conflicts_with = "delete_books")]
    pub report: Option<String>,
    /// The folder the reports are written to, as `<file name>.html` (or `.md`); created when missing.
    #[arg(long, value_name = "DIR", requires = "report")]
    pub report_folder: Option<PathBuf>,
    /// The book the report's links name first, which the book made from each file takes the place of
    /// (default: the first book the links name).
    #[arg(long, value_name = "NAME", requires = "report")]
    pub report_book: Option<String>,
    /// The report's format: html, or md for Markdown with its figures.
    #[arg(long, value_name = "FORMAT", default_value = "html", value_parser = ["html", "md"], requires = "report")]
    pub report_format: String,
    #[command(flatten)]
    pub read: ReadOptions,
}

/// `argos merge-graphs`: Graph > Merge Graph Windows without a window (graphing spec 15.11).
#[derive(Args, Debug)]
pub struct MergeGraphsArgs {
    /// A .argos project or an Origin .opj project with the graphs.
    pub project: PathBuf,
    /// A graph to merge, by name; repeat it for each graph, in the order the cells are filled (row by
    /// row from the top left). At least two.
    #[arg(long, value_name = "NAME", conflicts_with = "all_graphs")]
    pub graph: Vec<String>,
    /// Merge every graph of the project, in project order (Origin's "All in Project").
    #[arg(long)]
    pub all_graphs: bool,
    /// Number of rows (default: as Origin, ceil(sqrt(n)) for n graphs, or as few as the columns allow).
    #[arg(long)]
    pub rows: Option<usize>,
    /// Number of columns (default: as Origin, ceil(n / rows)).
    #[arg(long)]
    pub cols: Option<usize>,
    /// Horizontal and vertical gap between cells, percent of the page (default 5,5 as Origin).
    #[arg(long, value_delimiter = ',', value_name = "H,V", allow_hyphen_values = true)]
    pub gap: Vec<f64>,
    /// Left, right, top and bottom margins, percent of the page (default 15,10,10,15 as Origin).
    #[arg(long, value_delimiter = ',', value_name = "L,R,T,B", allow_hyphen_values = true)]
    pub margins: Vec<f64>,
    /// A portrait page (the page's longer side upright).
    #[arg(long)]
    pub portrait: bool,
    /// The page size in inches, WIDTH,HEIGHT (default Origin's 11.41,7.973; --portrait turns it).
    #[arg(long, value_delimiter = ',', value_name = "W,H")]
    pub page_size: Vec<f64>,
    /// Keep each graph's layer aspect ratio, at the top left of its cell.
    #[arg(long)]
    pub keep_aspect: bool,
    /// Link the layers of the later graphs to the first merged layer in position (Origin's "Link
    /// Source Graphs").
    #[arg(long)]
    pub link: bool,
    /// Also share the first layer's X scale (implies --link): a vertical stack with one X axis.
    #[arg(long)]
    pub share_x: bool,
    /// Hide the X tick labels, title and ticks of a cell that touches the cell below it (with a
    /// vertical gap of 0), and the Y ones of a cell touching one on its left (Origin's "Show Axes
    /// Frame").
    #[arg(long)]
    pub hide_inner: bool,
    /// Text size: auto (Origin's factor for smaller cells), keep (every point size as it is) or a
    /// fixed factor such as 0.5.
    #[arg(long, default_value = "auto", value_name = "auto|keep|FACTOR")]
    pub text_scale: String,
    /// Delete the merged graphs from the saved project (Origin's "Keep Source Graphs" off).
    #[arg(long)]
    pub remove_sources: bool,
    /// Write the merged graph as a figure (.png, .tif, .jpg, .bmp, .gif, .tga, .pcx, .psd, .svg, .pdf,
    /// .eps or .emf).
    #[arg(short, long)]
    pub output: Option<PathBuf>,
    /// Resolution of raster output in dots per inch.
    #[arg(long, default_value_t = 300.0)]
    pub dpi: f64,
    /// Save the project with the merged graph (.argos, or .opj with a companion for what it cannot hold).
    #[arg(long, value_name = "FILE")]
    pub save: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct PrintArgs {
    /// A .argos, .opj or .opju project containing a graph.
    pub project: PathBuf,
    /// The graph to print (default: the only graph). Repeat it to print several graphs in the
    /// order given: with --output one PDF with a sheet per graph, otherwise one print job per
    /// graph (Argos's choices). A name given twice prints that graph twice.
    #[arg(long, value_name = "NAME", conflicts_with = "all_graphs")]
    pub graph: Vec<String>,
    /// Print every graph of the project in project order, as with a repeated --graph.
    #[arg(long)]
    pub all_graphs: bool,
    /// Submit to this printer (default: the system default printer).
    #[arg(long, conflicts_with = "output")]
    pub printer: Option<String>,
    /// Write a paper-sized vector PDF to this .pdf path instead of submitting a print job.
    #[arg(long, conflicts_with = "printer")]
    pub output: Option<PathBuf>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum WeightKind {
    /// Every point counts the same.
    None,
    /// 1 / error² from the Y-error column.
    Instrumental,
    /// 1 / abs(y); a y of exactly 0 is refused.
    Statistical,
    /// The weights are the values of the column(s) given with --yerr, used as given.
    Direct,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum BandKind {
    /// No bands.
    None,
    /// The band that holds the true curve with the chosen probability.
    Confidence,
    /// The wider band that holds a new observation with the chosen probability.
    Prediction,
    /// Both bands.
    Both,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum AlgorithmKind {
    /// Levenberg Marquardt.
    Lm,
    /// Simplex (Nelder-Mead).
    Simplex,
    /// Orthogonal distance regression: errors in x and in y.
    Odr,
}

#[derive(Args, Debug)]
pub struct FitArgs {
    /// A data file, a .argos project or an Origin .opj or .opju project. Not needed with --list.
    #[arg(required_unless_present = "list")]
    pub input: Option<PathBuf>,
    /// List the built-in fit functions and exit.
    #[arg(long)]
    pub list: bool,
    /// The model: linear, poly:ORDER (for example poly:3), or the name of a built-in function
    /// such as Gauss, Lorentz, ExpDec1, Boltzmann (see --list).
    #[arg(short, long, default_value = "linear", conflicts_with_all = ["formula", "fdf"])]
    pub model: String,
    /// A formula to fit instead of --model, for example "y0 + A*exp(-x/t)"; give its parameters
    /// with --params.
    #[arg(long, requires = "params")]
    pub formula: Option<String>,
    /// Parameter names of --formula, comma-separated.
    #[arg(long, value_delimiter = ',', requires = "formula")]
    pub params: Vec<String>,
    /// Fit the function defined in this Origin .FDF file.
    #[arg(long, value_name = "FILE")]
    pub fdf: Option<PathBuf>,
    /// Starting values, for example --init xc=0.45,w=0.05.
    #[arg(long, value_delimiter = ',', value_name = "NAME=VALUE", allow_hyphen_values = true)]
    pub init: Vec<String>,
    /// Parameters held at a value, for example --fix Intercept=0.
    #[arg(long, value_delimiter = ',', value_name = "NAME=VALUE", allow_hyphen_values = true)]
    pub fix: Vec<String>,
    /// Bounds, for example --bounds w=0:,A=0:100 (leave a side empty for no bound).
    #[arg(long, value_delimiter = ',', value_name = "NAME=LOW:HIGH", allow_hyphen_values = true)]
    pub bounds: Vec<String>,
    /// How points are weighted. Instrumental weighting uses the Y-error column given with
    /// --yerr, or the one that belongs to the Y column in a project.
    #[arg(long, value_enum, default_value_t = WeightKind::None)]
    pub weight: WeightKind,
    /// The Y-error column(s) for --weight instrumental (or the weight column(s) for --weight direct), by short or long name: one for all fitted
    /// columns, or one per --y column in the same order.
    #[arg(long, value_delimiter = ',', value_name = "COLUMNS")]
    pub yerr: Vec<String>,
    /// The X-error column for --algorithm odr or --model linearx (a straight line fitted with errors in x and y),
    /// by short or long name; without it the sheet's own X-error column is used.
    #[arg(long, value_name = "COLUMN")]
    pub xerr: Option<String>,
    /// For --model linearx: the computation method, york (default), fv or deming (Origin's "Computation
    /// Method"). FV and Deming are from Origin's help, not measured; Deming needs no X-error column.
    #[arg(long, value_name = "york|fv|deming")]
    pub xerr_method: Option<String>,
    /// For --xerr-method york: the correlation between the X and Y errors, from -1 to 1 (0 by default).
    #[arg(long, value_name = "R", allow_hyphen_values = true)]
    pub xy_corr: Option<f64>,
    /// For --xerr-method deming: the standard deviation of X (only its ratio with --sd-y matters; 1 by default).
    #[arg(long, value_name = "SD")]
    pub sd_x: Option<f64>,
    /// For --xerr-method deming: the standard deviation of Y (1 by default).
    #[arg(long, value_name = "SD")]
    pub sd_y: Option<f64>,
    /// Multiple linear regression of the first Y column on these independent variables
    /// (comma-separated columns); --fix Intercept=VALUE holds the intercept.
    #[arg(long, value_delimiter = ',', value_name = "COLUMNS", conflicts_with_all = ["compare", "rank", "global"])]
    pub regress: Vec<String>,
    /// With --regress: best subset selection instead of one regression. Every subset of the --regress
    /// columns (at most 15) is fitted with an intercept and scored by R-square, adjusted R-square,
    /// Mallows Cp, AIC and BIC; the table goes to a new sheet BestSubsets<n>.
    #[arg(long, requires = "regress")]
    pub best_subsets: bool,
    /// With --best-subsets: predictors that must be in every model (comma-separated, each one of the
    /// --regress columns).
    #[arg(long, value_delimiter = ',', value_name = "COLUMNS", requires = "best_subsets")]
    pub force: Vec<String>,
    /// With --best-subsets: the largest number of predictors in a model (at least 1).
    #[arg(long, value_name = "N", requires = "best_subsets")]
    pub max_predictors: Option<usize>,
    /// Compare --model with this model (a model as for --model) on the first Y column: AIC,
    /// Akaike weights, BIC and the F-test.
    #[arg(long, value_name = "MODEL", conflicts_with_all = ["rank", "global"])]
    pub compare: Option<String>,
    /// Rank these built-in functions on the first Y column by BIC (comma-separated names).
    #[arg(long, value_delimiter = ',', value_name = "FUNCTIONS", conflicts_with = "global")]
    pub rank: Vec<String>,
    /// Do not scale the parameter errors by sqrt(reduced chi-square) (Origin's default is to scale;
    /// without weights Origin always scales, so this only matters with --weight). Not for
    /// --model linearx, which scales only when the reduced chi-square is above 1, as Origin does.
    #[arg(long)]
    pub no_scale_errors: bool,
    /// Add the covariance matrix of the parameters to the parameter sheet (Origin's Covariance
    /// Matrix: one column per parameter).
    #[arg(long)]
    pub covariance: bool,
    /// Add the correlation matrix of the parameters to the parameter sheet (Origin's Correlation
    /// Matrix).
    #[arg(long)]
    pub correlation: bool,
    /// Fit all the --y columns together as one global fit (nonlinear models only); the
    /// parameters named by --share take one value for all columns.
    #[arg(long)]
    pub global: bool,
    /// Parameters shared between the columns of a --global fit.
    #[arg(long, value_delimiter = ',', value_name = "PARAMS", requires = "global")]
    pub share: Vec<String>,
    /// Join all the --y columns into one data set and fit it once (Origin's "Concatenate Fit"): one set of
    /// parameters and one curve. Not with --global, --regress, --compare, --rank or --z.
    #[arg(long, conflicts_with = "global")]
    pub concatenate: bool,
    /// Confidence level of the parameter limits.
    #[arg(long, default_value_t = 0.95)]
    pub confidence: f64,
    /// Bands around the fitted curve, written to the FitCurve sheet and drawn in the figure.
    #[arg(long, value_enum, default_value_t = BandKind::None)]
    pub bands: BandKind,
    /// Confidence level of the bands in percent (95 means 95 %).
    #[arg(long, default_value_t = 95.0, value_name = "PERCENT")]
    pub level: f64,
    /// The iteration algorithm of a nonlinear fit. odr (orthogonal distance regression) fits one curve with
    /// errors in x (--xerr) and y (--weight and --yerr); an error that is not given counts as 1.
    #[arg(long, value_enum, default_value_t = AlgorithmKind::Lm)]
    pub algorithm: AlgorithmKind,
    /// Most iterations of a nonlinear fit (default 400; with --rank 100, Origin's limit there, but 400 with --algorithm odr).
    #[arg(long, value_name = "N")]
    pub max_iterations: Option<usize>,
    /// Convergence tolerance of a nonlinear fit.
    #[arg(long, default_value_t = 1e-9)]
    pub tolerance: f64,
    /// Turn off Auto Parameter Initialization: a nonlinear fit starts from the --param values,
    /// else the function's own starting values (1 for most), not from a guess from the data.
    #[arg(long)]
    pub no_auto_init: bool,
    /// Robust fit with outlier removal (ROUT) at this false discovery rate Q in percent, for example 1:
    /// outliers are found from a Cauchy-weighted robust fit and left out of the least-squares fit
    /// (nonlinear, unweighted fits).
    #[arg(long, value_name = "Q")]
    pub rout: Option<f64>,
    /// Mask the outliers that --rout leaves out, in the Y column: graphs draw them in the mask colour and later
    /// analyses leave them out (T535). Needs --rout.
    #[arg(long, requires = "rout")]
    pub mask_outliers: bool,
    /// Find X from Y on the fitted curve (a standard curve): the X values at which it has these Y values, for
    /// example --find-x 0.25,0.5. Written to a FindXfromY sheet, where more Y values can be typed later. For a
    /// curve that is not a straight line the Y values must lie within the Y range of the data.
    #[arg(long, value_delimiter = ',', value_name = "Y-VALUES", allow_hyphen_values = true)]
    pub find_x: Vec<f64>,
    /// Find Y from X on the fitted curve: its values at these X values, written to a FindYfromX sheet.
    #[arg(long, value_delimiter = ',', value_name = "X-VALUES", allow_hyphen_values = true)]
    pub find_y: Vec<f64>,
    /// With --find-x: how many X values are given for a Y value that the curve meets more than once, from
    /// the smallest X on.
    #[arg(long, default_value_t = 1, value_name = "N")]
    pub find_x_columns: usize,
    /// With --find-x or --find-y: add the 95 % confidence limits.
    #[arg(long)]
    pub find_ci: bool,
    #[command(flatten)]
    pub residual: crate::fit_residuals::ResidualArgs,
    /// Y columns to fit, comma-separated short or long names; each is fitted on its own
    /// (default: the columns a plot of the sheet would show).
    #[arg(short, long, value_delimiter = ',')]
    pub y: Vec<String>,
    /// For a project input: the workbook (default: the first one).
    #[arg(long)]
    pub book: Option<String>,
    /// The sheet, by name (default: the workbook's active sheet).
    #[arg(long)]
    pub sheet: Option<String>,
    /// Fit only these worksheet rows, counted from 1, for example 120:480.
    #[arg(long, value_name = "FROM:TO", conflicts_with = "x_range")]
    pub rows: Option<String>,
    /// Fit only the first unbroken run of rows whose X value lies in this interval (write
    /// negative limits as --x-range=-0.5:0.1).
    #[arg(long, value_name = "FROM:TO", allow_hyphen_values = true)]
    pub x_range: Option<String>,
    /// Fit a surface z = f(x, y) to this Z column (short or long name); --model is then a surface
    /// function such as Gauss2D or Plane (see --list), or --formula in x and y. The Y column is
    /// the one given with --y and the X column the one given with --x; left out, they are the X
    /// column to the left of the Z column and the nearest Y column before it.
    #[arg(long, value_name = "COLUMN", conflicts_with_all = ["global", "regress", "compare", "rank", "xerr", "plot"])]
    pub z: Option<String>,
    /// The X column of a surface fit (--z).
    #[arg(long, value_name = "COLUMN", requires = "z")]
    pub x: Option<String>,
    /// Draw the data with the fitted curve and write the figure (.png, .tif, .jpg, .bmp, .gif, .tga,
    /// .pcx, .psd, .svg, .pdf, .eps or .emf). With
    /// several columns, only the first one is drawn.
    #[arg(long, value_name = "FIGURE")]
    pub plot: Option<PathBuf>,
    /// Mark the EC50 of a dose-response fit (DoseResp, Logistic, Logistic5, ...) on the --plot figure with a
    /// dashed crosshair at the half response.
    #[arg(long, requires = "plot")]
    pub mark_ec50: bool,
    /// Resolution of a raster figure in dots per inch.
    #[arg(long, default_value_t = 300.0)]
    pub dpi: f64,
    /// Save the project with the results to this file: .opj (also when no extension is given, with a
    /// companion .opj.argos if the .opj cannot hold everything) or .argos.
    #[arg(long, value_name = "PROJECT")]
    pub save: Option<PathBuf>,
    /// Write the parameter sheet as delimited text (.tsv or .txt gives tabs, anything else commas).
    /// With several columns, only the first one's. The statistics and curve sheets are kept with
    /// --save and can be written with export-data.
    #[arg(long, value_name = "FILE")]
    pub export: Option<PathBuf>,
    #[command(flatten)]
    pub read: ReadOptions,
}

/// `argos simulate`: Analysis > Fitting > Simulate Curve without a window.
#[derive(Args, Debug)]
pub struct SimulateArgs {
    /// A data file, a .argos project or an Origin .opj or .opju project: the workbook that gets the new
    /// sheet, and the place --x-of looks in. Without it the curve is a project of its own.
    pub input: Option<PathBuf>,
    /// List the functions with their parameters and starting values, and exit.
    #[arg(long)]
    pub list: bool,
    /// The built-in fit function, such as Gauss, ExpDec1 or Boltzmann (see --list). Case does not matter.
    #[arg(short, long, default_value = "Gauss")]
    pub function: String,
    /// A parameter value, for example --param xc=5 (repeat the option or separate with commas). The
    /// parameters left out keep the starting values of --list.
    #[arg(short, long, value_delimiter = ',', value_name = "NAME=VALUE", allow_hyphen_values = true)]
    pub param: Vec<String>,
    /// The first X value (default: the X range of Origin's Simulate Curve window for the function, Gauss -1). A first value above --to gives falling X.
    #[arg(long, allow_hyphen_values = true, conflicts_with = "x_of")]
    pub from: Option<f64>,
    /// The last X value (default: the function's, Gauss 5).
    #[arg(long, allow_hyphen_values = true, conflicts_with = "x_of")]
    pub to: Option<f64>,
    /// How many X values, from 2 to 1000000 (default 200).
    #[arg(long, conflicts_with = "x_of")]
    pub points: Option<usize>,
    /// Space the X values evenly on a logarithmic scale (both ends must be positive).
    #[arg(long, conflicts_with = "x_of")]
    pub log: bool,
    /// Use the X values of this column (short or long name, in --sheet) instead of a range.
    #[arg(long, value_name = "COLUMN")]
    pub x_of: Option<String>,
    /// For a project input: the workbook (default: the first one).
    #[arg(long)]
    pub book: Option<String>,
    /// The sheet --x-of looks in, by name (default: the workbook's active sheet).
    #[arg(long)]
    pub sheet: Option<String>,
    /// Draw the curve and write the figure (.png, .tif, .jpg, .bmp, .gif, .tga, .pcx, .psd, .svg, .pdf, .eps
    /// or .emf). The graph is also kept with --save.
    #[arg(long, value_name = "FIGURE")]
    pub plot: Option<PathBuf>,
    /// Resolution of a raster figure in dots per inch.
    #[arg(long, default_value_t = 300.0)]
    pub dpi: f64,
    /// Draw the curve in a graph of the project that --save writes (--plot does this too).
    #[arg(long)]
    pub graph: bool,
    /// Write the X and Y columns as delimited text (.tsv or .txt gives tabs, anything else commas) or, for a
    /// .xlsx path, as an Excel workbook. Without --output and --save the curve is printed.
    #[arg(short, long, visible_alias = "export", value_name = "FILE")]
    pub output: Option<PathBuf>,
    /// Save the project with the new sheet to this file: .opj (also when no extension is given, with a
    /// companion .opj.argos if the .opj cannot hold everything) or .argos.
    #[arg(long, visible_alias = "project", value_name = "PROJECT")]
    pub save: Option<PathBuf>,
    #[command(flatten)]
    pub read: ReadOptions,
}

/// `argos fit-implicit`: Analysis > Fitting > Nonlinear Implicit Curve Fit without a window.
#[derive(Args, Debug)]
pub struct FitImplicitArgs {
    /// A data file, a .argos project or an Origin .opj or .opju project.
    pub input: PathBuf,
    /// The implicit function: Circle or Ellipse (Origin's PlaneMod is not available).
    #[arg(short, long, default_value = "Circle")]
    pub function: String,
    /// The column with the X values of the points.
    #[arg(short, long)]
    pub x: String,
    /// The column with the Y values of the points.
    #[arg(short, long)]
    pub y: String,
    /// A starting value, for example --init xc=2 (repeat or separate with commas); the others are estimated.
    #[arg(long, value_delimiter = ',', value_name = "NAME=VALUE", allow_hyphen_values = true)]
    pub init: Vec<String>,
    /// Fit only rows FROM:TO (counted from 1).
    #[arg(long, value_name = "FROM:TO")]
    pub rows: Option<String>,
    /// Fit only the rows whose X lies between FROM and TO.
    #[arg(long, value_name = "FROM:TO", conflicts_with = "rows", allow_hyphen_values = true)]
    pub x_range: Option<String>,
    /// Confidence level of the parameter limits (default 0.95).
    #[arg(long)]
    pub confidence: Option<f64>,
    /// Most iterations (default 400).
    #[arg(long)]
    pub max_iterations: Option<usize>,
    /// Convergence tolerance (default 1e-9).
    #[arg(long)]
    pub tolerance: Option<f64>,
    /// The workbook (default: the first one).
    #[arg(long)]
    pub book: Option<String>,
    /// The sheet (default: the active one).
    #[arg(long)]
    pub sheet: Option<String>,
    /// Write the parameter sheet as delimited text or, for a .xlsx path, as an Excel workbook.
    #[arg(short, long, visible_alias = "export", value_name = "FILE")]
    pub output: Option<PathBuf>,
    /// Save the project with the report sheets to this file: .opj or .argos.
    #[arg(long, visible_alias = "project", value_name = "PROJECT")]
    pub save: Option<PathBuf>,
    #[command(flatten)]
    pub read: ReadOptions,
}

/// `argos compare-datasets`: Analysis > Fitting > Compare Datasets without a window.
#[derive(Args, Debug)]
pub struct CompareDatasetsArgs {
    /// A data file, a .argos project or an Origin .opj or .opju project.
    pub input: PathBuf,
    /// The model: linear, poly:N or a built-in function (see `argos fit --list`).
    #[arg(short, long, default_value = "linear")]
    pub model: String,
    /// The Y column of the first dataset (its X column follows from the sheet).
    #[arg(long)]
    pub y1: String,
    /// The Y column of the second dataset.
    #[arg(long)]
    pub y2: String,
    /// A starting value for the fit of both, for example --init xc=2 (repeat or separate with commas).
    #[arg(long, value_delimiter = ',', value_name = "NAME=VALUE", allow_hyphen_values = true)]
    pub init: Vec<String>,
    /// Origin's "1st Dataset Name" (default Data1).
    #[arg(long)]
    pub name1: Option<String>,
    /// Origin's "2nd Dataset Name" (default Data2).
    #[arg(long)]
    pub name2: Option<String>,
    /// Leave the fit parameters out of the report (Origin's Fit Parameters box).
    #[arg(long)]
    pub no_parameters: bool,
    /// Leave the fit statistics out of the report (Origin's Fit Statistics box).
    #[arg(long)]
    pub no_statistics: bool,
    /// The workbook (default: the first one).
    #[arg(long)]
    pub book: Option<String>,
    /// The sheet (default: the active one).
    #[arg(long)]
    pub sheet: Option<String>,
    /// Write the report sheet as delimited text or, for a .xlsx path, as an Excel workbook.
    #[arg(short, long, visible_alias = "export", value_name = "FILE")]
    pub output: Option<PathBuf>,
    /// Save the project with the report sheet to this file: .opj or .argos.
    #[arg(long, visible_alias = "project", value_name = "PROJECT")]
    pub save: Option<PathBuf>,
    #[command(flatten)]
    pub read: ReadOptions,
}

/// `argos simulate-surface`: Analysis > Fitting > Simulate Surface without a window.
#[derive(Args, Debug)]
pub struct SimulateSurfaceArgs {
    /// A data file, a .argos project or an Origin .opj or .opju project: the workbook that gets the new sheet.
    /// Without it the surface is a project of its own.
    pub input: Option<PathBuf>,
    /// List the 22 functions with their parameters, ranges and noise levels of Origin's window, and exit.
    #[arg(long)]
    pub list: bool,
    /// The surface function, Origin's name such as Gauss2D, Plane or Cosine (see --list). Case does not matter.
    #[arg(short, long, default_value = "Gauss2D")]
    pub function: String,
    /// A parameter value, for example --param xc=0.5 (repeat the option or separate with commas). The parameters
    /// left out keep the values of --list.
    #[arg(short, long, value_delimiter = ',', value_name = "NAME=VALUE", allow_hyphen_values = true)]
    pub param: Vec<String>,
    /// X minimum (default: the function's range in Origin's window, Gauss2D -1).
    #[arg(long, allow_hyphen_values = true)]
    pub x_min: Option<f64>,
    /// X maximum (default: the function's, Gauss2D 1).
    #[arg(long, allow_hyphen_values = true)]
    pub x_max: Option<f64>,
    /// Number of X points (default 20).
    #[arg(long)]
    pub x_points: Option<usize>,
    /// Y minimum (default: the function's).
    #[arg(long, allow_hyphen_values = true)]
    pub y_min: Option<f64>,
    /// Y maximum (default: the function's).
    #[arg(long, allow_hyphen_values = true)]
    pub y_max: Option<f64>,
    /// Number of Y points (default 20).
    #[arg(long)]
    pub y_points: Option<usize>,
    /// Noise level in percent of the mean of Z (default: the function's, 10 for Gauss2D, Gaussian2D, Voigt2D and
    /// Voigt2DMod, 0 for the others). The noise is Argos's seeded generator, not Origin's sequence.
    #[arg(long)]
    pub noise: Option<f64>,
    /// Seed of the noise (default 1); the same seed gives the same noise.
    #[arg(long)]
    pub seed: Option<u64>,
    /// For a project input: the workbook (default: the first one).
    #[arg(long)]
    pub book: Option<String>,
    /// Write the X, Y and Z columns as delimited text (.tsv or .txt gives tabs, anything else commas) or, for a
    /// .xlsx path, as an Excel workbook. Without --output and --save the data is printed.
    #[arg(short, long, visible_alias = "export", value_name = "FILE")]
    pub output: Option<PathBuf>,
    /// Save the project with the new sheet to this file: .opj (also when no extension is given, with a
    /// companion .opj.argos if the .opj cannot hold everything) or .argos.
    #[arg(long, visible_alias = "project", value_name = "PROJECT")]
    pub save: Option<PathBuf>,
    #[command(flatten)]
    pub read: ReadOptions,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum Format {
    /// Detect instrument and workbook files, including VAMAS XPS (.vms, .vamas); otherwise delimited text.
    Auto,
    /// CH Instruments text export.
    Chi,
    /// Delimited text (CSV, tab-separated, ...).
    Ascii,
}

/// `FROM,TO` or `FROM` (TO 0) for the file-name trimming options.
fn name_range(s: &str) -> Result<(i32, i32), String> {
    let bad = || format!("'{s}' is not FROM,TO (two whole numbers, for example 1,4 or -4)");
    let mut parts = s.split(',');
    let from = parts.next().and_then(|p| p.trim().parse::<i32>().ok()).ok_or_else(bad)?;
    let to = match parts.next() {
        None => 0,
        Some(p) => p.trim().parse::<i32>().map_err(|_| bad())?,
    };
    if parts.next().is_some() {
        return Err(bad());
    }
    Ok((from, to))
}

/// Options that control how data files are read.
#[derive(Args, Debug, Clone)]
pub struct ReadOptions {
    /// File format of the input.
    #[arg(long, value_enum, default_value_t = Format::Auto)]
    pub format: Format,
    /// CH Instruments: keep a cyclic voltammetry file as one curve instead of splitting it into scans.
    #[arg(long)]
    pub no_split_scans: bool,
    /// CH Instruments: do not add a current column in mA.
    #[arg(long)]
    pub no_milliamp: bool,
    /// CH Instruments: do not add a charge column to current-vs-time files.
    #[arg(long)]
    pub no_charge: bool,
    /// CH Instruments: multiply the current by -1.
    #[arg(long)]
    pub invert_current: bool,
    /// CH Instruments: do not add the sheet with one group of columns per charge or discharge
    /// segment to a chronopotentiometry file.
    #[arg(long)]
    pub no_split_segments: bool,
    /// CH Instruments: keep the times as the file prints them (4 significant digits) instead of
    /// recomputing them from the sampling interval in the header.
    #[arg(long)]
    pub keep_file_times: bool,
    /// Delimited text: the separator. One of comma, tab, semicolon, space (runs of spaces and tabs are one
    /// separator, Origin's Tab/Space), single-space (each space separates, so two give an empty cell: Origin's
    /// Space), a single character, or a string of several characters that separates fields as a whole (for
    /// example "||").
    #[arg(long, value_name = "SEP")]
    pub delimiter: Option<String>,
    /// Delimited text: each character is a separator (for example "|;").
    #[arg(long, value_name = "CHARS", conflicts_with_all = ["delimiter", "fixed_width"])]
    pub delimiter_chars: Option<String>,
    /// Collapse runs of the characters supplied by --delimiter-chars to one separator.
    #[arg(long, requires = "delimiter_chars")]
    pub combine_delimiters: bool,
    /// Delimited text: fixed-width columns instead of a separator. The widths in characters, as a
    /// comma-separated list; the last width repeats for the remaining columns.
    #[arg(long, value_name = "W,W,...", value_delimiter = ',', conflicts_with = "delimiter")]
    pub fixed_width: Vec<usize>,
    /// Delimited text and Excel: number of lines (rows) before the first data row (default: detect).
    #[arg(long, value_name = "N")]
    pub header_lines: Option<usize>,
    /// Delimited text and Excel: first data row to import, counted after the header.
    #[arg(long, default_value_t = 1)]
    pub first_row: usize,
    /// Delimited text and Excel: last data row to import, inclusive (0: through the end).
    #[arg(long, default_value_t = 0)]
    pub last_row: usize,
    /// Delimited text and Excel: rows to read per repeating read/skip pattern.
    #[arg(long, default_value_t = 1)]
    pub read_rows: usize,
    /// Delimited text and Excel: rows to skip per repeating read/skip pattern.
    #[arg(long, default_value_t = 0)]
    pub skip_rows: usize,
    /// Delimited text and Excel: first source column to import (Excel: counted from column A).
    #[arg(long, default_value_t = 1)]
    pub first_column: usize,
    /// Delimited text and Excel: last source column to import, inclusive (0: through the end).
    #[arg(long, default_value_t = 0)]
    pub last_column: usize,
    /// Delimited text and Excel: columns to read per repeating read/skip pattern.
    #[arg(long, default_value_t = 1)]
    pub read_columns: usize,
    /// Delimited text and Excel: columns to skip per repeating read/skip pattern.
    #[arg(long, default_value_t = 0)]
    pub skip_columns: usize,
    /// Delimited text: numbers use a comma as the decimal separator.
    #[arg(long)]
    pub decimal_comma: bool,
    /// Delimited text and Excel: keep date and time columns as text instead of reading them as date numbers.
    #[arg(long)]
    pub dates_as_text: bool,
    /// Delimited text: read 11/12/2026 as 11 December (default: 12 November) when the file does not decide.
    #[arg(long)]
    pub day_first: bool,
    /// Delimited text: the digit-grouping character of numbers.
    #[arg(long, value_enum, default_value_t = ThousandsArg::Auto)]
    pub thousands: ThousandsArg,
    /// Delimited text and Excel: line (row, 1-based) holding the column long names (0: none; default: detect).
    #[arg(long, value_name = "N")]
    pub long_name_line: Option<usize>,
    /// Delimited text and Excel: line holding the units (0: none).
    #[arg(long, value_name = "N")]
    pub units_line: Option<usize>,
    /// Delimited text and Excel: line holding the comments (0: none).
    #[arg(long, value_name = "N")]
    pub comments_line: Option<usize>,
    /// Delimited text: last comments line; the lines from --comments-line to this one are joined with
    /// line breaks (Origin's Comments From .. To). Default: the end of the detected label lines.
    #[arg(long, value_name = "N")]
    pub comments_to: Option<usize>,
    /// Delimited text and Excel: header lines that become named parameter rows (for example the wavelengths
    /// of an ICP-OES export), as a comma-separated list. The first cell of the line is the name.
    #[arg(long, value_name = "N,N", value_delimiter = ',')]
    pub param_lines: Vec<usize>,
    /// Delimited text and Excel: line holding the short names of the columns (default: A, B, C, ...).
    #[arg(long, value_name = "N")]
    pub short_name_line: Option<usize>,
    /// Delimited text and Excel: leave the long name, units and comments of the columns empty; the
    /// header lines are still skipped.
    #[arg(long)]
    pub no_rename_columns: bool,
    /// Delimited text: name the sheet Sheet1 instead of after the file.
    #[arg(long)]
    pub no_rename_sheet: bool,
    /// Delimited text and Excel: leave the long name of the book empty instead of the file name.
    #[arg(long)]
    pub no_rename_book: bool,
    /// Delimited text: keep only the characters FROM to TO of the file name in the sheet's name (from 1, both
    /// included; a negative number counts from the end; TO 0: to the end). Give one number for FROM to TO 0.
    #[arg(long = "trim-sheet-name", value_name = "FROM,TO", value_parser = name_range, allow_hyphen_values = true)]
    pub sheet_name_range: Option<(i32, i32)>,
    /// Delimited text: the same for the long name of the book, which includes the extension (1,-4 drops `.csv`).
    #[arg(long = "trim-book-name", value_name = "FROM,TO", value_parser = name_range, allow_hyphen_values = true)]
    pub book_name_range: Option<(i32, i32)>,
    /// Delimited text: a file with several blocks of data separated by blank lines gets one sheet per block.
    #[arg(long)]
    pub blocks_as_sheets: bool,
    /// Delimited text: what a text cell in a numeric column does (Origin's NonNum): keep it as text,
    /// stop the import there, or put the rows after it in a new sheet or in new columns (the row
    /// itself left out).
    #[arg(long, value_enum, default_value_t = NonNumericArg::Text)]
    pub non_numeric: NonNumericArg,
    /// Delimited text: keep whole numbers written with leading zeros (such as 007) as text, as Origin does with
    /// Remove Leading Zeros off (by default they are read as numbers, 007 as 7).
    #[arg(long)]
    pub keep_leading_zeros: bool,
    /// Delimited text: Add Sparklines (Origin's import option): the imported columns get sparklines
    /// and the sheet shows its Sparklines row; auto only when the sheet has fewer than 50 columns
    /// (Origin's default; Argos's is no).
    #[arg(long, value_enum, default_value_t = SparklinesArg::No)]
    pub sparklines: SparklinesArg,
    /// Excel (.xls, .xlsx, .xlsm): the sheets to read, as names or 1-based positions counted over
    /// all sheets, comma-separated (for example "Results,3"). A number is the sheet of that name if there
    /// is one, otherwise the sheet at that position.
    /// A sheet named here is read even when hidden. Default: every worksheet, hidden ones too (as
    /// Origin).
    #[arg(long, value_name = "LIST", value_delimiter = ',')]
    pub sheets: Vec<String>,
    /// Excel: read hidden sheets when --sheets is not given (the default; kept for older scripts).
    #[arg(long, conflicts_with = "skip_hidden_sheets")]
    pub hidden_sheets: bool,
    /// Excel: leave hidden sheets out when --sheets is not given.
    #[arg(long)]
    pub skip_hidden_sheets: bool,
    /// Excel (.xlsx, .xlsm): read the values only, not the cell formats (fonts, fill colours,
    /// alignment, wrap text, simple number formats, column widths and row heights). They are read by
    /// default, as Origin's Import Cell Formats; .xls files give values only.
    #[arg(long)]
    pub no_cell_formats: bool,
    /// PDF (File > Import > PDF Tables): the pages to read, for example "1-3,5,8-" (8- runs to the
    /// last page). Default: every page. Re-Import reads the same pages.
    #[arg(long, value_name = "LIST")]
    pub pages: Option<String>,
    /// Start from a saved import theme (the Dialog Theme row of the import windows): a saved name,
    /// `<default>` or `<last used>`. Options given on the command line win over the theme; a flag
    /// can only turn an option on, so to switch one off save a theme without it. A name that is in
    /// no store lists the saved themes.
    #[arg(long, value_name = "NAME", conflicts_with = "last_used")]
    pub theme: Option<String>,
    /// Start from the settings of the last OK in the import windows (same as `--theme "<last used>"`).
    #[arg(long)]
    pub last_used: bool,
    /// The folder of the saved import themes (default: `$ARGOS_THEMES_DIR`, else `import-themes` in the
    /// settings folder). Only read with --theme or --last-used.
    #[arg(long, value_name = "DIR")]
    pub themes_dir: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct InfoArgs {
    /// A data file, a .argos project or an Origin .opj or .opju project.
    pub path: PathBuf,
    #[command(flatten)]
    pub read: ReadOptions,
}

#[derive(Args, Debug)]
pub struct ImportArgs {
    /// Data files, folders or patterns to import. A folder gives its data files (.txt, .csv, .tsv,
    /// .dat, .asc, .prn, .tab, .bin, .xls, .xlsx, .xlsm; an Excel file becomes one workbook with a sheet per Excel sheet); a name with * or ? in it (for example "exports/icp_*.csv")
    /// gives the matching files, in natural order (icp_2 before icp_10). An Origin .opj or .opju project adds
    /// all its workbooks.
    #[arg(required = true)]
    pub files: Vec<PathBuf>,
    /// The project file to write: .opj (the default, also when no extension is given) or .argos.
    /// An .opj that cannot hold everything gets a companion .opj.argos.
    #[arg(short, long, visible_alias = "into")]
    pub output: PathBuf,
    /// Add the workbooks to the existing project at --output instead of starting a new one.
    #[arg(long)]
    pub append: bool,
    /// Also add one graph per imported workbook, in the template the importer suggests.
    #[arg(long)]
    pub plot: bool,
    /// Where the files go: one book each (books), one book with a sheet per file (sheets), one sheet
    /// with the columns of all files side by side (columns), or one sheet with the rows of all files
    /// one under the other (rows).
    #[arg(long, value_enum, default_value_t = ImportLayout::Books)]
    pub mode: ImportLayout,
    /// Long name of the shared book when --mode is not books (default: the name of the folder).
    #[arg(long, value_name = "TEXT")]
    pub book_name: Option<String>,
    /// Write the file name into the comment row and the SourceFile parameter row of every column
    /// (always done with --mode columns).
    #[arg(long)]
    pub file_name_comments: bool,
    /// Apply partial row/column selection to every data file except the first.
    #[arg(long)]
    pub partial_except_first: bool,
    #[command(flatten)]
    pub read: ReadOptions,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum AxisColors {
    /// Each Y axis (line, ticks and tick labels) in the color of its first curve.
    Plot,
    /// Every axis in its own color (black in the built-in templates).
    Fixed,
}

/// The layout of a multi-file import (`argos import --mode`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum ImportLayout {
    /// One workbook per file.
    Books,
    /// One workbook, one sheet per file, named after the file.
    Sheets,
    /// One sheet; the columns of the files side by side.
    Columns,
    /// One sheet; the rows of the files one under the other.
    Rows,
}

/// A text cell in a numeric column of delimited text (`argos import --non-numeric`, T312).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum NonNumericArg {
    /// Keep the cell as text (Origin's default).
    Text,
    /// Import the rows above it only.
    Stop,
    /// The rows after it go to a new sheet.
    NewSheet,
    /// The rows after it go to new columns.
    NewColumns,
}

/// Add Sparklines of delimited text (`argos import --sparklines`, T231).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum SparklinesArg {
    /// No sparklines.
    No,
    /// Every imported column.
    Yes,
    /// Every imported column when the sheet has fewer than 50 columns (Origin's default).
    Auto,
}

/// The digit-grouping character of numbers (`argos import --thousands`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum ThousandsArg {
    /// Use one when a number in the file shows it unambiguously.
    Auto,
    /// None: 1,234 is not a number.
    None,
    /// 1,234.5
    Comma,
    /// 1.234,5 (the decimal separator is then a comma)
    Dot,
    /// 1 234,5 (the decimal separator is then a comma)
    Space,
    /// 1'234.5
    Apostrophe,
}

/// Changes applied to a graph before it is rendered.
#[derive(Args, Debug, Clone, Default)]
pub struct StyleArgs {
    /// X axis title (default: from the column's long name and units).
    #[arg(long, value_name = "TEXT")]
    pub x_title: Option<String>,
    /// Y axis title.
    #[arg(long, value_name = "TEXT")]
    pub y_title: Option<String>,
    /// Lower X limit.
    #[arg(long, allow_hyphen_values = true)]
    pub x_min: Option<f64>,
    /// Upper X limit.
    #[arg(long, allow_hyphen_values = true)]
    pub x_max: Option<f64>,
    /// Lower Y limit.
    #[arg(long, allow_hyphen_values = true)]
    pub y_min: Option<f64>,
    /// Upper Y limit.
    #[arg(long, allow_hyphen_values = true)]
    pub y_max: Option<f64>,
    /// Distance between major X ticks.
    #[arg(long)]
    pub x_step: Option<f64>,
    /// Distance between major Y ticks.
    #[arg(long)]
    pub y_step: Option<f64>,
    /// Title of the right Y axis (the graph needs one: see --y2 and the double-y template).
    #[arg(long, value_name = "TEXT")]
    pub y2_title: Option<String>,
    /// Lower limit of the right Y axis.
    #[arg(long, allow_hyphen_values = true)]
    pub y2_min: Option<f64>,
    /// Upper limit of the right Y axis.
    #[arg(long, allow_hyphen_values = true)]
    pub y2_max: Option<f64>,
    /// Distance between major ticks of the right Y axis.
    #[arg(long)]
    pub y2_step: Option<f64>,
    /// Draw each Y axis in the color of its first curve (plot) or in its own color (fixed).
    /// Without this option the template decides: double-y follows the curves.
    #[arg(long, value_enum, value_name = "MODE")]
    pub axis_colors: Option<AxisColors>,
    /// Page width in inches.
    #[arg(long, value_name = "INCHES")]
    pub width: Option<f64>,
    /// Page height in inches.
    #[arg(long, value_name = "INCHES")]
    pub height: Option<f64>,
    /// Line width of the data curves in points.
    #[arg(long, value_name = "PT")]
    pub line_width: Option<f64>,
    /// Connect the points of line and line+symbol curves in increasing X order, leaving the
    /// worksheet unsorted (Origin 2023's LabTalk layer.plotN.line.sortx). Symbols, labels and
    /// error bars stay on their points.
    #[arg(long)]
    pub sort_x: bool,
    /// Add a trendline to each curve: linear, poly:N (order 2 to 10), power, log, exp or ma:N
    /// (moving average, window 2 to 10). Repeatable. Replaces the trendlines the curve has. A
    /// fitted trendline writes its equation and R-squared at the top left of the layer.
    #[arg(long, value_name = "KIND")]
    pub trendline: Vec<String>,
    /// Draw the trendlines without the equation and R-squared label.
    #[arg(long)]
    pub no_trendline_label: bool,
    /// Curve colors in legend order (left axis first, then right axis), comma-separated, as
    /// #RRGGBB or basic names.
    #[arg(long, value_delimiter = ',', value_name = "COLORS")]
    pub colors: Vec<String>,
    /// One of Origin's named colour lists for the curve colours: Default, Q01 Black and RGB, Q02 Basic,
    /// Q03 Rainbow7, ... S01 Gray Scale ... D05 Blue-Greens, System Color List (the code, for example
    /// Q03, is enough). --colors still sets single curves.
    #[arg(long, value_name = "NAME")]
    pub color_list: Option<String>,
    /// Legend labels in legend order (left axis first, then right axis), comma-separated.
    #[arg(long, value_delimiter = ',', value_name = "LABELS")]
    pub labels: Vec<String>,
    /// Hide the legend.
    #[arg(long)]
    pub no_legend: bool,
    /// Move the curves apart: none; cumulative (each curve is drawn at its Y plus the Y of the
    /// curves before it at the same row); auto (each curve above the one before it with a gap of 10 %
    /// of the tallest curve); auto:GAP (gap in percent); step:STEP (curve k moved up by k * STEP
    /// axis units; write a negative step as --stack=step:-500).
    #[arg(long, value_name = "MODE", conflicts_with_all = ["offsets", "waterfall"])]
    pub stack: Option<String>,
    /// Move each curve up by its own amount in axis units, in plot order, for example
    /// --offsets=0,1000,2000 (curves after the list keep their offsets).
    #[arg(
        long,
        value_delimiter = ',',
        value_name = "Y1,Y2,...",
        allow_hyphen_values = true,
        conflicts_with = "waterfall"
    )]
    pub offsets: Vec<f64>,
    /// Draw a waterfall: curve k moved right by k * DX and up by k * DY percent of the front frame
    /// (each from -100 to 100), for example --waterfall 5,10.
    #[arg(long, value_delimiter = ',', value_name = "DX,DY", allow_hyphen_values = true)]
    pub waterfall: Vec<f64>,
    /// Hide the Y tick labels (stacked curves: the values on the axis are true only for the first
    /// curve).
    #[arg(long)]
    pub no_y_tick_labels: bool,
    /// Draw no Y ticks.
    #[arg(long)]
    pub no_y_ticks: bool,
    /// Tick labels of the X axis: auto (the cells of the first curve's X column when it holds text,
    /// such as sample names, otherwise numbers), numbers, or the short or long name of a column whose
    /// cells label the ticks (looked up in the sheet of the first curve).
    #[arg(long, value_name = "auto|numbers|COLUMN")]
    pub x_labels: Option<String>,
    /// Turn the X tick labels by this many degrees counter-clockwise, from -90 to 90 (write a
    /// negative angle as --x-label-angle=-45).
    #[arg(long, value_name = "DEG", allow_hyphen_values = true)]
    pub x_label_angle: Option<f64>,
    /// Column charts: the gap between neighbouring groups of bars, in percent of the distance
    /// between X positions, from 0 to 100 (default 20).
    #[arg(long, value_name = "PCT")]
    pub bar_gap: Option<f64>,
    /// Column charts: how much neighbouring bars of a group cover each other, in percent of a bar's
    /// width, from -100 to 100 (default 0; a negative value leaves a gap, written as
    /// --bar-overlap=-20).
    #[arg(long, value_name = "PCT", allow_hyphen_values = true)]
    pub bar_overlap: Option<f64>,
    /// Hexbin plots (-t hexbin): the number of bins along X (the page's regular hexagons set Y
    /// from it), from 2 to 1000 (default 20).
    #[arg(long, value_name = "N")]
    pub hex_bins: Option<usize>,
    /// Histograms (-t histogram): what a bar's height stands for: count (default), relative (relative frequency,
    /// the count divided by the number of values) or density (relative frequency divided by the bin width).
    #[arg(long, value_name = "count|relative|density")]
    pub hist_height: Option<String>,
    /// Histograms: the number of bins (they divide the automatic range, or --hist-begin to --hist-end).
    #[arg(long, value_name = "N", conflicts_with = "hist_bin_size", allow_hyphen_values = true)]
    pub hist_bins: Option<u32>,
    /// Histograms: the size of the bins (on a logarithmic --hist-scale, a step of the logarithm).
    #[arg(long, value_name = "SIZE", allow_hyphen_values = true)]
    pub hist_bin_size: Option<f64>,
    /// Histograms: the start of the first bin.
    #[arg(long, value_name = "X", allow_hyphen_values = true)]
    pub hist_begin: Option<f64>,
    /// Histograms: the end of the last bin.
    #[arg(long, value_name = "X", allow_hyphen_values = true)]
    pub hist_end: Option<f64>,
    /// Histograms: bins equal on a linear (default) or logarithmic scale, which the X axis takes too.
    #[arg(long, value_name = "linear|log10|log2|ln")]
    pub hist_scale: Option<String>,
    /// Histograms: the distribution curve over the bars: normal, lognormal, weibull, exponential, gamma, laplace,
    /// lorentz, kernel, poisson or binomial; none takes it away. Its parameters are estimated from the values.
    #[arg(long, value_name = "CURVE")]
    pub hist_curve: Option<String>,
    /// The curve's parameters instead of the estimates, in the order of Origin's Distribution tab (for example
    /// mean,SD of normal, shape,scale of weibull, trials,p of binomial). A second value left out is estimated.
    #[arg(long, value_delimiter = ',', value_name = "P1[,P2]", allow_hyphen_values = true)]
    pub hist_params: Vec<f64>,
    /// --hist-curve kernel: the bandwidth: scott (default), silverman, sd:K (K standard deviations) or a number.
    #[arg(long, value_name = "RULE", allow_hyphen_values = true)]
    pub hist_bandwidth: Option<String>,
    /// --hist-curve kernel: how far the curve reaches past the values, in percent of the bandwidth (default 200).
    #[arg(long, value_name = "PCT", allow_hyphen_values = true)]
    pub hist_extend: Option<f64>,
    /// Fill the area under the histogram's curve.
    #[arg(long)]
    pub hist_fill: bool,
    /// Write the curve's parameters at the top left of the layer.
    #[arg(long)]
    pub hist_table: bool,
    /// Draw the curve without the bars (needs --hist-curve).
    #[arg(long)]
    pub hist_hide_bins: bool,
    /// Violins: the kernel bandwidth: scott (default), silverman, sd:K (K standard deviations) or a number.
    #[arg(long, value_name = "RULE", allow_hyphen_values = true)]
    pub violin_bandwidth: Option<String>,
    /// Violins: how far the curve reaches past the values, in percent of the bandwidth (default 200).
    #[arg(long, value_name = "PCT", allow_hyphen_values = true)]
    pub violin_extend: Option<f64>,
    /// Violins: the widths scaled by count (of values), width (all the same, default) or area (all the same area).
    #[arg(long, value_name = "MODE")]
    pub violin_scale: Option<String>,
    /// Violins: the amplitude of the curves in percent of the widest violin, 1 to 1000 (default 100).
    #[arg(long, value_name = "PCT", allow_hyphen_values = true)]
    pub violin_scale_max: Option<f64>,
    /// Violins: the column with two levels whose values draw the left and the right half of each violin.
    #[arg(long, value_name = "COLUMN")]
    pub violin_split: Option<String>,
    /// Violins: with --violin-split, scale the two halves between themselves, not across all violins.
    #[arg(long)]
    pub violin_scale_within: bool,
    /// 2D kernel density (-t kde-2d): the bandwidth method: bivariate (default, the Bivariate Kernel Density
    /// Estimator) or thumb (Rule of Thumb).
    #[arg(long, value_name = "METHOD")]
    pub kde_method: Option<String>,
    /// 2D kernel density: how the density is calculated: exact (default) or binned (faster for many points).
    #[arg(long, value_name = "DENSITY")]
    pub kde_density: Option<String>,
    /// 2D kernel density: the number of grid points along X and along Y, 4 to 512 (default 32).
    #[arg(long, value_name = "N")]
    pub kde_grid: Option<u32>,
    /// 2D kernel density: how many points are drawn on top: the N of lowest density (default 0), or all.
    #[arg(long, value_name = "N|all")]
    pub kde_points: Option<String>,
    /// 2D kernel density: read the density that ranks the points from the grid instead of calculating it at every
    /// point (faster for many points).
    #[arg(long)]
    pub kde_interpolate: bool,
    /// 2D kernel density: contour (default) or image.
    #[arg(long, value_name = "TYPE")]
    pub kde_type: Option<String>,
    /// 2D kernel density: the lowest X of the grid (default: a quarter of the data's range below the data; the same
    /// rule for the other three).
    #[arg(long, value_name = "X", allow_hyphen_values = true)]
    pub kde_x_min: Option<f64>,
    /// 2D kernel density: the highest X of the grid.
    #[arg(long, value_name = "X", allow_hyphen_values = true)]
    pub kde_x_max: Option<f64>,
    /// 2D kernel density: the lowest Y of the grid.
    #[arg(long, value_name = "Y", allow_hyphen_values = true)]
    pub kde_y_min: Option<f64>,
    /// 2D kernel density: the highest Y of the grid.
    #[arg(long, value_name = "Y", allow_hyphen_values = true)]
    pub kde_y_max: Option<f64>,
    /// 2D kernel density: also put the density into a new matrix book of the project (kept with --save).
    #[arg(long)]
    pub kde_matrix: bool,
    /// Wind Rose - Raw Data (-t wind-rose-raw): the number of direction sectors, 2 to 360 (default 16).
    #[arg(long, value_name = "N")]
    pub wind_sectors: Option<usize>,
    /// Wind Rose - Raw Data: the compass names round the circle: 4, 8 or 16 (default).
    #[arg(long, value_name = "N")]
    pub wind_labels: Option<u8>,
    /// Wind Rose - Raw Data: the spoke style: sector (default) or paddle (bars of one width; lines without a calm circle).
    #[arg(long, value_name = "STYLE")]
    pub wind_spoke: Option<String>,
    /// Wind Rose - Raw Data: the minimum speed, where the first band starts (default 0).
    #[arg(long, value_name = "SPEED", allow_hyphen_values = true)]
    pub wind_min: Option<f64>,
    /// Wind Rose - Raw Data: the maximum speed, where the open band starts (default: the first band edge above the top speed).
    #[arg(long, value_name = "SPEED", allow_hyphen_values = true)]
    pub wind_max: Option<f64>,
    /// Wind Rose - Raw Data: the width of the speed bands (default: the 1-2-5 step nearest a fifth of the range).
    #[arg(long, value_name = "SPEED", allow_hyphen_values = true)]
    pub wind_increment: Option<f64>,
    /// Wind Rose - Raw Data: the upper ends of the speed bands instead of a width, such as "2 5 10".
    #[arg(long, value_name = "ENDS", allow_hyphen_values = true)]
    pub wind_ends: Option<String>,
    /// Wind Rose - Raw Data: an empty circle in the middle (15 % of the radius) with the number of calms (speed 0).
    #[arg(long)]
    pub wind_calm_circle: bool,
    /// Wind Rose - Raw Data: the directions are where the wind blows to (default: where it blows from).
    #[arg(long)]
    pub wind_to: bool,
    /// Wind Rose - Raw Data: percent of all records, calms included, instead of counts.
    #[arg(long)]
    pub wind_percent: bool,
    /// Wind Rose - Raw Data: also list each speed band's total in the WindRose sheet (kept with --save).
    #[arg(long)]
    pub wind_subtotal: bool,
    /// Treemaps (-t treemap): the layout of every level: squarified (default), squarified-plus, split, pivot-size,
    /// pivot-middle or pivot-split-size.
    #[arg(long, value_name = "LAYOUT")]
    pub treemap_layout: Option<String>,
    /// Treemaps: the order of the rectangles: categorical (default, the order of first appearance), alphabetical,
    /// size or column:NAME (by a column, smallest first). The squarified layouts sort by size and ignore it.
    #[arg(long, value_name = "ORDER")]
    pub treemap_order: Option<String>,
    /// Treemaps: the number of levels shown, 1 or more (default: every level).
    #[arg(long, value_name = "N")]
    pub treemap_depth: Option<usize>,
    /// Treemaps: the gap between rectangles in pt, from 0 to 20 (default 1.5).
    #[arg(long, value_name = "PT")]
    pub treemap_gap: Option<f64>,
    /// Grouped columns (-t grouped-columns): the error bars on the bars (the mean of each group's rows): none
    /// (default), sd (standard deviation, n-1) or se (standard error).
    #[arg(long, value_name = "ERROR")]
    pub group_error: Option<String>,
    /// Box charts (-t box, -t grouped-box): the shape of the boxes: box (default), none, i (only its horizontal
    /// lines), diamond or notched (a notch at the 95 % confidence interval of the median).
    #[arg(long, value_name = "STYLE")]
    pub box_style: Option<String>,
    /// Box charts: what the box reaches over: 25-75 (default), 10-25-75-90, sd or se with a factor (sd:2),
    /// constant:VALUE (about the mean) or perc:P (the percentiles P and 100 - P).
    #[arg(long, value_name = "RANGE")]
    pub box_range: Option<String>,
    /// Box charts: what the whiskers reach over: outlier (default; outlier:3 is 3 interquartile ranges), none, 10-90,
    /// 5-95, 1-99, min-max, sd, se, constant:VALUE, perc:P or ci (ci:99 is the 99 % confidence interval of the mean).
    #[arg(long, value_name = "RANGE")]
    pub whisker_range: Option<String>,
    /// Box charts: the width of the boxes in percent of the full width (default 100), size (by the number of values,
    /// the largest sample 100 %) or size:PERCENT for each value.
    #[arg(long, value_name = "WIDTH")]
    pub box_width: Option<String>,
    /// Box charts: bars in place of the boxes, as high as the mean, n, median, min, max, sum, sd, se or geomean of the
    /// values; none turns them back into boxes.
    #[arg(long, value_name = "VALUE")]
    pub box_bar: Option<String>,
    /// Box charts with --box-bar: the error bar: sd (default) or another range of --whisker-range, geosd, geose or
    /// geoci (of the geometric mean); a + or - before it draws the upper or the lower half alone. n, sum, sd and se
    /// bars start without one and take sd, se, constant and ci.
    #[arg(long, value_name = "RANGE", allow_hyphen_values = true)]
    pub box_error: Option<String>,
    /// Box charts: the percentiles with a symbol, any of max,99,median,1,min and one P that marks P and 100 - P.
    #[arg(long, value_name = "LIST")]
    pub box_percentiles: Option<String>,
    /// Box charts: the values outside the whiskers: all (default), none or extreme (those more than 3 interquartile
    /// ranges from the quartiles with a star).
    #[arg(long, value_name = "SHOW")]
    pub box_outliers: Option<String>,
    /// Box charts: lines from box to box: any of mean, median and percentiles, such as mean,25,75; none takes them
    /// away.
    #[arg(long, value_name = "LIST")]
    pub box_connect: Option<String>,
    /// Interval plots (-t interval-plot): the error bar on each column's mean: ci (default, Student-t confidence
    /// interval), sd (standard deviation, n-1) or se (standard error).
    #[arg(long, value_name = "ERROR")]
    pub interval_error: Option<String>,
    /// Interval plots: the confidence level in percent of --interval-error ci, above 0 and below 100 (default 95).
    #[arg(long, value_name = "PERCENT")]
    pub interval_level: Option<f64>,
    /// Scatter matrices (-t scatter-matrix): the cells shown: square (default, every pair both ways round), upper or
    /// lower (the diagonal and the cells above or below it).
    #[arg(long, value_name = "DISPLAY")]
    pub matrix_display: Option<String>,
    /// Scatter matrices: what the diagonal cells show: none (default) or histogram of the column.
    #[arg(long, value_name = "SHOW")]
    pub matrix_diagonal: Option<String>,
    /// Scatter matrices: the gap between cells in percent of the page, from 0 to 10 (default 0).
    #[arg(long, value_name = "PCT")]
    pub matrix_gap: Option<f64>,
    /// Scatter matrices: leave the column names out of the diagonal cells.
    #[arg(long)]
    pub matrix_no_names: bool,
    /// Scatter matrices: a least-squares line in every off-diagonal cell (Origin's Linear Fit).
    #[arg(long)]
    pub matrix_fit: bool,
    /// Scatter matrices: write Pearson's r of the line in its cell (needs --matrix-fit).
    #[arg(long)]
    pub matrix_r: bool,
    /// Scatter matrices: write the adjusted R-square of the line in its cell (needs --matrix-fit).
    #[arg(long)]
    pub matrix_adj_r2: bool,
    /// Scatter matrices: the prediction ellipse of every cell at this confidence level in percent, above 0 and below
    /// 100 (default 95 when given without a number; off when left out).
    #[arg(long, value_name = "PCT", num_args = 0..=1, default_missing_value = "95")]
    pub matrix_ellipse: Option<f64>,
    /// Sunburst plots (-t sunburst): where the first wedge starts, in degrees counter-clockwise from 3 o'clock
    /// (default 90: 12 o'clock; the wedges go clockwise).
    #[arg(long, value_name = "DEGREES", allow_hyphen_values = true)]
    pub sunburst_start: Option<f64>,
    /// Sunburst plots: the hole in the middle as a percentage of the radius, 0 to 90 (default 30).
    #[arg(long, value_name = "PCT")]
    pub sunburst_hole: Option<f64>,
    /// Sunburst plots: the gap between rings in pt, from 0 to 20 (default 0).
    #[arg(long, value_name = "PT")]
    pub sunburst_gap: Option<f64>,
    /// Sunburst plots: what the wedges are labelled with: names (default), values, both or none.
    #[arg(long, value_name = "WHAT")]
    pub sunburst_labels: Option<String>,
    /// Sunburst plots: the order of the wedges of a ring: worksheet (default, first appearance) or size (largest first).
    #[arg(long, value_name = "ORDER")]
    pub sunburst_order: Option<String>,
    /// Pie plots (-t pie, pie-3d, pie-bw): where the first slice starts, in degrees clockwise from 3 o'clock on the page
    /// (default 270 = 12 o'clock for the flat pies, 32.4 for the 3D colour pie).
    #[arg(long, value_name = "DEGREES", allow_hyphen_values = true)]
    pub pie_start: Option<f64>,
    /// Pie plots: the slices run counter-clockwise from the start.
    #[arg(long)]
    pub pie_ccw: bool,
    /// Pie plots: the view angle in degrees, 10 to 90 (90 = flat; default 90 for the flat pies, the 3D pie's own slant).
    #[arg(long, value_name = "DEGREES")]
    pub pie_view: Option<f64>,
    /// Pie plots: the thickness of the side band in % of the radius, 0 to 100 (default 33 for the flat pies).
    #[arg(long, value_name = "PCT")]
    pub pie_thickness: Option<f64>,
    /// Pie plots: the exploded slices, comma-separated worksheet rows, 1-based (e.g. 2,4).
    #[arg(long, value_name = "ROWS", value_delimiter = ',')]
    pub pie_explode: Vec<usize>,
    /// Pie plots: how far an exploded slice moves, in % of the radius, 0 to 100 (default 25).
    #[arg(long, value_name = "PCT", allow_hyphen_values = true)]
    pub pie_displacement: Option<f64>,
    /// Pie plots: what each slice label shows, a comma list of value, percent and category (default percent),
    /// or none (e.g. category,value).
    #[arg(long, value_name = "LIST")]
    pub pie_labels: Option<String>,
    /// Add a free text label to the first layer: "TEXT@X,Y", where X and Y are fractions of the
    /// layer frame (0,0 is its top left corner, 1,1 its bottom right; the label's text starts
    /// there). The text may use Origin's escapes, for example --label "\b(Zn-LMO)@0.85,0.1".
    /// Repeat the option for more labels.
    #[arg(long, value_name = "TEXT@X,Y")]
    pub label: Vec<String>,
    /// Draw an object on the first layer: "KIND@X1,Y1,X2,Y2" with KIND line, arrow, rectangle or
    /// ellipse and the points as fractions of the layer frame (0,0 is its top left corner), for
    /// example --draw "arrow@0.2,0.2,0.5,0.4". Repeat the option for more objects.
    #[arg(long, value_name = "KIND@X1,Y1,X2,Y2")]
    pub draw: Vec<String>,
    /// Mark a slope between two data points of the first plot of the first layer: "ROW_A,ROW_B", the
    /// worksheet row numbers counted from 1 (for example --slope 3,8). The segment, dashed legs and the
    /// label "slope = ..." are computed in the axes' own units (per decade on a log10 axis). Repeat the
    /// option for more slopes; they all apply to the first plot.
    #[arg(long, value_name = "ROW_A,ROW_B")]
    pub slope: Vec<String>,
    /// Draw a vertical straight line at an X value on the first layer, with a label that shows the value:
    /// "VALUE" or "VALUE,LOCATION" with LOCATION top (the default), bottom, left or right (for example
    /// --vline 0.5 or --vline 0.5,bottom). The line runs across the whole frame in black, 0.5 pt. Repeat
    /// the option for more lines. A value outside the axis range draws nothing.
    #[arg(long, value_name = "VALUE[,LOCATION]", allow_hyphen_values = true)]
    pub vline: Vec<String>,
    /// Draw a horizontal straight line at a Y value on the first layer: like --vline.
    #[arg(long, value_name = "VALUE[,LOCATION]", allow_hyphen_values = true)]
    pub hline: Vec<String>,
}

/// Which part of the page a figure shows (Origin's export margin settings).
#[derive(Args, Debug)]
pub struct MarginArgs {
    /// Margin of the exported figure: border (everything drawn plus a border; Origin's default
    /// "auto"), tight (everything drawn), page (the whole page) or tight-in-page (the objects that
    /// are over half inside the page). --image-width and --image-height then size that area.
    #[arg(long, value_name = "MODE", default_value = "auto")]
    pub margin: String,
    /// Border width in pixels with --margin border (pixels at --dpi for PNG and TIFF, points for
    /// the vector formats; default 5 pt).
    #[arg(long, value_name = "PIXELS")]
    pub border_width: Option<f64>,
}

#[derive(Args, Debug)]
pub struct PlotArgs {
    /// A data file, a .argos project or an Origin .opj or .opju project. Several data files are overlaid in one figure.
    #[arg(required = true)]
    pub inputs: Vec<PathBuf>,
    /// The figure to write: .png, .tif, .jpg, .bmp, .gif, .tga, .pcx, .psd, .svg, .pdf, .eps or .emf.
    #[arg(short, long)]
    pub output: PathBuf,
    /// Resolution of raster output in dots per inch.
    #[arg(long, default_value_t = 300.0)]
    pub dpi: f64,
    /// Width of the exported picture, with a unit: in, cm, mm, pt, px or % (for example 3.5in or
    /// 8.5cm; px counts at --dpi; 50% is half the size of the exported area). The whole page is scaled to it, text and lines included, as
    /// Origin's export image size does; --width instead changes the page and keeps the text size.
    #[arg(long, value_name = "LENGTH")]
    pub image_width: Option<String>,
    /// Height of the exported picture, with a unit as for --image-width. With both, the picture is
    /// scaled to fit inside both.
    #[arg(long, value_name = "LENGTH")]
    pub image_height: Option<String>,
    #[command(flatten)]
    pub margin: MarginArgs,
    /// Figure template: line, scatter, line-symbol, column, cv, double-y, stacked or waterfall
    /// (default: what the importer suggests). column draws one group of bars per row, the Y columns
    /// side by side, with sample names from a text X column under the bars; double-y puts the 1st,
    /// 3rd, ... Y column on the left axis and the 2nd, 4th, ... on a right axis; 3ys-y-yy, 3ys-y-y-y, 4ys-y-yyy and
    /// 4ys-yy-yy make three or four layers, each with its own Y axis (colours and offsets as Origin's
    /// templates of these names) and deal the Y columns out one to a layer, round and round; stacked moves each
    /// curve above the one before it; lollipop (two or more Y columns) joins each Y column's points
    /// to the next column's at the same row with drop lines, X and Y exchanged; line-series (two or more Y columns)
    /// draws every row as one line over the Y columns, as Plot > Line + Symbol > Line Series; scatter-rug is a scatter
    /// with a rug (one short line per point) beside the bottom and left axes; violin draws each
    /// Y column as a mirrored kernel density silhouette, like box (also violin-box, violin-point,
    /// violin-quartile, violin-stick and half-violin, which differ in the marks inside; split-violin takes two or
    /// more Y columns, the last one with exactly two levels that give the halves of each violin); ridgeline draws
    /// each Y column as a density curve on its own baseline, the columns stacked up the page; hexbin bins
    /// the X column against the first Y column into hexagons coloured by their count (see --hex-bins);
    /// parallel (two or more Y columns) draws one vertical axis per column and one line per row, coloured by a
    /// column with a colour scale; parallel-index (three or more Y columns and a text group column, see --group)
    /// colours the lines by group, with a legend; treemap nests rectangles by the category columns (--group; default:
    /// the text columns) with areas proportional to the last numeric Y column (see the --treemap-* options); sunburst
    /// draws the same hierarchy as concentric rings, the first category innermost, angles proportional to the last
    /// numeric Y column, coloured by value (see the --sunburst-* options); grouped-columns and grouped-box split the one
    /// numeric Y column by one or two group columns (--group; the first on the X axis, the second one plot per level,
    /// shown in the legend): the mean of each group as columns (see --group-error) or a box per group;
    /// interval-plot draws the mean of each Y column with an error bar (see --interval-error); pareto counts the
    /// distinct values of the one Y column (text or numbers) as columns, most frequent first, with the cumulative
    /// percent on a right axis of 0 to 100; scatter-matrix plots every pair of the Y columns (2 to 8; -y may also
    /// name X columns) in an n x n grid of layers, column c on X and row r on Y, with the column names on the
    /// diagonal (see the --matrix-* options); kde-2d draws the 2D kernel density of the one Y column against its X
    /// column as filled contours with a colour scale (see the --kde-* options).
    /// A name that is none of these plots with the user template of that name (File > Save Template As in
    /// the desktop app; see --templates-dir).
    #[arg(short, long)]
    pub template: Option<String>,
    /// Ensure a colour scale on each layer with a visible colour-mapped symbol plot or colour map surface. Existing scales are kept.
    #[arg(long)]
    pub color_scale: bool,
    /// The folder of the user graph templates (default: `$ARGOS_TEMPLATES_DIR`, else `templates` in the
    /// settings folder). Only read when -t names no built-in template.
    #[arg(long, value_name = "DIR")]
    pub templates_dir: Option<std::path::PathBuf>,
    /// Y columns to plot, comma-separated short or long names (default: all Y columns).
    #[arg(short, long, value_delimiter = ',')]
    pub y: Vec<String>,
    /// Y columns to plot on a second Y axis on the right, comma-separated short or long names.
    /// The left axis gets the -y columns (default: the other Y columns).
    #[arg(long, value_delimiter = ',', value_name = "COLUMNS", conflicts_with = "graph")]
    pub y2: Vec<String>,
    /// For a project input: the workbook to plot from (default: the first one).
    #[arg(long)]
    pub book: Option<String>,
    /// The sheet to plot from, by name (default: the workbook's active sheet).
    #[arg(long)]
    pub sheet: Option<String>,
    /// For a project input: render this existing graph instead of making a new one.
    #[arg(long)]
    pub graph: Option<String>,
    /// Also save the resulting project (data plus the new graph) to this file: .opj (the default,
    /// with a companion .opj.argos if needed) or .argos.
    #[arg(long, value_name = "PROJECT")]
    pub save: Option<PathBuf>,
    /// Parallel plots (-t parallel, -t parallel-index): the column that colours the lines. For a parallel index the
    /// group column (text; default: the first text column of the sheet), one colour and legend entry per distinct
    /// text. For a parallel plot a numeric column (default: the last Y column) shown with a colour scale; `none`
    /// draws every line in the plot colour. For a treemap or sunburst the category columns, comma-separated, the first the top level or innermost ring
    /// (default: the text columns among --y, else every text column of the sheet). For grouped-columns and grouped-box
    /// one or two group columns, comma-separated (required): the first the groups along the X axis, the second the
    /// subgroups side by side. For piper the text column of sample names, listed in the legend by sample (the six
    /// composition columns are not names; default: no legend). With any other template (line, scatter, ...) one
    /// curve per value of the group column (Origin's plotgroup): the rows are split into a new sheet `Grouped`, the
    /// legend names the values.
    #[arg(long, value_name = "COLUMN", conflicts_with_all = ["graph", "panels"])]
    pub group: Option<String>,
    /// Chord diagram (T506): read a flow matrix, --group the column of source names (default: the first text column)
    /// and -y the target columns (default: every numeric column); the flows go to a new sheet ChordFlows.
    #[arg(long)]
    pub matrix: bool,
    /// UpSet plot (T507): order the intersections by size (default), degree (sets joined) or sets (set order).
    #[arg(long, default_value = "size", value_parser = ["size", "degree", "sets"])]
    pub upset_sort: String,
    /// UpSet plot (T507): show at most this many intersections, the largest (default: up to 40).
    #[arg(long, default_value_t = 0)]
    pub upset_limit: usize,
    /// Network plot (T510): draw the edges as arrows from source to target. Chord diagram (T600): end each ribbon in
    /// an arrow tip at its target.
    #[arg(long)]
    pub directed: bool,
    /// UpSet plot (T511): colour each intersection by its degree (number of sets).
    #[arg(long)]
    pub upset_color_degree: bool,
    /// UpSet plot (T512): colour each set's bar and member dots.
    #[arg(long)]
    pub upset_color_sets: bool,
    /// UpSet plot (T403): leave out the count axes of the intersection and set bars.
    #[arg(long)]
    pub upset_no_axes: bool,
    /// UpSet plot (T403): the set columns hold a membership flag (1 or 0) per row, or a list of the members of each
    /// set (one name per cell, any order and length); auto reads the columns (lists when no cell
    /// is a number or a flag word such as yes, no or x, and at least one column has two different names).
    #[arg(long, default_value = "auto", value_parser = ["auto", "flags", "lists"])]
    pub upset_input: String,
    /// Chord diagram (T598): leave out the ticks and values round the ring.
    #[arg(long)]
    pub chord_no_ticks: bool,
    /// Chord diagram (T599): write the names along the radius.
    #[arg(long)]
    pub chord_radial_names: bool,
    /// Sankey and alluvial diagram (T379): write each node's total after its name, as "Power  5".
    #[arg(long)]
    pub flow_values: bool,
    /// -t fishbone (a cause-and-effect diagram): the effect's text at the head of the spine (default
    /// "Effect"). The -y columns (default: every column of the sheet) are the categories, their cells the causes.
    #[arg(long, value_name = "TEXT")]
    pub effect: Option<String>,
    /// Make a graph of several panels: stack (one column of panels that share the X axis, the
    /// first at the bottom, as Origin's Stack command), or ROWSxCOLUMNS such as 2x1 (Origin's
    /// Vertical 2 Panel), 1x2 (Horizontal 2 Panel) or 2x2 (4 Panel). Each Y column gets its own
    /// panel; with several files, each file does. Style options act on every panel; touching
    /// panels with the same Y title (for example from --y-title) show it once.
    #[arg(long, value_name = "stack|RxC", conflicts_with_all = ["graph", "y2"])]
    pub panels: Option<String>,
    /// The Y columns of one panel, comma-separated short or long names. Give it once per panel, in
    /// panel order, for example --panel-y B,C --panel-y D. With several files, each panel gets
    /// these columns of every file.
    #[arg(long = "panel-y", value_name = "COLUMNS", requires = "panels", conflicts_with_all = ["y", "per_panel"])]
    pub panel_y: Vec<String>,
    /// How many curves go into each panel, in order, for example --per-panel 2,1,1.
    #[arg(long, value_delimiter = ',', value_name = "N,N,...", requires = "panels")]
    pub per_panel: Vec<usize>,
    /// The gap between panels in percent of the page, from 0 to 50: one number for both
    /// directions, or H,V (default: 0 for a stack; for a grid, the room the template leaves around
    /// its frame).
    #[arg(long, value_delimiter = ',', value_name = "PCT|H,V", allow_hyphen_values = true, requires = "panels")]
    pub panel_gap: Vec<f64>,
    /// The margins around the panels in percent of the page, from 0 to 90: L,R,T,B (default: 15,
    /// 10, 10, 10 for a stack; for a grid, the template's margins).
    #[arg(long, value_delimiter = ',', value_name = "L,R,T,B", allow_hyphen_values = true, requires = "panels")]
    pub panel_margins: Vec<f64>,
    /// Where the first panel goes (default: at the bottom for a stack and a single column, at the
    /// top left otherwise).
    #[arg(long, value_enum, requires = "panels")]
    pub panel_order: Option<PanelOrderArg>,
    /// The axes the panels share (default: x for a stack, none for a grid).
    #[arg(long, value_enum, requires = "panels")]
    pub panel_link: Option<PanelLinkArg>,
    #[command(flatten)]
    pub style: StyleArgs,
    #[command(flatten)]
    pub read: ReadOptions,
}

/// Where the first panel goes (`argos plot --panel-order`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum PanelOrderArg {
    /// Row by row from the bottom left: the first panel is at the bottom.
    BottomUp,
    /// Row by row from the top left.
    TopDown,
}

/// The axes the panels share (`argos plot --panel-link`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum PanelLinkArg {
    /// One X axis for every panel.
    X,
    /// One Y axis for every panel.
    Y,
    /// Both.
    Xy,
    /// Every panel has its own axes.
    None,
}

#[derive(Args, Debug)]
pub struct ExportArgs {
    /// A .argos project or an Origin .opj or .opju project (their graphs are read). For an output ending in
    /// .opj a data file (CH Instruments text, CSV or other delimited text) is also accepted.
    pub project: PathBuf,
    /// Name of the graph (default: the only graph of the project). Repeat it to export several
    /// graphs into one multi-page .pdf, one page per graph in the order given (Origin's Export
    /// Graphs "multipage" option), or into one .pptx (a slide per graph) or .docx (a page per graph); a name given twice gets a
    /// page each time. Not used for .opj or .xlsx output.
    #[arg(long, value_name = "NAME", conflicts_with = "all_graphs")]
    pub graph: Vec<String>,
    /// Export every graph of the project, in project order (Argos's choice of page order).
    /// More than one graph needs a .pdf output (one multi-page PDF, one page per graph), a .pptx
    /// output (one slide per graph) or a .docx output (one page per graph), with --image-width,
    /// --image-height and --margin applied to every page.
    #[arg(long)]
    pub all_graphs: bool,
    /// Excel output: name of the workbook to write (default: the first one).
    #[arg(long)]
    pub book: Option<String>,
    /// Excel output: name of the sheet to write (default: the workbook's active sheet; with
    /// --all-sheets, every sheet).
    #[arg(long)]
    pub sheet: Option<String>,
    /// What to write: a figure (.png, .tif, .jpg, .bmp, .gif, .tga, .pcx, .psd, .svg, .pdf, .eps or .emf),
    /// a PowerPoint presentation (.pptx, one slide per graph, the graph as a PNG at --dpi), a Word
    /// document (.docx, one graph per page with its name under it),
    /// with .opj, the whole project as an Origin project file (workbooks and graphs;
    /// what the file cannot hold is listed as warnings), or with .xlsx one workbook as an Excel file
    /// (a data file is also accepted; see --book, --sheet and the Excel options).
    #[arg(short, long)]
    pub output: PathBuf,
    /// Resolution of raster output in dots per inch.
    #[arg(long, default_value_t = 300.0)]
    pub dpi: f64,
    /// Width of the exported picture, with a unit: in, cm, mm, pt, px or % (for example 3.5in or
    /// 8.5cm; px counts at --dpi; 50% is half the size of the exported area). The whole page is scaled to it, text and lines included, as
    /// Origin's export image size does; --width instead changes the page and keeps the text size.
    #[arg(long, value_name = "LENGTH")]
    pub image_width: Option<String>,
    /// Height of the exported picture, with a unit as for --image-width. With both, the picture is
    /// scaled to fit inside both.
    #[arg(long, value_name = "LENGTH")]
    pub image_height: Option<String>,
    #[command(flatten)]
    pub margin: MarginArgs,
    #[command(flatten)]
    pub style: StyleArgs,
    #[command(flatten)]
    pub xlsx: XlsxArgs,
    #[command(flatten)]
    pub read: ReadOptions,
}

/// What an `.xlsx` output holds (`argos export`, `argos export-data`).
#[derive(Args, Debug, Clone, Default)]
pub struct XlsxArgs {
    /// Excel output: write every sheet of the workbook, one Excel sheet each (default: only the
    /// sheet picked with --sheet or the active one).
    #[arg(long, conflicts_with = "sheet")]
    pub all_sheets: bool,
    /// Excel output: do not write the row of column long names.
    #[arg(long)]
    pub no_long_names: bool,
    /// Excel output: do not write the row of units.
    #[arg(long)]
    pub no_units: bool,
    /// Excel output: do not write the row of comments.
    #[arg(long)]
    pub no_comments: bool,
    /// Excel output: write a first row with the short names of the columns (A, B, ...). Read it
    /// back with --short-name-line 1.
    #[arg(long)]
    pub short_names: bool,
}

#[derive(Args, Debug)]
pub struct ExportDataArgs {
    /// A .argos project.
    pub project: PathBuf,
    /// Name of the workbook (default: the first one).
    #[arg(long)]
    pub book: Option<String>,
    /// Name of the sheet (default: the workbook's active sheet).
    #[arg(long)]
    pub sheet: Option<String>,
    /// The file to write. A .xlsx extension gives an Excel workbook; a .tsv or .txt extension gives
    /// tab-separated text, anything else commas.
    #[arg(short, long)]
    pub output: PathBuf,
    #[command(flatten)]
    pub xlsx: XlsxArgs,
}

#[derive(Args, Debug)]
pub struct AnalyzeArgs {
    #[command(subcommand)]
    pub tool: AnalyzeTool,
}

/// Which data an analysis tool works on and where the results go.
#[derive(Args, Debug, Clone)]
pub struct TargetArgs {
    /// A data file, a .argos project or an Origin .opj or .opju project.
    pub input: PathBuf,
    /// Y columns to work on, comma-separated short or long names (default: the columns a plot of
    /// the sheet would show).
    #[arg(short, long, value_delimiter = ',')]
    pub y: Vec<String>,
    /// For a project input: the workbook (default: the first one).
    #[arg(long)]
    pub book: Option<String>,
    /// The sheet, by name (default: the workbook's active sheet).
    #[arg(long)]
    pub sheet: Option<String>,
    /// Use only these worksheet rows, counted from 1, for example 120:480.
    #[arg(long, value_name = "FROM:TO", conflicts_with = "x_range")]
    pub rows: Option<String>,
    /// Use only the first unbroken run of rows whose X value lies in this interval, for example
    /// 0.2:0.6 (write negative limits as --x-range=-0.5:0.1).
    #[arg(long, value_name = "FROM:TO", allow_hyphen_values = true)]
    pub x_range: Option<String>,
    /// Save the project with the results to this file: .opj (also when no extension is given, with a
    /// companion .opj.argos if the .opj cannot hold everything) or .argos.
    #[arg(long, value_name = "PROJECT")]
    pub save: Option<PathBuf>,
    /// Write the sheet that holds the results as delimited text (.tsv or .txt gives tabs, anything
    /// else commas).
    #[arg(long, value_name = "FILE")]
    pub export: Option<PathBuf>,
    #[command(flatten)]
    pub read: ReadOptions,
}

/// What the groups of a multiple comparisons plot are drawn as.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum ComparisonPlotTypeArg {
    /// Columns of the group means.
    Bar,
    Box,
    Violin,
    /// The raw points with the mean and its error bar.
    Scatter,
}

/// The error bar of a bar or scatter multiple comparisons plot.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum ErrorBarArg {
    /// One standard deviation.
    Sd,
    /// One standard error of the mean.
    Sem,
    /// Half the 95 % confidence interval of the mean.
    Ci95,
}

/// How the brackets of a multiple comparisons plot are labelled.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum BracketLabelsArg {
    /// `*` p < 0.05, `**` < 0.01, `***` < 0.001, `****` < 0.0001, `ns` otherwise.
    Asterisks,
    /// `p = 0.0123`, `p < 0.0001`.
    PValues,
}

/// The error bars of a means plot (T840): standard deviation or standard error of each group.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum MeansErrorArg {
    /// Standard deviation of each group.
    Sd,
    /// Standard error of each group's mean.
    Se,
}

/// The tables a one-way or two-way ANOVA can add (T773).
#[derive(Args, Debug, Clone)]
pub struct AnovaExtraArgs {
    /// Levene's test of equal variances on the absolute deviations from the group means (two-way: the cell means).
    #[arg(long)]
    pub levene: bool,
    /// Levene's test on the squared deviations.
    #[arg(long)]
    pub levene_squared: bool,
    /// The Brown-Forsythe test of equal variances, on the absolute deviations from the medians.
    #[arg(long)]
    pub brown_forsythe: bool,
    /// Significance level of the tests of equal variances.
    #[arg(long, default_value_t = 0.05)]
    pub variance_alpha: f64,
    /// Effect sizes: eta-squared and omega-squared, with Cohen's f (one-way) or the partial measures (two-way).
    #[arg(long)]
    pub effect_size: bool,
    /// Power of the F tests for the actual sample size.
    #[arg(long)]
    pub power: bool,
    /// Power for these hypothetical sample sizes, all groups together (comma-separated, for example 50,100,200).
    #[arg(long, value_delimiter = ',')]
    pub power_sizes: Vec<f64>,
    /// Significance level of the power analysis.
    #[arg(long, default_value_t = 0.05)]
    pub power_alpha: f64,
    /// Grouping letters table of the means comparison (needs all pairs, so not Dunnett).
    #[arg(long)]
    pub letters: bool,
    /// Means plot of the group means with these error bars (comma-separated: sd, se). Not for the two-way repeated
    /// measures ANOVA; repeated measures take se only.
    #[arg(long, value_enum, value_delimiter = ',')]
    pub means_plot: Vec<MeansErrorArg>,
    /// Means comparison plot: the difference of the means of every pair with its confidence interval (needs a
    /// means comparison with intervals, not Holm).
    #[arg(long)]
    pub means_comparison_plot: bool,
}

/// The multiple comparisons plot (T64) that a one-way ANOVA with a means comparison, a two-sample t-test or a rank test
/// with its pairwise comparisons can draw.
#[derive(Args, Debug, Clone)]
pub struct ComparisonPlotArgs {
    /// Also draw the multiple comparisons plot of the report to this figure file (.png, .svg or .pdf): the groups
    /// with significance brackets between the compared pairs (one-way and two-way ANOVA, two-sample and paired
    /// t-test, and Kruskal-Wallis, the median test and Friedman with --dunn or --nemenyi, whose groups are drawn as
    /// for the ANOVA), or for a one-sample t-test the significance plot, each column's mark over it and a dashed line at the
    /// hypothesized mean. The graph stays in the project (--save).
    #[arg(long, value_name = "OUT")]
    pub comparison_plot: Option<PathBuf>,
    /// The plot's groups: bar (means), box, violin or scatter (raw points).
    #[arg(long, value_enum, default_value_t = ComparisonPlotTypeArg::Bar)]
    pub plot_type: ComparisonPlotTypeArg,
    /// Error bars of the bar and scatter plots.
    #[arg(long, value_enum, default_value_t = ErrorBarArg::Sd)]
    pub error_bar: ErrorBarArg,
    /// Bracket labels.
    #[arg(long, value_enum, default_value_t = BracketLabelsArg::Asterisks)]
    pub labels: BracketLabelsArg,
    /// Bracket every compared pair, not only those with p below --threshold.
    #[arg(long)]
    pub all_pairs: bool,
    /// The p-value below which a pair counts as significant.
    #[arg(long, default_value_t = 0.05)]
    pub threshold: f64,
    /// Two-way ANOVA: the groups of the plot, the levels of factor a, of factor b, or the cells (with the
    /// interaction).
    #[arg(long, value_enum, default_value_t = ComparisonFactorArg::A)]
    pub factor: ComparisonFactorArg,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum ComparisonFactorArg {
    A,
    B,
    Cells,
}

/// The weights of the descriptive statistics.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum WeightMethodArg {
    /// The columns of --weights hold the weights.
    Direct,
    /// The columns of --weights hold errors; the weight is 1/error².
    Instrumental,
    /// The weight is 1/value, without a weight column.
    Statistical,
}

/// The interpolation rule of the quantiles, by Origin's names (T839).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum QuantileMethodArg {
    /// Empirical distribution with averaging: Origin's default.
    Averaging,
    /// Nearest neighbor.
    Nearest,
    /// Empirical distribution.
    Empirical,
    /// Weighted average, right: the position (n + 1) p.
    Right,
    /// Weighted average, left: the position n p.
    Left,
    /// Tukey hinges: the quartiles; other percentiles use averaging.
    Tukey,
}

impl QuantileMethodArg {
    pub fn of(self) -> argos_core::analysis::QuantileMethod {
        use argos_core::analysis::QuantileMethod as Q;
        match self {
            Self::Averaging => Q::Averaging,
            Self::Nearest => Q::NearestNeighbor,
            Self::Empirical => Q::Empirical,
            Self::Right => Q::WeightedRight,
            Self::Left => Q::WeightedLeft,
            Self::Tukey => Q::Tukey,
        }
    }
}

/// The divisor of the variance of weighted or unweighted data, by Origin's names.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum DivisorArg {
    /// N - 1.
    Df,
    /// N.
    N,
    /// Sum of weights - 1.
    Wdf,
    /// Sum of weights.
    Ws,
    /// Sum of weights - sum of squared weights / sum of weights.
    Wvr,
}

impl DivisorArg {
    pub fn of(self) -> argos_core::analysis::VarianceDivisor {
        use argos_core::analysis::VarianceDivisor as D;
        match self {
            Self::Df => D::Df,
            Self::N => D::N,
            Self::Wdf => D::Wdf,
            Self::Ws => D::Ws,
            Self::Wvr => D::Wvr,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum TTestKindArg {
    /// Each column against --mean.
    OneSample,
    /// Two columns against each other.
    TwoSample,
    /// Two columns, rows paired.
    Paired,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum TailArg {
    /// Differs from (either direction).
    Two,
    /// Larger than.
    Upper,
    /// Smaller than.
    Lower,
}

/// The adjustment of Dunn's p-values for the number of pairs.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum AdjustArg {
    Bonferroni,
    Holm,
    None,
}

/// The pairwise comparisons of the rank tests.
#[derive(Args, Debug, Clone)]
pub struct DunnArgs {
    /// Dunn's test of all pairs of groups (or treatments) after the test.
    #[arg(long)]
    pub dunn: bool,
    /// The adjustment of Dunn's p-values for the number of pairs (default: bonferroni).
    #[arg(long, value_enum, requires = "dunn")]
    pub adjust: Option<AdjustArg>,
    /// Significance level of the pairwise comparisons (default 0.05).
    #[arg(long)]
    pub comparison_alpha: Option<f64>,
}

/// The two-sample tests of `analyze rowttest`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum RowVarianceArg {
    /// Equal variance assumed, and Welch's test.
    Both,
    /// Equal variance assumed.
    Pooled,
    /// Welch's test (equal variance not assumed).
    Welch,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum SignRankKindArg {
    /// Each column against --median.
    OneSample,
    /// Two columns, rows paired.
    Paired,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum FamilyArg {
    Normal,
    Lognormal,
    Exponential,
    Gamma,
    Weibull,
}

/// The families of `analyze distfit`: the five continuous ones of [`FamilyArg`] and the discrete Binomial and Poisson.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum DistfitFamilyArg {
    Normal,
    Lognormal,
    Exponential,
    Gamma,
    Weibull,
    Binomial,
    Poisson,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum PowerTestArg {
    OneSample,
    TwoSample,
    Paired,
    Anova,
    /// One proportion (--mean1) against a hypothesized one (--mean2), normal approximation.
    OneProportion,
    /// Two proportions (--mean1, --mean2), normal approximation.
    TwoProportions,
    /// One variance (--mean1) against a hypothesized one (--mean2), chi-square.
    OneVariance,
    /// Two variances (--mean1, --mean2), Levene and F (--variance-method).
    TwoVariances,
    /// One Poisson rate (--mean1) against a hypothesized one (--mean2), normal approximation.
    OnePoissonRate,
    /// Two Poisson rates (--mean1, --mean2), normal approximation.
    TwoPoissonRates,
}

/// The side of a one-sided power (`analyze power --side`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum PowerSideArg {
    /// The alternative value (one sample) or the first group's (two samples) is the larger one.
    Greater,
    Less,
}

/// The tests of two variances (`analyze power --variance-method`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum VarianceMethodArg {
    Both,
    Levene,
    F,
}

/// The parameter of `analyze estimation-size`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum EstimatedParameterArg {
    /// Mean of a normal population; --value is the standard deviation.
    Mean,
    /// Standard deviation of a normal population.
    Sd,
    /// Variance of a normal population.
    Variance,
    /// Proportion (binomial).
    Proportion,
    /// Poisson rate, with --exposure.
    PoissonRate,
    /// Poisson mean.
    PoissonMean,
}

/// The confidence interval of `analyze estimation-size`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum EstimationSideArg {
    TwoSided,
    LowerBound,
    UpperBound,
}

/// A measure of association of the cross tabulation (the names of Origin's `massocial` tree).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum AssociationArg {
    Phi,
    Cramer,
    Ccoeff,
    Gamma,
    Kendall,
    Somer,
    Lambda,
    Ucoeff,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum RmFactorArg {
    A,
    B,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum RmCellArg {
    /// The levels of B within each level of A.
    BWithinA,
    /// The levels of A within each level of B.
    AWithinB,
    /// Both (the default).
    Both,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum ComparisonArg {
    Tukey,
    Bonferroni,
    Sidak,
    /// Fisher's least significant difference.
    Lsd,
    Scheffe,
    /// Bonferroni-Holm step-down (one-way ANOVA only).
    HolmBonferroni,
    /// Sidak-Holm step-down (one-way ANOVA only).
    HolmSidak,
    /// Dunnett: every group against the control group (see --control); one-way ANOVA, one-way repeated measures
    /// ANOVA, and the two-way repeated measures ANOVA for factors A and B (see --control and --control-b; not with
    /// --between). Checked against Origin's repeated measures table (and scipy for unequal group sizes).
    Dunnett,
    /// No means comparison.
    None,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum SmoothKind {
    /// Savitzky-Golay: a local polynomial fit.
    SavitzkyGolay,
    /// Moving average.
    Average,
    /// Moving average with weights that fall off towards the window ends.
    WeightedAverage,
    /// A percentile of the window (50 is a median filter).
    Percentile,
    /// FFT low-pass filter; `--points` sets the cutoff frequency 1 / (2 dx points), larger values
    /// smooth more (it is not a window length).
    Fft,
    /// Lowess: local straight-line fits weighted by distance; `--span` or `--points` sets the window.
    Lowess,
    /// Loess: like Lowess with local parabolas.
    Loess,
    /// Binomial filter (1 2 1 / 4) applied `--order` times.
    Binomial,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum BoundaryKind {
    None,
    Reflect,
    Repeat,
    Periodic,
    Extrapolate,
}

/// Origin's `reducedup` methods.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum DupKind {
    Mean,
    Median,
    Min,
    Max,
    Sum,
    Sd,
    Se,
    Rms,
}

/// How `reduce-group` makes its groups (Origin's SubGroup Method).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum GroupByKind {
    Points,
    Groups,
    Increment,
    Reference,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum GroupDivideKind {
    Source,
    Binning,
}

/// The X of a group's point (Origin's `xstats`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum MergeXKind {
    Mean,
    Median,
    First,
    Last,
    #[value(name = "x-of-min-y")]
    OfMinY,
    #[value(name = "x-of-max-y")]
    OfMaxY,
    Begin,
    Center,
    End,
}

/// The Y of a group's point (Origin's `ystats`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum MergeYKind {
    Mean,
    Min,
    Max,
    Median,
    First,
    Last,
    Sum,
    Sd,
    Se,
    Rms,
}

/// A number that can also be written as a date or a time. It has its own type so that MCP lists the option as a text,
/// not as a number (the type of an option there comes from the type its parser returns).
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct DateTimeNumber(pub f64);

/// A length of X: a number, or a number with a unit for date-time X.
fn x_length(text: &str) -> Result<DateTimeNumber, String> {
    argos_core::analysis::parse_x_length(text)
        .map(DateTimeNumber)
        .ok_or_else(|| "give a number, or for date-time X a time such as 30min, 1hour or 2days".into())
}

/// A value of X: a number, or a date and time.
fn x_value(text: &str) -> Result<DateTimeNumber, String> {
    argos_core::analysis::parse_x_value(text)
        .map(DateTimeNumber)
        .ok_or_else(|| "give a number, or a date and time such as \"2026-02-28 13:45\"".into())
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum ReduceKind {
    Mean,
    First,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum AxisKind {
    X,
    Y,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum ApodizationKind {
    Boxcar,
    Triangle,
    TriangleSquared,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum MedianEdgeKind {
    Shrink,
    Repeat,
    Reflect,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum NormalizeKind {
    /// Divide by the largest value.
    Max,
    /// Map to the interval 0 to 1.
    Range,
    /// Map to the interval 0 to 100.
    Range100,
    /// Subtract the mean and divide by the standard deviation.
    ZScore,
    Min,
    Mean,
    Median,
    /// Divide by the standard deviation.
    Sd,
    /// Divide by the square root of the sum of squares.
    Norm,
    Mode,
    Sum,
    /// Divide by the number given with --value.
    Divide,
    /// Scale each column so that its --stat matches that of the --ref column (Origin's ref).
    Ref,
    /// Divide by the cell of the --ref column at --row (Origin's cell).
    Cell,
}

/// The statistic `--method ref` matches (Origin's `type`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum RefStatArg {
    Min,
    Max,
    Mean,
    Median,
    Sum,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum MathKind {
    Add,
    Subtract,
    Multiply,
    Divide,
    /// The curve raised to the operand.
    Power,
}

/// Coherence window (Origin's names).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum CoherenceWindowArg {
    Rectangle,
    Welch,
    Triangular,
    Bartlett,
    Hanning,
    Hamming,
    Blackman,
    Gaussian,
    Kaiser,
}

/// FFT filter type (Origin's names).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum FftFilterArg {
    LowPass,
    HighPass,
    BandPass,
    BandBlock,
    Threshold,
    Parabolic,
}

/// Filter response type (Origin's Response Type of the IIR and FIR filters).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum FilterTypeArg {
    LowPass,
    HighPass,
    BandPass,
    BandStop,
}

/// IIR design method (Origin's Method).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum IirMethodArg {
    Butterworth,
    Chebyshev1,
    Chebyshev2,
    Elliptic,
}

/// Unit of the frequency specification.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum FreqUnitArg {
    /// Hz; the sample frequency comes from the X column unless `--fs` is given.
    Hz,
    /// 1 is the Nyquist frequency.
    Normalized,
}

/// FIR design method (Origin's Method).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum FirMethodArg {
    LeastSquares,
    Window,
}

/// FIR window (Origin's list).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum FirWindowArg {
    Bartlett,
    BartlettHanning,
    Blackman,
    BlackmanHarris,
    Bohman,
    Chebyshev,
    FlatTop,
    Gaussian,
    Hamming,
    Hanning,
    Kaiser,
    Nuttall,
    Parzen,
    Rectangle,
    Taylor,
    Triangular,
    Tukey,
}

/// Unit of the FIR magnitude specification.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum MagnitudeUnitArg {
    Db,
    Linear,
}

/// Envelope type (Origin's names).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum EnvelopeArg {
    Upper,
    Lower,
    Both,
}

/// Decimation filter (Origin's names).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum DecimateFilterArg {
    None,
    /// Moving average, a triangle of half width `factor`.
    Ave,
    /// Origin's FIR filter, a triangle of half width `order`.
    Fir,
}

/// Wavelet extension mode (Origin's `ext`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum WaveletExtArg {
    Periodic,
    /// Zero-padded (Origin's `pad0`).
    Pad0,
}

/// Mother wavelet of Continuous Wavelet (Origin's `type`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum CwtWaveletArg {
    Morlet,
    /// Derivative of Gaussian.
    Dgauss,
    Mexhat,
}

/// Wavelet threshold rule of Denoise (Origin's `thrt`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum WaveletThresholdArg {
    Custom,
    Sqtwolog,
}

/// Trace interpolation method (Origin's names).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum TraceMethodArg {
    Linear,
    Spline,
    Bspline,
}

/// What each STFT value is.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum StftOutputArg {
    Amplitude,
    Db,
}

/// Plotting positions of a probability or Q-Q plot.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum ScoresArg {
    Filliben,
    Blom,
    Benard,
    Hazen,
    VanDerWaerden,
    KaplanMeier,
}

/// FFT window (Origin's names).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum FftWindowArg {
    Rectangle,
    Welch,
    Triangular,
    Bartlett,
    Hanning,
    Hamming,
    Blackman,
}

/// Graphs of an FFT result.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum FftGraphArg {
    /// The amplitude above the phase.
    AmplitudePhase,
    /// The power above the phase.
    PowerPhase,
    /// Both parts in one panel.
    RealImaginary,
    Real,
    Imaginary,
    Magnitude,
    Amplitude,
    Phase,
    Power,
    Db,
}

/// FFT window correction.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum FftCorrectionArg {
    None,
    Amplitude,
    Power,
}

/// FFT power normalization: mean square, sum square or time-interval square amplitude.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum FftPowerArg {
    Msa,
    Ssa,
    Tisa,
}

/// The row given for a level crossing between two rows (Origin's `type`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum CrossingRow {
    /// The row whose X is nearest, the smaller X on a tie.
    Any,
    Left,
    Right,
}

/// The second operand of curve math: a number, or a reference column.
#[derive(Args, Debug, Clone)]
pub struct OperandArgs {
    /// A constant operand.
    #[arg(long, allow_hyphen_values = true, conflicts_with = "reference")]
    pub value: Option<f64>,
    /// The Y column of the reference curve (short or long name); its X column is the nearest
    /// X column to its left. By default it is searched in the same sheet.
    #[arg(long = "ref", value_name = "COLUMN")]
    pub reference: Option<String>,
    /// Take the reference from this data file (or project) instead.
    #[arg(long, value_name = "FILE", requires = "reference")]
    pub ref_file: Option<PathBuf>,
    /// The workbook that holds the reference (a project input, or the --ref-file project).
    #[arg(long, requires = "reference")]
    pub ref_book: Option<String>,
    /// The sheet that holds the reference.
    #[arg(long, requires = "reference")]
    pub ref_sheet: Option<String>,
    /// Only the X range that data and reference both cover, at the merged X values of both; the
    /// result goes to a new sheet. Without it every data row gets a value, the reference being
    /// continued as a straight line outside its range.
    #[arg(long, requires = "reference")]
    pub common: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum InterpKind {
    Linear,
    Spline,
    Akima,
    /// Cubic B-spline. With `--smoothing` above 0 it is Origin's smoothing spline; with 0 it is
    /// the interpolating spline, which is not what Origin computes for its default factor 0.
    #[value(name = "bspline")]
    BSpline,
}

/// Origin's Averaged X choices of Average/Merge Multiple Curves, and Argos's `any`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum AverageX {
    /// Same as Source X: curves that share an X column are averaged row by row (otherwise every X
    /// value of every curve, each averaged over the curves that have a point there).
    Same,
    /// Common X Range: evenly spaced X over the range every curve covers.
    Common,
    /// Full X Range (Origin's default): evenly spaced X from the smallest to the largest X, each
    /// curve continued past its ends.
    Full,
    /// Evenly spaced X from the smallest to the largest X, each curve counted only where it has data.
    Any,
    /// Origin's Custom: evenly spaced X from --x-min to --x-max, each curve continued past its ends.
    Custom,
    /// Origin's Follow Curve Trace, for cyclic data: each curve is resampled along its own path and X
    /// and Y are averaged point by point. Neighbouring points with the same X or the same Y are first
    /// replaced by their mean, so a flat start or end is shortened.
    Trace,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum AverageInterp {
    Linear,
    Spline,
    Akima,
    /// Origin's B-Spline.
    #[value(name = "bspline")]
    BSpline,
}

/// Origin's Sort X of the Merge method.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum MergeSortArg {
    None,
    Ascending,
    Descending,
}

/// Append Worksheet: the sheets side by side (column) or one below the other (row).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum AppendByArg {
    Column,
    Row,
}

/// Append Worksheet: what names each sheet in the result.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum AppendIdentifierArg {
    None,
    Range,
    Book,
    Sheet,
    Index,
    Label,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum PeakKind {
    Both,
    Positive,
    Negative,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum PeakMethodKind {
    LocalMax,
    Window,
    FirstDerivative,
    SecondDerivative,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum PeakBaselineKind {
    None,
    EndPoints,
    Minima,
    Anchors,
    /// Origin's User Defined baseline: anchor points found by the 2nd derivative (at most
    /// --baseline-points of them, 8 when not given), joined by straight lines.
    SecondDerivative,
    /// Origin's Constant baseline at the minimum (its default), maximum, mean or median of the data.
    Minimum,
    Maximum,
    Mean,
    Median,
    /// Origin's Asymmetric Least Squares Smoothing (--als-asymmetric, --als-threshold,
    /// --als-smoothing, --als-iterations).
    Als,
    /// Origin's End Points Weighted: lines through the data points of both end stretches that lie
    /// on their smoothed curve (--end-points, 12 % by default).
    EndPointsWeighted,
    /// Origin's Straight Line, A + B x: --intercept and --slope, each by default the one of the line
    /// through the first and last point.
    StraightLine,
    /// Origin's Min&Max, for finding and integrating peaks: the minimum of the data for positive
    /// peaks, the maximum for negative ones.
    MinMax,
    /// Origin's XPS baseline by Shirley's method (--final-height, --xps-rows or --xps-energies,
    /// --xps-start, --xps-snap).
    Shirley,
    /// Origin's XPS baseline by Tougaard's method (as shirley, and --tougaard-parameter).
    Tougaard,
}

/// The options of `analyze peaks` for the straight-line, shirley and tougaard baselines.
#[derive(Args, Clone, Debug)]
pub struct PeakBaselineArgs {
    /// Straight-line baseline: A (Intercept).
    #[arg(long, allow_negative_numbers = true)]
    pub intercept: Option<f64>,
    /// Straight-line baseline: B (Slope).
    #[arg(long, allow_negative_numbers = true)]
    pub slope: Option<f64>,
    /// Shirley and Tougaard: Final Height, the Y value of the end where the baseline starts
    /// (default: that data point's).
    #[arg(long, allow_negative_numbers = true)]
    pub final_height: Option<f64>,
    /// Tougaard: the Adjustable Parameter, the scattering factor k, instead of the Final Height.
    #[arg(long, allow_negative_numbers = true, conflicts_with = "final_height")]
    pub tougaard_parameter: Option<f64>,
    /// Shirley and Tougaard: computation range by worksheet rows, written ROW1:ROW2 (either may be
    /// left out).
    #[arg(long, value_name = "ROW1:ROW2", conflicts_with = "xps_energies")]
    pub xps_rows: Option<String>,
    /// Shirley and Tougaard: computation range by X values, written X1:X2 (one left out is the
    /// X of the first or the last row).
    #[arg(long, value_name = "X1:X2", allow_hyphen_values = true)]
    pub xps_energies: Option<String>,
    /// Shirley and Tougaard: the end where the baseline starts, which is the high kinetic energy
    /// (low binding energy) end.
    #[arg(long, value_enum, default_value_t = XpsStartKind::Auto)]
    pub xps_start: XpsStartKind,
    /// Shirley and Tougaard: add the Final Height, so that the baseline lies under the data. By
    /// default true for the peak goals and false with --baseline-goal, as Origin writes it.
    #[arg(long)]
    pub xps_snap: Option<bool>,
}

/// Which end of an XPS spectrum the baseline starts from (at 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum XpsStartKind {
    /// The end with the lower Y value.
    Auto,
    /// The low X end: X is a binding energy.
    LowX,
    /// The high X end: X is a kinetic energy.
    HighX,
}

/// Origin's Peak Analyzer goals that only make the baseline (analysis-tools 11.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum BaselineGoalKind {
    Create,
    Subtract,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum PeakLimitKind {
    Baseline,
    HalfHeight,
    /// Origin's Width by Anchor Points: the baseline anchor points on both sides of the peak.
    AnchorPoints,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum PeakFitBaselineKind {
    Constant,
    Linear,
}

/// The estimates and definitions of `argos analyze capability`.
#[derive(Args, Debug)]
pub struct CapabilityArgs {
    /// How many neighbours a moving range spans (2 to 25).
    #[arg(long, default_value_t = 2)]
    pub moving_range: usize,
    /// Between/within analysis: Cp and Cpk use the deviation between and within the subgroups together. The value is how
    /// the deviation of the subgroup means is estimated: ranges (mean moving range), median (median moving range) or
    /// mssd (mean squared successive difference).
    #[arg(long, value_name = "METHOD")]
    pub between: Option<String>,
    /// Leave out the unbiasing constant of the pooled, sbar and mssd within deviations.
    #[arg(long)]
    pub raw_within: bool,
    /// Divide the overall deviation by its unbiasing constant c4.
    #[arg(long)]
    pub unbias_overall: bool,
    /// The number of sigmas of the tolerance: Cp = (USL - LSL) / (tolerance x sigma).
    #[arg(long, default_value_t = 6.0)]
    pub tolerance: f64,
    /// A known process mean in place of the mean of the values (normal model).
    #[arg(long, allow_negative_numbers = true)]
    pub mean: Option<f64>,
    /// A known within deviation in place of the estimate (normal model; the intervals of Cp and Cpk are then empty).
    #[arg(long)]
    pub sigma: Option<f64>,
    /// Lognormal and Weibull: zscore (the normal points of the shares beyond the limits) or iso (the 0.135, 50 and
    /// 99.865 percentiles).
    #[arg(long, value_name = "METHOD", default_value = "zscore")]
    pub nonnormal: String,
    /// Box-Cox: use the estimated lambda as it is, not rounded to a multiple of 0.5.
    #[arg(long)]
    pub exact_lambda: bool,
}

// The options of `analyze pivot`, boxed so that they do not make every command larger.
#[derive(clap::Args, Debug)]
pub struct PivotArgs {
    #[command(flatten)]
    pub target: TargetArgs,
    /// The row source columns, comma-separated short or long names.
    #[arg(long, value_delimiter = ',', required = true)]
    pub row: Vec<String>,
    /// The column source column.
    #[arg(long)]
    pub column: String,
    /// The data column to summarize (not used by count).
    #[arg(long)]
    pub data: Option<String>,
    /// count, sum, mean, min or max.
    #[arg(long, default_value = "count", value_parser = ["count", "sum", "mean", "min", "max"])]
    pub method: String,
    /// Add a Row Total column.
    #[arg(long)]
    pub row_totals: bool,
    /// Add a Column Total row.
    #[arg(long)]
    pub column_totals: bool,
    /// Order of the rows: label, label-desc, total, total-desc or none.
    #[arg(long, default_value = "total-desc", value_parser = ["label", "label-desc", "total", "total-desc", "none"])]
    pub sort_rows: String,
    /// Order of the columns: label, label-desc, total, total-desc or none.
    #[arg(long, default_value = "label", value_parser = ["label", "label-desc", "total", "total-desc", "none"])]
    pub sort_columns: String,
    /// Normalize each column by its total: none, fraction or percent.
    #[arg(long, default_value = "none", value_parser = ["none", "fraction", "percent"])]
    pub normalize: String,
    /// Leave empty combinations missing instead of 0.
    #[arg(long)]
    pub no_zeros: bool,
    /// Where the column labels go: comments, long (Long Name), append (after the data column's Long Name) or
    /// param (a user parameter row).
    #[arg(long, default_value = "comments", value_parser = ["comments", "long", "append", "param"])]
    pub info: String,
    /// With --info param, the name of the parameter row: L, G, C or U (the column source's Long Name, Short
    /// Name, Comments or Units) or a name of your own (default: the column source's name).
    #[arg(long)]
    pub param_from: Option<String>,
    /// Combine the smaller categories into one: none, column or row.
    #[arg(long, default_value = "none", value_parser = ["none", "column", "row"])]
    pub combine: String,
    /// What is small: percent (of the grand total), ref-percent (of the reference row or column), top (not
    /// among the top N totals) or ref-top (not among the top N in the reference). Default: percent.
    #[arg(long, value_parser = ["percent", "ref-percent", "top", "ref-top"])]
    pub mode: Option<String>,
    /// The percent, or N, of --combine.
    #[arg(long, allow_hyphen_values = true)]
    pub threshold: Option<f64>,
    /// With --mode ref-percent or ref-top, the label of the reference row (combining columns) or column
    /// (combining rows).
    #[arg(long, allow_hyphen_values = true)]
    pub reference: Option<String>,
    /// The label of the combined column or row. Default: Others.
    #[arg(long)]
    pub label: Option<String>,
    /// Row categories the table must have, separated by |, for example "2001|2002" (several row sources
    /// joined by _).
    #[arg(long, allow_hyphen_values = true)]
    pub extra_rows: Option<String>,
    /// Column categories the table must have, separated by |, for example "Bikes|Hats".
    #[arg(long, allow_hyphen_values = true)]
    pub extra_columns: Option<String>,
}

/// The options of `analyze controlchart`.
#[derive(Debug, Clone, clap::Args)]
pub struct ControlChartArgs {
    /// xbar-r, xbar-s, xbar, r, s, i-mr, i, mr, p, laney-p, np, u, laney-u, c, ma, ewma or cusum.
    #[arg(long, default_value = "xbar-r")]
    pub chart: String,
    /// Values per subgroup; for p, laney-p, np, u and laney-u the size of each subgroup.
    #[arg(long, default_value_t = 1)]
    pub subgroup: usize,
    /// The last --y column holds the subgroups: IDs of measurements (consecutive rows with the same ID form a
    /// subgroup), or the subgroup sizes of an attribute chart.
    #[arg(long)]
    pub subgroup_column: bool,
    /// Historical mean, proportion, rate or count.
    #[arg(long, allow_negative_numbers = true)]
    pub mean: Option<f64>,
    /// Historical standard deviation of the measurements.
    #[arg(long, allow_negative_numbers = true)]
    pub sigma: Option<f64>,
    /// The standard deviation: auto, rbar, sbar or pooled (subgroups); mr, median-mr or mssd (single values).
    #[arg(long, default_value = "auto")]
    pub method: String,
    /// No unbiasing constant c4 in the pooled and S bar deviations.
    #[arg(long)]
    pub raw: bool,
    /// Values in a moving range.
    #[arg(long, default_value_t = 2)]
    pub mr_length: usize,
    /// Points in a moving average (ma).
    #[arg(long, default_value_t = 3)]
    pub average_length: usize,
    /// Weight of the newest point (ewma).
    #[arg(long, allow_negative_numbers = true, default_value_t = 0.2)]
    pub weight: f64,
    /// Target of a CUSUM chart (default: the mean of the data).
    #[arg(long, allow_negative_numbers = true)]
    pub target: Option<f64>,
    /// CUSUM decision interval in standard deviations of a subgroup mean.
    #[arg(long, allow_negative_numbers = true, default_value_t = 4.0)]
    pub h: f64,
    /// CUSUM slack in the same unit.
    #[arg(long, allow_negative_numbers = true, default_value_t = 0.5)]
    pub slack: f64,
    /// CUSUM fast initial response in the same unit.
    #[arg(long, allow_negative_numbers = true)]
    pub fir: Option<f64>,
    /// Restart a CUSUM after a point beyond its limit.
    #[arg(long)]
    pub reset: bool,
    /// Tests for special causes: all, none or numbers with their K, such as "1,2,6=4". 1 beyond K sigma (K also sets
    /// the limits); 2 K in a row on one side; 3 K rising or falling; 4 K alternating; 5 K of K+1 beyond 2 sigma; 6 K of
    /// K+1 beyond 1 sigma; 7 K within 1 sigma; 8 K beyond 1 sigma. Ranges and counts have tests 1 to 4, time-weighted
    /// charts test 1.
    #[arg(long, default_value = "1")]
    pub tests: String,
}

#[derive(Subcommand, Debug)]
pub enum AnalyzeTool {
    /// Charge of each sweep of a cyclic voltammogram (X potential, Y current): the sweeps between turns
    /// of the potential, anodic and cathodic, each with integral I dE / scan rate, and the totals.
    CvCharge(tool::CvCharge),
    /// Area under each curve, with peak position, height and width; adds the running integral.
    Integrate(tool::Integrate),
    /// Subtract a reference curve (a blank scan, a background) from each curve. The reference
    /// is interpolated linearly onto the X values of the data.
    SubtractRef(tool::SubtractRef),
    /// Combine each curve with a constant or a reference curve: add, subtract, multiply,
    /// divide or raise to a power (Origin's Simple Math).
    Math(tool::Math),
    /// Combine each column with a constant or another column row by row, without X values
    /// (Origin's Simple Column Math): rows past the end of the operand column count as 0. The
    /// results go into new columns beside the input.
    ColumnMath(tool::ColumnMath),
    /// Convolve each column with a response column (Origin's Signal Processing > Convolution):
    /// the full linear convolution, or circular; X steps of the input's X spacing unless
    /// --interval is given. The results go to a new sheet.
    Convolution(tool::Convolution),
    /// Deconvolve each column by a response column (Origin's Signal Processing > Deconvolution):
    /// the inverse of the convolution, done with the FFT, as many values as the column; X steps of
    /// the input's X spacing unless --interval is given. The results go to a new sheet.
    Deconvolution(tool::Deconvolution),
    /// The short-time Fourier transform of each column (Origin's Signal Processing > STFT): the
    /// spectrum of overlapping windowed segments, in dB by default, a frequency column and one column
    /// per segment in a new sheet. With --matrix also a matrix book and its heat map.
    Stft(tool::Stft),
    /// Correlate each column with another column (Origin's Signal Processing > Correlation):
    /// lags -(N-1) to N-1, or 0 to N-1 when circular. The results go to a new sheet.
    SignalCorrelation(tool::SignalCorrelation),
    /// The FFT of each column (Origin's Signal Processing > FFT > FFT): frequency, real,
    /// imaginary, magnitude, amplitude, phase (degrees), power and dB in a new sheet.
    Fft(tool::Fft),
    /// The inverse FFT of each column as the real part of a spectrum (Origin's Signal Processing >
    /// FFT > IFFT): time, real, imaginary, amplitude and phase in a new sheet.
    Ifft(tool::Ifft),
    /// Filter each column in the frequency domain (Origin's Signal Processing > FFT Filters), the
    /// result beside it. Frequencies left out take Origin's automatic values.
    FftFilter(tool::FftFilter),
    /// Design an IIR filter and apply it (Origin's Signal Processing > IIR Filter, OriginPro), the
    /// result beside each column. Frequencies left out take Argos's defaults (cutoffs at a quarter of the Nyquist
    /// frequency, not measured). `--minimum` takes the order from the pass and stop frequencies and the ripple and
    /// attenuation; left out, a low pass has them at 0.2 and 0.4 of the Nyquist frequency. `--sos`, `--zpk`,
    /// `--state-space` and `--coefficients` write the designed filter to sheets of its own (kept with `--save`).
    #[command(alias = "iir")]
    IirFilter(tool::IirFilter),
    /// Apply an IIR filter that stands in columns (Origin's dfilterapply, OriginPro), the result beside each column:
    /// an SOS matrix as `iir-filter --sos` writes it, or with `--coefficients` a numerator and a denominator.
    #[command(alias = "dfilterapply")]
    IirApply(tool::IirApply),
    /// Design an FIR filter and apply it (Origin 2027's FIR Filter app), the result beside each column,
    /// aligned with the input. The Window method takes `--cutoff` (or the pass and stop frequencies
    /// with `--minimum`), Least Squares the pass and stop frequencies.
    #[command(alias = "fir")]
    FirFilter(tool::FirFilter),
    /// The upper and/or lower envelope of each column (Origin's Signal Processing > Envelope): the
    /// natural cubic spline through the extreme points, each envelope with its X in a new sheet.
    Envelope(tool::Envelope),
    /// The magnitude-squared coherence of each column with a second one (Origin's Signal
    /// Processing > Coherence): frequency and coherence in a new sheet.
    Coherence(tool::Coherence),
    /// Keep every n-th point of each column (Origin's Signal Processing > Decimation), with its X,
    /// in a new sheet. A factor of 3 or more needs ten times as many points as the factor.
    Decimate(tool::Decimate),
    /// One level of the discrete wavelet transform of each column (Origin's Signal Processing >
    /// Wavelet > Decompose, `dwt`): approximation and detail coefficients in a new sheet.
    WaveletDecompose(tool::WaveletDecompose),
    /// Several levels of the discrete wavelet transform (Origin's Wavelet > Multi-Scale DWT, `mdwt`): the approximation
    /// of the last level and the details, coarsest first, in a new sheet.
    #[command(name = "wavelet-mdwt")]
    WaveletMultiScale(tool::WaveletMultiScale),
    /// Rebuild a signal from approximation coefficients (the column) and detail coefficients
    /// (Origin's Wavelet > Reconstruction, `idwt`).
    WaveletReconstruct(tool::WaveletReconstruct),
    /// Continuous wavelet transform (Origin's Wavelet > Continuous Wavelet, `cwt`): one column of
    /// coefficients per scale in a new sheet CWTResults1.
    #[command(name = "cwt")]
    ContinuousWavelet(tool::ContinuousWavelet),
    /// Wavelet denoising (Origin's Wavelet > Denoise, `wtdenoise`): hard threshold of the detail
    /// coefficients of levels 1 to LEVEL, X and the denoised Y in a new sheet.
    WaveletDenoise(tool::WaveletDenoise),
    /// Wavelet smoothing (Origin's Wavelet > Smooth, `wtsmooth`): the last CUTOFF percent of the
    /// detail coefficients are dropped; X and the smoothed Y in a new sheet.
    WaveletSmooth(tool::WaveletSmooth),
    /// Resample each curve at evenly spaced points along its path (Origin's Mathematics > Trace
    /// Interpolation), for curves whose X is not monotonic such as a CV loop. The results, with
    /// their own X, go to a new sheet.
    TraceInterp(tool::TraceInterp),
    /// The Hilbert transform of each column (Origin's Signal Processing > Hilbert Transform), in a
    /// new column beside it.
    Hilbert(tool::Hilbert),
    /// Where each curve crosses a level (Origin's levelcrossing): the crossing X values in a column
    /// CrossingX<n> beside the curve, as Origin; --details adds the direction, row and Y.
    LevelCrossing(tool::LevelCrossing),
    /// Derivative of each curve with respect to its X column.
    Differentiate(tool::Differentiate),
    /// Smooth each curve.
    Smooth(tool::Smooth),
    /// Normalize each curve.
    Normalize(tool::Normalize),
    /// Subtract a baseline from each curve (default: its smallest value).
    Baseline(tool::Baseline),
    /// Interpolate each curve onto equally spaced X values; each result is a column at the end of the
    /// sheet, its X grid kept as the column's sampling interval (as Origin's interp1xy).
    Interpolate(tool::Interpolate),
    /// Average or merge the chosen curves (Origin's Average/Merge Multiple Curves): the mean curve, or
    /// with --merge all points joined into one curve, goes to a new sheet. When averaging on X, curves with the same X values are averaged row by row; otherwise each curve's X must rise or
    /// fall all the way (use --rows for one sweep of a cyclic voltammogram).
    Average(tool::Average),
    /// Find where two curves meet; X and Y of each point go to a new sheet. Needs exactly two curves.
    Intersect(tool::Intersect),
    /// The area enclosed by each curve taken as a closed polygon (last point joined to the first):
    /// area, signed area, centroid, perimeter and whether it crosses itself.
    PolygonArea(tool::PolygonArea),
    /// XYZ Trace Interpolation (Origin's interpxyz): three columns, named with --y X,Y,Z (or the sheet's
    /// own), resampled at evenly spaced points along the path through them in space. The three result
    /// columns go to the end of the sheet.
    XyzTraceInterp(tool::XyzTraceInterp),
    /// The area of the surface through scattered X, Y, Z points (Delaunay triangulation of X and Y, sum of the 3D
    /// triangle areas; rows with the same X and Y are merged with the mean Z). Name the three columns with --y X,Y,Z
    /// in this order (default: the sheet's first Z column with its Y and X). One row: area, projected area, points,
    /// triangles, merged and skipped rows.
    XyzArea(tool::XyzArea),
    /// Interpolate Z from XY (Origin's interp2): the Z of the surface through scattered X, Y, Z points at the places
    /// (X, Y) of two more columns. Name the five columns with --y X,Y,Z,XN,YN. The result is one column at the end
    /// of the sheet, one row per place; a place without a value (missing X or Y) gives an empty cell.
    InterpolateZ(tool::InterpolateZ),
    /// Subtract the straight line through two points from each curve. The points are X values;
    /// their Y values are read from the curve (straight lines between data points) unless
    /// --y1 / --y2 give them.
    SubtractLine(tool::SubtractLine),
    /// Reduce Duplicate X Data: points whose X values are within the tolerance of their neighbour
    /// become one point; the result goes to a new sheet.
    ReduceDup(tool::ReduceDup),
    /// Reduce to Evenly Spaced X as Origin's reduce_ex: every N points (--every, 5 by default),
    /// or intervals of X (--step, --intervals or --frequency); the result goes to a new sheet.
    ReduceX(tool::ReduceX),
    /// Reduce by Group as Origin's reducexy: divide the points into groups and merge each group into one point. The
    /// result goes to new columns at the end of the sheet.
    ReduceGroup(tool::ReduceGroup),
    /// Translate each curve in X (a new sheet) or in Y (a new column): by --by, or so that the
    /// point at X = --at lands on --to.
    Translate(tool::Translate),
    /// Running median of each curve (Origin's percentile filter at 50 %).
    MedianFilter(tool::MedianFilter),
    /// Fourier self-deconvolution: narrows the bands of each curve K times so that overlapping peaks
    /// separate (Argos's own; X evenly spaced). The result goes beside the curve.
    Fsd(tool::Fsd),
    /// Find the peaks of each curve; positions and heights go to a new sheet.
    Peaks(tool::Peaks),
    /// Descriptive statistics of each column. By default N, missing, mean, SD, SEM, sum, minimum, quartiles
    /// and maximum; --all adds IQR, variance, skewness, kurtosis, CV and the confidence limits of the mean, --add
    /// any other quantity (mode, geometric mean, sums of squares, ...).
    Stats(tool::Stats),
    /// t-test: each column against a hypothesized mean (one-sample), two columns against each other
    /// (two-sample, equal variances unless --unequal) or two columns as pairs. The result goes to a
    /// new sheet; the columns are chosen with --y.
    Ttest(tool::Ttest),
    /// Test of variance: each column against a hypothesized variance (chi-square, --variance) or two columns
    /// as a ratio of variances (F test, --ratio, first over second). Two --y columns, or --ratio, make the
    /// two-sample test. --levels (percent, comma-separated) adds the confidence intervals.
    Vartest(tool::Vartest),
    /// Test of a proportion from counts (Origin's Summarized input): --successes and --size once for the
    /// one-sample test against --proportion, twice (or comma-separated) for the two-sample test of the
    /// difference against --difference. The data file only names the workbook that receives the result sheet.
    /// Or from raw outcomes (T26): with --success-value the outcomes are counted in the --y column(s) of the
    /// data file (add --indexed for GROUP,OUTCOME); with typed counts the data file only names the workbook.
    Proptest(tool::Proptest),
    /// Poisson rate test from counts (Origin 2026b, Summarized input; T267): --total and --size once for
    /// the one-sample test against --rate, twice (or comma-separated) for the two-sample test of the
    /// difference of the rates against --difference. The data file only names the workbook that receives
    /// the result sheet.
    Poissontest(tool::Poissontest),
    /// One-way ANOVA: every chosen column is a group, or with --indexed --y FACTOR,DATA names a column of levels (text or
    /// numbers) and one of data. The result (group statistics, ANOVA table, means comparison of all pairs) goes to a new
    /// sheet. With --unequal it is Welch's test with the Games-Howell comparison.
    Anova(tool::Anova),
    /// Power or sample size of a t test, the one-way ANOVA, or a proportion, variance or Poisson rate test (Origin's Power
    /// and Sample Size tools). Needs no data file: give --sizes to get the power of those sample sizes, or --powers to get the smallest sample
    /// sizes (per group for two samples and the ANOVA) that reach those powers.
    Power(tool::Power),
    /// Sample size for estimation (Origin's Sample Size for Estimation): the smallest sample whose confidence interval has
    /// a margin of error of --margins, or the margins of error of --sizes. Needs no data file.
    EstimationSize(tool::EstimationSize),
    /// Acceptance sampling by attributes (T369): the single sampling plan with the smallest sample that
    /// meets both risks at the AQL and LTPD, or a plan given with --n and --c, with its OC curve; with --lot
    /// also AOQ, AOQL and ATI. Needs no data file. Fractions defective are given as fractions (0.01 is 1 %).
    Acceptance(tool::Acceptance),
    /// Two-way ANOVA. Indexed data (default): --y FACTOR_A,FACTOR_B,DATA names three columns, the first two
    /// holding the levels (text or numbers) of each row. With --raw every --y column is one cell of the
    /// design and --levels-a / --levels-b give its levels. Sums of squares are Origin's (type III for
    /// unequal cell sizes). The tables go to a new sheet.
    Anova2(tool::Anova2),
    /// Three-way ANOVA of indexed data: --y FACTOR_A,FACTOR_B,FACTOR_C,DATA names four columns, the first
    /// three holding the levels (text or numbers) of each row. Type III sums of squares as Origin's. The
    /// tables (descriptive statistics, ANOVA, means comparisons of A, B, C and A*B, optional Levene and power)
    /// go to a new sheet.
    Anova3(tool::Anova3),
    /// Repeated measures ANOVA of indexed data. One-way: --y FACTOR,DATA,SUBJECT. With --two-way:
    /// --y FACTOR_A,FACTOR_B,DATA,SUBJECT, with --between a|b when one factor is not repeated (mixed design).
    /// Every subject needs one number in every cell of the repeated factors. Within-subjects table with the
    /// Greenhouse-Geisser, Huynh-Feldt and lower-bound corrections, Mauchly's test, multivariate tests, the
    /// between-subjects rows, descriptive statistics and means comparisons go to a new sheet.
    Rmanova(tool::Rmanova),
    /// Partial correlation coefficients (Pearson) of the --y columns, controlling for the --control columns.
    /// A table of pairs and the matrices go to a new sheet.
    PartialCorr(tool::PartialCorr),
    /// Mann-Whitney test of two columns (two independent samples). The alternative is about the first
    /// column.
    Mannwhitney(tool::Mannwhitney),
    /// Wilcoxon signed rank test: each column against a hypothesized median (one-sample), or two columns
    /// as pairs.
    Signrank(tool::Signrank),
    /// Statistics on Rows: per worksheet row the mean and standard deviation (and optionally the standard
    /// error, minimum, maximum, count and sum) across the chosen columns, as new columns behind the last one.
    Rowstats(tool::Rowstats),
    /// t-tests on rows: every worksheet row is one test of its numbers in the columns of --y (first group)
    /// against those in --second, as new columns at the end of the sheet. Two-sample with and without the
    /// assumption of equal variance, or --paired (k-th column against k-th column). Significant is 1 for p < 0.05.
    Rowttest(tool::Rowttest),
    /// Grubbs test for one outlier in each chosen column (the value farthest from the mean).
    Grubbs(tool::Grubbs),
    /// Dixon's Q test for one outlier in each chosen column of 3 to 10 numbers; the level is 0.1, 0.05 or 0.01.
    Dixon(tool::Dixon),
    /// Paired sign test of two columns. The alternative is about the first column.
    Sign(tool::Sign),
    /// Two-sample Kolmogorov-Smirnov test of two columns. The alternative is about the first column
    /// ("upper": its distribution function lies above the second one's).
    Ks2(tool::Ks2),
    /// Median test (Mood's): every chosen column is a group, or with --indexed --y FACTOR,DATA names a column of
    /// groups (text or numbers) and the data.
    Mediantest(tool::Mediantest),
    /// Friedman ANOVA: every chosen column is a treatment, every row a block (no missing numbers), or with --indexed
    /// --y FACTOR,DATA,SUBJECT names the treatment, data and subject (block) columns of a balanced design.
    Friedman(tool::Friedman),
    /// Kruskal-Wallis test: every chosen column is a group, or with --indexed --y FACTOR,DATA names a column of
    /// groups (text or numbers) and the data.
    Kruskal(tool::Kruskal),
    /// Correlation coefficients (Pearson unless --no-pearson, optionally Spearman and Kendall) with p-values
    /// for every pair of the chosen columns, as a table of pairs and as matrices on a new sheet.
    Corr(tool::Corr),
    /// Frequency counts (the numbers of a histogram) of each column, and a graph with a column plot
    /// of the counts. Without --bin-size and --bins the bin size and range are chosen automatically.
    Histogram(tool::Histogram),
    /// Cross tabulation of two categorical columns (--y ROW_VARIABLE,COLUMN_VARIABLE[,FREQUENCY]; text or
    /// numbers; an optional third column of numbers weights each row, rounded, as Origin's frequency column):
    /// counts with row, column and total percentages, expected counts, residuals, Pearson and likelihood
    /// ratio chi-square, linear association (numbers) and, for a 2 x 2 table, Continuity Correction, Fisher's
    /// exact test, odds ratio and relative risks; kappa and Bowker's test when rows and columns have the same
    /// levels. Blank and masked cells are the level "--"; a row range is ignored (as in Origin). The tables
    /// go to a new sheet.
    Crosstab(tool::Crosstab),
    /// Discrete frequency (Origin's discfreqs): how often each distinct value of each column occurs, text or
    /// numbers; empty and missing cells count as values of their own. Writes Data and Count, and with the
    /// options the relative and cumulative frequency, to a new sheet.
    Discfreq(tool::Discfreq),
    /// 2D frequency counts and binning (Origin's twoDBinning): the points of one Y column against its X
    /// column, or of two columns (--y X --y Y), counted in a grid of X and Y bins; one row per X bin and
    /// one column per Y bin go to a new sheet. Each axis takes a bin size or a number of bins, and a
    /// range; what is left out is chosen from the data as Origin does.
    #[command(name = "bin2d")]
    Bin2d(tool::Bin2d),
    /// Normality tests (Shapiro-Wilk, Kolmogorov-Smirnov, Lilliefors, Anderson-Darling, D'Agostino-Pearson)
    /// of each column; the result goes to a new sheet.
    Normality(tool::Normality),
    /// Stem-and-leaf display of each column (Origin 2026's Stem and Leaf Plot app, T279): a new sheet with
    /// one line per stem (Data, Count, Stem, Leaf); the leaf unit is in the notes.
    Stemleaf(tool::Stemleaf),
    /// Fit normal, lognormal, exponential, gamma and Weibull distributions to each column, as Origin's
    /// Distribution Fit: parameters with 95 % limits, the K-S, K-S modified and Anderson-Darling tests with their
    /// decision at 5 %, and Argos's own log-likelihood, AIC and BIC. Refuses the run when a family cannot take the
    /// data (use --family to leave it out).
    Distfit(tool::Distfit),
    /// Probability plot: the data against the plotting position in percent on a probability axis, with the
    /// fitted distribution function; makes a graph.
    Probplot(tool::Probplot),
    /// Q-Q plot: the quantiles of a distribution against the ordered data, with the least-squares line; makes
    /// a graph.
    Qqplot(tool::Qqplot),
    /// Discriminant analysis: --y VARIABLE[,VARIABLE..],GROUP (the group column last); canonical analysis,
    /// classification of every row with its posterior probabilities, the error rate and a canonical score plot.
    Discriminant(tool::Discriminant),
    /// Principal component analysis of the --y columns (the variables): eigenvalues, percent of variance,
    /// loadings and scores; makes a scree plot, a loading plot and a biplot as graphs.
    Pca(tool::Pca),
    /// ROC curve: the --y columns are the test variables followed, last, by the state column. Area under the
    /// curve with standard error and confidence interval (as Origin's), the curve and the best cut-off; makes a graph.
    Roc(tool::Roc),
    /// Manhattan plot: the --y columns are the group (chromosome), the position and the p-value; each group's
    /// positions laid end to end, -log10 p per point, a graph with a significance line.
    Manhattan(tool::Manhattan),
    /// Two-level factorial design: a full or 2^(k-p) fractional design (coded levels, run and standard order) in a
    /// new sheet; the --y column only says which book the sheet goes to.
    FactorialDesign(tool::FactorialDesign),
    /// Monte Carlo simulation: --input NAME=DIST(...) (repeat; normal, uniform, lognormal, triangular, constant) are
    /// drawn --samples times and --formula is computed from them; draws, summary, capability against --lsl/--usl and
    /// rank-correlation sensitivity go to a new sheet; --y only says which book.
    MonteCarlo(tool::MonteCarlo),
    /// Mixture design: a simplex lattice {q, m} or simplex centroid design (optionally with axial check blends and
    /// the overall centroid) for one or more totals and lower bounds, in a new sheet; --y only says which book.
    MixtureDesign(tool::MixtureDesign),
    /// Factorial effects: --y FACTOR[,FACTOR..],RESPONSE; effects of the main factors and two-factor interactions,
    /// t tests when there is an error estimate, Lenth's margin otherwise, with an effects graph.
    FactorialEffects(tool::FactorialEffects),
    /// Split-plot design: hard-to-change whole-plot factors set once per whole plot, subplot factors inside, in a new
    /// sheet; the --y column only says which book the sheet goes to.
    SplitPlotDesign(tool::SplitPlotDesign),
    /// Split-plot effects: --y PLOT,FACTOR[,FACTOR..],RESPONSE (whole-plot factors first); whole-plot terms tested
    /// against the whole-plot error, the others against the subplot error.
    SplitPlotEffects(tool::SplitPlotEffects),
    /// Random forest: --y PREDICTOR[,PREDICTOR..],RESPONSE; a seeded forest of CART trees, out-of-bag error,
    /// predictor importance, out-of-bag predictions (and a confusion matrix for classes).
    Randomforest(tool::Randomforest),
    /// ARIMA forecast: ARIMA(p, d, q) of each --y column by conditional least squares, forecasts with confidence
    /// bands, with a graph.
    Arima(tool::Arima),
    /// Exponential smoothing forecast: simple, Holt or Holt-Winters smoothing of each --y column with fitted or
    /// given constants, and forecasts after the last value, with a graph.
    Forecast(tool::Forecast),
    /// Trend analysis: a line, a parabola, exponential growth or a logistic curve through each --y column over its rows
    /// (t = 1, 2, ...), with MAPE, MAD and MSD, forecasts and a graph.
    TrendAnalysis(tool::TrendAnalysis),
    /// Moving average smoothing of each --y column, with MAPE, MAD and MSD of the values against the mean of those
    /// before them, forecasts with limits and a graph.
    MovingAverage(tool::MovingAverage),
    /// Stationarity tests: the augmented Dickey-Fuller statistic (MacKinnon asymptotic critical values) and the KPSS
    /// statistic with its table probability, for each --y column; with --pp, also the Phillips-Perron statistic.
    Stationarity(tool::Stationarity),
    /// Seasonal decomposition of each --y column, additive or multiplicative: a straight trend line, the median index
    /// of each season and the residual, with MAPE, MAD and MSD, forecasts and graphs (as Origin's app).
    Decompose(tool::Decompose),
    /// Autocorrelation: ACF (Bartlett bounds), PACF and Ljung-Box Q per lag of each --y column, with ACF and PACF
    /// graphs.
    Acf(tool::Acf),
    /// Distribution overview of right-censored life data: --y TIME,CENSOR; a Weibull, lognormal, exponential or
    /// normal maximum likelihood fit, and the probability, density, survival and hazard graphs.
    Lifedist(tool::Lifedist),
    /// Stability study (ICH Q1E): --y TIME,RESPONSE[,BATCH]; per-batch lines, poolability tests and the shelf life
    /// where a confidence bound of the mean meets a specification limit, with a graph. A TIME column of dates counts
    /// days from each batch's first date; other times count from 0.
    Stability(tool::Stability),
    /// qPCR relative quantification: --y GROUP,TARGET_CT,REFERENCE_CT[,REFERENCE_CT..]; dCt, ddCt against the
    /// control group and the Livak (2^-ddCt) or Pfaffl expression ratio with a Welch interval and test, and a graph.
    /// Several reference genes are combined as their geometric mean (the mean of their Ct).
    Qpcr(tool::Qpcr),
    /// qPCR standard curve: --y QUANTITY,CT of a dilution series; slope, R^2, amplification factor and efficiency.
    QpcrCurve(tool::QpcrCurve),
    /// Western blot quantification: --y GROUP,TARGET_BAND,LOADING_BAND; per lane target / loading control (after
    /// the background), fold change against the control group's mean, per group mean, SD, SEM, interval and a Welch
    /// test against the control, and a bar graph.
    Western(tool::Western),
    /// Cox proportional hazards: --y COVARIATE[,COVARIATE..],TIME,CENSOR; coefficients, hazard ratios with intervals,
    /// likelihood-ratio, Wald and score tests, and the survival at the covariate means.
    Cox(tool::Cox),
    /// Life data regression: --y COVARIATE[,COVARIATE..],TIME,CENSOR; an accelerated failure time model (Weibull,
    /// lognormal or exponential) of log time on the covariates with right censoring.
    Lifereg(tool::Lifereg),
    /// Turnbull's nonparametric estimate with arbitrary censoring: --y START,END (as lifedist-interval); the probability
    /// of failing in each Turnbull interval and the survival after it, with standard errors and confidence limits.
    Turnbull(tool::Turnbull),
    /// Distribution analysis with arbitrary censoring: --y START,END; equal = exact, empty end = right-censored, empty
    /// start = left-censored, otherwise interval-censored; Weibull, lognormal, exponential or normal maximum likelihood.
    LifedistInterval(tool::LifedistInterval),
    /// Process capability: Cp, Cpk, Pp, Ppk, Z.Bench and parts per million outside the limits of each --y column,
    /// normal, transformed or nonnormal (lognormal or Weibull), with a histogram and the fitted curve.
    Capability(tool::Capability),
    /// Gage Study: gage R&R (crossed by ANOVA or Xbar and R, nested), Type 1 study, or linearity and bias of the
    /// --y columns (part, operator, measurement; Type 1: measurements; linearity: part, reference, measurement).
    Gage(tool::Gage),
    /// Control chart of each --y column: Xbar-R, Xbar-S, I-MR, P, Laney P', NP, U, Laney U', C, moving average, EWMA
    /// or CUSUM, with the tests for special causes; the failed points, the points with their limits and a graph.
    Controlchart(tool::Controlchart),
    /// Rare event chart: a G chart (opportunities between events) or T chart (time between events) of each --y
    /// column, with its center line and control limits.
    Rarechart(tool::Rarechart),
    /// Pivot table (Worksheet > Pivot Table): one row per distinct value of the --row columns, one column per
    /// distinct value of the --column column, with the count, sum, mean, min or max of --data, in a new sheet.
    Pivot(Box<PivotArgs>),
    /// Time series pivot: each --y column summarized per calendar period of its date-time X column.
    Timepivot(tool::Timepivot),
    /// Binned scatter: X cut into bins of equal width or equal counts; the mean, SD, SE and count of each --y
    /// column's Y per bin; makes a graph of the data with the bin means.
    Binscatter(tool::Binscatter),
    /// Change point analysis: each --y column is a series of its own (in row order); finds where its mean, its
    /// variance or both change (exact optimum of normal costs plus a penalty per change) and lists the segments;
    /// makes a graph of the data with the segment means.
    Changepoint(tool::Changepoint),
    /// Linear quantile regression: the --y columns are the independent variables followed, last, by the
    /// dependent variable. One row of coefficients per quantile (exact solution), the sum of check losses and
    /// the pseudo R-square; with one independent variable a graph of the data and the fitted lines.
    Quantreg(tool::Quantreg),
    /// K-means cluster analysis of the --y columns (the variables): cluster centres, sizes and distances, analysis
    /// of variance by variable and the cluster of every row; makes a scatter graph of the first two variables.
    Kmeans(tool::Kmeans),
    /// Kaplan-Meier estimator: the --y columns are time, censor and, optionally, group. Survival table, quartile
    /// and mean survival times, tests of groups; makes a graph of the curves.
    KaplanMeier(tool::KaplanMeier),
    /// Weibull fit: the --y columns are time and censor. Intercept, scale, Weibull scale and shape with standard
    /// errors and confidence limits (maximum likelihood, right censoring); makes a graph of the survival function.
    #[command(name = "weibull-fit", alias = "weibullfit")]
    WeibullFit(tool::WeibullFit),
    /// Graphical summary (Statistics > Descriptive Statistics > Graphical Summary): for each --y column (and each
    /// group of the --groups columns) a report of descriptive statistics, confidence intervals of the mean, median
    /// and standard deviation and the Anderson-Darling normality test, and a graph with a histogram and normal
    /// curve, an interval plot and a normal probability plot. --arrangement puts the groups into panel rows on
    /// one graph per variable, per group or in all (see --arrangement for what each draws).
    #[command(name = "graphsummary", alias = "graph-summary")]
    GraphSummary(tool::GraphSummary),
    /// Sort the rows of the sheet by one column.
    Sort(tool::Sort),
    /// Keep the rows for which a condition holds, for example --where "col(B) > 0.5 && col(A) < 10".
    Filter(tool::Filter),
    /// Append Worksheet: several sheets become one new sheet, side by side (--by column, the default) or one below
    /// the other (--by row). --sheets names them in order (`[Book2]Sheet1` for another book); without it every
    /// sheet of the book is taken.
    Append(tool::Append),
}

// ----- argos matrix ---------------------------------------------------------------------------

#[derive(Args, Debug)]
pub struct MatrixArgs {
    #[command(subcommand)]
    pub action: MatrixAction,
}

#[derive(Subcommand, Debug)]
pub enum MatrixAction {
    /// Add a new matrix (optionally filled by a formula) to a project, which is made if needed.
    New(NewArgs),
    /// Convert worksheet columns (or XYZ points, on a grid or scattered with --method) to a matrix; --expand N joins every N
    /// worksheet rows or columns.
    Convert(Box<ConvertArgs>),
    /// Change the size or the ranges of a matrix, or set its values by a formula in i, j, x and y.
    Set(SetArgs),
    /// Transpose, flip, rotate, expand or shrink a matrix.
    Transform(TransformArgs),
    /// Apply one of Origin's special filters (3 x 3 average, Prewitt or Sobel) to a matrix.
    Filter(MatrixFilterArgs),
    /// Apply a custom filter (Origin's Custom Filter, T755) to a matrix: a kernel of odd size typed in, or the
    /// active sheet of another matrix.
    CustomFilter(MatrixCustomFilterArgs),
    /// One level of a 2D wavelet transform (Origin's Wavelet > 2D Decompose, or 2D Reconstruction from the sheets ca, ch, cv, cd).
    Wavelet2d(Wavelet2dArgs),
    /// Volume between the plane Z = 0 and the matrix surface (2D Volume Integrate, T835).
    Integrate(MatrixTargetArgs),
    /// Replace the cells that meet a condition (Edit > Replace, T835).
    Replace(Box<MatrixReplaceArgs>),
    /// Interpolate or extrapolate a matrix onto a new grid, as a new matrix (T835).
    Interpolate(Box<MatrixInterpolateArgs>),
    /// Write a matrix as ASCII text (File > Export > ASCII, T835).
    Export(MatrixExportArgs),
    /// Write a matrix as worksheet columns (direct, or three XYZ columns).
    ToSheet(ToSheetArgs),
    /// Statistics of the numbers in a matrix: n, missing, mean, sd, min, max, sum.
    Stats(StatsArgs),
    /// Plot a matrix or XYZ columns as a heat map or contour plot (PNG, SVG or PDF).
    Plot(Box<PlotMatrixArgs>),
}

/// Which matrix of a project a command works on.
#[derive(Args, Debug, Clone)]
pub struct MatrixTarget {
    /// The matrix window, for example MBook1 (default: the first one).
    #[arg(long)]
    pub matrix: Option<String>,
    /// The sheet of the matrix, by name (default: its active sheet).
    #[arg(long)]
    pub sheet: Option<String>,
}

#[derive(Args, Debug)]
pub struct NewArgs {
    /// The project to write: an existing project gets the matrix added; .opj (with a companion
    /// .opj.argos, because Origin files cannot hold matrices yet) or .argos.
    #[arg(short, long)]
    pub output: PathBuf,
    /// Number of columns.
    #[arg(long, default_value_t = 32)]
    pub cols: usize,
    /// Number of rows.
    #[arg(long, default_value_t = 32)]
    pub rows: usize,
    /// X coordinate of the first and the last column, FROM:TO (default 1:10, as in Origin).
    #[arg(long, value_name = "FROM:TO", allow_hyphen_values = true)]
    pub x_range: Option<String>,
    /// Y coordinate of the first and the last row, FROM:TO (default 1:10).
    #[arg(long, value_name = "FROM:TO", allow_hyphen_values = true)]
    pub y_range: Option<String>,
    /// Fill the matrix from this formula in i (row), j (column), x and y, for example
    /// "sin(x)*cos(y)".
    #[arg(long)]
    pub formula: Option<String>,
    /// Long name of the matrix window.
    #[arg(long)]
    pub long_name: Option<String>,
}

/// Where the coordinates of a worksheet that is converted to or from a matrix are kept.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum LayoutArg {
    /// No coordinates: columns and rows are numbered 1, 2, 3, ...
    None,
    /// X values across the columns (first data row or a label row); the Y values in the first
    /// column with --coords-in-first-column.
    XAcross,
    /// Y values across the columns; the X values in the first column with --coords-in-first-column.
    YAcross,
}

/// What `argos matrix convert --expand` joins.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum ExpandOrderArg {
    /// Worksheet rows, into matrix rows.
    #[value(alias = "row")]
    Rows,
    /// Worksheet columns, into matrix columns.
    #[value(alias = "column", alias = "col")]
    Columns,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum GridMethodArg {
    /// Regular when the points fill at least half of their own grid, else Renka-Cline.
    Auto,
    Regular,
    /// Points exactly on the nodes of --cols x --rows (without a size, the grid of the data).
    Sparse,
    RenkaCline,
    Shepard,
    #[value(name = "tps")]
    ThinPlateSpline,
    Kriging,
    WeightedAverage,
    Nearest,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum DuplicatesArg {
    Mean,
    Median,
    Max,
    Min,
    Sum,
}

#[derive(Args, Debug)]
pub struct GridArgs {
    /// How XYZ points become a matrix (with --xyz; default: regular).
    #[arg(long, value_enum, requires = "xyz")]
    pub method: Option<GridMethodArg>,
    /// Columns of the matrix (default 20; 35 for tps; sparse: the grid of the data).
    #[arg(long, requires = "method")]
    pub cols: Option<usize>,
    /// Rows of the matrix (default 20; 35 for tps; sparse: the grid of the data).
    #[arg(long, requires = "method")]
    pub rows: Option<usize>,
    /// Shepard: the number of neighbours that sets the radius of the local quadratic fits (default 13).
    #[arg(long, value_name = "N", requires = "method")]
    pub quadratic_factor: Option<usize>,
    /// Shepard: the number of neighbours that sets the radius of the weights (default 19).
    #[arg(long, value_name = "N", requires = "method")]
    pub weight_factor: Option<usize>,
    /// Kriging: the exponent of the variogram h^lambda, between 0 and 2 (default 1). Thin plate spline: the
    /// smoothing factor, 0 or more (default 0.5; 0 goes through the points).
    #[arg(long, requires = "method")]
    pub smoothing: Option<f64>,
    /// The search radius, with X and Y scaled to 0 to 1 (default 2). Weighted average: a distance there. Kriging:
    /// it holds about (4 R)^2 evenly spread points (64 at 2).
    #[arg(long, requires = "method")]
    pub radius: Option<f64>,
    /// Kriging: the fewest points in each quarter round a node; its radius grows until they are there (default 10).
    #[arg(long, requires = "method")]
    pub min_points: Option<usize>,
    /// What several Z values at one place become (default mean).
    #[arg(long, value_enum, requires = "method")]
    pub duplicates: Option<DuplicatesArg>,
    /// Keep only the points in this X range, FROM:TO. The matrix spans it, except for regular gridding, which
    /// only drops the points outside.
    #[arg(long, value_name = "FROM:TO", allow_hyphen_values = true, requires = "method")]
    pub x_range: Option<String>,
    #[arg(long, value_name = "FROM:TO", allow_hyphen_values = true, requires = "method")]
    pub y_range: Option<String>,
    /// Leave the cells outside the border of the points empty.
    #[arg(long, requires = "method")]
    pub no_extrapolation: bool,
}

#[derive(Args, Debug)]
pub struct ConvertArgs {
    /// A data file, a .argos project or an Origin .opj project with the worksheet to convert.
    pub input: PathBuf,
    /// The project to write: the input's windows and the new matrix.
    #[arg(short, long)]
    pub output: PathBuf,
    /// The workbook (default: the first one) and sheet (default: its active sheet).
    #[arg(long)]
    pub book: Option<String>,
    #[arg(long)]
    pub sheet: Option<String>,
    /// The columns to convert, comma-separated names (default: all). With --xyz exactly the X, Y
    /// and Z columns (default: the columns designated X, Y and Z, else the first three).
    #[arg(short, long, value_delimiter = ',')]
    pub columns: Vec<String>,
    /// The columns are XYZ points (Origin's XYZ gridding), not a table of Z values. Without
    /// --method they must lie on a regular grid.
    #[arg(long)]
    pub xyz: bool,
    #[command(flatten)]
    pub grid: GridArgs,
    /// Where the coordinates are (Direct conversion).
    #[arg(long, value_enum, default_value_t = LayoutArg::None)]
    pub layout: LayoutArg,
    /// Where the coordinates across the columns are: none, row1 (the first data row), or
    /// param:L / param:U / param:C (long name, units or comments row) or param:NAME (a parameter row).
    #[arg(long, default_value = "none")]
    pub labels: String,
    /// The first column holds the other coordinate. (The import options own --first-column.)
    #[arg(long)]
    pub coords_in_first_column: bool,
    /// How unevenly spaced the coordinates may be, in percent of the mean step (Origin: 5).
    #[arg(long, default_value_t = 5.0)]
    pub tolerance: f64,
    /// Place the first and last coordinate on a straight line fitted through all of them.
    #[arg(long)]
    pub linear_fit: bool,
    /// Keep rows and columns that hold no number (Origin trims them).
    #[arg(long)]
    pub no_trim: bool,
    /// Convert to Matrix > Expand: this many worksheet rows, end to end, make one matrix row (with
    /// --order columns: this many worksheet columns, one under the other, make one matrix column).
    #[arg(long, value_name = "N", allow_hyphen_values = true,
          conflicts_with_all = ["xyz", "layout", "labels", "coords_in_first_column", "tolerance", "linear_fit",
                                "no_trim"])]
    pub expand: Option<String>,
    /// What --expand joins.
    #[arg(long, value_enum, default_value_t = ExpandOrderArg::Rows, requires = "expand")]
    pub order: ExpandOrderArg,
    #[command(flatten)]
    pub read: ReadOptions,
}

#[derive(Args, Debug)]
pub struct SetArgs {
    /// A .argos project (or .opj) that has a matrix.
    pub project: PathBuf,
    #[command(flatten)]
    pub target: MatrixTarget,
    /// The formula, in i (row, from 1), j (column, from 1), x and y (the cell's coordinates).
    #[arg(long)]
    pub formula: Option<String>,
    /// New number of columns (the X range stays, so the spacing changes).
    #[arg(long)]
    pub cols: Option<usize>,
    /// New number of rows.
    #[arg(long)]
    pub rows: Option<usize>,
    /// New X range, FROM:TO.
    #[arg(long, value_name = "FROM:TO", allow_hyphen_values = true)]
    pub x_range: Option<String>,
    /// New Y range, FROM:TO.
    #[arg(long, value_name = "FROM:TO", allow_hyphen_values = true)]
    pub y_range: Option<String>,
    /// Write the result here instead of back to the project.
    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum TransformKind {
    Transpose,
    FlipHorizontal,
    FlipVertical,
    /// Quarter turn clockwise.
    RotateCw,
    /// Quarter turn counter-clockwise.
    RotateCcw,
    /// Half turn.
    Rotate180,
    /// More columns and rows by bilinear interpolation (--cols and --rows are the factors).
    Expand,
    /// Fewer columns and rows by averaging blocks (--cols and --rows are the factors).
    Shrink,
}

#[derive(Args, Debug)]
pub struct TransformArgs {
    /// A .argos project (or .opj) that has a matrix.
    pub project: PathBuf,
    /// What to do.
    #[arg(value_enum)]
    pub op: TransformKind,
    #[command(flatten)]
    pub target: MatrixTarget,
    /// Expand and shrink: the factor for the columns (Origin: 2).
    #[arg(long, default_value_t = 2)]
    pub cols: usize,
    /// Expand and shrink: the factor for the rows (Origin: 2).
    #[arg(long, default_value_t = 2)]
    pub rows: usize,
    /// Flip: mirror the X (horizontal) or Y (vertical) range too, so every value keeps its
    /// coordinate.
    #[arg(long)]
    pub coordinates: bool,
    /// Write the result here instead of back to the project.
    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum SpecialFilterArg {
    /// The mean of the 3 x 3 cells around each cell.
    Average,
    /// The row above minus the row below, weights 1, 1, 1.
    HorizontalPrewitt,
    /// The column on the left minus the column on the right, weights 1, 1, 1.
    VerticalPrewitt,
    /// The row above minus the row below, weights 1, 2, 1.
    HorizontalSobel,
    /// The column on the left minus the column on the right, weights 1, 2, 1.
    VerticalSobel,
}

/// What stands outside the matrix where a filter reaches over its border.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum FilterPaddingArg {
    /// Zeros.
    Zero,
    /// Reflection; for these 3 x 3 filters the same numbers as repeat.
    Map,
    /// The border cells repeated.
    Repeat,
}

#[derive(Args, Debug)]
pub struct MatrixFilterArgs {
    /// A .argos project (or .opj) that has a matrix.
    pub project: PathBuf,
    /// The filter.
    #[arg(value_enum)]
    pub filter: SpecialFilterArg,
    #[command(flatten)]
    pub target: MatrixTarget,
    /// What stands outside the matrix where the filter reaches over its border.
    #[arg(long, value_enum, default_value_t = FilterPaddingArg::Zero)]
    pub padding: FilterPaddingArg,
    /// Replace the values of the matrix instead of adding a new matrix window.
    #[arg(long)]
    pub in_place: bool,
    /// Write the result here instead of back to the project.
    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

/// `argos matrix custom-filter`: the filter is given by `--kernel` or by `--kernel-matrix`, not both.
#[derive(Args, Debug)]
#[command(group(clap::ArgGroup::new("kernel_source").required(true).args(["kernel", "kernel_matrix"])))]
pub struct MatrixCustomFilterArgs {
    /// A .argos project (or .opj) that has a matrix.
    pub project: PathBuf,
    /// The filter's elements, one row per line or per semicolon, numbers separated by spaces or commas, for example
    /// "1 2 1; 2 4 2; 1 2 1". Odd numbers of rows and columns, at most 99 each.
    #[arg(long, allow_hyphen_values = true)]
    pub kernel: Option<String>,
    /// The filter is the active sheet of this matrix window, for example MBook2.
    #[arg(long)]
    pub kernel_matrix: Option<String>,
    #[command(flatten)]
    pub target: MatrixTarget,
    /// Do not divide by the sum of the filter's elements (Origin's default divides).
    #[arg(long)]
    pub no_divide: bool,
    /// What stands outside the matrix where the filter reaches over its border.
    #[arg(long, value_enum, default_value_t = FilterPaddingArg::Zero)]
    pub padding: FilterPaddingArg,
    /// Replace the values of the matrix instead of adding a new matrix window.
    #[arg(long)]
    pub in_place: bool,
    /// Write the result here instead of back to the project.
    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

/// A project and the matrix in it, for the tools that only read or change one matrix.
#[derive(Args, Debug)]
pub struct MatrixTargetArgs {
    /// A .argos project (or .opj) that has a matrix.
    pub project: PathBuf,
    #[command(flatten)]
    pub target: MatrixTarget,
}

/// The condition of `argos matrix replace` (Origin's `cond`).
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum ReplaceConditionArg {
    /// Equal (=), within the tolerance.
    Eq,
    /// Less than (<).
    Lt,
    /// Less than or equal (<=).
    Le,
    /// Greater than (>).
    Gt,
    /// Greater than or equal (>=).
    Ge,
    /// Not equal (<>).
    Ne,
}

#[derive(Args, Debug)]
pub struct MatrixReplaceArgs {
    /// A .argos project (or .opj) that has a matrix.
    pub project: PathBuf,
    #[command(flatten)]
    pub target: MatrixTarget,
    /// The condition that a cell must meet.
    #[arg(long, value_enum, default_value_t = ReplaceConditionArg::Eq)]
    pub condition: ReplaceConditionArg,
    /// The value to find, or -- for a missing value.
    #[arg(long, allow_hyphen_values = true)]
    pub find: String,
    /// The new value, or -- for a missing value.
    #[arg(long, allow_hyphen_values = true)]
    pub replace: String,
    /// The absolute error of "equal": a value closer than this to the value to find is equal.
    #[arg(long, default_value_t = 0.01)]
    pub tolerance: f64,
    /// Compare the absolute value of each cell with the value to find.
    #[arg(long)]
    pub absolute: bool,
    /// A negative cell gets the negative of the new value.
    #[arg(long)]
    pub keep_sign: bool,
    /// Cells that do not meet the condition become missing.
    #[arg(long)]
    pub else_missing: bool,
    /// Write the result here instead of back to the project.
    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

/// The method of `argos matrix interpolate`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum InterpolateMethodArg {
    Nearest,
    Bilinear,
    /// Cubic splines with not-a-knot ends (Origin's default).
    Spline,
}

#[derive(Args, Debug)]
pub struct MatrixInterpolateArgs {
    /// A .argos project (or .opj) that has a matrix.
    pub project: PathBuf,
    #[command(flatten)]
    pub target: MatrixTarget,
    /// The method.
    #[arg(long, value_enum, default_value_t = InterpolateMethodArg::Spline)]
    pub method: InterpolateMethodArg,
    /// Number of columns of the new matrix (default: as the input).
    #[arg(long)]
    pub cols: Option<usize>,
    /// Number of rows of the new matrix (default: as the input).
    #[arg(long)]
    pub rows: Option<usize>,
    /// X range of the new matrix, from:to (default: the input's).
    #[arg(long, allow_hyphen_values = true)]
    pub x_range: Option<String>,
    /// Y range of the new matrix, from:to (default: the input's).
    #[arg(long, allow_hyphen_values = true)]
    pub y_range: Option<String>,
    /// Write the result here instead of back to the project.
    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

/// The separator of `argos matrix export`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum AsciiSeparatorArg {
    Tab,
    Comma,
    Space,
    CommaTab,
    CommaSpace,
    /// Only for a .csv file.
    Semicolon,
}

#[derive(Args, Debug)]
pub struct MatrixExportArgs {
    /// A .argos project (or .opj) that has a matrix.
    pub project: PathBuf,
    #[command(flatten)]
    pub target: MatrixTarget,
    /// The text file: .dat or .txt, or .csv (a comma or semicolon separator).
    #[arg(short, long)]
    pub output: PathBuf,
    /// The separator between the numbers (default: tab, or comma for a .csv file).
    #[arg(long, value_enum)]
    pub separator: Option<AsciiSeparatorArg>,
    /// Write the X and Y coordinates too.
    #[arg(long)]
    pub xy: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum Wavelet2dOp {
    /// The matrix (even rows and columns) into the sheets ca, ch, cv and cd of a new matrix book.
    Decompose,
    /// The matrix book's sheets ca, ch, cv and cd back into one matrix.
    Reconstruct,
}

#[derive(Args, Debug)]
pub struct Wavelet2dArgs {
    /// A .argos project (or .opj) that has a matrix.
    pub project: PathBuf,
    /// Decompose a matrix, or reconstruct one from its four quarter sheets.
    #[arg(value_enum)]
    pub op: Wavelet2dOp,
    /// The wavelet: haar, db2 to db10, b11, b13, b15, b22, b24, b26, b28, b31, b33, b35 or b37.
    #[arg(long, default_value = "haar")]
    pub wavelet: String,
    #[command(flatten)]
    pub target: MatrixTarget,
    /// Write the result here instead of back to the project.
    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum ToSheetMethod {
    /// A worksheet column per matrix column (per row with --layout y-across).
    Direct,
    /// Columns X, Y and Z with a row per matrix cell.
    Xyz,
}

#[derive(Args, Debug)]
pub struct ToSheetArgs {
    /// A .argos project (or .opj) that has a matrix.
    pub project: PathBuf,
    #[command(flatten)]
    pub target: MatrixTarget,
    #[arg(long, value_enum, default_value_t = ToSheetMethod::Direct)]
    pub method: ToSheetMethod,
    /// Direct: write the coordinates in the first row and column (x-across, y-across) or not (none).
    #[arg(long, value_enum, default_value_t = LayoutArg::None)]
    pub layout: LayoutArg,
    /// XYZ: let Y run in the inner loop with X fixed (default) or the other way round with this flag.
    #[arg(long)]
    pub y_const_first: bool,
    /// XYZ: leave out the cells that hold no number.
    #[arg(long)]
    pub skip_missing: bool,
    /// Also write the new worksheet as delimited text (.tsv or .txt gives tabs, else commas).
    #[arg(long, value_name = "FILE")]
    pub export: Option<PathBuf>,
    /// Write the project with the new workbook here (default: back to the project, unless --export
    /// is given).
    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

#[derive(Args, Debug)]
pub struct StatsArgs {
    /// A .argos project (or .opj) that has a matrix.
    pub project: PathBuf,
    #[command(flatten)]
    pub target: MatrixTarget,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
pub enum PaletteArg {
    /// Blue, cyan, green, yellow, red.
    Rainbow,
    /// Blue, white, red.
    BlueWhiteRed,
    /// Black to white.
    Gray,
}

#[derive(Args, Debug)]
pub struct PlotMatrixArgs {
    /// A .argos or .opj project with a matrix (or a data file or project with XYZ columns).
    pub input: PathBuf,
    /// The figure to write: .png, .svg or .pdf.
    #[arg(short, long)]
    pub output: PathBuf,
    /// contour (colour fill with lines at the major levels), contour-lines (lines with labels) or
    /// heatmap (a block per cell).
    #[arg(short, long, default_value = "contour")]
    pub template: String,
    /// The matrix window (default: the first one) and its sheet.
    #[arg(long)]
    pub matrix: Option<String>,
    #[arg(long)]
    pub sheet: Option<String>,
    /// Plot XYZ worksheet columns instead of a matrix: X,Y,Z. XYZ points on a regular grid are
    /// used as the grid; a contour of other points is drawn on their triangles. The default when
    /// the project has no matrix: the columns designated X, Y, Z, else the first three.
    #[arg(long, value_delimiter = ',', value_name = "X,Y,Z")]
    pub xyz: Vec<String>,
    /// For XYZ columns: the workbook (default: the first one).
    #[arg(long)]
    pub book: Option<String>,
    /// Number of major levels (steps of the colour scale).
    #[arg(long)]
    pub major: Option<u32>,
    /// Number of bands in each major step.
    #[arg(long)]
    pub minor: Option<u32>,
    /// Lowest and highest level (default: the data range rounded outwards as Origin does).
    #[arg(long, allow_hyphen_values = true)]
    pub z_min: Option<f64>,
    #[arg(long, allow_hyphen_values = true)]
    pub z_max: Option<f64>,
    /// Draw level lines / leave them out.
    #[arg(long, conflicts_with = "no_lines")]
    pub lines: bool,
    #[arg(long)]
    pub no_lines: bool,
    /// Write the level on the lines.
    #[arg(long)]
    pub labels: bool,
    /// A contour of XYZ columns: show the triangles between neighbouring points (Origin's Show Grid Lines).
    #[arg(long)]
    pub show_triangles: bool,
    /// A contour of XYZ columns: show the data points.
    #[arg(long)]
    pub show_points: bool,
    /// A contour of XYZ columns: draw only what is inside the outline through these two columns of the same
    /// sheet (Origin's Custom Boundary). Default: up to the outermost points.
    #[arg(long, value_delimiter = ',', value_name = "X,Y")]
    pub boundary: Vec<String>,
    /// Leave out the colour scale.
    #[arg(long)]
    pub no_scale: bool,
    /// Title of the colour scale (default: the Z label of the matrix).
    #[arg(long)]
    pub scale_title: Option<String>,
    #[arg(long, value_enum)]
    pub palette: Option<PaletteArg>,
    /// Axis titles (default: the X and Y labels of the matrix).
    #[arg(long)]
    pub x_title: Option<String>,
    #[arg(long)]
    pub y_title: Option<String>,
    /// Page size in inches (default 6.4 x 4.8).
    #[arg(long)]
    pub width: Option<f64>,
    #[arg(long)]
    pub height: Option<f64>,
    /// Resolution of PNG output in dots per inch.
    #[arg(long, default_value_t = 300.0)]
    pub dpi: f64,
    /// Also save the project with the graph here.
    #[arg(long, value_name = "PROJECT")]
    pub save: Option<PathBuf>,
    #[command(flatten)]
    pub read: ReadOptions,
}
