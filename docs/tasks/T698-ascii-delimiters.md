# T698: ASCII delimiters and blanks inside numbers, measured in Origin 2016

**Status:** done 2026-12-13 (Claude Windows "claude:gmail", `docs/spec/import-ascii.md` 2). Measured in Origin 2016
with `impasc` on small files (`re-workspace/scratch/t698`, local only). From the spec survey of 2026-12-11.
**Size:** S.

## What it does

- New `Delimiter::Space` (Origin's Space): each space separates, so two spaces give an empty cell; trailing blanks are
  ignored. The import window offers it as **Space**; the earlier **Spaces** (runs collapse) is now **Tab/Space**, as
  Origin names it. CLI `--delimiter single-space`; `space` keeps its meaning (Tab/Space) so saved settings read as
  before.
- Blanks and tabs inside a number are dropped (`-1 2` is -12), for every delimiter and fixed widths, also before a decimal comma
  (`1, 5` is 1.5; found by the review).
- Header lines are split into names with Space as with Tab/Space (a line of words wider than the data is not taken
  for names); not measured in Origin.
- Measured, already as Sheaf does: comma, tab and Other give empty cells for doubled, leading and trailing delimiters;
  fixed-width `ColWidths` cuts, the last width repeating. Origin 2016 has no CombineDelimiters option.

## Left

- Origin keeps the trailing blanks of text cells in tab-separated files and every blank of fixed-width text; Sheaf
  trims them.

## Tests

- `crates/io/src/ascii.rs` (`space_and_tab_space_delimiters_and_blanks_inside_numbers_as_origin_2016`).
