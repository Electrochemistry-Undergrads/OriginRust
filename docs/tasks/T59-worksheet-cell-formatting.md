# T59: Worksheet cell formatting

**Measured and built 2026-12-23.** Format Cells now has Rich Text, Float, Disable Editing,
Ellipsis and the cell's own Display/Digits; sizes are 1..255; HSL converts exactly as Origin's
Colors dialog, RGB fields above 255 included. In the grid, "###" (the default) follows Origin:
numbers never run on, text runs on over empty neighbours, under a selection too, and takes its
cell's fill with it; centred and right-aligned text is aligned in the whole cells it takes. The
measurements and the known differences are at the top of the T59 section of
[GUI 3](../spec/gui-look.md). Still open: the label-cell window, Allow Enter, Custom display,
per-cell Time and Date lists, Dynamic Merge (T813), Ellipsis in print and image output, and the
native order of conditional against manual text colour, and running on with "..." or None without Float (Argos does not).

**Earlier status (2026-12-08):** range formatting, toolbar controls, Format Cells,
shared RGB wells, worksheet category fonts/colours and retained manual data-font
row heights are implemented. The category defaults include Standard, Data,
Column Labels, individual label rows and both headings; the follow-ups below
record their measured scope and implementation policies.

Remaining work includes named colour lists/project palettes, HSL in other choosers/eyedropper,
further dialog and native precedence/sort/storage measurements, and vertical
alignment until a supported worksheet route is established. Rich Text and Float
are implemented separately under [T208](T208-cell-rich-text.md) and
[T214](T214-cell-float.md), with their own limits, and Wrap Text under
[T753](T753-cell-wrap-text.md). Empty-label printing retains T27's documented extent policy.
See [GUI 3](../spec/gui-look.md) and [workbook model 13b](../spec/workbook-model.md).
Older validation counts and then-open items below describe their dated slices;
the earlier status audit added no runtime changes or new native measurements.

## Worksheet Custom HSL input (2026-12-08)

The worksheet Font Color and Fill Color Custom... dialogs add Hue, Saturation and
Luminance alongside RGB. The existing captured range, history, validation, cancellation,
saved wells and RGB project storage are reused; other choosers are unchanged. Three
archived Origin 2016 control tuples support the inferred byte-scale display convention.
GUI 3 distinguishes that evidence from explicit Argos input bounds/rounding/gray-hue
policies and the still-unmeasured Native HSL edits and boundaries. The exact RGB seed
survives opening/accepting without an HSL edit, avoiding quantization-only history.
Formatting, strict App all-target Clippy, all 26 related worksheet-colour tests
(including six new UI and three conversion/reference tests), inventory 52 and
whitespace checks pass. The original missing-Hue baseline fails on the unchanged
chooser; the RGB no-op control passes. An initial exact-roundtrip colour was
replaced with an independently verified lossy fixture before the passing suite.
Full-workspace/local-main integration remains pending.

**Initial implementation history:** steps 1, 2 and 4 done 2026-11-15 (`cell-format`). Step 3 first toolbar slice adds selected cells/rows/columns/label targets to T58's shared dispatch: installed font, size, Bold/Italic, basic text colours, mixed-state summaries, stale-request protection and one-step Undo. Grid point sizes and derived row geometry are corrected, including print/image geometry. Basic Origin 2016 toolbar/font/row-growth measurements are in GUI 3; `codex/t59-format-toolbar` passes fmt, strict workspace/all-target Clippy, all 3,934 workspace tests (8 ignored), 17 toolbar regressions and the inventory check; the desktop rendering was inspected. Merged to main with the T74/Line Series integration; remaining work is listed below. Slice 2 (`codex/t59-worksheet-controls`) adds worksheet Underline, basic fill/None and contextual Ctrl+B/I/U after Origin measurements; fmt, strict workspace/all-target Clippy, all 3,971 workspace tests (8 ignored), 26 related toolbar regressions, the inventory check and an inspected isolated desktop capture pass. Slice 3 (`codex/t59-worksheet-dialog`; fmt, strict workspace/all-target Clippy, 4,051 workspace tests with 8 ignored, all 40 related UI regressions, the 338-item inventory and inspected desktop pass) measures the separate Worksheet Properties/category defaults and enables the measured Set Data Style > More... path to the existing Format Cells dialog. The fictitious Default placeholder is removed; Rich Text/Wrap Text/Float remain disabled under B5. Slice 4 (`codex/t59-custom-colors`) adds worksheet-only Custom... text/fill RGB choices after native chooser measurements (GUI 3), with explicit OK/Cancel, stale request and effective no-op guards, compact data/label targets and existing project/companion persistence. Fmt, strict workspace/all-target Clippy, all 4,146 workspace tests (8 ignored), all 47 related UI regressions, the 330-item inventory, eight Python tooling tests, unchanged source/goldens and inspected compact desktop choosers pass. Slice 5 (`codex/t59-classic-colors`) adds the other 16 native Classic presets for worksheet text/fill in a compact submenu, completing all 24 RGB choices (both native palettes measured; GUI 3). Five UI regressions cover every RGB pair, Undo/no-ops, menu closure, stale requests, compact columns/labels, persistence and graph/RGB compatibility. Fmt, strict workspace/all-target Clippy, all 4,157 workspace tests (8 ignored), all 52 related UI regressions, inventory 327, eight Python tooling tests, unchanged source/goldens and inspected desktop submenus pass on the combined T97 tree. Remaining: bulk/Standard/header font defaults, category colors/text controls, vertical alignment, persistent/sticky row heights, named colour lists/project palettes and remaining dialog/precedence measurements. Printing still omits empty label rows, including styled ones, under its existing T27 extent policy.
Excel export slice (`codex/t59-xlsx-formats`) combines existing resolved worksheet fonts,
point sizes, style flags, text/fill RGB and horizontal alignment with column number/date/time
formats. Label offsets, overlapping/reset ranges, blank cells and mixed data retain their
semantics; conditional colours export as a reported snapshot. Omitted label/future-cell styles
and partial transparency have explicit limits (workbook-model 13b).
Formatting, strict workspace all-target Clippy and 4,169 combined tests pass
(8 existing ignored), including all six independent output regressions and all 50 existing
Excel tests. Inventory, eight Python tooling tests, unchanged source/golden hashes and an
independent openpyxl file review pass. No UI, renderer or project-model changes. No project-model, import,
GUI, toolbar or print changes. Six independent output regressions and all 50 existing Excel
tests pass. Combined workspace validation follows before publication.

Vertical-alignment measurement slice (`codex/t59-cell-vertical-align`, 2026-11-16):
selected A1 and Worksheet Properties Data Format/Size controls were inspected in Origin
2016. No vertical text-alignment choice was found in these routes; another supported
route and its mutation semantics remain unestablished (GUI 3). No model/UI field was
added from that negative evidence. Successful captures and identity-guard cleanup are
hashed locally; failed/unselected/early-paint attempts are excluded.
Formatting, strict workspace all-target Clippy and 4,205 combined tests pass
(8 existing ignored); inventory, eight Python tooling tests and frozen source/golden
hashes pass. Six Native actors and their owned instances/guards/helpers are terminal;
accepted screenshots/control lists were inspected and hashed. This is a measurement
slice; supported per-range vertical alignment remains unestablished.

Vertical-alignment documentation audit (codex/t59-cell-vertical-alignment,
2026-11-16): current worksheet Format-tab and wproperties documentation supplies
no supported per-range route. GUI 3 separates the 2023b Data Info/tooltip table
alignment feature from worksheet cells; those controls do not establish worksheet
mutation behavior. The earlier accepted 2016 probes remain bounded negative
evidence. No new Native probe, Rust/model/UI/export change or parity claim is made.
Per-range implementation stays deferred until its worksheet route is established.
The exact latest verified Rust source is retained: fmt, strict all-target Clippy
and 4,369 tests passed (eight ignored), with all 912 source/fixture/asset hashes
unchanged. Inventory283 and documentation whitespace checks pass.

Worksheet Data-default slice (`codex/t59-worksheet-default-fonts`, 2026-11-16): native
family/size application, manual 12-over-20 priority, future columns and the Font apply-mask
are measured (GUI 3). A separate Format > Worksheet/F4 dialog applies sparse Data defaults
beneath manual ranges, with the existing grid/print/image geometry policy, Excel effective
styles and `.opj` companion loss reporting. Remaining bulk/Standard/header propagation, other worksheet tabs,
category colors/text controls and native sticky geometry remain open. Formatting, strict
workspace all-target Clippy and 4,293 combined tests pass (8 existing ignored),
including all11 new model/UI/output regressions. Inventory, eight Python tooling tests,
frozen source/goldens, independent openpyxl review and inspected desktop captures pass.

Label-size slice (`codex/t59-label-default-fonts`, 2026-11-16): five Native2016 cases
establish independent Long Name/Units/Comments sizes for existing/future columns and
specific-over-bulk priority in both operation orders (GUI3). Sparse point-size fields and
the F4 category selector apply those three categories; Data family/size remain independent.
Category drafts survive switching, Apply/OK commits together, and existing manual-label
precedence remains an explicitly unverified Argos policy. Label family and all broader
category mutators stay disabled. Existing derived geometry and T27 omission rules remain.
Project/OPJ companions and effective Excel label styles retain sizes; omitted label defaults
warn without styling data blanks. Formatting, strict workspace all-target Clippy and all
4,302 combined tests pass (8 existing ignored), including all17 category-font regressions
and six new label-size regressions. Inventory, eight Python tooling tests and frozen source/
goldens pass. Independent openpyxl output review and fresh desktop captures were inspected;
all owned builders, Native/App instances, helpers and guards are terminal.

Reusable Custom RGB wells (codex/t59-custom-color-wells, 2026-11-17):
worksheet toolbar text/fill Custom... and Format Cells share the graph/editor
profile pool. Add saves an opaque draft colour without applying formatting;
choosing a well seeds the existing numeric or optional-colour draft. Existing
OK/Apply commits, Cancel retains preferences and discards unapplied formats,
and removal changes only the pool. GUI3/workbook13b/graphing7.12 record the
documented chooser contract and explicit Argos profile/menu policies, with no
fresh Native2016 measurement. Only the two private dialog UI functions and
shared menu's dialog-versus-submenu boundary change; storage/model/grid/font
defaults/IO remain unchanged. Named lists/project palettes, HSL/eyedropper,
category-default work and other measurements remain open.
Fmt, strict workspace/all-target Clippy, all4,445 tests (eight ignored),
inventory275 and eight Python tests pass with all925 source/fixture/asset hashes
frozen. Five new regressions cover both dialog routes, Add/Cancel/restart,
optional colours/Apply, no-op/Undo, compact columns/labels, stale guards,
removal and full worksheet/native-companion saves. Existing graph/editor wells
also pass after the shared menu gains a dialog boundary. Fresh private-profile
desktop Add in worksheet text/fill choosers, restart and Format Cells saved-well
choices/Apply/Undo match a complete saved worksheet; restored image-export pixels
match exactly. Choose/Apply/Undo do not rewrite preferences. Both owned apps and
guards close0; initial fixture-type pilots are excluded and source stays fixed.

Label-family slice (`codex/t59-label-default-families`, 2026-11-16): the official Format-tab
manual supplies the family-control contract for Long Name, Units and Comments (GUI3).
Native2016 category controls were observed, but ineffective family assignments/posted commits
are excluded; later COM activation refused before instance creation. No new family mutation
parity is claimed. Optional independent family strings, installed chooser/search, existing
manual/future-column policy and Automatic clearing preserve the shipped point-size schema and
Data behavior. Family-only edits keep sizes absent; Undo/drafts, project/OPJ companions and
Excel label styles share existing paths. Native family/Auto/manual parity and broader
categories remain open. Formatting, strict workspace Clippy, Nextest (4,356 passed, 8 skipped),
workspace doc tests, inventory and eight Python tooling tests passed. All 23 category-font tests
passed, including the six new family tests. The desktop review showed the category fonts on
existing and new columns. An independent XLSX reader confirmed the effective font styles and
preserved numeric values, and the SVG retained the label text.

Column Labels follow-up (2026-11-21). F4 sets a common family and size for Long
Name, Units, Comments, formula and parameter label cells. Individual label and
manual properties take precedence. Origin 2016 size coverage and the documented
family control are recorded in GUI 3.

Column Header and Row Header follow-up. Worksheet Properties sets the font
family and size of column names, row numbers and label-row captions. Origin
2016 size measurements and Argos's grid and print sizing rules are in GUI 3.

Standard font follow-up. Worksheet Properties sets the sheet's base family
and point size beneath category and manual values. Grid, print and image
geometry scale with the Standard size. The Origin 2016 size and family probes
used the worksheet's `wks.fsize` and `wks.font` properties (GUI 3).

Formula label follow-up. F4 > F(x)= sets family and size for formula label
cells below manual formatting and above Column Labels. Origin 2016 size,
precedence and new-column measurements are in GUI 3.

Data color follow-up. Worksheet Properties > Data sets independent text and
fill defaults with the existing color picker and saved wells. Origin 2016
scope and manual priority were measured. Grid, print, worksheet images and
Excel apply the resolved colors (GUI 3 and workbook model 13b).

Column Labels color follow-up. Worksheet Properties > Column Labels sets
text and fill defaults for Long Name, Units, Comments, F(x)= and parameters.
Origin 2016 probes cover blank labels, future columns and manual priority in
both operation orders. Print, worksheet images and Excel use the resolved
colors (GUI 3 and workbook model 13b).

Individual label color follow-up. Worksheet Properties adds text and fill for
Long Name, Units, Comments and F(x)=. Origin 2016 measurements cover individual
scope, both application orders with Column Labels, future columns and manual
priority (GUI 3 and workbook model 13b).

Heading color follow-up. Worksheet Properties adds independent text and
fill for Column Header and Row Header. The Origin 2016 probe covers the
corner, new column headings, row numbers and label captions. The grid and
print use the colors, and Excel reports their omission (GUI 3 and workbook
model 13b).

Standard color follow-up. Worksheet Properties sets the Standard text color
for data and labels and the Standard fill for data. Origin 2016 Format tab
probes cover blank cells, new columns and category and manual priority.
Argos uses the scopes in the grid, print, worksheet images and Excel
(GUI 3 and workbook model 13b).

Missing display follow-up. Worksheet Properties > Data toggles numeric
missing markers in the grid, print and worksheet images. Origin 2016
measurements cover on/off, zero, literal dashes, unused rows, PNG and PDF.
Argos saves the explicit display choice as worksheet metadata (GUI 3 and
workbook model 13b).

View switches follow-up. The Worksheet Properties View tab edits label-row
captions, both headings, both grid directions and page-break preview
through T92's existing worksheet view settings. Origin 2016 scope probes
and combined View/Format history are recorded in GUI 3.

Size counts follow-up. Worksheet Properties edits allocated rows and actual
columns. Origin 2016 probes cover growth, tail deletion, zero counts and
Auto Add Rows. Argos uses sparse blank rows and the existing column and
row operations with one Undo step (GUI 3 and workbook model 13b).

Header measurements follow-up. Size sets Column Header Height and Row
Header Width as percentages of a 16 px row and 67 px column. Origin 2016
probes cover changing each band, zero, Standard font scaling and default
PNG and PDF exports. Argos saves the explicit grid settings independently
of View visibility (GUI 3 and workbook model 13b).

Body measurements follow-up. All Rows Height and All Columns Width edit
the body geometry used by the grid, print and worksheet images. Origin
2016 probes cover different percentages, individual sizes, new columns,
and Standard point-size changes (GUI 3 and workbook model 13b).

Top-gap follow-up. Gap From Top sets the worksheet grid's top offset.
Origin 2016 probes cover its units, Standard font changes and the
default PNG and PDF export scope (GUI 3 and workbook model 13b).

Auto Add Rows follow-up. The Miscellaneous switch allows the viewport
to raise the sparse row allocation. Size applies the viewport floor
while it is enabled, and an explicit smaller Row Number still trims
the data to the requested row. Origin 2016 probes cover maximising,
restoring and last-row Enter (GUI 3 and workbook model 13b).

Fit Sheet to Window follow-up. The Miscellaneous switch sizes the
displayed data grid against its workbook viewport. The grid and
worksheet image and PDF paths retain the last fitted dimensions after
the switch is cleared (GUI 3 and workbook model 13b).

Resize Cells follow-up. Worksheet Properties > Miscellaneous measures
displayed content with optional width and height bounds. Resize Selection
only confines measurement and sizing to the selected rows and columns.
The grid, worksheet image and PDF use the resulting dimensions, and Undo
restores the previous sizes (GUI 3 and workbook model 13b).

Ignore Hidden Rows follow-up. Worksheet Properties > Miscellaneous lets
a sheet include filter-hidden input values in plots and analyses. The
worksheet filter controls which rows appear in the grid. Each source
sheet supplies its own setting, and Apply or OK saves the setting with
Undo (GUI 3 and workbook model 13b).

Manual data-font height follow-up. Toolbar and Format Cells edits retain
the greatest row height reached before or after changing a data font. Smaller
text therefore keeps the enlarged row, with formatting and height changes in
the same Undo step. Whole-column targets use compact intervals, including
their open-ended tails; whole-row insert/delete shifts the saved intervals.
This follows the existing Origin 2016 font-growth and shrink observations in
GUI 3, without a new native measurement. Range and future-row scope follows
Argos's existing formatting targets.

The saved minimums use `Worksheet.font_row_sizes`, omitted when empty and
defaulted for older projects. Grid, print and worksheet images apply them
before explicit sizes. Explicit row heights and fitted sheet dimensions still
take precedence. Label rows retain their derived heights; category-default edits
do not create minimums. Argos projects and OPJ companions retain the minimums; the bare
legacy OPJ writer reports their omission.

Validation: formatting, strict Core/App/IO Clippy, 71 Core, 58 IO and 66 App
tests, plus the greyed-item inventory check. The new checks cover retained grid
heights, Undo/Redo, complete worksheet saves and reopening, compact whole-column
state, row insertion/deletion, print and selected-image geometry, explicit-size
precedence and the bare OPJ loss warning.

Conditional fill priority audit (2026-12-07; scoped checks passed 2026-12-08). The current OriginLab
manual explicitly places matched conditional fill above manual toolbar fill (GUI 3 and workbook
model 13b). The existing resolver follows this order. A Core integration regression covers both
application orders, match changes and rule removal restoring the saved manual fill, unaffected
cells and unchanged saved ranges. No format model, evaluator or output behavior changes.
Native2016 precedence and text-colour priority remain unmeasured; this closes only the documented
fill-priority gap. Formatting, strict Core all-target Clippy, all 27 cell-format tests,
the inventory check and whitespace checks pass. Full workspace validation and local main
integration remain pending.

**Size:** L. **Branch:** `cell-format` (model/dialog), `codex/t59-format-toolbar` (toolbar/font geometry), `codex/t59-worksheet-controls` (underline/fill/keys), `codex/t59-worksheet-dialog` (dialog measurements/More entry), `codex/t59-custom-colors` (one-off RGB chooser), `codex/t59-classic-colors` (24 Classic worksheet presets), `codex/t59-xlsx-formats` (Excel cell styles). **Priority:** P0, wave 1.
**Spec:** [workbook model](../spec/workbook-model.md), new Cell formats section;
[GUI](../spec/gui-look.md) 3. **Inventory:** the worksheet-wide `T59` menu location now opens the bounded Data-font dialog; the three unsupported text-control choices are B5.
**Depends on:** T58's toolbar dispatch (slice 3). Model/dialog work can start independently.
**Ownership:** worksheet format model, range maintenance, grid and print drawing, Format Cells
window; worksheet adapter behind T58's dispatch. Coordinate worksheet/sheetops/grid edits with
existing cell-note, conditional-format and frozen-pane work.

## Goal

Format selected cells, rows, columns and label rows: bold/italic/underline, font/size, text/fill
colours and alignment. Formats follow the data through sheet operations, survive saves, and
appear in printed sheets and worksheet images. Numeric display format remains Column Properties.

## Origin facts

GUI section 3 records Format Cells on cell/column/row menus, Set Data Style > More... opening
the selected-range Format Cells dialog, and Ctrl+U underlining a selected column. Origin 2016
has no Default data-style entry. F4 opens separate Worksheet Properties with nine Apply To
categories and Data > Standard priority; visible cell/dialog defaults are recorded in GUI 3.
The X-Function index names `wcellformat`.
**Measured 2026-11-16:** custom Font Color/Fill Color slot opens Colors/Custom; RGB 17/34/51 text and 32/128/224 fill apply only to A1. Palette storage/HSL/eyedropper remain open (GUI 3).
**Measured 2026-11-16:** worksheet U button, Ctrl+B/I/U, Fill Color red/None, independent label
underline and data-only whole-column underline; GUI 3 records the synthetic UI runs.
**Measured 2026-11-15:** selected-cell Arial 9 pt default, Bold/Italic, Times New Roman, red text,
mixed-size blank field, first-cell mixed Bold state and row growth. Size-step buttons were disabled.
Reducing font size leaves Origin's enlarged height. Argos now retains manual
data-font minimums as described in the follow-up above; explicit row heights and
fitted dimensions take precedence. Label/category-only edits retain their
separately documented geometry policy.
**Not measured:** remaining Format Cells controls and mutation rules, remaining worksheet category-default
family/manual-priority and unsupported-category rules, rich text inside a cell, precedence of manual/conditional colours, sort behaviour and
bare `.opj` storage. These native parity gaps do not mean the existing Argos
rules are unimplemented: conditional colours override manual colours, and range
formats follow their rows during sorting (workbook model 13b). Those are explicit
Argos choices until native mutation measurements establish otherwise; project
and OPJ-companion persistence retain the existing formatting state.

## Where

- New `crates/core/src/cellformat.rs`, compatible default/empty `Worksheet.cell_formats`.
  Store column IDs plus row spans and label-row addresses, with optional style properties.
  Whole-column styling must not allocate one record per row.
- `crates/core/src/notes.rs`, `sheetops.rs`: follow the existing maintenance pattern for row and
  column insert/delete/sort/move/duplicate/append, including column-ID remapping.
- `crates/core/src/condformat.rs`: existing `CellStyle`/`CellStyles` supply conditional colours;
  define explicit resolution with manual styles and cache lookups by document revision.
- `crates/app/src/grid.rs` (`body_cell`, frozen overlays), new `dialogs/cell_format.rs`,
  `toolbar.rs` worksheet target and contextual Ctrl+B/I/U shortcuts.
- `crates/plot/src/sheet.rs`, `crates/core/src/sheet_print.rs`: identical resolved styles.
- `crates/io`: `.argos` round trip; unsupported `.opj` fields warn/persist in companion per
  ADR 0008. Excel font/colour export if small, otherwise record as a leftover.

## Steps

1. Specify range/overlap/clear semantics and label-row addressing; implement model tests for
   all mutations above, undo/redo and append remapping. Record unmeasured decisions in the spec.
2. Draw styles and build Format Cells. One commit on OK/Apply; Cancel is inert. Test imported
   and new sheets, filtered selections, frozen panes and a whole-column million-row selection.
3. Add T58's worksheet adapter once its dispatch lands. Enable Format > Worksheet/Cell, the
   column/cell/row Format Cells items and Set Data Style > More... only when each is implemented.
   Rich Text/Wrap Text/Float are separate text controls (B5), not Clear Formats.
   The worksheet entry must implement its measured worksheet-wide scope, not merely alias a
   cell dialog with misleading semantics.
4. Verify print/image rendering, save/reopen, `.opj` warnings/companion and any Excel export.
5. Measure Origin's remaining dialog and precedence rules; reconcile and record differences.

## Done when

Styles work from toolbar and dialog, survive selection and structural operations, print as shown,
round-trip without loss, and all six inventory locations are enabled or reassigned with reasons.
Task-workflow checks pass. Conditional and manual formats interact as documented.

## Don't

Do not add merged cells, borders or rich text inside a cell here. Do not alter numeric display
formats, allocate per-cell styles for a whole column, or allocate while drawing every cell.

## Worksheet HTML colour entry (2026-12-08)

The worksheet toolbar's Font Color/Fill Color > Custom... chooser accepts opaque HTML RGB hex
input alongside its existing decimal channels. This follows the current Origin custom-colour
documentation, with no new Native2016 measurement. GUI3 records the six-digit syntax, synchronization
and validation policies. The private chooser draft feeds preview, Add to Custom and OK/Enter;
invalid input cannot commit a previous valid colour, and a saved well can recover the draft.
Cancel, effective no-ops, captured-target guards and complete project Undo/Redo retain their
existing behavior. The stored colour model and graph/Format Cells pickers are unchanged.

Three new UI regressions cover both properties, complete Undo/Redo, cancellation, invalid input,
RGB/HTML synchronization, equivalent spellings and preference-only saved wells. The first failed
at the missing HTML field before implementation. Formatting, strict App/all-target Clippy,
all 15 chooser/saved-well UI tests, the greyed inventory and diff checks pass. The input helper now
explicitly clears selected text when testing an empty field. Full workspace validation and
local-main integration remain pending.
HSL, eyedropper, named lists and the earlier measurement leftovers remain open.

## Manual colours during ascending sorts (2026-12-08)

Origin 2016 now supplies bounded native evidence for part of the earlier sort gap
(GUI 3, **Manual colours during ascending sorts**). Three synthetic two-column controls
used A = 30, 10, 20 and B = 300, 100, 200, with explicit per-cell colours from
`wcellcolor` and `wsort` ascending by A over rows 1..3.

- Sorting A:B moves both columns' manual fills with their values: red/blue/white becomes
  blue/white/red as the rows become 10/100, 20/200, 30/300.
- The separate text-colour control moves red/blue/green to blue/green/red with those rows.
- Sorting only A moves its values and fills; B retains both its 300/100/200 values and
  original red/blue/white fills.

All 36 numeric readbacks and six before/after PNGs passed controls, and all six original
images were inspected. The fresh instance/helper exited, the native mutex was released,
and the existing instance's PID/start-time identity was preserved. Local provenance:
`target/t59-native-sort-v2/run-1796746636543630500/` in the measuring worktree.

This confirms the existing selected-column manual text/fill reordering behavior covered by
`cellformat::sorting_moves_formats_with_their_rows`; no Rust/model/UI/IO change was needed.
The earlier dated histories remain intact. Descending, tied, missing or masked rows,
other formatting properties, conditional precedence and native storage remain separate
measurements; these three controls do not close the full worksheet-formatting brief.

## Manual colours with descending keys and ties (2026-12-08)

Six further fresh worksheets extend the earlier ascending-only measurement (GUI 3,
**Manual colours during descending and tied sorts**). Separate fill and text-colour
controls sort both columns over rows 1..4. With distinct keys, descending rows become
40/401, 30/301, 20/201, 10/101 and both properties follow their values.

For A = 20, 10, 20, 10 and B = 201, 101, 202, 102, native ascending output is
10/102, 10/101, 20/202, 20/201; descending on a fresh copy is
20/201, 20/202, 10/101, 10/102. Thus equal keys reverse their initial order in this
ascending fixture and retain it in this descending fixture. Manual fills and text
colours follow the actual permutation in all six cases. Argos's existing sort is
stable in both directions, so the ascending tie order is an observed difference;
no general native tie algorithm is inferred and no Rust behavior changes here.

All 96 numeric readbacks and twelve directly inspected original PNGs pass controls.
The helper exits normally; the ownership guard closes its verified native process
through the retained handle after COM Exit. Both are terminal, the native mutex is
released and the pre-existing instance identity is preserved. Local provenance:
`target/t59-sort-edges/run-1796755211516176000/` in the measuring worktree.
Earlier dated history is unchanged. Missing/masked rows, other style properties,
conditional precedence and native storage remain open, as does broader tie-order parity.

Missing-key manual-colour sort controls (codex:apple, 2026-12-08):
four fresh Origin 2016 worksheets used A = 20, missing, 10, 30 and B = 201, 901, 101, 301,
with separate manual fill/text controls for ascending and descending `wsort` over both columns.
Ascending gives missing/901, 10/101, 20/201, 30/301; descending gives 30/301, 20/201, 10/101,
missing/901. Manual colours follow each source row, including the blue missing-key row in both
directions (GUI3). All 64 cell results/64 `ISNA` flags and eight original before/after PNGs were
checked; all PNGs were inspected directly. The helper exited successfully, the verified fresh
Origin closed after COM Exit without guard-forced termination, and the shared mutex was released.
No Origin instances were present before or after this run. Local provenance:
`target/t59-sort-missing-v2/run-1796764202715940700/` in the measuring worktree.
The two prior startup failures remain excluded; the fresh run succeeds after COM recovery.
No Rust, toolbar, chooser, model, rendering or sort-engine change is needed. Source hashes match
the accepted T220 scoped pin (fmt, strict Core/App all-target Clippy, 1,174 Core tests and one UI
test); this documentation slice's fmt/inventory/whitespace/history checks pass.
Earlier dated histories are preserved; this slice does not change Custom HSL controls. Masked rows, other style properties,
conditional precedence and native storage remain open; these controls do not infer a tie algorithm.

## RGB/HTML/HSL integration (codex:gmail, 2026-12-08)

The accepted HSL-JG1 e03db4f5 worksheet changes coexist with the previously accepted
HTML chooser. The active RGB, HTML or HSL form supplies Preview, Add, OK and Enter;
invalid input cannot reuse an older valid colour. Valid edits in another form and
saved wells recover the draft. An unedited rounded HSL display preserves exact RGB
and HTML colours, including the lossy 32/128/224 reference. Existing captured-target,
revision/generation, cancellation, history and persistence paths remain unchanged.

Formatting, strict App all-target Clippy, all 32 selected worksheet colour/UI/math
tests, inventory and whitespace checks pass on the frozen reconciled App sources.
Three additional UI cases exercise HTML seed/no-op preservation, invalid-form recovery
in both directions, Enter from HTML and exact RGB recovery after an invalid HTML edit.
The accepted HSL conversion helper is unchanged from e03db4f5 and the HTML parser
from fa7ab6b2 (matching Git blobs, with Windows checkout line endings). Core/Plot are unchanged from the separately checked combined 88b37be1
checkpoint (1,182 Core tests and 923 Plot library tests). These are scoped receipts;
full-workspace/local-main integration remains pending. Existing native evidence and
the distinction between observed controls and Argos input policies are retained.

## Format Cells numeric RGB/HSL drafts (2026-12-08)

Text and fill controls add a separate RGB / HSL... numeric chooser using the checked
shared conversion. The last edited numeric group controls validity; displaying HSL
preserves exact RGB and numeric edits retain the existing opacity. Use/Enter chooses
only the local optional colour, and the outer Apply/OK retains the captured range,
changed-property masks and history. Both Cancel boundaries, None, Clear Formats,
existing RGBA swatches and saved wells keep their paths. Add from the numeric draft
stores only a valid opaque preference without choosing it or formatting the sheet.
Two private draft slots live only within their Format Cells window.

The shared optional-colour widget, Worksheet Properties, worksheet toolbar chooser,
parent edit/apply/clear engine, pool, model, renderer and IO remain unchanged. GUI3
records these bounded Argos UI policies and refers to graphing7.4 for the shared
math and archived display evidence. No new native HSL mutation, input-bound or
Format Cells picker geometry measurement is claimed.

The baseline has one expected missing numeric-entry failure and one passing existing
None/opacity/history control. Six UI cases cover both draft boundaries, invalid active
groups and Enter, exact RGB/opacity, captured-cell scope/history, compact columns and
independent labels, preferences, save/reopen and rendered output. Formatting, strict
App/all-target Clippy, all 20 related Format Cells tests, the 52-location inventory
and diff checks pass. The actual UI-produced worksheet was saved and reopened in
both project formats and exported to PNG/SVG; the PNG was inspected. Rendering
preserves the project, and one Undo restores both the whole project and exact
worksheet PNG bytes. Shared optional-colour, parent engine, Properties, RGBA and
math/source hashes are checked and frozen. Full workspace verification and
local-main integration remain pending; no full-suite or native mutation is claimed.

## Combined Format Cells/import compatibility (codex:gmail, 2026-12-09)

The exact 5264181e numeric chooser is integrated with the existing RGB/HTML/HSL
worksheet chooser and the fc80e114 shared-well import child on source 4f54ad95.
All 63 selected Format Cells/custom-colour/palette tests, formatting, strict
App all-target Clippy, inventory, whitespace and source-hash checks pass. The
shared optional-colour widget, Properties, parent edit/apply/clear/history,
None/RGBA controls, other pickers and math remain unchanged. The accepted six UI
cases exercise captured-cell scope, compact columns, independent labels, exact
RGB/source opacity, both draft boundaries, invalid input, preferences and saves.
The fresh worksheet PNG was inspected: only the captured cell receives green
text and gray fill. Its SVG/source/artifact hashes and both format reopens pass;
Undo restores the project and original worksheet-image bytes. These are scoped
receipts, not a full-workspace/local-main result or a new native HSL measurement.

## Worksheet Properties numeric RGB/HSL drafts (2026-12-08)

All nine Format categories offer the checked numeric chooser beside the existing
text/fill swatches and saved wells. Only shared-helper visibility changes; the
chooser body, RGB/HSL math, opacity/None/pool semantics and Format Cells behavior
are retained. Local picker state is bound to category and tab, discarding unfinished
numeric choices on a switch while keeping colours already chosen in category drafts.
Outer Apply/OK, captured sheet/revision/generation guards, manual/default precedence,
fonts, views, sizing, model and persistence use the existing parent engine. GUI3
records these bounded Argos policies, without a new native mutation or bounds claim.

The baseline has one expected missing Properties numeric-entry failure and one
passing legacy None/opacity/tab/history control. Six UI cases cover nine distinct
category pairs, exact RGB/opacity, invalid active groups and Enter, both draft and
context-switch boundaries, preferences and stale contexts. Independent Python
colorsys agrees with all nine primary/gray fixtures. Formatting, strict App/all-target
Clippy, all 38 related Properties tests, the 52-location inventory and diff
checks pass. The actual UI-produced worksheet was saved/reopened in both formats
and exported to PNG/SVG; its PNG was inspected. One Undo restores the whole
project and exact worksheet PNG bytes. Chooser bodies, parent engines, math,
pool and source/artifact hashes are checked and frozen. Full workspace verification
and local-main integration remain pending; no full-suite or native mutation is claimed.

Format Cells/Properties HTML follow-up (codex/johan-t59-cells-html, 2026-12-09):
the shared local numeric chooser adds HTML alongside RGB/HSL using the checked
graph HTML draft logic in a private child. GUI3 records the bounded ASCII hex
syntax, last-edited validity, exact untouched RGB, source opacity and separate
Use/Apply/Cancel/preference boundaries. Both parent dialogs, optional-colour wrapper,
conversion math, pool, captured targets and project storage remain unchanged.
No fresh native measurement or native syntax/opacity parity is claimed.

The unchanged-runtime baseline selects the new missing-HTML guard and the existing
HSL/opacity/no-op control; it fails only at `Cell text color: HTML` while the
control passes. Four new UI cases cover both dialog routes, text/fill, source alpha,
captured selection, invalid HTML/last-edited RGB-HSL recovery, Enter/Cancel, saved
wells/no-op/history, missing cell-target and Properties revision/generation guards,
and project/companion exports. The first related run had 15 passes and one
new fixture failure: it incorrectly expected Format Cells to close on arbitrary
revision changes. The corrected fixture removes its captured workbook to
exercise its existing target guard; Properties retains both revision/generation
cases. Runtime and assertions about full project/history preservation stay fixed.
The second attempt exposed an invalid empty-workbook fixture before the guard;
normal window removal replaces that fixture, retaining a valid project. Both failed
run reports and source pins are archived; no runtime correction was needed.
Formatting, strict App/all-target Clippy, all 16 related numeric-colour
tests, the 52-location inventory and diff checks pass. Both actual UI worksheets
save/reopen in both project formats and export to PNG/SVG; both PNGs were inspected.
One Undo restores each entire project and exact original worksheet PNG bytes.
Source/artifact hashes and unchanged parent dialogs/wrapper/math/pool are checked
and frozen. Full workspace verification and local-main integration remain pending;
no full-suite or native syntax/opacity parity is claimed.

Format Cells stale-draft follow-up (codex/johan-t59-cell-lifetime, 2026-12-09):
the prior presence-only target check allowed an old Format Cells draft to remain
open after external revisions and whole-project replacement with reused IDs.
The dialog now captures document generation/revision and closes stale drafts, using
the existing Properties snapshot policy. Its own Apply refreshes the revision so
repeated Apply and unchanged OK remain usable. GUI3 records this conservative Argos
lifecycle rule; no new native measurement or native interaction parity is claimed.

Only two snapshot fields/constructor values, the early show guard and post-Apply
revision refresh change in runtime. Edit masks, calculations, target construction,
numeric chooser bodies, Properties, shared math/pool, history and files stay fixed.
The unchanged-runtime baseline has one stale-draft failure and one repeated-Apply
control pass. An initial inconclusive 0/2 baseline is archived: its font-style
control omitted existing retained row heights. The corrected control uses two
colour changes while retaining full-project/captured-target/two-step Undo assertions;
runtime stays unchanged. Four UI cases cover external edit/replacement, Undo/Redo, numeric drafts
after Apply, no-op OK, changed live selection, exact captured targets and whole-project
history preservation. Numeric stale-close coverage also verifies exact export pixels.
Formatting, strict App/all-target Clippy, all 33 related Format Cells/Properties
tests, the 52-location inventory and whitespace checks pass. Four new UI cases
verify the captured-target/repeated-Apply control, stale edit/replacement, external
Undo/Redo, numeric draft lifetime and exact stale-close export pixels. Snapshot-only
runtime scope and source hashes are checked and frozen. Full workspace verification
and local-main integration remain pending; no full-suite or native interaction parity
is claimed.
