# T764: Nonlinear curve fit with errors in X and Y

**Status:** done 2026-12-24 (cloud session). Origin's documentation read, not measured in Origin.
**Size:** L. **Spec:** fitting 19.

## Goal

The ordinary nonlinear fit of one curve can count the errors of X as well as those of Y: orthogonal distance regression
(ODR). Before, only the straight line (T15's Fit Linear with X Error) and the circle and ellipse (T91) could.

## Origin facts

Documented, not measured (pages in the spec): the fit window's Iteration Algorithm offers Orthogonal Distance Regression
beside Levenberg Marquardt; it is ODRPACK95; X and Y both have weights, and the error columns of the sheet are taken for
them by themselves. Its R-square, degrees of freedom and bands have no formula of their own on the pages.

## What it does

- `crates/fit/src/odr.rs`: the shifts of X are eliminated point by point (the nearest point of the curve, searched over the
  whole curve), Levenberg-Marquardt runs over the parameters alone. Fixed parameters, bounds, weights, Scale Error,
  tolerance, iterations, missing and masked cells work as in the other fits.
- Fit window: Iteration Algorithm, and an X errors box on Data Selection. `argos fit --algorithm odr --xerr COLUMN`, MCP
  `fit` (`algorithm`, `xerr`); both can now choose the simplex too.
- A straight line, a polynomial, ROUT, a global fit, a surface and `--xerr` without the algorithm are refused with a
  message. `--xerr` was ignored before.
- A formula is prepared once per set of parameters (`Host::varies` in the expression crate), not at every point: 6 times
  faster. The ordinary fits do not use it yet.

## How it was checked

None of the references is Origin.

- 1700 random fits (line, exponential, Gauss, Boltzmann, power, sine, cubic, hyperbola; 3 to 60 points, units 1e-12 to
  1e12, offsets up to 1e6, X errors of 0 at some or all points) against scipy.odr: parameters within 1e-5 standard errors,
  errors to 1e-4, sums of squares to 1e-7 for those that end in the same minimum. In 36 of 1700 the sum here is lower, and
  scipy mostly goes there too when it starts from here. In about 4 of 100 another minimum or a curve that runs away (a Gauss of
  width 0, a Boltzmann of height 1e13) ends higher or later than scipy's; nearly all have 1 or 2 degrees of freedom.
- The same sweep once more on the finished code with new random numbers: 568 of 600 agree. Of the other 32, all but a few
  with 1 or 2 degrees of freedom, 4 end at a sum more than 1 % higher than scipy's (Gauss, sine, cubic with 5 or 6 points).
- 600 fits with a fixed parameter, a bound, all X errors 0 (the ordinary fit), missing values, other units and the
  straight line (the fit of `xerr.rs`): the same to 1e-8 (line, bounds, units, missing values) or 5e-5 standard errors
  (against the ordinary fit and scipy, which stop at their own tolerance).
- 800 hard cases (large X errors, waves, steep steps, cubics): the sum of squares at the end is that of a dense search of
  the nearest points to 1e-7, or the search was too coarse and a finer one or 40 digits confirm the sum here.
- 168 exact and nearly exact data sets: errors exactly 0, or not.
- 150 files through `argos fit`: the printed table, warnings and degrees of freedom against scipy; the same files without
  the algorithm print the same text as the program before this change.
- Permanent tests: `crates/fit/tests/odr_reference.rs` (`tools/odr-ref.py`), `crates/core/src/fitting.rs`,
  `crates/cli/tests/fit.rs`, `crates/mcp/tests/executor.rs` and the window test
  `the_fit_window_fits_with_errors_in_x_and_y`.

## Left

- No global fit, surface fit or ROUT with X errors; the windows Compare Models, Rank Models and Compare Datasets have no
  algorithm choice.
- X weights come from an error column only; Origin's other weighting methods for X are not offered.
- R-square, the prediction band and what Origin does without an error column are not measured.
- A function that has no value where its exponential overflows (Boltzmann with a step 700 times narrower than the data)
  stops at that width, as in the ordinary fit.
- Correlated errors of X and Y are not taken into account.
