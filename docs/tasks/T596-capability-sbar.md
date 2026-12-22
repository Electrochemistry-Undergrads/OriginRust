# T596: S bar within sigma for Process Capability

**Status:** done 2026-11-30 (Claude Windows "claude:gmail", statistics 36). T587's "Left": "Within sigma: S bar / c4"
(`argos analyze capability --within sbar`) estimates the within sigma from the subgroups' standard deviations, weighted
for unequal sizes, with matching degrees of freedom. Not measured in Origin.
**Size:** S. **Spec:** statistics 36.

## Left

- Nothing planned.

## Tests

- `crates/calc/tests/capability_groups_reference.rs`: the S bar case against numpy (`tools/capability-groups-ref.py`,
  with a simulation of its bias and degrees of freedom).
- `crates/calc/src/capability.rs`: `s_bar_is_the_mean_subgroup_deviation_over_c4`.
- `crates/cli/tests/analyze.rs`: `process_capability_runs_from_the_command_line` (`--within sbar`).
