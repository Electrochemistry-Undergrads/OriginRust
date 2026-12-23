# T179: Legend Copy Format Dimensions and All (T72 slice)

**Status:** done 2026-11-19 (Claude Windows "acct1"). The legend's right-click Copy
Format > Dimensions (position, columns) and All (styles, dimensions, text), and Paste Format To >
Dimensions and All.
**Size:** S. **Source:** greyed inventory brief T72 (Graph legend > Copy Format).
**Spec:** `docs/spec/graphing.md` 26.16.

## Measured 2026-12-23 (graphing 26.20)

The menu fields were measured on the real menus and replaced the choices above: the
Paste Format To list depends on the copy (Styles, Dimensions or All), Dimensions takes
left and top, and All does not carry the page's legend translation mode. The copy stores the
drawn top-left corner, so a legend of another size lands on the same corner (graphing 26.20).

## Left

- Rotation and Script are greyed: Argos legends have neither.
- Whether Origin's Dimensions carries a column count was not measured; Argos's does.
- Pasting between a framed and an unframed legend anchors the painted corner; Origin's placement of
  an unframed legend was not compared.
