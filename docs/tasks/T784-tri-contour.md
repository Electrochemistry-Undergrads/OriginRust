# T784: Contour of scattered XYZ data on its Delaunay triangles

**Status:** done 2026-12-24; the Boundary line and Extract Contour Lines added 2026-12-31; smoothing, the Layer Boundary and Extract Data Points are left (see below).
**Size:** M. **Spec:** `docs/spec/matrices.md`, section 6, "From XYZ columns".

## Goal

Argos read scattered points off a grid of 50 to 250 places and drew the contour of that grid. This left steps along the
border, lost peaks between the places, and moved the lines by up to a step of the grid. Origin draws on the triangles
between the points, and its help describes the method in full.

## Origin facts

From OriginLab's help and its published pictures. Nothing here was checked in a running Origin.

- [W:origin-help/create-contour-graph], "Algorithm for Creating a Contour from a Worksheet": Delaunay triangles in the XY
  plane; a level crosses a side when its ends are on both sides of the level; an end on the level is lowered by 1e-15;
  the crossing by linear interpolation; tracing through shared sides; straight lines between the crossings; angle and
  radius are first turned into X and Y.
- [W:quick-help/contour_surface_from_xyz_look_different_in_2016]: since Origin 2016 the raw X and Y are used, before that
  normalized ones.
- [W:origin-help/pd-dialog-contourinfo-tab], [W:quick-help/add-boundary-contour-plot]: Data Boundary (the convex hull),
  Layer Boundary (needs smoothing), Custom Boundary (X and Y columns, and Z for a ternary plot).
- [W:origin-help/pd-dialog-colormapcontour-tab]: Color Fill, Show Grid Lines (the triangles), Show Data Points.
- The pictures in [W:tutorials/xyz-contour] and [W:tutorials/contour-xydata-zlabel] show a straight-edged hull, lines with
  corners at the sides of triangles, and no line along the border.

## What it does now

- A contour of XYZ columns that do not fill a grid is drawn on the triangles: fill, lines and labels. The levels run from
  the lowest to the highest data point.
- A grid with gaps is drawn on triangles too. Before, points on whole numbers with most places empty gave an empty plot.
- Full grids, matrices and heat maps are drawn as before.
- X and Y are used as they are for ranges that differ by up to about 1e13. The triangulation answers its two questions
  exactly (`crates/calc/src/predicates.rs`); before, it failed for some sets from a ratio of 100 on and the plot silently
  used normalized X and Y. XYZ Surface Area and the 3D surfaces use the same triangles.
- Values on a level but for rounding leave no holes, and the lowest value is never "below" an automatic scale.
- Polar Contour joins scattered points where they stand on the circle, so no wedge is open. The middle below the lower
  limit of the radius axis stays empty, as on a full grid. Ternary Contour has smooth sides.
- Plot Details lists the contour under its layer and opens on it: Color Fill, Show Grid Lines and Show Data Points on
  Color Map/Contours; Data Boundary or Custom Boundary with its columns on Contouring Info.
- `argos matrix plot`: `--show-triangles`, `--show-points`, `--boundary X,Y`. There is no MCP tool for matrix plots.
- Points on one line, or fewer than three, are refused with the reason. Before, the graph was empty.
- Rows at the same place are averaged (before: the first one counted). The limit of 20 000 points is gone.
- The settings are saved with the project. Old files open; their contours of scattered points now follow the triangles.
- The 2D Integrate gadget reads the triangles at evenly spaced places.

## How it was checked

- `crates/calc/tests/it/tricontour_reference.rs` against `tools/tricontour-ref.py`, three sets of points (one a million away
  from zero, one 200 times as wide as high): the same triangles as `scipy.spatial.Delaunay`; values between the points
  as `LinearNDInterpolator` to 1e-12 (1e-9 for the far set); number, places and total length of the lines; the area
  below each level by the closed formula; the same areas inside a ten-cornered outline by shapely.
- In the same test the triangles of 200 to 3000 points with ranges in the ratios 128 to 1048576 are scipy's. In a check
  outside the repository, 96 sets with ratios up to 1e10, grids, polar and ternary points had no side that breaks the
  Delaunay rule in exact fractions, and covered the hull.
- `crates/calc/src/predicates.rs`: points on a line or circle, off it by the last digit, and against whole-number
  arithmetic.
- `crates/calc/src/tricontour.rs`: a plane gives straight lines; the bands add up to each triangle, and inside a
  boundary to its area for values with one decimal; levels through points, flat surfaces, peaks and pits.
- `crates/plot/src/field_tests.rs`: the filled area is the hull or the boundary, hull points are corners of the fill, the
  number of sides follows Euler's formula, and the level lines of a plane in a polar layer are straight. Plateaus on a
  level and at the lowest value are filled in the right colour; the middle of a ring stays empty.
- The golden picture `xyz-contour-scattered` changed on purpose; all others stayed the same.
- `crates/cli/tests/it/matrix.rs` and `crates/app/src/app/ui_tests/matrix_window.rs` (the controls are clicked, Undo, Cancel).
- Pictures of a plain, a triangulated, a bounded and a line contour of 180 points were looked at beside the published
  ones.

## Left

- Smoothing (thin plate spline) and with it the Layer Boundary; Interpolate in Polar Coordinates; Normalize Data for XYZ
  Contour/Surface Plot. They are not shown in the app.
- Extract Data Points.
- Done in this step: the Boundary group of Color Map/Contours (a tick Show with colour, width and dash, drawn over
  the fill and the lines), and Extract Contour Lines from the right-click menu of a contour plot (its levels as X and Y
  columns of a new workbook, one undo step). See `docs/spec/matrices.md`, section 6.
- Above the upper limit of the radius axis a polar contour is drawn up to the frame, on triangles as on a full grid.
- A matrix contour with levels set by hand paints values below or above the scale in the colour of the last band; the
  triangles use the colours of the ends of the scale, as the spec says. The matrix drawing was not touched.
- Not measured: the diagonal where four points are on one circle, points at the same place, the look of the triangles
  and points, whether full grids of XYZ columns are drawn on triangles in Origin too (the published text says so),
  whether Origin leaves the middle of a polar contour empty.
