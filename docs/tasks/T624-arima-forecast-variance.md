# T624: ARIMA forecast standard errors from the state (exact maximum likelihood)

**Status:** done 2026-12-01 (Claude Windows "claude:3", statistics 43). ARIMA Forecast with Method "Exact maximum
likelihood" takes its forecast standard errors and bands from the Kalman filter's predicted state covariance: the
differenced series' forecast errors get their exact covariances, and the level's error sums them with the weights of
`1 / ((1 - B)^d (1 - B^s)^D)`. Once the filter has settled this equals the psi-weight bands that conditional sum of
squares keeps; on short series or near a unit MA root the bands are wider, as statsmodels' `get_forecast`. Not
measured in Origin.
**Size:** S. **Spec:** statistics 43 "Exact maximum likelihood". **Source:** T495 Left.

## Left

- The integrated part in the state (statsmodels' diffuse start) for the likelihood; stationarity and invertibility
  constraints on CSS fits.

## Tests

- `crates/calc/src/arima.rs`: `forecast_errors_come_from_the_state` (ARMA(2,1) with a mean, IMA(1,1), ARIMA(2,1,2),
  (1,0,0)(0,1,1)4, and two short series near a unit MA root, against `tools/arima-forecast-ref.py`, to 1e-8).
