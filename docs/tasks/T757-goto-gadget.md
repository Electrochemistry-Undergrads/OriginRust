# T757: Gadgets > Go To... (B9 remainder)

**Status:** examined 2026-12-22, **not built; the entry stays grey**. OriginLab documents no gadget named Go To. The name
came from the list of functions behind the Gadgets menu, where the only "Go to" is the worksheet's row and column dialog, which
Argos has as Edit > Go to... (Ctrl+G).
**Size:** S. **Source:** greyed inventory package B9 (Gadgets).
**Spec:** `docs/spec/graphing.md` ("Go To in the Gadgets menu").

## Left

- In Origin, open a graph's full Gadgets menu and see whether Go To... is there, greyed or not, and what it opens. If it is not
  there, remove the entry from `gadgets_menu` in `menus.rs` and from the inventory.
