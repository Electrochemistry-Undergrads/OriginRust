# T523: Pooled standard deviation as the within sigma

**Status:** done 2026-11-29 (Claude Windows "claude:gmail", statistics 36). T522's "Left" (Origin 2027 Quality apps):
Statistics > Statistical Process Control > Process Capability... ("Within sigma: Pooled SD") and `argos analyze
capability --within pooled` estimate the within sigma by the pooled standard deviation of the subgroups over c4, with
`sum (n_i - 1)` degrees of freedom for the Cp and Cpk intervals. Not measured in Origin.
**Size:** S. **Spec:** statistics 36.

## Left

- Subgroups given by a column instead of a size (one-sided bounds are T525).

## Tests

- `crates/calc/tests/capability_pooled_reference.rs`: five cases against numpy/scipy (`tools/capability-pooled-ref.py`).
- `crates/core/src/analysis/capability.rs`: `normal_and_weibull_capability_with_a_histogram` (a hand-computed pooled
  case, the refusal for subgroups of 1).
- `crates/cli/tests/analyze.rs`: `process_capability_runs_from_the_command_line` (`--within pooled`).
