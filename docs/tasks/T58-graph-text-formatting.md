# T58: Graph text formatting and the Format toolbar

**Step 4, toolbar and dialog (branch `op-t58-toolbar`, 2026-12-23):** measured and recorded in
graphing 7.13. Done: toolbar greying of B/I/U/x2/subscript on graph objects, Origin's size steps,
Greek as the Symbol font, Line Color on legends, plots and axes, and the Text window's button rules
and order. Left: a text background (Fill and Line on labels and titles), layer and tick-label
selection, in-place editing with its toolbar rules, and the dialog settings shown grey.

**Status:** open; recovered and refined 2026-11-15 from the paused cloud planning session.
First renderer slice (`codex/text-decorations`): inline underline/strikethrough now use nested
run styles and shared paths, with resolved-face OpenType metrics, script/rotation/anchor and
export regressions, plus SVG and font-independent stroke PNG goldens. Six Origin 2016 Arial
controls are recorded in graphing 7.1. This leaves the rest of step 1 and steps 2-4 open;
all 15 UI inventory locations still awaited wiring at that slice. This rendering work is separate from the multiple-comparisons plot
(`T64-significance-plot.md`). Formatting, strict workspace all-target Clippy and the combined
3,624-test suite pass (eight existing ignored); the 421-item inventory and eight Python tooling
tests also pass.
Second renderer slice (`codex/text-run-colors`): indexed `\cN(text)` colours compose with
nested font/script styles and underline/strikeout strokes. The 24-colour Classic list and
numeric boundaries are measured from Origin 2016 EMF records (graphing 7.2); independent
glyph/stroke/export fixtures and new colour SVG/PNG goldens cover them. Font switching,
combined scripts, other special colour syntax and the separately claimed editor/toolbar
work remain open. Formatting, strict workspace all-target Clippy and 3,654 combined tests
pass (eight existing ignored), as do the 414-item inventory and eight Python tooling tests.
Third renderer slice (`codex/text-run-rgb`): RGB-tagged numeric colour escapes use the
measured one-based text-code convention, including channel borrows, black/white boundaries
and nested restoration. Graphing 7.3 records ten native RGB and twelve boundary controls;
seven regressions and new SVG/stroke PNG goldens cover glyphs, strokes and vector/raster
exports. Font-family switches, combined scripts and other special colour tags remain open;
editor/toolbar work stays with its owners.
Formatting, strict workspace all-target Clippy and 3,677 combined tests pass (eight existing
ignored); inventory 407 and all eight Python tooling tests pass.
Editor slice (`codex/t58-text-editor`): free-label Text window selection/caret buttons and
live export-renderer preview are implemented; Unicode selections, nested/toggled formats,
Normal, empty drafts, Cancel/Apply/history and saved-project preservation are covered.
Origin's documented Text-tab workflow and explicitly unmeasured choices are recorded in
graphing 7.5. Title/legend editor reuse, the two title menu entries, inline font/colour
selection and combined-script insertion remain open; the separate Format/renderer claims
retain their scopes. This does not complete all of step 2 or the whole brief.
Formatting, strict workspace all-target Clippy and 3,725 combined tests pass (eight
existing ignored); inventory validation, eight Python tooling tests and the inspected native
app capture also pass. All twelve owned UI/helper/preview tests pass in the complete suite.
Whole-object toolbar slice (`codex/t58-format-toolbar`): shared target/snapshot/dispatch;
installed family, size, Bold/Italic, measured 1.2 size scaling and eight basic font colours for
selected labels/legends/titles. Seven toolbar locations enabled; the six other toolbar controls
and two title-menu entries remain. Graphing 7.4 records measured controls and the native legend
Bold/Italic difference; Argos's whole-font flags are explicit choices. No renderer/editor,
worksheet adapter or new model/file-format fields in this slice. UI regressions cover selection,
Undo/Redo, validation, stale actions/palettes, SVG and native/companion saves. Remaining steps are
still open; the renderer and text-editor results above are preserved.
Formatting, strict workspace all-target Clippy and the combined 3,713-test suite pass
(8 existing ignored), with all seven toolbar UI regressions, source-hash checks,
the 397-item inventory and eight Python tooling tests; a desktop capture was inspected.
Title/legend editor reuse (`codex/t58-title-editors`): the existing X/Y axis title entries and
title/legend Edit Text routes use the shared selection editor and actual-object preview.
Automatic text, raw metadata/legend notation, base fonts, visibility, draft cancellation and
history are preserved; read-only title/region facades reuse existing rendering rules (7.7).
The two title-menu entries are enabled. Inline family/colour pickers, combined-script insertion
and remaining renderer gaps still need their separate slices. Final combined validation passed formatting, strict workspace all-target Clippy and
3,957 tests (eight existing ignored), including all 21 related editor tests. Inventory
and eight Python tooling tests pass; X-title, Y-title and legend desktop captures were
inspected, and their four editor/test source files remain unchanged on the combined tree.
Selected-text colour slice (`codex/t58-inline-colors`): the shared text editor offers eight
named Classic colours through Text color, with selection/caret insertion, idempotent recolouring
and style/literal/reference preservation (graphing 7.8). The renderer and base font are unchanged.
Automatic text stays automatic when the menu is dismissed; changed colour remains a draft until
Apply/OK. Existing history and native/Origin-companion persistence are used. Broader/custom
colour controls, inline family selection and combined-script insertion remain separate work.
Formatting, strict workspace all-target Clippy and 3,981 combined tests pass
(eight existing ignored), including all 29 related editor UI/helper/preview tests.
Inventory validation, eight Python tooling tests and three inspected desktop captures pass;
the editor/test source hashes remain unchanged through validation and capture.

Fourth renderer slice (`codex/text-run-fonts`): full-name inline font-family switches now
reach run measurement, glyphs and decoration metrics, including nested restoration,
styles/scripts/Greek and rotation. Graphing 7.6 records nineteen native family/name controls
and their limits; eight regressions plus SVG/stroke PNG goldens cover the shared export
path. Combined scripts and special colour/name aliases remain open. Editor and shared
Format toolbar work stay with their owners.
Formatting, strict workspace all-target Clippy and 4,037 combined tests pass (eight existing ignored).
The 340-item inventory and eight Python tooling tests pass; all workspace tests ran
with four test threads, retaining every test and assertion.

Fifth renderer slice (`codex/text-script-pairs`): `\=(sub,sup)` uses measured shared
columns, 60% script size and 49% up / 35% down baselines, with maximum branch advance,
literal commas, empty branches, nesting and inherited style restoration. Graphing 7.10
records twenty native controls and four size checks. Independent placement/parser,
font/decoration/anchor/rotation/export regressions and SVG/stroke PNG goldens cover it.
Combined-script **editor insertion** remains separate; other unsupported escape codes,
font aliases and the separately owned custom-colour/editor work remain open.
Formatting, strict workspace all-target Clippy and 4,047 combined tests pass (eight existing
ignored), including all ten paired-script regressions and the real legend/tick/rotated-title
case. The 340-item inventory and eight Python tooling tests pass. All workspace tests ran
with four test threads, retaining every test and assertion; source/golden hashes stayed fixed.

Custom RGB editor slice (`codex/t58-custom-text-colors`): Text color > Custom RGB... adds
validated Red/Green/Blue fields and an explicit draft choice using the published RGB renderer
encoding (graphing 7.9). Menus stay open while editing; invalid values cannot be applied.
The existing selection/caret, style/literal/reference preservation, history and persistence
paths are reused, including the newly published font-family and paired-script renderer rules.
No renderer, base-font, project-model or worksheet formatting behaviour changes. Full named
Classic palette expansion and other editor insertion controls remain separate work.
Formatting, strict workspace all-target Clippy and 4,062 combined tests pass
(eight existing ignored), including all 37 related editor UI/helper/preview tests.
Inventory, eight Python tooling tests and four inspected desktop captures pass, including
the real RGB popup with verified channel values; editor/test source hashes are unchanged.

Full named Classic editor palette (`codex/t58-classic-editor-colors`): the shared
label/title/legend Text color menu keeps its eight basic choices and adds the other 16 in
More Classic colors, using all 24 measured index/RGB values from graphing 7.2/7.8. The compact
menu grouping is Argos policy. Existing draft, typing focus, automatic text, Apply/OK/Cancel,
history, style/reference/base-font and project/companion rules are reused; a named choice
also seeds the custom RGB picker. Six UI regressions cover every index and rendered RGB,
Unicode/script selection, idempotence, automatic-text dismissal, titles/legend persistence
and RGB compatibility. Fmt, strict workspace/all-target Clippy, all 4,221 workspace tests
(eight existing ignored), all 95 related formatting UI/helper/preview tests, inventory 309,
eight Python tooling tests, unchanged source/goldens and inspected desktop controls pass on
the combined T61/T103 source. Other colour lists/palette storage and remaining editor
insertion controls stay open.

Full Classic graph-toolbar palette (`codex/t58-classic-toolbar-colors`): selected labels,
legends and X/Y titles now offer all 24 measured Classic font colours through the existing
captured font requests. More Classic colors reuses the worksheet presets; worksheet custom RGB
and graph object Fill/Line retain their own controls. Five graph regressions exercise every
colour on all four text targets and rendered output, entire-project scope and one-step Undo,
no-op/stale requests, styles/SVG and native/companion roundtrips. Graphing 7.4 records the accepted
Origin palette pixels and the explicitly excluded fresh pilot. The shared text editor is unchanged.
Remaining editor family/script insertion, other native colour lists and palette storage stay open.
Fmt, strict workspace/all-target Clippy, all 4,238 workspace tests (eight ignored), all 100
related formatting UI/helper/preview tests, inventory 306 and eight Python tooling tests pass
on combined T104/T105/T106/T60 source, with unchanged source/goldens. Fresh desktop
submenu and Royal captures from the tested executable were inspected.

Inline font-family editor (`codex/t58-inline-font-family`): Text font searches installed
families and applies the measured full-name escape to a selection or empty caret group in the
shared label/title/legend editor. Family replacement is idempotent and preserves other styles,
base fonts, literal blocks and legend references. Search/dismissal keeps automatic text;
changes stay drafts through the existing Apply/OK/Cancel/history paths. Six UI and four helper
regressions cover Unicode/scripts/focus, rendered families, styles, Symbol mapping, unsafe
fragments, project replacement and native/companion persistence. Graphing 7.5/7.6 records the
existing accepted Origin controls and the explicitly separate Argos picker policy. Remaining
combined-script insertion, special escape aliases and other palette lists/storage stay open.
Fmt, strict workspace/all-target Clippy, all 4,248 workspace tests (eight ignored), all 110
related formatting UI/helper/preview tests, inventory 306 and eight Python tooling tests pass
with unchanged source/goldens on combined T104/T105/T106/T60 source. Fresh desktop font-search
and Times draft-preview captures from the tested executable were inspected.

Paired-script editor (`codex/t58-paired-script-editor`): Paired scripts in the shared label/
title/legend editor provides lower/upper text fields and inserts the existing measured paired
column syntax. Raw selection seeds the lower branch; either branch can be empty. Literal
commas, Unicode, styles/fonts and outside text survive, while unsafe fragments and legend
sample/row-spanning selections remain unchanged. The action stays a draft, restores typing
focus after the column, and reuses preview/Apply/OK/Cancel/history/persistence. Six UI and four
helper regressions cover actual shared-column glyphs, scope, syntax, stale projects and saves.
Graphing 7.10 separates the existing native renderer measurements from this Argos UI policy.
Native whole-object Bold/Italic differences, special escape aliases, other palette lists/storage
and further properties-dialog measurements remain open.
Fmt, strict workspace/all-target Clippy, all 4,262 workspace tests (eight ignored), all 120
related formatting UI/helper/preview tests, inventory 304 and eight Python tooling tests pass
with unchanged source/goldens on integrated T107 source. Fresh desktop script fields
and shared-column draft preview from the tested executable were inspected.

Custom RGB graph-font toolbar (`codex/t58-graph-font-rgb`): Font Color > Custom RGB... offers
0 to 255 channel fields, a live swatch and Apply/Cancel; valid Enter also accepts. It changes
only the captured selected label/title/legend base-font colour through existing requests.
Invalid/dismissed/stale/no-op choices retain the existing safety/history rules. Worksheet
custom controls, graph Fill/Line and inline editor colours are separate. Seven UI regressions
cover all four targets/rendered colours, boundaries, invalid text, reseeding/no-op, Enter/Cancel,
stale requests, inline-colour precedence, styles and native/companion persistence. Fresh owned
Origin RGB/black/white property and pixel controls are recorded in graphing 7.4; the malformed
first pilot is excluded and the numeric submenu is explicit Argos layout. Other colour lists,
Auto, palette storage, special escape aliases and native dialog measurements remain open.
Fmt, strict workspace/all-target Clippy, all 4,274 workspace tests (eight ignored), all 127
related formatting UI/helper/preview tests, inventory 299 and eight Python tooling tests pass
with unchanged source/goldens on integrated T108 source. Fresh desktop seeded RGB,
invalid-input and closed-menu captures from the tested executable were inspected.

Empty font-name follow-up (`codex/t58-font-aliases`, 2026-11-16): an empty `\f:(...)`
remains literal, matching the accepted Origin 2016 N6 record and 21 fresh controls with a verified Courier parent.
Three regressions
cover exact text, inherited family/style/width and shared vector/raster output. Valid names,
whitespace-name behaviour and current unknown-family fallback are preserved. Modern special
font defaults are documented as a separate 2022b feature; no unmeasured alias mapping is added.
Graphing 7.6 records the native evidence and limits. Fmt, strict workspace/all-target Clippy
and all 4,296 workspace tests pass (eight ignored), including all 11 font regressions.
Inventory 293 and eight Python tooling tests pass with frozen source/goldens and four test threads.

Protected substitution text renders `\h(...)` literally and prevents symbol and name
expansion inside legend `\h(...)` and `\v(...)` spans. Graphing 7.11 records the documented
example and Argos's literal-body rules. Formatting, strict workspace Clippy, Nextest (4,562 passed and
8 skipped), doc tests, inventory and eight Python tooling tests passed.

`\cpN(text)` resolves the indexed plot's representative color in free graph labels and
their exports (graphing 7.11). Scene regressions cover two layers, a hidden earlier plot,
line and symbol colors, underlining, nested colors and fallback to the enclosing color.
Formatting, strict workspace Clippy, Nextest (4,566 passed and
8 skipped), doc tests, inventory and eight Python tooling tests passed.

Ordinary legends now resolve `\cpN(text)` in their owning layer, including shared-frame
legends that display other layers' plot names. Width, drawing, scene preview and exports
use the same resolved text styles. Regressions cover substituted names, alignment, literal
text, missing slots and live style changes (graphing 7.11). Formatting, strict workspace Clippy, Nextest (4,570 passed and
8 skipped), doc tests, inventory and eight Python tooling tests passed.

Cartesian X/Y titles and their scene previews now resolve `\cpN(text)`, including
opposite, inward and shared-panel placements. The existing shared-panel title owner
supplies the color. Scene and SVG regressions cover title placement, decoration color
and the interaction with the base title color (graphing 7.11).
Formatting, strict workspace Clippy, Nextest (4,573 passed and
8 skipped), doc tests, inventory and eight Python tooling tests passed.

**Size:** L, four independently mergeable slices. **Branch:** `text-format`.
**Priority:** P0, wave 1; the owner's first priority. Follow HANDOFF's agent/model rules.
**Spec:** [graphing](../spec/graphing.md) 7 and 16; [GUI](../spec/gui-look.md) 1 and 4;
[command map](../spec/ui-command-map.md) toolbar and shortcut tables.
**Inventory:** 0 locations tagged `T58` in [greyed-items](greyed-items.md).
**Ownership:** graph text model/rendering/editor; Format toolbar dispatch. T59 owns its worksheet
adapter. Coordinate shared `graph.rs`, `toolbar.rs`, actions and menus with other claims.

Format-bar remainder slice (format-bar-rest): Underline, Superscript, Subscript, Greek, Fill Color and Line Color
are enabled for their graph targets (new `object_format` module, graphing 7.4): whole-text markup on labels and
explicit axis titles, Fill on rectangles/circles and the legend background, Line on drawn objects and straight lines.
Whole-text wrapping, target limits and palettes are unmeasured Argos choices; Origin 2016 measurement, the title
menu items and the editor remain open.

## Goal

Select a title, text label or legend and apply bold, italic, underline, font, size and colour in
one undo step. In its text editor, select characters and apply scripts, Greek or other formatting
with buttons and preview. Screen and every export must agree. Examples: `H\-(2)O`, `\g(m)A`,
`j / mA cm\+(-2)` and a bold panel letter.

Classic object Fill/Line palette follow-up (`codex/t58-object-classic-colors`): the existing
rectangle/circle/legend-fill and drawn-object/straight-line targets offer all 24 Classic colours,
retaining the basic eight and adding More Classic colors. Fresh Origin 2016 rectangle/line
getters and 24 EMF pen/brush controls establish the RGB values (graphing 7.4). Menu grouping
and legend mapping remain explicit Argos choices. Existing captured requests, selection,
history and saves are reused; no model, renderer, IO or public basic-palette change.
Custom object RGB, Auto, other lists and palette storage remain open.
Fmt, strict workspace/all-target Clippy and all 4,307 tests pass on the integrated worksheet
label-size source (eight ignored), including
five new object regressions and all 23 related palette/object tests; inventory293 and eight
Python tests pass. Source/goldens stayed frozen; current submenu and colour-effect desktop
captures were inspected and all own app/reference/helper actors closed.

Custom object RGB follow-up (`codex/t58-object-rgb`): the existing supported Fill/Line targets
offer Custom RGB... with validated channels, preview, Apply/Cancel and Enter. Fresh Origin 2016
rectangle fill/outline and straight-line controls establish five RGB values including black,
white and mixed channel boundaries (graphing 7.4). Numeric menu layout, white draft seed for None
and the existing legend mapping remain Argos choices. Captured request, selection, history,
stale/no-op and native/companion rules are reused; all 24 Classic presets and None remain.
No model/backend/font/worksheet picker changes. Auto, other lists and palette storage remain open.
Fmt, strict workspace/all-target Clippy and all 4,360 workspace tests pass (eight ignored),
including all seven new and 37 related regressions. Inventory283 and eight Python tests pass;
source/goldens stayed frozen. Current seeded/invalid/applied desktop captures and rendered RGB
pixels were inspected, with every own app/reference/helper actor closed. Earlier setter-only
automation pilots are excluded from appearance evidence.

Installed font abbreviations (`codex/t58-inline-font-aliases`, 2026-11-18): graph text
expands a case-insensitive family prefix when it identifies one installed family. Exact
family names take priority and ambiguous prefixes use the existing fallback. Layout and
SVG use the same resolved family, including for nested Symbol and paired-script runs.
All 666 plot-crate tests passed. Graphing 7.6 records Argos's matching policy and the
remaining Native 2016 and configurable-default gaps. Formatting, strict workspace Clippy, Nextest (4,474 passed and
8 skipped), doc tests, inventory and eight Python tooling tests passed.

Overbar (`codex/t58-text-overbar`, 2026-11-18): graph labels, titles and legends can use
`\ab(text)` to draw a bar over the enclosed text. The renderer keeps one continuous stroke
through nested styles and paired scripts, with the same glyph placement and advance. SVG
and other backends receive that stroke from the shared scene. Graphing 7.11 records the
documented contract and Argos's placement choices. Native geometry, dot and tilde remain
open. Formatting, strict workspace Clippy, Nextest (4,485 passed and
8 skipped), doc tests, inventory and eight Python tooling tests passed.

Dot and tilde accents (`codex/t58-text-accents`, 2026-11-18): `\ad(text)` and `\at(text)`
use the shared accent-span renderer. The marks center over the text, stack with overbars,
and retain placement through paired scripts, rotation and SVG output. Graphing 7.11 records
the documented syntax and Argos's nominal geometry. Formatting, strict workspace Clippy, Nextest (4,487 passed and
8 skipped), doc tests, inventory and eight Python tooling tests passed.

Legend line separators (`codex/t58-text-line-spacing`, 2026-11-18): a standalone `\sep:nn`
adds a percentage of the base font size between standard legend entries. Separators leave
column membership intact, and the frame height accounts for the gaps. Graphing 7.11 records
the Origin 2022b syntax and Argos's column and placement rules. Formatting, strict workspace Clippy, Nextest (4,489 passed and
8 skipped), doc tests, inventory and eight Python tooling tests passed.

Free graph-label line separators (2026-11-18): explicit line breaks and standalone `\sep:nn`
use shared scene rows. Font styles and rotation span the label, and the label stays one pickable
object. Graphing 7.11 records the documented escape and Argos's row geometry. Formatting, strict workspace Clippy, Nextest (4,536 passed and
8 skipped), doc tests, inventory and eight Python tooling tests passed.

Prime notation follow-up (codex/t58-escape-alias-audit, 2026-11-16): exact closed
prime/double-prime escapes now use Unicode U+2032/U+2033 with existing run styles,
script columns and rendering. Graphing 7.11 records the official documented
contract (FAQ159 minimum Origin2015SR0), strict syntax and explicit unmeasured
Native glyph geometry/combining offsets. The alias audit retains 7.6's deferral
of post-2016 special defaults; no lookup or font configuration is invented.
Six regressions compare parser, style restoration, literal/malformed/depth rules,
placement/rotation, exports and real graph contexts with Unicode controls.
Fmt, strict workspace/all-target Clippy and all 4,369 tests pass (eight ignored), including all six new regressions. Inventory283 and eight Python tests pass with all 912 source/fixture/asset hashes frozen. Fresh actual/Unicode/verbatim desktop captures were inspected; actual and Unicode PNG exports match all pixels, while verbatim differs. Raw notation and graphs survive .argos and OPJ companion saves. All own build/app/helper actors are terminal; remaining T58 controls and other claims stay open.

Reusable Custom RGB wells (codex/t58-color-list-storage, 2026-11-17): graph font,
fill and line pickers share a profile pool. Add to Custom saves a valid draft
without editing the graph; Cancel leaves the preference available. Choosing a
well reuses captured requests and existing history; context removal changes only
the pool. Graphing7.12 separates FAQ130's documented 2016+ custom wells from later
Color Manager/system-list features and records all storage/UI policies as Argos
choices. Applied colours keep existing saves/exports; unused wells are not a
project palette. Worksheet/editor reuse, named lists, OTH/PAL, Auto and broader
native measurements remain open. No fresh Native measurement is claimed.
Fmt, strict workspace/all-target Clippy, all 4,391 tests (eight ignored),
inventory281 and eight Python tests pass with all917 source/fixture/asset files
frozen. Eleven new regressions cover pool/storage and actual picker wiring.
Fresh private-profile desktop controls exercise Add without Apply, Cancel,
restart, shared font/fill/line reuse and Undo. Saved complete graphs match
independent expectations, restored export pixels match exactly and choosing/Undo
do not rewrite preferences. All three owned apps and guards close successfully;
initial removal-menu pilots are excluded and the passed source remains fixed.

Shared text-editor Custom wells (codex/t58-editor-custom-wells, 2026-11-17):
the existing private inline-colour picker reuses the published profile pool.
Add to Custom leaves the text draft/document unchanged; a saved choice uses the
existing selection/caret RGB command and numeric-field seed. Existing Apply/OK,
Cancel, automatic-text, legend-reference, base-font and generation rules remain.
Only Picker::show and new UI regressions change; pool storage, rewrite/apply
engines, toolbar and worksheet controls are unchanged. Graphing7.12 identifies
the compact inline integration as Argos policy under the documentation contract,
without a new Native2016 measurement. Worksheet reuse, named/project palettes,
OTH/PAL, Auto and other remaining measurements stay open.
Fmt, strict workspace/all-target Clippy, all4,440 tests (eight ignored),
inventory275 and eight Python tests pass on the integratedT120-T124 tree, with
all924 source/fixture/asset hashes frozen. Five new UI regressions exercise
preferences/drafts/history, selection/caret/focus, titles/legend rendering,
automatic-text removal, generation rejection and native/companion round trips.
Fresh owned accessibility controls Add in the editor, restart and select actual
text, choose the saved well, Apply and Undo. Saved whole graphs match independent
expectations, restored export pixels match exactly, and preferences are not
rewritten by choose/Apply/Undo. Both apps and guards close0. Initial test setup
and menu-name pilots are excluded; six production lines stay fixed through validation.

Worksheet-sourced point labels use the shared renderer for inline styles, scripts, literal
spans and plot colors. Frame and White Out widths follow the rendered text. The documented
Label-column escape behavior and Argos's plot-slot rules are recorded in graphing 7.11.

Conditional horizontal spacing supports bare `\sc` and grouped `\sc(text)` in the
shared graph text parser. Missing metadata can leave consecutive escapes, which render
as one space between visible values. Legend frame measurements and exports use the
same runs. Graphing 7.11 records the current documentation and the Origin 2016 EMF
probe, which drew the escape literally.

Literal legend captions use `\ww(text)` and wrap within a width budget derived from the
layer frame. Continuation lines are left-aligned, retain their entry's legend column and
expand the frame without repeating the sample. Graphing 7.11 records the current
documentation, the single-line Origin 2016 probe and Argos's width rule.

Custom legend text accepts `%(CRLF)`, `%(CR)` and `%(LF)` before plot substitutions.
They use the normal legend row layout and stay literal in protected spans and worksheet
metadata. Graphing 7.11 records the Origin 2016 raw legend controls.

Custom legends accept raw tabs and `%(TAB)` to place entries at horizontal stops.
The tab grid starts at each row's left edge, scales with the legend font, and
counts trailing tabs in the frame width. Graphing 7.11 records the Arial measurements.

An ordinary legend's **Legend > Text Color Follows Plot** option follows its samples
and preserves the fixed color for when the option is turned off. Inline color
overrides still apply. Graphing 7.11 records the Origin 2016 EMF measurements, and
opj-format 10.8 records the native OPJ fields and companion behavior.

The Format toolbar can also choose **Font Color > Auto** on an ordinary legend.
A preset or custom color switches the legend to fixed text color as one undoable
edit. Graphing 7.11 records the documented toolbar route and measured fixed-color
switch.

Individual legend markers accept `\l(n,s:points)` and `\l(n,s:pPercent)` for
scatter and Line+Symbol samples. Graphing 6.4 records the Origin 2016 dimensions
and Argos's normalized sizing rules. The plotted marks and caption positions
retain their existing geometry.

Data-backed marker samples also accept a one-based source row, as in
`\l(n,row,s:5)`. Ordinary samples use the first plotted row's color or
bubble size, and Text Color Follows Plot uses the resulting sample color.
Graphing 6.4 records the scope and Origin 2016 measurements.

Line samples accept `\l(n,LineWidth:points)`, `\l(n,LineWidth:pPercent)` and
`\l(n,Length:pPercent)`. The stroke and layout use the sample overrides while
the plot retains its saved style. Graphing 6.4 records the current OriginLab
examples, the Origin 2016 probes and Argos's spacing rule.

Line+Symbol legend samples accept `style:s` for a single marker, `style:l`
for the line, and `style:sls` for a line joining two markers. The selected
components share the ordinary sample's layout and use any applicable size
overrides. Text Color Follows Plot uses the stroke color for line-only samples.
Graphing 6.4 records the current OriginLab examples and Argos's placement rules.

Fixed axis-title font colours (2026-12-01): preset and custom toolbar colours disable
the selected X or Y title's Follow Plot flag, even when the stored RGB is unchanged.
The colour and flag share one history step; other font changes keep Follow Plot.
Graphing 7.4 distinguishes this Argos toolbar policy from the documented axis-title
option and the renderer's existing first-plot limitation. Fmt, strict App all-target
Clippy, all 26 focused formatting tests and inventory pass, including the regression
that failed on the baseline, rendered colours, whole-project scope, Undo/Redo, stale
requests and exact graph/SVG reopen in `.argos` and OPJ companion saves. The worksheet
context dispatch stays fixed. Full workspace verification and local merge remain
pending; toolbar Auto and the title substitution renderer are unchanged.
Fresh Origin 2016 fixed-title property reads and EMF colours confirm red X and blue
Y titles with an unchanged black legend caption; the failed Follow Plot probe step
is excluded from parity evidence (graphing 7.4).

Axis-title context follow-up (2026-12-01): **Text Color Follows Plot** toggles the
existing X/Y title flag with a check and one Undo step, retaining its fixed RGB
backup. A fixed toolbar colour clears the option. Graphing 7.4 records the current
OriginLab context-menu contract and existing first-drawable-plot rendering limit;
the failed native `axis -tt` controls remain excluded. Fmt, strict App all-target
Clippy, all 10 focused UI tests, inventory and frozen-source checks pass.
Full workspace verification and local main merge remain pending. No Core, Plot,
worksheet geometry or file-format fields change.

Whole-font underline follow-up (2026-12-01): the Format toolbar recognises the
existing saved font underline on explicit labels and X/Y titles. Turning it off
clears the flag and any single outer underline wrapper in one history step,
preserving partial inline styles, other font fields and the selected object.
Other markup buttons retain the flag; ordinary markup toggles are unchanged.
Graphing 7.4 records this Argos policy without new native parity claims or model
fields. Both new regressions fail on the unchanged baseline. Fmt, strict App
all-target Clippy, all 38 related tests, inventory and frozen-source checks pass
with the fix, including both axes, rendering, history, partial-style preservation
and exact graph/SVG project/companion reopen. Full workspace checks and local main
merge remain pending.

Dynamic-text underline follow-up (2026-12-01): the Format toolbar toggles the
existing font underline for legends and automatic or empty X/Y titles, preserving
raw references, metadata-derived names, colour-follow flags and source data. The
explicit non-empty label/title markup route and worksheet range behavior remain
unchanged. Graphing 7.4 records this Argos policy without a new Native2016 parity
claim or model field. Both new UI regressions fail on the unchanged baseline
because Underline is disabled. Fmt, strict App all-target Clippy, all 38
related graph/worksheet formatting tests, inventory and frozen-source checks pass.
The tests cover dynamic metadata, raw legend references, whole-project scope,
Undo/Redo, no-op/stale selection and exact graph/SVG project/companion reopen.
Full workspace checks and local main merge remain pending.

Whitespace font-name follow-up (2026-12-07): fourteen fresh Origin 2016 controls verify Arial
inside padded or whitespace-only font switches under Courier New and Times New Roman, with
the enclosing family restored afterward. Padded Symbol keeps Latin text. The shared renderer
uses that measured fallback while retaining nested styles and existing font lookup for valid
names (graphing 7.6). Configurable modern default-font aliases remain open. The scoped
regressions cover family/width restoration and SVG/EPS/EMF/raster agreement; integration
validation is recorded on the board.

Scoped formatting, strict Plot all-target Clippy, all 844 Plot tests, inventory and whitespace
checks pass. Both new regressions fail on the unchanged renderer and pass with the fix.
Full workspace validation and local main integration remain pending.

Indexed title text/colour follow-up (2026-12-08; scoped checks passed): Cartesian X/Y titles
resolve current-layer numeric `%(n,@option)` references with the existing metadata decoder.
Follow Plot uses the first valid explicit numeric source's colour; original plot slots stay stable
when another plot is hidden. Fixed RGB, automatic titles, axis/tick colours and raw saved text stay
unchanged. Protected/unsupported numeric references stay literal and inserted metadata is not rescanned.
Graphing 7.4 records the documentation contract and Argos's multiple-reference priority policy.
Review coverage includes inherited facing titles, hidden primary titles, inward placement and
independent opposed layers with different indexed sources. Facing overrides do not store a
separate title string; no new Core field or pairing semantics are introduced.
The baseline regression failed on unchanged production at the wrong red colour and literal token.
Broader complex options and page title-index controls remain open; the X/Y
designation follow-up is recorded below.
Formatting, strict Plot all-target Clippy, all 851 Plot library tests (twelve title regressions),
the inventory check and whitespace checks pass. Full workspace verification and local main merge remain pending.

## Origin facts

Recorded in gui-look 1/4 and the command map: the font box says "Default: Arial", the selected
legend supplies its size (22 in the measured case), and no selection shows 0. In-place text
editing has Ctrl+B/I/U/G and script/size shortcuts. These observations do **not** establish what
whole-object toolbar clicks do. Measure on Windows: target kinds, style flags versus escape
wrapping, size increments, font/colour palettes, Fill/Line Color targets and Object Properties
layout. Record unmeasured choices explicitly; do not describe them as measured Origin behaviour.

## Where

- `crates/plot/src/markup.rs`: `Run` carries bold/italic/underline/strikeout/colour/family/scale/rise.
  `\u`, `\s`, indexed/RGB `\cN` and full-name `\f:Name` render through shared text placement.
  Keep nesting limits, Greek mapping and `plain()` while extending runs.
- `crates/plot/src/text.rs`, `scene.rs` and backends (`svg.rs`, `eps.rs`, `emf.rs`, raster/PDF):
  carry run font/colour and decoration geometry, including rotation. The private paired-script layout tree shares one column per `\=(sub,sup)`;
  `text_script_pair_tests.rs` covers actual legend/tick/title layout as well as run geometry.
- `crates/core/src/graph.rs`: `Font` has family, size, bold, italic and colour; add underline
  compatibly with serde defaults. Avoid changing existing defaults or serialized meaning.
- `crates/app/src/toolbar.rs`: `Bar::Format` is inert (`FontBox`, `SizeBox`, `g` buttons). Add a
  shared target/dispatch contract for selected graph text, editor selection and T59 cells.
- `crates/app/src/dialogs/text_object.rs`, `graph_props.rs`: reusable selection-format editor,
  buttons and `argos_plot` preview. `graph_view.rs` supplies selected `ObjectKind` and layer.
- `crates/app/src/menus.rs`: X/Y Axis Title entries open that title's editor.
- `crates/io/src/opj`: preserve escapes; write supported font fields or warn and preserve them
  in the companion (ADR 0008). `.argos` must preserve every new field.

## Steps

1. Render underline, strikethrough, colour and combined scripts (`\=`); resolve per-run font
   switches. Add parser/nesting regressions and SVG/PNG goldens plus PDF/EPS/EMF checks, including
   rotated text, a legend and tick labels. Update graphing 7.
2. Add editor buttons, matching shortcuts, selection wrapping/toggling and preview; reuse for
   titles and legend. Example regression: select **`-2`** in `cm-2`, apply superscript, obtain
   `cm\+(-2)`. OK applies one history step; Cancel changes nothing. Enable the two title entries.
3. Implement toolbar target dispatch, font/size controls and style/colour actions. Disable by
   selection state when there is no applicable target. Coordinate the dispatch interface with
   T59 before merging. Fill and line colour may apply to selected plots/shapes only after their
   semantics are verified. Remove each of the 13 toolbar locations only when it works.
4. Measure the unresolved Origin behaviour, record it and fix differences. Until then clearly
   label Argos choices (for example whole-object font flags or a provisional size increment).

## Done when

Titles/labels/legend can be formatted without typing escapes; nested scripts/Greek preview and
exports agree; undo/redo and `.argos` plus `.opj`/companion round trips preserve the result. All
15 inventory locations are enabled or reassigned with reasons, and task-workflow checks pass.

## Don't

Do not rebuild in-place graph-page editing, worksheet styling (T59), or Origin's icons. Keep
existing template goldens stable except where previously ignored formatting now appears. Do not
make toolbar actions change raw worksheet values or silently drop formatting on save.

## Protected automatic axis-title follow-up (2026-12-08)

Scoped implementation: `\h(...)` and `\v(...)` protect automatic `%(?X...)` /
`%(?Y...)` title tokens, including nested style wrappers. Escaped block markers keep
ordinary substitution; unclosed blocks protect the remaining text by Argos policy.
Inserted metadata is not rescanned, and rendering preserves the project. The escape
table supports literal blocks; this slice claims no new native 2016 measurement.
See graphing §7.11 for the bounded rules. Baseline scene regression failed with
`Current 1` in place of the authored `%(?Y,@LL)`. Formatting, strict Plot all-target
Clippy, all 845 Plot library tests (six new scene cases), inventory and diff checks
pass. Full workspace verification and local-main integration remain pending.
Indexed title references and followed colour remain a separate frozen slice.

## Numeric X/Y title-designation follow-up (2026-12-08)

Scoped implementation: `%(nX)` / `%(nY)` and their metadata options read the selected
column while Follow Plot uses the referenced plot's style. Hidden slots retain their
numbers, fixed RGB remains available, missing X sources stay literal, and rendering
preserves saved titles and data. Literal/escaped blocks and inserted metadata keep
their substitution rules. The LabTalk guide documents these designations; lowercase
handling and incomplete-source behavior are Argos policy. No new native measurement
is claimed. Z and broader complex forms stay open. See graphing §7.4.
The baseline failed with literal `%(2X,@LL)` instead of `Current 1`. Formatting,
strict Plot all-target Clippy, all 865 Plot library tests (eight new scene cases),
inventory and diff checks pass. Full workspace/local-main integration is pending.

## Layer-qualified numeric title follow-up (2026-12-08)

Scoped implementation: `%(layer.plot)` and X/Y-designated variants select the
owning graph's saved layer and plot slots. Unqualified indices stay local to the
title's layer. Text and followed colour share this context in ordinary, paired
and inward titles; hidden slots, fixed RGB, tick colours and no-rescan rules are
preserved. Invalid sources remain literal. The LabTalk guide documents qualified
numeric forms; whitespace and incomplete-source handling remain Argos policy.
No new native 2016 measurement is claimed. Z and broader complex
forms stay open. See graphing §7.4. The scene baseline failed with literal
`%(2.1X,@LL)` instead of `Current 1`. Formatting, strict Plot all-target Clippy,
all 874 Plot library tests (nine new scene cases), inventory and diff checks pass.
Nextest recorded two leaky results; the workflow completed and the owned-target
process audit was clear.
Full workspace verification and local-main integration are outside Johan's current
frozen batch and remain pending.

## Qualified automatic title follow-up (2026-12-08)

Scoped implementation: `%(layer.?X)` / `%(layer.?Y)` reuse the target layer's existing
automatic-title rules and options. The already-collected plot data supplies the
first drawable source for text and followed colour. Histogram Count/data titles,
missing-X and empty-layer fallbacks, local tokens, literals, metadata, fixed RGB,
tick colours and paired/inward titles retain their existing rules. The LabTalk
guide documents this notation; the current first-drawable index remains Argos
policy. Page title-index controls, Z and broader complex forms stay open. No new native
measurement is claimed. The scene baseline failed with literal `%(2.?Y)` instead
of `Current 2 (mA)`. Formatting, strict Plot all-target Clippy, all 884 Plot library
tests (ten new scene cases), inventory and diff checks pass; all owned workers
are terminal. Full workspace checks and
local-main integration remain queued outside Johan's frozen batch.

## Bounded title metadata-pattern follow-up (2026-12-08)

Scoped implementation: column-backed title references combine existing scalar
metadata with literal text in `@(...)`, including `@(@LL<@LU>)`. Local/numeric,
X/Y-designated and layer-qualified title routes share the bounded formatter.
Unknown fields, unsupported parameter rows, nested formats and `%()` / `$()`
expressions stay literal as whole compounds. Unicode, punctuation, styles,
protected fields, metadata no-rescan, source colours and fixed RGB are preserved;
non-column Row/Count fallbacks keep their existing text. The shared scalar and
legend decoders are unchanged. Graphing §7.4 records the documented syntax and
explicit Argos lexical/fallback policies, without a new native measurement.
The baseline failed with literal `%(2,@(@LL<@LU>))` instead of `Current 2<mA>`.
Formatting, strict Plot all-target Clippy, all 895 Plot library tests (eleven new
scene cases), inventory and diff checks pass. Shared scalar/legend decoder bodies
match the checked source exactly, and all owned workers are terminal. Full workspace
verification and local-main integration remain pending.

## Qualified-title editor preview correction (2026-12-08)

The title preview retains all saved layer slots and metadata, hiding other layers
and removing links only in its disposable copy. It keeps the selected layer's
original index, resolves qualified numeric/automatic references and metadata
patterns, and retains local references, followed/fixed colours and hidden-source
rules. Hidden or shared panel titles remain available in the editor preview.
Raster controls compare the result with independently specified literal text and
colour, and verify the source document, revision and dirty state are unchanged.
The baseline ran four preview tests: three passed and the new cross-layer case
failed with an unresolved token. This corrects Argos's preview context; no new
native measurement is claimed. See graphing §7.4.
Formatting, strict App all-target Clippy, all 75 related editor/preview tests
(seven new cases), inventory and diff checks pass. Three inspected preview
rasters show the expected qualified text, units and source colours; their source
hash matches the checked module. Full workspace verification and local-main
integration remain queued with the formatting batch.

## Selected-text HTML colour entry (2026-12-08)

The shared label/title/legend editor accepts six-digit HTML RGB in Text color >
Custom RGB, with optional `#`, either case and outer whitespace. RGB and HTML
edits synchronize; the last edited representation governs validity. Invalid
input disables Apply color and Add to Custom, without reusing stale RGB. Named
and saved choices reset both fields. Inline formatting, Unicode/script selection,
typing focus, automatic references, base fonts, draft/history and native/companion
saves retain their existing paths. Add saves only a custom well until a colour is
chosen. The baseline's RGB control passed while HTML input was absent. Graphing
§7.9 records the public documentation and bounded Argos policies; no new native
measurement is claimed. Full workspace verification and local-main integration
remain pending outside the previously frozen formatting batch.
Formatting, strict App all-target Clippy, all 82 related editor tests (seven new
UI/helper cases), inventory and diff checks pass. The actual UI-produced project
was reopened and exported to PNG/SVG; the inspected PNG retains the expected
legend colour and plot styles. Source/artifact hashes are recorded, and every
owned worker is terminal. Full workspace checks and local-main integration are
still pending.

## Object fill/line HTML colour entry (2026-12-08)

Fill and Line Color > Custom RGB accept six-digit HTML RGB, optional `#`, either
case and outer whitespace. HTML and RGB synchronize, with the last edited form
governing preview, Apply, Enter and Add to Custom. Invalid HTML cannot reuse old
RGB; RGB editing recovers a valid draft. Existing captured target validation,
Cancel, Classic/None choices, saved wells, history and project saves are reused.
Graphing §7.4 records these bounded Argos policies and the public help reference,
without claiming new native 2016 measurements. The baseline's Classic control
passed while the HTML field was absent. The original check workflow was
interrupted before Clippy produced a result; no tests had started. Scoped checks
were restarted after recovery; full workspace verification and local-main
integration remain pending.
The first scoped run stopped on a test that unconditionally undid an already
white legend choice; the test now checks the no-op revision and undoes changed
choices only. The production code was unchanged for that correction. Formatting,
strict App all-target Clippy, all 30 related object/colour tests (seven new cases),
inventory and diff checks pass on the fresh run. The UI-produced project was
reopened and exported to PNG/SVG; the PNG was inspected, independent SVG colour
checks pass and source/artifact hashes match. All owned workers are terminal;
full workspace checks and local-main integration are pending.

## Named user-parameter scalars (2026-12-08)

Titles and legends read the selected column's named label-row value through
`@LD"name"`. Numeric, X/Y, automatic and qualified source selection and title
colours retain their existing behavior. Metadata is not rescanned, and ordinary
scalar fields, legend samples/fonts and the project remain unchanged. Graphing
§7.4 records the documented notation and bounded Argos name/missing-value
policies; ordinal/system rows and named fields inside metadata patterns remain
open. No new native measurement is claimed. The baseline's long-name control
passed while the named parameter rendered `###` instead of `scan-17`. The change
uses the existing column metadata map; no Core/App/IO or reference-parser changes
are needed. Full workspace verification and local-main integration are pending.

Formatting, strict Plot all-target Clippy, all 905 Plot library tests (ten new
scene cases), inventory and diff checks pass. A normal library build and public
PNG/SVG export pass; the PNG was inspected, SVG captions and source/artifact
hashes match. Independent checks preserve the original scalar branches and
legend/title-wrapper bodies. The first private export harness selected a
mismatched cached Core library; its diagnostic is retained, and the matching
library export passes without product changes. All owned builders and export
helpers are terminal; no full-workspace or local-main pass is claimed.

## Named user-parameter fields in title patterns (2026-12-08)

The bounded axis-title pattern lexer accepts complete `@LD"name"` fields and
reuses the scalar decoder's key validation and lookup. Named keys containing
field-like text remain one key; missing rows preserve authored punctuation.
Numeric/X/Y, automatic and qualified titles keep their existing source and
colour rules. Protected text and inserted metadata retain their literal and
no-rescan behavior. Malformed fields reject the whole pattern before lookup.
Scalar/legend decoders, reference parsers, Core, App and IO are unchanged;
ordinal/system rows and general expression evaluation remain open.
Graphing §7.4 records the bounded implementation and public documentation basis,
without a new native measurement. The baseline ordinary-pattern control passes,
while the named pattern stays literal instead of `Run scan-17 / Current 1`.
Full workspace verification and local-main integration remain pending.

Formatting, strict Plot all-target Clippy, all 915 Plot library tests (ten new
cases), inventory and diff checks pass. A normal library build and public
PNG/SVG export pass; the PNG was inspected, SVG captions and source/artifact
hashes match. Independent checks preserve scalar, legend, title-wrapper,
named-key-validator and reference-parser bodies. All owned builders and export
helpers are terminal; no full-workspace or local-main pass is claimed.

## Named metadata: local-main compatibility checkpoint (2026-12-08)

The frozen scalar/pattern stack merged cleanly with local main `019ce0e6` on
its own integration branch. Formatting, strict Plot all-target Clippy, all 917
Plot library tests, inventory and diff checks pass. A rebuilt public PNG/SVG
export retains identical inspected pixels and matching source/artifact hashes;
decoder/reference bodies remain unchanged. All owned workers are terminal and
no shared lock is held. Full workspace validation and local-main integration
remain queued behind the active importer and frozen formatting batches.

## Named metadata: editor acceptance (2026-12-08)

Two preview regressions compare named scalars/patterns with literal raster
controls for qualified/automatic sources, hidden slots, Unicode keys, missing
rows and no-rescan values. One real editor case authors and styles both titles
and a legend, checks draft isolation, Apply/Cancel and complete-project
Undo/Redo, then saves/reopens the complete project and exports PNG/SVG.
Formatting, strict App all-target Clippy, all 43 selected editor/helper tests
(three new), inventory and diff checks pass. The UI-produced PNG was inspected;
independent SVG caption/colour/bold checks and source/artifact hashes pass.
App runtime, existing UI tests and the checked Plot source are unchanged.
The first format check overlapped the formatter; its log is retained, and the
fresh sequential check passes. All owned workers are terminal. This acceptance
uses the main `019ce0e6` snapshot; current importer main `322c86a6` and the queued
formatting batch still need the combined full-workspace gate/local-main merge.

## Graph font HTML colour entry (2026-12-08)

Font Color > Custom RGB... adds HTML hex entry for selected legend/title/label base fonts.
The private draft synchronizes decimal channels and six-digit HTML input and feeds the existing
preview, preference-only Add to Custom, Apply/Enter and captured request. Invalid input cannot
apply a previous valid value; equivalent spellings preserve no-op history. Graphing7.12 records
the documented chooser contract and Argos syntax policies, without a new Native2016 measurement.
Raw text, inline colour precedence, model fields and the renderer retain their existing paths.

Three App regressions cover rendered legend colour, complete project Undo/Redo, validation,
RGB synchronization, Cancel/Enter/no-ops and title/label targets with explicit inline colours.
The first failed at the missing HTML field before implementation. Formatting, strict App/all-target
Clippy, all 16 graph-font/shared-well UI tests, the greyed inventory and diff checks pass.
Full workspace validation and local-main integration remain pending. Other pickers, HSL,
eyedropper, named palettes and earlier measurement leftovers remain open.

## Combined private compatibility (2026-12-08)

Named metadata and the auxiliary-column corrections were checked together with
frozen J1/C8 and local main `b55d3a94` on source `88b37be1`. Formatting, strict
Core/Plot/App all-target Clippy, all 1,182 Core tests (one existing skip), all
923 Plot library tests, all 47 selected App title/helper/batch/dependency tests,
inventory and diff checks pass. All 1,326 tracked crate files match the frozen
source manifest. Newly generated saved-project PNG/SVG exports were checked
independently for named captions/colours/bold and replacement labels/scale names;
both PNGs were inspected and artifact hashes match. The existing batch-scale
title overlap/clipping is retained as documented. All owned builders/helpers
are terminal. This is scoped compatibility; full-workspace verification and
local-main integration remain pending. J1 custody remains with Lab.

## Graph font HSL drafts (2026-12-08)

Font Color > Custom RGB... adds byte-scale Hue/Saturation/Luminance alongside the
existing RGB and HTML forms. The last edited form governs validity, preview,
preference-only Add to Custom and Apply/Enter. Valid edits synchronize the other
forms without quantizing an untouched RGB seed. Existing captured font requests,
Cancel, no-op history, stale selection/revision/generation rejection and rendered
font scope are reused. Saved colours remain RGB; no renderer/model/IO, worksheet
chooser, inline editor or HTML-parser changes are included.

Graphing §7.4 separates the three archived worksheet RGB/HSL display tuples from
the explicit Argos conversion, input and layout policies. No new Native2016 HSL
mutation or graph-picker measurement is claimed. The pre-implementation baseline
has one expected missing-Hue failure and one passing RGB/HTML preservation control.
Formatting, strict App/all-target Clippy, all 23 related colour tests, the
52-location inventory and diff checks pass. Four new UI cases cover all four
font targets, rendered colours, exact RGB/no-op history, mixed invalid forms,
Enter/Cancel/Undo and stale requests; three copied math cases retain the archived
display tuples and conversion boundaries. Private PNG/SVG exports match an
independently specified RGB0/170/0 graph on all four fonts, preserve inline red
and leave the source unchanged; both before/after PNGs were inspected. Source
hashes and scoped receipts are frozen. Full workspace verification and local-main
integration remain pending; no full-suite pass or native mutation is claimed.

## Graph and worksheet HSL integration (codex:gmail, 2026-12-08)

Accepted GRAPH-HSL-JG2 0a6d55d4 is reconciled with the RGB/HTML/HSL worksheet
chooser at 3bec531a. Both import the same checked conversion helper; its only
change from the worksheet version is crate visibility. The duplicate module and
three duplicate math tests are removed. The worksheet controller otherwise stays
unchanged, and both HTML parsers, every prior UI registry and earlier histories
are retained. The accepted graph picker and its four UI cases match 0a6d55d4.

Formatting, strict App all-target Clippy, all 52 selected graph/worksheet
colour/UI/math tests, inventory and whitespace checks pass on frozen App sources.
This includes the mixed RGB/HTML/HSL worksheet guards added at 3bec531a and the
graph font target/render/history/stale-request controls. Core/Plot are unchanged
from the checked 88b37be1 checkpoint (1,182 Core and 923 Plot library tests).
These scoped receipts do not establish a full-workspace pass or new native HSL
facts. Local-main integration remains queued after Lab's separate J1/C8 gate.

## Object fill and line HSL (codex:gmail, 2026-12-08)

Fill Color/Line Color > Custom RGB... offers Hue/Saturation/Luminance with the
existing RGB and HTML forms. It reuses the checked shared byte-scale conversion;
an unedited exact RGB seed is preserved. Invalid active input disables Apply,
Enter and Add, and valid edits in another form recover the draft. Saved colours,
presets, None, captured targets, cancellation and one-step history retain their
existing paths. Graphing 7.4 separates these Argos policies from the archived
worksheet display evidence; no new native object-HSL measurement is claimed.

The unchanged-production baseline has one expected missing-Hue failure and one
passing exact-RGB/HTML control. Formatting, strict App all-target Clippy, all
33 selected object-colour/UI/math tests, inventory and whitespace checks pass
with source hashes frozen. Five new UI cases cover all eight supported fill/line
routes and rendered colours, exact seeds/no-ops, mixed invalid forms and recovery,
stale selection/revision/generation, preference-only Add, saved resets, None and
project/companion round trips. The actual UI-produced green-fill/blue-line project
was exported to PNG/SVG; its PNG was inspected. Independent SVG/source/copy hashes
match, and Undo/Redo preserves the project and preference bytes. The HTML parser,
outer request path, shared math and other pickers remain unchanged. These are
scoped receipts; full-workspace/local-main integration remains pending after J1.

## Selected-text HSL drafts (2026-12-08)

Text color > Custom RGB... adds Hue/Saturation/Luminance using the checked shared
eight-bit conversion, alongside the existing RGB and HTML draft. The last edited
form controls validity; named and saved choices reset all forms. Displaying rounded
HSL coordinates preserves an untouched exact RGB seed. Choosing a colour reuses
the selected-text/caret command and typing focus; editor Apply/OK, Cancel, automatic
references, base fonts, history and project/companion persistence remain unchanged.
Add stores only RGB preferences. No HTML-parser, text-encoding, selection/apply,
renderer, preview, worksheet or model changes are included. Graphing §7.9 records
the bounded Argos policies and archived display evidence, with no new native HSL
mutation or editor-picker measurement.

The genuine baseline has one expected missing-Hue failure and one passing exact
RGB/HTML control. A preceding test-helper type error ran no cases and is excluded.
Six UI regressions cover Unicode/script selection and focus, mixed-form validation,
exact RGB/no-op history, saved/named resets and preference-only Add, title/legend
scope/references, generation rejection and project round trips. Formatting, strict
App/all-target Clippy, all 24 related editor-colour tests, the 52-location
inventory and diff checks pass. The actual UI-produced Unicode/script project
was saved and reopened in both formats, exported to PNG/SVG and preserved by
rendering; its PNG was inspected. Frozen source/artifact hashes and receipts
are retained. Full workspace verification and local-main integration remain
pending; no full-suite result or native HSL mutation is claimed.

## Editor HSL and matrix-copy compatibility (codex:gmail, 2026-12-08)

Accepted editor HSL 3c2fe7e9 and data-free matrix correction c0fea709 were checked
on combined source 316b07c7 with the previously checked graph/worksheet/object
choosers and named metadata. The accepted runtime and UI deltas match their pins;
existing text encoding, HTML parser, other pickers, shared math and registry lines
are retained. Formatting, strict Core/App all-target Clippy, all 1,186 Core tests
(one existing skip), all 27 selected editor/no-data App tests, inventory and
whitespace checks pass. All 1,331 tracked crate files match the
frozen manifest. Plot sources are unchanged from the checked 923-test checkpoint.

The fresh UI-produced Unicode/script project was reopened in both formats and
exported to PNG/SVG. Its PNG was inspected; independent SVG checks retain the green,
smaller superscript and unchanged surrounding content. Source and copied artifact
hashes agree. Both fresh matrix archive payloads contain ten missing values, with
structure/source/history preserved by the UI controls. These are scoped receipts,
not a new native HSL measurement or a full-workspace/local-main result. The fixed
batch still awaits its accepted Format Cells/PAL deltas and the shared full gate.


## JASC-PAL import into Custom wells (2026-12-08, codex:apple)

The shared Custom RGB controls can import JASC-PAL colours into the existing preference
pool without applying a document draft. This reuses the unchanged T120 bounded file reader;
complete-file validation, unique append order, duplicate no-op and atomic 64-colour capacity
checks preserve existing wells. The existing profile save/session-fallback policy is retained.
The UI and merge policy are Argos choices, not measured Origin2016 workflow parity. Named lists,
OTH/other palette formats, palette export and project palettes remain open (graphing7.12).

Three UI regressions exercise actual import controls, generated CRLF/BOM files, malformed-file
and capacity rejection, no-op persistence, Cancel/retry/restart, document/undo/SVG preservation
and applying an imported well through existing history. The unchanged production baseline
fails at the missing import control while the existing capacity control passes. Fmt, strict App
all-target Clippy, all 35 related Custom-well/parser tests, inventory and scope/history checks
pass with source hashes fixed. The three new UI cases pass without fixture correction. Independent
inspection of three fresh physical profiles confirms the ordered three-colour import, two-colour
retry and unchanged 64-colour capacity case. The full workspace gate remains pending.

## Fixed formatting-batch integration (codex:gmail, 2026-12-09)

Accepted Format Cells RGB/HSL 5264181e and custom-well import fc80e114 coexist
with the checked named metadata, worksheet/graph/object/editor colour controls and
matrix-copy correction on source 4f54ad95. The imported runtime and UI files match
their pins. All shared math, prior picker/store/Properties code and UI registry
lines are retained; the shared Add control adds only the palette-import child.
Both task histories and all dated specification sections are preserved.

Formatting, strict App all-target Clippy, all 63 selected Format Cells/custom
colour/palette tests, inventory and whitespace checks pass. All 1,335
tracked crate files match the frozen source manifest. Core/Plot are unchanged
from the checked checkpoints: 1,186 Core tests (one existing skip) and 923 Plot
library tests. The earlier selected editor/no-data App group passed all 27 cases.
The fresh UI-produced worksheet project was reopened in both formats and exported
to PNG/SVG; its PNG was inspected and independent SVG/style/source/copy hashes
match. Three fresh physical palette profiles independently retain the ordered
three-colour import, two-colour retry and unchanged 64-colour capacity result.
No new native colour-workflow measurement is claimed. These are scoped checks;
fresh full-workspace/doc tests and local-main integration remain pending. Later
Properties-HSL and palette-export pins are outside this fixed batch.


## Bounded legend metadata patterns (codex:gmail, 2026-12-09)

Authored legends and free-label plot references combine supported column fields
and named user rows with literal text, using the existing title-pattern grammar.
Plain plot-name substitutions balance the same compounds. Validation rejects an
unsupported whole compound before any lookup or nested reference/keyword expansion;
inserted metadata is never rescanned. Existing samples, source numbering, page
translation modes, scalar options and title semantics remain unchanged (graphing7.4).
This uses documented syntax with explicit bounded Argos policies; no new native
Origin 2016 measurement is claimed.

The unchanged production baseline fails the combined caption (`###)`) while the
scalar control passes. Formatting, strict Plot all-target Clippy, all 933 Plot
library tests (ten new cases), inventory and whitespace checks pass. Public
PNG/SVG exports were inspected with both complete bold captions and red/blue
samples/traces; only the standalone fixture uses an inside-frame legend position
after preserving the first clipped default-position image. All 1,336 crate source
hashes match the frozen manifest. Independent guards preserve the scalar decoder,
title lexer/reference parser, translation modes and sample controls; Core/App and
all other crates are unchanged. Full workspace/doc tests and local-main merge
remain pending; this new branch is separate from frozen formatting offer95f860c9.

## JASC-PAL export from Custom wells (2026-12-08, codex:apple)

A bounded inline file panel exports the current preference wells in order as public JASC-PAL/0100
text, reusing the unchanged atomic byte-write body extracted from the existing JSON saver.
Export/Cancel/error retry leave the document, colour draft, history and preference file alone;
empty pools cannot export, and the active preference file is refused as a destination. The
import child and T120 parser remain unchanged. The UI and destination policies are Argos
choices, not new Origin2016 workflow or palette-file parity; named lists, OTH/other palette
formats and project palettes remain open (graphing7.12).

Three UI regressions cover exact CRLF colour order, existing-file replacement/reader round-trip,
no document/Undo/SVG/preference mutation, Cancel, failed-write cleanup/retry, empty wells and
preference-file protection. The unchanged production baseline fails at the missing export control
while the existing atomic-file control passes (166 seconds in this baseline run). Fmt, strict App
all-target Clippy, all 38 related Custom-well/parser cases, inventory and scope/history checks
pass with source hashes fixed. Independent inspection of four fresh case directories confirms two
exact CRLF palette outputs, unchanged preference colours, Cancel's absent output and the preserved
blocked-destination file, with no temporary files left. The full workspace gate remains pending.


## Adobe ACT palette import (2026-12-09, codex:apple)

The shared palette reader accepts public Adobe Color Table files for Custom wells
and Conditional Heatmap. The new ACT entries preserve existing JASC controls and
reuse complete-file validation, existing preference/capacity/history behaviour and
embedded heatmap palette values. Graphing 7.12 and the Conditional Heatmap spec
separate documented Origin 2021 support from explicit Argos bounds/RGB-only policies;
there is no Native 2016 ACT measurement. JASC/export/pool schema/math remain unchanged.
Other palette formats and the remaining brief items stay open.

Six new regressions cover 256-entry RGB order, 768/772-byte boundaries, big-endian
counts, RGB opacity, malformed/trailing/oversized files, extension dispatch, preserved
heatmap draft/retry/embedded rules, actual Custom controls, preference restart/capacity
and complete-document/Undo/SVG preservation. The unchanged baseline rejects ACT bytes
as UTF-8 and lacks the ACT entry; the existing JASC control passes. Fmt, strict App
all-target Clippy, all 20 related palette/heatmap cases, inventory and scope/history
checks pass with crate-source hashes fixed. The same six new cases pass without test
correction. The initial Clippy iteration-API failure is retained and excluded; its
production-only correction does not change format semantics. Independent inspection
of three fresh profiles verifies ordered RGB wells, capacity rejection and exact ACT
input bytes. Full workspace validation and local main merge remain pending.


## Microsoft RIFF PAL import (2026-12-09, codex:apple)

Custom wells and Conditional Heatmap can import simple Microsoft RGB RIFF PAL files.
The shared reader validates the complete RIFF/chunk/padding/data/count structure and
GDI RGB usage flags before mutation, preserving existing ordered atomic well imports,
preferences and embedded heatmap palettes. Extended/YUV/XYZ/system-index palettes
remain unsupported. Graphing 7.12 and the Conditional Heatmap spec distinguish the
public format and documented earlier Origin support from explicit Argos validation
policies, without a fresh Native 2016 file/workflow measurement. JASC logic, ACT,
export/math/model/parent Apply/history remain unchanged; one unknown-header diagnostic
is updated. Other palette formats and the remaining brief work stay open.

Seven new regressions cover 256-entry order/flags, metadata padding and complete
late-chunk validation, malformed headers/lengths/counts/versions/system indices and
extended formats, preserved heatmap error/retry/embedded values, actual Custom import,
restart/capacity/Cancel and whole-document/Undo/SVG preservation. The unchanged baseline
rejects RIFF bytes as UTF-8 and lacks the Microsoft PAL entry; ACT and JASC controls pass.
After excluding the interrupted first baseline build without test credit, fmt, strict
App all-target Clippy, all 27 related palette/heatmap cases, inventory and scope/history
checks pass with source hashes fixed. All seven new cases pass without test or fixture
correction. Independent inspection of three fresh preference profiles verifies ordered
RGB wells, capacity rejection and exact RIFF PAL input bytes. Full workspace validation
and local main merge remain pending.
