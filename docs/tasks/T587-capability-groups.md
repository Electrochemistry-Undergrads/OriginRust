# T587: Process Capability with subgroups from an ID column

**Status:** done 2026-11-30 (Claude Windows "claude:gmail", statistics 36). T525's "Left": Statistics > Process
Capability... ("Last column: subgroup IDs") and `sheaf analyze capability --subgroup-column` take subgroups of any
size from an ID column; the within sigma is the weighted R / d2 (or the pooled deviation) with matching degrees of
freedom for the intervals. Not measured in Origin.
**Size:** S. **Spec:** statistics 36.

## Left

- Subgroups larger than 10 for the range method (the d2 and d3 table stops at 10); an S chart based within sigma.

## Tests

- `crates/calc/tests/capability_groups_reference.rs`: against numpy (`tools/capability-groups-ref.py`).
- `crates/calc/src/capability.rs`: `equal_groups_are_the_subgroup_size_and_unequal_ones_are_weighted`.
- `crates/core/src/analysis/capability.rs`: `a_subgroup_id_column_gives_subgroups_of_any_size`.
- `crates/cli/tests/analyze.rs`: `process_capability_runs_from_the_command_line` (`--subgroup-column`).
