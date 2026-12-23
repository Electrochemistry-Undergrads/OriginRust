# T758: Circle and ellipse fits of points almost on a line

**Status:** done 2026-12-22 (branch `wip/T758-implicit-near-line`).
**Size:** M.

## Goal

A circle or ellipse fit (Analysis > Fitting > Nonlinear Implicit Curve Fit..., `argos fit-implicit`) of noisy points on
a short arc or almost on a line reaches the least-squares minimum, or says that there is none. Found by
[T748](T748-independent-maths-check.md).

## Origin facts

Only the full circle of [fitting.md, section 18](../spec/fitting.md) was measured; it must stay as it is. What Origin does
with points almost on a line, and its Ellipse, are **not measured**.

## What was wrong

The search moved the centre and the size. For a flat arc these run far away together, and the sum of squares barely
depends on them, so the steps became tiny and "no more progress" was taken for the minimum. The ellipse started only from
the half ranges and often ended flat on the points: a sum of squares of 23 where 0.022 is possible. Noisy lines ended at a
random radius, with standard errors that could be 30 times too small. The nearest point of an ellipse came from a scan of angles, which misses it on a long ellipse.

## What it does now

- The curve is solved for by the coefficients of its equation (`crates/fit/src/implicit/conic.rs`). There the straight
  line, the parabola and the pair of parallel lines, where circles and ellipses end that grow without limit, are ordinary
  points, and the search can reach them and compare.
- Several starts, then Newton steps to the minimum. The nearest point is the root of one equation.
- Standard errors and dependencies come from the exact derivatives at the minimum.
- Where a line or a parabola is at least as good as every circle or ellipse, the status and a note say so. The parameters
  are missing values (`--`) and the curve sheet is empty, instead of numbers from wherever the search stopped.
- Notes for a radius or axis that may as well be endless, for several equally good ellipses, and for own starting values
  that lead to a worse minimum.
- `--init` for some of the parameters works with missing cells in the columns.

## How it was checked

- Circles: 600 random data sets (lines, arcs from 0.001 rad, blobs, grids of whole numbers, 4 to 300 points, units 1e-12
  to 1e12, offsets) against a grid search over centres with scipy least_squares in curvature form from the best places;
  three at 50 digits with mpmath.
- Ellipses: 600 random data sets (5 to 150 points) against a separate program with 80 to 300 random starts for the ellipse,
  and fits of the parabola, the pair of lines and the line. No result was above the reference. The earlier code missed
  the minimum (by more than 1e-5 of it) in 252 of the 409 sets with at most 20 points.
- 400 ordinary circles and ellipses against the code before: sums of squares equal to 1e-12, parameters to 2e-6 of their
  standard errors (the earlier stopping rule).
- 24 circles and 24 ellipses of 270 to 3000 points in the same way; 3000 small sets with repeated points, very unequal
  axes and units from 1e-140 to 1e140.
- 1200 exact lines with rounded numbers, in any unit: always "degenerate data".
- Tests: `crates/fit/tests/implicit_near_line.rs`, `crates/core/tests/implicit_compare.rs`.

Time for a full, a short and an almost straight curve: 2000 points 0.02 to 0.06 s (circle) and 0.2 to 0.4 s (ellipse, before
up to 130 s); 5000 points up to 0.2 s and 1.1 s.

## What is left

- Origin's own answers to such data, and its status text, are not measured.
- With more than 200 points the starts are found on 200 of them; the last steps use all.
- The curve that is better than every ellipse is named but not drawn.
