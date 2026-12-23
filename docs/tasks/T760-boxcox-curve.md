# T760: The fitted curve of Process Capability is the exact density

**Status:** done 2026-12-22.
**Size:** S.

## Goal

[T748](T748-independent-maths-check.md) left one point open: the curve that Process Capability draws over the histogram
for a Box-Cox model with lambda of -3 or below and values far from 1.

## Origin facts

None. Process capability was never measured in Origin (`docs/spec/statistics.md`, section 36). The reference is mpmath.

## What was wrong

- The curve was a central difference of the distribution function with the mean and deviation of `(x^lambda - 1) /
  lambda`. For lambda -3 and values near 50000 every transformed value is 0.3333333333333, with a deviation near 1e-16:
  the curve was noise, zeros or missing. A fitted lambda of -5 is common, because a sample with little spread and a tail
  to the right ends at that limit of the search.
- For every model the central difference was off by about 1e-6 of the density, and at X = 0 it was not the density.
- The expected parts per million above the upper limit of the lognormal and Weibull models were `1 - F`: 0 or a few digits
  for a very small tail.

## What it does now

- The curve is `n w f(x)` with the analytic density of every model (`fitted_density` in
  `crates/calc/src/capability.rs`). Box-Cox works on the values over their geometric mean, where the indices are computed
  too. `ln(x / g)` keeps its digits near `g`, so data that differ by 1e-6 of their size are right too.
- Where the density is infinite at X = 0 (Weibull shape or Box-Cox lambda between 0 and 1), that cell is empty. The old
  curve had a number there that depended on the bin width.
- The upper tails are computed directly.
- The mean, the deviations, lambda, the indices and the intervals are the same.

## How it was checked

- `crates/calc/tests/capability_density_reference.rs`: every model against mpmath with 400 digits
  (`tools/capability-density-ref.py`), Box-Cox with lambda from -20 to 20, values near 1e-12, 1e-6, 1, 50000 and 1e12.
- `crates/core/src/analysis/capability.rs`: the curve on the sheet is the same in every unit and has the area of the
  histogram; the empty cell at 0.
- A random comparison with mpmath (not kept): 5300 data sets of 2 to 200 values, units from 1e-12 to 1e12, spreads
  from 1e-6 of the size to several times it, missing values, 215000 points of the curve. Largest error where the
  density is above 1e-9 of its peak: Box-Cox 8e-13, normal and Weibull 1.4e-13, Johnson 2.5e-9 (next to the end of its
  range, or for a spread near 1e-6 of the size), lognormal 4e-9 (spreads below 1e-4 of the size; 2e-10 otherwise).
- A second one: 2100 data sets with subgroups of 1 to 5, the indices, the tails and the Weibull shape from the data: 1e-10,
  except the within values (2e-7, the six decimals of the d2 table).
- Against the code before, for spreads of 1e-4 of the size or more, every number of the table is the same to 1e-9, except
  the small upper tails of the lognormal and Weibull models. For smaller spreads the Box-Cox tails were off by up to 7e-9.

## What is left

- The curve has 201 points between the limits (or the data) and one bin more on each side. With a limit very far from the
  data, the peak lies between a few points and looks like a triangle. The points themselves are right.
- The lognormal curve uses the log mean as a number near `ln x`. For values that differ by less than about 1e-4 of their
  size it is right to about 1e-8 only. Johnson the same for such values, and within a few units in the last place of the
  end of its range.
- The search for lambda still ends at -5 and 5.
