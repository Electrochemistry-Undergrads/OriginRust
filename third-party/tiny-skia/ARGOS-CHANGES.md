# Argos changes to tiny-skia 0.11.4

This copy of `tiny-skia` 0.11.4 (BSD-3-Clause, see `LICENSE` here) is used through `[patch.crates-io]`
in the root `Cargo.toml`. `src/`, `Cargo.toml`, `README.md` and `LICENSE` are the released crate, except
for the change below. The tests, examples, CI files and `.gitignore` of upstream are not copied.

## What changed

`#![allow(warnings)]` in `src/lib.rs`, as Cargo shows the warnings of a library with a path. Otherwise only `src/pipeline/blitter.rs`:

- A `Solid` type holds a plain colour (no shader, no mask) that is drawn with `Source` or `SourceOver`.
  `RasterPipelineBlitter::new` sets it when the paint is a solid colour and `force_hq_pipeline` is off.
- `blit_h` and `blit_anti_h` with a partial coverage, `blit_v`, `blit_anti_h2` and `blit_anti_v2` blend
  such a colour directly into the pixels (`blend_solid`) instead of compiling and running the raster
  pipeline for every run of pixels. The arithmetic is the formulas of `pipeline/lowp.rs`, two channels at
  a time (`div255_x2`).

Nothing else changed: no change in `painter.rs`.

## Why

Thin lines (hairlines, `scan/hairline.rs` and `scan/hairline_aa.rs`) draw one or two pixels per step, and
for so few pixels the pipeline costs far more than the blending. Argos draws many thin lines (grid lines,
data lines, the edges of shapes). Measured when this file was added (release build, anti-aliased, 40 canvases of 1200 x 900 with 5000
hairline polylines each): 10.0 s with the released crate, 1.6 s with this copy, 6.2 times faster.

## Consequence

The pixels are the same as those of tiny-skia 0.11.4, byte for byte:

- `crates/plot/tests/it/hairline_pixels.rs` compares hashes of 400 hairline cases (steep, flat, closed,
  clipped at the border, alpha below 1, thinner than a pixel, dashed, without anti-aliasing, zero width).
  The expected values were made by the same file compiled against the released crate.
- A comparison of 20,000 random hairline cases (fixed seed) with the released crate gave a worst
  difference of 0 and no differing byte out of 1,713,600,696.

The change also runs for filled shapes whose anti-aliased edges use `blit_anti_h` with a plain colour.
A comparison of 12,000 random filled shapes, curves and wide strokes with the released crate gave no differing byte
either. The hairline test does not cover those; a change in `blend_solid` must be checked against filled
shapes too.

## Updating to a newer tiny-skia

Copy `src/`, `Cargo.toml`, `README.md` and `LICENSE` from the new release into this folder, then apply the
change to `src/pipeline/blitter.rs` again (the `Solid` type, its use in `RasterPipelineBlitter::new`, and
the arms of `blit_h`, `blit_anti_h`, `blit_v`, `blit_anti_h2`, `blit_anti_v2`). Check that the lowp formulas
have not changed, then run `python3 tools/check.py test hairline` and compare the hashes, and the
comparison program with a fixed seed, before you merge. If the hashes differ, the expected values in the
test must be made again from the new release, not from this copy.
