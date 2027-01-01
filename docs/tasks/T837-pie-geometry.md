# T837: Pie geometry: rotation, direction, view angle, thickness, exploded slices

**Status:** done 2026-12-27, not measured (cloud session, `claude/sleepy-brown-d0b0im`).
Size: M

## Goal

The three pie kinds (`Pie3D`, `PieBw`, flat `Pie`) get the settings of Origin's Plot Details tabs
"Pie Geometry" and "Wedges": Starting Azimuth, Counter Clockwise, View Angle, Thickness, exploded slices
and Exploded Displacement. With no setting changed, every pie is drawn exactly as today
(goldens `pie.svg`, `pie-3d.svg`, `pie-bw.svg` stay byte-identical).

## Origin facts

Help pages of OriginLab (NOT measured). H1 = docs.originlab.com/origin-help/pd-dialog-piegeo-tab/,
H2 = .../origin-help/pd-dialog-wedges-tab/, H3 = .../tutorials/2d-pie-chart/, H4 = .../tutorials/3d-pie-chart/.

- H1: tab "Pie Geometry". "View Angle" in degrees; 90 shows the chart as 2D. "Thickness" in % of the pie radius.
  "Starting Azimuth (deg)" sets where the first slice is. "Counter Clockwise" check box.
- H1 dialog picture (2D pie): View Angle 90 ("90 = 2D View"), Thickness 33, Starting Azimuth 270, Counter Clockwise off.
  H4 pictures show a 3D pie with View Angle 33, Thickness 33.
- H2: tab "Wedges": a table with a check box column "Explode" per wedge; "Exploded Displacement(% of radius)";
  several checked wedges are exploded separately. H2 dialog picture shows 25.
- docs.originlab.com/origin-help/2d-pie-chart/: changing the View Angle turns a 2D pie into a 3D pie.
- Read from the help PICTURES (H3, H4; the help text does not say it): the azimuth is in degrees CLOCKWISE from
  3 o'clock, in the plane of the disk, and this stays so with Counter Clockwise on. 270 = 12 o'clock.
  H3's finished graph (azimuth 75, counter clockwise) has the first slice (45.4 %) from 75 deg to -88.4 deg,
  its exploded apex moved about 25 % of the radius along the slice's middle. H4's graph with azimuth 68
  starts its first slice at 68 deg.

Measured facts already in Argos (graphing spec 14.21, `crates/plot/src/pie.rs`), do not change them:
3D pie ellipse height/width 0.5455 (`SLANT`); band 0.278 of the radius (`BAND` = 0.139 of the width); first slice
122.4 deg clockwise from 12 o'clock (`START_3D`), that is azimuth 32.4; B&W pie first slice at 12 o'clock (azimuth 270).

## Formulas

R = radius of the disk on the page (as each draw function computes it now). v = view angle in degrees.
T = thickness in % of R. az = azimuth in degrees.

- Projection (orthographic, standard geometry): rx = R, ry = R * sin(v); band height t = (T/100) * R * cos(v).
  Check: v = 33 gives sin = 0.5446 (measured 0.5455), and 0.33*cos(33) = 0.2768 (measured 0.278).
- Argos's internal angle (clockwise from 12 o'clock) = az + 90. Point: (cx + rx*sin a, cy - ry*cos a).
- Slice i has sweep w_i = 360 * value_i / sum. Clockwise: from az0 + sum of earlier w to that + w_i.
  Counter clockwise: from az0 - sum(earlier w) - w_i to az0 - sum(earlier w) (keep from < to for drawing;
  only the ORDER goes the other way; legend and colours keep row order).
- Exploded slice, middle azimuth m: moved by d = (disp/100)*R in the disk plane, so on the page by
  (d*cos m, d*sin m * sin v), y downwards. Its top, band, cut faces and label move together.

Argos's choices: View Angle range 10 to 90 (`None` = the kind's own: 0.5455 slant for `Pie3D`, 90 for the others).
Thickness 0 to 100 (`None` = the measured 0.278 band for an untouched `Pie3D`, else 33). Displacement 0 to 100,
default 25. Azimuth -360 to 360 (`None` = 32.4 for `Pie3D`, 270 for the others). The radius does not shrink when a
slice is exploded. Band and cut faces have the slice's colour; on the B&W pie they are white without hatch.

## Where

- `crates/core/src/graph.rs`: new `PieStyle` next to `SunburstStyle` (copy its pattern: `Default`, `is_default`,
  `#[serde(default, skip_serializing_if = ...)]`); field `Plot::pie`. Fields: `start_azimuth_deg: Option<f64>`,
  `counter_clockwise: bool`, `view_angle_deg: Option<f64>`, `thickness_pct: Option<f64>`,
  `explode: Vec<usize>` (0-based worksheet rows), `displacement_pct: f64` (25). Add `pie: Default::default()`
  wherever `sunburst: Default::default()` or `inherited_sunburst()` builds a `Plot`
  (grep `sunburst:` in core, io, app). Saving in `.argos` is serde, nothing more.
- `crates/plot/src/data.rs` (arm `PlotKind::Pie | Pie3D | PieBw`, struct `PieData`): carry `style: PieStyle`
  and the source `rows`.
- `crates/plot/src/pie.rs` (`spans`, `slice_path`, `draw_pie_3d`, `draw_pie_bw`, `place_labels`) and
  `draw_pie` in `crates/plot/src/plots.rs`: one shared helper that draws band and cut faces for an ellipse
  (rx, ry, t), used by all three. Keep each kind's own centre and radius. With thickness effective (v < 90),
  `PieBw` and `Pie` draw a band too. `place_labels` takes the ellipse centre: give an exploded label its offset.
- `crates/app/src/dialogs/graph_details.rs`: tabs "Pie Geometry" and "Wedges" for the three pie kinds, next to the
  `DetailTab::SunburstGeometry` code (tab list near line 163, the list near 203, the match near 963; `sunburst_tab`
  is the model). "Wedges" needs slice names: draw it in `dialog_body`, which has the project (like
  `HistogramData`): one row per slice with check box "Explode", name, value, percentage; below
  "Exploded Displacement (% of radius)". Use the same row filter as data.rs.
- CLI/MCP: `crates/ops/src/args.rs` (next to `sunburst_start`): `--pie-start DEG`, `--pie-ccw`, `--pie-view DEG`,
  `--pie-thickness PCT`, `--pie-explode ROWS` (1-based, comma list), `--pie-displacement PCT`;
  `crates/ops/src/cli_plot.rs`, `crates/ops/src/plot.rs` (struct near line 172; refusal near line 392: these need
  -t pie, pie-3d or pie-bw; range checks with `bail!` like `--sunburst-hole`; a row that is no slice is an error),
  `crates/mcp/src/schemas.rs` (names near line 255 and the template description).
- `.opj`: unchanged (pies are written as plain columns with a warning).
- Docs: graphing spec 14.21 ("Not done" line and a new paragraph with the facts above and their sources);
  `docs/spec/feature-parity.md` row "Pie".

## Steps

1. `PieStyle` and `Plot::pie`; `python3 tools/check.py`.
2. Geometry in `plot`: start and direction first, then view and thickness, then explode. Keep the default path's
   item order so the goldens do not move.
3. Drawing order with exploded slices (orthographic, all slices equally thick): first ALL side faces (front rim
   parts and visible cut faces), sorted back to front by the page y of the middle of their lower edge; then all tops;
   then labels and legend. A rim part is visible where the internal angle is between 90 and 270 deg (also a turn
   earlier or later: counter-clockwise spans can be negative, so test turns -1, 0, 1, 2). A cut face at azimuth b
   (ray from the apex) is visible: for the face at the clockwise-first edge when cos(b) < 0, at the clockwise-last
   edge when cos(b) > 0. Draw cut faces only where the two slices meeting there are not at the same offset
   (that is, one of them is exploded); never for a single full-circle slice.
4. Dialog tabs with undo (as the sunburst tab).
5. CLI, MCP, docs.

## Tests and reference numbers

Unit-test a pure function that gives (from, to, mid, offset) per slice; R = 100, displacement 25.
Numbers computed with mpmath; azimuth convention as above (values not reduced modulo 360).

A. values 3,5,2,7,4; az 270, clockwise, v 90, explode row 2 (value 5):
   boundaries 270, 321.4285714286, 407.1428571429, 441.4285714286, 561.4285714286, 630;
   offset of slice 2: (24.93009493, 1.868252343), all others (0, 0). (mid 364.2857142857)
B. values 45.4,35.7,9.3,0.4,8.9,0.3; az 75, counter clockwise, v 90, explode row 1:
   slice 1 from 75 down to -88.44, mid -6.72; slice 2 -88.44 to -216.96; slice 6 -283.92 to -285;
   offset of slice 1: (24.82824658, -2.925435299).
C. values 3,5,2,7,4; az 32.4, clockwise, v 33, explode rows 2 and 4, displacement 20:
   boundaries 32.4, 83.82857143, 169.5428571, 203.8285714, 323.8285714, 392.4;
   offsets: slice 2 (-11.94850439, 8.735189098), slice 4 (-2.15007187, -10.82965372).
Projection: v=33,T=33: sin 0.544639035, band 27.67612874; v=60,T=20: sin 0.8660254038, band 10; v=90: sin 1, band 0.

SVG tests (`crates/plot/src/tests.rs`, helper `pie_variant`): three goldens unchanged; `start = Some(270)` on the B&W
pie gives the same SVG as the default; counter clockwise puts the first slice left of 12 o'clock; view 60 on
`PieBw` gives arcs with ry/rx = 0.8660 and a band; case A at view 60 draws exactly 2 cut faces (the last edge of
slice 1 at azimuth 321.4 and the last edge of slice 2 at 407.1); labels keep their share texts.
Also: core serde round trip and `{}` = default; `crates/cli/tests/it/pie.rs` (exists; add: options, refusals, range errors);
app UI test for both tabs with undo (model: `crates/app/src/app/ui_tests/sunburst.rs`).
Look at pictures of: exploded 3D pie, exploded B&W pie at view 45, counter-clockwise pie.

## Done when

The tests pass, the goldens are unchanged, the pictures look right, docs and parity row updated,
`python3 tools/check.py push` and `wait` succeed.

## Don't

- Do not move or update the three pie goldens; do not change measured constants.
- Do not call anything here "measured in Origin" except what the spec already says is.
- Do not touch the sunburst. Keep drawing changes inside `plot`; another session works on graph redraw caching (T827).

## Left out (same Origin tabs, separate work)

Explode With Next, Combine Wedges and pie/bar/doughnut of pie, Order of Wedges, Wedges Total (partial pie),
Increment Thickness/Radius, Rescale Radius, Horizontal Offset, Doughnut hole (needs inner arcs and faces),
label position and leader lines of the Labels tab (its three ticks are done), side shading, mouse explode and mini toolbar, `.opj` storage.

## Not measured

Everything new here comes from OriginLab's help text and pictures. Not known from Origin: the range limits, how the
3D sides are shaded, the draw order, whether the pie shrinks when exploded, and how `.opj` stores the settings.
