# T401: Measure the Ternary Contour against Origin 2016

**Status:** done 2026-11-23 (Claude Windows "claude:work", matrices 7k). Origin 2016's Ternary Contour (columns X, Y, Z,
Z) has the Contour - Color Fill look: rainbow, level lines and 8 x 5 levels, as Argos's already had. Its colour scale
has a light gray box above (white for the plain contour), which Argos now copies (`FieldPlot::above_color`).
**Size:** S. **Follows:** T226. **Spec:** matrices 7k.

## Left

- Nothing. The side labels (0 to 100 every 25 for percent data) and the A, B, C side titles are done (T401's
  follow-up, `crates/plot/src/ternary.rs`).

## Tests

- `crates/plot/src/field_tests.rs`: `a_ternary_contour_is_drawn_inside_the_triangle` (the gray box, the ticks).
