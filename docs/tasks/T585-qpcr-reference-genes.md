# T585: qPCR relative quantification with several reference genes

**Status:** done 2026-11-30 (Claude Windows "claude:3", statistics 50). Statistics > Quantitative Assays > qPCR
Relative Quantification... and `sheaf analyze qpcr --y GROUP,TARGET,REF1,REF2..` take two or more reference-gene Ct columns:
each well's reference Ct is their mean, which makes its reference quantity the geometric mean of the genes' quantities
(Vandesompele et al. 2002) at the one reference amplification factor. A note names the genes. Not measured in Origin.
**Size:** S. **Spec:** statistics 50. **Source:** T397 Left, "Several reference genes".

## Left

- Reference-gene stability (geNorm M, NormFinder). (A separate amplification factor per reference gene: T616.)

## Tests

- `crates/core/src/analysis/qpcr.rs`: `groups_against_the_control_and_a_standard_curve` (two reference genes, too few
  columns refused).
- `crates/cli/tests/analyze.rs`: `qpcr_runs_from_the_command_line` (two reference genes).
