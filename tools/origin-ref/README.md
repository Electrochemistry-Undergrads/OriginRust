# Reference numbers from Origin

`run-labtalk.ps1` runs a LabTalk script in a temporary Origin instance through COM automation and
prints the values of chosen variables. The numeric parity tests in `crates/calc` compare our
results with numbers produced this way, on inputs that we generated ourselves.

- It needs a computer with Origin installed. Tests never call it; they use the numbers that were
  copied into the test fixtures, with the tolerance written next to them.
- The scripts in this folder are our own. They only call Origin's public scripting commands.
- Scripts without a window go through the **Origin pool** (below) when it is up; several run at once. Without the pool,
  and for the tools that work on the screen (`origin-dialog.ps1`, `origin-screenshot.ps1`), one script runs at a time:
  they take a system-wide lock, so a second one waits until the first has closed its Origin.
- Every script starts Origin with `Start-OwnOrigin` (`origin-start.ps1`), which says which process it started, and
  closes only that one.

Example (PowerShell):

```
.\run-labtalk.ps1 -Script integ-parabola.labtalk.txt -Vars area
```

## Origin pool

```
.\origin-pool.ps1 start            # ten hidden Origins, shared by all worktrees; does nothing when they are up
.\origin-pool.ps1 status
.\origin-pool.ps1 stop             # after the running jobs
```

Origin answers a command in less than a millisecond, but takes 4 to 7 seconds to start, and one at a time meant that
callers waited for each other. The pool keeps started Origins and gives each the next script from a queue
(`%LOCALAPPDATA%\Temp\argos-origin-pool`). `run-labtalk-safe.ps1`, `run-labtalk-lines.ps1` and `origin-cases.ps1` use it
by themselves when it is up (`-NoPool` does not); nothing else changes for the caller.

- Between two scripts the worker empties the project and deletes the session variables (`del -ra *`). A script that
  depends on a session nobody used (loaded Origin C, X-Function settings of the last use) is run with `-Fresh`.
- `origin-cases.ps1` splits the suites into scripts of 60 cases (`-ShardSize`). A suite whose cases depend on the cases
  before them says `"one_session": true`.
- A refused command often opens a window that waits for a click. The worker writes what it says as a `#DIALOG` line
  (title, message), cancels it after two seconds, and the command returns `[False]`; in a case file the case becomes an
  `error` with that message. Read it before you call something a hang or "dialog only": the usual cause is a range such
  as `(1)` or `col(A)` while a report sheet is active. Name the sheet: `[{book}]Sheet1!(1)`.
- A command that does not return in `-TimeoutSec` closes that worker's Origin only. In a case file it costs that case;
  the worker starts Origin again, makes the books again and goes on with the next case.
- A worker replaces its Origin after 40 scripts and ends after 45 minutes without work.

### Dialogs without the screen

Each worker and its Origin run on a private desktop of Windows. Windows, menus and dialogs of that Origin are real, but
are never on the screen, and all workers can use theirs at the same time. So a window test is a pool script too; use
`origin-dialog.ps1` and `origin-screenshot.ps1` (screen, one at a time) only for what needs the real mouse, a drag for example.

```
!%WORK%smooth|dump|shot:|select:Method=Adjacent-Averaging|dump|shot:2|cancel
smooth -d;
@SHOT %WORK%main.png
@CMD 33300
```

- A line that starts with `!` belongs to the next command: `!<file prefix>|<action>|<action>...`. Without actions it is
  `dump|shot:|cancel`. Each action waits until Origin rests and goes to the dialog in front, so a click may open the next one.
- `dump` appends every visible control to `<prefix>.txt`: kind, name (its own text or the label on its left), value or
  state, all items of a list, position and size, `disabled`. `shot:<x>` saves the picture `<prefix><x>.png`.
- `click:<button or box>`, `select:<list>=<item>`, `type:<field>=<text>`, `tab:<n from 0>`, `mouse:x,y` and `double:x,y`
  (in the dialog's picture), `wait:<ms>`, `ok`, `cancel`, `close`. `#2` after a name takes the second control of that name.
- `@SHOT file` photographs the main window, `@CMD id` sends a menu command and waits for its dialogs.
- An action that finds nothing is reported as a `#DIALOG` line, actions that found no dialog as `#UI not done`.
- `graph-cases/dialogs.py` makes such scripts for the dialogs of 170 tools; they take two and a half minutes together.

### Graphs side by side

```
python graph-cases/curves.py DIR; python graph-cases/special.py DIR
python graph-compare.py DIR                 # Origin draws and saves, Argos opens and draws; 90 graphs in 2 minutes
python graph-compare.py DIR --no-origin     # Argos again after a change, 5 seconds
```

`DIR/sheets` has the pairs with the largest difference first, `DIR/report.tsv` the ranking. Below 1 % the layout is the
same; look at the colours all the same.

## Data-driven comparisons (start here for a new numerical comparison)

A new comparison is a case entry in a JSON file in `cases/`, not a new generator, parser, fixture maker and test.

```
.\origin-cases.ps1                      # every file in cases\: generate, run Origin once, parse, cargo test
.\origin-cases.ps1 -Cases ttest.json    # one suite
.\origin-cases.ps1 -NoOrigin            # re-parse the last raw output and test (no Origin needed)
```

The pieces:

- `cases/<suite>.json`: the case file (format below).
- `origin_cases.py gen`: case files → one lines script for `run-labtalk-safe.ps1` and a map file. All suites run in
  one Origin session, so Origin starts once. Each case's section of the output starts with an
  `octag$ = "CASE <suite>/<id>"` line and its LabTalk variables are named `c<n>_<output>`.
- `origin_cases.py parse`: raw output → `crates/<crate>/tests/data/origin/<suite>.json` (`crate` is a top-level key
  of the case file, default `calc`). Each case gets an Origin status:
  `ok`, `error` (a command returned False or threw; the lines are kept in `messages`), `timeout` or `not_run`.
  Nothing is dropped. It also checks that Origin holds every input number exactly as sent.
  A column whose list assignment would be longer than 2800 characters is written cell by cell in several commands
  (Origin closes when one command line is longer than about 3000 characters; measured).
- `crates/<crate>/tests/it/origin_cases.rs`: one test per crate that runs every fixture of that crate through its
  tool-name table `run_tool` and prints PASS / KNOWN / FAIL per case, then fails with all mismatches at once. The
  comparison itself (books, tolerances, known disagreements, the report) is shared:
  `crates/calc/tests/origin_common/mod.rs`, included by path. `origin-cases.ps1` runs the test of each crate the
  chosen case files name.
- `origin-cases.ps1`: runs the steps. When the watchdog closes a hung Origin, the script runs the remaining cases
  again in a fresh Origin, leaving out the case that hung (it is recorded as `timeout`). Working files go to
  `cases/.run/` (ignored by git).

### Case file format

```json
{
 "suite": "ttest",
 "about": "what is compared",
 "setup": ["LabTalk lines run once before the suite, e.g. run.LoadOC(%WORK%stats2-ref.c, 16);"],
 "books": {
  "s1": {
   "A": [3.1, 4.7, null],
   "B": {"expr": "10 + 2*sin(3*i) + i/4", "i": [1, 8]}
  }
 },
 "profiles": {
  "ttest_one": {
   "origin": "ttest1 irng:={x|index} mean:={mean} tail:={tail} alpha:={alpha} stat:={@t} df:={@df} prob:={@p};",
   "tol": {"t": {"rel": 1e-10}, "p": {"rel": 2e-5, "abs": 1e-12}}
  }
 },
 "cases": [
  {"id": "one-two", "tool": "ttest_one", "book": "s1", "args": {"x": "B", "mean": 10, "tail": "two", "alpha": 0.05}}
 ]
}
```

- **books**: our own deterministic inputs. Columns are named `A`, `B`, ... in order; a column is a list (`null` =
  missing) or a formula in `i` evaluated in Python (`math` functions; optional `"round"`). The values are written
  into the fixture, so Origin and Argos get the same doubles. Each book is one Origin workbook. A column of more than
  100 rows is sent in pieces of 100 (a LabTalk line of about 4000 characters crashed Origin). Origin's text-to-number
  conversion is not exact for some numbers written with an exponent (1 unit in the last place, for example the tails of
  a Gaussian); when the value Origin holds differs from the one sent by at most 4 units in the last place, the fixture's
  book keeps Origin's value (so Argos computes from the same number) and lists it under `book_notes`; a larger
  difference is an error of every case of the book.
- **profiles**: what a case of one tool shares. A case takes the profile named by its `profile` key, or by its
  `tool`; `extends` merges another profile under it. Case keys override profile keys (dicts are merged).
- **origin**: the Origin call, one line or a list. `{arg}` is replaced by the argument (`true`/`false` become 1/0),
  `{arg|index}` turns a column letter into its number, and `{@name}` is an output read back from a LabTalk variable
  (declared as missing before the call, so a failed call reads as missing, never a stale value).
- **{book}** in a line (not an argument of the case): the short name of the case's Origin workbook, for ranges that
  must name it, such as `fitMR dep:=[{book}]Sheet1!C ...` or `result1:=[{book}]FitNL1`. An argument called `book` wins.
- **pre**: LabTalk lines run before the call (e.g. `wks.ncols = 3;` to clear the previous run's results).
- **sheet**: outputs read from a dump of one sheet of the case's book after the call (`sheet_name`, default
  `Sheet1`; a report sheet made with `rt:=<new name:=R>` is `R`):
  `"name": {"col": 3, "row": 1, "n": 5, "if": "interaction"}` reads `n` cells down column 3 from row 1; `ncols`
  reads that many columns of each row and `row_step` skips rows (for example the r rows of a correlation report),
  row by row. Columns and rows count from 0; every number and `if` may be an expression in the arguments, such
  as `"na*(na-1)//2"`. `"rows": "<list expression>"` reads those rows instead of `row`/`n`; `"by_text": <col>`
  first orders the rows by the text of that column (for a table whose row order Origin does not fix);
  `"text": "bound"` reads numbers but keeps a cell beginning with `>` or `<` as text (a bounded p-value). `"text": true` keeps the cells as text (a missing cell is `""`). Text outputs are compared by equality: give the
  output `"text": true` in its `tol` as well, and let the Argos side return `text_code(label)` for each label.
  Text input cells are written in `pre` (`col(1)[1]$="b";`), with a one-cell dummy book.
  An output may name its own sheet with `"in": "<name>"` (filled in from the arguments like the origin lines, so
  `"M{id}"` works); outputs without `in` read `sheet_name`. Several sheets of one case are dumped, in the order of
  first use (a report sheet and a data sheet, as `kmeans` and `pca` make). A numeric cell reads as the number
  before a `%` sign (`56.31%` is 56.31), and `--` (a report cell with nothing to show) reads as missing. An
  infinite number is kept in the fixture as the string `"Infinity"` or `"-Infinity"` (JSON has no infinity) and
  compares equal to an infinite Argos value.
- **tail**: LabTalk lines run after `origin` (a profile can hold the common read-back of a family of cases, e.g. the
  matrix suite's `m2w` of the result).
- **result_book**: `true` when the case's `origin` lines make a book of their own (for example `m2w` makes a new
  worksheet book) and the outputs are read from it: the placeholder `{result_book}` is a book name that is unique
  to the case (`OCR<n>`), the book is renamed to it with `win -r %H {result_book};`, and `sheet` outputs are read
  from that book (sheet `sheet_name`, default `Sheet1`) instead of the case's own book. Origin's matrix windows
  cannot be dumped (the dump returns only the first column), so a matrix is read back as XYZ columns through `m2w`.
  A `sheet` output may also have `"len_of": "<output>"` (as many cells as that output has, read before it) and
  `"trim": true` (drop the empty cells at the end).
- **tool**, **args**: the Argos side. `run_tool` in `origin_cases.rs` maps the tool name to the Argos function and
  returns its outputs under the same names. A new tool needs one entry there; a new case of an existing tool needs
  none.
- **tol**: per output, `{"rel": r, "abs": a}`, passing when `|argos - origin| <= a + r*|origin|`. A list gives one
  tolerance per field of a record (used in turn, e.g. DF, SS, MS, F, P of a table row). `"*"` is the default;
  without one, `rel 1e-9, abs 1e-12`. Missing in Origin only matches NaN in Argos; an output where Origin shows
  only missing values also matches an empty list.
- **origin_only**: outputs that Argos does not have (e.g. a library return code).
- **expect** `"error"`: Argos must refuse the case. **origin_expect** `"error"`: Origin refuses it (recorded, not a
  failure).
- **known**: `{"output": "reason"}` for a disagreement that is understood; it is reported as KNOWN, not FAIL, and
  reported again if it starts to match.
- **note**: free text kept in the fixture.
- **other_ending**: `{"why": "...", "outputs": {...}}`, a second whole set of Origin's own numbers, for a calculation
  whose end the last bit of the data decides in Origin itself (show it: move the data by one bit and run Origin 50
  times). Argos must give one of the two sets. Not for a difference that has another cause.
- **recorded**: `{"source": "...", "outputs": {...}}` on a case: Origin's outputs are kept in the case file and the
  case is not run (for a measurement no script can make, such as a tool that works only through its dialog, whose
  numbers were read once by hand). The fixture gets status `ok` with those outputs.
- **crate** (top level, next to `suite`): the crate whose `tests/it/origin_cases.rs` runs the suite, `calc` when left
  out (for example `fit`, `expr` or `plot`).

### Adding a comparison

1. Add a case (and a book, if it needs new data) to a file in `cases/`. For a new tool, add a profile and a
   `run_tool` entry. For a new area of calc, put its tool table in `crates/calc/tests/origin_tools/<area>.rs`
   (a `run` returning `None` for tools that are not its own) and add it to `AREAS` in `origin_cases.rs`.
2. Run `.\origin-cases.ps1 -Cases <file>`. Read the FAIL lines: a wrong tolerance, a wrong read-back position or a
   real disagreement. Record real disagreements under `known` with the reason, or fix Argos.
3. Commit the case file and the fixture together.

For a crate that has no comparisons yet: add `serde_json` to its `[dev-dependencies]`, and a
`tests/it/origin_cases.rs` with `#[path = "../../../calc/tests/origin_common/mod.rs"] mod origin_common;`, its own
`run_tool(tool, book, args) -> Result<Outputs, String>` and
`#[test] fn every_origin_case_matches() { origin_common::run_fixtures(env!("CARGO_MANIFEST_DIR"), run_tool); }`.

`colstats_all` and `rowstats_all` (every quantity of Statistics on Columns and Rows with weights and the variance
divisors, through `colstats-ref.c`; analysis-tools 8).

Not expressible as cases: Origin's `plot_prob` (probability plot), `plot_qq` (Q-Q plot) and the ROC curve tool only run
from their dialogs. Called from a script, `plot_prob` and `plot_qq` return False and make no sheet with any
argument spelling tried (`iy:=`, `irng:=`, `y:=`, with and without a selected column, `dist`, `distribution`, `score`,
`band`, `cl`, `exchange`, `out`, `rd`, `option`, about 20 calls), and with `-d` they wait for the dialog. Their numbers
(`origin_probplot.rs`, `origin_qqplot.rs`, `origin_roc.rs`) were read after clicking through the dialog with
`origin-dialog.ps1`; those tests stay as they are. The case runner writes its files (fixtures, map, script) through a
temporary file and leaves unchanged files alone, so a `cargo test` started by another run never reads a half-written fixture.

Suites so far: `ttest` (the cases of `stats-ttest.lines.txt` plus edge cases), `anova2` (the cases of
`stats2-anova2.*` plus three designs) and `ranktests` (`mwtest`, `signrank1`, `signrank2`, `kwanova` and
`corrcoef`: the cases of `stats2-np*`) and `stats3` (`sign2`, `kstest2`, `mediantest`, `friedman`, `grubbs`, `qtest`
and `rowstats`: the 222 cases of `stats3/`), `holm` (Bonferroni-Holm and Sidak-Holm means comparisons, `stats4-ref.c`),
`power` (power and sample size of the t tests and the one-way ANOVA, `stats4-pss.c`; Origin's return code is compared
with the code Argos's error stands for) and `bin2d` (`twoDBinning`: the bin ends and cells; the result sheet is renamed
to the case id so that it can be read by name; the range text of the Y bins is text and stays in
`origin_bin2d.rs`), the 223 cases of `stats4/`, and `discfreq` (`discfreqs`: text and number data, every sort order, relative and cumulative
columns; labels are text, and the rows of equal counts are compared by label), the 16 cases of `stats5/`, `oneway`
(the one-way ANOVA table, group statistics and the five means comparisons of three samples, `stats-ref.c`, and Tukey for
four groups, `stats2-ref.c`: `stats-anova.lines.txt`, `stats2-oneway4.*`; 7 cases) and `t81pc` (partial correlation,
`pcorrcoef`, read from the report sheet: the 6 runs of `stats6/gp.py`). Their numbers were identical to the earlier runs.
The three-way and repeated measures ANOVA of `stats6/` are not ported: they were run through Origin's dialogs
(`stats6/dialog-steps/`), which a case file cannot drive. The older per-area
scripts and tests stay as they are.

Ported by area, each with its tool table in `crates/calc/tests/origin_tools/`:

`interp` (`interp1`, `interp1xy`: linear, cubic spline, Akima, extrapolation options; `interp-suite1`; 23 cases),
`bspline` (`interp1`/`interp1xy` with the B-spline method and smoothing factor; `interp-bspline*`,
`bspline_auto_origin`; 30 cases), `differentiate` (`diff-suite1`; 9 cases), `integ` (`integ1`: `integ-suite1..6`,
`integ-parabola`; 48 cases, 2 known), `curvemath` (`subtract_ref`, `mathtool`: `curvemath-suite1..3`; 21 cases, 3
known) and `normalize` (`normalize-suite1`; 28 cases). Their numbers were identical to the earlier runs (the new tool
adapters are in `crates/calc/tests/origin_tools/signal.rs`).

`survival`, `kmeans` and `pca` (`kaplanmeier`, `kmeans` and `pca`, read from the report and data sheets: the 7 + 3
cases of `kaplan-suite1/2` and `kaplan-plots2` plus Kaplan-Meier curve limits at 90 and 99 percent, the 11 cases of
`kmeans-suite1/2` and the 5 cases of `pca-suite1/2`; their numbers equal the old fixtures, the tools sit in
`crates/calc/tests/origin_tools/multivar.rs`). Not ported: `plot_prob`, `plot_qq` and the ROC curve, which only run
from dialogs (called from a script they return False).

`vartest` (`vartest1` and `vartest2`, and the limits of the variance dialog reports as the limits of the X-function at
alpha = 1 - level: the variance tests of `origin_vartest.rs`, 69 cases; the proportion tests have no X-function and
stay in the old test), `crosstab` (the `crosstab` report sheet: Fisher, Yates, odds ratio and relative risks, kappa
and Bowker, residuals, zero cells; 80 cases of `origin_crosstab.rs`, 22 known: the tied-mirror rule of the Fisher
two-sided p, empty cells, a negative kappa), `distfit` (Distribution Fit, statistics 16.1, read from the report sheet
text with 5 decimals; 16 cases of `origin_distfit.rs`; the modified K-S p is compared where Argos has one and kept as
Origin-only output elsewhere) and `dunnett` (the independent one-way Tukey and Holm-Bonferroni of the Dunnett data
through `stats-ref.c` and `stats4-ref.c`; the Dunnett table of the repeated measures ANOVA is suite `rmdunnett`: see
below).

`colstats` (the `colstats` X-Function on the three books of `colstats-suite1..3`, and `stats`; Origin writes the
columns in the order mean, sd, sem, n, min, ...; 5 cases), `normtests` (Shapiro-Wilk, Lilliefors, Kolmogorov-Smirnov,
Anderson-Darling and D'Agostino through our Origin C helper in `stats-ref.c`, and the `swtest`, `kstest` and
`lillietest` X-Functions: `stats-norm.lines.txt`; 7 cases), `kslillie` (`kstest` and `lillietest` on 70 generated
samples: `ks-probe.lines.txt`), `freqcounts` (`freqcounts` with given ranges, outlier rows, intervals and relative
columns, each result sheet renamed to the case id: `stats-freq/freq2/freq3.lines.txt`; 27 cases) and `autobin`
(Origin's automatic bin range and size, `RoundBinningRange` through our Origin C helper `cases-ref.c`: the 24 + 600
cases of `stats-bins*.lines.txt`; Argos's edges are compared for the size Origin chose). Their numbers were identical
to the earlier runs (2701 of 2706 bit for bit, the other 5 within 2e-15 because the generated samples are computed by
Python instead of Rust).

`smooth` (Origin's `smooth` X-Function: adjacent averaging, Savitzky-Golay and the percentile filter with every
boundary condition and missing values, plus the FFT columns of `smooth-suite1`; 27 cases), `smooth_fft` (FFT filter,
uniform, irregular, descending, tiny, missing-value and offset inputs; 34 cases), `smooth_fft_long` (FFT filter on 200
to 50000 points; 16 cases), `smooth_fft_sines` (the pure-sine probe of the FFT filter's transfer function, k = 1 to
20, npts 10 and 20; 20 cases, not used by the old tests), `smooth_local` (lowess, loess and binomial on even and
uneven x, with missing values and every boundary; 26 cases) and `median` (`median_filter` and `smooth method:=pf
percent:=50` against Origin, 8 npts/boundary pairs through both, exact; 16 cases). The whole output column is compared
instead of sample rows. Their numbers equal the old fixtures to at most 8e-13 (see the report), and `smooth/fft0`
(npts 0) is a known disagreement.

## Nonlinear fit reference runs

`run-labtalk-lines.ps1` runs a script one line at a time in one Origin session (it takes the same
lock). A line starting with `?` prints a LabTalk number, `$` a string, and `#[Book1]FitNL1` dumps a
worksheet (the fit report sheet). `nlfit-suite.lines.txt` is the script that produced
`crates/fit/tests/data/origin_nlsf.json`; `nlfit-make-fixture.py nlfit-suite.out nlfit-suite-meta.json out.json`
turns the output into that file. Origin shows no dialog when `nlend output:=1` is called this way.

## Text import reference runs

The `import-*.lines.txt` scripts run `impasc` on the small files in `import-inputs/` (all written by
us) and print what landed in the worksheet: number separators (`import-numsep`), the import modes
(`import-modes`), header lines (`import-header`) and user parameter rows (`import-userparam`). Run
them with the input folder as the work folder, for example:

```
.\run-labtalk-lines.ps1 -Script import-modes.lines.txt -WorkDir import-inputs
```

What they showed is written down in `docs/spec/import-ascii.md`, section 15.

## Project file features (folders and column formulas)

`opj-verify-features.ps1` loads an `.opj` in a hidden Origin (through COM, same lock, with a watchdog) and prints the
folder tree with the windows of each folder and, per column, the recalculate mode and formula text that Origin reports.
`cargo run -p argos-io --example opj_write_features -- FOLDER` writes the files it was used on; the results are in
`docs/spec/opj-format.md`, sections 13.10 and 13.11.

## Graph features of written projects (stack offsets, double-Y, bar gap, axis sides)

`opj-verify-graph-features.ps1` is `opj-verify-graphs.ps1` with more per layer: `layer.link`, `x.link`, `y.link`,
`layer.unit`, `showAxes` and `showLabels` of both axes, the axis colours, and a PNG per graph. Pass several files in one call
(`-Files @('a.opj','b.opj') -OutDir DIR`). `cargo run -p argos-io --example opj_write_graph_features -- FOLDER` writes the
files it was used on (`gf-doubley`, `gf-stack`, `gf-bars`, `gf-axes`); the findings are in `docs/spec/opj-format.md`, section 13.12.

## Statistics breadth (sign test, Kolmogorov-Smirnov, median, Friedman, Grubbs, Dixon, row statistics)

`stats3/` holds the generators (`g2.py` to `g5.py` write the LabTalk scripts in the lines format, `gen.py` the dump
helpers), `parse.py` (turns the raw output of `run-labtalk-safe.ps1` into the compact `stats3-p*.compact.txt` files
kept here), the case lists `cases2..5.json` and `stats3-make-fixture.py`, which writes
`crates/calc/tests/fixtures/stats3_origin.rs`. Origin shows no dialog when `sign2`, `kstest2`, `mediantest` and
`friedman` run with `rt:=<new name:=...>`; `grubbs` and `qtest` need `alpha` and the output variables passed
explicitly. Report sheets are read cell by cell (`wcol(c)[r]`) because `GetWorksheet` does not return them.
What the runs showed is in `docs/spec/statistics.md`, section 10.

## Still to measure (cross tabulation, Dunnett)

`docs/spec/statistics.md` section 15.3 lists what the cross tabulation and Dunnett's comparison take from scipy and the
textbooks and what Origin has not been asked yet (the cross tabulation X-Function and report, whether the one-way ANOVA
tool offers Dunnett at all). Run those here on the Windows machine and write fixtures next to
`crates/calc/tests/fixtures/scipy_stats_compare.rs`.

## 2D frequency counts and binning

`stats4/g3.py`, `g4.py` and `g5.py` write the line scripts of the `twoDBinning` runs (worksheet output, each cell read
with `wcol(c)[r]`; run with `run-labtalk-safe.ps1`), `parse3.py` reads their raw output and `make-fixture3.py` turns
the three outputs into `crates/calc/tests/fixtures/bin2d_origin.rs` and `stats4/bin2d-origin.compact.json`. What they
showed is in `docs/spec/statistics.md`, section 13.

## Discrete frequency

`stats5/g1.py` writes the line script of the `discfreqs` runs (output sheet read cell by cell as shown), `parse1.py`
reads the raw output and `make-fixture1.py` writes `crates/calc/tests/fixtures/discfreq_origin.rs` and
`stats5/discfreq-origin.compact.json`. Findings: `docs/spec/statistics.md`, section 14.

## Origin's own dialogs (lists of controls, defaults, combo box items)

`origin-dialog.ps1` opens one of Origin's dialogs in a temporary visible Origin (same lock) and writes, per step, a picture
of the dialog, a list of its controls (class, text, position, tick state) and the items of every combo box. Either a
LabTalk command that opens the dialog (`-Command 'impasc fname:="%WORK%file.txt" -d;'`, which blocks, so the helper
`origin-dialog-watch.ps1` does the looking and closes the dialog with Escape) or a double-click on the main window
(`-DoubleClick x,y`, for example on a column header to open Column Properties). `-StepsFile` lists steps as
`name=actions`; actions are `@L:x,y` click, `@D:x,y` double click, `@S:x,y,n` mouse wheel, `@C:i,j` pick item j of the
i-th combo box (and tell the dialog), `@T:i,text` set the i-th edit box, `@B:text` click a button, `@W:ms` wait, or
SendKeys text; positions are pixels from the top-left corner of the dialog. `-After` runs LabTalk after the dialog closed
(`'$wks.col1.name$'` prints a string). Pictures and lists go to the git-ignored scratch folder; nothing is saved in Origin. `-MenuClicks "x,y;x,y"` opens a dialog through a menu path instead (screen positions of the Origin window placed at 0,0; the Peak Analyzer: `258,43;311,175;492,205;735,257`), `-AfterFile` reads the after-lines from a file, and an after-line `#[Book]Sheet` prints that sheet's cells. In `-MenuClicks`, `C:id` posts a menu command to the main window (File > Print 57607, Print Preview 57609, Page Setup 57606), which opens windows that scripted menu clicks do not; in an after file `@CMD:id` does the same and `@DUMP:path` lists the main window's children. In a step, `@F:path.png` saves the whole screen and the process's windows, `@M:id` posts a command and goes on with the dialog it opens, and `@P:file.pdf` presses OK in a Print window only when "Microsoft Print to PDF" is chosen and saves to the file. `-NoDialog` skips the dialog (after-lines then drive the main window: `@KEY:^j` sends keys, `@SHOT:path.png` saves the screen) and `@CLIP:path.txt` saves the clipboard's text, read in a separate STA PowerShell because the background job is MTA and sees an empty clipboard.

## Column format reference runs

`colfmt-*.lines.txt` are line scripts (run with `run-labtalk-lines.ps1`, which prints strings as raw bytes in the console
encoding, so micro signs come out wrong; run them through a copy that sets `[Console]::OutputEncoding` to UTF-8) that set a
column's `format`, `subformat`, `digitMode` and `digits` and print `cell(r,1)$`, the text Origin shows: Month and Day of
Week numbers (`colfmt-weekday-month`), Engineering digits and letters (`colfmt-engineering-digits`,
`colfmt-engineering-carry`, `colfmt-significant-digits`). The findings are in `docs/spec/workbook-model.md`.

`import-shortnames*.lines.txt` import `import-inputs/shortn2.txt` and `shortn3.txt` with the short-name line option
(`options.Hdr.SNames`) and print the column names; the rules are in `docs/spec/import-ascii.md`, section 3.

`import-replace-plots.lines.txt` replaces the data of a sheet by `impasc` while two graphs plot it (one of all rows, one
with a row range) and prints each plot's begin and end row before and after (`get %C -b`, `get %C -e`); run it with
`import-inputs` as the work folder. See `docs/spec/import-ascii.md`, section 10.

## PCA graphs, report layouts and survival-curve limits (T29 leftovers)

`pca-plots3.lines.txt` runs `pca` seven times with all four plots on, then lists the graph windows, their axis limits per
layer and their datasets and exports each graph as a PNG (the folder is written into the `expGraph` lines: edit it).
`kaplan-plots2.lines.txt` and `kaplan-plots3.lines.txt` run `kaplanmeier` with `sfci:=1` (needs `plotinone:=0`) and dump the
survival-function sheet with its column labels and the graph windows. `kmeans-members.lines.txt` prints the labels of the
membership sheet. `t29-report-setup.labtalk.txt` makes one report of each of the three X-Functions, and
`origin-screenshot.ps1 -Setup t29-report-setup.labtalk.txt -StepsFile t29-report-steps.txt -OutDir DIR` takes the pictures
of the report sheet windows (maximized with `win -z`, sections opened by clicking their boxes) from which the table
layouts in `docs/spec/statistics.md`, sections 17 to 20, were read. Within a line script `$(x)` turns a number into text and
`%(s$)` a string; a `for` loop with a nested `doc -e` did not run, so the scripts are unrolled.

## Merge Graph Windows and Fit Page to Layers (T60)

`merge-graph-*.lines.txt` make three stock Line graphs (GA, GB, GC) and run `merge_graph option:=project` with one
setting changed at a time, printing the merged page size and every layer's position, `layer.factor`, links and axis
label switches, then deleting the merged graph (`win -cd %H`): `merge-graph-options` (rows/columns, scale modes, links,
Show Axes Frame, aspect ratio, portrait, a double-Y source, keep:=0), `merge-graph-factor1` and `-factor2` (the text
factor for many grids, gaps and margins), `merge-graph-source-size` (sources resized to 50 x 50, 30 x 30 and 80 x 40
percent) and `merge-graph-threshold` (where the factor stops being 1). `fit-page-to-layers.lines.txt` runs `pfit2l`
with its options. Run them with `run-labtalk-lines.ps1`; the findings are in `docs/spec/graphing.md` 15.7c and 15.7d.

## Add Straight Line (T67)

`addline-objects.lines.txt` runs `addline` on a stock Line graph (vertical, horizontal, a named dashed red line,
a second vertical one) and prints the objects it makes and their ends, attachment, colour, style, width and the
label's text, place and size; `addline-labels.lines.txt` adds lines with each label location and a fixed format,
then rescales Y to see whether the ends follow. Findings: `docs/tasks/T67-add-straight-line.md` and graphing.

## Repeated measures ANOVA without a window

An operation-based dialog can be run from Origin C: `op_create("<Class>", ...)`, `GetTree`,
`OnInitOperationTreeFromOCLT`, fill the tree (the input data through a `DataRange`), `SetTree`, `OnNoEdit`,
`Calculate()`, and read `trOp.Calculation`. `rmanova-ref.c` does it for `ANOVAOneWayRM` (suite `rmdunnett`, crate
`core`; `argos_rm1`) and `ANOVATwoWayRM` (`argos_rm2`). Tick Dunnett through its `Use` node: setting its value kills the
function without a message.

## Partial correlation, three-way and repeated measures ANOVA (T81)

`stats6/gp.py` and `gp2.py` write the line scripts of the `pcorrcoef` runs (report sheet read cell by cell after
`page.active = 2`, plain sheet after `page.active = 3`; `pp.py` and `cells.py` read the raw output). The three ANOVA
tools (`ANOVAThreeWay`, `ANOVAOneWayRM`, `ANOVATwoWayRM`) have no script arguments, so they are run through their dialogs:
`origin-dialog.ps1 -Setup DATA.labtalk.txt -MenuClicks "1011,192;391,43;392,109;<item>;<Open Dialog...>" -StepsFile
dialog-steps/*.steps.txt -AfterFile CELLS.txt` (the first click closes a floating Results Log; menu positions move when
Origin adds "Last used" entries, so take a picture first with `origin-screenshot.ps1`; typed range boxes sometimes lose an
entry, hence the fill is repeated; the "Input Data" group remembers whether it was open). The result lands as a new sheet in
the input book; `$wcol(c)[r]$` lines in the after file print its cells. `g3.py` has the data generators. The numbers and
data of all runs are in `stats6/t81-origin.compact.json` (`t81-make-compact.py` rebuilds it from the raw output, which stays in
the scratch folder). Findings: `docs/spec/statistics.md`, sections 24 to 26.

## Simulate Surface, Compare Datasets, implicit fit, XYZ Surface Area (T91)

`t91/` holds the line scripts and data: `xyzarea.lines.txt` (+ `xyzarea-cases.json`; `xyzarea` is scriptable and returns the
area in a variable), `imp1.lines.txt` (+ `circle-data.json`; a circle fitted with `nlbegin ... func:=Circle`),
`cmpd1.lines.txt` and `cmpd3.lines.txt` (`fitcmpdata` returns false from a script), `run.sh` and the `steps-*.txt` files (open
`simsurface` and `fitcmpdata` through the menu with `origin-dialog.ps1 -MenuClicks`: eight or twelve separate `{DOWN}` keys
after `K:%a;K:F`; edit boxes are numbered from 0). What they showed is in `docs/spec/fitting.md` 16-18 and
`docs/spec/analysis-tools.md` 18.

## Matrix reference runs

`matrix-gen-ops.py` and `matrix-gen-conv.py` write the line scripts `matrix-ops.lines.txt` (set values,
transpose, flip, rotate, expand, shrink, statistics) and `matrix-conv.lines.txt` (`w2m`, `m2w`, `xyz_regular`).
Each case builds a small matrix or worksheet of our own, runs the X-Function and prints the result as text
(data row by row, then the X coordinate of every column and the Y coordinate of every row, read back through
the Set Values variables `x` and `y`). Run them with `run-labtalk-lines.ps1`, then
`python matrix-make-fixture.py OPS_OUTPUT CONV_OUTPUT crates/core/tests/data/origin_matrix.json` writes the
fixture that `crates/core/tests/it/matrix_origin.rs` compares with.

`matrix-gen-pics.py OUT` and `matrix-gen-levels.py OUT [mantissa]` make Origin draw contour plots and heat maps
(`worksheet -p 226 contour|contline|HeatMap`) and export PNGs into the folder OUT (keep it in `re-workspace/`,
the pictures are not committed). The range rule of the colour scale in `docs/spec/matrices.md` was read from the
labels of the `matrix-gen-levels.py` pictures. `matrix-probe*.lines.txt` are the first exploratory runs.

## Symbol shapes and interiors (T323)

`symbols.lines.txt` (run with `run-labtalk-lines.ps1`) plots shapes 1-20, the twelve interiors on a circle and a mix of
shapes, interiors and `set -cf` over a yellow layer, and exports `shapes.png`, `interiors.png` and `fills.png` to
`C:\temp\argos-symbols` (make the folder first; a path ending in a backslash makes `expGraph` fail). The plots are
ungrouped with `layer -gu`: in a plot group every member takes the first one's shape and interior. What the pictures
showed is in `docs/spec/graphing.md` 5.4.
