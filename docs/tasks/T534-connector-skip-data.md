# T534: Keep imported data out of the project file

**Status:** done 2026-11-30 (Claude Windows "claude:1", workbook-model 13t), not measured (Origin's Data Connector
option). The Auto Refresh window of an imported workbook has "Keep the data out of the project file": the project
file then holds the book's columns and link but no data, and opening the project reads the source again with the
saved importer settings; a source that cannot be read leaves the book empty with a note. `Workbook::skip_saving_data`,
`sheaf_io::read_skipped_books`.
**Size:** S. **Source:** origin-2026-2027-gaps.md, "Data Connectors and periodic refresh" (the rest of T442).

## Tests

- `crates/io/src/project_file.rs`: `a_book_that_skips_its_data_is_saved_empty_and_read_again_on_open` (empty members,
  fresh data on open, a missing source).
- `crates/app/src/app/ui_tests/notes_window.rs`: `auto_refresh_re_imports_a_changed_file_and_pauses_when_it_is_gone`
  (the option is set from the window).

## Left

- Connector objects with a chosen data subset, web and database sources.
