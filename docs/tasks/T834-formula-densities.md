# T834: Formula functions kernelwidth, ksdensity, ks2density, and gamfit and wblfit in Before Formula Scripts


**Status:** done 2026-12-26 (cloud session, `claude/sleepy-brown-d0b0im`). Follows OriginLab's published pages; not measured in Origin. `ks2d` and `kernel2width` left.
**Size:** M.

## Goal

A column formula can estimate a kernel density (1D and 2D) and can take the maximum likelihood parameters of a gamma or
Weibull sample. Today these names are unknown (docs/spec/expression-language.md, end of section 3.2, lists them as missing).

## Origin facts (all from OriginLab's help pages; nothing here was measured for these functions)

Pages: `https://docs.originlab.com/labtalk/ref/<name>/`.

- `kernelwidth-func`: `w = kernelwidth(vX)`, `w = 0.9 s n^(-1/5)`, `s = min(SD, IQR/1.349)`; n = number of values of vX,
  SD = standard deviation, IQR = interquartile range.
- `ksdensity-func`: `y = ksdensity(x, vX, w) = 1/(n w) sum_i K((x - vX_i)/w)`, `K(u) = exp(-u^2/2)/sqrt(2 pi)`, `w > 0`.
  x is one number, vX a vector, w the bandwidth.
- `ks2density-func`: `z = ks2density(x, y, vX, vY, wx, wy)
  = 1/n sum_i 1/(2 pi wx wy) exp(-(x-vX_i)^2/(2 wx^2) - (y-vY_i)^2/(2 wy^2))`, `wx, wy > 0`.
- `gammafit-func` (title "Gamfit"): `gamfit(vX, a, b)`: maximum likelihood estimates, a = shape and b = scale (both
  outputs); density `x^(a-1) e^(-x/b) / (Gamma(a) b^a)`. Newton-Raphson.
- `wblfit-func`: `wblfit(vX, a, b)`: maximum likelihood, **a = scale, b = shape** (both outputs); density
  `b a^(-b) x^(b-1) e^(-(x/a)^b)`. Newton-Raphson.

Measured in Origin (another tool, not these functions): `crates/calc/tests/data/origin/distfit.json` holds the gamma and
Weibull estimates of Origin's Distribution Fit (same maximum likelihood); use them as reference numbers.

**Argos's choice** (the help says nothing):
- Missing and non-finite values of a data column are left out; for ks2density a row with either value missing is left out.
- Quartiles of `kernelwidth` are those of the violin plot (`quantile_origin`, crates/calc/src/stats.rs): for n sorted
  values, h = n p (a whole number up to rounding counts as whole); if whole, the mean of values h and h+1 (1-based,
  clamped), else value ceil(h). If IQR is 0, s = SD (as crates/calc/src/kde.rs does).
- kernelwidth is missing for fewer than 2 values or SD 0. A density is missing for no data or w, wx, wy not above 0; a
  *typed* number not above 0 is refused with a message (the `checks` mechanism).
- gamfit and wblfit: a and b are both missing for fewer than 2 values, any value <= 0, or all values equal (also when
  `ln(mean) - mean(ln x) <= 0`). This follows `estimate` in crates/calc/src/distfit.rs.
- Since a formula is one expression, `gamfit`/`wblfit` work as a statement of Before Formula Scripts, the box where
  LabTalk script lines go. Declarations without `=` (`double a, b;`) are ignored.

## Where

- `crates/expr` may not depend on `calc` (`calc` holds its own versions). Write the small maths again in `expr`.
- New file `crates/expr/src/density.rs` with `pub(crate) static TABLE: &[(&str, Func)]`; `mod density;` in `lib.rs`;
  add `.chain(density::TABLE)` in the lookup loop of `crates/expr/src/funcs.rs` (near line 127, beside `moving::TABLE`).
- Copy the pattern of `crates/expr/src/stats_fn.rs`: `ColumnFn::new(lo, hi, cols, run)`, `column_fn!`, `present`,
  `pairs`, `checks`. `run(cols, s)` gets the column arguments in `cols` and the other arguments in `s`, in order.
  - kernelwidth: `ColumnFn::new(1, 1, &[0], ..)`, returns a vector of one value.
  - ksdensity: `ColumnFn::new(3, 3, &[1], ..)`: cols = [vX], s = [x, w]. Checks on position 2.
  - ks2density: `ColumnFn::new(6, 6, &[2, 3], ..)`: cols = [vX, vY], s = [x, y, wx, wy]. Checks on positions 4, 5.
  - Do NOT use `.vector()` or `.flex()`. A number argument that reads a column (`ksdensity(col(A), col(B), 1)`) is
    already evaluated row by row. Do not change `eval.rs`. Test that this gives a column.
- gamfit/wblfit: two internal entries per function (for example `_gamfit_a`, `_gamfit_b`, `_wblfit_a`, `_wblfit_b`),
  each `ColumnFn::new(1, 1, &[0], ..)`. Then in `Expr::parse_with_script` (crates/expr/src/ast.rs, about line 328):
  - before looking for `=`, a statement that is `gamfit(...)` or `wblfit(...)` (name followed by `(`, ends with `)`,
    case-insensitive): take the text inside, `rsplitn(3, ',')` gives b, a, data (the data text may hold commas). a and b
    must be valid variable names (same test as now) and different. For each, `Expr::parse("_gamfit_a(<data>)")`,
    `substitute(&vars)`, then replace/push the variable as the `name = expression` path does.
  - a statement that starts with `double ` or `int `, has no `=` and is a comma list of names: skip it.
  - a column formula that itself calls `gamfit(...)`/`wblfit(...)` must give an error saying to put it in Before Formula
    Scripts (today: unknown function; change the message where unknown names are reported in parser.rs, or keep it
    simple with a check in that place).
  - The script is already saved in `.argos` (`Column::before_formula`, crates/core/src/formula.rs); nothing to do there.
- Gamma shape: solve `ln k - digamma(k) = s`, `s = ln(mean) - mean(ln x)`, by Newton exactly as `gamma_shape`,
  `ln_minus_digamma`, `k_trigamma_minus_1`, `trigamma` in `crates/calc/src/distfit.rs` (copy them; `digamma` is
  polygamma order 0 in `crates/expr/src/special.rs`, make it `pub(crate)`). Scale = mean / k.
- Weibull: copy `weibull_estimates` of the same file (bisection on the shape, data divided by their maximum).
- Function menu: `FUNCTIONS` in `crates/app/src/dialogs/set_values.rs`: kernelwidth in "Column statistics";
  ksdensity and ks2density in "Probability density". Examples must start with the name and evaluate on A = [1,2,3]
  (test `every_listed_function_evaluates_in_the_expression_engine`). Do not list gamfit/wblfit or the `_` names there;
  instead add `gamfit(col(A), a, b);` to the hint text of the Before Formula Scripts box (near line 1530).
- CLI and MCP use the same parser; check `grep -rn before_formula crates/ops/src` and add nothing if there is no script.

## Steps

1. `density.rs` with the three density functions and the four internal fit functions; register them.
2. Script statements in `parse_with_script`, with a unit test.
3. Function menu entries and hint.
4. Tests, docs: expression-language.md (section 3.2: remove the five from "Not there" except ks2d, say what is Argos's
   choice; section 6.1: the gamfit/wblfit statements), feature-parity row "Built-in functions" (line about 146).

## Tests and reference numbers

New file `crates/expr/tests/it/density_functions.rs` (`mod density_functions;` in `main.rs`), helpers as in
`column_functions.rs`. Relative tolerance 1e-9. Numbers computed with scipy (`gaussian_kde`, `stats.norm`,
`multivariate_normal`, `brentq`), not with the code under test.

Example 1, A = 1, 2, 4, 8, 9, 12:
- `kernelwidth(col(A))` = 2.72703796433 (SD 4.335896677736, quartiles 2 and 9)
- `ksdensity(x, col(A), kernelwidth(col(A)))`: x=0 0.05018086217, x=4 0.06951281915, x=9 0.0662658072, x=20 0.0003385154538
- `ksdensity(x, col(A), 1.5)`: x=0 0.05498381533, x=4 0.06998687247, x=9 0.08599236035
- IQR 0: A = 5,5,5,5,5,5,9: `kernelwidth` = 0.9220062664

Example 2, X = 1.2, 2.5, 3.1, 4.8, 2.2 and Y = 2.1, 3.4, 2.8, 5.2, 1.9:
- `ks2density(3, 3, col(X), col(Y), 0.5, 0.7)` = 0.1398501095
- `ks2density(1.2, 2.1, col(X), col(Y), 0.5, 0.7)` = 0.103353938
- `ks2density(4, 5, col(X), col(Y), 1, 1)` = 0.02747845276
- `ks2density(col(X), col(Y), col(X), col(Y), 0.5, 0.7)` gives 5 values, the first 0.103353938.

Example 3 (matches Origin's Distribution Fit, measured, distfit.json books A_all and B_all; read the data there):
- A_all, gamfit: a = 106.5083875609, b = 0.0970972043; wblfit: a = 10.8062220786, b = 10.84075315031
- B_all, gamfit: a = 4.027913915516, b = 0.7405487627668; wblfit: a = 3.383256974194, b = 2.102285025423
- A = 9.1, 10.4, 11.2, 9.8, 10.1, 12.3, 8.7, 10.9, 11.6, 9.4, 10.0, 10.6 (that is A_all).
Test through `Expr::parse_with_script("double a, b; gamfit(col(A), a, b);", "a")` and `"b"`.

Also test: missing values skipped; fewer than 2 values, a zero or negative value, equal values give missing; typed w = 0
is refused; a script name used in the data argument; gamfit in the formula gives the helpful error.

One app test beside `crates/app/src/app/ui_tests/set_multiple.rs` (`a_before_formula_script_...`): script
`gamfit(col(A), a, b);`, formula `a*b` gives the mean of A; save and reopen keeps the script.

Run: `python3 tools/check.py test density`, then the Set Values tests (`test set_values`).

## Done when

The five functions work in Set Column Values as above, tests pass, spec and parity rows are true.

## Don't

- Do not add a dependency from `expr` to `calc`, do not touch `Cargo.toml`, `eval.rs`, `distfit.rs` or `kde.rs`.
- Do not write "measured in Origin" for these functions.
- Do not touch Data/worksheet analyses or other tasks' files.

## Left out

- `ks2d(vx, vy[, bandwidth, grid, interp, binned])` (page `labtalk/ref/ks2d/`: bandwidth 0 bivariate diffusion
  estimator default, 1 rule of thumb; grid 151; interp 1; binned 1). Its default bandwidth is the diffusion solver in
  `crates/calc/src/kde2d.rs`, which `expr` cannot reach without moving that code; this is its own small task.
- `kernel2width(vX, vY, wx, wy[, method, grid])`: same solver, and two output arguments. Same follow-up task.
- Named outputs of gamfit/wblfit anywhere but Before Formula Scripts.

## Not measured

All five functions in Origin: missing-value handling, quartile rule of kernelwidth, degenerate data, how Origin's
Set Column Values takes gamfit's outputs.
