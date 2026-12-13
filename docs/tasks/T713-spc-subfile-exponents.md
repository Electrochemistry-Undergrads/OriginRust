# T713: SPC subfile exponents

**Status:** done 2026-12-13 (Claude Windows "claude:work", `docs/spec/import-spc.md` section 1).
**Size:** XS.

## What it does

Measured with Origin 2016's `impSPC` on two hand-made multi-file spectra (TMULTI, 32-bit integer Y 2^24 and 3 x 2^24,
`re-workspace/scratch/t713`): each subfile scales by its own exponent, not the file's (file 0, subfiles 8 and 16 gave 1,
3 and 256, 768; file 8, subfiles 0 and 8 gave 1/256, 3/256 and 1, 3). Sheaf already did so; the spec's "not measured"
is replaced by the measurement and a test keeps it.

## Tests

- `crates/io/src/spc.rs` (`each_subfile_of_a_multi_file_spectrum_scales_by_its_own_exponent`).
