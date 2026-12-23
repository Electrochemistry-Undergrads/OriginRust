# T749: Automatic starting values for any unit and offset

**Status:** done 2026-12-22.
**Size:** M.
**Source:** found in [T748](T748-independent-maths-check.md). Argos's own choice; what Origin does with such data was
not measured.
**Spec:** [fitting.md](../spec/fitting.md), section 3 (nearly dependent parameters), 4 (warnings), 5 (any unit and offset).

## Goal

A fit from the automatic starting values should reach the same curve when X or Y is shifted or given in another unit. From
starting values near the truth it does.

## What failed

Checked with 31 library functions, X offsets up to 1.7e9, units from 1e-12 to 1e12 and a Y offset of 1e6:

| Function | Failed from the automatic start |
| --- | --- |
| GaussMod, Weibull3 | X offset of 1000 and above, X unit 1e-9 or 1e9, large Y |
| Chapman, Belehradek, ExpLinear, Log3P1 | several other units |
| Sine | X offset 1e6 |
| DoseResp, Power1 | X unit 1e9; X offset 1000 ("not defined at the starting parameters") |

Most of them warned (singular matrix, dependent parameters, R-Square below 0). Log3P1 with Y near 1e13 returned its starting
values after one step without a warning, and Power1 at 1.7e9 ended as a flat line without one.

## What was done

- `crates/fit/src/start.rs`: functions without a hand-written guess, which started every parameter at 1, now try shapes of
  the size of the data, with the linear parameters solved for each. Data far from zero or in an extreme unit are first
  fitted moved or rescaled where an amplitude has to take up the change, and the result is turned back.
- The hand-written guesses, among them those that follow Origin, are the same to the last digit at ordinary places and
  units. ExpAssoc (not Origin's) is the exception for data that do not begin at 0.
- `crates/fit/src/nlsf.rs`: QR steps for nearly dependent parameters; warnings for a fit that stopped short, a level curve,
  a parameter without effect and one that needs more digits than a number has.
- The fits of Origin's 25 reference data sets, from Origin's starting values and from Argos's own, give the same digits as
  before.

## Results

Of 2932 fits (190 functions, one change of place or unit at a time) 2829 reach the smallest sum of squares found by scipy,
before 1508. 10 are refused (183), 0 are wrong without a warning (45). Test: `crates/fit/tests/start_values.rs`; the ignored
test `survey` prints the numbers.

## Left

- What the numbers cannot hold: exponentials without an offset of X far from zero, `b^x` in extreme units, polynomials at
  1e6 and above. The fit warns or refuses; fitting.md lists them.
- ExpDec2, ExpDec3, ExpDecay2 and ExpDecay3 on data that begin less than one range length away from zero can stop short, with a
  warning, as before. Their start follows Origin's file, so it was kept.
- HVL with a centre below zero can stop at the iteration limit; VFT and SLogistic4 have a place with the lower bound 0.
