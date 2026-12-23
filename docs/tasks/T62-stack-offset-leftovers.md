# T62: Remaining stack and offset commands

**Current status (2026-12-08):** cumulative Integrate shading is merged (351beda4; full 5,801-test gate). The measured histogram preset correction below passes Core/Plot/CLI/App checks; full-workspace integration remains pending. Exact histogram tick/legend metrics, Incremental mode, native cumulative/colour mapping storage and remaining waterfall rendering gaps stay open.

**Measured since:** Cumulative over different X, missing values and signs (graphing 13.15; Argos piles negative
values apart and, with two or more plots, ranges over drawn and own values without the zeros, and error bars reach about the own values, zeros included; at the default margin
5 of 10 cases still differ), the X increment Origin stores on a Stacked Histograms panel (13.16; 4 of 94 panels near
six steps differ by Origin's rounding of the axis limits), and the waterfall's eight colour levels and segment colouring (13.17). Still open: the rounded
ends of the Y colour scale (56 of 60), Z from the plot's own Z settings, menu prompts.

**Initial status (historical):** done 2026-11-15 (session "mac-multipdf", macOS, no Origin), branch `stack-leftovers`, all three slices; all eight inventory locations enabled. Slice 1: Graph > Offset Grouped Data in Layer (history step, tick, no-op, in sync with Plot Details) and `Stack::Cumulative` (graphing 13.15; CLI `--stack cumulative`; `.opj` warns). Slice 2: Stacked Histograms with shared union bins (13.16; `-t stacked-histograms`). Slice 3: `waterfall-y`/`waterfall-z` colour mapping with colour scale (13.17; `.opj` warns). All rules are Argos's, unmeasured. Left: Integrate gadget shading under Cumulative, Incremental mode, native Cumulative/colour mapping in `.opj`, Origin measurements of the unmeasured items above. **Size:** M, three independent slices. Origin 2016 measurements of Stacked Histograms and Waterfall Y/Z Color Mapping recorded 2026-11-16 (Claude Windows, docs only, graphing 13.16-13.17); left for a code slice: stacked histograms with the first column at the bottom, per-panel bins and X scales, the red hatch on every panel, portrait page and 5 % gaps; the waterfall colour ramp reversed (red low, blue high); Origin's oblique waterfall frame.
**Branch:** `stack-leftovers`. **Priority:** P0, wave 2.
**Spec:** [graphing](../spec/graphing.md) 13 (especially measured Stack tab 13.14), 14.12;
ADR 0010. **Inventory:** 8 locations tagged `T62`.
**Ownership:** stack-mode menu/model/rendering/range, stacked histogram template, waterfall colour
mapping. Coordinate panel/template work with T60/T61; reuse their helpers after they land.

## Cumulative Integrate shading follow-up (2026-12-01)

The Integrate overlay shifts both curve and baseline with the existing cumulative
row offsets. The endpoint baseline follows those offsets as a polyline; source
baseline crossings interpolate the offset too. Filtered and masked rows keep
their original offset indices. The displayed area and New Output retain the
source-data calculation, and other stack modes use their existing placements.
Graphing 13.15 records this Argos policy without a new native gadget measurement.
Both initial painted-coordinate regressions fail on unchanged production code;
an earlier test-helper compilation pilot is excluded. Merged in 351beda4 after
formatting, strict workspace Clippy, all 5,801 workspace tests and doc-tests passed.
Incremental mode, native cumulative storage
and the other measured/rendering leftovers remain open.

## Measured Stacked Histograms preset follow-up (2026-12-07)

The preset now uses the recorded Origin 2016 bottom-first order, independent
per-column bins and axes, portrait layout, 25/5-percent side margins and 5-percent
vertical gaps. Every panel shows X tick labels and Count on Y; the first/bottom
panel alone shows the X title. Red outlines and backward-diagonal red hatching on
white use existing style fields in plots and legend samples. Hatch width/spacing
remain existing Argos defaults, without new native dimensional measurements.
Frames are closed without opposite ticks; white legends use the existing stock
anchor above each panel on the right, without claiming exact native anchor coordinates.
The old maximum panel count remains available with a zero-gap fallback when fixed
gaps would leave no room; this high-count extension is unmeasured. Separate-layer
Grouped Histogram retains its shared-bin, linked-X layout through a separate helper.
The three new baseline regressions fail on unchanged production; the grouped
control passes. Formatting, inventory (52 locations), strict Core/Plot/CLI/App
all-target Clippy, 20 focused Core tests, all 839 Plot library tests, nine CLI
histogram/stack integration tests and two App histogram/panel UI tests pass. Only the stacked-histogram SVG golden is
updated; the other goldens stay unchanged. The existing GUI test's assertions
follow the independent bottom-first panels; full-workspace/local-main
integration remains pending.
Full-page 1600-pixel previews were inspected, including the archived deterministic
200/150/100-row inputs: bin widths and independent X extents agree with the reference.
Existing automatic X tick intervals, legend text/box metrics and hatch spacing retain
the remaining differences recorded in graphing 13.16; shared axis/text rules stay fixed.

## Measured waterfall colour direction follow-up (2026-12-08)

The archived Origin 2016 `waterY.png`/`waterZ.png` measurements in graphing 13.17
establish red-low/blue-high endpoints. Waterfall Y segments and Z curves now use
that direction, and the existing auxiliary scale agrees with them. Other plot
types and generic/manual colour scales retain their blue-low/red-high ramp.
Stack placement, source-value normalization, line geometry and stored mapping
are unchanged. Four regressions check Y endpoints, Z assignment in paint order,
the waterfall scale and the independent generic-scale control; the first three
fail on the previous renderer while the generic control passes.

This is a direction correction only. Origin's oblique frame, absent colour scale,
exact intermediate/discrete colours, and native mapping storage remain open.
The flat 2D offset, auxiliary bar, segment interpolation and existing five-stop
palette remain explicit Argos choices. Formatting, inventory (52 locations),
strict Plot all-target Clippy and all 846 Plot tests across three binaries pass.
Both corrected 1600-pixel previews were inspected using the archived Gaussian
inputs; no SVG golden changes are needed. Full-workspace/local-main integration
remains pending.

## Goal

Graph > Offset Grouped Data in Layer changes the active layer's stack mode with a current-mode
check. Add Cumulative to lines/scatter, vertically stacked histograms sharing X, and Y/Z-colour
mapped waterfall curves with a colour scale.

## Origin facts

Graphing 13.14 records None, Cumulative, Incremental, Constant, Auto (Gap 8% when chosen) and
further controls. Cumulative sums prior plots' Y values pointwise (graphing 13).
**Not measured:** remaining menu prompts/defaults, and remaining waterfall controls (graphing 13.15 and 13.17
record the measured cumulative rule, levels and colours). Histogram layout/bin observations and Waterfall
Y/Z colour mapping are recorded in graphing 13.16-13.17.
Measure on Windows and export fixtures; mark provisional rules as Argos choices.

## Where

- `crates/core/src/graph.rs`: `Stack::{None, Auto, Constant, Individual, Waterfall}` and
  `plot_offsets` exist; Cumulative does not. `core/stack.rs`, `plot/stack.rs`, `core/autorange.rs`
  must agree on cumulative values and extents, including fitted followers and filtered rows.
- `crates/app/src/menus.rs`: the entire offset submenu is currently `grey_sub`; route live modes
  through history, matching Plot Details. Its settings must stay synchronized.
- `crates/core/src/panels.rs`, `template.rs`: existing histograms/panels underpin stacked histograms.
- Shared colour maps/scales in `crates/plot`: reuse for waterfall; establish what supplies Z.
- Shared CLI/MCP options and `.argos`/`.opj` preservation or explicit warning/companion.

## Steps

1. Wire None/Constant/Auto/Individual using existing settings and add Cumulative. Confirm whether
   Constant/Auto prompt or use stored values. Test mode ticks, Plot Details synchronization,
   no-op/Undo/Redo, three-line cumulative values, missing/unequal X, filters and automatic range.
   Add a cumulative CLI mode through shared args where supported; remove five inventory locations.
2. Build Stacked Histograms with measured or explicitly provisional bin/order rules; GUI and
   `argos plot -t stacked-histograms`, golden/empty-data tests; remove its inventory location.
3. Add waterfall Y/Z colour mapping and scale, shared options, fixtures and round trips; remove
   the remaining two locations. Record unsupported native `.opj` details and save warnings.

## Done when

The menu changes stack mode, three columns plot as stacked histograms, colour mapping works,
and model/range/export/save/undo agree. Eight locations are implemented or reassigned with reasons;
task-workflow checks pass.

## Don't

Do not change measured Auto/Constant/Individual/Waterfall placement (`places` is shared with the
`.opj` writer), rebuild worksheet Stack Columns or stacked areas/bars, or add 3D Waterfall (B15).

## Automatic legend overflow audit (2026-12-08)

[Graphing §2.4](../spec/graphing.md#24-stock-legend-anchor-t21-measured-2026-11-15)
records Origin 2016's ordinary Line, Scatter, Line + Symbol and Column legends
retaining a fixed upper-left anchor as longer captions grow beyond the page.
Stacked Histograms currently inherits that stock Automatic placement as the
explicit policy in §13.16. This audit preserves the renderer/model contract;
the histogram preset's exact anchor and text/box metrics still need their own
reference. Observed overflow alone is not established as a preset parity defect.
No new native measurement or executable-code change is claimed.

## Tick interval reference audit (2026-12-08)

A fresh 1600-pixel Argos export on the archived deterministic inputs reproduces
X intervals 1/2/0.5, versus the archived Origin 2016 image's 2/2/0.2. Independent
X extents and all three Count extents/intervals agree; graphing 13.16 records the
comparison. The middle panel's crowded Count labels occur in both images, so
that crowding alone does not warrant changing shared label geometry.

An explicit-interval preview is limited to this fixture. No general histogram
interval rule is inferred or installed. Bounded fresh Native attempts did not
reach this preset's axis readbacks; they establish no new parity facts. Their
owned helpers/processes are terminal. Automatic interval selection and the
remaining preset text/box/hatch measurements stay open; executable code is unchanged.
