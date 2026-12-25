# T92: Worksheet corner menu (label rows, headers, grid lines)

**Status:** done 2026-12-24 but for Parameters. The Origin 2016 corner View list was measured in
workbook-model 13i on 2026-11-16; Long Name, Units, Comments, F(x)=, Row Labels, Column Grid and Row Grid
landed that day, Sampling Interval with T94, Sparklines with T175, Categories with T187, Page Break Preview
Lines with T228 and Column Header and Row Header on 2026-11-18. On 2026-12-24 the switches were measured to
be per sheet (as Argos keeps them) and the Filter switch was built: a label row with the worksheet filter's
condition. Parameters stays grey (Origin's system parameter rows). Argos does not draw Origin's funnel in the
head of a filtered column.
**Size:** M. **Source:** greyed inventory package B6 (the worksheet corner menu: Row Labels for Column
Label Rows > Long Name, Units, Comments, F(x)=, Parameters; Column Header, Row Header, Column Grid, Row
Grid). Sparklines and Page Break Preview Lines stay in B6.
**Spec:** `docs/spec/workbook-model.md` (a new section).

## Goal

The worksheet's corner menu shows or hides each label row and the column header, row header and grid
lines of the sheet, as Origin 2016's switches, ticked when shown.

## Origin facts

The 2016 corner menu shows both header switches checked by default. Every switch belongs to the sheet: a
change on one sheet leaves the other sheets of the book, new sheets and new books at the defaults. The Filter
row is three label rows high below F(x)=, shows each filtered column's condition (`(OFF)` before it while
disabled), and is switched on when a filter is added. Workbook-model 13i has the measurements.

## Done when

The nine items are enabled, ticked as measured and saved in `.argos` (named in the `.opj` save warning if
the writer cannot store them), one undo step each, fmt/clippy/tests pass, inventory and spec updated.
