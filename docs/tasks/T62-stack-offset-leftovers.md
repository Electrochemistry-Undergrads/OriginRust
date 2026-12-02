# T62: Remaining stack and offset commands

**Status:** done 2026-11-15 (session "mac-multipdf", macOS, no Origin), branch `stack-leftovers`, all three slices; all eight inventory locations enabled. Slice 1: Graph > Offset Grouped Data in Layer (history step, tick, no-op, in sync with Plot Details) and `Stack::Cumulative` (graphing 13.15; CLI `--stack cumulative`; `.opj` warns). Slice 2: Stacked Histograms with shared union bins (13.16; `-t stacked-histograms`). Slice 3: `waterfall-y`/`waterfall-z` colour mapping with colour scale (13.17; `.opj` warns). All rules are Sheaf's, unmeasured. Left: Integrate gadget shading under Cumulative, Incremental mode, native Cumulative/colour mapping in `.opj`, Origin measurements of the unmeasured items above. **Size:** M, three independent slices. Origin 2016 measurements of Stacked Histograms and Waterfall Y/Z Color Mapping recorded 2026-11-16 (Claude Windows, docs only, graphing 13.16-13.17); left for a code slice: stacked histograms with the first column at the bottom, per-panel bins and X scales, the red hatch on every panel, portrait page and 5 % gaps; the waterfall colour ramp reversed (red low, blue high); Origin's oblique waterfall frame.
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
Graphing 13.15 records this Sheaf policy without a new native gadget measurement.
Both initial painted-coordinate regressions fail on unchanged production code;
an earlier test-helper compilation pilot is excluded. Scoped checks and full
workspace integration are pending. Incremental mode, native cumulative storage
and the other measured/rendering leftovers remain open.

## Goal

Graph > Offset Grouped Data in Layer changes the active layer's stack mode with a current-mode
check. Add Cumulative to lines/scatter, vertically stacked histograms sharing X, and Y/Z-colour
mapped waterfall curves with a colour scale.

## Origin facts

Graphing 13.14 records None, Cumulative, Incremental, Constant, Auto (Gap 8% when chosen) and
further controls. Cumulative sums prior plots' Y values pointwise (graphing 13).
**Not measured:** menu prompts/defaults, cumulative treatment of differing X/missing rows, shared
versus per-panel histogram bins/order/gaps/labels, waterfall Y/Z mapping and palettes/levels/scale.
Measure on Windows and export fixtures; mark provisional rules as Sheaf choices.

## Where

- `crates/core/src/graph.rs`: `Stack::{None, Auto, Constant, Individual, Waterfall}` and
  `plot_offsets` exist; Cumulative does not. `core/stack.rs`, `plot/stack.rs`, `core/autorange.rs`
  must agree on cumulative values and extents, including fitted followers and filtered rows.
- `crates/app/src/menus.rs`: the entire offset submenu is currently `grey_sub`; route live modes
  through history, matching Plot Details. Its settings must stay synchronized.
- `crates/core/src/panels.rs`, `template.rs`: existing histograms/panels underpin stacked histograms.
- Shared colour maps/scales in `crates/plot`: reuse for waterfall; establish what supplies Z.
- Shared CLI/MCP options and `.sheaf`/`.opj` preservation or explicit warning/companion.

## Steps

1. Wire None/Constant/Auto/Individual using existing settings and add Cumulative. Confirm whether
   Constant/Auto prompt or use stored values. Test mode ticks, Plot Details synchronization,
   no-op/Undo/Redo, three-line cumulative values, missing/unequal X, filters and automatic range.
   Add a cumulative CLI mode through shared args where supported; remove five inventory locations.
2. Build Stacked Histograms with measured or explicitly provisional bin/order rules; GUI and
   `sheaf plot -t stacked-histograms`, golden/empty-data tests; remove its inventory location.
3. Add waterfall Y/Z colour mapping and scale, shared options, fixtures and round trips; remove
   the remaining two locations. Record unsupported native `.opj` details and save warnings.

## Done when

The menu changes stack mode, three columns plot as stacked histograms, colour mapping works,
and model/range/export/save/undo agree. Eight locations are implemented or reassigned with reasons;
task-workflow checks pass.

## Don't

Do not change measured Auto/Constant/Individual/Waterfall placement (`places` is shared with the
`.opj` writer), rebuild worksheet Stack Columns or stacked areas/bars, or add 3D Waterfall (B15).
