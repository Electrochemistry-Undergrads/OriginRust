# T723: `.opj` panel links (docs)

**Status:** done 2026-12-14 (Claude Windows "claude:work"). Docs only.
**Size:** XS.

## What it does

The roadmap (milestone 5, "Read panel links"), the feature-parity row for `.opj` import ("skips ... panel links"), the
multi-panel row ("panel links are not written to .opj") and graphing.md 15.8 still said that the `.opj` reader does not
read panel links. It does since the panels work of opj-format.md 13.13: `crates/io/src/opj/graph.rs` `link_panels`
reads the layer header byte `0xAB` (the parent) and the `X1`/`Y1` link objects, the writer stores the same, and
`write/graph_feature_tests.rs` (`panels_keep_their_link_their_frames_and_their_linked_scales`) round-trips them; Origin
2016 reported the links of written files. The three documents now say so.
