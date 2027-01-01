# T786: Distribution and special functions with Origin's names

**Status:** done 2026-12-24.
**Size:** L.

## Goal

About 120 functions of OriginLab's function reference were unknown to a column formula: the cumulative distribution
functions, densities, inverses, and the special functions. A formula of an Origin project must calculate in Argos too.

## Origin facts

The pages are `https://docs.originlab.com/labtalk/ref/<name>-func/`, one per function, and the list
`https://docs.originlab.com/labtalk/guide/lt-supported-functions/`. Nothing was measured in Origin for this task.

- Tail codes: 1 upper, 2 lower (default), 3 both, 4 the middle. The functions of Origin 2026b also have 0.
- `invt` and `invf` are cumulative probabilities, `ttable` and `ftable` the points. `incf` is an upper tail.
- `norminv` has no mean and deviation. `gamcdf(g, a, b)` has the scale last, `wblcdf(x, a, b)` the scale first.
- `jn(x, n)` has the order last, `besselj(nu, x)` first; `bessel_i_nu(x, nu)` has the order `nu/4`.
- The formula of the Landau pages has a shift of `2/pi sigma ln(sigma)`.
- The page of `wblinv` prints `(-a ln(1-p))^(1/b)`; the inverse of `wblcdf`, as its page defines it, is `a (-ln(1-p))^(1/b)`.
  Argos takes the inverse. No page prints a number for it.
- The pages of `normpdf` and `landaupdf` state `x` above 0 and from 0. Argos does not apply these two ranges.
- Printed numbers: `chi2cdf(150, 3, 1)` 2.6349139284881E-32, `fcdf(1000, 20, 20, 1)` 9.0714457299284E-26,
  `landaucdf(3, 1, 2)` 0.49652926200883, `betainv(0.8975362, 8, 10)` 0.5928749129231, and one or more on about 25 pages.

## What it does now

- 26 cumulative functions, 17 densities, 18 inverses (`crates/expr/src/dist.rs`, `dist_integral.rs`) and 59 special
  functions (`special.rs`, `bessel.rs`), on shared numerics in `numeric.rs`. Each tail is computed by itself, so a very
  small one keeps its digits.
- They work wherever a formula does: Set Column Values, cell formulas, row filters, conditional formats, function graphs,
  matrices, user fitting functions, the command line and MCP.
- The Function menu of Set Values has the new groups Cumulative distribution, Probability density and Inverse distribution,
  and a longer Special; Search Functions finds them.
- `j1(x)` for `|x|` below 0.1 has its digits relative to its value; before, the error was 1e-16 beside 1, and `j1(0)` was
  -1.6e-16.

The list, the ranges and every choice of Argos's own are in `docs/spec/expression-language.md`, section 3.2.

## How it was checked

- `crates/expr/tests/it/dist_functions.rs`: the printed numbers, tail codes, ranges, ends, inverses, and identities.
- `crates/expr/tests/it/dist_reference.rs`: 935 formulas against `tools/expr-dist-ref.py` (mpmath with 40 digits, scipy for the
  studentized range).
- Not kept: 23600 more formulas of that script, all within 5e-13 of their value except the Airy functions near -100 (1.1e-12
  close to a zero) and the studentized range (4e-10 beside scipy); 280 with parameters to 1e12 against scipy, where the few differences were scipy's (five looked up
  with mpmath); 32900 with infinite, huge and tiny arguments, for hangs and for probabilities outside 0 to 1.
- The review found cells that took minutes: `srangecdf` with a large `q` and many degrees of freedom, and `besseli` with a
  huge order and argument. Both are mended and tested. 4500 random arguments of `srangecdf`, `nctcdf`, `besseli` and
  `besselk` then took at most 0.13 s each in an optimised build.
- Some printed numbers are less accurate than Argos, by mpmath: `landauinv(0.2, 1, 2)` in the 7th digit,
  `tcdf(38.9036068506926, 30, 3)` in the 4th, five others from the 9th digit on.
- A CLI filter, MCP, and the Function menu and search in the window, looked at in a running window.

## Not measured

- The results outside the ranges, where a page says nothing: 0, 1 or missing.
- Tail code 0 (twice the smaller tail here) and unknown tail codes (missing here).
- Whole-number arguments with a fraction (cut here).
- The factor of `bessel_k_nu_scaled`: `exp(x)` here, as for the orders 0 and 1; its page writes `exp(-x)`.
- Which formula `wblinv` follows for a shape other than 1: the inverse of `wblcdf` (here) or the one printed on its page.
- Whether `normpdf` and `landaupdf` refuse an `x` below 0, as their pages say (here they do not).
- The parameters of `loglogisticpdf`, whose page has no formula.

## Excel import

Excel's distribution functions (NORM.S.DIST, NORM.DIST, T.DIST, CHISQ.DIST, WEIBULL.DIST and the legacy names, with
the `_xlfn.` prefix) become these functions when an Excel file is read, with Excel's argument order, tails, flags and
whole-number degrees of freedom. import-excel.md, section 4. The Excel values are not measured against Excel itself.
The cases where Excel gives #NUM! outside a function's domain are missing values in the translation for the cases listed
there (section 4), the others keep Argos's value; the end values of the densities at 0 and the refusal of BINOM.DIST at
probabilities 0 and 1 are in section 4 as well. CHISQ.INV.RT with a probability from a cell, or below 0.000001, keeps its
stored value (chi2inv takes the lower tail only), and so does a formula whose translation passes 8192 characters.

## What is left

- Complex arguments, which Origin allows for `erfi` and the functions `besselj`, `bessely`, `besseli`, `besselk`.
- `ksdensity`, `ks2density`, `ks2d` and the estimates `gamfit`, `wblfit`, which work on whole columns.
- More than 200 groups in the studentized range, and a very large non-centrality.
