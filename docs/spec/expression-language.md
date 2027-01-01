# Expression language

Summary. One small expression language serves two jobs: worksheet column formulas ("Set Column Values", for example `col(B)*1000` or `sin(col(A)) + i/10`) and user-defined fit functions (the right-hand side of `y0 + A*exp(-x/t)`). An expression is parsed once into a tree (`Expr::parse`) and then evaluated against a *host*, which supplies the values of variables and worksheet cells. Everything is a double-precision number; truth values are 1 and 0; a missing value is NaN and flows through arithmetic. Errors are reported in plain English with the character position. The implementation is the `argos-expr` crate. Where Origin's own formula language (LabTalk) was documented in `workbook-model.md` section 9 to 11 the same spelling is used; where it was not, the choice below is what a scientist used to Origin would expect and is marked **[choice]**.

## 1. Syntax

- Numbers: `42`, `0.5`, `.5`, `5.`, `1e-3`, `2.5E+2`. No digit separators, no hex.
- Names: letters, digits and `_`, starting with a letter or `_`. Function names and the constants `pi` and `e` ignore case (`SIN`, `Pi`). Variable names are case-sensitive, because fit parameters are (`Z0` and `z0` differ in the shipped fit functions).
- Whitespace between tokens is free. There are no comments and no statements: one expression, no `;`.
- Column references:
  - `col(A)`: by short name. The host decides how names match; the ready-made host ignores case.
  - `col("Long Name")`: by long name (quoted, no escape sequences; the name cannot contain a double quote).
  - `col(3)` and `wcol(3)`: by 1-based position in the sheet. Both spellings mean the same thing.
  - `col(A)[i-1]`: the value at an explicit 1-based row; the subscript is any expression. A row that does not exist (below 1 or past the end) is missing. A non-integer subscript is rounded.
  - `col(A)[a:b]`: rows `a` to `b` inclusive (1-based), allowed only as the argument of a statistic such as `mean(col(A)[1:10])`. Bounds are clamped to the column; an empty range gives the statistic of nothing (see section 5).
  - A bare `col(A)` is the value in the row being calculated.
  - Only column references take a subscript; `(x+1)[2]` is an error.
- Variables: any other name is a variable looked up in the host (fit parameters, `x`, and so on). The name `i` is the 1-based number of the row being calculated, unless the host defines a variable called `i` itself. **[choice: the host wins, so a fit function may use `i` as a parameter]**
- The column index `j` (Set Multiple Columns Values, T53). A worksheet host may supply `j`, the 1-based position in the sheet of the column whose formula is being calculated, as a variable (`col(A)*j`) and inside a column reference: `wcol(j-1)` is the column to the left of the column being set, `wcol(j+2)` two to the right, `col(j)` the column itself. In the parser `col(j+k)` and `col(j-k)` (a whole number `k`, no spaces needed) are a relative reference (`ColumnRef::Relative(offset)`, printed `col(j-1)`); a host that has no `j`, such as a fit function or a sheet filter, finds no column for it and reports an unknown column or variable. A relative reference outside the sheet (`wcol(j-1)` on column A) is an unknown column error. The sheet host defines `j` for every column formula, so the single-column Set Column Values window may use it too. Name rules, all **[choice]** until measured: the variable `j` follows the same host-wins rule as `i`; a bare `col(j)` is a name first, as `col(A)` is: a column whose short name is j in any case (the tenth column of a default sheet is called J) or whose long name is exactly `j` is read, so formulas written before T53 keep their meaning; only on a sheet with no such column does a bare `col(j)` mean the position, where before it was an unknown column. A bare `wcol(j)` is always the position (measured in Origin 2016, T734: on a sheet A to J, `col(j)` on B read J while `wcol(j)+0` on D read D itself). The explicit form `col(j+0)` or `col(j-0)` is always the position. A formula that reads its own column (`col(j-0)` on column j) runs once, as for any self read. A layout change (insert, delete or move of a column) that changes the position of a column whose formula reads `j` (the variable or a position `col(j)`) recalculates it, or marks it pending in Manual mode, as for any other changed read. A user parameter row called `j` still wins in `col(A)[j]`, as it does for any name.
- The conditional `c ? a : b` evaluates only the branch it takes.
- Text strings `"abc"` (no escape sequences; cannot contain a double quote) and `col(A)$` / `col(A)[i]$` (the text of a cell) are text values; see the text section below. `col("Long Name")` also takes a quoted name.
- `col(A)[L]$` reads a column header rather than a data row; built-in header codes `G`, `L`, `U`, `C`, `O` are supported (see below).
- `col(A)[Temperature]$` reads a user parameter row. Use `value(col(A)[Temperature]$)` for a numeric calculation; `D1`, `D2`, ... refer to the displayed user parameter rows.

## 2. Operators, tightest first

| Level | Operators | Notes |
|---|---|---|
| 1 | `( )`, calls, `col(..)[..]` | |
| 2 | `^` | left associative, as measured in Origin: `2^3^2` is 64. The exponent may carry a sign: `2^-1` is 0.5 |
| 3 | unary `-` `+` `!` | binds looser than `^`: `-2^2` is -4 |
| 4 | `*` `/` `%` | left associative. `%` is the remainder of real numbers with the sign of the dividend, like `rmod(a,b)` |
| 5 | `+` `-` | left associative |
| 6 | `<` `<=` `>` `>=` `==` `!=` | give 1 or 0; same level, left associative |
| 7 | `&&` | 1 or 0 |
| 8 | `\|\|` | 1 or 0 |
| 9 | `? :` | right associative: `a ? b : c ? d : e` |

A single `=`, `&` or `\|` is an error with a hint, not a silent alternative spelling. Assignment is not part of the language (the fit-function importer strips the `y =` prefix before parsing).

Truth: a number is true when it is neither 0 nor missing.

## 3. Functions

Arguments are numbers. Names are case-insensitive.

| Group | Functions |
|---|---|
| Powers, logs | `sqrt`, `exp`, `ln` (natural), `log` and `log10` (base 10, as in Origin), `log2`, `pow(a,b)` (same as `a^b`), `sqr` (square) |
| Trigonometry | `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2(y,x)`, `sinh`, `cosh`, `tanh`, `asinh`, `acosh`, `atanh`, `degrees`, `radians` (radians in and out for the trigonometric functions); T785: `cot`, `secant`, `csc`, `acot`, `asec`, `acsc`, `coth`, `sech`, `csch`, `acoth`, `asech`, `acsch`, `angle(x,y)`, `angleint1`, `angleint2` |
| Rounding, sign | `abs` (`fabs`), `int` (truncate toward zero), `nint` (nearest, halves away from zero), `round(x)` (the same, but see "Measured sweep" below), `round(x, digits)`, `floor(x[, sig])`, `ceil(x[, sig])`, `sign`; T785: `prec(x, digits)`, `frac(x)` |
| Remainder | whole numbers: `mod(n,m)` (sign of `n`), `mod2(n,m)` (sign of `m`); real numbers: `rmod(a,b)` (sign of `a`, like `%`), `rmod2(a,b)` (sign of `b`) (T785) |
| Counting | `factdouble`, `combine`, `combina`, `permut`, `permutationa`, `gcd` (T785) |
| Small arguments | `expm1(x)`, `ln1p(x)` (T785) |
| Bits | `bitand`, `bitor`, `bitxor`, `bitlshift`, `bitrshift`; `xor(a,b)` of two truth values (T785) |
| Number systems, units | `base`, `decimal`, `dec2bin`, `bin2dec`, `dec2hex`, `hex2dec` (`hex`), `convert(x, from, to)` (T785) |
| Several values | `min(a,b,...)`, `max(a,b,...)`: two or more arguments, elementwise |
| Special | `erf`, `erfc`, `gamma`, `lgamma` (log of the absolute value), `beta(a,b)`, `j0`, `j1` (Bessel, first kind), `heaviside` (1 for x >= 0 else 0); T786 (3.2): inverse error, incomplete gamma and beta, polygamma, `jn`, `y0`, `y1`, `yn`, the `bessel_...`, `airy_...`, `kelvin_...`, `elliptic_integral_...` functions, integrals, `jacobian_theta`, `lambertW` |
| Distributions | T786 (3.2): cumulative `...cdf`, density `...pdf`, inverse `...inv`, and `prob`, `invprob`, `invt`, `invf`, `ttable`, `ftable` |
| Missing, branching | `na()` (a missing value), `isna(x)` (1 or 0), `ifelse(c,a[,b])` (also `if`), `ifs`, `switch`, `ifna`, `iferror` (3.3) |
| Statistics of a column | `total`, `mean`, `median`, `sd` (`stddev`; sample, n-1), `var`, `count`, `min`, `max`, `first`, `last`, `product` (T785) (`sum` and `count` as Origin, see below); more under Column functions (T808) |

Statistics take one argument that is a column, a row range, or a calculation that reads a column (`total(col(A)*2)`): `mean(col(A))`, `sd(col(A)[1:10])`, `max(col(B))`. `min`/`max` with exactly one argument that has a value for every row are statistics; with one plain number they return it. A statistic whose bounds do not depend on the row is computed once, so `col(B) - mean(col(B)[1:10])` costs one pass. Moving windows such as `mean(col(A)[i-3:i+3])` are recomputed per row (cost proportional to the window). Missing values are skipped by statistics. `stddevp` is the population standard deviation (divisor n; Origin `stddevp` agrees to 1e-12) and `sem` is `sd/sqrt(n)` (**[choice]**: Origin has no `sem` formula function).

| Group | Functions |
|---|---|
| Whole column in, column out | `cumsum(col(A))` running sum; `diff(col(A))` forward difference (row i holds A[i+1]-A[i], the last row is missing); `shift(col(A), n)` row i holds A[i-n], rows that fall off the ends are missing; `rank(col(A))` ascending rank, ties share the average rank, missing stays missing |
| Date and time | `date(y,m,d)` (impossible date: missing), `time(h,m,s)` (fraction of a day, not wrapped), `now()`, `today()`, `year`, `month`, `day`, `weekday` (0 = Sunday) of a date number; `hour`, `minute`, `second` of its time of day (T239); all seven give -1 for a missing input or a number without a date or time (T262, below); texts of dates, weeks, differences and names in 3.3 |
| Random | `rnd()` uniform in [0,1), `grnd()` standard normal; a new draw in every row; `Expr::eval_rows_seeded` / `compile_seeded` fix the seed for tests |
| Lookup | `lookup(x, xcol[, ycol])` compares texts (see "Measured sweep" below); `cell(r, c)` the value at 1-based row `r` and column position `c` (both rounded; outside the sheet: missing) |
| Other | `distance(x1,y1,x2,y2)` Euclidean, `distance3d`, `haversinedistance` (T785); `fact(n)` factorial of the whole part (negative, missing or above 170: missing) |

`cell(r, c)` is tracked as a dependency by the worksheet (`Expr::cell_reads`): a column given as a number is a source of the formula column, and a computed column number makes every other column of the sheet a source, so Auto recalculation and the circular-chain check see it. `cumsum`, `diff`, `shift`, `rank` take a column or a row range such as `cumsum(col(A)[2:4])` (the result starts at row 1). Each result is computed once per evaluation, not once per row. `now()` and `today()` read `Host::now()`, whose default is the system clock in UTC; the worksheet host (`SheetHost` in `crates/core/src/formula.rs`) overrides it with local time, as Origin does (`crates/core/src/localtime.rs` reads the offset from the system, daylight saving included).

`hour`, `minute` and `second` (T239; measured in Origin 2016 on 2026-11-22 on a worksheet column, probe
`re-workspace/scratch/t239/hms.lines.txt`, local only): the time of day rounded to the nearest
millisecond, so `date(2020,1,1)+0.75` is 18:00 and not 17:59:59.999. `hour` is 0 to 23, `minute` 0 to
59, and `second` keeps its fraction: Origin gave 12:34:56.789 for `date(2020,1,1)+time(12,34,56.789)`,
23:59:59.991 for `+0.9999999`, 0:00:59.6 for `+59.6/86400`, 13:30:15 for `time(13,30,15)` and 18:00 for
-0.25; 1.5 and a missing cell give -1 (the rules for numbers without a date are T262's, below). A
probe of the bounds on 2026-11-22 (`re-workspace/scratch/t367`, local only) agreed with T262: the
time parts of a negative time are -1 from -703784 on (today 2461366 minus 703784 is 1757582, the
day before the first date), the date window is 1757583 to 5373483, and before 1899-12-30 the time
of day is read backwards (2415017.25 is 18:00).

Measured in Origin (`tools/origin-ref`, probes `re-workspace/scratch/expr-funcs/g1e..g4`): `diff` is the forward difference with the missing value last; `date(2020,1,1)` is 2458849; `weekday` is 0 for Sunday; `time(25,0,0)` is 1.0417; `fact(1.5)` is 1, `fact(171)` and `fact(-1)` are missing, `fact(20)` is 2.43290200817664E18; `cell(1.6,1)` rounds to row 2; `distance` takes four arguments. Origin does not accept `cumsum`, `shift`, `rank` or `sem` as formula functions (the column stays empty), so those four are Argos's own and are **not checked against Origin**. `sum` and `count` follow Origin since branch `expr-funcs2` (probes `re-workspace/scratch/expr-funcs2/a1`, `a2`, `a3`, local only). With A = 3 1 4 1 5 (missing) 9 2 6: `sum(col(A))` is the running sum, `3 4 8 9 14 . 23 25 31` (it skips the missing value and leaves its own row missing), so it is the same as `cumsum`; `sum(col(A)[5:7])` is `5 . 14` in rows 1 to 3 (the running sum of the range, from row 1); `total(col(A))` is 31 (the total of the values); `count(col(A))` is 9, **counting the missing cell**, and `count(col(A)[5:7])` is 3, `count(col(A)[0:3])` is 3 (the range is clamped), `count` of an empty range is 0; a column ends at its last value (trailing missing cells are not stored), so with A = . 1 4 1 5 . 9 2 . `count(col(A)[1:20])` is 8. `mean` (3.875), `max` (9), `min` (1) skip missing values as before. Earlier Argos versions returned the total for `sum` and the number of values for `count`; the only tests that relied on that were in `crates/expr/src/tests.rs`, and the Set Values dialog's descriptions were corrected. An expression such as `sum(col(A)*2)` is the running sum of its values, in Origin and in Argos.

**Masked cells (T264, measured in Origin 2016 on 2026-11-20).** A formula reads a masked cell as a
missing value: with A = 1, 4, ..., 36 (row 3 masked) and B = 10, ..., 60 (row 5 masked later),
`col(A)+col(B)` is missing in row 3 (and in row 5 once B's row 5 is masked) and `col(A)*col(B)` too.
Argos does the same for every read of a cell, row by row and in whole-column functions. Those were
measured in Origin 2016 on 2026-12-02 (T628, `re-workspace/scratch/t628/m2`, local only) with A = 1, 4, 9,
16, 25, 36 and row 3 masked: `mean(col(A))` 16.4 and `total(col(A))` 82 leave the masked 9 out, `max` 36 and
`min` 1, `count(col(A))` is still 6 (it counts the column's rows), and `sum(col(A))`, the running sum, is 1,
5, --, 21, 46, 82; Argos gives the same. Tests: `a_formula_reads_a_masked_cell_as_missing_as_origin` and
`whole_column_functions_on_a_masked_cell_as_origin` (`crates/core/src/formula.rs`).

**Date and time parts without a date (T262, measured in Origin 2016 on 2026-11-20, probes
`re-workspace/scratch/t262/range*.lines.txt` on a worksheet column).** Dates run from 1757583
(0099-12-31) to 5373483 (9999-12-31 at midnight); outside that (1757582, 5373483.25, -0.25, 0.999,
1, 1721426, 4e7 were probed) `year`, `month`, `day` and `weekday` return -1, and so do all seven
functions for an empty cell. `hour`, `minute` and `second` also work on a time alone (a number below
1, negative too: -0.25 is 18:00, -2.75 is 06:00, -100 is 00:00), but give -1 from 1 up to the first
date and after the last. Two Windows-date habits show through: a day before 1899-12-30 (date number
2415018, day 0 of Windows' date numbers) reads its fraction backwards (2299159.25 is 18:00,
2415016.9 is 02:24, 1757583.99 is 00:14:24), and a time alone is taken as that time today, so for a
large negative time the same rules apply after adding today's date number (in November 2026 the
fraction turns below about -46346 and -1 comes below about -703781; both move with the date).
Argos copies all of this, using the system date (UTC) for "today". Test:
`date_and_time_parts_follow_origins_range_and_give_minus_one_without_a_date` (`crates/expr`).

`gamma`, `erf`, `erfc`, `j0`, `j1` use short in-house implementations with relative error near 1e-14 for moderate arguments (`gamma` is exact for whole numbers up to 171; gamma at 0 and negative whole numbers is missing). Checked against mpmath and scipy in T748, also next to the poles of `gamma`, for `beta` with one large argument (1e-11) and for `j0`, `j1` up to 1e15. `beta` with an argument of 0 or below is missing (Argos's choice; the formula with gamma functions has values there).

A time less than half a millisecond before midnight counts as 0:00 for `hour`, `minute` and `second`, while `day` still gives the day before.

### Column functions (T808)

These follow OriginLab's published function pages (docs.originlab.com/labtalk/ref/<name>-func/) and are not measured in
Origin unless said. A column argument is a column, a row range, a named range or a calculation over columns. A function
that gives one number gives it in every row; one that gives a column fills from row 1. A column ends at its last value,
and so does a calculation over columns (at the last value of the columns it reads).
The value looked up (`x` of `index`, `list`, `interp`, `forecast`, `d` of `table`) is a number or a column; with a
column the result is a column.

| Group | Functions |
|---|---|
| Names | `average` (= `mean`), `stdev.s` (= `sd`), `stdev.p` (= `stddevp`), `firstpoint`, `lastpoint` |
| Statistics | `skew`, `kurt` (sample values with the usual corrections), `geomean` and `harmean` (missing with a negative value, else 0 with a value of 0, as the column statistics), `geosd` (missing for a value of 0 or below), `mad` (mean absolute deviation from the mean), `mode` (the smallest of several), `percentile(vd, p)` (quantile method 0), `lcl(vd[,level])`, `ucl`, `confidence(alpha, sd, n[, dist])`, `ss(vd[, ref])` (`ref` a number, a column, or an expression in `i`, taken with each element's own row), `sumsq(vd, ...)`, `sumproduct(vd, ...)` (missing counts as 0; unequal lengths: missing; missing cells at the end of a column make up the length of a longer one), `rms` |
| Two columns | `correl`, `cov(x, y[, mx, my])`, `slope`, `intercept`, `forecast(x, vx, vy)`, `mae`, `mbe` (predicted minus observed), `rmse`; rows where either is missing are left out |
| Conditional | `countif`, `sumif`, `averageif`, `maxifs`, `minifs` `(vd, "condition")` |
| Grouped, moving | `ave(vd, size[, stats])`, `movavg(vx, back, forward[, missing])`, `movrms(vx, back[, forward, missing])`, `movslope(vx, vy[, width])`, `movcoef(v1, v2, back, forward[, missing])`, `emovavg(vd, n[, method])`, `mmovavg(vd, n)`, `tmovavg(vd, n[, missing])`, `wmovavg(vd, weights)`; the pages' further fast/robust `method` argument is taken and ignored |
| Lookup, order | `index(x, vd[, ctrl])`, `list(x, vd)`, `table(vd, vref, x[, option])`, `interp(x, vx, vy[, 0, bound, smooth, extrap])` (linear only), `integrate`, `derivative(vd[, n])`, `sort`, `reverse`, `dropNA`, `unique(vd[, sort, occurrence, sort2])` (numbers), `peaks(vd, width, minht)`, `treplace(vd, val1, val2[, cnd])`, `ismasked(n, vd)` (`n` is the row of the column also when `vd` is a range of it; `n = 0` counts within the range) |

Options of older functions: `count(vd, n)` (0 rows, 1 and 3 values, 2 missing, any other -1: Origin 2016 gave -1 for 4,
which later help calls hidden rows; suite `expr_stats`, `count-arity2`), `median(vd, method)` (0 to 5; a missing
method is 0, another from data gives missing; `median-arity2`), `diff(vd, n)` (1 to 4 pad; a column as `n` gives nothing,
`diff-arity2`; a formula that is `diff(vd, 3)` fills one row more than its columns, for the total, unless the rows
are given), `rank(vd, 1)` descending, and `lookup(x, keys, result, option[, case])`: 0 the value or nearest below,
1 nearest above, 2 the exact text or the closest number. A number is looked up among the numbers and skips text cells
(a key column without any number is compared as texts); an empty cell is never the nearest text. Without `option`,
`lookup` stays as measured.

An option written as a number the function cannot do is refused with the reason (a `method` of `median` outside 0 to 5,
an `n` of `diff` outside 0 to 4, a percentage of `percentile` outside 0 to 100, a `method` other than 0 of `interp`,
a window or a choice out of range in the others). An option that comes from data is not refused. `count(vd, n)` is the
exception: it gives -1 for another `n` without a message, as Origin 2016 did.

**Conditions.** The text in quotes is parsed with the formula, so its columns are dependencies. It is a full condition
(`"col(A)>5 && col(A)<10"`), a comparison with the row's value (`">5"`, `"!=2"`, `"<>146"`, `"=F"` for column F; it may
go on with `&&` and `||`, as `">5 && col(A)<10"`), a number, or a text (`"boston"`, `"'F'"`; texts compare without case). After a comparison sign a bare word is a column
(as the page's `=F`), so a text there is quoted: `"!='boston'"`. A sign with nothing after it is refused, and so is an
unfinished comparison. What follows the sign and is no expression is a text only if it is plain words (it starts with a
letter and holds only letters, digits, spaces, `_` and `.`, as `"=New York"`); any other text goes in single quotes
(`"='St. John's'"`), so a mistyped `">men(col(A))"` or `">2,5"` is refused. Inside a full condition a text may stand in single quotes (`"col(B)=='Austin'"`). It is tried row by row; a row with neither a number
nor a text in the function's column is never counted. Elsewhere in the condition a missing value compares as in any
formula.

`movcoef` with a missing value in a window follows the numbers printed on its page: each column's mean and variance are
of its own values, the mean product of the rows with both, so a result can pass -1.

Numbers printed on the pages are tests in `crates/expr/tests/it/column_functions.rs` (kurt, skew, confidence, correl and cov
of `i` and `ln i`, the conditional ones, table, index, integrate, sumproduct, movavg, tmovavg, movcoef); the others are
checked against numpy and scipy.

### Measured sweep of the functions (T08, 2026-12-22 to 2026-12-24)

3917 column formulas in nine files (`tools/origin-ref/cases/expr_*.json`, fixtures under
`crates/expr/tests/data/origin/`, test `crates/expr/tests/it/origin_cases.rs`) compare the functions
above with Origin on ordinary, edge and missing arguments (371 of them are `known` differences). Each is a real column formula (`csetvalue`, the
F(x) label row; a double quote is passed in with `%(q$)`). Assigning a column in script
(`col(C) = ...;`) is a different evaluator, which joins text differently. Cases that still differ are marked
`known` in the case files with the reason. The rules the sweep found, each copied:

- `==` and `!=` call two numbers equal within 2e-14 of the larger one (at 1, 90 ulp apart is equal and
  92 is not; cases `equal-ulp-*`); 0 and the infinities are exact, and so are `<` and `>`.
- `int` and `nint` stop at the 32-bit limits (2147483647 and -2147483648). `nint` adds a half to the
  magnitude and truncates (0.49999999999999994 is 1), `round(x)` does not (0).
- Sums add in row order with no compensation (`total` of 1e16, 1, 1, 1, -1e16 is 0; case `total-order`). `stddev` and
  `stddevp` use Welford's recurrence (`mean += d/k`, `ss += d/k*(k-1)*d`), bit for bit on held-out
  columns. Origin's column formulas have no `sd` or `var` (the column is empty): Argos computes them the
  same way, not checked against Origin.
- A statistic takes a calculation over columns (`total(col(A)*2)`); `count(col(A)+col(B))` is the longer
  column's length. `min` or `max` of one argument that has a value for every row (a column, or arithmetic,
  `?:` or a function over one, such as `abs(col(A))`, but not `col(A)[1]`, `i` or `mean(col(A))`) is the
  column's statistic.
- `diff` of a calculation reads only the column (or `sum` or `diff`) at the far left of its arithmetic:
  `diff(col(A)*2+col(B))` is `diff(col(A))`, while `diff(2*col(A))`, `diff(abs(col(A)))` and
  `diff((col(A)+1)*col(B))` are empty.
- `lookup(x, keys[, result])` compares texts without case: the key text of a number is Origin's general
  format, `x` is a text or 15 significant digits, and the result is that of the largest key not above `x`
  (the first of equal keys). So `lookup(2.5, col(A))` is 2 for keys 1, 2, 3. A literal constant `x` is
  compared by its source text in Origin (`1e10`, `pi`), which Argos does not copy.
- `sign` of a missing value is -1; `fact` of a missing value is 1 and of a negative whole part missing.
- `date` and `time` round their arguments and take a missing one as 0. A year from 0 to 44 is 20xx and
  from 45 to 99 is 19xx, after the rounding (44.5 is 1945). Measured on a machine dated 2026 with no
  Windows two-digit-year setting; whether the pivot moves with the date or a setting was not measured.
- `date` and `time` ignore a minus sign in front of a column: `time(29, -col(B), 0)` adds B minutes
  (`0-col(B)` and `-col(B)*1` subtract them). So does a join: `col(B)$+-col(A)` adds `col(A)`.
- `date` and `time` read an argument that is a column as its six-digit text (`time(col(A),0,0)` of 1234567 is
  that of 1234570, and of 1.4999999 that of 1.5), and a sum that **starts** with a column, `sum()` or `diff()` as a
  join of such texts, like the one after a text (below): `col(A)+45` is `col(A)`, `col(A)-1` and `45+col(A)` are
  numbers, and `col(A)+col(B)` of 1 and 10 is **110**. Numbers, `max()`, `min()`, `count()` and other calculations
  add nothing; a later column, `sum()`, `diff()`, `col(B)[i]` or a group that starts with a column is joined; with
  `mean`, `total`, `median`, `stddev` or `stddevp` among the terms (also in arithmetic, not inside another
  function) the sum is made of numbers. Fixtures: `joined *`, `held-out *` and `column text *` in `expr_date.json`.
  **Not found** (`known`): arithmetic over a column before a column (`col(A)*1+col(C)` is `col(C)` in Origin,
  `col(C)-1+col(B)` is `col(B)`; Argos adds them), and a group whose first term is such a calculation
  (`col(C)+(col(B)*1+col(A))` joins `col(A)` in Origin, not in Argos).
- A `+` with a text on the left depends on whether that text has a value in every row (it reads a column
  as a whole: `col(B)$`, `upper(col(B))`, `text(col(A))`, `"x"+col(B)$`) or not (`"v="`, `col(B)[1]$`,
  `col(B)[i]$`, `upper("ab")`):
  - after a text of the first kind a text on the right is appended. After one of the second kind it is
    appended when it is of the first kind itself (`col(B)[1]$+(col(B)$+"u")`), or is written without
    parentheses and is a literal or a cell (`"v"+"u"`, `col(B)[1]$+col(B)[2]$`). In parentheses
    (`"v"+("u")`, `"v"+("u"+"w")`, `col(B)[1]$+("u"+col(C))`) or from a function (`col(B)[1]$+upper("u")`)
    the cell is empty, unless a later part of the same join is of the first kind (`"v"+("u"+"w")+col(B)$`
    is `vuw` and the cell; after a number, as in `"v"+col(A)+col(B)$`, it stays empty);
  - after a text of the first kind a column read bare (also `-col(A)`, `col(A)[i+1]`) is appended as
    its cell (`col(B)$+col(A)` is `ab1`; `--` for a missing number), `sum()` and `diff()` as their values
    in 15 significant digits (`ab1234567`, where the cell would be `1.23457E6`; `E` form below 0.001 and above
    1e15; `--` for a missing one, nothing past the last; `diff` has one value less than its column), and any
    other number adds nothing (`col(B)$+col(A)*1` is `ab`);
  - `col(B)$+(y1+y2)` is `col(B)$+y1+y2` only when `y1` is a text with a value of its own (`"x"`, `"x"+"y"`,
    `col(B)[1]$`, `upper("q")`, `text(col(C))`): `col(B)$+("x"+col(A))` is `abx1`. Otherwise the parentheses
    are a number and add nothing: `col(B)$+(col(A)+"x")`, `col(B)$+(2+"y")`, `col(B)$+(col(A)+col(C))`,
    `col(B)$+("x"+col(A)+"y")`;
  - `col(B)$+(c?x:y)` adds what the chosen branch would add, and the condition is not evaluated as
    elsewhere: a column, `sum()` or `diff()` that it reads itself is a missing value (which compares as
    -1.23456789e-300), so `col(C)>0?col(C):col(D)` adds `col(D)` on every row and `col(C)<0?..` adds
    `col(C)`. `i`, `col(C)[1]` and what another function reads (`abs(col(C))`, `total(col(C))`) are real.
    This holds for text branches too: `col(B)$+(col(D)>0?"p":"n")` ends in `n`;
  - inside a function argument or an operand of `==` or `!=`, the first row gets no column, `sum` or `diff`
    (`upper(col(B)$+col(A))` is `AB` in row 1 and `CD2` in row 2), texts are joined as usual. Outside them,
    also in parentheses and as part of a longer join, every row is joined;
  - after a text of the second kind a number, a bare column or a `?:` makes the cell empty (`"v="+col(A)`,
    `"v="+2`).

  A number or a bare column before a text is empty too (`col(B)+col(B)$`).
- `==` and `!=` compare texts, ignoring case, when one side is a text as written: without one pair of outer
  parentheses it starts with a quote (`"x"+col(A)`) or ends with `$` (`col(B)$`, `col(B)$+col(B)$`,
  `upper(col(B))+col(B)$`). A number on the other side, written out or calculated over columns, is then
  compared as its text (`col(A)$==col(A)` is 1); a single cell (`col(A)[1]`) equals no text.
- Otherwise `==` and `!=` compare numbers, where a text is missing (`col(B)==col(B)$+col(A)` is 1,
  `col(B)==upper("kiwi")` is 1), and the column is **empty** when the left side is a text calculated over
  columns (`col(B)$+col(A)`, `col(B)$+"z"`, `upper(col(B))`, `text(col(A))`), or a constant beside one
  (`5==col(B)$+col(A)`). So `col(B)$+col(A)==col(B)$+col(A)` is empty.
- An ordered comparison (`<`, `<=`, `>`, `>=`) with a text compares numbers. Only the `$` read of a whole
  column has one: the number of its cell, in full (`col(C)<=col(C)$` of 1/3 is 1); a `?:` takes the chosen
  branch. Every other text is missing (-1.23456789e-300) whatever digits it holds: a literal (`col(A)>"3"` is
  `col(A)>-1.23456789e-300`), `col(A)[1]$`, `col(A)[i]$`, a label, `text()`, `upper()`, a join, and a text cell
  (also a number typed through `$`, which Origin keeps as a text). It is **empty** when the left side is a text of the first kind,
  or a constant (text or number) beside a text: `col(B)$<col(B)$` and `5<col(B)$` are empty,
  `col(A)<col(B)$+col(A)` is not.
  These are measured on a whole formula, also in parentheses and under arithmetic. Inside `?:`, `&&`, `||`,
  `==` or a function, Origin gives nothing or 1 depending on the place (`known` cases).
  Fixtures: `expr_joins.json`.
- `char(0)`, also of a missing value, is the character that ends a text: `char(col(D))$+"x"` is empty
  where D is missing and `"z"+char(col(D))$+col(B)$` is `z`.
- `diff` of a calculation gives nothing when the calculation at its far left stands in parentheses:
  `diff((col(A)*2))` and `diff((col(A)+col(B))+1)` are empty, `diff((col(A))*2)` is not.
- `char` drops the fraction; a negative count of `mid` takes the rest; `upper` maps one character to
  one (the micro sign and sharp s stay); `find` and `search` round the start and give -1 below 1;
  `replace` rounds position and count and gives empty text for a count below 1 or a position outside
  the text (0 changes nothing).
- `text` formats: `*n` shows n significant digits (digits after `*`; a trailing `*` drops zeros), the
  decimals following the single-precision logarithm of the value; `*` rounds 5 decimals the same way;
  `.n` rounds n decimals on 15 digits half up (1.015 is 1.02). `E*n` divides by the power of 1000 and
  writes the rest as `*n`, `E*` as `*`; the units are `a f p n µ m k M G T P E` (1e-18 to 1e18) and past them
  `e-21`, `e21` and so on (measured from 1e-33 to 1e33 and at 1e-300 and 1e300).
- Rounding to n digits: Argos goes half up on the value's first 17 significant digits (4.35 is 4.3 with
  `*2`, 12345 is 1.235E+04 with `*4`). **Origin's own rule was not found.** On uniformly random values
  (local probe, 240 per format) `*1` to `*12` and `*15` all agreed; `*13` differed in 2 of 720, `*14` in 26
  of 480 and the default format `""` in 32 of 720, where the digits past the 14th are near 45 to 50
  (5.439757646633545 is `5.4397576466336` in Origin and ends in 5 here). On values built to lie just
  under a half the two differ at every length. Neither 15 or 16 digit pre-rounding, scaling in binary,
  nor digit extraction reproduces Origin. The fixtures keep such values as `known`.

Measured and not copied (all `known` cases, or left out of the fixtures where the value depends on the
session):

- A formula of constants only that starts or ends with a quote often gets its own source as the text:
  `"kiwi"=="kiwi"` is `kiwi"=="kiwi`, `("v"+"u")+"w"` is `("v"+"u")+"w"`, with internal names for cells
  (`OC1_B[1]$`). Other comparisons of two constants are empty (`col(B)[1]$==col(B)[1]$`). Argos gives the
  value.
- A join with a text function of constants alone (`"v"+upper("a")`) is empty; Argos fills it, as it fills
  the function. A comparison reads such a function as missing; Argos compares its text.

- A join that starts with a literal and goes on with a number or a column, inside a function argument
  (`len("v="+col(A))` is 9, `upper("q"+col(A)$)` is `"Q"+Book_A$`), gets the source text of the join in
  Origin. Argos gives missing for a number or a column read bare, and the joined text for a text column.
- `min` or `max` of one value that has no value of its own in every row (`max(col(A)[1])`, `max(i)`,
  `max(mean(col(A)))`, `max(5)`) is empty in Origin; Argos gives the value.
- Inside an ordered comparison Origin also reads a `$` column as its number in arithmetic and after a number
  (`col(A)>col(B)$*1`, `col(A)>col(C)+col(B)$`); Argos reads a missing value there.

- A `?:` with a text branch gives nothing in Origin's column formulas (`col(C)>0?"y":"n"` is empty), except
  on the right of a `+` after a text (above);
  Argos gives the text. A text function of constants alone (`upper("ab")`, `text(8.5,"*1")`) leaves the
  column empty in Origin; Argos fills it.
- Inside a statistic Origin's `i`, also as an index, does not run over the column's rows: with any data
  `total(col(A)*i)` is `total(col(A))` times 1, 2, 2, 2, ... by the outer row. Argos evaluates it row by
  row.
- `-col(A)[i]` inside `date`/`time` loses its minus in every row but the second.
- In a newly started Origin `pi` in a column formula is 3.1415926535898 (14 digits); after some session state
  that was not identified it is the full double, which Argos uses. A one-argument function given two
  arguments, and `degrees`, `radians`, `erf`, `erfc` given none, read leftover memory. No fixture records
  either.

### 3.1 Maths functions after OriginLab's function reference (T785)

The rules follow OriginLab's published pages (`https://docs.originlab.com/labtalk/ref/<name>-func/`, English text, December
2026) and every number printed there comes out, except where noted. **[page]** is on the page, **[choice]**
is Argos's. The measured sweep above has `mod`, `rmod` and `round(x,digits)` (suite `expr_math`): 15 of its 17 cases that
Argos missed before T785 come out as Origin gives them, a cut fraction in `mod` and `round(1.005,2)` = 1.01 among them. Of the
other two, one is now copied (`round` with digits -1000 is missing) and one is kept: Origin cuts the arguments of `mod` to
32-bit integers, where 1e15 becomes -2147483648 and gives a wrong remainder. Origin 2016 has no second argument of `ceil` and
`floor`. Nothing else in this section was measured.

What changed for functions that Argos had:

| Function | Before | Now |
|---|---|---|
| `mod(n,m)` | remainder of real numbers | **[page]** both arguments are whole numbers: `mod(5,-3)` 2, `mod(-5,3)` -2. they are cut toward zero (measured) |
| `rmod(a,b)` | sign of `b` | **[page]** sign of `a`: `rmod(-4.5,2)` -0.5; `rmod2(-4.5,2)` 1.5 is the old one |
| `ceil(x,sig)`, `floor(x,sig)` | one argument only | **[page]** the next multiple of `sig`; `sig` 0 gives 0; `x` above 0 with a negative `sig` is missing; both negative: away from zero for `ceil`, toward zero for `floor` (`ceil(-2.9714,-2)` -4, `floor(-2.9714,-2)` -2) |
| `round(x,digits)` | `x * 10^digits` rounded, so `round(1.005,2)` was 1 | **[page]** Origin 9 and later round as Excel: halves away from zero in the decimal digits of `x`. `round(1.005,2)` is 1.01 |

`%` is unchanged. A zero divisor is missing. `ceil`, `floor`, `round` and `prec` work on the shortest decimal that names
the number (`ceil(1.1,0.1)` is 1.1), **[choice]** for `ceil` and `floor`. The digits `0.1 + 0.2` leaves behind stay:
`round` corrects only the way a number is stored, not earlier rounding errors.

The new functions:

- `prec(x,n)`: `n` significant digits, `prec(1234567,3)` 1230000; `n` below 1 is missing **[choice]**. `frac(x)` keeps the
  sign. `expm1(x)` is `exp(x) - 1`, `ln1p(x)` is `ln(1 + x)`, both exact for a small `x`. OriginLab prints
  0.0034559580998446 for `expm1(0.00345)` and 0.0057565053651536 for `expm1(0.00574)`, which are the digits of a plain
  `exp(x) - 1`; Argos gives the accurate ...84447 and ...53656 (mpmath). The page of `ln1p` says `ln(x)` in words, but its
  numbers are `ln(1 + x)`.
- `factdouble(n)` to 299, `combine(n,k)`, `combina(n,k)` = C(n+k-1, k), `permut(n,k)`, `permutationa(n,k)` = n^k,
  `gcd(a,b,...)` of two or more. **[choice]** arguments are cut toward zero; negative numbers, `k` above `n`, and results
  past 1.8e308 are missing.
- `cot`, `secant`, `csc` and the hyperbolic ones: radians, missing at a pole. The name is `secant` because `sec` is the
  second in Origin. `acot` lies between 0 and pi. `acsc`, `asec` need `|x|` of 1 or more. `coth` is 1 or -1 far out, as its
  own page says (the list of functions says missing).
- `angle(x,y)` is 0 to 2 pi; `(0,0)` is missing **[page]**. `angleint1(x1,y1,x2,y2[,unit[,direction]])`: `unit` 1 is
  degrees; `direction` 0 the slope angle above -90 up to 90 degrees, 1 the direction from the first to the second point, 0 to 360.
  `angleint2(x1..y4[,unit[,direction]])`: the angle of the second line minus that of the first. The page does not say
  which is taken first; this order gives both numbers printed there. Two equal points are missing **[choice]**.
- `distance3d(x1,y1,z1,x2,y2,z2)`; `haversinedistance(lon1,lat1,lon2,lat2,r[,degree])`: degrees, radians when `degree` is 0.
- `product(col(A))` skips missing values; the order of large and small factors does not matter.
- `bitand`, `bitor`, `bitxor`, `bitlshift`, `bitrshift` on 64-bit whole numbers. A negative shift goes the other way.
  **[choice]** shifting a negative number and a result that does not fit are missing. `xor(a,b)` counts a missing value as
  false, like `&&`.
- `base(n,radix[,length])`: **[page]** a number above 2147483647 counts as 2147483647. `dec2bin(n)` from -512 to 511,
  a negative one as 10 bits. `dec2hex(n[,places])`: a negative one as 32 bits, **[choice]** 64 when it needs them. These
  three return text; what cannot be written is an empty text **[choice]**. `decimal(s,radix)`, `bin2dec(s)` (up to 10 digits, the
  first of 10 is the sign), `hex2dec(s)` (with or without `0x`; `hex` is the same function): a text that is no such
  number is missing **[choice]**. A number may stand for the text: `bin2dec(1001)`, `bin2dec(col(A))`.
- `convert(x,from,to)`: the units of the page, -1 when a unit is unknown or the two do not match **[page]**. Metric
  prefixes (`km`, `hPa`, `uL`) stand before metric units, binary ones (`kibyte`) before `bit` and `byte`. **[choice]** the
  prefix of a square is squared (`km2`); `yr` is 365.25 days (the page's 2011 years give it), `ton` the short
  ton, `u` CODATA 2018, `eV` 1.60217646E-19 J (from the page's example). The factors are exact fractions where the units are, so
  `convert(1,"ft","in")` is 12.

A project from before T785 is opened with `rmod` for its `mod` and `rmod2` for its `rmod` (project-file-format.md), which
are the same functions as before. The other changes apply to old formulas when they are next calculated: `round` in values
that end in a decimal 5. Fitting functions of the user that call `mod` or `rmod` are not renamed. An `.opj` read without a
companion is not renamed either: its `mod` and `rmod` have Origin's meaning, also when an older Argos saved it (the file
does not say so).

A spreadsheet's MOD becomes `rmod2`, both from an Excel file (import-excel.md) and in a formula pasted into a cell
(workbook-model.md): MOD takes fractions and has the sign of the divisor. OriginLab's comparison page lists `mod` for it, which
is the same only for whole numbers of one sign. A formula typed in Argos keeps `mod` as typed.

Checked: `crates/expr/tests/it/maths_functions.rs` (the printed numbers, the edges) and `maths_reference.rs` against
`tools/expr-maths-ref.py` (Python's decimal, fractions and mpmath): decimal, whole-number and number-system functions the
same number, the others within 4e-16 of their size, `haversinedistance` 2e-15, large `combine` and `combina` 4e-15.

Not measured: `round` of a number one unit in the last place from a half; the result for every
wrong argument above; Origin's setting for degrees in trigonometric functions, which Argos does not have; `@RNA` other than 1; the
constants of the units but `eV`; which units take a prefix; `hex2dec("FFFFFFFF")`, 4294967295 here.

### 3.2 Distribution and special functions after OriginLab's function reference (T786)

The names, the order of the arguments and the tail codes follow OriginLab's published pages
(`https://docs.originlab.com/labtalk/ref/<name>-func/` and `labtalk/guide/lt-supported-functions/`, English text, December
2026). Nothing in this section was measured in Origin. **[page]** is on a page, **[choice]** is Argos's.

Cumulative probabilities. `tail` may be left out.

| Function | Tail codes | Range |
|---|---|---|
| `normcdf(x[,tail])` | 1 to 4 | any `x` |
| `tcdf(t,df[,tail])` | 1 to 4 | `df` from 1 |
| `logncdf(x,mu,sigma[,tail])` | 1 to 4 | `x`, `sigma` above 0 |
| `chi2cdf(x,df[,tail])` | 1, 2 | `x` from 0, `df` above 0 |
| `gamcdf(g,a,b[,tail])` | 1, 2 | `a` (shape), `b` (scale) above 0 |
| `betacdf(x,a,b[,tail])` | 1, 2 | `x` from 0 to 1, `a`, `b` above 0 |
| `fcdf(f,ndf,ddf[,tail])` | 1, 2 | `f` from 0, `ndf`, `ddf` above 0 |
| `landaucdf(x,mu,sigma[,tail])` | 1, 2 | `sigma` above 0 |
| `expcdf(x,lambda[,tail])`, `raylcdf(x,b[,tail])` | 0, 1, 2 | `lambda` (the rate), `b` above 0 |
| `logisticcdf`, `sevcdf`, `levcdf` `(x,mu,sigma[,tail])` | 0, 1, 2 | `sigma` above 0 |
| `wblcdf(x,a,b)` | none | `x` from 0, `a` (scale), `b` (shape) above 0 |
| `foldnormcdf(x,mu,sigma)` | none | `sigma` above 0 |
| `binocdf(k,n,p)` | none | `k` from 0 to `n`, `p` between 0 and 1 |
| `poisscdf(k,lambda)` | none | `k`, `lambda` from 0 |
| `hygecdf(k,m,n,l)` | none | `m` marked of `n`, `l` drawn |
| `bivarnormcdf(x,y,corre)` | none | `corre` from -1 to 1 |
| `srangecdf(q,v,group)` | none | `q` above 0, `v` from 1, `group` 2 to 200 (200 **[choice]**) |
| `nctcdf(t,df,delta[,maxiter])` | none | `df` from 0.01, `delta` to 1e5 either way **[choice]**; `maxiter` is accepted and has no effect |
| `ncchi2cdf(x,f,lambda)`, `ncbetacdf(x,a,b,lambda)`, `ncfcdf(f,df1,df2,lambda)` | none | `lambda` from 0, to 1e10 **[choice]** |

- Tail codes **[page]**: 1 the upper tail, 2 the lower tail (the default), 3 both tails together, 4 the middle between
  them. 0, on the functions of Origin 2026b, is "both"; Argos takes twice the smaller tail **[choice]**. Another code is
  missing **[choice]**.
- Each tail is computed by itself, so an upper tail of 1e-50 keeps its digits.
- `invt(t,n)` and `invf(f,m,n)` are cumulative probabilities (as `tcdf`, `fcdf`), and `ttable(p,n)` and `ftable(p,m,n)`
  the points (as `tinv`, `finv`) **[page]**. `prob(x)` is the normal probability between -x and x, `invprob` its inverse.

Densities: `normpdf`, `lognpdf`, `foldnormpdf`, `logisticpdf`, `loglogisticpdf`, `sevpdf`, `levpdf`, `landaupdf` `(x,mu,sigma)`;
`gampdf`, `betapdf`, `wblpdf`, `cauchypdf` `(x,a,b)`; `lappdf(x,mu,b)`, `exppdf(x,lambda)`, `raylpdf(x,b)`, `binopdf(x,nt,p)`,
`poisspdf(x,lambda)`.

Inverses, the point with the probability `p` below it: `norminv(p)` (standard normal only **[page]**), `tinv(p,df)`,
`chi2inv(p,df)`, `expinv(p,lambda)`, `raylinv(p,b)`, `finv(p,ndf,ddf)`, `srangeinv(p,v,group)`; `gaminv`, `betainv`, `wblinv`
`(p,a,b)`; `logninv`, `foldnorminv`, `logisticinv`, `sevinv`, `levinv`, `landauinv` `(p,mu,sigma)`. `p` lies between 0 and 1;
`chi2inv`, `gaminv`, `finv`, `expinv` and `raylinv` also take 0, and `betainv` 0 and 1.

Special functions:

- `erfinv(x)` (`inverf`), `erfcinv(x)`, `erfcx(x)`, `erfi(x)`; `cumul_normal(x)` and `cumul_normal_complem(x)`.
- `gammaln(x)` (`log_gamma`) for `x` above 0; `real_polygamma(x,k)` with `k` from 0 to 6.
- `incgamma(a,x)` (`incomplete_gamma`) and `incbeta(x,a,b)` are the regularized lower ones. `incf(x,m,n)` is the **upper** tail
  of F: its page prints `incf(0.5,1,2)` = 0.55278640450326.
- `jn(x,n)`, `y0`, `y1`, `yn(x,n)`, and `bessel_j0`, `bessel_j1`, `bessel_y0`, `bessel_y1`, `bessel_i0`, `bessel_i1`,
  `bessel_k0`, `bessel_k1`. In `besselj`, `bessely`, `besseli`, `besselk` `(nu,x[,scale])` the order comes first **[page]** and may
  be any real number; `scale` 1 multiplies `I` by `exp(-|x|)` and `K` by `exp(x)`. Only a real `x`: a negative one
  with a broken order is missing.
- `bessel_i_nu(x,nu)` and `bessel_k_nu(x,nu)`: the order is `nu/4` with `nu` 1, 2, 3 or negative **[page]**. The names
  ending in `_scaled` have the factor `exp(-|x|)` for `I` and `exp(x)` for `K`. The page of `bessel_k_nu_scaled` writes
  `exp(-x)`, unlike the pages of the orders 0 and 1; Argos takes `exp(x)` for all **[choice]**.
- `airy_ai`, `airy_bi` and their derivatives `airy_ai_deriv`, `airy_bi_deriv`; `kelvin_ber`, `kelvin_bei`, `kelvin_ker`,
  `kelvin_kei`.
- `exp_integral(x)` is E1, for `x` above 0; `cos_integral`, `sin_integral`, `fresnel_c`, `fresnel_s` (with `pi t^2 / 2`).
- Carlson's `elliptic_integral_rc(x,y)`, `_rd(x,y,z)`, `_rf(x,y,z)`, `_rj(x,y,z,r)`; a negative last argument of `rc` and `rj`
  gives the principal value.
- `jacobian_theta(k,x,q)`: `k` from 0 to 4, period 1 in `x`, `q` from 0 to 1.
- `lambertW(x[,branch[,offset]])`: `branch` 0 or -1; with `offset` 1 the first argument counts from `-1/e` **[page]**.

General rules:

- Outside a range a page states, the result is missing. The exceptions are `normpdf` (its page has `x` above 0) and
  `landaupdf` (`x` from 0): both take any `x`, as `normcdf` and `landaucdf` do on their pages **[choice]**. Where a
  page states none, the probability outside the support is 0 or 1 and the density 0 (`gamcdf`, `expcdf`, `raylcdf`,
  `foldnormcdf`, `raylpdf`, `loglogisticpdf`) **[choice]**. So is an infinite result, such as a density at a pole.
- Whole-number arguments are cut toward zero **[choice]**, as in 3.1.
- A shape, a number of degrees of freedom or a count above 1e15 is missing **[choice]**. Origin's own limits for the size of arguments
  are not copied.
- Landau: the formula on the page of `landaucdf` and `landaupdf` moves the curve by `2/pi sigma ln(sigma)` beside `(x - mu) /
  sigma`; Argos follows the formula, which gives the printed numbers.
- `wblinv(p,a,b)` is the inverse of `wblcdf`, `a (-ln(1-p))^(1/b)` **[choice]**. Its page prints a formula with `a` inside the
  power, `(-a ln(1-p))^(1/b)`, which is not the inverse of the formula on the page of `wblcdf` unless `b` is 1, although it
  also calls `a` the scale.
- Far out a density is 0, also where a power in it is too large for a number.
- `besseli` is missing for an order or argument above 1e12, and `besselj` and `bessely` above 1e7, unless the value is 0 or
  the expansion for large arguments applies **[choice]**.
- `loglogisticpdf`: `ln(x)` has the logistic distribution with `mu` and `sigma` **[choice]**, as the page gives no formula.

Checked: `crates/expr/tests/it/dist_functions.rs` (the printed numbers, ranges, tail codes, inverses) and `dist_reference.rs`
against `tools/expr-dist-ref.py` (mpmath with 40 digits, scipy for the studentized range), within 1e-12 of the value; the
studentized range 1e-9, which is what scipy gives. Near a zero of a function with waves the error is small beside the height
of the waves. Argos is more accurate than some printed numbers: `landauinv(0.2,1,2)` is 0.69287853 (printed 0.69287867),
the tail `tcdf(38.9036068506926,30,3)` 3.11181E-27 (printed 3.11045E-27), and the last printed digits of `landaucdf`,
`landaupdf`, `inverf`, `incf` and `normcdf(9.9,3)`.

Not measured: every result for arguments outside the ranges; which of the two formulas `wblinv` follows; tail code 0;
whole-number arguments with a fraction; the factor of `bessel_k_nu_scaled`; the parameters of `loglogisticpdf`. Not
there: complex arguments (`erfi`, `besselj` and the like take them in Origin), `ks2d` and `kernel2width` (the
two-dimensional kernel solver, a task of its own). The one-dimensional and two-dimensional densities and the fits
of the next section are there (T834).

**Kernel densities and fits (T834).** `kernelwidth(vX)`, `ksdensity(x, vX, w)` and `ks2density(x, y, vX, vY, wx, wy)`
follow OriginLab's published pages (`labtalk/ref/<name>-func/`): the Gaussian kernel, `kernelwidth` = `0.9 s n^(-1/5)`
with `s = min(SD, IQR/1.349)`, and the densities as sums over the values; the values of `crates/expr/tests/it/
density_functions.rs` come from scipy, not from this code. Not measured in Origin. Argos's choices, which the page
does not give: missing values are left out (a row of `ks2density` with either value missing is left out); the
quartiles of `kernelwidth` are those of the violin plot (method 0 of `percentile`); when the IQR is 0, `s` is the SD;
`kernelwidth` is missing for fewer than 2 values or a zero SD; a density is missing for no data or a width not
above 0, and a width typed as a number not above 0 is refused with a message. `gamfit(vX, a, b)` and
`wblfit(vX, a, b)` are statements of Before Formula Scripts (section 6.1), since a formula gives one value; the
gamma estimates are the shape a and the scale b, the Weibull ones the scale a and the shape b, both by maximum
likelihood (the same estimates as `calc`'s Distribution Fit, which Origin's Distribution Fit gives for the same
data). Both are missing for fewer than 2 values, a value not above 0, or equal values.

### 3.3 Text, date and logical functions after OriginLab's function reference (T809)

The rules follow OriginLab's published pages (`https://docs.originlab.com/labtalk/ref/<name>-func/`, December 2026;
many are newer than Origin 2016) and the examples printed there come out, except where noted
(`crates/expr/tests/it/text_date_functions.rs`; weeks, days of the year and `datedif` also against Python's
`datetime`, `tests/fixtures/calendar.tsv`). Where Origin 2016 was measured (`expr_strings`, `expr_date`), that wins.
**[choice]** marks what is Argos's.

**Changed functions.**

- `trim(s[,n])`: n = 0 (default) takes the spaces at both ends away and leaves one between words; n = 1 removes every space.
- `value(s[,decimal])`: a number that may be followed by `%` or a unit prefix `a f p n u µ m k M G T P E`, also
  after a space (Origin 2016 gives -1 for `-1e3 m`). `decimal` 1 reads a comma as the decimal separator and periods
  between groups of three digits (`value("12,3",1)` = 12.3). Without `decimal` a comma makes the text no number, as
  Origin 2016 gives for a cell holding `1,234`; the current page prints `value("1,071")` = 1071, which Argos gives only
  as `value("1,071",0)` **[choice]**. An empty text is 0.
- `weekday(d[,n])`: n = 0 Sunday 0 to 6 (default), 1 Sunday 1 to 7 (Origin 2016 too), 2 Monday 0 to 6, 3 Monday 1 to 7.
- `hour(d[,elapsed])`, `minute(d[,elapsed])`, `second(d[,n[,elapsed]])`: `elapsed` 1 counts all hours, minutes or
  seconds of a duration (negative: -1 **[choice]**); n = 0 gives the seconds with all their digits. Origin 2016 has
  no `elapsed` (the column is empty; `known` cases).
- `if(c,a[,b])` / `ifelse`: without `b`, or with `if(c,a,)`, a missing value, or an empty text when `a` is a quoted text
  or a `$` read. Origin 2016 column formulas have neither.

**Logic.** `ifs(c1,v1,c2,v2,...)` gives the value of the first true condition (missing or empty when none is);
`switch(x,v1,r1,...[,default])` compares as `==` does (texts without case); `ifna(v,other)` and `iferror(v,other)` give
`other` when `v` is missing, `--` or empty (Argos has no formula errors of its own, so the two are one). In `ifs`
and `switch` only the chosen value is computed and every column named is a dependency. `switch` computes `x` once a
row; a number compared with a text is compared as the text it is written as **[choice]**. `ifna(v,other)$` and
`iferror(v,other)$` give the text of the value: a text column's cells as they are, a number with 14 significant digits
as `text(v,"")` writes it (OriginLab's picture of `IfNA(A/B,"missing")$` shows 1.9185723764268), so a date is its date
number; a missing value is `--`.

**Date and time texts.** `date(text[,format])` and `time(text[,format])`: the format is a string of Origin's
specifiers (`d dd ddd dddd D M MM MMM MMMM q yy yyyy h hh H HH m mm s ss # t tt`, `'...'` literal) or, for `date`,
1 (`MM/dd/yyyy`, the default), 2 (`dd/MM/yyyy`), 3 (`yyyy/MM/dd`). Two-digit years below 45 are 20xx. A time may follow
a date, after white space; `/`, `-` and `.` stand for each other **[choice]**. Fields written together (`HHmmss`,
`yyyyMMdd`) are read at their own widths, and such a run must be there whole **[choice]**. With `ss.##` the fraction
may be left out. A text that does not fit is missing, as is a number. OriginLab's examples also write times and
date-times without quotes (`time(20:50:25)`, `time(35:400:500)`, `date(28/1/1986 13:13, 2)`): Argos refuses those and
says to write them in quotes.
`date(3/5/2014)` without quotes is read as the date text, as OriginLab writes it. Not supported: the format numbers of
Column Properties in `time` (`"12"`), and Windows regional settings (the default is fixed).
`date2str(d,format)` and `time2str(d,format)` write a date number by the rules measured for the display of Date and
Time columns ([workbook model](workbook-model.md); the two functions themselves were not measured): rounded to the last
digit shown (whole seconds without `#`, at most six decimals), then cut into fields; the date is that of the whole part,
so a time just before midnight is `24:00:00`; without date specifiers a number below 240 days counts all its hours
(`25:30`) and a negative one has a minus sign; `DDD` is the whole days. A number below 1 has no date (with date
specifiers the result is empty) **[choice]**.

**Parts and differences.** `weeknum(d[,n1,n2])` (n1 2: weeks start on Monday; n2 2: week 1 has four days of the
year), `quarter(d)`, `datepart(part,d[,n])` (`yyyy q m y d ww w h n s ms do to dyt`, the part also without quotes; `s`
is whole seconds **[choice]**), `datedif(start,end,unit)` (`Y M D MD YM`; missing when `end` is before `start`; `MD`
counts from the start day in the month before the end, or from that month's end when it is shorter **[choice]**),
`monthname(d[,n])`, `weekdayname(d[,n1,n2])`, `yearname(d[,n])`, `unixtime(t[,offset,back])` (offset in hours east of
UTC **[choice]**), `addday(col)` (a day added each time a value is below the one before **[choice]**). A number without
a date gives -1 (`monthname`, `yearname`: the text `-1`; `weekdayname`: a weekday number in the numbering n2, else
empty).

**Search and test.** `between(s,from,to)`, `comparenocase(s,t)` (-1, 0, 1), `findoneof(s,set)` (0: none),
`getat(s,n)` (a code), `gettoken(s,n,delimiter)`, `matchbegin` / `matchend(s,pattern[,start,case])` (`*` takes as
little as it can, `?` one character; positions of the first and last character that is not a wildcard; -1: none; case
ignored unless `case` is 1), `spanincluding`, `spanexcluding(s,set)`, `stripleading(s)` (a number, one letter or a
bullet followed by white space, `)`, or `.` / `:` and white space; a number also by `-` and white space, as in the
page's picture), `numbervalue(s[,decimal[,group]])` (a trailing `%`
divides by 100 **[choice]**), `isempty(s)` and `istext(s)`. Argos keeps no difference between an empty numeric cell
and a missing value, so `isempty` of either is 1 and `istext` too (Origin's page: `--` is not empty) **[choice]**;
`col(A)$` of a missing number is the text `--`, which is not empty.

**Not the same: `token`.** `token(s,n)` stays Argos's own (T430, word `n` of letters and digits, -1 the last), which
Flash Fill's formulas use. Origin's `Token(s,n[,delimiter])` splits at white space (or a delimiter code), counts 0 as
the last and -1 as the second to last. `gettoken` is Origin's.

Not measured in Origin: everything in this section that the sweep did not cover, `trim` of spaces between words among it.

### Text values and string functions

Origin measured with `tools/origin-ref/run-labtalk-lines.ps1` (probes `re-workspace/scratch/expr-funcs2/c1` to `c7`, local only): a Text & Numeric column A filled with `Hello`, `  World  `, `abcabc`, 12.5, an empty text, `Hello World`, 42, a missing value and `-1e3`, then `col(X)=<formula>` in other columns; the results were read back cell by cell. What came out, and what Argos does:

| Formula | Origin gave | Argos |
|---|---|---|
| `col(A)$` | the text of the cell; a number as its text (42 as `42`); a missing value as `--` | same; a number is written like `text(x)` (see below) |
| `col(A)$ + col(B)$`, `"pre-" + col(A)$` | joined text | same |
| `col(A)$ + "n=" + len(col(A)$)` | `Hellon=`: a number joined to a text adds nothing | same |
| `col(A) + col(B)`, `col(A) + 1` on text cells | missing (text is missing in arithmetic) | same |
| `col(A)` alone (or as a `?:` branch) | copies the cell, text included | same: the column becomes Text & Numeric |
| `col(A)$ == col(B)$`, `col(A) == "Hello"` | 1 or 0 | same; a number is compared as the text it is written as (below, "Measured sweep") |
| `col(A)$ < col(B)$` | missing | same |
| `left(s,n)`, `right(s,n)` | first and last n characters; n = 0 or negative gives an empty text | same |
| `mid(s,start,n)`, `mid(s,start)` | 1-based; start below 1 counts as 1 (`mid(s,0,3)` is `mid(s,1,3)`); without n, to the end | same |
| `len(s)`, `upper(s)`, `lower(s)`, `trim(s[,n])` | `len` of an empty text is 0; `trim` cuts both ends | same; spaces between words as in 3.3 |
| `find(s,part[,start])` | 1-based position, -1 when absent, case matters, `start` 1-based and inclusive | same |
| `search(s,part[,start])` | the same ignoring case | same |
| `replace(s,pos,n,new)` | `replace("Hello",2,2,"ZZ")` is `HZZlo`; a `pos` past the end changes nothing | same |
| `compare(s,t[,case])` | **1 when equal**, else 0 (not an ordering); case matters unless `case` is 0 | same |
| `exact(s,t)` | 1 when equal with case | same |
| `NumExtract(s[,count[,decimal]])` | Origin 2026 SR1 (T265, from OriginLab's reference page; not in Origin 2016, unmeasured): the `count`-th run of number characters as text (1 the first, the default; 0 the last; empty text when there is none). Digits, and the decimal separator between two digits: the period, or the comma when `decimal` is 1. A `-` is not a sign: `NumExtract("Jan-12")` is `12`, `NumExtract("1-413-586-2013",2)` is `413`, `NumExtract("abcd12,343",1,1)` is `12,343` | wrap in `value()` for the number |
| `token(s, n)` | Argos's own (T430, for Flash Fill; not an Origin function): word `n` of `s`, a word being a run of letters and digits; a negative `n` counts from the end (-1 the last); empty text for 0, a fraction or no such word. `token("Smith, John A.", 2)` is `John`, `token("2024-03-17", -1)` is `17` | used by Flash Fill's formulas |
| `NumBreak(s[,offset[,decimal]])` | Origin 2026 SR1 (T265, as above): from the 1-based `offset` (default 1), the 1-based position of the first character whose kind (number or not) differs from the one at `offset`; 0 when none, or when `offset` is past the end. `NumBreak("Club45North")` 5, with offset 5: 7, with offset 7: 0. OriginLab's page also shows -1 for one no-change case while its Return section says 0; Argos gives 0 | same |
| `value(s[,decimal])` | the number in a text, missing for `Hello`, `12.5v`, `42y` and `1,234`; -1 for `-1e3 m` (`expr_strings`) | same (3.3) |
| `text(x)`, `text(x,fmt)` | in measured General columns, `fmt` `*` or none: general; empty: `@SD` significant digits (default 14); `*n`: n significant digits; `.n`: n decimals; `E*n`: engineering with a unit prefix; the custom formats below; a missing value is `--` | the same, compared with Origin's measured numbers (suite `expr_text`); an omitted format on a direct numeric column/cell uses its column format |

How general-format `text(x)` writes numbers (General source column, literal/arithmetic default, or explicit `*`): up to five decimals with trailing zeros dropped (`3.14159`, `1234.5678`, `0.00123`), `E` form from the exponent -4 downward and for seven or more integer digits that do not round-trip (`1.23456E-4`, `1.23457E6`, `1E15`; 1000000 stays `1000000`). `*3`: `3.14`, `1.23E+03`, `-42.0`, `1.00E+10`, `0.00`. `.2`: `1234.57`, `1.23E-04`, `-42.00`. `E*3`: `1.23k`, `12.3k`, `1.23m`, `-500m`, `10.0G`. Halves round away from zero. Where the exponent thresholds between the measured points are unknown they were chosen to reproduce every measured value (`crates/expr/src/text.rs`, test `text_of_numbers_matches_origin_formats`).

How a bare column read decides between number and text: the result of the whole formula, a branch of `?:` or `ifelse`, an argument that a string function reads as text, and the operand next to a string in `+`, `==` and `!=` are read as text when the cell is a text cell; every other read of a column is the number, and a text cell is then missing. This reproduces `len(col(A))` (counts the text), `text(col(A),"*")` (formats the number of the cell, `--` for text) and `col(A)+1` (missing) as measured. A formula with text in it gives a Text & Numeric column when any row comes out as text (`Expr::eval_values`, `Value::Text`); the rows that come out as numbers stay numbers, and an empty text is a missing cell. `Expr::eval_rows` of such a formula gives numbers only, with text as missing. `compile()` and `Expr::eval` do not return text.

`substitute(s,new,find[,n])$` follows [Origin's documented signature](https://docs.originlab.com/labtalk/ref/substitute-func/): the replacement is the second argument and the search text is the third. With no `n`, or `n = 0`, it replaces all matches; a positive integer chooses the 1-based occurrence. The documented example `substitute("abcdefabcdef",12,"bcd",0)$` gives `a12efa12ef` and is a regression fixture. This addition is based on the reference documentation, not a new installed-Origin probe.

Argos uses literal, case-sensitive, non-overlapping matches, preserving Unicode text. An absent occurrence leaves the text unchanged. An empty search or an invalid occurrence (negative, fractional, missing or nonfinite) also leaves it unchanged; these are Argos's guard choices for cases the reference does not specify. The first three arguments accept text columns or numbers written as text; the occurrence is numeric, so formulas can read it from another column. Text-returning function calls accept an optional `$` suffix (`upper(substitute(col(A)$,"clean","raw")$)$`); numeric functions do not. Unsuffixed calls remain accepted. Set Column Values lists `substitute` under Function > Text, and Auto recalculation tracks every source column.

Origin's `ifelse(c,"a","b")` and `c ? "a" : "b"` came out empty in the probe (a column formula set from a script); Argos accepts text branches. String-expression `%()` substitution is described below; user-configured global/`@SD` format settings remain unsupported (fresh defaults below). For a number cell `col(A)$` is Origin's displayed text (a `-1e3` typed into a cell reads back as typed); Argos has no per-cell typed text, so it writes the number as `text(x)` does.

### Custom numeric formats (T810)

One reader and writer (`crates/expr/src/numfmt.rs`) serves `text()`, `format()`, Column Properties' Custom Display,
the Custom format of axis tick labels and the import of `.opju` columns. The forms and results are those of
OriginLab's published page "Custom Numeric Formats" (labtalk/ref/origin-formats); every example of that page is a test.
The degree letters `D[<space>]M[S][F][n]` and their four results are those of "Converting Numeric to String"
(labtalk/guide/numeric-string-conversion).

| Form | Meaning | Example |
|---|---|---|
| `*`, `*n`, `.n` | general, n significant digits, n decimals | `.5` of 71.46378651763725 is `71.46379` |
| `*n*`, `.n*` | trailing zeros dropped | `*5*` of 30.95010 is `30.95` |
| `.n,` | thousands separators | `.2,` gives `12,345.68` |
| `S*n`, `S.n`, `S.n#` | `1E3` form; `#` shows the coefficient only | `S*5` gives `1.2346E+04` |
| `P*n` | 10 with a raised exponent | `1.2346×10⁴` |
| `E*`, `E*n`, `E.n` | engineering with SI letters | `E*5` gives `12.346k` |
| `2.n`, `L.n` | power of 2 (trailing zeros dropped), power of e | `1×2³²`, `1.00×e⁷` |
| `#n`, `##...` | whole number padded with zeros | `#2` of 1 is `01` |
| `##+##`, `#+##M`, `#.##` | the whole number split before its last digits | `123+46`, `123+46M` |
| `#%`, `#.##%`, `#.00%` | percent; `#` decimals drop zeros, `0` keeps them | `#.##%` of 0.021 is `2.1%` |
| `# ##/##`, `# #/8`, `#/8` | mixed or plain fraction, largest or fixed denominator | `71 32/69`, `71 4/8` |
| `* "pi"`, `#/4 "pi"`, `#/# "pi"` | decimal or fraction of pi | `0.31831π`, `π/4`, `π/3` |
| `-`, `+` in front | long minus sign, plus sign | `+.2` gives `+71.46` |
| `"$".2`, `*3 "km"` | quoted text before or after | `$71.46`, `71.5 km` |
| `D[ ]M[S][F][n]` | degrees, minutes, and with `S` seconds; a blank spaces the parts, `F` drops the marks, `n` decimals of the last part | `D MS` gives `37° 20' 33"`, `DMF1` gives `37 20.6` |
| `D MDn [EW NS EWB NSB]`, `Dn EW`, `Dn NS` | degrees and decimal minutes, decimal degrees | `N 42° 19.506`, `72.641° W` |
| `D0`..`D19`, `T0`..`T16`, `D<format>`, `T<format>` | built-in and custom date and time | `D2` gives `Oct 6` |
| `CM0`..`CM2`, `CD0`..`CD2` | month and weekday names of a number | `CD0` of 6 is `Sat` |
| `%x`, `%X`, `%#x`, `%#08x`, `%#014I64X` | hexadecimal | `0xffffff` |

A string has at most 64 characters. A column shows `*n` and `.n` as its Significant digits and Decimal places
displays do; `text()` keeps its own measured rules for them. Column Properties and the axis dialog refuse a string
that is none of these and say why. `text()` writes such a string itself (`text(1,"abc")` is `abc`, `0.00` is `0.00`;
measured), `%` alone reads as the empty code, and `*0` or `*16` give up to five decimals or six digits in
scientific form (measured). `DM` and what follows are degrees; `DMM-dd-yyyy` and `DM-d` stay dates. `.n,` keeps its
separators in `text()` also where `.n` there turns to the `E` form. `#%` and the other percentages round the decimal
number (0.285 is 29%), not its binary product with 100. A `2.n` or `L.n` mantissa is at least 1 at the places shown.

The other users of a format ask what its numbers mean (`NumberFormat::meaning`: number, date, date and time, time of day,
elapsed time, month, weekday), so that a custom format counts as the built-in one does. The parsed form decides, not a `D`
in the string: a `D` form is a date, `TDDD:HH` and `THH:mm "Day"` are times (an elapsed time counts days as a duration, as
`T12` does), `CM` is a month and `CD` a weekday. Users are the value label of a straight line, the Rise Time gadget
(crossings of a custom time are written as times), the stability study (start and expiry dates turn to `yyyy-MM-dd` when the
format does not tell day, month and year), the time window of Data Manipulation > Reduce by Group, Insert Variables (a sheet
index goes in as text into a month column), the kinds in Go To's Column Browser, and a cell's own number format, which a date,
time, month or weekday column does not take. The ticks of an axis with a custom date or time format keep the full digits of a Julian day, the major ticks,
the minor ticks and the ticks after an axis break, so `THH:mm:ss.##` shows 15 seconds as `00:00:15.00`. An X column in a
custom date format gives the axis labels in that format (`Dyyyy-MM-dd` gives `2026-11-06`), not the default pattern. Where
the ticks are closer than the format can show, the labels follow the rule of a built-in date column (workbook-model.md):
`Dyyyy-MM-dd` over two days gives `2026-11-01 12:00`, over some hours `12:00`; `THH:mm` over some days gets the date in front.
The column's own date is used as far as it names a day (`DMMM` and `DMMM HH:mm` do not; they give `11/1/2026 12:00`), and
its time as far as it tells the ticks apart (`Tss` over four minutes gives `12:00`, `12:01`). Each set of labels is decided
by its own step, as for a built-in column: the major ticks, the ticks after a break, labelled minor ticks, a special tick
(by the step of the axis). A discrete axis shows the time that its values have (graphing.md, "Discrete scale").
Steps of a day or more keep the column's date as it is, so `DMMM` repeats the month, as a built-in month display does. A
format that is typed for the axis itself stays as typed.

The labels differ from those of a built-in column in four cases:

- X values below 240 days in a custom time format with `H` are durations and keep all their hours (`36:00`); the axis of a
  built-in Time column writes a date there.
- An elapsed format (`TDDD:HH`) stays elapsed at any size; a built-in elapsed column gives dates on the axis.
- A small or negative number that has no date stays a plain number where a date is needed (`-3` for `Dyyyy-MM-dd`); a
  built-in column writes a date before the year 0.
- Ticks closer than a second show the fraction (`07:12:30.200`); a built-in column repeats the second.

Format Cells shows an imported cell's custom format as `Custom: ...`.
Excel export writes a date or time format as `yyyy-mm-dd hh:mm:ss` or `[hh]:mm:ss`, `.n`, `.n,`, `#%`, `#.0%`, `S.n`,
`###` and quoted text as Excel number formats, and the rest as plain numbers; the export names each column.

A formula string cannot hold a quote: write `"*3 " + char(34) + "km" + char(34)`.

Differences from the measured numbers, kept as known cases: `.15` writes a few 17th digits differently, and
`D*3` gives a control character in Origin (Argos writes the string).

Not measured (Argos's choices): `DMF` alone has seconds (one page prints `42 19 30` for it, while the letters of the
other page would give no seconds, as `DMF1` = `37 20.6` has none), and the forms neither page prints (`DM`, `DM1`,
`DMS2`, `D MSF`); the `#` forms hold the value in 32 bits in `text()` (measured there), while a column and a tick label
show the whole number; `.n,` of a large number in `text()`; `##+##` pads the part before the sign to the number of `#` (42 is `00+42`);
a fraction with no rest drops it and a whole part of 0 is left out (`-1/4`); a `pi` fraction is not reduced
(`4π/4`) and a factor of 1 is left out; `* "pi"` of pi is `π`; the rounding of the geographic forms; `%x` of a
negative or too large number (two's complement, held in 32 bits); the labels of an automatic axis whose ticks are closer
than the column's custom date or time format shows (they follow Argos's rule for built-in date columns, see above); `.n?,` (column alignment) is refused; typing
into a `pi` column takes the stored value, not a multiple of pi.

### Percent string-expression substitution

T08 (2026-11-14, `codex/formula-string-substitution`) supports `%(expression)` inside a quoted
formula string, for example `"name=%(col(A)[L]$), unit=%(col(A)[U]$)"` or
`"run:%([Book1]Sheet1!col(A)[i]$)"`. Existing text expressions, including nested function
calls with quoted arguments, can supply the text. Numeric results use ordinary string
conversion. `%()` outside a quoted string converts the result to a number as `value(...)`
does: `%(col(A)[Scale]$)*i`. It retains the existing empty-text and nonnumeric-text rules.
The infix `%` remainder operator is unchanged.

Within quoted strings, `%(TAB)` inserts a tab, `%(CRLF)` inserts carriage return and line feed,
and `%%(` leaves a literal `%(`. Keyword matching ignores ASCII case and surrounding whitespace.
These are based on Origin's [string substitution reference](https://docs.originlab.com/labtalk/guide/string-substitution/)
and the installed Origin 2016 probe `scratch/formula-string-substitution/strings.lines.txt`.
Measured scalar results: `value:12.5`, `name=Voltage, unit=mV`, `VOLTAGE`, and numeric 13.5
from a substituted `12.5` plus 1. Control characters and the literal escape are also measured.
**Once per column (measured 2026-12-23, through `csetvalue` and through the F(x) label row).**
Origin substitutes every `%()` once, before it computes the column, with `i` = 1, so
`"%([Src]Sheet1,A,i)"` puts row 1's value in every row, and `%(col(A)[i]$)*col(B)` is row 1 of A
times every row of B. Argos does the same (until then it substituted row by row). To copy a cell
per row, use `col([Src]Sheet1!A)$`.

Substitution uses the existing parsed expression tree. Cell and header dependencies, user
parameters, cross-sheet references, Auto/Manual/None, cycles, explicit recalculation and undo
follow the existing formula rules. Native saves and `.opj` companions preserve the formula
and its links. Original UTF-8 byte offsets remain in diagnostics. Empty or malformed `%()`
and unsupported multi-argument forms are errors; nested substitutions are bounded along with
the existing expression depth limits.

Cell/metadata text is copied as data and never reparsed. In Origin the substituted string
`2+3` can become executable expression text and produce 5; Argos's standalone conversion
returns missing for that text. Dynamic reference-name construction, session string variables,
range-variable names, `@` forms, column-number substitution, script macros
and general LabTalk statement substitution remain unsupported. Regressions in the expression,
core and I/O `string_substitution` tests cover the supported subset and this data boundary.

### Worksheet cell substitution

T08 (2026-11-15, `codex/formula-worksheet-substitution`) adds the static
`%([Book]Sheet,column,row[,format])` cell form, based on the same
[Origin reference](https://docs.originlab.com/labtalk/guide/string-substitution/) and fresh
Origin 2016 scalar probes in `scratch/formula-worksheet-substitution/` (`probe`, `control`,
`ties-names` and `row-boundaries`). For example,
`"full:%([Src]Sheet1,A,i); shown:%([Src]Sheet1,A,i,W)"` reads a remote cell in each formula row.
Outside quotes, the substituted text goes through the existing numeric-only conversion.

Book, sheet and column selectors are fixed in the formula. They use the qualified-column
lookup rules below: book short name or unambiguous long name, sheet name or one-based index,
column short name (then long-name fallback), quoted long name, or one-based index. Quoted
names follow ordinary expression quoting. Origin's short/long collision control returns
10 for bare `A` and 99 for `"A"` when another column's long name is A. The numeric row can be
an expression, including `i` or another column; it remains a data read even when a user
parameter has the same name. Rows below 1 give `###` before rounding; valid fractional rows
round half up (`1.499999` selects row 1, `1.5` selects row 2, `2.5` selects row 3).

Measured numeric output (A1 = pi, column set to two decimal places):

| Format | Substituted text |
|---|---|
| omitted or quoted empty | `3.14159265358979` |
| `W` | `3.14` |
| `.2` or `".2"` | `3.14` |
| `*4` | `3.142` |
| `E*3` | `3.14` |

Omitted/empty cell formats use 15 significant digits, independently of Text/Format's empty
format (`@SD=14`). Fractional trailing zeros are dropped. Further measured controls give
`12.3456789012346`, `1.23456789012346E-10`, `1000000000000000` for 1e15, and `1E-3` for
0.0009999999999999999. `W` uses the numeric column display format; other explicit codes
use the existing formatter. Text cells are copied unchanged, including Unicode and `2+3`,
even with `W` or `.2`. A stored numeric missing value gives `--`; a cell past the data gives
empty text. Infinite/out-of-range row expressions also give `###` in Argos.

Unknown columns/books/sheets retain Argos's normal diagnostic instead of Origin's `###` or
unresolved literal. Names containing commas use Argos's ordinary quoted-name parser; Origin's
corresponding script controls either failed execution or returned `###`, so that is an
expression-language extension. No double-leading-quote syntax is added. Book-only active-sheet
notation, dataset/range substitution, `@` options, generated selectors/expressions, session variables
and dynamic format expressions remain unsupported (their measured results are below). Cell text is never executed: Origin can
turn `2+3` into 5, whereas standalone Argos substitution returns missing. Formula evaluation,
row-by-row filling, dependency/cycle rules, Auto/Manual/None, Undo/Redo and native/companion
save behavior use Argos's existing machinery; scalar probes do not establish Origin parity
for that machinery. The `worksheet_substitution` expression/core/I/O tests cover these rules.

### Format compatibility name

`format(x[,fmt])$` uses the existing Text formatter for the explicit formats `*`, `*n`, `.n` and `E*n`. The [Origin Text/Format reference](https://docs.originlab.com/labtalk/ref/text-format-func/) documents equivalent explicit formatting; its `format(123000,"E*3")$` example gives `123k` and is a regression fixture. The first argument is numeric; the format argument can be a literal or a text column, including a different format in each row. Both `text` and `format` track that formatting column as a data dependency.

With no explicit format, `text(col(A))$` (or an indexed cell such as `text(col(A)[2])$`) uses the numeric source column's format. Decimal places, scientific/engineering, date/time, Month and Day of Week formats are available through `Host::formatted_numeric_cell`; General retains the existing expression formatter. Format-only edits invalidate Auto/Manual dependents in the same undo step as the edit. Text cells remain numeric missing values (`--`), and an explicit format still overrides the column.

An explicit empty format in either function uses Origin's default `@SD=14`: up to 14 significant
digits, with fractional trailing zeros dropped. This differs from omitted formats on
`format` or literal/arithmetic `text`, and explicit `"*"`, which use the existing general
formatter (matching the measured fresh Numeric Format settings). Thus
`text(12.345678901234567,"")$` is `12.345678901235`, whereas omitting the format gives
`12.34568`; empty formatting of `0.00012345678901234567` gives `1.2345678901235E-4`.
An empty format also overrides a source column's display settings. Missing remains `--`.

The [Text/Format reference](https://docs.originlab.com/labtalk/ref/text-format-func/) distinguishes
these cases; the [numeric conversion guide](https://docs.originlab.com/labtalk/guide/numeric-string-conversion/)
documents the default precision. Origin 2016 scalar probes confirmed fresh `@SD=14` and 16
numeric cases through Text/Format with omitted, empty and `"*"` formats (80 strings); a temporary
`@SD=6` control changed the empty-format result to `12.3457`. The probe restored its original
value; no Numeric Format preference was changed or saved. Eight independent boundary inputs
also match: `1e14` stays decimal, `1.2345678901234567e14` uses `E14`, and a value just below
`0.001` retains scientific notation after rounding (`1E-3`). Local evidence:
`scratch/formula-format-defaults/{probe,holdout}.lines.txt` and `.out.txt`.
Regressions in the new expression/core `format_defaults` fixtures cover precision,
row-dependent formats, column-format override, recalculation and Undo.

Compatibility limit: Argos uses fixed fresh-session defaults, with no mutable `@SD` or global
Numeric Format setting. Format is accepted when typed into Set Column Values; the picker keeps
the recommended Text name rather than adding a duplicate alias.

### Character codes

`char(n)$` and `code(s)` follow the published [Char](https://docs.originlab.com/labtalk/ref/char-func/) and [Code](https://docs.originlab.com/labtalk/ref/code-func/) references. `char(65)$` gives `A`; `code("abc")` is 97 and `code("")` is 0. Char accepts integer code points from 1 through 65535, including `char(181)$` = `µ` and `char(956)$` = `μ`. Numeric source columns work with Char; Code reads text cells and returns a number. Both appear in Set Column Values > Function > Text.

Argos returns empty text for invalid Char input (zero, negative, fractional, nonfinite, missing, above 65535, or a surrogate code point); these are explicit guard choices where the reference does not define a usable character. Code reads the first Unicode scalar value, not the first UTF-8 byte, consistently with Argos's other text functions. Supplementary characters can therefore produce a code above 65535, although Char retains its documented upper bound. The Unicode behavior and guard cases have unit coverage; no new installed-Origin probe is claimed.

### Column label values

The built-in header reads follow Origin's [Col reference](https://docs.originlab.com/labtalk/ref/col-func/) and [label-row table](https://docs.originlab.com/labtalk/ref/column-label-row-characters/). This support is based on the published reference, not a new installed-Origin probe.

| Code | Field | Example |
|---|---|---|
| `G` | Short Name | `col(A)[G]$` |
| `L` | Long Name | `col(A)[L]$` |
| `U` | Units | `col(A)[U]$` |
| `C` | Comments | `col(A)[C]$` |
| `O` | F(x)= formula text | `col(A)[O]$` |

The result is a scalar repeated across the requested output rows. Column short names, quoted long names, column numbers and `wcol(1)` work as for data reads. `$` returns the header text; without `$`, a built-in header is parsed as a number (missing for empty or nonnumeric text). An empty Long Name stays empty rather than falling back to the short name. A standalone built-in label code takes precedence over a variable with that name; an expression such as `col(A)[L+0]$` still indexes data rows using the variable `L`. Sampling intervals, categories and filter headers are not implemented.

`Host::column_label` supplies the metadata; its default is empty. An unknown column is still an error. `Expr::columns()` lists all sources; `data_columns()` and `label_columns()` separate reads of cells and headers. Only cell reads create calculation-order or cycle edges, so formulas reading their own headers remain Auto, and mutual header reads do not form a false cycle. Header edits (including units, comments and formula text) invalidate dependent Auto or Manual results within the same undo step. Header-only formulas use the current worksheet row count when recalculated; headers do not extend a formula's data-input range.

### User parameter label rows

Measured in installed Origin on 2026-11-14 through the shared reference lock (local probes
`re-workspace/scratch/formula-parameter-labels/labels.out.txt` and `scalars.out.txt`), following
Origin's [metadata guide](https://docs.originlab.com/labtalk/guide/accessing-metadata) and
[column label row reference](https://docs.originlab.com/labtalk/ref/column-label-row-characters/):

- `col(A)[Temperature]$`, lowercase `temperature`, and `col(A)[Bath Temp]$` return the named
  parameter text. Missing and empty labels return empty text. A parameter wins over a variable
  of the same name; a known variable without a matching parameter still indexes a data row
  (`j=2`, `col(A)[j]$` returned `2` in the synthetic column 1, 2, 3).
- With Temperature = `2.5`, `value(col(A)[Temperature]$)` returned 2.5 and multiplying it by
  row 3 returned 7.5. Direct `col(A)[Temperature]` was missing: user parameters are text, and
  callers must use `value(...$)` to convert. Nonnumeric parameter text converted to missing;
  empty text converted to zero. Argos's `value("")` now follows that measured zero result.
- `D1` and `D2` select the first and second displayed user parameter rows. Origin's probe used
  creation order (Temperature, Sample). **Existing Argos model difference:** its worksheet
  displays the union of parameter names alphabetically; aliases follow that same displayed
  order, including rows empty in the referenced column. Use names when matching an Origin
  sheet whose parameter rows have a different order. No new row-order field is introduced.

`Host::column_parameter` provides parameter text and distinguishes an existing empty row from
an unknown row. `Expr::resolve_parameters(host)` resolves label-versus-variable precedence
before inspecting `variables()`, `data_columns()` or `label_columns()`; evaluation resolves it
automatically. Worksheet dependencies use that resolved form, so self/mutual parameter reads
do not create false data cycles. Parameter edits update Auto results and mark Manual results
pending within the same undo step; None remains a one-time calculation. Adding/removing a row,
even by deleting the only column containing it, refreshes aliases on other columns without
marking unrelated data-only formulas pending.

The current parser supports identifier names and names containing spaces and numbers, such as
`[Bath Temp]` and `[Group 1]`. Names containing operator punctuation and names parsed as expression
constants (`e`, `pi`) require a `Dn` alias. Quotes around a parameter name are not supported
(the Origin probe also returned empty text for `["Temperature"]$`). An empty text assigned to
a numeric worksheet column is stored as a missing cell under the existing column rules.
Native saves and `.opj.argos` companions retain parameters and their formula links; the `.opj`
writer still warns that user parameter rows themselves require the companion.

Regressions: `crates/expr/tests/it/parameter_labels.rs`, `crates/core/tests/it/parameter_labels.rs`
and `crates/io/tests/it/parameter_labels.rs`. These use only generated metadata and cell values.

### Cross-sheet and cross-book columns

T08 group 6 (2026-11-14, `codex/formula-cross-sheet`) accepts explicit references such as
`[Book1]Sheet2!col(A)`, `Sheet2!col(A)` within the target workbook, and
`[Book1]2!wcol(1)` using a 1-based worksheet position. A column still uses its short name,
quoted long name, or 1-based position. Double quotes allow spaces in workbook and worksheet
names: `["My Book"]"Raw Data"!col("Current µA")`. Workbook references prefer the actual short
name, then accept a unique display title; ambiguous titles are refused. Workbook and worksheet
names ignore ASCII case. Short-name precedence and ambiguity refusal are Argos's explicit rules.
Ordinary unqualified columns still use the target worksheet. No active-window fallback or
file access occurs. A missing book, sheet or column is an error.

Qualified columns support the existing arithmetic, statistics, vector functions, row indices,
text reads, display-format conversion, built-in headers and user parameter rows. `i` continues
to refer to the output row. An initial fill without an explicit row range covers the longer of
the target worksheet and its data sources, so a remote column can fill an empty target sheet.
Later recalculation follows source lengths under the existing shrink/empty-source rule.
Header-only formulas need target rows or an explicit range.

The worksheet host resolves the complete `ColumnRef::Scoped`; `WorksheetRef` selects a sheet
by name or position. Recalculation now orders data dependencies across the entire project.
Manual columns retain their values and mark Pending until explicitly recalculated, then their
remote dependents update. Header and parameter dependencies remain separate from data cycles;
changing a source sheet's parameter-row order invalidates its `Dn` readers in other sheets.
Names and positions are resolved anew after structural edits. A moved indexed sheet can change
the source; adding an unrelated book leaves Manual formulas Current. Renaming/deleting a source
marks its readers Broken and retains their values; restoring it repairs the link. Formula text
is not rewritten when names change. Document edits, Undo and Redo include the entire chain.

Reference basis: Origin's published [range notation](https://docs.originlab.com/labtalk/guide/range-notation/)
and [Set Values reference rules](https://docs.originlab.com/origin-help/wks-setcolval-quickstart/).
The latter dates direct cross-sheet formulas to Origin 2017; earlier versions require a range
variable. Installed Origin 2016 probes in `scratch/formula-cross-sheet/ranges*.lines.txt`
confirm `[Src]Sheet1!col(A)` via a range variable gives `6,12,24` when multiplied by 3,
and `[src]other!col(A)` gives `11,21,31,41` after adding 1 to `10,20,30,40`.
The follow-up confirms an unqualified `Sheet1!col(A)` within the same book, sheet position 2,
its second value 20 and mean 25. It also records that `[Probe]` resolves a book whose actual
short name is `Book1` and display title is `Probe`.
The direct qualified-`col()` expression used here is Argos's extension of range notation;
direct-formula syntax, recalculation, structural edits and quoted-name details are not claimed
as measured Origin 2016 behavior. No range-variable declarations, spreadsheet `A1` shorthand,
multi-sheet ranges are added. The supported subset of `%()` substitution is described above.

Native saves retain these formulas. The `.opj` writer stores text and values but cannot write
their cross-sheet recalculation records: its existing warning says the external file uses mode
None, and the `.opj.argos` companion preserves the full mode and linkage for reopening in Argos.
Expression, model and native/companion round-trip regressions are in the `cross_sheet` and
`cross_sheet_formulas` test files. The sheet-only host used for filters and analysis conditions
has no project scope and continues to reject qualified references.

### Named cells (T396, T400, Origin 2022 feature, not measured)

A data cell's right-click Define Name... names the cell (`Project::define_name`, kept in `Workbook::names` and saved
in `.argos`). A formula of any column of that workbook reads the name as the cell's value: `col(B) * Rate`. Names
are matched without regard to letter case; a name starts with a letter, holds letters, digits and underscores, is
at most 32 characters, and `i`, `j` and `pi` are refused (formulas already use them). Defining a name that exists
moves it to the new cell. A text, empty or out-of-range cell reads as missing; a name whose column was deleted no
longer resolves. A formula that reads a name depends on the named cell's column, so Auto and Manual columns are
updated when that column changes. One undo step ("Define Name Rate"). The window prefills the cell's current name.

Named ranges (T400, Origin 2022 feature, one column only, not measured): with several cells of one column selected,
right-click inside the selection, Define Name... names those rows (`Project::define_range`; the same `Workbook::names`
entry with a last row). A formula uses the name where a column with a row range goes: `mean(Upper)` is
`mean(col(B)[2:4])`, and so are `total`, `count`, `sd`, `max(Upper)`, `cumsum(Upper)` and the other statistics
and column functions. The range's column may be on another sheet of the workbook. On its own (`Upper * 2`) the name
is refused: it is not one value. Rows past the column's end are not read. A selection over several columns names
only the right-clicked cell (T400; since T432 it names the block, below). Defining a one-row range names a single
cell again.

Named blocks (T432, not measured): with cells of several adjacent columns selected, Define Name... names the block
(`Project::define_block`; the name keeps its first and last column, `NamedCell::last_column`). Statistics take every
cell of the block, column after column: `total(Corner)`, `mean`, `count`, `sd`, `max(Corner)`, `min(Corner)` and the
others; column functions such as `cumsum(Corner)` and the name on its own are refused. A formula that uses a block
depends on all of its columns. One column again names a range or a cell.
Worksheet > Name Manager... (T434) lists the active workbook's names in the order they were defined with what each
stands for (`Sheet1!B2`, `Sheet1!B2:B4`, `Sheet1!A1:C3`: short names and 1-based rows; "(its column is gone)" when
deleted), and Delete removes one, one undo step ("Delete Name Rate"); formulas that used it then fail as with any
unknown name.
Edit in the manager (T434) changes a name's spelling and what it stands for, as one undo step ("Change Name Top").
The new name must be allowed and not taken by another name of the workbook (letter case ignored; a change of case
alone is allowed). A new spelling is also refused, with the reason, when formulas already give it a meaning: `e`,
a function, `col` or `wcol`, a column's short name or a cell of one (`B2`), a header row code (`L`, `U`, `C`, `G`, `O`)
or a parameter row (by its name or as `D1`), which `col(B)[L]` would read instead, or a word that a formula or script
of the workbook already uses (a script's local `k` would take the name's reads). Every formula of the workbook that reads the
old name is rewritten to the new one: a word equal to it outside quotes and `[Book]` prefixes, also in a row subscript
`col(B)[Rate+1]`, in a `%( )` inside a quote and in the condition text of `countif` and the like
(`"col(A)>Rate"`; the bare word of `">Rate"` is a column and stays); not a function, sheet or column name in `col(...)`, nor a lone label
code (`[L]`) or a parameter row name in a subscript (the parameter rows of all columns of the workbook are kept, not
measured: Argos's choice), nor a word of a parameter row name of several words (`col(B)[Bath Temp]`, always read as
one name). A word is what the formula reads as one, any letters and digits: `ΔT` and `T²` do not read a name `T`. Other workbooks are not touched. The reference is typed as the manager shows it
(`Sheet1!B2`, `Sheet1!B2:B4`, `Sheet1!A1:C3`); a reference to a missing sheet or cell is refused, and so is one whose
cells a formula that keeps running reads back: directly, through the columns it reads (also in other sheets and
workbooks), or through cell formulas and linked cells, which are followed cell by cell, so that another cell of the
same column does not count. The reason names the column or cell. A column of plain values reads nothing and is not
refused. A name keeps its place in the list. Columns that read a name whose cells moved are calculated again at once;
a rename alone, at the same cells, calculates nothing again, except columns that read the text of a renamed formula
(`col(C)[O]$`) (not measured: Argos's choice for the rename and the reference change).
Not done: project-wide names, the `.opj` and Excel round trip.

Measured in Origin on 2026-12-23 and **not** supported by Argos (source book `Src`, sheet 1 column A
starting 1.5, sheet 2 active with A starting 7; raw outputs in `re-workspace/scratch/expr/pc/`, local
only):

- Book only means the active sheet: `%(Src,A,1)`, `%([Src],A,1)` and `%([Src]!col(A)[1]$)` give 7.
  `%(,A,1)` reads the formula's own sheet. `%(Sheet1,A,1)` and `%(A,1)` stay as text.
- `%(x)` where `x` evaluates to a number n (`%(1)`, `%(col(A))`, `%(1+2)`, a dataset name such as
  `%(Src_A)`) gives the legend text of column n of the formula's sheet, not the number. The `@` forms
  (`%(1,@L)`, `%(col(A),@U)`) address the column the same way. Argos writes the number as text
  instead, and reads headers with `col(A)[L]$`.
- `%([Src]Sheet1!col(A))` and `%([Src]Sheet1!A)` stay as text; `%(Src_A,2)` gives `@@@`;
  `%([Src]Sheet1,A,@L)` ignores the `@L` and reads row 1.

## 4. Calling it from the program

`Expr::parse(text)`, then `eval(&host)` for one value, `eval_rows(&host, n)` for rows `0..n`, or `compile(&host)` to get an object that can be run row by row. Variables and column slices are resolved once at compile time and constant sub-expressions are folded, so a million-row column evaluates without parsing and without per-row allocation. `variables()` and `columns()` list what the formula depends on, in order of first use, so the worksheet can decide when to recalculate.

## 5. Missing values and errors

- Missing is NaN. Arithmetic and every function propagate it: `na()+1`, `sin(na())`, `max(1, na())` are missing.
- Results that are mathematically undefined are missing instead of infinite or an error: division by zero (`1/0` is missing, matching the shipped Origin example that uses `1/0` to mean "missing"), `0^-1`, `0^0`, `sqrt` of a negative number, `ln` or `log` of zero or a negative number, `mod(a,0)`, `asin(2)`, `(-8)^(1/3)`. Overflow is missing too: Origin keeps no infinite value (`exp(1000)`, `-exp(1000)`, `2^1024`, `1e300*1e300`, `sinh(1000)` are missing; `exp(-1000)` is 0), and Argos makes every infinite result of an operator, function, statistic or running function (`cumsum`, `diff`) missing; a column cell that holds infinity is read as it is. Measured in Origin 2016 (T685, 2026-12-11, `re-workspace/scratch/t685`, `csetvalue` on a column with a missing cell, local only). A row filter or worksheet query condition is the exception for ordered comparisons: there a comparison with a missing operand is false, as in Origin's `wxt` (T687, workbook-model Column > Filter; `Host::query_comparisons`). A fitting function is the exception for `0^0`: Origin compiles fitting functions, and there `0^0` is 1 (`nlf_Weibull3(x, 0, 0, 1, 1, 1)` is `exp(-x)`, measured 2026-12-12), so a fit formula is evaluated with `0^0 = 1` (`Host::fitting_power`); everything else above applies to fits too.
- Comparison `==` and `!=` treat missing as an ordinary value that equals itself, so `col(A)==1/0 ? mean(col(A)) : col(A)` fills gaps with the mean (an example shipped with Origin). Ordered comparisons (`<` and the rest), and `==`/`!=` against a number, read a missing operand as the number Origin stores for it, -1.23456789e-300 (measured, T685: with a missing cell `col(A)<0`, `col(A)<2` and `col(A)>-5` are 1, `col(A)>=0` and `col(A)>0` are 0, `col(A)==-1.23456789e-300` is 1), so `col(A)<0 ? a : b` takes `a` on a gap. `&&`, `||` and the condition of `?:` treat missing as false (measured: `col(A)&&1`, `col(A)||0` are 0 and `col(A)?5:7` is 7 on a gap). `!` treats missing as false too; in Origin 2016 `!` gave a missing cell for every input in a column formula (`!col(A)`, `!0`, `!(col(A)>0)`), which Argos does not copy.
- Origin 2016 also turned finite results from about 1.65e307 up into missing cells (1.6e307 kept, 1.7e307 missing), flushed values below about 1e-306 to 0 and read the literal `1e308` as 0 (T685); Argos keeps such numbers as they are.
- Reading a cell the host does not have (a row past the end of a shorter column) gives missing.
- A statistic over no values: `sum` and `count` give 0, the others missing.
- Real errors are only: syntax errors, an unknown function, a wrong number of arguments, a row range outside a statistic, and (when evaluating against a host) an unknown variable or an unknown column. Each message names the problem and ends with `at position N`, the zero-based byte offset in the formula text; `ExprError::position()` returns the same number and `ExprError::message()` gives the text without that ending. The place is named once only: an unclosed parenthesis says where it was opened as "opened at offset N" and ends with the position where `)` was expected. Nesting beyond 64 levels of parentheses, signs or `?:`, or a flat chain longer than about 1000 operators, is rejected with an error instead of risking a stack overflow. No input makes the parser or evaluator panic.

## 6. Differences from Origin's LabTalk

- Only a single expression, with Before Formula Scripts limited to `name = expression` statements (T307, below); no other assignments, session string variables, graph/dataset `%()` substitution, generated expression text or user-defined functions. The supported string-expression and static worksheet-cell substitution subsets are described above.
- No spreadsheet cell notation (`A1`, bare cross-sheet `Sheet!A`), range-variable declarations, or `x`/`y` as built-in column shorthands (a host may supply `x` as a variable). Explicit cross-sheet `col()` references are described above. The `[a:b]` range is accepted only inside statistics. Parameter-row ordering and the supported parameter-name syntax are described above.
- Bare column names, measured in Origin 2016 (T338, 2026-11-21, `re-workspace/scratch/formula-shorthand/`:
  `csetvalue col:=col(C) formula:="..."` with A = 1..4, B = 10..40, A's long name `Long`): `A*2`,
  `A+B`, `B-A`, `a*2`, `Long*2`, `A1`, `A[2]`, `A$` and `i*A` all fill the column with missing values
  (an unknown name is an undefined LabTalk variable, not a column), `x*2` and `y*2` give 0 (`x` and `y`
  are LabTalk system variables, 0 unless set), and only `col(A)*2` reads the column. So Origin 2016 has
  no bare-name, `A1` or `x`/`y` column shorthand either. Argos refuses such a formula instead of writing
  missing values; when the unknown name is a column's short name (any case) the message says
  "to read column A, write col(A)" (`Host::names_column`).
- A single `=` is not a comparison here; use `==`.
- `e` is the constant 2.718...; a parameter literally named `e` in a fit function cannot be used (rename it).
- `i` is read-only and always the 1-based row number of the output row.
- `j` exists only where the host supplies the column position (a worksheet column formula); it is the position in the sheet, not the position within a multi-column selection **[choice, not measured]**. See section 7.
- Names of variables are case-sensitive, except `i` and `j`, which may be written `I` and `J`; function names, `col`,
  `wcol`, `pi` and `e` are not (measured in Origin 2016, T736, `tools/origin-ref/formula-case-suite1.lines.txt`: with
  A = 1, 2, 3, `I*10` gave 10, 20, 30, `J` on column C 3, `SIN(col(A))`, `COL(A)*2`, `PI`, `pi` and `Col(a)+1` worked;
  Argos refused `I` and `J` before T736). A column short name is matched in any case, as before.
- Unknown names are errors at evaluation time, not silently zero.

### 6.1 Before Formula Scripts (T307, Argos's subset of Origin's LabTalk box)

Set Column Values' Before Formula Scripts box takes statements `name = expression`, one per line or
separated by `;`; a leading `double`, `int`, `const` or `range` is ignored and a line starting with `//` is
a comment. A statement `gamfit(data, a, b)` or `wblfit(data, a, b)` sets the two names a and b to the two outputs of the
fit (T834; `data` is one column expression, and a and b must differ; a `;`, comma or bracket inside a quoted name does not count); a declaration such as `double a, b;` with no `=` is ignored. Every use of a name in the formula, and in later statements, stands for its expression, as if
it had been typed in place (`Expr::parse_with_script`): `double m = mean(col(B));` with the formula
`col(A) - m` gives `col(A) - (mean(col(B)))`, so the column's sources, Auto/Manual recalculation and the
cycle check see the columns the script reads. A name defined twice takes its last definition. Anything
else (LabTalk commands, loops, string variables, `if`) is refused with a message naming the line. The
script is kept with the formula (`Column::before_formula`, saved in `.argos`) and runs whenever the
formula runs; setting the formula without a script drops it. The `.opj` written here does not hold the
script; the save names such columns. Origin's own script language is far wider; this is not measured.

Two statements of the box are the fits of section 3.2 (T834): `gamfit(vX, a, b);` and `wblfit(vX, a, b);` name
two outputs, `a` and `b`, which the formula then uses (the data may be any calculation over columns, and may use
names defined earlier in the script). `a` and `b` must be two different names. A line `double a, b;` (a
declaration without `=`) is ignored. A `gamfit` or `wblfit` in a formula, outside the box, is refused with a
message saying so. Example: `gamfit(col(A), a, b);` with the formula `a*b` gives the mean of A.

## 7. Set Multiple Columns Values (T53)

Origin's Set Multiple Columns Values (Column menu, Ctrl+Shift+Q) opens the Set Values window for the selected columns at once: one formula, `i` the row and `j` the column. Measured on Windows on 2026-11-15 (7.1); what is still marked **[choice]** is Argos's and not Origin's, or not measured. Originally everything marked **[choice]** was Argos's guess from Origin's public documentation and must be checked on Windows.

Core API (`argos-core`, `crates/core/src/formula.rs`):

- `Project::set_columns_values_with(&[ColumnId], formula, rows, mode)` sets the same formula on each column as `set_column_values_with` would, from left to right in sheet order whatever the order of the slice; `Document::set_columns_values(...)` does it as one undo step ("Set multiple columns values"). The columns must be on one sheet. Any failure (unknown column, cycle, text outside the rows) undoes the whole call and names the column when the error comes from the formula.
- Each column keeps the formula text exactly as typed, `j` included, and recalculates with its own `j`. **[choice]** Origin keeps the literal text too, but only on the first column of the range (7.1).
- Recalculate (None, Manual, Auto) and the row range apply to every column. For Auto and Manual the dependencies are resolved per column, so `wcol(j-1)` over B to E is a chain B reads A, C reads B, and so on, calculated in dependency order, and a change in A reaches all of them. A loop (`wcol(j+1)+wcol(j-1)` over B and C) is refused with the chain named; a column that reads itself runs once. A reorder or insertion of columns changes `j`, so recalculating columns re-resolve their reads (the same trigger as a renamed column).
- `j` is the position in the sheet, so selecting only column D gives `j = 4`, as in Origin (7.1).

To measure on Windows with `tools/origin-ref`:

1. The window title, and whether the column navigation buttons are shown or hidden.
2. Whether `j` is the sheet position or the position in the selection (select C and E and set `j`).
3. What each column's stored formula (the F(x) label row) shows afterwards: the literal text with `j`, or `j` substituted.
4. How Auto recalculation treats a `wcol(j-1)` chain, and a selection that makes a loop.
5. Whether a selection that includes a locked, text or non-numeric column is refused or silently skipped.
6. `col(j)`, `wcol(j)` and `col(J)` on a sheet with a column named J and on one without, and whether `wcol(j+k)` outside the sheet is an error or missing values. (Measured T734, `tools/origin-ref/formula-j-suite1.lines.txt`, raw output `re-workspace/scratch/t734/j1.out.txt`: with columns A to J, J = 100, 200, 300, `csetvalue` of `col(j)` on B gave 100, 200, 300 (the column called J), `col(J)+1` on E 101, 201, 301, `j` on F 6, and `wcol(j)+0` on D nothing (D itself, empty); on a sheet of four columns without J, `col(j)` on B and `col(j+0)` on D read their own empty columns. Argos now takes `wcol(j)` as the position; `col(j)` stays name first. T735 (`tools/origin-ref/formula-j-suite2.lines.txt`, raw output `re-workspace/scratch/t734/j2.out.txt`): a column whose long name is `j` (D = 40, 50, 60) is what `col(j)` reads (B = 40, 50, 60; `col(j)*2` 80, 100, 120), and `wcol(j)*2` on a filled B doubled B (10, 12, 14); Argos does the same.)
7. Whether one undo step reverts every column (Argos: yes).

### 7.1 Measured in Origin 2016 (2026-11-15)

Run with `tools/origin-ref` (`re-workspace/scratch/t53`, local only): `csetvalue` from LabTalk for one
column at a time, and the window itself opened with Ctrl+Shift+Q after dragging across the column heads
(the watcher's `G:` drag), a formula typed and OK pressed. A selection made from a script
(`wks.colSel`, `worksheet -s`) is not taken by the window: Origin answers "The current selection will be
ignored. The column will be added to the end of the worksheet."

- **Window**: titled "Set Values - Multiple Columns"; menus Formula, wcol(1), Col(A), Function,
  Variables, Options; `Row ( i ): From <auto> To <auto>`; a second row `Col ( j ): From 3 To 5` (the
  selected columns C to E as **sheet positions**, editable); the formula label `wcol(j) = `; the four
  column buttons shown but greyed; Recalculate Manual by default; OK, Cancel, Apply (greyed) and the
  Before Formula Scripts box. Argos copies the title, the `Col (j)` row (editing it sets the columns at
  those positions; left as opened it sets exactly the selected columns), the label and the greyed
  buttons.
- **`j` is the sheet position**, also for a single column: `csetvalue` of `j` on column E gives 5, of
  `j*100+i` on D gives 402 in row 2. As Argos.
- **Order**: `wcol(j-1)*2+j` over C to E (B = 10 to 50) gives C = 23, D = 50, E = 105 in row 1: the
  columns are computed left to right, each reading the new values of the one before. As Argos.
- **Stored formula**: Origin keeps the formula **once, on the first column** of the range (C reads back
  `wcol(j-1)*2+j`, D and E read back empty), and the F(x)= cell is drawn across C to E; C gets the
  recalculation lock of the formula and D and E another one. **Not copied** [choice]: Argos keeps the
  literal text on every column, so each column shows and recalculates its own copy (same values; a
  column moved out of the range keeps its formula).
- **Outside the sheet**: `wcol(j+1)+1` over E and F (no column G) writes no values in either column and
  puts two messages in the Messages Log; the formula is kept on E. Argos refuses the call and changes
  nothing.
- Not measured: a selection that is not side by side (only a drag selection could be made), locked or
  text columns in the range, a column named J, undo.
