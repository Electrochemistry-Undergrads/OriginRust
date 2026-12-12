# T688: ASCII number spellings and Remove Leading Zeros as Origin 2016

**Status:** done 2026-12-12 (Claude Windows "claude:gmail", `docs/spec/import-ascii.md` 7). Measured in Origin 2016
with `impasc` (`re-workspace/scratch/t688`, local only). Picked from the spec survey of 2026-12-11.
**Size:** S.

## What it does

- Fortran exponents (`1d5`, `1D-3`) are numbers; digits that overflow or underflow (`1e999`, `1e-400`) are text.
- Remove Leading Zeros (Origin's `LeadingZeros`, on by default): off, `007` and `00` stay text
  (`AsciiOptions::remove_leading_zeros`, the import window's tick, `--keep-leading-zeros`).

## Left

- Origin drops every comma inside a number with its default separators (`12,5` is 125); Sheaf keeps its
  digit-grouping rule.

## Tests

- `crates/io/src/ascii.rs` (`number_spellings_are_read_as_origin_2016_reads_them`, 26 tokens with both settings).
