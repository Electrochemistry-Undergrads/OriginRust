# T780: The fit functions Argos was missing

**Status:** done 2026-12-24; the starting values of the follow-up T780B are in progress 2026-12-26 (see What is left).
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
- 51 of them find their starting values in the data (cases in `tests/start_values/cases.rs`, see What is left). The others start at 1, and each is defined there.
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
- `crates/fit/tests/it/start_values.rs` (T780B): the 51 functions with a guess from the data, on their data (the sample curves
  of their pages, except TwoSiteTotal, SquareWave and SquareWaveMod: there the sample curves do not give the true values, so
  their true values are set in the cases), fitted from their own guess unchanged, with a shift of X, another unit of X or Y, and an offset of Y where the
  function has one. The smallest sum of squares is that of scipy (`tools/start-values-ref.py`, `fixtures/start_values.rs`).
  Isoenzyme's guess was 0.18 % above the smallest; it is now a grid of the two Km with the two Vmax solved by least squares, and
  it reaches the minimum within 60 iterations (the test's limit for every case but five). LogisticRichard5 was changed, not added.
  The nine guesses added in T780B (BellPlateau, PlateauShaped, BiphasicConcentration, TwoSiteTotal, ExpAssoc2, ExpAssocDelay2,
  SquareWave, SquareWaveMod, and the two substrate activations found later) are the same kind: the linear terms by least squares on
  a grid, and the square waves from their crossings and a zoomed grid. The survey (`start_values::survey`, ignored) lists the change letters that miss, see What is left.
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
- Square waves: the middle level that splits the two phases is (min + max) / 2 of the data, so one outlier at an extreme can move the split, and the zoomed grid then starts from the wrong phases. Not seen in the 80 random waves of the test.
- ExpGrow3Dec2: six time constants on one curve. Its decay part could start from the two-decay guess; the growth part is
  not written.
- TwoSiteTotal: its case was badly chosen (K1 = 2 and K2 = 1 cannot be told apart; scipy's minimum lay in a flat valley with K1 above 20). The case now has K1 = 0.3, K2 = 3, X from 0 to 15, Bmax 1 and 1.5 and NS 0.05; its reference is from scipy (`tools/start-values-ref.py`). With nearly equal constants the parameters depend on each other and the fit can stop about 1 % above the smallest sum of squares, from the true values too, so the start is not the cause.
- ExpAssocDelay2 (T780B): fixed. The grid also visited the steps in the wrong order (second time before first), which is not this function's curve, and it tied with the right order; rounding picked the wrong one, and the picked one depended on the unit of Y. The grid now skips those orders, and so does the pair of EC50s of BiphasicConcentration and the pair of K of TwoSiteTotal. The named test `functions_that_failed_follow_every_change` covers Y and offsets for these three.
- The survey (`start_values::survey`, ignored): 3569 fits, 196 of 244 functions whole, 13 refused, 5 wrong without a warning; its assertion passes. The changes that cannot be followed (a shift of X below 0 for the pKa functions, an offset of Y below 0, X of OneSiteHomologous shifted by 1000 or more) are in `HARD_WHEN`, each with its reason; the rest of its misses are in `HARD` or `QUIET`.
- The search for starting values that follows any unit and offset (T749, `crates/fit/src/start.rs`, `choose.rs`): the 49
  functions with a guess from the data have cases in `tests/start_values/cases.rs` and are tested for a shift, a unit and an
  offset; the others are in `NO_GUESS`.
- Newer Origin also lists some older functions a second time in the new categories (Boltzmann and DoseResp in Dose Response
  for example). In Argos a function has one category.
- Functions with two independent or two dependent variables (HillBurk, Helix, Line3, LineExp, GaussianLorentz) and implicit
  ones (ModDiode, SolarCellIV) are not in the library.
- Eight older functions have other parameter names or orders on the pages than in Origin 2016 (ExpDec1, LognormalCDF,
  OneSiteBind, OneSiteComp, TwoSiteComp, PearsonVII, Sine, SineSqr). Argos keeps those of Origin 2016.
