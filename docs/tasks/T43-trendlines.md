# T43: On-graph trendlines

**Status:** done 2026-11-15 (session "mac-multipdf", macOS, no Origin), branch `trendlines`: `PlotDecor::trendlines`, `argos_calc::trend`, plot drawing, plot menu + dialog, `plot --trendline`, MCP `style.trendline`, `.opj` warns (graphing 18.11). Label dragging, single-plot Mini Toolbar entry and fitted-curve picking/last-curve editor merged 2026-12-02 as `254e611a`. Earlier-curve editing is ready for the workspace gate on `codex/t43-earlier-curve-edit`. Left: grouped/direct Mini Toolbar controls, Origin label placement controls/default, fit method/R-squared/averaging unmeasured.
**Size:** M. **Source:** `origin-2026-2027-gaps.md` (Graphing: On-graph trendlines, Origin 2025b).

## Goal

A data plot can carry one or more trendlines: a fitted Linear, Polynomial, Power, Logarithmic or
Exponential curve, or a Moving Average, drawn over the plot, recomputed live from the plotted data,
with an optional equation / R² label and its own line style; added, edited and removed from the
plot's context menu.

## Origin facts (docs, not measured)

- 2025b: "Mini toolbar to add trendline for single or multiple plots"; types Linear, Polynomial,
  Power, Logarithmic, Exponential, Moving Average. [W:originlab.com/2025b]
- Mini Toolbar: Add Trend Line on the single-plot and group-plot tabs; Polynomial order 2-10; Moving
  Average "Points of Window" 2-10; can "show the fitted equation/trend line equation and/or R-Square
  value" (Pearson's R for linear); not for Moving Average; Label Position button; line colour,
  thickness (pt) and style; a hidden trendline cannot be brought back (re-add it).
  [W:origin-help/mini-toolbar; quick-help/add-trendlines]
- Current [Mini Toolbar documentation](https://docs.originlab.com/origin-help/mini-toolbar/) says
  fitted-curve/trendline labels start at the end of the line; Label Position can place them relative
  to Panel/Layer. Argos's top-left stacked default differs. This is documentation evidence, not a
  native interaction measurement; installed Origin 2016 predates this feature.
- The Mini Toolbar's linked [2D Smoother reference](https://www.originlab.com/FileExchange/details.aspx?fid=434)
  documents the transformed Power/Exponential fits with zero Y offset and the logarithmic form with
  zero X shift, agreeing with Argos's formulas. Its optional offsets/shifts are unsupported here;
  its polynomial limit is 6 rather than the toolbar's 10. This does not establish toolbar defaults,
  R² calculation space or numeric parity.
- Not measured (Argos's choices): default type (Linear), default order 2, window 2,
  fitting method for Power/Log/Exponential (linearized least squares on ln-transformed data, as
  spreadsheets do; points that cannot be transformed are skipped), R² definition per type, label
  default position (top left inside the layer), default style (plot colour, dash, 1.5 pt), whether
  it updates with data (Argos: yes, computed at draw time), no worksheet output.

## Label dragging follow-up (2026-12-01)

Pointer dragging an equation/R² label updates only that trendline's existing page-point offset on
release, in one Undo/Redo step. Labels draw above data and remain visible outside the axes frame;
their bounds participate in Fit Page to Layers. Escape, switching tools, deleting a layer or a document edit
during the gesture cancels it. Ordinary label selection/context menus belong to the source plot.
There is no model/schema or fitting change. Native default placement, Panel/Layer positioning
controls, Mini Toolbar behavior and numeric parity remain open.

Validation: scoped App/Plot formatting and strict all-target Clippy passed. Nextest passed all 839
selected tests (all Plot tests plus App trendline/alignment tests), including zoomed dragging of
one label among several, one-step Undo/Redo and SVG restoration, Escape and deletion cancellation,
stale move rejection, precise hit indices, and unclipped label drawing without curve changes.
Inventory check passed (64 locations). Included in local main `254e611a`; integrated validation is recorded below.

## Single-plot Mini Toolbar entry (2026-12-01, merged 2026-12-02)

A normal Pointer click on a visible Cartesian Line, Scatter or Line + Symbol plot shows an
Add Trendline... button in the graph window. It opens the existing trendline dialog for that
plot, including all six types and their settings. Cancel leaves the project unchanged; OK uses
the existing one-step history operation. The toolbar does not resize or move the graph page.
Its target is discarded after a document revision, source-column change, selection/layer/tool
change, drag, context menu, Escape, dismissal or pointer departure from the graph.

The top-right text-button layout, lifetime and use of the settings dialog are Argos choices,
without a native look/interaction claim. Origin documents a type menu in the Mini Toolbar for
single and grouped line/scatter plots. Group-plot entry, direct type menus, per-trendline style
and label controls, the global View switch and native fade/placement remain open. No fitting,
model or project-file change is involved.

Validation: App formatting and strict all-target Clippy passed. All 35 selected App interaction
tests passed, including 15 graph zoom tests, the existing trendline/context tests and the two new
toolbar cases. Both toolbar cases passed again with an assertion that page/content rectangles
remain unchanged. Inventory check passed (64 locations). Included in local main `254e611a`.

## Fitted-curve picking and last-curve editor (2026-12-01, merged 2026-12-02)

Fitted paths carry separate, transient hit metadata. Picking includes thick strokes and respects
the data-frame clip. Within a layer the last drawn trendline wins over coincident data, while
higher-layer data keeps its existing priority over lower-layer curves. Normal selection, context
menus, properties and live status continue to identify the owning source plot.

Clicking the source plot's last trendline shows Edit Trendline... beside Add in the Mini Toolbar.
The existing dialog loads that trendline and preserves its dragged label offset; Cancel changes
nothing, and OK/Undo/Redo retain the existing one-step operation. Earlier trendlines expose Add
only: the current last-only dialog never silently edits another curve. A stale rendered scene
cannot start a new label drag or provide a toolbar target after the document changes.

No Core model, fit mathematics, project format or trendline drawing path changes. Per-curve direct
style/label controls, editing an earlier trendline, grouped entry and native interaction/defaults
remain open. Scoped Plot/App formatting and strict all-target Clippy passed. All 863 selected
tests passed (all Plot tests and 36 App interaction/selection tests), including the three new
curve-hit regressions and moved-label curve editing. Inventory and whitespace checks passed.
The combined T43/T80 integration (`c319b928`) also passed App/Plot formatting and strict
all-target Clippy, all 14 scale-title/trendline App tests, and inventory checks.
Work integrated this source in `254e611a` on 2026-12-02. Formatting, strict workspace Clippy,
doctests and inventory passed; Nextest passed 5,780 of 5,781 tests, with the known MCP link load
failure passing all 31 tests alone. Later main `6f13be3f`, which includes this source, passed all
5,862 workspace tests and the scheduled complete checks on 2026-12-04.

## Earlier-curve editor follow-up (2026-12-07, ready for workspace gate)

The Mini Toolbar loads and edits the clicked fitted curve even when later trendlines exist
on the same plot. Cancel leaves the document unchanged; accepting a change replaces only that
index in one Undo/Redo step, preserving the other curves, source plots and saved label offset.
The plot context menu retains its existing last-trendline behavior.

The toolbar's existing revision, source-column and full trendline checks remain in force. The
specific edit action also checks the revision before opening the dialog. A document edit while
the dialog is open cancels its draft, including when removal leaves a different curve at the same
index. No fitting, drawing, model or file-format changes are involved.

Origin's [Mini Toolbar guide](https://docs.originlab.com/origin-help/mini-toolbar/), checked
2026-12-07, documents customization of the selected trendline. Argos's settings-dialog route and
text-button layout remain its own choices; this is not a native interaction measurement.
Validation: the earlier-curve UI regression failed on unchanged production at the missing Edit
entry. With the indexed editor, App formatting and strict all-target Clippy pass, and all nine
trendline UI tests pass. Coverage includes correct type loading, Cancel, exact-index changes,
preserved label offsets/other curves, Undo/Redo with SVG restoration, cancellation after an index
is replaced, Add-draft cancellation, and rejection of stale or invalid-index actions.
Full workspace validation and local main merge remain pending for this follow-up.

## Where

- `crates/core/src/graph.rs`: `Vec<Trendline>` on a plot (serde default empty); `.opj` warns.
- `crates/calc` (or `crates/fit`): the trend fits (reuse existing linear/polynomial least squares).
- `crates/plot`: draw the curve over the plot's X range (log/reversed axes through the plot
  transform), the label text (equation with significant digits, R²).
- `crates/app`: plot context menu "Add Trendline..." / "Edit Trendline..." / "Remove Trendline", a
  small dialog (type, order/window, show equation, show R², colour, width, dash), undo; CLI
  `argos plot --trendline linear|poly:N|power|log|exp|ma:N`, MCP style option.

## Done when

Trendlines draw and update with the data in the app, exports and CLI; fits match reference values
(numpy/scipy) in calc tests; menu/dialog/undo/save tests; graphing.md records Origin's facts and
Argos's choices.

## Don't

- Don't change NLFit, the existing Linear/Polynomial Fit tools' results, or graphs without
  trendlines (byte-identical exports).
