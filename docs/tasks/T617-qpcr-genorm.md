# T617: qPCR reference-gene stability (geNorm M)

**Status:** done 2026-12-01 (Claude Windows "claude:3", statistics 50). Relative Quantification with two or more
reference genes reports each gene's geNorm M (Vandesompele et al. 2002): the mean, over the other genes, of the sample
SD across the wells of the pairwise log2 quantity ratio, with each gene's amplification factor (T616). A note lists
them and the result sheet ends with Reference gene and geNorm M columns. Not measured in Origin.
**Size:** S. **Spec:** statistics 50. **Source:** T616 Left.

## Left

- geNorm's stepwise exclusion of the least stable gene and the pairwise variation V; NormFinder.

## Tests

- `crates/core/src/analysis/qpcr.rs`: `groups_against_the_control_and_a_standard_curve` (two genes at factor 2 and at
  1.9 and 2.1, against the SD computed in the test).
