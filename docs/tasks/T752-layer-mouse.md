# T752: Moving and resizing a layer with the mouse, Snap Layers to Grid (B2 slice)

**Status:** done 2026-12-22, from Origin's documentation, **not measured**. A click on the empty part of
the active layer (or Alt+click anywhere in a layer) shows eight handles. A drag inside moves the layer, a
drag of a handle resizes it, each as one undo step, and linked layers follow. Format > Snap Layers to Grid
brings the corner or the dragged edges to the layer grid and is saved with the graph.
**Size:** M. **Source:** greyed inventory package B2 (Format menu).
**Spec:** `docs/spec/graphing.md` 21.18.
**Argos's choices:** one click on the empty part with an object selected drops the object and selects the
layer. Layers that are not linked but lie in one frame move separately. The lower of two such layers can
only be resized by its handles, because a drag inside takes the upper one's place.
**Left:** a stored "When dragged to reposition, also reposition parent layer" (the box in Layer Management >
Link is grey; an inset or panel moves alone), arrow keys, several layers at once, the snap switch in `.opj`,
a comparison with Origin itself. The page layout makes room for a hidden linked layer too, so a visible layer
whose hidden follower goes past the page edge is drawn smaller than where it was dropped.
