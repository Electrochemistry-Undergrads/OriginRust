# T827: Draw a picture again only when what it shows changed

**Status:** done 2026-12-26. Nothing here is from Origin: it changes when Argos draws, not what it draws.
**Size:** M. **Source:** issue 8 of `docs/perf/README.md`.
**Spec:** `docs/spec/gui-look.md`, "When pictures are drawn again".

## How it works

`crates/core/src/drawn.rs`. With each cached picture the app keeps a `DrawnFrom`: the parts of the project the
picture was drawn from. When the document revision has moved, `DrawnFrom::still` compares them with the project
as it is now, once per change. Only a difference draws the picture again. The copies share the column data
(`Arc`), so nothing is hashed and unchanged data is not read.

Used by the graph window (`graph_view.rs`), Full Screen and the slide show (`view_modes.rs`), graphs in cells
(`grid.rs`; graph sheets are graph windows), layout page items (`layout_view.rs`) and the figures of a Notes
preview (`notes_view.rs`).

## What a picture depends on

Found by reading the drawing code of `argos-plot` and what it calls in `argos-core`.

| Depends on | Compared as |
|---|---|
| The graph itself: axes, titles, legends, labels, tables, drawn objects and embedded pictures, styles, page, slicer | the whole graph |
| The Master page: the window named "Master", when the graph shows master items | the whole window, and which window it is |
| Plotted columns: values, masks, long names, short names, units, comments, formats, designations, data ranges | the whole workbook |
| Error, size, colour, group, subset, base, tick label, Sankey, treemap, sunburst, Piper, field and slicer columns | the whole workbook of every column id the graph holds (read off its `Debug` form, so that a new field is not forgotten) |
| Filters, hidden rows, sheet names, book names | the whole workbook |
| Matrices | the whole matrix book |
| A column the graph names that does not exist | still not there |
| Worksheet cells named by `%([Book]Sheet,column,row)`, in any book | the link is read again and its text compared |
| Hide Masked Points, mask colour, masking switched off, Actively Update Plots | these switches of the project |
| Layout page: a graph; a worksheet; a text or table; a drawn object; a picture file | as above; the whole workbook; the cells it names; the item itself; its bytes (its own cache) |
| View mode, page size, zoom, window size, Window > Refresh (F5), Actively Update Plots holding | the app's own key, as before |

Not read when a picture is drawn, and so not compared: the app's theme and preferences, the date and time (a
formula that uses them stores its values in a column), system fonts (read once per run), Project Explorer
folders, window comments and places, the worksheet windows' view state, analysis links (results reach a
picture through the columns they write), Page Setup (printing only), favorites and the audit log.
`Project::drawn_settings` names every field of the project, so that a new one has to be sorted.

A workbook counts as a whole: any change in a book that a graph uses draws the graph again, also a change in
another sheet of it. Undo, redo, opening a project, recovery and Revert go through the same comparison. A
graph that could not be drawn is tried again while its message shows.

The app's own keys say which picture it is and how large: a graph sheet's view (picture, zoom, selection) is kept
by the graph it shows, not by the sheet's place, and a Notes figure is drawn for its width in pixels, so that a
new interface scale draws it again. The answer "out of date" is kept for the document's revision too, so a picture
that Actively Update Plots holds is compared once per change.

## Measured

`docs/perf/speed.rs`, `edit_unrelated_graphs` (6 small graphs on screen, one cell of an unused book changes),
release build, medians of 3 runs each, on a loaded 4-core machine (load about 7): **41.5 to 42.2 ms before,
1.23 to 1.31 ms after**. An idle frame with 12 graphs: 1.32 to 1.38 ms before, 1.36 ms after.

The check, in a test build, with 200 books of 4 columns, the last with a million rows, a filter and a label
linked to a cell: noting what a graph was drawn from 0.17 ms (once per redraw); an edit of an unused book
0.07 ms; the same numbers in another store, so that they are compared one by one, 1.2 ms.

## Tests

- `crates/core/src/drawn/tests.rs`: each kind of dependency draws again, and what no graph uses does not.
- `crates/plot/tests/it/drawn_from.rs`: 400 random edits, undos, redos and replacements on a varied project;
  after each, every kept picture equals a freshly drawn one, pixel for pixel.
- `crates/app/src/app/ui_tests/redraw_only_changed.rs`: the graph window, graphs in cells, layout items, the
  graph sheet and the Notes figure count their redraws. A graph sheet moved or deleted shows its own
  graph, and a Notes figure is as sharp at another interface scale.

## Left

The pictures in dialogs (Printing, Graph Maker, Merge Graphs, Simulate, Text Object previews) are still drawn
again after any change; they only show while their dialog is open. While Actively Update Plots holds a picture, the
comparison runs once per change, on top of the one T816 makes. Not measured: a real window with a graphics card.

A graph shown in a worksheet cell whose window is deleted leaves its last picture in the cell while the workbook is open
(older than this task).
