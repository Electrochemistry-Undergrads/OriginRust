# T725: Graph names with nothing left

**Status:** done 2026-12-14 (Claude Windows "claude:work", `docs/spec/workbook-model.md` section 1).
**Size:** XS.

## What it does

Measured in Origin 2016 by script (`re-workspace/scratch/t725`): `win -r Graph1 ###` names the graph `A` (as a book
name with nothing left gets `A`); `"a b"` gives `ab` and `_-_` stays. Argos refused a graph rename with nothing left
("A graph name needs letters, digits, _ or -."); `Project::rename_window` now names it `A`. Batch Plotting keeps its own
fallback `Graph`. Also recorded: renaming a window to a name another window has opens a dialog in Origin, so a script
cannot measure it further.

## Tests

- `crates/core/src/project.rs` (the graph rename test: `###` gives `A`).
