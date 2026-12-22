# T746: Parts of imported graphs that T744 left out

**Status:** in progress 2026-12-22 (cloud session; claimed here because the board is not in the cloud).
**Size:** M.

## Goal

The owner's request of T744 (graphs of imported projects look exactly as in Origin) for the parts named in opj-format.md 14.10: a
fill up to the next plot, the data points and means of a box chart, the distribution curve over a histogram.

## Where

`crates/core/src/distribution_look.rs` (new), `crates/plot/src/{data,plots}.rs`, `crates/io/src/opj/{graph,details}.rs`, Plot Details
(`crates/app/src/dialogs/details_look.rs`), `docs/spec/opj-format.md` section 14, `docs/spec/graphing.md` (last section).

## Steps

1. Find the settings by comparing the records of the sample files with the previews in them.
2. Model, drawing, a control in Plot Details for each setting, import; both formats through the same code.
3. Tests with synthetic records; no sample file, picture or data in the repository.

## Done when

The graphs concerned look like their previews, or 14.10 says what is still missing; all checks pass.

## Don't

Don't guess the meaning of a value that no sample shows: warn on import and draw the usual look.
