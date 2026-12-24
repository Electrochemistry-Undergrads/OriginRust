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
  the size of the data, with the linear parameters solved for each. Data far from zero or in an extreme unit are also
  fitted moved or rescaled where an amplitude has to take up the change, and the result is turned back.
- `crates/fit/src/choose.rs`: the choice is made after fitting. The former start is always one of the candidates, so no fit
  ends above the one it gives (it is given up only when it is hopelessly behind a fit that leaves nothing but noise). Held and typed values, bounds and weights count in every candidate; with a value typed for
  every parameter nothing is searched. More than 200 points are thinned for the comparison.
- The hand-written guesses, among them those that follow Origin, are the same to the last digit at ordinary places and
  units, and their functions start from them at once. DoseResp, Exponential, Hill and ExpAssoc get a second guess where the
  first one does not suit the data, and every guess is made once more without the points that hardly have any weight.
- `crates/fit/src/global.rs`: a global fit starts a free offset of X at the first X of each data set far from zero.
- `crates/fit/src/nlsf.rs`: QR steps for nearly dependent parameters; warnings for a fit that stopped short, a level curve,
  a parameter without effect and one that needs more digits than a number has.
- A formula is prepared once for each set of parameters instead of once for each point (the way that T764 brought in), in
  every ordinary fit. This more than pays for the search.
- GammaCDF no longer panics when `x/b` leaves the range of the numbers.
- The fits of Origin's 25 reference data sets, from Origin's starting values and from Argos's own, give the same digits as
  before.

## Results

@@RESULTS@@

## Left

- What the numbers cannot hold: exponentials without an offset of X far from zero, `b^x` in extreme units, polynomials at
  1e6 and above. The fit warns or refuses; fitting.md lists them.
- A fit can end in a side minimum without a warning, mostly with sums of two peaks or terms. More trial shapes would help
  CCE, ECS, Langevin, Carreau and similar functions.
- ExpDec2, ExpDec3, ExpDecay2, ExpDecay3, ExpGro2 and ExpGrow2 can end with two equal terms, on ordinary data too, with a
  warning, as before. Their start follows Origin's file, so it was kept.
- HVL can stop at the iteration limit, on ordinary data too; it needs better trials. VFT and SLogistic4 have a place with the
  lower bound 0.
- Older hand-written guesses that miss some data: LogNormal, Voigt, PsdVoigt1 and 2, RectHyperbola, Sine and SineSqr with
  uneven X.
