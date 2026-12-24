# T211: Cell links: Paste Link, Paste Link Transpose, Remove Links (B5 slice)

**Status:** done 2026-11-20 (Claude Windows "claude:1"), **not measured**. Worksheet cells can be linked to
the cells last copied (Edit and data cell Paste Link / Paste Link Transpose); linked cells follow their
sources inside every edit's undo step; Remove Links (Edit, data cell, column header) keeps the values.
**Size:** M. **Source:** greyed inventory package B5 (Paste Link, Paste Link Transpose, Remove Links).
**Spec:** `docs/spec/workbook-model.md` 13j0; [ADR 0014](../adr/0014-cell-links.md).

**2026-12-23, links follow rows.** A linked cell stayed at its old row number when rows of its sheet were
inserted, deleted, sorted or filtered in place, and then wrote its source's value over the user's own value
there; a link also kept its old source row. Now both ends move with their rows, a link whose source cell or
column is deleted ends with its last value ("n link(s) ended" in the status line), and a cell the user writes
into (Paste, Clear, Fill, Replace, ...) is no longer linked. Tests: `cell_links.rs`, `row_moves.rs`,
`ui_tests/cell_links.rs`.

## Left

- Measure Origin's links (storage as cell formulas, paste rules, display); `.opj` round trip of links.
- The graph window's Paste Link; Paste Special.
