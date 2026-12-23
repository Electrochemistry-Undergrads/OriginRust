# T724: Plots from two filtered sheets

**Status:** done 2026-12-14 (Claude Windows "claude:work", `docs/spec/workbook-model.md` 13.2a). Docs only.
**Size:** XS.

## What it does

Measured in Origin 2016 by script (`re-workspace/scratch/t724`): a book with two sheets of six rows; Sheet1 filtered by
`wks.col1.filter$ = "x>2"` (rows 3-6 pass), Sheet2 by `wks.col2.filter$ = "x<25"` (rows 1-4 pass); `plotxy` with X from
Sheet1 column B (11..16) and Y from Sheet2 column B (21..26), then `layer -a`: X 12.75..14.25 and Y 22.75..24.25, the
scale of rows 3 and 4 only. Origin plots the rows that pass every source sheet's filter, which is the intersection rule
Sheaf already follows (`Project::plot_row_filters`); the spec's "not measured" is replaced by the measurement.
