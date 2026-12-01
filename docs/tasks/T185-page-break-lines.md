# T185: Worksheet Page Break Preview Lines (B6 slice)

**Status:** done 2026-11-19 (Claude Windows "acct1"). Appearance measured in Origin 2016 and applied
2026-11-30. The corner and workbook View menus show the solid print-area outline and dashed page breaks.
**Size:** S. **Source:** greyed inventory package B6 (View > Page Break Preview Lines; corner menu).
**Spec:** `docs/spec/workbook-model.md` 13i.

## Origin 2016 reference

- With the preview on, the 24-row, six-column single-page sheet showed a solid, two-pixel RGB
  (0, 0, 255) outline on all four sides of the body. The wide-cell sheet showed an internal column
  line in the same blue, with eight-pixel dashes and seven-pixel gaps at 100%.
- The wide-cell preview broke after column A. Its default multipage export on Letter also printed one
  column per page band. With narrower columns, setting the worksheet's page orientation to landscape
  moved the column break out of the viewport and brought a row break into view. Portrait showed the
  cut after A.
  [Origin worksheet PDF export](https://docs.originlab.com/user-guide/publishing-and-export/#as-multipage-pdf-file)
- Sheaf uses the project's page setup and the same paginator as worksheet printing. Tests cover
  the single-page outline, dashed splits, filtered rows, hidden columns, margins, and orientation.
