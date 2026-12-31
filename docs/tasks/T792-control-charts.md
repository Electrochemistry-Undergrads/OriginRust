# T792: Control charts

**Status:** done 2026-12-25.
**Size:** L.

## Goal

Argos had only the fixed X bar R plot (T111) and the G and T charts (T364). OriginLab's Statistical Process Control app
has a family of control charts with tests for special causes.

## Origin facts

From the published pages (docs.originlab.com/app/): `control-charts`, `tutorial-control-charts`,
`algorithm-control-charts`. The formulas of the standard deviations are those of `algorithm-ca`. The tutorial's pictures
show the graph, the table "Test | Failed Points" with its wording, and the numbers below. Nothing was measured: the app
is newer than Origin 2016.

## How it was checked

- `crates/calc/tests/it/controlchart_reference.rs` against `tools/controlchart-ref.py`: 24 cases with unequal subgroups,
  every test, the first points of a moving average, CUSUM with and without fast initial response and reset.
- The tutorial's sample project, downloaded to a scratch folder and not committed: Xbar-R (books Diameter), I-MR (Height
  of Pipe), Laney P' (Survey) and CUSUM give every printed number and every list of failed points
  (`statistics.md` section 59). The default of R bar for Xbar-R follows from these numbers.
- UI tests of the window (`crates/app/src/app/ui_tests/control_chart.rs`), a command-line test
  (`crates/cli/tests/it/analyze.rs`), and pictures of the exported graphs, looked at.
- After review: tied data give the same failed points when shifted by 1000; values equal up to rounding fail nothing;
  a subgroup of one has no limits on R and S charts; graph texts have three decimals or more; a historical value that
  the window hides is not used.
- After the second review: the texts right of the frame stay on the page for long numbers (pictures of the whole page
  looked at for values near 520, 2.5 million and 1000000 with a range of thousandths); a subgroup column that is also a
  data column is refused (it gave an empty result, here and in Process Capability).
- After the third review: the window shows the length of a moving range wherever it is used (a length set for I-MR
  changed the limits of an Individuals or EWMA chart without being shown). UI test.

## What it does now

Statistics > Statistical Process Control > Control Chart..., `argos analyze controlchart` and the MCP `analyze` tool:
17 charts, historical mean and sigma, the choice of the standard deviation, the eight tests with their K, a result
sheet and a graph per column. See `statistics.md` section 59.

## Left

- I-MR-R/S, Zone, Z-MR, P and U diagnostics, multivariate charts, V-mask, stages, transformations, limits of one's own.
- The title of a graph is centred, and the room right of the frame sized, by an estimate of the text's width. The names of the centre lines have no overbar.
- "Not measured" list of section 59.
