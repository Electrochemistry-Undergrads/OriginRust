# T434: Name Manager

**Status:** done 2026-11-24 (Claude Windows "claude:1", expression-language "Named cells"), not measured (Origin 2022
feature). Worksheet > Name Manager... lists the active workbook's names with what each stands for (`Sheet1!B2`,
`Sheet1!B2:B4`, `Sheet1!A1:C3`) and deletes one with Delete, one undo step. `Workbook::name_reference`.
Edit (T434, rest) renames a name, rewriting the formulas of its workbook that read it, and changes its reference
(`Workbook::parse_name_reference`, `Project::rename_name`, `redefine_name`, `change_name`), one undo step
"Change Name NAME"; a column that reads a moved name is calculated again at once (`recalculate_since`).
**Size:** S. **Source:** HANDOFF C, the rest of T396, T400 and T432.

## Tests

- `crates/core/src/named.rs`: `a_name_says_what_it_stands_for`.
- `crates/app/src/app/ui_tests.rs`: `define_name_on_selected_cells_of_a_column_names_the_range` (the manager lists the
  range and the block, Delete, undo label, Close).
- `crates/core/src/named.rs`: `a_read_of_the_name_is_renamed_and_nothing_else`,
  `a_name_is_renamed_in_its_formulas_and_keeps_its_place`, `a_reference_is_read_back_as_the_name_stands_for`,
  `a_name_moved_to_other_cells_recalculates_the_formulas_that_read_it`,
  `a_change_of_name_and_reference_is_checked_before_anything_changes`,
  `a_name_in_the_condition_of_countif_and_sumif_keeps_its_cell`,
  `a_reference_that_cell_formulas_read_back_is_refused`, `the_same_name_in_another_workbook_makes_no_circle`,
  `a_circle_through_another_sheet_names_that_sheet`,
  `a_rename_leaves_the_columns_that_read_a_renamed_formula_alone`, `a_word_is_what_the_formula_reads_as_one`,
  `a_word_of_a_longer_parameter_name_is_no_read`, `a_word_that_a_call_takes_as_written_is_no_read`,
  `a_cell_that_reads_a_parameter_row_of_several_words_makes_no_circle`.
- `crates/app/src/app/ui_tests.rs`: `name_manager_edit_renames_a_name_and_changes_what_it_refers_to`.

## Left

- Project-wide names.
- A lone subscript word that is a parameter row name of any column of the workbook is kept by a rename, not
  per the column it subscripts (a name and a parameter row of one spelling are ambiguous; not measured).
- A rename finds the reads with tokens of its own (`named.rs`), since scripts and cell formulas such as `mean(B1:B5)` are
  not expressions the parser takes. Names, numbers and `%( )` are cut by the lexer (`argos_expr::word_at`,
  `substitution_close`); which word is a read is still decided beside the parser, not by it.
