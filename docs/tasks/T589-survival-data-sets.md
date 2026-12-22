# T589: Survival data sets and their Kaplan-Meier, slice 3 of Origin 2026b's Life Science structured tables

**Status:** done 2026-11-30 (Claude Windows "claude:work", workbook-model.md 13v). Columns of 1 (event) and 0
(censored) against the sheet's X times become survival data sets (`Role` `Survival`, as Prism survival tables, which
now import with that role). Worksheet > Data Sets > Kaplan-Meier of Survival Data Sets stacks their subjects into time,
censor and group columns and shows the Kaplan-Meier report and curves (log-rank test for two or more sets), in one
undo step. Argos's own design. **Size:** S. **Source:** T533/T588 "Left".

## Left

- Separate Column and Grouped table kinds with their own menus (SEM error bars: T590; two-way ANOVA of data
  sets: T591).

## Tests

- `crates/core/src/structured.rs`: `survival_sets_stack_into_time_censor_and_group` (masked and empty cells, a
  value other than 0/1 refused).
- `crates/io/src/pzfx.rs`: a survival table's role.
- `crates/app/src/app/ui_tests/notes_window.rs`:
  `survival_data_sets_give_a_kaplan_meier_report_and_curves_in_one_undo_step`.
