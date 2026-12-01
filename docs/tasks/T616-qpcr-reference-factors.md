# T616: qPCR with one amplification factor per reference gene

**Status:** done 2026-12-01 (Claude Windows "claude:3", statistics 50). Relative Quantification with several reference
genes (T585) takes one amplification factor per gene: `Per reference gene` (a comma list) in the window and
`--e-references 1.95,2.02` on the command line. The reference quantity is the geometric mean of `E_j^(dCt_j)` (Pfaffl
with several references, Hellemans et al. 2007), computed as one reference at the geometric-mean factor with each
well's Ct weighted by `ln E_j`. Not measured in Origin.
**Size:** S. **Spec:** statistics 50. **Source:** T585 Left.

## Left

- Reference-gene stability (geNorm M, NormFinder); an error on each efficiency carried into the interval.

## Tests

- `crates/core/src/analysis/qpcr.rs`: `groups_against_the_control_and_a_standard_curve` (factors 1.9 and 2.1 give
  `4 sqrt(2.1)`; a wrong count or a factor above 3 is refused).
- `crates/cli/tests/analyze.rs`: `qpcr_runs_from_the_command_line` (`--e-references 1.9,2.1`).
