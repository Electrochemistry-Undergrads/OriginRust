# T782: 2D kernel density: Origin's bandwidths, contour or image, lowest-density points

**Status:** done 2026-12-23.
**Size:** M. **Follows:** [T116](T116-kernel-density-2d.md), [T289](T289-kde2d-measure.md). **Spec:** graphing 38.

## Goal

T289 measured two density matrices in Origin 2016 and left open: the rule of the default Bivariate bandwidths, the contour
drawing, the default of showing no points, and the settings in the window.

## Origin facts

- Measured (T289): the two 32 x 32 matrices of 20 points in `crates/calc/tests/fixtures/kde2d_origin.rs`.
- Published: OriginLab's "2D Kernel Density" (`origin-help/create-2d-kernel-density`) with a picture of a plot and one of the
  dialog, and "plot_kde2" (`x-function/ref/plot_kde2`) with the defaults: 32 grid points, 0 points shown, Contour, Exact.

## What it does now

- **Bandwidths.** The Bivariate rule gives Origin's bandwidths to 13 digits and its matrix to 1e-12 of the peak (before: 2.4 %
  off, the matrix 1.3 %). It is the diffusion estimator of Botev, Grotowski and Kroese on the counts of the 32 x 32 grid, with
  a search that stops before it has converged. Spec 38 has the steps.
- **Settings.** The menu item opens a window with every field of the published dialog. Plot Details has them on a Density tab,
  the command line as `--kde-...` options, MCP as `kde_...`. With `--graph` the options change a plot that exists, and
  `argos export` uses them for its picture.
- **Binned Approximate Estimation**, the grid's number of points and its range, and the density as a matrix book. The bins
  follow the bandwidth, not the grid, so the binned density is within 0.1 % of the peak of the exact one.
- **Refusals.** A grid range that meets none of the density is refused with the range of the data. In Plot Details a grid
  range without an area keeps OK and Apply grey.
- **Drawing.** Contour with 40 levels, the colours, the colour scale, the closed frame and the red dots of the published
  picture, or Image. The points shown are the N of lowest density; none by default.
- A plot in an old file keeps its cells and all its points. Only the bandwidths are new. Once it gets settings, it takes
  over the points and their symbols from the second plot, which goes.

## How it was checked

- `crates/calc/tests/it/origin_kde2d.rs`: both of Origin's matrices, to 1e-12 of the peak.
- Outside the repository, on 2000 points of two clusters: the matrix the command line writes against an independent Python
  version of the estimator and scipy's normal density: 1.4e-15 of the peak for Bivariate, 1.7e-15 for Rule of Thumb.
  Binned against exact with 32 grid points on skewed data, whole numbers from 1 to 5, two clusters and a grid range of
  -100 to 100: 0.06 % of the peak at most.
- `crates/calc/src/kde2d.rs`: the binned estimate against the exact one on 5000 points, the lowest points against a plain
  sum over all pairs, the same density in other units and with a shifted origin, few, tied and distant points.
- The plot of two clusters beside OriginLab's picture: the same levels, labels, colours and kind of points.
- Tests of the drawing (`crates/plot/src/kde2d.rs`), the settings (`crates/core/src/kde2d.rs`), the command line
  (`crates/cli/tests/it/kde2d.rs`) and the window with real clicks (`crates/app/src/app/ui_tests/kde2d.rs`).

## Where the reading of Origin is uncertain

- **One data set.** The bandwidth rule rests on 20 points. Two numbers agree to 13 digits, so the formulas are certain, but
  not where the search stops. A limit of 0.025 to 0.37 on the equation fits, and so does a tolerance of 0.01 in the
  diffusion time. Argos uses 0.03. On generated samples of 20 to 10000 points (clusters, evenly scattered points, skewed
  data) its bandwidths are then 0.7 % or less from the complete solution in the median, and 4 % at most from 100 points on.
  With fewer points the equation can be nearly flat: of samples of 20 evenly scattered points 8 % are more than 4 % off, and
  the worst bandwidth was 3.7 times the complete one. The other rules that fit are farther off as a rule: with a limit of 0.1
  35 % of those samples are more than 4 % off, and with the tolerance in time all samples of 300 scattered points are, by
  14 % in the median. Only for 30 scattered points or fewer has a tolerance in time (half the bracket below 0.005) a
  smaller worst case, 13 %. If Origin uses another rule, its density for such data is smoother or rougher than Argos's. One
  matrix of a few hundred points from Origin would settle it.
- **The 4th root.** The page says the colours follow the 4th root of the density. The scale in its picture is even in the
  density. Argos draws contours as in the picture and images as in the text; Plot Details has a tick for either.

## Left

- Only Origin can answer: the stop of the search (see above), the number of bins with another grid size, the binning of the
  binned estimate, the colours and scale of an Image.
- Origin puts the shown points into a sheet (Displaying Data) and always makes the density matrix. Argos draws the points from
  the columns and makes the matrix on request; that matrix does not follow the data.
- A plot goes to an `.opj` file as a scatter plot, as before.
