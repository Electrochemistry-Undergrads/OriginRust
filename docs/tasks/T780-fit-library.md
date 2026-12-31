# T780: The fit functions Argos was missing

**Status:** done 2026-12-24; the starting values of the follow-up T780B done 2026-12-27 (54 of the 107 functions; the others are under What is left).
**Size:** L.

## Goal

Newer versions of Origin have about a hundred built-in fit functions of one variable that Origin 2016 does not have:
dose response, binding, enzyme kinetics, growth and others. Argos had none of them. Six functions of Origin 2016 were in
the table of Argos without a usable formula and were not offered.

## Origin facts

Nothing was measured in Origin. The functions follow OriginLab's published fitting function reference, one page for each
function (`docs.originlab.com/origin-help/<name>-fitfunc/`): name, category, parameter order, bounds, derived parameters,
formula and sample curve. The list of LabTalk functions was the second source for the formulas.

The pages have errors. Each correction and its reason is in the notes of `docs/spec/fit-function-catalog.md`, last
section. The formulas that were changed: AllostericShiftLog, Catalytic, DoseRespEC, DoseRespShift, MixedInhibition,
NoncompetitivePartial and NoncompetitivePartial2, NormalCDF, PearsonIV, ThermDena, UncompetitiveInhibition2.

## What it does now

- 101 more functions in the categories Dose Response, Binding, Enzyme Kinetics 2, Enzyme Kinetics, Growth, Expo,
  Exponential, Poly, Periodic and Statistics. They are in every list of the library: the Fit window, Fitting Function
  Organizer, Simulate Curve, `argos fit`, `argos simulate` and the MCP tools.
- ExpGrow3Dec2, Giddings, PearsonIV, SquareWave, SquareWaveMod and FraserSuzuki can be fitted.
- X = 0 gives the limit of the formula, also where the written formula divides by X. Tight-binding inhibition and ligand
  depletion keep their digits with much inhibitor or ligand. Giddings does not overflow.
- 54 of these 107 find their starting values in the data (cases in `tests/start_values/cases.rs`, see What is left). The others start at 1, and each is defined there.
- Simulate Curve and the Organizer draw a curve with the shape of the function: the values of the published sample curves,
  or Argos's own where those show nothing.
- The windows show the equation of a function that is computed by code. Before, they said "(computed in code)"; this also
  changes Voigt and GammaCDF.
- "Mark EC50 on the Graph" works for DoseResp5P, LogisticRichard5, Logistic5 and OneSiteCompFitKi. Boltzmann got its mark
  at the wrong X (the EC50 instead of its logarithm); that is fixed. Where the EC50 is not the middle of the fitted curve
  (DoseRespShift and the like) the mark is refused.

## How it was checked

- `tools/fit-functions-ref.py` has every function written from its page, not from Argos's formulas, and evaluates it with
  mpmath at 60 digits. `crates/fit/tests/it/documented_functions.rs`: 22 points for each function, 1e-12 relative.
- The same test file: names, order, categories and bounds; the area of PearsonIV and Giddings; limits (X = 0, a3 = 0, equal
  rates, no inhibitor, very large arguments); relations between functions (DoseResp5P with s = 1 is DoseResp, full and
  partial inhibition, the two forms of a pair); derived parameters; the shown formula against the code.
- `crates/fit/tests/it/library_fits.rs`: 48 fits of the 44 functions with starting values, on noisy data at three sizes of y,
  give the true parameters back. Another test starts a fit of every added function on its own sample curve: none is
  refused because the formula has no value there (AbsoluteIC50 was, with every parameter at 1).
- `crates/fit/tests/it/start_values.rs` (T780B): the 54 functions with a guess from the data (49 of the 101 new ones, and
  SquareWave, SquareWaveMod, FraserSuzuki, Giddings and PearsonIV), on their data (the sample curves
  of their pages, except TwoSiteTotal, SquareWave and SquareWaveMod: there the sample curves do not give the true values, so
  their true values are set in the cases), fitted from their own guess unchanged, with a shift of X, another unit of X or Y, and an offset of Y where the
  function has one. The smallest sum of squares is that of scipy (`tools/start-values-ref.py`, `fixtures/start_values.rs`).
  Isoenzyme's guess was 0.18 % above the smallest; it is now a grid of the two Km with the two Vmax solved by least squares, and
  it reaches the minimum within 60 iterations (the test's limit for every case but five). LogisticRichard5 was changed, not added.
  Ten guesses were added in T780B: BellPlateau, PlateauShaped, BiphasicConcentration, TwoSiteTotal, ExpAssoc2,
  ExpAssocDelay2 and the two substrate activations take the linear terms by least squares on a grid of the others;
  SquareWave and SquareWaveMod start from their edges on all rows (`crates/fit/src/library/square_wave.rs`).
- Square waves: random waves of 60, 500, 5000 and 100 000 rows, short pulses (duty 0.5 to 2 %) and noise of 20 % of the height
  come within 1 % of the sum of squares of the true wave (`random_square_waves_reach_their_true_wave`). A first version
  searched on 200 thinned rows and missed nearly all waves of 500 rows and more. One bad row, or a gap of 30 % in X:
  `a_bad_row_or_a_gap_does_not_hide_a_square_wave`. ExpAssoc2 with a first step that is over
  within a few of 1000 rows: `a_fast_first_step_is_found_on_many_rows`.
- Held values and bounds (`crates/fit/tests/it/start_choice.rs`): every parameter of the 54 functions held at its true value or
  bounded, noise, a part of the curve and an outlier. Isoenzyme, BiphasicConcentration, ExpAssoc2, ExpAssocDelay1,
  ExpAssocDelay2, LinearQuadSurv, LinearQuadDeath and Sinc have trials in `start.rs`, which know the held values; the guess
  of the square waves takes them itself. `a_held_value_beside_the_true_one` holds values at 0.9 and 1.1 of the true ones, and
  `random_square_waves_with_held_values` holds one or two true values of random waves.
- The survey (`start_values::survey`, ignored): 3639 fits, 3527 reach the smallest sum of squares, 13
  are refused, 5 miss without a warning, 196 of 244 functions reach it with every change; its assertion passes. Changes that cannot be followed (a true pKa or level below its
  bound 0, a logarithm of a concentration above 308) are in `HARD_WHEN` with the limit itself; its other misses are in
  `HARD` or `QUIET`.
- The curves of `argos simulate --plot` were compared by eye with the sample curves of the pages. Curves read off the
  pictures decided the doubtful enzyme formulas.
- `crates/core/src/fit_marks.rs`, `crates/cli/tests/it/fit.rs`, `crates/cli/tests/it/simulate.rs`,
  `crates/app/src/app/ui_tests/fit_library.rs`.

## Not measured

- ThermDena: the sign of the energy and R = 1.98 come from the sample curve.
- ChemDena: the temperature 298 comes from the sample curve.
- UncompetitiveInhibition2: the sample curve falls, the function with x as substrate rises. The page is not clear.
- AllostericModulator, CompetitivePartial2, MixedPartial2 and OperationalDepletion: the sample curves do not agree with the
  printed formula and values. The formula is kept.
- SquareWave: the value exactly on an edge.
- Origin's starting values and fit results for all of these functions.

## What is left

- Starting values for the 53 functions of `NO_GUESS` (`crates/fit/tests/it/start_values.rs`, each with its reason). 48 of them
  need a concentration that the user knows (the inhibitor, activator, substrate and ligand families, Assoc1conc and the
  ligand depletion ones, the bi-substrate reactions); 2 (OperationalDepletion and OperationalDepletionLog) have an Em and a Tau
  that trade off on one curve; 2 need a constant (ChemDena, ThermDena); ExpGrow3Dec2 is the last. Their Vmax and Km start at 1.
  A guess needs the typed value passed into the starting values (`init_for` takes only the data), and then held-value cases
  as in `library_fits.rs`.
- Square waves, starts that are more than 1 % above the true wave (random waves). The only message in these cases is the general
  one that the covariance matrix is singular, which every square wave gives; a miss shows in R-Square and in the curve.
  - Pulses 0.3 to 1 row wide, some of which no row shows: 184 of 400 (500 rows, 5 to 20 periods).
  - One row far off, or on the wrong level (500 rows, 3 to 20 periods, 0.5 % noise): 2 to 5 of 100, and 15 of 100 with a duty
    of 2 to 5 %. One or two edges are then off by a row; the rest of the wave is right. A row more than about ten times the
    height off (at 500 rows) is a pulse of its own for SquareWaveMod: that is the smallest sum of squares.
  - Several bad rows: with 10 of 500 rows far off, about 80 of 100 miss.
  - X from 4 to 7 of 0 to 10 missing: 1 of 100 with 5 to 50 periods, mostly by one row; 3 of 100 for SquareWaveMod with 3 to 5
    periods, where the edges that are left can fit another period.
  - 20 % noise and many periods (100 to 400 on 5000 rows): about half of the starts are 1 to 15 % above.
- ExpAssoc2 with a first step of 0.1 to 0.7 % of the X range on 1000 rows: 52 of 150 random curves still end more than 1 %
  above the fit from the true values (114 before the last change). Such data need a search that looks closely at the
  first rows.
- ExpAssocDelay2: 6 of 60 random curves of 500 rows end more than 1 % above the best fit (17 before the trials). With A2 held
  at 1.05 or 1.1 times the true value the fit of the test curve ends in a side minimum, 26 or 11 % above the smallest sum.
- Square waves with a held value that is not the true one: a start can be above the best wave, for a period or a place that is
  10 % off by up to twice its sum of squares. A duty held 10 % off can be worse (6 of 150 waves of 15 to 60 rows, one of them
  45 times).
- Square waves in a global fit with one shared period that is not held: about half of the fits of two sets miss, as before
  T780B. Type the period from a fit of one set, or hold it.
- BellShaped, SinglepKaFalling, SinglepKaRising and SinglepKaOffset with the true pKa below its bound 0: the fit stops
  12 %, 10 %, 2 % and 21 % above the best value within the bounds. It warns. This is the fit with bounds, not the start.
- ExpGrow3Dec2: six time constants on one curve. Its decay part could start from the two-decay guess; the growth part is
  not written.
- TwoSiteTotal: its case was badly chosen (K1 = 2 and K2 = 1 cannot be told apart; scipy's minimum lay in a flat valley with K1 above 20). The case now has K1 = 0.3, K2 = 3, X from 0 to 15, Bmax 1 and 1.5 and NS 0.05; its reference is from scipy (`tools/start-values-ref.py`). With nearly equal constants the parameters depend on each other and the fit can stop about 1 % above the smallest sum of squares, from the true values too, so the start is not the cause.
- Newer Origin also lists some older functions a second time in the new categories (Boltzmann and DoseResp in Dose Response
  for example). In Argos a function has one category.
- Functions with two independent or two dependent variables (HillBurk, Helix, Line3, LineExp, GaussianLorentz) and implicit
  ones (ModDiode, SolarCellIV) are not in the library.
- Eight older functions have other parameter names or orders on the pages than in Origin 2016 (ExpDec1, LognormalCDF,
  OneSiteBind, OneSiteComp, TwoSiteComp, PearsonVII, Sine, SineSqr). Argos keeps those of Origin 2016.
