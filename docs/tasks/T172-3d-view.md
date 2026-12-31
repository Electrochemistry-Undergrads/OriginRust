# T172: Turn and tilt the 3D view (B15 follow-up)

**Status:** done 2026-11-19 (Claude Windows "t30-origin"), **not measured**. The T164 3D Axis window has
Turn (azimuth, -180 to 180 degrees) and Tilt (elevation, 0 to 90 degrees) for `Space3dCoords`, set in the
same undo step as the scales. Tools > 3D OpenGL Settings... stays grey (no OpenGL in Argos; the owner may
retag it `N`). Rotating with the mouse is done too (T172 follow-up, 2026-12-31): hold R and drag over a 3D
layer, one undo step "Rotate 3D view" (`crates/app/src/graph_rotate.rs`). Left: a 3D Rotation toolbar.
**Size:** S. **Source:** graphing spec "Not done" of the 3D section.
**Spec:** `docs/spec/graphing.md` ("3D Scatter and 3D Trajectory").
