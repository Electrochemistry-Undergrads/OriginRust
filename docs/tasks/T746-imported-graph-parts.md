# T746: Parts of imported graphs that T744 left out

**Status:** done 2026-12-22 (cloud session; claimed here because the board is not in the cloud).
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

## Done

- **Fill to the next plot** (one sample graph): the area between a plot and the next one, also with a gradient; the last plot has none.
- **Box charts** (two files): colour and width of the box, its fill, no box, the data points over it, the mean with a symbol of its own.
- **Histograms** (two files): the lognormal curve. Its height is counted with the bin size Origin would choose itself when the number of bins was given.
- **A mistake of T744 put right:** the outline of bars and the width of the hatch lines were read from each other's fields. Bars with a thick
  outline, bars without one and hatched bars now look like the previews.
- Plot Details has a Box tab, a Distribution tab for histograms and the fill mode "Fill to next data plot". They are Argos's own arrangement of these
  settings; compare them with Origin when it is at hand.

The mean difference from the previews is 4.02 of 255 grey levels (4.07 before; 355 graphs). Bytes: opj-format.md 14.5; model: graphing.md, last section.

**Tests** (synthetic): `graph_look_tests.rs` (io), `imported_look_tests.rs` (plot), `ui_tests/distribution_look.rs` (app), the save-and-open test in `project_file.rs`.

## Left

- The line that joins the means of box charts: one graph shows it, but no byte was found that tells it from a graph of the same file without it.
- Other box styles and other distribution curves have not been seen: a warning on import, and the usual look.
- One graph has tick labels turned by 110 degrees in the file, and its preview shows about 20.
