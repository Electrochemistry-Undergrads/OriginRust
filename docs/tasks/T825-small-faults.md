# T825: Four small faults earlier tasks wrote down

**Status:** done 2026-12-26; the Results Log item of the Left list done later (T825 follow-up). Argos faults; nothing here was measured in Origin for this task (**not measured**).
**Size:** S. **Source:** the open points of the Origin comparison, the "Left" lists of T819 and T824.
**Spec:** `docs/spec/workbook-model.md` (13.4a, the row height drag, the last section), `docs/spec/opj-format.md` 13.4.

1. Copy, Paste and Fill keep an empty cell of a Text & Numeric column empty; it was copied as `--` and a fill could
   turn it into a missing number. Text export still writes `--` for it, by the measured Export ASCII rule.
2. An `.opj` file keeps the number format of a Text & Numeric column (decimals, significant digits, scientific,
   engineering, thousands separator). The save says that Origin's reading of it has not been checked.
   Date, time, month and weekday displays are still not written, with a warning.
3. Opening another project empties the Project Explorer's search box. The explorer's folder and highlight were reset
   by T824.
4. Typing into a cell editor that is out of view, scrolled away down or sideways, brings the cell into view, also while
   rows or columns are selected.

Fixed after review, with the above: a cell formula without a result is a missing number (copied as `--`) also in a
cell that was empty (a pasted formula starts so), and Set Column Values keeps the empty cells outside its rows.

Also done from the "Left" list of T824 and this task: the Results Log is saved in `.argos` files (`results_log` in
`project.json`, `docs/spec/project-file-format.md`); New and Open of another project empty it, so the reports of the
project before no longer stay in it. An `.opj` holds the log only when a companion file is written beside it. Argos's
choice, not measured in Origin: a report alone does not mark the project as changed.

Also from the "Left" list of T824: far down a matrix of millions of rows the column numbers stay in place; typing in a
matrix column wider than the window shows the right end of the cell; the matrix window scrolls its last row and column
clear of the scroll bars.

## Left

- Show Origin an `.opj` file written by Argos with a formatted Text & Numeric column.
- Only scrolled sideways, a cell of which a strip is still in view, or one wider than the window, is not brought back to
  where its text is (taken into T828).
- A matrix window whose content is less than a scroll bar lower than the window lays the bar over the last column (taken
  into T828).
- An `.opj` saved without a companion file does not keep the Results Log, and Argos does not say so: a companion is
  written only when the `.opj` writer has warnings. Not decided: write a companion whenever the log has reports, or warn.
