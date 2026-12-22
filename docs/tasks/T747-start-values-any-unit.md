# T747: Automatic starting values for any unit and offset

**Status:** open (found in [T746](T746-independent-maths-check.md)).
**Size:** M.

## Goal

A fit from the automatic starting values should reach the same curve when X or Y is shifted or given in another unit. From
starting values near the truth it does.

## What fails

Checked with 31 library functions, X offsets up to 1.7e9, units from 1e-12 to 1e12 and a Y offset of 1e6:

| Function | Fails from the automatic start |
| --- | --- |
| GaussMod, Weibull3 | X offset of 1000 and above, X unit 1e-9 or 1e9, large Y |
| Chapman, Belehradek, ExpLinear, Log3P1 | several other units |
| Sine | X offset 1e6 |
| DoseResp, Power1 | X unit 1e9; X offset 1000 ("not defined at the starting parameters") |

Most of them warn (singular matrix, dependent parameters, R-Square below 0). Log3P1 with Y near 1e13 returns its starting
values after one step without a warning, and Power1 at 1.7e9 ends as a flat line without one.

## Idea

Derive the starting values on X and Y scaled to their range, then turn them back. Origin's own starting values were
measured for several functions (fitting.md): those must stay as they are at ordinary scales.

## Done when

The functions above reach the shifted or scaled minimum in a test, and the Origin comparisons still pass.
