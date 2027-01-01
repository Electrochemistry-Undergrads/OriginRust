# Task briefs

Start with [AGENTS.md](../../AGENTS.md). [PLAN](PLAN.md) has the current order: **T58/T59
formatting**, **T60–T62 stacked figures/layers**, then later waves. [Greyed items](greyed-items.md)
assigns every listed disabled entry to a package; `python3 tools/greyed-count.py --check` detects
stale count tables. Writing a brief does not complete its feature.

Each `Txx-*.md` file is one self-contained piece of work: read AGENTS.md and **one**
brief, then start. Do not read `docs/audit/origin-differences-2026-11-12.md` or whole specs up front;
a brief names the exact spec section and audit letter to open only when you need detail.

## How to work a task (applies to every brief)

1. **Claim it before work**, as AGENTS.md says under "Start a task". Existing branches are leads: check their brief, recent edits and
   claims rather than assuming every old branch is active. HANDOFF has the 48-hour rule for takeovers.
2. **Branch and worktree.** `python3 tools/worktree.py <branch>`, then work in the folder it prints. The build folder is
   `target/` there: set no `CARGO_TARGET_DIR` and no `CARGO_PROFILE_*`, or every library is compiled again. Check
   `df -h .` (macOS/Linux) or `df -h /c` (Windows Git Bash) first (LESSONS "Parallel build
   folders fill the disk").
3. **Find code by name, not line number.** Line numbers in the briefs and the audit drift. Use
   Grep for the function, enum or menu label given.
4. **Origin is the reference.** When unsure how something looks or behaves, measure Origin
   with `tools/origin-ref/` (see its README; scripts take the global lock
   `Global\ArgosOriginReference`, one Origin at a time) and copy it. Record each measurement in the
   named spec section. Clean-room rule: copy behaviour and layout, never Origin's code, icons, help
   text or files. Origin outputs go in `re-workspace/scratch/<task>/` (local only).
5. **Tests.** Add tests that guard the behaviour (numbers from Origin become fixtures with
   tolerances, as in `crates/calc/tests/it/origin_*.rs`; name a new file in `main.rs`). App changes: a UI test in
   `crates/app/src/app/ui_tests.rs` and/or `cargo run -p argos-app -- FILE --show ITEM --screenshot
   out.png` (LESSONS "Look at the desktop app without a person").
6. **Checks.** `python3 tools/check.py` after an edit, `python3 tools/check.py test NAME` for the tests beside it, and
   `python3 tools/check.py push` once, when the task is finished (step 7). It prints only the errors. HANDOFF "Verification and completion" has the details.
7. **Merge** as AGENTS.md says under "Merge". When it is merged, remove your worktree with its build folder:
   `git worktree remove FOLDER` (the folder that `tools/worktree.py` printed). Before the push, tick `docs/ROADMAP.md` and
   recount the parity rows with `python3 tools/parity-count.py`. Release only your own claim; keep other sessions' claims and results.
8. **Commits:** Conventional Commits subjects. **Never** add a `Co-Authored-By: Claude` or
   "Generated with Claude Code" line (owner rule); repeat this rule in every subagent prompt.
9. **Subagents:** follow HANDOFF's session-specific rules (Claude: Sonnet/Haiku; Codex:
   Terra/Luna). Give each its own worktree, build folder and named files; repeat the no-co-author
   rule. Coordinate hot files as PLAN describes.

## Brief format

Every brief has: **Status**, **Size** (S < 2 h, M half a day, L several days), **Goal**, **Origin
facts** (what is already measured, with the source), **Where** (files and symbols), **Steps**,
**Done when**, and **Don't** (traps). Keep it that way when you add a brief.

## Current priority briefs

These priority packages retain their individual brief statuses and explicit deferrals; T72 also joins them. The older index below retains implementation history and partial leftovers.

| Brief | Wave | Size | Scope and dependency |
|---|---|---|---|
| [T58](T58-graph-text-formatting.md) | 1, P0 | L | Renderer and graph Format toolbar/shared dispatch published in slices; selected-object font toolbar has all 24 Classic and custom RGB colours, and shared label/title/legend selection editor has installed-family/paired-script insertion plus all 24 Classic and custom RGB colours; documented prime escapes render through the shared text path (7.11); graph font/fill/line and shared text-editor Custom RGB wells share a private profile pool with worksheet controls (7.12); X/Y title context Follow Plot retains fixed RGB and fixed toolbar colours disable it; toolbar states, size steps, Fill/Line targets and the properties dialog measured and matched where Argos has the setting (graphing 7.13; text background, layer selection and in-place editing open); padded inline font names use the measured Arial fallback (7.6); remaining native measurements, special escape aliases and named/project palettes stay open |
| [T59](T59-worksheet-cell-formatting.md) | 1, P0 | L | Cell fonts, styles and colours, shared RGB wells, and Worksheet Properties fonts for Standard, Data, Column Labels, Long Name, Units, Comments, Column Header, Row Header and F(x)=. Text and fill colours cover Data, column labels and both headings. Standard sets data and label text and data fill. Data has Show Missing as Blank, View shares the worksheet corner switches, and Size sets row and column counts, header and body measurements, and the top gap. Miscellaneous has Auto Add Rows, Fit Sheet to Window, Ignore Hidden Rows on Plotting and Analysis, and Resize Cells to Fit Content (GUI 3). Manual data-font edits retain enlarged row heights (GUI 3). Left: other controls, named/project colour lists and native behaviour measurements; vertical alignment awaits a supported worksheet route. Rich Text and Float are separate T208/T214 implementations; Wrap Text is separate (T753). Format Cells also has Rich Text, Float, Disable Editing, Ellipsis and the cell's own Display/Digits, sizes 1..255, and HSL as measured in Origin (2026-12-23). |
| [T60](T60-merge-graphs-layer-management.md) | 2, P0 | L | Merge Graph Windows (dialog, CLI and MCP, manual/Auto preview, source filters and grouping, panel labels and letter/number/Roman enumeration, source graph names, extra grid layers, Common Scale), Layer Management (Arrange with Common Scale and extra grid layers, Size/Position, Link with Align and Custom Formula endpoints, linked-position Units and the reposition-parent switch, Axes with independent facing-edge controls, Display colors, border dimensions, page Drawing Order and Scale Elements), Fit Page to Layers |
| [T61](T61-layers-and-multi-y.md) | 2, P0 | L | Nine Add Layer kinds, insets, Delete Layer, Layer Properties, displaced Y axes and Move to Layer, 3Ys/4Ys templates and Multiple Y Axes (graphing 21). Hide Layer and Hide Other Layers (21.13–14), New Layer (Axes) preset dialog (21.15), layer-icon switches (21.16) and Layer Management Add with scale selection and linked parent (21.17). User Defined, Auto Offset and Custom Formula endpoint links in New Layer (Axes) (21.15). Stock multi-Y legend spacing and membership (21.12). Custom Formula and Discrete scales in Layer Management Add (21.17). Done 2026-11-24 |
| [T62](T62-stack-offset-leftovers.md) | 2, P0 | M | Offset Grouped Data/Cumulative, cumulative Integrate shading, Stacked Histograms and waterfall colour mapping. Measured histogram preset correction: bottom-first independent bins/X, portrait/gaps and red hatch (13.16; Core/Plot/CLI/App checks pass, workspace pending). Measured in Origin and matched: cumulative signs/different X/missing rows and range at margin 0, stacked histogram X step, waterfall colour levels. Left: cumulative range at the default margin, histogram legend metrics, Incremental mode, native storage, Y colour scale rounding (56/60) and waterfall parity |
| [T63](T63-greyed-items-with-code-2.md) | 3, parallel | M | Existing-feature wiring. F/G/J wired, H, A, B, I and K wired 2026-11-19 (workbook-model 13c, graphing "Step and spline line plots"). Group E wired by T182, with Origin 2016 differences measured (graphing 9.7a). C referred to B8/T14 (implemented by T151), D inventory reassigned to B14 on 2026-12-08. Wire-ups/reassignments complete; Open Excel remains disabled pending Excel-window integration, separate from T30 import |
| [T65](T65-graph-view-zoom-pan.md) | 4 (B1), P1 | M | Zoom In mode, Zoom Out, Whole Page and Zoom-Panning tool landed 2026-11-15; Standard toolbar zoom combo added 2026-11-18 (Scale In/Out and Zoom All: T69); scroll range, thumb length and wheel step measured and copied 2026-12-13 |
| [T66](T66-graph-view-modes.md) | 4 (B1), P1 | M | Done: four view modes, Show switches, the floating Data Info report and Full Screen (graphing 22) |
| [T67](T67-add-straight-line.md) | 4 (B3), P1 | M | Add Straight Line (Origin's addline), dialog, CLI --vline/--hline; Moveable dragging with Undo added 2026-11-28 (graphing 17.7). Automatic label precision measured and implemented 2026-11-29. |
| [T70](T70-axis-center-fit-page-to-printer.md) | 4 (B3), P1 | S | Done 2026-11-15: axis Center, Fit Page To Printer, Format > Fit Page To Layers... opens its window |
| [T71](T71-point-segments.md) | 4 (B4), P1 | S | Done 2026-11-15: Plot > Line + Symbol > 2 and 3 Point Segment (line connections 2 and 3) |
| [T73](T73-change-xy-ungroup.md) | 4 (B3), P1 | S | Done 2026-11-15: plot right-click Change X, Change Y, Ungroup as Origin 2016 |
| [T75](T75-scatter-central.md) | 4 (B4), P1 | S | Done 2026-11-16: Scatter Central (axes crossing in the middle, X axis offset) |
| [T79](T79-column-scatter.md) | 4 (B4), P1 | S | Done 2026-11-16: Column Scatter |
| [T82](T82-line-series.md) | 4 (B4), P1 | S | Done 2026-11-16: Line Series (one plot, k-point segments, helper sheet); command line and AI assistants 2027-01-01 |
| [T85](T85-histogram-probabilities.md) | 4 (B4), P1 | S | Histogram + Probabilities; graph shipped 2026-11-19 and Results Log summary 2026-11-28. Right axis title and bin-centered steps matched in the 2026-11-29 follow-up. |
| [T76](T76-grouped-indexed-plots.md) | Plot > Column/Bar/Pie > Grouped Columns (indexed data), Plot > Statistics > Grouped Box Charts (B4 slice) | M | Done 2026-11-16 (`grouped-indexed`, graphing 14.28, Origin docs only, unmeasured); left: dialog, raw-data statistics, stacking, table tick labels, more than two groups |
| [T83](T83-interval-and-pareto.md) | Plot > Statistics > Interval Plot and Pareto (B4 slice) | M | Done 2026-11-16 (`interval-pareto`, graphing 14.29, measured, matched by T316); left: dialogs, binned Pareto, groups, drop lines, count table |
| [T80](T80-color-and-bubble-scale.md) | 4 (B3), P2 | M | New Color Scale and legend Add Color Scale / Add Bubble Scale shipped 2026-11-16. Pointer dragging with Undo added 2026-11-29; automatic/custom/hidden scale title editor added 2026-12-01, merged 2026-12-02; opt-in CLI `--color-scale` added 2026-12-08 (graphing 27). Measured in Origin on branch `op-t80-scale` (graphing 27b, 27c): the menu placement, Color Scale Control and the default colour map range. Bubble scale properties and Map link remain open. |
| [T78](T78-recent-lists.md) | 4 (B10), P1 | S | Done 2026-11-16: Most Recently Used lists in Plot, Worksheet, Analysis, Statistics menus and Recent Exports (File > Export and graph window) |
| [T74](T74-fill-column-patterns.md) | Fill Column With: A set of Numbers, Date/Time values, Text & Numeric values (Origin patternN/D/T) | M | Pattern fills shipped 2026-11-16. The three windows copy Origin's layout, defaults, Display lists and enabling as of 2026-12-12 (workbook-model 13c). Text items are split as Origin's patternT splits them since 2026-12-23 (literal and unmatched quotes, number items; 13c). |
| [T84](T84-sampling-interval.md) | Set Sampling Interval and Show X Column (Origin colint/colshowx) | M | done 2026-11-16 (workbook-model 13d); label row added by T94; left: reading the interval from `.opj`, analysis tools |
| [T86](T86-swap-columns-paste-transpose.md) | Swap Columns and Paste Transpose (Origin colswap, Paste Transpose) | S | done 2026-11-16 (workbook-model 13e); left: Paste Transpose measured in Origin |
| [T87](T87-set-as-begin-end.md) | Set As Begin, Set As End, Reset to Full Range (column data range) | M | done 2026-11-16 (workbook-model 13f); descriptive Statistics on Columns/Rows readers added as T126/T127; other analysis readers remain; curve fits and gadgets follow the range 2026-12-31 |
| [T126](T126-descriptive-statistics-data-range.md) | Descriptive Statistics on Columns respects saved Begin/End ranges (T87 follow-up) | S | done 2026-11-17 (workbook-model13f.1); five Core/two menu-history UI regressions, full4,458 tests and fresh saved desktop result/Undo pass; other analysis readers remain open |
| [T127](T127-row-statistics-data-range.md) | Statistics on Rows respects each selected column's saved Begin/End range (T87 follow-up) | S | done 2026-11-17 (workbook-model13f.2); four Core/two menu-history UI regressions, full4,469 tests and fresh saved desktop/Undo pass; other analysis readers remain open |
| [T128](T128-multiple-peak-fit.md) | Analysis > Peaks and Baseline > Multiple Peak Fit (B8 slice) | M | done 2026-11-17 (analysis-tools 11.3), not measured; left: Open NLFit, Use Peak Marker; table on the graph 2027-01-01 |
| [T88](T88-copy-variants.md) | Edit > Copy: Copy formula, Copy label rows, Copy formula and label rows, Copy All | S | done 2026-11-16 (workbook-model 13.4c); left: user parameter rows in Origin's text |
| [T89](T89-copy-columns-to.md) | Copy Columns to... (Origin colcopy) | S | copy dialog landed 2026-11-16; Ignore Hidden Rows added 2026-11-18 (workbook-model 13g); parameter rows measured 2026-12-02 (user parameters by name, default destination a new sheet of the source's book); window layout and the unticked Long Name, Units, Comments, Copy Format (designation, display, not width) and Copy Data (empties) measured 2026-12-12 |
| [T90](T90-sheet-tab-names.md) | Sheet tab: Duplicate Without Data, Sheet Name to Show, Name and Comments | M | names and duplication landed 2026-11-16; sheet comments added 2026-11-18 (workbook-model 13h) |
| [T91](T91-simulate-surface-compare-implicit-area.md) | Simulate Surface, Compare Datasets, Nonlinear Implicit Curve Fit, XYZ Surface Area (B8 slice) | L | done 2026-11-16 (`fit-surface-more`, Claude Windows); Origin measured (fitting.md 16-18, analysis-tools.md 18); all four items built; Compare Datasets' test and report layout are Argos's own (Origin's not measured), the implicit fit does Circle and Ellipse (PlaneMod not) |
| [T92](T92-worksheet-corner-menu.md) | Worksheet corner menu: label rows, column/row headers, grid lines | M | done 2026-12-24, measured: switches are per sheet; Filter row built (workbook-model 13i); only Parameters stays grey |
| [T93](T93-sheet-navigate.md) | Sheet tab Navigate... | S | sheet activation, Comments column and Apply Reorder (workbook-model 13h); Actions menu with multi-select (T180), to-new-book moves and Exclude from Plotting (T184) landed 2026-11-19, Move to another workbook (T191) 2026-11-20 |
| [T94](T94-sampling-interval-row.md) | Sampling Interval label row (corner menu switch) | S | done 2026-11-18 (workbook-model 13i), read-only row with automatic visibility and saved per-sheet switch |
| [T95](T95-find-in-project.md) | Find in Project (F3) | M | Find shipped 2026-11-16. Worksheet Comments, Within, folder metadata and the Folder column added 2026-11-18. Separate Notes metadata and content switches and cell note hits added 2026-11-29 (workbook-model 13j). Folder info variables, the Select Metadata window, Categories, Sampling Intervals and window Comments added 2026-12-23. |
| [T96](T96-wavelets.md) | Wavelets: Decompose, Reconstruction, Denoise, Smooth, Continuous Wavelet (B8 slice) | L | done 2026-11-16 (`wavelets`, Claude Windows); Origin measured (analysis-tools.md 19, fixtures `tools/origin-ref/t96/t96-origin.json`); all five items built; Continuous Wavelet reproduces Origin's `cwt` to 1e-14 (Origin's pseudo-frequency output, coefficient matrix and image plot are not built, no script route); Smooth padding/cutoff and archived denoise boundaries matched (2026-12-01); `sqtwolog` uses the documented detail-count formula; periodic depth guard is conservative; left: additional denoise/depth and Zero-padded Smooth reference coverage |
| [T97](T97-worksheet-as-image.md) | Export > Worksheet as Image... (Origin expWks) | S | Worksheet as Image in Origin's expWks layout: PNG, PDF, SVG, JPEG, TIFF, BMP, GIF, TGA, PCX, PSD, EPS, EMF; all six Select Sheet(s) choices, Ask and Auto Rename, Visible/Whole/Selection, Image Size and depth, Begin/End blanked, hidden label rows left out (workbook-model 13k.5, 2026-12-23). Open: AI, CGM, DXF, WMF, clip border, JPG compression factor, vector options. |
| [T98](T98-reimport.md) | File > Import > Re-Import Directly, Re-Import... (Origin reimport) | S | Done 2026-12-23 (workbook-model 13l): Re-Import... opens the text or Excel reader window as Origin; columns, sheets and formulas follow Origin's measured rules (known in 13l: a user column added after a deletion is refused by Argos and written over by Origin; a column inserted among the file's and deleted again is refused by Origin and read by Argos); Selected Range Only applies only to structure-only imports, which Argos lacks. |
| [T99](T99-batch-plotting.md) | Duplicate (Batch Plotting): With New Sheets/Books, With New Columns | M | Both workflows shipped 2026-11-16 (graphing 28). Graph Short/Long Name fields added 2026-11-29. Whole books done 2026-12-31 (not measured). |
| [T100](T100-folder-view-windows.md) | Project Explorer View Windows, Window > Folders, folder Properties | M | Folder commands shipped 2026-11-16. The title follows the active subfolder as of 2026-11-29 (workbook-model 13m). Folder dates, Size, Previous/Next, Window... and User Tree added 2026-12-23; Size is Argos's own byte count. |
| [T102](T102-graph-themes.md) | Save Format as Theme, Theme Organizer (graph themes) | M | done 2026-11-16 (graphing 29); left: legend themes, system themes |
| [T103](T103-new-from-template.md) | File > New > From Template | S | done 2026-11-16 (graphing 24); left: workbook templates |
| [T104](T104-system-templates.md) | Plot > System Templates... | S | done 2026-11-16 (graphing 24); left: Plot Setup... |
| [T105](T105-fitting-function-organizer.md) | Tools > Fitting Function Organizer | S | Built-in browsing shipped 2026-11-16. Sample Curve and browsing saved user functions added 2026-11-29 (fitting.md). New Function / Save creation implemented 2026-12-08 (scoped checks pass; full gate/local merge pending). Imported definitions are edited in place since 2026-12-22 (T742). The typeset equation remains open. |
| [T106](T106-import-filters-manager.md) | Tools > Import Filters Manager (saved import themes) | S | Lists file types and saved themes. Per-filter drag-and-drop switches and exclusions added 2026-11-30 (import-ascii.md). Customize Menu and Edit added 2026-12-24. Done. |
| [T107](T107-vector-plots.md) | Plot > Specialized > Vector XYAM, Vector XYXY | M | plots, legend arrows, Vector tab styling and data selectors, XYAM angle conventions and real-world magnitude (graphing 30). Initial multiplier is Origin's (249 cases); open: XYAM automatic range |
| [T108](T108-stock-plots.md) | Plot > Stock: High-Low-Close, Japanese Candlestick, OHLC Bar Chart | M | done 2026-11-16 (graphing 31); left: Plot Details price tabs, date X axis |
| [T109](T109-stock-volume-line.md) | Plot > Stock: OHLC-Volume, Line | M | done 2026-11-16 (graphing 31); left: exact X range, volume label format |
| [T110](T110-marginal-plots.md) | Plot > Statistics: Marginal Histograms, Marginal Box Charts | M | done 2026-11-16 (graphing 32); groups from the menu 2027-01-01; left: Min-Max whiskers, count-axis rounding |
| [T111](T111-qc-chart.md) | Plot > Statistics: QC (X bar R) Chart | M | done 2026-11-16 (graphing 33); left: hatched band, statistics table; Num Sigma 2027-01-01 |
| [T112](T112-zoom-plot.md) | Plot > Specialized > Zoom | M | done 2026-11-16 (graphing 34); curve drawn over the region 2026-12-31 |
| [T113](T113-wind-rose.md) | Plot > Specialized > Wind Rose (Binned Data, Raw Data) | M | done 2026-11-16 (graphing 36), not measured (Origin COM unregistered); left: measure and match |
| [T114](T114-scatter-matrix.md) | Plot > Statistics > Scatter Matrix (B4 slice) | M | done 2026-11-16 (`scatter-matrix`, graphing 35, measured by T313); left: Mixed display, box/distribution diagonals, tick modes, ellipse, grouping, listwise missing |
| [T115](T115-smith-chart.md) | Plot > Specialized > Smith Chart | M | done 2026-11-16 (graphing 37), measured by T385 (Origin COM unregistered); left: measure and match |
| [T116](T116-kernel-density-2d.md) | Plot > Statistics > 2D Kernel Density | M | done 2026-11-16 (graphing 38); grid and bandwidths measured and matched by T289; left: contour drawing, points shown, method choice |
| [T117](T117-piper.md) | Plot > Specialized > Piper | M | done 2026-11-16 (graphing 39), measured by T389 (Origin COM unregistered); left: measure and match |
| [T118](T118-data-markers.md) | Graph Data menu: Set Display Range, Reset to Full Range, Mark Data Range, Clear Data Markers (B3 slice) | M | done 2026-11-16 (graphing 40), marker look measured by T390 (Origin COM unregistered); left: measure and match |
| [T119](T119-add-function-graph.md) | Graph > Add Function Graph... (B3 slice) | S | done 2026-11-16 (graphing 41), not measured (Origin COM unregistered); left: measure and match |
| [T120](T120-conditional-heatmap.md) | Worksheet > Conditional Formatting > Conditional Heatmap... (B7 slice) | M | done 2026-11-17 (gui-look "Conditional Heatmap"), not measured; increment lists + JASC-PAL added 2026-12-01; left: Other Colors mixing, other palette-file formats |
| [T121](T121-conditional-outliers-pareto.md) | Conditional Formatting > Conditional Outliers and Conditional Pareto (B7 slice) | S | done 2026-11-17 (gui-look "Conditional Pareto and Conditional Outliers"), not measured |
| [T122](T122-conditional-format-manager.md) | Conditional Formatting > Conditional Format Manager (B7 slice) | M | Manager shipped 2026-11-17; typed range editing 2026-11-30; row dragging with one Undo step 2026-12-08 (gui-look "Conditional Format Manager"). Done 2026-12-22: the range can be selected on the worksheet. |
| [T123](T123-conditional-highlight.md) | Conditional Formatting > Conditional Highlight (B7 slice) | M | done 2026-11-17 (gui-look "Conditional Highlight"), not measured; left: statistics values, text custom; whole rows and dates 2026-12-31 |
| [T124](T124-pivot-table.md) | Worksheet > Pivot Table (B7 slice) | M | done 2026-11-17 (workbook-model 13n), not measured; left: Others, extra values, user-parameter position |
| [T129](T129-slide-show-dependent-graphs.md) | Column header > Slide Show of Dependent Graphs (B5 slice) | S | done 2026-11-18 (gui-look "Slide Show of Dependent Graphs"), not measured; left: measure and match |
| [T130](T130-favorites.md) | Graph page > Add Shortcut to Favorites, Project Explorer Favorites folder (B12 slice) | S | done 2026-11-18 (gui-look "Favorites"), not measured; left: measure and match |
| [T131](T131-audit-log.md) | Tools > Protection > Audit Log (B13 slice) | S | done 2026-11-18 (gui-look "Audit Log"), not measured; left: Protect Project, measure and match |
| [T132](T132-fitting-function-builder.md) | Tools > Fitting Function Builder (B13 slice) | S | done 2026-11-18 (fitting "Fitting Function Builder"), not measured; left: Origin's wizard pages, measure and match |
| [T133](T133-sample-projects.md) | File / Help > Open Sample Projects (B12 slice) | S | done 2026-11-18 (gui-look "Sample Projects"); Argos's own synthetic samples |
| [T134](T134-options.md) | Tools > Options... (B13 slice: Open/Close autosave, File Locations) | S | done 2026-11-18 (gui-look "Options"), not measured; left: Origin's other tabs |
| [T135](T135-analysis-markers.md) | Graph Data > Analysis Markers (B3 slice) | S | done 2026-11-18 (graphing "Analysis markers"), not measured; left: Lock Position, measure and match |
| [T136](T136-graph-table.md) | Graph > New Table (B3 slice) | S | done 2026-11-18 (graphing "Tables"), window measured by T395; left: table styles, cell formats, links |
| [T137](T137-label-order.md) | Text label Bring to the front / Push to the back (B2 slice) | S | done 2026-11-18 (graphing "Text label order"), not measured; left: order across object kinds |
| [T138](T138-rise-time-gadget.md) | Gadgets > Rise Time (B9 slice) | S | done 2026-11-18, measured 2026-12-07 (graphing "Rise Time gadget"); left: settings dialog, output sheet, Fall/Histogram methods |
| [T139](T139-intersect-gadget.md) | Gadgets > Intersect (B9 slice) | S | done 2026-11-18, measured in part 2026-12-07 (graphing "Intersect gadget"): dialog, defaults and ROI rectangle matched; left: crossing values and result sheet (Origin's COM failed), settings dialog, result sheet |
| [T140](T140-quick-peaks-gadget.md) | Gadgets > Quick Peaks (B9 slice) | S | done 2026-12-07 (graphing "Quick Peaks gadget"), measured against Origin; left: Preferences window, the other menu items |
| [T141](T141-sigmoid-gadget.md) | Gadgets > Quick Sigmoidal Fit (B9 slice) | S | done 2026-11-18; measured 2026-12-08 (graphing "Quick Sigmoidal Fit gadget"): 20 to 70 % range, function list, labels, New Output curve and report; left: Preferences window, graph text box and legend entry; Show Asymptote 2027-01-01 |
| [T142](T142-fft-gadget.md) | Gadgets > FFT (B9 slice) | S | done 2026-11-18, measured and matched 2026-12-08 (graphing "FFT gadget"); left: QkFFT sheet, themes; Change Data, Fix ROI and Expand on all range gadgets 2026-12-31 |
| [T143](T143-statistics-quick-fit-gadgets.md) | Gadgets > Statistics, Quick Fit (B9 slice) | S | done 2026-11-18, measured 2026-12-08 (graphing "Statistics and Quick Fit gadgets"); left: other fit functions, settings dialogs, New Output of Quick Fit; Statistics New Output, Change Data, Quick Fit polynomials 2026-12-31 |
| [T144](T144-vertical-cursor.md) | Gadgets > Vertical Cursor (B9 slice) | S | done 2026-11-18, measured 2026-12-11 (graphing "Vertical Cursor gadget"); left: Output Report, Preferences, Add Tag and Label, Link/Unlink |
| [T145](T145-differentiate-interpolate-gadgets.md) | Gadgets > Differentiate, Interpolate (B9 slice) | S | done 2026-11-18, measured 2026-12-11 (graphing "Differentiate and Interpolate gadgets"); left: Fit Limits To, Y at Specified X, the plot New Output adds, Keep Derivative Graph, themes |
| [T146](T146-cluster-gadget.md) | Gadgets > Cluster (B9 slice) | S | done 2026-11-19, measured 2026-12-11 (graphing "Cluster gadget"); left: Preferences, Create Categories, circular ROI |
| [T147](T147-label-clipboard.md) | Graph text label Cut/Copy (B2 slice) | S | done 2026-11-19 (graphing 17.8), not measured; left: Edit menu and keyboard routes |
| [T148](T148-title-clipboard.md) | Axis title Cut/Copy (B2 slice) | S | done 2026-11-19 (graphing 17.8), not measured; left: title order |
| [T149](T149-graph-edit-clipboard.md) | Graph Edit menu Cut/Copy/Paste/Clear (B2 slice) | S | done 2026-11-19 (graphing 17.8), not measured |
| [T150](T150-object-properties.md) | Format > Object Properties... on a graph (B2 slice) | S | done 2026-11-19 (graphing), not measured; left: workbook objects |
| [T151](T151-prob-plot-options.md) | Plot > Statistics > Probability Plot, Q-Q Plot with plot_prob options (B8 slice) | M | done 2026-11-19 (statistics 16.2a), measured by T308 |
| [T152](T152-legend-order.md) | Legend Bring to front/back, front/back of data (B2 slice) | S | done 2026-11-19 (graphing "Legend order"), not measured; left: legend Cut/Copy |
| [T153](T153-title-order.md) | Axis title Bring to the front / Push to the back (B2 slice) | S | done 2026-11-19 (graphing "Legend order"), not measured |
| [T154](T154-notes-window.md) | Notes windows: File > New > Notes, New Notes (B14 slice) | M | done 2026-11-19 (notes-window spec), not measured; left: Add Notes as Sheet, .opj |
| [T237](T237-layout-page.md) | Layout pages: File > New > Layout, New Layout, Add Graph (B14 slice 1) | L | slices 1-12 done 2026-11-20; placement, worksheet look, menus and Layout Page window measured and done 2026-12-23 (layout-page spec); left: themes, greyed page properties, dashes, text toolbar, .opj |
| [T234](T234-matrix-profiles.md) | Plot > Profile: Contour and Image Profiles as row/column cuts (B14 slice) | S | done 2026-11-20 (matrices 7l), not measured |
| [T226](T226-ternary-contour.md) | Plot > Contour/Heat Map > Ternary Contour (B14 slice) | S | done 2026-11-20 (matrices 7k), measured by T401; side titles and percent scale 2026-12-31 (T401) |
| [T225](T225-polar-contour.md) | Plot > Contour/Heat Map > Polar Contour theta(X) r(Y), r(X) theta(Y) (B14 slice) | S | done 2026-11-20 (matrices 7k), measured by T399 |
| [T221](T221-matrix-surface-fit.md) | Nonlinear Surface Fit on a matrix through XYZ columns | S | done 2026-11-20 (matrices 7j), not measured |
| [T218](T218-image-rgb.md) | Colour pictures as RGB sheets; Image > Color to Gray, RGB Split (B14 slice) | S | done 2026-11-20 (matrices 7h/7i), not measured |
| [T213](T213-new-function-plot.md) | File > New > Function Plot (B14 slice) | S | done 2026-11-20 (graphing 41), not measured |
| [T210](T210-image-menu-2.md) | Image menu Levels, Subtract, Crop, Resize (B14 slice) | S | done 2026-11-20 (matrices 7i), not measured |
| [T207](T207-image-menu.md) | Image menu on a matrix: adjustments, math, binary, rotate/flip, spatial filters (B14 slice) | M | done 2026-11-20 (matrices 7i), not measured |
| [T204](T204-import-image.md) | File > Import > Image into a matrix book of gray levels (B14 slice) | S | done 2026-11-20 (matrices 7h), measured by T301 |
| [T201](T201-gray-scale-map.md) | Plot > Contour/Heat Map > Gray Scale Map (B14 slice) | S | done 2026-11-20 (matrices 7g), measured by T297 |
| [T199](T199-import-binary-2d.md) | File > Import > Binary 2D Array into a matrix (B14 slice) | S | done 2026-11-20 (matrices 7f), measured by T294 |
| [T196](T196-matrix-fft2.md) | 2D FFT and 2D IFFT of a matrix (B14 slice) | S | done 2026-11-20 (matrices 7e), not measured |
| [T193](T193-matrix-inverse.md) | Analysis > Mathematics > Inverse of a matrix (B14 slice) | S | done 2026-11-20 (matrices 7d), measured by T290 |
| [T192](T192-matrices.md) | Matrix books, heat maps, contour plots, `argos matrix` (B14 slice 1, port of the offline originrust-3a branch) | L | slices 1-4 done 2026-11-19 (matrices spec, Origin 2016 measured; app window, New Matrix, Matrix menu, Contour/Heat Map plots, Convert to Matrix); numbers checked 2026-12-22 and 23 (w2m, m2w, mexpand, thin plate spline, contour range; Sparse, Shepard, Renka-Cline are T789); left: options windows, .opj; cells selected and copied, statistics in the Matrix menu 2026-12-31 |
| [T178](T178-legend-clipboard.md) | Legend right-click Cut/Copy; `\l(n)` and `%(n)` in free text labels (B2 slice) | S | done 2026-11-19 (graphing "Legend order"), not measured |
| [T162](T162-object-group.md) | Object Edit Group/Ungroup, dragging a selection or a group (B2 slice) | M | done 2026-11-19 (graphing "Aligning drawn objects and text"), not measured |
| [T159](T159-object-align.md) | Shift+click multi-selection, Object Edit Align and Make Same Width/Height (B2 slice) | M | done 2026-11-19 (graphing "Aligning drawn objects and text"), not measured; left: Group/Ungroup; distribute 2027-01-01 |
| [T155](T155-3d-scatter.md) | 3D Scatter, 3D Trajectory (B15 slice 1) | L | done 2026-11-19 (graphing "3D Scatter and 3D Trajectory"), not measured; left: rotation, Z axis dialog, other 3D plots |
| [T156](T156-3d-bars-errors.md) | 3D Bars, 3D Scatter + Error Bar (B15 slice 2) | M | done 2026-11-19 (graphing "3D Scatter and 3D Trajectory"), not measured |
| [T157](T157-3d-vectors.md) | 3D Vector XYZ XYZ, XYZ dXdYdZ (B15 slice 3) | M | done 2026-11-19 (graphing "3D Scatter and 3D Trajectory"), not measured |
| [T158](T158-3d-xyy.md) | 3D XYY: XYY 3D Bars, 3D Walls, 3D Waterfall (B15 slice 4) | M | done 2026-11-19 (graphing "3D Scatter and 3D Trajectory"), not measured |
| [T161](T161-3d-ribbons.md) | 3D XYY: 3D Ribbons (B15 slice 5) | S | done 2026-11-19 (graphing "3D Scatter and 3D Trajectory"), not measured |
| [T164](T164-3d-axes.md) | 3D Axis window: Format > Axes > Z Axis..., X/Y Axis... on a 3D layer (B15 slice 6) | S | done 2026-11-19 (graphing "3D Scatter and 3D Trajectory"), not measured; left: tick labels, scale types; axis titles 2027-01-01 |
| [T166](T166-3d-surface.md) | 3D Surface from XYZ columns: Color Map, Color Fill, Wire Frame, Wire Surface (B15 slice 7) | M | done 2026-11-19 (graphing "3D Scatter and 3D Trajectory"), not measured; left: matrices, matrices |
| [T168](T168-3d-projection.md) | 3D Surface: Colormap Surface with Projection (B15 slice 8) | S | done 2026-11-19 (graphing "3D Scatter and 3D Trajectory"), not measured |
| [T170](T170-3d-constant-base.md) | 3D Surface: X Constant with Base, Y Constant with Base (B15 slice 9) | S | done 2026-11-19 (graphing "3D Scatter and 3D Trajectory"), not measured |
| [T172](T172-3d-view.md) | 3D view Turn and Tilt in the 3D Axis window (B15 follow-up) | S | done 2026-11-19 (graphing "3D Scatter and 3D Trajectory"), not measured; turned with the mouse 2027-01-01 |
| [T173](T173-3d-ternary-surface.md) | 3D Surface: 3D Ternary Colormap Surface (B15 slice 10) | M | done 2026-11-19 (graphing "3D Scatter and 3D Trajectory"), not measured; 3D Surface submenu fully live |
| [T175](T175-sparklines.md) | Worksheet Sparklines: column header Add or Update Sparklines..., corner Sparklines switch (B6 slice) | S | done 2026-11-19 (workbook-model 13i), not measured; left: Insert Sparklines in cells, the options dialog |
| [T186](T135-analysis-markers.md) | Graph analysis locks + Data > Lock Position: Layer Icon, First Point, Last Point (B3) | S | done 2026-11-20 (graphing "Analysis markers"), not measured; lock click menu (Recalculate, Go to Results) added 2026-11-20 as T195; left: Change Parameters |
| T189 | Gadgets > 2D Integrate... on heat map / contour layers (B9) | S | done 2026-11-20 (graphing "2D Integrate gadget"), not measured; New Output to a results workbook added as T198, Region > Circle as T201, FWHM as T203, base plane as T206; left: free-hand regions |
| T209 | Graph gadgets skip worksheet-filtered and masked rows (T10 remainder) | S | done 2026-11-20 (workbook-model 13.2a) |
| T212 | Table UI walkthrough coverage: row/column operations, moving columns, sheet switching on new and imported tables | S | done 2026-11-20 (known-issues; added sheets now get A(X), B(Y)) |
| T215 | Sheet control coverage: Insert/Duplicate/Delete with undo, paste across sheets, new and imported tables | S | done 2026-11-20 (known-issues) |
| T217 | Graph UI coverage from a brand-new table: plot, change plot type, add layer, rescale, undo | S | done 2026-11-20 (known-issues) |
| [T66](T66-graph-view-modes.md) (T177) | Graph View > Show > Labels and Data (T66 slice) | S | done 2026-11-19 (graphing 22.8), documentation contract, not measured; seven Show items left |
| [T160](T160-workbook-templates.md) | User workbook templates: Save Template As on a workbook, New > From Template (T56/T103 follow-up) | M | done 2026-11-19 (workbook-model 13o), not measured; left: analysis templates (B11), CLI/MCP |
| [T163](T163-analysis-templates.md) | Save Workbook As Analysis Template (B11 slice, on T160) | M | done 2026-11-19 (workbook-model 13o), not measured; left: Origin options, Batch Processing |
| [T165](T165-batch-processing.md) | File > Batch Processing... with a workbook or analysis template (B11 slice) | M | done 2026-11-19 (workbook-model 13p), not measured; left: summary sheet, Origin options |
| [T167](T167-legend-theme.md) | Graph legend Save Format as Theme... (last B11 item) | S | done 2026-11-19 (graphing 29), not measured |
| [T169](T169-batch-peaks.md) | Peak Analyzer Save as Theme, Batch Peak Analysis Using Theme... (last B8 item) | M | done 2026-11-19 (analysis-tools 11.4), not measured; a saved theme loads into the window 2027-01-01 |
| [T171](T171-axis-paste-groups.md) | Axis Paste Format To: Tick Direction, Ticks, Line, Tick Labels, Title Styles, Colors, Thickness, Title Text (T72 slice) | S | done 2026-11-19 (graphing 26.13), not measured; left: Title Dimensions |
| [T174](T174-page-axis-paste.md) | Page Paste Format To > Bottom Axes / All X Axes / All Axes with an axis format (T72 slice) | S | done 2026-11-19 (graphing 26.14), not measured; left: first-level All |
| [T176](T176-copy-format-groups.md) | Copy Format: Symbol/Line/Fill, Text (Edit menu), Page Background (page menu) (T72 slice) | S | done 2026-11-19 (graphing 26.15), not measured |
| [T179](T179-legend-format-all.md) | Legend Copy Format / Paste Format To: Dimensions and All (T72 slice) | S | Shipped 2026-11-19. Menus and fields measured and matched 2026-12-23 (graphing 26.20); left: legend rotation and script. |
| [T182](T182-export-no-graph.md) | File > Export > Graphs / Graph as Image / Multi-Page PDF from a workbook or no window (T63 group E) | S | done 2026-11-19, Origin 2016 differences measured 2026-11-24 (graphing 9.7a) |
| [T183](T183-layer-icon-switches.md) | Layer icon menu: Show Active Layer Only, Set Active Layer By Layer Icon Only, Double click to open Plot Setup (T61 leftovers) | S | done 2026-11-19 (graphing 21.16), not measured |
| [T185](T185-page-break-lines.md) | Worksheet Page Break Preview Lines (View menu, corner menu) (B6 slice) | S | done (workbook-model 13i), measured in Origin 2016 on 2026-11-30 |
| [T187](T187-categories-row.md) | Worksheet corner Categories row (B6 slice) | S | done (workbook-model 13i), Origin 2016 list measured on 2026-11-30 |
| [T188](T188-notes-sheet.md) | Sheet tab Add Notes as Sheet (B6 slice) | S | done (notes-window spec), Origin insertion and editing documented, live defaults and OPJ open |
| [T190](T190-graph-sheet.md) | Sheet tab Add Graph as Sheet... (B6 slice) | S | done 2026-11-20 (workbook-model 13i), not measured |
| [T194](T194-cell-graph.md) | Data cell Insert Graph... (B6 slice) | S | done 2026-11-20 (workbook-model 13i), not measured; left: row-number item, print/export |
| [T200](T200-cell-sparkline.md) | Data cell Insert Sparklines... (B6 slice) | S | done 2026-11-20 (workbook-model 13i), not measured |
| [T202](T202-cell-image.md) | Data cell Insert Images from Files... (PNG) (B6 slice) | S | done 2026-11-20 (workbook-model 13i), not measured; left: SVG and TIF; JPEG, GIF and BMP pictures in cells 2026-12-31 (not measured) |
| [T205](T205-cell-arrow.md) | Data cell Insert Arrow, row number Insert Graph... (B6 slice) | S | done 2026-11-20 (workbook-model 13i), not measured |
| [T208](T208-cell-rich-text.md) | Set Data Style > Rich Text (B5 slice) | S | done 2026-11-20 (gui-look Set Data Style), not measured; print/export: T754 |
| [T211](T211-cell-links.md) | Cell links: Paste Link, Paste Link Transpose, Remove Links (B5 slice, ADR 0014) | M | done 2026-11-20 (workbook-model 13j0), not measured; graph Paste Link: T756; left: Paste Special |
| [T214](T214-cell-float.md) | Set Data Style > Float (B5 slice) | S | done 2026-11-20 (gui-look Set Data Style), not measured; print/export: T754 |
| [T216](T216-graph-picture.md) | Graph page Insert Images From Files... (PNG picture objects) | M | done 2026-11-20 (graphing 17.9), not measured; left: SVG and TIF, EMF/EPS; JPEG, GIF and BMP, and several files at once, on graph pages 2026-12-31 (not measured) |
| [T220](T220-window-dependents.md) | Window Properties lists Dependents / plotted workbooks | S | done 2026-11-20 (ui-command-map Window Properties), not measured; names are links 2027-01-01 |
| [T224](T224-plot-by-group.md) | argos plot --group with XY templates: one curve per group value (plotgroup) | S | done 2026-11-20 (graphing 17.10), not measured; left: graph/layer grouping |
| [T228](T228-sampling-interval-check.md) | Set Sampling Interval: From X Column checks even spacing (vinc) | S | done 2026-11-20 (workbook-model 13d), not measured |
| [T231](T231-import-sparklines.md) | Import Options > Add Sparklines (No / Yes / if less than 50 columns), themes, argos import --sparklines | S | done 2026-11-20 (import-ascii 10), default No; left: auto width, write protection |
| [T232](T232-send-graphs-to-powerpoint.md) | Send Graphs to PowerPoint... and argos export -o .pptx: one slide per graph | S | done 2026-11-20 (graphing 17.11), not measured; left: slide templates, Send to Word |
| [T236](T236-format-clipboard-race.md) | Format clipboard file: retry an open or rename Windows refuses during a replace (flaky concurrency test) | S | done 2026-11-20 |
| [T239](T239-hour-minute-second.md) | Formula functions hour, minute, second of a date-time number | S | done 2026-11-20 (expression-language 7), not measured (Origin not installed) |
| [T240](T240-mcp-link-test-flakes.md) | MCP link tests wait for a queued call or a logged job instead of sleeping (load flakes) | S | done 2026-11-20, tests only |
| [T242](T242-send-graphs-to-word.md) | Send Graphs window's Word choice and argos export -o .docx: a graph per page | S | done 2026-11-20 (graphing 17.11), not measured; paper of Page Setup 2026-12-31 |
| [T244](T244-statistics-percentiles.md) | Statistics on Columns: Percentiles (%) list, one column per p | S | done 2026-11-22 (analysis-tools), not measured |
| [T367](T367-date-time-parts-measured.md) | hour/minute/second measured in Origin; T262's date bounds re-checked | S | done 2026-11-22, test + docs |
| [T369](T369-acceptance-sampling.md) | Statistics > Statistical Process Control > Acceptance Sampling: attribute single sampling plans, OC, AOQ, ATI (scipy-checked) | S | done 2026-11-22 (statistics 39), not measured; exact curve for a finite lot 2027-01-01 |
| [T371](T371-vinc-measured.md) | Origin's vinc / vinc_check measured; check_increment gains the step SD | S | done 2026-11-22 (workbook-model 13d) |
| [T373](T373-grouped-marginal-plots.md) | Grouped marginal histograms and box charts (argos plot --group) | S | done 2026-11-22 (graphing 32), not measured |
| [T375](T375-fishbone.md) | Plot > Categorical > Cause-and-Effect Diagram and argos plot -t fishbone | S | done 2026-11-22 (graphing 17.13), not measured |
| [T378](T378-settings-lock.md) | Settings file lock: refuse a change after a 60 s wait instead of writing unlocked | S | done 2026-11-22 |
| [T387](T387-settings-lock-queue.md) | Settings lock: wait in the system's queue, not by polling (writer starved on the daily-push run) | S | done 2026-11-23 |
| [T379](T379-sankey.md) | Plot > Categorical > Sankey Diagram and argos plot -t sankey | M | done 2026-11-22 (graphing 14.32), not measured; values in the labels 2026-12-31 |
| [T381](T381-alluvial.md) | Plot > Categorical > Alluvial Diagram and argos plot -t alluvial (counts or weights) | S | done 2026-11-22 (graphing 14.32), not measured |
| [T383](T383-network-plot.md) | Plot > Categorical > Network Plot and argos plot -t network | M | done 2026-11-22 (graphing 14.33), not measured |
| [T392](T392-nested-frequency.md) | Nested frequency charts: treemap and sunburst of text columns count the rows | S | done 2026-11-23 (graphing 14.27), not measured |
| [T396](T396-named-cells.md) | Named cells: Define Name... on a data cell, formulas read the name | S | done 2026-11-23 (expression-language), not measured |
| [T400](T400-named-ranges.md) | Named ranges: Define Name... on selected cells of a column, mean(Name) | S | done 2026-11-23 (expression-language), not measured |
| [T402](T402-chord-diagram.md) | Plot > Categorical > Chord Diagram and argos plot -t chord | S | done 2026-11-23 (graphing 14.34), not measured |
| [T403](T403-upset-plot.md) | Plot > Categorical > UpSet Plot and argos plot -t upset | S | done 2026-11-23 (graphing 14.35), not measured |
| [T404](T404-pivot-intervals.md) | Time Series Pivot: every N periods and fiscal years | S | done 2026-11-23 (statistics 32), not measured |
| [T407](T407-find-notes.md) | Find in Project (and Project Files) searches notes windows | S | done 2026-11-23 (gui-look), not measured |
| [T417](T417-excel-formulas.md) | Excel import keeps same-row column formulas | S | done 2026-11-24 (import-excel 4), not measured |
| [T412](T412-across-folder.md) | Add Column to All Sheets: folder scope and After Column | S | done 2026-11-24 (workbook-model 13q), not measured |
| [T413](T413-region-mask.md) | Mask / Unmask Data in Region on a drawn rectangle or ellipse | S | done 2026-11-24 (graphing 17.12), not measured |
| [T414](T414-repeat-all-sheets.md) | Analysis > Repeat Last Analysis on All Sheets | S | done 2026-11-24 (gui-look), not measured |
| [T418](T418-across-pick.md) | Add Column to All Sheets: only the ticked sheets | S | done 2026-11-24 (workbook-model 13q), not measured |
| [T420](T420-pivot-by.md) | Time Series Pivot: a second grouping (hour, weekday, month) | S | done 2026-11-24 (statistics 32), not measured; minute of the hour, day of the month 2027-01-01 |
| [T422](T422-all-regions.md) | Extract / Mask / Unmask Data in All Regions of a layer | S | claimed 2027-01-01 (`claude/brave-mccarthy-duh05r`: delete data in a region). done 2026-11-24 (graphing 17.12), not measured |
| [T423](T423-formula-pick.md) | Set Column Values: pick column, cell or range references in the sheet | S | done 2026-11-24 (gui-look), not measured; also into Before Formula Scripts 2026-12-31 |
| [T432](T432-named-blocks.md) | Named blocks of several columns in statistics (mean(Name)) | S | done 2026-11-24 (expression-language), not measured |
| [T434](T434-name-manager.md) | Worksheet > Name Manager...: the names, what they stand for, Delete | S | claimed 2027-01-01 (`claude/brave-mccarthy-duh05r`: rename names and change references). done 2026-11-24 (expression-language), not measured |
| [T441](T441-find-files-background.md) | Find in Project Files searches in the background with progress and Stop | S | done 2026-11-25 (gui-look), not measured |
| [T449](T449-find-files-jump.md) | Find in Project Files: Open goes to the first hit | S | done 2026-11-25 (gui-look), not measured |
| [T233](T233-batch-summary.md) | File > Batch Processing: Summary Sheet, Dataset Identifier, Delete Intermediate Books (a Batch Summary book stacking one sheet of every book) | S | done 2026-11-20 (workbook-model 13p), not measured; left: Origin's layout and identifier choices |
| [T235](T235-batch-cli.md) | argos batch: Batch Processing without a window (template, summary, --summary-csv), core Project::batch_process shared with the window | S | done 2026-11-20 (workbook-model 13p); MCP: T238 |
| [T238](T238-batch-mcp.md) | MCP batch_process: the shared batch run (books, summary, delete) on the session project, one undo step attached | S | done 2026-11-20 (mcp.md 5.1); template by name and read options 2027-01-01 |
| [T241](T241-error-bar-generation.md) | Graph > Add Error Bars: Percent of Data, Standard Deviation of Data x Scaling Factor, Square Root of Data into a new Y Error column | S | done 2026-11-20 (graphing 14.13a), not measured |
| [T243](T243-axis-at-position.md) | Axis Position "At Position =": an axis line at a value of the other axis (an axis at zero) | S | done 2026-11-20 (graphing 21.3); left: .opj posType, end arrows |
| [T245](T245-axis-arrows.md) | Axis Line and Ticks: Arrow at Begin / Arrow at End (filled arrowheads past the axis line ends) | S | done 2026-11-20 (graphing 21.3), sizes not measured |
| [T246](T246-axis-title-tokens.md) | %(?X) and %(?Y) inside axis titles are replaced when drawn; the .opj reader keeps text around them | S | done 2026-11-20 (graphing 3.4); left: token options, title rotation/offset |
| [T247](T247-export-selection.md) | Export Worksheet as ASCII: Selected cells only (expASC select) | S | done 2026-11-20 (import-ascii 13.1), select not measured |
| [T248](T248-parity-stale-rows.md) | Parity rows corrected: Project Explorer, Window properties and rename, Fill Column With (checked in the code) | S | done 2026-11-20, docs only |
| [T249](T249-window-comments.md) | Window Properties: Comments for every window (Explorer tooltip; .opj companion) | S | done 2026-11-20 (ui-command-map), not measured |
| [T250](T250-export-folder.md) | Export Graphs: All in Active Folder and All in Active Folder (Recursive) | S | done 2026-11-20 (graphing 9.7b); open graphs and Specified 2027-01-01 |
| [T251](T251-export-preview-tabs.md) | Export Graphs preview: Image and Graph tabs (the page with the exported area outlined) | S | done 2026-11-20 (graphing 9.7c) |
| [T252](T252-step-center.md) | Step Horizontal Center (code 13) and Step Vertical Center line connections; two stale parity rows corrected | S | done 2026-11-20, not measured |
| [T253](T253-anova-masks.md) | Bug: two-way, three-way and repeated-measures ANOVA counted masked cells and filtered rows | S | done 2026-11-20 |
| [T254](T254-anova-level-masks.md) | Bug: masked factor/subject cells and filtered rows in the ANOVAs' level columns | S | done 2026-11-20 |
| [T255](T255-group-masks.md) | Bug: masked group/censor/state cells in Kaplan-Meier, ROC and grouped summary statistics | S | done 2026-11-20 |
| [T256](T256-fit-masks.md) | Bug: Compare Datasets/Models, Rank Models, global fit, Multiple Linear Regression and the implicit fit counted masked cells | S | done 2026-11-20 |
| [T257](T257-arrange-icons.md) | Window > Arrange Icons (minimised windows lined up in window order) | S | done 2026-11-20 |
| [T258](T258-operand-masks.md) | Bug: masked reference/operand cells in Simple Curve Math and Simple Column Math | S | done 2026-11-20 |
| [T259](T259-mask-docs.md) | Parity 'Masking' row corrected (.opj masks are read and written since T10) | S | done 2026-11-20, docs only |
| [T260](T260-normalize-ref.md) | Normalize: match a statistic of a reference column, divide by a reference cell (Origin's ref, cell), window and CLI | M | done 2026-11-20, not measured; reference column and cell for AI assistants 2026-12-31 |
| [T261](T261-tukey-tail.md) | Tukey p-values computed directly in the far tail (~1e-9 relative); Origin 2016 found less accurate (HANDOFF A1) | S | done 2026-11-20, measured |
| [T262](T262-date-parts.md) | year/month/day/weekday/hour/minute/second as Origin: -1 without a date or for an empty cell, Origin's date range and time rules (measured) | S | done 2026-11-20 |
| [T263](T263-probit-inc.md) | Probit axis: increment 3 as Origin stores it, ticks at every whole probit whatever it is (HANDOFF A4) | S | done 2026-11-20, measured |
| [T264](T264-formula-masks.md) | Formulas read masked cells as missing (Origin measured); fixtures for masked and empty rows in statistics | S | done 2026-11-20 |
| [T265](T265-numextract.md) | NumExtract() and NumBreak() string functions (Origin 2026 SR1) | S | done 2026-11-20, not measured |
| [T266](T266-axis-measure.md) | Axis At Position = measured in Origin (posType 2): outside the range the axis is drawn outside the frame (fixed); arrows not scriptable | S | done 2026-11-20 |
| [T267](T267-poisson-rate.md) | One- and two-sample Poisson rate tests (Origin 2026b): calc, analysis, CLI, dialogs | M | done 2026-11-20, not measured; left: Raw/Indexed input, plots, power |
| [T268](T268-step-measure.md) | Centred steps measured in Origin: codes 13 and 14 match T252; .opj reads/writes 14 | S | done 2026-11-20 |
| [T269](T269-normalize-measure.md) | Normalize ref/cell measured in Origin: scaling as built, type default min (now the default) | S | done 2026-11-20 |
| [T270](T270-run-chart.md) | Plot > Statistics > Run Chart (Origin 2025b/2026) | S | done 2026-11-21, not measured; subgroups from a column 2027-01-01 |
| [T271](T271-grouped-histogram.md) | Plot > Statistics > Grouped Histogram (Origin 2026) | S | done 2026-11-21, not measured |
| [T272](T272-custom-colors-race.md) | Custom colours file: retry while Windows says access denied (flaky test) | S | done 2026-11-21 |
| [T273](T273-export-select-measure.md) | Export of the selected cells measured in Origin (expASC select): matches T247 byte for byte | S | done 2026-11-21 |
| [T274](T274-layout-measure.md) | Layout page default size measured in Origin 2016 (768 x 576 pt); Add Graph placement not scriptable | S | done 2026-11-21, partly measured |
| [T275](T275-stem-and-leaf.md) | Stem-and-leaf plot (Origin 2026 app): Statistics > Descriptive Statistics, Count/Stem/Leaf sheet, leaf unit, split, cap, outliers | M | done 2026-11-21 |
| [T276](T276-pivot-measure.md) | Pivot Table measured against Origin 2016 wpivot: names, totals, sorting, normalize fixed | S | done 2026-11-21, measured |
| [T277](T277-same-sheet-in-folder.md) | Sheet tab: Activate This Sheet in All Books in Folder (Origin 2027), by sheet name | S | done 2026-11-21 |
| [T278](T278-image-measure.md) | Image menu measured against Origin 2016 (8-bit img* tools): Brightness as % of range, To Binary band | S | done 2026-11-21, partly measured |
| [T279](T279-stemleaf-cli.md) | Stem-and-leaf display from the command line (`argos analyze stemleaf`) and MCP | S | done 2026-11-21 |
| [T280](T280-gray-measure.md) | Color to Gray with Origin 2016's imgC2gray weights (2R+5G+B)/8 | S | done 2026-11-21, measured |
| [T281](T281-axis-token-options.md) | Axis-title token options (`%(?Y,@LL)` and the others) measured in Origin 2016 and copied | S | done 2026-11-21 |
| [T282](T282-resize-measure.md) | Image Resize: Nearest (Origin 2016 default) or Bilinear; Crop checked | S | done 2026-11-21, measured |
| [T283](T283-opj-window-comments.md) | Window comments read from and written to .opj (label after the long name), measured in Origin 2016 | S | done 2026-11-21 |
| [T284](T284-image-median.md) | Image > Spatial Filters > Median as Origin 2016 imgMedian | S | done 2026-11-21, measured |
| [T285](T285-image-edge.md) | Image Edge Detection as Origin 2016 imgEdge: binary map, Sobel/Prewitt, threshold | S | done 2026-11-21, measured |
| [T286](T286-explorer-multiselect.md) | Project Explorer: Ctrl+click, Shift+click and Ctrl+A highlight several windows; Delete, Show, Hide and drag act on them | S | done 2026-11-21 |
| [T287](T287-fft2-measure.md) | Matrix 2D FFT measured against Origin 2016 fft2 (numpy conventions match); Power sheet added | S | done 2026-11-21, measured |
| [T292](T292-deconv-stft-measure.md) | Deconvolution (Linear 2N-1 padding, Normalize default) and STFT defaults as Origin 2016 | S | done 2026-11-21, measured; STFT also as a matrix with a heat map 2026-12-31 |
| [T296](T296-cv-charge.md) | CV Charge: anodic/cathodic sweeps, charge = integral I dE / scan rate (parity P0 gaps) | S | done 2026-11-21 |
| [T288](T288-explorer-search.md) | Project Explorer search box (name, long name, comments; Subfolders) | S | done 2026-11-21 |
| [T289](T289-kde2d-measure.md) | Measure 2D Kernel Density against Origin (32 x 32 grid, Rule of Thumb, Bivariate) | S | done 2026-11-21 (graphing 38) |
| [T290](T290-minverse-measure.md) | Measure Matrix Inverse against Origin (pseudoinverse, full-rank test, output book) | S | done 2026-11-21 (matrices 7d) |
| [T291](T291-axis-title-rotation.md) | Axis title Rotate (deg.) and Offset (pt), turned about its middle as measured in Origin 2016 | S | done 2026-11-21 |
| [T293](T293-font-underline.md) | Whole-font Underline beside Bold and Italic (drawn, font boxes, .opj as \u(..)) | S | done 2026-11-21 |
| [T294](T294-bin2d-measure.md) | Measure Binary 2D Array import against Origin (impBin2D options and defaults, rows from size, partial row, target) | S | done 2026-11-21 (matrices 7f) |
| [T295](T295-newbook-measure.md) | New workbook measured in Origin 2016: 32 rows shown, default column width 7 | S | done 2026-11-21 |
| [T298](T298-parity-formula-refs.md) | Stale parity row corrected: formula reference notation (cross-sheet, cell(), label reads exist) | S | done 2026-11-21 (docs only) |
| [T299](T299-import-comment-lines.md) | Text import: comment lines from .. to joined, 15-line label detection, as Origin 2016 impasc | S | done 2026-11-21, measured; Comments To in the wizard 2027-01-01 |
| [T297](T297-grayscale-measure.md) | Measure Gray Scale Map against Origin (8 x 6 bands, 32 grays, out-of-range boxes) | S | done 2026-11-21 (matrices 6, 7g) |
| [T300](T300-rnormalize-measure.md) | Normalize Columns writes what Origin's rnormalize writes (columns at the end, Normalized1.., method comments) | S | done 2026-11-21 |
| [T302](T302-interp-output.md) | Interpolate writes a Y column at the end of the sheet with the grid as sampling interval, as Origin's interp1xy | S | done 2026-11-21 |
| [T303](T303-opj-sampling.md) | Sampling intervals read from and written to .opj (column record 0x1D2/0x1DA), measured in Origin 2016 | S | done 2026-11-21 |
| [T304](T304-sampling-x.md) | A column's sampling interval is its X in analysis and every plot (T302 follow-up) | S | done 2026-11-21 |
| [T305](T305-add-columns-count.md) | Add New Columns... / Ctrl+D ask how many columns; the toolbar button adds one | S | done 2026-11-21 |
| [T306](T306-sheet-tab-drag.md) | Drag a sheet tab onto another to move the sheet (one undo step) | S | done 2026-11-21 |
| [T301](T301-image-import-measure.md) | Measure File > Import > Image against Origin (book names, ranges 0..n-1, gray values) | S | done 2026-11-21 (matrices 7h) |
| [T307](T307-before-formula-scripts.md) | Set Column Values: Before Formula Scripts with name = expression statements | M | done 2026-11-21 |
| [T308](T308-probplot-measure.md) | Measure Probability Plot against Origin (scores, estimates, reference line, band for every family) | S | done 2026-11-21 (statistics 16.2a) |
| [T309](T309-add-param-row.md) | Sheet corner menu: Add User Parameter Row... | S | done 2026-11-21 |
| [T310](T310-param-row-edit.md) | Rename and delete a user parameter row from its title | S | done 2026-11-21 |
| [T314](T314-sig-digits.md) | Significant and Scientific displays measured in Origin 2016 and copied (326 of 328 cells) | S | done 2026-11-21 |
| [T317](T317-scientific-auto.md) | Scientific with default digits as Origin shows it (NumberFormat::ScientificAuto) | S | done 2026-11-21 |
| [T321](T321-reducedup-sheet.md) | Reduce Duplicate X Data writes its columns at the end of the input sheet, as Origin's reducedup | S | done 2026-11-21 |
| [T322](T322-curvemath-measure.md) | Intersect writes into the input sheet as Origin; numbered labels keep their number on recalculation | S | done 2026-11-21 |
| [T325](T325-avecurves-turning.md) | Average Multiple Curves sorts a turning X and averages equal X, as Origin's avecurves | S | done 2026-11-21 |
| [T326](T326-trace-output.md) | Trace Interpolation writes InterpolatedX1/Y1 at the end of the input sheet, as Origin's interp1trace | S | done 2026-11-21 |
| [T329](T329-adr5-origin-placement.md) | ADR 0005 addendum: tools that write at the end of the sheet as Origin; owner decision on Smooth/Differentiate | S | done 2026-11-21 (docs only) |
| [T330](T330-opj-group-subject.md) | Group and Subject columns read from and written to .opj (roles 7 and 8), measured in Origin 2016 | S | done 2026-11-21 |
| [T334](T334-opj-width.md) | Column widths read from and written to .opj (0x4A in tenths), measured in Origin 2016 | S | done 2026-11-21 |
| [T337](T337-opj-numfmt.md) | Numeric display formats read from and written to .opj (0x1E/0x1F, Numeric cells), measured in Origin 2016 | S | done 2026-11-21 |
| [T343](T343-opj-sheet-longname.md) | Sheet long names read from and written to .opj (__LONGNAME annotation), measured in Origin 2016 | S | done 2026-11-21 |
| [T345](T345-parity-recalc-links.md) | Stale parity row corrected: Recalculate links 15 tools, not 3 | S | done 2026-11-21 (docs only) |
| [T350](T350-explorer-comments.md) | Project Explorer: Comments column (first line, sortable) | S | done 2026-11-25 |
| [T311](T311-qqplot-measure.md) | Measure Q-Q Plot against Origin (expected values, y = x line ends, band) | S | done 2026-11-21 (statistics 16.2a) |
| [T312](T312-import-nonnum.md) | Text import: text in a numeric column read as text, stop, new sheet or new columns (NonNum), as Origin 2016 | S | done 2026-11-21, measured; options for AI assistants 2027-01-01 |
| [T313](T313-scatter-matrix-measure.md) | Measure Scatter Matrix against Origin (page, grid, tick labels, titles, symbols, tick step) | S | done 2026-11-21 (graphing 35); fit lines, r and Adj. R-Square in the cells 2026-12-31 |
| [T315](T315-import-two-digit-years.md) | Text import: two-digit years (M/d/yy, dd.MM.yy, dd-MMM-yy) with Origin 2016's 00-44 window | S | done 2026-11-21, measured |
| [T316](T316-interval-pareto-measure.md) | Copy Origin 2016's measured Pareto chart and interval plot title | S | done 2026-11-21 (graphing 14.29); 7 digits in the Pareto labels 2027-01-01; two-entry legend 2027-01-01 |
| [T318](T318-baseline-als-dataset.md) | Peak Analyzer baselines Use Existing Dataset and Asymmetric Least Squares Smoothing (window, CLI) | M | done 2026-11-21; ALS not measured (Pro) |
| [T319](T319-pareto-binned.md) | Pareto Chart - Binned Data as Origin 2016 (ParetoBin sheet, sort, same chart) | S | done 2026-11-21 (graphing 14.29); menu item 2027-01-01 |
| [T398](T398-ec50-marks.md) | Opt-in EC50 marks on dose-response fit graphs (Origin 2027) | S | done 2026-11-23 (fitting "EC50 marks"); marks of several data sets 2026-12-31 |
| [T397](T397-qpcr.md) | qPCR relative quantification (ddCt, Pfaffl) and standard-curve efficiency (Origin 2027 assay apps) | S | done 2026-11-23 (statistics 50) |
| [T394](T394-life-data-frequency.md) | Frequency (count) column for the life-data tools (Origin 2026b) | S | done 2026-11-23 (statistics 49) |
| [T408](T408-cox.md) | Cox proportional hazards regression with Breslow ties, hazard ratios and tests (Origin 2026b) | S | done 2026-11-23 (statistics 52) |
| [T391](T391-life-data-regression.md) | Life data regression: Weibull, lognormal and exponential AFT models with censoring (Origin 2026b) | S | done 2026-11-23 (statistics 48) |
| [T596](T596-capability-sbar.md) | S bar within sigma for Process Capability | S | done 2026-11-30 (statistics 36) |
| [T587](T587-capability-groups.md) | Process Capability with subgroups from an ID column | S | done 2026-11-30 (statistics 36) |
| [T535](T535-fit-rout.md) | Robust fit and outlier removal (ROUT) for nonlinear fits | S | done 2026-11-30 (fitting, ROUT); outliers can be masked 2026-12-31 |
| [T532](T532-lifereg-residuals.md) | Residuals of Life Data Regression | S | done 2026-11-30 (statistics 48); Cox-Snell probability plot 2027-01-01 |
| [T586](T586-mirror-sheets.md) | Mirror Sheet on the sheet tab; a column's mirror source and mirrors in Column Properties, Stop Mirroring | S | done 2026-11-30 (partly) |
| [T615](T615-mirror-sheet-sync.md) | Mirror sheets take new source columns; mirrors follow renames; Go To in Column Properties' Mirror box | S | done 2026-12-01 |
| [T533](T533-data-sets.md) | Worksheet > Data Sets: replicate data sets, Summarize Replicates (Mean/SD/N), Mean +/- SD graph (Origin 2026b Life Science tables, slice 1) | S | done 2026-11-30 (workbook-model 13v) |
| [T588](T588-compare-data-sets.md) | Worksheet > Data Sets > Compare Data Sets (one-way ANOVA of the pooled replicates) and SEM in Summarize Replicates (Life Science tables, slice 2) | S | done 2026-11-30 (workbook-model 13v) |
| [T589](T589-survival-data-sets.md) | Survival data sets (Role Survival, Prism survival tables) and Worksheet > Data Sets > Kaplan-Meier of Survival Data Sets (Life Science tables, slice 3) | S | done 2026-11-30 (workbook-model 13v) |
| T590 | Worksheet > Data Sets > Summarize and Plot Mean +/- SEM (SEM error bars; Life Science tables, slice 4) | XS | done 2026-11-30 (workbook-model 13v; no brief file) |
| T591 | Worksheet > Data Sets > Two-Way ANOVA of Data Sets (data set x row, as Prism grouped tables; Life Science tables, slice 5) | S | done 2026-11-30 (workbook-model 13v; no brief file) |
| T618 | Worksheet > Data Sets > Column Statistics of Data Sets (pooled values, Statistics on Columns with the CI of the mean; Life Science tables, slice 6) | XS | done 2026-12-01 (workbook-model 13v; no brief file) |
| [T531](T531-km-loglog.md) | Log-log limits of the Kaplan-Meier curve | S | done 2026-11-30 (statistics 20) |
| [T529](T529-smoothing-mult-init.md) | Estimated initial states for multiplicative Holt-Winters | S | done 2026-11-30 (statistics 42) |
| [T528](T528-smoothing-initial.md) | Exponential smoothing with estimated initial states | S | done 2026-11-29 (statistics 42) |
| [T527](T527-lifereg-interactions.md) | Interaction terms in Life Data Regression and Cox | S | done 2026-11-29 (statistics 48) |
| [T530](T530-turnbull-loglog.md) | Log-log confidence limits of the Turnbull survival | S | done 2026-11-30 (statistics 53) |
| [T526](T526-numeric-factors.md) | Numeric covariates taken as factors (life regression, Cox) | S | done 2026-11-29 (statistics 48) |
| [T743](T743-opju-parity.md) | Read `.opju` projects with the same result as `.opj` ones (graphs, tables, formulas, matrices, notes, folders) | L | done 2026-12-22 (cloud session) |
| [T744](T744-imported-graph-look.md) | Imported graphs look as in Origin: hidden plots, reversed axes, inset scale, label factors, fills and gradients, drawn objects (both formats) | L | done 2026-12-22 (cloud session) |
| [T740](T740-linux-desktop-app.md) | Build and run the desktop app on Linux (eframe X11/Wayland features, dialogs, clipboard, `lp` printing, CI) | M | working 2026-12-22: run on X11 and Wayland in virtual sessions, Copy Page and file windows fixed; left: a person using it on a real GNOME or KDE desktop |
| [T741](T741-ivium-import.md) | Import Ivium potentiostat `.idf` and `.ids` files | S | done 2026-12-22 (import-ivium.md) |
| [T742](T742-edit-imported-fdf.md) | Fitting Function Organizer: edit imported `.FDF` definitions in place (T105 leftover) | S | done 2026-12-22 (fitting.md "Fitting Function Organizer") |
| [T745](T745-button-colours.md) | Button colours "Clear Sight", chosen by the owner: tool buttons and push buttons only | S | done 2026-12-22 (ADR 0007 point 7) |
| [T746](T746-imported-graph-parts.md) | Imported graphs, second round: fill to the next plot, parts of box charts, curve over a histogram | M | done 2026-12-22 (opj-format 14.5; graphing, last section) |
| [T747](T747-legend-title.md) | Legend title apart from the entries: automatic legends stay automatic, Update and Reconstruct Legend keep it, Title boxes in the legend editor and Plot Details | S | done 2026-12-23, not measured (graphing "Legend title") |
| [T748](T748-independent-maths-check.md) | Check the maths without Origin where it was never measured (scipy, statsmodels, mpmath, NIST, by hand) and fix what is wrong | M | done 2026-12-22; compared with Origin in part 2026-12-23 (percentiles, linear fits, also worse than the total, X error, Cox fixed; see the brief); left: the rest listed there, and T749 |
| [T758](T758-implicit-fits-near-a-line.md) | Circle and ellipse fits of noisy points that lie almost on a line | M | done 2026-12-23, not measured (fitting 18); left: Origin's own answer to such points |
| [T759](T759-stability-dates.md) | Stability study with dates as times: ages from each batch's first date, start and expiry dates | S | done 2026-12-23 (statistics 38) |
| [T760](T760-boxcox-curve.md) | Exact fitted curve of every process capability model, also Box-Cox with an extreme lambda | S | done 2026-12-23, not measured (statistics 36) |
| [T761](T761-levene-pairs.md) | Levene's test with two values per cell; rounding in the one-way, two-way, three-way and repeated measures ANOVAs | S | done 2026-12-23, not measured (statistics 25) |
| [T762](T762-spread-that-is-rounding.md) | No F, t, p or R-square made of rounding: western blot, k-means, tests, effects, linear and nonlinear fits | M | done 2026-12-23, not measured (statistics 54, fitting-linear) |
| [T763](T763-column-statistics.md) | Statistics on Columns: every documented quantity, weights and the variance divisor; the same quantities per row | M | done 2026-12-23; measured 2026-12-24 against Origin's statistics functions, not the dialog (analysis-tools 8) |
| [T764](T764-odr-fit.md) | Nonlinear curve fit with errors in X and Y (orthogonal distance regression) | L | done 2026-12-24, documented, not measured (fitting 19) |
| [T765](T765-fft-leftovers.md) | FFT of a complex signal, windows of the inverse FFT and undoing that of the FFT, result graphs, recalculation | M | done 2026-12-23, documented, not measured (analysis-tools 15, 15.1); inverse FFT leaves the imaginary column out of the signals 2026-12-31 |
| [T770](T770-power.md) | Power and sample size: Origin's pooled two-proportion power by default, Levene method for two variances, Poisson rates, sample size for estimation, power curve | M | done 2026-12-23, published formulas for proportion, variance (Levene and F) and Poisson rate powers, actual power, several alternatives, power curve, sample size for estimation; every number printed in OriginLab's tutorial reproduced; large samples right for all tests (ANOVA and t searches included); left: assumptions box beside the curve, sizes or powers from a worksheet column, Origin's report layout, estimation formulas other than the mean not comparable |
| [T771](T771-rmanova-mixed.md) | Two-way repeated measures ANOVA: means comparisons, multivariate tests, and the mixed design (one between-subjects factor) | L | done 2026-12-25 (docs/tasks/T771-rmanova-mixed.md): means comparisons and multivariate tables for the two-way repeated measures ANOVA, and the mixed design with one between-subjects factor; Dunnett for factors A and B 2027-01-01 |
| [T772](T772-crosstab-assoc.md) | Cross tabulation: Measures of Association, one table per layer, Tarone's test, contribution to chi-square | M | done 2026-12-24, measures of association with two standard errors, tables and tests per layer plus total, Tarone's test, contribution to chi-square, contingency table input; left: mosaic plot, graphical summary and diagnostic report, a level order chosen by the user (statistics 15.2a) |
| [T773](T773-anova-variance.md) | One-way and two-way ANOVA: tests for equal variance, power, effect size, Welch's ANOVA with Games-Howell, indexed input for the one-way | L | done 2026-12-24, equal variance tests, effect size and power for the one-way and two-way ANOVA, Welch's ANOVA with Games-Howell and indexed input for the one-way; left: grouping letters, summary/diagnostic/residual graphs, difference of interest with power curve, Equal Variance Test tool |
| [T774](T774-distfit-pvalues.md) | Distribution Fit: Origin's own p-values for the K-S, modified K-S and Anderson-Darling tests | S | done 2026-12-23, every goodness-of-fit row of Distribution Fit has Origin's p-value or bound and a decision, all 84 measured rows reproduced, SD of Estimate column added; left: exponential A-D p for z 0.51 to 0.95, exponential A-D with several zeros, the words of the gamma A-D lower bound, the other tables of Origin's report (statistics 16.1) |
| [T775](T775-capability-defs.md) | Process Capability: Origin's published definitions (Cpm, degrees of freedom, Z.Bench, CCpk, sigma options, Z-score method) | M | done 2026-12-24, Process Capability follows OriginLab's published definitions and reproduces its printed tutorial tables except the Weibull PPM (1411.98 printed, 1411.44 here); left: binomial and Poisson capability, Boundary boxes, given Weibull/lognormal parameters |
| [T776](T776-time-series-a.md) | Time series A: decomposition, exponential smoothing, moving average and trend analysis as Origin's Time Series Analysis app (published numbers reproduced) | L | done 2026-12-24, Statistics > Time Series Analysis with Origin's decomposition and smoothing options, Trend Analysis and Moving Average Smoothing, window and command line, checked against numbers printed in OriginLab's tutorials and against scipy and statsmodels (not measured in Origin); box charts by season 2027-01-01; left: a few printed measures and the last digits of one ARIMA constant not reproduced, recalculation |
| T777 | Time series B: ARIMA by unconditional least squares, ACF limits and lags, ADF lag rule, cross-correlation, as Origin's app | L | claimed 2026-12-26 |
| [T778](T778-discriminant.md) | Discriminant Analysis (linear, quadratic, canonical, cross-validation, test data) | L | done 2026-12-24, not measured in Origin. Left: Classification Fit Plot; settings are not stored with the results (no Recalculate); the unmeasured points listed in [the brief](T778-discriminant.md). |
| [T779](T779-find-xy.md) | Find X from Y and Find Y from X after a fit (standard curves), with Origin's 95 % limits | M | done 2026-12-23, Find X from Y and Find Y from X after every curve fit, in the Fit window, CLI and MCP, with 95% limits by OriginLab's published rules, checked against scipy and statsmodels; left: Find Z from XY, the Quick Fit gadget's menu, Apparent Fit, and one Origin reading of the limits beyond the data |
| [T780](T780-fit-library.md) | About 100 documented built-in fitting functions that Argos lacks (enzyme kinetics 2, dose response, binding, growth and others) | L | done 2026-12-24, 101 more functions of one variable from OriginLab's published reference, and 6 older ones without a formula (ExpGrow3Dec2, Giddings, PearsonIV, SquareWave, SquareWaveMod, FraserSuzuki) can be fitted, 298 in total; 54 of these 107 find their starting values in the data (T780B, 2026-12-27; formulas checked against mpmath to 1e-12 relative; not measured in Origin; spec fit-function-catalog); left: the other 53, most of which need a value that the user types, functions with two variables, implicit functions |
| [T781](T781-xps-baseline.md) | Peak Analyzer baselines: XPS (Shirley, Tougaard), Straight Line with A and B, Min&Max, and the ALS default that differs | M | done 2026-12-24, XPS (Shirley, Tougaard), Straight Line A and B, Min&Max for Find and Integrate Peaks in window and command line, ALS smoothing 4 (analysis-tools 11.9), not measured; left: Origin's Shirley pass count and start end on a kinetic energy scale, Min&Max areas, Local Baseline |
| [T782](T782-kde2d.md) | 2D Kernel Density: find Origin's bivariate bandwidth, map colour by the 4th root of density, and add contour type, lowest-density points and binned estimation | M | done 2026-12-23, bivariate bandwidths equal Origin's measured ones to 13 digits (one 20-point data set); settings window, Plot Details tab, CLI and MCP options; contour or image; lowest-density points; binned estimate within 0.1 % of exact; density as a matrix book; left, only Origin can answer: where its bandwidth search stops on other data, its binning rule, and the colours of Image |
| [T783](T783-box-tab.md) | Box chart: Origin's Box tab (box and whisker ranges, notched/diamond/I/no-box styles, bars, percentile symbols, extreme values, connect lines) | M | done 2026-12-24, box and whisker ranges, styles, bars with error bars, percentile symbols, outliers, connect lines and width in Plot Details, CLI and MCP; left: data beside the box, box labels, own line styles per part, box legend, .opj import of these settings, nothing but the default measured in Origin |
| [T784](T784-tri-contour.md) | Contour of scattered XYZ data: draw on the Delaunay triangles themselves (Origin's published algorithm), with boundary, grid lines and data points | M | done 2026-12-24, contours of scattered XYZ columns are drawn on their Delaunay triangles, with Show Grid Lines, Show Data Points and Custom Boundary in Plot Details and in `argos matrix plot`; follows OriginLab's published algorithm, checked against scipy and shapely, not measured in Origin; left: smoothing (thin plate spline), Layer Boundary, Interpolate in Polar Coordinates, Normalize Data, Extract Data Points; Boundary line and Extract Contour Lines added 2026-12-31 |
| [T785](T785-expr-maths.md) | Maths functions: correct rmod, round, ceil, floor and mod to Origin's definitions, and add the missing maths, trigonometric, bit and conversion functions | L | done 2026-12-23, mod, rmod, round, ceil and floor follow OriginLab's function reference, about 45 maths, trigonometric, bit, number-system and unit functions added, old project files and companions keep their mod and rmod results, a spreadsheet's MOD is read as rmod2 from Excel files and pasted formulas; left: degrees/gradians setting for trigonometric functions, @RNA other than 1 |
| [T786](T786-expr-dist.md) | Formula functions: distribution functions (CDF, PDF, inverse) and special functions, with Origin's names, argument order and tail codes | L | done 2026-12-24, 26 cumulative functions, 17 densities, 18 inverses and 59 special functions under Origin's names, with its argument order and tail codes, in every formula, and new groups in the Function menu of Set Values; follows OriginLab's published function pages, checked against the printed numbers, mpmath and scipy, not measured in Origin; left: complex arguments, ksdensity/ks2density/ks2d, gamfit/wblfit, more than 200 groups in the studentized range; Excel distribution formulas on import 2027-01-01 |
| [T787](T787-safety-nets.md) | Project safety nets as Origin documents them: backup before saving, 'Unsaved' copy after Don't save, 12-minute autosave, Help > Open Folder | M | done 2026-12-23, backup before saving, copies of unsaved projects, 12-minute autosave and Help > Open Folder, from OriginLab's help, not measured; left: Last-AutoSave, the 20 MB autosave question (@ASC), the reminder about many backups (@BFS), moving the folders, the other Open/Close controls |
| [T788](T788-rise-time.md) | Rise Time gadget: Origin's three state-level methods, smoothing, Fall Time, quantities and output | M | done 2026-12-24, settings window, three state-level methods, Fall Time, all quantities, New Output to sheet and Results Log (dates written as dates), menu, from OriginLab's help, checked against numpy, the new methods not measured in Origin; left: indicator style and fill colour, typed result sheet name, themes, Output to Clipboard, When Graph Scale Changes |
| [T789](T789-gridding.md) | XYZ Gridding of scattered points (Kriging, Thin Plate Spline, Weighted Average, Shepard, Renka-Cline, Sparse) and Interpolate Z from XY | L | done 2026-12-25, XYZ Gridding window and CLI for scattered points (Sparse, Renka-Cline, Shepard, TPS compared with Origin); left: XYZ Log Gridding, preview panel; Interpolate Z from XY built 2026-12-31 (window, command line, MCP; not measured) |
| [T790](T790-row-ttests.md) | Two-Sample and Pair-Sample t-Test on Rows | S | done 2026-12-25, Two-Sample and Pair-Sample t-test on Rows (menu, window, CLI, MCP), checked against scipy and OriginLab's help; left: Significant's direction, rows without spread and paired column names not measured in Origin, no Recalculate |
| [T791](T791-rank-posthoc.md) | Nonparametric tests: Dunn's test after Kruskal-Wallis, the median test and Friedman, the Nemenyi test, and indexed input | M | done 2026-12-25, indexed input for the five rank tests, Dunn and Nemenyi comparisons with plot; left: Origin's p adjustment, tie rule, report layout and comparison plot are not measured |
| [T792](T792-control-charts.md) | Control charts: I-MR, Xbar-R/S, P, NP, C, U, Laney, EWMA, CUSUM and moving average, with the 8 special-cause tests | L | done 2026-12-25, 17 control charts with the eight special-cause tests (menu, CLI, MCP), reproducing the printed numbers of OriginLab's tutorial; left: I-MR-R/S, Zone, Z-MR, P/U diagnostics, multivariate charts, V-mask, stages |
| T793 | Design of experiments: Origin's Analyze Design report (coded and uncoded coefficients, limits, VIF, PRESS, ANOVA, lack of fit) and response-surface designs | L | claimed 2026-12-26 |
| T794 | Graphical Summary: Per Variable, Per Group and All in One arrangements, laid out like Origin's picture | M | done 2026-12-27; numbers checked with scipy and against the row printed on OriginLab's page, not compared with Origin (spec statistics 22.5); room for long tick labels 2027-01-01; left: the table is a text table |
| [T795](T795-gage.md) | Gage R&R (crossed and nested), Type 1 gage study and gage linearity and bias | L | done 2026-12-27: Statistics > Statistical Process Control > Gage Study, with window, CLI, MCP and graphs; meets every number of the report tables in OriginLab's pictures; not measured in Origin (statistics 60); symbols beyond the sixth operator 2027-01-01 |
| T796 | Hierarchical Cluster Analysis with dendrogram, and the open k-means options (given initial centres, standardized variables) | L | claimed 2026-12-26 |
| [T797](T797-survival-roc.md) | Survival and ROC to Origin's options: optimal cut-point rule, several censoring values, 1-S / hazard / ln S curves, pairwise tests, Weibull Fit report | L | done 2026-12-25. ROC cut-point rule (sensitivity closest to specificity by default, Youden as an option) and Speed Mode; Kaplan-Meier censoring values, 1-S, hazard and ln S curves and pairwise tests; Weibull Fit; Cox covariance and correlation matrices. Brief: [T797](T797-survival-roc.md). |
| T798 | Partial Least Squares regression with leave-one-out choice of the number of factors | L | claimed 2026-12-26 |
| [T799](T799-fit-residuals.md) | Residual analysis of fits: standardized, studentized and studentized deleted residuals, six residual plots, outliers, lack of fit, and Origin's AIC switch at N/K = 40 | L | done 2026-12-24, residual analysis, outliers, lack of fit and the six residual plots of fits and multiple regression, AIC without its small-sample term from N/K = 40 (published pages, statsmodels; not measured in Origin; spec fitting-residuals); left: residuals of surface and implicit fits, marking outliers in the fitted curve, X intercept |
| [T800](T800-peak-results.md) | Peak results: Origin's missing integration quantities, fixed windows, fitted-peak properties, and all 28 Peak Analyzer functions | L | done 2026-12-24, all 28 Peak Analyzer functions, fixed and anchor-point windows, Y=0, extra quantities, preset bounds and 14 fitted-peak properties; downward peaks in Multiple Peak Fit (published pages, mpmath/scipy/numpy; not measured in Origin; spec 11.10); left: Adjust on Preview Graph, shared or fixed parameters between peaks, Y Maximum, Speed Mode |
| [T801](T801-reduce-group.md) | Reduce by Group (reducexy): new data reduction tool checked against Origin's printed example | M | done 2026-12-25, Reduce by Group (reducexy) with four subgroup methods, window, command line, MCP and recalculation, from OriginLab's published page; left: Auto of N and of the number of groups, empty ranges, falling X, ties and RMS not measured in Origin, no choice of output place |
| [T802](T802-iir-filter.md) | IIR Filter: Origin's defaults, filter outputs (SOS, zeros/poles/gain, state space, coefficients) and Apply Filter; decimation FIR case at step 0.5 solved | M | done 2026-12-25 (order, ends and outputs compared with Origin's measured numbers, suite `dfilter`; left: `dfilterfcf`, preview panels, decimation FIR at other steps or orders) |
| T803 | Wavelets: CWT pseudo-frequency, coefficient matrix and image plot; Multi-Scale DWT; 2D Decompose and Reconstruction | M | done 2026-12-27; follows OriginLab's published pages, numbers checked against PyWavelets, not compared with Origin (spec analysis-tools 19.8 and 19.9); an uneven X makes the matrix count the rows, with a note; matrix and pseudo-frequency outputs on the command line and in MCP 2026-12-31; left: the 2D tools in MCP |
| [T804](T804-merge-curves.md) | Average/Merge Multiple Curves: Merge, Custom X, Follow Curve Trace, B-Spline, No Extrapolation, SD times 2 and 3; XYZ Trace Interpolation; Level Crossing deadtime | M | done 2026-12-26, all but No Extrapolation (its effect is not described), in window, CLI and MCP; the new choices are not measured in Origin |
| [T805](T805-violin-tab.md) | Violin settings of the Distribution tab: Split Violin, Scale (Count/Width/Area), Scale to Maximum, bandwidth rule and extend | M | done 2026-12-27, in Plot Details, menu, CLI and MCP; from OriginLab's help, not measured; Update Legend also keeps own lines of every plot that is drawn |
| T806 | [Histogram Data tab: Data Height (Count, Relative Frequency, Density), bins by number and on log scales, and all ten distribution curves](T806-histogram-tab.md) | M | claimed 2027-01-01 (`claude/brave-mccarthy-duh05r`: plot without numbers is refused). done 2026-12-25 (not compared with Origin): histogram Data tab (Data Height, linear and log bins by size or number) and Distribution tab (all ten curves, parameters, table, Fill to Base), with --hist-* in CLI and MCP; 2026-12-31: Y range reaches the curve, Hide Bins, dash of the curve (not measured) |
| [T807](T807-wind-rose.md) | Wind Rose - Raw Data: the plot_windrose options, the WindRose sheet, the Calm count, compass labels and paddles | M | done 2026-12-26, options window, CLI and MCP, agrees with the printed tutorial; left: changing the options of an existing graph, recalculating the sheet; the options are not measured in Origin |
| [T808](T808-expr-columns.md) | Formula functions over columns: statistics, lookup, moving and conditional functions, and the optional arguments of count, median, diff and rank | L | done: column functions for formulas (statistics, lookup, moving, conditional, optional arguments) |
| [T809](T809-expr-text-date.md) | Text, date and logical functions: correct trim, value, weekday and if, and add ifs, switch, iferror, ifna, date text parsing, weeknum, datedif and the match functions | L | done 2026-12-25, what is left is in the brief |
| [T810](T810-custom-formats.md) | Custom numeric formats in Column Properties, axis tick labels and text(): Origin's format strings | L | done 2026-12-27, Origin's format strings in Column Properties, tick labels, `text()` and `.opju` import; custom date, time, month and weekday columns count as the built-in ones everywhere; left: export to `.opj` |
| [T811](T811-pivot-others.md) | Pivot table: Combine Smaller Values (Others), extra row and column values, and the user parameter position | M | done 2026-12-25, not measured in Origin: Pivot Table Combine (Others), extra values, user parameter row, plus `argos analyze pivot` and MCP; left: several column sources, recalculation and result plots |
| T812 | Statistics and Quick Fit gadgets: Preferences, more quantities, other fit functions, New Output | L | claimed 2026-12-26 |
| T813 | Merge cells: static Merge Cells (Ctrl+R) and Dynamic Merge in worksheets | L | claimed 2026-12-26 |
| T814 | Window > Split and Remove Split: worksheet and matrix panels with movable dividers | M | claimed 2026-12-26 |
| [T749](T749-start-values-any-unit.md) | Automatic starting values that work for any unit and offset of X and Y | M | done 2026-12-25 (fitting.md 3 to 5), Argos's own choice; left: side minima without a warning, slow previews of rare functions |
| [T754](T754-sheet-text-print-export.md) | Rich Text, Float and Wrap Text in print and worksheet image export; text that is cut ends in "…" there too | M | done 2026-12-23, not measured (gui-look Set Data Style); a cut number used to print as another number |
| [T755](T755-matrix-extract-special-filter.md) | Analysis > Mathematics > Special Filter of a matrix (B14) | M | done 2026-12-23, not measured (matrices 7m); Convert to Matrix is T818 |
| [T756](T756-paste-special-select.md) | Edit > Select..., a graph's Paste Link and Paste Link Transpose (B5); links keep to their cells when rows move (T211, T439) | M | done, not measured (workbook-model 13e-1, 13j0; graphing 17.11b); left: Paste Special (in Origin's worksheet Edit menu, its window has not been seen) |
| [T757](T757-goto-gadget.md) | Gadgets > Go To... (B9) | S | examined 2026-12-22, not built: no documentation found, it may not be in Origin's menu; stays grey |
| [T818](T818-matrix-expand.md) | Worksheet > Convert to Matrix > Expand (the owner saw it in Origin's menu; Argos's grey "Extract" was a misreading) | S | done, measured 2026-12-24 (matrices 7n) |
| [T819](T819-row-height.md) | Row height with the mouse: drag the border of a row number, double click to fit the text | M | done 2026-12-25 (workbook-model 13b-1), not measured |
| [T820](T820-insert-variables.md) | Data cell Insert Variables... as fixed text or number (B6 slice) | M | done 2026-12-24 (workbook-model 13j0a), from Origin's documentation, not measured; left: Insert as Link, variables of an import's header |
| [T821](T821-rows-and-cells.md) | Worksheet rows and cells, found with T756: graphs, sparklines, pictures and arrows in cells move with their rows; whatever writes into a formula cell ends its formula; a chain of linked cells is right at once and a circle keeps its values; sorting or filtering a mirror away from its source is refused; appended, duplicated and templated windows keep what names a column | M | done 2026-12-26, not measured (workbook-model 13g-1, 13i, 13j0, 13u; ADR 0014); saved windows keep matrix book, comments and view, templates refuse graphs whose columns they cannot free 2026-12-31 |
| [T822](T822-cox-speed.md) | Cox regression quick on large tables (10,000 rows 0.05 s, was minutes), same results; covariates redundant but for rounding are refused beside a third one | S | done 2026-12-25 (statistics 52) |
| [T823](T823-layout-menus.md) | Layout page right-click menus and Layout menu: Paste, Paste Link, Insert Images From Files..., Copy Page, New Table..., Set and Clear Picture Holder; Insert OLE Object, Copy Format, Save Format as Theme..., Print View and Global Speed Control stay grey (B14) | M | done 2026-12-25 ([layout-page.md](../spec/layout-page.md)), not measured; several picture files at once 2026-12-31 (not measured) |
| [T824](T824-matrix-columns-and-project-windows.md) | Matrix window quick with thousands of columns; windows, the repeated analysis and Full Screen of a project end when another one is opened | S | done 2026-12-25 (matrices 7a) |
| [T816](T816-actively-update-plots.md) | View > Actively Update Plots of a workbook window: off lets graph windows that are not active wait, marked on the picture | M | done 2026-12-25 (gui-look.md, last section), not measured |
| [T825](T825-small-faults.md) | Small faults: empty Text & Numeric cells stay empty in Copy, Paste and Fill; `.opj` keeps the number format of such columns; the explorer's search is emptied with the project; typing brings an unseen cell editor back into view; three matrix window points of T824 | S | done 2026-12-26, not measured (workbook-model 13.4a, opj-format 13.4); Results Log saved in .argos projects 2026-12-31 |
| [T826](T826-excel-cell-formats.md) | Excel files with cell formats: import fonts, fills, alignment, wrap text, simple number formats, column widths and row heights ("Import Cell Formats"); export writes widths and heights | M | done 2026-12-26 (import-excel.md 7b), not measured; Strikeout and Top in Format Cells 2027-01-01; cell formats switch for AI assistants 2027-01-01 |
| [T827](T827-redraw-only-changed.md) | A graph is drawn again only when something it shows has changed, not after every edit (issue 8 of [docs/perf](../perf/README.md)); also graphs in cells, graph sheets, layout items, Notes figures and Full Screen | M | done 2026-12-26; deleted graphs leave their cell 2027-01-01 |
| T828 | Worksheets with hundreds of columns draw only the columns in view (issue 7 of [docs/perf](../perf/README.md)) | S | done 2026-12-26 |
| T829 | Quicker builds and tests: the huge generated function of `argos-ops`, crates compiled again for another `-p`, full debug info by default (issues 2, 3 and 6 of [docs/perf](../perf/README.md)) | M | done 2026-12-26 |
| [T830](T830-cox-stalled.md) | Cox regression with nearly redundant covariates (year, its square and cube) stops far from the maximum and reports it without a warning; found with T822 | S | done 2026-12-26 (statistics 52); also life regression 2027-01-01 |
| [T831](T831-quicker-imports.md) | Quicker text import (issue 13 of [docs/perf](../perf/README.md)) and what T826 left open in Excel imports: Sort Columns on wide striped sheets, one bad style, zip entries with backslashes | S | done 2026-12-26 |
| [T832](T832-linear-fit-x-error-methods.md) | Fit Linear with X Error: the FV and Deming methods and the correlation between X and Y errors | M | done 2026-12-26, not measured (FV, Deming and correlation follow OriginLab's help) |
| [T833](T833-grouping-letters.md) | Grouping Letters Table of the one-way and two-way ANOVA | M | done 2026-12-26 (statistics 2.5), Argos's own rule, not measured; left: repeated measures and three-way ANOVA, Means Plot |
| [T834](T834-formula-densities.md) | Formula functions kernelwidth, ksdensity and ks2density; gamfit and wblfit in Before Formula Scripts | M | done 2026-12-26 (cloud session, `claude/sleepy-brown-d0b0im`); follows OriginLab's published pages, not measured in Origin; ks2d and kernel2width left |
| [T835](T835-matrix-tools.md) | Matrix tools: 2D Volume Integrate, Replace, 2D Interpolate/Extrapolate, export as ASCII | M | done 2026-12-26, not measured (matrices 7o); left: Bicubic Convolution, Biquadratic, Bicubic Lagrange and Renka-Cline of minterp2, integ2's interpolation option, Look In scopes, image export |
| [T836](T836-concatenate-fit.md) | Multi-Data Fit Mode "Concatenate Fit" in Fit Linear, Polynomial Fit and NLFit | M | done 2026-12-27, not measured (joined fit follows OriginLab's help; report layout not measured) |
| [T837](T837-pie-geometry.md) | Pie charts: starting azimuth, direction, view angle, thickness and exploded slices | M | claimed 2027-01-01 (`claude/brave-mccarthy-duh05r`: pie labels). done 2026-12-27, not measured |
| [T838](T838-distfit-discrete.md) | Distribution Fit: Binomial and Poisson, Descriptive Statistics and Quantiles tables | M | done 2026-12-27, not measured |
| [T839](T839-colstats-groups-extremes.md) | Statistics on Columns: Group, Combined, Extreme Values and the quantile rule; Statistics on Rows: limits and percentiles | M | done 2026-12-27, not measured; Statistics on Rows for AI assistants 2027-01-01 |
| [T840](T840-means-plot.md) | Means Plot of the ANOVAs; Grouping Letters for three-way and repeated measures ANOVA; numbers too large to square are refused | M | done 2026-12-27, not measured |
| [T841](T841-peak-fit-control.md) | Multiple peak fit: shared widths and shapes, fixed parameters, start value and bounds of single parameters | M | claimed 2026-12-27 (cloud session, `claude/sleepy-brown-d0b0im`) |
| [T842](T842-date-patterns.md) | Date and time patterns: typed patterns and a type per column in the ASCII import, Custom Display of date columns | M | claimed 2026-12-27 (cloud session, `claude/sleepy-brown-d0b0im`) |
| [T843](T843-column-mask-bars.md) | Column and Mask toolbars, also masking on a graph | M | done 2026-12-27, not measured; hidden toolbars remembered 2026-12-31 |
| [T844](T844-menu-letters.md) | Letters in open menus: the underlined letter runs the entry or opens the submenu | S | done 2026-12-27, not measured |
| [T845](T845-column-filters.md) | A data filter for each worksheet column: numbers, dates and texts, several at once | M | claimed 2026-12-27 (cloud session, `claude/sleepy-brown-d0b0im`) |
| [T846](T846-append-sheets.md) | Append Worksheets: several sheets become one, side by side or one below the other | M | claimed 2026-12-27 (cloud session, `claude/sleepy-brown-d0b0im`) |
| [T847](T847-join-sheets.md) | Join Two Sheets by Column: rows that agree in key columns come together | M | claimed 2026-12-27 (cloud session, `claude/sleepy-brown-d0b0im`) |
| [T750](T750-snap-objects-to-grid.md) | Format > Snap Objects to Grid: graph objects moved or resized with the mouse go to the object grid (B2 slice) | S | done 2026-12-22, not measured (graphing 22.16) |
| [T751](T751-legend-title.md) | Graph > Legend > Add Legend Title (B3 slice) | S | done 2026-12-22, not measured (graphing "Legend title") |
| [T752](T752-layer-mouse.md) | Layers moved and resized with the mouse, Format > Snap Layers to Grid (B2 slice) | M | done 2026-12-22, not measured (graphing 21.18) |
| [T753](T753-cell-wrap-text.md) | Set Data Style > Wrap Text for worksheet cells (B5 slice); Float now runs on over empty cells | S | done 2026-12-22, not measured (gui-look Set Data Style) |
| [T525](T525-capability-one-sided.md) | One-sided lower confidence bounds of the capability indices | S | done 2026-11-29 (statistics 36) |
| [T524](T524-factor-reference.md) | Chosen reference levels of text covariates (life regression, Cox) | S | done 2026-11-29 (statistics 48) |
| [T523](T523-capability-pooled.md) | Pooled standard deviation as the within sigma of Process Capability | S | done 2026-11-29 (statistics 36) |
| [T522](T522-capability-cp-intervals.md) | Confidence intervals of Cp, Cpk and Cpm | S | done 2026-11-29 (statistics 36) |
| [T521](T521-flash-fill-arithmetic.md) | Flash Fill arithmetic from number examples | S | done 2026-11-29 (workbook-model 13r) |
| [T520](T520-comparison-plot-twoway.md) | Multiple Comparisons Plot from the two-way ANOVA (one factor per plot) | S | done 2026-11-29 (statistics 23) |
| [T519](T519-comparison-plot-ttests.md) | Multiple Comparisons Plot from the paired t-test and the one-sample Significance Plot | S | done 2026-11-29 (statistics 23) |
| [T518](T518-turnbull-se.md) | Standard errors and confidence limits of the Turnbull estimate | S | done 2026-11-29 (statistics 53) |
| [T517](T517-rpc3-import.md) | Import MTS RPC III time-history files | S | done 2026-11-28 (import-rpc3) |
| [T516](T516-factor-covariates.md) | Text (factor) covariates in life data regression and Cox | S | done 2026-11-28 (statistics 48, 52) |
| [T515](T515-lifereg-windows.md) | Life data regression with failure windows (arbitrary censoring) | S | done 2026-11-28 (statistics 48) |
| [T513](T513-smoothing-auto.md) | Exponential smoothing: automatic model choice by AIC | S | done 2026-11-28 (statistics 42) |
| [T461](T461-capability-johnson.md) | Process capability with a Johnson transformation | S | done 2026-11-28 (statistics 36) |
| [T458](T458-cox-ph-test.md) | Cox proportional-hazards test (Grambsch-Therneau) | S | done 2026-11-25 (statistics 52) |
| [T457](T457-cox-residuals.md) | Cox residuals (martingale, deviance, Schoenfeld) and survival at given covariates | S | done 2026-11-25 (statistics 52) |
| [T452](T452-seasonal-auto.md) | ARIMA order search over the seasonal orders too | S | done 2026-11-25 (statistics 43) |
| [T451](T451-cox-strata.md) | Stratified Cox regression with a survival curve per stratum | S | done 2026-11-25 (statistics 52) |
| [T447](T447-prism-import.md) | Import GraphPad Prism XML files (.pzfx) | S | done 2026-11-25 (import-prism) |
| [T446](T446-seasonal-arima.md) | Seasonal ARIMA(p,d,q)(P,D,Q)s by conditional least squares | S | done 2026-11-25 (statistics 43) |
| [T445](T445-cox-efron.md) | Cox regression with Efron's tie handling | S | done 2026-11-25 (statistics 52) |
| [T438](T438-interval-probability-plot.md) | Probability plot with Turnbull points for arbitrarily censored data | S | done 2026-11-24 (statistics 47) |
| [T437](T437-lifereg-percentiles.md) | Life data regression: predicted percentile lives with intervals | S | done 2026-11-24 (statistics 48) |
| [T429](T429-survival-frequency.md) | Frequency columns for the Kaplan-Meier estimator and Cox regression | S | done 2026-11-24 (statistics 49) |
| [T428](T428-arima-se-auto.md) | ARIMA coefficient standard errors and order choice by AIC | S | done 2026-11-24 (statistics 43) |
| [T427](T427-smoothing-intervals.md) | Exponential smoothing: damped trend and prediction intervals | S | done 2026-11-24 (statistics 42) |
| [T425](T425-capability-intervals.md) | Confidence intervals of Pp and Ppk in Process Capability | S | done 2026-11-24 (statistics 36) |
| [T424](T424-recent-writers-test.md) | Flaky gate: the recent-list writers test fits the lock wait under load | S | done 2026-11-24 |
| [T419](T419-capability-boxcox.md) | Process capability with a Box-Cox transformation and the Cpm target index | S | done 2026-11-24 (statistics 36) |
| [T415](T415-power-proportions-variances.md) | Power and sample size of the proportion and variance tests | S | done 2026-11-24 (statistics 12.1) |
| [T409](T409-turnbull.md) | Turnbull nonparametric estimate with exact, right-, left- and interval-censored rows (Origin 2026b) | S | done 2026-11-23 (statistics 53) |
| [T384](T384-arbitrary-censoring.md) | Life-data distribution analysis with exact, right-, left- and interval-censored rows (Origin 2026b) | S | done 2026-11-22 (statistics 47) |
| [T382](T382-split-plot.md) | Two-level split-plot designs and two-stratum effects (Origin 2027 Quality app) | S | done 2026-11-22 (statistics 46) |
| [T386](T386-mixture-designs.md) | Mixture designs: simplex lattice and centroid for one or more totals, lower bounds (window, CLI) | M | done 2026-11-22 (Argos's own) |
| [T393](T393-monte-carlo.md) | Monte Carlo simulation: input distributions through a formula, summary, capability, sensitivity (window, CLI) | M | done 2026-11-23 (Argos's own) |
| [T380](T380-two-level-factorial.md) | Two-level full and fractional factorial designs and their effects (base for 2027 split-plot) | M | done 2026-11-22 (statistics 45) |
| [T377](T377-random-forest.md) | Random forest: seeded CART forests for classes and values, OOB error, importance (Origin 2026b) | M | done 2026-11-22 (statistics 44); predictions for rows without a response 2027-01-01 |
| [T376](T376-arima.md) | ARIMA(p,d,q) by conditional least squares with forecast bands (Origin 2024b Time Series app) | S | done 2026-11-22 (statistics 43) |
| [T374](T374-exponential-smoothing.md) | Exponential smoothing forecast: simple, Holt, Holt-Winters (Origin 2024b Time Series app) | S | done 2026-11-22 (statistics 42) |
| [T372](T372-stationarity-tests.md) | Stationarity tests: ADF statistic and KPSS with table probability (Origin 2024b Time Series app) | S | done 2026-11-22 (statistics 41); Phillips-Perron test 2027-01-01 |
| [T370](T370-seasonal-decomposition.md) | Classical seasonal decomposition, additive or multiplicative (Origin 2024b Time Series app) | S | done 2026-11-22 (statistics 40) |
| [T368](T368-stability-study.md) | Stability study and shelf life after ICH Q1E (Origin 2027 Quality app) | S | done 2026-11-22 (statistics 38) |
| [T366](T366-distribution-overview.md) | Distribution Overview plot for right-censored life data (Origin 2026b) | S | done 2026-11-22 (statistics 37); confidence limits on the probability plot 2027-01-01 |
| [T365](T365-process-capability.md) | Process capability, normal and nonnormal (Origin 2027 Quality app) | S | done 2026-11-22 (statistics 36) |
| [T364](T364-rare-event-charts.md) | G and T control charts for rare events (Origin 2027 Quality app) | S | done 2026-11-22 (statistics 35) |
| [T363](T363-autocorrelation.md) | Autocorrelation (Origin 2024b Time Series app): ACF, PACF and Ljung-Box per lag with graphs | S | done 2026-11-22 (statistics 34) |
| [T362](T362-manhattan-plot.md) | Manhattan plot (Origin 2017 app): -log10 p along grouped positions with a significance line | S | done 2026-11-22 (statistics 33) |
| [T361](T361-find-project-files.md) | File > Find in Project Files: search the saved projects of a folder, open a match (Origin 2026) | S | done 2026-11-22 (gui-look) |
| [T360](T360-repeat-analysis.md) | Analysis > Repeat Last Analysis: the last tool and options on the new selection (Origin 2026) | S | done 2026-11-22 (gui-look) |
| [T359](T359-column-across-sheets.md) | Column > Add Column to All Sheets: a matching column and formula in every sheet (Origin 2026b) | S | done 2026-11-22 (workbook-model 13q) |
| [T358](T358-time-series-pivot.md) | Time Series Pivot (Origin 2025): values per calendar period of their date-time X | S | done 2026-11-22 (statistics 32); Period start as a date 2026-12-31 |
| [T357](T357-integrate-gadget-prefs.md) | Integrate gadget Preferences: typed range, baseline, Mathematical/Absolute area | S | done 2026-11-22 (graphing gadgets) |
| [T356](T356-binned-scatter.md) | Binned scatter (Origin 2027): mean Y per bin of X, equal counts or equal width, sheet and graph | S | done 2026-11-22 (statistics 31) |
| [T355](T355-region-extract.md) | Extract Data in Region: the data inside a drawn rectangle or ellipse to a new workbook (Origin 2024b) | S | claimed 2027-01-01 (`claude/brave-mccarthy-duh05r`: delete data in a region). done 2026-11-22 (graphing 17.12) |
| [T353](T353-integrate-range-pick.md) | Integrate Ranges on a graph: each peak's limits picked with the Data Reader | S | done 2026-11-22 (analysis-tools 10); picks drawn on the graph 2026-12-31 |
| [T351](T351-pa-anchor-pick.md) | Peak Analyzer: User Defined anchors picked on the graph with the Data Reader | S | done 2026-11-21 (analysis-tools 11.6a); picks drawn on the graph 2026-12-31 (T353) |
| [T349](T349-cv-feet.md) | CV Charge on a graph: pick the peak's feet with the Data Reader, sloped baseline through them | S | done 2026-11-21 (analysis-tools 21); picks drawn on the graph 2026-12-31 (T353) |
| [T348](T348-subtract-line-pick.md) | Subtract Straight Line on a graph: pick the two points with the Data Reader, the result drawn | S | done 2026-11-21 (analysis-tools 12); picks drawn on the graph 2026-12-31 (T353) |
| [T346](T346-change-point.md) | Change point analysis (Origin 2019b app): mean, variance or both by PELT, Statistics menu window, `analyze changepoint` | M | done 2026-11-21 (statistics 30) |
| [T342](T342-quantile-regression.md) | Linear quantile regression (Origin 2019b app): exact fits, Statistics menu window, `analyze quantreg` | M | done 2026-11-21 (statistics 29) |
| [T339](T339-legend-options.md) | Legend `%(n, @option)` substitutions as Origin 2016 makes them (21 options measured) | S | done 2026-11-21 (graphing 6.1) |
| [T335](T335-title-drag.md) | Drag an axis title on the graph to move it (adds to its offset, one undo step) | S | done 2026-11-21 (graphing T291 paragraph) |
| [T332](T332-color-lists.md) | Origin 2016's 18 named colour lists in the Group tab and `plot --color-list` | S | done 2026-11-21 (graphing 1.5) |
| [T323](T323-symbol-shapes.md) | Symbols: Origin 2016's shapes 9-20, twelve interiors and a fill colour, measured and drawn; .opj bytes 0x17/0x18 | M | done 2026-11-21 (graphing 5.4) |
| [T320](T320-fit-covariance.md) | Fit report: Covariance Matrix and Correlation Matrix options (off as in Origin 2016), checked against Origin's errors and dependencies | S | done 2026-11-21 (fitting 4) |
| [T322](T322-funcgraph-measure.md) | Measure Graph > Add Function Graph against Origin (Function tab, Auto range, Plot Type) | S | done 2026-11-21 (graphing 41) |
| [T324](T324-windrose-measure.md) | Measure Wind Rose - Raw Data against Origin (speed bands, counts, colours) | S | done 2026-11-21 (graphing 36) |
| [T327](T327-windrose-binned.md) | Measure Wind Rose - Binned Data against Origin (22.5 degree wedges, colours, no window) | S | done 2026-11-21 (graphing 36) |
| [T328](T328-epw-measure.md) | Measure Peak Analyzer End Points Weighted (anchor rule) | S | done 2026-12-23: whole rule found and built (analysis-tools 11.7), suite `epw` |
| [T331](T331-fit-auto-init.md) | Nonlinear fit: Auto Parameter Initialization on and off (window tick, `fit --no-auto-init`) | S | done 2026-11-21 |
| [T333](T333-peak-results-measure.md) | Measure Peak Analyzer Integrate Peaks output sheets and limits | S | sheets built 2026-12-15; Origin's limits (noise-level marker) and FWHM built 2026-12-23 (analysis-tools 11.8); left: peak search on noisy, flat or tied tops |
| [T338](T338-formula-shorthand.md) | Bare column names, A1 and x/y in Set Column Values measured (none in Origin 2016); the error points to col(A) | S | done 2026-11-21, measured |
| [T341](T341-fourier-self-deconvolution.md) | Fourier Self-Deconvolution (Kauppinen): narrower bands to separate overlapping peaks (window, CLI) | M | done 2026-11-21 (Argos's own) |
| [T344](T344-fsd-peak-search.md) | Peak Analyzer Find Peaks on the Fourier self-deconvolved curve (hidden peaks), window and CLI | S | done 2026-11-21 (Argos's own) |
| [T347](T347-best-subset-selection.md) | Best Subset Selection: every predictor subset by R^2, adjusted R^2, Cp, AIC, BIC (window, CLI) | M | done 2026-11-21 (Argos's own); required predictors and largest size 2027-01-01 |
| [T352](T352-piecewise-peak-fitting.md) | Piecewise peak fitting: the Peak Analyzer per X region (own baseline, peaks, fit), window and CLI | S | done 2026-11-21 (Argos's own); summary of the theme 2027-01-01 |
| [T68](T68-drop-line-and-column-label.md) | 4 (B4 slice 1), P1 | S | Done 2026-11-15 (graphing 18.12): Vertical Drop Line and Column + Label as Origin's DROPLINE and ColumnLabel; left: the rest of B4 |
| [T69](T69-zoom-all-scale-tools.md) | 4 (B1), P1 | S | Done 2026-11-15: View > Zoom All (zoom to all objects, not a presentation), Tools-bar Scale In / Scale Out (measured in graphing 23); left: Ctrl+drag "Enlarged" graph, double-click restore, combo percentage, drawing objects outside the page |
| [T72](T72-copy-paste-format.md) | 4 (B2 slice 1), P1 | M | Partly done: graph and axis formats, legend Styles/Dimensions/All (T179) and every Paste Format To list (graphing 26.20), Legend Translation Mode (graphing 26.18), Apply Formats with the measured axis groups and Selection/Graph/Folder/Project scopes (graphing 26.21), private clipboard restart persistence and live profile refresh (graphing 26.19). The spec records measured behavior, Argos field mappings and the remaining choices. |

## Index

[Origin 2016 to 2026–2027 functionality gaps](origin-2026-2027-gaps.md) lists newer capabilities
that are missing from Argos and have no existing brief or handoff entry.

| Brief | Area | Size | Status |
|---|---|---|---|
| [T01](T01-greyed-menus-with-code.md) | Enable greyed menu items whose feature already exists | M | done (`a2fb77b`); custom sort wired with selected-row bounds; Stack and label-group panel dialogs left |
| [T02](T02-menu-shortcut-differences.md) | Menu labels, shortcuts and context menus that differ from Origin | M | done (`bbdb60a`); unmeasured details listed in brief |
| [T03](T03-analysis-dialog-frame.md) | Analysis dialogs: Recalculate, Output, smoothing methods, pkFind options | M | done (`859c78e`); left: pkFind methods win/first/second/residue, linking the tools whose number of columns depends on the data; Recalculate for eleven more column tools 2026-12-31; calculated columns follow a linked result in the same edit 2026-12-31 |
| [T04](T04-peak-analyzer-wizard.md) | Peak Analyzer as Origin's multi-page wizard | L | pages measured and the wizard built (analysis-tools 11.1); Voigt fit added and checked against Origin (11.2), a function per peak; left: Auto integration window rule, baseline goals and modes (User Defined anchors and End Points Weighted rules are Origin's since 2026-12-23) |
| [T05](T05-export-graphs-dialog.md) | Export Graphs dialog, raster formats, units, Ctrl+G, Copy Page | M | done (`c32e585`); TGA, PCX, flattened PSD and 256-color TIFF done; mono, 16-colour and 16-bit modes done (Origin's lists, dither, 5-5-5 layout); named export Dialog Themes/defaults done (graphing 9.8); Specified graphs 2027-01-01; Graph Theme left |
| [T06](T06-opj-remaining-graph-features.md) | `.opj` writer: X offsets, bar overlap, waterfall, date ticks, window places | L | X offsets, waterfall as offsets, month/day/year ticks, window places written (13.14); bar overlap, group colours, grouped error bars, hidden end label not found (need the GUI) |
| [T07](T07-worksheet-export-and-copy.md) | Worksheet export and clipboard as Origin (missing `--`, formats, label rows) | S | done (`826f390`); clipboard text round-trip fixed; Origin Copy defaults unmeasured |
| [T08](T08-formula-functions.md) | Missing Set Column Values functions in `argos-expr` | M | groups 1-3, 5 done (`04a8a80`); `sum`/`count` as Origin, local `now()`, strings and `cell()` dependencies done (`d8d1416`); `substitute`, text-function `$` suffix and built-in column labels done; `char`/`code` done; cross-sheet refs, parameter rows and Origin global/`@SD` defaults left; explicit `format` and direct-column Text defaults done; all functions swept against Origin and `%()` substituted once per column (2026-12-23) |
| [T09](T09-set-values-dialog.md) | Set Column Values dialog in Origin's layout | M | done (`20c37e1`); scripts box, Set Multiple Columns left |
| [T10](T10-worksheet-operations.md) | Insert/delete rows, move/hide columns, mask, sort column, transpose | L | done; left: mask colour/condition/from graph, per-column and date/text filters, measured layouts of stack/unstack/split/reduce, Group/Subject file codes |
| [T11](T11-axis-scales-and-features.md) | More axis scales and axis-dialog features | L | done; several breaks with Origin's measured layout done (2026-11-15); left: Origin's tick-step change with breaks, reference lines |
| [T12](T12-plot-types.md) | Stacked/horizontal columns, histogram, box, pie, bubble, polar | L | items 1-6 done (polar, radar, ternary, 3D and B&W pie merged 2026-11-13); left: listed in the brief Status |
| [T13](T13-plot-details-and-axis-dialog-tabs.md) | Missing Plot Details tabs and axis-dialog controls | M | done; measured (graphing 18 to 18.5): Drop Lines, Label, Fill Area, Transparency, Background colour, Group tab, Offset, Display, Size/Speed, Link, Stack, page tabs, tree names, Layer Contents and Plot Setup windows, Workbook and `>>`; Argos's own and unmeasured (18.6): fill hatch/gradient/transparency, bar width, label column/rows/decimals/offsets, subgroups by size, background gradient and border, X/Y axes switches, page border, icons, comments and title choice; Offset multipliers, Data on Top of Axes, Skip Points, label White Out and Frame/Margin, symbol gaps, No Line Break, Front/Behind line order and Inclusive / Sidelines only / Sidelines and Base also done; left: other fill modes, several groups, Binned and speed mode (X:Y ratio done 2026-11-15), `.opj` writing of the new settings |
| [T14](T14-statistics-breadth.md) | Descriptive-statistics columns, outlier tests, more tests | M | items 1-4 done (`c44a1a6`); 5 (Holm) and power analysis merged (`d724c40`); 2D binning and discrete frequency done (statistics.md 13, 14); cross tabulation and Dunnett (one-way ANOVA) done, scipy-checked not Origin (statistics.md 15; merged from `stats-compare`); distribution fit, probability plot and Q-Q plot done (calc `distfit`, statistics.md 16; scipy-checked, not Origin); cross tabulation (warning footnote, CMH) and distribution-fit p-values then measured and matched (2026-12-23, `op-tests2`; Fisher two-sided of some mirror tables is a known difference); repeated-measures Dunnett built and measured (2026-12-24, `op-dunnett-rm`, statistics.md 15.4, suite `rmdunnett`); left: two-way means comparisons, report layouts and the mosaic plot, PCA, ROC, survival (backlog T18) |
| [T15](T15-fitting-breadth.md) | Multi-dataset global fit, Simplex, surface fits, compare models | L | items 1-6 done (merged 2026-11-13); item 7 surface fits on XYZ columns done 2026-11-15 (fitting.md 14-15); Rank Models and linear fit with X error (York) matched to Origin 2026-12-23; FV/Deming X-error methods and the X-Y error correlation done 2026-12-26 from Origin's help, not measured (T832); left: surface fits on matrices and their 3D plot, multiple-variable functions; the window's 1 Iteration damping measured and matched 2026-12-24 (fitting.md 3) |
| [T16](T16-numeric-differences.md) | Small numeric/behaviour differences (Mann-Whitney print, spline, error caps) | S | 1, 5 done, 4 done (Origin's KS, Lilliefors and Kendall-with-missing p rules found and copied, 2026-12-13); 3 done (`d0dbb37`) (cap width 8 pt); 2 done (`94063b4`) (natural spline, 900 limit, B-spline and Bezier added); 6 done (Origin's automatic B-spline factor, analysis-tools 5) |
| [T17](T17-docs-cleanup.md) | Stale spec paragraphs and parity counts | S | done (item 3 with T20, `522c625`) |
| [T18](T18-backlog.md) | Large items not yet briefed (scripting, 3D, Options, importers, templates) | - | backlog |
| [T19](T19-import-and-column-dialogs.md) | ASCII import options, Import Wizard pages, Column Properties formats | M | items 1 and 3 done; delimiter sets, consecutive-run combining and row/column range-pattern selection with except-first batch scope added; seven Import Wizard pages measured and added (remaining controls in brief); trimming of the file name on the command line 2027-01-01 |
| [T20](T20-automatic-axis-range.md) | Automatic axis range as Origin (8 % margin, step rule, log padding), Rescale Margin | M | done (`522c625`) |
| [T21](T21-graph-defaults.md) | Graph defaults as Origin: colour order, fonts, line widths, ticks, symbols, dashes | M | done; four stock legend anchors, major tick lengths in .opj and measured thin-width dash interpolation and round dash caps copied; backend width rounding, other template legend placements and chosen minor tick lengths remain |
| [T22](T22-curve-mathematics.md) | Mathematics: Average Multiple Curves, Intersect, Polygon Area | M | done, merged (`734a1ff`); Origin details unmeasured (spec `analysis-curve-math.md`) |
| [T23](T23-data-manipulation-tools.md) | Subtract Straight Line, Reduce to Evenly Spaced X, Curve Translate X/Y, Median Filter | M | done, merged (`f66dbea`); Origin details unmeasured (spec section 12) |
| [T24](T24-drawn-graph-objects.md) | Drawn objects on graphs: line, arrow, rectangle, ellipse | M | done, merged (`542fef7`); within-layer shape front/back ordering and endpoint/corner resizing added (resizing merged 2026-11-19 from the idle `origin/shape-resize`); other object kinds/layers remain |
| [T25](T25-mcp-server.md) | MCP server (`argos-mcp`) so Claude and other AI tools can drive Argos | L | phase 1 done, merged 2026-11-14 (stdio server, shared `argos-ops`, ADR 0011, `docs/spec/mcp.md`); phase 2 (`--attach` to the open app) done 2026-11-15 (ADR 0013, mcp.md 11); `argos://app` current-window/selection context and owner Undo AI Changes also done; Windows endpoint acceptance and runtime DACL repair also done; `output: new_sheet` done; CHI protocol tests are documented in T25-protocol-validation; done since: CLI-option bridges for `plot` and `fit`, `analyze` reaches all 55 CLI analysis tools (CLI options shared through `argos_ops::args`) and prompts |
| [T26](T26-variance-proportion-tests.md) | Tests for variance and proportions (Hypothesis Testing) | M | done, merged 2026-11-15 (statistics.md 21): four tests, Fisher, power analysis, two-sample proportion measured; left: raw and indexed input forms, variance-dialog plots |
| [T27](T27-print.md) | Print, Print Preview, Page Setup (vector EMF/PDF path) | M | Done: graph and workbook printing, preview, Page Setup, matched to Origin's measured windows and PDFs (graphing 19); left: Options... window (never opened), column/row range and selection, graph Print Graph options, CLI workbook printing |
| [T28](T28-autosave-recovery.md) | Autosave to a recovery folder and crash recovery at start-up | M | done, merged 2026-11-14 (`docs/spec/autosave.md`); left: Origin's defaults unmeasured, backup-before-save switch, Tools > Options home |
| [T29](T29-multivariate-roc-survival.md) | PCA, k-means, ROC curve, Kaplan-Meier | L | done, merged 2026-11-15 (statistics.md 17-20): PCA (with Origin's four graphs), Kaplan-Meier (curve limits), k-means Origin-measured with Origin's report layouts; ROC measured against Origin 2016 (standard error, interval, p-value, cut-offs, statistics.md 19.5); left: ROC against Origin, PCA observation labels, Notes/Input Data report tables, Cox |
| [T30](T30-excel-import-export.md) | Excel import (xls, xlsx, xlsm) and xlsx export | L | done, merged 2026-11-14 (ADR 0012, `docs/spec/import-excel.md`); Origin's import measured and copied 2026-11-15 (import-excel.md 2); owner's workbooks checked; left: Origin's import window and export, `.xlsb`/`.ods` tests |
| [T31](T31-windows-executable-icon.md) | Embed the existing app icon in Windows executable resources | S | done; all seven built-PE icon frames match the source and Windows extracts both sizes |
| [T32](T32-multipage-pdf-export.md) | Several graphs in one multi-page PDF (Export Graphs, CLI, MCP) | M | done 2026-11-15 (graphing 9.7); left: Origin's label, file name and page sizing unmeasured |
| [T33](T33-lollipop-plot.md) | Lollipop plot: drop lines to the next data plot, Plus-Minus colour | M | done 2026-11-15 (graphing 18.8); left: Origin's defaults unmeasured; chord and rug plots |
| [T34](T34-frozen-panes.md) | Worksheet frozen panes (View: Freeze/Unfreeze Panes) | L | done 2026-11-15 (gui-look.md 3 "Frozen panes"); left: Origin's counting, limit, divider look and unfreeze rules unmeasured |
| [T35](T35-conditional-highlight.md) | Conditional formatting: highlight min/max, top/bottom | M | done 2026-11-15; rest of the submenu done as T120-T123 |
| [T36](T36-cell-notes.md) | Worksheet cell notes (add, hover, edit, delete) | M | done 2026-11-15 (`cell-notes`, macOS) |
| [T37](T37-violin-plot.md) | Violin plot (kernel density silhouettes per Y column, box/quartile/point variants) | M | done 2026-11-15 (graphing 14.22); left: Split Violin, grouped violins, violin settings (bandwidth, extend, scale), Origin's defaults unmeasured; Violin with Box button 2027-01-01 |
| [T38](T38-recent-files.md) | Recent Projects and Recent Imports (File menu lists that survive a restart) | M | done, merged 2026-11-15 (`docs/spec/recent-files.md`); left: Origin measurements, Recent Books/Graphs/Exports |
| [T39](T39-plot-sort-x.md) | Line plots connected in X order without sorting the sheet | M | done 2026-11-15 (graphing 18.9, `plot-sort-x`, macOS); left: Origin's effect on symbols, fills, missing values, ties and splines unmeasured |
| [T385](T385-smith-measure.md) | Measure Smith Chart against Origin (grid, labels, line plot) | S | done 2026-11-22 (graphing 37) |
| [T389](T389-piper-measure.md) | Measure Piper diagram against Origin (grids, side labels, titles, sample symbols) | S | done 2026-11-23 (graphing 39) |
| [T390](T390-markers-measure.md) | Measure graph Data > Mark Data Range against Origin (red lines across the layer) | S | done 2026-11-23 (graphing 40) |
| [T395](T395-table-measure.md) | Measure Graph > New Table against Origin (5 x 8 default, up to 9) | S | done 2026-11-23 (graphing Tables) |
| [T399](T399-polar-contour-measure.md) | Measure Polar Contour against Origin (north clockwise, no lines, reversed rainbow, closed circle) | S | done 2026-11-23 (matrices 7k) |
| [T401](T401-ternary-contour-measure.md) | Measure Ternary Contour against Origin (colour-fill look, gray top box) | S | done 2026-11-23 (matrices 7k); side titles and percent scale 2026-12-31 |
| [T40](T40-graphical-summary.md) | Graphical Summary: statistics, CIs, Anderson-Darling and charts per variable/group | L | done 2026-11-15 (statistics.md 22); left: three other arrangements, Origin layout unmeasured |
| [T406](T406-graph-slicer.md) | Graph > Graph Slicer (Origin 2025, page scope: tick the values of a category column) | S | done 2026-11-23 (graphing "Graph Slicer") |
| [T41](T41-rug-plot.md) | Rug plots: Axis dialog Rug tab and Scatter + Rug template | M | done 2026-11-15 (graphing 18.10); left: Origin defaults unmeasured, rug hit-testing |
| [T410](T410-browser-graph.md) | Graph > Browser Graph (Origin 2020b/2024: step one plot through the Y columns of its sheet or the same column of every sheet) | S | claimed 2027-01-01 (`claude/brave-mccarthy-duh05r`: dataset list). done 2026-11-24 (graphing "Browser Graph") |
| [T416](T416-time-series-explorer.md) | Plot > Specialized > Time Series Explorer (Origin 2024b: whole series + detail of one of n X intervals; Previous / Next / Play) | S | done 2026-11-24 (graphing "Time Series Explorer"); click and playback speed 2027-01-01 |
| [T426](T426-faster-save.md) | Faster project save: data members deflated on several threads, same file (4.6 s -> 1.15 s on 76 MB) | S | done 2026-11-24 |
| [T435](T435-mirror-columns.md) | Mirror columns: Copy Columns to with Mirror (live Auto references, relationship both ways) | S | done 2026-11-24 (partly) |
| [T42](T42-window-switcher.md) | Window Switcher: Ctrl+Tab through child windows with previews | M | done 2026-11-15 (`window-switcher`, macOS) |
| [T421](T421-sticky-notes.md) | Sticky Notes (Origin 2027): coloured, collapsible notes on graph windows, workbooks and sheets, found by Find in Project | S | done 2026-11-24 (notes-window.md "Sticky Notes") |
| [T430](T430-flash-fill.md) | Column > Flash Fill (Origin 2026): a text rule from typed examples, filled as values or kept as a formula; expression `token(s, n)` | M | done 2026-11-24 (workbook-model 13r); choice of the source columns 2027-01-01 |
| [T433](T433-project-browser.md) | View > Project Browser (Origin 2025b): books, sheets, columns and graphs in one searchable list; preview, Go To, set Long Name/Units/Comments on many | S | done 2026-11-24 (workbook-model 13s); picture of the graph 2027-01-01 |
| [T436](T436-latex-math.md) | LaTeX math in graph text, slice 1 (Origin 2023b): `$...$` spans become label markup (scripts, Greek, symbols, \frac as a/b, \sqrt) | S | done 2026-11-24 (graphing "LaTeX math in graph text") |
| [T439](T439-linked-reports.md) | Linked reports (Origin 2019b): a Notes window with %(...)/$(...) links and ![caption](Graph) figures; Preview; export HTML or Markdown with PNGs | S | done 2026-11-25 (notes-window.md "Linked reports"); bold, italic, lists and tables 2027-01-01 |
| [T442](T442-auto-refresh.md) | File > Import > Auto Refresh (Origin 2019b/2026): re-import the source every N s, only when changed, pausable | S | done 2026-11-25 (workbook-model 13t); mark in the Project Explorer 2027-01-01 |
| [T443](T443-operation-tree.md) | Workbook operation tree in Object Manager (Origin 2027): linked analyses by result sheet, inputs/outputs, Recalculate, Auto/Manual, stop following | S | done 2026-11-25 (analysis-tools 23) |
| [T444](T444-slicer-scope-extract.md) | Graph Slicer: layer scope and Extract to a new workbook (rest of T406) | S | done 2026-11-25 (graphing "Graph Slicer"); computed plots (histograms, box charts, pies and others) follow the slicer 2026-12-31 |
| [T448](T448-cell-formulas.md) | Cell formulas (=A1*10, ranges, other sheets) and the Formula Bar (Origin 2019/2021) | M | done 2026-11-25 (workbook-model 13u) |
| [T450](T450-small-leftovers.md) | PageUp/PageDown step a Browser Graph or Time Series Explorer; sticky-note mark in Project Explorer | S | done 2026-11-25 (graphing, notes-window.md) |
| [T453](T453-explorer-length.md) | Time Series Explorer: intervals of a set X length (rest of T416) | S | done 2026-11-25 (graphing "Time Series Explorer") |
| [T455](T455-cell-fill-down.md) | Cell formulas: `$A$1` references and Fill Down on the Formula Bar (rest of T448) | S | done 2026-11-25 (workbook-model 13u) |
| [T456](T456-browse-books.md) | Browser Graph across workbooks (rest of T410) | S | done 2026-11-25 (graphing "Browser Graph") |
| [T459](T459-report-figures.md) | Report Preview draws its figures (rest of T439) | S | done 2026-11-25 (notes-window.md) |
| [T460](T460-notes-matrices-layouts.md) | Sticky notes on matrix books and layout pages (rest of T421) | S | done 2026-11-25 (notes-window.md) |
| [T462](T462-cell-formula-rows.md) | Formula cells move with their rows on insert, delete and sort (rest of T448) | S | done 2026-11-25 (workbook-model 13u) |
| [T463](T463-pdf-tables.md) | Import PDF Tables (Origin 2021 App): text PDFs into one sheet per page, rows by baseline, columns by overlap; Argos's own reader | M | done 2026-11-25 (import-pdf.md) |
| [T464](T464-excel-cell-formulas.md) | Excel per-cell formulas import as cell formulas (rest of T417, with T448) | S | done 2026-11-25 (import-excel.md); COUNT, AND, OR, NOT 2027-01-01 |
| [T465](T465-repeat-last-plot.md) | Plot > Repeat Last Plot: the last Plot-menu command on the current selection | S | done 2026-11-25 (recent-lists.md) |
| [T466](T466-browser-sort-edit.md) | Project Browser: sort by a column header, edit Long Name/Units/Comments in place (rest of T433) | S | done 2026-11-25 (workbook-model 13s) |
| [T467](T467-slicer-plot-scope.md) | Graph Slicer plot scope (rest of T406/T444) | S | done 2026-11-25 (graphing "Graph Slicer") |
| [T468](T468-flash-fill-parts.md) | Flash Fill reads the first/last 1-4 characters of words (rest of T430) | S | done 2026-11-25 (workbook-model 13r) |
| [T469](T469-operation-params.md) | Operation tree: Parameters... edits a linked analysis' settings and runs it again (rest of T443) | S | done 2026-11-26 (analysis-tools 23) |
| [T470](T470-opj-notes.md) | Notes windows read from and written to .opj files (name, text, folder) | S | done 2026-11-26 (opj-format 13.15) |
| [T471](T471-opj-matrix-read.md) | Matrix books read from .opj files (sheets, size, numbers, X/Y range) | S | done 2026-11-26 (opj-format 13.16) |
| [T472](T472-opj-matrix-write.md) | Matrix books written to .opj files (sheets, size, numbers, X/Y range) | S | done 2026-11-26 (opj-format 13.16) |
| [T473](T473-opj-matrix-labels.md) | Z labels of matrix sheets read from and written to .opj files | S | done 2026-11-26 (opj-format 13.16) |
| [T474](T474-opj-dates.md) | Date, time, month and day-of-week columns read from and written to .opj files | S | done 2026-11-26 (opj-format 4.3) |
| [T475](T475-opj-date-ticks.md) | Date tick formats of graph axes read from and written to .opj files | S | done 2026-11-26 (opj-format 13.14) |
| [T476](T476-opj-plot-rows.md) | Plot row ranges read from and written to .opj files | S | done 2026-11-26 (opj-format 10.5) |
| [T477](T477-opj-layer-color.md) | Layer background colour read from and written to .opj files | S | done 2026-11-26 (opj-format 10.2) |
| [T478](T478-opj-legend-fill.md) | Legend background colour read from and written to .opj files | S | done 2026-11-26 (opj-format 10.8) |
| [T479](T479-freeform-region.md) | Freeform Region tool on graphs; its outline works with the region data entries | M | done 2026-11-26 (graphing 17.12) |
| [T480](T480-latex-stacked-fractions.md) | LaTeX \frac in graph text drawn as a stacked fraction | S | done 2026-11-26 (graphing LaTeX math) |
| [T481](T481-latex-limits.md) | LaTeX large operators and limits with their scripts below and above | S | done 2026-11-26 (graphing LaTeX math) |
| [T482](T482-latex-delimiters.md) | Stretchy LaTeX delimiters (\left ... \right) in graph text | S | done 2026-11-26 (graphing LaTeX math) |
| [T483](T483-latex-matrices.md) | LaTeX matrix environments in graph text (grid of cells in stretchy delimiters) | S | done 2026-11-26 (graphing LaTeX math) |
| [T484](T484-title-tall-math.md) | Axis titles with tall math keep Origin's gap from the tick labels | S | done 2026-11-26 (graphing LaTeX math) |
| [T485](T485-label-math.md) | LaTeX math in worksheet label rows drawn as styled runs | S | done 2026-11-26 (graphing LaTeX math) |
| [T486](T486-browser-folders-matrices.md) | Project Browser lists folders and matrix books with their sheets | S | done 2026-11-26 (workbook-model 13s) |
| [T487](T487-slicer-columns.md) | Graph Slicer with several slicer columns of one sheet | S | done 2026-11-26 (graphing Graph Slicer) |
| [T488](T488-explorer-rescale-y.md) | Time Series Explorer Rescale Y: the detail's Y axis fits each interval | S | done 2026-11-26 (graphing Time Series Explorer) |
| [T489](T489-browser-all-plots.md) | Browser Graph steps every plot of the layer together (by sheet or book) | S | done 2026-11-26 (graphing Browser Graph) |
| [T490](T490-monte-carlo-optimize.md) | Monte Carlo Simulation optimizes controllable inputs (highest Cpk or a target mean) | S | done 2026-11-26 (statistics 51) |
| [T727](T727-clean-room-report.md) | Clean-room report: tasks of claude:work that read Origin's installed code; quoted help text removed | XS | done 2026-12-14 (docs) |
| [T725](T725-empty-graph-name.md) | A graph renamed to a name with nothing left becomes A, as Origin 2016's win -r | XS | done 2026-12-14 (workbook-model 1) |
| [T724](T724-cross-sheet-filters.md) | Plots from two filtered sheets: Origin keeps only rows passing every filter, as Argos (measured) | XS | done 2026-12-14 (workbook-model 13.2a) |
| [T723](T723-opj-panel-links-docs.md) | Docs: the .opj reader already reads panel links (roadmap, feature parity, graphing 15.8 corrected) | XS | done 2026-12-14 (docs) |
| [T720](T720-damaged-files-3.md) | Damaged PDF, .argos project and CHI text files: measured to give errors, never crashes; project sweep kept as a test | XS | done 2026-12-13 (corruption sweep) |
| [T718](T718-matlab-nd-arrays.md) | MATLAB arrays of more than two dimensions: Origin 2016 leaves them out as Argos does (measured) | XS | done 2026-12-13 (import-matlab 3) |
| [T715](T715-excel-parameter-rows.md) | Excel import parameter rows measured (para/udp are from-to ranges; UserParam1 names) | XS | done 2026-12-13 (import-excel 2.1) |
| [T713](T713-spc-subfile-exponents.md) | SPC multi-file spectra: each subfile's own Y exponent, measured as Argos reads it | XS | done 2026-12-13 (import-spc 1) |
| [T707](T707-matlab-sparse.md) | MATLAB sparse arrays dense as Origin's plain import; 7.3 cell arrays by their elements (`c(1,2)`) | S | done 2026-12-13 (import-matlab 2, 3) |
| [T701](T701-matlab-cells.md) | MATLAB cell arrays and 7.3 structures imported, named as Origin's hierarchical import (`c(1,2)`, `st.x`) | S | done 2026-12-13 (import-matlab 2) |
| [T702](T702-shrinking-sources.md) | Column formulas with shorter sources: script ways tried in Origin 2016, none recalculates (no code change) | XS | done 2026-12-13 (workbook-model 10a) |
| [T700](T700-crosstab-edges.md) | Cross tabulation: odds ratio with an empty cell, negative kappa p, Bowker df as Origin 2016 | XS | done 2026-12-13 (statistics 15) |
| [T699](T699-peak-height-threshold.md) | Peak finding: automatic height threshold of the largest abs(y) and a given 0 keeps every peak, as Origin 2016 | XS | done 2026-12-13 (analysis-tools 7) |
| [T695](T695-matlab-structures.md) | MATLAB structures: their fields imported, named as Origin's hierarchical import (`Data1.aa`) | S | done 2026-12-12 (import-matlab 2) |
| [T694](T694-damaged-projects.md) | Damaged Origin projects (.opj, .opju): measured to give errors, never crashes; sweep tests kept | XS | done 2026-12-12 (corruption sweep) |
| [T693](T693-damaged-import-files-2.md) | Damaged files of the other binary importers: a TDMS count that hung the import now an error | XS | done 2026-12-12 (corruption sweep) |
| [T690](T690-damaged-import-files.md) | Damaged HDF5, NetCDF-4, MATLAB, SAS, SIE, SigmaPlot, ABF and HEKA files give errors, never crashes | S | done 2026-12-12 (corruption sweep) |
| [T716](T716-flat-y-fits.md) | Linear fits of a constant y: Origin 2016 leaves r and R-square missing as Argos (no code change) | XS | done 2026-12-13 (fitting-linear) |
| [T722](T722-intersect-order-ends.md) | Intersect: points by X and curve ends on the other curve listed, as Origin 2016 | XS | done 2026-12-13 (analysis-curve-math 7) |
| [T721](T721-crosstab-weights.md) | Cross tabulation with fractional weights and a zero row measured in Origin 2016 (no code change) | XS | done 2026-12-13 (statistics 15) |
| [T719](T719-pca-edges.md) | PCA: a column without spread takes part, as Origin 2016 | XS | done 2026-12-13 (statistics 17) |
| [T717](T717-km-quartile-limits.md) | Kaplan-Meier: a quartile that is not reached has no limits, as Origin 2016 | XS | done 2026-12-13 (statistics 20) |
| [T712](T712-curve-math-gaps.md) | Curve math with gaps and one-point references measured in Origin 2016 (no code change) | XS | done 2026-12-13 (analysis-tools 9) |
| [T711](T711-level-crossing-rows.md) | Level crossing: X indices count rows within the row range, as Origin 2016 | XS | done 2026-12-13 (analysis-tools 14) |
| [T710](T710-integrate-rows.md) | Integrate: i2 of a row range and too few points, as Origin 2016 | XS | done 2026-12-13 (analysis-tools 1) |
| [T706](T706-weibull-axis.md) | Weibull axis: limits and default increment of 15 ranges measured in Origin 2016 (no code change) | XS | done 2026-12-13 (graphing 4) |
| [T705](T705-instrumental-bad-errors.md) | Fits with instrumental weights: a negative error counts as its size, an error of 0 stops the fit, as Origin 2016 | XS | done 2026-12-13 (fitting 3) |
| [T704](T704-quoted-fields.md) | Quoted fields: impasc keeps quotes, impCSV reads them; measured in Origin 2016 (no code change) | XS | done 2026-12-13 (import-ascii 6, 7) |
| [T703](T703-matrix-shrink-gaps.md) | Matrix Shrink: a missing cell counts as 0 in its block, as Origin 2016 | XS | done 2026-12-13 (matrices 4) |
| [T697](T697-analysis-unknowns.md) | Differentiate order! edge quirk, percentile and mode ties measured in Origin 2016 | XS | done 2026-12-12 (analysis-tools 2-4) |
| [T692](T692-constant-autoscale-review.md) | Review fixes: constant-data autoscale (extreme values, custom formula axes, .opj writer) and query comparisons (text branches, Not missing preset) | XS | done 2026-12-12 (graphing 4) |
| [T698](T698-ascii-delimiters.md) | ASCII Space vs Tab/Space delimiters and blanks inside numbers as Origin 2016 | S | done 2026-12-13 (import-ascii 2) |
| [T691](T691-import-names.md) | Import: sheet and book long names from the file name as Origin 2016 | XS | done 2026-12-12 (import-ascii 10) |
| [T689](T689-constant-data-autoscale.md) | Automatic axis range of constant data and single points as Origin 2016 | S | done 2026-12-12 (graphing 4) |
| [T688](T688-ascii-number-spellings.md) | ASCII import: number spellings and Remove Leading Zeros as Origin 2016 | S | done 2026-12-12 (import-ascii 7) |
| [T687](T687-query-missing-comparisons.md) | Row filter and worksheet query: comparisons with missing values false, as Origin 2016's wxt | S | done 2026-12-12 (workbook-model Column > Filter) |
| [T686](T686-measure-importers.md) | HDF5, NetCDF-4, MATLAB 7.3, SigmaPlot, SAS and SIE imports measured in Origin 2016 and matched | M | done 2026-12-12 (import-hdf5/netcdf/matlab/jnb/sas/sie) |
| [T685](T685-formula-missing-and-overflow.md) | Formulas: comparisons with missing values, overflow and 0^0 as Origin 2016 | S | done 2026-12-11 (expression-language 5) |
| [T684](T684-kmeans-iterations.md) | K-means iteration limit below 2 refused, as Origin 2016 | XS | done 2026-12-09 (statistics 18.1) |
| [T683](T683-kmeans-missing.md) | K-means: missing values and too many clusters as Origin 2016 | S | done 2026-12-09 (statistics 18.3a) |
| [T682](T682-ascii-label-lines.md) | ASCII import: label lines of other widths name the columns, as Origin 2016 | S | done 2026-12-09 (import-ascii 4.1) |
| [T681](T681-ascii-detection.md) | ASCII import: data start and delimiter detected as Origin 2016 (35 files compared) | S | done 2026-12-08 (import-ascii 4.1) |
| [T676](T676-wavelet-missing-values.md) | Missing values in the wavelet tools (as Origin 2016) and STFT (refused) | S | done 2026-12-08 (analysis-tools 19.7a) |
| [T675](T675-trace-merge-middle-row.md) | Trace Interpolation: near-equal runs chain and keep the middle row's value, as Origin 2016 | S | done 2026-12-08 (analysis-tools 16) |
| [T674](T674-fft-filter-missing-values.md) | Missing values in FFT Filters (left out, as Origin 2016) and IFFT (refused) | S | done 2026-12-08 (analysis-tools 15.2) |
| [T673](T673-signal-missing-values.md) | Missing values inside signals: Decimation, Convolution and Correlation as Origin 2016 | S | done 2026-12-08 (analysis-tools 13, 13.4) |
| [T672](T672-hdf5-compound.md) | HDF5 compound (record) datasets as a column per member (Origin's naming) | S | done 2026-12-08 (import-hdf5.md) |
| [T671](T671-sie-import.md) | Import nCode / Somat SIE files (decoders run in Argos; Origin's layout, not measured) | S | done 2026-12-08 (import-sie.md) |
| [T670](T670-cdf-import.md) | Import NASA CDF files (Origin's layout) | S | done 2026-12-08 (import-cdf.md); compressed files 2027-01-01 |
| [T669](T669-sas-import.md) | Import SAS data sets (sas7bdat; Origin's reader, not measured) | S | done 2026-12-08 (import-sas.md); compressed and big-endian files 2026-12-31 |
| [T668](T668-jnb-import.md) | Import SigmaPlot notebook worksheets (Origin's reader, not measured) | S | done 2026-12-08 (import-jnb.md) |
| [T667](T667-matlab73-import.md) | Import MATLAB 7.3 MAT-files through the HDF5 reader (T653's layout) | S | done 2026-12-08 (import-matlab.md 4) |
| [T666](T666-netcdf4-import.md) | Import NetCDF-4 files through the HDF5 reader (classic layout; dense links) | S | done 2026-12-08 (import-netcdf.md 4) |
| [T665](T665-hdf5-import.md) | Import HDF5 files (a sheet per dataset; Origin's order and names, not measured) | M | done 2026-12-08 (import-hdf5.md); enum and boolean data sets 2026-12-31 |
| [T664](T664-heka-import.md) | Import HEKA PatchMaster bundle files (Origin's names) | S | done 2026-12-08 (import-heka.md) |
| [T663](T663-abf-import.md) | Import Axon ABF files from pCLAMP (Origin's layout) | M | done 2026-12-08 (import-abf.md) |
| [T662](T662-mdf-import.md) | Import ETAS INCA / ASAM MDF 3 measurement files (Origin's layout) | M | done 2026-12-08 (import-mdf.md) |
| [T661](T661-kgraph-import.md) | Import KaleidaGraph data files (Origin's layout) | S | done 2026-12-08 (import-kgraph.md) |
| [T660](T660-famos-import.md) | Import imc FAMOS files (Origin's layout) | S | done 2026-12-08 (import-famos.md) |
| [T659](T659-spss-import.md) | Import SPSS system files (Origin's layout) | S | done 2026-12-08 (import-spss.md); compressed files and long strings 2027-01-01 |
| [T657](T657-opus-import.md) | Import Bruker OPUS spectra (Origin's layout) | S | done 2026-12-07 (import-opus.md) |
| [T656](T656-tdms-import.md) | Import National Instruments TDMS files (Origin's layout) | S | done 2026-12-07 (import-tdms.md); time stamp channels, and channels after an unread type, 2026-12-31 |
| [T655](T655-mzxml-import.md) | Import mzXML, mzML and mzData mass spectra (Origin's layout) | S | done 2026-12-07 (import-mzxml.md) |
| [T654](T654-spe-import.md) | Import Princeton Instruments / WinView SPE files (Origin's layout) | S | done 2026-12-07 (import-spe.md) |
| [T653](T653-matlab-import.md) | Import MATLAB MAT-files (level 5, plain or compressed; Origin's layout) | S | done 2026-12-04 (import-matlab.md); level 4 files 2027-01-01 |
| [T652](T652-igor-import.md) | Import Igor Pro binary waves and packed experiments (Origin's layout) | S | done 2026-12-04 (import-igor.md) |
| [T651](T651-isf-import.md) | Import Tektronix ISF waveforms (Origin's layout, the preamble's values) | S | done 2026-12-04 (import-isf.md) |
| [T650](T650-edf-import.md) | Import EDF and BDF recordings (Origin's layout and scaling) | S | done 2026-12-04 (import-edf.md); EDF+ and BDF+ annotations and gaps 2026-12-31 |
| [T649](T649-netcdf-import.md) | Import classic NetCDF files (Origin's layout of the 1-D variables) | S | done 2026-12-04 (import-netcdf.md) |
| [T648](T648-spc-import.md) | Import Thermo Galactic SPC spectra (Origin's layout and type names) | S | done 2026-12-04 (import-spc.md) |
| [T647](T647-wav-import.md) | Import WAV sound files (Origin's layout: a column per channel, sampling interval 1/rate) | S | done 2026-12-04 (import-wav.md); A-law and mu-law 2027-01-01 |
| [T646](T646-jcamp-import.md) | Import JCAMP-DX spectra (XYDATA in plain and compressed form, peak tables, compound files) | S | done 2026-12-04 (import-jcamp.md); NTUPLES blocks 2026-12-31 |
| [T645](T645-graph-maker-kinds.md) | Graph Maker plot types: Area, Bar, Stacked Column, Histogram, Box Chart, Violin | S | done 2026-12-03 (graphing "Graph Maker") |
| [T644](T644-graph-maker-drag.md) | Graph Maker: drag columns onto the slots | S | done 2026-12-03 (graphing "Graph Maker") |
| [T643](T643-graph-maker-preview.md) | Graph Maker live preview | S | done 2026-12-03 (graphing "Graph Maker") |
| [T642](T642-graph-maker-panel.md) | Graph Maker Panel slot: one panel per category | S | done 2026-12-03 (graphing "Graph Maker") |
| [T641](T641-graph-maker-group.md) | Graph Maker Group slot: one plot per category | S | done 2026-12-03 (graphing "Graph Maker") |
| [T640](T640-graph-maker.md) | Graph Maker, first slice: X, Y, Color and Size slots, four plot types | M | done 2026-12-03 (graphing "Graph Maker") |
| [T639](T639-mirror-single-copy.md) | The project file stores a mirror's values once (in its source) | S | done 2026-12-03 (workbook-model 13g-1) |
| [T638](T638-mirror-source-deleted.md) | A mirror whose source column is deleted keeps its values as plain data | S | done 2026-12-03 (workbook-model 13g-1) |
| [T637](T637-cell-refs-books-follow.md) | Cell formula references to other books follow that book's rows, renames and deletes | S | done 2026-12-03 (workbook-model 13u) |
| [T633](T633-fill-block.md) | Cell formula Fill Block over a selected range | S | done 2026-12-03 (workbook-model 13u) |
| [T632](T632-cell-refs-other-books.md) | Cell formulas read other workbooks ([Book2]Sheet1!B3) | S | done 2026-12-03 (workbook-model 13u) |
| [T631](T631-formula-marker.md) | Worksheet grid marks cell-formula cells and shows the formula on hover | S | done 2026-12-03 (workbook-model 13u) |
| [T630](T630-fill-right.md) | Cell formula Fill Right (relative columns move along the sheet) | S | done 2026-12-03 (workbook-model 13u) |
| [T629](T629-cell-references-across-sheets.md) | Cell formula references from other sheets follow rows; renamed or deleted columns and renamed sheets | S | done 2026-12-02 (workbook-model 13u) |
| [T491](T491-cell-references-follow-rows.md) | Cell formula references follow inserted and deleted rows (ranges grow and shrink, #REF!) | S | done 2026-11-26 (workbook-model 13u) |
| [T492](T492-pasted-formulas.md) | Pasted spreadsheet formulas (`=...` cells) become cell formulas | S | done 2026-11-26 (workbook-model 13u) |
| [T493](T493-flash-fill-numbers.md) | Flash Fill keeps number and date columns as numbers and dates; dates read as shown | S | done 2026-11-27 (workbook-model 13r) |
| [T494](T494-quantreg-standard-errors.md) | Quantile Regression standard errors and Prob>|t| (robust or iid kernel estimates) | S | done 2026-11-27 (statistics 29) |
| [T624](T624-arima-forecast-variance.md) | ARIMA exact-ML forecast bands from the Kalman state covariance | S | done 2026-12-01 (statistics 43) |
| [T495](T495-arima-exact-likelihood.md) | ARIMA by exact maximum likelihood (Kalman filter; checked against statsmodels) | M | done 2026-11-27 (statistics 43) |
| [T496](T496-monte-carlo-correlations.md) | Monte Carlo Simulation: correlated inputs (Gaussian copula) and a histogram of the output | S | done 2026-11-27 (statistics 51) |
| [T497](T497-adf-pvalues-kpss-auto.md) | Stationarity tests: ADF p-values, finite-sample critical values, automatic KPSS lags (as statsmodels) | S | done 2026-11-27 (statistics 41) |
| [T498](T498-stl.md) | Seasonal Decomposition by STL (loess, robust passes; as statsmodels) | M | done 2026-11-27 (statistics 40) |
| [T499](T499-excel-functions.md) | Excel cell formulas (import and paste) read IF, comparisons and more functions | S | done 2026-11-27 (import-excel, workbook-model 13u); COUNT, AND, OR, NOT 2027-01-01 |
| [T500](T500-proportion-power-options.md) | Power of proportion tests: exact binomial, pooled two-proportion, unequal groups | S | done 2026-11-27 (statistics 12.1) |
| [T501](T501-binned-scatter-bars.md) | Binned Scatter: error bars, a least-squares line, bins of a width (and the graph's columns fixed) | S | done 2026-11-27 (statistics 31) |
| [T502](T502-forest-permutation-importance.md) | Random Forest permutation importance (Breiman's, out of bag) | S | done 2026-11-27 (statistics 44) |
| [T503](T503-cox-ph-transforms.md) | Cox proportional-hazards test on the KM, identity or log time scale | S | done 2026-11-27 (statistics 52); Schoenfeld residual graphs 2027-01-01 |
| [T504](T504-lifereg-settings.md) | Life Data Regression percentiles at several covariate settings | S | done 2026-11-27 (statistics 48) |
| [T505](T505-manhattan-look.md) | Manhattan Plot: alternating colours, a gap between groups, labels of the hits | S | done 2026-11-27 (statistics 33) |
| [T514](T514-manhattan-group-ticks.md) | Manhattan Plot: group names at the centres on the X axis | S | done 2026-11-28 (statistics 33) |
| [T506](T506-chord-matrix.md) | Chord Diagram from a flow matrix (sources down, targets across) | S | done 2026-11-27 (graphing 14.34) |
| [T507](T507-upset-sort-limit.md) | UpSet plot: order (size, degree, sets) and number of intersections | S | done 2026-11-27 (graphing 14.35); Plot Details tab 2027-01-01 |
| [T508](T508-marginal-shared-bins.md) | Grouped marginal histograms share their bins | S | done 2026-11-27 (graphing 32) |
| [T509](T509-lifereg-graph.md) | Life Data Regression graph of percentile lives against a covariate | S | done 2026-11-27 (statistics 48); graph against a chosen covariate 2027-01-01 |
| [T510](T510-network-directed.md) | Network plot with directed edges (arrows from source to target) | S | done 2026-11-27 (graphing 14.33); Network tab 2026-12-31 |
| [T511](T511-upset-degree-colours.md) | UpSet plot coloured by degree | S | done 2026-11-27 (graphing 14.35) |
| [T512](T512-upset-set-colours.md) | UpSet plot coloured by set | S | done 2026-11-27 (graphing 14.35) |
| [T583](T583-batch-reports.md) | Batch Processing writes a linked Notes report for each file (rest of T439) | S | claimed 2027-01-01 (`claude/brave-mccarthy-duh05r`: linked report per file from argos batch). done 2026-11-30 (notes-window.md "Linked reports") |
| [T584](T584-western-blot.md) | Western blot quantification: bands over a loading control, fold change against a control group | S | done 2026-11-30 (statistics 54) |
| [T621](T621-western-log2.md) | Western blot statistics on log2 fold changes (geometric means) | S | done 2026-12-01 (statistics 54) |
| [T620](T620-western-tukey.md) | Western blot: Tukey-Kramer comparisons of every pair of groups | S | done 2026-12-01 (statistics 54) |
| [T593](T593-western-anova.md) | Western blot: one-way ANOVA and Dunnett's test against the control | S | done 2026-11-30 (statistics 54) |
| [T619](T619-qpcr-genorm-steps.md) | qPCR: geNorm stepwise exclusion and pairwise variation V | S | done 2026-12-01 (statistics 50) |
| [T617](T617-qpcr-genorm.md) | qPCR: geNorm stability M of the reference genes | S | done 2026-12-01 (statistics 50) |
| [T616](T616-qpcr-reference-factors.md) | qPCR: one amplification factor per reference gene | S | done 2026-12-01 (statistics 50) |
| [T585](T585-qpcr-reference-genes.md) | qPCR with several reference genes (geometric mean) | S | done 2026-11-30 (statistics 50) |
| T592 | Import PDF Tables: several tables per page (split at wide line gaps, a sheet each, titles kept with their table) | XS | done 2026-11-30 (import-pdf.md; no brief file) |
| T601 | Import PDF Tables: choose pages (PDF Tables window, kept for Re-Import, `argos import --pages`) | XS | done 2026-12-01 (import-pdf.md; no brief file) |
| T602 | Flash Fill as you type: a Flash Fill Suggestion after two typed text examples, filled in one undo step | XS | done 2026-12-01 (workbook-model Flash Fill; no brief file) |
| T622 | Import PDF Tables: cells spanning several columns (titles, grouped headers) no longer merge the columns | XS | done 2026-12-01 (import-pdf.md; no brief file) |
| T623 | Import PDF Tables: tables side by side split at a vertical gutter when their rows do not line up | XS | done 2026-12-01 (import-pdf.md; no brief file) |
| T625 | File > Import > Data Connector...: the source link, its data subset in words, Change Subset, Refresh Now, Auto Refresh, Disconnect | S | done 2026-12-02 (workbook-model 13t2; no brief file) |
| T626 | Data Connector > Change Subset... for Excel books (Excel window from the saved settings and sheets, replaces the book's data) | XS | done 2026-12-02 (workbook-model 13t2; no brief file) |
| T627 | Statistics on Rows: Q1, Median and Q3 per row, as Origin 2016 `rowquantiles` (measured 2026-12-02) | XS | done 2026-12-02 (statistics 10; no brief file) |
| T594 | Flash Fill arithmetic on dates: days between two date columns, a date plus a fixed number of days (stored day values) | XS | done 2026-11-30 (workbook-model Flash Fill; no brief file) |
| [T43](T43-trendlines.md) | On-graph trendlines (linear, polynomial, power, log, exp, moving average) | M | done 2026-11-15 (graphing 18.11); label dragging and single-plot Add/Edit toolbar merged 2026-12-02; any clicked fitted curve editable 2026-12-07; left: grouped/direct toolbar controls, native label placement, Origin fit method/R-squared/averaging unmeasured |
| [T44](T44-ridgeline-plot.md) | Ridgeline chart: offset density curves per Y column | M | done 2026-11-15 (graphing 14.23); left: grouped data, jitter, Origin defaults unmeasured |
| [T45](T45-hexbin-plot.md) | Hexbin plot: hexagonal bins coloured by count | M | done 2026-11-15 (`hexbin`, macOS) |
| [T46](T46-import-themes.md) | Saved import settings: Dialog Theme row (`<last used>`, named themes) in the ASCII, CHI and Excel import windows, `argos import --theme` | M | done, merged 2026-11-15 (import-ascii.md 17); left: Origin measurements of the theme list and defaults |
| [T47](T47-simulate-curve.md) | Simulate Curve: a curve from any fit-library function with typed parameters, window, CLI and MCP | M | done, merged 2026-11-15 (fitting.md 13); Origin's window measured and copied 2026-11-15 (13.1); left: Noise Level, user-defined functions, Simulate Surface |
| [T48](T48-graph-data-tools.md) | Graph Data menu: Mask Data Points (rectangle), Remove Bad Data Points, Move Data Points | M | done, merged 2026-11-15 (graphing.md 20); Mask and Remove Bad measured in Origin 2016 and followed; left: Move Data Points unmeasured (synthetic input fails), other plot kinds, display range |
| [T49](T49-parallel-plot.md) | Parallel Plot and Parallel Index (parallel coordinates) | M | done 2026-11-15 (graphing 14.25, `parallel-plot`, macOS); left: Parallel Sets, curvature, colour map, axis reordering, Origin defaults unmeasured |
| [T50](T50-treemap.md) | Treemap: nested rectangles sized by value (six Origin layouts) | M | done 2026-11-15 (graphing 14.26, `treemap`, macOS); left: Origin defaults/colours/labels unmeasured, hover and drill-down, colour by value |
| [T51](T51-sunburst.md) | Sunburst plot: hierarchy as concentric rings coloured by value | M | done 2026-11-15 (graphing 14.27, `sunburst`, macOS); left: Origin defaults unmeasured, hover and Collapse/Expand drilling |
| [T52](T52-slope-annotation.md) | Slope annotation between two data points (per decade on log axes) | M | done 2026-11-15 (graphing 17.6, Tools > Slope, `--slope`, macOS); Decimal places in Properties, new labels default to two decimals and old projects retain four significant digits; left: native look/interaction measurements; label dragging 2027-01-01 |
| [T53](T53-set-multiple-columns.md) | Set Multiple Columns Values (Ctrl+Shift+Q): one formula over the selected columns with `j` | M | done, merged 2026-11-15 (expression-language 7); Origin's window and `j` measured 2026-11-15 (7.1); left: non-adjacent, locked and text columns in Origin |
| [T54](T54-save-window-as.md) | Save Window As (`.argosbook`/`.argosgraph` window files opened by appending) and Recent Books / Recent Graphs | M | done, merged 2026-11-15 (window-files.md); left: Origin measurements, Save Template As |
| [T55](T55-iir-fir-filters.md) | IIR Filter (Butterworth, Chebyshev I/II, elliptic) and FIR Filter (window, least squares) design and application | L | done, merged 2026-11-15 (analysis-tools 17, `iir-filter`/`fir-filter`, macOS); left: Origin measurements, preview panels, custom FIR window; Bessel is not an Origin method |
| [T57](T57-deconvolution-stft.md) | Deconvolution and STFT (Signal Processing) | M | done 2026-11-19 (analysis-tools 20), not measured; STFT writes a worksheet, not a matrix |
| [T56](T56-user-graph-templates.md) | Save Template As and Plot > User Templates (a graph's look without data, applied to new columns; CLI `--template`) | M | done 2026-11-15 (graphing.md 24): Save Template As, Plot > User Templates, Manage, `argos plot -t NAME`; left: Origin measurements |
| [T534](T534-connector-skip-data.md) | Imported books keep their data out of the project file and read it again on open | S | done 2026-11-30 (workbook-model 13t), not measured |
| [T595](T595-chord-ticks.md) | Chord Diagram ticks and values round the ring | S | done 2026-11-30 (graphing 14.34), not measured |
| [T597](T597-launcher-xdg-root.md) | Launcher: an XDG_DATA_HOME starting at the root counts as absolute, also on Windows | S | done 2026-12-01 |
| [T598](T598-chord-no-ticks.md) | Chord Diagram ticks off (`--chord-no-ticks`, Plot Details Ticks tab) | S | done 2026-12-01 (graphing 14.34), not measured |
| [T599](T599-chord-radial-names.md) | Chord Diagram names along the radius (`--chord-radial-names`, Plot Details Ring tab) | S | done 2026-12-01 (graphing 14.34), not measured |
| [T600](T600-chord-directed.md) | Chord Diagram arrow tips at the targets (`--directed`, Plot Details Ring tab) | S | done 2026-12-01 (graphing 14.34), not measured |
| [T64](T64-significance-plot.md) | Multiple comparisons plot with significance brackets | M | done 2026-11-15 (statistics 23, `significance-plot`, macOS); left: two-way ANOVA, paired and one-sample, Origin measurements, editable brackets |
| [T77](T77-new-graph-and-project-without-data.md) | File > New > Graph and Standard New Graph (empty graph from the default template), Save Project without Data... and Duplicate Project without Data (B12 slice) | M | done 2026-11-16 (`new-graph-nodata`, graphing.md 25, project-file-format.md); Origin behaviour of the two project items unmeasured |
| [T125](T125-drawn-shape-clipboard.md) | Drawn-shape Cut/Copy/Paste (B2 slice) | M | done 2026-11-19 (graphing 17.8): right-click Cut/Copy and page Paste at the clicked point, not measured; left: Ctrl+drag copies; several objects at once 2027-01-01 |
| [T72](T72-copy-paste-format.md) | Graph, axis and legend Copy Format and Paste Format To (B2 slice 1) | M | Partly done. Paste Format To lists and fields of the legend, axis, plot and page menus measured and matched 2026-12-23 (graphing 26.20). Plot format done 2026-12-31 (26.22, not measured). Left: legend rotation and script. |
| [T81](T81-partial-correlation-anova3-rmanova.md) | Partial Correlation Coefficient, Three-Way ANOVA, One-Way and Two-Way Repeated Measures ANOVA (B8 slice) | L | done 2026-11-16 (`partial-corr`, `anova3`, `rmanova`, statistics.md 24-26, Origin 2016 runs reproduced); left: Raw layout, missing values, two-way means comparisons, mean/plot graphs |

Claims: see "Start a task" in [AGENTS.md](../../AGENTS.md). This index is not a second claims ledger. Older branches and
completion rows do not override that table or HANDOFF's inactivity/takeover policy.
