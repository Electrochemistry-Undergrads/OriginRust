# T187: Worksheet Categories row (B6 slice)

**Status:** done 2026-11-20 (Claude Windows "acct1"). Origin 2016 list formatting measured and applied
2026-11-30. The corner menu's Categories switch shows a read-only label for each categorical column.
**Size:** S. **Source:** greyed inventory package B6 (Worksheet corner: Categories).
**Spec:** `docs/spec/workbook-model.md` 13i.

## Origin reference

- The Categories row was hidden in a new worksheet. In a column marked categorical by LabTalk, Origin
  displayed `Zulu "Alpha group" Beta Delta` and left the other columns blank. The list used first
  appearance, omitted duplicates and the missing cell, and quoted the group name containing a space.
  Argos uses the same formatting for its read-only label.
- Origin's automatic mode shows its sort status in the cell. Double-clicking opens the Categories
  editor, which provides sorting and a custom list. Unsorted follows first appearance in the data.
  [Origin Categories label row](https://docs.originlab.com/origin-help/wksheaderrow-datasupportdisplay/#categories),
  [Origin Categories tab](https://docs.originlab.com/origin-help/colproperties-dialog-categories-tab/)
