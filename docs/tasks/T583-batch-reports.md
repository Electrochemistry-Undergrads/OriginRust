# T583: A linked report written for each file of a batch (Origin 2019b batch reuse of linked reports)

**Status:** done 2026-11-30 (Claude Windows "claude:3", notes-window.md "Linked reports"); `argos batch --report` (CLI) added, workbook-model 13p. File > Batch Processing...
has Report for Each File: a Notes window whose report (T439) is re-pointed at each book the batch makes and written
as HTML or Markdown, with its figures, into a chosen folder as `<file name>.html` (or `.md`). The links to one book
(by default the first book the report's links name) are rewritten to the book made, so `$(mean([Book1]Sheet1!col(B)))`
reads each file's data. Delete Intermediate Books is greyed while a report is chosen. Argos's own design (Origin 2016
has no linked reports).
**Size:** S. **Source:** origin-2026-2027-gaps.md, "Linked HTML/Markdown analysis reports: batch reuse remains".

## Left

- A figure line's graph is not re-pointed (the batch makes books, not graphs; a graph template in the analysis
  template would need its own graph per file).
- A Manual calculated column of the template stays pending in the books made, so its analyses, cell formulas and report
  values have no data until Recalculate.
- A calculated column with random numbers (`rnd()`) is calculated once more when the edit ends, and its linked analyses
  are not: they keep the results of the numbers before (`input_changed` sees no change in a column that is new).
- A formula that reads a Manual analysis of a volatile cell (`rnd()`, `now()`) can stand in the batch summary with its
  value of one round before; the books themselves catch up when the edit ends.

## Tests

- `crates/core/src/report.rs`: `a_report_is_re_pointed_at_another_book` (first book, rebinding, values follow).
- `crates/cli/tests/it/batch.rs`: `batch_writes_a_linked_report_for_each_file`, `batch_report_format_md_writes_markdown`,
  `batch_report_refuses_an_unknown_window_and_writes_nothing`, `batch_report_needs_append_and_is_not_combined_with_delete_books`,
  `batch_report_reads_the_calculated_columns_and_cell_formulas_of_the_new_data`,
  `batch_report_reads_a_linked_analysis_of_a_calculated_column`, `batch_summary_has_the_results_of_cell_formulas`.
- `crates/core/src/book_template.rs`:
  `batch_analyses_of_a_calculated_column_and_formulas_that_read_them_follow_the_data`,
  `a_batch_run_without_values_is_a_problem_of_its_book`,
  `a_batch_runs_an_analysis_a_few_times_when_one_fails_and_a_cell_changes_each_time`,
  `batch_analyses_and_the_summary_read_calculated_columns_without_new_data`,
  `a_cell_formula_of_the_template_stays_when_the_file_has_a_value_there`.
- `crates/mcp/tests/it/batch.rs`: `batch_leaves_a_calculated_column_and_its_analysis_up_to_date`.
- `crates/app/src/app/ui_tests/user_templates.rs`: `batch_processing_writes_a_linked_report_for_each_file`.
