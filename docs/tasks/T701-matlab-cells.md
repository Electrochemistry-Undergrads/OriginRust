# T701: MATLAB cell arrays and 7.3 structures

**Status:** done 2026-12-13 (Claude Windows "claude:work", `docs/spec/import-matlab.md` sections 2 and 3). Follows
T695.
**Size:** S.

## What it does

Measured in Origin 2016 on level 5 files written by `scipy.io.savemat` (a 1 x 3 cell of a row, a text and a 2 x 2
array; a 2 x 1 cell column and a nested cell; a structure with a cell field) and a hand-written MATLAB 7.3 file with a
structure: the plain `impMatlab` skips cell arrays and structures (other variables import as usual); the hierarchical
import lists them and names a cell element by its index, `c(1,2)` (nested `s.cc(1,1)`), and a 7.3 structure's fields
`st.x`. Sheaf now reads level 5 cell arrays (elements in MATLAB's column-major order, each named by its index, nested
cells and structures by path) and MATLAB 7.3 structures (groups whose `MATLAB_class` is "struct") into the one sheet
of the level 5 layout, named as Origin's hierarchical import names them.

## Tests

- `crates/io/src/matlab.rs`: `cell_arrays_give_their_elements_named_by_index`, `a_73_structure_gives_its_fields`
  (the HDF5 test writer's `group_with` gives a group attributes).
- The T690 corruption sweep over the four probe files (scratch `re-workspace/scratch/t686/sweep_tmp.rs`, list
  `sweep-list7.txt`).
