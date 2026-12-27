# T776: Time series after Origin's Time Series Analysis app

**Status:** done 2026-12-24.
**Size:** L.
**Spec:** `docs/spec/statistics.md`, sections 40, 42, 57 and 58.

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
- The first states come from a chosen number of points; the window of simple smoothing opens with 6. The constants can come
  from the optimal ARIMA model.
- The page of the decomposition prints the residual as fit minus data. The tutorial and its pictures show data minus
  fit. Argos uses data minus fit.

## What it does now

- The five time series tools and the two new ones are together in Statistics > Time Series Analysis.
- Seasonal Decomposition: Origin's method is the default. It has the coefficients with their errors, t and probability,
  MAPE, MAD and MSD, "Seasonal only", forecasts, and the detrended and seasonally adjusted data. The three graphs are the
  fit, four panels of the parts, and two panels of bars by season. The classical method and STL are options.
- Exponential Smoothing: MAPE, MAD and MSD, a Smoothed column, the first states by regression (all points or a chosen
  number) or from detrended data, and the constants of the optimal ARIMA model (unconditional least squares for simple
  smoothing, exact likelihood for Holt's). The multiplicative season now has limits.
- Trend Analysis: linear, quadratic, exponential growth and logistic, with forecasts and the three measures.
- Moving Average Smoothing: length, centre, forecasts with limits and the three measures.
- Command line: `argos analyze trend-analysis`, `moving-average`, and new options of `decompose` and `forecast`.
- An exact fit of Trend Analysis or of the decomposition's line shows t "inf" and Prob 0, as the linear fits do, and its
  note says why (standard errors of 0).
- The logistic trend leaves `B1` empty, and says why, where it is beyond the range of numbers. A long series of 100 000
  values with a fast turn takes about a minute in a debug build.
- A logistic curve that only fits as a step between two neighbouring values is not taken; the best curve with a rate the
  data fix is shown instead, or the series is refused.
- All tools of this menu refuse more than 100 000 forecasts. Before, an absurd number ended the program.

Two defaults changed. `decompose` gives Origin's method; `--method classical` gives the old numbers. A Holt-Winters
forecast updates the season from the new level; `--season-level old` gives the old form. For the airline passengers with
fitted constants the additive forecasts change by 1 to 2 % (453.5 instead of 446.9 for the first): the fitted gamma stops
at its limit of 1, and the RMSE is 12.44 instead of 12.03. The multiplicative ones change by less than 0.1 %.

## How it was checked

- `crates/calc/tests/it/origin_published_tsa.rs`: the numbers printed in the tutorials, from three public series.
  Reproduced: the decomposition (coefficients and measures), exponential growth, the moving average, simple smoothing (14
  digits) and nearly the ARIMA constants of double smoothing (0.68122 and 0; printed 0.68127 and 3.3e-4).
- `crates/calc/tests/it/timeseries_reference.rs`: every option against numpy, scipy and statsmodels
  (`tools/timeseries-ref.py`), other units and offsets, exact data, refusals.
- The older reference tests of both tools pass unchanged, for the forms they were written for.
- The logistic search was compared with a multi-start scipy `least_squares` on 246 noisy series of 300 to 5000 values
  with lower levels of 0.05 to 0.2 and turns away from the middle: none worse. Of 273 noisy series of 7 to 59 values, 9
  were worse (by up to 15 %) or refused where scipy gave a curve; 4 of those curves are steps or nearly straight.
- A step from 0.2 to 1.2, its mirror image and a noisy one match scipy (`timeseries_reference.rs`). The search once cut
  the exponent at 300 and so fitted a curve with a second level.
- Exact seasonal data give indices and residuals of exactly 0 where they are 0.
- Tests of the sheets and graphs in `crates/core/src/analysis/`, of the command line in `crates/cli/tests/it/analyze.rs`, and
  of the windows in `crates/app/src/app/ui_tests/time_series.rs`.

## Left

- Not reproduced to the last digits: the ARIMA constant that the window of simple smoothing shows for the Nile, 0.245910.
  Argos gives 0.245728, the true least squares (checked with numpy). A Gauss-Newton search from 0.1 on the backcast residuals passes 0.245910039
  at its 16th step, so Origin's search probably ends early. The exact likelihood gives 0.267057.
- Not reproduced: MAPE, MAD and MSD printed for double exponential smoothing. The printed MSD is below the smallest that
  these recursions can reach from any first states, so the first fits must be formed in another way.
- Not reproduced: the measures printed for the multiplicative Winters example. The closest variants differ by 1e-3 or
  more.
- Not built: the box charts by season of the detrended data and of the residuals.
- Not built: recalculating a result when its data change, as for the other tools here.

Different on purpose: the limits of simple smoothing. The tutorial's picture shows limits about 25 to 29 units beside the
forecasts; Argos gives 285 to 350. The picture agrees with the published formula when the root of the mean squared
deviation is put where the mean squared deviation belongs. Argos uses the mean squared deviation.

Not measured in Origin:

- Whether "Centre" changes the fits and measures of the moving average.
- How many first points the window of double smoothing opens with.
- Which criterion the app uses for its optimal ARIMA models. The printed constants fit least squares for simple smoothing and
  the exact likelihood for double smoothing.
- The standard error of the mean with "Seasonal only".
- The formula of the percent variation by season. It was read from the picture.
