# T789: XYZ gridding of scattered points

Status: gridding built (window, command line). Interpolate Z from XY and XYZ Log Gridding are not built.
Size: L

## Goal

Worksheet > Convert to Matrix > XYZ Gridding took only regular grids (and the thin plate spline, for tests).
It now takes scattered points.

## Origin facts

- OriginLab pages: origin-help/xyzgridding-dialog, origin-help/gridmethod-randomspaced,
  origin-help/gridmethod-sparsemissing, x-function/ref/interp2, x-function/ref/xyz2mat.
- Origin's numbers: suite `matrix_grid` (`tools/origin-ref/cases/matrix_grid.json`), tools `xyz_sparse`,
  `xyz_shep`, `xyz_renka`, `xyz_tps`.
- Shepard: the pages give q = 18 and w = 9. The measured matrices fit q = 13 and w = 19. Argos uses 13 and 19.
- Weighted average: the `interp2` page gives weights 1 / (3 d^2 + 1) within a radius. The gridding page gives 1/r
  with a growing radius. Argos follows the first.

## How it was checked

- `crates/core/tests/origin_cases.rs`: the Sparse, Shepard and Renka-Cline cases of `matrix_grid` are no longer
  listed as known.
- `crates/calc/tests/gridding.rs`: thin plate spline and Kriging against scipy and numpy solves, exactness,
  planes and quadratics, limits.
- `crates/core/src/matrix_grid.rs` tests: Automatic, duplicates, ranges, large offsets.
- `crates/cli/tests/matrix.rs`, `crates/app/src/app/ui_tests/xyz_gridding.rs`.

## What it does now

See `docs/spec/matrices.md`, sections 5b and 7c. In short: the menu item opens a window with the X, Y and Z
columns, the method (Automatic, Regular, Sparse, Renka-Cline, Shepard, Thin Plate Spline, Kriging, Weighted
Average, Nearest), the size, the method's parameters, duplicates, ranges and "No Extrapolation outside Boundary".
`argos matrix convert --xyz --method ...` does the same. Without `--method` the command line still refuses
scattered points. MCP has no matrix conversion tool, so nothing changed there.

## Left

- Analysis > Mathematics > Interpolate Z from XY (`interp2`). The surfaces of `argos_calc::gridding` can be read at
  any (x, y), so it needs a window, a command and the output column. Origin's Spline method of that tool (a
  smoothing bicubic spline on scattered data) is not in Argos.
- XYZ Log Gridding.
- The window's preview panel, virtual-matrix output, several Z columns at once.
- A thin plate spline smoothing factor the user can set (Argos uses the value Origin's `xyz_tps` uses).
- Not measured: Kriging and weighted average, the duplicate and even-step tolerances of the window, data with a
  missing X or Y, which method Origin's window starts with.
