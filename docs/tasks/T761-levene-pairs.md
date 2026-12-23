# T761: Levene's test with two values per cell

**Status:** done 2026-12-22 (cloud session, no Origin). Left: what Origin prints for F and p there.
**Size:** S. **Spec:** `docs/spec/statistics.md` sections 25 and 26.

## Goal

A quotient of two sums of squares that are 0 in exact arithmetic never gives an F or a p from rounding, and a real spread
is never taken for rounding.

## Origin facts

The measured three-way run has two numbers per cell: DF 11 and 12, SS 1.04913, MS 0.09538
(`crates/calc/tests/origin_t81.rs`). Its error SS, F and p were not recorded, so the empty cells are Argos's choice.

## What was wrong

- **Levene.** The two absolute deviations of a pair are equal, so the error SS is 0. It was taken as total minus model and
  compared with `1E-20` times the squared deviations. The rounding of a deviation follows the level of the data and the
  number of cells, so about half of the designs printed F near 1E16 or more with p = 0. The other half had the right note, but
  `inf` and `0` on the sheet.
- **Two-way and three-way ANOVA.** The same limit, taken from the squared numbers, called a real spread an exact fit:
  1E10 with a spread of 0.1 gave SS 0, no F, and every pair "significant" with p = 0.
- **Repeated measures.** No limit at all: equal numbers at every level gave F and p at random (p below 1E-40 for 200
  subjects near 1E6). Two levels that agree in every subject gave multivariate tests from a singular matrix.
- **One-way ANOVA.** The model SS came from group means at the full level of the data: near 1E12 with a spread of 100 it
  kept five digits.
- **Means comparisons** without error: means that differ in the last digit had p = 0.

## What it does now

- `util::centred` takes the mean off twice, so the rounding follows the spread; `util::rounding_ss` is the largest sum of
  squares that rounding leaves, from the level and the spread.
- Levene adds up the error within the cells. F and p are empty exactly when every cell adds 0.
- The four ANOVAs use the same limit. Least squares takes a second pass over the residual.
- No multivariate tests with a singular covariance (the limit of Mauchly's test).

There is no other test of equal variances with this fault: the F test of two variances takes each variance from its own
sample. Bartlett, Hartley and Brown-Forsythe do not exist in Argos.

## How checked

- Random designs against exact fractions of the stored numbers and numpy least squares, in units from 1E-12 to 1E12 and
  on levels up to 1E12, with pairs, single numbers, constant and two-valued cells, missing values: more than 6,000
  for each of the four ANOVAs. Ordinary data give the numbers of the old build to 1E-9 (repeated measures 1E-7).
- Cells of 4,000 numbers, 1-digit noise, single-precision data, 30 x 30 designs, 3,000 subjects.
- Tests: `independent_tests_anova.rs` (T761) and the sheet and note in `analysis/anova3.rs`.
- The sheet and the notes of `argos analyze anova3 --levene` and `rmanova`, before and after, and against scipy.

## Left

- A spread of two units in the last place counts as rounding.
- Values that should be equal but come from a longer calculation may differ by more than that; then the numbers as stored
  decide.
- Origin's output for the undefined case: not measured.
- The F tables of the western blot fold changes (`western.rs`) and of the k-means clusters (`kmeans.rs`) have no rounding
  limit. Their error is summed within the groups; read, not tried out.
