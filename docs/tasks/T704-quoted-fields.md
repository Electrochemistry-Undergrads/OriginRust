# T704: Quoted fields in text imports, measured in Origin 2016

**Status:** done 2026-12-13, no code change (Claude Windows "claude:gmail", `docs/spec/import-ascii.md` sections 6
and 7). Measured with `impasc` and `impCSV` on five small .csv files (`re-workspace/scratch/t704`, local only).
**Size:** XS.

## Result

`impasc` with its default Text Qualifier (NONE) keeps quotes as characters; `impCSV` reads them, with line breaks
inside quotes, doubled quotes, a quote opening a field only right after the delimiter, and an unterminated quote
taking the rest of the file. Argos reads quotes as `impCSV` for every text file and keeps two differences (a quote
after blanks opens a field; an unterminated quote falls back to plain lines), because one engine serves .txt and
.csv files.

## Left

- Whether Argos should split the two entry points (quotes literal for .txt as `impasc`, `impCSV`'s rules for .csv) is
  an owner decision (asked on the board, 2026-12-13).
