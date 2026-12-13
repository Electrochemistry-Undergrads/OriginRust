# T703: Matrix Shrink with missing cells, measured in Origin 2016

**Status:** done 2026-12-13 (Claude Windows "claude:gmail", `docs/spec/matrices.md` section 4). Measured in Origin
2016 with `mshrink` (`re-workspace/scratch/t703`, local only). From the spec survey of 2026-12-11.
**Size:** XS.

## What it does

A missing cell counts as 0 in its block's mean, which is divided by all the block's cells (Sheaf left the gap out and
divided by the cells with values); a block of only missing cells stays missing.

## Tests

- `crates/core/tests/matrix_origin.rs` (`shrink_counts_a_missing_cell_as_zero_in_its_blocks_mean`).
