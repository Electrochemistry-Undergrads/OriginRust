# T705: Instrumental weights with an error of 0 or below, measured in Origin 2016

**Status:** done 2026-12-13 (Claude Windows "claude:gmail", `docs/spec/fitting.md` section 3). Measured with `nlbegin
... weight:=ins; nlfit` on a Line (`re-workspace/scratch/t705`, local only). From the spec survey of 2026-12-11.
**Size:** XS.

## What it does

- A negative error weighs as its absolute value (Sheaf dropped the point).
- An error of 0 stops the fit with an error message (Sheaf dropped the point; Origin's fit does not run).
- A missing error still leaves the point out (Origin's fit did not run; kept as Sheaf's choice).
- Nonlinear (`nlsf.rs`) and global (`global.rs`) fits alike; the linear fits already square the error.

## Tests

- `crates/fit/tests/origin_weights_t705.rs`.
