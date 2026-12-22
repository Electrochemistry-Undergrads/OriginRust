# T744: Imported graphs look as in Origin (`.opj` and `.opju`)

**Status:** working 2026-12-22 (cloud session, branch `claude/sharp-tesla-vxnz7a`; claimed here because the board is not in the cloud).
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
