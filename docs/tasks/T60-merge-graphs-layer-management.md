# T60: Merge Graph Windows and Layer Management

**Status:** done 2026-11-15 (branch `merge-graphs`, Claude Windows). Origin 2016 measured (graphing
15.7c, 15.7d; probes `tools/origin-ref/merge-graph-*.lines.txt`, `fit-page-to-layers.lines.txt`):
Merge Graph Windows (core `merge.rs`, dialog, `argos merge-graphs`), Layer Management (Arrange,
Size/Position, Link; core `layer_manage.rs`), Fit Page to Layers (dialog and Format item). Fit Layer to
Graph did nothing measurable in Origin and is tagged `N`.
See T61 for Layer Management Add.
**Size:** L, merge then management.
Background-colour follow-up (`codex/t60-layer-display`, 2026-11-16): Display > Color >
Background Color supports selected layers, None, basic presets and opaque RGB. Native two-layer
Apply/Cancel/OK/mixed/None measurements are recorded in graphing 15.7d. Preview/history/no-op
and stale-source guards preserve other layer settings; existing render/native/companion save
paths are reused without model changes. Drawing Order, border colours/dimensions and element
scaling remain disabled. Fmt, strict workspace/all-target Clippy and all 4,229 workspace tests
pass (eight ignored), including six new semantic regressions and all 17 Layer Management tests.
Inventory 308 and eight Python tooling tests pass; source and goldens stayed frozen, using four
test threads. The desktop Display/RGB preview and independent PNG export were inspected.

Border-colour measurement follow-up (`codex/t60-layer-border-display`, 2026-11-16):
Origin's Border Fill Color and Border Color use a separate rectangle expanded beyond the
plot frame by four layer-relative margins. Independent accepted red fill/outline exports
and property controls are recorded in graphing 15.7d. The measurement identified the need
for separate storage and rendering for the expanded rectangle.

**Layer Management Display borders (2026-11-22).** Border Fill Color and Border Color draw a
separate rectangle using the four Border Dimensions outsets. Selected layers retain mixed
values until edited. Apply updates the preview, and OK commits one undo step. Graphing 15.7d
records the export geometry and `.argos` / companion storage.

Folder-source follow-up (`codex/t60-merge-folder-choices`, 2026-11-16): All in Active Folder
and All in Active Folder (Recursive) use the captured Explorer folder. Fresh Native folder
membership and named depth-first traversal controls are in graphing 15.7c.
The existing All in Project/Specified order, ticks, core merge, source removal and save paths
are retained. Changed folder trees require reopening; empty/one-graph scopes create no history.
Active Page/Open/embedded filters, destination placement and other merge gaps stay separate.
Fmt, strict workspace/all-target Clippy and all 4,345 workspace tests pass (eight ignored),
including all seven new and five existing merge UI tests. Inventory and eight Python tests,
frozen source/goldens, current desktop lists/merged view and independent five-panel PNG pass.
An initial MCP socket reset passed its exact target and the full retry without MCP edits.
All owned actors are terminal; remaining T60 gaps are not marked complete.

Dialog-width correction (`codex/t60-merge-dialog-viewport`, 2026-11-16): the vertical viewport
uses the dialog width so short source choices no longer clip longer option labels. Only scroll
sizing changes; source modes, selection/order, merge options, history and saves are retained.
Before/after current-desktop captures establish the layout correction: the scrollbar moves
from x284/x300 to x528 in the same 968-pixel client view. Fmt, strict workspace/all-target Clippy,
all 4,360 tests (eight ignored), all 12 existing merge UI regressions, inventory283, eight Python
tests and frozen source/goldens pass. Fresh owned accessibility captures and independent PNG
export pass; all owned actors are terminal. No new behavior tests or enabled items were added.

Merge-preview follow-up (`codex/t60-merge-preview`, 2026-11-16): the documented Preview
button and Auto Preview option show a bounded whole-page rendering beside the settings. The
existing core merge runs only on a disposable project clone, including source removal; the
original project, IDs, dirty flag and undo/redo history remain untouched until existing OK.
Changing a draft or source clears the old image; Auto redraws it, while manual mode waits for
Preview. Validation errors replace the image, and stale folder trees require reopening.
Auto starts off; exact geometry, timing, initial state and invalidation are explicit Argos
policies, with no fresh live Origin measurement. Remaining filters, labels, Common Scale and
extra-layer controls stay separate. Fmt, strict workspace/all-target Clippy, all 4,367 tests (eight ignored), all 19 merge
regressions, inventory283 and eight Python tests pass with frozen source/goldens and four test
threads. Current manual/Auto/folder/source-removal/merged/Undo captures and independent PNG
were inspected; all owned builders/apps/helpers/guards are terminal. Initial fixture/layout/style
pilots are excluded; published merge assertions are preserved.

Source-choice follow-up (2026-11-21). Active Page, All in Active Folder (Open)
and All in Active Folder (Include Embedded) use the measured Origin 2016
command scopes in graphing 15.7c. Preview and OK share the source resolution.
Include Embedded resolves Argos's existing graph-sheet and cell references.

Panel label follow-up (2026-11-22). Add Label offers A, a and Custom with
four corner positions. The shared Preview and OK operation adds one editable
label per source graph. Custom supports plain text, runs of hashes and `$(i)`.
The Origin 2016 measurements and remaining substitution codes are in graphing
15.7c.

Custom enumeration follow-up (2026-11-22). `%(u$)` and `%(v$)` give upper
and lowercase letters in source order. `%(p$)` inserts a literal hash. The
three codes can be combined with `$(i)` and padded numbers. Origin 2016 was
checked with literal `labelcustom` arguments, and the PNG showed the
combined labels on the right layers. In Argos, `I, II, III` and `i, ii, iii`
are available in Label Text for Roman numbering in source order. Graphing
15.7c records the Origin 2016 script controls. Source Graph Name adds a static,
editable label containing the short name of each selected graph.

**Add Extra Layer(s) for Grid (2026-11-22).** Origin 2016's `merge_graph`
command with `newlayer:=1` appended one blank layer for three sources in a
2 × 2 grid and three for a 2 × 3 grid. A linked layer within one source
did not count as a separate graph. The blank layers used the
default page rectangle, so the PNG showed their axes over the source panels.
Their axes ran from 0 to 10 with major step 2. They had no panel labels,
and Link Source Graphs left them independent. A full grid or Rearrange Layout
off produced no extra layers. The interactive dialog result remains unmeasured.
[Origin merge command](https://docs.originlab.com/x-function/ref/merge_graph/)

Argos fills the unused cells of the rearranged grid, using its ordinary
empty Line layer with automatic axes and the selected text scale. The layers
remain independent and take no source labels. Preview and OK share the layout,
and Undo removes the merged graph and its empty layers in one step.

**Common Scale (2026-11-22).** Both sizing controls use the displayed X and Y
ranges of the first source layer, including automatic limits. With more than
one panel in a row or column, Origin 2016's command aligns starts by the
largest panel in the preceding track. A reversed axis has the same size,
and a logarithmic axis uses the difference of its original numeric endpoints.
Origin 2016 uses `resizewidthbyscale` and `resizeheightbysale`. The measured
rectangles and interactions with aspect, linked layers and empty tracks are
in graphing 15.7c. The Argos controls apply to both previews and OK.

**Source grouping (2026-11-22).** When Treat Each Source Graph as a Unit is
off, each unlinked layer gets a cell and linked layers follow their original
parent. Origin 2016's `groupgraph:=0` matched that arrangement even with the linked right Y
layer later in the source layer list. One panel label still belongs to each
source graph. The automatic grid, Common Scale and Add Extra Layer(s) for Grid
follow the resulting panel count. Argos refuses grids with too few cells to
prevent overlap. The measured grouped behavior and geometry are in graphing 15.7c.

**Layer Management Common Scale (2026-11-22).** Arrange supports width by X
span and height by Y span for the selected layers or linked groups. Apply
uses the displayed ranges in the current preview. The arrangement shares
the proportional grid rules from Merge Graph Windows. The Origin Arrange
tab documents both options. Fresh Origin 2016 dialog geometry remains
unverified. See graphing 15.7d.

**Layer Management empty grid cells (2026-11-22).** The Arrange tab can fill
vacant cells with independent blank layers. Counts follow the selection and
linked groups, and Common Scale supplies the cell frames when enabled. The
preview supports Apply and Undo before OK creates one history entry. Argos
starts with the option off. Origin's documented control and the comparison
with the 2016 dialog are recorded in graphing 15.7d.

**Layer Management Axes (2026-11-22).** Selected Cartesian layers can change their X and Y scale
types, primary edges, ticks, titles, tick labels and formulas, and mirrored lines and ticks. Apply
preserves mixed settings until edited and keeps straight scale links in force. Graphing 15.7d
records the Origin 2016 controls, documented multiple-layer behavior and Argos's mirrored-edge limits.

**Layer Management Drawing Order (2026-11-23).** The Display tab selects page-wide
Draw Composite or Draw Layer by Layer. The working preview, Undo and saved
project share the choice. Graphing 15.7d records the opaque and transparent inset
exports in Origin 2016 and Argos's legacy default.

**Layer Management Scale Elements (2026-11-23).** Display sets Scale with
Layer Frame or Fixed Factor on selected layers. The scene and hit geometry use
the resolved factor, and saved styles retain the original sizes. Graphing
15.7d records the Origin 2016 frame and EMF measurements and the Argos fit.

**Layer Management opposite-axis styling (2026-11-23).** Axes sets the
facing edge's tick direction, title and label visibility, and numeric label
formula independently of the primary edge. The edges share the scale.
Graphing 15.7d records the Origin 2016 exports and compatibility with
existing mirrored and paired axes.

**Merge graphs through MCP (2026-11-22).** The `merge_graphs` tool accepts a list of graph names
or all graphs in project order, uses the existing merge engine, and returns the new graph name
for export. Attached, creating the graph and optionally removing the source windows is one
Undo step. See [MCP graph tools](../spec/mcp.md#52-graphs-and-export).

**Link tab and dialog follow-up (2026-12-22, `op-t60-link`).** Align, the linked-position Units
combo and the reposition-parent switch are built (graphing 15.7d, "The Link tab"). The interactive
Merge Graph Windows result for Add Extra Layer(s) is now measured: the blank layers stand at the
default layer position when each source graph is a unit, and Argos does the same (graphing 15.7c;
this replaces the grid-cell placement described above for that case). The Common Scale controls are
two check boxes that grey Keep Layer Aspect Ratio. Still open: the applied result of Layer
Management's own Add Extra Layer(s) and Common Scale in Origin's window, and Origin's history
dependence of Align after several parent changes.

Align follow-up (2026-12-23): computed Weibull ends stop at 99.996 and tiny ones are kept, and
`layadd type:=normal` has the reposition switch on. About one random case in six still differs,
because Origin writes ends a reciprocal or percent axis cannot show and Argos keeps the child's
limits (graphing 15.7d, "The Link tab", has the table).

**Link formula editor follow-up (2026-12-01, `codex/t60-link-formula`).** The Link tab
can create and edit Custom Formula endpoint pairs on selected layers, using the existing
link model and renderer. Invalid expressions or child-scale domains refuse the whole Apply
and preserve the draft. Parent ranges come from the proposed preview, including automatic
ranges after leaving a Straight link. Preview Undo reloads restored links; OK, Cancel and
project history retain their existing behavior. The 2016 endpoint measurement and the
documented formula contract are recorded in graphing 15.7d/21.15; this adds no fresh native
measurement. Align, linked-position Units and parent repositioning remain open.
Scoped validation passes: formatting, strict App/all-target Clippy, all 35 Layer Management
UI tests (five new), inventory 63 and whitespace checks.

**Zoom-controlled links (2026-12-07, `codex/t60-zoom-guard`).** Custom Formula
controls are disabled for zoom detail layers and selections containing them. Apply also
refuses a cached custom draft for those selections. Zoom rectangles continue to determine
detail limits; ordinary selected layers retain endpoint editing. This guards the existing
Argos range precedence and adds no native measurement (graphing 15.7d).
Scoped validation passes: formatting, strict App/all-target Clippy, all 36 Layer Management
UI tests (one new), inventory 52 and whitespace checks. The new regression checks disabled
controls, atomic rejection, unaffected ordinary-layer edits, zoom geometry and full Undo.
A representative three-layer PNG export changes only the ordinary child's panel when its
endpoints change; the parent and zoom panel remain pixel-identical.

Compatibility checkpoint (2026-12-08): after merging checked autoscale main
`019ce0e6`, source `8e08da87` passes formatting, strict Plot/all-target Clippy
and all 876 Plot tests across three binaries. Refreshed graph and worksheet
PNG comparisons also pass: parent/zoom panels remain pixel-identical, and
conditional-rule priority changes 7,718 red fill pixels to blue while keeping
the worksheet data and canvas fixed. The exported results were inspected.
This checkpoint adds no native measurements; the board tracks combined integration.

**Branch:** `merge-graphs`. **Priority:** P0, wave 2, owner's stacked-figure priority.
**Spec:** [graphing](../spec/graphing.md) 15 (add Merge Graph Windows and Layer Management
subsections); ADR 0009. **Inventory:** 0 locations tagged `T60`.
**Ownership:** copying/arranging existing layers, merge and management dialogs, fit-layer/page.
T61 owns adding/deleting individual layers and insets. Agree on shared helpers before merging.

## Goal

Combine finished graph windows into a grid or vertical stack while keeping plots, axes, labels,
legends and styles. Preserve source graphs unless the user explicitly selects removal. Provide
Layer Management with layer list/preview, Arrange, Size/Position and axis links. Fit Layer to
Graph fills the page inside margins; Fit Page to Layers fits the page to its layers.

## Origin facts

Origin 2016 merge/window controls, defaults, layout/scaling, linked source layers, source
retention and fit margins are recorded in graphing 15.7c/15.7d. Folder membership and named
recursive traversal have fresh controls; reverse-arrival ordering remains unmeasured.
The spec distinguishes measured fixtures from Argos policies, including shared-X and the
existing project/manual-list order. Remaining management controls need measurements before
being enabled.

## Where

- `crates/core/src/panels.rs`: `PanelLayout`, `PanelOrder`, `PanelPage`, `Graph::arrange` already
  implement column-built panels. New `core/merge.rs` may deep-copy source layers and use layouts.
- `crates/core/src/graph.rs`: layer frames and `LayerLink { parent, x, y }`. Remap links to the
  copied parent's index; retain the invariant that parents precede children.
- New `crates/app/src/dialogs/merge_graphs.rs`, `layer_management.rs`; small `argos_plot` preview.
- `crates/ops`, `cli`, `mcp`: share the core merge operation; proposed CLI:
  `argos merge-graphs PROJECT --graph A --graph B --rows 2 --cols 1 -o out.png`.
- `.argos` can already store layers; `.opj` writes layers and companion-held links (ADR 0008/0009).

## Steps

1. Pure merge operation and validated source/layout options. Deep-copy graphs, preserve column
   references, source-internal geometry and links, remap parents, handle empty cells and duplicate
   source selections explicitly. A multi-layer source must stay together in one destination cell.
   Test 2×1, 1×2, three sources in 2×2, a Double-Y source and unchanged source/data graphs.
2. Merge dialog/menu plus CLI/MCP, one undo step for creation and any selected source removal.
   Test cancellation, missing references, source folders and a three-panel shared-X golden.
3. Layer Management list/preview, Arrange, Size/Position and Link; each Apply is one undo step.
   Validate frames and link cycles/ordering. Add Fit Layer to Graph and Fit Page to Layers without
   clipping titles/legends. Enable the remaining menu/context locations and remove their tags.
4. Measure Origin's windows, source scaling and layout; record differences and reconcile.

## Done when

Three finished graphs become a vertical shared-X figure through GUI and CLI; layers can be
arranged/resized/linked. Exports, undo and `.argos`/`.opj` companions retain content and geometry.
All seven locations are implemented or reassigned with reasons; task-workflow checks pass.

## Don't

Do not rebuild the measured Stack dialog or 2/4/9 Panel templates: they create graphs from columns.
Do not take T61's single-layer lifecycle work, change source data, or learn layout from Origin's
binary files; measure the UI and rendered exports.
