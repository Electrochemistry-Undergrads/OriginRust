# T435: Mirror columns

**Status:** done 2026-11-24 (Claude Windows "claude:2"), partly: Argos's own design (Origin 2026b not run).
origin-2026-2027-gaps "Mirror Columns and sheets". Copy Columns to... gains Mirror (live): each copy gets a
reference to its source with Recalculate Auto, so it follows the source and cannot be typed into; the copy
remembers its source and `Project::mirror_source` / `mirrors_of` give the relationship both ways.
**Size:** S. **Spec:** `docs/spec/workbook-model.md` 13g-1.

## Tests

- `copy_columns::tests::mirrors_follow_their_source_and_know_it`,
  `a_text_column_mirror_keeps_the_text` (core).

## Left

- A single stored copy in memory (the file stores it once: T639); whole-sheet mirrors; a window or tooltip that
  shows a column's mirrors and its source.
