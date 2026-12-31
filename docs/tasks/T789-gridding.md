# T789: XYZ gridding of scattered points

Status: gridding built (window, command line). Interpolate Z from XY built (window, command line, MCP; not measured against Origin). XYZ Log Gridding is not built.
Size: L

## Goal

Worksheet > Convert to Matrix > XYZ Gridding took only regular grids (and the thin plate spline, for tests).
It now takes scattered points.

## Origin facts

- OriginLab pages: origin-help/xyzgridding-dialog, origin-help/gridmethod-randomspaced,
  origin-help/gridmethod-sparsemissing, x-function/ref/interp2, x-function/ref/xyz2mat.
- Origin's numbers: suite `matrix_grid` (`tools/origin-ref/cases/matrix_grid.json`), tools `xyz_sparse`,
  `xyz_shep`, `xyz_renka`, `xyz_tps`.
- Shepard: `xyz_shep` (q = 13, w = 19, a radius per node) is what the suite measured, and Argos computes it.
  `xyz_shep_nag` (18 and 9, fixed radii) is the routine the window is documented to call; Argos does not have it.
- Kriging's radius and minimum points are those of `originc/ref/ocmath_2d_kriging_scat`: a radius r evaluates a
  place from about `(4 r)^2` points (the page also calls the unit twice the mean distance of two points, which over
  all pairs does not give that number; Argos follows the number), the minimum is per quarter with a growing radius;
  the maximum of 100 points is the default of `XYZ2Mat`.
- Thin plate spline smoothing: `xyz_tps` publishes the factor (s d^2); its default is 0.5, `XYZ2Mat`'s is 0.
- Weighted average: the `interp2` page gives weights 1 / (3 d^2 + 1) within a radius. The gridding page gives 1/r
  with a growing radius. Argos follows the first.

## How it was checked

- `crates/core/tests/it/origin_cases.rs`: the Sparse, Shepard and Renka-Cline cases of `matrix_grid` are no longer
  listed as known.
- `crates/calc/tests/it/gridding.rs`: thin plate spline and Kriging against scipy and numpy solves, exactness,
  planes and quadratics, limits.
- `crates/core/src/matrix_grid.rs` tests: Automatic, duplicates, ranges, large offsets.
- `crates/cli/tests/it/matrix.rs`, `crates/app/src/app/ui_tests/xyz_gridding.rs`.
- Interpolate Z from XY: `crates/core/src/analysis/interp_z.rs` (a plane reproduced by thin plate spline at new
  places and at a data point, alignment of rows with missing values, refusals, the new sheet),
  `crates/cli/tests/it/curves.rs` (`interpolate-z`), `crates/app/src/app/ui_tests/interp_z.rs` (the menu, OK, undo).

## What it does now

See `docs/spec/matrices.md`, sections 5b and 7c. In short: the menu item opens a window with the X, Y and Z
columns, the method (Automatic, Regular, Sparse, Renka-Cline, Shepard, Thin Plate Spline, Kriging, Weighted
Average, Nearest), the size, the method's parameters (also the thin plate spline's smoothing), duplicates, ranges and "No Extrapolation outside Boundary".
`argos matrix convert --xyz --method ...` does the same. Without `--method` the command line still refuses
scattered points. MCP has no matrix conversion tool, so nothing changed there.

## Left

- Interpolate Z from XY: Origin's Spline method of that tool (a smoothing bicubic spline on scattered data) is not
  in Argos; its numbers are not compared with Origin's `interp2`. MCP offers it as `interpolate_z` through its `analyze` bridge, as XYZ Trace Interpolation.
- XYZ Log Gridding.
- The window's preview panel, virtual-matrix output, several Z columns at once.
- Automatic never chooses Sparse (Origin's window is documented to).
- Not measured: see the list in `docs/spec/matrices.md`, section 5b.
