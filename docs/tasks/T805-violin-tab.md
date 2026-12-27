# T805: Violin settings of the Distribution tab

**Status:** working 2026-12-26 (round 4; not yet merged).
**Size:** M.

## Goal

Origin's Plot Details Distribution tab for violins: Split Violin, Scale (Count, Width, Area), Scale to Maximum, the
bandwidth rule and Extend, and Inner Split by. Graphing spec 14.22 says these were not done.

## Origin facts

From OriginLab's published help (not measured in Origin; the help gives no default values):

- "The (Plot Details) Distribution Tab": Curve Type Kernel Smooth; Bandwidth Scott, Silverman, k*SD or Custom;
  Extend (%bandwidth) moves the end points by that share of the bandwidth; Scale Count, Width or Area; Scale to
  Maximum(%) doubles the amplitude at 200; Inner Split by (2 Levels Only) with Scale within Plot/Panel.
- "Violin Plot": Split Violin needs at least two columns, and the last one holds exactly two categories.

## What it does now

- Plot Details > Distribution tab of a violin: Curve Type, Bandwidth (with k and Custom value), Extend, Scale, Scale to
  Maximum, Inner Split by (only columns of the sheet with exactly two levels), Scale within Plot/Panel and the two
  colours of the halves. The settings go to every violin of the layer; undo works.
- Scale: Width (the default, as before), Count (the widest part in proportion to the number of values) and Area (every
  curve with the area of the largest; the layer keeps the Width-mode widest part, also with Scale within Plot/Panel).
- Scale to Maximum sets the amplitude; Extend and the bandwidth rules are passed to the density of `argos-calc`.
- Split Violin (template `split-violin`, Plot > Statistics > Split Violin): the last selected column must hold exactly
  two levels; the left half is the first level, the right half the second. Other numbers of levels are refused with
  the reason.
- CLI: `argos plot --violin-bandwidth --violin-extend --violin-scale --violin-scale-max --violin-split
  --violin-scale-within`. MCP: the same keys in the style (`violin_bandwidth` and so on).
- A default style is not written to the file, so old files and the golden violin drawing do not change.
- Split Violin from the menu: the selected columns go to the project unfiltered, in selection order; a text column of
  two levels last makes the split. With no column selected or only data columns, the project refuses with the reason.
- The legend of split violins has a row for each of the two levels in the split colours, once for all violins with the
  same levels and colours. Other plots keep their rows. The rows are lines of the automatic legend text
  (`\l(1,m1) %(1,m1)`), so title, columns, position and editing work as in every legend.
- The split column belongs to one sheet. An added violin takes the split column of a violin of its own sheet or none;
  "Use this style for all plots" and the dialog change it only for the violins of the sheet of the plot being edited
  (None too); violins of other sheets keep theirs.
- A half, or an unsplit violin, with one value or equal values has no curve; it shows a short tick at the median (Quartile and Stick variants).
- An own legend text with the two level lines shows the plot's name when the violin is no longer split; Update Legend
  drops these lines. Update Legend keeps own lines with a full number (`\l(1.1)`) and of plots that a stock multi-Y legend
  does not list.
- Deleting the split column clears it: the violin is drawn unsplit. A split column of another sheet (only by hand in a
  file) draws no halves, and the tab shows "(not in this sheet)".
- The Inner Split test of a column scans it only until a third level is seen; a refusal says "three or more levels", in the
  command line and from the menu (a column of 100 000 different texts took 26 seconds before).
  The Distribution tab makes the list of columns only while the list is open.
- CLI: `--violin-scale-within` works with a template that already splits (Split Violin); a half violin refuses
  `--violin-split` and `--violin-scale-within` with the reason.
- The help's own dialog picture for a violin shows Scale Count, Scale to Maximum at 100 and Extend Auto. This is a hint
  about the defaults only, not confirmed; Argos keeps its own defaults (Width, Scale to Maximum 100, Extend 200).

## How it was checked

- `crates/plot/src/violin_scale_tests.rs`: widths of the three Scale modes (equal widest part; Count ratio 12/40; equal
  areas in Area mode to 1e-9), Scale to Maximum at 200, the Extend end points against the data range plus the
  bandwidth, the bandwidth rules, split halves as separate densities, refusal of a column without two levels,
  Scale within Plot.
- The density under all of this is the one of `argos-calc`, checked against scipy (`tools/kde-ref.py`,
  `crates/calc/tests/it/scipy_kde.rs`). The drawn half widths of all three scales, with and without Scale within Plot, and
  of all bandwidth rules were also recomputed with scipy from the SVG once; that comparison is not a committed test.
- `crates/cli/tests/it/violin.rs`: the settings saved for every violin, Split Violin with its two-level rule, and the
  option checks.
- `crates/app/src/app/ui_tests/violin.rs`: the Distribution tab controls with undo; Split Violin from the Plot menu (it
  clicks the menu item: data columns alone are refused, the text column of two levels last makes the split); deleting
  the split column.
- `violin_scale_tests.rs`: the legend rows and their colours for split violins alone, with a title, in two columns, with
  a scatter or an unsplit violin, with two sets of colours, and in a text of one's own; the tick of a half with one
  value; a violin of another sheet keeps no split column, and draws no halves from a column of another sheet.
- `crates/core/src/violin_style.rs`: the level count stops at three; the split column a new violin starts with; the refusal
  of a column of 200 000 different texts.
- `crates/app/src/app/ui_tests/violin.rs`: every control of the tab in one undo step; violins of two sheets with the
  Inner Split list; "Use this style for all plots" and Layer Contents with a second sheet.
- `crates/cli/tests/it/violin.rs`: the refusal of a column with three or more levels; `--violin-scale-within` with
  `-t split-violin` alone; half violins refuse the split options.

## What is left

- Not measured: the default Scale, Extend and Scale to Maximum of Origin, whether Count uses the values of the whole
  violin or of each bin, and where Origin puts the colours of the halves when Fill is by point.
- When a violin has no usable rows, the X axis is too short for the violins that follow. Older than this task.
- The Fill of a violin in Plot Details (the fill colour is still Argos's), curve types other than kernel smooth, the
  curve next to a box, violins from binned data, grouped violins from indexed data.
