# T741: Import Ivium potentiostat files

**Status:** done 2026-12-22 (cloud session) (`docs/spec/import-ivium.md`). Gaps doc row "Reliability and Survival
Analysis app; DMD, RPC3 and Ivium connectors", Ivium slice: the import recognises Ivium `.idf` and `.ids` files and
makes one sheet per data set, with impedance or time-domain columns by the method. Not measured in Origin. One public
impedance sample was read; time-domain files have not been tried with a real file.
**Size:** S. **Spec:** import-ivium.

## Left

- Checking time-domain files (voltammetry and others) against real ones; `osc_data` blocks; writing Ivium files.

## Tests

- `crates/io/src/ivium.rs`: `impedance_with_nul_bytes`, `voltammetry_with_crlf_puts_potential_first`,
  `two_sets_get_unique_names_and_keep_their_own_keys`, `short_blocks_and_bad_rows_warn`,
  `huge_counts_empty_sets_and_other_column_counts`, `oscillation_data_are_not_read`.
- `crates/cli/tests/import_ivium.rs`: `an_ivium_file_imports_one_sheet_per_data_set`,
  `an_idf_file_without_data_sets_is_read_as_text`.
