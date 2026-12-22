# T743: Format > Snap Objects to Grid (B2 slice)

**Status:** done 2026-12-22, from Origin's help, **not measured**. With the switch on, a graph object
moved with the mouse puts its top-left corner on the nearest point of the page's object grid, and a
resized drawn object puts the dragged corner there. The switch is saved per graph and undoable.
**Size:** S. **Source:** greyed inventory package B2 (Format menu of a graph).
**Spec:** `docs/spec/graphing.md` 22.16.
**Code:** `crates/app/src/page_snap.rs`, the drags in `graph_view.rs`, `PageStyle::snap_objects`.
**Tests:** `crates/app/src/app/ui_tests/snap_grid.rs`.
**Left:** another snapping corner (needs a Position tab in Object Properties), snapping a new object when
it is placed, an adjustable grid spacing, the switch inside `.opj` (its place is unknown; the companion
file keeps it).
