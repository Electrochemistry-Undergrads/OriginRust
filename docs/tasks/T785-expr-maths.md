# T785: Maths functions after Origin's definitions, and the missing ones

**Status:** done 2026-12-23.
**Size:** L.

## Goal

Several functions of the formula language gave other numbers than OriginLab's function reference says, and about forty
functions of the reference were missing. A column formula of an Origin project must give what it gives in Origin.

## Origin facts

The pages are `https://docs.originlab.com/labtalk/ref/<name>-func/`, one per function, and the list
`https://docs.originlab.com/labtalk/guide/lt-supported-functions/`. Nothing was measured in Origin for this task.

- `mod(n, m)` and `mod2(n, m)` take whole numbers; `rmod(x, y)` and `rmod2(x, y)` real ones. The names with 2 round the
  quotient down (Excel's MOD), the others cut it toward zero. `rmod(-4.5, 2)` is -0.5, `rmod2(-4.5, 2)` is 1.5.
- `ceil(x, sig)` and `floor(x, sig)` go to a multiple of `sig`, with a rule for every combination of signs.
- `round(x, n)` works as Excel's ROUND, halves away from zero (`@RNA = 1`, the default).
- Printed numbers: `convert(2011, "yr", "day")` 734517.75, `convert(10, "kJ", "EeV")` 62415.097523028,
  `convert(273, "K", "F")` 31.73, `base(5035996273705, 10, 16)` 0000002147483647, `dec2bin(-1)` 1111111111,
  `haversinedistance(120, 30, 0, -60, 5000)` 11388.7402734106, and one or more for most other functions.
- The two printed values of `expm1` are the digits of a plain `exp(x) - 1`. Argos is more accurate there, in the 14th digit.

What was measured in Origin before stays as it was: `fact(1.5)` is 1, `sum(col)` is the running sum, `count(col)` counts
missing cells, and so on.

## What it does now

- `mod`, `rmod`, `round`, `ceil` and `floor` follow the pages. `round`, `prec`, `ceil` and `floor` decide on the shortest
  decimal text of a number, so `round(1.005, 2)` is 1.01 and `ceil(1.1, 0.1)` is 1.1 (`crates/expr/src/decimal.rs`).
- New in `crates/expr/src/math_ext.rs`: `mod2`, `rmod2`, `prec`, `frac`, `factdouble`, `combine`, `combina`, `permut`,
  `permutationa`, `gcd`, `expm1`, `ln1p`, `product`, `cot`, `csc`, `secant`, `acot`, `acsc`, `asec`, `coth`, `csch`, `sech`,
  `acoth`, `acsch`, `asech`, `angle`, `angleint1`, `angleint2`, `distance3d`, `haversinedistance`, `bitand`, `bitor`, `bitxor`,
  `bitlshift`, `bitrshift`, `xor`.
- New in `crates/expr/src/convert.rs`: `base`, `decimal`, `bin2dec`, `dec2bin`, `dec2hex`, `hex2dec` (`hex`), and `convert`
  with all units of its page.
- They work wherever a formula does: Set Column Values, cell formulas, row filters, conditional formats, function graphs,
  matrices, user fitting functions, the command line and MCP. The Function menu and Search Functions of Set Values list
  them, with a new group Conversion. A long group of that menu scrolls (looked at in the running window).
- A spreadsheet's MOD is read as `rmod2`, from an Excel file and in a pasted formula.
- A project file from before this task, also the companion of an `.opj`, opens with `rmod` for its `mod` and `rmod2` for its
  `rmod`, so it keeps its results (`crates/core/src/formula_upgrade.rs`, the key `functions` in `manifest.json`).

The rules and every choice of Argos's own are in `docs/spec/expression-language.md`, section 3.1.

## How it was checked

- `crates/expr/tests/it/maths_functions.rs`: the numbers printed on the pages, and the edges.
- `crates/expr/tests/it/maths_reference.rs`: 934 formulas against `tools/expr-maths-ref.py` (Python's `decimal`, exact
  integers and fractions, mpmath with 60 digits). A run with 17906 formulas, not kept: rounding, remainders, bits and
  number systems are the same double; the rest is within 3e-16 of its size, `factdouble`, `permut` and
  `haversinedistance` 1e-15, `combine` and `combina` 2e-15.
- 6000 more formulas of `convert`, not kept: every metric prefix before lengths, areas, energies and bits against Python's
  fractions, within 4.1e-16.
- Tests of an old project file, the Excel import, a CLI filter, MCP, and the Function menu and search in the window.

## Not measured

- How `mod` turns a fraction into a whole number (cut here), and what `round` does one unit in the last place from a half.
- The result for wrong arguments where the page says nothing.
- `angleint2` with the direction 0 when the lines are more than a right angle apart, and which line is taken first (the
  order here gives both printed numbers).
- The constants of the units except `eV`, and which units take a prefix.
- `hex2dec("FFFFFFFF")`: 4294967295 here; the page calls the result an `int`.

## What is left

- Origin's setting for degrees or gradians in trigonometric functions, and `@RNA` other than 1.
- An `.opj` that an older Argos saved without a companion does not say who wrote it. Its `mod` and `rmod` take Origin's
  meaning when they are next calculated.
- User fitting functions with `mod` or `rmod` are not renamed.
