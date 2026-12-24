# T776: Time series after Origin's Time Series Analysis app

**Status:** done 2026-12-24.
**Size:** L.
**Spec:** `docs/spec/statistics.md`, sections 40, 42, 56 and 57.

## Goal

Seasonal decomposition and exponential smoothing give the numbers of Origin's Time Series Analysis app, and the two
tools that were missing, Trend Analysis and Moving Average Smoothing, exist.

## Origin facts

The app came with Origin 2024b (Pro). It is not part of Origin 2016, so nothing here was measured. The facts are from
OriginLab's published pages of the app: "Algorithm" of Decomposition, Trend Analysis, Moving Average, Single
Exponential Smoothing, Double Exponential Smoothing and Winters' Method, and the tutorials that print results.

- Decomposition: medians per season, then a straight line through the seasonally adjusted data. Argos had the classical
  method, with means per season and the moving average as the trend.
- The seasonal index of Winters' method is updated from the new level. Argos used the level before the value.
- The first states come from a chosen number of points. The constants can come from the optimal ARIMA model.
- The page of the decomposition prints the residual as fit minus data. The tutorial and its pictures show data minus
  fit. Argos uses data minus fit.

## What it does now

- The five time series tools and the two new ones are together in Statistics > Time Series Analysis.
- Seasonal Decomposition: Origin's method is the default. It has the coefficients with their errors, t and probability,
  MAPE, MAD and MSD, "Seasonal only", forecasts, and the detrended and seasonally adjusted data. The three graphs are the
  fit, four panels of the parts, and two panels of bars by season. The classical method and STL are options.
- Exponential Smoothing: MAPE, MAD and MSD, a Smoothed column, the first states by regression (all points or a chosen
  number) or from detrended data, and the constants of the optimal ARIMA model. The multiplicative season now has limits.
- Trend Analysis: linear, quadratic, exponential growth and logistic, with forecasts and the three measures.
- Moving Average Smoothing: length, centre, forecasts with limits and the three measures.
- Command line: `argos analyze trend-analysis`, `moving-average`, and new options of `decompose` and `forecast`.

Two defaults changed. `decompose` gives Origin's method; `--method classical` gives the old numbers. A Holt-Winters
forecast updates the season from the new level; `--season-level old` gives the old form. For the airline passengers with
fitted constants the additive forecasts change by 1 to 2 % (453.5 instead of 446.9 for the first): the fitted gamma stops
at its limit of 1, and the RMSE is 12.44 instead of 12.03. The multiplicative ones change by less than 0.1 %.

## How it was checked

- `crates/calc/tests/origin_published_tsa.rs`: the numbers printed in the tutorials, from three public series.
  Reproduced: the decomposition (coefficients and measures), exponential growth, the moving average, simple smoothing (14
  digits) and the ARIMA constants of double smoothing (to 1e-4).
- `crates/calc/tests/timeseries_reference.rs`: every option against numpy, scipy and statsmodels
  (`tools/timeseries-ref.py`), other units and offsets, exact data, refusals.
- The older reference tests of both tools pass unchanged, for the forms they were written for.
- Tests of the sheets and graphs in `crates/core/src/analysis/`, of the command line in `crates/cli/tests/analyze.rs`, and
  of the windows in `crates/app/src/app/ui_tests/time_series.rs`.

## Left

- Not reproduced: MAPE, MAD and MSD printed for double exponential smoothing. The printed MSD is below the smallest that
  these recursions can reach from any first states, so the first fits must be formed in another way.
- Not reproduced: the measures printed for the multiplicative Winters example. The closest variants differ by 1e-3 or
  more.
- Not built: the box charts by season of the detrended data and of the residuals.
- Not built: recalculating a result when its data change, as for the other tools here.

Not measured in Origin:

- Whether "Centre" changes the fits and measures of the moving average.
- How many first points the app takes at the start.
- The standard error of the mean with "Seasonal only".
- The limits of simple smoothing. The tutorial's picture shows much narrower ones than the published formula gives. Argos
  follows the formula.
- The formula of the percent variation by season. It was read from the picture.
