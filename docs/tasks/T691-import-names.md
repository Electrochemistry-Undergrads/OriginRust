# T691: Sheet and book names made from the imported file name, as Origin 2016

**Status:** done 2026-12-12 (Claude Windows "claude:gmail", `docs/spec/import-ascii.md` 10). Measured in Origin 2016
with `impasc` on 15 file names (`re-workspace/scratch/t691`, local only). From the spec survey of 2026-12-11.
**Size:** XS.

## What it does

The sheet name is the file's stem cut to 32 characters (trailing blanks dropped) with brackets and parentheses replaced by `_`; the book's long
name is the whole file name (as before).

## Left

- Origin also renames the book's short name from the file (letters and digits only, at most 13, `A` before a leading
  digit); Sheaf's imports keep a free `Book<n>`. Every import path (CLI, window, batch) and many tests use that name,
  so the change is left for a brief of its own.

## Tests

- `crates/io/src/ascii.rs` (`sheet_and_book_long_names_come_from_the_file_name_as_origin_2016_makes_them`).
