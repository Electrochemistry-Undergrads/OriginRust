# T804: Average/Merge Multiple Curves, XYZ Trace Interpolation, crossing deadtime

Status: done 2026-12-25. Size: M.

## Goal

Add what Origin's `avecurves` has and Argos lacked (Merge, Custom X, Follow Curve Trace, B-Spline, SD times 2 and 3),
XYZ Trace Interpolation (`interpxyz`), and the Deadtime Points of Level Crossing.

## Origin facts

Measured earlier (kept): the defaults of the average, the natural spline, the absolute 1e-8 tolerance, the `pts` pairs.
From OriginLab's published pages (user guide "Average Multiple Curves", X-Functions `avecurves`, `interpxyz`,
`levelcrossing`): Method Average or Merge with Sort X None, Ascending (default) or Descending; Averaged X with Custom and
Follow Curve Trace; SD times 2 and 3; three methods of XYZ trace interpolation; the deadtime rule with two pictures.
The only measured B-Spline numbers of `avecurves` are 4.875 at X 0.5 and 17 at X 5.5 (T729).

## How it was checked

- B-Spline: reproduces the two measured numbers (test `b_spline_gives_the_values_measured_in_origin`).
- Merge and Custom: worked by hand, repeated X and missing values included. Merge's unit rule: test
  `merged_columns_keep_a_unit_only_when_every_input_has_it`. Curves with their own X keep every X value
  (test `same_x_of_curves_with_their_own_x_keeps_every_x_value`, from the T729 numbers 0..4 and 0.5..4.5).
- Follow Curve Trace: two loops of radius 1.02 and 0.98 average to the loop; identical curves give trace interpolation's
  own result.
- XYZ trace: constant Z equals the 2D tool; a straight line in space is divided into equal steps.
- Deadtime: a synthetic curve with the pairs and distances of the two published pictures gives #3 to #6 and #1, #3, #5, #7.
- CLI and window tests for each new control; an old saved average reads with the old settings.

## What it does now

The menu item is "Average/Merge Multiple Curves...". The window has Method, Sort X, the two new Averaged X choices, X
Minimum and Maximum, the tolerance, B-Spline and the two SD columns. Mathematics > XYZ has "XYZ Trace Interpolation...".
Level Crossing has "Deadtime Points". Command line: `analyze average --merge --sort` (`--sort` without `--merge` is refused with
"--sort needs --merge"), `--x custom --x-min --x-max`,
`--x trace`, `--method bspline`, `--tolerance`, `--sd2 --sd3`; `analyze xyz-trace-interp`; `level-crossing --deadtime`
MCP offers `average` and `xyz_trace_interp` through its `analyze` bridge, and `level_crossing` takes `deadtime`.

Follow Curve Trace first merges neighbouring points with the same X or the same Y, as trace interpolation does, so
a flat start or end is shortened; the window and `--x trace` say so, and a note names a curve whose end moved. At
most 10,000,000 points can be asked for. The Merged columns take the unit of the inputs only when all of them share it.
`--x same` with curves of their own X keeps every X value of every curve, each averaged over the curves that have a point there.

Choices of ours (spec `analysis-curve-math.md` 1, `analysis-tools.md` 14 and 16.1): the names `MergeResult`, `Merged X`,
`Merged Y`; a deadtime replaces the pairs of `pts`; XYZ trace merges only identical neighbouring points and defaults to
100 points. The published pages disagree on the tolerance rule (relative or absolute) and on the XYZ default (10 or 100).

## Left

- No Extrapolation is not offered: what it does is not described for the one choice where it could matter, and Origin
  2016 refused the argument.
- Not measured: B-Spline on noisy curves, Custom, Follow Curve Trace (also whether `avecurves` merges equal
  neighbours), Merge (order, missing values, names), the SD times
  columns, XYZ trace, the deadtime boundary.
