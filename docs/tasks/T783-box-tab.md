# T783: The Box tab of box charts

**Status:** done 2026-12-24, part of Origin's tab left (see below).
**Size:** L.

## Goal

A box chart could show one kind of box: the quartiles, whiskers to the last value within 1.5 interquartile ranges, crosses
and a mean symbol. Origin lets the user choose what the box and the whiskers stand for, the shape of the box, symbols at
percentiles, the look of outliers, lines from box to box, the width and bars in place of boxes. The defaults, measured in
Origin 2016 (`docs/spec/graphing.md`, section 14.15), stay as they are.

## Origin facts

From OriginLab's help and its published pictures. Nothing here was checked in a running Origin.

- [W:origin-help/pd-dialog-box-tab]: the types, the styles, the lists of ranges for the box and the whisker, the notch at
  median -/+ 1.58 x IQR / sqrt(n), the bar with its value and its error bar above or below the top of the bar, the width by
  sample size.
- [W:origin-help/pd-dialog-percentile-tab]: symbols at Max, 99 %, Mean, Median, 1 %, Min and a custom P and 100 - P.
- [W:origin-help/pd-dialog-boxchartoutliers-tab]: extreme values, more than 3 interquartile ranges from the box.
- [W:origin-help/pd-dialog-boxchartconline-tab]: lines through the means, medians and percentiles, within a subgroup.
- [W:origin-help/pd-dialog-spacing-tab], [W:origin-help/interval-plot], [W:origin-help/create-box-chart].
- Read off the pictures: each notch cuts 3/8 of the box width; an I-shaped box is its horizontal lines with the whisker
  running through; the Outlier range is counted from the quartiles whatever the box stands for; a width of 100 % is 0.8 of
  the spacing.

## What it does now

- Plot Details of a box chart: the Box tab has Type (Box or Bar), Style, Box Range, Whisker Range, median and mean line,
  crosses and width. New tabs Percentile, Outliers and Connect Lines. A change is made on every box of the layer and is one
  undo step.
- `argos plot -t box` and `-t grouped-box`, `argos plot --graph` and `argos export`: `--box-style`, `--box-range`,
  `--whisker-range`, `--box-width`, `--box-bar`, `--box-error`, `--box-percentiles`, `--box-outliers`, `--box-connect`. The
  MCP `plot` tool has the same settings. A wrong value or a graph without a box chart is refused and nothing is made.
- The error bar of a bar stands on its top. SD, SE, a constant and the confidence interval are a distance from the top;
  percentiles and the like stay at their places. A bar of N, a sum, an SD or an SE starts without an error bar and takes
  only a distance.
- The brackets of a comparison plot stand above the chosen ranges and above the bars.
- The settings are saved with the project. Old files open as before, and a chart with the defaults draws as before, on a
  logarithmic axis too.
- The rules, the table of ranges and the list of what is not measured: `docs/spec/graphing.md`, section 14.36.

## How it was checked

- `crates/calc/tests/it/boxstats_reference.rs`: every range, the notch and every bar value against numpy and scipy
  (`tools/boxstats-ref.py`) to 1e-12.
- `crates/plot/src/box_form_tests.rs`: the drawn places of boxes, notches, whiskers, symbols, lines and bars, missing
  values, equal values, a log axis, grouped charts, and the unchanged default. The golden pictures did not change.
- 60 pairs of columns (equal values, values at and below zero, one value, outliers) were drawn with the defaults by the
  program before and after this task, on a linear and on a log axis: the same pictures. The files are the same too, but
  for an empty path that is no longer written where a log axis shows no line of a box.
- `crates/plot/src/brackets.rs`: brackets above wide boxes, sum bars and connect lines.
- `crates/cli/tests/it/box_form.rs`, `crates/mcp/tests/it/box_form.rs`: the options, the saved form, the refusals.
- `crates/app/src/app/ui_tests/distribution_look.rs`: the controls are clicked, every box of the layer changes, Undo.
- Pictures of nine forms were looked at beside OriginLab's published pictures.

## Left

- Not measured in Origin: every setting other than the default. Argos's own choices are listed in section 14.36.
- Data beside or in place of the box (the other types of the list), half boxes, binned or jittered data points.
- Box width and X position from column label rows, labels of the boxes, Connect Data Points.
- Line styles of their own for whiskers, caps, median and mean; a gap to a symbol; transparency of single parts.
- A legend of the parts of a box and of the box scale; the interval plot themes.
- `.opj` files: the places of these settings are not known, so an imported box chart keeps the defaults, and a saved one
  is written as plain columns as before.
