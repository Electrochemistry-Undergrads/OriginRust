# T619: qPCR geNorm stepwise exclusion and pairwise variation

**Status:** done 2026-12-01 (Claude Windows "claude:3", statistics 50). With three or more reference genes,
Relative Quantification ranks them as geNorm does (Vandesompele et al. 2002): the gene with the highest M is dropped
and M recomputed on the rest until the steadiest pair remains. The result sheet adds Stability order, M at exclusion
and the pairwise variations `V n/n+1` (SD across the wells of `log2(NF_n / NF_n+1)`; below 0.15, `n` genes
suffice), and the notes repeat them. Not measured in Origin.
**Size:** S. **Spec:** statistics 50. **Source:** T617 Left.

## Left

- NormFinder; choosing the reference genes for the quantification from the ranking.

## Tests

- `crates/core/src/analysis/qpcr.rs`: `three_reference_genes_are_ranked_stepwise_with_their_pairwise_variation`
  (order, M at each step and V2/3 against values computed in the test).
