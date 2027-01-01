# T492: Pasted spreadsheet formulas become cell formulas

**Status:** done 2026-11-26 (Claude Windows "claude:3", workbook-model 13u "Pasted formulas"). Left item of T464
(claude:work's, paused); spreadsheet behaviour, Argos's own (Origin 2016 has no cell formulas to measure).
**Size:** S. **Source:** origin-2026-2027-gaps.md, "Formula-preserving Excel and Sheets import": pasted spreadsheet
formulas.

## What it does

Edit > Paste (and Paste Transpose) of text whose cells start with `=` makes those cells cell formulas (T448 syntax;
AVERAGE and PI() are read as Argos's mean and pi). A formula that cannot be read is pasted as text. Pasted cells lose
their old formulas; the status line counts the formulas.

Copying cells inside Argos keeps their formulas (Argos's own paste only; the clipboard text stays the value): a paste
of the copied cells moves each relative reference by where the paste lands (workbook-model 13u, "Copied formulas",
T492).

## Tests

- `crates/core/src/cell_formula.rs`: `pasted_spreadsheet_formulas_become_cell_formulas`, and for the copy,
  `a_copied_formula_is_pasted_moved_by_the_distance_of_the_paste`, `a_copied_absolute_reference_stays_and_a_plain_cell_is_a_value`,
  `a_copied_formula_moves_up_and_above_row_one_is_ref`, `a_copy_of_two_columns_moves_each_formula_by_its_own_column`,
  `a_transposed_paste_moves_each_formula_by_its_own_distance`, `a_sheet_name_is_not_moved_into_another_workbook_and_stays_a_value_there`,
  `a_locked_column_is_left_alone_and_a_text_from_elsewhere_is_not_a_copy`.
- `crates/app/src/app/ui_tests/clipboard_formats.rs`: `a_copied_cell_formula_pastes_as_a_formula_moved_by_the_paste_and_undo_restores_it`,
  `a_paste_of_other_text_or_of_a_cut_or_label_copy_pastes_values_only`.

## Left

- Other Excel functions (IF, COUNT, STDEV ...) and a formula whose source column was deleted: not checked in copies.
