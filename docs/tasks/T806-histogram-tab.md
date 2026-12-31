# T806: the Data and Distribution tabs of a histogram

**Status:** done 2026-12-25 (not compared with Origin); the curve's Y range, Hide Bins and the curve's line done 2026-12-31 (not compared with Origin; review fixes: round ends for dashes, Hide Bins and the legend only with a drawable curve (2026-12-31))
**Size:** M

## Goal

A histogram could only show counts, offered two of Origin's ten distribution curves, and had no control of its bins
in the window or on the command line. Build Data Height, Binning Scale Type, bin size and number, and all ten curves.

## Origin facts

From OriginLab's help: `origin-help/pd-dialog-data-tab` (Data Height: Count, Relative Frequency = count / total,
Density = relative frequency / bin width; Linear, Log10, Log2, Ln, the X axis takes the scale; bin size or number,
begin, end), `origin-help/pd-dialog-distribution-tab` (the ten curves and their parameters; not fitted, the means
coincide and two parameters use the SD; Auto box per parameter; Show Parameter Table; Fill to Base) and
`quick-help/histogram-relative-frequency`. No measured Origin case covers these; the automatic bin rule
(suite `autobin`) is unchanged.

## How it was checked

- Heights and log bins against `numpy.histogram` with `linspace` and `logspace` edges.
- Estimates and densities of the nine parametric curves against `scipy.stats` (1e-10).
- CLI test, UI tests that click and type on the two tabs, and pictures of three plots.
- The Gamma density of a large shape against mpmath (50 digits).

## What it does now

Plot Details of a histogram has a Data tab and a Distribution tab; `argos plot` and MCP have `--hist-*`. The rules
and Argos's choices are in graphing spec 14.37.

## Fixed after review

A typed bin size such as 0.5 crashed (its first key asked for endless bins); a missing estimate was stored as
infinity; `--hist-begin nan` wrote an empty plot; Gamma was rounding noise on shifted data; a log scale reached only
one panel of a grouped histogram; a change of curve dropped the imported bin-width rule; small numbers showed as 0;
the dialog estimated from all rows of a plot that shows only some. The number boxes showed 8 digits, so values
far from zero read wrong and leaving a box stored the rounded number (now 15). A negative `--hist-bins`,
`--hist-bandwidth` or `--hist-extend` given as its own word now reaches the range check. CLI refusals now name the cause: too many
`--hist-params` values (with both counts), Binomial trials below the mean, and the log base by its scale name.
A column without numbers is now refused as such, not as a case of the logarithmic bins.

## Left

- A plain `argos plot -t histogram` of a column without numbers writes an empty plot and exits 0, as the scatter,
  line, box and violin templates do; only the `--hist-*` options are refused there.
- Scale to Maximum, the curve's fill colour, Bin Worksheet.
- Data height and curves in the Grouped Histogram window (they are set afterwards in Plot Details).
- The estimates of the dialog and the CLI do not follow a Graph Slicer or Browser Graph.
- Not measured: the Y range with a curve (the cap of three bars is Argos's choice), Hide Bins, the estimators, the automatic bins on a log scale, the range with a number of bins, the look of
  the table and fill, the default Extend.
