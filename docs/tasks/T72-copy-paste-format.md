# T72: Copy Format and Paste Format on graphs (B2, slice 1)

**Status:** partly done (step 1 2026-11-16: Origin measured, spec graphing 26; step 2: core `format_clip.rs`, `format_clip_ui.rs`, menus and Apply Formats window built with the measured items enabled, see graphing 26.8). Legend Dimensions and All shipped in [T179](T179-legend-format-all.md). Live cross-instance profile refresh followed 2026-12-01 (26.19). Apply Formats' axis groups, Apply Scope and Apply To, with graph/axis crossing, followed 2026-12-22 (26.20). Open, both only with Origin: the page's Paste Format To > All (grey; 26.21 says what to measure) and the native OPJ field for legend format modes (see "Left").
**Size:** M. **Priority:** wave 4 (B2). **Spec:** graphing 26. **Inventory:** the Edit menu's Copy
Format (nine choices) and Paste Format... [Graph]; Graph axis, legend and page > Copy Format.
Not in this slice (stay `B2`): object cut/copy/paste, align, same size, group, order across kinds,
snap to grid, Object Properties. Not in this slice (stay `B11`): Save Format as Theme... and
Theme files. A Codex session edits drawn-shape selection and resize handles in `graph_view.rs`: put
new code in new modules and keep the hooks there minimal.

Axis scale-only follow-up (codex/t72-format-remainders, 2026-11-16): axis
Copy Format > Scales and Paste Format To > Scales reuse the existing typed engine
and its scale-property group. The 2016 measurements establish menu presence and
the All operation; the exact per-choice field list remains explicit Argos policy,
not new Native parity (graphing26.9). Styles, Dimensions and all other unmeasured
choices remain disabled. No core/schema/clipboard/dialog or geometry changes.
Fmt, strict workspace/all-target Clippy and all 4,372 tests pass (eight ignored), including all three new root/inset X/Y UI regressions and all 13 existing format-clipboard regressions. Inventory281 (T72=23), eight Python tests and frozen 913 source/fixture/asset files pass. Current baseline/scaled/restored desktop and PNG/SVG exports were inspected; scale-only changes retain the blue target style, and restored pixels match exactly. Complete graphs survive .argos and OPJ companion saves. All own builders/apps/helpers are terminal; only this slice is complete and remaining choices stay deferred.

Clipboard restart follow-up (codex/t72-clipboard-persistence, 2026-11-16): a
private profile snapshot restores the existing typed graph/axis clipboard at app
startup, following the accepted restart observation in 26.1. Graph groups and
partial-axis flags, read-only copy and existing paste/history remain. Explicit
Startup paths isolate tests; None stays memory-only. Versioned bounded JSON,
atomic replacement, corrupt-file handling, last successful writer and write-error
memory fallback are explicit Argos policies (26.10), with no system clipboard or
live watcher. No Core/IO/schema/engine/menu/action/Apply Formats changes. Eight
new storage/UI regressions and all 13 prior clipboard regressions pass focused;
fmt, strict workspace/all-target Clippy, all 4,380 tests (eight ignored), inventory281 and eight Python tests pass with all 915 source/fixture/asset files frozen. Fresh private-profile Source Copy and restarted Graph Paste were driven through owned accessibility controls; partial-axis startup also exposes only available groups. Three apps/guards exit0; actual saved graph and Undo models match complete expected snapshots, and both restored exports match every pixel. Clipboard hashes/write timestamps remain unchanged by load/paste/Undo. Two helper menu-name pilots are excluded; product source was unchanged. Only this slice is complete; live instance refresh and other unmeasured choices stay open.

Axis Styles follow-up (codex/t72-selective-format-audit, 2026-11-17): the two
axis context Styles entries call the existing AxisPart::Styles engine. Only
their menu functions change; graphing26.11 documents the existing field group
as Argos policy under the official selective-copy contract, without new
Native2016 per-choice parity. Scales/raw title/data/geometry/other axes/layers
remain outside a Styles paste. Typed availability, no-op, stale and history
rules are reused. Axis Dimensions has no typed group, and legend copying also
needs translation/custom-format properties; both remain deferred rather than
being mapped to a graph font/dimension group. Clipboard storage/lifecycle,
Core/IO/schema and Apply Formats behavior remain unchanged.
Fmt, strict workspace/all-target Clippy, all4,451 tests (eight ignored),
inventory272 and eight Python tests pass with all927 source/fixture/asset hashes
frozen. Three new root/inset X/Y regressions cover partial availability, exact
existing style fields with preserved scales/title/whole graph, Undo/Redo,
idempotence, unavailable groups and stale targets. The partial-group negative
control deliberately changes target styles before paste. Existing clipboard
regressions remain intact apart from Styles availability. Fresh private-profile
desktop context Copy Styles and restarted context Paste Styles/Undo match saved
whole graphs, with unchanged clipboard hash/timestamp and exact restored exports.
Owned client-only mouse messages and accessibility actions target verified app
identities; both apps and guards close0. Initial test-constant pilots are excluded.

Legend Styles follow-up (2026-11-18) adds typed Copy Format > Styles and Paste Format To >
Styles for a visible legend. The existing clipboard snapshot carries the font, frame and
background. The chosen legend keeps its target text and placement. Graphing 26.12 records
the measured menu entry and the Argos field whitelist. Formatting, strict workspace Clippy, Nextest (4,540 passed and
8 skipped), doc tests, inventory and eight Python tooling tests passed.
A desktop launch rendered the styled legend. The native input harness did not open
the legend or axis control menu. The App UI tests exercised context copy and paste,
restart, and undo.

Axis Dimensions follow-up uses the existing title offsets in Copy Format >
Dimensions, Paste Format To > Title Dimensions and Apply Formats. The
Origin 2016 format API measurement and clipboard behavior are in
[graphing 26.17](../spec/graphing.md#2617-axis-dimensions-and-title-dimensions-t72-origin-2016-format-api).

The first-level page Paste Format To > All remains open.

### Legend Translation Mode

Origin 2016's page format tree exposes `Legends.Type` and `Legends.CustomFormat`.
The `legendupdate` page operation returned type 0 for Comments, 4 for Long Name,
and 7 for Custom. The format tree retained `Curve @LL` for Custom. The legend
annotation kept its original sample and plot-name tokens in each case.

Applying just those two fields through Origin C's `GraphPage.ApplyFormat`
made the receiving graph display “Curve Target volts” and “Curve Target current”
from its own columns. The receiving legend kept its original text, blue
11-point font, and position. The source and destination used separate books.
The type values 0 through 7 were also checked with `legendupdate`.
[Origin's legendupdate reference](https://docs.originlab.com/x-function/ref/legendupdate/)

Argos uses a dedicated page format group for the mode and custom text.
The receiving page resolves implicit plot names from its own data. Explicit
plot-name options use the existing resolver. The stock parameter mode reads
the named `Parameter 1` row. The user parameter mode reads the first other
parameter row in the worksheet's display order. Custom formats can refer
to those rows with `@LP` and `@LDn`. These row mappings follow Argos's
column metadata model. In the native OPJ fixtures, the saved custom string
appears under `LEGENDUPDATE/OriginStorage/custom` with X-Function argument
attributes. The corresponding per-page OPJ field remains unverified.
The OPJ save report names the translation settings kept in the `.opj.argos`
companion.

### Legend All and translation settings

[Origin's Legends/Titles documentation](https://docs.originlab.com/origin-help/pd-dialog-legendtitles-tab/)
specifies that copying all legend formatting also transfers the page's
translation mode and custom format. Legend Copy Format > All now captures
those settings, and legend Paste Format To > All applies them alongside the
existing legend styles, dimensions and text. Styles and Dimensions leave the
receiving page's translation settings alone. Older legend clipboard records
that omit these settings also preserve the receiving page's values.

This follow-up uses the documented contract; it has no fresh Origin 2016
All-command measurement. The first-level page Paste Format To > All and
the native OPJ field mapping remain open.

## Live profile refresh (2026-12-01)

Running apps sharing a format-clipboard profile receive later successful copies through the
existing clipboard accessors. Metadata checks are throttled to 250 ms, with a bounded content
check after two seconds to handle identical size/timestamps. Apply Formats requests periodic
repaints while using a profile. Its existing group synchronization follows the current clipboard.
Refreshing never edits the document or rewrites the file. Damaged, missing, oversized or unknown
records retain the last in-memory value; memory-only instances remain isolated. A failed local
copy retains its memory fallback until a changed external record is observed.

This is explicit Argos sharing policy, without a new Origin 2016 live-instance measurement.
The version-1 file format, typed masks, native paste/history behavior and startup isolation stay
the same. Tests cover independent running clipboards, identical metadata, invalid-file recovery,
write failure, memory-only behavior and a running Apply Formats window with partial-axis paste,
Undo and SVG restoration.

Scoped validation: fmt, strict all-target `argos-app` Clippy, all 35 format-clipboard App tests,
the greyed-item inventory and whitespace checks pass. Full workspace validation precedes merge.

## Apply Formats scopes and crossing (2026-12-22)

The window of an axis format now has the twelve measured check boxes and the scopes Selection, Active Graph, All Graphs in
this Folder and All Graphs in this Project, with Apply To Bottom Axes or Left Axes; a graph format has the last three
scopes. That settles graph/axis crossing as far as the evidence goes (graphing 26.20): an axis format goes to a graph by
its target axes, a graph format never to one axis. After review (2026-12-23) the window works only on the graph that is
active, closes with the project, says what All leaves out, and leaves the joints of touching panels alone. Tests:
`ui_tests/format_clip_apply_window.rs` and `crates/core/src/format_clip/joints.rs`.

## Left

- **Page > Paste Format To > All** with an axis format. OriginLab documents All as reaching every label of the page in every
  layer when a label's format was copied, so it is more than All Axes; what an axis format gives to which objects is not
  recorded. Graphing 26.21 has the measurement to make.
- **Native OPJ field of the legend translation mode.** No file here differs only in it, so the place in the page record cannot
  be found from what is recorded. In Origin: save one graph twice, once after `legendupdate mode:=comment` and once after
  `mode:=lname`, then with a custom format `Curve @LL`, and compare the page records and the `LEGENDUPDATE` storage of the
  three files; then change the found byte in one file and see whether Origin's Plot Details shows the other mode.
  Until then the setting is kept in the `.opj.argos` companion and the save report says so.
- A label's own Copy Format (tick label, title, text), which OriginLab documents, with All Axis Tick Labels, All Axis Titles
  and All > Font as page targets: a new clipboard kind, not started.
- Shift on a Paste Format To entry opens Apply Formats (documented, not built).

## Goal

A format clipboard for graphs. "Copy Format" copies a chosen group of properties of the page, an
axis or the legend; "Paste Format" applies them to another graph, axis or legend, in one undo step.

## Origin facts (measured 2026-11-15/16, Origin 2016; raw files in `re-workspace/scratch/t72`, local)

Full detail and the "unmeasured" list are in graphing 26. In short:

- **Where it lives.** Edit menu (graph window): Copy Format ▸ (All | All Style Formats, Colors,
  Fonts, Background, Symbol, Line and Fill | Dimensions, Scales | Text) and **Paste Format...**
  (with dots, opens the "Apply Formats" window). Graph page context menu (right-click on the page
  outside the layer): Copy Format ▸ (Page Background, Legend Translation Mode, Dimensions, Scales |
  Colors, Fonts, Background, All Style Formats | All) and **Paste Format** (no dots, acts at once),
  then Save Format as Theme.... Axis context menu: Copy Format ▸ (Styles, Scales, Dimensions | All),
  and, once an axis format is on the clipboard, **Paste Format To** ▸ (Tick Direction, Ticks, Line,
  Tick Labels, Title Styles, Colors, Thickness, Styles | Scales | Title Dimensions, Title Text |
  All). Legend context menu (right-click on the legend frame; on an entry it is Hide Data Plot /
  Hide Others): Copy Format ▸ (Styles, Dimensions | All). The inventory's shorter lists ("All, All
  Style Formats, Axis" and so on) are Origin's collapsed menus; the full lists above are the ones to build.
- **What the clipboard holds decides the paste menu:** a graph format gives "Paste Format"; an axis
  format gives "Paste Format To ▸" (on the page menu its first level is Bottom Axes, All X Axes,
  All Axes, All, each with a further submenu that was not opened).
- **Graph, Copy Format All then Paste Format** (page menu to page menu, no dialog): the target takes
  the axis colours, tick-label sizes and colours, axis thickness, layer background colour, x scale
  ends, layer width and position, page width, the text object's size and colour and **its text**,
  and the plots' colours and symbol sizes. Undo text: **"Undo Apply Theme"**.
- **Per choice** (pasted into an untouched graph, values read back): Dimensions = layer width, left
  and top, page width. Scales = x from/to. Colors = axis line, tick-label and text colours, layer
  background, plot line and symbol colours (no sizes, no fonts, no scales). Fonts = tick-label sizes
  and text size (no colours). All Style Formats = colours + fonts + thickness (no scales, no
  dimensions, no text content). Background = layer background (axis thickness also read 4, unexplained).
  Page Background and Legend Translation Mode showed no readable change in this first probe.
  The later page format-tree measurement above resolves Legend Translation Mode.
- **Axis, Copy Format All then Paste Format To > All** on the selected X axis: that axis took the
  colour, tick-label size and colour and the scale; the Y axis and the layer were untouched. Undo
  text again "Undo Apply Theme".
- **Edit > Paste Format...** opens the modeless **Apply Formats** window, slowly (about 4 s): Apply
  From (Clipboard / Theme File with a list and a browse button, Description), then for an axis format
  "Formats to Apply" check boxes (All, Line, Colors, Scales, Tick Direction, Tick Labels, Thickness,
  Title Dimensions, Ticks, Title Styles, Styles, Title Text), Apply Scope ("Selection" with an axis
  selected, "Active Graph" otherwise) and Apply To ("Bottom Axes"); buttons Undo Apply, Apply, Close,
  Save, Save As.... For a graph format it shows a Property/Value grid, List View, Collections,
  "Apply Selected Properties Only" and Apply Scope "Active Graph" (contents unmeasured).
- **Mismatch:** no error or message. A one-plot target of a two-plot source took the first plot's
  colours and symbol size; a three-plot target of a two-plot source got a third style Argos cannot
  derive from the source; a two-layer target: the active layer read back changed (the other layer was not read). Rules are partly unmeasured.

## Where

- New `crates/core/src/format_clip.rs`: `FormatScope` (Page, Axis, Legend), `FormatPart` (the choices
  above), `FormatClip` (captured values) with `capture(graph, scope, part)` and
  `apply(&mut graph, clip, target, parts)`; pure and unit-tested. Properties from `Graph`, `Layer`,
  `Axis`, `Legend`, `TextLabel`, `Plot` in `crates/core/src/graph.rs`.
- `crates/app/src/format_clip_ui.rs`: the typed clipboard, private profile snapshot shared across
  app restarts and live queries (not the OS clipboard), the Apply Formats window, one `GraphOp`.
- `crates/app/src/menus.rs`: Edit menu (`Copy Format` near line 742, `Paste Format...` near 755), axis,
  legend and page context menus (`grey_sub("Copy Format", ...)` near lines 1874, 1971, 1999).
  Match the measured lists; undo text "Apply Theme".

## Steps

1. Done: measurements and this brief.
2. Core capture/apply with tests (one test per choice: only the listed properties change).
3. Menus and context menus, Paste Format and Paste Format To, Apply Formats window, Undo text.
4. Measure the leftovers below if Origin is free; then enable the items and update the inventory
   (replace the old short lists by the measured ones, keep the count script green).

## Done when

Every Copy Format list above exists and does what Origin's item does (graph, axis, legend), Paste
Format and Paste Format To work from the context menus and the Edit menu opens Apply Formats, one
undo step named "Apply Theme", UI tests, inventory and counts updated, graphing 26 completed.

## Don't

- Don't copy text content with All Style Formats (only All does).
- Don't paste a graph format into an axis or the reverse silently: the clipboard type chooses the menu.
- Don't touch `graph_view.rs` beyond a hook; Codex edits shape selection there.
- Don't enable "Save Format as Theme..." (B11) or the object commands (B2).

## Unmeasured (measure before building, or choose and say so)

Symbol, Line and Fill and Text choices; Page Background; Origin's legend
Copy Format and Paste Format field mapping; second-level submenus of Paste Format To; the layer-area context menu's
Copy Format; graph clipboard on an axis target and the reverse; which layer or plot gets what on
mismatched layers and plots; the Apply Formats grid and scope list; the pencil button's menu.
