# T819: Row height with the mouse

**Status:** done 2026-12-24, from Origin's documentation where it says something, **not measured**. Dragging the bottom
border of a row number sets the height of the row, or of all selected rows when it is one of them; a double click there
fits them to their text. Each is one undo step.
**Size:** M. **Source:** the "Left" list of [T753](T753-cell-wrap-text.md).
**Spec:** `docs/spec/workbook-model.md` 13b-1.
**Code:** `crates/app/src/grid/row_resize.rs` (the border, the drag, the preview), `crates/app/src/grid/row_fit.rs` (the
height of texts, shared with Resize Cells to Fit Content), `crates/app/src/app/row_height.rs`,
`crates/core/src/worksheet_row_sizes.rs` (`set_runs`).

## What is documented

OriginLab documents that dragging a row header's border changes the row's height. Its help says one row at a time, its
FAQ-475 that several selected rows change together. The double click is only a user's report about Origin 9.1.
The preview, the smallest and greatest height, what a double click does with several rows, the undo steps, filters
and everything else are Argos's choices. The spec lists them. The comparisons with Origin merged on 2026-12-25 hold no
measurement of a drag or a double click; they agree with the usual height of a row, 16 px and 12 pt in print.

## Corrected on the way

- Heights stayed behind when rows were inserted or deleted on a sheet with a calculated column.
- Print, PDF and pictures left out the text of a row lower than its type because of its own height, a layout page its
  number, too.
- Resize Cells to Fit Content cut the last line of long wrapped text at some type sizes, and gave a cell without Wrap
  Text a line for each line break in its text, of which the grid shows one.
- The text typed in a cell was lost when its row left the view and another cell was then double clicked. The wheel
  did that before there was a drag.
- An .opj lost the heights without a word and without a companion file.

## Differences from the plan

- A click on the border still selects the row. The plan let it do nothing, which would have made the lowest quarter of
  every row number useless for selecting. An already selected row keeps the selection, for the double click.
- Only an undo or redo, or another sheet in its place, ends a drag, not every change of the document: a data file that is
  read again while it grows would otherwise have stopped every drag.
- The cell editor has an id of its own. The first height of a sheet changes how the table numbers its rows, and an
  editor open at that time lost the keyboard with the text typed so far.
- Escape gives the keyboard back to an open cell editor. egui takes it away on Escape, and the editor would have
  stored its half-typed text.
- egui stops the wheel during a drag, so the grid scrolls by itself then.
- Plain numbers are not measured by a fit: a number is one line, which the row's fonts have room for already.

## Left

- The height of label rows; hiding a row by dragging it to nothing; rows that are not adjacent (Argos selects one range
  of rows); a Row Height command; row heights in `.xlsx`; heights that go along with a sort.
- A cell editor whose row has left the view, then rows or columns selected by dragging: what is typed next goes into
  the editor's cell, as it should, but the view does not go back to it.
- Measure Origin: the smallest height, the preview, one or several rows, the double click (also with several rows), label
  rows, whether a sort carries heights, and whether an .opj can hold them.
