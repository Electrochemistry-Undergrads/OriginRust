# T722: Intersect order, touching points and curve ends, measured in Origin 2016

**Status:** done 2026-12-13 (Claude Windows "claude:gmail", `docs/spec/analysis-curve-math.md` item 7). Measured with
`intersect` (`re-workspace/scratch/intersect-touch`, local only). From the spec survey of 2026-12-11.
**Size:** XS.

## What it does

- Points are listed by X from the smallest up when the first curve's X runs one way (Origin's order; a falling curve
  used to list them along the curve).
- An end of either curve that lies on the other is listed also without "touching points", as Origin does; a touch
  inside the curves is still left out.
- Measured, unchanged: a crossing at a vertex of both curves comes once. Not copied: Origin lists a coincident
  stretch at every point of its interpolation grid; Argos keeps the stretch's two ends.

## Tests

- `crates/calc/src/curves.rs` (`intersections_as_origins_intersect`, `end_point_on_other_curve_is_touching`).
