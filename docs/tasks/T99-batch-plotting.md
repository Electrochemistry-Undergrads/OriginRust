# T99: Duplicate (Batch Plotting)

**Status:** both workflows shipped 2026-11-16 (Claude Windows "t30-origin", graphing.md 28).
Graph Short Name and Graph Long Name followed 2026-11-29 with literal text and plot metadata
substitutions. Names and copies share one undo step. Whole books done 2026-12-31 for graphs of several sheets
(graphing 28, not measured).
**Size:** M. **Source:** greyed inventory package B11 (Window > Duplicate (Batch Plotting) > With New
Sheets/Books and With New Columns on a graph; the graph page menu's Duplicate (Batch Plotting) >
Duplicate).
**Spec:** `docs/spec/graphing.md` (a new section).

## Goal

Make copies of a graph with its data replaced, as Origin 2016's batch plotting: one copy per other sheet
or book with the same columns, or one copy per other column of the sheet.

## Origin facts

Measure in Origin 2016: the windows the items open, how sheets/books and columns are chosen, what each
copy plots and how it is named, what the page menu's Duplicate does.

## Done when

The items are enabled and behave as measured (fixtures), one undo step, fmt/clippy/tests pass, inventory
and spec updated.

## Auxiliary column references (2026-12-08)

Existing sheet/column copies use the shared graph column remapper instead of a separate X/Y/error
list. Matched colour, size, base, data-label and axis tick-label columns follow replacement data,
as do plot-keyed offsets/follows, slope annotations and rug choices. Column copies retain their
existing first-Y/associated-X scope. Unmatched columns and independent data sources keep the
existing fallback; the source graph and worksheet data stay unchanged. Graphing 28 distinguishes
these Argos consistency rules from the earlier Native measurements. Whole books followed 2026-12-31.

Regressions cover the three matching modes, auxiliary references, annotation links, unmatched and
external negative controls, the actual sheet-choice dialog, target labels/scale titles in export,
saved-project SVG/PNG agreement and whole-project Undo/Redo. The default-width source and copy
can both overlap/clip long scale titles; scale geometry is unchanged. No fresh Origin measurement is claimed.

## Combined private compatibility (2026-12-08)

Named metadata and the auxiliary-column corrections were checked together with
frozen J1/C8 and local main `b55d3a94` on source `88b37be1`. Formatting, strict
Core/Plot/App all-target Clippy, all 1,182 Core tests (one existing skip), all
923 Plot library tests, all 47 selected App title/helper/batch/dependency tests,
inventory and diff checks pass. All 1,326 tracked crate files match the frozen
source manifest. Newly generated saved-project PNG/SVG exports were checked
independently for named captions/colours/bold and replacement labels/scale names;
both PNGs were inspected and artifact hashes match. The existing batch-scale
title overlap/clipping is retained as documented. All owned builders/helpers
are terminal. This is scoped compatibility; full-workspace verification and
local-main integration remain pending. J1 custody remains with Lab.
