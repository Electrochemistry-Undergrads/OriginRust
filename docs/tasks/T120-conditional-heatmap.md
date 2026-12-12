# T120: Worksheet > Conditional Formatting > Conditional Heatmap...

**Status:** Conditional Heatmap shipped on 2026-11-17 from Origin's documentation. Load Palette
uses Sheaf's built-in increment lists as of 2026-11-30; JASC-PAL file import was added on 2026-12-01.
The Manager can edit an existing rule. Introducing Other Colors in Mixing and other palette-file
formats remain open. JASC file handling follows public format documentation, not a native fixture.
**Size:** M. **Source:** greyed inventory package B7 (T35 leftover).
**Spec:** `docs/spec/gui-look.md` "Conditional formatting" (a new subsection).

## Goal

Conditional Heatmap colours each numeric cell of the selected range by its value: the range from a
low to a high level is cut into levels and each level gets a colour mixed between chosen colours.
Live as values change, saved with the sheet, removed by Remove Conditional Format, like T35's rules.

## Origin facts (docs, not measured: Origin 2016 has no Conditional Formatting)

From docs.originlab.com/origin-help/conditional-format, Conditional Heatmap dialog:

- Level: **Auto Rescale** (checked by default: the range's minimum and maximum), else **From** and
  **To**; **Find Min/Max**; scale **Type**; levels **By Increment** or **By Count** with a value;
  **First Level**.
- Colors: **Format Type** Fill Background or Color Text; **Contrast Color for Text**; **Color
  Generation** Limited Mixing (From to To), 3-Color Limited Mixing (From, Middle, To; Middle
  Position By Percentile, By Percent or By Value), Introducing Other Colors in Mixing, Load Palette;
  **Flip**; **Below** and **Above** colours for values outside From..To.
- A new rule goes to the top of the Manager list; the upper rule wins where rules overlap.

Not documented: default colours, default level count, how a level's colour is chosen, ties at level
bounds, missing values. Sheaf's choices are labelled unmeasured in the spec.

## Steps

1. Core: `Rule::Heatmap` in `crates/core/src/condformat.rs`, evaluation over the whole range,
   discrete levels as palette classes; tests.
2. App: the dialog (`crates/app/src/dialogs/cond_format.rs`), the menu item enabled, undo; a UI test.
3. Files: `.sheaf` saves it (serde); `.opj` warns as for the other rules; XLSX snapshot colours.
4. Spec subsection, greyed inventory recount, index.

## Done when

The dialog colours cells live, preserves the palette and Flip across save and reload, and supports
Remove Conditional Format. Fmt, strict Clippy and the full tests pass.


## Adobe ACT palette import (2026-12-09, codex:apple)

The shared palette reader accepts public Adobe Color Table files for Custom wells
and Conditional Heatmap. The new ACT entries preserve existing JASC controls and
reuse complete-file validation, existing preference/capacity/history behaviour and
embedded heatmap palette values. Graphing 7.12 and the Conditional Heatmap spec
separate documented Origin 2021 support from explicit Sheaf bounds/RGB-only policies;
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
public format and documented earlier Origin support from explicit Sheaf validation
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
