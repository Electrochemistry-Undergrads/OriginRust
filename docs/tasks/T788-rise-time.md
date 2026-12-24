# T788: Rise Time gadget: settings, three methods, Fall Time, output

**Status:** done 2026-12-24.
**Size:** M.
**Spec:** `docs/spec/graphing.md` ("Rise Time gadget").

## Goal

[T138](T138-rise-time-gadget.md) opened the gadget with one fixed rule for the state levels and no settings. Origin's help describes
the methods, the settings and the output exactly enough to build them.

## Origin facts

- Measured 2026-12-07 (T138) and unchanged: a ramp 0 to 10 over x = 2 to 4 has the time 1.6 and the range 8; with a base
  of 2 and an overshoot to 14 the state levels are 2 and 12.
- Published: [The Rise Time Gadget](https://docs.originlab.com/origin-help/gadget-risetime/) (settings, methods, menu),
  [addtool_rise_time](https://docs.originlab.com/x-function/ref/addtool_rise_timepro/) (defaults), the tutorials
  [Rise Time Gadget](https://docs.originlab.com/tutorials/risetime-gadget/) and
  [Rise Time](https://docs.originlab.com/tutorials/risetime/) (pictures of the tabs, the lines, the menu, the sheet).
- Results printed there:

  | | VMin | VMax | VrefMin | VrefMax | T1 | T2 | dT |
  |---|---|---|---|---|---|---|---|
  | Histogram | 1.02257 | 2.89037 | 1.20935 | 2.70359 | 759.13545 | 759.84248 | 0.70703 |
  | Linear Search | -0.22525 | 3.9647 | 0.19375 | 3.54571 | 433.08395 | 459.85931 | 26.77536 |

## What the pictures settle

- **The smoothing.** The help says that the whole data set is smoothed over 50 points before the first and last 1 % are
  averaged. The printed VMin -0.22525 is the one low sample at time 415 of a base near 0, and the high level 3.77 in the
  tutorial's graph is the one low sample at 480 of a plateau at 4. No mean over 50 points around time 415 is below about
  0, because the next step up is within the window or near it. Smoothing the rows of the range with a window that shrinks at the ends (the rule of Origin's Smooth, measured earlier) leaves the
  first and the last point as they are, and gives them. It also gives the measured 2 and 12.
- **The start of the step.** In the help page's graph the curve reaches 1.22 at time 752, above the printed VrefMin 1.20935 (the
  picture has 0.02 a pixel), but T1 is 759.13545. So the crossing next to the step counts, not the first one.

## What it does now

- `argos_calc::risetime`: Linear Search (Average, Maximal Mean), Histogram and Largest Triangle; typed levels; From and To %;
  both smoothings; tolerance; Velocity, MaxVelocity and noise levels; rise, fall or by the ends; a reason for each refusal.
- The window with Origin's six tabs opens before the gadget and from Preferences....
- State levels in red, reference levels and times in blue on request. The gadget drew the reference levels in red before.
- New Output (curve, layer, graph) to `[<graph>-QkRiseTime]Result` and to the Results Log. The sheet is found by its name.
  T1 and T2 of an X column with dates are written as dates; close numbers get enough digits to tell them apart.
- The range can be dragged while the window is open; the window follows.
- Go to Report Worksheet, Change Data, Expand to Full Plot(s) Range and Fix ROI Position in the menu.

A user sees other levels than before on noisy data: the default is now the first and last value of a short range, where
the fullest of 100 bins counted. Histogram is the choice for noise.

## How it was checked

- The measured ramps, whole and over the range 0.6 to 4.6.
- `tools/rise-time-ref.py`: the published algorithm in numpy, written apart; three noisy steps (61, 420 and 350 points, uneven X,
  one fall at 1000), seven sets of settings, eleven quantities each, to 1e-9.
- The printed blocks above: from their state levels and two points per crossing, all the other numbers to 2e-5. The
  sample file is not on the pages, so its levels are not reproduced.
- Shifted, scaled (1e-9 to 1e12), reversed, constant, pulse and vertical steps; missing points. A staircase with values on the
  reference levels gives the same times at every scale.
- The window, the menu and the output with real clicks (`crates/app/src/app/ui_tests/rise_time.rs`), and pictures of
  every tab and of the lines (`argos-app FILE --show rise-time:2 --screenshot OUT.png`, `rise-time:lines`).

## What is left

- Only Origin can answer: ties between bins, the middle or the mean of a bin, the meaning of tolerance, noise levels and
  MaxVelocity, the rounding of 1 %, the sheet after other quantities are chosen.
- Not built: size, symbol and colours of the indicator, fill colour, tool name, a typed sheet name, the forms of the
  dataset identifier, When Graph Scale Changes, Output to Clipboard, themes.
