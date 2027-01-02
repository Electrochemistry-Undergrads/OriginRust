//! The tools' names, descriptions and input schemas, written by hand, each with an example call.

use serde_json::{Value, json};

pub struct Def {
    pub name: &'static str,
    pub description: &'static str,
    /// True when the tool changes neither the project nor any file.
    pub read_only: bool,
    /// True when the tool changes the project through `Document::edit`: one undo step in the app.
    pub mutates: bool,
    /// True when the tool is for the headless server only: it opens, replaces or saves the project, which
    /// the person using the app does. Attached, it is hidden from `tools/list` and refused.
    pub headless_only: bool,
    pub schema: Value,
    pub example: Value,
}

fn t(ty: &str, d: &str) -> Value {
    json!({"type": ty, "description": d})
}

fn strs(d: &str) -> Value {
    json!({"type": "array", "items": {"type": "string"}, "description": d})
}

fn number_list(len: usize, description: &str) -> Value {
    json!({
        "type": "array", "items": {"type": "number"},
        "minItems": len, "maxItems": len, "description": description,
    })
}

fn en(values: &[&str], d: &str) -> Value {
    json!({"type": "string", "enum": values, "description": d})
}

fn obj(props: Vec<(&str, Value)>, required: &[&str]) -> Value {
    let mut p = serde_json::Map::new();
    for (k, v) in props {
        p.insert(k.to_string(), v);
    }
    json!({"type": "object", "properties": p, "required": required, "additionalProperties": false})
}

/// The residual analysis of the fit tool.
fn residual_analysis() -> Value {
    let list = |values: &[&str], d: &str| json!({"type": "array", "items": {"type": "string", "enum": values}, "description": d});
    let kinds = ["standardized", "studentized", "deleted", "leverage", "cook", "atkinson"];
    let plots = ["independent", "histogram", "predicted", "order", "lag", "normal", "all"];
    let mut v = obj(
        vec![
            ("columns", list(&kinds, "Residuals and influence measures as columns beside the data.")),
            (
                "outliers",
                json!({"type": "boolean", "description": "List the points with a studentized residual beyond 2."}),
            ),
            ("lack_of_fit", json!({"type": "boolean", "description": "Lack-of-fit test; needs repeated X values."})),
            ("statistics", json!({"type": "boolean", "description": "R value, Root-MSE and norm of residuals."})),
            ("plots", list(&plots, "Residual plots, as panels of a new graph.")),
            ("plot_type", en(&["regular", "standardized", "studentized", "deleted"], "The residual that is plotted.")),
            ("separate_graphs", json!({"type": "boolean", "description": "One graph per plot."})),
        ],
        &[],
    );
    v["description"] =
        json!("Residual analysis of a fit or regression. The reply names the columns, sheets and graphs.");
    v
}

const BOOK: &str = "Workbook: short name (Book1) or long name. Default: the first workbook.";
const SHEET: &str = "Sheet name. Default: the active sheet.";
const ROWS: &str = "Worksheet rows \"FROM:TO\", counted from 1; an end may be empty.";
const XRANGE: &str =
    "Interval of X \"FROM:TO\" (the first unbroken run of rows inside it). Use rows or x_range, not both.";

fn style_schema() -> Value {
    let n = |d: &str| t("number", d);
    obj(
        vec![
            ("x_title", t("string", "X axis title.")),
            ("y_title", t("string", "Y axis title.")),
            ("x_min", n("X axis minimum.")),
            ("x_max", n("X axis maximum.")),
            ("y_min", n("Y axis minimum.")),
            ("y_max", n("Y axis maximum.")),
            ("x_step", n("X axis major tick step.")),
            ("y_step", n("Y axis major tick step.")),
            ("y2_title", t("string", "Right Y axis title.")),
            ("y2_min", n("Right Y axis minimum.")),
            ("y2_max", n("Right Y axis maximum.")),
            ("y2_step", n("Right Y axis step.")),
            ("axis_colors", en(&["plot", "fixed"], "Whether axis colors follow the plots.")),
            ("width", n("Page width in inches, 0.1 to 100.")),
            ("height", n("Page height in inches, 0.1 to 100.")),
            ("line_width", n("Line width in points.")),
            (
                "sort_x",
                t(
                    "boolean",
                    "Connect line and line+symbol plots in increasing X order without sorting the worksheet (Origin 2023 LabTalk line.sortx).",
                ),
            ),
            (
                "trendline",
                strs(
                    "Trendlines added to every curve (replacing its own), each linear, poly:N (order 2-10), power, log, exp or ma:N (moving average, window 2-10). Fitted ones write their equation and R-squared at the top left.",
                ),
            ),
            ("no_trendline_label", t("boolean", "Leave the equation and R-squared label off the trendlines.")),
            ("colors", strs("Plot colors in legend order: names or #RRGGBB.")),
            ("labels", strs("Legend text of the plots, in legend order.")),
            ("no_legend", t("boolean", "Hide the legend.")),
            ("stack", t("string", "none, cumulative, auto, auto:GAP or step:STEP.")),
            ("offsets", json!({"type": "array", "items": {"type": "number"}, "description": "Y offset of each plot."})),
            ("waterfall", json!({"type": "array", "items": {"type": "number"}, "description": "Waterfall offsets."})),
            ("no_y_tick_labels", t("boolean", "Hide the Y tick labels.")),
            ("no_y_ticks", t("boolean", "Hide the Y ticks.")),
            ("x_labels", t("string", "auto, numbers or a column name for the X tick labels.")),
            ("x_label_angle", n("Angle of the X tick labels in degrees.")),
            ("bar_gap", n("Gap between bars, percent.")),
            ("bar_overlap", n("Overlap of bars, percent.")),
            ("hex_bins", n("Hexbin plots: number of bins along X, 2 to 1000 (default 20).")),
            ("hist_height", t("string", "Histograms: bar height, count (default), relative or density.")),
            ("hist_bins", n("Histograms: number of bins, 1 to 10000.")),
            ("hist_bin_size", n("Histograms: bin size (on a log hist_scale, a step of the logarithm).")),
            ("hist_begin", n("Histograms: start of the first bin.")),
            ("hist_end", n("Histograms: end of the last bin.")),
            ("hist_scale", t("string", "Histograms: bins equal on a linear (default), log10, log2 or ln scale.")),
            (
                "hist_curve",
                t(
                    "string",
                    "Histograms: curve over the bars: normal, lognormal, weibull, exponential, gamma, laplace, lorentz, kernel, poisson, binomial or none.",
                ),
            ),
            (
                "hist_params",
                json!({"type": "array", "items": {"type": "number"}, "description": "The curve's parameters instead of the estimates, e.g. [mean, sd]."}),
            ),
            ("hist_bandwidth", t("string", "Kernel curve: scott (default), silverman, sd:K or a number.")),
            ("hist_extend", n("Kernel curve: reach past the values in percent of the bandwidth (default 200).")),
            ("hist_fill", t("boolean", "Fill the area under the histogram's curve.")),
            ("hist_table", t("boolean", "Write the curve's parameters in the layer.")),
            ("hist_hide_bins", t("boolean", "Draw the curve without the bars (needs hist_curve).")),
            (
                "violin_bandwidth",
                t("string", "Violins: the kernel bandwidth, scott (default), silverman, sd:K or a number above zero."),
            ),
            (
                "violin_extend",
                n("Violins: how far the curve reaches past the values, in percent of the bandwidth (default 200)."),
            ),
            (
                "violin_scale",
                t(
                    "string",
                    "Violins: count (widths by the number of values), width (default, all the same) or area (all the same area).",
                ),
            ),
            (
                "violin_scale_max",
                n("Violins: the amplitude of the curves in percent of the widest violin, 1 to 1000 (default 100)."),
            ),
            (
                "violin_split",
                t("string", "Violins: the column with exactly two levels whose values draw the left and right halves."),
            ),
            (
                "violin_scale_within",
                t(
                    "boolean",
                    "Violins with violin_split: scale the two halves between themselves, not across all violins.",
                ),
            ),
            ("kde_method", t("string", "2D kernel density: bandwidth method, bivariate (default) or thumb.")),
            ("kde_density", t("string", "2D kernel density: exact (default) or binned (faster for many points).")),
            ("kde_grid", n("2D kernel density: grid points along X and along Y, 4 to 512 (default 32).")),
            (
                "kde_points",
                t(
                    "string",
                    "2D kernel density: how many points of lowest density are drawn on top (default 0), or all.",
                ),
            ),
            (
                "kde_interpolate",
                t("boolean", "2D kernel density: rank the points by the density read from the grid (default false)."),
            ),
            ("kde_type", t("string", "2D kernel density: contour (default) or image.")),
            (
                "kde_x_min",
                n("2D kernel density: lowest X of the grid (default: a quarter of the range below the data)."),
            ),
            ("kde_x_max", n("2D kernel density: highest X of the grid.")),
            ("kde_y_min", n("2D kernel density: lowest Y of the grid.")),
            ("kde_y_max", n("2D kernel density: highest Y of the grid.")),
            ("kde_matrix", t("boolean", "2D kernel density: also put the density into a new matrix book.")),
            ("wind_sectors", t("integer", "Wind Rose - Raw Data: number of direction sectors, 2 to 360 (default 16).")),
            ("wind_labels", t("integer", "Wind Rose - Raw Data: 4, 8 or 16 compass names (default 16).")),
            ("wind_spoke", t("string", "Wind Rose - Raw Data: sector (default) or paddle.")),
            ("wind_min", n("Wind Rose - Raw Data: minimum speed, where the first band starts (default 0).")),
            ("wind_max", n("Wind Rose - Raw Data: maximum speed, where the open band starts (default automatic).")),
            ("wind_increment", n("Wind Rose - Raw Data: width of the speed bands (default automatic).")),
            (
                "wind_ends",
                t("string", "Wind Rose - Raw Data: upper ends of the speed bands instead of a width, e.g. \"2 5 10\"."),
            ),
            (
                "wind_calm_circle",
                t("boolean", "Wind Rose - Raw Data: an empty circle in the middle with the number of calms."),
            ),
            ("wind_to", t("boolean", "Wind Rose - Raw Data: directions are where the wind blows to (default: from).")),
            ("wind_percent", t("boolean", "Wind Rose - Raw Data: percent of all records instead of counts.")),
            (
                "wind_subtotal",
                t("boolean", "Wind Rose - Raw Data: list each speed band's total in the WindRose sheet."),
            ),
            (
                "treemap_layout",
                t(
                    "string",
                    "Treemaps: squarified (default), squarified-plus, split, pivot-size, pivot-middle or pivot-split-size.",
                ),
            ),
            (
                "treemap_order",
                t(
                    "string",
                    "Treemaps: categorical (default), alphabetical, size or column:NAME (the squarified layouts ignore it).",
                ),
            ),
            ("treemap_depth", n("Treemaps: the number of levels shown, 1 or more (default: all).")),
            ("treemap_gap", n("Treemaps: gap between rectangles in pt, 0 to 20 (default 1.5).")),
            ("box_style", t("string", "Box charts: box (default), none, i, diamond or notched.")),
            (
                "box_range",
                t(
                    "string",
                    "Box charts: what the box reaches over: 25-75 (default), 10-25-75-90, sd[:FACTOR], se[:FACTOR], constant:VALUE or perc:P (P and 100 - P).",
                ),
            ),
            (
                "whisker_range",
                t(
                    "string",
                    "Box charts: what the whiskers reach over: outlier[:FACTOR] (default, 1.5 interquartile ranges), none, 10-90, 5-95, 1-99, min-max, sd[:FACTOR], se[:FACTOR], constant:VALUE, perc:P or ci[:LEVEL].",
                ),
            ),
            (
                "box_width",
                t(
                    "string",
                    "Box charts: percent of the full width (default 100), size (by the number of values) or size:PERCENT per value.",
                ),
            ),
            (
                "box_bar",
                t(
                    "string",
                    "Box charts: bars in place of the boxes, their height mean, n, median, min, max, sum, sd, se or geomean; none for boxes.",
                ),
            ),
            (
                "box_error",
                t(
                    "string",
                    "Box charts with box_bar: the error bar: sd (default) or another range of whisker_range, geosd, geose or geoci; + or - before it draws one half alone. Bars of n, sum, sd and se start without one and take sd, se, constant and ci.",
                ),
            ),
            (
                "box_percentiles",
                t(
                    "string",
                    "Box charts: the percentiles with a symbol, any of max,99,median,1,min and one P (P and 100 - P).",
                ),
            ),
            (
                "box_outliers",
                t(
                    "string",
                    "Box charts: the values outside the whiskers: all (default), none or extreme (extreme values with a star).",
                ),
            ),
            (
                "box_connect",
                t(
                    "string",
                    "Box charts: lines from box to box, any of mean, median and percentiles, such as mean,25,75; none takes them away.",
                ),
            ),
            ("interval_error", t("string", "Interval plots: error bar on each column's mean, ci (default), sd or se.")),
            (
                "interval_level",
                n("Interval plots: confidence level in percent for ci, above 0 and below 100 (default 95)."),
            ),
            ("matrix_display", t("string", "Scatter matrices: square (default), upper or lower cells.")),
            ("matrix_diagonal", t("string", "Scatter matrices: the diagonal cells show none (default) or histogram.")),
            ("matrix_gap", n("Scatter matrices: gap between cells in percent of the page, 0 to 10 (default 0).")),
            (
                "matrix_fit",
                t("boolean", "Scatter matrices: draw a least-squares line in every off-diagonal cell (default false)."),
            ),
            (
                "matrix_r",
                t(
                    "boolean",
                    "Scatter matrices: write Pearson's r of those lines in their cells (needs matrix_fit; default false).",
                ),
            ),
            (
                "matrix_ellipse",
                t(
                    "number",
                    "Scatter matrices: draw the prediction ellipse of every cell at this confidence level in percent, above 0 and below 100 (95 in Origin's dialog; off when absent).",
                ),
            ),
            (
                "matrix_adj_r2",
                t(
                    "boolean",
                    "Scatter matrices: write the adjusted R-square of those lines in their cells (needs matrix_fit; default false).",
                ),
            ),
            (
                "matrix_names",
                t("boolean", "Scatter matrices: write the column names in the diagonal cells (default true)."),
            ),
            ("group_error", t("string", "Grouped columns: error bars on the group means, none (default), sd or se.")),
            (
                "sunburst_start",
                n(
                    "Sunburst plots: where the first wedge starts, degrees counter-clockwise from 3 o'clock (default 90 = 12 o'clock; wedges go clockwise).",
                ),
            ),
            ("sunburst_hole", n("Sunburst plots: the hole as a percentage of the radius, 0 to 90 (default 30).")),
            ("sunburst_gap", n("Sunburst plots: gap between rings in pt, 0 to 20 (default 0).")),
            ("sunburst_labels", t("string", "Sunburst plots: names (default), values, both or none.")),
            ("sunburst_order", t("string", "Sunburst plots: worksheet (default) or size (largest first).")),
            (
                "pie_start",
                n(
                    "Pie plots: where the first slice starts, degrees clockwise from 3 o'clock on the page, -360 to 360 (default 270 = 12 o'clock; 32.4 for the 3D colour pie). The azimuth stays clockwise when pie_ccw runs the slices counter-clockwise.",
                ),
            ),
            ("pie_ccw", t("boolean", "Pie plots: the slices run counter-clockwise (default false).")),
            (
                "pie_view",
                n(
                    "Pie plots: the view angle in degrees, 10 to 90; 90 draws the pie flat (default 90; the 3D colour pie keeps its own slant).",
                ),
            ),
            (
                "pie_thickness",
                n("Pie plots: the side band in % of the radius, 0 to 100 (default 33 for the flat pies)."),
            ),
            (
                "pie_explode",
                json!({"type": "array", "items": {"type": "integer"}, "description": "Pie plots: the exploded slices, as 1-based worksheet rows of the first Y column."}),
            ),
            (
                "pie_displacement",
                n("Pie plots: how far an exploded slice moves, in % of the radius, 0 to 100 (default 25)."),
            ),
            (
                "pie_labels",
                t(
                    "string",
                    "Pie plots: what each slice label shows, a comma list of value, percent and category (default percent), or none.",
                ),
            ),
            (
                "text_labels",
                json!({"type": "array", "description": "Text placed in the layer; x and y are fractions of the layer frame, (0,0) the top left.",
                       "items": obj(vec![("text", t("string", "The text.")), ("x", n("X fraction.")), ("y", n("Y fraction."))], &["text", "x", "y"])}),
            ),
            (
                "draw",
                json!({"type": "array", "description": "Shapes; coordinates are fractions of the layer frame.",
                       "items": obj(vec![
                           ("kind", en(&["line", "arrow", "rectangle", "ellipse"], "The shape.")),
                           ("x1", n("First corner X.")), ("y1", n("First corner Y.")),
                           ("x2", n("Second corner X.")), ("y2", n("Second corner Y.")),
                       ], &["kind", "x1", "y1", "x2", "y2"])}),
            ),
            (
                "slope",
                json!({"type": "array", "description": "Slope annotations on the first plot of the first layer: two worksheet row numbers counted from 1 (a string \"A,B\" or an object). The label reads slope = <value> in the axes' own units (per decade on a log10 axis).",
                       "items": {"anyOf": [{"type": "string"}, obj(vec![("row_a", n("First row, from 1.")), ("row_b", n("Second row, from 1."))], &["row_a", "row_b"])]}}),
            ),
        ],
        &[],
    )
}

/// Every tool, built once per process: the callers look tools up on each call.
pub fn defs() -> &'static [Def] {
    static DEFS: std::sync::OnceLock<Vec<Def>> = std::sync::OnceLock::new();
    DEFS.get_or_init(build_defs)
}

fn build_defs() -> Vec<Def> {
    let n = |d: &str| t("number", d);
    let s = |d: &str| t("string", d);
    let b = |d: &str| t("boolean", d);
    let ascii = obj(
        vec![
            (
                "delimiter",
                s(
                    "auto, comma, tab, semicolon, space (runs of blanks are one separator), single-space (each space separates) or one character.",
                ),
            ),
            ("header_lines", t("integer", "Lines before the first data row (default: detect).")),
            ("long_name_line", t("integer", "Header line with the long names.")),
            ("units_line", t("integer", "Header line with the units.")),
            ("comments_line", t("integer", "Header line with the comments.")),
            (
                "comments_to",
                t(
                    "integer",
                    "Delimited text: last header line of the comments; the lines from comments_line to this one are joined.",
                ),
            ),
            ("decimal_comma", b("Numbers use a decimal comma.")),
            ("thousands", en(&["auto", "off", "comma", "dot", "space", "apostrophe"], "Thousands separator.")),
            ("skip_rows", t("integer", "Data rows to skip at the start.")),
            ("max_rows", t("integer", "Read at most this many data rows (0: all).")),
            ("dates", en(&["detect", "text"], "Read dates as dates or keep them as text.")),
            ("date_order", en(&["mdy", "dmy"], "Order of day and month in dates.")),
            (
                "non_numeric",
                en(
                    &["text", "stop", "new-sheet", "new-columns"],
                    "Delimited text: what a text cell in a numeric column does: keep it as text (default), stop the import there, or put the rows after it in a new sheet or in new columns.",
                ),
            ),
        ],
        &[],
    );
    let excel = obj(
        vec![
            (
                "sheets",
                strs(
                    "Excel files: sheets to read, as names or 1-based positions (a number is a sheet's name if one has it, otherwise a position; default: every worksheet, hidden ones too, as Origin). The header and row settings of ascii apply to Excel too.",
                ),
            ),
            (
                "include_hidden",
                b("Excel files: read hidden sheets when sheets is not given (they are read by default)."),
            ),
            (
                "cell_formats",
                b(
                    "Excel files: also read the look of the cells: fonts, fills, alignment, number formats, column widths and row heights (default true).",
                ),
            ),
        ],
        &[],
    );
    let chi = obj(
        vec![
            ("split_scans", b("One sheet per scan of a multi-scan file (default true).")),
            ("split_segments", b("Split segments (default true).")),
            ("add_milliamp", b("Add a current column in mA (default true).")),
            ("add_charge", b("Add a charge column (default true).")),
            ("invert_current", b("Invert the sign of the current.")),
            ("exact_time", b("Use the exact time stamps of the file (default true).")),
        ],
        &[],
    );
    let panels = obj(
        vec![
            ("shape", s("stack, or ROWSxCOLUMNS such as 2x2.")),
            (
                "per_panel",
                json!({"description": "Y columns per panel: one number or a list.", "oneOf": [{"type": "integer"}, {"type": "array", "items": {"type": "integer"}}]}),
            ),
            (
                "y",
                json!({"type": "array", "items": strs("Column names of one panel."), "description": "Y columns of each panel, as a list of lists (not with per_panel or the plot's y)."}),
            ),
            (
                "gap",
                json!({"description": "Gap between panels.", "oneOf": [{"type": "number"}, {"type": "array", "items": {"type": "number"}}]}),
            ),
            ("margins", json!({"type": "array", "items": {"type": "number"}, "description": "Panel margins."})),
            ("order", en(&["bottom_up", "top_down"], "Order of the panels.")),
            ("link", en(&["x", "y", "xy", "none"], "Which axes are linked.")),
        ],
        &["shape"],
    );
    let fit_bounds = json!({"type": "object", "description": "Bounds per parameter as [low, high]; null for no bound on a side.",
        "additionalProperties": {"type": "array", "items": {"type": ["number", "null"]}}});
    let numbers = json!({"type": "object", "additionalProperties": {"type": "number"}});
    vec![
        Def {
            name: "new_project",
            description: "Replace the project with an empty one. Unsaved work is lost.",
            read_only: false,
            mutates: false,
            headless_only: true,
            schema: obj(vec![], &[]),
            example: json!({}),
        },
        Def {
            name: "open_project",
            description: "Open a .opj, .opju or .argos project, replacing the current project. Origin files are read in part: save_project over one keeps a .bak copy.",
            read_only: false,
            mutates: false,
            headless_only: true,
            schema: obj(vec![("path", s("Project file under an allowed folder."))], &["path"]),
            example: json!({"path": "data/run1.opj"}),
        },
        Def {
            name: "save_project",
            description: "Save the project as .opj (default; with a .opj.argos companion when the .opj cannot hold everything) or .argos.",
            read_only: false,
            mutates: false,
            headless_only: true,
            schema: obj(
                vec![("path", s("File to write. Default: the file the project was opened from or last saved to."))],
                &[],
            ),
            example: json!({"path": "out/analysis.argos"}),
        },
        Def {
            name: "import_files",
            description: "Import data files, folders or wildcards (CH Instruments text and .bin, CSV, other text, Excel .xls/.xlsx/.xlsm with one sheet per Excel sheet) into the project. A file that fails is listed in errors; the others are imported.",
            read_only: false,
            mutates: true,
            headless_only: false,
            schema: obj(
                vec![
                    ("files", strs("Files, folders, wildcards (in the file name) or project files.")),
                    (
                        "layout",
                        en(
                            &["books", "sheets"],
                            "One workbook per file (default) or one sheet per file in one workbook.",
                        ),
                    ),
                    ("book_name", s("Long name of the shared workbook of layout sheets.")),
                    ("format", en(&["auto", "chi", "ascii"], "Which reader.")),
                    ("file_name_in_comments", b("Put the file name in the column comments.")),
                    ("ascii", ascii.clone()),
                    ("chi", chi.clone()),
                    ("excel", excel.clone()),
                    ("plot", b("Also make a default graph of each book.")),
                ],
                &["files"],
            ),
            example: json!({"files": ["cv/*.txt"], "layout": "books", "plot": true}),
        },
        Def {
            name: "list_contents",
            description: "The folders, workbooks, sheets, columns (designation, units, formula) and graphs of the project.",
            read_only: true,
            mutates: false,
            headless_only: false,
            schema: obj(vec![("book", s(BOOK))], &[]),
            example: json!({}),
        },
        Def {
            name: "read_columns",
            description: "Values of columns for a row range. At most 10000 cells per reply; when truncated, pass next to continue.",
            read_only: true,
            mutates: false,
            headless_only: false,
            schema: obj(
                vec![
                    ("book", s(BOOK)),
                    ("sheet", s(SHEET)),
                    ("columns", strs("Column names (short or long). Default: all.")),
                    ("from", t("integer", "First row, from 1.")),
                    ("to", t("integer", "Last row, inclusive. Default: the last row.")),
                    ("limit", t("integer", "Cells per reply, lower than 10000.")),
                ],
                &[],
            ),
            example: json!({"columns": ["A", "B"], "from": 1, "to": 100}),
        },
        Def {
            name: "set_column_values",
            description: "Fill a column from a formula of Argos's expression language, for example col(B)*1000. Nothing changes on error.",
            read_only: false,
            mutates: true,
            headless_only: false,
            schema: obj(
                vec![
                    ("book", s(BOOK)),
                    ("sheet", s(SHEET)),
                    ("column", s("Column name (short or long).")),
                    ("formula", s("The formula.")),
                    ("rows", s(ROWS)),
                    (
                        "create",
                        obj(
                            vec![
                                (
                                    "designation",
                                    en(
                                        &["X", "Y", "Z", "YError", "XError", "Label", "Disregard", "Group", "Subject"],
                                        "Role of the new column.",
                                    ),
                                ),
                                ("long_name", s("Long name.")),
                                ("units", s("Units.")),
                            ],
                            &[],
                        ),
                    ),
                ],
                &["column", "formula"],
            ),
            example: json!({"column": "D", "formula": "col(B)*1000", "create": {"designation": "Y", "units": "uA"}}),
        },
        Def {
            name: "plot",
            description: "Make a graph from columns, or, with graph, restyle an existing graph (template, y and y2 are then refused). Returns the graph name; use export_graph to see it.",
            read_only: false,
            mutates: true,
            headless_only: false,
            schema: obj(
                vec![
                    (
                        "template",
                        s(
                            "line, scatter, line+symbol, column, lollipop (needs two or more y columns), line-series (every row one line over the y columns; needs two or more; no y2, group or panels), scatter-rug (scatter with rug marks beside the bottom and left axes), 3ys-y-yy, 3ys-y-y-y, 4ys-y-yyy, 4ys-yy-yy (three or four Y axes over one X axis, one layer each, the y columns dealt out one to a layer in turn; y2 is refused), violin (also violin-box, violin-point, violin-quartile, violin-stick, half-violin, and split-violin, which takes two or more columns, the last one holding exactly two levels; options violin_bandwidth, violin_extend, violin_scale, violin_scale_max, violin_split, violin_scale_within), ridgeline (one density curve per y column, stacked up the page), hexbin (x against the first y column, binned into hexagons coloured by count, with a colour scale; no right axis), parallel (one vertical axis per y column, one line per row coloured by the last column or by group, with a colour scale; two or more y columns, no right axis), parallel-index (like parallel, lines coloured by a text group column with a legend; three or more y columns plus group), treemap (nested rectangles, one level per category column given in group, default the text columns, with areas proportional to the last numeric y column; options treemap_layout, treemap_order, treemap_depth, treemap_gap; no right axis), sunburst (the same hierarchy as concentric rings, first category innermost, angles proportional to the last numeric y column, coloured by value with a colour scale; options sunburst_start, sunburst_hole, sunburst_gap, sunburst_labels, sunburst_order; no right axis), grouped-columns and grouped-box (indexed data: one numeric y column split by one or two group columns given in group, required; the first group along the X axis, the second one plot per level; the mean of each group as columns, see group_error, or a box per group; no right axis), interval-plot (the mean of each y column with an error bar, see interval_error and interval_level; no right axis), pareto (one y column, text or numbers: the count of each distinct value as columns, most frequent first, with the cumulative percent on a right axis of 0 to 100; no right axis of its own to add), scatter-matrix (every pair of 2 to 8 y columns in an n x n grid of layers, names on the diagonal; options matrix_display, matrix_diagonal, matrix_gap, matrix_names, matrix_fit, matrix_r, matrix_adj_r2, matrix_ellipse; no right axis), kde-2d (the 2D kernel density of one y column against its x column as filled contours with a colour scale; options kde_method, kde_density, kde_grid, kde_points, kde_interpolate, kde_type, kde_x_min, kde_x_max, kde_y_min, kde_y_max, kde_matrix; no right axis), ... (the names of argos plot --template). Default: what the data suggests.",
                        ),
                    ),
                    ("book", s(BOOK)),
                    ("sheet", s(SHEET)),
                    ("y", strs("Y columns. Default: the sheet's Y columns.")),
                    ("y2", strs("Columns on the right Y axis (double-Y).")),
                    ("graph", s("Style this existing graph instead of making one.")),
                    (
                        "group",
                        s(
                            "Parallel plots: the group column of parallel-index (default: the first text column), or the numeric colour column of parallel (default: the last y column; none = one colour); for treemap and sunburst the category columns, comma-separated, first = top level or innermost ring (default: the text columns of the sheet); for grouped-columns and grouped-box one or two group columns (required), the first on the X axis; for piper the text column of sample names listed in the legend (default: no legend).",
                        ),
                    ),
                    ("panels", panels),
                    (
                        "overlay_files",
                        strs(
                            "Import each file and overlay its Y columns in one graph (not with book, sheet or graph).",
                        ),
                    ),
                    ("style", style_schema()),
                    (
                        "options",
                        crate::bridge::schema(
                            &crate::bridge::subcommand(&["plot"]).expect("plot command"),
                            &crate::bridge::session_filter("plot"),
                        ),
                    ),
                    (
                        "size",
                        obj(
                            vec![("width_in", n("Page width in inches.")), ("height_in", n("Page height in inches."))],
                            &[],
                        ),
                    ),
                ],
                &[],
            ),
            example: json!({"template": "line", "y": ["B"], "style": {"x_title": "E / V", "y_title": "I / A"}}),
        },
        Def {
            name: "merge_graphs",
            description: "Arrange existing graphs into one new graph. Source graphs are kept by default. Returns the new graph name for export_graph.",
            read_only: false,
            mutates: true,
            headless_only: false,
            schema: obj(
                vec![
                    ("graphs", strs("At least two distinct graph names, in grid order. Use graphs or all_graphs.")),
                    ("all_graphs", b("Use every graph in project order. Default: false.")),
                    ("rows", t("integer", "Number of rows. Default: automatic.")),
                    ("cols", t("integer", "Number of columns. Default: automatic.")),
                    (
                        "gap",
                        number_list(2, "Horizontal and vertical gaps as percentages of the page. Default: [5, 5]."),
                    ),
                    ("margins", number_list(4, "Left, right, top and bottom margins as percentages of the page.")),
                    ("page_size", number_list(2, "Width and height in inches. Default: [11.41, 7.973].")),
                    ("portrait", b("Turn the longer side of the page upright. Default: false.")),
                    ("keep_aspect", b("Keep each source panel's aspect ratio. Default: false.")),
                    (
                        "group_sources",
                        b(
                            "Use one cell per source graph. If false, each independent layer and its linked layers get a cell. Default: true.",
                        ),
                    ),
                    ("rearrange", b("Arrange panels on the grid. If false, keep the original frames. Default: true.")),
                    (
                        "add_extra_layers",
                        b(
                            "Add one independent blank layer per vacant grid cell. With group_sources they stand at the default layer position, as in Origin; without it, in their cells. Default: false.",
                        ),
                    ),
                    (
                        "link",
                        b(
                            "Link later panels to the first in position when their existing layer links allow it. Default: false.",
                        ),
                    ),
                    (
                        "share_x",
                        b("Also link the X scales to the first layer where possible. Implies link. Default: false."),
                    ),
                    ("hide_inner", b("Hide labels, titles and ticks at touching inner edges. Default: false.")),
                    (
                        "text_scale",
                        json!({
                            "anyOf": [{"enum": ["auto", "keep"]}, {"type": "number", "minimum": 0.05, "maximum": 20}],
                            "description": "Text size: auto, keep, or a numeric multiplier. Default: auto."
                        }),
                    ),
                    (
                        "remove_sources",
                        b("Remove the source graph windows only after a successful merge. Default: false."),
                    ),
                ],
                &[],
            ),
            example: json!({"graphs": ["Graph1", "Graph2"], "cols": 1, "gap": [5, 0], "share_x": true, "hide_inner": true}),
        },
        Def {
            name: "export_graph",
            description: "Render a graph to a file (png, svg, pdf, eps, tiff, emf, jpg, bmp) and/or return it as a PNG image to look at. With graphs or all_graphs, several graphs go into one multi-page PDF, one page per graph (at most 500).",
            read_only: false,
            mutates: false,
            headless_only: false,
            schema: obj(
                vec![
                    ("graph", s("Graph name. Default: the only graph.")),
                    (
                        "graphs",
                        strs(
                            "Several graph names, one PDF page each in this order (not with graph). Needs a .pdf path; return_image must not be true. At most 500 pages per call.",
                        ),
                    ),
                    ("all_graphs", b("Every graph of the project, in project order, as with graphs (not with graph).")),
                    ("path", s("File to write; the extension picks the format.")),
                    (
                        "format",
                        en(
                            &["png", "svg", "pdf", "eps", "tiff", "emf", "jpg", "bmp"],
                            "Format; default: the extension of path, else png.",
                        ),
                    ),
                    ("dpi", n("Resolution, 36 to 1200 (default 300).")),
                    ("width", s("Image width with unit: 3.5in, 9cm, 800px or 50%.")),
                    ("height", s("Image height with unit.")),
                    ("margin", en(&["auto", "border", "tight", "page", "tight-in-page"], "Margin mode.")),
                    ("return_image", b("Also return the PNG as an image (default: true when path is absent).")),
                ],
                &[],
            ),
            example: json!({"graph": "Graph1", "path": "out/cv.png", "dpi": 300, "return_image": true}),
        },
        Def {
            name: "export_data",
            description: "Write a sheet as delimited text (comma for csv, tab for tsv) or as an Excel .xlsx workbook.",
            read_only: false,
            mutates: false,
            headless_only: false,
            schema: obj(
                vec![
                    ("book", s(BOOK)),
                    ("sheet", s(SHEET)),
                    ("path", s("File to write.")),
                    (
                        "format",
                        en(
                            &["csv", "tsv", "xlsx"],
                            "Default: xlsx for .xlsx, tabs for .tsv and .txt, commas otherwise.",
                        ),
                    ),
                    ("all_sheets", b("xlsx only: write every sheet of the workbook (default: one sheet).")),
                ],
                &["path"],
            ),
            example: json!({"path": "out/book1.csv"}),
        },
        Def {
            name: "list_analysis_tools",
            description: "Every analysis tool analyze accepts (all the tools of `argos analyze`), with their options, types and defaults. Tools marked bridged also carry a JSON Schema.",
            read_only: true,
            mutates: false,
            headless_only: false,
            schema: obj(vec![], &[]),
            example: json!({}),
        },
        Def {
            name: "analyze",
            description: "Run an analysis tool on Y columns: any tool of `argos analyze` (integrate, smooth, fft_filter, ttest, anova, mannwhitney, histogram, normality, corr, ...). Results go to new columns next to the input or to a new sheet; the reply says where and carries any table. Names are snake_case; options are keys of list_analysis_tools (snake_case or kebab-case).",
            read_only: false,
            mutates: true,
            headless_only: false,
            schema: obj(
                vec![
                    ("tool", s("Tool name from list_analysis_tools.")),
                    (
                        "options",
                        json!({"type": "object", "description": "The tool's options (see list_analysis_tools)."}),
                    ),
                    ("book", s(BOOK)),
                    ("sheet", s(SHEET)),
                    ("columns", strs("Y columns to work on. Default: the sheet's Y columns.")),
                    ("rows", s(ROWS)),
                    ("x_range", s(XRANGE)),
                    (
                        "output",
                        en(
                            &["next_to_input", "new_sheet"],
                            "Where per-row results go (default: next_to_input). Tables use their own destinations. Sort and filter require next_to_input.",
                        ),
                    ),
                ],
                &["tool"],
            ),
            example: json!({"tool": "integrate", "options": {"cumulative": true}, "columns": ["B"], "x_range": "0.2:0.6"}),
        },
        Def {
            name: "sort_sheet",
            description: "Sort the rows of a sheet by a column.",
            read_only: false,
            mutates: true,
            headless_only: false,
            schema: obj(
                vec![
                    ("book", s(BOOK)),
                    ("sheet", s(SHEET)),
                    ("key", s("Column to sort by.")),
                    ("descending", b("Sort from large to small.")),
                ],
                &["key"],
            ),
            example: json!({"key": "A", "descending": false}),
        },
        Def {
            name: "append_sheets",
            description: "Append Worksheet: several sheets of a workbook become one new sheet, side by side (by column, the default) or one below the other (by row), with a source label row or column. Refusals: fewer than two sheets; a sheet that does not exist; a sheet without columns; end_of_column with an identifier, by column or common_only; no common column; an index that is not number:number; a result above 5,000,000 rows or 10,000 columns. One undo step.",
            read_only: false,
            mutates: true,
            headless_only: false,
            schema: obj(
                vec![
                    ("book", s(BOOK)),
                    (
                        "sheets",
                        strs(
                            "Sheet names in the order of the result. One name for each item. `[Book2]Sheet1` names a sheet of another workbook. Default: every sheet of the workbook.",
                        ),
                    ),
                    (
                        "by",
                        en(&["column", "row"], "column: the sheets side by side (default); row: one below the other."),
                    ),
                    (
                        "end_of_column",
                        b(
                            "By row: each column's data goes right after the end of the same column of the sheet before. Allows no identifier.",
                        ),
                    ),
                    (
                        "match_names",
                        b("By row: columns with the same long name (else the same short name) go together."),
                    ),
                    (
                        "common_only",
                        b(
                            "Keep only the columns that all sheets have, by name (long name, else short name). By row they also go together by name.",
                        ),
                    ),
                    (
                        "identifier",
                        en(
                            &["none", "range", "book", "sheet", "index", "label"],
                            "What names each sheet (default: sheet, or none with end_of_column). range is [Book1]Sheet1; label is the long name.",
                        ),
                    ),
                    ("index", s("With identifier index: start:increment, for example 0:0.5 (default 1:1).")),
                    ("identifier_first", b("By row: the identifier column goes first instead of last.")),
                ],
                &[],
            ),
            example: json!({"sheets": ["Sheet1", "Sheet2"], "by": "row", "match_names": true}),
        },
        Def {
            name: "filter_sheet",
            description: "Keep the rows of a sheet for which a formula is true, in a new sheet unless in_place.",
            read_only: false,
            mutates: true,
            headless_only: false,
            schema: obj(
                vec![
                    ("book", s(BOOK)),
                    ("sheet", s(SHEET)),
                    ("condition", s("Formula, for example col(B)>0.5.")),
                    ("in_place", b("Remove the other rows from the sheet itself.")),
                ],
                &["condition"],
            ),
            example: json!({"condition": "col(B)>0.5"}),
        },
        Def {
            name: "list_fit_models",
            description: "The built-in fit functions with their parameters, and the special model names.",
            read_only: true,
            mutates: false,
            headless_only: false,
            schema: obj(vec![("category", s("Only this category."))], &[]),
            example: json!({"category": "Peak"}),
        },
        Def {
            name: "fit",
            description: "Fit a model to Y columns (one fit per column), compare two models, rank models, fit globally or regress on several columns. Results go to new sheets; the reply has parameters, errors and statistics. A fit is all or nothing: if the plot file cannot be written, the fit is undone.",
            read_only: false,
            mutates: true,
            headless_only: false,
            schema: obj(
                vec![
                    (
                        "model",
                        s("linear, linearx, poly:N or a built-in function name (list_fit_models). Default linear."),
                    ),
                    ("formula", s("Fit this formula instead of model; its parameters are in params.")),
                    ("params", strs("Parameter names of formula.")),
                    ("fdf", s("An Origin .FDF file that defines the function (under an allowed folder).")),
                    ("book", s(BOOK)),
                    ("sheet", s(SHEET)),
                    ("y", strs("Y columns to fit. Default: the sheet's Y columns.")),
                    ("rows", s(ROWS)),
                    ("x_range", s(XRANGE)),
                    ("init", numbers.clone()),
                    ("fix", numbers),
                    ("bounds", fit_bounds),
                    ("weighting", en(&["none", "instrumental", "statistical", "direct"], "How points are weighted.")),
                    ("yerr", strs("Error or weight columns for instrumental or direct weighting.")),
                    ("xerr", s("X error column (linearx, or algorithm odr).")),
                    (
                        "xerr_method",
                        en(
                            &["york", "fv", "deming"],
                            "Computation method of linearx (default york). FV and Deming follow Origin's help, not measured; Deming needs no X-error column and no weighting.",
                        ),
                    ),
                    (
                        "xy_correlation",
                        n("York only: correlation between the X and Y errors, from -1 to 1 (default 0)."),
                    ),
                    (
                        "sd_x",
                        n(
                            "Deming only: standard deviation of X, above 0 (default 1; only the ratio with sd_y matters).",
                        ),
                    ),
                    ("sd_y", n("Deming only: standard deviation of Y, above 0 (default 1).")),
                    (
                        "algorithm",
                        en(
                            &["lm", "simplex", "odr"],
                            "Iteration algorithm of a nonlinear fit (default lm). odr fits one curve with errors in x (xerr) and y (weighting, yerr).",
                        ),
                    ),
                    ("confidence", n("Confidence level of parameter limits, between 0 and 1 (default 0.95).")),
                    ("bands", en(&["none", "confidence", "prediction", "both"], "Bands around the curve.")),
                    ("band_level", n("Band level in percent (default 95).")),
                    (
                        "max_iterations",
                        t(
                            "integer",
                            "Iteration limit (default 400; with rank 100, as in Origin, but 400 with algorithm odr).",
                        ),
                    ),
                    ("tolerance", n("Convergence tolerance (default 1e-9).")),
                    (
                        "rout",
                        n("Robust fit with ROUT outlier removal at this false discovery rate Q in percent (e.g. 1)."),
                    ),
                    (
                        "mask_outliers",
                        b(
                            "Mask the outliers that rout leaves out, in the Y column: graphs draw them in the mask colour (default false; needs rout).",
                        ),
                    ),
                    (
                        "scale_errors",
                        b(
                            "Scale parameter errors with the reduced chi-square (default true). false is refused for linearx.",
                        ),
                    ),
                    (
                        "covariance_matrix",
                        b("Add the parameters' covariance matrix to the parameter sheet (default false)."),
                    ),
                    (
                        "correlation_matrix",
                        b("Add the parameters' correlation matrix to the parameter sheet (default false)."),
                    ),
                    (
                        "find_x",
                        json!({"type": "array", "items": {"type": "number"},
                            "description": "Find X from Y on the fitted (standard) curve: Y values. [] makes the sheet without values. The reply has the results under found."}),
                    ),
                    (
                        "find_y",
                        json!({"type": "array", "items": {"type": "number"},
                            "description": "Find Y from X on the fitted curve: X values."}),
                    ),
                    (
                        "find_x_columns",
                        t("integer", "X values given per Y value when the curve meets it more than once (default 1)."),
                    ),
                    ("find_limits", b("Add 95 % confidence limits to find_x and find_y (default false).")),
                    ("residual_analysis", residual_analysis()),
                    ("compare_with", s("Compare model with this model (F-test, AIC, BIC).")),
                    ("rank", strs("Rank these built-in functions on the data.")),
                    ("global", obj(vec![("share", strs("Parameters shared by all columns."))], &[])),
                    (
                        "concatenate",
                        b(
                            "Join all the columns into one data set and fit it once (default false). Not with global, regress, compare_with, rank or surface fits.",
                        ),
                    ),
                    ("regress", strs("Multiple linear regression of the first y on these X columns.")),
                    ("plot", s("Also render the first fit as an image at this path.")),
                    (
                        "options",
                        crate::bridge::schema(
                            &crate::bridge::subcommand(&["fit"]).expect("fit command"),
                            &crate::bridge::session_filter("fit"),
                        ),
                    ),
                ],
                &[],
            ),
            example: json!({"model": "Gauss", "y": ["B"], "x_range": "0.2:0.6", "init": {"xc": 0.4}, "bounds": {"w": [0, null]}}),
        },
        Def {
            name: "list_simulate_functions",
            description: "The built-in functions that simulate_curve can draw, with each parameter's starting value (the value used when a parameter is not given).",
            read_only: true,
            mutates: false,
            headless_only: false,
            schema: obj(vec![("category", s("Only this category."))], &[]),
            example: json!({"category": "Peak Functions"}),
        },
        Def {
            name: "simulate_curve",
            description: "Simulate Curve: the values of a built-in fit function (list_simulate_functions) for chosen parameter values, at X values from a range (from, to, points, linear or log spacing) or from a column (x_of). The X and Y columns go to a new sheet of the workbook (Simulate1, ...); plot also draws a graph, image also writes it as a picture. Parameters not given keep their starting values.",
            read_only: false,
            mutates: true,
            headless_only: false,
            schema: obj(
                vec![
                    ("function", s("Built-in fit function name, case does not matter. Default Gauss.")),
                    (
                        "params",
                        json!({"type": "object", "additionalProperties": {"type": "number"},
                            "description": "Parameter values by name, for example {\"xc\": 5, \"w\": 2}."}),
                    ),
                    (
                        "from",
                        t(
                            "number",
                            "First X value (default: the function's range in Origin's Simulate Curve window, Gauss -1). Above to gives falling X.",
                        ),
                    ),
                    ("to", t("number", "Last X value (default: the function's, Gauss 5).")),
                    ("points", t("integer", "Number of X values, 2 to 1000000 (default 200).")),
                    ("log", b("Space the X values evenly on a logarithmic scale; from and to must be positive.")),
                    (
                        "x_of",
                        s(
                            "Use the X values of this column instead of a range. Cannot be combined with from, to, points or log; the call is refused.",
                        ),
                    ),
                    ("book", s(BOOK)),
                    ("sheet", s("Sheet that x_of is looked up in. Default: the active sheet.")),
                    ("plot", b("Also draw the curve in a new graph.")),
                    ("image", s("Also render the curve as an image at this path (implies plot).")),
                    ("values", b("Put the X and Y values in the reply (default true up to 1000 points).")),
                ],
                &[],
            ),
            example: json!({"function": "Gauss", "params": {"xc": 5, "w": 2, "A": 4}, "from": 0, "to": 10, "points": 101, "plot": true}),
        },
        Def {
            name: "simulate_surface",
            description: "Simulate Surface: XYZ data of one of Origin's 22 surface functions (Chebyshev2D, Cosine, DoseResp2D, Exponential2D, Extreme2D, ExtremeCum, Fourier2D, Gauss2D, Gaussian2D, GaussCum, LogisticCum, LogNormal2D, Lorentz2D, Parabola2D, Plane, Poly2D, Polynomial2D, Power2D, Rational2D, RationalTaylor, Voigt2D, Voigt2DMod) on a grid, X changing fastest, as X, Y and Z columns of a new sheet (SimulateSurface1, ...). Parameters, ranges (default 20 points each) and noise not given are the values of Origin's window for the function (Gauss2D: -1 to 1, noise 10 %). Noise is a percentage of the mean of Z from a seeded generator.",
            read_only: false,
            mutates: true,
            headless_only: false,
            schema: obj(
                vec![
                    ("function", s("Surface function name, case does not matter. Default Gauss2D.")),
                    (
                        "params",
                        json!({"type": "object", "additionalProperties": {"type": "number"},
                            "description": "Parameter values by name, for example {\"xc\": 0.5, \"w1\": 0.2}."}),
                    ),
                    ("x_min", t("number", "X minimum (default: the function's range in Origin's window).")),
                    ("x_max", t("number", "X maximum.")),
                    ("x_points", t("integer", "Number of X points, at least 2 (default 20).")),
                    ("y_min", t("number", "Y minimum (default: the function's range).")),
                    ("y_max", t("number", "Y maximum.")),
                    ("y_points", t("integer", "Number of Y points, at least 2 (default 20).")),
                    (
                        "noise",
                        t(
                            "number",
                            "Noise level in percent of the mean of Z (default: the function's, 10 for Gauss2D, Gaussian2D, Voigt2D and Voigt2DMod, else 0).",
                        ),
                    ),
                    ("seed", t("integer", "Seed of the noise (default 1).")),
                    ("book", s(BOOK)),
                    ("values", b("Put the X, Y and Z values in the reply (default true up to 1000 points).")),
                ],
                &[],
            ),
            example: json!({"function": "Gauss2D", "params": {"xc": 0.2}, "x_points": 10, "y_points": 10, "noise": 0}),
        },
        Def {
            name: "batch_process",
            description: "Batch Processing (File > Batch Processing..., argos batch): one new workbook per data file from a saved workbook or analysis template (.argosbooktemplate); the file's columns fill the template's data columns and the template's analysis runs and formulas run again on them. With summary, a new Batch Summary book stacks the rows of that template sheet of every book, led by a column of file names (identifier); delete_books then removes the books made. A file that cannot be read is listed in errors; the others are processed. Only the first sheet read from each file fills the template: rows that non_numeric new-sheet puts on a second sheet and the further sheets of excel.sheets are not used. Each book lists the reader's warnings, such as rows cut out by non_numeric stop.",
            read_only: false,
            mutates: true,
            headless_only: false,
            schema: obj(
                vec![
                    ("files", strs("Data files, folders or wildcards (in the file name); one workbook each.")),
                    ("template", s("The workbook or analysis template file (.argosbooktemplate).")),
                    ("summary", s("The template sheet whose rows from every book are stacked in a new summary book.")),
                    ("identifier", s("Name of the summary's first column, the file names. Default Dataset.")),
                    ("delete_books", b("Delete the books made once the summary holds their rows (needs summary).")),
                    ("format", en(&["auto", "chi", "ascii"], "Which reader.")),
                    ("ascii", ascii),
                    ("chi", chi),
                    ("excel", excel),
                ],
                &["files", "template"],
            ),
            example: json!({"files": ["runs/*.csv"], "template": "templates/Assay.argosbooktemplate", "summary": "Data"}),
        },
    ]
}

/// Checks an example against a schema: required fields, known fields and basic types. The
/// schemas use only these features.
#[cfg(test)]
pub fn check(schema: &Value, value: &Value, at: &str) -> Result<(), String> {
    let ty_ok = |ty: &str, v: &Value| match ty {
        "string" => v.is_string(),
        "number" => v.is_number(),
        "integer" => v.is_i64() || v.is_u64(),
        "boolean" => v.is_boolean(),
        "array" => v.is_array(),
        "object" => v.is_object(),
        "null" => v.is_null(),
        _ => false,
    };
    if let Some(ty) = schema.get("type") {
        let ok = match ty {
            Value::String(t) => ty_ok(t, value),
            Value::Array(ts) => ts.iter().filter_map(Value::as_str).any(|t| ty_ok(t, value)),
            _ => true,
        };
        if !ok {
            return Err(format!("{at}: {value} is not of type {ty}"));
        }
    }
    if let Some(choices) = schema.get("enum").and_then(Value::as_array)
        && !choices.contains(value)
    {
        return Err(format!("{at}: {value} is not one of {choices:?}"));
    }
    if let Some(alts) = schema.get("oneOf").and_then(Value::as_array)
        && !alts.iter().any(|a| check(a, value, at).is_ok())
    {
        return Err(format!("{at}: {value} matches none of the alternatives"));
    }
    if let (Some(props), Some(map)) = (schema.get("properties").and_then(Value::as_object), value.as_object()) {
        for req in schema.get("required").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            if !map.contains_key(req) {
                return Err(format!("{at}: missing required field {req}"));
            }
        }
        for (k, v) in map {
            match props.get(k) {
                Some(s) => check(s, v, &format!("{at}.{k}"))?,
                None => return Err(format!("{at}: unknown field {k}")),
            }
        }
    }
    if let (Some(items), Some(list)) = (schema.get("items"), value.as_array()) {
        for (i, v) in list.iter().enumerate() {
            check(items, v, &format!("{at}[{i}]"))?;
        }
    }
    if let (Some(extra), Some(map)) = (schema.get("additionalProperties").filter(|a| a.is_object()), value.as_object())
    {
        for (k, v) in map {
            check(extra, v, &format!("{at}.{k}"))?;
        }
    }
    Ok(())
}
