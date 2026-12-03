# T638: A mirror whose source column is deleted keeps its values

**Status:** done 2026-12-03 (Claude Windows "claude:3", workbook-model 13g-1). Left item of T615 (claude:2's, who
was stopped by the owner); Sheaf's own design (Origin 2026b not run).
**Size:** S.

## What it does

When a mirror's source column is deleted, `Project::sync_mirrors` (run by `Document` after every edit, before the
recalculation) stops the mirror as Stop Mirroring does: Recalculate None, the source forgotten, its values kept as
plain data instead of a formula that cannot run. Undo of the deletion brings the source and the relationship back.

## Left

- A single stored copy of a mirror's values in memory (in the file: T639).

## Tests

- `crates/core/src/copy_columns.rs`: `a_mirror_whose_source_is_deleted_keeps_its_values`.
