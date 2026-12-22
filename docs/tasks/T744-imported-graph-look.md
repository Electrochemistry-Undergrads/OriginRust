# T744: Imported graphs look as in Origin (`.opj` and `.opju`)

**Status:** done 2026-12-22 (cloud session; claimed here because the board is not in the cloud).
**Size:** L.

## Goal

The owner's request of 2026-12-22: the formatting of all graphs and tables of an imported project is exactly that of
Origin, also for tables with columns made by a formula. T743 gave both formats one reader; this task closes what that reader
left out of a graph's look.

## How it is measured

Origin keeps a small picture of every graph and workbook in the project. The 199 openly licensed `.opju` files used for T743
give pictures to compare with `argos export --graph`. Files and pictures are not committed; tests use synthetic records.

## What is to be read (bytes in opj-format.md section 14)

- hidden plots; axes that run from a larger to a smaller value; the scale factor of a layer's elements (insets)
- tick labels: divide factor, formula, custom ticks, bold, italic, underline, font, colour
- fills: column fill colour, fill under a curve, transparency of line, fill and symbol, two-colour and one-colour gradients
- texts: colour, font, place of turned text
- drawn objects: lines, arrows, curved lines, rectangles, circles

## Done

All of the list, and beyond it: axis breaks, special ticks, reference lines, categories, colour lists, styles of single points, error bands, hatches,
data labels, bins, legends with free lines and names of other layers, heat maps and contours with their levels and colour scales, objects behind the data,
label rows, looks of cell ranges, custom formats, empty cells and cell formulas. Bytes: opj-format.md section 14; model: graphing.md and
workbook-model.md (last section of each). Both formats use the same code.

**Measured** against the previews (355 graphs drawn): the mean difference is 4.1 of 255 grey levels; it was 5.4 before the last part of the work (heat maps and on). What is left on most of them is the
scaling of the small pictures. The largest remaining numbers are previews that are older than the data.

**Tests** (synthetic): `graph_look_tests.rs`, `details_tests.rs`, `grid_style_tests.rs` in `crates/io/src/opj`, `imported_look_tests.rs` in `crates/plot/src`,
`imported_tests.rs` in `crates/core/src`, and a save-and-open test in `project_file.rs`.

## Left

- Not imported: opj-format.md 14.10 (pictures on a graph are reported by a warning).
- Axis breaks, special ticks, reference lines, custom column formats, colour lists, looks of cell ranges and heat maps of cells are only known from `.opju` files.
  An `.opj` file with one of them would show where it keeps them.
- The width of bars on a log axis rests on one file. Compare with Origin when it is at hand.
