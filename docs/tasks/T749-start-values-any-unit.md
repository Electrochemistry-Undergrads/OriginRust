# T749: Automatic starting values for any unit and offset

**Status:** done 2026-12-22, review findings fixed 2026-12-25.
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
- `crates/fit/src/choose.rs`: the choice is made after fitting. The former start is always one of the candidates, so a fit
  does not end above the one it gives, with two exceptions: it is given up when it is hopelessly behind a sure fit that
  leaves nothing but noise, and more than 200 points are thinned for the search. Held and typed values, bounds and weights count in every candidate; with a value typed for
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

The numbers hold for the data of each comparison only.

- `survey` (one even data set per function with 0.5 % of regular "noise", one change of place or unit at a time): of 2932 fits
  2830 reach the smallest sum of squares found by scipy, before 1508. 10 are refused (183).
- Random data (noise, few or uneven points, parts of the curve, outliers, weights, held, typed and bounded parameters, units
  and places): of 29,516 fits 28,420 reach the smallest sum found, before 18,680. 16 are refused (1150). Six that were right
  before are more than 1 % worse, all with parameters that replace each other, where the last digits decide (ExpDec3,
  ExpGrow, ExpGrow2, ExpAssoc). 272 miss by more than 1 % without any warning (654).
- Speed: a long column is much faster (30,000 rows, a whole fit: Sine, SineSqr and SineDamp 0.4 to 0.6 s instead of 10
  to 16 s, ECS 5 s instead of 350 s, Gauss 0.5 s instead of 2.8 s); the preview of these takes 0.1 to 1.2 s. With 60 points
  all functions together take about half the time. Slower than before by more than half in the random fits with up to 120
  points (median per fit, before and now): HVL 90 and 470 ms, ExpGro3 35 and 420 ms, ExpGrow 55 and 145 ms, Carreau 45
  and 105 ms, Dhyperbl 40 and 75 ms, Lanczos3 30 and 65 ms, Biphasic 30 and 45 ms; Beta, VFT, SRichards1 and 2, Weibull,
  Weibull3, SWeibull1, Belehradek, GaussMod and GammaCDF (all below 60 ms). Debug build with optimisation level 1, on a
  loaded machine; 100,000 rows were not timed again after the review.

After the review two comparisons were run again, with the merged iteration rules. "Right" is within 0.1 % of the smallest
sum of squares found, "silent" is more than 1 % above it without a warning.

| | right | refused | silent | more than 1 % worse than before T749 |
| --- | --- | --- | --- | --- |
| 22,684 random fits up to 3000 rows, before T749 | 13,189 | 1054 | 485 | |
| the same, now | 21,447 | 41 | 183 | 10, each with a warning |
| 18,141 fits (options and global fits), before T749 | 14,031 | 466 | 508 | |
| the same, now | 17,217 | 39 | 302 | 14 |

Tests: `crates/fit/tests/it/start_values.rs`, `start_choice.rs`, `start_search.rs`, unit tests in `choose.rs` and
`library.rs`, tests of the messages and sheets in `dialogs/fit.rs` and `fitting/more.rs`.

## Left

- What the numbers cannot hold: exponentials without an offset of X far from zero, `b^x` in extreme units, polynomials at
  1e6 and above. The fit warns or refuses; fitting.md lists them.
- A fit can end in a side minimum without a warning, mostly with sums of two peaks or terms. More trial shapes would help
  CCE, ECS, GCAS, Pulse, Power1, SawtoothWave, Logistic5, Langevin, Carreau and similar functions.
- ExpDec2, ExpDec3, ExpDecay2, ExpDecay3, ExpGro2 and ExpGrow2 can end with two equal terms, on ordinary data too, with a
  warning, as before. Their start follows Origin's file, so it was kept.
- Sums of three or more terms on very long columns were not made faster: ExpGro3 with 100,000 rows took 226 s in the
  review (the former version was not timed to its end).
- Allometric1 on X far from zero (seconds since 1970) cannot follow the data, before as now: the fit ends at a
  level line or a poor curve, with a warning. ExpAssoc, Exponential, Exp2P, ExpGro2, Asymptotic1, Asymptotic2 and
  BoxLucas1 can be refused there, with the advice to subtract a constant from X.
- One random fit is silently worse than on the working branch without T749 (from all parameters 1 both end here as the
  version before T749 did): Rational1 on 15 points with one far outlier ends at a curve with R-Square 0.05, while the
  other version reaches 0.99 with a pole next to the outlier.
- HVL can stop at the iteration limit, on ordinary data too; it needs better trials, which would also make it quicker. VFT and SLogistic4 have a place with the
  lower bound 0.
- Older hand-written guesses that miss some data: LogNormal, Voigt, PsdVoigt1 and 2, RectHyperbola, Sine and SineSqr with
  uneven X.
- The preview of a rarer function on 300 to 1000 rows that it does not describe (steps, one spike, noise) takes 1 to 5 s
  while the Fit window is drawn, before 0.02 to 0.3 s: ECS, CCE, GCAS, HVL, InvsPoly, ExpGro3, ExpGrow, Pulse,
  DoubleBoltzmann, Beta and Biphasic. The search in the preview needs a time limit, or its own thread.
- RectHyperbola can end at a level line with a parameter near 1e126 and no warning (3 of 7900 random fits); R-Square shows
  it.
- `argos fit` with `--compare` or `--rank` prints only the warnings of the comparison; those of each fit are in the sheets
  that `--save` writes.
