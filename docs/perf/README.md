# Performance issues, ranked

Written for an agent that will fix these. The next section says **what is done**; the tier list and the numbers below it are the
measurements from before, and the "Look at" notes are untested leads. Take one row at a time, measure before and after with the command given, and do not
change what a test checks or what a figure looks like to gain speed.

**The owner's main complaint is that agents wait too long to compile and test.** So the build and test issues come
first; the speed of the program comes second.

Measured on 2026-12-25 at commit `2ecd6bf`: Linux, 4 cores, 16 GB, Rust 1.100.1. Times on Windows will differ. Build times
use the setup of that day (an empty build folder for each task, `CARGO_PROFILE_DEV_DEBUG=0`; today: `tools/worktree.py`) and
are single runs, so read them as about ±20 %. Program times are medians of a release build.

![What an agent waits for in a fresh build folder](agent-task.svg)

## Done (2026-12-26)

Same machine for before and after (Linux, 4 cores), unless it says Windows. A single run is within about 20 %.

| Issue | Change | Before | After |
|---|---|---|---|
| 1 | `tools/worktree.py` links the compiled libraries into a new worktree: all tests from nothing | 684 s | 464 s |
| 1 | The same: the first build of the app; the first `cargo check` | not measured on its own; 65 s | 157 s; 39 s |
| 1 | Cloud session with `tools/worktree.py --libraries` in the setup script (270 s, once in about two days): the app; then all tests | 434 s | 204 s; 279 s |
| 2, 3, 6, 12 | Settings of libraries and debug info, `crates/features`, smaller functions in `argos-ops`: the app from nothing | 1,209 s | 743 s |
| 2, 3 | The five build and test steps of a task from nothing | 2,774 s | 1,426 s |
| 2 | `ops` after an edit: `third-party/clap_derive` without the update code | 29 s | 18 to 20 s |
| 12 | `calc` and `fit` after an edit: the Fourier library compiled once, in `crates/fft` | 27 s, 15 s | 21 s, 9 s |
| 11 | One integration test program per crate (276 to 18 programs): build all tests | 328 s | 239 s |
| 11 | The same: disk space; build again after an edit in `core` | 6.3 GB, 24.5 s | 4.2 GB, 13.3 s |
| 2, 3 | Of these five steps: compiling the tests of `calc`; of `cli` | 160 s, 753 s | 61 s, 33 s |
| | `analyze_bridge`: command line and tool list built once per process | 112 to 139 s | 1.3 s |
| | Origin cases of `core` on all cores | 35 s | 3.3 s |
| | `apply_cell_format` copies no list: unit tests of `core` | 5.6 s | 2.1 s |
| | Starting values of the fitting functions: `Curve` in `argos-expr` computes only what a changed parameter changes. All 235 functions on 32 small data sets each, in the release build; the slowest call (ECS, 14 points) | 64.6 s; 1.57 s | 6.4 s; 0.08 s |
| 10 | Thin lines are blended without the pipeline of `tiny-skia` (`third-party/tiny-skia`): one line of 200,000 points, same pixels | 616 ms | 85 ms |
| | Lowess and Loess of 20,000 points: the nearest points come from a window in X order, on all cores (same bits); 100,000 points took over 80 s | 3.1 s; 3.4 s | 0.2 s; 0.2 s |
| | Intersections of two curves of 100,000 points: groups of segments that lie elsewhere are passed over (same points) | 17.9 s | 0.13 s |
| | Smoothing B-spline: 3,000 points; 10,000 points (rows of the penalty in the order of their first column; the last digit can differ) | 2.3 s; over 120 s | 0.03 s; 0.15 s |
| | Fits of many points on all cores: ExpDec3, 100,000 points; Voigt, 10,000 points (same report) | 17.5 s; 0.53 s | 1.4 s; 0.25 s |
| | Dickey-Fuller test of 100,000 points: the numbers of lags share one table of products (same bits) | 15.5 s | 0.93 s |
| | Random forest of 100,000 rows, 4 predictors, 10 trees: rows sorted once for each predictor, predictions on all cores (same bits) | 4.2 s | 1.8 s |
| | Contour of a smooth 2000 x 2000 matrix: cells of a row in one band are one block. PNG; PDF; size of the PDF (0.02 % of the pixels differ, by 1 of 255) | 6.6 s; 18.1 s; 43.6 MB | 1.8 s; 3.8 s; 8.8 MB |
| | Noisy heat map of 2000 x 2000 cells: one picture instead of over a million blocks (from 200,000 blocks on). PNG; PDF | an error | 1.9 s; 2.0 s |
| | Reordering 99 formatted columns of 10,000 rows, dev profile: a format is written as text only when it differs from the one before | 1.7 s | 0.9 s |
| | Our own crates are not optimised in the dev profile, but `calc`, `expr`, `fft` and `fit` are: the tests of `core` ready after an edit there; of `plot` | 18 s; 4.3 s | 8 s; 1.9 s |
| | The same: the app and the tests of `core`, `io`, `plot`, `ops` and `app` for the first time | 628 s | 337 s |
| | The same, the price: all tests of the app, all tests of `core` (GitHub, which runs them all, keeps optimising) | 171 s; 8.6 s | 283 s; 12.8 s |
| | `check.py` after an edit in the app, tests compiled too: only the changed files are formatted | 13.0 s | 5.5 s |
| | One named test (`features` kept equal for all test programs) | 30 s | 9 s |
| | GitHub before a merge: tests in five jobs at the same time | 10 to 11 min | 6.5 min |
| | The finished app (`dist` profile, zip): Windows; Mac with an Apple chip; with an Intel chip | not measured (Linux: 24.9, now 22.8 MB) | 22.5; 19.5; 21.7 MB |
| 7 | Only columns in view are drawn (T828) | 208 ms per frame at 500 columns | not measured yet |

`tools/check.py` (issue 5) checks only the crates that changed and prints a few lines instead of up to 1.6 MB.

What did not help, so nobody tries it again: threads round the automatic search in the `expsmooth` test (13.1 s, then 13.2 to 13.6 s); a tool that
picks the tests by the functions that changed (dropped for `check.py`). One program per crate costs a second when one test file of `calc` changes
(0.2 s before, 1.2 s after).
`lto = "off"` for the dev profile (the widest bar in the build graph of `argos-ops`): an edit in `core` 21 to 26 s, then 15 to 16 s until the app is built,
but the test program of the app after an edit 16 s, then 23 to 27 s, and the tests of `core` from nothing 138 s, then 213 s. `opt-level = "s"` for the
app crate in the release build: 4.7 MB less to download, but redrawing a line of 50,000 points took 417 ms instead of 221.

Windows (GitHub's machine, incremental): the app from nothing 836 s; the app after an edit in `core` 26 to 36 s, `ops` 10 to 36 s, `app` 7 to 10 s.

What is open, by the time it takes in the release build (100,000 points, 4 cores): column graphs with many bars as PNG (18 s; the painter walks all bars on
every scan line), parallel plots (7.6 s), orthogonal regression (6.5 s), gridding of
20,000 points with Shepard and Renka-Cline (9 and 8 s), noisy contour maps. Updates as a patch from the previous version would be 5 to 17 times smaller (0.7 instead of 12.7 MB for the command line).

## The short version (before)

- **Small edits already rebuild quickly** (5 to 31 s). **A fresh build folder does not: about 20 minutes** of compiling
  before every test has been built. The task instructions give every task a fresh folder.
- One generated function in `argos-ops` is the largest single compile cost.
- Building or testing with a different `-p` compiles the Argos crates a second time.

## Tier list

| Tier | # | Issue | Measured | Flame graph |
|---|---|---|---|---|
| **S** | 1 | Every task starts with an empty build folder | 1,195 s of compiling | [agent-task](agent-task.svg), [build-clean](build-clean.svg) |
| **S** | 2 | One `clap` function dominates `argos-ops` | crate 162 s; function about 75 s of optimiser time | [build-argos-ops](build-argos-ops.svg) |
| **S** | 3 | `-p argos-cli` recompiles what `-p argos-app` built | part of a 305 s step | [agent-task](agent-task.svg) |
| **A** | 4 | The app's UI tests are slow, and the checklist runs them twice | 139 s per run | [app-tests](app-tests.svg) |
| **A** | 5 | Nothing tells an agent which tests a change needs | 43 s to rebuild all tests after a `core` edit, then all run | |
| **A** | 6 | Default settings fill the disk | 52.5 GB for 211 test programs, then the build failed | |
| **A** | 7 | Wide worksheets draw every column in every frame | 208 ms per frame at 500 columns | [app-wide-sheet](app-wide-sheet.svg) |
| done | 8 | Any edit redraws every open graph (fixed, T827) | was 32 ms with 6 small graphs; now 1.3 ms, about as idle | [app-edit-redraws-graphs](app-edit-redraws-graphs.svg) |
| **B** | 9 | PNG export of long curves | 1.6 s | [app-export-png](app-export-png.svg) |
| **B** | 10 | Drawing dense graphs blocks the window | 86 to 211 ms per redraw | [line](app-redraw-line.svg), [scatter](app-redraw-scatter.svg) |
| **B** | 11 | 263 separate integration test programs | 83 in `cli`, 87 in `calc` | |
| **B** | 12 | Big crates compile slowly from nothing | `core` 90 s, `io` 82 s, `calc` 66 s | [build-clean](build-clean.svg) |
| **C** | 13 | Done (T831): text import splits every line into separate strings | before 0.6 s for 300,000 rows; see below | |
| **C** | 14 | Formula columns are evaluated on one thread | 15 ms for 10 columns of 50,000 rows | |
| **C** | 15 | Saving is nearly all compression | 0.19 s for 3 million values | |

Tiers: **S** costs an agent minutes per task. **A** costs minutes across a day, or makes the program feel stuck.
**B** is noticeable. **C** is small; leave it until the rest is done.

## Build and test issues

### 1. Every task starts with an empty build folder (S)

| First compile, one after another in the same folder | Seconds |
|---|---|
| `cargo build -p argos-app` | 513 |
| `cargo test -p argos-calc --no-run` | 65 |
| `cargo test -p argos-cli --no-run` | 305 |
| `cargo test -p argos-app --no-run` | 120 |
| `cargo test --workspace --no-run` | 192 |

The same folder once it is warm, after a one-line edit:

| Edit in | `cargo build -p argos-app` | `cargo check -p argos-app` |
|---|---|---|
| `app` | 23 s | 1.5 s |
| `core` | 31 s | 6 s |
| `plot` | 9 s | not measured |
| `ops` | 5 s | not measured |

- In the first build, library crates are two thirds of the compile work (1,028 of 1,535 s summed over cores). They are the
  same for every task.
- **Cause:** `docs/tasks/README.md` steps 2 and 7 and `HANDOFF.md` ("Verification and completion") tell each task to use
  its own `CARGO_TARGET_DIR` and to clean it afterwards.
- **Look at:** reusing compiled libraries between worktrees. Observed here: a second worktree at the same commit, pointed
  at an already built folder, compiled nothing. Two agents building in one folder at once wait for each other's lock.

### 2. One `clap` function dominates `argos-ops` (S)

- `argos-ops` has 12,100 lines but takes 162 s (199 s with default debug info), the longest of all crates. 153 s of it is
  code generation. The app cannot be linked until it is done.
- **Cause:** `AnalyzeTool` in `crates/ops/src/args.rs` (line 2018, 593 `#[arg]` fields). Its derived `augment_subcommands`
  took 37.6 s of LLVM function passes and its twin `augment_subcommands_for_update` 38.0 s. The next function took 0.5 s.
  Most of the time is in the SROA and MemCpyOpt passes, as expected for one enormous function.
- No code in the repository calls clap's update functions, so the twin looks unused.
- After small edits this costs little (2 to 4 s), because it is cached. It hurts in fresh folders, CI and installs.
- **Look at:** splitting the enum's fields into separate `Args` structs, or a lower optimisation level for this crate.
  The option names, help text and MCP schemas must stay the same.
- In the flame graph `LLVM_thinlto` and `finish_ongoing_codegen` are threads waiting for `codegen_module_perform_lto`; do
  not add them up.

### 3. A different `-p` compiles the Argos crates again (S)

- After `cargo build -p argos-app`, `cargo test -p argos-cli` compiled `calc`, `fit`, `core`, `plot`, `io` and `ops` again,
  including issue 2. `cargo test -p argos-calc` makes a third copy of `calc`.
- **Cause:** Cargo turns on the library features that the selected packages need, and the sets differ. For example `serde`
  has `rc` in one and not the other; `smallvec`, `syn`, `rustix` and `ttf-parser` differ too. Everything above them is rebuilt.
- The advice to "run only the crate you changed" (`HANDOFF.md`) runs straight into this.
- How much of the 305 s is the repeat was not measured separately.
- **Check:** `cargo tree -p argos-app -e normal -f '{p} [{f}]'` against the same for `argos-cli`.
- **Look at:** making the feature sets equal for every selection.

### 4. The app's UI tests (A)

- 2,007 tests take 139 s on 4 cores (613 s added up). The median is 0.2 s; the 20 slowest are only 14 % of the total, so
  there is no single bad test. The slowest is `object_classic_colors::all_24_lines_reach_...` at 12.4 s.
- The time goes to drawing whole application frames: the worksheet grid 31 %, toolbars 14 %, graph pictures 11 %.
- The checklist in `HANDOFF.md` runs these tests in `cargo nextest run --workspace` and again in `cargo test -p argos-app`.
  The second run has a reason (shared state in one process, see `LESSONS.md`); running them twice is still 2 full runs.
- Fixing 7 may speed these up too (8 is done).
- **Check:** `cargo test -p argos-app`. For time per test: `RUSTC_BOOTSTRAP=1 cargo test -p argos-app -- -Z unstable-options --report-time`.

### 5. No way to pick the tests a change needs (A)

- The checks before a merge are always the whole workspace. Nothing maps changed files to the crates and tests they affect.
- What depends on what: `expr`, `calc` and `fit` → `core` → `io`, `plot` → `ops` → `cli`, `mcp` → `app`. An edit in `cli` can
  only affect `cli`; an edit in `core` can affect nearly all.
- `cargo check` is 5 to 15 times quicker than a build, and is not mentioned as the first step while working.

### 6. Default settings fill the disk (A)

- `cargo test --workspace --no-run` with default settings wrote 59 GB and failed with "No space left on device". 211 test
  programs took 52.5 GB, about 250 MB each, because `[profile.dev]` keeps full debug info.
- With `CARGO_PROFILE_DEV_DEBUG=0` the whole folder was 12 GB, and the app built in 513 s instead of 647 s.
- That setting is in CI and in `docs/tasks/README.md`, but not in `Cargo.toml`, nor in the commands in `HANDOFF.md`.

### 11. 263 integration test programs (B)

- Each file in `crates/*/tests/` becomes a program of its own that is compiled and linked: `calc` 87, `cli` 83, `core` 32,
  `fit` 21, `io` 17, `mcp` 12, `expr` 6, `plot` 5.
- With debug info off, relinking them after an edit is cheap (about 0.2 to 0.5 s each). They count in fresh folders and on disk.

### 12. Big crates from nothing (B)

- `core` 90 s, `io` 82 s, `calc` 66 s, `app` 40 s, `plot` 31 s, almost all code generation. `core` also waits for `calc`
  and `fit`, so much of this happens one after another.
- After a `core` edit, compiling `core`'s own unit tests takes 33 s and is the longest part of rebuilding all tests.

## Program issues

### 7. Wide worksheets (A)

- 500 columns: 208 ms per frame, about 5 frames a second. 10 columns with 50,000 rows: 2.6 ms.
- **Cause:** `grid::show` (`crates/app/src/grid.rs`) loops over every column that is not hidden, and `body_cell` lays out its
  text, also for columns far outside the window. Rows are already limited to those in view.
- About a quarter of the 208 ms is `accesskit_consumer`, which belongs to the test harness and not to the program.

### 8. Any edit redraws every open graph (done, T827)

- Changing one cell in a workbook that no graph uses redrew all six graphs on screen: `graph_view::show` redrew
  whenever `doc.revision()` changed.
- Now a picture is drawn again only when something it shows changed
  ([docs/tasks/T827-redraw-only-changed.md](../tasks/T827-redraw-only-changed.md)).
- `edit_unrelated_graphs`, release, medians of 3 runs on a loaded 4-core machine: **41.5 to 42.2 ms before, 1.23
  to 1.31 ms after** (the first measurement above, on 2026-12-25, was 32 ms).
- A redraw itself costs what it did: about half is reading back SVG text (`raster::parse_tree`), a third laying
  out the labels. The [flame graph](app-edit-redraws-graphs.svg) is from before.

### 9. PNG export of long curves (B)

- 4 curves of 50,000 points at 300 dpi: 1.6 s. The same graph as SVG takes 13 ms and as PDF 101 ms.
- 91 % is `tiny_skia` filling the outline of the stroked curve, each curve being one very long path. Compressing the PNG is 2 %.

### 10. Drawing dense graphs (B)

| Graph | Time per redraw |
|---|---|
| Line, 4 × 1,000 points | 10 ms |
| Line, 4 × 50,000 points | 175 ms |
| Line, 2 × 500,000 points | 137 ms |
| Scatter, 4 × 10,000 points | 86 ms |
| Scatter, 1 × 100,000 points | 211 ms |

- This runs on the window's own thread, so the program does not respond meanwhile, and every change of what such a graph shows triggers it.
- Lines: 78 % is painting thin lines in `tiny_skia`. Points closer than 0.05 pt are already merged (`DECIMATE_PT` in
  `crates/plot/src/plots.rs`). Scatter: half is filling the symbols one by one.

### 13 to 15. Small ones (C)

- **Text import (done, T831):** 71 % of `argos import` on a 300,000-row CSV was `ascii::parse_block`; more than half of
  that was `ascii::analyze`, which finds the layout and split every line of the file into separate strings
  (`crates/io/src/ascii.rs`). The fields are now slices of the file's text, and only cells stored as text are
  allocated. `parse_ascii` alone on 300,000 rows of 6 columns, release build, median of 7 runs on a shared machine
  (other files than the one of the 0.6 s above):

  | File | Before | After |
  |---|---|---|
  | comma | 0.77 s | 0.21 s |
  | tab | 0.78 s | 0.23 s |
  | space | 0.72 s | 0.23 s |
  | every field quoted | 0.78 s | 0.49 s |
  | with date columns | 1.11 s | 0.51 s |
  | numbers and text | 0.92 s | 0.32 s |
  | decimal commas | 0.75 s | 0.24 s |
- **Formulas:** 97 % is `Expr::eval_rows_seeded`, row by row (`crates/expr/src/eval.rs`); 42 % is the sine in the test formula.
- **Saving `.argos`:** 95 % is compression, already on several threads (T426).

## Already fast: leave alone

| What | Time |
|---|---|
| Editing one cell, 50,000 rows × 10 columns, without drawing | 0.02 ms |
| The same in a project of 40 books | 0.9 ms |
| A frame with nothing changed: 12 graphs open / one large sheet | 1 ms / 2.6 ms |
| Opening a 3-million-value project, `.argos` or `.opj` | 70 ms |
| Starting the command line (`argos --help`) | 9 ms |

Undo keeps copies of the whole project, which looks expensive in the code but is not: the copies share their data.

## Not measured

Windows and macOS; Clippy; `cargo nextest`; the test run times of `core`, `io`, `plot`, `fit`, `mcp` and `ops`; CI; the real
window with a graphics card; memory use; matrix windows.

## Measure again

Build times: use a new folder and `--timings` (the report is in `<folder>/cargo-timings/`).

```sh
CARGO_TARGET_DIR=target/perf CARGO_PROFILE_DEV_DEBUG=0 cargo build -p argos-app --timings
```

Program times: [speed.rs](speed.rs) holds the scenarios. It is not part of the build; its first lines say where to copy it.

```sh
ARGOS_SPEED=frame_wide_sheet cargo test --release -p argos-app -- --ignored --nocapture speed::scenarios
```

Without `ARGOS_SPEED` it runs all of them (about a minute). For a flame graph, build with
`CARGO_PROFILE_RELEASE_DEBUG=line-tables-only`, record the test program with
`perf record -e cpu-clock -F 199 --call-graph dwarf,65528`, and draw it with `inferno`.

The `.svg` flame graphs can be clicked and searched when opened in a browser. Width is time. The program graphs leave out
`egui`'s own frames between two Argos functions.
