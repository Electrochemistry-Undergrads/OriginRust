# T825: Four small faults earlier tasks wrote down

**Status:** done 2026-12-25. Argos faults; nothing here was measured in Origin for this task (**not measured**).
**Size:** S. **Source:** the open points of the Origin comparison, the "Left" lists of T819 and T824.
**Spec:** `docs/spec/workbook-model.md` (13.4a, the row height drag, the last section), `docs/spec/opj-format.md` 13.4.

1. Copy, Paste and Fill keep an empty cell of a Text & Numeric column empty; it was copied as `--` and a fill could
   turn it into a missing number. Text export still writes `--` for it, by the measured Export ASCII rule.
2. An `.opj` file keeps the number format of a Text & Numeric column (decimals, significant digits, scientific,
   engineering with a prefix, thousands separator). The save says that Origin's reading of it has not been checked.
   Date, time, month, weekday and prefix-less engineering displays are still not written, with a warning.
3. Opening another project empties the Project Explorer's search box and the Results Log (OriginLab documents the log
   as saved with the project; Argos does not save it). The explorer's folder and highlight were reset by T824.
4. Typing into a cell editor whose row is out of view brings the cell into view also while rows or columns are
   selected.

## Left

- Show Origin an `.opj` file written by Argos with a formatted Text & Numeric column.
- The Results Log is not saved in a project file.
