# T588: Compare Data Sets and SEM, slice 2 of Origin 2026b's Life Science structured tables

**Status:** done 2026-11-30 (Claude Windows "claude:work", workbook-model.md 13v). Worksheet > Data Sets > Compare
Data Sets (One-Way ANOVA) pools each data set's replicates into a column of a new `Data Set Values` sheet and shows
the one-way ANOVA report of them, in one undo step. Summarize Replicates adds an SEM column after SD. Sheaf's own
design. **Size:** S. **Source:** T533 "Left".

## Left

- Time and survival roles, Column and Grouped table kinds with their own menus, SEM as the plotted error bars, and
  Kaplan-Meier started from the roles.

## Tests

- `crates/core/src/structured.rs`: SEM values, pooled values with missing and masked cells, one data set refused.
- `crates/app/src/app/ui_tests/notes_window.rs`:
  `compare_data_sets_runs_one_anova_over_the_pooled_replicates_in_one_undo_step`.
