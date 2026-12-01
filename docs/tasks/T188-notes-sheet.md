# T188: Add Notes as Sheet (B6 slice)

**Status:** done 2026-11-20 (Claude Windows "claude:1"). OriginLab's insertion and editing workflow
documented 2026-11-30. The empty Notes sheet now prompts for text in its in-place editor. Sheaf saves the
text in `.sheaf` and reports omitted Notes sheets on `.opj` export.
**Size:** S. **Source:** greyed inventory package B6 (Worksheet sheet tab: Add Notes as Sheet).
**Spec:** `docs/spec/notes-window.md`.

## Origin reference

Origin inserts a worksheet with one cell sized to the window and a new embedded Notes window.
Double-clicking the placeholder enters the note editor.
[OriginLab feature note](https://originlab.jira.com/wiki/spaces/main/pages/21692761/Add%2BGraph%2Band%2BNotes%2Bas%2BSheet),
[Origin Help](https://docs.originlab.com/origin-help/add-graph-matrix-as-wks/#notes-as-sheet)

Origin 2022b creates Notes sheets with Origin Rich Text as the default syntax.
[OriginLab 2022b release notes](https://www.originlab.com/ReleaseNotes/detail.aspx?id=2022b2ORG-24518%2CORG-24684)

The native tab name, insertion position, Origin 2016 formatting defaults and `.opj` representation still
need live verification. The test harness opened a private Origin 2016 workbook. The probe stopped at the sheet
tab because the automated click failed to open its context menu.
