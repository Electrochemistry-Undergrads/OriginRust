# T52: Slope annotation

**Status:** done 2026-11-15 (session "mac-multipdf", macOS, no Origin), branch `slope-annotation`. Decimal-place setting ready 2026-12-01 (`codex:gmail`, branch `codex/t52-slope-decimals`); full gate and local merge pending. Spec: graphing.md 17.6. Label dragging done 2026-11-20 (graphing 17.6, not measured). Left: native look and interaction measurements.
**Size:** M. **Source:** `origin-2026-2027-gaps.md` (Graphing: Slope Annotation, Origin 2026b).

## Goal

A graph tool that marks a slope between two data points: pick two points of a plot, and a segment with
a label showing the slope is drawn and stays linked to those data points (recomputed when the data or
axes change). Useful for Tafel slopes on a log axis.

## Origin facts (docs, thin; not measured)

- 2026b, "Graph Annotation Improvements": "New Slope Annotation tool". [W:originlab.com/2026b]
- Tools toolbar entry: "Add a slope Annotation object". [W:origin-help/tools-toolbar]
- Release-note summary (search result, not opened): the slope is computed between two selected points
  from their coordinate values (ORG-32493).
- Except for the decimal-place behavior documented below, the following are Argos's own choices
  (unmeasured): what is drawn (segment between the two points plus a dashed rise/run triangle), label
  text (`slope = ...`; on a log10 axis the
  slope is per decade, e.g. `slope = 118.3 mV/dec` style using the axes' units when both have units —
  document), snapping to the nearest data point of the picked plot, the link to rows (row indices), label
  position (midpoint, offset perpendicular), style (plot colour, 1 pt, dashed legs).

## Where

- `crates/core/src/graph.rs`: a `SlopeAnnotation { plot, row_a, row_b, legs, label offset, style }` on
  the layer (serde default empty); `Graph::remap_columns` if it stores ColumnIds; `.opj` warns.
- `crates/plot`: draw segment, legs and label in data coordinates through the layer transform (log axes:
  slope computed in the transformed coordinates, i.e. per decade); hit-test object so it can be
  selected/deleted.
- `crates/app`: a Tools-toolbar / Graph-toolbar "Slope" tool (see `toolbar.rs`, `graph_view.rs` and the
  Data Reader `reader.rs` for point picking): click two points of a plot; Delete removes it; undo; a
  Properties dialog (legs on/off, decimals). CLI `argos plot --slope ROW_A,ROW_B` (optional), MCP option.

## Decimal places follow-up (2026-12-01)

Origin's [drawing-object guide](https://docs.originlab.com/origin-help/create-draw-objects/#adding-a-slope-annotation)
documents a slope label with two decimal places by default and editable numeric precision. This is
documentation evidence for the newer Slope Annotation tool, not a live Origin 2016 measurement.

New Argos annotations use two decimal places. Slope Annotation Properties has Fixed decimal places
and a Decimal places value from 0 to 15. Clearing the switch uses the previous four-significant-digit
format. Fixed precision preserves trailing zeroes and the existing axis-unit suffix. This window is
Argos's way to choose precision; Origin edits the numeric syntax in the label.

The optional `decimal_places` field is saved with the annotation. Old projects without it keep their
four-significant-digit appearance until fixed precision is chosen. Values above 15 in a project are
rendered with 15 decimal places. OK and Apply use the existing single Edit slope annotation history
step; Cancel discards changes made since Apply. The existing `.opj` warning and companion behavior
also cover the setting.

Graphing 17.6 records the precision setting and the compatibility rule. The task-index row is
prepared separately for the batch's merge holder.

Checked: scoped format and strict Core/Plot/App all-target Clippy; 1,111 Core tests (one existing
skip), 822 Plot tests, and six App slope UI tests. The UI test verifies the applied setting in SVG
export, whole-graph Undo/Redo, Cancel after Apply, and the legacy automatic format. The existing Core
serialization test covers the stored precision and absent-field compatibility. Inventory check passes.

## Done when

Slopes can be added with the tool in the app, recompute when data change, show the right value on
linear and log axes (tests), save in `.argos`; spec section in graphing.md.

## Don't

- Don't change drawn shapes (T24, shape-ordering session), Data Reader behaviour or other annotations.
