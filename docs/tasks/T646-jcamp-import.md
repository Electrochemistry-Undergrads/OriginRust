# T646: Import JCAMP-DX spectra

**Status:** done 2026-12-04 (Claude Windows "claude:3", `docs/spec/import-jcamp.md`); `##NTUPLES=` blocks added later
(the leftover below, same spec section). From the feature-parity row
"Other importers" (JCAMP-DX).
**Size:** S.

## What it does

`argos_io::jcamp` reads JCAMP-DX files (`.jdx`, `.dx`, `.jcm`, any extension starting `##TITLE=` with a
`##JCAMP-DX=` record): `##XYDATA=(X++(Y..Y))` in plain and compressed (SQZ, DIF, DUP, with the Y check) form,
`##XYPOINTS=` and `##PEAK TABLE=`, `##XFACTOR=`/`##YFACTOR=`, `##FIRSTX=`/`##LASTX=`, units, and compound files.
As Origin 2016's JCAMP filter did on hand-made files: one sheet named after the file, an X and a Y column per data
block, units from `##XUNITS=`/`##YUNITS=`. The ordinary import detects it (CLI `argos import`, File > Import, whose
chooser lists the extensions, drag and drop).

`##NTUPLES=` blocks (multi-dimensional NMR and MS): each page with its `##DATA TABLE=` becomes an X and a Y column
(an FID's imaginary page adds only a Y column), named and scaled by the block's `##SYMBOL=`, `##VAR_NAME=`,
`##UNITS=`, `##FACTOR=`, `##FIRST=`, `##LAST=` and `##VAR_DIM=` lists. Damaged blocks warn; they do not fail the file.

## Left

- `##NTUPLES=` pages whose table is of another form than `(X++(Y..Y))` or `(XY..XY)`: skipped with a warning.
- `##DATA TABLE=` in compound NMR files outside an `##NTUPLES=` block.

## Tests

- `crates/io/src/jcamp.rs` (the NTUPLES ones are `nmr_fid_pages_become_columns_sharing_the_time_axis`,
  `ms_scans_read_as_pairs_each_with_its_own_x`, `a_list_after_a_page_overrides_the_block_s_for_that_page`,
  `a_page_with_an_unknown_symbol_is_skipped_with_a_warning`, `damaged_ntuples_blocks_warn_and_never_panic`,
  `ntuples_columns_come_after_the_other_blocks_columns`, and from the review of the NTUPLES work:
  `a_damaged_ntuples_page_warns_and_the_other_blocks_and_pages_stay`,
  `a_page_with_an_unreadable_peak_value_is_skipped_and_the_xydata_block_stays`,
  `the_points_of_all_pages_share_one_limit_so_short_repeats_cannot_use_up_memory`,
  `a_book_is_not_filled_from_a_file_whose_pages_have_other_columns`,
  `a_page_that_is_skipped_does_not_move_the_pages_after_it_on_reimport`,
  `a_data_block_that_is_added_does_not_take_the_columns_of_the_pages`,
  `a_book_from_before_the_pages_were_read_keeps_to_its_columns`,
  `long_texts_and_lists_are_cut_so_that_many_pages_cannot_use_up_memory`,
  `the_pages_of_all_blocks_share_one_limit`, `a_var_dim_that_is_not_the_number_of_pairs_warns`),
  `crates/cli/tests/it/import_jcamp.rs`.
