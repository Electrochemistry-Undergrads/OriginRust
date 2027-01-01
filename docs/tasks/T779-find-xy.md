# T779: Find X from Y and Find Y from X (standard curves)

**Status:** done 2026-12-23; the Quick Fit and Quick Sigmoidal Fit gadgets' Find X/Y... (window of the two tables, sheets of the gadget's range fit) 2027-01-01.
**Size:** M.

## Goal

The Fit window listed Origin's page Find X/Y, but it was empty. This is the everyday step after a calibration curve: read
the concentration for a measured signal, with its limits.

## Origin facts

From OriginLab's published pages, not measured. The rules, the names and the pages are in
[docs/spec/fitting-find-xy.md](../spec/fitting-find-xy.md).

## What it does now

- The page Find X/Y of every curve fit has Find X from Y and Find Y from X, each with Calculate 95% Confidence Interval.
  Find X from Y also has Number of X Columns.
- Each tick makes a sheet (`FitLinearFindXfromY1`, `FitNLFindYfromX1`, ...). Values typed into its first column are answered
  at once, also after saving and opening the project again.
- A straight line uses Origin's two published formulas for the limits of X. Weighted lines and lines with a fixed
  parameter get missing limits. Polynomials and nonlinear fits take the limits from the confidence band.
- `argos fit --find-x --find-y --find-x-columns --find-ci`; MCP `fit` with `find_x`, `find_y`, `find_x_columns`, `find_limits`.
- Works for several columns and for global fits: each dataset gets its own sheets.

## How it was checked

- `crates/fit/src/find_xy.rs`: peaks up to their top, the top and the bottom themselves, narrow peaks, small and shifted
  values, six decades of X, flat stretches, poles and steps.
- `crates/core/tests/it/find_xy.rs`: line, parabola and decay against numpy, statsmodels and scipy; weights and fixed
  parameters; typing, undo and saving; no degrees of freedom; constant data; a global fit.
- Tests of the command line, of MCP and of the window (`ui_tests/fit_find_xy.rs`).
- A GaussAmp fit of a made-up peak with `--find-x 1.7,0.9,3.1 --find-x-columns 2 --find-ci`: both solutions and their limits
  agree with scipy in every printed digit. The window page and the sheet were looked at in a picture.

## Left

- Beyond the data the published formula for a straight line is the one of the X intercept. Its limits are narrower than
  those within the range and do not depend on the Y value. Argos follows it and says so. One value read in Origin would
  settle it: a line, a Y above the data, 95 % limits.
- Order and names of several solutions, and the limits near the top of a peak, are Argos's own.
- Find Z from XY after a surface fit. Apparent Fit.
