# T805: Violin settings of the Distribution tab

**Status:** working 2026-12-26 (builder; not yet merged).
**Size:** M.

## Goal

Origin's Plot Details Distribution tab for violins: Split Violin, Scale (Count, Width, Area), Scale to Maximum, the
bandwidth rule and Extend, and Inner Split by. Graphing spec 14.22 says these were not done.

## Origin facts

From OriginLab's published help (not measured in Origin; the help gives no default values):

- "The (Plot Details) Distribution Tab": Curve Type Kernel Smooth; Bandwidth Scott, Silverman, k*SD or Custom;
  Extend (%bandwidth) moves the end points by that share of the bandwidth; Scale Count, Width or Area; Scale to
  Maximum(%) doubles the amplitude at 200; Inner Split by (2 Levels Only) with Scale within Plot/Panel.
- "Violin Plot": Split Violin needs at least two columns, and the last one holds exactly two categories.

## What it does now

- Plot Details > Distribution tab of a violin: Curve Type, Bandwidth (with k and Custom value), Extend, Scale, Scale to
  Maximum, Inner Split by (only columns of the sheet with exactly two levels), Scale within Plot/Panel and the two
  colours of the halves. The settings go to every violin of the layer; undo works.
- Scale: Width (the default, as before), Count (the widest part in proportion to the number of values) and Area (every
  curve with the area of the largest; the layer keeps the Width-mode widest part).
- Scale to Maximum sets the amplitude; Extend and the bandwidth rules are passed to the density of `argos-calc`.
- Split Violin (template `split-violin`, Plot > Statistics > Split Violin): the last selected column must hold exactly
  two levels; the left half is the first level, the right half the second. Other numbers of levels are refused with
  the reason.
- CLI: `argos plot --violin-bandwidth --violin-extend --violin-scale --violin-scale-max --violin-split
  --violin-scale-within`. MCP: the same keys in the style (`violin_bandwidth` and so on).
- A default style is not written to the file, so old files and the golden violin drawing do not change.

## How it was checked

- `crates/plot/src/violin_scale_tests.rs`: widths of the three Scale modes (equal widest part; Count ratio 12/40; equal
  areas in Area mode to 1e-9), Scale to Maximum at 200, the Extend end points against the data range plus the
  bandwidth, the bandwidth rules, split halves as separate densities, refusal of a column without two levels,
  Scale within Plot.
- The density under all of this is the one of `argos-calc`, checked against scipy (`tools/kde-ref.py`,
  `crates/calc/tests/it/scipy_kde.rs`).
- `crates/cli/tests/it/violin.rs`: the settings saved for every violin, Split Violin with its two-level rule, and the
  option checks.
- `crates/app/src/app/ui_tests/violin.rs`: the Distribution tab controls with undo.

## What is left

- Not measured: the default Scale, Extend and Scale to Maximum of Origin, whether Count uses the values of the whole
  violin or of each bin, and where Origin puts the colours of the halves when Fill is by point.
- Not checked against scipy at plot level: the scaled half widths. Only the density under them is.
- The Fill of a violin in Plot Details (the fill colour is still Argos's), curve types other than kernel smooth, the
  curve next to a box, violins from binned data, grouped violins from indexed data.
