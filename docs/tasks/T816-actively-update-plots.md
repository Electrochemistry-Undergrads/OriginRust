# T816: View > Actively Update Plots

**Status:** done 2026-12-23, **not measured**. A tick in a workbook window's View menu, on by default. With
it off, the picture in a graph window that is not active may keep older data and says so in a yellow strip, over
a pale yellow wash that still shows when another window covers the strip;
activating the window, F5 or ticking it again draws it. Data, results, exports, prints, copies, saved files,
layout pages, graphs in cells and graph sheets are always current.
**Size:** M. **Source:** greyed inventory package B6 (workbook View menu); OriginLab's documentation, links
in the spec.
**Spec:** `docs/spec/gui-look.md`, "Actively Update Plots".

## How it works

`crates/app/src/plot_hold.rs`. While the tick is off, each graph window keeps what its picture was drawn
from: the graph (and its master page) and, once per column and sheet, the plotted data, masks, data ranges,
row filters, matrices and the texts of labels with cell links. When only the document revision has moved,
`graph_view::show` keeps the picture if the graph is the same and one of these differs; any other change
draws it again, so a forgotten dependency costs a redraw and never a stale picture without the note. With
the tick on nothing is copied or compared.

## Tests

`crates/app/src/app/ui_tests/plot_hold.rs`, unit tests in `plot_hold.rs`,
`actively_update_plots_is_saved_only_when_off_and_stays_the_open_projects` (core) and
`actively_update_plots_off_is_named_in_the_warnings` (the `.opj` writer).

## Left

The item for matrix windows, a per-graph setting, holding layout or cell graphs. Not measured in Origin:
what it shows after activation and F5, what it exports with the tick off, floating graphs and layout pages,
and whether the tick is per project or per program.
