# T533: Worksheet > Data Sets, slice 1 of Origin 2026b's Life Science structured tables

**Status:** done 2026-11-30 (Claude Windows "claude:work", workbook-model.md 13v). Columns become data sets with
replicates through `Group`/`Role` user parameters, as T447's Prism import sets them. Worksheet > Data Sets > Group
Selected Columns... names a data set. Summarize Replicates writes each data set's Mean, SD and N per row into a new
Summary sheet, and Summarize and Plot Mean +/- SD also graphs the means with SD error bars. Sheaf's own design.
**Size:** S. **Source:** origin-2026-2027-gaps.md, "Life Science structured tables".

## Left

- Done in T588: SEM column and one-way ANOVA across data sets. Still left: time and survival roles, Column and Grouped table kinds with their own menus, SEM bars, and analyses
  (Kaplan-Meier) started from the roles.

## Tests

- `crates/core/src/structured.rs`: grouping, data sets in sheet order, Mean/SD/N with missing and masked cells, a
  second Summary sheet.
- `crates/app/src/app/ui_tests/notes_window.rs`: `replicates_are_grouped_summarized_and_plotted_as_mean_and_sd`.
