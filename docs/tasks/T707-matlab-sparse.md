# T707: MATLAB sparse arrays and 7.3 cell arrays

**Status:** done 2026-12-13 (Claude Windows "claude:work", `docs/spec/import-matlab.md` sections 2 and 3). Follows
T695 and T701.
**Size:** S.

## What it does

Measured in Origin 2016 on a level 5 file written by `scipy.io.savemat` (a 2 x 3 sparse matrix `S` and a column `y`)
and a hand-written MATLAB 7.3 file with a 1 x 2 cell array: the plain `impMatlab` reads the sparse matrix dense, `S 1`,
`S 2`, `S 3` with the empty cells 0, before `y 1`; its hierarchical import names the 7.3 cell's elements `c(1,1)`,
`c(1,2)` (as level 5 cells, T701). Argos left both out; it now lays sparse arrays out dense (compressed columns: row
indices, column starts, values; the real part of a complex one) and follows a 7.3 cell array's object references into
`#refs#`, naming the elements by their index in MATLAB's order. The HDF5 reader decodes object references (class 7)
as addresses; the plain HDF5 import leaves reference datasets out with a warning, as before.

## Tests

- `crates/io/src/matlab.rs`: `a_sparse_array_is_laid_out_dense`, `a_73_cell_array_gives_its_elements`.
- `crates/io/src/hdf5/tests.rs`: `object_references_are_left_out_with_a_warning` (test writer `T::Ref`).
- The T690 corruption sweep over both probe files (scratch, `sweep-list8.txt`): no panic.
