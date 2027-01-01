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

## Tests

- `crates/core/src/report.rs`: `a_report_is_re_pointed_at_another_book` (first book, rebinding, values follow).
- `crates/cli/tests/it/batch.rs`: `batch_writes_a_linked_report_for_each_file`, `batch_report_format_md_writes_markdown`,
  `batch_report_refuses_an_unknown_window_and_writes_nothing`, `batch_report_needs_append_and_is_not_combined_with_delete_books`,
  `batch_report_reads_the_calculated_columns_and_cell_formulas_of_the_new_data`.
- `crates/app/src/app/ui_tests/user_templates.rs`: `batch_processing_writes_a_linked_report_for_each_file`.
