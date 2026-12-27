# T800: Peak Analyzer: more quantities, fixed windows, all 28 functions, properties of the fitted peaks

**Status:** done 2026-12-24. Follows OriginLab's published pages; not measured in Origin.
**Size:** L.

## Goal

Spec section 11.1 listed quantities and options of Origin's Integrate Peaks page that Argos did not have. The fit
offered 3 of Origin's 28 peak functions and reported only the centre, height, FWHM and area of a peak.

## Origin facts

- Help pages Peak Analyzer: Integrate Peaks (window widths, Integrate From, Curve Area, half widths, centroid), Fit
  Peaks (names and definitions of the peak properties), Find Peaks (Preset Bounds), Peak Analyzer Functions
  and the page of each function; the FAQ on a missing gravity centre.
- The result picture of the tutorial Integrating Peaks shows the column *Centroid* after *Height*.
- The default columns and limits were measured in Origin 2016 earlier (11.1, 11.8). They are unchanged.

## What it does now

Section 11.10 of [analysis-tools.md](../spec/analysis-tools.md) has the rules. In short:

- **Integrate Peaks page:** Curve Area, half widths and centroid as further columns; Fix Width For All Peaks; Width by
  Anchor Points; Integrate From Baseline or Y=0; the first N peaks only.
- **Fit:** all 28 functions, in the Peak Analyzer, in Multiple Peak Fit and with `--fit NAME`. A sheet
  `Peak_Parameters1` lists every parameter with its standard error.
- **Preset bounds** of centre, width and height or area, by difference or percentage.
- **Properties of the fitted peaks**, 14 columns with Origin's report names. A value that does not exist stays
  empty and a note says so.
- Everything is off by default. Peak themes and projects saved before open and give the same results.
- One result changed: for falling X the area percentages were negative beside positive areas. They are positive now.
- Downward peaks with the baseline mode None: the fit started at the lowest value of Y, so a peak's starting height was
  near 0. It starts at the highest value now. Multiple Peak Fit reads off the data which way the picked peaks
  point (one direction for all of them).
- With the baselines of T781: Min&Max integrates from Y = 0 too, and its Curve Area is that of the peak's own level; Width by
  Anchor Points is refused for XPS and Min&Max, which have no anchor points.

Code: `crates/calc/src/peakchain.rs`, `crates/fit/src/{peak_shapes,peak_properties,multipeak}.rs`,
`crates/core/src/analysis/peakresults.rs`, `crates/app/src/dialogs/peak_results.rs`, `crates/ops/src/peak_options.rs`.

## How it was checked

- `crates/calc/tests/it/peak_integration.rs`: windows from the baseline and from Y = 0, half widths, centroid and curve area
  of two skewed peaks against numpy and scipy (`tools/peak-integration-ref.py`); rising and falling X, shifted and
  scaled data, refusals.
- `crates/fit/tests/it/peak_shapes.rs`: twelve properties of 25 functions against mpmath (`tools/peak-shapes-ref.py`) to
  2e-10; the values against the library functions of the same names; Area FitT plus the tails equals the
  area; 25 functions find three noisy peaks again; a fit with two GaussMod peaks against scipy's `curve_fit`
  (`tools/peak-shapes-fit-ref.py`); bounds; refusals; a narrow peak at X = 2.46 million. Base widths of peaks with a
  very sharp rise and of a peak that is steepest at a corner, against mpmath (`tools/peak-base-width-ref.py`), and
  600 random peaks of ten functions against a dense search (not kept; within 1e-4).
- A run of all functions with all properties on two noisy Gauss peaks, near 0, at X = 2.46 million with Y of 1e-9, and
  upside down (not kept). It found that SchulzFlory lost its digits far from 0 and that the integral of such
  a noisy function did not end; both are fixed.
- `crates/core/tests/it/peak_results.rs`: what reaches the sheets, and settings saved before this task.
- `crates/calc/tests/it/origin_peakchain.rs` and `the_integrate_goal_writes_origins_three_sheets`: the numbers measured in
  Origin are unchanged.
- A command-line test, and window tests that click the new controls.

## Left

- Adjust on Preview Graph, Show Integrated Area, Show Peak Index Tag, Y Maximum and Speed Mode.
- Upward and downward peaks picked together in Multiple Peak Fit: the fit starts from one level for all of them.
- Parameters shared between peaks or held fixed (Origin's Fit Control window).
- The AI connection (MCP) has only the plain `find_peaks`; the peak chain was not there before either.
- Argos's own readings that only Origin can settle: the base width in Resolution (the tangents' feet), the centre bound
  in percent (of the centre's value), overlapping fixed windows, the starting values, and the long names of the
  columns *Curve Area*, *Left Half Width* and *Right Half Width*.
