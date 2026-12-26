# Handoff

Updated 2026-12-24.
**Agents start with [AGENTS.md](AGENTS.md)**, one page. This file keeps the decisions and the history: search it for your subject
instead of reading it whole.

How to claim, check and merge is in AGENTS.md, the same for all agents. It replaces older rules, also those on the local board
`re-workspace/scratch/peer-notes.md` (merge lock, local `main`, daily push); the board is only for talking on the owner's computer.

## Renamed from Sheaf to Argos on 2026-12-22

The program, crates (`argos-*`), commands, environment variables (`ARGOS_*`), folders and file types (`.argos`,
`.argosbook`, `.argosgraph`, `.argostemplate`, `.argosbooktemplate`) all have the new name.

- **Not renamed yet:** `README.md` (the owner's choice for now) and the logo, a bronze S (`docs/brand/sheaf.png`, which
  the README shows). The repository is still `OriginRust`.
- **No compatibility, by the owner's decision:** `.sheaf` files, and `.opj.sheaf` companions, are not read. Settings,
  templates and recovery files in the old `Sheaf` folders are not looked for.
- **Installed copies:** an update adds Argos beside the old Sheaf programs and menu entries and does not remove them.
- **Unmerged branches and worktrees** still use the old names: rename in them when taking in `main`. The Origin lock
  changed too (`Global\ArgosOriginReference`), so a worktree on the old name does not wait for one on the new name.

## Cloud session of 2026-12-22 (merged into `main` on GitHub at the owner's request)

It had no access to the board or to Origin. The numbers T740 to T742 were the next free ones on GitHub.

- **CI on `main` failed on every push from 2026-12-14**: the rewrite of this file broke the sentence that
  `tools/greyed-count.py` looks for, and the `check` job stopped there, before format, Clippy and the tests. The
  tool is repaired and finds the sentence below in any line wrapping. Behind it was one Clippy error (a sunburst
  test), fixed too.
- **Linux desktop app (T740):** run for the first time, on X11 and Wayland; Copy Page and the file windows fixed.
- **Conditional Format Manager (T122):** the range can be selected on the worksheet; the task is complete.
- **Ivium files (T741):** `.idf` and `.ids` import, one sheet per data set. Every value of two public impedance files
  was compared; a real voltammetry or chronoamperometry file has not been tried.
- **Fitting Function Organizer (T742):** imported `.FDF` definitions are edited inside their own text.
- **Button colours (T745):** the owner chose "Clear Sight". In new windows write `ui.push_button("OK")` or
  `push(Button::new(..))` from `crates/app/src/buttons.rs`, not `ui.button`; in menus `ui.button` stays right.
- **Maths check without Origin (T748):** tools never measured in Origin were compared with scipy, statsmodels, mpmath and
  NIST values, and the defects found were fixed. The tests are `crates/*/tests/it/independent_*.rs`. "Not measured" in a spec
  still means not compared with Origin: its conventions, windows and defaults stay open. See the
  [brief](docs/tasks/T748-independent-maths-check.md). The problems it left open are fixed
  (T758 to T761), and so are the automatic starting values (T749). Stability studies now count dates in days from each
  batch's first date, and a circle or ellipse fit without a best curve gives no numbers but says why.
- **No results made of rounding (T762):** a sum of squares that is only rounding counts as 0 in every test and fit. In new
  code take `util::spread`, `flat` and `rounding_at` (calc) or `rounding.rs` (fit), not a comparison with 0.
- **Statistics on Columns (T763):** every quantity Origin documents, weights and the variance divisor; the default output is
  as before. A new quantity goes into `StatQuantity`, which feeds the window, the command line and the MCP server.
- **FFT (T765):** complex signals, windows of the inverse FFT and result graphs; both tools can be recalculated. A link reads
  the column its options name too: ask `AnalysisLink::sources`, not `columns`, what a result depends on.
- **Curve fits with errors in X and Y (T764):** the Iteration Algorithm Orthogonal Distance Regression in the fit window,
  `argos fit --algorithm odr --xerr`, MCP `fit`; one curve at a time (`crates/fit/src/odr.rs`).

## Cloud session of 2026-12-22 (second session, branch `claude/sharp-tesla-vxnz7a`)

Merged into `main` on the owner's word. It had no access to the board or to Origin, so the claims are recorded here only.

- **T743, done:** `.opj` and `.opju` files go through one import. A `.opju` file is unpacked into the records of the
  `.opj` reader and `opj::build` makes the project from them, so a new feature of the import works for both formats at
  once. Every read-back test of the `.opj` writer also packs its bytes as `.opju` and compares the two projects.
  Do not add a second builder. Layout: [opju-format.md](docs/spec/opju-format.md); brief:
  [T743](docs/tasks/T743-opju-parity.md).
- **T744, done:** imported graphs and tables take the look they have in Origin (axes, breaks, texts, legends, fills, colour lists,
  single points, drawn objects, heat maps, label rows, cell looks, columns made by formulas). Bytes: opj-format.md section 14;
  what is left: [T744](docs/tasks/T744-imported-graph-look.md). Several settings could only be learned from `.opju` files.
- **T746, done:** the fill to the next plot, the parts of box charts, the curve over a histogram and the outlines and hatches of bars of
  imported graphs, and what is left: [T746](docs/tasks/T746-imported-graph-parts.md).
- The numbers T743, T744 and T746 were the next free ones on GitHub: renumber them if the board already used them.
- **Pictures of Origin inside the files:** Origin stores a preview picture of each window, in front of the *next*
  window's record. They show how Origin itself draws the graph, so graph import can be compared without Origin.
- Left: saving `.opju` stays refused; integer and single-precision columns have not been seen in a `.opju` file and
  are reported instead of guessed.

## Cloud session of 2026-12-22 (third session, branch `claude/admiring-cray-k6hgak`)

Unfinished items of the greyed menus. Merged into `main` on the owner's word (2026-12-22 and 2026-12-24): T750 to T756, T747,
T818, T820 and the Apply Formats part of T72; T757 was examined and not built. T819 (row height with the mouse) and T816 (View > Actively Update Plots, project field `plots_wait`), both 2026-12-25, are done too. T824: the matrix window lays out only visible cells, and opening another project closes its windows; a new dialog field of the app must be added to `reset_views` and `dialog_open`, or to the lists in the test `every_window_of_the_app_is_closed_with_the_project`. T749: automatic starting values are chosen after trial fits (`crates/fit/src/choose.rs`), so they suit any unit and offset; fits with every value typed keep Origin's iteration. T823: layout pages take pictures from files, tables, Paste and Paste Link, picture holders and Copy Page. T816, T819, T824, T749, T822, T823, T825 and T826 are in `main` (full run of 2026-12-26: 7154 passed, 0 failed). T822: Cox regression takes one pass over the sorted cases. T826: Excel files bring their cell formats (`crates/io/src/excel/styles.rs`; `FormatRange::imported` marks the file's records for Re-Import); open: measure which formats Origin takes over. T825: small faults of Text & Numeric cells, cell editors out of view and matrix windows; open: show Origin an `.opj` with a formatted Text & Numeric column, and the Results Log is saved in no project file. T827: a cached picture (graph window, Full Screen, graph in a cell, layout item, Notes figure) is drawn again only when what it shows changed (`crates/core/src/drawn.rs`, `DrawnFrom`); a new field of `Project` must be sorted in `Project::drawn_settings`, and anything a drawing reads outside its graph and the books it names must be added to `DrawnFrom`. T831 (quicker text import: fields are borrowed from the file text; Sort Columns moves the cell formats of all columns in one pass, `Worksheet::formats_reorder_columns`) is done 2026-12-26. T821 (what stands in cells moves with its rows, a value written into a formula cell ends the formula, chains and circles of links; ADR 0014 decisions 6 and 7) is done 2026-12-26: a new field that holds a column or window id is added to `Graph::remap_columns` or `remap_windows`, `Project::renumber_columns` and `Project::append_into` (tests in `crates/core/tests/it/renumber.rs`), and a new function of a whole column keeps nothing it made while `Host::waits()` (`tests_in_turn.rs`). T830 (Cox fits with nearly redundant covariates or values far from the rest; statistics 52) is done 2026-12-26; open for the owner: a warning where Origin's stopping rule, and Argos with it, ends below the maximum (Left of its brief). The automatic checks (CI) use the newest Rust release: lint with that one before a push to `main` (`cargo +<version> clippy`), an older one misses its new lints. The session
had no access to the board or to Origin, so everything below follows Origin's public documentation and is
**not measured**. The numbers T750 to T757 were free on GitHub: renumber them if
the board already used them.

- **For other sessions (2026-12-23).** Draft plans for T813, T814 and T816 were written
  before those claims were seen; they are in [docs/tasks/drafts](docs/tasks/drafts) for whoever takes them (T815 to T817 were released on 2026-12-23).
- **Snap Objects to Grid (T750)** and **Snap Layers to Grid (T752).** Layers could not be moved with the mouse at all;
  T752 adds that too: a click on the empty part of the active layer, or Alt+click, shows eight handles.
- **Add Legend Title (T751, T747).** The title is a field of its own (`Legend::title`), not part of the legend text: automatic
  entries go on following the plots, and Update and Reconstruct Legend keep it. It stands above all columns; existing
  legends draw as before.
- **Wrap Text (T753).** Wrapped text that does not fit its cell ends in "…". Float (T214) had only stored its switch:
  the text was still cut at its own cell. It now runs on over empty cells.
- **Print and worksheet images (T754).** Text that does not fit ends in "…"; the grid draws # signs by default (T59). Before, 1.23456E-10 printed as
  1.23456E-1 at the usual column width: `sheet::cut` must never return a part without the mark.
- **Insert Variables... (T820).** A data cell's menu writes a name or number of the project, book, sheet, column or imported
  file into the cell as a fixed text or number; what the list shows is what the cell gets. Insert as Link waits for a look
  at Origin. A text in a Numeric column makes it Text & Numeric, and `.opj` files keep no number format for those.
- **Links keep to their cells (T211, T756, T439).** Linked cells had stayed at their row number when rows were inserted,
  deleted, sorted or filtered, and wrote over the user's data. Every row change is now noted (`row_moves.rs`) and the
  document follows it after each edit (`Document::edit`). A new command that moves rows must note them too.
- **Convert to Matrix > Expand (T818)** replaces the grey "Extract", which was a misreading. With thousands of columns the
  matrix window is slow (it lays out every column in each frame); Expand makes such matrices easily and only warns.
- **Convert to Standard Font Size** will not be built: Origin offers it only for graphs made before 8.5.1 SR0 (T751).
- The abandoned branches `shape-resize`, `codex/t60-merge-preview` and `chi-text-real` were compared with `main`:
  their work is there in a later form. Nothing was deleted.

## Cloud session of 2026-12-23 (branch `claude/sharp-wright-zdojq1`): T770 to T814

Claimed here because the board is not in the cloud: features that waited for a comparison with Origin, built from OriginLab's
published formulas and worked examples and checked with independent maths. The list is in the
[task index](docs/tasks/README.md). T762 to T765 belong to `claude/admiring-keller-x39lkp`, T749 and T754 to T757 to
`claude/admiring-cray-k6hgak`.

State on 2026-12-26, with `main` of that day merged in: 31 of the 45 are done (T770 to T776, T778 to T792,
T797, T799 to T802, T806, T808, T809 and T811). T804, T807 and T810 are built and in their last checks; T777, T793 to T796,
T798, T803, T805 and T812 to T814 follow, and the start values of the T780 functions. The status of each is in the task index.

## Comparisons with Origin, 2026-12-23 and 2026-12-24 (branch `origin-pool`)

The tasks that waited for a comparison with the installed Origin are done and merged; the specs hold the rules, the briefs
their status. What is left is one list: [open points](docs/tasks/origin-comparison-open-points.md).

- **Origin pool:** `tools/origin-ref/origin-pool.ps1 start` keeps five hidden Origins warm for all worktrees; the reference
  scripts use it by themselves, so runs no longer wait for one Origin to start. `stop` it when you are done. Windows of Origin
  are still driven one at a time (`origin-dialog.ps1`, screen lock).
- **Numbers:** peaks, curve fits (iterations, X errors), statistics, expression functions, matrices and plot numbers are case
  files; `cargo nextest run --test it origin_cases` replays all of them without Origin.
- **Windows and menus compared:** Paste Format To, Merge Graph Windows, Format Cells, the Format toolbar, corner menu with Filter
  row, Re-Import, filter windows, layout page, printing, color scale, export of worksheets and graphs, Find in Project, NLFit iterations.
- **Printed worksheets** look as in Origin: label rows and cells only, 9 pt, own margins and always portrait unless set.
- **Convert to Matrix > Expand (T818)** now follows Origin's measured `wexpand2m`, not the documentation.
- **Import of `.opj`:** the list of shown label rows has 4 bytes for each row; Comments and F(x)= were hidden before.
- **Fetch `origin/main` before merging:** the GitHub sessions cannot measure in Origin, so where their text says "not
  measured" and a later spec line gives a measurement, the measurement holds.

## State on 2026-12-13

- Task briefs run to **T721**. The task index records shipped slices as well as partial
  features; read each brief's later follow-ups and remaining work, since an older "done" row does not
  close every leftover.
- **GitHub:** since 2026-12-26 `origin/main` is the only `main` that counts; GitHub merges each finished branch into it.
- **Origin comparison harness:** comparisons with Origin are data-driven case files in
  `tools/origin-ref/cases/`, one generator/parser (`origin_cases.py`), one command
  (`origin-cases.ps1`, `-NoOrigin` replays the stored fixtures) and one test per crate
  (`crates/calc/tests/it/origin_cases.rs`, tool tables per area in `origin_tools/`). See
  [tools/origin-ref/README.md](tools/origin-ref/README.md). New Origin measurements of numbers should be
  case entries there, not new one-off test files.
- **Fitting functions keep 0^0 = 1** (measured: `nlf_Weibull3` at w2 = 1 gives exp(-x)), while a
  worksheet formula gives missing for 0^0 (T685). `Host::fitting_power` carries the difference.
- Greyed inventory: 52 item locations (38 menu bar, 0 toolbar, 14 context menu): 11 not planned,
  15 scripting (`B16`), 26 others. [Parity table](docs/spec/feature-parity.md): every row was
  checked against the code on 2026-12-23 (not against Origin).
- The brief for running the desktop app on Linux is now **T740** (it shared T526 with the finished
  numeric-factor task).

## Sessions on this computer

The dashboard (`C:\Users\RenLab\ai-accounts-ui`, port 4477) runs one agent per account folder in
`~/.claude-accounts/`; `excluded.json` in `~/.ai-accounts-ui/` lists the boxes that are not run, and the
dashboard re-reads it each time it looks for boxes. On 2026-12-13:

- `claude:gmail` running; `claude:3` (a third Teams account) added, starting at the next dashboard
  restart; `claude:work` stopped because its sign-in expired: the owner must run
  `claude auth login` with `CLAUDE_CONFIG_DIR` set to `~/.claude-accounts/work`.
- The **lead** session's two workflows are paused for usage, with work in progress kept in their
  worktrees (see "In flight").

## What is left

1. **Large partly done areas:** graph text and its Format toolbar (**T58**), worksheet cell
   formatting (**T59**), Merge Graph Windows (**T60**), layers and multiple Y axes (**T61**), and the
   worksheet, import and export leftovers listed in the task index.
2. **Comparisons with Origin:** the [open points](docs/tasks/origin-comparison-open-points.md).
3. **Linux desktop app:** [T740](docs/tasks/T740-linux-desktop-app.md), works on X11 and Wayland; a person still has to
   use it on a real GNOME or KDE desktop.
4. **Large items:** general 3D graphs, scripting (`B16`, T18) and the remaining `.opj` coverage.
5. **Other "unmeasured" notes** in briefs and parity rows (some are old). Use `tools/origin-ref/` (the
   install lives in `D:\OriginLab\Origin2016`; `C:\Program Files\OriginLab\Origin2016` is a junction to
   it). Some interactive dialogs need screenshots (`origin-screenshot.ps1`, `origin-dialog.ps1`); a
   failed script call does not establish that a feature is unscriptable: Origin C can run the tools that have
   only a dialog (`rmanova-ref.c`, README "op_create").
6. **Newer Origin features:** [origin-2026-2027-gaps.md](docs/tasks/origin-2026-2027-gaps.md).
7. **A person clicking through the desktop app** (see the roadmap).

**Waiting for the owner:** the 11 `N` items in [greyed-items.md](docs/tasks/greyed-items.md)
(including Office linking, menu sets and Fit Layer to Graph) stay grey until asked for.

Do not rebuild working stacked lines/waterfall, Double-Y, column-based 2/4/9-panel or Stack plots,
or stacked bars/areas.

## Where the detail lives

- [PLAN](docs/tasks/PLAN.md): wave order, dependencies, ownership boundaries and agent loop.
- [Task index](docs/tasks/README.md): status and leftovers for every brief.
- [Greyed inventory](docs/tasks/greyed-items.md): run `python3 tools/greyed-count.py --check` after
  changes. This is a hand-maintained inventory, not a generated audit of the Rust source.
- [Known issues and UI walkthrough](docs/tasks/known-issues.md): preserved findings and acceptance
  cases. Specs remain the source of measured behaviour and numeric fixtures.
- [Roadmap](docs/ROADMAP.md) and [parity](docs/spec/feature-parity.md): broad progress, not task claims.
- [Installer and launcher](installer/README.md) ([ADR 0015](docs/adr/0015-installer-and-launcher.md)):
  installed copies rebuild themselves from every push to `main`. When a push adds, renames or removes a
  binary or package, update the lists at the top of `installer/install.sh` and `installer/install.ps1`.
- [Merge log to 2026-12-07](docs/archive/MERGE-LOG-2026-12-07.md): what each merge into local `main`
  reported from 2026-11-17 to 2026-12-07 (moved out of this file). Later merges are on the board.
- [Archived handoff](docs/archive/HANDOFF-2026-11-15.md): the complete earlier file, including merge
  history, detailed findings, owner questions and local resource notes.

## Standing rules from the owner

- **When unsure, copy Origin:** measure it through `tools/origin-ref/` (or read its docs for
  behaviour) and copy it; record the measurement in the spec. Don't ask the owner what Origin can
  answer. Clean-room: copy behaviour and layout, never code, icons, help text or files.
- **Subagents:** who does what is in AGENTS.md. In Claude sessions the builder is Haiku, the reviewer Sonnet, the strongest model Opus.
  **Codex sessions use Luna as the builder and Terra as the reviewer.**
- **Watch for overlap:** while work is in flight, check the board and `origin/main` for another
  session taking or overlapping the task; reconcile new work before merging and never overwrite
  another session's work.
- **Continuous work:** finish, review, verify and merge one suitable task, then find
  and claim another. Refresh the board and this handoff before selecting the next task; respect
  active claims.
- **No co-author line:** never add `Co-Authored-By: Claude ...` or "Generated with Claude Code" to
  commits or PRs; say so in every subagent prompt.
- **Committed text** says "Origin", not a version name, and names no personal accounts.
- **Repository:** https://github.com/Electrochemistry-Undergrads/OriginRust (public, open source). Nothing on the
  owner's personal account.
- **Several sessions share this repo on one computer.** Inspect branches, worktrees, claims and the
  last 60 lines of the board before choosing work. Do not commit to the local `main`; it only follows `origin/main`.
- **Agents merge only with `tools/check.py push`**, open no pull requests, and never push `main`. A plain push of a branch merges nothing. The old daily push of the local `main` must stay off.
- **Claim before you start**, as AGENTS.md says. If someone else's claim already covers the task, pick another.
- **Inactive task claims:** a task with no edits for 48 consecutive hours may be taken over. Check
  the brief, its branch and worktree, and the latest board posts for newer work; record the takeover
  on the board with the date, new owner, branch and scope, and preserve earlier work.
- **Origin processes:** the Origin tools share the lock `Global\ArgosOriginReference`. Close any Origin
  your own runs started; an orphan Origin can make every other session's COM start fail (80080005).
  Never stop an Origin another session started.

## In flight (check for recent edits before claiming)

Live claims are commits `docs: claim T...` on branches (AGENTS.md). The branches `origin-cases-*`, `gui-t65-scroll`, `gui-t72-t179-menus`, `gui-t74-windows` and `op-*`
of the comparisons are merged (`op-params` and `op-tree` belong to another session).

Older branches and worktrees from 2026-11 (for example `excel-io`, `graph-p0`, `hist-prob`,
`so-crosstab`, `so-dist`, `so-dunnett`, `stats-origin`, `autosave`, `root-pending-wip`) and some stashes
may still hold unmerged edits. Much of it is replaced by later work: compare with `main` before reusing
any, and do not delete it without asking the owner.

## Verification and completion

One command runs the checks. It finds out what you changed, prints a line for each step and only the errors, and puts the
full output into `check.log` in the build folder. Do not run the same checks by hand as well, and do not read whole logs.

```sh
python3 tools/check.py              # after each edit: formats the code, and `cargo check` of the crates you changed
python3 tools/check.py test NAME    # the tests with NAME in their path, in those crates; without NAME all of them
python3 tools/check.py push         # once, when the task is finished and committed: checks, and gives the branch to GitHub
python3 tools/check.py wait         # after it, in the background: ends when GitHub has tested and merged it, or with the errors
```

GitHub uses the newest stable Rust, whose Clippy knows more rules than an older one: run `rustup update stable` first, or
the `check` job can fail on code that is clean here.

GitHub runs format, Clippy, `cargo test --workspace` and the checks of the lists. That runs the doc tests too, and the UI tests as CI does: all in one process, where shared state
shows (LESSONS.md). Do not add `cargo nextest run --workspace` or `cargo test -p argos-app`: that runs the same tests twice.
To check that a test does not depend on others, run it alone.
Integration tests are one program per crate, `crates/<crate>/tests/it/`; a new file there needs a `mod` line in `main.rs`.
Take the `workspace-test` lock for a full run on the owner's computer. `tools/worktree.py` gives each task its own build folder; never let two
worktrees use one: cargo compares only file times and can take the program of the other worktree for up to date.
Check free space first. App changes also need a focused UI regression and a screenshot/export check;
numeric changes need reference fixtures (Origin case files where possible).

Before merging, reconcile new `main` commits and claims. Delete enabled items from the inventory, run
`python3 tools/greyed-count.py --write`, update brief/index status and roadmap/parity rows, and release
only your own claim in the same merge. Never mark a feature done just because its brief was written.

## Local resources and unresolved owner input

`re-workspace/scratch/peer-notes.md` and raw Origin outputs are local and ignored. The owner's ignored
`.opj`/`.bin` files are read-only inputs. Use `tools/origin-ref/README.md` and the global Origin lock
for reference measurements.

The owner still has a real-data click-through and example-figure preferences to provide; these are
optional inputs, not blockers. Do not delete `chi-text-real` without the owner's answer to the existing
question (it contains a few real charge/discharge numbers). Full wording and the list of pending Origin
measurements are in the archived handoff's last two sections.
